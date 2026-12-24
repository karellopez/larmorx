// SPDX-License-Identifier: Apache-2.0
//! The tags of an `.mgz` and of FreeSurfer's NIfTI header extension (`FStagsIO`, §14 to §17) and
//! a volume geometry's stored form (§15): the lengths, the writers and the readers, with their
//! diagnostic prints (`DIAG_INFO`), §17.1's memory for the numbers the file cuts and the defects
//! FS-177 to FS-186 and FS-193 as D13 switches.

use larmorx_core::defects::{FS_167, FS_178, FS_181, FS_183, FS_184, FS_185, FS_186, FS_193};

use super::ctabbin::Stream;
use super::slots::Slots;
use super::tags::{MATRIX_TAG_BYTES, Src, tag};
use super::znz::ZnzFile;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::mri::ctab::ColorTable;
use crate::mri::geom::{DIAG_INFO, VolGeom};
use crate::process::{Process, Stop};

/// The size of a name field (`STRLEN`).
pub const STRLEN: usize = 1024;
/// The bytes of a frame structure, which an `.mgz`'s frame tag counts ten times per frame (§14).
pub const FRAME_STRUCT_BYTES: i64 = 1288;

/// A name field of 1,024 bytes holding a C string; the bytes after its NUL are what an earlier,
/// longer name left there (§10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameField(pub Vec<u8>);

impl Default for NameField {
    fn default() -> NameField {
        NameField(vec![0; STRLEN])
    }
}

impl NameField {
    /// A field of zeros holding `name` (to its NUL, at most 1,023 bytes).
    pub fn of(name: &[u8]) -> NameField {
        let mut f = NameField::default();
        f.strcpy(name);
        f
    }

    /// A field's 1,024 bytes as given (fewer: zeros after them).
    pub fn from_bytes(b: &[u8]) -> NameField {
        let mut f = NameField::default();
        let n = b.len().min(STRLEN);
        f.0[..n].copy_from_slice(&b[..n]);
        f
    }

    /// C's `strcpy` into the field: the name (to its NUL, at most 1,023 bytes) and its NUL; the
    /// bytes after them left.
    pub fn strcpy(&mut self, name: &[u8]) {
        let end = name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(name.len())
            .min(STRLEN - 1);
        self.0[..end].copy_from_slice(&name[..end]);
        self.0[end] = 0;
    }

    /// The C string the field holds (at most 1,024 bytes, to its NUL).
    pub fn cstr(&self) -> &[u8] {
        &self.0[..self.0.iter().position(|&b| b == 0).unwrap_or(STRLEN)]
    }
}

/// A volume geometry as stored (§10, §15): `valid`, the extent, the voxel sizes, the direction
/// cosines, the centre, the shears and the 1,024-byte name field.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredGeom {
    pub valid: i32,
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub xsize: f32,
    pub ysize: f32,
    pub zsize: f32,
    pub x: [f32; 3],
    pub y: [f32; 3],
    pub z: [f32; 3],
    pub c: [f32; 3],
    pub s: [f32; 3],
    pub name: NameField,
}

impl Default for StoredGeom {
    fn default() -> StoredGeom {
        StoredGeom::from_vol_geom(&VolGeom::default())
    }
}

impl StoredGeom {
    /// A copy of a geometry (§10: a zeroed name field holding its name).
    pub fn from_vol_geom(g: &VolGeom) -> StoredGeom {
        StoredGeom {
            valid: g.valid,
            width: g.width,
            height: g.height,
            depth: g.depth,
            xsize: g.xsize,
            ysize: g.ysize,
            zsize: g.zsize,
            x: g.x,
            y: g.y,
            z: g.z,
            c: g.c,
            s: g.s,
            name: NameField::of(&g.fname),
        }
    }

    /// The geometry (its name to the field's NUL, at most 1,023 bytes).
    pub fn to_vol_geom(&self) -> VolGeom {
        let n = self.name.cstr();
        VolGeom {
            valid: self.valid,
            width: self.width,
            height: self.height,
            depth: self.depth,
            xsize: self.xsize,
            ysize: self.ysize,
            zsize: self.zsize,
            x: self.x,
            y: self.y,
            z: self.z,
            c: self.c,
            s: self.s,
            fname: n[..n.len().min(STRLEN - 1)].to_vec(),
            ..VolGeom::default()
        }
    }

    /// A whole geometry's copy: its fields, a zeroed name field holding its name.
    pub fn copy(&self) -> StoredGeom {
        StoredGeom {
            name: NameField::of(self.name.cstr()),
            ..self.clone()
        }
    }

    /// A geometry copied onto this one as C++ assigns one: every field, the name as a C string (the bytes after its
    /// NUL stay what they were).
    pub fn assign(&mut self, g: &StoredGeom) {
        let mut name = std::mem::take(&mut self.name);
        name.strcpy(g.name.cstr());
        *self = StoredGeom { name, ..g.clone() };
    }

    /// A volume's geometry copied onto this one (`getVolGeom`), marked `valid`: every field but the shears, the name
    /// as [`StoredGeom::assign`] copies it.
    pub fn take(&mut self, g: &VolGeom, valid: i32) {
        let mut name = std::mem::take(&mut self.name);
        name.strcpy(&g.fname);
        *self = StoredGeom {
            valid,
            s: self.s,
            name,
            ..StoredGeom::from_vol_geom(g)
        };
    }

    /// The fifteen floats in their stored order (voxel sizes, cosines, centre).
    fn floats(&self) -> [f32; 15] {
        let mut f = [0f32; 15];
        f[..3].copy_from_slice(&[self.xsize, self.ysize, self.zsize]);
        f[3..6].copy_from_slice(&self.x);
        f[6..9].copy_from_slice(&self.y);
        f[9..12].copy_from_slice(&self.z);
        f[12..15].copy_from_slice(&self.c);
        f
    }

