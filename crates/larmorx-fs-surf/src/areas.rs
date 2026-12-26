// SPDX-License-Identifier: Apache-2.0
//! What keeps the faces' areas while a surface moves (`specs/mris_sphere.md` §5): the pull towards the original areas and angles, the
//! penalty of folded faces that grows sharper, their energies, and the distances' energy of the same form.
//!
//! A face moves its three corners; a vertex adds the moves of its faces in the faces' order, so the faces are worked out on all threads
//! and the sums come out as FreeSurfer's.

use larmorx_core::defects::FS_1535;
use larmorx_core::math;
use larmorx_fs_core::numbers::delta_angle;
use larmorx_fs_core::process::Process;

use crate::real::{Exact, Plain, Real, less, three};
use crate::shape::{Four, Shape, form};
use crate::threads::{each, pieces, ranges};

type E = Exact;

/// The largest exponent.
const MOST: f64 = 400.0;
/// Below this a number is none.
const NOTHING: f64 = 1e-15;

/// `|v| < FLT_EPSILON`.
fn none(v: f64) -> bool {
    v.abs() < f64::from(f32::EPSILON)
}

/// The cross product of an edge and a face's normal.
#[inline(always)]
fn across<R: Real>(a: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    [
        R::sub(R::mul(a[1], n[2]), R::mul(a[2], n[1])),
        R::sub(R::mul(a[2], n[0]), R::mul(a[0], n[2])),
        R::sub(R::mul(a[0], n[1]), R::mul(a[1], n[0])),
    ]
}

/// A face's moves of its corners, `by` times.
#[inline(always)]
fn moves<R: Real>(q: [[f32; 3]; 3], n: [f32; 3], by: f64) -> [[f32; 3]; 3] {
    let ax = across::<R>(less::<R>(q[1], q[0]), n);
    let bx = across::<R>(less::<R>(q[2], q[0]), n);
    let times = |v: [f32; 3], by: f64| v.map(|c| R::narrow(R::mul64(R::wide(c), by)));
    [
        times(
            std::array::from_fn(|k| R::add(R::mul(-1.0, ax[k]), bx[k])),
            by,
        ),
        times(bx, -by),
        times(ax, by),
    ]
}

/// The same in single precision.
#[inline(always)]
fn moves32<R: Real>(q: [[f32; 3]; 3], n: [f32; 3], by: f32) -> [[f32; 3]; 3] {
    let ax = across::<R>(less::<R>(q[1], q[0]), n);
    let bx = across::<R>(less::<R>(q[2], q[0]), n);
    [
        std::array::from_fn(|k| R::mul(R::add(R::mul(-1.0, ax[k]), bx[k]), by)),
        bx.map(|c| R::mul(c, -by)),
        ax.map(|c| R::mul(c, by)),
    ]
}

fn degrees(a: f32) -> f64 {
    360.0 * f64::from(a) / (2.0 * std::f64::consts::PI)
}

/// The weights of the areas' and angles' pull.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AreaWeights {
    pub area: f32,
    pub parallel: f32,
    pub angle: f32,
    /// The penalty of folded faces, and how sharp it is.
    pub nonlinear: f32,
    pub sharpness: f64,
}

