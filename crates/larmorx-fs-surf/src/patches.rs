// SPDX-License-Identifier: Apache-2.0
//! A closed surface cut into patches of [`BLOCK`](crate::average::BLOCK) vertices for programs that make the same few steps many
//! times: each patch holds a copy of its vertices and of the two rings around them, its faces, and its vertices' neighbours sixteen
//! vertices side by side ([`Pack`]). A patch is one job for a thread; every number belongs to one patch, and every sum runs in
//! FreeSurfer's order, so the results are FreeSurfer's for any number of threads.

use larmorx_core::wide::{self, Kernel};

use crate::average::{Arrangement, BLOCK};
use crate::lanes::{LANES, Many, Number, Triple, cross, less, unit};
use crate::mesh::Mesh;
use crate::rings::Found;
use crate::shape::Four;
use crate::threads::{each, ranges};

/// Sixteen places in a patch.
pub type Places = [u16; LANES];

/// Up to sixteen vertices, one after the other in the arrangement, with as many neighbours each in the first ring.
#[derive(Clone, Copy, Debug)]
pub struct Pack {
    /// The first vertex's place in its patch, and how many vertices there are.
    pub first: u32,
    pub count: u32,
    /// The rows of neighbours: the first ring's, and all.
    pub near: u32,
    pub rows: u32,
    /// Its first row.
    pub at: u32,
}

/// A patch.
#[derive(Debug)]
pub struct Patch {
    /// The vertices, by the arrangement's numbers: the patch's own, then the two rings around them.
    all: Vec<u32>,
    /// The faces that touch the patch's own vertices, sixteen side by side in the file's order: their corners' places, and 1 for
    /// those whose area is counted here, 0 for another patch's.
    faces: Vec<[Places; 3]>,
    counted: Vec<[f32; LANES]>,
    /// The packs of the own vertices, and their neighbours' places row by row: a vertex with fewer neighbours than its pack's rows, and
    /// a place without a vertex, has itself there.
    pub packs: Vec<Pack>,
    pub near: Vec<Places>,
    /// The positions as of the last [`Patches::measure`], and the faces' areas.
    pub at: Vec<Four>,
    areas: Vec<f32>,
    /// The corners' normals added up; outside the patch's own vertices of no meaning.
    sums: Vec<Four>,
}

/// A surface cut into patches.
pub struct Patches {
    pub arrangement: Arrangement,
    pub patches: Vec<Patch>,
    /// The number of neighbours within two hops of each vertex on average (`avg_nbrs`).
    pub mean_neighbours: f32,
    /// Each face's patch and place there, in the file's order.
    face_at: Vec<(u32, u32)>,
}

/// What a patch's faces gave.
#[derive(Clone, Copy, Debug)]
struct Measured {
    area: f64,
    least: f32,
    directed: bool,
}

/// Four vertices' coordinates, one coordinate after the other.
#[inline(always)]
fn turned(at: &[Four], places: [u16; 4]) -> [[f32; 4]; 3] {
    let [a, b, c, d] = places.map(|i| at[usize::from(i)]);
    let (low, high) = (
        [a[0], b[0], a[1], b[1], c[0], d[0], c[1], d[1]],
        [a[2], b[2], c[2], d[2]],
    );
    [
        [low[0], low[1], low[4], low[5]],
        [low[2], low[3], low[6], low[7]],
        high,
    ]
}

/// Sixteen vertices' coordinates.
#[inline(always)]
pub fn gather(at: &[Four], places: &Places) -> Triple<Many> {
    let mut p = [[0f32; LANES]; 3];
    for l in 0..LANES / 4 {
        let i = 4 * l;
        let q = turned(at, [places[i], places[i + 1], places[i + 2], places[i + 3]]);
        for (p, q) in p.iter_mut().zip(q) {
            p[i..i + 4].copy_from_slice(&q);
        }
    }
    p.map(Many)
}

/// A patch's faces at the positions `from`: its own vertices' normals into `to`.
struct Normals<'a> {
    patch: &'a mut Patch,
    from: &'a [Four],
    to: &'a mut [Four],
}

