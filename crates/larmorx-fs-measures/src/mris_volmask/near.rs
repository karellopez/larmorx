// SPDX-License-Identifier: Apache-2.0
//! How far each voxel's centre is from a surface (`specs/mris_volmask.md` §3): the distance to the nearest point of any face.
//!
//! No voxel looks for its nearest face. Each face looks at the voxels around it, those of its own box grown by the reach: some twenty for the
//! one voxel that the sides need, sixty times fewer steps than voxels times a search. Marks are joined by "or", distances by "the least":
//! the faces' order, and so the threads', changes nothing. A thread has the slices of its own slab.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::threads::{each, pieces};

use super::tree::Tree;
use crate::bits::Bits;

/// A surface in a volume's voxels.
pub(crate) struct Placed<'a> {
    pub at: Vec<[f32; 3]>,
    pub faces: &'a [[u32; 3]],
    /// The faces turned round.
    pub turned: bool,
}

/// A face's vertices in their order, or turned round: the first and the last changed (observed).
#[inline(always)]
pub(crate) fn order([a, b, c]: [u32; 3], turned: bool) -> [u32; 3] {
    if turned { [c, b, a] } else { [a, b, c] }
}

pub(crate) type Triangle = [[f64; 3]; 3];

impl Placed<'_> {
    /// A face's corners in its order.
    #[inline(always)]
    pub fn corners(&self, f: usize) -> Triangle {
        order(self.faces[f], self.turned).map(|v| self.at[v as usize].map(f64::from))
    }

    /// Whether a face has no area (less than 1.19e-7).
    pub fn has_no_area(&self) -> bool {
        (0..self.faces.len()).any(|f| {
            let [a, b, c] = self.corners(f);
            let n = cross(sub(b, a), sub(c, a));
            dot(n, n).sqrt() < 2.0 * f64::from(f32::EPSILON)
        })
    }

    /// The box around all vertices: its low and high corners.
    pub fn bounds(&self) -> [[f64; 3]; 2] {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for v in &self.at {
            for k in 0..3 {
                lo[k] = if v[k] < lo[k] { v[k] } else { lo[k] };
                hi[k] = if v[k] > hi[k] { v[k] } else { hi[k] };
            }
        }
        [lo.map(f64::from), hi.map(f64::from)]
    }
}

pub(crate) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Voxels measured side by side.
const LANES: usize = 8;
/// A small box's side: a slice of it is measured at once.
const SMALL: usize = 4;
const SLICE: usize = SMALL * SMALL;

/// A face for quick squared distances, in single precision, from its box's first voxel.
struct Quick {
    corner: [[f32; 3]; 3],
    side: [[f32; 3]; 3],
    /// One over each side's squared length, 0 for a side of none.
    per_length: [f32; 3],
    normal: [f32; 3],
    /// Each side's direction in the plane towards the face's inside.
    inward: [[f32; 3]; 3],
    per_area: f32,
}

/// Between a quick square and the exact one (for a face that is no needle), many times over.
const DOUBT: f32 = 1e-3;

impl Quick {
    /// None for a needle, whose plane single precision does not know well.
    #[inline(always)]
    fn new(corners: &Triangle, first: [f64; 3]) -> Option<Quick> {
        let corner = corners.map(|c| sub(c, first));
        let [a, b, c] = corner;
        let side = [sub(b, a), sub(c, b), sub(a, c)];
        let normal = cross(side[0], sub(c, a));
        let area = dot(normal, normal);
        let long = side.map(|e| dot(e, e));
        let longest = long[0].max(long[1]).max(long[2]);
        if area < 1e-3 * longest * longest || longest == 0.0 {
            return None;
        }
        let single = |v: [f64; 3]| v.map(|v| v as f32);
        Some(Quick {
            corner: corner.map(single),
            side: side.map(single),
            per_length: long.map(|v| (1.0 / v) as f32),
            normal: single(normal),
            inward: side.map(|e| single(cross(normal, e))),
            per_area: (1.0 / area) as f32,
        })
    }

    /// The squared distances of the voxels `(x, y, z)` of a slice, `x` and `y` from 0 to 3.
    #[inline(always)]
    fn slice(&self, z: f32) -> [f32; SLICE] {
        let mut out = [0.0; SLICE];
        for (k, out) in out.iter_mut().enumerate() {
            let p = [(k % SMALL) as f32, (k / SMALL) as f32, z];
            let mut inside = true;
            let mut least = f32::INFINITY;
            for i in 0..3 {
                let (c, e, m) = (&self.corner[i], &self.side[i], &self.inward[i]);
                let q = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
                inside &= m[0] * q[0] + m[1] * q[1] + m[2] * q[2] >= 0.0;
                let t = (e[0] * q[0] + e[1] * q[1] + e[2] * q[2]) * self.per_length[i];
                let t = if t > 0.0 { t } else { 0.0 };
                let t = if t < 1.0 { t } else { 1.0 };
                let r = [q[0] - t * e[0], q[1] - t * e[1], q[2] - t * e[2]];
                let d = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
                least = if d < least { d } else { least };
            }
            let (c, n) = (&self.corner[0], &self.normal);
            let up = n[0] * (p[0] - c[0]) + n[1] * (p[1] - c[1]) + n[2] * (p[2] - c[2]);
            let plane = up * up * self.per_area;
            *out = if inside { plane } else { least };
        }
        out
    }
}

