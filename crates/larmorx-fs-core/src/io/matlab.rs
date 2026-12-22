// SPDX-License-Identifier: Apache-2.0
//! MATLAB `.mat` files (§36 to §38): `MatFileWrite` and `MatlabWrite` (§36). FS-247: a complex
//! matrix is written as a complex one by default; with `reproduce` its first `rows * cols` floats
//! (real and imaginary parts interleaved) as a real one.

use larmorx_core::defects::FS_247;

use super::cstream::CFile;
use crate::maths::matrix::{MATRIX_COMPLEX, Matrix};
use crate::process::Process;
use crate::sse::widen;

/// A version 4 header: type 0, rows, columns, the imaginary flag, the name's length plus one.
fn header(rows: i32, cols: i32, imag: i32, name: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(20 + name.len() + 1);
    for v in [0, rows, cols, imag, name.len() as i32 + 1] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

/// The bytes before the first NUL.
fn cstr(b: &[u8]) -> &[u8] {
    super::format::cstr(b)
}

impl Process {
    /// Writes a version 4 file: `parts` holds each part's numbers in the file's order (column by
    /// column); 0, -1 when the file cannot be created (`errno` set), -2 or -3 when a write fails.
    fn mat_file_write_parts(
        &mut self,
        fname: &[u8],
        rows: i32,
        cols: i32,
        name: &[u8],
        parts: &[Vec<f64>],
    ) -> i32 {
        let mut fp = match CFile::open(cstr(fname), b"wb") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                return -1;
            }
        };
        let name = cstr(name);
        let imag = i32::from(parts.len() > 1);
        let h = header(rows, cols, imag, name);
        if fp.write_bytes(&h).1.is_some() {
            return -2;
        }
        let mut nb = name.to_vec();
        nb.push(0);
        if fp.write_bytes(&nb).1.is_some() {
            return -3;
        }
        let mut data = Vec::with_capacity(parts.iter().map(Vec::len).sum::<usize>() * 8);
        for part in parts {
            for v in part {
                data.extend_from_slice(&v.to_le_bytes());
            }
        }
        if fp.write_bytes(&data).1.is_some() {
            return -2;
        }
        match fp.close() {
            Ok(()) => 0,
            Err(e) => {
                self.errno = e;
                -2
            }
        }
    }

    /// `MatFileWrite(fname, data, rows, cols, name)` (§36): a version 4 file of one real matrix,
    /// element `(row, col)` the float `data[row * cols + col]` as a double, column by column.
    pub fn mat_file_write(
        &mut self,
        fname: &[u8],
        data: &[f32],
        rows: i32,
        cols: i32,
        name: &[u8],
    ) -> i32 {
        let mut part = Vec::new();
        for col in 0..cols.max(0) {
            for row in 0..rows.max(0) {
                let k = row as usize * cols as usize + col as usize;
                part.push(widen(data.get(k).copied().unwrap_or(0.0)));
            }
        }
        self.mat_file_write_parts(fname, rows, cols, name, &[part])
    }

    /// `MatlabWrite(mat, fname, name)` (§36): the matrix's numbers (name `matrix` when `None`); a
    /// complex matrix as a complex one (FS-247's correction; `reproduce`: its interleaved floats
    /// as a real one).
    pub fn matlab_write(&mut self, mat: &Matrix, fname: &[u8], name: Option<&[u8]>) -> i32 {
        let name = name.unwrap_or(b"matrix");
        let (rows, cols) = (mat.rows, mat.cols);
        if mat.kind == MATRIX_COMPLEX {
            self.note(
                &FS_247,
                if self.mode().reproduce() {
                    "a complex matrix written as a real one of its interleaved parts, as in FreeSurfer"
                } else {
                    "a complex matrix written as a complex one"
                },
            );
            if self.mode().reproduce() {
                let mut flat = Vec::with_capacity((rows * cols) as usize * 2);
                for i in 1..=rows {
                    for j in 1..=cols {
                        let (re, im) = mat.pair(i, j);
                        flat.push(re);
                        flat.push(im);
                    }
                }
                return self.mat_file_write(fname, &flat, rows, cols, name);
            }
            let (mut re, mut im) = (Vec::new(), Vec::new());
            for j in 1..=cols {
                for i in 1..=rows {
                    let (a, b) = mat.pair(i, j);
                    re.push(widen(a));
                    im.push(widen(b));
                }
            }
            return self.mat_file_write_parts(fname, rows, cols, name, &[re, im]);
        }
        let mut flat = Vec::with_capacity((rows.max(0) * cols.max(0)) as usize);
        for i in 1..=rows {
            for j in 1..=cols {
                flat.push(mat.at(i, j));
            }
        }
        self.mat_file_write(fname, &flat, rows, cols, name)
    }
}
