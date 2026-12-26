// SPDX-License-Identifier: Apache-2.0
//! Numbers of vertices laid on a flat map of the sphere and read off it again, and the blur between, fast
//! (`specs/freesurfer-mris-register.md` §4.3; [`crate::map`] has FreeSurfer's own arithmetic).
//!
//! The blur's weights are a product of one along the columns and one along the rows, the second another for every column: the columns
//! around are added up first, then the rows of what they give, each a loop over a whole column.

use super::chart::places;
use crate::average::BLOCK;
use crate::shape::Four;
use crate::threads::{each, pieces};

/// A flat map's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cols: usize,
    pub rows: usize,
}

/// Where vertices lie on a map: columns and rows with their fractions.
pub struct Laid {
    size: Size,
    at: Vec<[f32; 2]>,
}

/// A column over a pole comes back on the other side, half a turn further.
fn folded(c: i64, r: i64, size: Size) -> (usize, usize) {
    let (cols, rows) = (size.cols as i64, size.rows as i64);
    let (c, r) = if c < 0 {
        (-c, r + rows / 2)
    } else if c >= cols {
        (2 * cols - 1 - c, r + rows / 2)
    } else {
        (c, r)
    };
    (c as usize, r.rem_euclid(rows) as usize)
}

impl Laid {
    /// The unit positions `at` on a map.
    pub fn new(at: &[Four], size: Size, threads: usize) -> Laid {
        let mut to = vec![[0f32; 2]; at.len()];
        each(threads, pieces(&mut to, BLOCK), |(first, to)| {
            places(&at[first..first + to.len()], size.cols, size.rows, to);
        });
        Laid { size, at: to }
    }

    /// The mean of the vertices nearest to every pixel; where there are none, pass after pass, the mean of the pixels around that have one.
    #[must_use]
    pub fn gather(&self, own: &[f32]) -> Vec<f32> {
        let Size { cols, rows } = self.size;
        let mut sum = vec![[0f32; 2]; cols * rows];
        for (&[u, v], &x) in self.at.iter().zip(own) {
            let (c, r) = folded((u + 0.5) as i64, (v + 0.5) as i64, self.size);
            let s = &mut sum[r * cols + c];
            *s = [s[0] + x, s[1] + 1.0];
        }
        let mut open: Vec<usize> = (0..sum.len()).filter(|&i| sum[i][1] == 0.0).collect();
        let mut out: Vec<f32> = sum
            .iter()
            .map(|s| if s[1] > 0.0 { s[0] / s[1] } else { f32::NAN })
            .collect();
        while !open.is_empty() {
            let of = |&i: &usize| {
                let (c, r) = ((i % cols) as i64, (i / cols) as i64);
                let (mut s, mut n) = (0f32, 0f32);
                for dc in -1..=1 {
                    for dr in -1..=1 {
                        let (c, r) = folded(c + dc, r + dr, self.size);
                        let x = out[r * cols + c];
                        if !x.is_nan() {
                            (s, n) = (s + x, n + 1.0);
                        }
                    }
                }
                (i, s / n)
            };
            let found: Vec<(usize, f32)> =
                open.iter().map(of).filter(|(_, x)| !x.is_nan()).collect();
            if found.is_empty() {
                break;
            }
            for (i, x) in found {
                out[i] = x;
            }
            open.retain(|&i| out[i].is_nan());
        }
        out
    }

    /// A map's numbers at the vertices, between four pixels.
    #[must_use]
    pub fn read(&self, map: &[f32]) -> Vec<f32> {
        let Size { cols, rows } = self.size;
        let of = |&[u, v]: &[f32; 2]| {
            let (c, r) = ((u as usize).min(cols - 1), (v as usize).min(rows - 1));
            let (du, dv) = (u - c as f32, v - r as f32);
            let at = |c: usize, r: usize| {
                let (c, r) = folded(c as i64, r as i64, self.size);
                map[r * cols + c]
            };
            let low = at(c, r) + du * (at(c + 1, r) - at(c, r));
            let high = at(c, r + 1) + du * (at(c + 1, r + 1) - at(c, r + 1));
            low + dv * (high - low)
        };
        self.at.iter().map(of).collect()
    }
}

