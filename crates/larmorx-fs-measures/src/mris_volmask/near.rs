// SPDX-License-Identifier: Apache-2.0
//! How far each voxel's centre is from a surface (`specs/mris_volmask.md` §3): the distance to the nearest point of any face.
//!
//! No voxel looks for its nearest face. Each face looks at the voxels around it, those of its own box grown by the reach: some twenty for the
//! one voxel that the sides need, sixty times fewer steps than voxels times a search. Marks are joined by "or", distances by "the least":
//! the faces' order, and so the threads', changes nothing. A thread has the slices of its own slab.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::threads::each;

use super::bits::Bits;

/// A surface in a volume's voxels.
pub(crate) struct Placed<'a> {
    pub at: Vec<[f32; 3]>,
    pub faces: &'a [[u32; 3]],
    /// The faces turned round.
    pub turned: bool,
}

pub(crate) type Triangle = [[f64; 3]; 3];

impl Placed<'_> {
    /// A face's corners in its order.
    #[inline(always)]
    pub fn corners(&self, f: usize) -> Triangle {
        let [a, b, c] = self.faces[f];
        let [b, c] = if self.turned { [c, b] } else { [b, c] };
        [a, b, c].map(|v| self.at[v as usize].map(f64::from))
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

/// What a face's voxels share.
struct Face {
    /// The corners from the box's first voxel.
    corner: Triangle,
    side: Triangle,
    /// One over each side's squared length, 0 for a side of none.
    per_length: [f64; 3],
    /// The normal, and each side's direction in the plane towards the face's inside.
    normal: [f64; 3],
    inward: Triangle,
    per_area: f64,
}

impl Face {
    #[inline(always)]
    fn new(corners: &Triangle, first: [f64; 3]) -> Face {
        let corner = corners.map(|c| sub(c, first));
        let [a, b, c] = corner;
        let side = [sub(b, a), sub(c, b), sub(a, c)];
        let normal = cross(side[0], sub(c, a));
        let area = dot(normal, normal);
        let over = |v: f64| if v > 0.0 { 1.0 / v } else { 0.0 };
        Face {
            corner,
            side,
            per_length: side.map(|e| over(dot(e, e))),
            normal,
            inward: side.map(|e| cross(normal, e)),
            per_area: over(area),
        }
    }

    /// The squared distances of the voxels `(x, y, z)`, `(x + 1, y, z)`, ... from the face.
    #[inline(always)]
    fn squares(&self, x: f64, y: f64, z: f64) -> [f64; LANES] {
        let mut out = [0.0; LANES];
        for (k, out) in out.iter_mut().enumerate() {
            let p = [x + k as f64, y, z];
            let mut inside = self.per_area > 0.0;
            let mut least = f64::INFINITY;
            for i in 0..3 {
                let q = sub(p, self.corner[i]);
                inside &= dot(self.inward[i], q) >= 0.0;
                let t = dot(self.side[i], q) * self.per_length[i];
                let t = if t > 0.0 { t } else { 0.0 };
                let t = if t < 1.0 { t } else { 1.0 };
                let r = [
                    q[0] - t * self.side[i][0],
                    q[1] - t * self.side[i][1],
                    q[2] - t * self.side[i][2],
                ];
                let d = dot(r, r);
                least = if d < least { d } else { least };
            }
            let up = dot(self.normal, sub(p, self.corner[0]));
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
struct Exact {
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
    fn new(corners: &Triangle, first: [f64; 3]) -> Exact {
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
    fn square(&self, p: [f64; 3]) -> f64 {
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

/// The slices of a slab.
const SLAB: usize = 8;

/// The faces around each slab of slices.
fn by_slab(s: &Placed, reach: f64, dims: [usize; 3]) -> Vec<Vec<u32>> {
    let mut slabs = vec![Vec::new(); dims[2].div_ceil(SLAB)];
    for f in 0..s.faces.len() {
        if let Some(b) = around(&s.corners(f), reach, dims) {
            let [from, to] = b[2].map(|z| z as usize / SLAB);
            slabs[from..=to]
                .iter_mut()
                .for_each(|slab| slab.push(f as u32));
        }
    }
    slabs
}

/// Whether a quick square leaves a doubt: near 1, where the stored distance (a `float`) decides, or on the surface.
#[inline(always)]
fn doubtful(square: f64) -> bool {
    (square - 1.0).abs() < 1e-6 || square < 1e-9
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

impl Kernel for Mark<'_, '_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let slices = self.out.len() / (self.words * self.dims[1]);
        for &f in self.list {
            let t = self.s.corners(f as usize);
            let Some([bx, by, bz]) = around(&t, 1.000_001, self.dims) else {
                continue;
            };
            let face = Face::new(&t, [bx[0], by[0], bz[0]].map(f64::from));
            let from = bz[0].max(self.first as i32);
            let to = bz[1].min((self.first + slices) as i32 - 1);
            for z in from..=to {
                for y in by[0]..=by[1] {
                    let row = ((z as usize - self.first) * self.dims[1] + y as usize) * self.words;
                    let mut x = bx[0];
                    while x <= bx[1] {
                        let d = face.squares(
                            (x - bx[0]).into(),
                            (y - by[0]).into(),
                            (z - bz[0]).into(),
                        );
                        let mut m = 0u64;
                        for (k, &d) in d.iter().enumerate() {
                            m |= u64::from(d <= 1.0) << k;
                        }
                        if d.iter().any(|&d| doubtful(d)) {
                            for (k, &d) in d.iter().enumerate() {
                                let at = x + k as i32;
                                if at > bx[1] || !doubtful(d) {
                                    continue;
                                }
                                let v = [at, y, z];
                                let d =
                                    Exact::new(&t, v.map(f64::from)).square([0.0; 3]).sqrt() as f32;
                                m = m & !(1 << k) | u64::from(d <= 1.0) << k;
                                if d == 0.0 {
                                    self.on.push(v.map(|v| v as u32));
                                }
                            }
                        }
                        let many = (bx[1] - x + 1).min(LANES as i32);
                        m &= !0 >> (64 - many);
                        let at = x as usize % 64;
                        self.out[row + x as usize / 64] |= m << at;
                        if at + LANES > 64 && m >> (64 - at) != 0 {
                            self.out[row + x as usize / 64 + 1] |= m >> (64 - at);
                        }
                        x += LANES as i32;
                    }
                }
            }
        }
    }
}

/// The voxels at most 1 from the surface, and those on it.
pub(crate) fn near(s: &Placed, dims: [usize; 3], threads: usize) -> (Bits, Vec<[u32; 3]>) {
    let mut bits = Bits::new(dims, false);
    let words = bits.words;
    let slabs = by_slab(s, 1.000_001, dims);
    let mut on = vec![Vec::new(); slabs.len()];
    let jobs: Vec<_> = bits
        .data
        .chunks_mut(words * dims[1] * SLAB)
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
            first: k * SLAB,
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

/// Every voxel's distance, `limit` for the voxels farther than it.
pub(crate) fn distances(s: &Placed, dims: [usize; 3], limit: f32, threads: usize) -> Vec<f32> {
    let mut field = vec![limit; dims[0] * dims[1] * dims[2]];
    let reach = f64::from(limit);
    let slabs = by_slab(s, reach, dims);
    let jobs: Vec<_> = field
        .chunks_mut(dims[0] * dims[1] * SLAB)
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
            first: k * SLAB,
            out,
        });
    });
    field
}
