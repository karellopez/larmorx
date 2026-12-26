// SPDX-License-Identifier: Apache-2.0
//! The last folds of a sphere (`specs/freesurfer-mris-sphere.md` §4.6): faces the descent left turned over, taken out one neighbourhood
//! at a time.
//!
//! What folds are left lie together where a finger of the cortex, a few dozen vertices deep, is squeezed into a hundredth of a
//! millimetre. Smoothing them in place, as FreeSurfer does up to 1,000 times, leaves them squeezed and turning over by turns. Here the
//! faces and a few rings around them are laid out anew: every vertex inside the outer ring at a weighted mean of its neighbours. With the
//! outer ring held still around them and any weights above 0 such a layout has no face turned over (Tutte 1963, for an outer ring without
//! dents, and near enough for one with small ones); the weights are raised on long edges and lowered on short ones, a few times over, until
//! the squeezed faces have room. The rings are taken one more at a time, so that the rest of the sphere stays the descent's.

use larmorx_fs_core::Process;
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::Four;

type Point = [f64; 3];

/// Six times a face's volume with the centre of the unit sphere, about twice its area: up to here it counts as turned over, and what a
/// face laid out anew should have at the least. Rounding the places to the file's floats changes it by some 1e-10.
const LEAST: f64 = 2e-10;
const ENOUGH: f64 = 4e-9;
/// A layout whose least face is as good as 0: a pocket (see [`remove`]).
const FLAT: f64 = 1e-13;
/// The steps of smoothing at the most, and those without a face fewer.
const STEPS: usize = 1000;
const PATIENCE: usize = 100;
/// The most rings taken around the folds, the layouts tried for each, and the sweeps that settle one.
const RINGS: usize = 16;
const LAYOUTS: usize = 24;
const SWEEPS: usize = 300;

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Point) -> Point {
    let l = dot(a, a).sqrt();
    if l > 0.0 { a.map(|c| c / l) } else { a }
}

struct Folds<'a> {
    mesh: &'a Mesh,
    at: Vec<Point>,
}

/// A layout: the least of its faces, and where the vertices inside go.
struct Layout {
    least: f64,
    places: Vec<(u32, Point)>,
}

