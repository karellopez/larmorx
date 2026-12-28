// SPDX-License-Identifier: Apache-2.0
//! How likely a cluster is by chance (spec §4.3, §5): a share of simulations with its limits, and the theory of Gaussian random fields.

use std::f64::consts::{LN_2, PI};

use larmorx_core::math::{Libm, exp, log};

/// The share of the simulations between a probability's limits.
const CONFIDENCE: f64 = 0.90;

/// The chances of 0 to `n` hits of `n` tries, each with probability `p` in (0, 1], added up from the first.
fn running(n: usize, p: f64) -> Vec<f64> {
    if p >= 1.0 {
        let mut all = vec![0.0; n + 1];
        all[n] = 1.0;
        return all;
    }
    // (from the likeliest count outwards, each from its neighbour, then all over their sum: no factorial, no power)
    let odds = p / (1.0 - p);
    let top = (((n + 1) as f64 * p) as usize).min(n);
    let mut each = vec![0.0; n + 1];
    each[top] = 1.0;
    for k in top..n {
        each[k + 1] = each[k] * ((n - k) as f64 / (k + 1) as f64) * odds;
    }
    for k in (0..top).rev() {
        each[k] = each[k + 1] * ((k + 1) as f64 / (n - k) as f64) / odds;
    }
    let whole: f64 = each.iter().sum();
    let mut sum = 0.0;
    for x in &mut each {
        sum += *x;
        *x = sum / whole;
    }
    each
}

/// The limits of a probability seen in `n` simulations, as counts of them; the lower one is none where FreeSurfer finds none.
pub fn limits(n: usize, p: f64) -> (Option<usize>, usize) {
    let sums = running(n, p);
    let high = sums.iter().position(|&f| f >= CONFIDENCE).unwrap_or(n);
    let low = sums[..high].iter().position(|&f| f > 1.0 - CONFIDENCE);
    (low, high)
}

/// The logarithm of the chance that a standard normal number is above `u` (0 or more), and how fast it falls there.
fn log_above(u: f64) -> (f64, f64) {
    let density = |t: f64| exp(-0.5 * t * t) / (2.0 * PI).sqrt();
    if u < 2.5 {
        // (the series of the area from 0 to u)
        let (mut term, mut sum, mut k) = (u, u, 1.0);
        while term > sum * 1e-17 {
            k += 2.0;
            term *= u * u / k;
            sum += term;
        }
        let above = 0.5 - density(u) * sum;
        return (log(above), density(u) / above);
    }
    // (the continued fraction of Mills' ratio, from far inside outwards)
    let mut ratio = u;
    for k in (1..=120).rev() {
        ratio = u + f64::from(k) / ratio;
    }
    (-0.5 * u * u - 0.5 * log(2.0 * PI) - log(ratio), ratio)
}

/// The number that a standard normal one passes with a probability below a half, given by its logarithm.
fn passed_with(log_p: f64) -> f64 {
    // (where the density alone would be so small; then Newton's steps in the logarithm)
    let mut u = (-2.0 * log_p - log(2.0 * PI)).max(0.0).sqrt();
    for _ in 0..60 {
        let (l, falls) = log_above(u);
        let step = (l - log_p) / falls;
        u = (u + step).max(0.0);
        if step.abs() <= 1e-16 * u.max(1.0) {
            break;
        }
    }
    u
}

/// A random field: what the probability of a cluster of so many vertices hangs on (Friston et al. 1994; Hayasaka and Nichols 2003).
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// The clusters expected by chance.
    expected: f64,
    /// How fast the probability falls with a cluster's size.
    rate: f64,
}

impl Field {
    /// A field of a width of `fwhm` vertices over `vertices`, clusters above a threshold of `least` (-log10 of a probability).
    pub fn new(libm: &Libm, fwhm: f64, vertices: f64, least: f64) -> Field {
        let p = libm.pow(10.0, -least);
        let log_p = -least * log(10.0);
        // (a probability above a half: the threshold is below the mean)
        let u = if p <= 0.5 {
            passed_with(log_p)
        } else {
            -passed_with(log(1.0 - p))
        };
        let w = fwhm / (4.0 * LN_2).sqrt();
        let around = 2.0 * PI;
        let mut expected = exp(-u * u / 2.0) * u * vertices / (around * around.sqrt() * w * w);
        if p >= 1.0 {
            // (every value passes: u is infinite, and what falls with its square wins)
            expected = 0.0;
        }
        Field {
            expected,
            rate: expected / (vertices * p),
        }
    }

    /// The probability that a cluster of `n` vertices or more is there by chance.
    pub fn chance(&self, n: i32) -> f64 {
        1.0 - exp(-self.expected * exp(-self.rate * f64::from(n)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_numbers_by_their_chance() {
        // (tables of the normal distribution)
        for (p, u) in [
            (0.05, 1.6448536269514722),
            (0.025, 1.9599639845400545),
            (0.001, 3.090232306167813),
            (1e-6, 4.753424308822899),
            (1e-10, 6.361340902404056),
            (0.4, 0.2533471031357997),
            (0.5, 0.0),
        ] {
            assert!((passed_with(log(p)) - u).abs() < 2e-14, "{p}");
        }
        // (far below the smallest number)
        let far = passed_with(-400.0 * log(10.0));
        assert!((log_above(far).0 + 400.0 * log(10.0)).abs() < 1e-10);
    }

    #[test]
    fn chances_add_up_to_one() {
        let sums = running(4, 0.5);
        for (k, whole) in [1.0, 5.0, 11.0, 15.0, 16.0].into_iter().enumerate() {
            assert!((sums[k] - whole / 16.0).abs() < 1e-15);
        }
        assert_eq!(running(3, 1.0), [0.0, 0.0, 0.0, 1.0]);
        let many = running(10_000, 1e-4);
        assert!((many[0] - exp(10_000.0 * log(1.0 - 1e-4))).abs() < 1e-12);
    }

    #[test]
    fn limits_of_a_share() {
        assert_eq!(limits(40, 1.0 / 40.0), (Some(0), 2));
        assert_eq!(limits(40, 13.0 / 40.0), (Some(9), 17));
        assert_eq!(limits(40, 1.0), (None, 40));
    }
}