/// A face for the squared distance in FreeSurfer's bits.
///
/// Of the published ways to the distance between a point and a triangle only one gives the official program's last bits: the squared distance as a
/// polynomial of two coordinates in the triangle's plane, by the region of the plane the point is over (D. Eberly, "Distance Between
/// Point and Triangle in 3D", Geometric Tools, 1999), nothing below 0. (Observed: every one of 3,255 voxels a hair's breadth from a surface, where the others
/// miss up to 57 of 100.)
pub(crate) struct Exact {
    corner: [f64; 3],
    side: [[f64; 3]; 2],
    a00: f64,
    a01: f64,
    a11: f64,
    det: f64,
}

/// `if`, for a loop over voxels side by side.
#[inline(always)]
fn pick(yes: bool, a: f64, b: f64) -> f64 {
    if yes { a } else { b }
}

impl Exact {
    #[inline(always)]
    pub fn new(corners: &Triangle, first: [f64; 3]) -> Exact {
        let [a, b, c] = *corners;
        let side = [sub(b, a), sub(c, a)];
        let (a00, a01, a11) = (
            dot(side[0], side[0]),
            dot(side[0], side[1]),
            dot(side[1], side[1]),
        );
        Exact {
            corner: sub(a, first),
            side,
            a00,
            a01,
            a11,
            det: (a00 * a11 - a01 * a01).abs(),
        }
    }

    #[inline(always)]
    pub fn square(&self, p: [f64; 3]) -> f64 {
        let &Exact {
            a00, a01, a11, det, ..
        } = self;
        let d = sub(self.corner, p);
        let (b0, b1, c) = (dot(d, self.side[0]), dot(d, self.side[1]), dot(d, d));
        let s = a01 * b1 - a11 * b0;
        let t = a01 * b0 - a00 * b1;
        // at the corners, and on the lines along the two sides from the first corner
        let at0 = a00 + 2.0 * b0 + c;
        let at1 = a11 + 2.0 * b1 + c;
        let along0 = pick(b0 >= 0.0, c, pick(-b0 >= a00, at0, b0 * (-b0 / a00) + c));
        let along1 = pick(b1 >= 0.0, c, pick(-b1 >= a11, at1, b1 * (-b1 / a11) + c));
        let within = s + t <= det;
        // over the triangle, or on the line between the two other corners (its place counted from either end)
        let (low0, high0) = (a01 + b0, a11 + b1);
        let (low1, high1) = (a01 + b1, a00 + b0);
        let from_first = s < 0.0 || t >= 0.0;
        let above = pick(
            s < 0.0,
            high0 - low0,
            pick(t < 0.0, high1 - low1, a11 + b1 - a01 - b0),
        );
        let below = a00 - 2.0 * a01 + a11;
        let share = above / below;
        let over = 1.0 / det;
        let u = pick(within, s * over, pick(from_first, share, 1.0 - share));
        let v = pick(within, t * over, pick(from_first, 1.0 - share, share));
        let plane = u * (a00 * u + a01 * v + 2.0 * b0) + v * (a01 * u + a11 * v + 2.0 * b1) + c;
        let line = pick(above >= below, pick(from_first, at0, at1), plane);
        let inner = pick(
            s < 0.0,
            pick(t < 0.0 && b0 < 0.0, along0, along1),
            pick(t < 0.0, along0, plane),
        );
        let outer = pick(
            s < 0.0,
            pick(high0 > low0, line, pick(high0 <= 0.0, at1, along1)),
            pick(
                t < 0.0,
                pick(high1 > low1, line, pick(high1 <= 0.0, at0, along0)),
                pick(above <= 0.0, at1, line),
            ),
        );
        let square = pick(within, inner, outer);
        pick(square < 0.0, 0.0, square)
    }
}

/// The voxels of a box, first and last along each axis.
type Around = [[i32; 2]; 3];

/// The voxels within `reach` of a face along each axis, none when it lies farther from the volume or is not finite.
#[inline(always)]
fn around(t: &Triangle, reach: f64, dims: [usize; 3]) -> Option<Around> {
    let mut out = [[0; 2]; 3];
    for k in 0..3 {
        let [a, b, c] = [t[0][k], t[1][k], t[2][k]];
        if !(a + b + c).is_finite() {
            return None;
        }
        let lo = (a.min(b).min(c) - reach).ceil().max(0.0);
        let hi = (a.max(b).max(c) + reach).floor().min(dims[k] as f64 - 1.0);
        if lo > hi {
            return None;
        }
        out[k] = [lo as i32, hi as i32];
    }
    Some(out)
}

