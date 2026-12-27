// SPDX-License-Identifier: Apache-2.0
//! Registration files, the rest (§75): tkregister's `register.dat` printed and written, and MNI's `.xfm`
//! files as the `regio` functions read and write them. FS-422 (a file left open) shows in nothing: the
//! file is closed here.

use super::CFile;
use crate::clib::printf::sprintf_f64;
use crate::clib::strerror;
use crate::labels::lines::Lines;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::maths::mfiles::{CStream, Call};
use crate::process::{Process, Stop};
use crate::sse;
use crate::strings::c_str;
use crate::volume::ltaread::RegisterRead;

/// The first line of an `.xfm` file.
const MNI: &[u8] = b"MNI Transform File";

/// What a `register.dat` holds besides its matrix.
#[derive(Clone, Copy, Debug)]
pub struct RegisterInfo<'a> {
    pub subject: Option<&'a [u8]>,
    pub inplane: f32,
    pub betplane: f32,
    pub intensity: f32,
    /// The rounding method (`float2int`: 0 round, 1 floor, 2 tkregister).
    pub method: i32,
}

/// What `regio_read_mincxfm` gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MincXfmRead {
    /// 0, or 1 after its message.
    pub status: i32,
    /// The matrix as far as it was read (none before its first number).
    pub matrix: Option<Matrix>,
    /// The file's information line, when it was asked for.
    pub info: Option<Vec<u8>>,
}

fn row(b: &mut Vec<u8>, m: &Matrix, r: i32, fmt: &[u8]) {
    for c in 1..=4 {
        b.extend_from_slice(&sprintf_f64(fmt, sse::widen(m.at(r, c))));
        b.push(b' ');
    }
}

impl Process {
    /// `<function>: <errno's text>` on standard error.
    fn regio_perror(&mut self, function: &str) {
        let m = format!("{function}: {}\n", strerror(self.errno));
        self.errno_after_perror();
        self.put_err(m.as_bytes());
    }

    /// `regio_print_register(stream, ...)` (§75): the text, and the function's value (an unknown method
    /// prints its message on standard output).
    pub fn regio_register_text(&mut self, r: &RegisterInfo<'_>, m: &Matrix) -> (Vec<u8>, i32) {
        let mut b = match r.subject.map(c_str) {
            Some(s) if !s.is_empty() => s.to_vec(),
            _ => b"subject-unknown".to_vec(),
        };
        b.push(b'\n');
        for v in [r.inplane, r.betplane, r.intensity] {
            b.extend_from_slice(&sprintf_f64(b"%f", sse::widen(v)));
            b.push(b'\n');
        }
        for k in 1..=3 {
            row(&mut b, m, k, b"%18.15e");
            b.push(b'\n');
        }
        b.extend_from_slice(b"0 0 0 1\n");
        let method: &[u8] = match r.method {
            0 => b"round\n",
            1 => b"floor\n",
            2 => b"tkregister\n",
            _ => return (b, 1),
        };
        b.extend_from_slice(method);
        (b, 0)
    }

    fn regio_unknown_method(&mut self, method: i32) {
        self.put_out(
            format!("ERROR: regio_print_register: f2i code = {method}, unrecoginized\n").as_bytes(),
        );
    }

    /// `regio_print_register(stdout, ...)` (§75).
    pub fn regio_print_register(&mut self, r: &RegisterInfo<'_>, m: &Matrix) -> i32 {
        let (b, status) = self.regio_register_text(r, m);
        self.put_out(&b);
        if status != 0 {
            self.regio_unknown_method(r.method);
        }
        status
    }

    /// `regio_write_register(name, ...)` (§75).
    pub fn regio_write_register(&mut self, name: &[u8], r: &RegisterInfo<'_>, m: &Matrix) -> i32 {
        let Some(fp) = self.regio_create(name, "regio_write_register") else {
            return 1;
        };
        let (b, status) = self.regio_register_text(r, m);
        if status != 0 {
            self.regio_unknown_method(r.method);
        }
        self.regio_finish(fp, &b);
        0
    }

