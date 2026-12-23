// SPDX-License-Identifier: Apache-2.0
//! Control points (§79): `MRIreadControlPoints`, `MRIwriteControlPoints` and `MRIfillPoints`.

use super::label::coords;
use super::lines::Lines;
use crate::clib::printf::sprintf_f64;
use crate::io::CFile;
use crate::io::format::extension;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::maths::mfiles::{CStream, Call};
use crate::mri::Mri;
use crate::mri::geom::DIAG_SHOW;
use crate::process::{Process, Stop, codes};
use crate::sse;
use crate::strings::c_str;
use crate::system;

/// The readers' line buffer.
const LINE: usize = 199;

/// What a control-point file holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlPoints {
    pub points: Vec<[f64; 3]>,
    /// Whether the points are scanner RAS (`useRealRAS`: 0 tkregister, 1 scanner; as the file says).
    pub use_real_ras: i32,
}

impl Process {
    /// `MRIreadControlPoints(name, &count, &useRealRAS)` (§79): the points, or none after its message.
    pub fn mri_read_control_points(&mut self, name: &[u8]) -> Result<Option<ControlPoints>, Stop> {
        let name = c_str(name);
        if extension(name).is_some_and(|e| e.eq_ignore_ascii_case(b"label")) {
            let Some(label) = self.label_read(None, name)? else {
                let m = [b"MRIreadControlPoints: could not load label file ", name].concat();
                self.error_printf(codes::NO_FILE, &m);
                return Ok(None);
            };
            let points = label.points().iter();
            return Ok(Some(ControlPoints {
                points: points.map(|p| [p.x, p.y, p.z].map(sse::widen)).collect(),
                use_real_ras: i32::from(label.coords == coords::SCANNER_RAS),
            }));
        }
        if self.gdiag & DIAG_SHOW != 0 {
            self.put_err(&[b"reading control points from ", name, b"...\n"].concat());
        }
        let text = match CFile::open(name, b"r") {
            Ok(mut fp) => {
                let (text, e) = fp.read_rest();
                if let Some(e) = e {
                    self.errno = e;
                }
                text
            }
            Err(e) => {
                self.errno = e;
                self.error_printf(codes::BAD_PARM, b"cannot open control point file");
                return Ok(None);
            }
        };
        let mut got = ControlPoints::default();
        let mut lines = Lines::new(&text);
        while let Some(line) = lines.fgetl(LINE) {
            if let Some(p) = self.control_point(line) {
                got.points.push(p);
                continue;
            }
            let mut s = CStream::new(line.to_vec());
            let mut call = Call::new();
            if let Some(word) = call.s(self, &mut s, None)
                && let Some(v) = call.d(self, &mut s)
                && word == b"useRealRAS"
            {
                got.use_real_ras = v;
            }
        }
        let k = got.points.len();
        self.put_err(format!("Reading {k} control points...\n").as_bytes());
        Ok(Some(got))
    }

    /// `sscanf(line, "%f %f %f")`'s three values, when it gives them.
    fn control_point(&mut self, line: &[u8]) -> Option<[f64; 3]> {
        let mut s = CStream::new(line.to_vec());
        let mut call = Call::new();
        let mut p = [0.0; 3];
        for v in &mut p {
            *v = sse::widen(call.f(self, &mut s)?);
        }
        Some(p)
    }