    fn set_floats(&mut self, f: &[f32; 15]) {
        self.xsize = f[0];
        self.ysize = f[1];
        self.zsize = f[2];
        self.x.copy_from_slice(&f[3..6]);
        self.y.copy_from_slice(&f[6..9]);
        self.z.copy_from_slice(&f[9..12]);
        self.c.copy_from_slice(&f[12..15]);
    }
}

/// A frame of a volume's frames (§10; tag 42): all fields 0 and a 4 x 4 matrix of zeros when
/// made.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredFrame {
    pub kind: i32,
    pub te: f32,
    pub tr: f32,
    pub flip: f32,
    pub ti: f32,
    pub td: f32,
    pub tm: f64,
    pub sequence_type: i32,
    pub echo_spacing: f32,
    pub echo_train_len: f32,
    pub read_dir: [f32; 3],
    pub pe_dir: [f32; 3],
    pub slice_dir: [f32; 3],
    pub label: i32,
    pub name: NameField,
    pub dof: i32,
    pub m_ras2vox: Option<Matrix>,
    pub thresh: f32,
    pub units: i32,
    /// DX, DY, DZ, DR, DP, DS and the b-value.
    pub d: [f64; 7],
    pub ramp: [i64; 4],
    pub flat: [i64; 4],
    pub amp: [f64; 4],
}

impl Default for StoredFrame {
    fn default() -> StoredFrame {
        StoredFrame {
            kind: 0,
            te: 0.0,
            tr: 0.0,
            flip: 0.0,
            ti: 0.0,
            td: 0.0,
            tm: 0.0,
            sequence_type: 0,
            echo_spacing: 0.0,
            echo_train_len: 0.0,
            read_dir: [0.0; 3],
            pe_dir: [0.0; 3],
            slice_dir: [0.0; 3],
            label: 0,
            name: NameField::default(),
            dof: 0,
            m_ras2vox: Some(Matrix::zeros(4, 4, MATRIX_REAL)),
            thresh: 0.0,
            units: 0,
            d: [0.0; 7],
            ramp: [0; 4],
            flat: [0; 4],
            amp: [0.0; 4],
        }
    }
}

/// The scan parameters of a volume (tag 45): TE, TI, the flip angle, the field strength and the
/// phase-encoding direction.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScanParams {
    pub te: f32,
    pub ti: f32,
    pub flip_angle: f64,
    pub field_strength: f32,
    pub pedir: Option<Vec<u8>>,
}

/// `FStagsIO(fp, niftiheaderext)`: one znz file and its form.
pub struct FsTags<'a> {
    pub fp: &'a mut ZnzFile,
    pub nifti: bool,
}

/// A double stored as a float (§10): C's conversion; a NaN keeps its sign and the top 23 bits of
/// its payload, its quiet bit set.
pub fn double_to_float(d: f64) -> f32 {
    if d.is_nan() {
        let b = d.to_bits();
        let sign = ((b >> 63) as u32) << 31;
        let payload = ((b >> 29) & 0x7f_ffff) as u32;
        return f32::from_bits(sign | 0x7fc0_0000 | payload);
    }
    d as f32
}

// ---- §14: the lengths -----------------------------------------------------------------------------

/// Whether a tag has its 64-bit length field (§14): every tag in the extension; in an `.mgz` all
/// but 1, 10, 11 and 12.
pub fn has_length(t: i32, nifti: bool) -> bool {
    nifti
        || !matches!(
            t,
            tag::OLD_COLORTABLE | tag::GCAMORPH_GEOM | tag::GCAMORPH_TYPE | tag::GCAMORPH_LABELS
        )
}

/// The tag's own bytes with `addtaglength`: the tag number and, when it has one, the length.
fn add_len(t: i32, nifti: bool, add: bool) -> i64 {
    if !add {
        0
    } else if has_length(t, nifti) {
        12
    } else {
        4
    }
}

/// The binary colour table's length (§13's layout: version 2's, else version 1's).
pub fn colortable_len(ct: &ColorTable) -> i64 {
    let name = |b: &[u8]| 4 + b.iter().position(|&x| x == 0).unwrap_or(b.len()) as i64 + 1;
    let ents = ct.entries.iter().flatten();
    if ct.version == 2 {
        4 + 4 + name(&ct.fname) + 4 + ents.map(|e| 4 + name(&e.name) + 16).sum::<i64>()
    } else {
        4 + name(&ct.fname) + ents.map(|e| name(&e.name) + 16).sum::<i64>()
    }
}

impl Process {
    /// `getlen_tag(tag, len, niftiheaderext, addtaglength)`.
    pub fn getlen_tag(&mut self, t: i32, len: i64, nifti: bool, add: bool) -> i64 {
        len.wrapping_add(add_len(t, nifti, add))
    }

    /// `getlen_matrix`: 1,600 (`.mgz`) or 64 (extension).
    pub fn getlen_matrix(&mut self, nifti: bool, add: bool) -> i64 {
        (if nifti { 64 } else { MATRIX_TAG_BYTES as i64 }) + add_len(tag::MGH_XFORM, nifti, add)
    }

    /// `getlen_old_colortable`: the binary form (§13).
    pub fn getlen_old_colortable(
        &mut self,
        ct: Option<&ColorTable>,
        nifti: bool,
        add: bool,
    ) -> i64 {
        ct.map_or(0, colortable_len) + add_len(tag::OLD_COLORTABLE, nifti, add)
    }

    /// `getlen_mri_frames`: `10 x nframes x 1,288` (`.mgz`) or `1,032 x nframes`.
    pub fn getlen_mri_frames(&mut self, nframes: i32, nifti: bool, add: bool) -> i64 {
        let n = i64::from(nframes);
        let d = if nifti {
            1032 * n
        } else {
            10 * n * FRAME_STRUCT_BYTES
        };
        d + add_len(tag::MRI_FRAME, nifti, add)
    }

