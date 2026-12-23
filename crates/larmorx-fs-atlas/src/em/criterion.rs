// SPDX-License-Identifier: Apache-2.0
//! The criterion (`specs/freesurfer-mri-em-register.md` §4.5) of many candidate transforms at once.
//!
//! A sample scores `max(-K, log prior - log(variance) / 2 - (v - mean)^2 / (2 variance))` at the
//! voxel nearest to where the inverse transform puts it, or -1,000,000 outside the volume. What a
//! search needs is only which candidate has the largest sum, so:
//!
//! - candidates that differ by a translation share the samples' places: whole numbers in units of
//!   2^-20 voxel, a translation one number added to a column;
//! - a score is a whole number of 2^-[`Samples::shift`] (16 for the usual clamp), so a sum is exact
//!   and does not depend on the order of the samples or on the threads;
//! - no sample can score more than its class's peak: a candidate is left as soon as what it has
//!   with the peaks of the samples still to come is below the best sum so far. The samples stand in
//!   the order of what they usually lose against their peaks ([`Columns::sorted`]), so most
//!   candidates end early.

use std::sync::atomic::{AtomicI64, Ordering};

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use super::affine::Mat;
use super::cli::Rows;
use super::samples::Samples;

/// The places' units: 2^-20 voxel.
const PLACE: u32 = 20;
const ONE: f64 = (1u32 << PLACE) as f64;
const HALF: i32 = 1 << (PLACE - 1);
/// Places are kept as `i32` within this many voxels.
const FAR: f64 = 1000.0;
/// The samples scored between two looks at the best sum, and the lanes they are scored in.
const BLOCK: usize = 128;
pub const LANES: usize = 16;
/// 1.5 x 2^23: added to a number below 2^22 in size it leaves the nearest whole number in the low bits.
const MAGIC: f32 = 12_582_912.0;
/// What a sample outside the volume scores.
const OUTSIDE: i64 = -1_000_000;

/// A voxel's type.
pub trait Voxel: Copy + Into<f32> + Send + Sync {}
impl<T: Copy + Into<f32> + Send + Sync> Voxel for T {}

/// A volume's voxels, its extent and how far apart its neighbours are on each axis.
#[derive(Clone, Copy)]
pub struct Grid<'a, V> {
    pub data: &'a [V],
    pub extent: [usize; 3],
    pub stride: [usize; 3],
}

impl<'a, V: Copy + Send + Sync> Grid<'a, V> {
    /// A volume whose x is the fastest axis.
    pub fn new(data: &'a [V], extent: [usize; 3]) -> Grid<'a, V> {
        let stride = [1, extent[0], extent[0] * extent[1]];
        Grid {
            data,
            extent,
            stride,
        }
    }

    /// The same volume with z the fastest axis and x the slowest, the order of the atlas's points:
    /// a walk over all of them then goes through the memory in its order.
    pub fn turned<'b>(&self, room: &'b mut Vec<V>) -> Grid<'b, V> {
        const TILE: usize = 32;
        let [w, h, d] = self.extent;
        room.clear();
        room.resize(w * h * d, self.data[0]);
        room.par_chunks_mut(TILE * h * d)
            .enumerate()
            .for_each(|(k, out)| {
                let first = k * TILE;
                let count = out.len() / (h * d);
                for y in 0..h {
                    for z in 0..d {
                        let at = z * self.stride[2] + y * self.stride[1] + first;
                        for (x, &v) in self.data[at..at + count].iter().enumerate() {
                            out[(x * h + y) * d + z] = v;
                        }
                    }
                }
            });
        Grid {
            data: room,
            extent: self.extent,
            stride: [h * d, d, 1],
        }
    }

    /// Where the voxel `(x, y, z)` is.
    #[inline(always)]
    pub fn at(&self, x: usize, y: usize, z: usize) -> usize {
        x * self.stride[0] + y * self.stride[1] + z * self.stride[2]
    }
}

