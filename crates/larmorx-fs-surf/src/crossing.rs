// SPDX-License-Identifier: Apache-2.0
//! Faces that cut each other (`specs/freesurfer-surfio.md` §136, §146.1, §154.6): the test of two triangles, the voxels a triangle is
//! listed in, the faces of a surface that cut another one, and their removal.
//!
//! FreeSurfer lists every face in the voxels of 1 mm its triangle passes and tests a face against those it shares a voxel with. Here a
//! face is listed the same way (a pair that shares no voxel is never tested, whatever it does), in one flat table.

use larmorx_fs_core::Process;

use crate::mesh::Mesh;
use crate::shape::{Four, Shape};
use crate::threads::each;

/// A triangle's corners.
pub type Triangle = [[f64; 3]; 3];

/// A voxel of 1 mm.
pub type Voxel = [i32; 3];

fn less(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The distances of `u`'s corners from the plane of `v`, those next to nothing 0; `None` when all lie on one side.
#[inline(always)]
fn sides(v: &Triangle, u: &Triangle) -> Option<([f64; 3], [f64; 3])> {
    const NEAR: f64 = 1e-6;
    let n = cross(less(v[1], v[0]), less(v[2], v[0]));
    let far = -dot(n, v[0]);
    let mut d = [dot(n, u[0]) + far, dot(n, u[1]) + far, dot(n, u[2]) + far];
    let size = d.map(f64::abs);
    if size.iter().any(|s| *s > NEAR) && d[0] * d[1] > 0.0 && d[0] * d[2] > 0.0 {
        return None;
    }
    for k in 0..3 {
        if size[k] < NEAR {
            d[k] = 0.0;
        }
    }
    if size[0] < 1e-5 && size[1] < 1e-5 && size[2] < NEAR {
        d = [0.0; 3];
    }
    Some((n, d))
}

/// Where a triangle meets a line: its corners' places on it and their distances from the other's plane; `None` in one plane.
#[inline(always)]
fn interval(p: [f64; 3], d: [f64; 3]) -> Option<[f64; 2]> {
    let from = |c: usize, a: usize, b: usize| {
        Some([
            p[c] + ((p[a] - p[c]) * d[c]) / (d[c] - d[a]),
            p[c] + ((p[b] - p[c]) * d[c]) / (d[c] - d[b]),
        ])
    };
    if d[0] * d[1] > 0.0 {
        from(2, 0, 1)
    } else if d[0] * d[2] > 0.0 {
        from(1, 0, 2)
    } else if d[1] * d[2] > 0.0 || d[0] != 0.0 {
        from(0, 1, 2)
    } else if d[1] != 0.0 {
        from(1, 0, 2)
    } else if d[2] != 0.0 {
        from(2, 0, 1)
    } else {
        None
    }
}

/// Whether two triangles meet (Möller 1997), `v` the one that asks.
#[inline(always)]
pub fn triangles_meet(v: &Triangle, u: &Triangle) -> bool {
    let Some((n1, du)) = sides(v, u) else {
        return false;
    };
    let Some((n2, dv)) = sides(u, v) else {
        return false;
    };
    let line = cross(n1, n2).map(f64::abs);
    let mut axis = 0;
    if line[1] > line[0] {
        axis = 1;
    }
    if line[2] > line[axis] {
        axis = 2;
    }
    let (Some(mut a), Some(mut b)) = (
        interval(v.map(|c| c[axis]), dv),
        interval(u.map(|c| c[axis]), du),
    ) else {
        return meet_in_a_plane(n1, v, u);
    };
    for i in [&mut a, &mut b] {
        if i[0] > i[1] {
            i.swap(0, 1);
        }
    }
    !(a[1] < b[0] || b[1] < a[0])
}

/// The same of two triangles in one plane.
fn meet_in_a_plane(n: [f64; 3], v: &Triangle, u: &Triangle) -> bool {
    let n = n.map(f64::abs);
    let (i, j) = if n[0] > n[1] {
        if n[0] > n[2] { (1, 2) } else { (0, 1) }
    } else if n[2] > n[1] {
        (0, 1)
    } else {
        (0, 2)
    };
    let (v, u) = (v.map(|c| [c[i], c[j]]), u.map(|c| [c[i], c[j]]));
    let edges = |k: usize| {
        let a = [v[(k + 1) % 3][0] - v[k][0], v[(k + 1) % 3][1] - v[k][1]];
        (0..3).any(|m| {
            let (u0, u1) = (u[m], u[(m + 1) % 3]);
            let b = [u0[0] - u1[0], u0[1] - u1[1]];
            let c = [v[k][0] - u0[0], v[k][1] - u0[1]];
            let f = a[1] * b[0] - a[0] * b[1];
            let d = b[1] * c[0] - b[0] * c[1];
            if (f > 0.0 && d >= 0.0 && d <= f) || (f < 0.0 && d <= 0.0 && d >= f) {
                let e = a[0] * c[1] - a[1] * c[0];
                return if f > 0.0 {
                    e >= 0.0 && e <= f
                } else {
                    e <= 0.0 && e >= f
                };
            }
            false
        })
    };
    let inside = |p: [f64; 2], t: &[[f64; 2]; 3]| {
        let side = |k: usize| {
            let (from, to) = (t[k], t[(k + 1) % 3]);
            let a = to[1] - from[1];
            let b = -(to[0] - from[0]);
            let c = -a * from[0] - b * from[1];
            a * p[0] + b * p[1] + c
        };
        let d = [side(0), side(1), side(2)];
        d[0] * d[1] > 0.0 && d[0] * d[2] > 0.0
    };
    (0..3).any(edges) || inside(v[0], &u) || inside(u[0], &v)
}

/// The voxel of a point.
#[inline(always)]
pub fn voxel(p: [f64; 3]) -> Voxel {
    // (cut towards 0: a table's voxels number 0 to 1999 on an axis, the origin's 1000)
    p.map(|c| (c + 1000.0) as i32)
}

/// The voxels a triangle is listed in, added to `list` (cleared first): not every one it touches, but those FreeSurfer's walk over it
/// meets, which is what decides whether two faces are compared.
pub fn voxels_of(t: &Triangle, list: &mut Vec<Voxel>) {
    list.clear();
    let mut add = |v: Voxel| {
        if !list.contains(&v) {
            list.push(v);
        }
    };
    // the voxels between one and another, a box
    fn between(from: Voxel, to: Voxel, add: &mut impl FnMut(Voxel)) {
        let side = |k: usize| {
            let step = if to[k] >= from[k] { 1 } else { -1 };
            (0..=(to[k] - from[k]).abs()).map(move |i| from[k] + i * step)
        };
        for x in side(0) {
            for y in side(1) {
                for z in side(2) {
                    if [x, y, z] != from {
                        add([x, y, z]);
                    }
                }
            }
        }
    }
    let [a, b, c] = *t;
    let (ab, ac) = (less(a, b), less(a, c));
    let (sb, sc) = (dot(ab, ab), dot(ac, ac));
    let long = if sb >= sc { sb } else { sc }.sqrt();
    let steps = (2.0 * long).ceil().max(1.0);
    let (db, dc) = (ab.map(|d| d / steps), ac.map(|d| d / steps));
    let (mut p, mut q) = (b, c);
    let (mut at_p, mut at_q) = (voxel(p), voxel(q));
    for step in 0..=steps as usize {
        if step == 0 {
            add(at_p);
            add(at_q);
        } else {
            for k in 0..3 {
                p[k] += db[k];
                q[k] += dc[k];
            }
        }
        let (now_p, now_q) = (voxel(p), voxel(q));
        if now_p != at_p {
            between(at_p, now_p, &mut add);
        }
        if now_q != at_q {
            between(at_q, now_q, &mut add);
        }
        (at_p, at_q) = (now_p, now_q);
        if now_p != now_q {
            let rung = less(q, p);
            let pieces = (2.0 * dot(rung, rung).sqrt()).ceil().max(1.0);
            let part = 0.9995 / pieces;
            let d = rung.map(|r| r * part);
            let (mut r, mut at) = (p, now_p);
            for _ in 0..pieces as usize {
                for k in 0..3 {
                    r[k] += d[k];
                }
                let now = voxel(r);
                if now != at {
                    between(at, now, &mut add);
                    at = now;
                }
            }
        }
    }
}

/// A face's corners at the positions `at`.
#[inline(always)]
pub fn corners(at: &[Four], face: &[u32; 3]) -> Triangle {
    face.map(|v| {
        let p = at[v as usize];
        [p[0].into(), p[1].into(), p[2].into()]
    })
}

/// Which faces share a voxel: every voxel a face is listed in, the faces of one voxel together.
pub struct Table {
    /// Where each cell of the table starts in `faces`: a voxel's cell is found by its number, several voxels to a cell.
    start: Vec<u32>,
    /// The voxel and the face.
    listed: Vec<(Voxel, u32)>,
    mask: u32,
}

impl Table {
    fn cell(&self, v: Voxel) -> usize {
        cell(v, self.mask)
    }

    /// The faces listed in voxel `v`.
    pub fn of(&self, v: Voxel) -> impl Iterator<Item = u32> + '_ {
        let c = self.cell(v);
        let cell = &self.listed[self.start[c] as usize..self.start[c + 1] as usize];
        cell.iter().filter(move |(w, _)| *w == v).map(|(_, f)| *f)
    }

    /// Every face at the positions `at`.
    pub fn new(mesh: &Mesh, at: &[Four], threads: usize) -> Table {
        let faces = mesh.faces();
        let size = 4096;
        let mut parts: Vec<Vec<(Voxel, u32)>> = vec![Vec::new(); faces.len().div_ceil(size)];
        each(
            threads,
            parts.iter_mut().enumerate().collect(),
            |(k, to)| {
                let mut list = Vec::new();
                to.reserve(size * 3);
                for (i, f) in faces[k * size..].iter().take(size).enumerate() {
                    voxels_of(&corners(at, f), &mut list);
                    to.extend(list.iter().map(|v| (*v, (k * size + i) as u32)));
                }
            },
        );
        let n: usize = parts.iter().map(Vec::len).sum();
        let mask = (n.next_power_of_two() / 2).max(1) as u32 - 1;
        let mut start = vec![0u32; mask as usize + 2];
        for (v, _) in parts.iter().flatten() {
            start[cell(*v, mask) + 1] += 1;
        }
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let mut next = start.clone();
        let mut listed = vec![([0; 3], 0); n];
        for l in parts.iter().flatten() {
            let to = &mut next[cell(l.0, mask)];
            listed[*to as usize] = *l;
            *to += 1;
        }
        Table {
            start,
            listed,
            mask,
        }
    }
}