    /// `getlen_gcamorph_geom(source, target, ...)`: `2 x 588` (`.mgz`) or 160 and the two names'
    /// lengths, 24 more with shears. FS-193: the extension's names counted as stored (512 bytes
    /// at most) by default, whole with `reproduce`.
    pub fn getlen_gcamorph_geom(
        &mut self,
        src: &[u8],
        trg: &[u8],
        nifti: bool,
        add: bool,
        shearless: bool,
    ) -> i64 {
        // the tag's own bytes counted as tag 10's (no length in an `.mgz`), shears or not
        // (observed: 1,204 with `addtaglength` and shears in an `.mgz`)
        let t = tag::GCAMORPH_GEOM;
        let sh = if shearless { 0 } else { 24 };
        let d = if nifti {
            let whole = |b: &[u8]| b.iter().position(|&x| x == 0).unwrap_or(b.len()) as i64;
            let (a, b) = (whole(src), whole(trg));
            let (sa, sb) = (a.min(512), b.min(512));
            let names = if (a, b) != (sa, sb) {
                if self.mode().reproduce() {
                    self.note(
                        &FS_193,
                        format!("the geometry tag's length counts the names whole ({a} and {b} bytes), not as stored"),
                    );
                    a + b
                } else {
                    self.note(
                        &FS_193,
                        format!("the geometry tag's length counts the names as stored ({sa} and {sb} bytes; FreeSurfer: {a} and {b})"),
                    );
                    sa + sb
                }
            } else {
                a + b
            };
            160 + names
        } else {
            2 * 588
        };
        d + sh + add_len(t, nifti, add)
    }

    /// `getlen_gcamorph_meta`: 12.
    pub fn getlen_gcamorph_meta(&mut self, add: bool) -> i64 {
        12 + add_len(tag::GCAMORPH_META, true, add)
    }

    /// `getlen_gcamorph_labels(x, y, z, len, ...)`: `x y z len`. FS-184: exact by default,
    /// wrapped at 2^31 (32-bit arithmetic) with `reproduce`.
    pub fn getlen_gcamorph_labels(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        len: i32,
        nifti: bool,
        add: bool,
    ) -> i64 {
        let exact = i64::from(x) * i64::from(y) * i64::from(z) * i64::from(len);
        let wrapped = i64::from(x.wrapping_mul(y).wrapping_mul(z).wrapping_mul(len));
        let d = if exact != wrapped {
            if self.mode().reproduce() {
                self.note(
                    &FS_184,
                    format!("the labels' length {exact} wrapped at 2^31 to {wrapped}"),
                );
                wrapped
            } else {
                self.note(
                    &FS_184,
                    format!("the labels' length {exact} exact (FreeSurfer wraps it to {wrapped})"),
                );
                exact
            }
        } else {
            exact
        };
        d + add_len(tag::GCAMORPH_LABELS, nifti, add)
    }

    /// `getlen_dof`: 4.
    pub fn getlen_dof(&mut self, add: bool) -> i64 {
        4 + add_len(tag::DOF, true, add)
    }

    /// `getlen_scan_parameters`: 20 and the direction's length + 1 (7, `UNKNOWN`, without one).
    pub fn getlen_scan_parameters(&mut self, pedir: Option<&[u8]>, add: bool) -> i64 {
        let p = match pedir {
            Some(p) => p.iter().position(|&x| x == 0).unwrap_or(p.len()) as i64 + 1,
            None => 7,
        };
        20 + p + add_len(tag::SCAN_PARAMETERS, true, add)
    }

    /// `getlen_ras_xform`: 48.
    pub fn getlen_ras_xform(&mut self, add: bool) -> i64 {
        48 + add_len(tag::RAS_XFORM, true, add)
    }

    /// `getlen_ras_xform_extra`: 36.
    pub fn getlen_ras_xform_extra(&mut self, add: bool) -> i64 {
        36 + add_len(tag::RAS_XFORM_EXTRA, true, add)
    }

    /// `getlen_endtag`: 1.
    pub fn getlen_endtag(&mut self, add: bool) -> i64 {
        1 + add_len(tag::END_NIIHDREXTENSION, true, add)
    }

    // ---- §15: a geometry's stored form ---------------------------------------------------------

    /// `VOL_GEOM::write(fp, niftiheaderext, shearless)`.
    pub fn vg_write(&mut self, fp: &mut ZnzFile, g: &StoredGeom, nifti: bool, shearless: bool) {
        for v in [g.valid, g.width, g.height, g.depth] {
            self.znzwrite_int(v, fp);
        }
        for f in g.floats() {
            self.znzwrite_float(f, fp);
        }
        if !shearless {
            for f in g.s {
                self.znzwrite_float(f, fp);
            }
        }
        if nifti {
            let n = g.name.cstr();
            let n = &n[..n.len().min(512)];
            self.znzwrite_int(n.len() as i32, fp);
            if !n.is_empty() {
                self.zput_bytes(fp, n);
            }
        } else {
            self.zput_bytes(fp, &g.name.0[..512]);
        }
    }

    fn zput_bytes(&mut self, fp: &mut ZnzFile, b: &[u8]) {
        let (_, e) = fp.write(b, 1, b.len());
        if let Some(e) = e {
            self.errno = e;
        }
    }

    /// Up to `n` bytes into `out`'s start: the count read.
    fn zget_bytes(&mut self, fp: &mut ZnzFile, out: &mut [u8]) -> usize {
        let n = out.len();
        let (_, got, e) = fp.read_copied(out, 1, n);
        if let Some(e) = e {
            self.errno = e;
        }
        got
    }

    /// `VOL_GEOM::read(fp, niftiheaderext, shearless)` into `g` (one run of §17.1). FS-185: an
    /// extension name length beyond 1 MiB noted (its rest skipped in pieces); FS-186: by default
    /// a NUL after the name's bytes where FreeSurfer's name runs on.
    pub fn vg_read(&mut self, fp: &mut ZnzFile, g: &mut StoredGeom, nifti: bool, shearless: bool) {
        let mut s = Slots::new();
        self.vg_read_in(fp, g, nifti, shearless, &mut s);
    }

