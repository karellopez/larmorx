// SPDX-License-Identifier: Apache-2.0
//! A volume resampled onto another grid, sixteen voxels side by side: the values of the library's
//! `MRIresampleFill` and `MRIlinearTransformInterp` (`specs/freesurfer-volume.md` §18, §29, §31) for the
//! nearest voxel and between voxels, where every voxel is a finite number of a plain type. Anything else
//! goes to the library.
//!
//! The two functions differ in what they do at the volume's border: the first takes 0 for the voxels
//! past it, the second the border's own, up to half a voxel outside, then the volume's outside value;
//! and the second takes the nearest voxel where a point lies on one.

use larmorx_core::defects::FS_326;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{div32, narrow};
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::voxels::{Reading, Values, encode_all};

/// The voxels worked on side by side.
const LANES: usize = 16;
type Lanes<T> = [T; LANES];

/// How the border is met.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Border {
    /// 0 past it.
    Zeros,
    /// The border's voxels for half a voxel, then this value; a point on a voxel takes that voxel.
    Outside(f32),
    /// The same, without the rule for a point on a voxel (`MRIsampleSeqVolume`).
    Sequence(f32),
    /// The border's voxels as far as the nearest voxel is in the volume, then nothing: the new voxel
    /// stays 0. The number is what is added to a place to round it.
    Kept(f64),
}

/// What is made of the eight voxels around a point.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Take {
    Nearest,
    Between,
    /// The value whose voxels weigh the most (`SAMPLE_WEIGHTED`).
    Heaviest,
}

/// The points of a grid in a source volume.
struct Sampling {
    /// The matrix from the new voxels to the source's.
    rows: [[f32; 4]; 3],
    /// The source's extent.
    size: [i32; 3],
    take: Take,
    border: Border,
}

/// The eight voxels around sixteen points: for each axis the lower one's place, the upper one's, and
/// whether they are in the volume.
struct Around {
    low: [Lanes<i32>; 3],
    high: [Lanes<i32>; 3],
    /// How far the points are from the lower one.
    part: [Lanes<f32>; 3],
    beside: [Lanes<f64>; 3],
    inside: Lanes<bool>,
}

impl Sampling {
    fn of(m: &Matrix, source: &Mri, how: i32, border: Border) -> Option<Sampling> {
        let take = match how {
            sample_type::NEAREST => Take::Nearest,
            sample_type::TRILINEAR => Take::Between,
            HEAVIEST if border == Border::Zeros => Take::Heaviest,
            _ => return None,
        };
        if m.is_complex() || (m.rows, m.cols) != (4, 4) {
            return None;
        }
        let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
        // (far from the numbers that no `int` holds)
        let small = rows.iter().flatten().all(|v| v.abs() < 1e4);
        let g = &source.geom;
        let size = [g.width, g.height, g.depth];
        (small && size.iter().all(|&n| (1..=1 << 14).contains(&n))).then_some(Sampling {
            rows,
            size,
            take,
            border,
        })
    }

    /// Where sixteen voxels of a row from `x` on lie in the source.
    #[inline(always)]
    fn places(&self, x: usize, [y, z]: [f32; 2]) -> [Lanes<f32>; 3] {
        self.rows.map(|[a, b, c, d]| {
            std::array::from_fn(|i| {
                let x = (x + i) as f32;
                ((0.0 + x * a) + y * b) + z * c + d
            })
        })
    }

    // (lane by lane along each axis: the compiler makes vectors of these loops)
    #[allow(clippy::needless_range_loop)]
    #[inline(always)]
    fn around(&self, at: &[Lanes<f32>; 3]) -> Around {
        let mut a = Around {
            low: [[0; LANES]; 3],
            high: [[0; LANES]; 3],
            part: [[0.0; LANES]; 3],
            beside: [[0.0; LANES]; 3],
            inside: [true; LANES],
        };
        if self.border == Border::Zeros {
            for k in 0..3 {
                for i in 0..LANES {
                    let floor = at[k][i].floor();
                    let low = floor as i32;
                    a.low[k][i] = low;
                    a.high[k][i] = low + 1;
                    a.part[k][i] = at[k][i] - low as f32;
                }
            }
            return a;
        }
        self.near(&at.map(|at| at.map(f64::from)))
    }

    /// The voxels around sixteen points where the border's voxels go on past it.
    #[allow(clippy::needless_range_loop)]
    #[inline(always)]
    fn near(&self, at: &[Lanes<f64>; 3]) -> Around {
        let mut a = Around {
            low: [[0; LANES]; 3],
            high: [[0; LANES]; 3],
            part: [[0.0; LANES]; 3],
            beside: [[0.0; LANES]; 3],
            inside: [true; LANES],
        };
        let half = match self.border {
            Border::Kept(half) => Some(half),
            _ => None,
        };
        // a point on a voxel, along every axis, takes that voxel
        let mut whole = [matches!(self.border, Border::Outside(_)); LANES];
        for at in at {
            for (whole, c) in whole.iter_mut().zip(at) {
                *whole &= (c.trunc() - c).abs() < f64::from(f32::EPSILON);
            }
        }
        for k in 0..3 {
            let n = self.size[k];
            for i in 0..LANES {
                let c = at[k][i];
                let part = if c < 0.0 { 0.5 } else { half.unwrap_or(0.5) };
                let near = (c.abs() + part).floor().copysign(c);
                let nearest = if half.is_some() {
                    near
                } else {
                    c.round_ties_even()
                };
                a.inside[i] &= (nearest >= 0.0) & (nearest < f64::from(n));
                let near = (near as i32).clamp(0, n - 1);
                let c = if c >= f64::from(n) {
                    f64::from(n - 1)
                } else {
                    c
                };
                let c = if c < 0.0 { 0.0 } else { c };
                let low = c as i32;
                let take = whole[i] | (self.take == Take::Nearest);
                a.low[k][i] = if take { near } else { low };
                a.high[k][i] = if take { near } else { (low + 1).min(n - 1) };
                a.beside[k][i] = if take { 0.0 } else { c - f64::from(low as f32) };
            }
        }
        a
    }