/// A map blurred by `sigma` pixels along the sphere: each pixel the mean of those `i` columns and `j` rows away, weighted by
/// `exp(-(i² + j² sin²φ) / sigma²)`.
#[must_use]
pub fn blur(map: &[f32], size: Size, sigma: f32, threads: usize) -> Vec<f32> {
    let Size { cols, rows } = size;
    let long = (6.0 * sigma + 0.5) as i64 + 1;
    let long = long + i64::from(long % 2 == 0);
    let over = 1.0 / (f64::from(sigma) * f64::from(sigma));
    let columns: Vec<Vec<f32>> = (0..cols)
        .map(|c| (0..rows).map(|r| map[r * cols + c]).collect())
        .collect();
    let mut out = vec![vec![0f32; rows]; cols];
    let jobs: Vec<_> = out.iter_mut().enumerate().collect();
    each(threads, jobs, |(c, to): (usize, &mut Vec<f32>)| {
        let sine = larmorx_core::math::sin(c as f64 * std::f64::consts::PI / cols as f64);
        let square = sine * sine;
        let l2 = (long * long) as f64;
        let length = if square < 1e-7 {
            4 * long
        } else {
            ((l2 + l2 / square).sqrt() as i64).min(4 * long)
        };
        let half = length.min(cols as i64 - 1).min(rows as i64 - 1) / 2;
        let weight = |j: i64, by: f64| larmorx_core::math::exp(-((j * j) as f64 * by));
        // the columns around, then the rows of their sum
        let mut across = vec![0f32; rows];
        let (mut whole, mut part) = (0.0, 0.0);
        for i in -half..=half {
            let w = weight(i, over);
            whole += w;
            if w < 1e-12 {
                continue;
            }
            let (from, turn) = folded(c as i64 + i, 0, size);
            let from = &columns[from];
            let (a, b) = across.split_at_mut(rows - turn);
            for (to, x) in a.iter_mut().zip(&from[turn..]) {
                *to += w as f32 * x;
            }
            for (to, x) in b.iter_mut().zip(from) {
                *to += w as f32 * x;
            }
        }
        let wide = [&across[..], &across, &across].concat();
        for j in -half..=half {
            let w = weight(j, over * square);
            part += w;
            if w < 1e-12 {
                continue;
            }
            for (to, x) in to.iter_mut().zip(&wide[(rows as i64 + j) as usize..]) {
                *to += w as f32 * x;
            }
        }
        let by = (1.0 / (whole * part)) as f32;
        for x in to {
            *x *= by;
        }
    });
    let mut flat = vec![0f32; map.len()];
    for (c, column) in out.iter().enumerate() {
        for (r, &x) in column.iter().enumerate() {
            flat[r * cols + c] = x;
        }
    }
    flat
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { cols: 32, rows: 64 };

    fn made(seed: u32) -> Vec<f32> {
        (0..SIZE.cols * SIZE.rows)
            .map(|i| {
                ((i as u32).wrapping_mul(2_654_435_761).wrapping_add(seed) >> 20) as f32 / 512.0
            })
            .collect()
    }

    /// The blur beside the sum over every pixel around.
    #[test]
    fn blur_is_the_plain_sum() {
        let map = made(7);
        for sigma in [2.0f32, 0.5] {
            let fast = blur(&map, SIZE, sigma, 2);
            let slow = crate::map::Blur::default().blur(
                &mut larmorx_fs_core::Process::new(
                    larmorx_fs_core::Environment::new(),
                    larmorx_core::defects::UpstreamDefects::Fix,
                    Box::new(std::io::sink()),
                    Box::new(std::io::sink()),
                ),
                &map,
                SIZE.cols,
                sigma,
                1,
            );
            for (a, b) in fast.iter().zip(&slow) {
                assert!((a - b).abs() < 2e-5, "{sigma}: {a} {b}");
            }
        }
    }

    /// A map read at every pixel's own place is the map.
    #[test]
    fn read_back() {
        let map = made(3);
        let at: Vec<Four> = (0..map.len())
            .map(|i| {
                let phi = (i % SIZE.cols) as f64 * std::f64::consts::PI / SIZE.cols as f64;
                let theta = (i / SIZE.cols) as f64 * 2.0 * std::f64::consts::PI / SIZE.rows as f64;
                let p = [phi.sin() * theta.cos(), phi.sin() * theta.sin(), phi.cos()];
                [p[0] as f32, p[1] as f32, p[2] as f32, 0.0]
            })
            .collect();
        let laid = Laid::new(&at, SIZE, 1);
        let back = laid.read(&map);
        for i in (0..map.len()).filter(|i| i % SIZE.cols > 0) {
            assert!(
                (back[i] - map[i]).abs() < 1e-3,
                "{i}: {} {}",
                back[i],
                map[i]
            );
        }
        let again = laid.gather(&map);
        for i in (0..map.len()).filter(|i| i % SIZE.cols > 1) {
            assert!((again[i] - map[i]).abs() < 1e-6, "{i}");
        }
    }
}
