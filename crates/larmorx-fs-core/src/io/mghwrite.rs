// SPDX-License-Identifier: Apache-2.0
//! MGH and MGZ volumes written (§90, `mghWrite`) and the tags after their voxels (§91,
//! `MRITAGwrite`): the header, the voxels a slice at a time (each number's bytes turned round in one
//! buffer), the scan parameters and the tags. FS-58, FS-439 to FS-446.

use std::time::Instant;

use larmorx_core::cfmt;
use larmorx_core::defects::{
    FS_58, FS_439, FS_440, FS_441, FS_442, FS_443, FS_444, FS_445, FS_446,
};

use super::format::cstr;
use super::fstags::{FsTags, ScanParams, StoredGeom};
use super::mgh::{MorphParts, extension, reverse, stored_frame, turned};
use super::tags::tag;
use super::znz::ZnzFile;
use crate::mri::geom::DIAG_INFO;
use crate::mri::{Mri, sizeof, types};
use crate::process::{Process, Stop, codes};
use crate::sse::narrow;

/// The bytes after the geometry of an MGH header.
const HEADER_REST: usize = 194;

/// A call of the writer: its name and frame.
struct Call<'a> {
    name: &'a [u8],
    frame: i32,
}

impl Call<'_> {
    /// `mghWrite(<name>, <frame>): <what>`.
    fn message(&self, what: &str) -> Vec<u8> {
        let mut m = b"mghWrite(".to_vec();
        m.extend_from_slice(self.name);
        m.extend_from_slice(format!(", {}): {what}", self.frame).as_bytes());
        m
    }
}

/// Whether a volume's frames make a tag (§91): more than one, or a first with a label or a
/// threshold that is not below `FLT_EPSILON` (a NaN included).
pub(super) fn has_frames_tag(m: &Mri) -> bool {
    let first = m.frames.as_deref().unwrap_or_default().first();
    m.nframes > 1
        || m.nframes == 1
            && first.is_some_and(|f| {
                f.label != 0 || f.thresh.is_nan() || f.thresh.abs() >= f32::EPSILON
            })
}

/// `text` with `name` after it.
fn with_name(text: &str, name: &[u8]) -> Vec<u8> {
    [text.as_bytes(), name].concat()
}

impl Process {
    /// `mghWrite(mri, name, frame, intent)` (§90): every frame for `frame` below 0, else that one;
    /// the status.
    pub fn mgh_write(
        &mut self,
        m: &mut Mri,
        name: &[u8],
        frame: i32,
        intent: i32,
    ) -> Result<i32, Stop> {
        let call = Call { name, frame };
        let ext = extension(name);
        let compressed =
            ext.eq_ignore_ascii_case(b"mgz") || name.windows(6).any(|w| w == b"mgh.gz");
        if !compressed && !ext.eq_ignore_ascii_case(b"mgh") {
            self.errno = 0;
            let mut t = b"mghWrite: filename '".to_vec();
            t.extend_from_slice(name);
            t.extend_from_slice(b"' needs to have an extension of .mgh or .mgz");
            return Ok(self.error_return(codes::BAD_PARM, codes::BAD_PARM, &t));
        }
        let missing = frame >= 0 && frame >= m.nframes;
        if missing {
            if !self.mode().reproduce() {
                self.note(
                    &FS_444,
                    format!(
                        "frame {frame} of a volume of {}: refused (FreeSurfer reads memory outside the volume)",
                        m.nframes
                    ),
                );
                self.errno = 0;
                let t = call.message(&format!("the volume has {} frames", m.nframes));
                return Ok(self.error_return(codes::BAD_PARM, codes::BAD_PARM, &t));
            }
            self.note(
                &FS_444,
                format!(
                    "frame {frame} of a volume of {}: zeros written for it (FreeSurfer reads memory outside the volume)",
                    m.nframes
                ),
            );
        }
        let mut fp = match ZnzFile::open(name, b"wb", compressed) {
            Ok(fp) => fp,
            Err(_) => {
                self.errno = 0;
                let t = call.message("could not open file");
                return Ok(self.error_return(codes::BAD_PARM, codes::BAD_PARM, &t));
            }
        };
        self.volume_file(m, &mut fp);
        if intent != -1 {
            m.intent = intent;
            m.version = ((intent & 0xffff) << 8) | 1;
        }
        let info = self.gdiag & DIAG_INFO != 0;
        if info {
            self.put_out(
                format!(
                    "[DEBUG] mghWrite() intent (user) = {intent}, mri->intent (new) = {}, mri->version (new) = {}\n",
                    m.intent, m.version
                )
                .as_bytes(),
            );
        }
        self.mgh_header(m, frame, &mut fp);
        self.mgh_position(&fp, "after header, before 4D data");
        let status = self.mgh_write_voxels(m, &call, missing, &mut fp)?;
        if let Some((status, left_open)) = status {
            if left_open {
                self.mgh_leave(fp);
            } else {
                let _ = fp.close();
            }
            return Ok(status);
        }
        self.mgh_position(&fp, "after 4D data, before scan parameters");
        let flip = narrow(m.flip_angle);
        if info {
            self.put_out(
                format!(
                    "[DEBUG] tr = {}, flip_angle = {}, te = {}, ti = {}, fov = {}\n",
                    Self::fixed(m.tr),
                    cfmt::f(m.flip_angle, 6),
                    Self::fixed(m.te),
                    Self::fixed(m.ti),
                    Self::fixed(m.fov)
                )
                .as_bytes(),
            );
        }
        for v in [m.tr, flip, m.te, m.ti, m.fov] {
            self.znzwrite_float(v, &mut fp);
        }
        self.mgh_position(&fp, "after scan parameters, before TAG");
        self.mri_tag_write(m, &mut fp, false)?;
        let mut failed = fp.failed();
        if let Err(e) = fp.close() {
            failed = true;
            if e != 0 {
                self.errno = e;
            }
        }
        if failed {
            if self.mode().reproduce() {
                self.note(
                    &FS_440,
                    "the file could not be written in full, the status 0 as in FreeSurfer",
                );
            } else {
                self.note(
                    &FS_440,
                    "the file could not be written in full: an error (FreeSurfer: the status 0)",
                );
                let t = with_name("mghWrite: could not write ", name);
                return Ok(self.error_return(codes::BAD_FILE, codes::BAD_FILE, &t));
            }
        }
        Ok(0)
    }

