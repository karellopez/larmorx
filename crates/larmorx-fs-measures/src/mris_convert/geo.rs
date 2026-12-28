// SPDX-License-Identifier: Apache-2.0
//! A surface, or what is left of it, as a movie.byu text (`.geo`, `specs/freesurfer-surfio.md` §63): two vertices a line, and after the first
//! of a line always a blank, the last one's of an odd number too (observed).

use std::io::Write;

use larmorx_fs_core::Process;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::process::codes;
use larmorx_fs_surf::Surface;

/// `MRISwriteGeo`: 0, or the error's code after a message.
pub(super) fn write(p: &mut Process, s: &Surface, name: &[u8]) -> i32 {
    let mut out = match std::fs::File::create(path_of(name)) {
        Ok(f) => f,
        Err(e) => {
            p.errno = errno_of(&e);
            let t = [b"MRISwriteGeo: could not open file ", name].concat();
            p.error_printf(codes::NO_FILE, &t);
            return codes::NO_FILE;
        }
    };
    let ripped = s.ripped.as_ref();
    // each vertex's number among those there are, from 1
    let mut count = 0;
    let there = |v: usize| ripped.is_none_or(|r| r.vertices[v] == 0);
    let number = |v: usize| {
        count += u32::from(there(v));
        if there(v) { count } else { 0 }
    };
    let number: Vec<u32> = (0..s.mesh.vertices()).map(number).collect();
    let faces = s.mesh.faces().iter().enumerate();
    let faces: Vec<[u32; 3]> = faces
        .filter(|(f, _)| ripped.is_none_or(|r| r.faces[*f] == 0))
        .map(|(_, q)| q.map(|v| number[v as usize].max(1)))
        .collect();
    let m = faces.len();
    let mut b = format!("    1 {count} {m} {}\n    1 {m}\n", 3 * m).into_bytes();
    let kept = s.position.triples().zip(&number).filter(|q| *q.1 > 0);
    for (k, (at, _)) in kept.enumerate() {
        let [x, y, z] = at.map(|c| sprintf_f64(b"%12.5e", c.into()));
        let end: &[u8] = if k % 2 == 0 { b" " } else { b"\n" };
        b.extend([&x[..], b" ", &y, b" ", &z, end].concat());
    }
    if count % 2 == 1 {
        b.push(b'\n');
    }
    for [i, j, k] in faces {
        b.extend(format!("{i} {k} -{j}\n").as_bytes());
    }
    if let Err(e) = out.write_all(&b) {
        p.errno = errno_of(&e);
    }
    0
}
