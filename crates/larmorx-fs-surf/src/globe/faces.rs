// SPDX-License-Identifier: Apache-2.0
//! The faces on the sphere: those turned over, and the penalty that grows sharper, sixteen faces side by side.
//!
//! The penalty of a face of area `r` is `ln(1 + exp(K r)) / K - r = ln(1 + exp(-K r)) / K`: nothing for a face well over 0, `|r|` for one
//! well below. The exponential and the logarithm are short series of plain operations: the same bits on every platform.

// a loop over the sixteen says so: several rows are read and written at the same place
#![allow(clippy::needless_range_loop)]

use super::pairs::fetch;
use super::{Energy, Faces, Near, Scale, Weights};
use crate::lanes::{LANES, Many, Number, Triple, less};
use crate::patches::{lists, row, turn};
use crate::shape::Four;

/// The rows of faces worked on at a time.
const AHEAD: usize = 8;
/// Where the penalty's exponent is cut.
const MOST: f32 = 400.0;
/// An exponent beyond which a face's penalty is nothing to any sum.
const NOTHING: f32 = 40.0;

/// `exp(-x)` for `0 <= x <= 87`.
#[inline(always)]
fn shrink(x: f32) -> f32 {
    // the whole powers of 2 taken out by adding a number whose last digit is 1
    const WHOLE: f32 = 12_582_912.0;
    let t = -x * std::f32::consts::LOG2_E + WHOLE;
    let n = t - WHOLE;
    let r = -x - n * 0.693_359_4 + n * 2.121_944_4e-4;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (0.166_666_67
                    + r * (0.041_666_67 + r * (0.008_333_334 + r * 0.001_388_889)))));
    p * f32::from_bits(t.to_bits().wrapping_add(127) << 23)
}

/// `ln(1 + u)` for `0 <= u <= 1`.
#[inline(always)]
fn log_over_one(u: f32) -> f32 {
    let s = u / (2.0 + u);
    let q = s * s;
    2.0 * s
        * (1.0
            + q * (1.0 / 3.0
                + q * (0.2 + q * (1.0 / 7.0 + q * (1.0 / 9.0 + q * (1.0 / 11.0 + q / 13.0))))))
}

/// `exp(-|x|)`, nothing beyond 87.
#[inline(always)]
fn tail(x: f32) -> f32 {
    let a = x.abs();
    shrink(if a < 87.0 { a } else { 87.0 })
}

/// `ln(1 + exp(-x))` and `1 / (1 + exp(x))`.
#[inline(always)]
fn penalty(x: Many) -> (Many, Many) {
    let (mut e, mut g) = ([0f32; LANES], [0f32; LANES]);
    for i in 0..LANES {
        let u = tail(x.0[i]);
        let l = log_over_one(u);
        e[i] = if x.0[i] < 0.0 { l - x.0[i] } else { l };
        g[i] = if x.0[i] < 0.0 { 1.0 } else { u } / (1.0 + u);
    }
    (Many(e), Many(g))
}

#[inline(always)]
fn cross(a: Triple<Many>, b: Triple<Many>) -> Triple<Many> {
    [
        a[1].mul(b[2]).sub(a[2].mul(b[1])),
        a[2].mul(b[0]).sub(a[0].mul(b[2])),
        a[0].mul(b[1]).sub(a[1].mul(b[0])),
    ]
}

/// Sixteen faces: two edges from the first corner, twice the normal, its length, their signed areas.
struct Sixteen {
    a: Triple<Many>,
    b: Triple<Many>,
    n: Triple<Many>,
    length: Many,
    area: Many,
}

#[inline(always)]
fn sixteen(p: [Triple<Many>; 3]) -> Sixteen {
    let (a, b) = (less(p[1], p[0]), less(p[2], p[0]));
    let n = cross(a, b);
    let length = n[0]
        .mul(n[0])
        .add(n[1].mul(n[1]))
        .add(n[2].mul(n[2]))
        .sqrt();
    let out = |k: usize| p[0][k].add(p[1][k]).add(p[2][k]).mul(n[k]);
    let area = length.times(0.5).turned(out(0).add(out(1)).add(out(2)));
    Sixteen {
        a,
        b,
        n,
        length,
        area,
    }
}

/// The directions the vertices' faces point in, added up: each face's unit normal as its corners run, whichever way it is turned.
#[inline(always)]
pub(super) fn normals(faces: &Faces, at: &Near, to: &mut [Four]) {
    let mut fours = [[0f32; 4]; AHEAD * LANES];
    let mut from = [(); 3].map(|()| lists(AHEAD));
    for corners in faces.corners.chunks(AHEAD) {
        for (k, from) in from.iter_mut().enumerate() {
            for (c, to) in corners.iter().zip(fours.as_chunks_mut::<LANES>().0) {
                fetch(at, std::slice::from_ref(&c[k]), to);
            }
            turn(
                &fours[..corners.len() * LANES],
                from.each_mut().map(|l| &mut l[..]),
            );
        }
        for (r, corners) in corners.iter().enumerate() {
            let f = sixteen([row(&from[0], r), row(&from[1], r), row(&from[2], r)]);
            let mut over = [0f32; LANES];
            for i in 0..LANES {
                let l = f.length.0[i];
                over[i] = 1.0 / if l > 1e-30 { l } else { 1e-30 };
            }
            let n = f.n.map(|c| c.mul(Many(over)));
            for i in 0..LANES {
                for c in corners {
                    if let Some(to) = to.get_mut(usize::from(c[i])) {
                        for k in 0..3 {
                            to[k] += n[k].0[i];
                        }
                    }
                }
            }
        }
    }
}

