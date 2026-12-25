// SPDX-License-Identifier: Apache-2.0
//! A defect's possible edges (`specs/mris_fix_topology.md` §4 step 7): every pair of its kept vertices and its border's, by how unlike the
//! image along it is to the edge between gray and white.

use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

use super::arcs::Arc;
use super::corrected::Corrected;
use super::defects::Defect;
use super::grid::Image;
use super::statistics::Intensities;

/// What a possible edge is on the corrected surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// None.
    New,
    /// Already an edge of it.
    There,
    /// One of the given surface that was cut out.
    Given,
}

/// A possible edge between two of a defect's vertices, by their places in its list: the kept ones, then the border.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Edge {
    pub ends: [u32; 2],
    pub cost: f32,
    pub kind: Kind,
}

/// A vertex's normal on the given surface's original positions, each face by the sine of its angle there.
fn normal(mesh: &Mesh, at: &[Four], v: u32) -> [f32; 3] {
    let unit = |a: [f32; 3]| {
        let l = ((a[0] * a[0] + a[1] * a[1]) + a[2] * a[2]).sqrt();
        if l > 0.0 { a.map(|c| c / l) } else { a }
    };
    let less = |a: &Four, b: &Four| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let mut n = [0f32; 3];
    for c in mesh.corners().of(v as usize) {
        let (t, k) = (mesh.faces()[c.face()], c.place());
        let [q0, q, q1] = [(k + 2) % 3, k, (k + 1) % 3].map(|k| at[t[k] as usize]);
        let (a, b) = (unit(less(&q, &q0)), unit(less(&q1, &q)));
        let f = [
            a[1] * b[2] - b[1] * a[2],
            a[2] * b[0] - b[2] * a[0],
            a[0] * b[1] - b[0] * a[1],
        ];
        for k in 0..3 {
            n[k] += f[k];
        }
    }
    let l = (n[2] * n[2] + (n[0] * n[0] + n[1] * n[1])).sqrt();
    if l > 0.0 { n.map(|c| c / l) } else { n }
}

/// What a pair of vertices is judged by.
struct End {
    at: [f64; 3],
    normal: [f32; 3],
    white: f32,
    gray: f32,
}

/// How unlike the image is to the edge between gray and white from one vertex to another.
fn cost(image: &Image, a: &End, b: &End) -> f32 {
    let mut n: [f32; 3] = std::array::from_fn(|k| (a.normal[k] + b.normal[k]) / 2.0);
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l >= f32::EPSILON {
        n = n.map(|c| c / l);
    }
    let gray = f64::from((a.gray + b.gray) / 2.0);
    let white = f64::from((a.white + b.white) / 2.0);
    let half = n.map(|c| 0.5 * f64::from(c));
    let mut sum = 0f64;
    let mut look = |q: [f64; 3]| {
        let out = image.at(std::array::from_fn(|k| q[k] + half[k]));
        let inn = image.at(std::array::from_fn(|k| q[k] - half[k]));
        sum += (out - gray).abs();
        sum += (inn - white).abs();
    };
    look(a.at);
    look(b.at);
    // (the way in single precision: observed)
    let way: [f64; 3] = std::array::from_fn(|k| f64::from((b.at[k] - a.at[k]) as f32));
    let mut d = 0.1;
    while d <= 0.9 {
        look(std::array::from_fn(|k| a.at[k] + d * way[k]));
        d += 0.1;
    }
    (sum / 22.0) as f32
}

/// The defect's list of vertices, of the given surface: the kept ones, then its border.
pub(crate) fn vertices(d: &Defect) -> Vec<u32> {
    let kept = d.vertices.iter().zip(&d.kept).filter(|(_, k)| **k);
    kept.map(|(v, _)| *v).chain(d.border.iter().copied()).collect()
}

/// The defect's possible edges, the likeliest first.
#[allow(clippy::too_many_arguments)]
pub(crate) fn edges(
    mesh: &Mesh,
    c: &Corrected,
    list: &[u32],
    original: &[Four],
    i: &Intensities,
    image: &Image,
    threads: usize,
) -> Vec<Edge> {
    let ends: Vec<End> = list
        .iter()
        .map(|&v| {
            let q = original[v as usize];
            End {
                at: [q[0], q[1], q[2]].map(f64::from),
                normal: normal(mesh, original, v),
                white: i.white[v as usize],
                gray: i.gray[v as usize],
            }
        })
        .collect();
    let n = list.len();
    let mut table = Vec::with_capacity(n * n.saturating_sub(1) / 2);
    for a in 0..n as u32 {
        for b in a + 1..n as u32 {
            table.push(Edge {
                ends: [a, b],
                cost: 0.0,
                kind: Kind::New,
            });
        }
    }
    each(threads, pieces(&mut table, 1024), |(_, to)| {
        for e in to {
            let [a, b] = e.ends.map(|k| k as usize);
            e.cost = cost(image, &ends[a], &ends[b]);
            let there = |list: &[u32], w: u32| list.contains(&w);
            let [u, w] = [list[a], list[b]];
            let [x, y] = [u, w].map(|v| c.place_of[v as usize]);
            if there(&c.near[x as usize], y) {
                e.kind = Kind::There;
            } else if there(mesh.neighbours().of(u as usize), w) {
                e.kind = Kind::Given;
            }
            if !there(mesh.neighbours().of(u as usize), w) {
                e.cost = (f64::from(e.cost) + 100.0) as f32;
            }
        }
    });
    // what crosses an edge that stays is no possible edge
    let at = |k: u32| &c.sphere[c.place_of[list[k as usize] as usize] as usize];
    let arc = |e: &Edge| Arc::new(at(e.ends[0]), at(e.ends[1]));
    let there: Vec<(usize, [u32; 2], Arc)> = table
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == Kind::There)
        .map(|(k, e)| (k, e.ends, arc(e)))
        .collect();
    let mut gone = vec![false; table.len()];
    each(threads, pieces(&mut gone, 1024), |(first, to)| {
        for (j, to) in to.iter_mut().enumerate() {
            let e = &table[first + j];
            let own = arc(e);
            *to = there
                .iter()
                .take_while(|(k, ..)| *k < first + j)
                .any(|(_, ends, o)| {
                    !ends.iter().any(|v| e.ends.contains(v)) && o.crosses(&own)
                });
        }
    });
    let mut gone = gone.into_iter();
    table.retain(|_| !gone.next().unwrap_or(false));
    // the order of the C library's sort for a comparison that never says "the same"
    // (by the first ends' numbers on the corrected surface: observed)
    let number = |e: &Edge| c.place_of[list[e.ends[0] as usize] as usize];
    table.sort_by(|a, b| {
        a.cost
            .total_cmp(&b.cost)
            .then_with(|| number(a).cmp(&number(b)))
    });
    table
}
