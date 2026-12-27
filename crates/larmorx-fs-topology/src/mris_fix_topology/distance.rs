// SPDX-License-Identifier: Apache-2.0
//! The image to either side of a patch (`specs/mris_fix_topology.md` §4b step 5, §4c step 7): the signed distance of every voxel of a box
//! around the defect, at half a millimetre, to the surface with the patch in it; what lies inside should be white, what lies outside gray.
//!
//! Most of the surface near a defect is the same for every patch: its faces are measured once. The faces around the border, whose
//! directions at the border's vertices hang on the patch, and the patch's own are measured for each, a row of voxels at a time. A voxel
//! holds its distance and side as one whole number, the smaller of two of which is the nearer, the outer one of two equal ones.

use larmorx_core::math;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

use super::bench::Bench;
use super::corrected::Corrected;
use super::grid::Image;
use super::moves::{Lay, face_normal};
use super::patch::Patch;
use super::statistics::{Around, nearest};

type Point = [f32; 3];

/// A distance no face gave.
const FAR: u32 = 1000f32.to_bits() << 1;

/// The box around a defect.
pub(crate) struct Volume {
    size: [usize; 3],
    low: Point,
    per_mm: f32,
    /// The logarithms of how usual each voxel's intensity is as white and as gray.
    white: Vec<f32>,
    gray: Vec<f32>,
    /// The voxels that count, in order.
    looked: Vec<u32>,
    mean_logs: [f32; 2],
    /// The coordinates of the voxels on each axis.
    places: [Vec<f32>; 3],
    /// The distances to the faces no patch changes.
    fixed: Vec<u32>,
    /// The bench's faces with a corner on the border, and the defect's vertices' voxels.
    rim: Vec<Rim>,
    own: Vec<Option<u32>>,
    /// Per vertex of the bench the sum of its faces' directions by their angles there.
    pseudo: Vec<Point>,
    angles: Angles,
}

/// A face of the bench whose sides may hang on the patch.
struct Rim {
    face: u32,
    span: Span,
    /// The direction of the face on the other side of each edge; none where a patch may have it.
    beside: [Option<Point>; 3],
}

/// The voxels a face is measured from.
#[derive(Clone, Copy, Debug)]
struct Span {
    low: [usize; 3],
    high: [usize; 3],
}

/// A face as the voxels around it see it: its corners, its direction, and the directions at its corners and edges.
#[derive(Clone, Copy, Debug)]
struct Facet {
    q: [Point; 3],
    n: Point,
    corner: [Point; 3],
    edge: [Point; 3],
}

#[inline(always)]
fn dot(a: Point, b: Point) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

#[inline(always)]
fn less(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline(always)]
fn plus(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline(always)]
fn three(q: &Four) -> Point {
    [q[0], q[1], q[2]]
}

/// How a face's angles are taken.
#[derive(Clone, Copy, Debug)]
struct Angles {
    glibc: bool,
    /// The least cosine: FreeSurfer's is 0, so that it takes a right angle for every obtuse one (FS-2207).
    least: f32,
}

/// A face's angle at its corner `k`.
fn angle(q: [&Four; 3], k: usize, how: Angles) -> f32 {
    let o = three(q[k]);
    let a = less(three(q[(k + 1) % 3]), o);
    let b = less(three(q[(k + 2) % 3]), o);
    // (by one length after the other: observed where the directions cancel)
    let c = (dot(a, b) / dot(a, a).sqrt() / dot(b, b).sqrt()).clamp(how.least, 1.0);
    if how.glibc {
        math::acosf_glibc(c)
    } else {
        math::acosf(c)
    }
}

/// The distances of a row of voxels to a facet, joined with those they have.
struct Rows<'a> {
    keys: &'a mut [u32],
    size: [usize; 3],
    places: &'a [Vec<f32>; 3],
    span: Span,
    f: &'a Facet,
}