    /// A row of the new volume. `within` is the box of the source's voxels that are not 0, where 0 is all
    /// that lies outside too.
    #[inline(always)]
    fn row(
        &self,
        get: impl Fn(usize) -> f32 + Copy,
        within: &[[f32; 2]; 3],
        at: [f32; 2],
        row: &mut [f32],
    ) {
        // (along a row a place grows, or falls, from voxel to voxel)
        let passes_by = |ends: [[f32; 2]; 3]| {
            let mut axes = ends.iter().zip(within);
            axes.any(|([a, b], [low, high])| a.max(*b) < low - 1.0 || a.min(*b) > high + 1.0)
        };
        let first = self.places(0, at).map(|c| c[0]);
        let last = self.places(row.len() - 1, at).map(|c| c[0]);
        if passes_by([0, 1, 2].map(|k| [first[k], last[k]])) {
            return row.fill(0.0);
        }
        let [w, h, _] = self.size;
        let place = |[x, y, z]: [i32; 3]| ((z * h + y) * w + x) as usize;
        for (k, to) in row.chunks_mut(LANES).enumerate() {
            let points = self.places(k * LANES, at);
            if passes_by([0, 1, 2].map(|k| [points[k][0], points[k][LANES - 1]])) {
                to.fill(0.0);
                continue;
            }
            let a = self.around(&points);
            let mut out = [0f32; LANES];
            match self.border {
                Border::Zeros => {
                    let (mut some, mut all) = (true, true);
                    for (low, n) in a.low.iter().zip(self.size) {
                        some &= low.iter().any(|&v| (-1..n).contains(&v));
                        all &= low.iter().all(|&v| (0..n - 1).contains(&v));
                    }
                    if !some {
                        to.fill(0.0);
                        continue;
                    }
                    let one = |q: [i32; 3]| {
                        let inside = all || (0..3).all(|k| (0..self.size[k]).contains(&q[k]));
                        if inside { get(place(q)) } else { 0.0 }
                    };
                    match self.take {
                        Take::Nearest => {
                            for (i, out) in out.iter_mut().enumerate() {
                                *out = one([0, 1, 2].map(|k| {
                                    let part = a.part[k][i];
                                    a.low[k][i] + i32::from(part >= 0.5 || part.is_nan())
                                }));
                            }
                        }
                        Take::Between => out = between(&a, one),
                        Take::Heaviest => out = heaviest(&a, one),
                    }
                }
                _ => out = self.clamped(&a, |q| get(place(q))),
            }
            to.copy_from_slice(&out[..to.len()]);
        }
    }

    /// The values of sixteen points where the border's voxels go on past it.
    #[inline(always)]
    fn clamped(&self, a: &Around, one: impl Fn([i32; 3]) -> f32) -> Lanes<f32> {
        let value = match self.border {
            Border::Outside(value) | Border::Sequence(value) => value,
            _ => 0.0,
        };
        let mut out = [0f32; LANES];
        if a.inside.iter().any(|&v| v) {
            // (every place is in the volume: the points outside read its border, unused)
            if self.take == Take::Nearest {
                for (i, out) in out.iter_mut().enumerate() {
                    *out = one([0, 1, 2].map(|k| a.low[k][i]));
                }
            } else {
                out = beside(a, one);
            }
        }
        for (out, inside) in out.iter_mut().zip(a.inside) {
            *out = if inside { *out } else { value };
        }
        out
    }

    /// A row of values at points of any kind: 0 where one is not in `[0, extent)` or is no number.
    #[inline(always)]
    fn at(&self, get: impl Fn(usize) -> f32 + Copy, points: &[[f32; 3]], row: &mut [f32]) {
        let [w, h, _] = self.size;
        let n = self.size.map(|n| n as f32);
        let place = |[x, y, z]: [i32; 3]| ((z * h + y) * w + x) as usize;
        for (points, to) in points.chunks(LANES).zip(row.chunks_mut(LANES)) {
            let mut at = [[0f32; LANES]; 3];
            let mut within = [false; LANES];
            for (i, q) in points.iter().enumerate() {
                within[i] = (0..3).all(|k| q[k] >= 0.0 && q[k] < n[k]);
                if within[i] {
                    (0..3).for_each(|k| at[k][i] = q[k]);
                }
            }
            if !within.contains(&true) {
                to.fill(0.0);
                continue;
            }
            let out = self.clamped(&self.around(&at), |q| get(place(q)));
            for ((to, out), within) in to.iter_mut().zip(out).zip(within) {
                *to = if within { out } else { 0.0 };
            }
        }
    }
}

