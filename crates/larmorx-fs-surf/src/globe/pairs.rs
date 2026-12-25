// SPDX-License-Identifier: Apache-2.0
//! The distances to a vertex's neighbours along the sphere against those wanted, sixteen vertices side by side.
//!
//! On unit vectors the offset to a neighbour is the chord `c`. **Up to an angle whose cosine is 0.99 the distance is the chord itself**, as
//! FreeSurfer has it (`specs/freesurfer-surfio.md` §20: `sqrt(2 (1 - cos))`), which nearly every pair of near vertices is: one root a pair.
//! Beyond it is the angle, `2 asin(c / 2)`: `c` times a series in `c²`, good to a float's last digits below [`FAR`], the arc sine itself
//! for what is farther still. The pull's direction is the same offset over the same `c`.

// a loop over the sixteen says so: several rows are read and written at the same place
#![allow(clippy::needless_range_loop)]

use larmorx_core::math::asin;

use super::{Energy, Near, Pairs};
use crate::lanes::{LANES, Many, Number, Triple, less};
use crate::patches::{Places, lists, row, turn};
use crate::shape::Four;

/// The square of the chord up to which the chord is the distance: `2 (1 - 0.99)`.
const NEAR: f32 = 0.02;
/// The square of the chord up to which the series is enough.
const FAR: f32 = 0.5;
/// `2 asin(c / 2) / c` in powers of `c²`.
const SERIES: [f32; 6] = [
    1.0,
    1.0 / 24.0,
    3.0 / 640.0,
    5.0 / 7168.0,
    35.0 / 294_912.0,
    63.0 / 2_883_584.0,
];

/// The fours of the vertices at some places.
#[inline(always)]
pub(super) fn fetch(from: &Near, places: &[Places], to: &mut [Four]) {
    for (to, &i) in to.iter_mut().zip(places.as_flattened()) {
        *to = from[usize::from(i)];
    }
}

/// A pack's sums: of the differences' squares and sizes, of the differences by the distances and of the distances' squares; the pull; the
/// largest square of a chord.
struct Sums {
    squares: Many,
    sizes: Many,
    by: Many,
    far_squares: Many,
    pull: Triple<Many>,
    far: Many,
}

#[inline(always)]
fn dot(a: Triple<Many>, b: Triple<Many>) -> Many {
    a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2]))
}

#[inline(always)]
fn size(x: Many) -> Many {
    Many(x.0.map(f32::abs))
}

#[inline(always)]
fn larger(a: Many, b: Many) -> Many {
    let mut r = [0f32; LANES];
    for i in 0..LANES {
        r[i] = if a.0[i] > b.0[i] { a.0[i] } else { b.0[i] };
    }
    Many(r)
}

/// The angle of chords `c` whose squares are `x`, where they are above [`NEAR`].
#[inline(always)]
fn angle(c: Many, x: Many) -> Many {
    let of = |k: usize| Many([SERIES[k]; LANES]);
    let mut series = of(5);
    for k in (0..5).rev() {
        series = series.mul(x).add(of(k));
    }
    let mut a = c.mul(series);
    for i in 0..LANES {
        a.0[i] = if x.0[i] <= NEAR { c.0[i] } else { a.0[i] };
    }
    a
}

/// The sums over some rows, with every distance a chord or, `ANGLES`, an angle beyond.
#[inline(always)]
fn rows<const PULL: bool, const ANGLES: bool>(
    q: &[Vec<f32>; 3],
    wanted: &[[f32; LANES]],
    p: Triple<Many>,
) -> Sums {
    let none = Many([0.0; LANES]);
    let mut s = Sums {
        squares: none,
        sizes: none,
        by: none,
        far_squares: none,
        pull: [none; 3],
        far: none,
    };
    for (r, wanted) in wanted.iter().enumerate() {
        let y = less(row(q, r + 1), p);
        let x = dot(y, y);
        let c = x.sqrt();
        let d = if ANGLES { angle(c, x) } else { c };
        let e = d.sub(Many(*wanted));
        s.squares = s.squares.add(e.mul(e));
        s.by = s.by.add(e.mul(d));
        s.far_squares = s.far_squares.add(d.mul(d));
        s.far = larger(s.far, x);
        if PULL {
            // (no offset pulls nowhere)
            let mut by = [0f32; LANES];
            for i in 0..LANES {
                by[i] = e.0[i] / if c.0[i] > 1e-15 { c.0[i] } else { 1e-15 };
            }
            for k in 0..3 {
                s.pull[k] = s.pull[k].add(y[k].mul(Many(by)));
            }
        } else {
            s.sizes = s.sizes.add(size(e));
        }
    }
    s
}

