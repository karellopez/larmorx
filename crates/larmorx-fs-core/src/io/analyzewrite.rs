// SPDX-License-Identifier: Apache-2.0
//! ANALYZE 7.5 volumes written (§102): one frame into a pair (`analyzeWriteFrame`), a series of
//! pairs, one a frame (`analyzeWriteSeries`), or every frame into one pair (`analyzeWrite4D`), each
//! with SPM's `.mat`. FS-58, FS-646 and FS-653 to FS-656.

use larmorx_core::defects::{FS_653, FS_654, FS_655, FS_656};

use super::analyze::{Header, at, numbered, orientation_name, to_int};
use super::cstream::CFile;
use super::format::cstr;
use crate::clib::printf::sprintf_f64;
use crate::maths::Returned;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};
use crate::sse::{narrow, widen};

/// FreeSurfer's buffers for the names it writes (FS-646).
const WRITE_BUFFER: usize = 1024;

/// The two writers' differences.
#[derive(Clone, Copy)]
struct Form {
    who: &'static str,
    /// What stands between the writer's name and `error writing to file` of a row.
    row: &'static str,
    /// The frame written, or every one.
    frame: Option<i32>,
}

/// The 64-bit voxels of a row as 32-bit numbers (C's conversion).
fn shortened(from: &[u8], to: &mut [u8]) {
    for (o, v) in to
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(from.as_chunks::<8>().0)
    {
        o.copy_from_slice(&v[..4]);
    }
}

impl Process {
    /// `analyzeWrite(mri, name)`: a name ending in `.img` takes the first frame, any other is a
    /// series' stem; the status.
    pub fn analyze_write(&mut self, m: &Mri, name: &[u8]) -> Result<i32, Stop> {
        let name = cstr(name);
        // the four characters alone are a series' stem (observed)
        if name.len() > 4 && name.ends_with(b".img") {
            return self.analyze_write_frame(m, name, 0);
        }
        self.analyze_write_series(m, name)
    }

    /// `analyzeWriteSeries(mri, name)`: every frame into `<name><frame + 1>.img`.
    pub fn analyze_write_series(&mut self, m: &Mri, name: &[u8]) -> Result<i32, Stop> {
        let name = cstr(name);
        if self.io.zero_pad_output < 0 {
            self.io.zero_pad_output = 3;
        }
        let pad = self.io.zero_pad_output as usize;
        for f in 0..m.nframes {
            let each = numbered(name, f + 1, pad, "img");
            self.analyze_long(&each)?;
            let status = self.analyze_write_frame(m, &each, f)?;
            if status != 0 {
                return Ok(status);
            }
        }
        Ok(0)
    }

    /// `analyzeWriteFrame(mri, name, frame)`: the status.
    pub fn analyze_write_frame(&mut self, m: &Mri, name: &[u8], frame: i32) -> Result<i32, Stop> {
        if frame >= m.nframes {
            let n = m.nframes;
            self.put_err(
                format!(
                    "ERROR: analyzeWriteFrame(): frame number ({frame}) exceeds number of frames ({n})\n"
                )
                .as_bytes(),
            );
            return Ok(1);
        }
        let form = Form {
            who: "analyzeWriteFrame",
            row: "():  error writing to file ",
            frame: Some(frame),
        };
        self.analyze_write_as(form, m, cstr(name))
    }

    /// `analyzeWrite4D(mri, name)`: every frame in one pair; the status.
    pub fn analyze_write_4d(&mut self, m: &Mri, name: &[u8]) -> Result<i32, Stop> {
        let form = Form {
            who: "analyzeWrite4D",
            row: "(): error writing to file ",
            frame: None,
        };
        self.analyze_write_as(form, m, cstr(name))
    }

    /// A name past FreeSurfer's buffers (FS-646).
    fn analyze_long(&mut self, name: &[u8]) -> Result<(), Stop> {
        if name.len() < WRITE_BUFFER {
            return Ok(());
        }
        if self.mode().reproduce() {
            return Err(self.overflow_stop());
        }
        self.note_long_analyze();
        Ok(())
    }

