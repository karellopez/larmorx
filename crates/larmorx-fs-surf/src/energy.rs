// SPDX-License-Identifier: Apache-2.0
//! The sums of squared errors a surface's movement lowers (`specs/mris_inflate.md` §5), and the term whose fit is one: the
//! curvature's (§4). Every sum runs in the file's order, the distances' in 128 pieces.

use larmorx_core::defects::{FS_1303, FS_1306};
use larmorx_core::wide;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::process::{Process, Stop, codes};

use crate::distance::{GROUP, Look, lengths_of};
use crate::real::{Exact, Plain, Real, less, three};
use crate::shape::{Distances, Four, Shape, form};
use crate::terms::plane_of;
use crate::threads::{each, pieces, ranges};

type E = Exact;

const NOTHING: f64 = 1e-15;
/// An original distance from here on is none.
const FAR: f32 = 1e6;
/// The original distances of 0 told before the program ends.
const TOLD: usize = 100;

/// The weights of a movement's terms.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weights {
    pub distance: f32,
    pub angle: f32,
    /// The faces' area, where it is negative.
    pub area: f32,
    pub parea: f32,
    /// The penalty of folded faces, and how sharp it is.
    pub nonlinear_area: f32,
    pub sharpness: f64,
    pub nonlinear_distance: f32,
    pub spring: f64,
    pub normal_spring: f64,
    pub tangential_spring: f64,
    pub normalized_spring: f64,
    pub curvature: f64,
    /// How well the vertices' numbers fit a map (`mris_register`; [`crate::map::Target`]).
    pub correlation: f32,
    /// How evenly neighbours have moved (`-lap`; [`Shape::drift_error`]).
    pub laplacian: f64,
    pub sphere: f64,
    /// Hollows pushed out (a movement alone: no energy counts it).
    pub convexity: f64,
}

/// The parts of an energy, each before its weight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Energy {
    pub area: f64,
    pub negative_area: f64,
    pub nonlinear_area: f64,
    pub nonlinear_distance: f64,
    pub distance: f64,
    pub spring: f64,
    pub tangential_spring: f64,
    /// The program's own: no surface knows the map ([`crate::map::Target::error`]).
    pub correlation: f64,
    /// The program's own: no surface knows where it started ([`Shape::drift_error`]).
    pub laplacian: f64,
    pub sphere: f64,
    /// The program's own: several maps' errors, each already with its weight (`mris_register -addframe`).
    pub fields: f64,
    /// The program's own: labels that are not where they belong, with their weight (`mris_register -L`).
    pub labels: f64,
    /// An original distance of 0 was met, which the program may have to name each time.
    pub care: bool,
}

impl Energy {
    /// The weighted sum, in FreeSurfer's order.
    pub fn total(&self, w: &Weights) -> f64 {
        let mut t = self.labels;
        for (l, e) in self.parts(w) {
            t = E::add64(t, E::mul64(l, e));
        }
        t
    }

    /// Each weight and its part: area, negative area, folded faces' penalty, nonlinear distances, distances, springs, uneven moves, tangential
    /// springs, curvature, a map's fit, sphere, several maps' fits.
    pub fn parts(&self, w: &Weights) -> [(f64, f64); 12] {
        [
            (w.parea.into(), self.area),
            (w.area.into(), self.negative_area),
            (w.nonlinear_area.into(), self.nonlinear_area),
            (w.nonlinear_distance.into(), self.nonlinear_distance),
            (w.distance.into(), self.distance),
            (w.spring, self.spring),
            (w.laplacian, self.laplacian),
            (w.tangential_spring, self.tangential_spring),
            // FS-1306: the fits' errors are left out
            (w.curvature * 1000.0, 0.0),
            (w.correlation.into(), self.correlation),
            (w.sphere, self.sphere),
            (1.0, self.fields),
        ]
    }
}

fn is_none(v: f64) -> bool {
    v.abs() < NOTHING
}

fn square<R: Real>(v: f64) -> f64 {
    R::mul64(v, v)
}

