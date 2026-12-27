// SPDX-License-Identifier: Apache-2.0
//! The step as the specification words it (`specs/freesurfer-mris-place-surface.md` §8.6), with a table of the faces that is taken apart and
//! put together vertex by vertex: what [`super::step`] is tested beside, and what makes a try in which a vertex is turned away from its
//! part of the surface's box (FS-1861).

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use larmorx_fs_surf::crossing::{
    Triangle, Voxel, corners, share_a_corner, triangles_meet, voxels_as_wide,
};
use larmorx_fs_surf::shape::{Four, Shape};

/// The faces listed by the voxels they pass, as they were when they were listed.
pub(super) struct Listing {
    /// The voxels' width, mm.
    wide: f64,
    low: Voxel,
    size: [usize; 3],
    cells: Vec<Vec<u32>>,
}

impl Listing {
    pub fn new(wide: f64) -> Listing {
        Listing {
            wide,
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
        self.low = low.map(|c| (f64::from(c - ROOM) / self.wide + 1000.0) as i32);
        let top = high.map(|c| (f64::from(c + ROOM) / self.wide + 1000.0) as i32);
        self.size = std::array::from_fn(|k| (top[k] - self.low[k] + 1).max(1) as usize);
        self.cells.iter_mut().for_each(Vec::clear);
        self.cells.resize_with(self.size.iter().product(), Vec::new);
        let mut list = Vec::new();
        for (f, face) in s.mesh.faces().iter().enumerate() {
            if s.is_face_ripped(f) {
                continue;
            }
            voxels_as_wide(&corners(&s.at, face), self.wide, &mut list);
            for &v in &list {
                if let Some(c) = self.cell(v) {
                    self.cells[c].push(f as u32);
                }
            }
        }
    }

    /// The faces as FreeSurfer's table has them after tries that were taken back: each filled in its turns, none undone.
    pub fn after(&mut self, s: &Shape, start: &[Four], done: &[super::Try]) {
        self.fill(s);
        let faces = s.mesh.faces();
        let mut list = Vec::new();
        for t in done {
            let mut at = start.to_vec();
            let mut order: Vec<usize> = (0..at.len())
                .filter(|&v| t.turn[v] != super::NEVER)
                .collect();
            order.sort_unstable_by_key(|&v| t.turn[v]);
            for v in order {
                let star = || {
                    (s.mesh.corners().of(v).iter().map(|c| c.face()))
                        .filter(|&f| !s.is_face_ripped(f))
                };
                for f in star() {
                    self.take_out(f as u32, &corners(&at, &faces[f]), &mut list);
                }
                at[v] = t.end[v];
                for f in star() {
                    self.add(f as u32, &corners(&at, &faces[f]), &mut list);
                }
            }
        }
    }

    fn add(&mut self, f: u32, t: &Triangle, list: &mut Vec<Voxel>) {
        voxels_as_wide(t, self.wide, list);
        for &v in &*list {
            if let Some(c) = self.cell(v)
                && !self.cells[c].contains(&f)
            {
                self.cells[c].push(f);
            }
        }
    }

    fn take_out(&mut self, f: u32, t: &Triangle, list: &mut Vec<Voxel>) {
        voxels_as_wide(t, self.wide, list);
        for &v in &*list {
            if let Some(c) = self.cell(v)
                && let Some(i) = self.cells[c].iter().position(|g| *g == f)
            {
                self.cells[c].remove(i);
            }
        }
    }
}

/// The vertices' steps `o` = `dt` times `pull`, none longer than `longest`.
fn steps(pull: &[Four], dt: f32, longest: f64) -> Vec<Four> {
    pull.iter()
        .map(|d| {
            let mut o = [dt * d[0], dt * d[1], dt * d[2], 0.0];
            let long = f64::from(((o[0] * o[0] + o[1] * o[1]) + o[2] * o[2]).sqrt());
            if long > longest {
                let by = longest / long;
                for c in &mut o[..3] {
                    *c = (f64::from(*c) * by) as f32;
                }
            }
            o
        })
        .collect()
}

/// The parts of the surface's box.
pub(super) struct Parts {
    pub low: [f32; 3],
    pub long: [f32; 3],
    pub verge: [f32; 3],
}

const PARTS: usize = 4;

impl Parts {
    /// The part a point lies in, away from its borders.
    pub fn part(&self, p: &[f32; 3]) -> Option<usize> {
        let mut at = 0;
        for k in 0..3 {
            let side =
                |c: f32| (((c - self.low[k]) / self.long[k]) as i32).clamp(0, PARTS as i32 - 1);
            let (a, b) = (side(p[k] - self.verge[k]), side(p[k] + self.verge[k]));
            if a != b {
                return None;
            }
            at = at * PARTS + a as usize;
        }
        Some(at)
    }
}

/// The order of the moves: the surface's box in 4 x 4 x 4 parts, for each part the vertices that see none of another's, then the others.
fn order(s: &Shape, step: &[Four], touching: f32) -> (Parts, Vec<Vec<u32>>) {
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
    let verge = long.map(|l| (f64::from(l) * 0.02) as f32 + touching);
    let parts = Parts { low, long, verge };
    const NONE: u8 = 255;
    let mut of = vec![NONE - 1; n];
    for f in s.mesh.faces() {
        let b = f.map(|v| boxes[v as usize]);
        let l = std::array::from_fn(|k| b[0][0][k].min(b[1][0][k]).min(b[2][0][k]));
        let h = std::array::from_fn(|k| b[0][1][k].max(b[1][1][k]).max(b[2][1][k]));
        let c = match (parts.part(&l), parts.part(&h)) {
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
    (parts, lists)
}

/// What a step keeps in its hands.
struct Hands<'a> {
    s: &'a mut Shape,
    listing: &'a mut Listing,
    o: Vec<Four>,
    parts: Parts,
    touching: f32,
    refused: &'a mut [bool],
    list: Vec<Voxel>,
    seen: Vec<u32>,
}

impl Hands<'_> {
    /// A vertex's turn; `cell`: the part it stands in. Whether it was not turned away from there.
    fn turn(&mut self, v: u32, cell: Option<usize>) -> bool {
        let v = v as usize;
        let mesh = self.s.mesh.clone();
        let faces = mesh.faces();
        let p = self.s.at[v];
        for c in mesh.corners().of(v) {
            let f = c.face();
            if self.s.is_face_ripped(f) {
                continue;
            }
            let t = corners(&self.s.at, &faces[f]);
            self.listing.take_out(f as u32, &t, &mut self.list);
        }
        let mut d = self.o[v];
        for &w in self.s.rings.within(v, 1) {
            let q = self.s.at[w as usize];
            let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let far = ((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt();
            if far <= self.touching {
                let e = if far > 0.0 { e.map(|c| c / far) } else { e };
                let c = (e[0] * d[0] + e[1] * d[1]) + e[2] * d[2];
                if c > 0.0 {
                    let was = d;
                    for k in 0..3 {
                        d[k] -= c * e[k];
                    }
                    let end = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                    if cell.is_some() && self.parts.part(&end) != cell {
                        self.o[v] = was;
                        self.put_back(v);
                        return false;
                    }
                }
            }
        }
        // its faces where they would be
        self.s.at[v] = [p[0] + d[0], p[1] + d[1], p[2] + d[2], p[3]];
        let (list, seen, listing, at) =
            (&mut self.list, &mut self.seen, &*self.listing, &self.s.at);
        let blocked = mesh.corners().of(v).iter().any(|c| {
            let face = &faces[c.face()];
            let t = corners(at, face);
            voxels_as_wide(&t, listing.wide, list);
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
                    triangles_meet(&t, &corners(at, other))
                })
            })
        });
        self.refused[v] = blocked;
        if blocked {
            self.s.at[v] = p;
            d = [0.0; 4];
        }
        self.o[v] = d;
        self.put_back(v);
        true
    }

    /// Lists a vertex's faces where they lie now.
    fn put_back(&mut self, v: usize) {
        for c in self.s.mesh.corners().of(v) {
            let f = c.face();
            if self.s.is_face_ripped(f) {
                continue;
            }
            let t = corners(&self.s.at, &self.s.mesh.faces()[f]);
            self.listing.add(f as u32, &t, &mut self.list);
        }
    }
}

