// SPDX-License-Identifier: Apache-2.0
//! Faces that cut each other (`specs/freesurfer-surfio.md` §136, §146.1, §154.6): the test of two triangles, the voxels a triangle is
//! listed in, the faces of a surface that cut another one, and their removal.
//!
//! FreeSurfer lists every face in the voxels of 1 mm its triangle passes and tests a face against those it shares a voxel with. Here the
//! faces that could meet are found by their boxes ([`crate::closeby`]) and tested; only a pair that does meet is asked for the voxels, for
//! one that shares none is never seen by FreeSurfer.

use larmorx_fs_core::Process;

use crate::closeby::{Bounds, Closeby};
use crate::mesh::Mesh;
use crate::shape::{Four, Shape};
use crate::threads::{each, pieces};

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

/// The plane of a triangle: its normal, of no particular length, and how far the origin lies from it on that scale.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    normal: [f64; 3],
    far: f64,
}

impl Plane {
    #[inline(always)]
    pub fn of(v: &Triangle) -> Plane {
        let normal = cross(less(v[1], v[0]), less(v[2], v[0]));
        Plane {
            normal,
            far: -dot(normal, v[0]),
        }
    }
}

/// The distances of `u`'s corners from a plane, those next to nothing 0; `None` when all lie on one side.
#[inline(always)]
fn sides(of: &Plane, u: &Triangle) -> Option<[f64; 3]> {
    const NEAR: f64 = 1e-6;
    let (n, far) = (of.normal, of.far);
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
    Some(d)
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
    triangle_meets(v, &Plane::of(v), u)
}

