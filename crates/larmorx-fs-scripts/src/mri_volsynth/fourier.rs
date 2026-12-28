// SPDX-License-Identifier: Apache-2.0
//! Smoothing through the Fourier transform (`specs/mri_volsynth.md` §4): a volume in a cube whose edge is a power of two, so that the smoothing
//! wraps around it.
//!
//! FreeSurfer transforms the whole cube in single precision and multiplies it by the modulus of the kernel's transform. The kernel is a product
//! of three, one an axis, so the smoothing is three passes of circular convolution along the axes, each line through a transform of its
//! own in double precision, on all threads.

use larmorx_fs_surf::threads::{each, pieces};

type Complex = [f64; 2];

fn times(a: Complex, b: Complex) -> Complex {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

/// The transform of lines of `n` values, a power of two.
struct Transform {
    n: usize,
    turns: Vec<Complex>,
}

impl Transform {
    fn new(n: usize) -> Transform {
        let turn = |k: usize| {
            let a = -2.0 * std::f64::consts::PI * k as f64 / n as f64;
            [larmorx_core::math::cos(a), larmorx_core::math::sin(a)]
        };
        Transform {
            n,
            turns: (0..n / 2).map(turn).collect(),
        }
    }

    /// In place; backwards without the division by `n`.
    fn run(&self, x: &mut [Complex], backwards: bool) {
        let n = self.n;
        let bits = n.trailing_zeros();
        if bits == 0 {
            return;
        }
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if i < j {
                x.swap(i, j);
            }
        }
        let mut half = 1;
        while half < n {
            let step = n / (2 * half);
            for block in x.chunks_exact_mut(2 * half) {
                let (low, high) = block.split_at_mut(half);
                for (k, (a, b)) in low.iter_mut().zip(high).enumerate() {
                    let [c, s] = self.turns[k * step];
                    let t = times(*b, [c, if backwards { -s } else { s }]);
                    *b = [a[0] - t[0], a[1] - t[1]];
                    *a = [a[0] + t[0], a[1] + t[1]];
                }
            }
            half *= 2;
        }
    }
}

/// The edge of the cube that holds a volume: a power of two.
pub(super) fn edge([w, h, d]: [usize; 3]) -> usize {
    w.max(h).max(d).next_power_of_two()
}

/// Whether FreeSurfer takes the volume for a cube as it is: each size a power of two.
pub(super) fn powers(size: [usize; 3]) -> bool {
    size.iter().all(|n| n.is_power_of_two())
}

/// What the smoothing multiplies the transform by along one axis: the modulus of the transform of `exp(-r² / (2 s²))` around the middle,
/// `s` in voxels.
fn response(edge: usize, s: f64) -> Vec<f64> {
    let t = Transform::new(edge);
    let kernel = |k: usize| {
        let r = k as f64 - (edge / 2) as f64;
        [larmorx_core::math::exp(-r * r / (2.0 * s * s)), 0.0]
    };
    let mut x: Vec<Complex> = (0..edge).map(kernel).collect();
    t.run(&mut x, false);
    x.iter().map(|[a, b]| (a * a + b * b).sqrt()).collect()
}