/// The eight voxels' values: the third axis changes first, then the second.
#[inline(always)]
fn corners(a: &Around, one: impl Fn([i32; 3]) -> f32) -> [Lanes<f32>; 8] {
    let mut c = [[0f32; LANES]; 8];
    for i in 0..LANES {
        let side = |k: usize, up: bool| if up { a.high[k][i] } else { a.low[k][i] };
        for (j, c) in c.iter_mut().enumerate() {
            c[i] = one([
                side(0, j & 4 != 0),
                side(1, j & 2 != 0),
                side(2, j & 1 != 0),
            ]);
        }
    }
    c
}

/// `MRIresample`'s sum: its first seven terms in double precision, the last in single.
#[inline(always)]
fn between(a: &Around, one: impl Fn([i32; 3]) -> f32) -> Lanes<f32> {
    let c = corners(a, one);
    std::array::from_fn(|i| {
        let [si, sj, sk] = [0, 1, 2].map(|k| a.part[k][i]);
        let [wi, wj, wk] = [si, sj, sk].map(f64::from);
        let (vi, vj, vk) = (1.0 - wi, 1.0 - wj, 1.0 - wk);
        let v = |j: usize| f64::from(c[j][i]);
        let (low, up, side) = (vi * vj, wj * vi, vj * wi);
        let both = sj * si;
        let sum = low * vk * v(0) + low * wk * v(1);
        let sum = sum + vk * up * v(2) + up * wk * v(3);
        let sum = sum + vk * side * v(4) + wk * side * v(5);
        let sum = sum + vk * f64::from(both) * v(6);
        (sum + f64::from(both * sk * c[7][i])) as f32
    })
}

/// `SAMPLE_WEIGHTED`: each voxel weighs by its distance along every axis, voxels of one value together;
/// the value of the heaviest, the first of several.
#[inline(always)]
fn heaviest(a: &Around, one: impl Fn([i32; 3]) -> f32) -> Lanes<f32> {
    let c = corners(a, one);
    // (the weights of the lower and the upper place of an axis)
    let weights = a.part.map(|part| {
        let of = part.map(|f| {
            let square = f * f;
            let low = (1.0 / f64::from(1.0 - 2.0 * f + square)) as f32;
            [low, 1.0 / square]
        });
        [of.map(|w| w[0]), of.map(|w| w[1])]
    });
    std::array::from_fn(|i| {
        let mut total = [0f32; 8];
        for j in 0..8 {
            let w = |k: usize, bit: usize| weights[k][usize::from(j & bit != 0)][i];
            let first = (0..j).find(|&n| c[n][i] == c[j][i]).unwrap_or(j);
            total[first] += w(0, 4) + w(1, 2) + w(2, 1);
        }
        let mut best = 0;
        for j in 1..8 {
            if total[j] > total[best] {
                best = j;
            }
        }
        c[best][i]
    })
}

/// `MRIsampleVolumeFrame`'s sum, in double precision.
#[inline(always)]
fn beside_wide(a: &Around, one: impl Fn([i32; 3]) -> f32) -> Lanes<f64> {
    let c = corners(a, one);
    let up = &a.beside;
    let low = up.map(|v| v.map(|v| 1.0 - v));
    // (what eight voxels of -0 give)
    let mut sum = [-0.0; LANES];
    for (j, c) in c.iter().enumerate() {
        let side = |k: usize, bit: usize| if j & bit != 0 { &up[k] } else { &low[k] };
        let (x, y, z) = (side(0, 4), side(1, 2), side(2, 1));
        for i in 0..LANES {
            sum[i] += x[i] * y[i] * z[i] * f64::from(c[i]);
        }
    }
    sum
}

/// ... stored as a voxel is.
#[inline(always)]
fn beside(a: &Around, one: impl Fn([i32; 3]) -> f32) -> Lanes<f32> {
    beside_wide(a, one).map(|v| v as f32)
}

/// A volume of bytes to take values from between its voxels, at places in double precision
/// (`MRIsampleVolumeFrame`).
pub struct Bytes<'a> {
    voxels: &'a [u8],
    sampling: Sampling,
    /// What lies outside.
    outside: f64,
}

impl<'a> Bytes<'a> {
    /// None for a volume of another type.
    pub fn of(m: &'a Mri, outside: f64) -> Option<Self> {
        let g = &m.geom;
        let size = [g.width, g.height, g.depth];
        let known = m.kind == types::UCHAR && Values::of(m).is_some();
        (known && has_voxels(m)).then(|| Bytes {
            voxels: m.voxels.as_deref().unwrap_or_default(),
            sampling: Sampling {
                rows: [[0.0; 4]; 3],
                size,
                take: Take::Between,
                border: Border::Outside(0.0),
            },
            outside,
        })
    }

    /// The values at the places that `by` makes of `(x step, y, z)` for `x` from 0. `last`: the sum of a
    /// coordinate starts with its last two terms.
    pub fn row(&self, by: &[[f64; 4]; 4], (step, last): (f64, bool), at: [f64; 2], to: &mut [f64]) {
        if self.itself(by, step, at, to) {
            return;
        }
        wide::run(ByteRow {
            last,
            from: self,
            by,
            step,
            at,
            to,
        });
    }