    fn analyze_write_failed(
        &mut self,
        form: Form,
        code: i32,
        what: &str,
        name: &[u8],
        after: &str,
    ) -> i32 {
        self.errno = 0;
        let mut b = form.who.as_bytes().to_vec();
        b.extend_from_slice(what.as_bytes());
        b.extend_from_slice(name);
        b.extend_from_slice(after.as_bytes());
        self.error_return(code, code, &b)
    }

    fn analyze_write_as(&mut self, form: Form, m: &Mri, name: &[u8]) -> Result<i32, Stop> {
        let g = &m.geom;
        for (what, n) in [
            ("ncols", g.width),
            ("nrows", g.height),
            ("nslices", g.depth),
            (" nframes", m.nframes),
        ] {
            let mut most = 32_768;
            if n == most {
                if self.mode().reproduce() {
                    self.note(
                        &FS_653,
                        "an extent of 32,768 written as -32,768, as in FreeSurfer",
                    );
                } else {
                    self.note(
                        &FS_653,
                        "an extent of 32,768 refused (FreeSurfer writes -32,768)",
                    );
                    most = 32_767;
                }
            }
            if n > most {
                self.put_out(
                    format!("ANALYZE FORMAT ERROR: {what} {n} in volume exceeds {most}\n")
                        .as_bytes(),
                );
                self.flush();
                return Err(Stop::Exit(1));
            }
        }
        let Some(stem) = name.strip_suffix(b".img") else {
            return Ok(self.analyze_write_failed(
                form,
                codes::BAD_PARM,
                "(): bad file name ",
                name,
                "",
            ));
        };
        self.analyze_long(name)?;
        let (dt, bytes) = match m.kind {
            types::UCHAR => (2, 1),
            types::SHORT => (4, 2),
            types::USHRT => (512, 2),
            types::INT | types::LONG => (8, 4),
            types::FLOAT => (16, 4),
            k => {
                let t = format!("(): bad data type {k}");
                return Ok(self.analyze_write_failed(form, codes::BAD_PARM, &t, b"", ""));
            }
        };
        let mut h = Header::default();
        h.put(0, &348i32.to_le_bytes());
        h.put(at::DATATYPE, &(dt as i16).to_le_bytes());
        h.put(at::BITPIX, &(8 * bytes as i16).to_le_bytes());
        h.put(at::VOX_UNITS, b"mm");
        let frames = if form.frame.is_some() { 1 } else { m.nframes };
        for (i, n) in [4, g.width, g.height, g.depth, frames]
            .into_iter()
            .enumerate()
        {
            h.put(at::DIM + 2 * i, &(n as i16).to_le_bytes());
        }
        let tr = narrow(widen(m.tr) / 1000.0);
        for (i, v) in [g.xsize, g.ysize, g.zsize, tr].into_iter().enumerate() {
            h.put(at::PIXDIM + 4 * (i + 1), &v.to_bits().to_le_bytes());
        }
        let (mut lo, mut hi) = (0.0, 0.0);
        self.mri_limits(m, &mut lo, &mut hi)?;
        let own = self.mode().reproduce();
        let mut outside = false;
        for (at, v) in [(at::GLMIN, lo), (at::GLMAX, hi)] {
            let (n, differs) = to_int(v, own);
            outside |= differs;
            h.put(at, &n.to_le_bytes());
        }
        let status = self.analyze_write_matrix(form, m, stem, &mut h, &mut outside)?;
        if outside {
            self.note(
                &FS_656,
                if own {
                    "a number outside its field's range written as FreeSurfer converts it"
                } else {
                    "a number outside its field's range written as the nearest, 0 for a NaN (FreeSurfer: the lowest int, or its low 16 bits)"
                },
            );
        }
        if status != 0 {
            return Ok(status);
        }
        h.0[at::ORIENT] = match form.frame {
            Some(_) => self.analyze_orient(m),
            None => 0xff,
        };
        let hdr = [stem, b".hdr"].concat();
        let status = self.analyze_write_header(form, &h, &hdr)?;
        if status != 0 {
            return Ok(status);
        }
        self.analyze_write_voxels(form, m, name)
    }