/// The same voxels in cubes of 4 x 4 x 4 (a cache line of bytes), so that places near one another
/// in any direction are near in memory: a sample's voxels under neighbouring candidates are.
pub struct Bricks<V> {
    data: Vec<V>,
    /// The cubes on each axis.
    count: [i32; 2],
}

impl<V: Copy + Send + Sync> Bricks<V> {
    pub fn new(grid: Grid<'_, V>) -> Bricks<V> {
        let [w, h, d] = grid.extent;
        let [bw, bh, bd] = grid.extent.map(|n| n.div_ceil(4));
        let mut data = vec![grid.data[0]; 64 * bw * bh * bd];
        // (a slab of cubes is four slices)
        data.par_chunks_mut(64 * bw * bh)
            .enumerate()
            .for_each(|(k, slab)| {
                for z in 4 * k..(4 * k + 4).min(d) {
                    for y in 0..h {
                        let row = &grid.data[(z * h + y) * w..(z * h + y + 1) * w];
                        let first = 64 * bw * (y / 4) + 16 * (z % 4) + 4 * (y % 4);
                        for (x4, part) in row.chunks(4).enumerate() {
                            let at = first + 64 * x4;
                            slab[at..at + part.len()].copy_from_slice(part);
                        }
                    }
                }
            });
        Bricks {
            data,
            count: [bw as i32, bh as i32],
        }
    }
}

/// The samples as the criterion reads them, padded with samples that score 0.
#[derive(Clone, Debug)]
pub struct Columns {
    /// How many samples there are.
    pub n: usize,
    /// The places in the atlas's voxels.
    at: [Vec<f64>; 3],
    /// A score is `max(least, peak - fall (v - mean)^2)`.
    mean: Vec<f32>,
    peak: Vec<f32>,
    fall: Vec<f32>,
    least: f32,
    /// The score's unit is `2^-shift`.
    shift: i32,
    /// The largest score of each sample, as a whole number.
    most: Vec<i32>,
    /// The sum of [`Columns::most`] from each block on.
    rest: Vec<i64>,
    /// Which sample each row is (`u32::MAX`: padding).
    row: Vec<u32>,
}

/// The samples as FreeSurfer reads them, in single precision: for the few candidates whose sums are
/// nearly equal, which its rounding decides, and for the last alignment.
#[derive(Clone, Debug)]
pub struct Single {
    n: usize,
    /// The places in the atlas's voxels, the classes' means and variances (padded to whole lanes).
    at: [Vec<f32>; 3],
    mean: Vec<f32>,
    variance: Vec<f32>,
    /// `log prior - log(sqrt(variance))`.
    peak: Vec<f64>,
    /// 1 for a sample, 0 for padding.
    real: Vec<f64>,
    least: f64,
}

/// The samples of one piece of a sum.
const PIECE: usize = 256 * LANES;

impl Single {
    /// `samples` of an atlas with a prior point every `spacing` voxels, clamped at `-clamp`.
    pub fn new(samples: &Samples, spacing: f64, clamp: f64) -> Single {
        let n = samples.len();
        let padded = n.next_multiple_of(LANES);
        let fill = |v: &[f32], with: f32| {
            let mut v = v.to_vec();
            v.resize(padded, with);
            v
        };
        let mut peak: Vec<f64> = (0..n)
            .into_par_iter()
            .with_min_len(PIECE)
            .map(|i| {
                let v = f64::from(samples.variance[i]);
                larmorx_core::math::log(f64::from(samples.prior[i]))
                    - larmorx_core::math::log(v.sqrt())
            })
            .collect();
        peak.resize(padded, 0.0);
        Single {
            n,
            at: [0, 1, 2].map(|a| {
                let v: Vec<f32> = samples.point[a]
                    .iter()
                    .map(|&p| (f64::from(p) * spacing) as f32)
                    .collect();
                fill(&v, 0.0)
            }),
            mean: fill(&samples.mean, 0.0),
            variance: fill(&samples.variance, 1.0),
            peak,
            real: (0..padded).map(|i| f64::from(u8::from(i < n))).collect(),
            least: -clamp,
        }
    }