    fn regio_create(&mut self, name: &[u8], function: &str) -> Option<CFile> {
        match CFile::open(c_str(name), b"w") {
            Ok(fp) => Some(fp),
            Err(e) => {
                self.errno = e;
                self.regio_perror(function);
                None
            }
        }
    }

    fn regio_finish(&mut self, mut fp: CFile, text: &[u8]) {
        if let (_, Some(e)) = fp.write_bytes(text) {
            self.errno = e;
        }
        if let Err(e) = fp.close() {
            self.errno = e;
        }
    }

    /// `regio_read_mincxfm(name, &R, fileinfo)` (§75); `info`: the file's information line is asked for.
    pub fn regio_read_mincxfm(&mut self, name: &[u8], info: bool) -> MincXfmRead {
        let name = c_str(name);
        let mut got = MincXfmRead {
            status: 1,
            ..MincXfmRead::default()
        };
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
                self.regio_perror("regio_read_mincxfm");
                self.put_out(&[b"ERROR: could not read ", name, b"\n"].concat());
                return got;
            }
        };
        // the two texts are the line buffer's, whatever `fgetl` gives
        let mut lines = Lines::new(&text);
        let (_, held) = lines.fgetl_buffer(900);
        let held = held.unwrap_or_default();
        if !held.starts_with(MNI) {
            self.put_out(&[b"ERROR: ", name, b" does not start as 'MNI Transform File'"].concat());
            return got;
        }
        let second = lines.fgetl_buffer(900).1.unwrap_or(held);
        if info {
            self.put_out(&[b"\n", second, b"\n\n"].concat());
            got.info = Some(second.to_vec());
        } else {
            self.put_out(b"Not reading in xfm fileinfo\n");
        }
        // the numbers: from the last three lines on
        let mut lines = Lines::new(&text);
        let mut starts = Vec::new();
        loop {
            let at = text.len() - lines.rest().len();
            if lines.fgets(1000).is_none() {
                break;
            }
            starts.push(at);
        }
        let from = starts.len().saturating_sub(3);
        let mut s = CStream::new(text);
        s.seek(starts.get(from).copied().unwrap_or(0));
        let m = got.matrix.insert(Matrix::zeros(4, 4, MATRIX_REAL));
        for r in 0..3 {
            for c in 0..4 {
                let Some(v) = Call::new().f(self, &mut s) else {
                    self.regio_perror("regio_read_mincxfm()");
                    let m = format!("Error reading R[{r}][{c}] from ");
                    self.put_err(&[m.as_bytes(), name, b"\n"].concat());
                    return got;
                };
                m.set(r + 1, c + 1, v);
            }
        }
        m.set(4, 4, 1.0);
        got.status = 0;
        got
    }

    /// `regio_write_mincxfm(name, R, fileinfo)` (§75).
    pub fn regio_write_mincxfm(&mut self, name: &[u8], m: &Matrix, info: Option<&[u8]>) -> i32 {
        let Some(fp) = self.regio_create(name, "regio_write_mincxfm") else {
            self.put_out(&[b"Could open ", c_str(name), b" for writing\n"].concat());
            return 1;
        };
        let mut b = [MNI, b"\n"].concat();
        if let Some(i) = info {
            b.extend_from_slice(&[b"% ", c_str(i), b"\n"].concat());
        }
        b.extend_from_slice(b"% This file was created by ");
        b.extend_from_slice(c_str(&self.progname));
        b.extend_from_slice(b"\n% ");
        b.extend_from_slice(&self.current_date_time(true));
        b.extend_from_slice(b"\n\nTransform_Type = Linear;\nLinear_Transform =\n");
        for r in 1..=3 {
            row(&mut b, m, r, b"%e");
            b.extend_from_slice(if r < 3 { b"\n" } else { b";\n" });
        }
        self.regio_finish(fp, &b);
        0
    }

    /// `regio_read_registermat(name)` (§75): §46's matrix, or none.
    pub fn regio_read_registermat(&mut self, name: &[u8]) -> Result<Option<Matrix>, Stop> {
        let mut got = RegisterRead::default();
        Ok(match self.read_register(name, &mut got)? {
            0 => got.matrix,
            _ => None,
        })
    }
}
