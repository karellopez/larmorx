// SPDX-License-Identifier: Apache-2.0
//! The vertices' own numbers against a map of the sphere (`specs/freesurfer-mris-register.md` §4.3, §4.4): sixteen vertices side by side.
//!
//! The map's mean and the reciprocal of its deviation lie side by side, one row and one column more than the map has, so that no place
//! asks whether it is on an edge: behind the last column stands the last one half a turn further, behind the last row the first.

// a loop over the sixteen says so: several rows are read and written at the same place
#![allow(clippy::needless_range_loop)]

use larmorx_core::wide::{self, Kernel};

use super::Energy;
use crate::lanes::{LANES, Many, Number, Triple};
use crate::shape::Four;
use crate::threads::each;

/// `atan(t) / t - 1` over `t²`, for `t` up to `tan(pi / 8)`: fitted for this program, good to 5e-9.
const ARC: [f32; 4] = [-0.333_327_56, 0.199_718_79, -0.138_244_5, 0.079_025_84];
/// `tan(pi / 8)`.
const EIGHTH: f32 = 0.414_213_57;
/// Adding it leaves the nearest whole number in a float's last digits.
const WHOLE: f32 = 12_582_912.0;

/// A map to be fitted.
#[derive(Clone, Debug, Default)]
pub struct Chart {
    cols: usize,
    rows: usize,
    /// The map's mean and its variance, `cols + 1` columns and `rows + 1` rows.
    table: Vec<[f32; 2]>,
    /// The vertices' own numbers, by the arrangement.
    own: Vec<f32>,
}

/// The angle of `(x, y)`, from `-pi` to `pi`.
#[inline(always)]
fn atan2(y: Many, x: Many) -> Many {
    let mut r = [0f32; LANES];
    for i in 0..LANES {
        let (a, b) = (x.0[i].abs(), y.0[i].abs());
        let (small, large) = if a > b { (b, a) } else { (a, b) };
        let t = small / if large > 1e-30 { large } else { 1e-30 };
        let far = t > EIGHTH;
        let s = if far { (t - 1.0) / (t + 1.0) } else { t };
        let q = s * s;
        let p = ARC[0] + q * (ARC[1] + q * (ARC[2] + q * ARC[3]));
        let v = s
            + s * q * p
            + if far {
                std::f32::consts::FRAC_PI_4
            } else {
                0.0
            };
        let v = if a > b {
            v
        } else {
            std::f32::consts::FRAC_PI_2 - v
        };
        let v = if x.0[i] < 0.0 {
            std::f32::consts::PI - v
        } else {
            v
        };
        r[i] = if y.0[i] < 0.0 { -v } else { v };
    }
    Many(r)
}

/// Sixteen places on the map: the first pixel of each, and how far the place is from it.
struct Places {
    at: [u32; LANES],
    du: Many,
    dv: Many,
}

/// The columns and rows of sixteen places, with their fractions.
#[inline(always)]
fn coordinates(p: Triple<Many>, cols: usize, rows: usize) -> (Many, Many) {
    let across = p[0].mul(p[0]).add(p[1].mul(p[1])).sqrt();
    let u = atan2(across, p[2]).times(cols as f32 / std::f32::consts::PI);
    let mut v = atan2(p[1], p[0]).times(rows as f32 / (2.0 * std::f32::consts::PI));
    let turn = rows as f32;
    for i in 0..LANES {
        let x = v.0[i];
        v.0[i] = if x < 0.0 { x + turn } else { x };
    }
    (u, v)
}

/// Sixteen positions, the places without one at a pole.
#[inline(always)]
fn sixteen(at: &[Four]) -> Triple<Many> {
    let mut p = [Many([0.0; LANES]); 3];
    p[2] = Many([1.0; LANES]);
    for (i, q) in at.iter().enumerate().take(LANES) {
        for k in 0..3 {
            p[k].0[i] = q[k];
        }
    }
    p
}

