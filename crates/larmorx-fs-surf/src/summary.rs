// SPDX-License-Identifier: Apache-2.0
//! The four lines about a surface's triangles, their corners, edges and folds (`specs/freesurfer-surfio.md` §115, §116), quickly.
//!
//! FreeSurfer works them out in the x87's extended numbers, which a program has to imitate one operation after the other: a third of a second
//! for a head. The lines show five or six decimals. Here every number is a double with a bound on how far it is from FreeSurfer's; the few
//! whose bound says little (a fold of nearly 0 degrees, a triangle that is nearly a line) are worked out in extended numbers. When both ends of
//! what a sum may be are printed alike, that is FreeSurfer's text; when one is not, there is no answer, and the caller goes the long way.

use larmorx_core::math;
use larmorx_core::wide::{self, Kernel};
use larmorx_core::x87::F80;
use larmorx_fs_core::clib::printf::sprintf_f64;

use crate::shape::{Four, Shape};
use crate::threads::{each, pieces};

type Point = [f64; 3];

/// The faces or vertices of one job, and of one sum: the fewer numbers a sum has, the smaller its rounding.
const PIECE: usize = 4096;
/// More than the rounding of a cosine between two unit vectors that were divided by their lengths in doubles (17 times 2^-53).
const COSINE: f64 = 4e-15;
/// More than the error of [`angles`], in radians, and of the two operations that make degrees of it.
const ANGLE: f64 = 1e-14;
/// Cosines nearer to 1 or -1 than this are not asked for an angle in doubles.
const FLAT: f64 = 1e-8;
/// More than what the sums' own rounding can be, as a part of them: some 4,200 additions, and FreeSurfer's in extended numbers.
const SUMS: f64 = 2e-12;

/// What is known of a list: sums of its numbers and of their squares, of the bounds and of theirs, the ends its least and greatest number lie
/// between.
#[derive(Clone, Copy, Debug)]
struct Known {
    count: usize,
    sum: f64,
    squares: f64,
    off: f64,
    off_squares: f64,
    low: [f64; 2],
    high: [f64; 2],
}

impl Default for Known {
    fn default() -> Known {
        Known {
            count: 0,
            sum: 0.0,
            squares: 0.0,
            off: 0.0,
            off_squares: 0.0,
            low: [f64::INFINITY; 2],
            high: [f64::NEG_INFINITY; 2],
        }
    }
}

impl Known {
    /// A number known to `off`.
    #[inline(always)]
    fn take(&mut self, x: f64, off: f64) {
        self.count += 1;
        self.sum += x;
        self.squares += x * x;
        self.off += off;
        self.off_squares += off * off;
        for (k, x) in [x - off, x + off].into_iter().enumerate() {
            self.low[k] = if x < self.low[k] { x } else { self.low[k] };
            self.high[k] = if x > self.high[k] { x } else { self.high[k] };
        }
    }

    fn join(&mut self, o: &Known) {
        self.count += o.count;
        self.sum += o.sum;
        self.squares += o.squares;
        self.off += o.off;
        self.off_squares += o.off_squares;
        for k in 0..2 {
            self.low[k] = self.low[k].min(o.low[k]);
            self.high[k] = self.high[k].max(o.high[k]);
        }
    }

    /// The list's line, when it is sure.
    fn line(&self, name: &str) -> Option<String> {
        let n = self.count as f64;
        let (mean, square) = (self.sum / n, self.squares / n);
        let off = self.off / n + SUMS * mean;
        let spread = (square - mean * mean).sqrt();
        let spread_off = (self.off_squares / n).sqrt() + 2.0 * SUMS * square / spread;
        // (the derivative the bound is made with holds for a small part of the spread; a number that is none ends here too)
        let sound = spread_off < 1e-3 * spread && off.is_finite();
        if !sound {
            return None;
        }
        let end = |far: f64, k: usize| {
            let of = [
                mean + far * off,
                spread + far * spread_off,
                self.low[k],
                self.high[k],
            ];
            told_as(name, self.count, of)
        };
        let line = end(-1.0, 0);
        (line == end(1.0, 1)).then_some(line)
    }
}

/// A list's line: how many, the mean, the spread, the least and the greatest.
fn told_as(name: &str, count: usize, [mean, spread, low, high]: [f64; 4]) -> String {
    let text = |form: &[u8], x: f64| String::from_utf8_lossy(&sprintf_f64(form, x)).into_owned();
    format!(
        "{name}{count:7} {} {} {} {}\n",
        text(b"%8.5f", mean),
        text(b"%8.5f", spread),
        text(b"%8.6f", low),
        text(b"%8.4f", high)
    )
}

