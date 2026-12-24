// SPDX-License-Identifier: Apache-2.0
//! A closed surface cut into patches of [`BLOCK`](crate::average::BLOCK) vertices for programs that make the same few steps many
//! times: each patch holds a copy of its vertices and of the two rings around them, its faces, and its vertices' neighbours sixteen
//! vertices side by side ([`Pack`]). A patch is one job for a thread; every number belongs to one patch, and every sum runs in
//! FreeSurfer's order, so the results are FreeSurfer's for any number of threads.

// a loop over the sixteen says so: several rows are read and written at the same place
#![allow(clippy::needless_range_loop)]

use larmorx_core::wide::{self, Kernel};

use crate::average::{Arrangement, BLOCK};
use crate::lanes::{LANES, Many, Number, Triple, cross, less, unit};
use crate::mesh::Mesh;
use crate::rings::Found;
use crate::shape::Four;
use crate::threads::{each, ranges};

/// Sixteen places in a patch.
pub type Places = [u16; LANES];

/// Up to sixteen vertices with as many neighbours each in the first ring.
#[derive(Clone, Copy, Debug)]
pub struct Pack {
    /// The vertices' places in their patch, and how many there are; the places left are the first one's.
    pub own: Places,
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
    /// The places of `near` without a neighbour.
    pub empty: usize,
    /// The positions as of the last [`Patches::measure`], and the faces' areas.
    pub at: Box<Around>,
    areas: Vec<f32>,
    /// The corners' normals added up; outside the patch's own vertices of no meaning.
    sums: Box<Around>,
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

/// A patch, and the faces counted there: each one's number in the file and its place.
type Made = (Patch, Vec<(u32, u32)>);

/// What a patch's faces gave.
#[derive(Clone, Copy, Debug)]
struct Measured {
    area: f64,
    least: f32,
    directed: bool,
}

/// The vertices a patch has room for, itself and what is around it: a power of two, so that a place is inside whatever it is.
pub const ROOM: usize = 2 * BLOCK;

/// A number per vertex of a patch and of its surroundings.
pub type Around = [Four; ROOM];

/// The fours of the vertices at some places, one after the other.
///
/// The loops of this module come in a fixed order, because that is what the compiler turns into the processor's widest vectors on every
/// platform: everything is fetched, four floats a place; the coordinates are turned into rows ([`turn`]); then the rows are worked on,
/// sixteen numbers an operation ([`Many`]).
#[inline(always)]
pub fn fetch(from: &Around, places: &[Places], to: &mut [Four]) {
    for (to, &i) in to.iter_mut().zip(places.as_flattened()) {
        *to = from[usize::from(i) & (ROOM - 1)];
    }
}

/// The coordinates of some fours, each in a list of its own.
#[inline(always)]
pub fn turn(from: &[Four], [x, y, z]: [&mut [f32]; 3]) {
    let n = from.len();
    let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        x[i] = from[i][0];
        y[i] = from[i][1];
        z[i] = from[i][2];
    }
}

/// Row `r` of three lists.
#[inline(always)]
pub fn row([x, y, z]: &[Vec<f32>; 3], r: usize) -> Triple<Many> {
    let of = |v: &[f32]| Many(v.as_chunks::<LANES>().0[r]);
    [of(x), of(y), of(z)]
}

/// Three lists of `rows` rows.
pub fn lists(rows: usize) -> [Vec<f32>; 3] {
    [(); 3].map(|()| vec![0.0; rows * LANES])
}

/// The batches of sixteen faces fetched at a time, and their faces.
const AHEAD: usize = 8;
const MANY: usize = AHEAD * LANES;

/// Sixteen faces, from their corners' positions: the unit normal at each corner, and their areas.
#[inline(always)]
fn corners(p: [Triple<Many>; 3]) -> ([Triple<Many>; 3], Many) {
    let e = [less(p[1], p[0]), less(p[2], p[1]), less(p[0], p[2])];
    // twice the area, from the two edges that leave the first corner
    let (a, b) = (e[0], less(p[2], p[0]));
    let n = [
        b[2].mul(a[1]).sub(a[2].mul(b[1])),
        a[2].mul(b[0]).sub(a[0].mul(b[2])),
        a[0].mul(b[1]).sub(a[1].mul(b[0])),
    ];
    let [x, y, z] = [n[0].mul(n[0]), n[1].mul(n[1]), n[2].mul(n[2])];
    let area = z.add(x.add(y)).sqrt().times(0.5);
    let u = [unit(e[0]), unit(e[1]), unit(e[2])];
    let n = [
        unit(cross(u[2], u[0])),
        unit(cross(u[0], u[1])),
        unit(cross(u[1], u[2])),
    ];
    (n, area)
}