impl Folds<'_> {
    /// Above 0 for a face the right way round.
    fn turn(&self, f: usize) -> f64 {
        let [a, b, c] = self.mesh.faces()[f].map(|v| self.at[v as usize]);
        dot(a, cross(b, c))
    }

    /// The vertices of some faces and `rings` rings around them.
    fn around(&self, faces: &[u32], rings: usize) -> Vec<u32> {
        let mut list: Vec<u32> =
            (faces.iter().flat_map(|&f| self.mesh.faces()[f as usize])).collect();
        list.sort_unstable();
        list.dedup();
        for _ in 0..rings {
            let near = |&v: &u32| self.mesh.neighbours().of(v as usize).iter().copied();
            let more: Vec<u32> = list.iter().flat_map(near).collect();
            list.extend(more);
            list.sort_unstable();
            list.dedup();
        }
        list
    }

    /// The faces around some vertices.
    fn faces_of(&self, vertices: &[u32]) -> Vec<u32> {
        let of = |&v: &u32| self.mesh.corners().of(v as usize).iter();
        let mut list: Vec<u32> = vertices
            .iter()
            .flat_map(of)
            .map(|c| c.face() as u32)
            .collect();
        list.sort_unstable();
        list.dedup();
        list
    }

    /// The corners of the faces turned over moved 0.99 of the way to the middle of their neighbours, all at once, again and again: a fold
    /// spreads until it is gone. Every ten steps without fewer of them the part of the way is made a twentieth smaller; after fifty the
    /// corners' neighbours move too. FreeSurfer does this with the whole surface; here only the faces around what moved are looked at.
    /// What is left after [`STEPS`], or [`PATIENCE`] without fewer, is given back; each step's count goes into `told`.
    fn smooth(&mut self, mut bad: Vec<u32>, told: &mut Vec<usize>) -> Vec<u32> {
        let (mut part, mut wide, mut fewest, mut since) = (0.99, 0, bad.len(), 0);
        for _ in 0..STEPS {
            if bad.is_empty() || since > PATIENCE {
                break;
            }
            told.push(bad.len());
            let moving = self.around(&bad, wide);
            let to: Vec<Point> = moving
                .iter()
                .map(|&v| {
                    let near = self.mesh.neighbours().of(v as usize);
                    let q = self.at[v as usize];
                    let mut s = [0.0; 3];
                    for &w in near {
                        let r = self.at[w as usize];
                        s = std::array::from_fn(|k| s[k] + (r[k] - q[k]));
                    }
                    let by = part / near.len() as f64;
                    unit(std::array::from_fn(|k| q[k] + by * s[k]))
                })
                .collect();
            for (&v, q) in moving.iter().zip(to) {
                self.at[v as usize] = q;
            }
            let mut look = self.faces_of(&moving);
            look.extend(bad);
            look.sort_unstable();
            look.dedup();
            look.retain(|&f| self.turn(f as usize) <= LEAST);
            bad = look;
            if bad.len() < fewest {
                (fewest, since) = (bad.len(), 0);
                continue;
            }
            since += 1;
            if since % 10 == 0 && part > 0.01 {
                part *= 0.95;
            }
            if since == 50 && wide == 0 {
                (wide, part, since) = (1, 0.99, 0);
            }
        }
        bad
    }

    /// The folds in groups whose surroundings do not touch.
    fn groups(&self, bad: &[u32]) -> Vec<Vec<u32>> {
        let mut groups: Vec<(Vec<u32>, Vec<u32>)> = Vec::new();
        for &f in bad {
            let mut near = self.around(&[f], 2);
            let mut faces = vec![f];
            groups.retain_mut(|(others, there)| {
                let touch = there.iter().any(|v| near.binary_search(v).is_ok());
                if touch {
                    faces.append(others);
                    near.append(there);
                    near.sort_unstable();
                    near.dedup();
                }
                !touch
            });
            faces.sort_unstable();
            groups.push((faces, near));
        }
        groups.into_iter().map(|(f, _)| f).collect()
    }

    /// The best layout of the vertices within `rings` rings of some faces, the last ring held still.
    fn lay_out(&self, faces: &[u32], rings: usize) -> Option<Layout> {
        let inside = self.around(faces, rings - 1);
        let all = self.around(faces, rings);
        let held = |v: &u32| inside.binary_search(v).is_err();
        // seen from the middle of the ring held still, great circles are straight lines
        let mut middle = [0.0; 3];
        for v in all.iter().filter(|v| held(v)) {
            let p = self.at[*v as usize];
            middle = std::array::from_fn(|k| middle[k] + p[k]);
        }
        let n = unit(middle);
        let side = if n[0].abs() < 0.6 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let x = unit(cross(side, n));
        let y = cross(n, x);
        let place = |v: u32| all.binary_search(&v).ok();
        let mut q = Vec::with_capacity(all.len());
        for &v in &all {
            let p = self.at[v as usize];
            let up = dot(p, n);
            if up < 0.3 {
                return None;
            }
            q.push([dot(p, x) / up, dot(p, y) / up]);
        }
        let own: Vec<(usize, Vec<usize>)> = inside
            .iter()
            .filter_map(|&v| {
                let near = self.mesh.neighbours().of(v as usize);
                Some((place(v)?, near.iter().filter_map(|&w| place(w)).collect()))
            })
            .collect();
        let corners: Vec<[usize; 3]> = (self.faces_of(&inside).iter())
            .filter_map(|&f| {
                let [a, b, c] = self.mesh.faces()[f as usize].map(place);
                Some([a?, b?, c?])
            })
            .collect();
        let mut weight: Vec<Vec<f64>> = own.iter().map(|(_, l)| vec![1.0; l.len()]).collect();
        let mut best: Option<(f64, Vec<[f64; 2]>)> = None;
        for _ in 0..LAYOUTS {
            for _ in 0..SWEEPS {
                let mut moved = 0f64;
                for ((v, near), w) in own.iter().zip(&weight) {
                    let (mut s, mut all) = ([0.0; 2], 0.0);
                    for (&j, &w) in near.iter().zip(w) {
                        s = [s[0] + w * q[j][0], s[1] + w * q[j][1]];
                        all += w;
                    }
                    // (a little farther than the mean: the sweeps settle sooner)
                    let step = [s[0] / all - q[*v][0], s[1] / all - q[*v][1]].map(|d| 1.5 * d);
                    q[*v] = [q[*v][0] + step[0], q[*v][1] + step[1]];
                    moved = moved.max(step[0].abs()).max(step[1].abs());
                }
                if moved < 1e-9 {
                    break;
                }
            }
            let least = (corners.iter())
                .map(|&[a, b, c]| {
                    let (u, v) = (
                        [q[b][0] - q[a][0], q[b][1] - q[a][1]],
                        [q[c][0] - q[a][0], q[c][1] - q[a][1]],
                    );
                    u[0] * v[1] - u[1] * v[0]
                })
                .fold(f64::INFINITY, f64::min);
            if best.as_ref().is_none_or(|(m, _)| least > *m) {
                best = Some((least, q.clone()));
            }
            // long edges pull more, short ones less
            let far = |a: [f64; 2], b: [f64; 2]| {
                let d = [a[0] - b[0], a[1] - b[1]];
                (d[0] * d[0] + d[1] * d[1]).sqrt()
            };
            let lengths = own
                .iter()
                .flat_map(|(v, l)| l.iter().map(|&j| far(q[*v], q[j])));
            let (sum, count) = lengths.fold((0.0, 0.0), |(s, n), l| (s + l, n + 1.0));
            let mean = sum / count;
            for ((v, near), w) in own.iter().zip(&mut weight) {
                for (&j, w) in near.iter().zip(w) {
                    *w = (*w * (far(q[*v], q[j]) / mean + 0.02)).clamp(1e-6, 1e6);
                }
            }
        }
        let (_, q) = best?;
        let places: Vec<(u32, Point)> = inside
            .iter()
            .filter_map(|&v| {
                let [a, b] = q[place(v)?];
                Some((v, unit(std::array::from_fn(|k| n[k] + a * x[k] + b * y[k]))))
            })
            .collect();
        let there = |v: u32| match inside.binary_search(&v) {
            Ok(i) => places[i].1,
            Err(_) => self.at[v as usize],
        };
        let least = (self.faces_of(&inside).iter())
            .map(|&f| {
                let [a, b, c] = self.mesh.faces()[f as usize].map(there);
                dot(a, cross(b, c))
            })
            .fold(f64::INFINITY, f64::min);
        Some(Layout { least, places })
    }
}