    /// `MRIwriteControlPoints(points, count, useRealRAS, name)` (§79).
    pub fn mri_write_control_points(
        &mut self,
        points: &[[f64; 3]],
        use_real_ras: i32,
        name: &[u8],
    ) -> i32 {
        let name = c_str(name);
        if self.gdiag & DIAG_SHOW != 0 {
            self.put_err(&[b"Writing control points to ", name, b"...\n"].concat());
        }
        if !(0..=1).contains(&use_real_ras) {
            let m = format!(
                "MRIwriteControlPoints useRealRAS must be 0 (surfaceRAS) or 1 (scannerRAS) but {use_real_ras}\n"
            );
            return self.error_return(codes::BAD_PARM, codes::BAD_PARM, m.as_bytes());
        }
        let mut fp = match CFile::open(name, b"w") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let m = [b"MRIwriteControlPoints(", name, b"): could not open file"].concat();
                return self.error_return(codes::BAD_PARM, codes::BAD_PARM, &m);
            }
        };
        let mut b = Vec::new();
        for p in points {
            for (v, end) in p.iter().zip(*b"  \n") {
                b.extend_from_slice(&sprintf_f64(b"%f", *v));
                b.push(end);
            }
        }
        b.extend_from_slice(
            format!(
                "info\nnumpoints {}\nuseRealRAS {use_real_ras}\nwritten by ",
                points.len()
            )
            .as_bytes(),
        );
        b.extend_from_slice(&system::effective_user().unwrap_or_else(|| b"unknown user".to_vec()));
        b.extend_from_slice(b" on ");
        b.extend_from_slice(&self.current_date_time(true));
        b.push(b'\n');
        if let (_, Some(e)) = fp.write_bytes(&b) {
            self.errno = e;
        }
        if let Err(e) = fp.close() {
            self.errno = e;
        }
        codes::NONE
    }

    /// `MRIfillPoints(volume, fillval, npoints, useRealRAS, points)` (§79): the line between every pair of
    /// points drawn into the volume; 0.
    pub fn mri_fill_points(
        &mut self,
        m: &mut Mri,
        fillval: i32,
        points: &[[f64; 3]],
        use_real_ras: i32,
    ) -> Result<i32, Stop> {
        let n = points.len();
        self.put_out(
            format!(
                "MRIfillPoints(): npoints {n} useReal {use_real_ras} fillval {fillval}  d 0.1\n"
            )
            .as_bytes(),
        );
        let to_ras = if use_real_ras != 0 {
            self.extract_i_to_r(&m.geom)?
        } else {
            self.vox2ras_tkreg(&m.geom)?
        };
        let to_voxel = self.inverse_of(&to_ras)?;
        let mut fill = fillval;
        if fill == 0 {
            self.put_out(b"Autodetecting value to use as fill\n");
            let sum = points.iter().fold(0.0, |s, p| sse::add64(s, p[0]));
            let mean = sse::div64(sum, n as f64);
            if mean < 0.0 {
                fill = 255;
            }
            if mean >= 0.0 {
                fill = 127;
            }
            let mut b = b"  xcentroid ".to_vec();
            b.extend_from_slice(&sprintf_f64(b"%g", mean));
            b.push(b'\n');
            self.put_out(&b);
        }
        self.put_out(format!("fillvaluse {fill}\n").as_bytes());
        // the voxel is compared with the fill value itself: one that no `float` holds is never met, so its
        // voxels count again at every point (observed)
        let value = fill as f32;
        let mut hits = 0;
        for (i, a) in points.iter().enumerate() {
            for b in &points[i + 1..] {
                let Some(t) = &to_voxel else {
                    self.matrix_multiply(None, Some(&Matrix::zeros(4, 1, MATRIX_REAL)), None)?;
                    continue;
                };
                for k in 0..10 {
                    let step = f64::from(k) * 0.1;
                    let p: [f32; 3] = std::array::from_fn(|c| (a[c] + step * (b[c] - a[c])) as f32);
                    let v = [1, 2, 3].map(|r| {
                        let s = 0.0
                            + p[0] * t.at(r, 1)
                            + p[1] * t.at(r, 2)
                            + p[2] * t.at(r, 3)
                            + t.at(r, 4);
                        self.nint(f64::from(s))
                    });
                    if !m.inside(v[0], v[1], v[2], 0) {
                        continue;
                    }
                    let now = match m.inside_vox_val(v[0], v[1], v[2], 0) {
                        Some(x) => x,
                        None => self.mri_get_vox_val(m, v[0], v[1], v[2], 0, 0)?,
                    };
                    if sse::widen(now) == f64::from(fill) {
                        continue;
                    }
                    self.mri_set_vox_val(m, v[0], v[1], v[2], 0, value, 0)?;
                    hits += 1;
                }
            }
        }
        self.put_out(format!("nhits = {hits}\n").as_bytes());
        Ok(codes::NONE)
    }
}