    /// The criterion under the inverse transform `m`: the places, a sample's squared distance over
    /// its variance and the mean in single precision, the sum in double.
    pub fn value<V: Voxel>(&self, grid: Grid<'_, V>, m: &Rows) -> f32 {
        let padded = self.mean.len();
        // (a sum a piece, added in their order, whatever the threads)
        let piece = |k: usize| {
            wide::run(Exact {
                single: self,
                grid,
                m,
                rows: k * PIECE..((k + 1) * PIECE).min(padded),
            })
        };
        let pieces = padded.div_ceil(PIECE);
        let sum: f64 = if pieces < 4 {
            (0..pieces).map(piece).sum()
        } else {
            let all: Vec<f64> = (0..pieces).into_par_iter().map(piece).collect();
            all.iter().sum()
        };
        // (the sum and the count each in single precision: observed in the last printed digit)
        sum as f32 / self.n.max(1) as f32
    }
}

/// The voxel nearest to `v` (halves away from 0) and whether it is one of `extent`'s.
#[inline(always)]
pub fn nearest(v: f32, extent: i32) -> (i32, bool) {
    // (a place far outside stays outside, and the difference below is exact)
    let v = if v > -2.0 { v } else { -2.0 };
    let v = if v < 1e6 { v } else { 1e6 };
    let whole = v as i32;
    let part = v - whole as f32;
    let at = whole + i32::from(part >= 0.5) - i32::from(part <= -0.5);
    (at, (at >= 0) & (at < extent))
}

/// The sum of one piece's scores.
struct Exact<'a, 'g, V> {
    single: &'a Single,
    grid: Grid<'g, V>,
    m: &'a Rows,
    rows: std::ops::Range<usize>,
}

impl<V: Voxel> Kernel for Exact<'_, '_, V> {
    type Out = f64;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        let s = self.single;
        let r = self.rows;
        let [w, h, d] = self.grid.extent.map(|v| v as i32);
        let [sx, sy, sz] = self.grid.stride.map(|v| v as i32);
        let [mx, my, mz, _] = *self.m;
        let lanes = |v: &'_ [f32], q: usize| -> [f32; LANES] { v.as_chunks::<LANES>().0[q] };
        let wide = |v: &'_ [f64], q: usize| -> [f64; LANES] { v.as_chunks::<LANES>().0[q] };
        let mut sum = [0f64; LANES];
        for q in r.start / LANES..r.end / LANES {
            let (x, y, z) = (lanes(&s.at[0], q), lanes(&s.at[1], q), lanes(&s.at[2], q));
            let (mut at, mut inside) = ([0i32; LANES], [0i32; LANES]);
            for k in 0..LANES {
                let place = |m: [f32; 4]| m[0] * x[k] + m[1] * y[k] + m[2] * z[k] + m[3];
                let (a, i) = nearest(place(mx), w);
                let (b, j) = nearest(place(my), h);
                let (c, l) = nearest(place(mz), d);
                inside[k] = i32::from(i & j & l);
                at[k] = (a * sx + b * sy + c * sz) * inside[k];
            }
            let mut v = [0f32; LANES];
            for k in 0..LANES {
                v[k] = self.grid.data[at[k] as usize].into();
            }
            let (mean, variance) = (lanes(&s.mean, q), lanes(&s.variance, q));
            let mut far = [0f32; LANES];
            for k in 0..LANES {
                let d = v[k] - mean[k];
                far[k] = d * d / variance[k];
            }
            let (peak, real) = (wide(&s.peak, q), wide(&s.real, q));
            for k in 0..LANES {
                let e = peak[k] - 0.5 * f64::from(far[k]);
                let e = if e > s.least { e } else { s.least };
                let e = if inside[k] != 0 { e } else { OUTSIDE as f64 };
                sum[k] += e * real[k];
            }
        }
        sum.iter().sum()
    }
}