/// The faces turned over at some places as the file will hold them.
fn turned_over(mesh: &Mesh, at: &[Four]) -> usize {
    let of = |v: u32| {
        let q = at[v as usize];
        [q[0], q[1], q[2]].map(f64::from)
    };
    let over = |f: &&[u32; 3]| {
        let [a, b, c] = f.map(of);
        dot(a, cross(b, c)) < 0.0
    };
    mesh.faces().iter().filter(over).count()
}

/// The faces still turned over taken out of the sphere `at` (unit vectors in the file's order); `step` the descent's steps, which the
/// lines are numbered on from.
///
/// A mesh can have two edges between the same two vertices, with a pocket of faces between them (a finger whose neck is one edge wide):
/// both edges are one line on the sphere, so the pocket has no area there, whatever is done. It is laid flat on that line, where the
/// faces' areas are 0 but for rounding.
pub(crate) fn remove(p: &mut Process, mesh: &Mesh, at: &mut [Four], step: usize) {
    let mut s = Folds {
        mesh,
        at: (at.iter())
            .map(|q| unit([q[0], q[1], q[2]].map(f64::from)))
            .collect(),
    };
    let folds = |s: &Folds| -> Vec<u32> {
        let all = 0..mesh.faces().len() as u32;
        all.filter(|&f| s.turn(f as usize) <= LEAST).collect()
    };
    let mut bad = folds(&s);
    let mut count = turned_over(mesh, at);
    let peak = p.vm_peak();
    p.put_out(format!("-01: dt=0.0000, {count:3} negative triangles  VmPeak {peak}\n").as_bytes());
    let mut k = step;
    let mut told = Vec::new();
    bad = s.smooth(bad, &mut told);
    for n in &told {
        p.put_out(format!("{k:03}: dt=0.9900, {n:3} negative triangles\n").as_bytes());
        k += 1;
    }
    for (q, s) in at.iter_mut().zip(&s.at) {
        *q = [s[0] as f32, s[1] as f32, s[2] as f32, 0.0];
    }
    if !told.is_empty() {
        count = turned_over(mesh, at);
    }
    for _ in 0..4 {
        if bad.is_empty() {
            break;
        }
        p.put_out(format!("{k:03}: dt=0.9900, {count:3} negative triangles\n").as_bytes());
        k += 1;
        for group in s.groups(&bad) {
            let mut best: Option<Layout> = None;
            let mut flat = 0;
            for rings in 1..=RINGS {
                let Some(l) = s.lay_out(&group, rings) else {
                    break;
                };
                let enough = l.least > ENOUGH;
                flat += i32::from(l.least.abs() < FLAT);
                if best.as_ref().is_none_or(|b| l.least > b.least + FLAT) {
                    best = Some(l);
                }
                if enough || flat > 2 {
                    break;
                }
            }
            for (v, q) in best.map(|b| b.places).unwrap_or_default() {
                s.at[v as usize] = q;
                at[v as usize] = [q[0] as f32, q[1] as f32, q[2] as f32, 0.0];
            }
        }
        let before = bad.len();
        bad = folds(&s);
        count = turned_over(mesh, at);
        if bad.len() >= before {
            break;
        }
    }
    if count > 0 {
        p.put_out(format!("{k:03}: {count} negative triangles\n").as_bytes());
    }
    p.flush();
}