/// The same where the plane of `v` is known already: many are asked by one.
#[inline(always)]
pub fn triangle_meets(v: &Triangle, plane: &Plane, u: &Triangle) -> bool {
    let Some(du) = sides(plane, u) else {
        return false;
    };
    let other = Plane::of(u);
    let Some(dv) = sides(&other, v) else {
        return false;
    };
    let (n1, n2) = (plane.normal, other.normal);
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

/// The voxel of a point in a table of voxels `width` mm wide.
#[inline(always)]
pub fn voxel_as_wide(p: [f64; 3], width: f64) -> Voxel {
    p.map(|c| (c / width + 1000.0) as i32)
}

/// The voxels of 1 mm a triangle is listed in, added to `list` (cleared first): not every one it touches, but those FreeSurfer's walk over
/// it meets, which is what decides whether two faces are compared.
pub fn voxels_of(t: &Triangle, list: &mut Vec<Voxel>) {
    voxels_as_wide(t, 1.0, list);
}

/// The same for voxels `width` mm wide.
pub fn voxels_as_wide(t: &Triangle, width: f64, list: &mut Vec<Voxel>) {
    let voxel = |p: [f64; 3]| voxel_as_wide(p, width);
    let per = 1.0 / width;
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
    let steps = (2.0 * long * per).ceil().max(1.0);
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
            let pieces = (2.0 * dot(rung, rung).sqrt() * per).ceil().max(1.0);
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

/// How far beyond their boxes two triangles are still looked at, mm: further apart than this no two of ordinary size meet in the test's
/// arithmetic. It takes a corner within 1e-6 of the other's plane (times twice its area) for a corner on it, which could make two triangles
/// beside each other meet only if their planes agreed to 1e-5 rad and to 1e-6 mm.
pub const VERGE: f32 = 0.02;

/// Twice the area below which a face is one of nearly no area, mm². The same rule says "in one plane" of everything near such a face, and
/// FreeSurfer does see things in its way there: it is looked at with all faces that share a voxel with it.
pub const TINY: f64 = 2e-2;

/// Whether a triangle has nearly no area.
#[inline(always)]
pub fn is_tiny(t: &Triangle) -> bool {
    let n = cross(less(t[1], t[0]), less(t[2], t[0]));
    let square = dot(n, n);
    // (a number that is none counts as tiny)
    square < TINY * TINY || square.is_nan()
}

/// The sine of the angle between two faces at one vertex below which they lie in one plane to that test. Of faces in one plane it can say
/// that they meet though they lie apart (observed: 0.09 mm, their corners within 6e-6 mm of the plane): they too are looked at with all faces
/// that share a voxel with them. A cortex has next to none.
const FLAT: f64 = 1e-4;

/// The faces that lie in one plane with another face at one of their vertices.
fn flat_faces(mesh: &Mesh, at: &[Four], threads: usize) -> Vec<bool> {
    let faces = mesh.faces();
    let mut normals = vec![[0f64; 3]; faces.len()];
    each(threads, pieces(&mut normals, 8192), |(first, to)| {
        for (to, f) in to.iter_mut().zip(&faces[first..]) {
            let t = corners(at, f);
            let n = cross(less(t[1], t[0]), less(t[2], t[0]));
            let long = dot(n, n).sqrt();
            *to = n.map(|c| c / long);
        }
    });
    let about = mesh.corners();
    let mut flat = vec![false; faces.len()];
    each(threads, pieces(&mut flat, 8192), |(first, to)| {
        for (k, to) in to.iter_mut().enumerate() {
            let f = first + k;
            let beside = |g: usize| {
                let c = cross(normals[f], normals[g]);
                g != f && dot(c, c) < FLAT * FLAT
            };
            *to = faces[f]
                .iter()
                .any(|&v| about.of(v as usize).iter().any(|c| beside(c.face())));
        }
    });
    flat
}

/// The box around a triangle.
pub fn around(t: &Triangle) -> Bounds {
    Bounds {
        low: std::array::from_fn(|k| t[0][k].min(t[1][k]).min(t[2][k]) as f32),
        high: std::array::from_fn(|k| t[0][k].max(t[1][k]).max(t[2][k]) as f32),
    }
}

/// The voxels of 1 mm a box touches, whole.
pub fn whole_voxels(b: Bounds) -> Bounds {
    whole_voxels_as_wide(b, 1.0)
}

/// The voxels `width` mm wide a box touches, whole.
pub fn whole_voxels_as_wide(b: Bounds, width: f32) -> Bounds {
    // (a hair more: a place on a voxel's side belongs to one of two)
    Bounds {
        low: b.low.map(|c| ((c - 1e-3) / width).floor() * width - 1e-3),
        high: b.high.map(|c| ((c + 1e-3) / width).ceil() * width + 1e-3),
    }
}

/// The faces that cut another one they share no corner with.
pub fn crossing_faces(mesh: &Mesh, at: &[Four], threads: usize) -> Vec<bool> {
    let faces = mesh.faces();
    let flat = flat_faces(mesh, at, threads);
    let mut boxes = vec![Bounds::NONE; faces.len()];
    each(threads, pieces(&mut boxes, 8192), |(first, to)| {
        for (k, (to, f)) in to.iter_mut().zip(&faces[first..]).enumerate() {
            let t = corners(at, f);
            *to = if flat[first + k] || is_tiny(&t) {
                whole_voxels(around(&t))
            } else {
                around(&t).grown(VERGE / 2.0)
            };
        }
    });
    let close = Closeby::new(&boxes, faces, threads);
    let found = close.pairs(faces, threads, |pairs, to| {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for &[f, g] in pairs {
            let (t, u) = (
                corners(at, &faces[f as usize]),
                corners(at, &faces[g as usize]),
            );
            // (the answer hardly ever depends on which of the two asks)
            let (one, other) = (triangles_meet(&t, &u), triangles_meet(&u, &t));
            if one || other {
                voxels_of(&t, &mut a);
                voxels_of(&u, &mut b);
                if a.iter().any(|v| b.contains(v)) {
                    to.extend(one.then_some(f));
                    to.extend(other.then_some(g));
                }
            }
        }
    });
    let mut crosses = vec![false; faces.len()];
    for f in found.into_iter().flatten() {
        crosses[f as usize] = true;
    }
    crosses
}

#[inline(always)]
pub fn share_a_corner(a: &[u32; 3], b: &[u32; 3]) -> bool {
    a.iter().any(|v| b.contains(v))
}

impl Shape {
    /// `MRISremoveIntersections` (§154.6, no hole filled): the vertices of faces that cut others drawn to the middle of their neighbours
    /// until none does, or for 102 rounds. Vertices taken out neither move nor count. Its lines go to standard output.
    /// Gives the vertices of the faces that still cross, in the order of their numbers (FreeSurfer leaves them marked).
    pub fn remove_crossings(&mut self, p: &mut Process) -> Vec<u32> {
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
            return Vec::new();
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
            (count, moving) = marked(&at);
        }
        p.put_out(format!("terminating search with {count} intersecting\n").as_bytes());
        self.place(at);
        moving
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// A sheet of `n` by `n` squares, each cut in two, folded back over itself and shaken; a few vertices on top of each other.
    fn sheet(n: u32, draw: &mut impl FnMut() -> f32) -> (Mesh, Vec<Four>) {
        let mut faces = Vec::new();
        for i in 0..n - 1 {
            for j in 0..n - 1 {
                let v = i * n + j;
                faces.push([v, v + 1, v + n]);
                faces.push([v + 1, v + n + 1, v + n]);
            }
        }
        let mut at: Vec<Four> = (0..n * n)
            .map(|v| {
                let (i, j) = ((v / n) as f32, (v % n) as f32);
                let fold = (i - n as f32 / 2.0).abs();
                let shaken = [0; 3].map(|_| 0.5 * (draw() - 0.5));
                [
                    0.8 * fold + shaken[0],
                    0.8 * j + shaken[1],
                    0.06 * i + shaken[2],
                    0.0,
                ]
            })
            .collect();
        for v in (7..at.len()).step_by(41) {
            at[v] = at[v - 1];
            at[v][0] += 1e-4 * draw();
        }
        (Mesh::new(at.len(), faces), at)
    }

    /// The faces that cross others beside a look at every pair, on one thread and on three.
    /// Two faces nearly in one plane, 0.09 mm apart: FreeSurfer's test takes them to meet, and they share a voxel.
    #[test]
    fn faces_apart_in_one_plane() {
        let one = [
            [3.358_612_5, 3.25, 2.033_611],
            [3.848_355_5, 3.250_000_5, 2.379_273_4],
            [3.999_187_2, 3.25, 1.819_551_5],
        ];
        let two = [
            [3.485_693_5, 3.250_003_3, 2.710_112_6],
            [3.070_627_5, 3.249_999_8, 2.473_203_7],
            [3.086_578, 3.250_005_7, 3.031_222],
        ];
        // (each with a neighbour in its plane)
        let far = |t: [[f32; 3]; 3]| std::array::from_fn(|k| t[1][k] + t[2][k] - t[0][k]);
        let at: Vec<Four> = [
            one[0],
            one[1],
            one[2],
            far(one),
            two[0],
            two[1],
            two[2],
            far(two),
        ]
        .map(|q: [f32; 3]| [q[0], q[1], q[2], 0.0])
        .to_vec();
        let faces = vec![[0, 1, 2], [3, 2, 1], [4, 5, 6], [7, 6, 5]];
        let mesh = Mesh::new(8, faces);
        let found = crossing_faces(&mesh, &at, 2);
        assert_eq!(found, [true, false, true, false]);
        // the same two alone have no neighbour that says so
        let alone = Mesh::new(8, vec![[0, 1, 2], [4, 5, 6]]);
        assert_eq!(crossing_faces(&alone, &at, 1), [false, false]);
    }

    #[test]
    fn crossings_beside_every_pair() {
        let mut state = 9u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        for n in [5, 14, 25] {
            let (mesh, at) = sheet(n, &mut draw);
            let faces = mesh.faces();
            let triangles: Vec<Triangle> = faces.iter().map(|f| corners(&at, f)).collect();
            let listed: Vec<Vec<Voxel>> = triangles
                .iter()
                .map(|t| {
                    let mut list = Vec::new();
                    voxels_of(t, &mut list);
                    list
                })
                .collect();
            let want: Vec<bool> = (0..faces.len())
                .map(|f| {
                    (0..faces.len()).any(|g| {
                        !share_a_corner(&faces[f], &faces[g])
                            && listed[f].iter().any(|v| listed[g].contains(v))
                            && triangles_meet(&triangles[f], &triangles[g])
                    })
                })
                .collect();
            for threads in [1, 3] {
                assert!(crossing_faces(&mesh, &at, threads) == want, "{n}");
            }
            assert!(n < 14 || want.iter().filter(|c| **c).count() > 20);
        }
    }

    /// Triangles that cross, that only touch, side by side in one plane, one in another.
    #[test]
    fn pairs_of_triangles() {
        let t = |p: [[i32; 3]; 3]| p.map(|c| c.map(f64::from));
        let flat = t([[0, 0, 0], [4, 0, 0], [0, 4, 0]]);
        for (other, meet) in [
            ([[1, 1, -1], [1, 1, 1], [2, 1, 1]], true),
            ([[1, 1, 0], [1, 1, 2], [2, 1, 2]], true),
            ([[1, 1, 1], [1, 1, 2], [2, 1, 2]], false),
            ([[5, 5, 0], [9, 5, 0], [5, 9, 0]], false),
            ([[1, 1, 0], [2, 1, 0], [1, 2, 0]], true),
            ([[-1, 1, 0], [6, 1, 0], [-1, 2, 0]], true),
            ([[5, 1, -1], [5, 1, 1], [6, 1, 1]], false),
        ] {
            assert_eq!(triangles_meet(&flat, &t(other)), meet, "{other:?}");
            assert_eq!(triangles_meet(&t(other), &flat), meet, "{other:?}");
        }
    }

    /// A sheet folded through itself drawn apart; a vertex that was taken out stays.
    #[test]
    fn crossings_removed() {
        let mut state = 4u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        let (mesh, mut at) = sheet(9, &mut draw);
        at[40][2] -= 3.0;
        let mut s = Shape::new(Arc::new(mesh), at.clone(), 1);
        s.rip(3);
        let mut p = Process::silent(
            larmorx_fs_core::Environment::default(),
            larmorx_core::defects::UpstreamDefects::Reproduce,
        );
        s.remove_crossings(&mut p);
        assert_eq!(s.at[3], at[3]);
        let left = crossing_faces(&s.mesh, &s.at, 1);
        let before = crossing_faces(&s.mesh, &at, 1);
        let count = |c: &[bool]| c.iter().filter(|c| **c).count();
        assert!(count(&left) < count(&before));
    }
}
