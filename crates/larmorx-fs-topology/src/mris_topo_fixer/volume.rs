// SPDX-License-Identifier: Apache-2.0
//! How well a patch parts the bright tissue from the dark one (`specs/mris_topo_fixer.md` §5 steps 3.3, 5 and 6): a box of voxels of a third
//! of a millimetre around the defect, each on one side of the surface with the patch in it.

use larmorx_core::math;
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::Four;

use super::sheet::Sheet;
use crate::mris_fix_topology::grid::Image;

type Point = [f32; 3];

const PER_MM: f32 = 3.0;
/// A voxel no face is near.
const FAR: f32 = 1000.0;
/// How far from a face a voxel's distance to it counts, mm: half a millimetre, and what single precision may add to it.
const WITHIN: f32 = 0.51;

fn less(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn plus(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn dot(a: Point, b: Point) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn three(q: &Four) -> Point {
    [q[0], q[1], q[2]]
}

/// A face and the directions its corners and edges look in.
struct Facet {
    q: [Point; 3],
    n: Point,
    corner: [Point; 3],
    edge: [Point; 3],
}

/// A face of the surface around the patch, beside its corners' numbers in the patch (`u32::MAX`: not in it).
struct Outer {
    q: [Point; 3],
    n: Point,
    inner: [u32; 3],
    /// Its directions as far as the patch has no part in them.
    corner: [Point; 3],
    edge: [Option<Point>; 3],
}

/// The box around a defect.
pub(crate) struct Volume {
    pub size: [usize; 3],
    low: Point,
    /// How unlikely each voxel's intensity is as white and as gray matter.
    white: Vec<f32>,
    gray: Vec<f32>,
    /// The sides of the patch as it was given.
    first: Vec<f32>,
    /// The faces outside that touch the patch, and their numbers.
    outer: Vec<(Outer, u32)>,
    /// The distance to the nearest of the others, and that one's number.
    around: Vec<(f32, u32)>,
    /// For each vertex of the patch the sum over its faces outside the patch, their normals by their angles there.
    sums: Vec<Point>,
    /// The normals of the faces outside the patch on its border's edges.
    beyond: Vec<([u32; 2], Point)>,
}

/// A face's angle at a corner.
fn angle(q: &[Point; 3], k: usize) -> f32 {
    let (a, b) = (less(q[(k + 1) % 3], q[k]), less(q[(k + 2) % 3], q[k]));
    let cosine = (dot(a, b) / dot(a, a).sqrt()) / dot(b, b).sqrt();
    math::acosf_glibc(if cosine >= 1.0 {
        1.0
    } else if cosine <= 0.0 {
        0.0
    } else {
        cosine
    })
}

fn weighed(n: Point, a: f32) -> Point {
    n.map(|c| c * a)
}

/// The intensities the two tissues have around the defect, and which one is the brighter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tissues {
    pub white: f32,
    pub gray: f32,
    pub contrast: i32,
}

impl Volume {
    /// The box of the vertices `list` of a surface, and the surface outside the patch (`number`: a vertex's place in the patch).
    pub fn new(
        mesh: &Mesh,
        at: &[Four],
        normals: &[Four],
        list: &[u32],
        number: &[u32],
        image: &Image,
        t: Tissues,
    ) -> Volume {
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for q in list.iter().map(|&v| &at[v as usize]) {
            for k in 0..3 {
                low[k] = low[k].min(q[k]);
                high[k] = high[k].max(q[k]);
            }
        }
        let (low, high) = (low.map(|c| c - 1.0), high.map(|c| c + 1.0));
        let size: [usize; 3] =
            std::array::from_fn(|k| (PER_MM * (high[k] - low[k])).ceil() as usize);
        let n = size.iter().product();
        let (mut white, mut gray) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let sigma = f64::from((t.white - t.gray).abs()) / 2.0;
        for z in 0..size[2] {
            for y in 0..size[1] {
                for x in 0..size[0] {
                    let q = [x, y, z];
                    let q = std::array::from_fn(|k| f64::from(low[k] + q[k] as f32 / PER_MM));
                    // (as it is between the voxels, not cut to a whole number: observed)
                    let v = image.at(q);
                    let term = |mean: f32, none: bool| {
                        let d = (v - f64::from(mean)) / sigma;
                        if none { 0.0 } else { (d * d) as f32 }
                    };
                    let bright = |mean: f32, more: bool| {
                        let v = v - f64::from(mean);
                        if more { v > 0.0 } else { v < 0.0 }
                    };
                    white.push(term(t.white, bright(t.white, t.contrast == 1)));
                    gray.push(term(t.gray, bright(t.gray, t.contrast != 1)));
                }
            }
        }
        let mut v = Volume {
            size,
            low,
            white,
            gray,
            first: Vec::new(),
            outer: Vec::new(),
            around: vec![(FAR, u32::MAX); n],
            sums: vec![[0.0; 3]; list.len()],
            beyond: Vec::new(),
        };
        v.surround(mesh, at, normals, number);
        v
    }

    /// The faces outside the patch looked at once.
    fn surround(&mut self, mesh: &Mesh, at: &[Four], normals: &[Four], number: &[u32]) {
        let faces = mesh.faces();
        let marked = |f: usize| faces[f].iter().all(|&v| number[v as usize] != u32::MAX);
        let place = |f: usize| faces[f].map(|v| three(&at[v as usize]));
        let sum = |v: usize| {
            let mut s = [0f32; 3];
            for c in mesh.corners().of(v) {
                let f = c.face();
                if !marked(f) {
                    let a = angle(&place(f), c.place());
                    s = plus(s, weighed(three(&normals[f]), a));
                }
            }
            s
        };
        for (v, &k) in number.iter().enumerate().filter(|(_, k)| **k != u32::MAX) {
            if let Some(to) = self.sums.get_mut(k as usize) {
                *to = sum(v);
            }
        }
        for (f, t) in faces.iter().enumerate().filter(|(f, _)| !marked(*f)) {
            let q = place(f);
            let inner = t.map(|v| number[v as usize]);
            for k in 0..3 {
                let (a, b) = (inner[k], inner[(k + 1) % 3]);
                if a != u32::MAX && b != u32::MAX {
                    self.beyond.push(([a.min(b), a.max(b)], three(&normals[f])));
                }
            }
            if self.span(&q).is_none() {
                continue;
            }
            let edge = std::array::from_fn(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let own = mesh.corners().of(a as usize).iter().map(|c| c.face());
                let mut other = own.filter(|&g| g != f && faces[g].contains(&b));
                other
                    .next()
                    .filter(|&g| !marked(g))
                    .map(|g| plus(three(&normals[f]), three(&normals[g])))
            });
            let corner = std::array::from_fn(|k| {
                if inner[k] == u32::MAX {
                    sum(t[k] as usize)
                } else {
                    [0.0; 3]
                }
            });
            let by = f as u32;
            if inner == [u32::MAX; 3] {
                let edge =
                    edge.map(|e| e.unwrap_or_else(|| plus(three(&normals[f]), three(&normals[f]))));
                let f = Facet {
                    q,
                    n: three(&normals[f]),
                    corner,
                    edge,
                };
                let mut around = std::mem::take(&mut self.around);
                self.measure(&f, |i, far| {
                    if far.abs() < around[i].0.abs() {
                        around[i] = (far, by);
                    }
                });
                self.around = around;
                continue;
            }
            let o = Outer {
                q,
                n: three(&normals[f]),
                inner,
                corner,
                edge,
            };
            self.outer.push((o, by));
        }
    }

    /// The voxels within half a millimetre of a face's box, and a hair more: what lies further from every face takes the side of what lies
    /// beside it. (FreeSurfer measures from the voxels within a millimetre.)
    fn span(&self, q: &[Point; 3]) -> Option<[std::ops::Range<usize>; 3]> {
        let mut r = [0..0, 0..0, 0..0];
        for k in 0..3 {
            let (a, b) = (
                q[0][k].min(q[1][k]).min(q[2][k]),
                q[0][k].max(q[1][k]).max(q[2][k]),
            );
            let of = |c: f32| PER_MM * (c - self.low[k]);
            let low = ((of(a) - PER_MM * WITHIN).ceil() as i32).max(0);
            let high = ((of(b) + PER_MM * WITHIN).floor() as i32).min(self.size[k] as i32 - 1);
            if low > high {
                return None;
            }
            r[k] = low as usize..high as usize + 1;
        }
        Some(r)
    }

    /// Of a row of voxels those within half a millimetre of a face's plane, `a` the first one's distance and `s` a step's.
    fn beside_plane(xs: &std::ops::Range<usize>, a: f64, s: f64) -> std::ops::Range<usize> {
        let within = f64::from(WITHIN);
        if s.abs() < 1e-9 {
            // (a face of no area has no plane: all of them)
            return if a.abs() > within { 0..0 } else { xs.clone() };
        }
        let (u, v) = ((-within - a) / s, (within - a) / s);
        let low = u.min(v).ceil().max(xs.start as f64) as usize;
        let high = u.max(v).floor().min(xs.end as f64 - 1.0) as usize + 1;
        if u.min(v) > xs.end as f64 || u.max(v) < xs.start as f64 {
            0..0
        } else {
            low..high.max(low)
        }
    }

    /// The distances of the voxels around a face to it.
    fn measure(&self, f: &Facet, mut keep: impl FnMut(usize, f32)) {
        let Some([xs, ys, zs]) = self.span(&f.q) else {
            return;
        };
        let e: [Point; 3] = std::array::from_fn(|k| less(f.q[(k + 1) % 3], f.q[k]));
        let across: [Point; 3] = std::array::from_fn(|k| cross(f.n, e[k]));
        let square = e.map(|e| dot(e, e));
        for z in zs {
            for y in ys.clone() {
                let row = (z * self.size[1] + y) * self.size[0];
                let p = [
                    f64::from(self.low[0]) - f64::from(f.q[0][0]),
                    f64::from(self.low[1]) + y as f64 / 3.0 - f64::from(f.q[0][1]),
                    f64::from(self.low[2]) + z as f64 / 3.0 - f64::from(f.q[0][2]),
                ];
                let n = f.n.map(f64::from);
                let a = p[0] * n[0] + p[1] * n[1] + p[2] * n[2];
                for x in Self::beside_plane(&xs, a, n[0] / 3.0) {
                    let q = [x, y, z];
                    let q: Point = std::array::from_fn(|k| self.low[k] + q[k] as f32 / PER_MM);
                    let v: [Point; 3] = std::array::from_fn(|k| less(q, f.q[k]));
                    let side: [f32; 3] = std::array::from_fn(|k| dot(v[k], across[k]));
                    let far = if side.iter().all(|s| *s >= 0.0) {
                        let m = plus(plus(v[0], v[1]), v[2]);
                        dot(f.n, m.map(|c| c / 3.0))
                    } else {
                        // (the nearest's distance with the last one's side: observed)
                        let mut best = FAR;
                        let mut outside = false;
                        let mut take = |far: f32, sign: f32| {
                            best = best.min(far);
                            outside = sign > 0.0;
                        };
                        for k in 0..3 {
                            if side[k] > 0.0 {
                                continue;
                            }
                            let t = dot(v[k], e[k]);
                            if t < 0.0 {
                                take(dot(v[k], v[k]).sqrt(), dot(f.corner[k], v[k]));
                            } else if t < square[k] {
                                let s = dot(v[k], v[k]) - t * t / square[k];
                                take(s.max(0.0).sqrt(), dot(f.edge[k], v[k]));
                            } else {
                                let j = (k + 1) % 3;
                                take(dot(v[j], v[j]).sqrt(), dot(f.corner[j], v[j]));
                            }
                        }
                        if outside { best } else { -best }
                    };
                    keep(row + x, far);
                }
            }
        }
    }

    /// Which side of the surface with the patch `s` in it each voxel lies on: from -1 to 1 within half a millimetre.
    fn sides(&self, s: &Sheet) -> Vec<f32> {
        let mut d = vec![FAR; self.white.len()];
        let nearest = |to: &mut f32, far: f32| {
            if far.abs() < to.abs() {
                *to = far;
            }
        };
        let normal = |f: usize| three(&s.face[f]);
        // the directions at the patch's corners, the faces outside it first
        let corner: Vec<Point> = (0..s.at.len())
            .map(|v| {
                let mut sum = if s.is_inner(v) {
                    [0.0; 3]
                } else {
                    self.sums.get(v).copied().unwrap_or_default()
                };
                for c in &s.own[v] {
                    let q = s.faces[c.face()].map(|v| three(&s.at[v as usize]));
                    sum = plus(sum, weighed(normal(c.face()), angle(&q, c.place())));
                }
                sum
            })
            .collect();
        let across = |a: u32, b: u32, f: usize| {
            let own = s.own[a as usize].iter().map(|c| c.face());
            own.into_iter().find(|&g| g != f && s.faces[g].contains(&b))
        };
        for (f, t) in s.faces.iter().enumerate() {
            let n = normal(f);
            let edge = std::array::from_fn(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let other = across(a, b, f).map(normal).or_else(|| {
                    let key = [a.min(b), a.max(b)];
                    self.beyond.iter().find(|e| e.0 == key).map(|e| e.1)
                });
                plus(n, other.unwrap_or(n))
            });
            self.measure(
                &Facet {
                    q: t.map(|v| three(&s.at[v as usize])),
                    n,
                    corner: t.map(|v| corner[v as usize]),
                    edge,
                },
                |i, far| nearest(&mut d[i], far),
            );
        }
        // the faces outside that share something with the patch, and what the others gave once; of two as near the one that comes first
        let mut around = self.around.clone();
        for (o, by) in &self.outer {
            let edge = std::array::from_fn(|k| {
                o.edge[k].unwrap_or_else(|| {
                    let (a, b) = (o.inner[k], o.inner[(k + 1) % 3]);
                    let inner = a != u32::MAX && b != u32::MAX;
                    let other = if inner {
                        across(a, b, usize::MAX)
                    } else {
                        None
                    };
                    plus(o.n, other.map_or(o.n, normal))
                })
            });
            let of = |k: usize| {
                if o.inner[k] == u32::MAX {
                    o.corner[k]
                } else {
                    corner[o.inner[k] as usize]
                }
            };
            self.measure(
                &Facet {
                    q: o.q,
                    n: o.n,
                    corner: std::array::from_fn(of),
                    edge,
                },
                |i, far| {
                    let to = &mut around[i];
                    if far.abs() < to.0.abs() || (far.abs() == to.0.abs() && *by < to.1) {
                        *to = (far, *by);
                    }
                },
            );
        }
        for (to, (far, _)) in d.iter_mut().zip(&around) {
            nearest(to, *far);
        }
        self.settle(&mut d);
        d
    }

    /// The distances as sides: what lies further than half a millimetre from the surface takes the side of what lies beside it.
    fn settle(&self, d: &mut [f32]) {
        let [w, h, deep] = self.size;
        let at = |x: usize, y: usize, z: usize| (z * h + y) * w + x;
        for z in 0..deep {
            for y in 0..h {
                for x in 0..w {
                    let outer =
                        x == 0 || y == 0 || z == 0 || x + 1 == w || y + 1 == h || z + 1 == deep;
                    let v = &mut d[at(x, y, z)];
                    *v = if outer || f64::from(v.abs() * PER_MM) > 1.5 {
                        FAR
                    } else {
                        (*v * PER_MM).clamp(-1.0, 1.0)
                    };
                }
            }
        }
        let steps = [1, w, w * h];
        let mut open: Vec<u32> = Vec::new();
        for z in 1..deep - 1 {
            for y in 1..h - 1 {
                let row = at(0, y, z);
                open.extend(
                    (row + 1..row + w - 1)
                        .filter(|&i| d[i] == FAR)
                        .map(|i| i as u32),
                );
            }
        }
        loop {
            let before = open.len();
            open.retain(|&i| {
                let i = i as usize;
                for s in steps {
                    for v in [d[i - s], d[i + s]] {
                        if v.abs() < FAR {
                            d[i] = if v > 0.0 { 1.0 } else { -1.0 };
                            return false;
                        }
                    }
                }
                true
            });
            if open.len() == before {
                break;
            }
        }
        for v in d {
            *v = v.clamp(-1.0, 1.0);
        }
    }

    /// The patch as it was given, whose sides every other one's are held against.
    pub fn begin(&mut self, s: &Sheet) {
        self.first = self.sides(s);
    }

    /// The volume term of a patch, and the part of it that is told.
    pub fn term(&self, s: &Sheet) -> (f64, f64) {
        let d = self.sides(s);
        let [w, h, deep] = self.size;
        let mut e = 0f64;
        let mut changed = [0.0001f64; 2];
        for z in 1..deep - 1 {
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    let i = (z * h + y) * w + x;
                    let (a, b) = (d[i], self.first[i]);
                    if (a >= 1.0 && b >= 1.0) || (a <= -1.0 && b <= -1.0) {
                        continue;
                    }
                    let by = f64::from(b) - f64::from(a);
                    e += by / 2.0 * f64::from(self.white[i] - self.gray[i]);
                    changed[usize::from(b <= a)] += by.abs() / 2.0;
                }
            }
        }
        (
            -(e * (1.0 / 27.0)),
            e * (1.0 / 27.0) / (changed[0] + changed[1]),
        )
    }
}