#[inline(always)]
fn less(a: &Four, b: &Four) -> Point {
    std::array::from_fn(|k| f64::from(a[k]) - f64::from(b[k]))
}

#[inline(always)]
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline(always)]
fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The same in extended numbers, as FreeSurfer has them.
mod exact {
    use super::{F80, Four, Point, math};

    fn less(a: &Four, b: &Four) -> [F80; 3] {
        std::array::from_fn(|k| F80::from_f32(a[k]) - F80::from_f32(b[k]))
    }

    fn length(v: [F80; 3]) -> F80 {
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    }

    fn degrees(dot: f64) -> f64 {
        math::acos(dot) * 180.0 / std::f64::consts::PI
    }

    /// The angle at `p` between the ways to `a` and `b`.
    #[cold]
    pub fn corner(p: &Four, a: &Four, b: &Four) -> f64 {
        let [u, v]: [Point; 2] = [a, b].map(|q| {
            let d = less(q, p);
            let long = length(d);
            if long == F80::ZERO {
                [0.0; 3]
            } else {
                d.map(|c| (c / long).to_f64())
            }
        });
        degrees((u[0] * v[0] + 0.0) + u[1] * v[1] + v[2] * u[2])
    }

    fn normal([p, q, r]: [&Four; 3]) -> Point {
        let (a, b) = (less(q, p), less(r, q));
        let c = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let long = length(c);
        c.map(|c| (c / long).to_f64())
    }

    /// The angle between two faces' normals.
    #[cold]
    pub fn fold(one: [&Four; 3], two: [&Four; 3]) -> f64 {
        let (a, b) = (normal(one), normal(two));
        let [x, y, z]: [F80; 3] =
            std::array::from_fn(|k| F80::from_f64(a[k]) * F80::from_f64(b[k]));
        degrees((x + y + z).to_f64().clamp(-1.0, 1.0))
    }
}

/// `asin(t) / t` in powers of `t²`, enough of them for `t` up to a half.
const TERMS: usize = 21;
const SERIES: [f64; TERMS] = {
    let mut c = [1.0; TERMS];
    let mut k = 1;
    while k < TERMS {
        let odd = (2 * k - 1) as f64;
        c[k] = c[k - 1] * odd * odd / ((2 * k) as f64 * (2 * k + 1) as f64);
        k += 1;
    }
    c
};

/// The angles of cosines, in radians, to 2e-15.
struct Angles<'a>(&'a mut [f64]);

impl Kernel for Angles<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const HALF: f64 = std::f64::consts::FRAC_PI_2;
        for x in self.0 {
            let a = x.abs();
            let near = a > 0.5;
            let t = if near { ((1.0 - a) * 0.5).sqrt() } else { a };
            let z = t * t;
            let mut s = SERIES[TERMS - 1];
            for k in (0..TERMS - 1).rev() {
                s = s * z + SERIES[k];
            }
            let s = s * t;
            let r = if near { 2.0 * s } else { HALF - s };
            *x = if *x < 0.0 { 2.0 * HALF - r } else { r };
        }
    }
}

/// Cosines with their bounds, waiting to be made angles.
struct Cosines {
    of: Vec<f64>,
    off: Vec<f64>,
    known: Known,
}

impl Cosines {
    const ROOM: usize = 512;

    fn new() -> Cosines {
        Cosines {
            of: Vec::with_capacity(Cosines::ROOM),
            off: Vec::with_capacity(Cosines::ROOM),
            known: Known::default(),
        }
    }

    /// The cosine `c`, known to `off`; `exact` its angle in degrees when that is too little.
    #[inline(always)]
    fn take(&mut self, c: f64, off: f64, exact: impl FnOnce() -> f64) {
        let left = 1.0 - c.abs();
        if left > FLAT && left > 100.0 * off {
            self.of.push(c);
            // (the slope of the arc at the far end of the bound: less than a hundredth more than here)
            self.off.push(1.01 * off / (left * (2.0 - left)).sqrt());
            if self.of.len() == Cosines::ROOM {
                self.empty();
            }
        } else {
            self.known.take(exact(), 0.0);
        }
    }

    fn empty(&mut self) {
        const DEGREES: f64 = 180.0 / std::f64::consts::PI;
        wide::run(Angles(&mut self.of));
        for (a, off) in self.of.iter().zip(&self.off) {
            self.known.take(a * DEGREES, (off + ANGLE) * DEGREES);
        }
        self.of.clear();
        self.off.clear();
    }

