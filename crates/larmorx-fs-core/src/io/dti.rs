// SPDX-License-Identifier: Apache-2.0
//! The diffusion files and names (`specs/freesurfer-io.md` §23): the b-value and gradient files
//! written (`DTIwriteBValues`, `DTIwriteBVectors`), a pulse-sequence name parsed
//! (`DTIparsePulseSeqName`) and the gradients moved between the scanner's and the voxels' spaces
//! (`DTIbvecChangeSpace`), with FS-217 to FS-220. Messages go to standard output. One thread
//! (§19).

use larmorx_core::cscan;
use larmorx_core::defects::{FS_217, FS_218, FS_219, FS_220};

use super::CFile;
use crate::clib::printf::sprintf_f64;
use crate::maths::Returned;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::mri::volume::Mri;
use crate::process::{Process, Stop};
use crate::sse;

/// The length from which a name's part overflows FreeSurfer's buffer (FS-219).
pub const PSN_PART_LIMIT: usize = 100;

impl Process {
    /// `DTIwriteBValues(matrix, name)` (§23): each row's first number as `%f`; 0, or 1 after
    /// the error's message.
    pub fn dti_write_bvalues(&mut self, m: Option<&Matrix>, name: &[u8]) -> i32 {
        self.dti_write(m, name, false)
    }

    /// `DTIwriteBVectors(matrix, name)` (§23): each row's first three numbers as `%16.14f`
    /// separated by one space; 0, or 1 after the error's message.
    pub fn dti_write_bvectors(&mut self, m: Option<&Matrix>, name: &[u8]) -> i32 {
        self.dti_write(m, name, true)
    }