/// The sums over a patch's faces, and the moves of their corners added to `to`.
#[inline(always)]
pub(super) fn look<const PULL: bool>(
    faces: &Faces,
    at: &Near,
    w: &Weights,
    scale: Scale,
    to: &mut [Four],
    e: &mut Energy,
) {
    let big = scale.area() as f32;
    let cut = MOST / w.sharpness.max(1e-30);
    let (sharp, folds, parallel) = (w.sharp != 0.0, w.area != 0.0, w.parallel != 0.0);
    let mut every = [0f64; LANES];
    let mut fours = [[0f32; 4]; AHEAD * LANES];
    let mut from = [(); 3].map(|()| lists(AHEAD));
    let (mut squares, mut penalties, mut under) = ([0f64; LANES], [0f64; LANES], [0f64; LANES]);
    let batches = faces
        .corners
        .chunks(AHEAD)
        .zip(faces.counted.chunks(AHEAD))
        .zip(faces.original.chunks(AHEAD));
    for ((corners, counted), original) in batches {
        for (k, from) in from.iter_mut().enumerate() {
            for (c, to) in corners.iter().zip(fours.as_chunks_mut::<LANES>().0) {
                fetch(at, std::slice::from_ref(&c[k]), to);
            }
            turn(
                &fours[..corners.len() * LANES],
                from.each_mut().map(|l| &mut l[..]),
            );
        }
        for (r, ((corners, counted), original)) in
            corners.iter().zip(counted).zip(original).enumerate()
        {
            let f = sixteen([row(&from[0], r), row(&from[1], r), row(&from[2], r)]);
            let area = f.area.times(big);
            let least = area
                .0
                .iter()
                .copied()
                .fold(f32::INFINITY, |a, b| if b < a { b } else { a });
            // how far each corner goes: nothing for most rows
            let mut by = Many([0.0; LANES]);
            let mut moves = false;
            if least <= 0.0 {
                let mut d = [0f32; LANES];
                for i in 0..LANES {
                    d[i] = if area.0[i] <= 0.0 {
                        area.0[i] - original[i]
                    } else {
                        0.0
                    };
                }
                for i in 0..LANES {
                    squares[i] += f64::from(d[i] * d[i] * counted[i]);
                }
                for i in 0..LANES {
                    if area.0[i] < 0.0 && counted[i] > 0.0 {
                        under[i] += f64::from(-f.area.0[i]);
                        e.folded += 1;
                    }
                }
                if folds {
                    by = Many(d).times(w.area as f32);
                    moves = true;
                }
            }
            if parallel {
                let d = area.sub(Many(*original));
                let square = d.mul(d);
                for i in 0..LANES {
                    every[i] += f64::from(square.0[i] * counted[i]);
                }
                by = by.add(d.times(w.parallel as f32));
                moves = true;
            }
            if sharp && least * w.sharpness < NOTHING {
                let mut x = [0f32; LANES];
                for i in 0..LANES {
                    let a = area.0[i];
                    let a = if a < cut { a } else { cut };
                    x[i] = if a > -cut { a } else { -cut } * w.sharpness;
                }
                let (energy, share) = penalty(Many(x));
                for i in 0..LANES {
                    penalties[i] += f64::from(energy.0[i] * counted[i]);
                }
                let d = area.sub(Many(*original)).mul(share);
                by = by.add(d.times(w.sharp as f32));
                moves = true;
            }
            if PULL && moves {
                let mut over = [0f32; LANES];
                for i in 0..LANES {
                    let l = f.length.0[i];
                    over[i] = by.0[i] / if l > 1e-30 { l } else { 1e-30 };
                }
                // (the normal turned outwards)
                let over = Many(over).turned(f.area);
                let n = f.n.map(|c| c.mul(over));
                let (a, b) = (cross(f.a, n), cross(f.b, n));
                let back = b.map(|c| c.times(-1.0));
                let first = [0, 1, 2].map(|k| b[k].sub(a[k]));
                for i in 0..LANES {
                    for (corner, m) in corners.iter().zip([&first, &back, &a]) {
                        if let Some(to) = to.get_mut(usize::from(corner[i])) {
                            for k in 0..3 {
                                to[k] += m[k].0[i];
                            }
                        }
                    }
                }
            }
        }
    }
    e.area = squares.iter().sum();
    e.parallel = every.iter().sum();
    e.sharp = penalties.iter().sum::<f64>() / f64::from(w.sharpness.max(1e-30));
    e.folded_area = under.iter().sum();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The short series beside the functions themselves.
    #[test]
    fn series() {
        for k in 0..4000 {
            let x = k as f32 * 0.0217 - 43.0;
            let (e, g) = penalty(Many([x; LANES]));
            let y = f64::from(x);
            let (want, share) = ((-y).exp().ln_1p(), 1.0 / (1.0 + y.exp()));
            assert!((f64::from(e.0[3]) / want - 1.0).abs() < 1e-6, "{x}");
            assert!((f64::from(g.0[5]) / share - 1.0).abs() < 1e-6, "{x}");
        }
    }
}
