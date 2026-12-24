// SPDX-License-Identifier: Apache-2.0
//! NIfTI volumes written (§93, `niiWrite`: `.nii` and `.nii.gz`, with FreeSurfer's header extension)
//! and NIfTI-1 pairs (§95, `nifti1Write`: `<stem>.hdr` and `<stem>.img`): the header with both of
//! its forms, the extension's tags, the voxels as the volume stores them. FS-447 to FS-449, FS-451
//! and FS-452.

use larmorx_core::defects::{Defect, FS_447, FS_448, FS_449, FS_451, FS_452};

use super::fstags::has_length;
use super::mghwrite::has_frames_tag;
use super::niiheader::{NiftiHeader, at};
use super::tags::tag;
use super::znz::ZnzFile;
use crate::mri::geom::DIAG_INFO;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};
use crate::sse::{add32, add64, div64, mul32, mul64, narrow, sqrt64, sub32, sub64, widen};

use super::format::cstr;

/// The voxels of the ico7 surface, and the shape its volume is written in.
const ICO7: i32 = 163_842;
const ICO7_SHAPE: [i32; 3] = [27_307, 1, 6];
/// The description of a header: FreeSurfer's official build's.
const DESCRIPTION: &[u8] = b"FreeSurfer Mar 14 2026";
/// A warp map's intent, and the header's code for displacement vectors.
const INTENT_WARPMAP: i32 = 3;
const INTENT_DISPVECT: i16 = 1006;
/// Warp fields as displacements in RAS.
const DISPLACEMENTS_RAS: i32 = 3;

/// The writers' differences.
#[derive(Clone, Copy)]
struct Form {
    who: &'static str,
    pair: bool,
    /// A file whose close fails gives 0 (FS-448, FS-452).
    close: &'static Defect,
}

const NII: Form = Form {
    who: "niiWrite",
    pair: false,
    close: &FS_448,
};
const PAIR: Form = Form {
    who: "nifti1Write",
    pair: true,
    close: &FS_452,
};

/// The quaternion of the direction cosines `r` (its rows; §93): `b`, `c`, `d` and the third axis's
/// sign; `None` for a determinant of 0.
fn quaternion(mut r: [[f32; 3]; 3]) -> ([f32; 3], Option<f32>) {
    let minor = |a: f32, b: f32, c: f32, d: f32| sub32(mul32(a, b), mul32(c, d));
    let det = add32(
        sub32(
            mul32(r[0][0], minor(r[1][1], r[2][2], r[2][1], r[1][2])),
            mul32(r[0][1], minor(r[1][0], r[2][2], r[2][0], r[1][2])),
        ),
        mul32(r[0][2], minor(r[1][0], r[2][1], r[2][0], r[1][1])),
    );
    let sign = if det == 0.0 {
        None
    } else if det > 0.0 {
        Some(1.0)
    } else {
        for row in &mut r {
            row[2] = -row[2];
        }
        Some(-1.0)
    };
    // (the sums' terms in FreeSurfer's order, which a NaN shows)
    // half the square root, and a quarter of a sum or difference over a float, in double
    let half_root = |v: f32| narrow(mul64(0.5, sqrt64(widen(v))));
    let quarter = |v: f32, by: f32| narrow(div64(mul64(0.25, widen(v)), widen(by)));
    let a = narrow(add64(widen(add32(add32(r[0][0], r[1][1]), r[2][2])), 1.0));
    if widen(a) > 0.5 {
        let a = half_root(a);
        let q = [
            quarter(sub32(r[2][1], r[1][2]), a),
            quarter(sub32(r[0][2], r[2][0]), a),
            quarter(sub32(r[1][0], r[0][1]), a),
        ];
        return (q, sign);
    }
    let along = |i: usize, j: usize, k: usize| {
        narrow(sub64(
            add64(1.0, widen(r[i][i])),
            widen(add32(r[j][j], r[k][k])),
        ))
    };
    let (x, y, z) = (along(0, 1, 2), along(1, 0, 2), along(2, 0, 1));
    let (q, a) = if widen(x) > 1.0 {
        let b = half_root(x);
        (
            [
                b,
                quarter(add32(r[1][0], r[0][1]), b),
                quarter(add32(r[0][2], r[2][0]), b),
            ],
            quarter(sub32(r[2][1], r[1][2]), b),
        )
    } else if widen(y) > 1.0 {
        let c = half_root(y);
        (
            [
                quarter(add32(r[1][0], r[0][1]), c),
                c,
                quarter(add32(r[2][1], r[1][2]), c),
            ],
            quarter(sub32(r[0][2], r[2][0]), c),
        )
    } else {
        let d = half_root(z);
        (
            [
                quarter(add32(r[0][2], r[2][0]), d),
                quarter(add32(r[2][1], r[1][2]), d),
                d,
            ],
            quarter(sub32(r[1][0], r[0][1]), d),
        )
    };
    (if a < 0.0 { q.map(|v| -v) } else { q }, sign)
}

