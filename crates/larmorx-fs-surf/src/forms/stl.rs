// SPDX-License-Identifier: Apache-2.0
//! A surface as an STL file, binary or text (`specs/freesurfer-surfio.md` §70, §71): triangles without shared vertices, which
//! the reader joins where their coordinates are equal.

use std::collections::HashMap;
use std::sync::Arc;

use larmorx_core::cscan::is_c_space;
use larmorx_core::defects::{FS_151, FS_152, FS_157, FS_159, FS_160};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop};

use super::{Text, too_many_faces};
use crate::columns::Columns;
use crate::mesh::Mesh;
use crate::names::text;
use crate::surface::Surface;
use crate::write::put;

/// An error's line, nothing read.
fn fail(p: &mut Process, name: &[u8], kind: &[u8], what: &[u8]) -> Result<Option<Surface>, Stop> {
    p.put_err(&text(&[b"error: ", kind, b"STL file ", name, what, b"\n"]));
    Ok(None)
}

/// The corners of the facets in the file's order.
#[derive(Default)]
struct Facets {
    /// Where each facet's corners begin.
    start: Vec<usize>,
    corners: Vec<[f32; 3]>,
}

/// `mrisReadSTL` (§70).
pub(crate) fn read(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
    let fp = match CFile::open_whole(name) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            return Ok(None);
        }
    };
    let bytes = fp.rest();
    let number = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let count = (bytes.len() >= 84).then(|| number(&bytes[80..]));
    let binary = count.filter(|n| n.wrapping_mul(50).wrapping_add(84) == bytes.len() as u32);
    let facets = if let Some(n) = binary {
        let n = n as usize;
        if 84 + 50 * n != bytes.len() {
            if !p.mode().reproduce() {
                p.note(&FS_160, "a count that does not fit the file refused");
                let what = format!(": {n} triangles do not fit in its {} bytes", bytes.len());
                return fail(p, name, b"", what.as_bytes());
            }
            p.note(
                &FS_160,
                "a count that does not fit the file: the triangles past its end read as 0",
            );
        }
        let mut f = Facets::default();
        for k in 0..n {
            f.start.push(3 * k);
            let b = bytes.get(84 + 50 * k..134 + 50 * k);
            for c in 0..3 {
                f.corners.push(match b {
                    Some(b) => [0, 4, 8].map(|i| f32::from_bits(number(&b[12 + 12 * c + i..]))),
                    None => [0.0; 3],
                });
            }
        }
        f
    } else {
        match lines(p, name, bytes)? {
            Some(f) => f,
            None => return Ok(None),
        }
    };
    let n = facets.start.len();
    let end = |k: usize| {
        facets
            .start
            .get(k + 1)
            .copied()
            .unwrap_or(facets.corners.len())
    };
    let not_triangles = |p: &mut Process| {
        p.put_err(b"error: STL file does not appear to represent a triangular mesh\n");
        Err(Stop::Exit(1))
    };
    if facets.start.first().is_some_and(|&s| s > 0) || (n == 0 && !facets.corners.is_empty()) {
        return not_triangles(p);
    }
    if (0..n).any(|k| end(k) - facets.start[k] > 3) {
        return not_triangles(p);
    }
    if let Some(k) = (0..n).find(|&k| end(k) - facets.start[k] < 3) {
        if p.mode().reproduce() {
            p.note(
                &FS_159,
                "FreeSurfer's crash on a facet of fewer than three corners",
            );
            return Err(Stop::Exit(139));
        }
        p.note(
            &FS_159,
            "a facet of fewer than three corners refused (FreeSurfer crashes)",
        );
        let what = format!(": facet {k} has fewer than three vertices");
        return fail(p, name, b"", what.as_bytes());
    }
    // a corner is the first one before it of equal coordinates
    let mut place = HashMap::with_capacity(facets.corners.len() / 5);
    let mut position: Vec<[f32; 3]> = Vec::new();
    let mut faces = vec![[0u32; 3]; n];
    for (to, c) in faces.as_flattened_mut().iter_mut().zip(&facets.corners) {
        let new = position.len() as u32;
        let v = if c.iter().any(|x| x.is_nan()) {
            new
        } else {
            *place.entry(c.map(|x| (x + 0.0).to_bits())).or_insert(new)
        };
        if v == new {
            position.push(*c);
        }
        *to = v;
    }
    if let Some(v) = too_many_faces(p, position.len(), &faces) {
        p.note(&FS_157, "a vertex of more than 255 faces refused");
        let what = format!(": vertex {v} is in more than 255 faces");
        return fail(p, name, b"", what.as_bytes());
    }
    let mut s = Surface::new(
        Arc::new(Mesh::new(position.len(), faces)),
        Columns::from_triples(position.into_iter()),
    );
    s.name = name.to_vec();
    Ok(Some(s))
}

/// A text file's facets.
fn lines(p: &mut Process, name: &[u8], bytes: &[u8]) -> Result<Option<Facets>, Stop> {
    let mut t = Text(bytes);
    let mut f = Facets::default();
    let mut solids = 0;
    let mut last = [0f32; 3];
    let mut any = false;
    while let Some(line) = t.whole_line(1024) {
        let start = line.iter().position(|&c| !is_c_space(c)).unwrap_or(0);
        let l = &line[start..];
        let words: &[&[u8]] = match l.first() {
            Some(b'v') => &[b"vertex"],
            Some(b'f') => &[b"facet", b"normal"],
            Some(b's') => {
                solids += 1;
                if solids > 1 {
                    return fail(p, name, b"", b" contains multiple solids!").map(|_| None);
                }
                continue;
            }
            Some(b'e' | b'o') => continue,
            _ => {
                let what = text(&[b" contains unrecognized line: ", &line]);
                return fail(p, name, b"ASCII ", &what).map(|_| None);
            }
        };
        let mut n = Text(l);
        let named = words.iter().all(|w| {
            n.blanks();
            let there = n.0.starts_with(w);
            if there {
                n.0 = &n.0[w.len()..];
            }
            there
        });
        if !(named && n.triple(&mut last)) {
            let d = if any { &FS_152 } else { &FS_151 };
            if !p.mode().reproduce() {
                p.note(
                    d,
                    "a line whose numbers cannot be read refused (FreeSurfer goes on)",
                );
                let what = text(&[b": could not read the numbers of line ", &line]);
                return fail(p, name, b"ASCII ", &what).map(|_| None);
            }
            p.note(
                d,
                "a line whose numbers cannot be read: the numbers before them taken",
            );
        }
        any = true;
        if words.len() == 2 {
            f.start.push(f.corners.len());
        } else {
            f.corners.push(last);
        }
    }
    Ok(Some(f))
}

/// `mrisWriteSTL` (§71): 1 when it wrote the file, 0 when it cannot be made.
pub(crate) fn write(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    let normals = s.face_normals();
    let fp = match CFile::open(name, b"wb") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            return Ok(0);
        }
    };
    let faces = s.mesh.faces();
    let at: Vec<[f32; 3]> = s.position.triples().collect();
    let mut b = vec![0; 80];
    b[..15].copy_from_slice(b"freesurfer mesh");
    b.reserve(4 + 50 * faces.len());
    b.extend((faces.len() as u32).to_le_bytes());
    for (n, f) in normals.iter().zip(faces) {
        let corners = f.map(|v| at[v as usize]);
        for v in n.iter().chain(corners.as_flattened()) {
            b.extend(v.to_le_bytes());
        }
        b.extend(*b"0\0");
    }
    put(p, fp, &b);
    Ok(1)
}