fn cell(v: Voxel, mask: u32) -> usize {
    let h = (v[0] as u32).wrapping_mul(0x9E37_79B1)
        ^ (v[1] as u32).wrapping_mul(0x85EB_CA77)
        ^ (v[2] as u32).wrapping_mul(0xC2B2_AE3D);
    ((h ^ (h >> 15)) & mask) as usize
}

/// The faces that cut another one they share no corner with.
pub fn crossing_faces(mesh: &Mesh, at: &[Four], threads: usize) -> Vec<bool> {
    let table = Table::new(mesh, at, threads);
    let faces = mesh.faces();
    let mut crosses = vec![false; faces.len()];
    let size = 2048;
    let jobs = crosses.chunks_mut(size).enumerate().collect();
    each(threads, jobs, |(k, to): (usize, &mut [bool])| {
        let (mut list, mut seen) = (Vec::new(), Vec::new());
        for (i, to) in to.iter_mut().enumerate() {
            let f = k * size + i;
            let face = &faces[f];
            let t = corners(at, face);
            voxels_of(&t, &mut list);
            seen.clear();
            *to = list.iter().any(|v| {
                table.of(*v).any(|g| {
                    if seen.contains(&g) || share_a_corner(face, &faces[g as usize]) {
                        return false;
                    }
                    seen.push(g);
                    let u = corners(at, &faces[g as usize]);
                    triangles_meet(&t, &u)
                })
            });
        }
    });
    crosses
}