impl Process {
    /// `<who>(): error <what> <name>`: -5, `errno` cleared first.
    fn nii_write_failed(&mut self, form: Form, what: &str, name: &[u8]) -> i32 {
        self.errno = 0;
        let mut m = format!("{}(): error {what} ", form.who).into_bytes();
        m.extend_from_slice(name);
        self.error_return(codes::BAD_FILE, codes::BAD_FILE, &m)
    }

    /// `niiWrite(mri, name, intent)` (§93): the status.
    pub fn nii_write(&mut self, m: &mut Mri, name: &[u8], intent: i32) -> Result<i32, Stop> {
        let name = cstr(name);
        let compressed = name.ends_with(b"z");
        if self.gdiag_no > 0 {
            let line = format!("niiWrite: use_compression = {}\n", i32::from(compressed));
            self.put_out(line.as_bytes());
        }
        if let Some(mut shaped) = self.nii_ico7(m)? {
            return self.nii_write_file(&mut shaped, name, intent, compressed);
        }
        self.nii_write_file(m, name, intent, compressed)
    }

    /// The ico7 surface's volume in the shape it is written in; none for any other volume.
    fn nii_ico7(&mut self, m: &mut Mri) -> Result<Option<Mri>, Stop> {
        let g = &m.geom;
        if [g.width, g.height, g.depth] != [ICO7, 1, 1] || m.nframes <= 0 {
            return Ok(None);
        }
        let [w, h, d] = ICO7_SHAPE;
        let n = m.nframes;
        self.mri_reshape(m, w, h, d, n)
    }

    fn nii_write_file(
        &mut self,
        m: &mut Mri,
        name: &[u8],
        intent: i32,
        compressed: bool,
    ) -> Result<i32, Stop> {
        let mut h = match self.nii_header(NII, m)? {
            Ok(h) => h,
            Err(status) => return Ok(status),
        };
        if m.intent == INTENT_WARPMAP && m.warp_field_format != DISPLACEMENTS_RAS {
            self.warp_to_ras(m)?;
        }
        let Ok(mut fp) = ZnzFile::open(name, b"wb", compressed) else {
            return Ok(self.nii_write_failed(NII, "opening file", name));
        };
        self.volume_file(m, &mut fp);
        // the extension: the tags' length, 12 bytes of its own, up to a multiple of 16
        let info = self.gdiag & DIAG_INFO != 0;
        let taglen = self.mri_tag_length(m, true);
        let bare = taglen + 12;
        let esize = (bare + 15) / 16 * 16;
        let offset = 352.0 + esize as f32;
        h.set_float(at::VOX_OFFSET, offset);
        if info {
            self.put_out(
                format!(
                    "[DEBUG] niiWrite(): mgztaglen = {taglen}, esize = {bare}\n\
                     [DEBUG] niiWrite(): updated vox_offset = {} (mgztaglen = {taglen}, esize = {esize})\n",
                    offset as i64
                )
                .as_bytes(),
            );
        }
        if !self.nii_put(&mut fp, &h.0) {
            return Ok(self.nii_write_failed(NII, "writing header to", name));
        }
        if !self.nii_put(&mut fp, &[1, 0, 0, 0]) {
            return Ok(self.nii_write_failed(NII, "writing data to", name));
        }
        let mut b = Vec::with_capacity(12);
        b.extend_from_slice(&(esize as i32).to_le_bytes());
        b.extend_from_slice(&14i32.to_le_bytes());
        b.extend_from_slice(&self.nii_extension_start(m, intent));
        self.nii_put(&mut fp, &b);
        self.mri_tag_write(m, &mut fp, true)?;
        let left = esize - bare;
        if info {
            self.put_out(
                format!(
                    "[DEBUG] niiWrite(): mgztaglen = {taglen}, esize = {esize}, reminder = {left}\n\
                     [DEBUG] niiWrite(): write freesurfer header-extension, mgztaglen = {taglen}, esize = {esize}, ecode = 14\n"
                )
                .as_bytes(),
            );
        }
        self.nii_put(&mut fp, &vec![0; left as usize]);
        self.nii_write_voxels(NII, m, fp, name)
    }

