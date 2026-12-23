// SPDX-License-Identifier: Apache-2.0
//! The reductions of a voxel's frames (`specs/freesurfer-filter.md` §17, `specs/freesurfer-volume.md` §38,
//! §39, `specs/mri_concat.md` §4). Sums are `double`s in the order of the frames, the running sum the
//! first operand unless said.

use std::cmp::Ordering;

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::glibc_qsort::qsort;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::{Environment, Process};

use crate::series::{Arithmetic, Block, Reduction, Room};

/// `sum = sum + v` over the frames.
#[inline(always)]
fn add_up<A: Arithmetic>(block: &Block<'_>, sum: &mut [f64]) {
    for frame in block.frames() {
        for (s, &v) in sum.iter_mut().zip(frame) {
            *s = A::add(*s, A::wide(v));
        }
    }
}

/// `--combine`: the mean of the values above 0; 0 without one.
pub struct Combine;

impl Reduction for Combine {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let [sum, count] = Room::zeros(&mut room.sums, block.n);
        for frame in block.frames() {
            for ((s, c), &v) in sum.iter_mut().zip(count.iter_mut()).zip(frame) {
                let on = v > 0.0;
                *s = if on { A::add(*s, A::wide(v)) } else { *s };
                *c += if on { 1.0 } else { 0.0 };
            }
        }
        for ((o, &s), &c) in out.iter_mut().zip(&*sum).zip(&*count) {
            *o = if c > 0.0 {
                A::narrow(A::div(s, c))
            } else {
                0.0
            };
        }
    }
}

/// `MRIframeBinarize`: 1 where every frame's magnitude is above the least normal `float`.
pub struct Every;

impl Reduction for Every {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        out.fill(1.0);
        for frame in block.frames() {
            for (o, v) in out.iter_mut().zip(frame) {
                *o = if v.abs() > f32::MIN_POSITIVE { *o } else { 0.0 };
            }
        }
    }
}

/// `MRInormalizeFramesMean` and `MRInormalizeFramesFirst`.
pub enum Normalize {
    ByMean,
    ByFirst,
}

impl Reduction for Normalize {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let [by] = Room::zeros(&mut room.sums, block.n);
        match self {
            Normalize::ByMean => {
                add_up::<A>(block, by);
                let frames = block.frames().len() as f64;
                for v in by.iter_mut() {
                    let mean = A::div(*v, frames);
                    *v = if mean.abs() < 0.000001 { 1.0 } else { mean };
                }
            }
            Normalize::ByFirst => {
                for (by, &v) in by.iter_mut().zip(block.values) {
                    *by = A::wide(v);
                }
            }
        }
        for (frame, out) in block.frames().zip(out.chunks_exact_mut(block.n)) {
            for ((o, &v), &by) in out.iter_mut().zip(frame).zip(&*by) {
                *o = A::narrow(A::div(A::wide(v), by));
            }
        }
    }
}

/// `fMRImatrixMultiply`: a frame for each row of the matrix, in single precision.
pub struct Product<'a>(pub &'a Matrix);

impl Reduction for Product<'_> {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        out.fill(0.0);
        for (row, out) in (1..).zip(out.chunks_exact_mut(block.n)) {
            for (column, frame) in (1..).zip(block.frames()) {
                let by = self.0.at(row, column);
                for (o, &v) in out.iter_mut().zip(frame) {
                    *o = A::add32(A::mul32(v, by), *o);
                }
            }
        }
    }
}

/// `--paired-*`: what is made of two frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pair {
    Mean,
    Sum,
    Difference,
    /// Over the pair's mean, the first or the second.
    ByMean,
    ByFirst,
    BySecond,
}

pub struct Pairs(pub Pair);

impl Reduction for Pairs {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let pairs = block.values.chunks_exact(2 * block.n);
        for (pair, out) in pairs.zip(out.chunks_exact_mut(block.n)) {
            let (first, second) = pair.split_at(block.n);
            let both = first.iter().zip(second);
            for (o, (&a, &b)) in out.iter_mut().zip(both) {
                let (a, b) = (A::wide(a), A::wide(b));
                let over = |by: f64| {
                    if by == 0.0 {
                        0.0
                    } else {
                        A::div(A::sub(a, b), by)
                    }
                };
                *o = A::narrow(match self.0 {
                    Pair::Mean => A::div(A::add(a, b), 2.0),
                    Pair::Sum => A::add(a, b),
                    Pair::Difference => A::sub(a, b),
                    Pair::ByMean => over(A::div(A::add(a, b), 2.0)),
                    Pair::ByFirst => over(a),
                    Pair::BySecond => over(b),
                });
            }
        }
    }
}