    /// The voxels themselves where the places are theirs; false where they are not.
    fn itself(&self, by: &[[f64; 4]; 4], step: f64, [y, z]: [f64; 2], to: &mut [f64]) -> bool {
        let one = |i: usize, k: usize| f64::from(u8::from(i == k));
        let itself = (0..4).all(|i| (0..4).all(|k| by[i][k] == one(i, k)));
        let [w, h, d] = self.sampling.size.map(|n| n as usize);
        let whole = |v: f64, n: usize| v.fract() == 0.0 && (0.0..n as f64).contains(&v);
        let far = to.len().max(1) as f64 * step - step;
        if !(itself && step >= 1.0 && whole(step, w) && whole(far, w))
            || !(whole(y, h) && whole(z, d))
        {
            return false;
        }
        let row = &self.voxels[(z as usize * h + y as usize) * w..][..w];
        let voxels = row.iter().step_by(step as usize);
        to.iter_mut()
            .zip(voxels)
            .for_each(|(to, &v)| *to = f64::from(v));
        true
    }
}

struct ByteRow<'a> {
    from: &'a Bytes<'a>,
    by: &'a [[f64; 4]; 4],
    step: f64,
    last: bool,
    at: [f64; 2],
    to: &'a mut [f64],
}

impl Kernel for ByteRow<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let s = &self.from.sampling;
        let [w, h, _] = s.size;
        let [y, z] = self.at;
        let voxels = self.from.voxels;
        let one = |[x, y, z]: [i32; 3]| f32::from(voxels[((z * h + y) * w + x) as usize]);
        // (the places of a row lie on a line: those well before it enters the volume and after it leaves are outside)
        let (mut first, mut end) = (0f64, self.to.len() as f64);
        for ([a, b, c, d], n) in self.by.iter().zip(s.size) {
            let (from, by) = (b * y + c * z + d, a * self.step);
            let ends = [-1.0, f64::from(n)].map(|v| (v - from) / by);
            if ends.iter().all(|v| v.is_finite()) {
                first = first.max(ends[0].min(ends[1]) - 1.0);
                end = end.min(ends[0].max(ends[1]) + 2.0);
            }
        }
        for (k, to) in self.to.chunks_mut(LANES).enumerate() {
            if ((k + 1) * LANES) as f64 <= first || (k * LANES) as f64 >= end {
                to.fill(self.from.outside);
                continue;
            }
            let mut at = [[0f64; LANES]; 3];
            for (at, [a, b, c, d]) in at.iter_mut().zip(self.by) {
                for (i, at) in at.iter_mut().enumerate() {
                    let x = (k * LANES + i) as f64 * self.step;
                    *at = if self.last {
                        a * x + (b * y + (c * z + d))
                    } else {
                        a * x + b * y + c * z + d
                    };
                }
            }
            // (a place that no `int` holds is outside)
            let a = s.near(&at.map(|at| at.map(|v| if v.abs() < 1e9 { v } else { -1e9 })));
            let mut out = [0f64; LANES];
            if a.inside.contains(&true) {
                out = beside_wide(&a, one);
            }
            for ((to, out), inside) in to.iter_mut().zip(out).zip(a.inside) {
                *to = if inside { out } else { self.from.outside };
            }
        }
    }
}

/// Some rows of a slice.
struct Rows<'a, G> {
    sampling: &'a Sampling,
    within: &'a [[f32; 2]; 3],
    get: G,
    slice: usize,
    width: usize,
    out: &'a mut [f32],
}

impl<G: Fn(usize) -> f32 + Copy> Kernel for Rows<'_, G> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (y, row) in self.out.chunks_mut(self.width).enumerate() {
            let at = [y as f32, self.slice as f32];
            self.sampling.row(self.get, self.within, at, row);
        }
    }
}

/// Where the voxels of a new volume lie in the source, a row at a time.
pub trait Points: Sync {
    /// The points of row `y` of slice `z`; what is outside the source, or no number, has no value.
    fn row(&self, y: usize, z: usize, to: &mut [[f32; 3]]);
}

/// Some rows of a slice by their points.
struct PointRows<'a, G> {
    sampling: &'a Sampling,
    get: G,
    points: &'a [[f32; 3]],
    out: &'a mut [f32],
}

impl<G: Fn(usize) -> f32 + Copy> Kernel for PointRows<'_, G> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        self.sampling.at(self.get, self.points, self.out);
    }
}

