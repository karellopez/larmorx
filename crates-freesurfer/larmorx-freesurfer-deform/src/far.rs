// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A sphere's distances to many neighbours at once (relay 82 of track D, speed; larmorx's own
//! code). `mris_sphere` keeps for each vertex its distances to some 60 others, up to 7 rings away, and
//! asks for them, their error or their pull at some 700 trial steps. [`crate::trial`] computes them one by
//! one; here a vertex's are computed several side by side, in the widest vectors the processor has
//! ([`larmorx_core::wide`]). Each number is made by the same operations in the same order, and
//! the sums are made one after another as FreeSurfer makes them: the same bits.

use larmorx_core::math::acos;
use larmorx_core::wide::{self, Kernel};

/// The neighbours worked on at a time.
const LANES: usize = 8;

/// Lists shorter than this are left to the plain loops.
pub(crate) const MANY: usize = 12;

/// A position with its length, as [`crate::trial::with_length`] makes it.
type Place = [f32; 4];
type F32s = [f32; LANES];
type F64s = [f64; LANES];

#[inline(always)]
fn f32s(f: impl Fn(usize) -> f32) -> F32s {
    let mut o = [0.0; LANES];
    for (i, x) in o.iter_mut().enumerate() {
        *x = f(i);
    }
    o
}

#[inline(always)]
fn f64s(f: impl Fn(usize) -> f64) -> F64s {
    let mut o = [0.0; LANES];
    for (i, x) in o.iter_mut().enumerate() {
        *x = f(i);
    }
    o
}

/// The angle's cosine below which `XYZApproxAngle_knownLength` takes the arccosine.
const NEAR: f32 = 0.99;

/// The distances from one vertex to up to [`LANES`] others (`[x, y, z, length]` by lane): the angle
/// between the two (`XYZApproxAngle_knownLength`) times this one's length.
#[inline(always)]
fn distances(unit: &[f64; 3], own: f32, q: &[F32s; 4]) -> F32s {
    let dot = f64s(|i| {
        (unit[0] * f64::from(q[0][i]) + unit[1] * f64::from(q[1][i])) + f64::from(q[2][i]) * unit[2]
    });
    let dot = f32s(|i| dot[i] as f32);
    let norm = f32s(|i| {
        let a = dot[i].abs();
        if a > q[3][i] { a } else { q[3][i] }
    });
    let c = f32s(|i| dot[i] / norm[i]);
    let near = f64s(|i| (2.0 * (1.0 - f64::from(c[i]))).sqrt());
    let mut angle = f32s(|i| near[i] as f32);
    if c.iter().fold(false, |any, &c| any | (c < NEAR)) {
        far_angles(&c, &mut angle);
    }
    f32s(|i| angle[i].abs() * own)
}

/// The angles of the lanes whose cosine is not near 1.
#[cold]
#[inline(never)]
fn far_angles(c: &F32s, angle: &mut F32s) {
    for (a, &c) in angle.iter_mut().zip(c) {
        if c < NEAR {
            *a = acos(f64::from(c)) as f32;
        }
    }
}

/// The unit vector of a position, as the distances take it.
#[inline(always)]
fn unit(p: Place) -> [f64; 3] {
    let inv = 1.0 / p[3];
    [p[0] * inv, p[1] * inv, p[2] * inv].map(f64::from)
}

/// The places of up to [`LANES`] neighbours by lane (a lane without one: the first's).
#[inline(always)]
fn gather(pos: &[Place], part: &[i32]) -> [F32s; 4] {
    let mut q = [[0.0f32; LANES]; 4];
    for i in 0..LANES {
        let p = pos[*part.get(i).unwrap_or(&part[0]) as usize];
        (q[0][i], q[1][i], q[2][i], q[3][i]) = (p[0], p[1], p[2], p[3]);
    }
    q
}

/// The sum over a vertex's neighbours of `(scale distance - original distance)^2`, in their order.
struct Error<'a> {
    pos: &'a [Place],
    p: Place,
    list: &'a [i32],
    orig: &'a [f32],
    scale: f64,
}

