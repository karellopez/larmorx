// SPDX-License-Identifier: Apache-2.0
//! The terms a surface is moved by, as FreeSurfer's programs add them up vertex by vertex (`specs/mris_inflate.md` §4, §5;
//! `specs/mris_smooth.md` §5): the pull towards the original distances, the springs between neighbours, the momentum's step,
//! and how folded a surface is. Each vertex's part reads nothing another vertex writes, so the threads do not change a bit;
//! the few sums over all vertices run in the file's order.
//!
//! These work on any [`Shape`], ripped vertices and numbers that are none included. A program that repeats the same few terms
//! many times has its own loop over [`crate::packs`].

use larmorx_fs_core::process::Process;

use crate::real::{Exact, Plain, Real, less, three};
use crate::shape::{Four, Shape, form};
use crate::threads::{each, pieces};

type E = Exact;

/// `FLT_EPSILON` as a double, below which FreeSurfer takes a number for 0.
const SMALL: f64 = f32::EPSILON as f64;
/// Below this a squared distance is none.
const NOTHING: f64 = 1e-15;
/// The vertices of one job.
const PIECE: usize = 1024;

/// `|v| < FLT_EPSILON`.
#[inline(always)]
fn none(v: f64) -> bool {
    v.abs() < SMALL
}

/// A term of one vertex: what it makes of the vertex's step so far.
trait Term: Sync {
    fn at<R: Real>(&self, s: &Shape, v: usize, d: Four) -> Four;
}

#[inline(always)]
fn add3<R: Real>(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [R::add(a[0], b[0]), R::add(a[1], b[1]), R::add(a[2], b[2])]
}

/// `(a.x b.x + a.y b.y) + a.z b.z`.
#[inline(always)]
fn dot<R: Real>(a: [f32; 3], b: [f32; 3]) -> f32 {
    R::add(
        R::add(R::mul(a[0], b[0]), R::mul(a[1], b[1])),
        R::mul(a[2], b[2]),
    )
}

#[inline(always)]
fn times<R: Real>(a: [f32; 3], by: f32) -> [f32; 3] {
    a.map(|c| R::mul(c, by))
}

#[inline(always)]
fn four(a: [f32; 3]) -> Four {
    [a[0], a[1], a[2], 0.0]
}

/// The sum of the offsets to vertex `v`'s first ring, and how many there are.
#[inline(always)]
fn offsets<R: Real>(s: &Shape, v: usize) -> ([f32; 3], usize) {
    let p = three(&s.at[v]);
    let (mut sum, mut n) = ([0f32; 3], 0);
    for &w in s.rings.within(v, 1) {
        let w = w as usize;
        if !s.is_ripped(w) {
            sum = add3::<R>(sum, less::<R>(three(&s.at[w]), p));
            n += 1;
        }
    }
    (sum, n)
}

/// The pull towards the original distances.
struct Pull {
    weight: f32,
    scale: f32,
}

impl Term for Pull {
    #[inline(always)]
    fn at<R: Real>(&self, s: &Shape, v: usize, d: Four) -> Four {
        let places = s.rings.places(v, s.rings.used(v));
        if places.is_empty() {
            return d;
        }
        let of = |l: &crate::shape::Distances, i: usize| match l.values() {
            Some(x) if l.has(v) => x[i],
            _ => 0.0,
        };
        let p = three(&s.at[v]);
        let mut sum = [0f32; 3];
        for i in places {
            let w = s.rings.items[i] as usize;
            if s.is_ripped(w) {
                continue;
            }
            let d0 = R::div(of(&s.original_distance, i), self.scale);
            let e = R::sub(of(&s.distance, i), d0);
            let y = less::<R>(three(&s.at[w]), p);
            let square = dot::<R>(y, y);
            if R::wide(square).abs() < NOTHING {
                continue;
            }
            let l = R::sqrt(square);
            let by = if l.abs() < f32::EPSILON {
                1.0
            } else {
                R::div(1.0, l)
            };
            sum = add3::<R>(times::<R>(times::<R>(y, by), e), sum);
        }
        let sum = times::<R>(sum, R::div(1.0, s.mean_neighbours));
        let n = three(&s.normal[v]);
        let c = dot::<R>(n, sum);
        let sum = add3::<R>(sum, times::<R>(n, -c));
        four(add3::<R>(three(&d), sum.map(|c| R::mul(self.weight, c))))
    }
}

