// SPDX-License-Identifier: Apache-2.0
//! The greedy search (`specs/mris_fix_topology.md` §4f, 1 to 3): the likeliest edges first, each that crosses none before it; the
//! triangles they close, once for all defects; every face turned outwards.

use std::collections::HashSet;

use larmorx_fs_core::Process;

use super::arcs::Arc;
use super::corrected::{Corrected, corner};
use super::faces::{Triangle, is_turned, leaves_corner, looks_inwards};
use super::table::{Edge, Kind};

/// The edges of one defect taken from its table into the corrected surface. `list`: the defect's vertices there, the kept ones first;
/// `hull`: its hull's.
pub(crate) fn take_edges(
    c: &mut Corrected,
    list: &[u32],
    kept: usize,
    hull: &[u32],
    edges: &[Edge],
) {
    let arc =
        |c: &Corrected, v: u32, w: u32| Arc::new(&c.sphere[v as usize], &c.sphere[w as usize]);
    let mut there: Vec<([u32; 2], Arc)> = Vec::new();
    let mut done = HashSet::new();
    for &v in list[..kept].iter().chain(hull) {
        for &w in &c.near[v as usize] {
            if done.insert([v.min(w), v.max(w)]) {
                there.push(([v, w], arc(c, v, w)));
            }
        }
    }
    for e in edges {
        if e.kind == Kind::There {
            continue;
        }
        let [v, w] = e.ends.map(|k| list[k as usize]);
        let own = arc(c, v, w);
        let crossed = there
            .iter()
            .any(|(ends, o)| !ends.contains(&v) && !ends.contains(&w) && own.crosses(o));
        if crossed {
            continue;
        }
        c.near[v as usize].push(w);
        c.near[w as usize].push(v);
        there.push(([v, w], own));
    }
}

/// Whether three vertices are the corners of a face.
fn is_face(c: &Corrected, t: [u32; 3]) -> bool {
    c.corners[t[0] as usize].iter().any(|k| {
        let f = &c.faces[k.face()];
        f.contains(&t[1]) && f.contains(&t[2])
    })
}

/// Two corners of a face exchanged.
fn swap(c: &mut Corrected, f: usize, i: usize, j: usize) {
    c.faces[f].swap(i, j);
    let t = c.faces[f];
    for k in [i, j] {
        for q in &mut c.corners[t[k] as usize] {
            if q.face() == f {
                *q = corner(f, k);
            }
        }
    }
}

/// A face added behind the others, looking outwards.
fn add_face(c: &mut Corrected, t: [u32; 3]) {
    let f = c.faces.len();
    c.faces.push(t);
    for (k, &v) in t.iter().enumerate() {
        c.corners[v as usize].push(corner(f, k));
    }
    for k in 0..3 {
        let [at, q] = [&c.current, &c.sphere].map(|of| c.faces[f].map(|v| &of[v as usize]));
        if looks_inwards(at, q, k) {
            swap(c, f, (k + 2) % 3, (k + 1) % 3);
        }
    }
}

/// Every triangle around some vertices that is none of the surface's yet and holds no other vertex.
pub(crate) fn close(c: &mut Corrected, vertices: &[u32]) {
    for &v in vertices {
        for i in 0..c.near[v as usize].len() {
            let x = c.near[v as usize][i];
            for j in 0..c.near[v as usize].len() {
                let y = c.near[v as usize][j];
                if i == j || !c.near[x as usize].contains(&y) || is_face(c, [v, x, y]) {
                    continue;
                }
                let t = [v, x, y];
                let q = Triangle::new(t.map(|v| &c.sphere[v as usize]));
                let mut around = t.iter().flat_map(|&v| &c.near[v as usize]);
                if !around.any(|w| !t.contains(w) && q.holds(&c.sphere[*w as usize])) {
                    add_face(c, t);
                }
            }
        }
    }
}

/// Every face turned outwards on the sphere, and what still looks inwards told. Both are looked at after the surface was measured, which
/// moves a vertex whose faces' directions cancel a little.
pub(crate) fn orient(p: &mut Process, c: &mut Corrected) {
    let at = c.settled(c.sphere.clone());
    for f in 0..c.faces.len() {
        if is_turned(c.faces[f].map(|v| &at[v as usize])) {
            swap(c, f, 1, 2);
        }
    }
    let at = c.settled(at);
    let direction = |t: &[u32; 3]| {
        let [a, b, d] = t.map(|v| at[v as usize]);
        let (x, y): ([f32; 3], [f32; 3]) = (
            std::array::from_fn(|k| b[k] - a[k]),
            std::array::from_fn(|k| d[k] - a[k]),
        );
        [
            x[1] * y[2] - x[2] * y[1],
            x[2] * y[0] - x[0] * y[2],
            x[0] * y[1] - x[1] * y[0],
        ]
    };
    let out = |n: [f32; 3], q: &[f32; 4]| (n[0] * q[0] + n[1] * q[1]) + n[2] * q[2];
    let mut t = String::new();
    for (v, corners) in c.corners.iter().enumerate() {
        let mut n = [0f32; 3];
        for k in corners {
            let f = direction(&c.faces[k.face()]);
            let l = ((f[0] * f[0] + f[1] * f[1]) + f[2] * f[2]).sqrt();
            if l > 0.0 {
                (0..3).for_each(|a| n[a] += f[a] / l);
            }
        }
        if out(n, &at[v]) < 0.0 {
            t += &format!("vertex {v} seems to have inverted normal!\n");
        }
        for k in corners {
            let f = k.face();
            let q = c.faces[f].map(|v| &at[v as usize]);
            if is_turned(q) {
                t += &format!("face {f} seems to have negative area!\n");
            }
            if leaves_corner(q, k.place()) {
                t += &format!("face {f} seems to have inverted normal!\n");
            }
        }
    }
    if !t.is_empty() {
        p.put_out(t.as_bytes());
    }
}