/// The same sums for one vertex, whatever the distances.
fn one(q: &[Vec<f32>; 3], wanted: &[[f32; LANES]], i: usize) -> [f64; 7] {
    let of = |r: usize| {
        [
            q[0][r * LANES + i],
            q[1][r * LANES + i],
            q[2][r * LANES + i],
        ]
    };
    let p = of(0);
    let mut s = [0f64; 7];
    for (r, wanted) in wanted.iter().enumerate() {
        let y: [f64; 3] = std::array::from_fn(|k| f64::from(of(r + 1)[k]) - f64::from(p[k]));
        let c = (y[0] * y[0] + y[1] * y[1] + y[2] * y[2]).sqrt();
        let d = if c * c <= f64::from(NEAR) {
            c
        } else {
            2.0 * asin((c / 2.0).min(1.0))
        };
        let e = d - f64::from(wanted[i]);
        s[0] += e * e;
        s[1] += e.abs();
        s[5] += e * d;
        s[6] += d * d;
        if c > 0.0 {
            for k in 0..3 {
                s[k + 2] += y[k] / c * e;
            }
        }
    }
    s
}

/// The sums over a patch's pairs, and the pull times `by`, without its part along the vertex's normal, in place of the normals in `to`.
#[inline(always)]
pub(super) fn look<const PULL: bool>(
    pairs: &Pairs,
    at: &Near,
    by: f32,
    to: &mut [Four],
    e: &mut Energy,
) {
    let mut fours = vec![[0f32; 4]; (pairs.most + 1) * LANES];
    let mut q = lists(pairs.most + 1);
    let (mut squares, mut sizes) = ([0f64; LANES], [0f64; LANES]);
    let (mut by_distance, mut far) = ([0f64; LANES], [0f64; LANES]);
    for pack in &pairs.packs {
        let r = pack.at as usize..(pack.at + pack.rows) as usize;
        let fours = &mut fours[..(r.len() + 1) * LANES];
        fetch(at, &[pack.own], &mut fours[..LANES]);
        fetch(at, &pairs.near[r.clone()], &mut fours[LANES..]);
        turn(fours, q.each_mut().map(|l| &mut l[..]));
        let wanted = &pairs.wanted[r];
        let p = row(&q, 0);
        let mut s = rows::<PULL, false>(&q, wanted, p);
        let count = pack.count as usize;
        if s.far.0.iter().any(|&x| x > NEAR) {
            s = rows::<PULL, true>(&q, wanted, p);
        }
        if s.far.0.iter().any(|&x| x > FAR) {
            for i in 0..count {
                let t = one(&q, wanted, i);
                s.squares.0[i] = t[0] as f32;
                s.sizes.0[i] = t[1] as f32;
                s.by.0[i] = t[5] as f32;
                s.far_squares.0[i] = t[6] as f32;
                for k in 0..3 {
                    s.pull[k].0[i] = t[k + 2] as f32;
                }
            }
        }
        // (a place without a vertex holds the first one again)
        for i in count..LANES {
            s.squares.0[i] = 0.0;
            s.sizes.0[i] = 0.0;
            s.by.0[i] = 0.0;
            s.far_squares.0[i] = 0.0;
        }
        for i in 0..LANES {
            squares[i] += f64::from(s.squares.0[i]);
        }
        for i in 0..LANES {
            sizes[i] += f64::from(s.sizes.0[i]);
        }
        for i in 0..LANES {
            by_distance[i] += f64::from(s.by.0[i]);
        }
        for i in 0..LANES {
            far[i] += f64::from(s.far_squares.0[i]);
        }
        if PULL {
            for (l, &i) in pack.own.iter().enumerate().take(count) {
                let to = &mut to[usize::from(i)];
                let n = *to;
                let square = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
                let g = [s.pull[0].0[l], s.pull[1].0[l], s.pull[2].0[l]];
                let along = (g[0] * n[0] + g[1] * n[1] + g[2] * n[2])
                    / if square > 0.0 { square } else { 1.0 };
                *to = [
                    (g[0] - along * n[0]) * by,
                    (g[1] - along * n[1]) * by,
                    (g[2] - along * n[2]) * by,
                    0.0,
                ];
            }
        }
    }
    e.distance = squares.iter().sum();
    e.off = sizes.iter().sum();
    e.by = by_distance.iter().sum();
    e.far = far.iter().sum();
}