/// A frame of `size` smoothed by a Gaussian of these deviations (voxels), `gain` times it; `normalised`: the kernel's sum is 1.
pub(super) fn smooth(
    frame: &mut [f32],
    size: [usize; 3],
    deviations: [f64; 3],
    gain: f64,
    normalised: bool,
    threads: usize,
) {
    let edge = edge(size);
    let [w, h, d] = size;
    let transform = Transform::new(edge);
    let factors: Vec<Vec<f64>> = deviations
        .iter()
        .map(|&s| {
            let mut r = response(edge, s);
            let sum = if normalised { r[0] } else { 1.0 };
            r.iter_mut().for_each(|v| *v /= sum * edge as f64);
            r
        })
        .collect();
    let mut cube = vec![0f64; edge * edge * edge];
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                cube[(z * edge + y) * edge + x] = f64::from(frame[(z * h + y) * w + x]);
            }
        }
    }
    // two lines of numbers at a time: one the other's imaginary part, as the factors are those of an even kernel
    let pass = |line: &mut [Complex], factor: &[f64]| {
        transform.run(line, false);
        line.iter_mut().zip(factor).for_each(|(v, f)| {
            v[0] *= f;
            v[1] *= f;
        });
        transform.run(line, true);
    };
    let slice = edge * edge;
    each(threads, pieces(&mut cube, slice), |(_, slice)| {
        let mut line = vec![[0.0; 2]; edge];
        for rows in slice.chunks_mut(2 * edge) {
            let (one, two) = rows.split_at_mut(edge);
            for (k, l) in line.iter_mut().enumerate() {
                *l = [one[k], two.get(k).copied().unwrap_or(0.0)];
            }
            pass(&mut line, &factors[0]);
            for (k, l) in line.iter().enumerate() {
                one[k] = l[0];
                if let Some(to) = two.get_mut(k) {
                    *to = l[1];
                }
            }
        }
        columns(slice, edge, 1, edge, &mut line, |line| {
            pass(line, &factors[1])
        });
    });
    // (the slices' axis: turned so that each piece holds whole lines)
    let mut turned = vec![0f64; edge * slice];
    each(threads, pieces(&mut turned, slice), |(first, to)| {
        let y = first / slice;
        for (z, to) in to.chunks_exact_mut(edge).enumerate() {
            to.copy_from_slice(&cube[(z * edge + y) * edge..][..edge]);
        }
        let mut line = vec![[0.0; 2]; edge];
        columns(to, edge, 1, edge, &mut line, |line| pass(line, &factors[2]));
    });
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let v = turned[(y * edge + z) * edge + x] * gain;
                frame[(z * h + y) * w + x] = v as f32;
            }
        }
    }
}

/// The lines across a slice of rows of `edge` values, two at a time.
fn columns(
    slice: &mut [f64],
    edge: usize,
    next: usize,
    row: usize,
    line: &mut [Complex],
    pass: impl Fn(&mut [Complex]),
) {
    for x in (0..edge).step_by(2) {
        let second = x + next < edge;
        for (k, l) in line.iter_mut().enumerate() {
            let at = k * row + x;
            *l = [slice[at], if second { slice[at + next] } else { 0.0 }];
        }
        pass(line);
        for (k, l) in line.iter().enumerate() {
            let at = k * row + x;
            slice[at] = l[0];
            if second {
                slice[at + next] = l[1];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beside the sum over the cube, wrapped around.
    #[test]
    fn a_circular_convolution() {
        let size = [5usize, 8, 3];
        let mut state = 7u32;
        let mut frame: Vec<f32> = (0..120)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 20) as f32 / 409.6 - 5.0
            })
            .collect();
        let given = frame.clone();
        // (narrow enough for transforms that are above 0 throughout: the factors are their moduli)
        let s = [1.1, 0.8, 1.2];
        smooth(&mut frame, size, s, 1.0, true, 3);
        let weight = |r: i64, s: f64| {
            // (each distance around the ring of eight, from the middle)
            let r = (r + 4).rem_euclid(8) - 4;
            (-(r * r) as f64 / (2.0 * s * s)).exp()
        };
        let sums = s.map(|s| (0..8).map(|r| weight(r, s)).sum::<f64>());
        let all = |f: &mut dyn FnMut(usize, [i64; 3])| {
            for k in 0..120 {
                f(k, [k % 5, k / 5 % 8, k / 40].map(|v| v as i64));
            }
        };
        all(&mut |k, at| {
            let mut sum = 0.0;
            all(&mut |j, from| {
                let w: f64 = (0..3)
                    .map(|a| weight(at[a] - from[a], s[a]) / sums[a])
                    .product();
                sum += w * f64::from(given[j]);
            });
            assert!((f64::from(frame[k]) - sum).abs() < 1e-5, "{at:?}");
        });
    }
}
