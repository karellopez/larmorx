// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Cubic B-splines through a volume's voxels (`VolumeSpline`, `CubicSpline`): beyond its edges a
//! volume goes on with its last value.

use rayon::prelude::*;

use crate::maths::Vec3;

/// A B-spline at a neighbour's centre and at its own.
const BESIDE: f32 = 1.0 / 6.0;
const CENTRE: f32 = 2.0 / 3.0;
/// How many rows along the first axis are worked on together.
const ROWS: usize = 16;

/// The coefficients of a volume's splines.
#[derive(Clone, Debug)]
pub(crate) struct Spline {
    dims: [usize; 3],
    coefficients: Vec<f32>,
}

/// What the elimination along an axis takes, by place.
struct Factors {
    divisors: Vec<f32>,
    back: Vec<f32>,
}

impl Factors {
    fn new(n: usize) -> Factors {
        let mut back = vec![BESIDE / (CENTRE + BESIDE)];
        let mut divisors = vec![CENTRE + BESIDE];
        for i in 1..n {
            let last = back[i - 1];
            divisors.push(if i + 1 < n {
                CENTRE - BESIDE * last
            } else {
                CENTRE + BESIDE - BESIDE * last
            });
            back.push(BESIDE / (CENTRE - BESIDE * last));
        }
        Factors { divisors, back }
    }

    /// Solves many lines at once: `lines` holds their first values, then their second ones, ...
    /// (`deconvolve`).
    fn solve(&self, lines: &mut [f32], wide: usize) {
        for v in &mut lines[..wide] {
            *v /= self.divisors[0];
        }
        for (i, &divisor) in self.divisors.iter().enumerate().skip(1) {
            let (before, here) = lines[(i - 1) * wide..(i + 1) * wide].split_at_mut(wide);
            for (v, b) in here.iter_mut().zip(before) {
                *v = (*v - BESIDE * *b) / divisor;
            }
        }
        for i in (0..self.back.len() - 1).rev() {
            let (here, after) = lines[i * wide..(i + 2) * wide].split_at_mut(wide);
            for (v, a) in here.iter_mut().zip(after) {
                *v -= self.back[i] * *a;
            }
        }
    }
}

impl Spline {
    /// The splines of a volume of at least two voxels along each axis; what is no number counts
    /// as 0.
    pub fn new(frame: &[f32], dims: [usize; 3]) -> Spline {
        let [nx, ny, nz] = dims;
        let slice = nx * ny;
        let mut all: Vec<f32> = frame
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
        let (x, y, z) = (Factors::new(nx), Factors::new(ny), Factors::new(nz));
        all.par_chunks_mut(slice).for_each_init(
            || vec![0.0; nx * ROWS],
            |turned, slice| {
                for rows in slice.chunks_mut(nx * ROWS) {
                    let wide = rows.len() / nx;
                    for (k, row) in rows.chunks(nx).enumerate() {
                        for (i, &v) in row.iter().enumerate() {
                            turned[i * wide + k] = v;
                        }
                    }
                    x.solve(&mut turned[..nx * wide], wide);
                    for (k, row) in rows.chunks_mut(nx).enumerate() {
                        for (i, v) in row.iter_mut().enumerate() {
                            *v = turned[i * wide + k];
                        }
                    }
                }
                y.solve(slice, nx);
            },
        );
        // along the last axis: the rows of one second index together
        let mut turned = vec![0.0; all.len()];
        turned
            .par_chunks_mut(nx * nz)
            .enumerate()
            .for_each(|(j, lines)| {
                for (k, row) in lines.chunks_mut(nx).enumerate() {
                    row.copy_from_slice(&all[k * slice + j * nx..][..nx]);
                }
                z.solve(lines, nx);
            });
        all.par_chunks_mut(slice)
            .enumerate()
            .for_each(|(k, slice)| {
                for (j, row) in slice.chunks_mut(nx).enumerate() {
                    row.copy_from_slice(&turned[(j * nz + k) * nx..][..nx]);
                }
            });
        Spline {
            dims,
            coefficients: all,
        }
    }

