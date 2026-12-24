// SPDX-License-Identifier: Apache-2.0
//! The step as the specification words it (`specs/freesurfer-mris-place-surface.md` §8.6), with a table of the faces that is taken apart and
//! put together vertex by vertex: what [`super::step`] is tested beside.

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use larmorx_fs_surf::crossing::{
    Triangle, Voxel, corners, share_a_corner, triangles_meet, voxels_of,
};
use larmorx_fs_surf::shape::{Four, Shape};

/// The longest move of a vertex in one step, mm.
const LONGEST: f32 = 0.3;
/// Closer than this two vertices do not come nearer (1 % of the voxels, where these are larger than 1 mm).
const TOUCHING: f32 = 0.01;

/// The faces listed by the voxels they pass, as they were when they were listed.
pub(super) struct Listing {
    low: Voxel,
    size: [usize; 3],
    cells: Vec<Vec<u32>>,
}

impl Listing {
    pub fn new() -> Listing {
        Listing {
            low: [0; 3],
            size: [0; 3],
            cells: Vec::new(),
        }
    }

    fn cell(&self, v: Voxel) -> Option<usize> {
        let mut at = 0;
        for k in 0..3 {
            let i = usize::try_from(v[k] - self.low[k]).ok()?;
            if i >= self.size[k] {
                return None;
            }
            at = at * self.size[k] + i;
        }
        Some(at)
    }

    /// Every face listed anew at the positions there are.
    pub fn fill(&mut self, s: &Shape) {
        // (a vertex moves less than 1.2 mm before the next filling)
        const ROOM: f32 = 3.0;
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        for p in &s.at {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        self.low = low.map(|c| (f64::from(c - ROOM) + 1000.0) as i32);
        let top = high.map(|c| (f64::from(c + ROOM) + 1000.0) as i32);
        self.size = std::array::from_fn(|k| (top[k] - self.low[k] + 1).max(1) as usize);
        self.cells.iter_mut().for_each(Vec::clear);
        self.cells.resize_with(self.size.iter().product(), Vec::new);
        let mut list = Vec::new();
        for (f, face) in s.mesh.faces().iter().enumerate() {
            voxels_of(&corners(&s.at, face), &mut list);
            for &v in &list {
                if let Some(c) = self.cell(v) {
                    self.cells[c].push(f as u32);
                }
            }
        }
    }

    fn add(&mut self, f: u32, t: &Triangle, list: &mut Vec<Voxel>) {
        voxels_of(t, list);
        for &v in &*list {
            if let Some(c) = self.cell(v)
                && !self.cells[c].contains(&f)
            {
                self.cells[c].push(f);
            }
        }
    }

    fn take_out(&mut self, f: u32, t: &Triangle, list: &mut Vec<Voxel>) {
        voxels_of(t, list);
        for &v in &*list {
            if let Some(c) = self.cell(v)
                && let Some(i) = self.cells[c].iter().position(|g| *g == f)
            {
                self.cells[c].remove(i);
            }
        }
    }
}

/// The vertices' steps `o` = `dt` times `pull`, none longer than [`LONGEST`].
fn steps(pull: &[Four], dt: f32) -> Vec<Four> {
    pull.iter()
        .map(|d| {
            let mut o = [dt * d[0], dt * d[1], dt * d[2], 0.0];
            let long = f64::from(((o[0] * o[0] + o[1] * o[1]) + o[2] * o[2]).sqrt());
            if long > f64::from(LONGEST) {
                let by = f64::from(LONGEST) / long;
                for c in &mut o[..3] {
                    *c = (f64::from(*c) * by) as f32;
                }
            }
            o
        })
        .collect()
}

/// The order of the moves: the surface's box in 4 x 4 x 4 parts, part by part the vertices that see none of another's, then the others.
fn order(s: &Shape, step: &[Four]) -> Vec<u32> {
    const PARTS: usize = 4;
    let n = s.vertices();
    let boxes: Vec<[[f32; 3]; 2]> = (0..n)
        .map(|v| {
            let (p, o) = (s.at[v], step[v]);
            let q: [f32; 3] = std::array::from_fn(|k| p[k] + o[k]);
            [
                std::array::from_fn(|k| p[k].min(q[k])),
                std::array::from_fn(|k| p[k].max(q[k])),
            ]
        })
        .collect();
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for [l, h] in &boxes {
        for k in 0..3 {
            low[k] = low[k].min(l[k]);
            high[k] = high[k].max(h[k]);
        }
    }
    let long: [f32; 3] = std::array::from_fn(|k| (high[k] - low[k]) / PARTS as f32);
    let verge = long.map(|l| (f64::from(l) * 0.02) as f32 + 0.01);
    // the part a point lies in, away from its borders
    let part = |p: &[f32; 3]| -> Option<usize> {
        let mut at = 0;
        for k in 0..3 {
            let side = |c: f32| (((c - low[k]) / long[k]) as i32).clamp(0, PARTS as i32 - 1);
            let (a, b) = (side(p[k] - verge[k]), side(p[k] + verge[k]));
            if a != b {
                return None;
            }
            at = at * PARTS + a as usize;
        }
        Some(at)
    };
    const NONE: u8 = 255;
    let mut of = vec![NONE - 1; n];
    for f in s.mesh.faces() {
        let b = f.map(|v| boxes[v as usize]);
        let l = std::array::from_fn(|k| b[0][0][k].min(b[1][0][k]).min(b[2][0][k]));
        let h = std::array::from_fn(|k| b[0][1][k].max(b[1][1][k]).max(b[2][1][k]));
        let c = match (part(&l), part(&h)) {
            (Some(a), Some(b)) if a == b => a as u8,
            _ => NONE,
        };
        for &v in f {
            let o = &mut of[v as usize];
            *o = if *o == NONE - 1 || *o == c { c } else { NONE };
        }
    }
    let cells = PARTS * PARTS * PARTS;
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); cells + 1];
    for v in 0..n {
        if !s.is_ripped(v) {
            lists[usize::from(of[v]).min(cells)].push(v as u32);
        }
    }
    lists.concat()
}