/// A transform's inverse and the place, in the search's own order, of the first of the candidates
/// that move it by one translation each.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub inverse: Mat,
    pub first: u32,
}

/// A candidate's sum and its place in the search's order.
pub type Best = (i64, u32);

/// A worker's room for some groups of candidates.
#[derive(Default)]
pub struct Room {
    /// The candidates still in the race, each group's in one stretch.
    alive: Vec<Candidate>,
    /// Each group's inverse, and the stretch of its candidates.
    groups: Vec<(Mat, usize, usize)>,
}

/// A candidate: its translation in the units of the places (with the half that rounds), its place in
/// the search's order and what it has so far.
#[derive(Clone, Copy)]
struct Candidate {
    offset: [i32; 3],
    order: u32,
    sum: i64,
}

impl Columns {
    /// `samples` of an atlas with a prior point every `spacing` voxels, clamped at `-clamp`; whole
    /// numbers tell whether the volume holds only such.
    pub fn new(samples: &Samples, spacing: f64, clamp: f64, whole: bool) -> Columns {
        let n = samples.len();
        let padded = n.next_multiple_of(BLOCK).max(BLOCK);
        let scores = |i: usize| {
            let (v, prior) = (f64::from(samples.variance[i]), f64::from(samples.prior[i]));
            let peak = larmorx_core::math::log(prior) - 0.5 * larmorx_core::math::log(v);
            (peak, 0.5 / v)
        };
        let (peaks, falls): (Vec<f64>, Vec<f64>) = (0..n).map(scores).unzip();
        // the finest unit with every score below 2^21 and every block's sum below 2^30 in size
        let largest = peaks.iter().fold(clamp.abs().max(1.0), |m, v| {
            if v.is_finite() { m.max(v.abs()) } else { m }
        });
        let shift = (21.0 - largest.log2().ceil())
            .min(30.0 - (largest * BLOCK as f64).log2().ceil())
            .min(16.0);
        let unit = shift.exp2();
        let mut c = Columns {
            n,
            at: [0, 1, 2].map(|a| {
                let mut v: Vec<f64> = samples.point[a]
                    .iter()
                    .map(|&p| f64::from(p) * spacing)
                    .collect();
                v.resize(padded, v.first().copied().unwrap_or(0.0));
                v
            }),
            mean: samples.mean.clone(),
            peak: peaks.iter().map(|v| (v * unit) as f32).collect(),
            fall: falls.iter().map(|v| (v * unit) as f32).collect(),
            least: (-clamp * unit) as f32,
            shift: shift as i32,
            most: Vec::new(),
            rest: Vec::new(),
            row: (0..n as u32).collect(),
        };
        // (padding scores 0 wherever it lies)
        c.mean.resize(padded, 0.0);
        c.peak.resize(padded, 0.0);
        c.fall.resize(padded, 0.0);
        c.row.resize(padded, u32::MAX);
        c.most = (0..padded)
            .map(|i| {
                let m = c.mean[i];
                if whole {
                    c.score(i, m.floor()).max(c.score(i, m.ceil()))
                } else {
                    c.score(i, m)
                }
            })
            .collect();
        c.sum_rest();
        c
    }

    fn sum_rest(&mut self) {
        let blocks = self.row.len() / BLOCK;
        self.rest = vec![0; blocks + 1];
        for b in (0..blocks).rev() {
            let sum: i64 = self.most[b * BLOCK..(b + 1) * BLOCK]
                .iter()
                .map(|&v| i64::from(v))
                .sum();
            self.rest[b] = self.rest[b + 1] + sum;
        }
    }

