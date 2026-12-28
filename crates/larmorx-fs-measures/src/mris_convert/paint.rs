// SPDX-License-Identifier: Apache-2.0
//! Paint files (`*.w`: numbers of some vertices) made of a text and the other way round (`specs/mris_convert.md` §2, step 1).

use std::fs::File;
use std::io::Write;

use larmorx_core::cscan::{strtof, strtol10};
use larmorx_core::defects::FS_1969;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::{CFile, errno_of};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::fgetl;
use larmorx_fs_core::{Process, Stop};

use super::PROGRAM;

/// The program's exit status when one of the names is a paint file's.
pub(super) fn between(p: &mut Process, input: &[u8], output: &[u8]) -> Result<Option<i32>, Stop> {
    let paint = |n: &[u8]| n.ends_with(b".w");
    let (to_paint, from_paint) = (paint(output), paint(input));
    if !to_paint && !from_paint {
        return Ok(None);
    }
    let what: &[u8] = if to_paint { b"w" } else { b"ascii w" };
    p.put_err(&[b"writing ", what, b" file ", output, b"...\n"].concat());
    let mut out = match File::create(path_of(output)) {
        Ok(f) => f,
        Err(e) => return refused(p, output, &e),
    };
    let mut fp = match CFile::open_whole(input) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            return cannot(p, input);
        }
    };
    let made = if to_paint {
        packed(p, fp.rest())?
    } else {
        told(p, &mut fp)
    };
    let _ = out.write_all(&made);
    Ok(Some(0))
}

fn refused(p: &mut Process, name: &[u8], e: &std::io::Error) -> Result<Option<i32>, Stop> {
    p.errno = errno_of(e);
    cannot(p, name)
}

fn cannot(p: &mut Process, name: &[u8]) -> Result<Option<i32>, Stop> {
    let t = [PROGRAM, b": Can't create file ", name, b"\n"].concat();
    p.error_exit(codes::NO_FILE, &t)?;
    Ok(Some(1))
}

/// The room of FreeSurfer's line.
const LINE: usize = 299;

/// A text's lines as a paint file: the first passed over, the number of vertices, then a vertex and its value a line.
fn packed(p: &mut Process, mut text: &[u8]) -> Result<Vec<u8>, Stop> {
    // (lines that are empty or begin with # do not count)
    let mut line = || fgetl(&mut text, LINE);
    let Some(second) = line().and_then(|_| line()) else {
        if p.mode().reproduce() {
            p.note(&FS_1969, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1969, "an error");
        let t = [
            PROGRAM,
            b": the text has no number of vertices in its second line\n",
        ]
        .concat();
        p.put_err(&t);
        return Err(Stop::Exit(255));
    };
    let n = strtol10(&second).0 as i32;
    let mut b = vec![0, 0];
    b.extend_from_slice(&n.to_be_bytes()[1..]);
    let (mut vertex, mut value) = (0i32, 0f32);
    let _ = value;
    for k in 1.. {
        let Some(line) = line() else {
            break;
        };
        let (v, used) = strtol10(&line);
        let (x, more) = strtof(&line[used..]);
        if used == 0 || more == 0 {
            let t = [
                PROGRAM,
                format!(": could not scan parms from line {k}: ").as_bytes(),
                &line,
                b".\n",
            ]
            .concat();
            p.error_printf(codes::BAD_FILE, &t);
            value = 0.0;
        } else {
            (vertex, value) = (v as i32, x);
        }
        b.extend_from_slice(&vertex.to_be_bytes()[1..]);
        b.extend(value.to_be_bytes());
    }
    Ok(b)
}

/// A paint file as text.
fn told(p: &mut Process, fp: &mut CFile) -> Vec<u8> {
    let mut time = 0;
    p.fread2(&mut time, fp);
    let mut t = sprintf_f64(b"%2.3f", f64::from(time) / 10.0);
    let mut n = 0;
    p.fread3(&mut n, fp);
    t.extend(format!("\n{n}\n").as_bytes());
    for _ in 0..n {
        let mut v = 0;
        p.fread3(&mut v, fp);
        t.extend(format!("{v}  ").as_bytes());
        let x = p.fread_float(fp);
        t.extend(sprintf_f64(b"%f", x.into()));
        t.push(b'\n');
    }
    t
}