    fn known(mut self) -> Known {
        self.empty();
        self.known
    }
}

/// The lines, or none when a digit is in doubt. The corners are those of the vertices at `before` (none: no side has a direction), the folds
/// those of the vertices at `folded`.
pub fn lines(s: &Shape, before: Option<&[Four]>, folded: &[Four]) -> Option<String> {
    let faces = s.mesh.faces();
    // (a face's normal, and the bound on it)
    let mut normals = vec![[0f64; 4]; faces.len()];
    let mut parts = vec![[Known::default(); 2]; faces.len().div_ceil(PIECE)];
    let jobs: Vec<_> = normals
        .chunks_mut(PIECE)
        .zip(&mut parts)
        .enumerate()
        .collect();
    type Job<'a> = (usize, (&'a mut [[f64; 4]], &'a mut [Known; 2]));
    each(s.threads, jobs, |(piece, (normals, known)): Job| {
        let first = piece * PIECE;
        let mut corners = Cosines::new();
        for (k, (f, normal)) in faces[first..].iter().zip(normals).enumerate() {
            known[0].take(f64::from(s.face[first + k][3]), 0.0);
            let p = f.map(|v| &folded[v as usize]);
            let (a, b) = (less(p[1], p[0]), less(p[2], p[1]));
            let c = cross(a, b);
            let over = 1.0 / dot(c, c).sqrt();
            let off = 3e-15 * (dot(a, a) * dot(b, b)).sqrt() * over + 1e-15;
            *normal = [c[0] * over, c[1] * over, c[2] * over, off];
            let Some(before) = before else {
                continue;
            };
            let p = f.map(|v| &before[v as usize]);
            let sides = [less(p[1], p[0]), less(p[2], p[1]), less(p[0], p[2])];
            let sides = sides.map(|d| {
                let long = dot(d, d).sqrt();
                let over = if long > 0.0 { 1.0 / long } else { 0.0 };
                d.map(|c| c * over)
            });
            for k in 0..3 {
                let (next, last) = ((k + 1) % 3, (k + 2) % 3);
                let c = -dot(sides[k], sides[last]);
                corners.take(c, COSINE, || exact::corner(p[k], p[next], p[last]));
            }
        }
        known[1] = corners.known();
    });
    let mut more = vec![[Known::default(); 2]; s.vertices().div_ceil(PIECE)];
    each(s.threads, pieces(&mut more, 1), |(piece, to)| {
        let first = piece * PIECE;
        let mut lengths = Known::default();
        let mut folds = Cosines::new();
        for v in first..(first + PIECE).min(s.vertices()) {
            for &w in s.rings.within(v, 1) {
                if (w as usize) < v {
                    continue;
                }
                let d = less(&s.at[w as usize], &s.at[v]);
                let long = dot(d, d).sqrt();
                lengths.take(long, 1e-15 * long);
                let mut both = s.mesh.corners().of(v).iter().map(|c| c.face());
                let mut next = || both.find(|&f| faces[f].contains(&w)).unwrap_or(0);
                let (one, two) = (next(), next());
                let (a, b) = (normals[one], normals[two]);
                let c = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                let corners = |f: usize| faces[f].map(|v| &folded[v as usize]);
                folds.take(c, a[3] + b[3] + COSINE, || {
                    exact::fold(corners(one), corners(two))
                });
            }
        }
        to[0] = [lengths, folds.known()];
    });
    let all = |parts: &[[Known; 2]], k: usize| {
        let mut known = Known::default();
        for p in parts {
            known.join(&p[k]);
        }
        known
    };
    let mut told = all(&parts, 0).line("Area   ")?;
    // (between sides without a direction every angle is a right one)
    told += &match before {
        Some(_) => all(&parts, 1).line("Corner ")?,
        None => told_as("Corner ", 3 * faces.len(), [90.0, 0.0, 90.0, 90.0]),
    };
    told += &all(&more, 0).line("Edge   ")?;
    told += &all(&more, 1).line("Hinge  ")?;
    Some(told)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_of_cosines() {
        let list: Vec<f64> = (0..=4000).map(|k| f64::from(k) / 2000.0 - 1.0).collect();
        let mut of = list.clone();
        wide::run(Angles(&mut of));
        for (c, a) in list.iter().zip(of) {
            assert!((a - math::acos(*c)).abs() < 2e-15, "{c}: {a}");
        }
    }
}