    /// The `.mat` file and the origin.
    fn analyze_write_matrix(
        &mut self,
        form: Form,
        m: &Mri,
        stem: &[u8],
        h: &mut Header,
        outside: &mut bool,
    ) -> Result<i32, Stop> {
        let g = &m.geom;
        let identity = |sizes: [f32; 3]| {
            let mut t = Matrix::zeros(4, 4, MATRIX_REAL);
            for (i, s) in sizes.into_iter().enumerate() {
                t.set(i as i32 + 1, i as i32 + 1, if s > 0.0 { s } else { 1.0 });
            }
            t.set(4, 4, 1.0);
            t
        };
        let mut t = self.vox2ras_scanner(g, 1, false)?;
        if self.matrix_determinant(&t) == 0.0 {
            self.put_out(b"WARNING: cannot determine volume orientation, assuming identity. It's ok if the output is a surface.\n");
            t = identity([g.xsize, g.ysize, g.zsize]);
        }
        if form.frame.unwrap_or(0) == 0 {
            self.put_out(b"Analyze Output Matrix\n");
            self.matrix_print(Some(false), Some(&t), 5);
            self.put_out(b"--------------------\n");
        }
        if form.frame.is_none() {
            self.put_out(b"INFO: set hdr.hist.orient to -1\n");
        }
        let status = self.matlab_write(&t, &[stem, b".mat"].concat(), Some(b"M"));
        if status != 0 {
            return Ok(status);
        }
        let inverse = match self.matrix_inverse(Some(&t), None)? {
            Returned::New(i) => i,
            _ => identity([1.0; 3]),
        };
        for i in 0..3 {
            let v = inverse.at(i as i32 + 1, 4).round_ties_even();
            let own = self.mode().reproduce();
            let kept = i32::from(to_int(v, true).0 as i16);
            let near = to_int(v, false).0.clamp(-32_768, 32_767);
            *outside |= kept != near;
            let n = if own { kept } else { near };
            h.put(at::ORIGINATOR + 2 * i, &(n as i16).to_le_bytes());
        }
        Ok(0)
    }

    /// The orientation code of a frame's file, with its messages.
    fn analyze_orient(&mut self, m: &Mri) -> u8 {
        let g = &m.geom;
        let (x, y, z) = (g.x, g.y, g.z);
        let (zr, za, zs) = (z[0].abs(), z[1].abs(), z[2].abs());
        let mut code = 0;
        // the axis the slices lie along, then the signs of the columns and the rows
        for (along, signs, line) in [
            (
                zs > zr && zs > za,
                [
                    (x[0] < 0.0 && y[1] > 0.0 && z[2] > 0.0, 0),
                    (x[0] < 0.0 && y[1] < 0.0 && z[2] > 0.0, 3),
                ],
                "No such orientation specified in Analyze7.5. Set orient to 0.\nNot a problem as long as you use the .mat file.\n",
            ),
            (
                za > zr && za > zs,
                [
                    (x[0] < 0.0 && y[2] > 0.0 && z[1] > 0.0, 1),
                    (x[0] < 0.0 && y[2] < 0.0 && z[1] > 0.0, 4),
                ],
                "No such orientation specified in Analyze7.5. Set orient to 0\n",
            ),
            (
                zr > za && zr > zs,
                [
                    (x[1] > 0.0 && y[2] > 0.0 && z[0] < 0.0, 2),
                    (x[1] > 0.0 && y[2] < 0.0 && z[0] < 0.0, 5),
                ],
                "No such orientation specified in Analyze7.5. Set orient to 0\n",
            ),
        ] {
            if !along {
                continue;
            }
            match signs.into_iter().find(|s| s.0) {
                Some((_, c)) => code = c,
                None => {
                    code = 0;
                    self.put_err(line.as_bytes());
                    self.analyze_cosines(m);
                }
            }
        }
        let name = orientation_name(code);
        self.put_out(format!("INFO: set hdr.hist.orient to '{name}'\n").as_bytes());
        code as u8
    }

