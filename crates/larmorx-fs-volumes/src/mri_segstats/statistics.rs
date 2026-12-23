// SPDX-License-Identifier: Apache-2.0
//! The statistics of an input within each label (`specs/mri_segstats.md` §3.8, §5): one pass over the
//! volume for all labels.
//!
//! FreeSurfer's sums are `double`s added in the order columns, rows, slices. Of a volume of bytes every
//! such sum is exact, so the voxels are counted by label and value in any order, on threads; of the other
//! types they are added in FreeSurfer's order, sixteen columns at a time.

use std::cmp::Ordering;

use larmorx_core::glibc_qsort::qsort;
use larmorx_fs_core::sse::{
    add32, add64, div32, div64, mul32, mul64, narrow, sqrt64, sub32, sub64, widen,
};
use rayon::prelude::*;

use crate::segmentation::{COLUMNS, Code, Segmentation, Work, parallel, turned};
use crate::voxels::Reading;

/// What a label's values give.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sums {
    count: u64,
    min: f32,
    max: f32,
    sum: f64,
    squares: f64,
}

/// The five statistics of the summary.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Statistics {
    pub min: f32,
    pub max: f32,
    pub range: f32,
    pub mean: f32,
    pub std: f32,
}

impl Statistics {
    /// `mean / std`.
    pub fn snr(&self) -> f32 {
        div32(self.mean, self.std)
    }
}

impl Sums {
    #[inline(always)]
    fn add(&mut self, v: f32) {
        if self.count == 0 {
            (self.min, self.max) = (v, v);
        }
        self.count += 1;
        self.min = if self.min > v { v } else { self.min };
        self.max = if self.max < v { v } else { self.max };
        let wide = f64::from(v);
        self.sum += wide;
        self.squares += wide * wide;
    }

    /// [`Sums::add`] of any value: which of two NaNs a sum keeps.
    fn add_odd(&mut self, v: f32) {
        let (sum, squares, wide) = (self.sum, self.squares, widen(v));
        self.add(v);
        self.sum = add64(sum, wide);
        self.squares = add64(mul64(wide, wide), squares);
    }

    /// `MRIsegStats`' five values (`specs/freesurfer-volume.md` §48).
    pub fn statistics(&self) -> Statistics {
        let mean = if self.count > 0 {
            narrow(div64(self.sum, self.count as f64))
        } else {
            0.0
        };
        self.with_mean(mean)
    }

    /// `MRIsegStatsRobust`'s: the mean without a test for no value (§56).
    fn with_mean(&self, mean: f32) -> Statistics {
        let std = if self.count > 1 {
            let a = widen(mul32(mul32(self.count as f32, mean), mean));
            let b = mul64(widen(add32(mean, mean)), self.sum);
            let above = add64(sub64(a, b), self.squares);
            narrow(sqrt64(div64(above, (self.count - 1) as f64)))
        } else {
            0.0
        };
        Statistics {
            min: self.min,
            max: self.max,
            range: sub32(self.max, self.min),
            mean,
            std,
        }
    }

    /// `MRIsegFrameAvg`'s mean of a frame, in `double`.
    pub fn average(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            div64(self.sum, self.count as f64)
        }
    }
}

/// The sums of `values` within the labels whose codes are `wanted`.
pub struct OfFrame<'a> {
    pub values: &'a Reading<'a>,
    pub wanted: &'a [bool],
    pub threads: usize,
}

impl Work for OfFrame<'_> {
    type Out = Vec<Sums>;

    fn run<C: Code>(self, seg: &Segmentation) -> Vec<Sums> {
        if let Some(bytes) = self.values.bytes() {
            return self.of_bytes::<C>(seg, bytes);
        }
        let mut sums = vec![Sums::default(); self.wanted.len()];
        self.in_order::<C>(seg, |code, v| sums[code].add(v));
        // (values that are not finite are rare: then all again, by the processor's rules for them)
        if sums
            .iter()
            .any(|s| !s.squares.is_finite() || s.min.is_nan() || s.max.is_nan())
        {
            sums.fill(Sums::default());
            self.in_order::<C>(seg, |code, v| sums[code].add_odd(v));
        }
        sums
    }
}