impl Kernel for Rows<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const THIRD: f32 = 0.333_333_3;
        let Rows {
            keys,
            size,
            places,
            span,
            f,
        } = self;
        let q = f.q;
        let e = [less(q[1], q[0]), less(q[2], q[1]), less(q[0], q[2])];
        let long = e.map(|e| dot(e, e));
        let m = e.map(|e| {
            [
                f.n[1] * e[2] - f.n[2] * e[1],
                f.n[2] * e[0] - f.n[0] * e[2],
                f.n[0] * e[1] - f.n[1] * e[0],
            ]
        });
        let xs = &places[0][span.low[0]..=span.high[0]];
        for z in span.low[2]..=span.high[2] {
            for y in span.low[1]..=span.high[1] {
                let at = (z * size[1] + y) * size[0];
                let row = &mut keys[at + span.low[0]..][..xs.len()];
                let (py, pz) = (places[1][y], places[2][z]);
                for (key, &px) in row.iter_mut().zip(xs) {
                    let p = [px, py, pz];
                    let v = [less(p, q[0]), less(p, q[1]), less(p, q[2])];
                    let side = [dot(v[0], m[0]), dot(v[1], m[1]), dot(v[2], m[2])];
                    let inside = (side[0] >= 0.0) & (side[1] >= 0.0) & (side[2] >= 0.0);
                    let sum = plus(plus(v[0], v[1]), v[2]);
                    let up = dot(f.n, [sum[0] * THIRD, sum[1] * THIRD, sum[2] * THIRD]);
                    // the three corners: how far, on which side
                    let corner = [dot(v[0], v[0]), dot(v[1], v[1]), dot(v[2], v[2])];
                    let over = [
                        dot(f.corner[0], v[0]),
                        dot(f.corner[1], v[1]),
                        dot(f.corner[2], v[2]),
                    ];
                    let (mut best, mut out) = (f32::INFINITY, 0f32);
                    // (each edge by itself: a loop over them would be taken before the one over the voxels)
                    macro_rules! edge {
                        ($i:expr, $j:expr) => {
                            let t = dot(v[$i], e[$i]);
                            let on = corner[$i] - t * t / long[$i];
                            let on = if on > 0.0 { on } else { 0.0 };
                            let beside = dot(f.edge[$i], v[$i]);
                            let (far, way) = if t < 0.0 {
                                (corner[$i], over[$i])
                            } else if t < long[$i] {
                                (on, beside)
                            } else {
                                (corner[$j], over[$j])
                            };
                            let take = (side[$i] <= 0.0) & (far < best);
                            best = if take { far } else { best };
                            out = if take { way } else { out };
                        };
                    }
                    edge!(0, 1);
                    edge!(1, 2);
                    edge!(2, 0);
                    let far = if inside { up.abs() } else { best.sqrt() };
                    let out = if inside { up } else { out };
                    let mine = (far.to_bits() << 1) | (1 - u32::from(out > 0.0));
                    *key = if mine < *key { mine } else { *key };
                }
            }
        }
    }
}

/// A face without a direction, its corners on one line: FreeSurfer takes every voxel it looks at for one on the face. It looks at those
/// that such a face could be nearer to than what they have, so the faces' order counts here: the surface's.
fn flatten(keys: &mut [u32], size: [usize; 3], places: &[Vec<f32>; 3], span: Span, q: [Point; 3]) {
    let c: Point =
        std::array::from_fn(|k| (0.33 * f64::from((q[0][k] + q[1][k]) + q[2][k])) as f32);
    let far = q
        .map(|q| dot(less(c, q), less(c, q)))
        .into_iter()
        .fold(0f32, f32::max);
    let reach = (1.01 * f64::from(far.sqrt())) as f32;
    for z in span.low[2]..=span.high[2] {
        for y in span.low[1]..=span.high[1] {
            for x in span.low[0]..=span.high[0] {
                let v = less([places[0][x], places[1][y], places[2][z]], c);
                let key = &mut keys[(z * size[1] + y) * size[0] + x];
                let near = f32::from_bits(*key >> 1) + reach;
                if 0.98 * f64::from(dot(v, v)) <= f64::from(near * near) {
                    *key = (*key).min(1);
                }
            }
        }
    }
}

