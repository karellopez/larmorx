// SPDX-License-Identifier: Apache-2.0
//! A defect made simply connected, so that one loop of vertices parts it from the rest of the surface, and defects inside others left out
//! (`specs/mris_topo_fixer.md` §2 step 8).

use larmorx_core::defects::FS_1545;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::Four;

use crate::mris_fix_topology::defects::Defect;

/// Where a vertex lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Open,
    Outside,
    Inside,
    Border,
}

fn refuse(p: &mut Process, why: &str) -> Stop {
    // (each message ends its line itself: observed of two of them)
    let _ = p.error_exit(codes::BAD_PARM, format!("{why}\n").as_bytes());
    Stop::Exit(codes::BAD_PARM & 255)
}

/// What the defect encloses joins it; of its border what no longer parts it from the outside joins it too.
pub(crate) fn enclose(
    p: &mut Process,
    d: &mut Defect,
    mesh: &Mesh,
    at: &[Four],
) -> Result<(), Stop> {
    let near = mesh.neighbours();
    let mut side = vec![Side::Open; at.len()];
    d.vertices
        .iter()
        .for_each(|&v| side[v as usize] = Side::Inside);
    d.border
        .iter()
        .for_each(|&v| side[v as usize] = Side::Border);
    // the regions of the other vertices, the largest the outside
    let mut region = vec![0u32; at.len()];
    let mut sizes: Vec<usize> = Vec::new();
    let mut open: Vec<u32> = Vec::new();
    for v in 0..at.len() {
        if side[v] != Side::Open || region[v] != 0 {
            continue;
        }
        let k = sizes.len() as u32 + 1;
        region[v] = k;
        open.push(v as u32);
        let mut n = 0;
        while let Some(u) = open.pop() {
            n += 1;
            for &w in near.of(u as usize) {
                if side[w as usize] == Side::Open && region[w as usize] == 0 {
                    region[w as usize] = k;
                    open.push(w);
                }
            }
        }
        sizes.push(n);
    }
    let Some(most) = sizes.iter().copied().max() else {
        return Err(refuse(
            p,
            "0 labels found in mrisSegmentConnectedComponents",
        ));
    };
    let outside = sizes.iter().position(|&n| n == most).unwrap_or(0) as u32 + 1;
    let mut inner: Vec<u32> = Vec::new();
    for (v, side) in side
        .iter_mut()
        .enumerate()
        .filter(|(_, s)| **s == Side::Open)
    {
        *side = if region[v] == outside {
            Side::Outside
        } else {
            inner.push(v as u32);
            Side::Inside
        };
    }
    inner.append(&mut d.vertices);
    d.vertices = inner;
    // the border that stays: beside another of it, with the outside on one hand and the inside on the other
    let mut edges: Vec<[u32; 2]> = Vec::new();
    let mut ends = 0;
    let (mut stays, mut joins) = (Vec::new(), Vec::new());
    for &b in &d.border {
        let mut parts = false;
        for &q in near.of(b as usize) {
            if side[q as usize] != Side::Border {
                continue;
            }
            let (mut out, mut inn) = (None, None);
            for c in mesh.corners().of(b as usize) {
                let t = mesh.faces()[c.face()];
                if !t.contains(&q) {
                    continue;
                }
                let others = || t.iter().copied().filter(|&v| v != b && v != q);
                let is_out = |v: &u32| side[*v as usize] == Side::Outside;
                out = others().find(is_out).or(out);
                inn = others().find(|v| !is_out(v)).or(inn);
            }
            let (Some(o), Some(i)) = (out, inn) else {
                continue;
            };
            parts = true;
            ends += 1;
            if edges.iter().any(|e| e.contains(&b) && e.contains(&q)) {
                continue;
            }
            let less = |v: u32, w: u32| -> [f32; 3] {
                std::array::from_fn(|k| at[v as usize][k] - at[w as usize][k])
            };
            let (a, c) = (less(q, b), less(i, o));
            let n = [
                a[1] * c[2] - a[2] * c[1],
                a[2] * c[0] - a[0] * c[2],
                a[0] * c[1] - a[1] * c[0],
            ];
            let (u, v) = (&at[b as usize], &at[q as usize]);
            let turned = ((u[0] + v[0]) * n[0] + (u[1] + v[1]) * n[1]) + (u[2] + v[2]) * n[2];
            edges.push(if turned < 0.0 { [q, b] } else { [b, q] });
        }
        if parts { &mut stays } else { &mut joins }.push(b);
    }
    const WHO: &str = "mrisSimplyConnectedDefect : ";
    if stays.len() as i64 != ends / 2 {
        return Err(refuse(p, &format!("{WHO}euler number of loop is not 0!")));
    }
    d.vertices.append(&mut joins);
    d.border = stays;
    d.kept = vec![true; d.vertices.len()];
    one_ring(&edges, d.border.len()).map_err(|why| refuse(p, &format!("{WHO}{why}")))
}

/// Whether the edges of a border are one ring.
fn one_ring(edges: &[[u32; 2]], border: usize) -> Result<(), &'static str> {
    let other = |e: &[u32; 2], v: u32| if e[0] == v { e[1] } else { e[0] };
    let start = "initialization of the closed loop";
    let Some(&[first, second]) = edges.first() else {
        return Err(start);
    };
    let Some(e) = edges[1..].iter().find(|e| e.contains(&second)) else {
        return Err(start);
    };
    let mut met = std::collections::HashSet::from([first, second]);
    let (mut before, mut at) = (second, other(e, second));
    let mut n = 2;
    while at != first {
        if !met.insert(at) {
            return Err("loop self-intersecting");
        }
        n += 1;
        let Some(e) = edges
            .iter()
            .find(|e| e.contains(&at) && !e.contains(&before))
        else {
            return Err("propagation of the closed loop");
        };
        (before, at) = (at, other(e, at));
    }
    if n < border {
        return Err("loop smaller than border");
    }
    Ok(())
}

/// The defects that lie in no later one. Each keeps the number it was given.
pub(crate) fn apart(
    p: &mut Process,
    n: usize,
    mut all: Vec<(usize, Defect)>,
) -> Vec<(usize, Defect)> {
    loop {
        let mut of = vec![0u32; n];
        let mut inside = None;
        'look: for (i, (_, d)) in all.iter().enumerate() {
            for &v in &d.vertices {
                let of = &mut of[v as usize];
                if *of != 0 {
                    inside = Some((*of as usize - 1, i));
                    break 'look;
                }
                *of = i as u32 + 1;
            }
        }
        let Some((j, i)) = inside else {
            return all;
        };
        p.put_err(format!("  -removing defect {j} (overlapping defect {i})\n").as_bytes());
        all.remove(j);
        if j > 0 {
            p.note(&FS_1545, "a defect inside a later one");
            if p.mode().reproduce() {
                all.clear();
            }
        }
    }
}