/// Where unit positions lie on a map of `cols` columns and `rows` rows.
pub(super) fn places(at: &[Four], cols: usize, rows: usize, to: &mut [[f32; 2]]) {
    struct Lay<'a>(&'a [Four], usize, usize, &'a mut [[f32; 2]]);
    impl Kernel for Lay<'_> {
        type Out = ();
        #[inline(always)]
        fn run<const BYTES: usize>(self) {
            for (at, to) in self.0.chunks(LANES).zip(self.3.chunks_mut(LANES)) {
                let (u, v) = coordinates(sixteen(at), self.1, self.2);
                for (i, to) in to.iter_mut().enumerate() {
                    *to = [u.0[i], v.0[i]];
                }
            }
        }
    }
    wide::run(Lay(at, cols, rows, to));
}

/// Vertices to be turned about the sphere's middle, with their own numbers.
pub struct Turning {
    at: Vec<Triple<Many>>,
    own: Vec<Many>,
    /// 1 for a vertex, 0 for a place without one.
    there: Vec<Many>,
}

impl Turning {
    /// Every `each`th vertex.
    pub fn new(at: &[Four], own: &[f32], each: usize) -> Turning {
        let (at, own): (Vec<Four>, Vec<f32>) = at.iter().zip(own).step_by(each).unzip();
        let many = |x: &[f32]| {
            let mut r = [0f32; LANES];
            r[..x.len()].copy_from_slice(x);
            Many(r)
        };
        Turning {
            at: at.chunks(LANES).map(sixteen).collect(),
            own: own.chunks(LANES).map(many).collect(),
            there: own
                .chunks(LANES)
                .map(|x| many(&vec![1.0; x.len()]))
                .collect(),
        }
    }
}

impl Chart {
    /// For every angle of `a` (about z, radians), after turns by `b` about y and `g` about x (`specs/freesurfer-mris-register.md` §4.6): the
    /// sum over some vertices of the differences' sizes over the deviations.
    pub fn turned(&self, t: &Turning, [b, g]: [f64; 2], a: &[f64], threads: usize) -> Vec<f64> {
        const PIECE: usize = 256;
        let of = |x: f64| {
            let (s, c) = (larmorx_core::math::sin(x), larmorx_core::math::cos(x));
            (s as f32, c as f32)
        };
        let about = (of(b), of(g));
        let turn = self.rows as f64 / (2.0 * std::f64::consts::PI);
        let a: Vec<f32> = a.iter().map(|a| (a * turn) as f32).collect();
        let mut parts = vec![vec![0f64; a.len()]; t.at.len().div_ceil(PIECE)];
        let jobs: Vec<_> = parts.iter_mut().enumerate().collect();
        each(threads, jobs, |(k, to): (usize, &mut Vec<f64>)| {
            let r = k * PIECE..((k + 1) * PIECE).min(t.at.len());
            wide::run(Turned {
                chart: self,
                about,
                a: &a,
                at: &t.at[r.clone()],
                own: &t.own[r.clone()],
                there: &t.there[r],
                to,
            });
        });
        let mut sums = vec![0f64; a.len()];
        for p in parts {
            for (s, x) in sums.iter_mut().zip(p) {
                *s += x;
            }
        }
        sums
    }
}

struct Turned<'a> {
    chart: &'a Chart,
    about: ((f32, f32), (f32, f32)),
    /// In rows of the map.
    a: &'a [f32],
    at: &'a [Triple<Many>],
    own: &'a [Many],
    there: &'a [Many],
    to: &'a mut [f64],
}

impl Kernel for Turned<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let c = self.chart;
        let ((sb, cb), (sg, cg)) = self.about;
        let whole = c.rows as f32;
        for ((p, own), there) in self.at.iter().zip(self.own).zip(self.there) {
            let [x, y, z] = *p;
            let (y1, z1) = (y.times(cg).sub(z.times(sg)), y.times(sg).add(z.times(cg)));
            let (x2, z2) = (x.times(cb).sub(z1.times(sb)), x.times(sb).add(z1.times(cb)));
            let (u, v) = coordinates([x2, y1, z2], c.cols, c.rows);
            for (&a, to) in self.a.iter().zip(self.to.iter_mut()) {
                let mut w = v;
                for i in 0..LANES {
                    let x = v.0[i] - a;
                    let x = if x < 0.0 { x + whole } else { x };
                    w.0[i] = if x >= whole { x - whole } else { x };
                }
                let (t, over) = c.read::<true>(&c.near(u, w));
                let d = own.sub(t).mul(one_over(over)).mul(*there);
                *to += f64::from(d.0.iter().map(|d| d.abs()).sum::<f32>());
            }
        }
    }
}