impl Kernel for Error<'_> {
    type Out = f64;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        let u = unit(self.p);
        let mut sum = 0.0f64;
        for (part, orig) in self.list.chunks(LANES).zip(self.orig.chunks(LANES)) {
            let d = distances(&u, self.p[3], &gather(self.pos, part));
            let orig = f32s(|i| orig.get(i).map_or(0.0, |x| *x));
            let delta = f64s(|i| self.scale * f64::from(d[i]) - f64::from(orig[i]));
            let sq = f64s(|i| delta[i] * delta[i]);
            for x in &sq[..part.len()] {
                sum += x;
            }
        }
        sum
    }
}

/// See [`Error`].
#[inline]
pub(crate) fn error(pos: &[Place], p: Place, (list, orig): (&[i32], &[f32]), scale: f64) -> f64 {
    assert_eq!(list.len(), orig.len(), "a distance for each neighbour");
    wide::run(Error {
        pos,
        p,
        list,
        orig,
        scale,
    })
}

/// A vertex's distances into `out`.
struct Fill<'a> {
    pos: &'a [Place],
    p: Place,
    list: &'a [i32],
    out: &'a mut [f32],
}

impl Kernel for Fill<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let u = unit(self.p);
        for (part, out) in self.list.chunks(LANES).zip(self.out.chunks_mut(LANES)) {
            let d = distances(&u, self.p[3], &gather(self.pos, part));
            out.copy_from_slice(&d[..out.len()]);
        }
    }
}

/// See [`Fill`].
#[inline]
pub(crate) fn fill(pos: &[Place], p: Place, list: &[i32], out: &mut [f32]) {
    assert_eq!(list.len(), out.len(), "a distance for each neighbour");
    wide::run(Fill { pos, p, list, out });
}

/// The sum over a vertex's neighbours of their directions times `distance - original / scale`
/// (`mrisComputeDistanceTerm`), in their order; one at no distance is left out. `at` gives a
/// neighbour's position, its original distance and its distance.
struct Pull<F> {
    p: [f32; 3],
    count: usize,
    at: F,
    scale: f32,
}

impl<F: Fn(usize) -> ([f32; 3], f32, f32)> Kernel for Pull<F> {
    type Out = [f32; 3];

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [f32; 3] {
        let mut sum = [0.0f32; 4];
        for first in (0..self.count).step_by(LANES) {
            let count = LANES.min(self.count - first);
            let mut q = [[0.0f32; LANES]; 3];
            let (mut orig, mut dt) = ([0.0f32; LANES], [0.0f32; LANES]);
            for i in 0..count {
                let ([x, y, z], o, d) = (self.at)(first + i);
                (q[0][i], q[1][i], q[2][i]) = (x, y, z);
                (orig[i], dt[i]) = (o, d);
            }
            let y = [0, 1, 2].map(|k| f32s(|i| q[k][i] - self.p[k]));
            let sq = f32s(|i| y[0][i] * y[0][i] + y[1][i] * y[1][i] + y[2][i] * y[2][i]);
            let len = f32s(|i| sq[i].sqrt());
            let s = f32s(|i| {
                if len[i] < f32::EPSILON {
                    1.0
                } else {
                    1.0 / len[i]
                }
            });
            let delta = f32s(|i| dt[i] - orig[i] / self.scale);
            let y = [0, 1, 2].map(|k| f32s(|i| y[k][i] * s[i] * delta[i]));
            for i in 0..count {
                if f64::from(sq[i]) < 1e-15 {
                    continue;
                }
                let add = [y[0][i], y[1][i], y[2][i], 0.0];
                for k in 0..4 {
                    sum[k] += add[k];
                }
            }
        }
        [sum[0], sum[1], sum[2]]
    }
}