/// `MRIframeSum`, and `MRIframeMean`: over so many.
pub struct Sum {
    pub over: Option<f64>,
}

impl Reduction for Sum {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let [sum] = Room::zeros(&mut room.sums, block.n);
        add_up::<A>(block, sum);
        for (o, &s) in out.iter_mut().zip(&*sum) {
            *o = A::narrow(self.over.map_or(s, |n| A::div(s, n)));
        }
    }
}

/// `MRIframeMedian`.
pub struct Median;

impl Reduction for Median {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let p = room
            .process
            .get_or_insert_with(|| Process::silent(Environment::new(), UpstreamDefects::Fix));
        let list = &mut room.floats;
        for (k, o) in out.iter_mut().enumerate() {
            list.clear();
            list.extend(block.frames().map(|f| f[k]));
            *o = p.median(list);
        }
    }
}

/// `fMRIcovariance` of the frames `lag` apart, over `over`: with their mean (a `float`) taken off, or not.
#[inline(always)]
fn covariance<A: Arithmetic>(
    block: &Block<'_>,
    (lag, over): (usize, f64),
    mean: Option<&[f64]>,
    sum: &mut [f64],
) {
    sum.fill(0.0);
    for (earlier, later) in block.frames().zip(block.frames().skip(lag)) {
        let pairs = earlier.iter().zip(later);
        match mean {
            Some(mean) => {
                for ((s, (&a, &b)), &m) in sum.iter_mut().zip(pairs).zip(mean) {
                    let product = A::mul(A::sub(A::wide(b), m), A::sub(A::wide(a), m));
                    *s = A::add(*s, product);
                }
            }
            None => {
                for (s, (&a, &b)) in sum.iter_mut().zip(pairs) {
                    let product = A::mul(A::sub(A::wide(b), 0.0), A::sub(A::wide(a), 0.0));
                    *s = A::add(*s, product);
                }
            }
        }
    }
    for s in sum.iter_mut() {
        *s = A::wide(A::narrow(A::div(*s, over)));
    }
}

/// `MRIframeMean`'s `float`s.
#[inline(always)]
fn means<A: Arithmetic>(block: &Block<'_>, mean: &mut [f64]) {
    add_up::<A>(block, mean);
    let frames = block.frames().len() as f64;
    for m in mean.iter_mut() {
        *m = A::wide(A::narrow(A::div(*m, frames)));
    }
}

/// `--var` and `--std`: the covariance at lag 0, and its root.
pub struct Variance {
    pub over: f64,
    pub root: bool,
}

impl Reduction for Variance {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let [mean, sum] = Room::zeros(&mut room.sums, block.n);
        means::<A>(block, mean);
        covariance::<A>(block, (0, self.over), Some(mean), sum);
        for (o, &v) in out.iter_mut().zip(&*sum) {
            *o = A::narrow(if self.root { A::sqrt(v.abs()) } else { v });
        }
    }
}

/// `fMRItemporalAR1`: the covariance at lag 1 over that at lag 0, 0 where that is 0 (FS-563; with
/// `reproduce` what the division gives).
pub struct Autocorrelation {
    pub remove_mean: bool,
    pub over: [f64; 2],
    pub reproduce: bool,
}

impl Reduction for Autocorrelation {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let [mean, zero, one] = Room::zeros(&mut room.sums, block.n);
        if self.remove_mean {
            means::<A>(block, mean);
        }
        let mean = self.remove_mean.then_some(&*mean);
        covariance::<A>(block, (0, self.over[0]), mean, zero);
        covariance::<A>(block, (1, self.over[1]), mean, one);
        for ((o, &a), &b) in out.iter_mut().zip(&*one).zip(&*zero) {
            *o = if b == 0.0 && !self.reproduce {
                0.0
            } else {
                A::narrow(A::div(a, b))
            };
        }
    }
}

/// `MRIframeNorm`: each frame less the mean, over the root of the sum of its squares.
pub struct NormalizeSeries {
    pub over: f64,
}