    fn analyze_cosines(&mut self, m: &Mri) {
        let g = &m.geom;
        let mut b = b"Direction cosines for ".to_vec();
        b.extend_from_slice(cstr(&g.fname));
        b.extend_from_slice(b" are:\n");
        for (i, ras) in ["r", "a", "s"].iter().enumerate() {
            for (k, (axis, v)) in [("x", g.x), ("y", g.y), ("z", g.z), ("c", g.c)]
                .iter()
                .enumerate()
            {
                b.extend_from_slice(if k == 0 { b"  " } else { b", " });
                b.extend_from_slice(format!("{axis}_{ras} = ").as_bytes());
                let form: &[u8] = if k == 3 { b"%10.4f" } else { b"%8.4f" };
                b.extend_from_slice(&sprintf_f64(form, widen(v[i])));
            }
            b.push(b'\n');
        }
        self.put_err(&b);
    }

    /// A file's close (FS-655): 0, or by default an error when what was written did not all reach it.
    fn analyze_close(&mut self, form: Form, fp: CFile, name: &[u8]) -> i32 {
        let mut failed = fp.ferror();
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
                &FS_655,
                "an ANALYZE file that could not be written in full, the status 0 as in FreeSurfer",
            );
            return 0;
        }
        self.note(
            &FS_655,
            "an ANALYZE file that could not be written in full: an error (FreeSurfer: the status 0)",
        );
        let (code, what) = (codes::BAD_FILE, "(): error writing to file ");
        self.analyze_write_failed(form, code, what, name, "")
    }

    fn analyze_write_header(&mut self, form: Form, h: &Header, name: &[u8]) -> Result<i32, Stop> {
        let bad = codes::BAD_FILE;
        let mut fp = match CFile::open(name, b"w") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let what = "(): error opening file ";
                return Ok(self.analyze_write_failed(form, bad, what, name, " for writing"));
            }
        };
        let (n, e) = fp.write_bytes(&h.0);
        if n < h.0.len() || e.is_some() {
            self.errno = e.unwrap_or(self.errno);
            let _ = fp.close();
            let what = "(): error writing to file ";
            return Ok(self.analyze_write_failed(form, bad, what, name, ""));
        }
        let status = self.analyze_close(form, fp, name);
        if status == 0 && self.gdiag_no > 0 {
            self.analyze_print(h);
        }
        Ok(status)
    }

    /// The rows of the frame, or of every one, as the volume holds them.
    fn analyze_write_voxels(&mut self, form: Form, m: &Mri, name: &[u8]) -> Result<i32, Stop> {
        let bad = codes::BAD_FILE;
        let mut fp = match CFile::open(name, b"w") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let what = "(): error opening file ";
                return Ok(self.analyze_write_failed(form, bad, what, name, " for writing"));
            }
        };
        let g = &m.geom;
        let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
        let stored = w * crate::mri::sizeof(m.kind) as usize;
        let long = m.kind == types::LONG;
        let own = self.mode().reproduce();
        let frames = match form.frame {
            Some(f) => f as usize..f as usize + 1,
            None => 0..m.nframes.max(0) as usize,
        };
        if h * d > 0 && !frames.is_empty() {
            if !m.has_voxels() {
                self.no_voxels(form.who)?;
            }
            if long {
                self.note(
                    &FS_654,
                    if own {
                        "64-bit voxels: the first half of each row's bytes written, as in FreeSurfer"
                    } else {
                        "64-bit voxels written as 32-bit numbers (FreeSurfer: the first half of each row's bytes)"
                    },
                );
            }
        }
        let voxels = m.voxels.as_deref().unwrap_or_default();
        let slice = stored * h;
        let mut half = vec![0u8; if long { slice / 2 } else { 0 }];
        for k in frames.start * d..frames.end * d {
            if slice == 0 {
                break;
            }
            let mut from = &voxels[k * slice..(k + 1) * slice];
            if long {
                for (to, b) in half
                    .chunks_exact_mut(stored / 2)
                    .zip(from.chunks_exact(stored))
                {
                    if own {
                        to.copy_from_slice(&b[..stored / 2]);
                    } else {
                        shortened(b, to);
                    }
                }
                from = &half;
            }
            let (n, e) = fp.write_bytes(from);
            if n < from.len() || e.is_some() {
                self.errno = e.unwrap_or(self.errno);
                let _ = fp.close();
                return Ok(self.analyze_write_failed(form, bad, form.row, name, ""));
            }
        }
        Ok(self.analyze_close(form, fp, name))
    }
}
