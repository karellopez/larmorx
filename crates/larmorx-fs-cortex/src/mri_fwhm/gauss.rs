// SPDX-License-Identifier: Apache-2.0
//! The Gaussian smoothing of a frame (`specs/freesurfer-filter.md` §10), with a second Gaussian mixed in where one is asked for.
//!
//! FreeSurfer multiplies every line of voxels by a matrix; here one row of it moves along the line, only as far as its weights are not 0,
//! and the sums of sixty-four voxels run side by side: along the rows, then down the slice, then (a few rows of every slice at a time)
//! from slice to slice, each voxel's terms in FreeSurfer's order. A frame that holds infinities or numbers near the largest is taken
//! term by term, the terms of weight 0 among them.

use larmorx_core::wide::{self, Kernel};
use larmorx_core::x87::F80;
use larmorx_fs_core::sse::{add32, mul32, mul64};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;

use super::grid::{Number, change, get};
use super::options::{Mixed, per_deviation};

/// The rows of a slice that the pass from slice to slice takes together.
const ROWS: usize = 8;
/// Values below this in size cannot overflow a weighted sum.
pub(super) const LARGE: f32 = 1e30;

/// The weights along an axis: `weights[i]` is that of the voxel `i - reach` away.
struct Row {
    weights: Vec<f32>,
    reach: usize,
}

pub(super) struct Gauss {
    axes: [Option<Row>; 3],
    /// The sum of the kernel's weights.
    scale: F80,
    /// Whether every weight is a number.
    pub regular: bool,
}

/// `out[x] = Σ_i from[i stride + x] weights[i]`, each sum from +0 in the weights' order. `from` holds [`VECTOR`] values more than the sums
/// need.
struct Sums<'a> {
    from: &'a [Number],
    stride: usize,
    weights: &'a [f32],
    out: &'a mut [Number],
}

/// The most sums that run side by side; the last ones of a row run with as many beyond its end as fill a vector.
const TILE: usize = 64;
const VECTOR: usize = 16;

impl Kernel for Sums<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        #[inline(always)]
        fn tile<const N: usize>(
            from: &[Number],
            stride: usize,
            weights: &[f32],
            out: &mut [Number],
        ) {
            let mut t = [0f32; N];
            for (i, &w) in weights.iter().enumerate() {
                let r = &from[i * stride..][..N];
                for x in 0..N {
                    t[x] += get(&r[x]) * w;
                }
            }
            for (o, t) in out.iter_mut().zip(&t) {
                *o = t.to_le_bytes();
            }
        }
        let Sums {
            from,
            stride,
            weights,
            out,
        } = self;
        for (c, o) in out.chunks_mut(TILE).enumerate() {
            let from = &from[c * TILE..];
            match o.len().div_ceil(VECTOR) {
                1 => tile::<16>(from, stride, weights, o),
                2 => tile::<32>(from, stride, weights, o),
                3 => tile::<48>(from, stride, weights, o),
                _ => tile::<64>(from, stride, weights, o),
            }
        }
    }
}

/// Every value over the kernel's sum: the quotient of extended precision, rounded once.
struct Quotients<'a> {
    values: &'a mut [Number],
    scale: F80,
}

fn quotient(v: f32, scale: F80) -> f32 {
    (F80::from_f64(f64::from(v)) / scale).to_f32()
}

impl Kernel for Quotients<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        // a quotient in `double` is within a few of its last places of the exact one: both round to one `float` unless the middle of two
        // `float`s lies between, and then it is made again
        const NEAR: f64 = 1.0 / (1u64 << 49) as f64;
        let by = self.scale.to_f64();
        for t in self.values.chunks_mut(32) {
            let mut same = true;
            let mut out = [0f32; 32];
            for (o, v) in out.iter_mut().zip(t.iter()) {
                let q = f64::from(get(v)) / by;
                let (a, b) = ((q * (1.0 - NEAR)) as f32, (q * (1.0 + NEAR)) as f32);
                *o = a;
                same &= a.to_bits() == b.to_bits() && (a == 0.0) == (q == 0.0) && !q.is_nan();
            }
            if same {
                for (v, o) in t.iter_mut().zip(&out) {
                    *v = o.to_le_bytes();
                }
            } else {
                change(t, |v| quotient(v, self.scale));
            }
        }
    }
}

impl Gauss {
    /// The smoothing of a grid of `n` voxels of a size by a standard deviation (mm) along each axis (0: not along it).
    pub fn new(
        p: &mut Process,
        n: [usize; 3],
        sizes: [f32; 3],
        deviations: [f64; 3],
        mixed: &[Option<Mixed>; 3],
    ) -> Result<Gauss, Stop> {
        let mut axes: [Option<Row>; 3] = Default::default();
        // (the kernel's sum is taken over each matrix's middle row)
        let mut middle: [Vec<f32>; 3] = std::array::from_fn(|_| vec![1.0]);
        let mut regular = true;
        for k in 0..3 {
            let asked = deviations[k] > 0.0;
            if !asked || n[k] == 0 {
                continue;
            }
            let count = n[k] as i32;
            let std = (deviations[k] / f64::from(sizes[k])) as f32;
            let matrix = match mixed[k].filter(|m| m.first != 1.0) {
                None => p.gaussian_matrix(count, std, 1, None)?,
                Some(m) => {
                    // (the second width is kept in single precision)
                    let width = f64::from(m.fwhm as f32);
                    let other = (width / per_deviation()) as f32 / sizes[k];
                    p.gaussian_matrix2(count, std, other, m.first as f32, 1, None)?
                }
            };
            let matrix = matrix.new_object().ok_or(Stop::Exit(1))?;
            let own: Vec<f32> = (1..=count).map(|c| matrix.at(1, c)).collect();
            let finite = own.iter().all(|w| w.is_finite());
            regular &= finite;
            let reach = match own.iter().rposition(|&w| w != 0.0) {
                Some(far) if finite => far,
                _ => n[k] - 1,
            };
            if n[k] > 1 {
                let row = n[k] / 2 - 1;
                middle[k] = (0..n[k]).map(|c| own[c.abs_diff(row)]).collect();
            }
            axes[k] = Some(Row {
                weights: (0..=2 * reach).map(|i| own[i.abs_diff(reach)]).collect(),
                reach,
            });
        }
        let mut scale = F80::from_f64(0.0);
        for &a in &middle[0] {
            for &b in &middle[1] {
                let ab = mul64(f64::from(a), f64::from(b));
                if ab == 0.0 {
                    continue;
                }
                for &c in &middle[2] {
                    let abc = mul64(ab, f64::from(c));
                    if abc != 0.0 {
                        scale += F80::from_f64(abc);
                    }
                }
            }
        }
        Ok(Gauss {
            axes,
            scale,
            regular: regular && scale.is_finite(),
        })
    }