    /// The extension's first four bytes: `>`, the intent and the version, which the volume takes.
    fn nii_extension_start(&mut self, m: &mut Mri, intent: i32) -> [u8; 4] {
        let info = self.gdiag & DIAG_INFO != 0;
        if info {
            self.put_out(
                format!(
                    "[DEBUG] __writeFSniiextensionHeader(): intent (user) = {intent}, mri->intent (orig) = {}, mri->version (orig) = {}\n",
                    m.intent, m.version
                )
                .as_bytes(),
            );
        }
        let written = if intent == -1 {
            (m.version >> 8) & 0xffff
        } else {
            m.intent = intent & 0xffff;
            m.version = (m.intent << 8) | 1;
            m.intent
        };
        let version = (m.version & 0xff) as u8;
        let [hi, lo] = (written as u16).to_be_bytes();
        let b = [b'>', hi, lo, version];
        if info {
            self.put_out(
                format!(
                    "[DEBUG] __writeFSniiextensionHeader(): intent swapped byte order ({lo:02x} {hi:02x}) => ({hi:02x} {lo:02x})\n\
                     [DEBUG] __writeFSniiextensionHeader(): intent = {written}, mgh version = {version}, mri->intent (new) = {}, mri->version (new) = {}\n\
                     [DEBUG] __writeFSniiextensionHeader(): {:02x} {hi:02x} {lo:02x} {version:02x}\n",
                    m.intent, m.version, b[0]
                )
                .as_bytes(),
            );
        }
        b
    }

    /// The bytes [`Process::mri_tag_write`] writes by §14's lengths, each tag with its own number
    /// and length.
    pub fn mri_tag_length(&mut self, m: &Mri, nifti: bool) -> i64 {
        let info = self.gdiag & DIAG_INFO != 0;
        let mut lines = String::from("[DEBUG] __getMRITAGlength(): dlen = 0     \n");
        let mut total = 0i64;
        let mut add = |t: i32, n: i64| {
            total += n;
            lines.push_str(&format!(
                "[DEBUG] __getMRITAGlength(): +{n:<6}, dlen = {total:<6} (TAG = {t:<2})\n"
            ));
        };
        let text = |b: &[u8]| cstr(b).len() as i64 + 1;
        if m.warp_field_format != -1 {
            let none = super::mgh::MorphParts::default();
            let parts = m.morph.as_deref().unwrap_or(&none);
            let (a, b) = (parts.image.name.cstr(), parts.atlas.name.cstr());
            add(
                tag::GCAMORPH_GEOM,
                self.getlen_gcamorph_geom(a, b, nifti, true, true),
            );
            add(
                tag::GCAMORPH_GEOM_PLUSSHEAR,
                self.getlen_gcamorph_geom(a, b, nifti, true, false),
            );
            add(tag::GCAMORPH_META, self.getlen_gcamorph_meta(true));
            if parts.affine.is_some() {
                add(tag::GCAMORPH_AFFINE, self.getlen_matrix(nifti, true));
            }
            if parts.labels.is_some() {
                let g = &m.geom;
                add(
                    tag::GCAMORPH_LABELS,
                    self.getlen_gcamorph_labels(g.width, g.height, g.depth, 4, nifti, true),
                );
            }
        } else {
            if nifti {
                add(tag::DOF, self.getlen_dof(true));
                add(
                    tag::SCAN_PARAMETERS,
                    self.getlen_scan_parameters(m.pedir.as_deref(), true),
                );
                add(tag::RAS_XFORM, self.getlen_ras_xform(true));
                add(tag::RAS_XFORM_EXTRA, self.getlen_ras_xform_extra(true));
            }
            let own = |t: i32| if has_length(t, nifti) { 12 } else { 4 };
            let name = text(&m.transform_fname);
            if name > 1 {
                add(tag::MGH_XFORM, name + own(tag::MGH_XFORM));
            }
            if m.auto_align.is_some() {
                add(tag::AUTO_ALIGN, self.getlen_matrix(nifti, true));
            }
            if !nifti {
                let n = m.pedir.as_deref().map_or(7, text);
                add(tag::PEDIR, n + own(tag::PEDIR));
            }
            if m.orig_ras2vox.is_some() {
                add(tag::ORIG_RAS2VOX, self.getlen_matrix(nifti, true));
            }
            if !nifti {
                add(tag::FIELDSTRENGTH, 4 + own(tag::FIELDSTRENGTH));
            }
            if has_frames_tag(m) {
                add(
                    tag::MRI_FRAME,
                    self.getlen_mri_frames(m.nframes, nifti, true),
                );
            }
            if m.ct.is_some() {
                add(
                    tag::OLD_COLORTABLE,
                    self.getlen_old_colortable(m.ct.as_ref(), nifti, true),
                );
            }
            for c in &m.cmdlines {
                add(tag::CMDLINE, text(c) + own(tag::CMDLINE));
            }
        }
        if nifti {
            add(tag::END_NIIHDREXTENSION, self.getlen_endtag(true));
        }
        if info {
            self.put_out(lines.as_bytes());
        }
        total
    }