impl Shape {
    /// The errors of the surface as it is measured now, for the weights that are not 0; `radius` the sphere's.
    pub fn energy(&mut self, p: &mut Process, w: &Weights, radius: f32) -> Result<Energy, Stop> {
        let mut e = Energy::default();
        if [w.angle, w.area, w.parea]
            .iter()
            .any(|w| !is_none(f64::from(*w)))
        {
            (e.area, e.negative_area) = self.face_errors(p)?;
        }
        if f64::from(w.nonlinear_area).abs() >= f64::from(f32::EPSILON) {
            e.nonlinear_area = self.sharp_area_error(p, w.sharpness);
        }
        if !is_none(w.nonlinear_distance.into()) {
            e.nonlinear_distance = self.sharp_distance_error(p);
        }
        if !is_none(w.distance.into()) {
            let quick = if self.pending { self.look() } else { None };
            e.distance = match quick {
                Some(e) => e,
                None => {
                    if self.pending {
                        self.measure_distances(p)?;
                    }
                    let (error, none) = self.distance_error(p)?;
                    e.care = none;
                    error
                }
            };
        }
        let area = if self.is_patch() {
            1.0
        } else {
            E::div(self.totals.original_area, self.totals.area)
        };
        if !is_none(w.spring) {
            e.spring = self.spring_energy(area);
        }
        if !is_none(w.tangential_spring) {
            e.tangential_spring = self.tangential_energy(area);
        }
        if !is_none(w.curvature) {
            p.note(
                &FS_1306,
                "the curvature's errors are left out of the energy, as in FreeSurfer",
            );
        }
        if !is_none(w.sphere) && w.sphere.abs() >= f64::from(f32::EPSILON) {
            e.sphere = self.sphere_error(radius);
        }
        Ok(e)
    }

    /// The faces' areas against their original ones: the sums over all and over those inside out.
    fn face_errors(&self, p: &mut Process) -> Result<(f64, f64), Stop> {
        let scale = if self.is_patch() {
            1.0
        } else {
            E::div(self.totals.original_area, self.totals.area)
        };
        let (mut all, mut negative, mut angles) = (0.0, 0.0, 0.0);
        for f in 0..self.face.len() {
            if self.is_face_ripped(f) {
                continue;
            }
            let area = self.face[f][3];
            let d = E::sub64(
                E::mul64(E::wide(scale), E::wide(area)),
                E::wide(self.face_original_area[f]),
            );
            all = E::add64(all, square::<E>(d));
            if area < 0.0 {
                negative = E::add64(negative, square::<E>(d));
            }
            if let Some(a) = &self.angle {
                for k in 0..3 {
                    // (an angle that is not below 0 counts nothing)
                    if a[f][k] < 0.0 {
                        let was = self.original_angle.as_ref().map_or(0.0, |o| o[f][k]);
                        let d = E::wide(larmorx_fs_core::numbers::delta_angle(a[f][k], was));
                        angles = E::add64(angles, square::<E>(d));
                    }
                }
            }
            if !(all.is_finite() && angles.is_finite()) {
                p.error_exit(
                    codes::BAD_PARM,
                    format!("sse not finite at face {f}!\n").as_bytes(),
                )?;
            }
        }
        Ok((all, negative))
    }

    /// The scale of the distances in the energies: a sphere's folded faces are no part of its area here, as they are for the pull.
    pub(crate) fn energy_distance_scale(&self) -> f64 {
        let t = &self.totals;
        let whole = E::sqrt(E::div(t.original_area, t.area));
        E::wide(if self.is_patch() {
            1.0
        } else if self.kind != form::PARAMETERIZED_SPHERE && t.negative_area < t.area {
            E::sqrt(E::div(t.original_area, E::sub(t.area, t.negative_area)))
        } else {
            whole
        })
    }