/// The slices each job takes: all of them for one thread, else about four jobs a thread.
fn slab(dims: [usize; 3], threads: usize) -> usize {
    if threads <= 1 {
        dims[2].max(1)
    } else {
        dims[2].div_ceil(4 * threads).max(1)
    }
}

/// The faces around each slab of slices.
fn by_slab(s: &Placed, reach: f64, dims: [usize; 3], slab: usize) -> Vec<Vec<u32>> {
    let count = dims[2].div_ceil(slab);
    if count == 1 {
        return vec![(0..s.faces.len() as u32).collect()];
    }
    let mut slabs = vec![Vec::with_capacity(2 * s.faces.len() / count); count];
    for (f, corners) in s.faces.iter().enumerate() {
        let [a, b, c] = corners.map(|v| f64::from(s.at[v as usize][2]));
        let lo = (a.min(b).min(c) - reach).max(0.0);
        let hi = (a.max(b).max(c) + reach).min(dims[2] as f64 - 1.0);
        // (no number at all: the face has no voxels)
        if lo <= hi {
            let [from, to] = [lo, hi].map(|z| z as usize / slab);
            slabs[from..=to]
                .iter_mut()
                .for_each(|slab| slab.push(f as u32));
        }
    }
    slabs
}

/// A slab's marks, and its voxels on the surface itself.
struct Mark<'a, 'b> {
    s: &'a Placed<'a>,
    list: &'a [u32],
    dims: [usize; 3],
    words: usize,
    first: usize,
    out: &'b mut [u64],
    on: &'b mut Vec<[u32; 3]>,
}

impl Mark<'_, '_> {
    /// Marks the voxels `x`, `x + 1`, ... of a row by the bits of `m`.
    #[inline(always)]
    fn set(&mut self, x: usize, y: usize, z: usize, m: u64) {
        let word = ((z - self.first) * self.dims[1] + y) * self.words + x / 64;
        self.out[word] |= m << (x % 64);
        if x % 64 > 60 && m >> (64 - x % 64) != 0 {
            self.out[word + 1] |= m >> (64 - x % 64);
        }
    }
}