    /// C's `%f` of a float.
    fn fixed(v: f32) -> String {
        cfmt::f(f64::from(v), 6)
    }

    fn mgh_position(&mut self, fp: &ZnzFile, place: &str) {
        if self.gdiag & DIAG_INFO != 0 {
            self.put_out(
                format!("[DEBUG] mghWrite() fpos = {:<6} ({place})\n", fp.tell()).as_bytes(),
            );
        }
    }

    /// The header's 284 bytes (FS-442: the count of the frames written).
    fn mgh_header(&mut self, m: &Mri, frame: i32, fp: &mut ZnzFile) {
        let mut nframes = m.nframes;
        if frame >= 0 && nframes != 1 {
            if self.mode().reproduce() {
                self.note(
                    &FS_442,
                    format!("one frame written under the volume's frame count {nframes}, as in FreeSurfer"),
                );
            } else {
                self.note(
                    &FS_442,
                    format!("one frame written under the frame count 1 (FreeSurfer: the volume's {nframes})"),
                );
                nframes = 1;
            }
        }
        let g = &m.geom;
        let mut h = Vec::with_capacity(284);
        for v in [
            m.version, g.width, g.height, g.depth, nframes, m.kind, m.dof,
        ] {
            h.extend_from_slice(&v.to_be_bytes());
        }
        let flag: i16 = if g.ras_good_flag != 0 { 1 } else { -1 };
        h.extend_from_slice(&flag.to_be_bytes());
        let axes = [[g.xsize, g.ysize, g.zsize], g.x, g.y, g.z, g.c];
        for v in axes.iter().flatten() {
            h.extend_from_slice(&v.to_be_bytes());
        }
        h.resize(h.len() + HEADER_REST, 0);
        self.mgh_put(fp, &h);
    }

    /// Bytes whose write is not checked here (FS-440): the count taken.
    fn mgh_put(&mut self, fp: &mut ZnzFile, b: &[u8]) -> usize {
        let (n, e) = fp.write(b, 1, b.len());
        if let Some(e) = e {
            self.errno = e;
        }
        n.max(0) as usize
    }

    /// FS-439: the file after an error of its voxels: closed, or left as FreeSurfer leaves it (a
    /// plain file's bytes written when the program ends, a compressed one's never).
    fn mgh_leave(&mut self, fp: ZnzFile) {
        if self.mode().reproduce() {
            self.note(
                &FS_439,
                "the file left open after the error, as in FreeSurfer",
            );
            if let ZnzFile::Plain(f) = fp {
                let _ = f.close();
            }
        } else {
            self.note(
                &FS_439,
                "the file closed after the error (FreeSurfer leaves it open)",
            );
            let _ = fp.close();
        }
    }

