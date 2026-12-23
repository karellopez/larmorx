// SPDX-License-Identifier: Apache-2.0
//! The statistics of an input (`specs/mris_calc.md` §4.4), of the values in FreeSurfer's order.

use larmorx_fs_core::sse::{add64, div32, div64, mul32, mul64, narrow, sqrt32, sub64, widen};

/// What one pass over the values gives.
#[derive(Clone, Copy, Debug)]
pub struct Statistics {
    pub count: usize,
    /// The least and the largest value, and the index of the last value that gave each: -1 where the first
    /// value is no number, which then stays both.
    pub min: (f32, i64),
    pub max: (f32, i64),
    pub sum: f64,
    squares: f64,
    pub product: f64,
    pub negative: usize,
    pub zero: usize,
    pub positive: usize,
}

impl Statistics {
    pub fn new() -> Statistics {
        Statistics {
            count: 0,
            min: (0.0, 0),
            max: (0.0, 0),
            sum: 0.0,
            squares: 0.0,
            product: 1.0,
            negative: 0,
            zero: 0,
            positive: 0,
        }
    }

    pub fn add(&mut self, values: &[f32]) {
        let (Some(&first), start) = (values.first(), self.count) else {
            return;
        };
        if start == 0 {
            (self.min, self.max) = ((first, -1), (first, -1));
        }
        for (i, &v) in values.iter().enumerate() {
            if v <= self.min.0 {
                self.min = (v, (start + i) as i64);
            }
            if v >= self.max.0 {
                self.max = (v, (start + i) as i64);
            }
        }
        if values.iter().fold(true, |all, v| all & v.is_finite()) {
            for &v in values {
                let wide = f64::from(v);
                self.sum += wide;
                self.squares += f64::from(v * v);
                // (a product past the largest number times 0 is no number)
                self.product = mul64(wide, self.product);
            }
        } else {
            for &v in values {
                self.sum = add64(widen(v), self.sum);
                self.squares = add64(widen(mul32(v, v)), self.squares);
                self.product = mul64(widen(v), self.product);
            }
        }
        let count = |test: fn(&f32) -> bool| values.iter().filter(|v| test(v)).count();
        self.negative += count(|v| *v < 0.0);
        self.zero += count(|v| *v == 0.0);
        self.positive += count(|v| *v > 0.0);
        self.count += values.len();
    }

    pub fn mean(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        div32(narrow(self.sum), self.count as f32)
    }

    pub fn deviation(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        let n = self.count as f64;
        let v = sub64(mul64(self.squares, n), mul64(self.sum, self.sum));
        let v = narrow(div64(v, n));
        sqrt32(div32(v, (self.count as u64 - 1) as f32))
    }

    pub fn product(&self) -> f64 {
        if self.count == 0 { 0.0 } else { self.product }
    }
}

/// The running least and largest values of the action `norm`, and their difference.
pub fn range(s: &Statistics) -> (f32, f32) {
    (s.min.0, larmorx_fs_core::sse::sub32(s.max.0, s.min.0))
}