    /// One row's score of the value `v`, as a whole number: the kernel's arithmetic.
    #[inline(always)]
    fn score(&self, i: usize, v: f32) -> i32 {
        let d = v - self.mean[i];
        let e = self.peak[i] - self.fall[i] * (d * d);
        let e = if e > self.least { e } else { self.least };
        ((e + MAGIC).to_bits() as i32).wrapping_sub(MAGIC.to_bits() as i32)
    }

    /// The criterion's value of a sum.
    pub fn value(&self, sum: i64) -> f64 {
        sum as f64 / (f64::from(self.shift).exp2() * self.n.max(1) as f64)
    }

    /// The samples in the order of what they lose against their peaks, on average over the
    /// transforms `probes` (input voxels to where the inverse puts a sample), the largest loss first.
    pub fn sorted<V: Voxel>(&self, grid: Grid<'_, V>, probes: &[Mat]) -> Columns {
        let mut lost = vec![0i64; self.row.len()];
        for m in probes {
            for (i, l) in lost.iter_mut().enumerate() {
                if let Some(v) = self.voxel(grid, m, i) {
                    *l += i64::from(self.most[i] - self.score(i, v));
                }
            }
        }
        let mut order: Vec<usize> = (0..self.row.len()).collect();
        // (padding, which never loses, stays at the end)
        order.sort_by_key(|&i| (self.row[i] == u32::MAX, -lost[i], self.row[i]));
        let pick = |v: &[f32]| order.iter().map(|&i| v[i]).collect::<Vec<_>>();
        let mut c = Columns {
            n: self.n,
            at: [0, 1, 2].map(|a| order.iter().map(|&i| self.at[a][i]).collect()),
            mean: pick(&self.mean),
            peak: pick(&self.peak),
            fall: pick(&self.fall),
            least: self.least,
            shift: self.shift,
            most: order.iter().map(|&i| self.most[i]).collect(),
            rest: Vec::new(),
            row: order.iter().map(|&i| self.row[i]).collect(),
        };
        c.sum_rest();
        c
    }

    /// The value at row `i`'s voxel under the inverse transform `m`; none outside.
    fn voxel<V: Voxel>(&self, grid: Grid<'_, V>, m: &Mat, i: usize) -> Option<f32> {
        let mut at = [0usize; 3];
        for (a, r) in m.iter().take(3).enumerate() {
            let v = r[0] * self.at[0][i] + r[1] * self.at[1][i] + r[2] * self.at[2][i] + r[3];
            let v = (v * ONE).round() + f64::from(HALF);
            // (a place just half a voxel below 0 rounds away from 0: outside)
            if !(v > 0.0 && v < grid.extent[a] as f64 * ONE) {
                return None;
            }
            at[a] = (v / ONE) as usize;
        }
        Some(grid.data[grid.at(at[0], at[1], at[2])].into())
    }

    /// The sum over the samples under the inverse transform `m`, those outside the volume counted.
    pub fn sum<V: Voxel>(&self, grid: Grid<'_, V>, m: &Mat) -> i64 {
        let outside = OUTSIDE << self.shift.max(0);
        (0..self.row.len())
            .filter(|&i| self.row[i] != u32::MAX)
            .map(|i| match self.voxel(grid, m, i) {
                Some(v) => i64::from(self.score(i, v)),
                None => outside,
            })
            .sum()
    }

    /// [`Columns::sum`] on threads: whole numbers, so the same for any count of them.
    pub fn sum_threaded<V: Voxel>(&self, grid: Grid<'_, V>, m: &Mat) -> i64 {
        let outside = OUTSIDE << self.shift.max(0);
        (0..self.n)
            .into_par_iter()
            .with_min_len(8192)
            .map(|i| match self.voxel(grid, m, i) {
                Some(v) => i64::from(self.score(i, v)),
                None => outside,
            })
            .sum()
    }

    /// How far below the best sum a candidate may be that FreeSurfer's single precision could still
    /// find the best: the sums of two samples' whole ranges. (A place a few units of the last digit
    /// away falls in another voxel for one sample in some thousands.)
    pub fn margin(&self) -> i64 {
        let range = self
            .most
            .iter()
            .map(|&v| i64::from(v) - i64::from(self.least as i32))
            .max()
            .unwrap_or(0);
        2 * range
    }