impl Volume {
    /// Whether it is too small to be looked at.
    pub fn is_small(&self) -> bool {
        self.size.iter().any(|&n| n <= 5)
    }

    pub fn size(&self) -> [usize; 3] {
        self.size
    }

    pub fn white(&self) -> &[f32] {
        &self.white
    }

    pub fn gray(&self) -> &[f32] {
        &self.gray
    }

    /// The voxel of a coordinate, on the axis `k`.
    fn voxel(&self, q: f32, k: usize) -> i32 {
        (f64::from(self.per_mm * (q - self.low[k])) + 0.5) as i32
    }

    /// The voxels a face is measured from, when there are any.
    fn span(&self, q: &[Point; 3]) -> Option<Span> {
        let reach = (2.0 * self.per_mm) as i32;
        let mut s = Span {
            low: [0; 3],
            high: [0; 3],
        };
        for k in 0..3 {
            let v = q.map(|q| self.voxel(q[k], k));
            let low = v[0].min(v[1]).min(v[2]) - reach;
            let high = v[0].max(v[1]).max(v[2]) + reach;
            let last = self.size[k] as i32 - 1;
            if high < 0 || low > last {
                return None;
            }
            s.low[k] = low.max(0) as usize;
            s.high[k] = high.min(last) as usize;
        }
        Some(s)
    }

    /// The low corner of the box around the bench's possible edges, and its voxels.
    fn corner(b: &Bench, per_mm: i32) -> (Point, [usize; 3]) {
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in b.edges.iter().flat_map(|e| e.ends) {
            let q = b.at[v as usize];
            for k in 0..3 {
                low[k] = low[k].min(q[k]);
                high[k] = high[k].max(q[k]);
            }
        }
        let low = low.map(|l| l - 1.0);
        let high = high.map(|h| h + 1.0);
        let per_mm = per_mm as f32;
        let size = std::array::from_fn(|k| (per_mm * (high[k] - low[k])).ceil() as usize);
        (low, size)
    }

    /// The box around the bench's patches.
    pub fn new(
        c: &Corrected,
        b: &Bench,
        image: &Image,
        around: &Around,
        per_mm: i32,
        reproduce: bool,
        threads: usize,
    ) -> Volume {
        let (low, size) = Volume::corner(b, per_mm);
        let per_mm = per_mm as f32;
        let places: [Vec<f32>; 3] =
            std::array::from_fn(|k| (0..size[k]).map(|i| low[k] + i as f32 / per_mm).collect());
        let n = size.iter().product();
        let mut v = Volume {
            size,
            low,
            per_mm,
            white: vec![0.0; n],
            gray: vec![0.0; n],
            looked: Vec::new(),
            mean_logs: around.mean_logs,
            places,
            fixed: vec![FAR; n],
            rim: Vec::new(),
            own: Vec::new(),
            pseudo: Vec::new(),
            angles: Angles {
                glibc: super::GLIBC,
                least: if reproduce { 0.0 } else { -1.0 },
            },
        };
        let mut seen = vec![false; n];
        let row = size[0];
        {
            let places = &v.places;
            let jobs = pieces(&mut v.white, row)
                .into_iter()
                .zip(pieces(&mut v.gray, row))
                .zip(pieces(&mut seen, row));
            each(
                threads,
                jobs.collect(),
                |(((first, white), (_, gray)), (_, seen))| {
                    let r = first / row;
                    let (y, z) = (r % size[1], r / size[1]);
                    for x in 0..row {
                        let i = image.at([places[0][x], places[1][y], places[2][z]].map(f64::from));
                        // (stored as a byte, whole numbers only: FS-1530)
                        seen[x] = i as i32 as u8 != 0;
                        let bin = |v: f64| nearest(v).clamp(0, 255) as usize;
                        white[x] = around.white[bin(i.min(around.means[0].into()))];
                        gray[x] = around.gray[bin(i.max(around.means[1].into()))];
                    }
                },
            );
        }
        let [across, up, deep] = size.map(|n| 3..n.saturating_sub(3));
        for z in deep {
            for y in up.clone() {
                for x in across.clone() {
                    let i = (z * size[1] + y) * size[0] + x;
                    if seen[i] {
                        v.looked.push(i as u32);
                    }
                }
            }
        }
        v.own = (0..b.kept)
            .map(|u| {
                let q = b.at[u];
                let x: [i32; 3] = std::array::from_fn(|k| v.voxel(q[k], k));
                let inside = (0..3).all(|k| (0..size[k] as i32).contains(&x[k]));
                let [x, y, z] = x.map(|x| x as usize);
                inside.then(|| ((z * size[1] + y) * size[0] + x) as u32)
            })
            .collect();
        v.measure_fixed(c, b, threads);
        v
    }