/// Moves every vertex that may by `dt` times its pull, which becomes the step it made; `refused`: those a face held back.
pub(super) fn step(
    s: &mut Shape,
    listing: &mut Listing,
    pull: &mut [Four],
    refused: &mut [bool],
    dt: f32,
) {
    let mut o = steps(pull, dt);
    let turn = order(s, &o);
    let mesh = s.mesh.clone();
    let faces = mesh.faces();
    let mut list = Vec::new();
    let mut seen = Vec::new();
    for v in turn {
        let v = v as usize;
        let p = s.at[v];
        for c in mesh.corners().of(v) {
            let f = c.face();
            listing.take_out(f as u32, &corners(&s.at, &faces[f]), &mut list);
        }
        let mut d = o[v];
        for &w in s.rings.within(v, 1) {
            let q = s.at[w as usize];
            let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let far = ((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt();
            if far <= TOUCHING {
                let e = if far > 0.0 { e.map(|c| c / far) } else { e };
                let c = (e[0] * d[0] + e[1] * d[1]) + e[2] * d[2];
                if c > 0.0 {
                    for k in 0..3 {
                        d[k] -= c * e[k];
                    }
                }
            }
        }
        // its faces where they would be
        s.at[v] = [p[0] + d[0], p[1] + d[1], p[2] + d[2], p[3]];
        let blocked = mesh.corners().of(v).iter().any(|c| {
            let face = &faces[c.face()];
            let t = corners(&s.at, face);
            voxels_of(&t, &mut list);
            seen.clear();
            list.iter().any(|x| {
                let Some(cell) = listing.cell(*x) else {
                    return false;
                };
                listing.cells[cell].iter().any(|&g| {
                    let other = &faces[g as usize];
                    if share_a_corner(face, other) || seen.contains(&g) {
                        return false;
                    }
                    seen.push(g);
                    triangles_meet(&t, &corners(&s.at, other))
                })
            })
        });
        refused[v] = blocked;
        if blocked {
            s.at[v] = p;
            d = [0.0; 4];
        }
        o[v] = d;
        for c in mesh.corners().of(v) {
            let f = c.face();
            listing.add(f as u32, &corners(&s.at, &faces[f]), &mut list);
        }
    }
    // (a still vertex keeps the last step it made: it counts in the order of the moves)
    for (v, d) in pull.iter_mut().enumerate() {
        if !s.is_ripped(v) {
            *d = o[v];
        }
    }
}