    /// The distances' error at the present places, the distances worked out on the way; `None` when a place asks for more care.
    fn look(&self) -> Option<f64> {
        let was = self.original_distance.values()?;
        let round = matches!(self.kind, form::SPHERE | form::PARAMETERIZED_SPHERE);
        if !round || self.ripped.is_some() || self.original_distance.without.is_some() {
            return None;
        }
        let scale = self.energy_distance_scale();
        let length = &lengths_of(&self.at)[..];
        let mut sums = vec![0f64; self.vertices()];
        let odd = std::sync::atomic::AtomicBool::new(false);
        each(self.threads, pieces(&mut sums, 1024), |(first, sums)| {
            for (j, to) in sums.chunks_mut(GROUP).enumerate() {
                // (the last vertices with some that were done already)
                let v = first + j * GROUP;
                let from = v.min(self.vertices().saturating_sub(GROUP));
                let look = Look {
                    s: self,
                    length,
                    was,
                    first: from,
                    scale,
                    far: FAR,
                };
                let four = if self.vertices() < GROUP {
                    None
                } else {
                    wide::run(look)
                };
                let Some(four) = four else {
                    odd.store(true, std::sync::atomic::Ordering::Relaxed);
                    return;
                };
                to.copy_from_slice(&four[v - from..][..to.len()]);
            }
        });
        (!odd.into_inner()).then(|| self.in_pieces(|v, part| E::add64(part, sums[v])))
    }

    /// The distances against the original ones (`mrisComputeDistanceError`), and whether an original one is 0.
    fn distance_error(&self, p: &mut Process) -> Result<(f64, bool), Stop> {
        let (sums, none) = self.distance_errors(p, None)?;
        Ok((self.in_pieces(|v, part| E::add64(part, sums[v])), none))
    }

    /// The same where each vertex's own part weighs `1 - less` (`mris_register -vsmooth`), and the parts as they are then.
    pub fn uneven_distance_error(
        &self,
        p: &mut Process,
        less: &[f32],
    ) -> Result<(f64, Vec<f32>), Stop> {
        let (sums, _) = self.distance_errors(p, Some(less))?;
        let total = self.in_pieces(|v, part| E::add64(part, sums[v]));
        Ok((total, sums.into_iter().map(E::narrow).collect()))
    }

    /// Each vertex's part of it (a ripped one's 0), and whether an original distance is 0.
    fn distance_errors(
        &self,
        p: &mut Process,
        less: Option<&[f32]>,
    ) -> Result<(Vec<f64>, bool), Stop> {
        let scale = self.energy_distance_scale();
        let of = |l: &Distances, v: usize, i: usize| match l.values() {
            Some(x) if l.has(v) => x[i],
            _ => 0.0,
        };
        let one = |v: usize| -> (f64, bool) {
            fn sum<R: Real>(
                s: &Shape,
                v: usize,
                scale: f64,
                of: &impl Fn(&Distances, usize, usize) -> f32,
                part: Option<f64>,
            ) -> (f64, bool) {
                let (mut sum, mut zero) = (0.0, false);
                for i in s.rings.places(v, s.rings.used(v)) {
                    let before = of(&s.original_distance, v, i);
                    if s.is_ripped(s.rings.items[i] as usize) || before >= FAR {
                        continue;
                    }
                    zero |= is_none(R::wide(before));
                    let d = R::sub64(
                        R::mul64(scale, R::wide(of(&s.distance, v, i))),
                        R::wide(before),
                    );
                    let own = square::<R>(d);
                    sum = R::add64(sum, part.map_or(own, |part| R::mul64(own, part)));
                }
                (sum, zero)
            }
            let part = less.map(|l| E::sub64(1.0, E::wide(l[v])));
            let r = sum::<Plain>(self, v, scale, &of, part);
            if r.0.is_nan() {
                sum::<Exact>(self, v, scale, &of, part)
            } else {
                r
            }
        };
        let mut sums = vec![(0.0, false); self.vertices()];
        each(self.threads, pieces(&mut sums, 1024), |(first, sums)| {
            for (k, s) in sums.iter_mut().enumerate() {
                if !self.is_ripped(first + k) {
                    *s = one(first + k);
                }
            }
        });
        let none = sums.iter().any(|s| s.1);
        if none {
            self.tell_no_distances(p, &of)?;
        }
        // (summed in a hundred and twenty-eight pieces, as FreeSurfer's reproducible sums)
        Ok((sums.into_iter().map(|s| s.0).collect(), none))
    }