impl Kernel for Normals<'_> {
    type Out = Measured;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Measured {
        let Normals { patch, from, to } = self;
        let Patch {
            all,
            faces,
            counted,
            at,
            areas,
            sums,
            ..
        } = patch;
        for (p, &v) in at.iter_mut().zip(&*all) {
            *p = from[v as usize];
        }
        let at = &at[..];
        sums.fill([0.0; 4]);
        let mut total = [0f64; LANES];
        let mut least = [f32::INFINITY; LANES];
        for ((faces, counted), areas) in faces
            .iter()
            .zip(&*counted)
            .zip(areas.as_chunks_mut::<LANES>().0)
        {
            let p = [
                gather(at, &faces[0]),
                gather(at, &faces[1]),
                gather(at, &faces[2]),
            ];
            let e = [less(p[1], p[0]), less(p[2], p[1]), less(p[0], p[2])];
            // twice the area, from the two edges that leave the first corner
            let (a, b) = (e[0], less(p[2], p[0]));
            let n = [
                b[2].mul(a[1]).sub(a[2].mul(b[1])),
                a[2].mul(b[0]).sub(a[0].mul(b[2])),
                a[0].mul(b[1]).sub(a[1].mul(b[0])),
            ];
            let area = n[2]
                .mul(n[2])
                .add(n[0].mul(n[0]).add(n[1].mul(n[1])))
                .sqrt()
                .times(0.5);
            *areas = area.0;
            for i in 0..LANES {
                total[i] += f64::from(area.0[i] * counted[i]);
                let some = if area.0[i] > 0.0 { area.0[i] } else { f32::INFINITY };
                least[i] = if some < least[i] { some } else { least[i] };
            }
            let u = [unit(e[0]), unit(e[1]), unit(e[2])];
            let n = [
                unit(cross(u[2], u[0])),
                unit(cross(u[0], u[1])),
                unit(cross(u[1], u[2])),
            ];
            let mut corners = [[[0f32; 4]; LANES]; 3];
            for (c, n) in corners.iter_mut().zip(&n) {
                for (i, c) in c.iter_mut().enumerate() {
                    *c = [n[0].0[i], n[1].0[i], n[2].0[i], 0.0];
                }
            }
            // face by face: two of them may share a vertex
            for i in 0..LANES {
                for (f, c) in faces.iter().zip(&corners) {
                    let s = &mut sums[usize::from(f[i])];
                    let c = c[i];
                    *s = [s[0] + c[0], s[1] + c[1], s[2] + c[2], s[3] + c[3]];
                }
            }
        }
        let mut directed = true;
        for (n, s) in to.iter_mut().zip(&*sums) {
            let len = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
            directed &= len > 0.0;
            *n = s.map(|c| c / len);
        }
        Measured {
            area: total.iter().sum(),
            least: least.iter().copied().fold(f32::INFINITY, f32::min),
            directed,
        }
    }
}

/// Whether a sum of numbers of which `least` is the smallest but 0 is never rounded on its way to `total`, whatever the order: each
/// is a whole number of `least`'s last digits, and a double holds 2^53 of them.
fn never_rounded(total: f64, least: f32) -> bool {
    if !least.is_finite() {
        return total == 0.0;
    }
    let exponent = (least.to_bits() >> 23) as i32 - 127;
    exponent >= -126 && total < f64::from(exponent + 30).exp2()
}