    fn dti_write(&mut self, m: Option<&Matrix>, name: &[u8], vectors: bool) -> i32 {
        let func = if vectors {
            "DTIwriteBVectors"
        } else {
            "DTIwriteBValues"
        };
        let k = if vectors { 3 } else { 1 };
        if let Some(m) = m.filter(|m| m.cols < k) {
            if self.mode().reproduce() {
                self.note(
                    &FS_218,
                    format!(
                        "a matrix of {} columns written with the next numbers in each row's missing columns (0 past the matrix), as in FreeSurfer",
                        m.cols
                    ),
                );
            } else {
                self.note(
                    &FS_218,
                    format!(
                        "a matrix of {} columns refused (FreeSurfer writes the next rows' numbers and memory contents)",
                        m.cols
                    ),
                );
                self.put_out(
                    format!(
                        "ERROR: {func}(): the matrix has {} columns, {k} needed\n",
                        m.cols
                    )
                    .as_bytes(),
                );
                return 1;
            }
        }
        let mut fp = match CFile::open(name, b"w") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let mut msg = format!("ERROR: {func}(): could not open ").into_bytes();
                msg.extend_from_slice(name);
                msg.extend_from_slice(b" for writing\n");
                self.put_out(&msg);
                return 1;
            }
        };
        let Some(m) = m else {
            self.note(
                &FS_217,
                "no matrix: the file left empty and 1 given (FreeSurfer crashes after making it)",
            );
            let _ = fp.close();
            self.put_out(format!("ERROR: {func}(): no matrix\n").as_bytes());
            return 1;
        };
        let mut text = Vec::new();
        for r in 1..=m.rows {
            for c in 1..=k {
                let v = sse::widen(m.at(r, c));
                if vectors {
                    text.extend_from_slice(&sprintf_f64(b"%16.14f", v));
                    text.push(if c < k { b' ' } else { b'\n' });
                } else {
                    text.extend_from_slice(&sprintf_f64(b"%f", v));
                    text.push(b'\n');
                }
            }
        }
        let _ = fp.write_bytes(&text);
        let _ = fp.close();
        0
    }

    /// `DTIparsePulseSeqName(name, &bvalue, &direction)` (§23): a name `ep_b<b>#<n>`; 0, or 1
    /// (the outputs unchanged) for a name of fewer than 7 bytes or without `#` from its fifth
    /// byte on. FS-219.
    pub fn dti_parse_pulse_seq_name(&mut self, name: &[u8], bval: &mut f64, dir: &mut i32) -> i32 {
        let s = &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())];
        if s.len() < 7 {
            return 1;
        }
        let Some(hash) = s[4..].iter().position(|&b| b == b'#').map(|i| i + 4) else {
            return 1;
        };
        let (b, n) = (&s[4..hash], &s[hash + 1..]);
        if b.len() >= PSN_PART_LIMIT || n.len() >= PSN_PART_LIMIT {
            self.note(
                &FS_219,
                format!(
                    "a name whose parts have {} and {} bytes read whole (FreeSurfer's buffer of 100 overflows)",
                    b.len(),
                    n.len()
                ),
            );
        }
        if let Some(v) = cscan::sscanf_f64(b) {
            *bval = v;
        }
        if let Some(v) = cscan::sscanf_i32(n) {
            *dir = v;
        }
        0
    }

    /// `DTIbvecChangeSpace(volume, desired)` (§23): the gradients moved to the scanner's (1) or
    /// the voxels' (2) space; 0, or 1 after the error's message; direction cosines without an
    /// inverse end the program with the product's error (a matrix with rows). FS-220.
    pub fn dti_bvec_change_space(&mut self, mri: &mut Mri, desired: i32) -> Result<i32, Stop> {
        let current = mri.bvec_space;
        self.put_out(format!("DTIbvecChangeSpace(): {current} {desired}\n").as_bytes());
        let Some(mut g) = mri.bvecs.take() else {
            self.put_out(b"ERROR: DTIbvecChangeSpace(): bvec is NULL\n");
            return Ok(1);
        };
        let r = self.dti_change(mri, &mut g, current, desired);
        mri.bvecs = Some(g);
        r
    }

    fn dti_change(
        &mut self,
        mri: &mut Mri,
        g: &mut Matrix,
        current: i32,
        desired: i32,
    ) -> Result<i32, Stop> {
        if desired == current {
            return Ok(0);
        }
        if desired != 1 && desired != 2 {
            self.put_out(
                format!(
                    "ERROR: DTIbvecChangeSpace(): desired_bvec_space = {desired}, must be 1 or 2\n"
                )
                .as_bytes(),
            );
            return Ok(1);
        }
        if g.cols < 3 {
            if self.mode().reproduce() {
                self.note(
                    &FS_220,
                    format!(
                        "gradients of {} columns read and written across the rows (past the matrix: 0 read where no row wrote, a row's writes read back), as in FreeSurfer",
                        g.cols
                    ),
                );
            } else {
                self.note(
                    &FS_220,
                    format!(
                        "gradients of {} columns refused (FreeSurfer reads and writes past each row)",
                        g.cols
                    ),
                );
                self.put_out(
                    format!(
                        "ERROR: DTIbvecChangeSpace(): bvecs have {} columns, 3 needed\n",
                        g.cols
                    )
                    .as_bytes(),
                );
                return Ok(1);
            }
        }
        let mut cos = Matrix::zeros(4, 4, MATRIX_REAL);
        for (c, axis) in [mri.geom.x, mri.geom.y, mri.geom.z].iter().enumerate() {
            for (r, &v) in axis.iter().enumerate() {
                cos.set(r as i32 + 1, c as i32 + 1, v);
            }
        }
        cos.set(4, 4, 1.0);
        let m = if desired == 1 {
            Some(cos)
        } else {
            match self.matrix_inverse(Some(&cos), None)? {
                Returned::New(inv) => Some(inv),
                _ => None,
            }
        };
        if self.gdiag_no > 0 {
            self.put_out(
                format!(
                    "DTIbvecChangeSpace(): transforming gradient directions from {current} to {desired}\n"
                )
                .as_bytes(),
            );
            self.put_out(b"M------------------------------\n");
            self.matrix_print(Some(false), m.as_ref(), 5);
            self.put_out(b"------------------------------\n");
        }
        // FS-220's reading across the rows: places past the matrix's array read 0 until a row
        // writes there, then what it wrote (FreeSurfer reads back its own writes outside the
        // matrix)
        let mut past: Vec<f32> = Vec::new();
        let mut fourth = 1.0f32;
        for r in 1..=g.rows {
            let mut v = Matrix::zeros(4, 1, MATRIX_REAL);
            for c in 1..=3 {
                let x = match g.real_place(r, c) {
                    Some(i) if g.inside(Some(i)) => g.read(Some(i)),
                    Some(i) => {
                        let k = (i as usize).saturating_sub(g.data.len());
                        past.get(k).copied().unwrap_or(0.0)
                    }
                    None => 0.0,
                };
                v.set(c, 1, x);
            }
            v.set(4, 1, fourth);
            let Returned::New(p) = self.matrix_multiply_d(m.as_ref(), Some(&v), None)? else {
                break;
            };
            for c in 1..=3 {
                let x = p.at(c, 1);
                match g.real_place(r, c) {
                    Some(i) if g.inside(Some(i)) => {
                        g.write(Some(i), x);
                    }
                    Some(i) => {
                        let k = (i as usize).saturating_sub(g.data.len());
                        if past.len() <= k {
                            past.resize(k + 1, 0.0);
                        }
                        past[k] = x;
                    }
                    None => {}
                }
            }
            fourth = p.at(4, 1);
        }
        mri.bvec_space = desired;
        Ok(0)
    }
}