impl Reduction for NormalizeSeries {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let [mean, var] = Room::zeros(&mut room.sums, block.n);
        means::<A>(block, mean);
        covariance::<A>(block, (0, self.over), Some(mean), var);
        let frames = (block.frames().len() as i32 - 1) as f32;
        for v in var.iter_mut() {
            let root = A::sqrt32(A::mul32(A::narrow(*v), frames));
            *v = A::add(f64::MIN_POSITIVE, A::wide(root));
        }
        for (frame, out) in block.frames().zip(out.chunks_exact_mut(block.n)) {
            for (((o, &v), &m), &by) in out.iter_mut().zip(frame).zip(&*mean).zip(&*var) {
                *o = A::narrow(A::div(A::sub(A::wide(v), m), by));
            }
        }
    }
}

/// `MRIvolMax` and `MRIvolMin`: a later frame only where it is strictly larger (smaller).
pub struct Extreme {
    pub largest: bool,
}

impl Reduction for Extreme {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        out.copy_from_slice(&block.values[..block.n]);
        for frame in block.frames().skip(1) {
            for (o, &v) in out.iter_mut().zip(frame) {
                let better = if self.largest { v > *o } else { v < *o };
                *o = if better { v } else { *o };
            }
        }
        for o in out.iter_mut() {
            *o = A::narrow(A::wide(*o));
        }
    }
}

/// `MRIvolMaxIndex` from 1: the first frame of the largest value; `prune`: 0 where no frame has a value.
pub struct MaxIndex {
    pub prune: bool,
}

impl Reduction for MaxIndex {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let best = &mut room.floats;
        best.clear();
        best.extend_from_slice(&block.values[..block.n]);
        out.fill(1.0);
        for (k, frame) in (2..).zip(block.frames().skip(1)) {
            for ((o, best), &v) in out.iter_mut().zip(best.iter_mut()).zip(frame) {
                (*o, *best) = if v > *best {
                    (k as f32, v)
                } else {
                    (*o, *best)
                };
            }
        }
        if self.prune {
            for (k, o) in out.iter_mut().enumerate() {
                // (a NaN is no value either)
                if !block.frames().any(|f| f[k].abs() > 0.0) {
                    *o = 0.0;
                }
            }
        }
    }
}

/// `--max-index-add`: a number added to every value that is not 0.
pub struct AddToIndex(pub i32);

impl Reduction for AddToIndex {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        for (o, &v) in out.iter_mut().zip(block.values) {
            let whole = if v.abs() < 2_147_483_648.0 {
                v as i32
            } else {
                i32::MIN
            };
            *o = if v == 0.0 {
                v
            } else {
                whole.wrapping_add(self.0) as f32
            };
        }
    }
}

/// `MRIconjunct`: the value of the least magnitude, 0 as -0.
pub struct Conjunction;

impl Reduction for Conjunction {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        out.copy_from_slice(&block.values[..block.n]);
        for frame in block.frames() {
            for (o, &v) in out.iter_mut().zip(frame) {
                *o = if v.abs() < o.abs() { v } else { *o };
            }
        }
        for o in out.iter_mut() {
            let sign = if *o > 0.0 { 1.0 } else { -1.0 };
            *o = A::mul32(o.abs(), sign);
        }
    }
}

/// The voxels that a mask takes, where there is one: those not below 0.5.
pub type Taken<'a> = Option<&'a [bool]>;

#[inline(always)]
fn takes(mask: Taken<'_>, k: usize) -> bool {
    mask.is_none_or(|m| m[k])
}

/// A voxel's frames sorted as FreeSurfer sorts them.
fn sorted<'a>(list: &'a mut Vec<f32>, block: &Block<'_>, k: usize) -> &'a [f32] {
    list.clear();
    list.extend(block.frames().map(|f| f[k]));
    let order = |a: &f32, b: &f32| a.partial_cmp(b).unwrap_or(Ordering::Equal);
    if list.iter().any(|v| v.is_nan()) {
        qsort(list, order);
    } else {
        list.sort_by(order);
    }
    list
}

/// `MRIsort`; the voxels outside the mask as `outside` says.
pub struct Sort<'a> {
    pub mask: Taken<'a>,
    /// They stay as they are, instead of 0.
    pub keep: bool,
}

impl Reduction for Sort<'_> {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        if self.keep {
            out.copy_from_slice(block.values);
        } else {
            out.fill(0.0);
        }
        for k in (0..block.n).filter(|k| takes(self.mask, block.first + k)) {
            for (f, &v) in sorted(&mut room.floats, block, k).iter().enumerate() {
                out[f * block.n + k] = A::narrow(A::wide(v));
            }
        }
    }
}