    /// The distances to the faces that no patch changes, and what of the others is the same for every patch.
    fn measure_fixed(&mut self, c: &Corrected, b: &Bench, threads: usize) {
        let mut on_patch = vec![false; c.original.len()];
        for &v in &b.global[..b.patch] {
            on_patch[v as usize] = true;
        }
        let q = |v: u32| &c.original[v as usize];
        let normal = |f: usize| three(&face_normal(c.faces[f].map(q)));
        let pseudo = |v: u32| {
            let mut n = [0f32; 3];
            for k in &c.corners[v as usize] {
                let t = c.faces[k.face()];
                let a = angle(t.map(q), k.place(), self.angles);
                n = plus(n, normal(k.face()).map(|c| c * a));
            }
            n
        };
        // the face on the other side of the edge between two vertices
        let beside = |f: usize, v: u32, w: u32| {
            c.corners[v as usize]
                .iter()
                .map(|k| k.face())
                .find(|&g| g != f && c.faces[g].contains(&w))
        };
        let near: Vec<(u32, Span)> = {
            let mut found: Vec<Vec<(u32, Span)>> = vec![Vec::new(); c.faces.len().div_ceil(8192)];
            each(
                threads,
                found.iter_mut().enumerate().collect(),
                |(k, to)| {
                    for f in k * 8192..((k + 1) * 8192).min(c.faces.len()) {
                        if let Some(s) = self.span(&c.faces[f].map(|v| three(q(v)))) {
                            to.push((f as u32, s));
                        }
                    }
                },
            );
            found.concat()
        };
        let mut fixed = std::mem::take(&mut self.fixed);
        let mut rim = std::collections::HashMap::new();
        for (f, span) in near {
            let t = c.faces[f as usize];
            if t.iter().any(|&v| on_patch[v as usize]) {
                rim.insert(f, span);
                continue;
            }
            let n = normal(f as usize);
            let facet = Facet {
                q: t.map(|v| three(q(v))),
                n,
                corner: t.map(pseudo),
                edge: std::array::from_fn(|k| {
                    let other = beside(f as usize, t[k], t[(k + 1) % 3]);
                    plus(n, other.map_or(n, normal))
                }),
            };
            wide::run(Rows {
                keys: &mut fixed,
                size: self.size,
                places: &self.places,
                span,
                f: &facet,
            });
        }
        self.fixed = fixed;
        for (i, t) in b.faces.iter().enumerate() {
            let f = b.face_number[i];
            if let Some(&span) = rim.get(&f) {
                let g = t.map(|v| b.global[v as usize]);
                self.rim.push(Rim {
                    face: i as u32,
                    span,
                    beside: std::array::from_fn(|k| {
                        let (v, w) = (g[k], g[(k + 1) % 3]);
                        let other = beside(f as usize, v, w);
                        if on_patch[v as usize] && on_patch[w as usize] {
                            other.map(normal)
                        } else {
                            // (an edge off the patch with one face has that face on both sides)
                            Some(other.map_or_else(|| normal(f as usize), normal))
                        }
                    }),
                });
            }
        }
        self.pseudo = b.global[..b.listed].iter().map(|&v| pseudo(v)).collect();
    }

