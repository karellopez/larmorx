// SPDX-License-Identifier: Apache-2.0
//! An icosahedron's text (`specs/freesurfer-surfio.md` §89, §63): numbered vertices, then numbered faces.

use std::io::Write;
use std::sync::Arc;

use larmorx_core::cscan::sscanf_i32;
use larmorx_core::defects::{FS_142, FS_361, FS_362};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop, codes};

use super::byu::{faces, numbers, whole_faces};
use super::{Text, create};
use crate::columns::Columns;
use crate::mesh::Mesh;
use crate::names::text;
use crate::surface::{Hemisphere, Surface};
use crate::write::put;

/// The numbers of a line, at most six.
fn floats(line: &[u8]) -> Vec<f32> {
    let mut t = Text(line);
    std::iter::from_fn(|| t.float()).take(6).collect()
}

/// The vertices and faces of the file.
struct Icosahedron {
    at: Vec<[f32; 3]>,
    faces: Vec<[i32; 3]>,
}

/// The file's numbers, or what is wrong with it.
fn parse(p: &mut Process, bytes: &[u8]) -> Result<Icosahedron, String> {
    const N: usize = 150;
    let mut t = Text(bytes);
    let count = |line: &Option<Vec<u8>>, what: &str| {
        line.as_ref()
            .and_then(|l| sscanf_i32(l))
            .ok_or_else(|| format!("the {what} count cannot be read"))
    };
    let first = t.line(N);
    let nv = count(&first, "vertex")?;
    let mut last = first;
    let room = |p: &mut Process, n: i32| {
        if n < 0 {
            p.errno = 12;
        }
        usize::try_from(n).map_err(|_| String::new())
    };
    let n = room(p, nv)?;
    let mut at = vec![[0f32; 3]; n];
    // (four numbers: the vertex's own number first; six: a position and a normal of the next vertex; any other line ends them)
    for read in 0..n {
        let Some(l) = t.line(N) else { break };
        let v = floats(&l);
        last = Some(l);
        let form = v.len();
        if !matches!(form, 4 | 6) {
            break;
        }
        let place = if form == 4 {
            v[0] as i64 - 1
        } else {
            read as i64
        };
        let Some(to) = usize::try_from(place).ok().and_then(|k| at.get_mut(k)) else {
            return Err(format!("vertex number {} is not one of {n}", place + 1));
        };
        let from = if form == 4 { &v[1..4] } else { &v[..3] };
        to.copy_from_slice(from);
    }
    // (at the end of the file the last line read is still there)
    let last = t.line(N).or(last);
    let nf = count(&last, "face")?;
    let m = room(p, nf)?;
    let mut faces = vec![[0i32; 3]; m];
    for read in 0..m {
        let Some(l) = t.line(N) else { break };
        let mut t = Text(&l);
        let v: Vec<i32> = std::iter::from_fn(|| t.int()).take(4).collect();
        let form = v.len();
        if !matches!(form, 3 | 4) {
            break;
        }
        let place = if form == 4 {
            i64::from(v[0]) - 1
        } else {
            read as i64
        };
        let Some(to) = usize::try_from(place).ok().and_then(|k| faces.get_mut(k)) else {
            return Err(format!("face number {} is not one of {m}", place + 1));
        };
        to.copy_from_slice(&v[form - 3..]);
    }
    for (f, t) in faces.iter().enumerate() {
        if let Some(v) = t.iter().find(|&&v| v < 1 || v > nv) {
            return Err(format!("face {f} has vertex {v} of {nv}"));
        }
    }
    Ok(Icosahedron { at, faces })
}

/// `ICOread` (§89).
pub(crate) fn read(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
    let ends = |p: &mut Process, code: i32, how: &str| {
        let msg = text(&[b"ICOreadOverAlloc(", name, b"): ", how.as_bytes()]);
        p.error_printf(code, &msg);
        Ok(None)
    };
    let fp = match CFile::open_whole(name) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let msg = text(&[b"read_icosahedron: could not open ", name]);
            p.error_printf(codes::NO_FILE, &msg);
            return ends(p, codes::NO_FILE, "could not open file");
        }
    };
    let ico = match parse(p, fp.rest()) {
        Ok(i) => i,
        Err(what) if what.is_empty() => {
            p.error_exit(
                codes::NO_MEMORY,
                b"read_ico: could not allocate vertex list",
            )?;
            return Ok(None);
        }
        Err(what) => {
            p.note(&FS_362, "an icosahedron's file that makes no sense refused");
            let msg = text(&[b"read_icosahedron(", name, b"): ", what.as_bytes()]);
            p.error_printf(codes::BAD_FILE, &msg);
            return ends(p, codes::BAD_FILE, "could not open file");
        }
    };
    let list: Vec<[u32; 3]> = ico
        .faces
        .iter()
        .map(|&[a, b, c]| [a, c, b].map(|v| v as u32 - 1))
        .collect();
    let mesh = Mesh::new(ico.at.len(), list).listed_by_faces();
    if mesh.corners().longest() > 255 {
        p.note(
            &FS_361,
            "an icosahedron with a vertex of more than 255 faces refused",
        );
        let v = (0..mesh.vertices()).find(|&v| mesh.corners().of(v).len() > 255);
        let msg = format!(
            "ICOread: vertex {} is in more than 255 faces",
            v.unwrap_or(0)
        );
        p.error_printf(codes::BAD_FILE, msg.as_bytes());
        return Ok(None);
    }
    let mut s = Surface::new(Arc::new(mesh), Columns::from_triples(ico.at.into_iter()));
    s.hemisphere = Hemisphere::Left;
    Ok(Some(s))
}

/// `MRISwriteICO` (§63).
pub(crate) fn write(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    const WHO: &str = "MRISwriteICO";
    let (number, nv) = numbers(s);
    if let Some(code) = whole_faces(p, s, &number, WHO, name) {
        return Ok(code);
    }
    let fp = match create(p, name, WHO) {
        Ok(f) => f,
        Err(code) => return Ok(code),
    };
    let own = nv == s.mesh.vertices() || !p.mode().reproduce();
    if nv < s.mesh.vertices() {
        let how = if own {
            "the numbers written above them"
        } else {
            "their numbers on the surface"
        };
        p.note(&FS_142, format!("the faces' vertices written by {how}"));
    }
    let nf = faces(s).count();
    let mut b = Vec::with_capacity(40 * (nv + nf) + 32);
    let _ = writeln!(b, "{nv:8}");
    for (at, n) in s.position.triples().zip(&number).filter(|(_, n)| **n > 0) {
        let _ = write!(b, "{n:8}");
        for c in at {
            b.extend(sprintf_f64(b" %8.4f", c.into()));
        }
        b.push(b'\n');
    }
    let _ = writeln!(b, "{nf:8}");
    let of = |v: u32| if own { number[v as usize] } else { v + 1 };
    for (k, (_, [i, j, l])) in faces(s).enumerate() {
        let _ = writeln!(b, "{:8} {:8} {:8} {:8}", k + 1, of(i), of(l), of(j));
    }
    put(p, fp, &b);
    Ok(0)
}