    /// Adds to `found` those of `groups`, each moved by each of the translations `moves` (before the
    /// transform), whose sums reach the best sum so far (`best`, which they raise) less `margin`.
    #[allow(clippy::too_many_arguments)]
    pub fn scan<V: Voxel>(
        &self,
        (grid, bricks): (Grid<'_, V>, &Bricks<V>),
        groups: &[Group],
        moves: &[[f64; 3]],
        best: &AtomicI64,
        margin: i64,
        room: &mut Room,
        found: &mut Vec<Best>,
    ) {
        // the most a candidate with a sample outside can have
        let outside = self.rest[0] + (OUTSIDE << self.shift.max(0));
        let mut take = |b: Best| {
            let so_far = best.fetch_max(b.0, Ordering::Relaxed);
            if b.0 >= so_far - margin {
                found.push(b);
            }
        };
        room.alive.clear();
        room.groups.clear();
        for g in groups {
            let m = &g.inverse;
            let range = wide::run(Reach { columns: self, m });
            let start = room.alive.len();
            for (k, t) in moves.iter().enumerate() {
                let order = g.first + k as u32;
                let by = [0, 1, 2].map(|a| -(m[a][0] * t[0] + m[a][1] * t[1] + m[a][2] * t[2]));
                // how far the outermost samples are from the volume's faces, in the places' units; a
                // place on a face to the last units is looked at one by one
                let within = (0..3).fold(f64::INFINITY, |w, a| {
                    let o = by[a] * ONE + f64::from(HALF);
                    let (lo, hi) = (range[a].0 * ONE + o, range[a].1 * ONE + o);
                    w.min(lo).min(grid.extent[a] as f64 * ONE - hi)
                });
                let far = range.iter().any(|r| r.0.abs().max(r.1.abs()) > FAR);
                if within > 4.0 && !far {
                    let offset = by.map(|v| (v * ONE).round() as i32 + HALF);
                    let sum = 0;
                    room.alive.push(Candidate { offset, order, sum });
                } else if (within > -4.0 || far) || best.load(Ordering::Relaxed) - margin <= outside
                {
                    // (one with samples outside is only worth a look while the best has some too)
                    let mut moved = *m;
                    for (row, v) in moved.iter_mut().zip(by) {
                        row[3] += v;
                    }
                    take((self.sum(grid, &moved), order));
                }
            }
            if room.alive.len() > start {
                room.groups.push((*m, start, room.alive.len()));
            }
        }
        if room.groups.is_empty() {
            return;
        }
        wide::run(Scores {
            columns: self,
            bricks,
            room,
            best,
            margin,
        });
        for (_, start, end) in &room.groups {
            for c in &room.alive[*start..*end] {
                take((c.sum, c.order));
            }
        }
    }
}

/// The samples' smallest and largest places on each axis under an inverse transform, in voxels.
struct Reach<'a> {
    columns: &'a Columns,
    m: &'a Mat,
}

impl Kernel for Reach<'_> {
    type Out = [(f64, f64); 3];

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [(f64, f64); 3] {
        let c = self.columns;
        let (x, y, z) = (
            c.at[0].as_chunks::<8>().0,
            c.at[1].as_chunks::<8>().0,
            c.at[2].as_chunks::<8>().0,
        );
        let mut range = [(0.0, 0.0); 3];
        for (range, r) in range.iter_mut().zip(self.m) {
            let (mut lo, mut hi) = ([f64::INFINITY; 8], [f64::NEG_INFINITY; 8]);
            for ((x, y), z) in x.iter().zip(y).zip(z) {
                for k in 0..8 {
                    let v = r[0] * x[k] + r[1] * y[k] + r[2] * z[k] + r[3];
                    lo[k] = if v < lo[k] { v } else { lo[k] };
                    hi[k] = if v > hi[k] { v } else { hi[k] };
                }
            }
            *range = (
                lo.into_iter().fold(f64::INFINITY, f64::min),
                hi.into_iter().fold(f64::NEG_INFINITY, f64::max),
            );
        }
        range
    }
}

