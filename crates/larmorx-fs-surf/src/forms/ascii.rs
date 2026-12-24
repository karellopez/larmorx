// SPDX-License-Identifier: Apache-2.0
//! A surface as text (`specs/freesurfer-surfio.md` §66, §54): `x y z rip` a vertex, `a b c rip` a face.

use std::io::Write;
use std::sync::Arc;

use larmorx_core::defects::{FS_151, FS_152};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop, codes};

use super::{Text, counts_fit, create, goes_on, no_line, refused, too_many_faces};
use crate::columns::Columns;
use crate::mesh::Mesh;
use crate::names::text;
use crate::surface::{Ripped, Surface};
use crate::write::put;

const WHO: &str = "mrisReadAsciiFile";

/// `mrisReadAsciiFile` (§66).
pub(crate) fn read(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
    let fp = match CFile::open_whole(name) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let msg = text(&[b"MRISreadAsciiFile: could not open file ", name]);
            p.error_printf(codes::NO_FILE, &msg);
            return Ok(None);
        }
    };
    let mut t = Text(fp.rest());
    let Some(line) = t.line(1024) else {
        return no_line(p, WHO, name);
    };
    let mut l = Text(&line);
    let (nv, nf) = (l.int(), l.int());
    if (nv.is_none() || nf.is_none())
        && !goes_on(p, &FS_151, WHO, name, "could not read the counts")
    {
        return Ok(None);
    }
    let (nv, nf) = (nv.unwrap_or(0), nf.unwrap_or(0));
    counts_fit(p, nv, nf)?;
    let (nv, nf) = (nv as usize, nf as usize);
    let mut rip = 0;
    let mut last = [0f32; 3];
    let mut position = Vec::with_capacity(nv.min(1 << 24));
    let mut ripped = Ripped::default();
    for v in 0..nv {
        let whole = t.triple(&mut last);
        let flag = if whole { t.int() } else { None };
        if let Some(r) = flag {
            rip = r;
        } else {
            let d = if v == 0 { &FS_151 } else { &FS_152 };
            if !goes_on(p, d, WHO, name, &format!("could not read vertex {v}")) {
                return Ok(None);
            }
        }
        position.push(last);
        ripped.vertices.push(rip as i8);
    }
    let mut faces = Vec::with_capacity(nf.min(1 << 24));
    for f in 0..nf {
        let mut face = [0u32; 3];
        let mut whole = true;
        for (n, to) in face.iter_mut().enumerate() {
            let v = t.int();
            t.blanks();
            whole &= v.is_some();
            let v = v.unwrap_or(0);
            if v < 0 || v as usize >= nv {
                let msg = text(&[
                    &p.progname.clone(),
                    format!(
                        ": face {f} vertex {n}: {v} -- out of range!!! Should be in [0 {}]",
                        nv as i64 - 1
                    )
                    .as_bytes(),
                ]);
                p.error_exit(codes::BAD_PARM, &msg)?;
                return Ok(None);
            }
            *to = v as u32;
        }
        if let Some(r) = t.int() {
            rip = r;
        } else {
            whole = false;
        }
        if !whole && !goes_on(p, &FS_152, WHO, name, &format!("could not read face {f}")) {
            return Ok(None);
        }
        faces.push(face);
        ripped.faces.push(rip as i8);
    }
    if let Some(v) = too_many_faces(p, nv, &faces) {
        return Ok(refused(
            p,
            WHO,
            name,
            &format!("vertex {v} is in more than 255 faces"),
        ));
    }
    let mut s = Surface::new(
        Arc::new(Mesh::new(nv, faces)),
        Columns::from_triples(position.into_iter()),
    );
    s.name = name.to_vec();
    if ripped.any() {
        s.ripped = Some(ripped);
    }
    Ok(Some(s))
}

/// `MRISwriteAscii` (§54).
pub(crate) fn write(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    let fp = match create(p, name, "MRISwriteAscii") {
        Ok(f) => f,
        Err(code) => return Ok(code),
    };
    let faces = s.mesh.faces();
    let mut b = Vec::with_capacity(40 * s.position.len() + 24 * faces.len() + 256);
    b.extend(text(&[b"#!ascii version of ", &s.name, b"\n"]));
    let _ = writeln!(b, "{} {}", s.position.len(), faces.len());
    let flag = |f: Option<&i8>| f.copied().unwrap_or(0);
    for (v, at) in s.position.triples().enumerate() {
        for c in at {
            b.extend(sprintf_f64(b"%f  ", c.into()));
        }
        let _ = writeln!(
            b,
            "{}",
            flag(s.ripped.as_ref().and_then(|r| r.vertices.get(v)))
        );
    }
    for (f, [i, j, k]) in faces.iter().enumerate() {
        let rip = flag(s.ripped.as_ref().and_then(|r| r.faces.get(f)));
        let _ = writeln!(b, "{i} {j} {k} {rip}");
    }
    put(p, fp, &b);
    Ok(0)
}