    pub(crate) fn vg_read_in(
        &mut self,
        fp: &mut ZnzFile,
        g: &mut StoredGeom,
        nifti: bool,
        shearless: bool,
        s: &mut Slots,
    ) {
        g.valid = self.znzread_int_in(fp, s, &FS_167);
        g.width = self.znzread_int_in(fp, s, &FS_167);
        g.height = self.znzread_int_in(fp, s, &FS_167);
        g.depth = self.znzread_int_in(fp, s, &FS_167);
        let mut f = [0f32; 15];
        for v in &mut f {
            *v = self.znzread_float_in(fp, s, &FS_167);
        }
        g.set_floats(&f);
        if !shearless {
            for k in 0..3 {
                g.s[k] = self.znzread_float_in(fp, s, &FS_167);
            }
        }
        let got = if nifti {
            let len = self.znzread_int_in(fp, s, &FS_167);
            s.forget();
            if len > 0 {
                let m = (len as usize).min(512);
                let mut b = vec![0u8; m];
                let got = self.zget_bytes(fp, &mut b);
                g.name.0[..got].copy_from_slice(&b[..got]);
                if len > 512 {
                    if len > 1 << 20 {
                        self.note(
                            &FS_185,
                            format!("a name length of {len}: its bytes past 512 skipped in pieces (FreeSurfer crashes beyond about 8 MiB)"),
                        );
                    }
                    self.skip_bytes(Src::Znz(fp), len as u64 - 512);
                }
                got
            } else {
                0
            }
        } else {
            g.name.0[..512].fill(0);
            self.zget_bytes(fp, &mut g.name.0[..512])
        };
        let given = &g.name.0[..got];
        if !given.contains(&0) && got < STRLEN && g.name.0[got] != 0 {
            if self.mode().reproduce() {
                self.note(
                    &FS_186,
                    format!(
                        "a name of {got} bytes read not ended: the earlier name's rest after it"
                    ),
                );
            } else {
                self.note(
                    &FS_186,
                    format!("a name of {got} bytes read ended after them (FreeSurfer keeps the earlier name's rest)"),
                );
                g.name.0[got] = 0;
            }
        }
    }

    // ---- §16: the writers ----------------------------------------------------------------------

    /// The diagnostic line of a writer (`DIAG_INFO`).
    fn fst_line(&mut self, name: &str, t: i32, start: i64, end: i64, data: Option<i64>) {
        if self.gdiag & DIAG_INFO == 0 {
            return;
        }
        let mut s = format!(
            "[DEBUG] FStagsIO::{name}() TAG = {t:<4}, dlen = {:<6} ({start:<6} - {end:<6})",
            end - start
        );
        if let Some(d) = data {
            s.push_str(&format!(" ({d:<6})"));
        }
        s.push('\n');
        self.put_out(s.as_bytes());
    }

    /// The tag number and, when the tag has one, its length.
    fn fst_head(&mut self, io: &mut FsTags<'_>, t: i32, len: i64) {
        self.znzwrite_int(t, io.fp);
        if has_length(t, io.nifti) {
            self.znzwrite_long(len, io.fp);
        }
    }

    /// `write_tag(tag, data, dlen)`: the tag, its length, `dlen` bytes of data; 0.
    pub fn fst_write_tag(&mut self, io: &mut FsTags<'_>, t: i32, data: &[u8], dlen: i64) -> i32 {
        let start = io.fp.tell();
        let len = self.getlen_tag(t, dlen, io.nifti, false);
        self.fst_head(io, t, len);
        let n = (dlen.max(0) as usize).min(data.len());
        self.zput_bytes(io.fp, &data[..n]);
        let end = io.fp.tell();
        self.fst_line("write_tag", t, start, end, Some(dlen));
        0
    }

