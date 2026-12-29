// SPDX-License-Identifier: Apache-2.0
//! A surface as a movie.byu text (`specs/freesurfer-surfio.md` §67, §63): two vertices a line, a face's last number below 0.

use std::io::Write;
use std::sync::Arc;

use larmorx_core::defects::{Defect, FS_141, FS_151, FS_152, FS_153, FS_154, FS_155};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop, codes};

use super::{Text, counts_fit, create, goes_on, no_line, refused, too_many_faces};
use crate::columns::Columns;
use crate::mesh::Mesh;
use crate::names::text;
use crate::surface::{Surface, kind};
use crate::write::put;

const WHO: &str = "mrisReadGeoFile";

/// `mrisReadGeoFile` (§67).
pub(crate) fn read(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
    let fp = match CFile::open_whole(name) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let msg = text(&[b"mrisReadGeoFile: could not open file ", name]);
            p.error_printf(codes::NO_FILE, &msg);
            return Ok(None);
        }
    };
    let mut t = Text(fp.rest());
    let Some(line) = t.line(100) else {
        return no_line(p, WHO, name);
    };
    let mut l = Text(&line);
    let n: Vec<i32> = std::iter::from_fn(|| l.int()).take(4).collect();
    let [_, nv, nf, ne] = n[..] else {
        let line = String::from_utf8_lossy(&line).into_owned();
        let what = format!("could not scan dimensions from '{line}'");
        return Ok(refused(p, WHO, name, &what));
    };
    let Some(sides) = ne.checked_div(nf) else {
        if p.mode().reproduce() {
            p.note(
                &FS_153,
                "FreeSurfer's arithmetic exception on a file of no faces",
            );
            return Err(Stop::Exit(136));
        }
        p.note(
            &FS_153,
            "a file of no faces refused (FreeSurfer divides by them)",
        );
        let what = format!("unsupported vertices/face: {ne} edges for {nf} faces.");
        return Ok(refused(p, WHO, name, &what));
    };
    if sides != 3 {
        return Ok(refused(
            p,
            WHO,
            name,
            &format!("unsupported vertices/face {sides}."),
        ));
    }
    let _ = t.line(200);
    counts_fit(p, nv, nf)?;
    let mut last = [0f32; 3];
    let mut position = Vec::with_capacity((nv as usize).min(1 << 24));
    for v in 0..nv {
        if !t.triple(&mut last) {
            let d = if v == 0 { &FS_151 } else { &FS_152 };
            if !goes_on(p, d, WHO, name, &format!("could not read vertex {v}")) {
                return Ok(None);
            }
        }
        if v % 2 == 1 {
            t.blanks();
        }
        position.push(last);
    }
    let mut faces = Vec::with_capacity((nf as usize).min(1 << 24));
    for f in 0..nf {
        let mut face = [0u32; 3];
        for (n, to) in face.iter_mut().enumerate() {
            let v = if n < 2 || t.mark(b'-') { t.int() } else { None };
            t.blanks();
            let v = v.unwrap_or(0).wrapping_sub(1);
            if v < 0 || v >= nv {
                let what = format!("face {f} vertex {n}: {v} is not a vertex of the surface");
                if p.mode().reproduce() {
                    p.note(&FS_154, "FreeSurfer's crash on a face outside the surface");
                    return Err(Stop::Exit(139));
                }
                p.note(&FS_154, "a face outside the surface refused (FreeSurfer counts it in memory outside the surface)");
                return Ok(refused(p, WHO, name, &what));
            }
            *to = v as u32;
        }
        face.swap(1, 2);
        faces.push(face);
    }
    if let Some(v) = too_many_faces(p, nv as usize, &faces) {
        return Ok(refused(
            p,
            WHO,
            name,
            &format!("vertex {v} is in more than 255 faces"),
        ));
    }
    let mut s = Surface::new(
        Arc::new(Mesh::new(nv as usize, faces)),
        Columns::from_triples(position.into_iter()),
    );
    s.kind = kind::GEO;
    s.name = name.to_vec();
    Ok(Some(s))
}