/// The mean offset to the neighbours times the spring's scale and weight.
struct Spring {
    weight: f64,
    scale: f32,
}

impl Term for Spring {
    #[inline(always)]
    fn at<R: Real>(&self, s: &Shape, v: usize, d: Four) -> Four {
        if s.border[v] && s.area[v] >= 0.0 {
            return d;
        }
        let (mut sum, n) = offsets::<R>(s, v);
        if n > 0 {
            sum = sum.map(|c| R::div(R::mul(self.scale, c), n as f32));
        }
        let sum = sum.map(|c| R::narrow(R::mul64(R::wide(c), self.weight)));
        four(add3::<R>(three(&d), sum))
    }
}

/// The part along the normal of the mean offset to the neighbours, or what is left of it without that part.
struct Along {
    weight: f64,
    tangential: bool,
}

impl Term for Along {
    #[inline(always)]
    fn at<R: Real>(&self, s: &Shape, v: usize, d: Four) -> Four {
        if self.tangential && s.border[v] && s.area[v] >= 0.0 {
            return d;
        }
        let (mut mean, count) = offsets::<R>(s, v);
        if count > 0 {
            mean = mean.map(|c| R::div(c, count as f32));
        }
        let n = three(&s.normal[v]);
        let c = dot::<R>(mean, n);
        let part: [f32; 3] = std::array::from_fn(|k| {
            R::narrow(if self.tangential {
                R::mul64(self.weight, R::wide(R::sub(mean[k], R::mul(c, n[k]))))
            } else {
                R::mul64(R::mul64(self.weight, R::wide(c)), R::wide(n[k]))
            })
        });
        four(add3::<R>(three(&d), part))
    }
}

/// A vertex below its neighbours pushed out along its normal.
struct Hollow {
    weight: f64,
}

impl Term for Hollow {
    #[inline(always)]
    fn at<R: Real>(&self, s: &Shape, v: usize, d: Four) -> Four {
        let (mut mean, count) = offsets::<R>(s, v);
        if count > 0 {
            mean = mean.map(|c| R::div(c, count as f32));
        }
        let n = three(&s.normal[v]);
        let c = dot::<R>(mean, n);
        let c = if c < 0.0 { 0.0 } else { c };
        four(std::array::from_fn(|k| {
            let t = R::wide(R::mul(c, n[k]));
            R::narrow(R::add64(R::wide(d[k]), R::mul64(self.weight, t)))
        }))
    }
}

/// The pull towards a sphere of radius `radius` around `centre`.
struct Sphere {
    weight: f64,
    radius: f32,
    centre: [f32; 3],
}

impl Term for Sphere {
    #[inline(always)]
    fn at<R: Real>(&self, s: &Shape, v: usize, d: Four) -> Four {
        let x = less::<R>(three(&s.at[v]), self.centre);
        let r = R::sqrt(dot::<R>(x, x));
        if r.abs() < f32::EPSILON {
            return d;
        }
        let f = R::wide(R::div(R::sub(self.radius, r), self.radius));
        let by = R::mul64(f, self.weight);
        four(std::array::from_fn(|k| {
            R::narrow(R::add64(
                R::wide(d[k]),
                R::mul64(by, R::wide(R::div(x[k], r))),
            ))
        }))
    }
}

/// The vertices' tangent planes: two unit vectors each (`mrisComputeTangentPlanes`).
pub type Planes = Vec<[[f32; 3]; 2]>;

/// The axes of the plane across `n`.
fn plane<R: Real>(n: [f32; 3]) -> [[f32; 3]; 2] {
    let across = |a: [f32; 3], b: [f32; 3]| {
        [
            R::sub(R::mul(b[2], a[1]), R::mul(a[2], b[1])),
            R::sub(R::mul(a[2], b[0]), R::mul(a[0], b[2])),
            R::sub(R::mul(a[0], b[1]), R::mul(a[1], b[0])),
        ]
    };
    let unit = |v: [f32; 3]| {
        let len = R::sqrt(R::add(
            R::add(R::mul(v[1], v[1]), R::mul(v[0], v[0])),
            R::mul(v[2], v[2]),
        ));
        let s = if len.abs() < f32::EPSILON {
            1.0
        } else {
            R::div(1.0, len)
        };
        [R::mul(v[0], s), R::mul(v[1], s), R::mul(s, v[2])]
    };
    let mut e1 = across(n, [n[1], n[2], n[0]]);
    if R::sqrt(dot::<R>(e1, e1)) < 0.001 {
        e1 = across(n, [n[1], -n[2], n[0]]);
    }
    let e2 = across(n, e1);
    [unit(e1), unit(e2)]
}