    /// The original distances that are 0, told one by one once there are more than a surface may have; the end after a hundred.
    fn tell_no_distances(
        &self,
        p: &mut Process,
        of: &impl Fn(&Distances, usize, usize) -> f32,
    ) -> Result<(), Stop> {
        let round = matches!(self.kind, form::SPHERE | form::PARAMETERIZED_SPHERE);
        let share = if round { 0.01 } else { 0.001 };
        let allowed =
            (f64::from(E::mul(self.vertices() as f32, self.mean_neighbours)) * share) as usize;
        let (mut count, mut told) = (0usize, 0usize);
        for v in self.in_file_order().filter(|&v| !self.is_ripped(v)) {
            let places = self.rings.places(v, self.rings.used(v));
            for (j, i) in places.enumerate() {
                let before = of(&self.original_distance, v, i);
                if self.is_ripped(self.rings.items[i] as usize)
                    || before >= FAR
                    || !is_none(f64::from(before))
                {
                    continue;
                }
                count += 1;
                // (those before this one have to be more than there may be)
                if count - 1 <= allowed {
                    continue;
                }
                told += 1;
                let number = text(b"%f", before.into());
                let v = self.file_number(v);
                p.put_err(
                    format!(
                        "v[{v}]->dist_orig[{j}] = {number}!!!!, count_dist_orig_zeros:{count}\n"
                    )
                    .as_bytes(),
                );
                if told > TOLD {
                    self.dump_no_distances(p, of, j);
                    return p.error_exit(
                        codes::BAD_LOOP,
                        b"mrisComputeDistanceError: Too many errors!\n",
                    );
                }
            }
        }
        Ok(())
    }

    /// The list before that end (FS-1303).
    fn dump_no_distances(
        &self,
        p: &mut Process,
        of: &impl Fn(&Distances, usize, usize) -> f32,
        failed: usize,
    ) {
        let reproduce = p.mode().reproduce();
        let how = if reproduce {
            "the failing distance's place for every vertex, as FreeSurfer's"
        } else {
            "each vertex's own (FreeSurfer's: the failing distance's place for every vertex)"
        };
        p.note(
            &FS_1303,
            format!("the list of original distances of 0: {how}"),
        );
        p.put_err(b">>> dump of head zeroes \n");
        let mut lines = 0;
        for v in self.in_file_order().filter(|&v| !self.is_ripped(v)) {
            let places = self.rings.places(v, self.rings.used(v));
            for (j, i) in places.enumerate() {
                let i = if reproduce { i - j + failed } else { i };
                let inside = i < self.rings.start[v + 1] as usize;
                if inside && is_none(f64::from(of(&self.original_distance, v, i))) {
                    lines += 1;
                    let line = format!(
                        "v[{}]->dist_orig[{j}] = {}!!!!, count_dist_orig_zeros:{lines}\n",
                        self.file_number(v),
                        text(b"%f", of(&self.original_distance, v, i).into())
                    );
                    p.put_err(line.as_bytes());
                    if lines > 30 {
                        return;
                    }
                }
            }
        }
    }

    fn spring_energy(&self, area: f32) -> f64 {
        let area = E::wide(area);
        let mut total = 0.0;
        for v in self.in_file_order().filter(|&v| !self.is_ripped(v)) {
            let mut sum = 0.0;
            if let Some(d) = self.distance.values().filter(|_| self.distance.has(v)) {
                for i in self.rings.places(v, 1) {
                    sum = E::add64(sum, E::wide(E::mul(d[i], d[i])));
                }
            }
            total = E::add64(total, E::mul64(area, sum));
        }
        total
    }

    pub(crate) fn tangential_energy(&self, area: f32) -> f64 {
        let area = E::wide(area);
        let mut total = 0.0;
        for v in self.in_file_order().filter(|&v| !self.is_ripped(v)) {
            let (p, n) = (three(&self.at[v]), three(&self.normal[v]));
            let mut sum = 0.0;
            for &w in self.rings.within(v, 1) {
                let x = less::<E>(three(&self.at[w as usize]), p);
                let c = E::add(
                    E::add(E::mul(x[0], n[0]), E::mul(x[1], n[1])),
                    E::mul(x[2], n[2]),
                );
                let x: [f32; 3] = std::array::from_fn(|k| E::sub(x[k], E::mul(c, n[k])));
                let far = E::add(
                    E::add(E::mul(x[0], x[0]), E::mul(x[1], x[1])),
                    E::mul(x[2], x[2]),
                );
                sum = E::add64(sum, E::wide(far));
            }
            total = E::add64(total, E::mul64(area, sum));
        }
        total
    }