impl Patches {
    /// The surface of `mesh` at the positions `at` (in the file's order) in patches; `None` for one that is not closed at every
    /// vertex: a vertex without a face or a neighbour.
    pub fn new(mesh: &Mesh, at: &[Four], threads: usize) -> Option<Patches> {
        let n = mesh.vertices();
        let near = mesh.neighbours();
        if n == 0 || (0..n).any(|v| near.of(v).is_empty()) {
            return None;
        }
        // each vertex's neighbours within two hops, the first ring first: how many, then the lists
        let mut count = vec![0u32; n];
        let size = n.div_ceil(threads.max(1) * 4).max(1);
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); n.div_ceil(size)];
        let jobs = count
            .chunks_mut(size)
            .zip(&mut lists)
            .enumerate()
            .collect();
        each(threads, jobs, |(k, (count, items)): (usize, (&mut [u32], &mut Vec<u32>))| {
            let mut found = Found::new(n);
            items.reserve(20 * count.len());
            for (i, c) in count.iter_mut().enumerate() {
                let v = k * size + i;
                let from = items.len();
                found.begin();
                found.first(v as u32);
                for &w in near.of(v) {
                    found.first(w);
                    items.push(w);
                }
                for i in from..items.len() {
                    for &w in near.of(items[i] as usize) {
                        if found.first(w) {
                            items.push(w);
                        }
                    }
                }
                *c = (items.len() - from) as u32;
            }
        });
        let mut start = Vec::with_capacity(n + 1);
        for part in 0..lists.len() {
            let mut at = 0;
            for v in part * size..((part + 1) * size).min(n) {
                start.push((part as u32, at));
                at += count[v];
            }
        }
        let list = |v: usize| {
            let (part, at) = start[v];
            &lists[part as usize][at as usize..][..count[v] as usize]
        };
        let sum: i64 = count.iter().map(|&c| i64::from(c)).sum();
        let arrangement = Arrangement::by(mesh, at, |v| count[v as usize]);
        let order = &arrangement.order;
        // the faces of each patch, in the file's order
        let patch_of = |v: u32| (order.new_of()[v as usize] as usize / BLOCK) as u32;
        let mut faces_of: Vec<Vec<u32>> = vec![Vec::new(); n.div_ceil(BLOCK)];
        for (f, corners) in mesh.faces().iter().enumerate() {
            let [a, b, c] = corners.map(patch_of);
            faces_of[a as usize].push(f as u32);
            if b != a {
                faces_of[b as usize].push(f as u32);
            }
            if c != a && c != b {
                faces_of[c as usize].push(f as u32);
            }
        }
        let mut made: Vec<Option<(Patch, Vec<(u32, u32)>)>> =
            faces_of.iter().map(|_| None).collect();
        let jobs = made.iter_mut().zip(&faces_of).enumerate().collect();
        each(threads, jobs, |(k, (made, faces)): (usize, (&mut Option<_>, &Vec<u32>))| {
            *made = Some(patch(mesh, order, k, faces, &list));
        });
        let mut face_at = vec![(u32::MAX, 0); mesh.faces().len()];
        let mut patches = Vec::with_capacity(made.len());
        for (k, (patch, own)) in made.into_iter().flatten().enumerate() {
            for (f, i) in own {
                face_at[f as usize] = (k as u32, i);
            }
            patches.push(patch);
        }
        // (a vertex no face has: its place in no face's list)
        let mut seen = vec![false; n];
        for &v in mesh.faces().iter().flatten() {
            seen[v as usize] = true;
        }
        if seen.contains(&false) || patches.iter().any(|p| p.all.len() > usize::from(u16::MAX)) {
            return None;
        }
        Some(Patches {
            arrangement,
            patches,
            mean_neighbours: sum as f32 / n as f32,
            face_at,
        })
    }

    /// The vertices' unit normals at the positions `at` (both by the arrangement's numbers), and the surface's area; `None` when a
    /// vertex has no normal, or a number is none. Each patch keeps a copy of the positions.
    pub fn measure(&mut self, at: &[Four], normal: &mut [Four], threads: usize) -> Option<f32> {
        let mut measured = vec![None; self.patches.len()];
        let jobs = self
            .patches
            .iter_mut()
            .zip(normal.chunks_mut(BLOCK))
            .zip(&mut measured)
            .collect();
        each(threads, jobs, |((patch, to), measured): ((&mut Patch, &mut [Four]), &mut Option<Measured>)| {
            *measured = Some(wide::run(Normals {
                patch,
                from: at,
                to,
            }));
        });
        let (mut area, mut least) = (0.0, f32::INFINITY);
        for m in measured.into_iter().flatten() {
            if !m.directed {
                return None;
            }
            area += m.area;
            least = least.min(m.least);
        }
        if !area.is_finite() {
            return None;
        }
        if !never_rounded(area, least) {
            area = self.area_in_order();
        }
        Some(area as f32)
    }

    /// Whether every vertex has a normal at the positions `at`, in the file's order.
    pub fn have_normals(&mut self, at: &[Four], threads: usize) -> bool {
        let at = self.arrangement.order.arranged(at);
        let mut normal = vec![[0f32; 4]; at.len()];
        self.measure(&at, &mut normal, threads).is_some()
    }

    /// The faces' areas added up as FreeSurfer does (`specs/freesurfer-surfio.md` §41).
    fn area_in_order(&self) -> f64 {
        let mut total = 0.0;
        for r in ranges(self.face_at.len()) {
            let mut part = 0.0;
            for &(patch, i) in &self.face_at[r] {
                part += f64::from(self.patches[patch as usize].areas[i as usize]);
            }
            total += part;
        }
        total
    }
}