/// The axes of the plane across `n`, none of them NaN by another machine's rules.
pub(crate) fn plane_of(n: [f32; 3]) -> [[f32; 3]; 2] {
    let p = plane::<Plain>(n);
    if p.iter().flatten().any(|c| c.is_nan()) {
        plane::<Exact>(n)
    } else {
        p
    }
}

impl Shape {
    /// The sum of the offsets to a vertex's first ring, and how many there are.
    pub fn offsets_around(&self, v: usize) -> ([f32; 3], usize) {
        offsets::<E>(self, v)
    }

    /// A term of every vertex there is, added to `steps`.
    fn term(&self, steps: &mut [Four], t: &impl Term) {
        assert_eq!(steps.len(), self.vertices(), "a step per vertex");
        each(self.threads, pieces(steps, PIECE), |(first, steps)| {
            for (k, d) in steps.iter_mut().enumerate() {
                let v = first + k;
                if self.is_ripped(v) {
                    continue;
                }
                let new = t.at::<Plain>(self, v, *d);
                *d = if new.iter().any(|c| c.is_nan()) {
                    t.at::<Exact>(self, v, *d)
                } else {
                    new
                };
            }
        });
    }

    /// How much longer the original distances were on a surface of the same area (`METRIC_SCALE`).
    pub fn distance_scale(&self) -> f32 {
        let t = &self.totals;
        if self.is_patch() {
            return 1.0;
        }
        let whole = E::sqrt(E::div(t.original_area, t.area));
        if matches!(self.kind, form::SPHERE | form::PARAMETERIZED_SPHERE) {
            return whole;
        }
        if t.negative_area < t.area {
            E::sqrt(E::div(t.original_area, E::sub(t.area, t.negative_area)))
        } else {
            whole
        }
    }

    /// The springs' scale.
    pub fn spring_scale(&self) -> f32 {
        if self.is_patch() {
            return 1.0;
        }
        E::sqrt(E::div(self.totals.original_area, self.totals.area))
    }

    /// Marked a patch, or one by its kind.
    pub fn is_patch(&self) -> bool {
        self.patch
    }

    /// The pull towards the original distances, without its part along the normals (`mrisComputeDistanceTerm`).
    pub fn pull_to_distances(&self, steps: &mut [Four], weight: f32) {
        if E::wide(weight).abs() < NOTHING {
            return;
        }
        self.term(
            steps,
            &Pull {
                weight,
                scale: self.distance_scale(),
            },
        );
    }

    /// The normalized springs (`mrisComputeNormalizedSpringTerm`): the scaled mean offset to the neighbours, less the mean of
    /// its part along the normals over all vertices.
    pub fn normalized_springs(&self, steps: &mut [Four], weight: f64) {
        if none(weight) {
            return;
        }
        let k = self.spring_scale();
        let mut along = vec![None; self.vertices()];
        let jobs = pieces(steps, PIECE)
            .into_iter()
            .zip(along.chunks_mut(PIECE))
            .collect();
        each(
            self.threads,
            jobs,
            |((first, steps), along): ((usize, &mut [Four]), &mut [Option<f64>])| {
                fn one<R: Real>(
                    s: &Shape,
                    v: usize,
                    d: Four,
                    k: f32,
                    weight: f64,
                ) -> Option<(Four, f64)> {
                    let (sum, n) = offsets::<R>(s, v);
                    (n > 0).then(|| {
                        let sum = times::<R>(sum, R::div(k, n as f32));
                        let along = R::mul64(weight, R::wide(dot::<R>(three(&s.normal[v]), sum)));
                        let d = std::array::from_fn(|k| {
                            R::narrow(R::add64(R::wide(d[k]), R::mul64(weight, R::wide(sum[k]))))
                        });
                        (four(d), along)
                    })
                }
                for (i, (d, along)) in steps.iter_mut().zip(along).enumerate() {
                    let v = first + i;
                    if self.is_ripped(v) {
                        continue;
                    }
                    let mut new = one::<Plain>(self, v, *d, k, weight);
                    if new.is_some_and(|(d, a)| a.is_nan() || d.iter().any(|c| c.is_nan())) {
                        new = one::<Exact>(self, v, *d, k, weight);
                    }
                    if let Some((new, a)) = new {
                        (*d, *along) = (new, Some(a));
                    }
                }
            },
        );
        let mut sum = 0.0;
        let mut there = 0i32;
        for v in self.in_file_order() {
            there += i32::from(!self.is_ripped(v));
            if let Some(a) = along[v] {
                sum = E::add64(sum, a);
            }
        }
        let mean = E::narrow(E::div64(sum, f64::from(there)));
        for (v, d) in steps.iter_mut().enumerate() {
            if !self.is_ripped(v) {
                let n = self.normal[v];
                *d = four(std::array::from_fn(|k| E::sub(d[k], E::mul(mean, n[k]))));
            }
        }
    }