    /// The voxels (§90): nothing when they are written, or the status of the error that ended the
    /// call and whether FreeSurfer leaves the file open after it.
    fn mgh_write_voxels(
        &mut self,
        m: &mut Mri,
        call: &Call<'_>,
        missing: bool,
        fp: &mut ZnzFile,
    ) -> Result<Option<(i32, bool)>, Stop> {
        let timing = self.env.is_set("FS_MGZIO_TIMING").then(Instant::now);
        if timing.is_some() {
            self.put_out(b"INFO: Environment variable FS_MGZIO_TIMING set\n");
        }
        if self.env.is_set("FS_MGZIO_USEVOXELBUFWRITE") {
            if m.has_voxels() {
                let r = self.mgh_block(m, call, missing, fp);
                if r.is_none() {
                    self.mgh_write_time(timing, " (USEVOXELBUF)");
                }
                return Ok(r.map(|s| (s, false)));
            }
            self.note(
                &FS_446,
                "FS_MGZIO_USEVOXELBUFWRITE not used for a volume without voxels (FreeSurfer: memory contents decide)",
            );
        }
        let g = &m.geom;
        let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
        let frames = if call.frame < 0 {
            0..m.nframes.max(0) as usize
        } else {
            call.frame as usize..call.frame as usize + 1
        };
        let size = match m.kind {
            types::UCHAR => 1,
            types::SHORT | types::USHRT => 2,
            types::INT | types::FLOAT => 4,
            types::FLOAT_COMPLEX => 8,
            _ => 0,
        };
        let any = h > 0 && d > 0 && !frames.is_empty();
        if any && size == 0 {
            self.errno = 0;
            let t = format!("mghWrite: unsupported type {}", m.kind);
            self.error_printf(codes::UNSUPPORTED, t.as_bytes());
            return Ok(Some((codes::UNSUPPORTED, true)));
        }
        if any && !m.has_voxels() && (w > 0 || size == 1) {
            self.note(
                &FS_58,
                "mghWrite() of a volume without voxels: refused (FreeSurfer crashes)",
            );
            self.error_exit(
                codes::BAD_PARM,
                b"mghWrite(): the volume has no voxels (FreeSurfer crashes here)",
            )?;
        }
        let (row, slice) = (w * size, w * h * size);
        let voxels = m.voxels.as_deref().unwrap_or_default();
        let complex = size == 8 && self.gdiag & DIAG_INFO != 0;
        if any && slice > 0 && !missing && !complex {
            let from = &voxels[frames.start * d * slice..frames.end * d * slice];
            let fill = |at: u64, to: &mut [u8]| {
                turned(&from[at as usize..][..to.len()], to, size.min(4));
            };
            if let Some(r) = fp.write_volume(from.len() as u64, &fill) {
                if let Err(e) = r {
                    self.errno = e;
                    if size == 1 {
                        return Ok(Some(self.mgh_short_row(w, call.name)));
                    }
                }
                self.mgh_write_time(timing, "");
                return Ok(None);
            }
        }
        let zeros = if missing { vec![0; slice] } else { Vec::new() };
        let mut round = vec![0; if size > 1 { slice } else { 0 }];
        if any && slice > 0 {
            for f in frames {
                for z in 0..d {
                    let from = if missing {
                        &zeros[..]
                    } else {
                        let at = (f * d + z) * slice;
                        &voxels[at..at + slice]
                    };
                    if size == 1 {
                        // a compressed file takes a row at a time (which one a full disk stops is
                        // the original's); a plain one's buffer answers the same for a whole slice
                        let piece = if matches!(fp, ZnzFile::Plain(_)) {
                            slice
                        } else {
                            row
                        };
                        for r in from.chunks_exact(piece) {
                            if self.mgh_put(fp, r) != piece {
                                return Ok(Some(self.mgh_short_row(w, call.name)));
                            }
                        }
                        continue;
                    }
                    if complex {
                        self.mgh_complex_lines(from, [w, z, f]);
                    }
                    turned(from, &mut round, size.min(4));
                    self.mgh_put(fp, &round);
                }
            }
        }
        self.mgh_write_time(timing, "");
        Ok(None)
    }