/// A function of the C library of many numbers: the correctly rounded one by default, glibc's with `reproduce`.
fn all_of(
    p: &mut Process,
    name: &str,
    threads: usize,
    values: &mut [f64],
    right: fn(f64) -> f64,
    glibc: fn(f64) -> f64,
) {
    let reproduce = p.mode().reproduce();
    let ask = !p.glibc07_noted();
    let differ = std::sync::atomic::AtomicBool::new(false);
    each(threads, pieces(values, 4096), |(_, values)| {
        let mut other = false;
        for v in values {
            let x = *v;
            *v = if reproduce {
                glibc(x)
            } else {
                let y = right(x);
                if y.is_nan() { glibc(x) } else { y }
            };
            if ask {
                let y = if reproduce { right(x) } else { glibc(x) };
                other |= y.to_bits() != v.to_bits() && !(y.is_nan() && v.is_nan());
            }
        }
        if other {
            differ.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    if differ.into_inner() {
        p.note_glibc07(name);
    }
}

impl Shape {
    /// The original areas over the areas now, on a sphere that is no patch.
    fn area_scale(&self) -> f32 {
        if matches!(self.kind, form::SPHERE | form::PARAMETERIZED_SPHERE) && !self.patch {
            E::div(self.totals.original_area, self.totals.area)
        } else {
            1.0
        }
    }

    /// The energies' scale: every surface that is no patch.
    pub(crate) fn energy_scale(&self) -> f64 {
        if self.patch {
            1.0
        } else {
            E::wide(E::div(self.totals.original_area, self.totals.area))
        }
    }

    fn corners_of(&self, f: usize) -> [[f32; 3]; 3] {
        self.mesh.faces()[f].map(|v| three(&self.at[v as usize]))
    }

    /// Every face's moves of its corners, added up in the faces' order.
    fn add_moves(&self, steps: &mut [Four], one: impl Fn(usize) -> [[f32; 3]; 3] + Sync) {
        assert_eq!(steps.len(), self.vertices(), "a step per vertex");
        let mut all = vec![[[0f32; 3]; 3]; self.face.len()];
        each(self.threads, pieces(&mut all, 4096), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                if !self.is_face_ripped(first + k) {
                    *to = one(first + k);
                }
            }
        });
        for (f, (m, q)) in all.iter().zip(self.mesh.faces()).enumerate() {
            if self.is_face_ripped(f) {
                continue;
            }
            for (m, &v) in m.iter().zip(q) {
                let d = &mut steps[v as usize];
                for (d, m) in d.iter_mut().zip(m) {
                    *d = E::add(*d, *m);
                }
            }
        }
    }

    /// `K` times every face's scaled area, cut to the largest exponent (0 for a face that was taken out).
    fn exponents(&self, scale: f64, sharpness: f64, floor_first: bool) -> Vec<f64> {
        let most = E::div64(MOST, sharpness);
        let mut r = vec![0f64; self.face.len()];
        each(self.threads, pieces(&mut r, 4096), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                if self.is_face_ripped(first + k) {
                    continue;
                }
                let a = E::mul64(scale, E::wide(self.face[first + k][3]));
                // (the energy takes the least for an area that is no number, the pull keeps it)
                let a = if floor_first {
                    if -most < a { a } else { -most }
                } else if a < -most {
                    -most
                } else {
                    a
                };
                *to = if a > most { most } else { a };
            }
        });
        r
    }

    /// The penalty of folded faces (`-nlarea`): each face pulled towards its original area, the harder the more it is folded.
    pub fn pull_to_areas_sharply(&self, p: &mut Process, steps: &mut [Four], w: &AreaWeights) {
        if none(w.nonlinear.into()) {
            return;
        }
        let scale = E::wide(self.area_scale());
        let sharp = w.sharpness;
        let mut e = self.exponents(scale, sharp, false);
        for v in &mut e {
            *v = E::mul64(sharp, *v);
        }
        all_of(p, "exp", self.threads, &mut e, math::exp, math::exp_glibc);
        let wanted = |f: usize| {
            let k = E::div64(E::wide(w.nonlinear), E::add64(1.0, e[f]));
            let area = E::mul64(scale, E::wide(self.face[f][3]));
            (k, area)
        };
        self.add_moves(steps, |f| {
            let (k, area) = wanted(f);
            let by = E::mul64(k, E::sub64(area, E::wide(self.face_original_area[f])));
            let (q, n) = (self.corners_of(f), three(&self.face[f]));
            let m = moves::<Plain>(q, n, by);
            if m.iter().flatten().any(|c| c.is_nan()) {
                moves::<Exact>(q, n, by)
            } else {
                m
            }
        });
        self.tell_faces(p, |f| {
            let (k, area) = wanted(f);
            let by = E::mul64(k, E::sub64(area, E::wide(self.face_original_area[f])));
            let q = self.corners_of(f);
            Some((area, k, moves::<Exact>(q, three(&self.face[f]), by)))
        });
    }

    /// The pull towards the faces' original areas (`-parea`; `-area` for the folded ones alone), and towards their angles (`-angle`).
    pub fn pull_to_areas(&self, p: &mut Process, steps: &mut [Four], w: &AreaWeights) {
        let on = |w: f32| !none(w.into());
        if !(on(w.area) || on(w.parallel) || on(w.angle)) {
            return;
        }
        let scale = self.area_scale();
        let by = |f: usize| {
            let (area, was) = (E::mul(scale, self.face[f][3]), self.face_original_area[f]);
            let mut by = 0.0;
            if on(w.parallel) {
                by = E::add(by, E::mul(w.parallel, E::sub(area, was)));
            }
            let there = area > 0.0;
            if on(w.area) && !there {
                by = E::add(by, E::mul(w.area, E::sub(area, was)));
            }
            by
        };
        let of = |f: usize| {
            let (q, n, by) = (self.corners_of(f), three(&self.face[f]), by(f));
            let m = moves32::<Plain>(q, n, by);
            if m.iter().flatten().any(|c| c.is_nan()) {
                moves32::<Exact>(q, n, by)
            } else {
                m
            }
        };
        if !on(w.angle) {
            self.add_moves(steps, of);
            if on(w.area) {
                self.tell_faces(p, |f| {
                    let area = E::mul(scale, self.face[f][3]);
                    Some((area.into(), by(f).into(), of(f)))
                });
            }
            return;
        }
        for f in 0..self.face.len() {
            if self.is_face_ripped(f) {
                continue;
            }
            let m = of(f);
            let q = self.mesh.faces()[f];
            for (m, v) in m.iter().zip(q) {
                add(&mut steps[v as usize], *m);
            }
            if on(w.area) {
                let area = E::mul(scale, self.face[f][3]);
                self.tell_face(p, f, area.into(), by(f).into(), &m);
            }
            self.pull_to_angles(p, steps, f, w.angle);
        }
    }

    /// A face's part of the angles' pull.
    fn pull_to_angles(&self, p: &mut Process, steps: &mut [Four], f: usize, weight: f32) {
        let (Some(angle), Some(was)) = (&self.angle, &self.original_angle) else {
            return;
        };
        let q = self.mesh.faces()[f];
        let n = three(&self.face[f]);
        let round = matches!(
            self.kind,
            form::PLANE | form::SPHERE | form::PARAMETERIZED_SPHERE
        );
        let mut last = [0f32; 3];
        for (o, (a, b)) in [(2, 1), (0, 2), (1, 0)].into_iter().enumerate() {
            let turned = angle[f][o] >= 0.0;
            let off = if turned && round {
                0.0
            } else {
                delta_angle(angle[f][o], was[f][o])
            };
            let e = E::mul(off, weight);
            let at = |k: usize| three(&self.at[q[k] as usize]);
            let (ea, eb) = (less::<E>(at(a), at(o)), less::<E>(at(b), at(o)));
            let part = |c: [f32; 3], edge: [f32; 3]| -> [f32; 3] {
                let square = E::add(
                    E::add(E::mul(edge[0], edge[0]), E::mul(edge[1], edge[1])),
                    E::mul(edge[2], edge[2]),
                );
                if none(square.into()) {
                    c.map(|c| E::mul(E::mul(c, e), 0.0))
                } else {
                    c.map(|c| E::div(E::mul(c, e), square))
                }
            };
            let t = part(across::<E>(ea, n), ea);
            let u = part(across::<E>(n, eb), eb);
            let both: [f32; 3] = std::array::from_fn(|k| E::add(t[k], u[k]));
            add(&mut steps[q[a] as usize], t);
            add(&mut steps[q[b] as usize], u);
            let d = &mut steps[q[o] as usize];
            for (d, m) in d.iter_mut().zip(both) {
                *d = E::sub(*d, m);
            }
            if let Some(v) = self.watched(p).filter(|v| q.contains(v)) {
                let one = |v: f64| text("%2.1f", v);
                let t_ = format!(
                    "face {f}, ano {o}, orig angle {}, current angle {}, delta {}\n",
                    one(degrees(was[f][o])),
                    one(degrees(angle[f][o])),
                    one(degrees(off))
                );
                p.put_out(t_.as_bytes());
                // (for the first of the three FreeSurfer prints the move before)
                for (k, m) in [(a, last), (b, u), (o, both)] {
                    if q[k] == v {
                        p.put_out(term(v, m).as_bytes());
                    }
                }
            }
            last = both;
        }
    }

    /// The vertex somebody looks at.
    fn watched(&self, p: &Process) -> Option<u32> {
        u32::try_from(p.gdiag_no).ok()
    }

    /// The lines about the faces around the vertex somebody looks at: a face's scaled area, what is printed as its change, its moves.
    fn tell_faces(&self, p: &mut Process, of: impl Fn(usize) -> Option<(f64, f64, [[f32; 3]; 3])>) {
        let Some(v) = self.watched(p) else { return };
        for f in 0..self.face.len() {
            if !self.is_face_ripped(f)
                && self.mesh.faces()[f].contains(&v)
                && let Some((area, change, m)) = of(f)
            {
                self.tell_face(p, f, area, change, &m);
            }
        }
    }

    fn tell_face(&self, p: &mut Process, f: usize, area: f64, change: f64, m: &[[f32; 3]; 3]) {
        let q = self.mesh.faces()[f];
        let Some(v) = self.watched(p).filter(|v| q.contains(v)) else {
            return;
        };
        let two = |v: f64| text("%2.2f", v);
        let t = format!(
            "face {f}, orig area {}, area, {}, delta = {}\n",
            two(self.face_original_area[f].into()),
            two(area),
            two(change)
        );
        p.put_out(t.as_bytes());
        for (m, &w) in m.iter().zip(&q) {
            if w == v {
                p.put_out(term(v, *m).as_bytes());
            }
        }
    }

    /// The energy of the penalty of folded faces.
    pub fn sharp_area_error(&self, p: &mut Process, sharpness: f64) -> f64 {
        let r = self.exponents(self.energy_scale(), sharpness, true);
        let mut e = r.clone();
        for v in &mut e {
            *v = E::mul64(sharpness, *v);
        }
        all_of(p, "exp", self.threads, &mut e, math::exp, math::exp_glibc);
        for v in &mut e {
            *v = E::add64(1.0, *v);
        }
        all_of(p, "log", self.threads, &mut e, math::log, math::log_glibc);
        let mut total = 0.0;
        for range in ranges(self.face.len()) {
            let mut part = 0.0;
            for f in range {
                if !self.is_face_ripped(f) {
                    part = E::add64(part, E::sub64(E::div64(e[f], sharpness), r[f]));
                }
            }
            total = E::add64(total, part);
        }
        total
    }

    /// The pull towards the original distances, the harder the longer they are now (`-nldist`).
    pub fn pull_to_distances_sharply(&self, p: &mut Process, steps: &mut [Four], weight: f32) {
        if none(weight.into()) {
            return;
        }
        let t = &self.totals;
        let whole = E::sqrt(E::div(t.original_area, t.area));
        let scale = if self.patch {
            1.0
        } else if self.kind != form::PARAMETERIZED_SPHERE && t.negative_area < t.area {
            E::sqrt(E::div(t.original_area, E::sub(t.area, t.negative_area)))
        } else {
            whole
        };
        let (now, was) = (self.distance.values(), self.original_distance.values());
        let mut expf = |x: f32| p.libmf("expf", x, math::expf, math::expf_glibc);
        for (v, step) in steps.iter_mut().enumerate() {
            let places = self.rings.places(v, self.rings.used(v));
            if self.is_ripped(v) || places.is_empty() {
                continue;
            }
            let from = three(&self.at[v]);
            let mut sum = [0f32; 3];
            for i in places {
                let w = self.rings.items[i] as usize;
                if self.is_ripped(w) {
                    continue;
                }
                let of = |l: Option<&[f32]>, d: &crate::shape::Distances| match l {
                    Some(l) if d.has(v) => l[i],
                    _ => 0.0,
                };
                let d0 = of(was, &self.original_distance);
                let t = E::mul(scale, of(now, &self.distance));
                let mut e = E::sub(t, d0);
                let y = less::<E>(three(&self.at[w]), from);
                let square = E::add(
                    E::add(E::mul(y[0], y[0]), E::mul(y[1], y[1])),
                    E::mul(y[2], y[2]),
                );
                if E::wide(square).abs() < NOTHING {
                    continue;
                }
                let l = E::sqrt(square);
                let by = if none(l.into()) { 1.0 } else { E::div(1.0, l) };
                let y = y.map(|c| E::mul(c, by));
                if !none(d0.into()) {
                    let x = expf(E::mul(-1.0, E::div(t, d0)));
                    e = E::mul(e, E::div(1.0, E::add(1.0, x)));
                }
                sum = std::array::from_fn(|k| E::add(E::mul(y[k], e), sum[k]));
            }
            let mean = E::div(1.0, self.mean_neighbours);
            let sum = sum.map(|c| E::mul(c, mean));
            let n = three(&self.normal[v]);
            let c = E::add(
                E::add(E::mul(n[0], sum[0]), E::mul(n[1], sum[1])),
                E::mul(n[2], sum[2]),
            );
            let sum: [f32; 3] = std::array::from_fn(|k| E::add(sum[k], E::mul(n[k], -c)));
            add(step, sum.map(|c| E::mul(weight, c)));
        }
    }

    /// The energy of that pull. FS-1535: FreeSurfer counts the springs across the normals in its place.
    pub fn sharp_distance_error(&self, p: &mut Process) -> f64 {
        if p.mode().reproduce() {
            p.note(
                &FS_1535,
                "the tangential springs' energy counted as the nonlinear distance error, as in FreeSurfer",
            );
            return self.tangential_energy(E::narrow(self.energy_scale()));
        }
        p.note(
            &FS_1535,
            "the nonlinear distance error counted (FreeSurfer counts the tangential springs' energy)",
        );
        let scale = self.energy_distance_scale();
        let (now, was) = (self.distance.values(), self.original_distance.values());
        let mut total = 0.0;
        for v in self.in_file_order().filter(|&v| !self.is_ripped(v)) {
            let mut sum = 0.0;
            for i in self.rings.places(v, self.rings.used(v)) {
                let d0 = was
                    .filter(|_| self.original_distance.has(v))
                    .map_or(0.0, |d| d[i]);
                if none(d0.into()) {
                    continue;
                }
                let d = now.filter(|_| self.distance.has(v)).map_or(0.0, |d| d[i]);
                let r = E::div64(E::mul64(scale, d.into()), d0.into());
                sum = E::add64(sum, math::log(E::add64(1.0, math::exp(r))));
            }
            total = E::add64(total, sum);
        }
        total
    }

    /// The roots of the mean squares of the areas', the angles' (degrees) and the distances' errors, as the status line has them.
    pub fn rms_errors(&self) -> [f32; 3] {
        let scale = self.energy_scale();
        let (mut area, mut angles, mut n) = (0.0, 0.0, 0.0);
        for f in (0..self.face.len()).filter(|&f| !self.is_face_ripped(f)) {
            let d = E::sub64(
                E::mul64(scale, self.face[f][3].into()),
                self.face_original_area[f].into(),
            );
            area = E::add64(area, E::mul64(d, d));
            if let (Some(now), Some(was)) = (&self.angle, &self.original_angle) {
                for k in 0..3 {
                    let d = f64::from(delta_angle(now[f][k], was[f][k]));
                    angles = E::add64(angles, E::mul64(d, d));
                }
            }
            n += 1.0;
        }
        let scale = self.energy_distance_scale();
        let (now, was) = (self.distance.values(), self.original_distance.values());
        let (mut distance, mut pairs) = (0.0, 0.0);
        for v in self.in_file_order().filter(|&v| !self.is_ripped(v)) {
            let places = self.rings.places(v, self.rings.used(v));
            pairs += places.len() as f64 + 1.0;
            for i in places {
                if let (Some(a), Some(b)) = (now, was) {
                    let d = E::sub64(E::mul64(scale, a[i].into()), b[i].into());
                    distance = E::add64(distance, E::mul64(d, d));
                }
            }
        }
        let root = |s: f64, n: f64| E::narrow(E::sqrt64(E::div64(s, n)));
        [
            root(area, n),
            E::narrow(degrees(root(angles, 3.0 * n))),
            root(distance, pairs),
        ]
    }
}

fn add(d: &mut Four, m: [f32; 3]) {
    for (d, m) in d.iter_mut().zip(m) {
        *d = E::add(*d, m);
    }
}

/// The line about a vertex's move.
fn term(v: u32, m: [f32; 3]) -> String {
    let [a, b, c] = m.map(|c| text("%2.3f", c.into()));
    format!("\tv {v}, area/angle term = ({a} {b}, {c})\n")
}

fn text(format: &str, v: f64) -> String {
    use larmorx_fs_core::clib::printf::sprintf_f64;
    String::from_utf8_lossy(&sprintf_f64(format.as_bytes(), v)).into_owned()
}