    /// The springs (`mrisComputeSpringTerm`).
    pub fn springs(&self, steps: &mut [Four], weight: f64) {
        if !none(weight) {
            let scale = self.spring_scale();
            self.term(steps, &Spring { weight, scale });
        }
    }

    /// The springs' part along the normals (`mrisComputeNormalSpringTerm`).
    pub fn normal_springs(&self, steps: &mut [Four], weight: f64) {
        if !none(weight) {
            let tangential = false;
            self.term(steps, &Along { weight, tangential });
        }
    }

    /// The springs' part across the normals (`mrisComputeTangentialSpringTerm`).
    pub fn tangential_springs(&self, steps: &mut [Four], weight: f64) {
        if !none(weight) {
            let tangential = true;
            self.term(steps, &Along { weight, tangential });
        }
    }

    /// Hollows pushed out (`mrisComputeConvexityTerm`, `specs/mris_sphere.md` §3).
    pub fn push_hollows(&self, steps: &mut [Four], weight: f64) {
        if !none(weight) {
            self.term(steps, &Hollow { weight });
        }
    }

    /// The same push outwards for every vertex, along its normal (`mris_sphere -expand`).
    pub fn push_outwards(&self, steps: &mut [Four], weight: f64) {
        if none(weight) {
            return;
        }
        for (v, d) in steps.iter_mut().enumerate() {
            if !self.is_ripped(v) {
                for (d, n) in d.iter_mut().zip(three(&self.normal[v])) {
                    let by = E::mul64(weight, E::wide(n));
                    *d = E::narrow(E::add64(E::wide(*d), by));
                }
            }
        }
    }

    /// The pull towards a sphere around the centre of the box (`mrisComputeSphereTerm`).
    pub fn pull_to_sphere(&mut self, steps: &mut [Four], weight: f64, radius: f32) {
        if none(weight) {
            return;
        }
        self.measure_bounds();
        let centre =
            std::array::from_fn(|k| E::div(E::add(self.bounds.low[k], self.bounds.high[k]), 2.0));
        self.term(
            steps,
            &Sphere {
                weight,
                radius,
                centre,
            },
        );
    }

    /// The tangent plane of vertex `v`.
    pub fn tangent_plane(&self, v: usize) -> [[f32; 3]; 2] {
        plane::<Exact>(three(&self.normal[v]))
    }

    /// The vertices' tangent planes.
    pub fn tangent_planes(&self) -> Planes {
        self.normal.iter().map(|n| plane_of(three(n))).collect()
    }