    /// A sum over the vertices there are, in the file's order, in a hundred and twenty-eight pieces: `add` a vertex's part to a piece.
    fn in_pieces(&self, add: impl Fn(usize, f64) -> f64) -> f64 {
        let file: Vec<usize> = self.in_file_order().collect();
        ranges(file.len()).fold(0.0, |total, r| {
            let there = file[r].iter().filter(|&&v| !self.is_ripped(v));
            E::add64(total, there.fold(0.0, |part, &v| add(v, part)))
        })
    }

    /// How far the vertices are from a sphere around the centre of the box.
    pub fn sphere_error(&mut self, radius: f32) -> f64 {
        self.measure_bounds();
        let b = &self.bounds;
        let c: [f64; 3] =
            std::array::from_fn(|k| E::wide(E::div(E::add(b.low[k], b.high[k]), 2.0)));
        let mut sum = 0.0;
        for v in self.in_file_order().filter(|&v| !self.is_ripped(v)) {
            let x: [f64; 3] = std::array::from_fn(|k| E::sub64(E::wide(self.at[v][k]), c[k]));
            let r = E::sqrt64(E::add64(
                E::add64(square::<E>(x[0]), square::<E>(x[1])),
                square::<E>(x[2]),
            ));
            sum = E::add64(sum, square::<E>(E::sub64(E::wide(radius), r)));
        }
        sum
    }

    /// The curvature term (`mrisComputeCurvatureTerm` of the inflation): each vertex moves along its normal by the height, over
    /// it, of the quadratic surface that fits its neighbours best.
    pub fn curvature_term(
        &self,
        p: &mut Process,
        steps: &mut [Four],
        weight: f64,
    ) -> Result<(), Stop> {
        if weight.abs() < f64::from(f32::EPSILON) {
            return Ok(());
        }
        let planes = self.tangent_planes();
        for v in 0..self.vertices() {
            if self.is_ripped(v) {
                continue;
            }
            let Some(e) = Shape::height_of_fit(p, &self.heights(v, planes[v]))? else {
                continue;
            };
            let e = E::narrow(E::mul64(E::wide(e), weight));
            let n = self.normal[v];
            for (d, n) in steps[v].iter_mut().zip(&n[..3]) {
                *d = E::add(*d, E::mul(e, *n));
            }
        }
        Ok(())
    }

    /// Where a vertex's neighbours are in its tangent plane, and their heights over it.
    pub fn heights_around(&self, v: usize) -> Vec<[f32; 3]> {
        self.heights(v, plane_of(three(&self.normal[v])))
    }

    fn heights(&self, v: usize, plane: [[f32; 3]; 2]) -> Vec<[f32; 3]> {
        let (at, n) = (three(&self.at[v]), three(&self.normal[v]));
        let along = |a: [f32; 3], b: [f32; 3]| {
            E::add(
                E::add(E::mul(a[0], b[0]), E::mul(a[1], b[1])),
                E::mul(a[2], b[2]),
            )
        };
        let near = self.rings.within(v, self.rings.used(v)).iter();
        near.map(|&w| {
            let y = less::<E>(three(&self.at[w as usize]), at);
            [along(plane[0], y), along(plane[1], y), along(y, n)]
        })
        .collect()
    }

    /// The height at 0 of the quadratic surface that fits the points best; none when there is none.
    pub fn height_of_fit(p: &mut Process, points: &[[f32; 3]]) -> Result<Option<f32>, Stop> {
        let mut x = Matrix::zeros(points.len() as i32, 5, MATRIX_REAL);
        let mut h = Matrix::zeros(points.len() as i32, 1, MATRIX_REAL);
        for (i, &[a, b, height]) in points.iter().enumerate() {
            let i = i as i32 + 1;
            for (c, e) in [E::mul(a, a), E::mul(b, b), a, b, 1.0]
                .into_iter()
                .enumerate()
            {
                x.set(i, c as i32 + 1, e);
            }
            h.set(i, 1, height);
        }
        let Some(inverse) = p.matrix_pseudo_inverse(&x, None)?.new_object() else {
            return Ok(None);
        };
        let fit = p.matrix_multiply(Some(&inverse), Some(&h), None)?;
        Ok(fit.new_object().map(|m| m.at(5, 1)))
    }
}

fn text(format: &[u8], v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(format, v)).into_owned()
}