/// Patch `k`: its vertices and those around them, its faces, its packs; which of its faces are counted there, and where they are.
fn patch<'a>(
    mesh: &Mesh,
    order: &crate::mesh::Order,
    k: usize,
    faces: &[u32],
    list: &impl Fn(usize) -> &'a [u32],
) -> (Patch, Vec<(u32, u32)>) {
    let (old, new) = (order.old_of(), order.new_of());
    let from = k * BLOCK;
    let own = BLOCK.min(old.len() - from);
    let mut all: Vec<u32> = (from as u32..(from + own) as u32).collect();
    // each vertex's place here
    let mut places = std::collections::HashMap::with_capacity(2 * BLOCK);
    for v in from..from + own {
        for &w in list(old[v] as usize) {
            let w = new[w as usize];
            if (w as usize) < from || w as usize >= from + own {
                places.entry(w).or_insert_with(|| {
                    all.push(w);
                    (all.len() - 1) as u16
                });
            }
        }
    }
    let place = |v: u32| -> u16 {
        let v = new[v as usize];
        if (from..from + own).contains(&(v as usize)) {
            (v as usize - from) as u16
        } else {
            places[&v]
        }
    };
    // the faces sixteen by sixteen, the last places filled with a face of one vertex that touches nothing of this patch's
    let idle = (all.len() - 1) as u16;
    let mut packed = vec![[[idle; LANES]; 3]; faces.len().div_ceil(LANES)];
    let mut counted = vec![[0f32; LANES]; packed.len()];
    let mut mine = Vec::new();
    for (i, &f) in faces.iter().enumerate() {
        let corners = mesh.faces()[f as usize];
        for (c, &v) in corners.iter().enumerate() {
            packed[i / LANES][c][i % LANES] = place(v);
        }
        if new[corners[0] as usize] as usize / BLOCK == k {
            counted[i / LANES][i % LANES] = 1.0;
            mine.push((f, i as u32));
        }
    }
    // the packs: vertices one after the other with as many neighbours in the first ring
    let (mut packs, mut near) = (Vec::new(), Vec::new());
    let first_ring = |i: usize| mesh.neighbours().of(old[from + i] as usize).len();
    let mut i = 0;
    while i < own {
        let ring = first_ring(i);
        let mut n = 1;
        while n < LANES && i + n < own && first_ring(i + n) == ring {
            n += 1;
        }
        let of = |l: usize| if l < n { i + l } else { i };
        let rows = (0..n).map(|l| list(old[from + i + l] as usize).len()).max();
        let rows = rows.unwrap_or(0);
        packs.push(Pack {
            first: i as u32,
            count: n as u32,
            near: ring as u32,
            rows: rows as u32,
            at: near.len() as u32,
        });
        for row in 0..rows {
            near.push(std::array::from_fn(|l| {
                let itself = of(l) as u16;
                let there = (l < n).then(|| list(old[from + i + l] as usize).get(row));
                there.flatten().map_or(itself, |&w| place(w))
            }));
        }
        i += n;
    }
    let size = all.len();
    let patch = Patch {
        all,
        areas: vec![0.0; packed.len() * LANES],
        faces: packed,
        counted,
        packs,
        near,
        at: vec![[0.0; 4]; size],
        sums: vec![[0.0; 4]; size],
    };
    (patch, mine)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The areas' sum in any order is the one in order, as long as the smallest says so.
    #[test]
    fn sums_never_rounded() {
        assert!(never_rounded(1e5, 1e-3));
        assert!(!never_rounded(1e5, 1e-5));
        assert!(!never_rounded(1.0, 1e-40));
        let v: Vec<f32> = (0..4000)
            .map(|i| 0.001 + ((i * 7919) % 4001) as f32 / 1234.5)
            .collect();
        let up: f64 = v.iter().map(|&a| f64::from(a)).sum();
        let down: f64 = v.iter().rev().map(|&a| f64::from(a)).sum();
        assert!(never_rounded(up, 0.001));
        assert_eq!(up.to_bits(), down.to_bits());
    }
}