    /// `nifti1Write(mri, name)` (§95): the status.
    pub fn nifti1_write(&mut self, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
        let name = cstr(name);
        if let Some(mut shaped) = self.nii_ico7(m)? {
            return self.nifti1_write_files(&mut shaped, name);
        }
        self.nifti1_write_files(m, name)
    }

    fn nifti1_write_files(&mut self, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
        let h = match self.nii_header(PAIR, m)? {
            Ok(h) => h,
            Err(status) => return Ok(status),
        };
        if name.len() >= 1024 && self.mode().reproduce() {
            self.note(
                &FS_451,
                "a pair's name of 1,024 bytes or more ends the program (status 134), as in FreeSurfer",
            );
            self.put_err(b"*** buffer overflow detected ***: terminated\n");
            self.flush();
            return Err(Stop::Exit(134));
        }
        let [hdr, img] = self.nifti1_names(
            name,
            &FS_451,
            [
                "nifti1Write: Truncation of hdr_fname",
                "nifti1Write: Truncation of img_fname",
            ],
        );
        let Ok(mut fp) = ZnzFile::open(&hdr, b"wb", false) else {
            return Ok(self.nii_write_failed(PAIR, "opening file", &hdr));
        };
        if !self.nii_put(&mut fp, &h.0) {
            return Ok(self.nii_write_failed(PAIR, "writing header to", &hdr));
        }
        let status = self.nii_close(PAIR, fp, "writing header to", &hdr);
        if status != 0 {
            return Ok(status);
        }
        let Ok(fp) = ZnzFile::open(&img, b"wb", false) else {
            return Ok(self.nii_write_failed(PAIR, "opening file", &img));
        };
        self.nii_write_voxels(PAIR, m, fp, &img)
    }

    // ---- the header ----------------------------------------------------------------------------