    /// `write_matrix(M, tag)`: an `.mgz`'s 1,600-byte text through `write_tag`, the extension's 16
    /// floats (the tag and length only when `tag` > 0); 0.
    pub fn fst_write_matrix(&mut self, io: &mut FsTags<'_>, m: &Matrix, t: i32) -> i32 {
        if self.gdiag & DIAG_INFO != 0 {
            self.put_out(b"[DEBUG] FStagsIO::write_matrix()\n");
            self.matrix_print(Some(false), Some(m), 5);
        }
        if !io.nifti {
            let b = self.matrix_tag_bytes(m);
            if self.gdiag & DIAG_INFO != 0 {
                self.put_out(
                    format!(
                        "[DEBUG] FStagsIO::write_matrix() TAG = {t:<4}, len = {:<6}\n",
                        1600
                    )
                    .as_bytes(),
                );
                let mut l = b"[DEBUG] FStagsIO::write_matrix() ".to_vec();
                l.extend_from_slice(&b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]);
                l.push(b'\n');
                self.put_out(&l);
            }
            return self.fst_write_tag(io, t, &b, MATRIX_TAG_BYTES as i64);
        }
        let start = io.fp.tell();
        if t > 0 {
            self.fst_head(io, t, 64);
        }
        let mut outside = false;
        for r in 1..=4 {
            for c in 1..=4 {
                let v = if r <= m.rows && c <= m.cols {
                    m.at(r, c)
                } else {
                    outside = true;
                    0.0
                };
                self.znzwrite_float(v, io.fp);
            }
        }
        if outside {
            self.note(
                &FS_181,
                format!("a {} x {} matrix written as a 4 x 4 with 0 outside it (FreeSurfer reads beyond it)", m.rows, m.cols),
            );
        }
        let end = io.fp.tell();
        self.fst_line("__write_matrix_niftiheaderext", t, start, end, None);
        0
    }

    /// `write_old_colortable(ct)`: tag 1 (its length in the extension), the binary table (§13's
    /// znz writer; its result not checked); 0.
    pub fn fst_write_old_colortable(
        &mut self,
        io: &mut FsTags<'_>,
        ct: Option<&ColorTable>,
    ) -> i32 {
        let start = io.fp.tell();
        let len = self.getlen_old_colortable(ct, io.nifti, false);
        self.fst_head(io, tag::OLD_COLORTABLE, len);
        self.ctab_write_into_binary(ct, Some(Stream::Znz(io.fp)));
        let end = io.fp.tell();
        self.fst_line(
            "write_old_colortable",
            tag::OLD_COLORTABLE,
            start,
            end,
            None,
        );
        0
    }

    /// `write_mri_frames(mri)`: tag 42, its length (§14), each frame (§16), then zeros up to the
    /// length (`.mgz`); 0.
    pub fn fst_write_mri_frames(&mut self, io: &mut FsTags<'_>, frames: &[StoredFrame]) -> i32 {
        let start = io.fp.tell();
        let len = self.getlen_mri_frames(frames.len() as i32, io.nifti, false);
        self.fst_head(io, tag::MRI_FRAME, len);
        let data_start = io.fp.tell();
        for f in frames {
            if io.nifti {
                self.znzwrite_int(f.label, io.fp);
                self.zput_bytes(io.fp, &f.name.0);
                self.znzwrite_float(f.thresh, io.fp);
                continue;
            }
            self.znzwrite_int(f.kind, io.fp);
            for v in [f.te, f.tr, f.flip, f.ti, f.td, double_to_float(f.tm)] {
                self.znzwrite_float(v, io.fp);
            }
            self.znzwrite_int(f.sequence_type, io.fp);
            self.znzwrite_float(f.echo_spacing, io.fp);
            self.znzwrite_float(f.echo_train_len, io.fp);
            for v in f.read_dir.iter().chain(&f.pe_dir).chain(&f.slice_dir) {
                self.znzwrite_float(*v, io.fp);
            }
            self.znzwrite_int(f.label, io.fp);
            self.zput_bytes(io.fp, &f.name.0);
            self.znzwrite_int(f.dof, io.fp);
            let zero = Matrix::zeros(4, 4, MATRIX_REAL);
            let m = match &f.m_ras2vox {
                Some(m) if m.rows > 0 => m,
                _ => &zero,
            };
            self.fst_write_matrix(io, m, 0);
            self.znzwrite_float(f.thresh, io.fp);
            self.znzwrite_int(f.units, io.fp);
            if f.kind == 1 {
                for v in f.d.iter().chain(std::iter::once(&f.tm)) {
                    self.znzwrite_double(*v, io.fp);
                }
                for k in 0..4 {
                    self.znzwrite_long(f.ramp[k], io.fp);
                    self.znzwrite_long(f.flat[k], io.fp);
                    self.znzwrite_double(f.amp[k], io.fp);
                }
            }
        }
        if !io.nifti {
            let written = io.fp.tell() - data_start;
            let pad = (len - written).max(0) as usize;
            self.zput_bytes(io.fp, &vec![0u8; pad]);
        }
        let end = io.fp.tell();
        let name = if io.nifti {
            "__write_mri_frames_niftiheaderext"
        } else {
            "write_mri_frames"
        };
        self.fst_line(name, tag::MRI_FRAME, start, end, None);
        0
    }

    /// `write_gcamorph_geom(source, target, shearless)`: tag 10 (shearless; no length in an
    /// `.mgz`) or 15, then copies of the two geometries (made shearless first when `shearless`)
    /// in §15's form; 0.
    pub fn fst_write_gcamorph_geom(
        &mut self,
        io: &mut FsTags<'_>,
        src: &StoredGeom,
        trg: &StoredGeom,
        shearless: bool,
    ) -> Result<i32, Stop> {
        let start = io.fp.tell();
        let t = if shearless {
            tag::GCAMORPH_GEOM
        } else {
            tag::GCAMORPH_GEOM_PLUSSHEAR
        };
        let len =
            self.getlen_gcamorph_geom(src.name.cstr(), trg.name.cstr(), io.nifti, false, shearless);
        self.fst_head(io, t, len);
        let mut copies = Vec::with_capacity(2);
        for g in [src, trg] {
            let mut c = g.copy();
            if shearless {
                let mut vg = c.to_vol_geom();
                self.shearless_components(&mut vg)?;
                let name = std::mem::take(&mut c.name);
                c = StoredGeom::from_vol_geom(&vg);
                c.name = name;
            }
            self.vg_write(io.fp, &c, io.nifti, shearless);
            copies.push(c);
        }
        let end = io.fp.tell();
        if self.gdiag & DIAG_INFO != 0 {
            self.vg_print(&src.to_vol_geom(), false);
            self.vg_print(&trg.to_vol_geom(), false);
            self.fst_line("write_gcamorph_geom", t, start, end, None);
            for c in &copies {
                self.vg_print(&c.to_vol_geom(), false);
            }
        }
        Ok(0)
    }

    /// `write_gcamorph_meta(format, spacing, k)`: two 32-bit numbers and `k` as a float; 0.
    pub fn fst_write_gcamorph_meta(
        &mut self,
        io: &mut FsTags<'_>,
        format: i32,
        spacing: i32,
        k: f64,
    ) -> i32 {
        let start = io.fp.tell();
        let len = self.getlen_gcamorph_meta(false);
        self.fst_head(io, tag::GCAMORPH_META, len);
        self.znzwrite_int(format, io.fp);
        self.znzwrite_int(spacing, io.fp);
        self.znzwrite_float(double_to_float(k), io.fp);
        let end = io.fp.tell();
        self.fst_line("write_gcamorph_meta", tag::GCAMORPH_META, start, end, None);
        0
    }

    /// `write_gcamorph_labels(x, y, z, labels)`: the labels with `z` fastest; 0.
    pub fn fst_write_gcamorph_labels(
        &mut self,
        io: &mut FsTags<'_>,
        x: i32,
        y: i32,
        z: i32,
        labels: &[i32],
    ) -> i32 {
        let start = io.fp.tell();
        let len = self.getlen_gcamorph_labels(x, y, z, 4, io.nifti, false);
        self.fst_head(io, tag::GCAMORPH_LABELS, len);
        for &l in labels {
            self.znzwrite_int(l, io.fp);
        }
        let end = io.fp.tell();
        self.fst_line(
            "write_gcamorph_labels",
            tag::GCAMORPH_LABELS,
            start,
            end,
            None,
        );
        0
    }

    /// `write_dof(d)`; 0.
    pub fn fst_write_dof(&mut self, io: &mut FsTags<'_>, d: i32) -> i32 {
        let start = io.fp.tell();
        let len = self.getlen_dof(false);
        self.fst_head(io, tag::DOF, len);
        self.znzwrite_int(d, io.fp);
        let end = io.fp.tell();
        self.fst_line("write_dof", tag::DOF, start, end, None);
        0
    }

    /// `write_scan_parameters(mri)`: TE and TI (floats), the flip angle (double), the field
    /// strength (float), the direction with its NUL (`UNKNOWN`, 7 bytes, without one, when there
    /// is none); 0.
    pub fn fst_write_scan_parameters(&mut self, io: &mut FsTags<'_>, p: &ScanParams) -> i32 {
        let start = io.fp.tell();
        let len = self.getlen_scan_parameters(p.pedir.as_deref(), false);
        self.fst_head(io, tag::SCAN_PARAMETERS, len);
        self.znzwrite_float(p.te, io.fp);
        self.znzwrite_float(p.ti, io.fp);
        self.znzwrite_double(p.flip_angle, io.fp);
        self.znzwrite_float(p.field_strength, io.fp);
        match &p.pedir {
            Some(d) => {
                let mut b = d[..d.iter().position(|&x| x == 0).unwrap_or(d.len())].to_vec();
                b.push(0);
                self.zput_bytes(io.fp, &b);
            }
            None => self.zput_bytes(io.fp, b"UNKNOWN"),
        }
        let end = io.fp.tell();
        self.fst_line(
            "write_scan_parameters",
            tag::SCAN_PARAMETERS,
            start,
            end,
            None,
        );
        0
    }

    /// `write_ras_xform(vg)`: the nine cosines and the centre; 0.
    pub fn fst_write_ras_xform(&mut self, io: &mut FsTags<'_>, g: &StoredGeom) -> i32 {
        if self.gdiag & DIAG_INFO != 0 {
            self.geom_print(
                &g.to_vol_geom(),
                Some(b"[DEBUG] FStagsIO::write_ras_xform() ras xform info:\n"),
            );
        }
        let start = io.fp.tell();
        let len = self.getlen_ras_xform(false);
        self.fst_head(io, tag::RAS_XFORM, len);
        for v in g.x.iter().chain(&g.y).chain(&g.z).chain(&g.c) {
            self.znzwrite_float(*v, io.fp);
        }
        let end = io.fp.tell();
        self.fst_line("write_ras_xform", tag::RAS_XFORM, start, end, None);
        0
    }

    /// `write_ras_xform_extra(vg)`: the shears, the extent and the voxel sizes; 0.
    pub fn fst_write_ras_xform_extra(&mut self, io: &mut FsTags<'_>, g: &StoredGeom) -> i32 {
        if self.gdiag & DIAG_INFO != 0 {
            self.geom_print(
                &g.to_vol_geom(),
                Some(b"[DEBUG] FStagsIO::write_ras_xform_extra() ras xform info:\n"),
            );
        }
        let start = io.fp.tell();
        let len = self.getlen_ras_xform_extra(false);
        self.fst_head(io, tag::RAS_XFORM_EXTRA, len);
        for v in g.s {
            self.znzwrite_float(v, io.fp);
        }
        for v in [g.width, g.height, g.depth] {
            self.znzwrite_int(v, io.fp);
        }
        for v in [g.xsize, g.ysize, g.zsize] {
            self.znzwrite_float(v, io.fp);
        }
        let end = io.fp.tell();
        self.fst_line(
            "write_ras_xform_extra",
            tag::RAS_XFORM_EXTRA,
            start,
            end,
            None,
        );
        0
    }

    /// `write_endtag()`: tag -1, length 1, `*`; 0.
    pub fn fst_write_endtag(&mut self, io: &mut FsTags<'_>) -> i32 {
        let start = io.fp.tell();
        let len = self.getlen_endtag(false);
        self.fst_head(io, tag::END_NIIHDREXTENSION, len);
        self.zput_bytes(io.fp, b"*");
        let end = io.fp.tell();
        self.fst_line("write_endtag", tag::END_NIIHDREXTENSION, start, end, None);
        0
    }

    // ---- §17: the readers ----------------------------------------------------------------------

    /// `read_tagid_len(&len, tagwithzerolen)`: as `znzTAGreadStart`; in the extension every tag
    /// has its 64-bit length.
    pub fn fst_read_tagid_len(
        &mut self,
        io: &mut FsTags<'_>,
        len: &mut i64,
        tagwithzerolen: i32,
    ) -> i32 {
        let mut s = Slots::new();
        self.znz_tag_read_start_in(io.fp, len, tagwithzerolen, io.nifti, &mut s)
    }

    /// `read_data(buf, len)`: `len` bytes into `buf` (those beyond it read and dropped); 0.
    pub fn fst_read_data(&mut self, io: &mut FsTags<'_>, buf: &mut [u8], len: i64) -> i32 {
        let want = len.max(0) as u64;
        let first = (want.min(buf.len() as u64)) as usize;
        let got = self.zget_bytes(io.fp, &mut buf[..first]);
        if got == first && want > first as u64 {
            self.skip_bytes(Src::Znz(io.fp), want - first as u64);
        }
        0
    }

    /// `read_matrix()`: the extension's 16 floats, or an `.mgz`'s 1,600 bytes of text scanned as
    /// `znzReadMatrix` scans them (FS-179, FS-180).
    pub fn fst_read_matrix(&mut self, io: &mut FsTags<'_>) -> Matrix {
        let m = if io.nifti {
            let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
            let mut s = Slots::new();
            for k in 0..16 {
                s.forget();
                let v = self.znzread_float_in(io.fp, &mut s, &FS_167);
                m.set(k / 4 + 1, k % 4 + 1, v);
            }
            m
        } else {
            let b = self.read_matrix_bytes(io.fp);
            self.scan_matrix_text(&b)
        };
        if self.gdiag & DIAG_INFO != 0 {
            self.put_out(b"[DEBUG] FStagsIO::read_matrix()\n");
            self.matrix_print(Some(false), Some(&m), 5);
        }
        m
    }

    /// `read_old_colortable()`: §13 on the znz file.
    pub fn fst_read_old_colortable(&mut self, io: &mut FsTags<'_>) -> Option<ColorTable> {
        self.ctab_read_from_binary(Some(Stream::Znz(io.fp)))
    }

    /// `read_mri_frames(mri, len)`: the frames in §16's form, then the rest of `len` skipped
    /// (FS-178: in pieces, never allocated); 0.
    pub fn fst_read_mri_frames(
        &mut self,
        io: &mut FsTags<'_>,
        frames: &mut [StoredFrame],
        len: i64,
    ) -> i32 {
        let start = io.fp.tell();
        let mut s = Slots::new();
        for f in frames.iter_mut() {
            if io.nifti {
                f.label = self.znzread_int_in(io.fp, &mut s, &FS_167);
                s.forget();
                self.zget_bytes(io.fp, &mut f.name.0);
                f.thresh = self.znzread_float_in(io.fp, &mut s, &FS_167);
                continue;
            }
            f.kind = self.znzread_int_in(io.fp, &mut s, &FS_167);
            f.te = self.znzread_float_in(io.fp, &mut s, &FS_167);
            f.tr = self.znzread_float_in(io.fp, &mut s, &FS_167);
            f.flip = self.znzread_float_in(io.fp, &mut s, &FS_167);
            f.ti = self.znzread_float_in(io.fp, &mut s, &FS_167);
            f.td = self.znzread_float_in(io.fp, &mut s, &FS_167);
            f.tm = f64::from(self.znzread_float_in(io.fp, &mut s, &FS_167));
            f.sequence_type = self.znzread_int_in(io.fp, &mut s, &FS_167);
            f.echo_spacing = self.znzread_float_in(io.fp, &mut s, &FS_167);
            f.echo_train_len = self.znzread_float_in(io.fp, &mut s, &FS_167);
            for k in 0..9 {
                let v = self.znzread_float_in(io.fp, &mut s, &FS_167);
                match k {
                    0..=2 => f.read_dir[k] = v,
                    3..=5 => f.pe_dir[k - 3] = v,
                    _ => f.slice_dir[k - 6] = v,
                }
            }
            f.label = self.znzread_int_in(io.fp, &mut s, &FS_167);
            s.forget();
            self.zget_bytes(io.fp, &mut f.name.0);
            f.dof = self.znzread_int_in(io.fp, &mut s, &FS_167);
            s.forget();
            let mut mlen = 0;
            let mt = self.fst_read_tagid_len(io, &mut mlen, 0);
            let m = self.fst_read_matrix(io);
            if self.gdiag & DIAG_INFO != 0 {
                self.put_out(
                    format!("[DEBUG] FStagsIO::read_mri_frame() TAG = {mt:<4}, len = {mlen:<6}\n")
                        .as_bytes(),
                );
                self.matrix_print(Some(false), Some(&m), 5);
            }
            f.m_ras2vox = Some(m);
            f.thresh = self.znzread_float_in(io.fp, &mut s, &FS_167);
            f.units = self.znzread_int_in(io.fp, &mut s, &FS_167);
            if f.kind == 1 {
                // the first double after the integers and floats: memory contents
                for k in 0..7 {
                    f.d[k] = self.znzread_double_in(io.fp, &mut s, &FS_167);
                }
                f.tm = self.znzread_double_in(io.fp, &mut s, &FS_167);
                for k in 0..4 {
                    f.ramp[k] = self.znzread_long_in(io.fp, &mut s, &FS_167);
                    f.flat[k] = self.znzread_long_in(io.fp, &mut s, &FS_167);
                    f.amp[k] = self.znzread_double_in(io.fp, &mut s, &FS_167);
                }
            }
        }
        let end = io.fp.tell();
        let read = end - start;
        let rest = len - read;
        // the line comes with a skip only (observed: none for an extension of exactly its frames)
        if rest > 0 && self.gdiag & DIAG_INFO != 0 {
            let name = if io.nifti {
                "__read_mri_frames_niftiheaderext()"
            } else {
                "read_mri_frames()"
            };
            self.put_out(
                format!(
                    "[DEBUG] {name} TAG = {:<4}, bytes_read = {read:<6} ({start:<6} - {end:<6}), skip extra bytes {rest}\n",
                    tag::MRI_FRAME
                )
                .as_bytes(),
            );
        }
        if rest > 0 {
            let (_, short) = self.skip_bytes(Src::Znz(io.fp), rest as u64);
            if short {
                self.note(
                    &FS_178,
                    format!("the frames' last {rest} bytes read as the file held them, without allocating them"),
                );
            }
        } else if rest < 0 {
            self.note(
                &FS_178,
                format!("the frames' length {len} is shorter than their {read} bytes: nothing more skipped (FreeSurfer cannot allocate the rest)"),
            );
        }
        0
    }

    /// `read_gcamorph_geom(source, target, shearless)`: §15 twice; 0.
    pub fn fst_read_gcamorph_geom(
        &mut self,
        io: &mut FsTags<'_>,
        src: &mut StoredGeom,
        trg: &mut StoredGeom,
        shearless: bool,
    ) -> i32 {
        let mut s = Slots::new();
        self.vg_read_in(io.fp, src, io.nifti, shearless, &mut s);
        s.forget();
        self.vg_read_in(io.fp, trg, io.nifti, shearless, &mut s);
        0
    }

    /// `read_gcamorph_meta(&format, &spacing, &k)`: two 32-bit numbers and a float (as a double);
    /// 0.
    pub fn fst_read_gcamorph_meta(&mut self, io: &mut FsTags<'_>) -> (i32, i32, i32, f64) {
        let mut s = Slots::new();
        let a = self.znzread_int_in(io.fp, &mut s, &FS_167);
        let b = self.znzread_int_in(io.fp, &mut s, &FS_167);
        let k = self.znzread_float_in(io.fp, &mut s, &FS_167);
        (0, a, b, f64::from(k))
    }

    /// `read_gcamorph_labels(x, y, z, labels)`: `x y z` labels, `z` fastest (one run); 0.
    pub fn fst_read_gcamorph_labels(&mut self, io: &mut FsTags<'_>, labels: &mut [i32]) -> i32 {
        let mut s = Slots::new();
        for l in labels.iter_mut() {
            *l = self.znzread_int_in(io.fp, &mut s, &FS_167);
        }
        0
    }

    /// `read_dof(&d)`; 0.
    pub fn fst_read_dof(&mut self, io: &mut FsTags<'_>) -> (i32, i32) {
        let mut s = Slots::new();
        (0, self.znzread_int_in(io.fp, &mut s, &FS_167))
    }

    /// `read_scan_parameters(mri, dlen)`: TE, TI, the flip angle, the field strength, the
    /// direction from the `dlen - 20` bytes that follow (a C string). FS-183: below 20 an empty
    /// direction, beyond what the file holds its bytes (both noted).
    pub fn fst_read_scan_parameters(
        &mut self,
        io: &mut FsTags<'_>,
        p: &mut ScanParams,
        dlen: i64,
    ) -> i32 {
        let mut s = Slots::new();
        p.te = self.znzread_float_in(io.fp, &mut s, &FS_167);
        p.ti = self.znzread_float_in(io.fp, &mut s, &FS_167);
        p.flip_angle = self.znzread_double_in(io.fp, &mut s, &FS_167);
        p.field_strength = self.znzread_float_in(io.fp, &mut s, &FS_167);
        let want = dlen - 20;
        if want < 0 {
            self.note(
                &FS_183,
                format!("a scan-parameter length of {dlen}: an empty direction (FreeSurfer crashes or overwrites its memory)"),
            );
            p.pedir = Some(Vec::new());
            if self.gdiag & DIAG_INFO != 0 {
                self.put_out(
                    format!("[DEBUG] read_scan_parameters(): bytesread=0, dlen={want}\n")
                        .as_bytes(),
                );
            }
            return 0;
        }
        let cap = (want as u64).min(1 << 20) as usize;
        let mut b = vec![0u8; cap];
        let got = self.zget_bytes(io.fp, &mut b);
        let mut read = got as i64;
        if got == cap && (want as u64) > cap as u64 {
            let (n, _) = self.skip_bytes(Src::Znz(io.fp), want as u64 - cap as u64);
            read += i64::from(n.max(0));
        }
        if read < want {
            self.note(
                &FS_183,
                format!("a scan-parameter length of {dlen}: the direction from the {read} bytes the file holds"),
            );
        }
        b.truncate(got);
        if self.gdiag & DIAG_INFO != 0 {
            self.put_out(
                format!("[DEBUG] read_scan_parameters(): bytesread={read}, dlen={want}\n")
                    .as_bytes(),
            );
        }
        let end = b.iter().position(|&x| x == 0).unwrap_or(b.len());
        b.truncate(end);
        p.pedir = Some(b);
        0
    }

    /// `read_ras_xform(vg)`: the nine cosines and the centre (one run); 0.
    pub fn fst_read_ras_xform(&mut self, io: &mut FsTags<'_>, g: &mut StoredGeom) -> i32 {
        let mut s = Slots::new();
        let mut v = [0f32; 12];
        for x in &mut v {
            *x = self.znzread_float_in(io.fp, &mut s, &FS_167);
        }
        g.x.copy_from_slice(&v[0..3]);
        g.y.copy_from_slice(&v[3..6]);
        g.z.copy_from_slice(&v[6..9]);
        g.c.copy_from_slice(&v[9..12]);
        if self.gdiag & DIAG_INFO != 0 {
            self.geom_print(
                &g.to_vol_geom(),
                Some(b"[DEBUG] FStagsIO::read_ras_xform(): from FS header extension:\n"),
            );
        }
        0
    }

    /// `read_ras_xform_extra(vg)`: the shears, the extent and the voxel sizes (one run); 0.
    pub fn fst_read_ras_xform_extra(&mut self, io: &mut FsTags<'_>, g: &mut StoredGeom) -> i32 {
        let mut s = Slots::new();
        for k in 0..3 {
            g.s[k] = self.znzread_float_in(io.fp, &mut s, &FS_167);
        }
        g.width = self.znzread_int_in(io.fp, &mut s, &FS_167);
        g.height = self.znzread_int_in(io.fp, &mut s, &FS_167);
        g.depth = self.znzread_int_in(io.fp, &mut s, &FS_167);
        g.xsize = self.znzread_float_in(io.fp, &mut s, &FS_167);
        g.ysize = self.znzread_float_in(io.fp, &mut s, &FS_167);
        g.zsize = self.znzread_float_in(io.fp, &mut s, &FS_167);
        if self.gdiag & DIAG_INFO != 0 {
            self.geom_print(
                &g.to_vol_geom(),
                Some(b"[DEBUG] FStagsIO::read_ras_xform_extra(): from FS header extension:\n"),
            );
        }
        0
    }

    /// `skip_tag(tag, len)`: §11's skip with `FStagsIO::skip_tag()`'s message; the count.
    pub fn fst_skip_tag(&mut self, io: &mut FsTags<'_>, t: i32, len: i64) -> Result<i32, Stop> {
        self.skip_len(
            Src::Znz(io.fp),
            "FStagsIO::skip_tag()",
            &format!("{t:<4}"),
            len,
        )
    }
}