/// `MRIvote`: the first of the most frequent values and its share of the frames; `exclude` leaves zeros
/// out (FS-480: with `last` the last run counts even of zeros).
pub struct Vote<'a> {
    pub mask: Taken<'a>,
    pub exclude: bool,
    pub last: bool,
    /// Set where a last run of zeros is met.
    pub met: &'a std::sync::atomic::AtomicBool,
}

impl Reduction for Vote<'_> {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        out.fill(0.0);
        let frames = block.frames().len();
        for k in (0..block.n).filter(|k| takes(self.mask, block.first + k)) {
            let values = sorted(&mut room.floats, block, k);
            let (mut best, mut most) = (0.0f32, 0);
            let mut left = values;
            while let Some(&value) = left.first() {
                let more = left.windows(2).take_while(|w| w[1] == w[0]).count();
                left = &left[more + 1..];
                if more < most {
                    continue;
                }
                let zero = self.exclude && value == 0.0;
                if zero && left.is_empty() {
                    self.met.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                if !zero || left.is_empty() && self.last {
                    (best, most) = (value, more + 1);
                }
            }
            out[k] = A::narrow(A::wide(best));
            out[block.n + k] = A::narrow(A::div(most as f64, frames as f64));
        }
    }
}

/// `--first-non-zero`: the first value that is not 0 (a NaN is not).
pub struct FirstNonZero<'a>(pub Taken<'a>);

impl Reduction for FirstNonZero<'_> {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        out.fill(0.0);
        for frame in block.frames() {
            for (o, &v) in out.iter_mut().zip(frame) {
                *o = if *o == 0.0 && v != 0.0 { v } else { *o };
            }
        }
        for (k, o) in out.iter_mut().enumerate() {
            if !takes(self.0, block.first + k) {
                *o = 0.0;
            }
        }
    }
}

/// `--mul` and `--add`.
pub struct Scale {
    pub by: f64,
    pub add: bool,
}

impl Reduction for Scale {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        for (o, &v) in out.iter_mut().zip(block.values) {
            let v = A::wide(v);
            *o = A::narrow(if self.add {
                A::add(v, self.by)
            } else {
                A::mul(v, self.by)
            });
        }
    }
}

/// `--cumsum`: each frame the sum of those up to it.
pub struct Cumulate<'a>(pub Taken<'a>);

impl Reduction for Cumulate<'_> {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        let [sum] = Room::zeros(&mut room.sums, block.n);
        for (frame, out) in block.frames().zip(out.chunks_exact_mut(block.n)) {
            for ((o, &v), s) in out.iter_mut().zip(frame).zip(sum.iter_mut()) {
                *s = A::add(A::wide(v), *s);
                *o = A::narrow(*s);
            }
        }
        if let Some(mask) = self.0 {
            for (frame, out) in block.frames().zip(out.chunks_exact_mut(block.n)) {
                for (k, (o, &v)) in out.iter_mut().zip(frame).enumerate() {
                    *o = if mask[block.first + k] { *o } else { v };
                }
            }
        }
    }
}

/// `MRImask`: 0 in every frame where the mask is 0.
pub struct Cut<'a>(pub &'a [bool]);

impl Reduction for Cut<'_> {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        for (frame, out) in block.frames().zip(out.chunks_exact_mut(block.n)) {
            for (k, (o, &v)) in out.iter_mut().zip(frame).enumerate() {
                *o = if self.0[block.first + k] { v } else { 0.0 };
            }
        }
    }
}

/// `MRIrms` into a volume of `float`s, which hold its running sum.
pub struct RootMeanSquare;

impl Reduction for RootMeanSquare {
    #[inline(always)]
    fn run<A: Arithmetic>(&self, _: &mut Room, block: &Block<'_>, out: &mut [f32]) {
        out.fill(0.0);
        let frames = block.frames().len();
        for (f, frame) in block.frames().enumerate() {
            let last = f + 1 == frames;
            for (o, &v) in out.iter_mut().zip(frame) {
                let v = A::wide(v);
                let (square, before) = (A::mul(v, v), A::wide(*o));
                *o = A::narrow(if last {
                    A::sqrt(A::div(A::add(before, square), frames as f64))
                } else {
                    A::add(square, before)
                });
            }
        }
    }
}