    /// How far the neighbours lie from the vertices' tangent planes, over the distance to them: the root of the mean of the squares
    /// (`MRISrmsTPHeight`).
    pub fn rms_height(&self) -> f64 {
        if self.kind == form::PLANE {
            return 0.0;
        }
        fn sums<R: Real>(s: &Shape) -> (f64, i64) {
            let (mut sum, mut n) = (0.0, 0i64);
            for v in s.in_file_order() {
                if s.is_ripped(v) {
                    continue;
                }
                let (p, normal) = (three(&s.at[v]), three(&s.normal[v]).map(R::wide));
                for &w in s.rings.within(v, s.rings.used(v)) {
                    let w = w as usize;
                    if s.is_ripped(w) {
                        continue;
                    }
                    let x = less::<R>(three(&s.at[w]), p).map(R::wide);
                    let far = R::add64(
                        R::add64(R::mul64(x[0], x[0]), R::mul64(x[1], x[1])),
                        R::mul64(x[2], x[2]),
                    );
                    if none(far) {
                        continue;
                    }
                    let t = R::add64(
                        R::add64(R::mul64(x[0], normal[0]), R::mul64(x[1], normal[1])),
                        R::mul64(x[2], normal[2]),
                    );
                    sum = R::add64(R::div64(R::mul64(t, t), far), sum);
                    n += 1;
                }
            }
            (sum, n)
        }
        let (mut sum, mut n) = sums::<Plain>(self);
        if sum.is_nan() {
            (sum, n) = sums::<Exact>(self);
        }
        E::sqrt64(E::div64(sum, n as f64))
    }

    /// One step of a momentum integration (`mrisMomentumTimeStep`): `steps`, the gradient, joined with what is left of the last
    /// step `moving`, cut to 1 mm, and made. `dt` and `momentum` are single-precision numbers.
    pub fn momentum_step(
        &mut self,
        gradient: &[Four],
        moving: &mut [Four],
        dt: f32,
        momentum: f32,
        averages: i32,
    ) {
        self.forget_distances();
        let time = f64::from(dt) * f64::from(averages.saturating_add(1)).sqrt();
        for v in 0..self.vertices() {
            if self.is_ripped(v) {
                continue;
            }
            let o = momentum_of::<Plain>(gradient[v], moving[v], time, momentum);
            let o = if o.iter().any(|c| c.is_nan()) {
                momentum_of::<Exact>(gradient[v], moving[v], time, momentum)
            } else {
                o
            };
            moving[v] = o;
            self.at[v] = four(add3::<E>(three(&self.at[v]), three(&o)));
        }
        self.measure_bounds();
    }

    /// Each vertex's `depth` grown by its step along its normal.
    pub fn add_along_normals(&self, depth: &mut [f32], steps: &[Four]) {
        for (v, c) in depth.iter_mut().enumerate() {
            if !self.is_ripped(v) {
                *c = E::add(*c, dot::<E>(three(&steps[v]), three(&self.normal[v])));
            }
        }
    }
}

/// The step of one vertex.
#[inline(always)]
pub(crate) fn momentum_of<R: Real>(d: Four, last: Four, time: f64, momentum: f32) -> Four {
    let mut o: [f32; 3] = std::array::from_fn(|k| {
        R::narrow(R::add64(
            R::mul64(time, R::wide(d[k])),
            R::wide(R::mul(momentum, last[k])),
        ))
    });
    let length = R::wide(R::sqrt(dot::<R>(o, o)));
    if length > 1.0 {
        let by = R::div64(1.0, length);
        o = o.map(|c| R::narrow(R::mul64(R::wide(c), by)));
    }
    four(o)
}

/// A number per vertex made to have no mean over the vertices there are (`MRISzeroMeanCurvature`, §22).
pub fn zero_mean(p: &mut Process, s: &Shape, values: &mut [f32]) {
    use larmorx_fs_core::mri::geom::DIAG_SHOW;
    use larmorx_fs_core::process::DIAG_VERBOSE;
    let (mut sum, mut n) = (0.0, 0i32);
    for v in s.in_file_order() {
        if !s.is_ripped(v) {
            sum = E::add64(sum, E::wide(values[v]));
            n += 1;
        }
    }
    let mean = E::div64(sum, f64::from(n));
    if p.gdiag & (DIAG_SHOW | DIAG_VERBOSE) == DIAG_SHOW | DIAG_VERBOSE {
        let t = larmorx_fs_core::clib::printf::sprintf_f64(b"%2.3f", mean);
        p.put_out(&[b"curvature mean = ", &t[..], b"\n"].concat());
    }
    for (v, c) in values.iter_mut().enumerate() {
        if !s.is_ripped(v) {
            *c = E::narrow(E::sub64(E::wide(*c), mean));
        }
    }
}