/// One over the deviation, from the variance; a deviation of 0 counts as 4.
#[inline(always)]
fn one_over(variance: Many) -> Many {
    let mut over = [0f32; LANES];
    for i in 0..LANES {
        let d = variance.0[i].max(0.0).sqrt();
        over[i] = 1.0 / if d < f32::EPSILON { 4.0 } else { d };
    }
    Many(over)
}

impl Chart {
    /// The map `mean` and `variance` of `cols` columns, and a number a vertex by the arrangement.
    pub fn new(cols: usize, mean: &[f32], variance: &[f32], own: Vec<f32>) -> Chart {
        let rows = mean.len() / cols;
        let mut table = Vec::with_capacity((cols + 1) * (rows + 1));
        for v in 0..=rows {
            let v = v % rows;
            let of = |i: usize| [mean[i], variance[i]];
            table.extend((v * cols..(v + 1) * cols).map(of));
            table.push(of((v + rows / 2) % rows * cols + cols - 1));
        }
        Chart {
            cols,
            rows,
            table,
            own,
        }
    }

    #[inline(always)]
    fn places(&self, p: Triple<Many>) -> Places {
        let (u, v) = coordinates(p, self.cols, self.rows);
        self.near(u, v)
    }

    /// The vertices' own numbers.
    pub fn own(&self) -> &[f32] {
        &self.own
    }

    /// The pixels before some columns and rows.
    #[inline(always)]
    fn near(&self, u: Many, v: Many) -> Places {
        let (most_u, most_v) = ((self.cols - 1) as f32, (self.rows - 1) as f32);
        let mut to = Places {
            at: [0; LANES],
            du: u,
            dv: v,
        };
        let wide = self.cols as f32 + 1.0;
        for i in 0..LANES {
            let (u, v) = (u.0[i], v.0[i]);
            // (a whole number may fall to either side: the pixels say the same)
            let floor = |x: f32, most: f32| {
                let n = (x - 0.5 + WHOLE) - WHOLE;
                let n = if n > 0.0 { n } else { 0.0 };
                if n < most { n } else { most }
            };
            let (a, b) = (floor(u, most_u), floor(v, most_v));
            to.du.0[i] = u - a;
            to.dv.0[i] = v - b;
            to.at[i] = (b * wide + a + WHOLE).to_bits() & 0x3f_ffff;
        }
        to
    }

    /// The mean, and the variance, at sixteen places.
    #[inline(always)]
    fn read<const BOTH: bool>(&self, p: &Places) -> (Many, Many) {
        let wide = self.cols + 1;
        let mut four = [[[0f32; LANES]; 2]; 4];
        for i in 0..LANES {
            let at = p.at[i] as usize;
            for (k, off) in [0, 1, wide, wide + 1].into_iter().enumerate() {
                let c = self.table.get(at + off).copied().unwrap_or_default();
                four[k][0][i] = c[0];
                four[k][1][i] = c[1];
            }
        }
        let mix = |f: usize| {
            let mut r = [0f32; LANES];
            for i in 0..LANES {
                let (du, dv) = (p.du.0[i], p.dv.0[i]);
                let low = four[0][f][i] + du * (four[1][f][i] - four[0][f][i]);
                let high = four[2][f][i] + du * (four[3][f][i] - four[2][f][i]);
                r[i] = low + dv * (high - low);
            }
            Many(r)
        };
        let mean = mix(0);
        (mean, if BOTH { mix(1) } else { mean })
    }