    /// A row of bytes that could not be written: its error, the call's end.
    fn mgh_short_row(&mut self, w: usize, name: &[u8]) -> (i32, bool) {
        self.errno = 0;
        let t = with_name(&format!("mghWrite: could not write {w} bytes to "), name);
        self.error_printf(codes::BAD_FILE, &t);
        (codes::BAD_FILE, true)
    }

    /// `DIAG_INFO`'s line of each voxel of a float complex slice.
    fn mgh_complex_lines(&mut self, slice: &[u8], [w, z, f]: [usize; 3]) {
        let part = |b: &[u8; 8], k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
        let mut lines = String::new();
        for (i, b) in slice.as_chunks::<8>().0.iter().enumerate() {
            lines.push_str(&format!(
                "[DEBUG] [{} {} {z} {f}] real = {}, imag = {}\n",
                i % w,
                i / w,
                Self::fixed(part(b, 0)),
                Self::fixed(part(b, 4))
            ));
        }
        self.put_out(lines.as_bytes());
    }

    /// `FS_MGZIO_TIMING`'s last line.
    fn mgh_write_time(&mut self, start: Option<Instant>, how: &str) {
        if let Some(t) = start {
            let t = t.elapsed();
            self.put_out(
                format!(
                    "Total time (mghWrite) = {}.{:09} seconds{how}\n",
                    t.as_secs(),
                    t.subsec_nanos()
                )
                .as_bytes(),
            );
        }
    }

    /// `FS_MGZIO_USEVOXELBUFWRITE`'s writing (§90): the voxels as stored, slice after slice, each
    /// number's bytes turned round; the status of a slice that does not write in full.
    fn mgh_block(
        &mut self,
        m: &mut Mri,
        call: &Call<'_>,
        missing: bool,
        fp: &mut ZnzFile,
    ) -> Option<i32> {
        self.put_out(b"INFO: Environment variable FS_MGZIO_USEVOXELBUFWRITE set\n");
        self.put_out(b"mghWrite(): output voxel bufer ...\n");
        let g = &m.geom;
        let bpv = sizeof(m.kind) as i32;
        let slice = g.width.wrapping_mul(g.height).wrapping_mul(bpv).max(0) as usize;
        let depth = g.depth.max(0) as usize;
        let frames = if call.frame < 0 {
            m.nframes.max(0) as usize
        } else {
            1
        };
        if depth == 0 || m.nframes <= 0 {
            self.note(
                &FS_445,
                "FS_MGZIO_USEVOXELBUFWRITE: a volume without slices, no voxels written (FreeSurfer crashes)",
            );
            return None;
        }
        let start = if call.frame > 0 && m.kind != types::TENSOR {
            call.frame as usize * depth * slice
        } else {
            0
        };
        let turn = if bpv >= 4 { 4 } else { bpv.max(1) as usize };
        let swap = turn > 1 && slice > 0 && !missing;
        let own = self.mode().reproduce();
        if swap {
            if own {
                self.note(
                    &FS_443,
                    "the volume's own voxels left with their bytes swapped, as in FreeSurfer",
                );
            } else {
                self.note(
                    &FS_443,
                    "the volume's voxels left as they were (FreeSurfer leaves their bytes swapped)",
                );
            }
        }
        let voxels = m.voxels.as_deref_mut().unwrap_or_default();
        let mut turned = vec![0; slice];
        for k in 0..frames * depth {
            let at = start + k * slice;
            if let Some(from) = voxels.get_mut(at..at + slice).filter(|_| !missing) {
                turned.copy_from_slice(from);
                reverse(&mut turned, turn);
                if own && swap {
                    from.copy_from_slice(&turned);
                }
            }
            let n = self.mgh_put(fp, &turned);
            if n != slice {
                let t = format!(
                    "mghWrite: (FS_MGZIO_USEVOXELBUFWRITE) could not write {slice} bytes, wrote only {n} bytes"
                );
                self.error_printf(codes::BAD_FILE, t.as_bytes());
                return Some(codes::BAD_FILE);
            }
        }
        None
    }

    // ---- §91 -----------------------------------------------------------------------------------