    /// The header of a volume (§93, §95), or the status of its refusal.
    fn nii_header(&mut self, form: Form, m: &Mri) -> Result<Result<NiftiHeader, i32>, Stop> {
        let g = &m.geom;
        for (what, n) in [
            ("nrows", g.height),
            ("nslices", g.depth),
            (" nframes", m.nframes),
        ] {
            let mut most = 32_768;
            if n == most {
                if self.mode().reproduce() {
                    self.note(
                        &FS_449,
                        "32,768 stored as -32,768 in the header, as in FreeSurfer",
                    );
                } else {
                    self.note(
                        &FS_449,
                        "32,768 rows, slices or frames refused (FreeSurfer stores -32,768)",
                    );
                    most = 32_767;
                }
            }
            if n > most {
                self.put_out(
                    format!("NIFTI FORMAT ERROR: {what} {n} in volume exceeds {most}\n").as_bytes(),
                );
                self.flush();
                return Err(Stop::Exit(1));
            }
        }
        let mut h = NiftiHeader::default();
        h.set_int(at::SIZEOF_HDR, 348);
        for i in 0..8 {
            h.set_short(at::DIM + 2 * i, 1);
            h.set_float(at::PIXDIM + 4 * i, 1.0);
        }
        h.set_short(at::DIM, if m.nframes == 1 { 3 } else { 4 });
        if g.width > 32_767 {
            h.set_short(at::DIM + 2, -1);
            h.set_int(at::GLMIN, g.width);
        } else {
            h.set_short(at::DIM + 2, g.width as i16);
        }
        h.set_short(at::DIM + 4, g.height as i16);
        h.set_short(at::DIM + 6, g.depth as i16);
        h.set_short(at::DIM + 8, m.nframes as i16);
        h.set_float(at::PIXDIM + 4, g.xsize);
        h.set_float(at::PIXDIM + 8, g.ysize);
        h.set_float(at::PIXDIM + 12, g.zsize);
        h.set_float(at::PIXDIM + 16, narrow(div64(widen(m.tr), 1000.0)));
        let (dt, bits) = match m.kind {
            types::UCHAR => (2, 8),
            types::INT | types::LONG => (8, 32),
            types::FLOAT => (16, 32),
            types::SHORT => (4, 16),
            types::USHRT => (512, 16),
            types::FLOAT_COMPLEX if !form.pair => (32, 64),
            types::BITMAP | types::TENSOR => {
                let what = if m.kind == types::BITMAP {
                    "MRI_BITMAP"
                } else {
                    "MRI_TENSOR"
                };
                let t = format!("{}(): data type {what} unsupported", form.who);
                let e = codes::UNSUPPORTED;
                return Ok(Err(self.error_return(e, e, t.as_bytes())));
            }
            k => {
                let t = format!("{}(): unknown data type {k}", form.who);
                let e = codes::BAD_PARM;
                return Ok(Err(self.error_return(e, e, t.as_bytes())));
            }
        };
        h.set_short(at::DATATYPE, dt);
        h.set_short(at::BITPIX, bits);
        if !form.pair && m.intent == INTENT_WARPMAP {
            h.set_short(at::INTENT_CODE, INTENT_DISPVECT);
            h.set_short(at::DIM, 5);
            h.set_short(at::DIM + 8, 1);
            h.set_short(at::DIM + 10, m.nframes as i16);
            let d: Vec<String> = (0..8).map(|i| h.dim(i).to_string()).collect();
            self.put_out(
                format!(
                    "[INFO] niiWrite(): MGZ_INTENT_WARPMAP => NIFTI_INTENT_DISPVECT, intent_code = 1006, dimensions = {{{}}}\n",
                    d.join(", ")
                )
                .as_bytes(),
            );
            if m.warp_field_format != DISPLACEMENTS_RAS {
                // (the conversion follows the header: nothing between them looks at the frames)
                let from = m.warp_field_format;
                self.put_out(
                    format!(
                        "[INFO] niiWrite(): convert displacement from {from} to {DISPLACEMENTS_RAS}\n"
                    )
                    .as_bytes(),
                );
            }
        }
        h.0[at::XYZT_UNITS] = 10;
        h.set(at::DESCRIP, DESCRIPTION);
        h.set_float(at::VOX_OFFSET, if form.pair { 0.0 } else { 352.0 });
        // the two forms
        let rows = [0, 1, 2].map(|i| [g.x[i], g.y[i], g.z[i]]);
        let (q, sign) = quaternion(rows);
        if sign.is_none() {
            self.put_out(b"WARNING: bad orientation matrix (determinant = 0) in nifti1 file ...\n ... continuing.\n");
        }
        h.set_float(at::PIXDIM, sign.unwrap_or(-100_000.0));
        let v = self.vox2ras_scanner(g, 0, false)?;
        h.set_short(at::QFORM_CODE, 1);
        h.set_short(at::SFORM_CODE, 1);
        for (r, &q) in q.iter().enumerate() {
            h.set_float(at::QUATERN_B + 4 * r, q);
            h.set_float(at::QOFFSET_X + 4 * r, v.at(r as i32 + 1, 4));
            for c in 0..4 {
                let to = at::SROW_X + 16 * r + 4 * c;
                h.set_float(to, v.at(r as i32 + 1, c as i32 + 1));
            }
        }
        h.set(at::MAGIC, if form.pair { b"ni1\0" } else { b"n+1\0" });
        Ok(Ok(h))
    }