    /// The errors of the vertices from `first` on, whose unit positions are `at`, and, `PULL`, `weight` times what lowers them, added to
    /// `to` (in radii). `step`: how far to either side the map's slope is taken, in radii.
    #[inline(always)]
    pub(super) fn look<const PULL: bool>(
        &self,
        first: usize,
        at: &[Four],
        weight: f32,
        step: f32,
        to: &mut [Four],
        e: &mut Energy,
    ) {
        let own = &self.own[first..first + at.len()];
        let mut sum = [0f64; LANES];
        for (j, (at, own)) in at.chunks(LANES).zip(own.chunks(LANES)).enumerate() {
            let mut p = [Many([0.0; LANES]); 3];
            p[2] = Many([1.0; LANES]);
            let mut c = Many([0.0; LANES]);
            for (i, (q, x)) in at.iter().zip(own).enumerate() {
                for k in 0..3 {
                    p[k].0[i] = q[k];
                }
                c.0[i] = *x;
            }
            let (t, v) = self.read::<true>(&self.places(p));
            let over = one_over(v);
            let off = c.sub(t);
            let d = off.mul(over);
            let d = d.mul(d);
            for i in 0..at.len() {
                sum[i] += f64::from(d.0[i]);
            }
            if PULL {
                let (a, b) = across(p);
                let slope = |e: Triple<Many>| {
                    let there = |by: f32| {
                        let q = [0, 1, 2].map(|k| p[k].add(e[k].times(by)));
                        self.read::<false>(&self.places(q)).0
                    };
                    there(step).sub(there(-step))
                };
                let (sa, sb) = (slope(a), slope(b));
                // (the slope over the 2 `step` it was taken over, a radius being the map's millimetres' measure)
                let by = off.mul(over).times(weight / (2.0 * step));
                let to = &mut to[j * LANES..j * LANES + at.len()];
                let move_ = [0, 1, 2].map(|k| a[k].mul(sa).add(b[k].mul(sb)).mul(by));
                for (i, to) in to.iter_mut().enumerate() {
                    for k in 0..3 {
                        to[k] += move_[k].0[i];
                    }
                }
            }
        }
        e.correlation = sum.iter().sum();
    }
}

/// Two directions across a unit vector and each other (Duff and others, 2017, "Building an orthonormal basis, revisited").
#[inline(always)]
fn across(n: Triple<Many>) -> (Triple<Many>, Triple<Many>) {
    let none = Many([0.0; LANES]);
    let (mut a, mut b) = ([none; 3], [none; 3]);
    for i in 0..LANES {
        let [x, y, z] = [n[0].0[i], n[1].0[i], n[2].0[i]];
        let s = if z < 0.0 { -1.0 } else { 1.0 };
        let q = -1.0 / (s + z);
        let r = x * y * q;
        a[0].0[i] = 1.0 + s * x * x * q;
        a[1].0[i] = s * r;
        a[2].0[i] = -s * x;
        b[0].0[i] = r;
        b[1].0[i] = s + y * y * q;
        b[2].0[i] = -y;
    }
    (a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles() {
        for k in 0..4000 {
            let a = f64::from(k) * 0.001_570_7 - std::f64::consts::PI + 1e-4;
            let (s, c) = a.sin_cos();
            let v = atan2(Many([s as f32; LANES]), Many([c as f32; LANES]));
            assert!((f64::from(v.0[3]) - a).abs() < 4e-7, "{a}");
        }
    }

    #[test]
    fn a_plain_map_is_read_back() {
        // the mean is the row, the variance the column and one
        let (cols, rows) = (8, 16);
        let mean: Vec<f32> = (0..cols * rows).map(|i| (i / cols) as f32).collect();
        let var: Vec<f32> = (0..cols * rows).map(|i| (i % cols) as f32 + 1.0).collect();
        let c = Chart::new(cols, &mean, &var, vec![0.0]);
        let (phi, theta) = (1.1f64, 2.3f64);
        let q = [phi.sin() * theta.cos(), phi.sin() * theta.sin(), phi.cos()];
        let p = q.map(|c| Many([c as f32; LANES]));
        let (m, v) = c.read::<true>(&c.places(p));
        let pi = std::f64::consts::PI;
        assert!((f64::from(m.0[5]) - theta * 16.0 / (2.0 * pi)).abs() < 1e-4);
        assert!((f64::from(v.0[5]) - 1.0 - phi * 8.0 / pi).abs() < 1e-4);
    }
}