    /// `MRITAGwrite(mri, fp, niftiheaderext)` (§91): the volume's tags, in an `.mgz`'s form or in
    /// FreeSurfer's NIfTI extension's.
    pub fn mri_tag_write(&mut self, m: &Mri, fp: &mut ZnzFile, nifti: bool) -> Result<(), Stop> {
        let info = self.gdiag & DIAG_INFO != 0;
        let mut io = FsTags { fp, nifti };
        if m.warp_field_format != -1 {
            let none = MorphParts::default();
            let parts = m.morph.as_deref().unwrap_or(&none);
            for shearless in [true, false] {
                self.fst_write_gcamorph_geom(&mut io, &parts.image, &parts.atlas, shearless)?;
            }
            if info {
                self.put_out(
                    format!(
                        "[DEBUG] MRITAGwrite() TAG_GCAMORPH_META dlen = 12, warpFieldFormat = {}, gcamorphSpacing = {}, gcamorphExp_k = {}\n",
                        m.warp_field_format,
                        m.gcamorph_spacing,
                        cfmt::f(m.gcamorph_exp_k, 6)
                    )
                    .as_bytes(),
                );
            }
            self.fst_write_gcamorph_meta(
                &mut io,
                m.warp_field_format,
                m.gcamorph_spacing,
                m.gcamorph_exp_k,
            );
            if let Some(a) = &parts.affine {
                if info {
                    self.put_out(b"[DEBUG] MRITAGwrite() TAG_GCAMORPH_AFFINE\n");
                    self.matrix_print(Some(false), Some(a), 5);
                }
                self.fst_write_matrix(&mut io, a, tag::GCAMORPH_AFFINE);
            }
            if let Some(l) = &parts.labels {
                if info {
                    self.put_out(b"[DEBUG] MRITAGwrite() TAG_GCAMORPH_LABELS\n");
                }
                let g = &m.geom;
                self.fst_write_gcamorph_labels(&mut io, g.width, g.height, g.depth, l);
            }
            if nifti {
                self.fst_write_endtag(&mut io);
            }
            return Ok(());
        }
        if nifti {
            self.fst_write_dof(&mut io, m.dof);
            let p = ScanParams {
                te: m.te,
                ti: m.ti,
                flip_angle: m.flip_angle,
                field_strength: m.field_strength,
                pedir: m.pedir.clone(),
            };
            self.fst_write_scan_parameters(&mut io, &p);
            let g = StoredGeom::from_vol_geom(&m.geom);
            self.fst_write_ras_xform(&mut io, &g);
            self.fst_write_ras_xform_extra(&mut io, &g);
        }
        // a string and its NUL
        let text = |b: &[u8]| {
            let mut t = cstr(b).to_vec();
            t.push(0);
            t
        };
        let name = text(&m.transform_fname);
        if name.len() > 1 {
            self.fst_write_tag(&mut io, tag::MGH_XFORM, &name, name.len() as i64);
        }
        if let Some(a) = &m.auto_align {
            self.fst_write_matrix(&mut io, a, tag::AUTO_ALIGN);
        }
        if !nifti {
            let dir = m.pedir.as_deref().map_or(b"UNKNOWN".to_vec(), text);
            self.fst_write_tag(&mut io, tag::PEDIR, &dir, dir.len() as i64);
        }
        if let Some(a) = &m.orig_ras2vox {
            self.put_out(b"saving original ras2vox\n");
            self.fst_write_matrix(&mut io, a, tag::ORIG_RAS2VOX);
        }
        if !nifti {
            self.fst_write_tag(
                &mut io,
                tag::FIELDSTRENGTH,
                &m.field_strength.to_le_bytes(),
                4,
            );
        }
        let frames = m.frames.as_deref().unwrap_or_default();
        if m.nframes <= 0 {
            if self.mode().reproduce() {
                self.note(&FS_441, "an empty frames tag, as FreeSurfer writes it");
                self.fst_write_mri_frames(&mut io, &[]);
            } else {
                self.note(
                    &FS_441,
                    "no frames tag for a volume without frames (FreeSurfer reads a first frame it does not have)",
                );
            }
        } else if has_frames_tag(m) {
            let stored: Vec<_> = frames.iter().map(stored_frame).collect();
            self.fst_write_mri_frames(&mut io, &stored);
        }
        if m.ct.is_some() {
            self.fst_write_old_colortable(&mut io, m.ct.as_ref());
        }
        for c in &m.cmdlines {
            let c = text(c);
            self.fst_write_tag(&mut io, tag::CMDLINE, &c, c.len() as i64);
        }
        if nifti {
            self.fst_write_endtag(&mut io);
        }
        Ok(())
    }
}