    /// The value at a place in voxels, at most a hundredth of one outside; 0 beyond.
    pub fn sample(&self, index: Vec3) -> f32 {
        let [nx, ny, _] = self.dims;
        if (0..3).any(|i| index[i] < -0.01 || index[i] > self.dims[i] as f32 - 0.99) {
            return 0.0;
        }
        let [x, y, z] = [0, 1, 2].map(|i| Weights::new(index[i], self.dims[i]));
        // the four voxels along the first axis, from one before `x.low` on
        let row = |j: usize, k: usize| {
            let own = x.low + nx * ((y.low + j - 1) + ny * (z.low + k - 1));
            let w = &x.weights;
            let part = |i: usize| self.coefficients[own + i - 1] * w[i];
            match (x.at_start, x.at_end) {
                (false, false) => part(0) + part(1) + part(2) + part(3),
                (false, true) => part(0) + part(1) + part(2),
                (true, false) => part(1) + part(2) + part(3),
                (true, true) => part(1) + part(2),
            }
        };
        let mut planes = [0.0; 4];
        for k in z.range() {
            let mut rows = [0.0; 4];
            for j in y.range() {
                rows[j] = row(j, k);
            }
            planes[k] = y.of(rows);
        }
        z.of(planes)
    }
}

/// The weights of four voxels along an axis (`bspline`).
struct Weights {
    /// The second of the four.
    low: usize,
    weights: [f32; 4],
    /// Whether the first or the last of the four is outside.
    at_start: bool,
    at_end: bool,
}

impl Weights {
    fn new(index: f32, n: usize) -> Weights {
        let whole = index.trunc();
        let mut part = index - whole;
        let mut low = whole as i64;
        let last = n as i64 - 2;
        if low > last {
            part += (low - last) as f32;
            low = last;
        }
        let (at_start, at_end) = (low < 1, low >= last);
        let (two, three) = (part * part, part * part * part);
        let mut weights = [
            (-three + 3.0 * two - 3.0 * part + 1.0) / 6.0,
            (3.0 * three - 6.0 * two + 4.0) / 6.0,
            (-3.0 * three + 3.0 * two + 3.0 * part + 1.0) / 6.0,
            three / 6.0,
        ];
        if at_start {
            weights[1] += weights[0];
            weights[0] = 0.0;
        }
        if at_end {
            weights[2] += weights[3];
            weights[3] = 0.0;
        }
        Weights {
            low: low as usize,
            weights,
            at_start,
            at_end,
        }
    }

    fn range(&self) -> std::ops::Range<usize> {
        usize::from(self.at_start)..4 - usize::from(self.at_end)
    }

    fn of(&self, v: [f32; 4]) -> f32 {
        let w = &self.weights;
        v[0] * w[0] + v[1] * w[1] + v[2] * w[2] + v[3] * w[3]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splines_go_through_the_voxels() {
        let dims = [5, 19, 7];
        let frame: Vec<f32> = (0..5 * 19 * 7)
            .map(|k| (k * 37 % 101) as f32 - 40.0)
            .collect();
        let spline = Spline::new(&frame, dims);
        for (k, v) in frame.iter().enumerate() {
            let at = [k % 5, k / 5 % 19, k / 95].map(|v| v as f32);
            assert!((spline.sample(at) - v).abs() < 1e-3, "{at:?}");
        }
        assert_eq!(spline.sample([-0.02, 0.0, 0.0]), 0.0);
        assert_eq!(spline.sample([1.0, 18.02, 0.0]), 0.0);
        // what is no number counts as 0; a volume of one value has it everywhere
        let flat = Spline::new(&[f32::NAN; 8], [2, 2, 2]);
        assert_eq!(flat.sample([0.5, 0.25, 1.0]), 0.0);
        let flat = Spline::new(&[3.0; 27], [3, 3, 3]);
        assert!((flat.sample([0.3, 1.7, 2.005]) - 3.0).abs() < 1e-5);
    }
}