/// `mrisReadGeoFilePositions` (§67): the positions of another file of the same surface.
pub(crate) fn read_positions(p: &mut Process, s: &mut Surface, name: &[u8]) -> Result<i32, Stop> {
    let Some(other) = read(p, name)? else {
        return Ok(p.gerror);
    };
    let of = |s: &Surface| [s.mesh.vertices(), s.mesh.faces().len()];
    let ([n, m], [had, faces]) = (of(&other), of(s));
    if [n, m] != [had, faces] {
        p.note(
            &FS_155,
            "a file of other counts than the surface's refused (FreeSurfer reads it)",
        );
        let msg = text(&[
            b"mrisReadGeoFilePositions(",
            name,
            format!("): the file holds {n} vertices and {m} faces, the surface {had} and {faces}")
                .as_bytes(),
        ]);
        p.error_printf(codes::BAD_FILE, &msg);
        return Ok(codes::BAD_FILE);
    }
    s.position = other.position;
    Ok(0)
}

/// The vertices that were not taken out, numbered from 1 (0: taken out), and how many there are.
pub(super) fn numbers(s: &Surface) -> (Vec<u32>, usize) {
    let mut n = 0;
    let numbers = (0..s.mesh.vertices())
        .map(|v| {
            if s.ripped.as_ref().is_some_and(|r| r.vertices[v] != 0) {
                return 0;
            }
            n += 1;
            n
        })
        .collect();
    (numbers, n as usize)
}

/// The faces that were not taken out.
pub(super) fn faces(s: &Surface) -> impl Iterator<Item = (usize, [u32; 3])> + '_ {
    let kept = move |f: usize| s.ripped.as_ref().is_none_or(|r| r.faces[f] == 0);
    let faces = s.mesh.faces().iter().copied().enumerate();
    faces.filter(move |(f, _)| kept(*f))
}

/// FS-141: a face that stayed with a vertex that was taken out; the error's code, unless FreeSurfer's file is asked for.
pub(super) fn whole_faces(
    p: &mut Process,
    s: &Surface,
    number: &[u32],
    who: &str,
    name: &[u8],
) -> Option<i32> {
    const D: &Defect = &FS_141;
    let (f, v) =
        faces(s).find_map(|(f, t)| Some((f, *t.iter().find(|&&v| number[v as usize] == 0)?)))?;
    if p.mode().reproduce() {
        p.note(
            D,
            "a face of a vertex that was taken out written with 1 for it",
        );
        return None;
    }
    p.note(
        D,
        "a face of a vertex that was taken out refused (FreeSurfer writes memory contents)",
    );
    let msg = text(&[
        who.as_bytes(),
        b"(",
        name,
        format!("): face {f} has the ripped vertex {v}").as_bytes(),
    ]);
    p.error_printf(codes::BAD_PARM, &msg);
    Some(codes::BAD_PARM)
}

/// `MRISwriteGeo` (§63).
pub(crate) fn write(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    const WHO: &str = "MRISwriteGeo";
    let (number, nv) = numbers(s);
    if let Some(code) = whole_faces(p, s, &number, WHO, name) {
        return Ok(code);
    }
    let fp = match create(p, name, WHO) {
        Ok(f) => f,
        Err(code) => return Ok(code),
    };
    let nf = faces(s).count();
    let mut b = Vec::with_capacity(40 * nv + 24 * nf + 256);
    let _ = write!(b, "    1 {nv} {nf} {}\n    1 {nf}\n", 3 * nf);
    let there = s.position.triples().zip(&number).filter(|(_, n)| **n > 0);
    // (two to a line, a blank after the first of them, that of a last one alone too)
    for (k, (at, _)) in there.enumerate() {
        for (i, c) in at.into_iter().enumerate() {
            if i > 0 {
                b.push(b' ');
            }
            b.extend(sprintf_f64(b"%12.5e", c.into()));
        }
        b.push(if k % 2 == 0 { b' ' } else { b'\n' });
    }
    if nv % 2 == 1 {
        b.push(b'\n');
    }
    let of = |v: u32| number[v as usize].max(1);
    for (_, [i, j, k]) in faces(s) {
        let _ = writeln!(b, "{} {} -{}", of(i), of(k), of(j));
    }
    put(p, fp, &b);
    Ok(0)
}