/// See [`Pull`]: the neighbours `list` with their original distances and their distances (as many, or more
/// that are not looked at); `pos` holds x, y and z, perhaps with more behind them.
#[inline]
pub(crate) fn pull<const N: usize>(
    pos: &[[f32; N]],
    p: [f32; 3],
    list: &[i32],
    (orig, dist): (&[f32], &[f32]),
    scale: f32,
) -> [f32; 3] {
    const { assert!(N >= 3) };
    let (orig, dist) = (&orig[..list.len()], &dist[..list.len()]);
    wide::run(Pull {
        p,
        count: list.len(),
        at: |i: usize| {
            let q = &pos[list[i] as usize];
            ([q[0], q[1], q[2]], orig[i], dist[i])
        },
        scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial::{Sphere, onto, with_length};

    struct Seeded(u64);

    impl Seeded {
        /// A multiple of 1/4096 in `-1..1`.
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 40) % 8192) as f64 / 4096.0 - 1.0
        }
    }

    /// The three against the plain loops, neighbour by neighbour, at every width of this
    /// processor: near and far neighbours (the arccosine's side too), one at the vertex's own place, one
    /// opposite, lists of 1 to 70.
    #[test]
    fn many_at_once_are_one_by_one() {
        let mut x = Seeded(3);
        let mut pos: Vec<Place> = Vec::new();
        for k in 0..400 {
            // the later ones close to the first
            let spread = if k < 60 { 1.0 } else { 0.08 };
            let c = [0.3, -0.7, 0.6].map(|c| c * (1.0 - spread) + spread * x.next());
            pos.push(with_length(onto(c, 100.0)));
        }
        let here = pos[60];
        pos.push(here);
        pos.push(with_length([-here[0], -here[1], -here[2]]));
        let (mut far, mut none) = (0, 0);
        for len in 1..=70usize {
            let (list, orig): (Vec<i32>, Vec<f32>) = (0..len)
                .map(|i| {
                    let j = match i % 17 {
                        5 => 400,
                        11 => 401,
                        _ => ((x.next() + 1.0) * 199.0) as i32,
                    };
                    (j, (x.next() + 1.5) as f32 * 4.0)
                })
                .unzip();
            let (scale, v) = (1.03f64, Sphere::of(here));
            let mut d = Vec::new();
            let mut sum = 0.0f64;
            let mut to = [0.0f32; 3];
            for (&j, &orig) in list.iter().zip(&orig) {
                let q = pos[j as usize];
                let dt = v.distance(q);
                far += i32::from(dt > 14.2);
                let delta = scale * f64::from(dt) - f64::from(orig);
                sum += delta * delta;
                d.push(dt);
                let y = [q[0] - here[0], q[1] - here[1], q[2] - here[2]];
                let sq = y[0] * y[0] + y[1] * y[1] + y[2] * y[2];
                if f64::from(sq) < 1e-15 {
                    none += 1;
                    continue;
                }
                let l = sq.sqrt();
                let s = if l < f32::EPSILON { 1.0 } else { 1.0 / l };
                let delta = dt - orig / 1.03f32;
                for k in 0..3 {
                    to[k] += y[k] * s * delta;
                }
            }
            for w in wide::widths() {
                let mut got = vec![0.0f32; len];
                wide::run_at(
                    w,
                    Fill {
                        pos: &pos,
                        p: here,
                        list: &list,
                        out: &mut got,
                    },
                );
                let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                assert_eq!(bits(&got), bits(&d), "{len} at {w:?}");
                let e = Error {
                    pos: &pos,
                    p: here,
                    list: &list,
                    orig: &orig,
                    scale,
                };
                assert_eq!(
                    wide::run_at(w, e).to_bits(),
                    sum.to_bits(),
                    "{len} at {w:?}"
                );
                let p = Pull {
                    p: [here[0], here[1], here[2]],
                    count: len,
                    at: |i: usize| {
                        let q = pos[list[i] as usize];
                        ([q[0], q[1], q[2]], orig[i], d[i])
                    },
                    scale: 1.03,
                };
                assert_eq!(bits(&wide::run_at(w, p)), bits(&to), "{len} at {w:?}");
            }
        }
        assert!(far > 100 && none > 50, "{far} {none}");
        // the callers: with and without the lengths, more distances than neighbours
        let (list, orig): (Vec<i32>, Vec<f32>) = (0..23).map(|i| (i * 7, i as f32 / 3.0)).unzip();
        let three: Vec<[f32; 3]> = pos.iter().map(|p| [p[0], p[1], p[2]]).collect();
        let (d, more) = (vec![2.5f32; 23], vec![2.5f32; 30]);
        let to = pull(&pos, three[60], &list, (&orig, &d), 1.1).map(f32::to_bits);
        let same = pull(&three, three[60], &list, (&orig, &more), 1.1);
        assert_eq!(to, same.map(f32::to_bits));
    }
}