/// Moves every vertex that may by `dt` times its pull, which becomes the step it made; `refused`: those a face held back. `lost`: what
/// FreeSurfer does with the turns after a vertex that was turned away from its part, else that vertex has its turn before the
/// vertices of no part. Gives each vertex's last turn.
pub(super) fn step(
    s: &mut Shape,
    listing: &mut Listing,
    pull: &mut [Four],
    refused: &mut [bool],
    longest: f64,
    (dt, touching, lost): (f32, f32, bool),
) -> Vec<u32> {
    let o = steps(pull, dt, longest);
    let (parts, mut lists) = order(s, &o, touching);
    let border = lists.pop().unwrap_or_default();
    let n = s.vertices();
    let mut hands = Hands {
        s,
        listing,
        o,
        parts,
        touching,
        refused,
        list: Vec::new(),
        seen: Vec::new(),
    };
    let (mut turns, mut next) = (vec![super::NEVER; n], 0);
    let mut made = vec![false; n];
    let mut had = |v: u32, turns: &mut [u32]| {
        turns[v as usize] = next;
        next += 1;
    };
    let mut away: Vec<(usize, usize)> = Vec::new();
    for (cell, list) in lists.iter().enumerate() {
        for (i, &v) in list.iter().enumerate() {
            had(v, &mut turns);
            if hands.turn(v, Some(cell)) {
                made[v as usize] = true;
            } else {
                away.push((cell, i));
            }
        }
    }
    match away.last() {
        // (those of no part have no turn in this step, and those behind the last one turned away a second one)
        Some(&(cell, i)) if lost => {
            for &v in &lists[cell][i + 1..] {
                had(v, &mut turns);
                made[v as usize] |= hands.turn(v, Some(cell));
            }
        }
        _ => {
            let again = away.iter().rev().map(|&(cell, i)| lists[cell][i]);
            for v in again.chain(border) {
                had(v, &mut turns);
                made[v as usize] |= hands.turn(v, None);
            }
        }
    }
    // (who had no turn keeps its pull, a still vertex the last step it made: it counts in the order of the moves)
    for (v, (d, o)) in pull.iter_mut().zip(&hands.o).enumerate() {
        if made[v] {
            *d = *o;
        }
    }
    turns
}