    /// Smooths `v`, a box of `n` voxels of the grid (0 outside it). `odd`: a value may be infinite, no number or near the largest.
    pub fn smooth(&self, v: &mut [Number], n: [usize; 3], odd: bool, threads: usize) {
        let [w, h, d] = n;
        if v.is_empty() {
            return;
        }
        if odd || !self.regular {
            for (k, row) in self.axes.iter().enumerate() {
                if let Some(row) = row {
                    row.term_by_term(v, n, k);
                }
            }
            change(v, |v| quotient(v, self.scale));
            return;
        }
        let [along, down, across] = &self.axes;
        let scaled = |values: &mut [Number]| {
            wide::run(Quotients {
                values,
                scale: self.scale,
            });
        };
        each(threads, v.chunks_mut(w * h).collect(), |slice| {
            if let Some(row) = along {
                row.along(slice, w);
            }
            if let Some(row) = down {
                row.down(slice, [w, h]);
            }
            if across.is_none() {
                scaled(slice);
            }
        });
        let Some(row) = across else {
            return;
        };
        let mut tiles: Vec<Vec<&mut [Number]>> = (0..h.div_ceil(ROWS))
            .map(|_| Vec::with_capacity(d))
            .collect();
        for slice in v.chunks_mut(w * h) {
            for (t, rows) in tiles.iter_mut().zip(slice.chunks_mut(ROWS * w)) {
                t.push(rows);
            }
        }
        each(threads, tiles, |mut tile| {
            // (a few rows of every slice, one after the other)
            let size = tile[0].len();
            let mut before = Vec::with_capacity(size * d + VECTOR);
            for rows in &tile {
                before.extend_from_slice(rows);
            }
            before.resize(size * d + VECTOR, [0; 4]);
            for (z, out) in tile.iter_mut().enumerate() {
                let (first, weights) = row.span(z, d);
                wide::run(Sums {
                    from: &before[first * size..],
                    stride: size,
                    weights,
                    out,
                });
                scaled(out);
            }
        });
    }
}

impl Row {
    /// The voxels of an axis of `n` that voxel `at`'s sum takes: the first, and the weights from it on.
    fn span(&self, at: usize, n: usize) -> (usize, &[f32]) {
        let from = at.saturating_sub(self.reach);
        let to = (at + self.reach + 1).min(n);
        let first = self.reach + from - at;
        (from, &self.weights[first..first + (to - from)])
    }

    fn along(&self, slice: &mut [Number], w: usize) {
        let mut wider = vec![[0u8; 4]; w + 2 * self.reach + VECTOR];
        for row in slice.chunks_mut(w) {
            wider[self.reach..self.reach + w].copy_from_slice(row);
            wide::run(Sums {
                from: &wider,
                stride: 1,
                weights: &self.weights,
                out: row,
            });
        }
    }

    fn down(&self, slice: &mut [Number], [w, h]: [usize; 2]) {
        let mut before = Vec::with_capacity(slice.len() + VECTOR);
        before.extend_from_slice(slice);
        before.resize(slice.len() + VECTOR, [0; 4]);
        for (y, out) in slice.chunks_mut(w).enumerate() {
            let (first, weights) = self.span(y, h);
            wide::run(Sums {
                from: &before[first * w..],
                stride: w,
                weights,
                out,
            });
        }
    }

    /// Every line along axis `k` as FreeSurfer takes it: each voxel's sum over the whole line.
    fn term_by_term(&self, v: &mut [Number], n: [usize; 3], k: usize) {
        let step = [1, n[0], n[0] * n[1]][k];
        let weight = |far: usize| {
            self.weights
                .get(self.reach + far)
                .copied()
                .unwrap_or_default()
        };
        let mut line = vec![0f32; n[k]];
        for first in (0..v.len()).filter(|i| (i / step).is_multiple_of(n[k])) {
            for (c, x) in line.iter_mut().enumerate() {
                *x = get(&v[first + c * step]);
            }
            for at in 0..n[k] {
                let terms = line.iter().enumerate();
                let sum = terms.fold(0f32, |sum, (c, &x)| {
                    let term = mul32(x, weight(c.abs_diff(at)));
                    // (of two that are no numbers the sum keeps the first: FreeSurfer's product takes four terms at a time)
                    match c % 4 {
                        1 | 2 if c / 4 < n[k] / 4 => add32(term, sum),
                        _ => add32(sum, term),
                    }
                });
                v[first + at * step] = sum.to_le_bytes();
            }
        }
    }
}