#[inline(always)]
pub fn share_a_corner(a: &[u32; 3], b: &[u32; 3]) -> bool {
    a.iter().any(|v| b.contains(v))
}

impl Shape {
    /// `MRISremoveIntersections` (§154.6, no hole filled): the vertices of faces that cut others drawn to the middle of their neighbours
    /// until none does, or for 102 rounds. Vertices taken out neither move nor count. Its lines go to standard output.
    pub fn remove_crossings(&mut self, p: &mut Process) {
        let marked = |at: &[Four]| {
            let crosses = crossing_faces(&self.mesh, at, self.threads);
            let mut of: Vec<u32> = Vec::new();
            let mut n = 0;
            for (f, _) in crosses.iter().enumerate().filter(|(_, c)| **c) {
                n += 1;
                of.extend(self.mesh.faces()[f]);
            }
            of.sort_unstable();
            of.dedup();
            (n, of)
        };
        let (mut count, mut moving) = marked(&self.at);
        if count == 0 {
            return;
        }
        p.put_out(b"removing intersecting faces\n");
        let mut at = self.at.clone();
        let (mut before, mut least) = (self.at.len(), self.at.len());
        let mut best = at.clone();
        let mut idle = 0;
        for step in 0.. {
            if count == 0 {
                break;
            }
            if count >= before {
                idle += 1;
                p.put_out(
                    format!("step {idle} with no progress (num={count}, old_num={before})\n")
                        .as_bytes(),
                );
                if idle > 15 {
                    break;
                }
            } else {
                idle = 0;
                if count < least {
                    least = count;
                    best.copy_from_slice(&at);
                }
            }
            before = count;
            p.put_out(format!("{step:03}: {count} intersecting\n").as_bytes());
            moving.retain(|&v| !self.is_ripped(v as usize));
            self.bubble(&mut at, &moving, 100);
            (count, moving) = marked(&at);
            if step >= 101 {
                break;
            }
        }
        if count > least {
            at = best;
            count = marked(&at).0;
        }
        p.put_out(format!("terminating search with {count} intersecting\n").as_bytes());
        self.place(at);
    }

    /// `passes` times the listed vertices moved to the mean of themselves and their first neighbours (§146.1).
    fn bubble(&self, at: &mut [Four], moving: &[u32], passes: usize) {
        let mut next = vec![[0f32; 4]; moving.len()];
        for _ in 0..passes {
            for (&v, to) in moving.iter().zip(&mut next) {
                let mut sum = at[v as usize];
                let mut n = 1f32;
                for &w in self.rings.within(v as usize, 1) {
                    if !self.is_ripped(w as usize) {
                        let q = at[w as usize];
                        for k in 0..3 {
                            sum[k] += q[k];
                        }
                        n += 1.0;
                    }
                }
                *to = [sum[0] / n, sum[1] / n, sum[2] / n, 0.0];
            }
            for (&v, q) in moving.iter().zip(&next) {
                at[v as usize] = *q;
            }
        }
    }
}