    // ---- the voxels ----------------------------------------------------------------------------

    /// Bytes to the file: whether all were taken.
    fn nii_put(&mut self, fp: &mut ZnzFile, b: &[u8]) -> bool {
        let (n, e) = fp.write(b, 1, b.len());
        if let Some(e) = e {
            self.errno = e;
        }
        n.max(0) as usize == b.len()
    }

    /// The file's close (FS-448, FS-452): 0, or by default an error when what was written did not
    /// all reach the file.
    fn nii_close(&mut self, form: Form, fp: ZnzFile, what: &str, name: &[u8]) -> i32 {
        let mut failed = fp.failed();
        if let Err(e) = fp.close() {
            failed = true;
            if e != 0 {
                self.errno = e;
            }
        }
        if !failed {
            return 0;
        }
        if self.mode().reproduce() {
            self.note(
                form.close,
                "the file could not be written in full, the status 0 as in FreeSurfer",
            );
            return 0;
        }
        self.note(
            form.close,
            "the file could not be written in full: an error (FreeSurfer: the status 0)",
        );
        self.nii_write_failed(form, what, name)
    }

    /// The voxels as the volume stores them, then the close: the status.
    fn nii_write_voxels(
        &mut self,
        form: Form,
        m: &Mri,
        mut fp: ZnzFile,
        name: &[u8],
    ) -> Result<i32, Stop> {
        let g = &m.geom;
        let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
        let slices = d * m.nframes.max(0) as usize;
        if h > 0 && slices > 0 {
            if !m.has_voxels() {
                self.no_voxels(form.who)?;
            }
            let voxels = m.voxels.as_deref().unwrap_or_default();
            let stored = w * crate::mri::sizeof(m.kind) as usize;
            let long = m.kind == types::LONG;
            let row = if long { w * 4 } else { stored };
            let own = self.mode().reproduce();
            if long {
                self.note(
                    &FS_447,
                    if own {
                        "64-bit voxels: the first half of each row's bytes written, as in FreeSurfer"
                    } else {
                        "64-bit voxels written as 32-bit numbers, clamped to their range (FreeSurfer: the first half of each row's bytes)"
                    },
                );
            }
            let mut narrowed = vec![0u8; if long { row * h } else { 0 }];
            if !long && row > 0 {
                let from = &voxels[..slices * stored * h];
                let fill = |at: u64, to: &mut [u8]| {
                    to.copy_from_slice(&from[at as usize..][..to.len()]);
                };
                match fp.write_volume(from.len() as u64, &fill) {
                    None => {}
                    Some(Ok(())) => return Ok(self.nii_close(form, fp, "writing data to", name)),
                    Some(Err(e)) => {
                        self.errno = e;
                        let _ = fp.close();
                        return Ok(self.nii_write_failed(form, "writing data to", name));
                    }
                }
            }
            // a row at a time where a full disk's answer depends on it (a compressed file)
            let plain = matches!(fp, ZnzFile::Plain(_));
            for k in 0..slices {
                let from = &voxels[k * stored * h..(k + 1) * stored * h];
                let from = if long && row > 0 {
                    for (to, b) in narrowed
                        .chunks_exact_mut(row)
                        .zip(from.chunks_exact(stored))
                    {
                        if own {
                            to.copy_from_slice(&b[..row]);
                            continue;
                        }
                        for (o, v) in to
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                            .zip(b.as_chunks::<8>().0)
                        {
                            let v = i64::from_le_bytes(*v);
                            let v = v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                            *o = v.to_le_bytes();
                        }
                    }
                    &narrowed[..]
                } else {
                    from
                };
                let piece = if plain { from.len() } else { row };
                for r in from.chunks(piece.max(1)) {
                    if !self.nii_put(&mut fp, r) {
                        let _ = fp.close();
                        return Ok(self.nii_write_failed(form, "writing data to", name));
                    }
                }
            }
        }
        Ok(self.nii_close(form, fp, "writing data to", name))
    }
}