impl OfFrame<'_> {
    /// Counts of each value of each label, then their sums.
    fn of_bytes<C: Code>(&self, seg: &Segmentation, bytes: &[u8]) -> Vec<Sums> {
        const PIECE: usize = 1 << 16;
        let codes = self.wanted.len();
        let count = |start: usize, part: &[u8], n: &mut [u32]| {
            let mut code = [C::default(); 64];
            for (k, values) in part.chunks(64).enumerate() {
                let code = &mut code[..values.len()];
                seg.read(start + 64 * k, code);
                if !self.wanted[code[0].index()] && all_same(code) {
                    continue;
                }
                for (c, &v) in code.iter().zip(values) {
                    n[c.index() * 256 + usize::from(v)] += 1;
                }
            }
        };
        let join = |mut a: Vec<u32>, b: Vec<u32>| {
            a.iter_mut().zip(b).for_each(|(a, b)| *a += b);
            a
        };
        let none = || vec![0u32; codes * 256];
        // (a table for each of a few thousand labels is long to join: then on one thread)
        let counts = if self.threads > 1 && codes <= 1024 {
            parallel(self.threads, || {
                let each = bytes.len().div_ceil(self.threads).next_multiple_of(PIECE);
                let parts = bytes.par_chunks(each).enumerate().map(|(k, part)| {
                    let mut n = none();
                    count(k * each, part, &mut n);
                    n
                });
                parts.reduce(none, join)
            })
        } else {
            let mut n = none();
            count(0, bytes, &mut n);
            n
        };
        let tables = counts.chunks(256).zip(self.wanted);
        tables
            .map(|(n, &wanted)| {
                if wanted {
                    of_counts(n)
                } else {
                    Sums::default()
                }
            })
            .collect()
    }

    /// The wanted voxels' codes and values in FreeSurfer's order.
    fn in_order<C: Code>(&self, seg: &Segmentation, mut each: impl FnMut(usize, f32)) {
        let Some(part) = seg.bounds(self.wanted, self.threads) else {
            return;
        };
        let [columns, rows, slices] = part.map(|[from, to]| to - from);
        let mut codes = vec![C::default(); COLUMNS * rows * slices];
        let mut values = vec![0f32; COLUMNS * rows * slices];
        for x in (0..columns).step_by(COLUMNS) {
            let few = (part[0][0] + x, COLUMNS.min(columns - x));
            turned(seg.size, part, few, &mut codes, |k, row| seg.read(k, row));
            let read = |k: usize, row: &mut [f32]| self.values.read(k, row);
            turned(seg.size, part, few, &mut values, read);
            let runs = codes[..few.1 * rows * slices].chunks(slices);
            for (codes, values) in runs.zip(values.chunks(slices)) {
                if !self.wanted[codes[0].index()] && all_same(codes) {
                    continue;
                }
                for (c, &v) in codes.iter().zip(values) {
                    if self.wanted[c.index()] {
                        each(c.index(), v);
                    }
                }
            }
        }
    }
}

/// Whether every code is the first one.
#[inline(always)]
pub fn all_same<C: Code>(codes: &[C]) -> bool {
    codes.iter().fold(true, |all, c| all & (*c == codes[0]))
}

/// The sums of values of bytes, from how often each is there.
fn of_counts(n: &[u32]) -> Sums {
    let mut s = Sums::default();
    let (mut sum, mut squares) = (0u64, 0u64);
    for (v, &n) in (0u64..).zip(n).filter(|(_, n)| **n > 0) {
        if s.count == 0 {
            s.min = v as f32;
        }
        s.max = v as f32;
        s.count += u64::from(n);
        sum += v * u64::from(n);
        squares += v * v * u64::from(n);
    }
    (s.sum, s.squares) = (sum as f64, squares as f64);
    s
}

/// `MRIsegStatsRobust` within every wanted label: the values between the `percent`th and the
/// `100 - percent`th of a hundred, by their order.
pub struct Robust<'a> {
    pub of: OfFrame<'a>,
    pub percent: f32,
}

impl Work for Robust<'_> {
    type Out = Vec<Statistics>;

    fn run<C: Code>(self, seg: &Segmentation) -> Vec<Statistics> {
        let mut values = vec![Vec::new(); self.of.wanted.len()];
        self.of.in_order::<C>(seg, |code, v| values[code].push(v));
        parallel(self.of.threads, || {
            let of = |v: Vec<f32>| robust(v, self.percent);
            values.into_par_iter().map(of).collect()
        })
    }
}

fn robust(mut values: Vec<f32>, percent: f32) -> Statistics {
    let n = values.len() as f32;
    if values.is_empty() {
        return Statistics::default();
    }
    let order = |a: &f32, b: &f32| a.partial_cmp(b).unwrap_or(Ordering::Equal);
    if values.iter().any(|v| v.is_nan()) {
        // (a NaN equals every number: the order is that of the C library's merges)
        qsort(&mut values, order);
    } else {
        values.sort_by(order);
    }
    let bound = |share: f32| div64(widen(mul32(share, n)), 100.0);
    let (low, high) = (bound(percent), bound(sub32(100.0, percent)));
    let mut kept = Sums::default();
    for (k, &v) in values.iter().enumerate() {
        // (a bound that is no number leaves every value)
        if !((k as f64) < low || (k as f64) > high) {
            kept.add_odd(v);
        }
    }
    let mean = narrow(div64(kept.sum, kept.count as f64));
    kept.with_mean(mean)
}