impl Kernel for Mark<'_, '_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let slices = self.out.len() / (self.words * self.dims[1]);
        for &f in self.list {
            let t = self.s.corners(f as usize);
            let Some([bx, by, bz]) = around(&t, 1.000_001, self.dims) else {
                continue;
            };
            let from = bz[0].max(self.first as i32);
            let to = bz[1].min((self.first + slices) as i32 - 1);
            let first = [bx[0], by[0], bz[0]].map(f64::from);
            let small = bx[1] - bx[0] < SMALL as i32 && by[1] - by[0] < SMALL as i32;
            let quick = if small { Quick::new(&t, first) } else { None };
            if let Some(quick) = quick {
                let all = (1u64 << (bx[1] - bx[0] + 1)) - 1;
                for z in from..=to {
                    let d = quick.slice((z - bz[0]) as f32);
                    let mut near = 0u32;
                    let mut doubt = 0u32;
                    for (k, &d) in d.iter().enumerate() {
                        near |= u32::from(d <= 1.0) << k;
                        doubt |= u32::from((d - 1.0).abs() < DOUBT) << k;
                    }
                    for y in by[0]..=by[1] {
                        let at = SMALL as i32 * (y - by[0]);
                        let mut m = u64::from(near >> at) & all;
                        let mut doubt = u64::from(doubt >> at) & all;
                        while doubt != 0 {
                            let k = doubt.trailing_zeros();
                            doubt &= doubt - 1;
                            let near = stored(&t, [bx[0] + k as i32, y, z]) <= 1.0;
                            m = m & !(1 << k) | u64::from(near) << k;
                        }
                        self.set(bx[0] as usize, y as usize, z as usize, m);
                    }
                }
            } else {
                for z in from..=to {
                    for y in by[0]..=by[1] {
                        for x in bx[0]..=bx[1] {
                            let near = stored(&t, [x, y, z]) <= 1.0;
                            self.set(x as usize, y as usize, z as usize, u64::from(near));
                        }
                    }
                }
            }
            // the voxels in the face's own box: on the face itself?
            if let Some([bx, by, bz]) = around(&t, 0.0, self.dims) {
                for z in bz[0].max(from)..=bz[1].min(to) {
                    for y in by[0]..=by[1] {
                        for x in bx[0]..=bx[1] {
                            if stored(&t, [x, y, z]) == 0.0 {
                                self.on.push([x, y, z].map(|v| v as u32));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The distance of a voxel from a face as FreeSurfer stores it.
fn stored(t: &Triangle, v: [i32; 3]) -> f32 {
    Exact::new(t, v.map(f64::from)).square([0.0; 3]).sqrt() as f32
}

/// The voxels at most 1 from the surface, and those on it.
pub(crate) fn near(s: &Placed, dims: [usize; 3], threads: usize) -> (Bits, Vec<[u32; 3]>) {
    let mut bits = Bits::new(dims, false);
    let words = bits.words;
    let slab = slab(dims, threads);
    let slabs = by_slab(s, 1.000_001, dims, slab);
    let mut on = vec![Vec::new(); slabs.len()];
    let jobs: Vec<_> = bits
        .data
        .chunks_mut(words * dims[1] * slab)
        .zip(&slabs)
        .zip(&mut on)
        .enumerate()
        .filter(|(_, ((_, list), _))| !list.is_empty())
        .collect();
    each(threads, jobs, |(k, ((out, list), on))| {
        wide::run(Mark {
            s,
            list,
            dims,
            words,
            first: k * slab,
            out,
            on,
        });
    });
    let mut on = on.concat();
    on.sort_unstable();
    on.dedup();
    (bits, on)
}

/// A slab's least distances.
struct Measure<'a, 'b> {
    s: &'a Placed<'a>,
    list: &'a [u32],
    dims: [usize; 3],
    reach: f64,
    first: usize,
    out: &'b mut [f32],
}

impl Kernel for Measure<'_, '_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [w, h, _] = self.dims;
        let slices = self.out.len() / (w * h);
        for &f in self.list {
            let t = self.s.corners(f as usize);
            let Some([bx, by, bz]) = around(&t, self.reach, self.dims) else {
                continue;
            };
            let face = Exact::new(&t, [bx[0], by[0], bz[0]].map(f64::from));
            let from = bz[0].max(self.first as i32);
            let to = bz[1].min((self.first + slices) as i32 - 1);
            for z in from..=to {
                for y in by[0]..=by[1] {
                    let row = ((z as usize - self.first) * h + y as usize) * w;
                    let row = &mut self.out[row + bx[0] as usize..=row + bx[1] as usize];
                    for (k, out) in row.chunks_mut(LANES).enumerate() {
                        let mut root = [0f32; LANES];
                        for (i, r) in root.iter_mut().enumerate() {
                            let x = (k * LANES + i) as f64;
                            let p = [x, (y - by[0]).into(), (z - bz[0]).into()];
                            *r = face.square(p).sqrt() as f32;
                        }
                        for (out, r) in out.iter_mut().zip(root) {
                            *out = if r < *out { r } else { *out };
                        }
                    }
                }
            }
        }
    }
}

/// The farthest that a face looks for its voxels itself.
const REACH: f32 = 4.0;

/// Every voxel's distance, `limit` for the voxels farther than it.
pub(crate) fn distances(s: &Placed, dims: [usize; 3], limit: f32, threads: usize) -> Vec<f32> {
    let mut field = vec![limit; dims[0] * dims[1] * dims[2]];
    let reach = f64::from(limit.min(REACH));
    let slab = slab(dims, threads);
    let slabs = by_slab(s, reach, dims, slab);
    let jobs: Vec<_> = field
        .chunks_mut(dims[0] * dims[1] * slab)
        .zip(&slabs)
        .enumerate()
        .filter(|(_, (_, list))| !list.is_empty())
        .collect();
    each(threads, jobs, |(k, (out, list))| {
        wide::run(Measure {
            s,
            list,
            dims,
            reach,
            first: k * slab,
            out,
        });
    });
    if limit > REACH {
        farther(s, dims, limit, threads, &mut field);
    }
    field
}

/// The voxels that no face reached: each asks a tree, starting from its neighbour's distance.
fn farther(s: &Placed, dims: [usize; 3], limit: f32, threads: usize, field: &mut [f32]) {
    let [w, h, _] = dims;
    let tree = Tree::new(s);
    let most = f64::from(limit) * f64::from(limit);
    each(threads, pieces(field, w * h), |(first, slice)| {
        let z = (first / (w * h)) as f64;
        for (y, row) in slice.chunks_mut(w).enumerate() {
            // at most this far, by the voxel before
            let mut bound = f64::INFINITY;
            for (x, v) in row.iter_mut().enumerate() {
                if *v <= REACH {
                    bound = f64::from(*v) + 1.001;
                    continue;
                }
                let start = (bound * bound).min(most * (1.0 + 1e-6));
                let square = tree.nearest([x as f64, y as f64, z], start);
                (*v, bound) = if square < start {
                    let d = square.sqrt();
                    ((d as f32).min(limit), d + 1.001)
                } else {
                    (limit, f64::INFINITY)
                };
            }
        }
    });
}