/// `MRIsampleSeqVolume` between the voxels, or `MRIsampleVolumeFrameType` (`one`, and at the nearest voxel),
/// of every frame at the points into `out`: false where the library has to do it.
pub fn by_points(
    m: &Mri,
    out: &mut Mri,
    points: &impl Points,
    (how, one): (i32, bool),
    threads: usize,
) -> bool {
    let outside = narrow(m.outside_val);
    let border = if one || how == sample_type::NEAREST {
        Border::Outside(outside)
    } else {
        Border::Sequence(outside)
    };
    let known = matches!(how, sample_type::NEAREST | sample_type::TRILINEAR);
    let same = m.nframes == out.nframes && has_voxels(out) && Values::of(out).is_some();
    let itself = Matrix::zeros(4, 4, MATRIX_REAL);
    if !known || !same || !outside.is_finite() || !plain(m, threads) {
        return false;
    }
    let Some(s) = Sampling::of(&itself, m, how, border) else {
        return false;
    };
    let g = &out.geom;
    let (w, h, frames) = (g.width as usize, g.height as usize, m.nframes as usize);
    let (kind, size) = (out.kind, out.bytes_per_vox as usize);
    let volume = out.vox_per_vol as usize * size;
    let Some(bytes) = out.voxels.as_deref_mut() else {
        return false;
    };
    // (a slice's rows of every frame, on one thread)
    let slice = w * h * size;
    let mut slices: Vec<Vec<&mut [u8]>> = (0..volume / slice).map(|_| Vec::new()).collect();
    for frame in bytes.chunks_mut(volume).take(frames) {
        let of = frame.chunks_mut(slice).zip(&mut slices);
        of.for_each(|(bytes, all)| all.push(bytes));
    }
    let odd = std::sync::atomic::AtomicBool::new(false);
    crate::segmentation::parallel(threads, || {
        slices.into_par_iter().enumerate().for_each_init(
            || (vec![[0f32; 3]; w], vec![0f32; w]),
            |(at, row), (z, mut to)| {
                for y in 0..h {
                    points.row(y, z, at);
                    for (f, to) in to.iter_mut().enumerate() {
                        let from = frame_of(m, f);
                        let (two, four) = (from.as_chunks::<2>().0, from.as_chunks::<4>().0);
                        macro_rules! rows {
                            ($get:expr) => {
                                wide::run(PointRows {
                                    sampling: &s,
                                    get: $get,
                                    points: at,
                                    out: row,
                                })
                            };
                        }
                        match m.kind {
                            types::UCHAR => rows!(|i: usize| f32::from(from[i])),
                            types::SHORT => rows!(|i: usize| f32::from(i16::from_le_bytes(two[i]))),
                            types::USHRT => rows!(|i: usize| f32::from(u16::from_le_bytes(two[i]))),
                            types::INT => rows!(|i: usize| i32::from_le_bytes(four[i]) as f32),
                            _ => rows!(|i: usize| f32::from_le_bytes(four[i])),
                        }
                        if !encode_all(kind, row, &mut to[y * w * size..][..w * size]).is_empty() {
                            odd.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                }
            },
        );
    });
    !odd.into_inner()
}

/// The box of the voxels that are not 0, of so many bytes each; the whole space where something else than
/// 0 lies outside.
fn within(s: &Sampling, from: &[u8], size: usize, threads: usize) -> [[f32; 2]; 3] {
    const ALL: [[f32; 2]; 3] = [[f32::NEG_INFINITY, f32::INFINITY]; 3];
    const NONE: [[f32; 2]; 3] = [[f32::INFINITY, f32::NEG_INFINITY]; 3];
    if matches!(s.border, Border::Outside(v) if v != 0.0) {
        return ALL;
    }
    let [w, h, _] = s.size.map(|n| n as usize);
    let of = |(r, line): (usize, &[u8])| {
        if line.iter().fold(0, |any, v| any | v) == 0 {
            return NONE;
        }
        let ends = [
            line.iter().position(|&v| v != 0),
            line.iter().rposition(|&v| v != 0),
        ];
        let columns = ends.map(|b| (b.unwrap_or(0) / size) as f32);
        let (y, z) = ((r % h) as f32, (r / h) as f32);
        [columns, [y; 2], [z; 2]]
    };
    let join = |a: [[f32; 2]; 3], b: [[f32; 2]; 3]| {
        [0, 1, 2].map(|k| [a[k][0].min(b[k][0]), a[k][1].max(b[k][1])])
    };
    let mut found = NONE;
    crate::segmentation::parallel(threads, || {
        let lines = from.par_chunks(w * size).with_min_len(256).enumerate();
        found = lines.map(of).reduce(|| NONE, join);
    });
    found
}

/// The samples of a frame of `source` into the same frame of `to`; false where a value needs the library.
fn sampled(s: &Sampling, source: &Mri, to: &mut Mri, frame: usize, threads: usize) -> bool {
    let from = frame_of(source, frame);
    let g = &to.geom;
    let (w, h) = (g.width as usize, g.height as usize);
    let (kind, size) = (to.kind, to.bytes_per_vox as usize);
    let count = to.vox_per_vol as usize;
    let Some(bytes) = to.voxels.as_deref_mut() else {
        return false;
    };
    let bytes = &mut bytes[frame * count * size..][..count * size];
    let slices = bytes.par_chunks_mut(w * h * size).enumerate();
    let (one, two, four) = (from, from.as_chunks::<2>().0, from.as_chunks::<4>().0);
    let odd = std::sync::atomic::AtomicBool::new(false);
    let within = &within(s, from, source.bytes_per_vox as usize, threads);
    crate::segmentation::parallel(threads, || {
        slices.for_each_init(
            || vec![0f32; w * h],
            |out, (slice, bytes)| {
                macro_rules! rows {
                    ($get:expr) => {
                        wide::run(Rows {
                            sampling: s,
                            within,
                            get: $get,
                            slice,
                            width: w,
                            out,
                        })
                    };
                }
                match source.kind {
                    types::UCHAR => rows!(|i: usize| f32::from(one[i])),
                    types::SHORT => rows!(|i: usize| f32::from(i16::from_le_bytes(two[i]))),
                    types::USHRT => rows!(|i: usize| f32::from(u16::from_le_bytes(two[i]))),
                    types::INT => rows!(|i: usize| i32::from_le_bytes(four[i]) as f32),
                    _ => rows!(|i: usize| f32::from_le_bytes(four[i])),
                }
                if !encode_all(kind, out, bytes).is_empty() {
                    odd.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            },
        );
    });
    !odd.into_inner()
}

fn has_voxels(m: &Mri) -> bool {
    let g = &m.geom;
    [g.width, g.height, g.depth].iter().all(|&n| n >= 1)
}

/// Whether the volume's voxels are plain finite numbers.
fn plain(m: &Mri, threads: usize) -> bool {
    let whole = Values::of(m).is_some();
    let words = m.voxels.as_deref().unwrap_or_default().as_chunks::<4>().0;
    let finite = |b: &[u8; 4]| f32::from_le_bytes(*b).is_finite();
    whole && (m.kind != types::FLOAT || all(words, threads, finite))
}

fn all<T: Sync>(items: &[T], threads: usize, is: impl Fn(&T) -> bool + Sync) -> bool {
    let mut holds = true;
    crate::segmentation::parallel(threads, || {
        holds = items
            .par_chunks(1 << 16)
            .all(|c| c.iter().fold(true, |a, v| a & is(v)));
    });
    holds
}

/// A frame's bytes.
fn frame_of(m: &Mri, f: usize) -> &[u8] {
    let size = m.vox_per_vol as usize * m.bytes_per_vox as usize;
    &m.voxels.as_deref().unwrap_or_default()[f * size..][..size]
}

/// The vote's sampling: for every voxel of the template the label that most of the source's voxels in it
/// have, the smallest of several; into every frame of `out`. False where the library has to do it.
fn vote(
    p: &mut Process,
    m: &Mri,
    template: &Mri,
    out: &mut Mri,
    threads: usize,
) -> Result<bool, Stop> {
    p.put_out(b"resampling using voting...\n");
    let Some(mut by) = p.mri_get_resample_matrix(template, m)? else {
        return Ok(false);
    };
    for r in 1..=3 {
        by.set(r, 4, narrow(f64::from(by.at(r, 4)) + 0.5));
    }
    let Some(s) = Sampling::of(&by, m, sample_type::NEAREST, Border::Zeros) else {
        return Ok(false);
    };
    let g = &template.geom;
    let size = [g.width, g.height, g.depth];
    if out.vox_per_vol <= 1 << 24 {
        let votes = votes(p, m, &s, size, |place, label| (place as u32) << 8 | label)?;
        let of = |v: u32| ((v >> 8) as usize, v as u8);
        return count(p, votes, of, out, threads);
    }
    let votes = votes(p, m, &s, size, |place, label| place << 8 | u64::from(label))?;
    count(
        p,
        votes,
        |v: u64| ((v >> 8) as usize, v as u8),
        out,
        threads,
    )
}

/// The votes, each a number of the voxel and, in the last byte, the label.
fn votes<V>(
    p: &mut Process,
    m: &Mri,
    s: &Sampling,
    size: [i32; 3],
    vote: impl Fn(u64, u32) -> V,
) -> Result<Vec<V>, Stop> {
    let (w, h) = (m.geom.width as usize, m.geom.height as usize);
    let mut votes = Vec::with_capacity(m.vox_total as usize);
    let mut row = vec![0f32; w];
    for f in 0..m.nframes {
        let from = Reading::of(p, m, f)?;
        for r in 0..h * m.geom.depth as usize {
            from.read(r * w, &mut row);
            let at = [(r % h) as f32, (r / h) as f32];
            for (k, values) in row.chunks(LANES).enumerate() {
                let places = s.places(k * LANES, at);
                for (i, v) in values.iter().enumerate() {
                    let q = places.map(|c| c[i].floor() as i32);
                    if (0..3).all(|k| (0..size[k]).contains(&q[k])) {
                        let place = (q[2] as u64 * size[1] as u64 + q[1] as u64) * size[0] as u64;
                        let label = u32::from(crate::voxels::to_byte(*v));
                        votes.push(vote(place + q[0] as u64, label));
                    }
                }
            }
        }
    }
    Ok(votes)
}

/// Each voxel's label by its votes, into every frame.
fn count<V: Ord + Copy + Send>(
    p: &mut Process,
    mut votes: Vec<V>,
    of: impl Fn(V) -> (usize, u8),
    out: &mut Mri,
    threads: usize,
) -> Result<bool, Stop> {
    crate::segmentation::parallel(threads, || votes.par_sort_unstable());
    let reproduce = p.mode().reproduce();
    let mut winners = vec![0u8; out.vox_per_vol as usize];
    let (mut last, mut most) = (usize::MAX, 0);
    for votes in votes.chunk_by(|a, b| a == b) {
        let mut count = votes.len();
        if count > 255 {
            let what = if reproduce {
                "a count stops at 255"
            } else {
                "every vote counted"
            };
            p.note(&FS_326, what);
            count = if reproduce { 255 } else { count };
        }
        let (place, label) = of(votes[0]);
        if place != last || count > most {
            winners[place] = label;
            (last, most) = (place, count);
        }
    }
    drop(votes);
    for f in 0..out.nframes {
        crate::voxels::change(p, out, f, threads, |k, values| {
            let of = values.iter_mut().zip(&winners[k..]);
            of.for_each(|(v, label)| *v = f32::from(*label));
        })?;
    }
    Ok(true)
}

/// `MRIresampleFill`'s numbers of the heaviest value and of the vote.
const HEAVIEST: i32 = 4;
const VOTE: i32 = 6;

/// `MRIresampleFill(source, template, how, fill)`.
pub fn onto(
    p: &mut Process,
    m: &Mri,
    template: &Mri,
    how: i32,
    fill: f32,
    threads: usize,
) -> Result<Option<Mri>, Stop> {
    let told = p.gdiag & DIAG_SHOW != 0;
    // (the vote writes every frame of the template)
    let voted = how == VOTE && template.nframes <= m.nframes;
    let known = voted
        || matches!(
            how,
            sample_type::NEAREST | sample_type::TRILINEAR | HEAVIEST
        );
    let spline = how == sample_type::CUBIC_BSPLINE && fill == 0.0;
    let known = known || spline;
    let some = has_voxels(template);
    if told || !known || !some || !plain(m, threads) || m.geom.ras_good_flag == 0 {
        return p.mri_resample_fill(m, template, how, fill);
    }
    let Some(by) = p.mri_get_resample_matrix(m, template)? else {
        return Ok(None);
    };
    let taken = if voted || spline {
        sample_type::NEAREST
    } else {
        how
    };
    let Some(sampling) = Sampling::of(&by, m, taken, Border::Zeros) else {
        return p.mri_resample_fill(m, template, how, fill);
    };
    let g = &template.geom;
    let frames = m.nframes.min(template.nframes);
    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, m.kind, frames)?;
    p.mri_copy_header(template, Some(&mut out))?;
    p.copy_pulse_parameters(m, &mut out);
    if voted {
        if !vote(p, m, template, &mut out, threads)? {
            return Ok(None);
        }
        lie(p, m, &by, &mut out)?;
        return Ok(Some(out));
    }
    if spline {
        let b = crate::spline::coefficients(p, m, threads)?;
        if !crate::spline::sampled(&b, &mut out, &by, threads) {
            let (done, ..) =
                crate::transform::apart(p, |p| p.mri_resample_fill(m, template, how, fill));
            return done;
        }
        lie(p, m, &by, &mut out)?;
        return Ok(Some(out));
    }
    for f in 0..frames.max(0) as usize {
        if !sampled(&sampling, m, &mut out, f, threads) {
            return p.mri_resample_fill(m, template, how, fill);
        }
    }
    lie(p, m, &by, &mut out)?;
    Ok(Some(out))
}

/// Where the resampled volume lies: by the source's matrix and the one to it.
fn lie(p: &mut Process, m: &Mri, by: &Matrix, out: &mut Mri) -> Result<(), Stop> {
    let to_ras = p.extract_i_to_r(&m.geom)?;
    let zeros = |rows: i32, cols: i32| Matrix::zeros(rows, cols, MATRIX_REAL);
    let mut product = |a: &Matrix, b: &Matrix| -> Result<Matrix, Stop> {
        Ok(match p.matrix_multiply(Some(a), Some(b), None)? {
            Returned::New(v) => v,
            _ => zeros(4, b.cols),
        })
    };
    let axes = product(&to_ras, by)?;
    let g = &mut out.geom;
    let mut middle = zeros(4, 1);
    for (r, n) in (1..).zip([g.width, g.height, g.depth]) {
        middle.set(r, 1, narrow(f64::from(n) / 2.0));
    }
    middle.set(4, 1, 1.0);
    let middle = product(by, &middle)?;
    let centre = product(&to_ras, &middle)?;
    let axis = |c: i32, size: f32| [1, 2, 3].map(|r| div32(axes.at(r, c), size));
    (g.x, g.y, g.z) = (axis(1, g.xsize), axis(2, g.ysize), axis(3, g.zsize));
    g.c = [1, 2, 3].map(|r| centre.at(r, 1));
    g.ras_good_flag = 1;
    Ok(())
}

/// `MRIlinearTransformInterp(source, out, by, how)` into a volume that is given.
pub fn moved(
    p: &mut Process,
    m: &mut Mri,
    out: &mut Mri,
    by: Option<&Matrix>,
    how: i32,
    threads: usize,
) -> Result<VolOut, Stop> {
    if how == sample_type::CUBIC_BSPLINE && has_voxels(out) && m.outside_val.is_finite() {
        return splined(p, m, out, by, false, threads);
    }
    let known = matches!(how, sample_type::NEAREST | sample_type::TRILINEAR);
    let same = m.kind == out.kind && m.nframes == out.nframes;
    let same = same && has_voxels(out);
    if !known || !same || !m.outside_val.is_finite() || !plain(m, threads) {
        return p.mri_linear_transform_interp(m, Dst::Given(out), by, how);
    }
    let Returned::New(back) = p.matrix_inverse(by, None)? else {
        p.error_printf(codes::BAD_PARM, b"MRIlinearTransform: xform is singular");
        return Ok(VolOut::Nothing);
    };
    let border = Border::Outside(narrow(m.outside_val));
    let mut done = false;
    if let Some(sampling) = Sampling::of(&back, m, how, border) {
        done = (0..m.nframes.max(0) as usize).all(|f| sampled(&sampling, m, out, f, threads));
    }
    if !done {
        return p.mri_linear_transform_interp(m, Dst::Given(out), by, how);
    }
    if m.outside_val.abs() >= f64::from(f32::EPSILON) {
        out.outside_val = m.outside_val;
    }
    out.geom.ras_good_flag = 1;
    Ok(VolOut::Given)
}

/// [`moved`] by the source's cubic B-spline. `last`: nobody asks for the source's voxels after this; they are let go before the new volume
/// fills where the spline alone is needed.
fn splined(
    p: &mut Process,
    m: &mut Mri,
    out: &mut Mri,
    by: Option<&Matrix>,
    last: bool,
    threads: usize,
) -> Result<VolOut, Stop> {
    let Returned::New(back) = p.matrix_inverse(by, None)? else {
        p.error_printf(codes::BAD_PARM, b"MRIlinearTransform: xform is singular");
        return Ok(VolOut::Nothing);
    };
    let b = crate::spline::coefficients(p, m, threads)?;
    let sampled = crate::spline::Sampled::of(&b, out, &back, threads);
    if last && out.kind != types::INT && sampled.as_ref().is_some_and(|sampled| sampled.small) {
        m.voxels = None;
    }
    if !sampled.is_some_and(|sampled| sampled.fill(out, threads)) {
        // (its line about the spline has been said)
        let given = Dst::Given(out);
        let (done, ..) = crate::transform::apart(p, |p| {
            p.mri_linear_transform_interp(m, given, by, sample_type::CUBIC_BSPLINE)
        });
        return done;
    }
    if m.outside_val.abs() >= f64::from(f32::EPSILON) {
        out.outside_val = m.outside_val;
    }
    out.geom.ras_good_flag = 1;
    Ok(VolOut::Given)
}

/// `MRIvol2Vol(source, out, by, how, width)`: the voxels of `out`, all 0 so far, whose place in the source
/// (`by` leads to it) has its nearest voxel there. The status.
pub fn into(
    p: &mut Process,
    m: &Mri,
    out: &mut Mri,
    by: &Matrix,
    (how, width): (i32, f32),
    threads: usize,
) -> Result<i32, Stop> {
    let known = matches!(how, sample_type::NEAREST | sample_type::TRILINEAR);
    let same = m.nframes == out.nframes && has_voxels(out) && Values::of(out).is_some();
    if known && same && p.gdiag_no <= 0 && plain(m, threads) {
        let g = &m.geom;
        let thin = [g.width, g.height, g.depth].contains(&1);
        let border = Border::Kept(if thin { 0.499_999_99 } else { 0.5 });
        if let Some(sampling) = Sampling::of(by, m, how, border)
            && (0..m.nframes.max(0) as usize).all(|f| sampled(&sampling, m, out, f, threads))
        {
            return Ok(0);
        }
    }
    p.mri_vol2vol(m, out, Some(by), how, width)
}

/// `LTAtransformInterp(source, given, array, how)`: into the volume that is given, or a new one on the
/// grid the transform leads to.
pub fn by_array(
    p: &mut Process,
    m: &mut Mri,
    given: Option<&mut Mri>,
    array: &mut Lta,
    how: i32,
    threads: usize,
) -> Result<VolOut, Stop> {
    array_applied(p, m, given, array, (how, false), threads)
}

/// [`by_array`] into a new volume that takes the source's place: the source may have no voxels afterwards.
pub fn by_array_in_place(
    p: &mut Process,
    m: &mut Mri,
    array: &mut Lta,
    how: i32,
    threads: usize,
) -> Result<VolOut, Stop> {
    array_applied(p, m, None, array, (how, true), threads)
}

fn array_applied(
    p: &mut Process,
    m: &mut Mri,
    given: Option<&mut Mri>,
    array: &mut Lta,
    (how, last): (i32, bool),
    threads: usize,
) -> Result<VolOut, Stop> {
    let kinds = [lta_type::LINEAR_RAS_TO_RAS, lta_type::LINEAR_VOX_TO_VOX];
    let known = matches!(
        how,
        sample_type::NEAREST | sample_type::TRILINEAR | sample_type::CUBIC_BSPLINE
    );
    let [t] = &array.xforms[..] else {
        return p.lta_transform_interp(m, given, array, how);
    };
    // (voxels to voxels: which grids they are has to be known)
    let ends = array.kind == lta_type::LINEAR_RAS_TO_RAS || t.src.valid == 1 && t.dst.valid == 1;
    let average = given.is_none() && t.dst.valid != 1 && p.env.is_set("USE_AVERAGE305");
    if !known || !ends || average || !kinds.contains(&array.kind) || p.gdiag != 0 {
        return p.lta_transform_interp(m, given, array, how);
    }
    let mut own = None;
    if given.is_none() && t.dst.valid != 1 {
        p.put_err(b"INFO: Transform dst volume info is not used (valid flag = 0).\n");
        let mut out = p.mri_clone_new(m)?;
        out.transform_fname.clear();
        own = Some(out);
    } else if given.is_none() {
        let g = &t.dst;
        let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, m.kind, m.nframes)?;
        p.mri_copy_header(m, Some(&mut out))?;
        p.use_vol_geom(g, &mut out)?;
        own = Some(out);
    }
    let mut ras = t.m_l.clone();
    if array.kind == lta_type::LINEAR_VOX_TO_VOX {
        let to_ras = p.extract_i_to_r(&t.dst)?;
        let to_voxel = p.extract_r_to_i(&t.src)?;
        let first = made(p.matrix_multiply(Some(&to_ras), ras.as_ref(), None)?);
        ras = made(p.matrix_multiply(first.as_ref(), to_voxel.as_ref(), None)?);
    }
    let is_new = own.is_some();
    let Some(out) = given.or(own.as_mut()) else {
        return Ok(VolOut::Nothing);
    };
    let by = p.mri_ras_xform_to_voxel_xform(m, Some(out), ras.as_ref())?;
    let cubic = how == sample_type::CUBIC_BSPLINE && has_voxels(out) && m.outside_val.is_finite();
    let done = if last && cubic {
        splined(p, m, out, by.as_ref(), true, threads)?
    } else {
        moved(p, m, out, by.as_ref(), how, threads)?
    };
    Ok(match (done, own) {
        (VolOut::Nothing, _) => VolOut::Nothing,
        (_, Some(out)) if is_new => VolOut::New(out),
        _ => VolOut::Given,
    })
}

fn made(m: Returned<Matrix>) -> Option<Matrix> {
    match m {
        Returned::New(m) => Some(m),
        _ => None,
    }
}
