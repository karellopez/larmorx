// SPDX-License-Identifier: Apache-2.0
//! `mris_extract_main_component` (`specs/mris_extract_main_component.md`): of a surface in several pieces the one with the most vertices.

use std::sync::Arc;

use larmorx_core::defects::{FS_1396, FS_1397};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add32, div32};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Columns, Mesh, Surface, read, write};

use crate::{stands_whole, was_written};

const HELP: &[u8] = include_bytes!("mris_extract_main_component.help.txt");

/// A piece: its vertices, twice its edges, its faces, and the sum of its vertices' places.
#[derive(Clone, Copy, Debug, Default)]
struct Piece {
    vertices: i64,
    ends: i64,
    faces: i64,
    sum: [f32; 3],
}

impl Piece {
    fn euler(&self) -> i64 {
        self.vertices - self.ends / 2 + self.faces
    }

    fn told(&self) -> String {
        let (v, e, f) = (self.vertices, self.ends / 2, self.faces);
        format!("X={} [v={v},e={e},f={f}]", self.euler())
    }
}

/// The piece each vertex lies in, by its number from 0, and how many there are.
pub(crate) fn pieces(mesh: &Mesh) -> (Vec<u32>, usize) {
    const NONE: u32 = u32::MAX;
    let near = mesh.neighbours();
    let mut of = vec![NONE; mesh.vertices()];
    let mut count = 0;
    let mut open = Vec::new();
    for v in 0..of.len() {
        if of[v] != NONE {
            continue;
        }
        of[v] = count;
        open.push(v as u32);
        while let Some(u) = open.pop() {
            for &w in near.of(u as usize) {
                if of[w as usize] == NONE {
                    of[w as usize] = count;
                    open.push(w);
                }
            }
        }
        count += 1;
    }
    (of, count as usize)
}

/// The pieces as FreeSurfer counts them, whose marks are 16-bit numbers (FS-1397): from the 32,768th on no vertex joins its piece, and a
/// mark that has come round is an earlier piece's.
fn marked(of: &[u32]) -> (Vec<u32>, usize) {
    const MOST: u32 = i16::MAX as u32;
    let mut count = MOST;
    let marks = of
        .iter()
        .map(|&k| {
            if k < MOST {
                return k;
            }
            count += 1;
            // (the mark as a number from 0; one that stands for no piece is larger than any)
            let mark = count as i16;
            if mark > 0 { mark as u32 - 1 } else { u32::MAX }
        })
        .collect();
    (marks, count as usize)
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let [name, input, output, ..] = argv else {
        p.put_out(HELP);
        return Ok(255);
    };
    let Some(s) = read::mris_read(p, input, true)? else {
        let t = [&name[..], b": could not load surface ", input].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(255);
    };
    stands_whole(p, &s)?;
    p.put_err(b"\ncounting number of connected components...");
    let mesh = &s.mesh;
    let (found, mut count) = pieces(mesh);
    // (each piece is counted as it is found, by its number: one whose mark is another number has nothing)
    let mut counted = count as u32;
    let mut marks = None;
    if count > i16::MAX as usize {
        let what = "more than 32,767 pieces, whose marks are 16-bit numbers";
        p.note(&FS_1397, what);
        if p.mode().reproduce() {
            let m = marked(&found);
            (marks, count, counted) = (Some(m.0), m.1, i16::MAX as u32);
        }
    }
    let mut all = vec![Piece::default(); count];
    let near = mesh.neighbours();
    for ((&k, at), v) in found.iter().zip(s.position.triples()).zip(0..) {
        if let Some(k) = all.get_mut(k as usize).filter(|_| k < counted) {
            k.vertices += 1;
            k.ends += near.of(v).len() as i64;
            for (s, c) in k.sum.iter_mut().zip(at) {
                *s = add32(*s, c);
            }
        }
    }
    for t in mesh.faces() {
        let k = found[t[0] as usize];
        if let Some(k) = all.get_mut(k as usize).filter(|_| k < counted) {
            k.faces += 1;
        }
    }
    let mut whole = Piece::default();
    let mut euler = 0;
    let mut text = Vec::new();
    for (k, piece) in all.iter().enumerate() {
        let n = piece.vertices.max(1);
        text.extend(
            format!(
                "\n   {n} voxel in cpt #{}: {} located at (",
                k + 1,
                piece.told()
            )
            .bytes(),
        );
        for (a, &c) in piece.sum.iter().enumerate() {
            let c = div32(c, piece.vertices as f32);
            text.extend(sprintf_f64(b"%f", c.into()));
            text.extend(if a < 2 { &b", "[..] } else { b")" });
        }
        euler += piece.euler();
        whole.vertices += piece.vertices;
        whole.ends += piece.ends / 2 * 2;
        whole.faces += piece.faces;
    }
    let (v, e, f) = (whole.vertices, whole.ends / 2, whole.faces);
    text.extend(format!("\nFor the whole surface: X={euler} [v={v},e={e},f={f}]").bytes());
    let main = (0..count).fold(0, |b, k| {
        if all[k].vertices > all[b].vertices {
            k
        } else {
            b
        }
    });
    if count < 2 {
        text.extend(b"\nOne single component has been found\nnothing to do");
    } else {
        let n = all[main].vertices;
        let t = format!(
            "\n{count} components have been found\nkeeping component #{} with {n} vertices",
            main + 1
        );
        text.extend(t.bytes());
    }
    p.put_err(&text);
    let kept = alone(&s, marks.as_ref().unwrap_or(&found), main as u32);
    let code = write::mris_write(p, &kept, output)?;
    if !was_written(p, output, code) {
        p.note(&FS_1396, "a surface that could not be written");
        if p.mode().fix() {
            p.put_err(b"\n");
            return Ok(1);
        }
    }
    p.put_err(b"\ndone\n\n");
    Ok(0)
}

/// One piece as a surface of its own, with the volume's geometry and nothing of how the whole was made.
pub(crate) fn alone(s: &Surface, of: &[u32], main: u32) -> Surface {
    let mut to = vec![u32::MAX; of.len()];
    let mut at: [Vec<f32>; 3] = Default::default();
    let mut n = 0;
    for (v, q) in s.position.triples().enumerate() {
        if of[v] == main {
            to[v] = n;
            n += 1;
            for (at, c) in at.iter_mut().zip(q) {
                at.push(c);
            }
        }
    }
    let inside = |t: &&[u32; 3]| t.iter().all(|&v| of[v as usize] == main);
    let faces = s.mesh.faces().iter().filter(inside);
    let faces = faces.map(|t| t.map(|v| to[v as usize])).collect();
    let mesh = Mesh::new(n as usize, faces);
    let [x, y, z] = at;
    Surface {
        geometry: s.geometry.clone(),
        real_ras: s.real_ras,
        file_real_ras: s.file_real_ras,
        // (nobody works out how its faces look: an STL file has zeros there)
        face_normal: Some(vec![[0.0; 3]; mesh.faces().len()]),
        ..Surface::new(Arc::new(mesh), Columns { x, y, z })
    }
}