fn room() -> Box<Around> {
    vec![[0f32; 4]; ROOM]
        .into_boxed_slice()
        .try_into()
        .expect("as many as there is room for")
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
        let at = &**at;
        sums[..all.len()].fill([0.0; 4]);
        let mut total = [0f64; LANES];
        let mut least = [f32::INFINITY; LANES];
        // the corners' positions and normals: fetched, turned, and turned back
        let mut fours = [[0f32; 4]; MANY];
        let mut from = [(); 3].map(|()| lists(AHEAD));
        let mut made = [(); 3].map(|()| vec![[0f32; 4]; MANY]);
        let batches = faces
            .chunks(AHEAD)
            .zip(counted.chunks(AHEAD))
            .zip(areas.chunks_mut(MANY));
        for ((faces, counted), areas) in batches {
            for (k, from) in from.iter_mut().enumerate() {
                for (faces, to) in faces.iter().zip(fours.as_chunks_mut::<LANES>().0) {
                    fetch(at, std::slice::from_ref(&faces[k]), to);
                }
                turn(
                    &fours[..faces.len() * LANES],
                    from.each_mut().map(|l| &mut l[..]),
                );
            }
            let areas = areas.as_chunks_mut::<LANES>().0;
            for (r, (areas, counted)) in areas.iter_mut().zip(counted).enumerate() {
                let (n, area) = corners([row(&from[0], r), row(&from[1], r), row(&from[2], r)]);
                *areas = area.0;
                for i in 0..LANES {
                    total[i] += f64::from(areas[i] * counted[i]);
                }
                for i in 0..LANES {
                    let some = if areas[i] > 0.0 {
                        areas[i]
                    } else {
                        f32::INFINITY
                    };
                    least[i] = if some < least[i] { some } else { least[i] };
                }
                for (made, n) in made.iter_mut().zip(&n) {
                    let to = &mut made.as_chunks_mut::<LANES>().0[r];
                    for i in 0..LANES {
                        to[i] = [n[0].0[i], n[1].0[i], n[2].0[i], 0.0];
                    }
                }
            }
            // face by face: two of them may share a vertex
            let [p, q, r] = &made;
            for (k, faces) in faces.iter().enumerate() {
                let at = k * LANES..(k + 1) * LANES;
                let c = [&p[at.clone()], &q[at.clone()], &r[at]];
                for i in 0..LANES {
                    for (f, c) in faces.iter().zip(c) {
                        let s = &mut sums[usize::from(f[i]) & (ROOM - 1)];
                        let c = c[i];
                        *s = [s[0] + c[0], s[1] + c[1], s[2] + c[2], s[3] + c[3]];
                    }
                }
            }
        }
        let mut directed = true;
        for (n, s) in to.iter_mut().zip(sums.iter()) {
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

impl Patch {
    /// The vertices it holds, its own and those around them.
    pub fn vertices(&self) -> usize {
        self.all.len()
    }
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
        let arrangement = Arrangement::new(mesh, at);
        let lists = arrangement.lists();
        // the faces of each patch in the file's order, their corners by the arrangement's numbers
        let new = arrangement.order.new_of();
        let mut faces_of: Vec<Vec<(u32, [u32; 3])>> = vec![Vec::new(); n.div_ceil(BLOCK)];
        let mut seen = vec![false; n];
        for (f, corners) in mesh.faces().iter().enumerate() {
            let c = corners.map(|v| new[v as usize]);
            let [i, j, k] = c.map(|v| v as usize / BLOCK);
            let face = (f as u32, c);
            faces_of[i].push(face);
            if j != i {
                faces_of[j].push(face);
            }
            if k != i && k != j {
                faces_of[k].push(face);
            }
            for v in c {
                seen[v as usize] = true;
            }
        }
        if seen.contains(&false) {
            return None;
        }
        let mut made: Vec<Option<Made>> = faces_of.iter().map(|_| None).collect();
        let jobs = made.iter_mut().zip(&faces_of).enumerate().collect();
        type Job<'a, T> = (usize, (&'a mut Option<T>, &'a Vec<(u32, [u32; 3])>));
        each(threads, jobs, |(k, (made, faces)): Job<_>| {
            *made = patch(k, n, faces, &lists.0, lists.1);
        });
        let mut face_at = vec![(u32::MAX, 0); mesh.faces().len()];
        let mut patches = Vec::with_capacity(made.len());
        let mut neighbours = 0i64;
        for (k, made) in made.into_iter().enumerate() {
            let (patch, own) = made?;
            for (f, i) in own {
                face_at[f as usize] = (k as u32, i);
            }
            neighbours += (patch.near.len() * LANES - patch.empty) as i64;
            patches.push(patch);
        }
        Some(Patches {
            arrangement,
            patches,
            mean_neighbours: neighbours as f32 / n as f32,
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
        each(
            threads,
            jobs,
            |((patch, to), measured): ((&mut Patch, &mut [Four]), &mut Option<Measured>)| {
                *measured = Some(wide::run(Normals {
                    patch,
                    from: at,
                    to,
                }));
            },
        );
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

/// Patch `k` of `n` vertices: its own and those around them, its faces, its packs; which of its faces are counted there, and where they are.
/// `None` when there is no room for it. The neighbours of vertex `v` are `items[start[v]..start[v + 1]]`.
fn patch(
    k: usize,
    n: usize,
    faces: &[(u32, [u32; 3])],
    start: &[u32],
    items: &[u32],
) -> Option<Made> {
    let ring = |v: u32| &items[start[v as usize] as usize..start[v as usize + 1] as usize];
    let first = k * BLOCK;
    let own = BLOCK.min(n - first);
    let mut all: Vec<u32> = (first as u32..(first + own) as u32).collect();
    // one more than each vertex's place here; 0 for one that is not here
    let mut places = vec![0u16; n];
    for (i, p) in places[first..first + own].iter_mut().enumerate() {
        *p = i as u16 + 1;
    }
    // every own vertex's neighbours within two hops by their places, the first ring first, as FreeSurfer finds them
    let mut found = Found::new(n);
    let mut near_of: Vec<u16> = Vec::with_capacity(20 * own);
    let mut begin = Vec::with_capacity(own + 1);
    let mut two = Vec::with_capacity(64);
    for v in first as u32..(first + own) as u32 {
        begin.push(near_of.len());
        found.begin();
        found.first(v);
        two.clear();
        two.extend_from_slice(ring(v));
        for &w in ring(v) {
            found.first(w);
        }
        for &u in ring(v) {
            two.extend(ring(u).iter().filter(|&&w| found.first(w)));
        }
        if all.len() + two.len() > ROOM {
            return None;
        }
        near_of.extend(two.iter().map(|&w| {
            let p = &mut places[w as usize];
            if *p == 0 {
                all.push(w);
                *p = all.len() as u16;
            }
            *p - 1
        }));
    }
    begin.push(near_of.len());
    // the faces sixteen by sixteen, the last places filled with a face of one vertex that touches nothing of this patch's
    let idle = (all.len() - 1) as u16;
    let mut packed = vec![[[idle; LANES]; 3]; faces.len().div_ceil(LANES)];
    let mut counted = vec![[0f32; LANES]; packed.len()];
    let mut mine = Vec::with_capacity(faces.len());
    for (i, (f, corners)) in faces.iter().enumerate() {
        let to = &mut packed[i / LANES];
        for (to, &v) in to.iter_mut().zip(corners) {
            to[i % LANES] = places[v as usize] - 1;
        }
        if corners[0] as usize / BLOCK == k {
            counted[i / LANES][i % LANES] = 1.0;
            mine.push((*f, i as u32));
        }
    }
    // the packs: vertices with as many neighbours in the first ring, and nearly as many in both
    let many = |i: usize| begin[i + 1] - begin[i];
    let one = |i: usize| ring((first + i) as u32).len();
    let (mut packs, mut near) = (Vec::new(), Vec::new());
    let mut empty = 0;
    let mut i = 0;
    while i < own {
        let end = (i..own).find(|&j| one(j) != one(i)).unwrap_or(own);
        let mut run: Vec<u16> = (i as u16..end as u16).collect();
        run.sort_by_key(|&v| many(usize::from(v)));
        for part in run.chunks(LANES) {
            let vertices: Places = std::array::from_fn(|l| *part.get(l).unwrap_or(&part[0]));
            let rows = many(usize::from(part[part.len() - 1]));
            let at = near.len();
            packs.push(Pack {
                own: vertices,
                count: part.len() as u32,
                near: one(i) as u32,
                rows: rows as u32,
                at: at as u32,
            });
            near.resize(at + rows, vertices);
            for (l, &v) in part.iter().enumerate() {
                let list = &near_of[begin[usize::from(v)]..begin[usize::from(v) + 1]];
                for (row, &w) in near[at..].iter_mut().zip(list) {
                    row[l] = w;
                }
                empty += rows - list.len();
            }
            empty += rows * (LANES - part.len());
        }
        i = end;
    }
    let patch = Patch {
        empty,
        all,
        areas: vec![0.0; packed.len() * LANES],
        faces: packed,
        counted,
        packs,
        near,
        at: room(),
        sums: room(),
    };
    Some((patch, mine))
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