    /// How usual the image is to either side of the surface with the patch in it, and the defect's vertices' ways cut where they end near
    /// the surface.
    pub fn judge(
        &self,
        field: &mut Field,
        b: &Bench,
        patch: &Patch,
        lay: &Lay,
        moved: &mut [f32],
    ) -> f64 {
        let first = patch.first_face();
        // the directions at the patch's corners
        field.pseudo.clone_from(&self.pseudo);
        for (i, t) in patch.faces.iter().enumerate() {
            let n = three(&lay.face[first + i]);
            for (k, &v) in t.iter().enumerate() {
                let a = angle(t.map(|v| &lay.at[v as usize]), k, self.angles);
                let to = &mut field.pseudo[v as usize];
                *to = plus(*to, n.map(|c| c * a));
            }
        }
        field.keys.copy_from_slice(&self.fixed);
        let beside = |f: usize, v: u32, w: u32| {
            patch.corners[v as usize]
                .iter()
                .map(|c| c.face())
                .find(|&g| g != f && patch.face(b, g).contains(&w))
        };
        let mut measure = |f: usize, t: &[u32; 3], span: Span, known: [Option<Point>; 3]| {
            let n = three(&lay.face[f]);
            let facet = Facet {
                q: t.map(|v| three(&lay.at[v as usize])),
                n,
                corner: t.map(|v| field.pseudo[v as usize]),
                edge: std::array::from_fn(|k| {
                    let other = known[k]
                        .or_else(|| beside(f, t[k], t[(k + 1) % 3]).map(|g| three(&lay.face[g])));
                    plus(n, other.unwrap_or(n))
                }),
            };
            if n == [0.0; 3] {
                flatten(&mut field.keys, self.size, &self.places, span, facet.q);
                return;
            }
            wide::run(Rows {
                keys: &mut field.keys,
                size: self.size,
                places: &self.places,
                span,
                f: &facet,
            });
        };
        for r in &self.rim {
            let f = r.face as usize;
            measure(f, &b.faces[f], r.span, r.beside);
        }
        for (i, t) in patch.faces.iter().enumerate() {
            if let Some(span) = self.span(&t.map(|v| three(&lay.at[v as usize]))) {
                measure(first + i, t, span, [None; 3]);
            }
        }
        let mut sums = self.mean_logs;
        let mut counts = [1f32; 2];
        let mut most = 0u32;
        const HALF: u32 = 0.5f32.to_bits();
        for &i in &self.looked {
            let key = field.keys[i as usize];
            if key == FAR {
                continue;
            }
            let far = key >> 1;
            most = most.max(far);
            if far > HALF {
                let (k, of) = if key & 1 == 1 {
                    (0, &self.white)
                } else {
                    (1, &self.gray)
                };
                sums[k] += of[i as usize];
                counts[k] += 1.0;
            }
        }
        let most = f32::from_bits(most).clamp(1.0, 2.0);
        for (m, own) in moved.iter_mut().zip(&self.own) {
            if let Some(i) = own {
                let key = field.keys[*i as usize];
                if key != FAR {
                    let part = f32::from_bits(key >> 1) / most;
                    if part < 1.0 {
                        *m *= part;
                    }
                }
            }
        }
        f64::from(sums[0] / counts[0] + sums[1] / counts[1])
    }
}

/// The room one thread measures distances in.
pub(crate) struct Field {
    keys: Vec<u32>,
    pseudo: Vec<Point>,
}

impl Field {
    pub fn new(v: Option<&Volume>) -> Field {
        Field {
            keys: v.map_or_else(Vec::new, |v| v.fixed.clone()),
            pseudo: Vec::new(),
        }
    }
}