/// The candidates' sums, block after block of samples over all the groups: the voxels a block's
/// samples meet under neighbouring transforms are near one another, so they are fetched from the
/// far memory once and stay near for all the candidates. One that cannot reach the best any more
/// leaves its stretch.
struct Scores<'a, V> {
    columns: &'a Columns,
    bricks: &'a Bricks<V>,
    room: &'a mut Room,
    best: &'a AtomicI64,
    margin: i64,
}

/// One block of a column.
#[inline(always)]
fn block<T: Copy>(column: &[T], b: usize) -> [T; BLOCK] {
    column.as_chunks::<BLOCK>().0[b]
}

impl<V: Voxel> Kernel for Scores<'_, V> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        // 1.5 x 2^52: added to a number below 2^31 in size it leaves the nearest whole number in the
        // low bits
        const LOW: f64 = 6_755_399_441_055_744.0;
        let c = self.columns;
        let [w, h] = self.bricks.count;
        let zero = (BLOCK as i32).wrapping_mul(MAGIC.to_bits() as i32);
        let least = c.least;
        let data = &self.bricks.data[..];
        let Room { alive, groups } = self.room;
        for b in 0..c.row.len() / BLOCK {
            let at = [0, 1, 2].map(|a| block(&c.at[a], b));
            let (mean, peak, fall) = (block(&c.mean, b), block(&c.peak, b), block(&c.fall, b));
            let rest = c.rest[b + 1];
            for (m, start, end) in groups.iter_mut() {
                if start == end {
                    continue;
                }
                let mut places = [[0i32; BLOCK]; 3];
                for (o, r) in places.iter_mut().zip(m.iter()) {
                    for k in 0..BLOCK {
                        let v = r[0] * at[0][k] + r[1] * at[1][k] + r[2] * at[2][k] + r[3];
                        o[k] = (v * ONE + LOW).to_bits() as i32;
                    }
                }
                let [x, y, z] = &places;
                let best = self.best.load(Ordering::Relaxed) - self.margin;
                let mut kept = *start;
                for j in *start..*end {
                    let one = alive[j];
                    let [dx, dy, dz] = one.offset;
                    let mut at = [0i32; BLOCK];
                    for k in 0..BLOCK {
                        let (x, y, z) = (x[k] + dx, y[k] + dy, z[k] + dz);
                        let brick =
                            (x >> (PLACE + 2)) + w * ((y >> (PLACE + 2)) + h * (z >> (PLACE + 2)));
                        at[k] = (brick << 6)
                            | (x >> PLACE & 3)
                            | (y >> (PLACE - 2) & 12)
                            | (z >> (PLACE - 4) & 48);
                    }
                    let mut v = [data[0]; BLOCK];
                    for k in 0..BLOCK {
                        v[k] = data[at[k] as usize];
                    }
                    let mut total = [0i32; LANES];
                    for q in 0..BLOCK / LANES {
                        for l in 0..LANES {
                            let k = q * LANES + l;
                            let v: f32 = v[k].into();
                            let d = v - mean[k];
                            let e = peak[k] - fall[k] * (d * d);
                            let e = if e > least { e } else { least };
                            total[l] = total[l].wrapping_add((e + MAGIC).to_bits() as i32);
                        }
                    }
                    let block = total.iter().fold(0i32, |a, &v| a.wrapping_add(v));
                    let sum = one.sum + i64::from(block.wrapping_sub(zero));
                    if sum + rest >= best {
                        alive[kept] = Candidate { sum, ..one };
                        kept += 1;
                    }
                }
                *end = kept;
            }
        }
    }
}
