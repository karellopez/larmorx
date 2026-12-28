// SPDX-License-Identifier: Apache-2.0
//! What moves every vertex at once (§16, §18, §19, §152.2), and the sets of positions and measures kept and taken back
//! (§25, §26, §28).

use larmorx_core::defects::{FS_113, FS_114, FS_115};
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::process::{Process, Stop, codes};

use crate::distance::along_sphere;
use crate::real::{Exact, Plain, Real, three};
use crate::shape::{Four, Shape, failed, form, set};

type E = Exact;

const METRIC: &str = "mrisurf_metricProperties.cpp";

/// The centres a search for the best one tries at once.
const TRIES: usize = 8;

/// For each of some centres: how far the squares of the points' distances from it are from their mean, squared and added up, every sum in
/// the points' order. A result that is no number stands for any (its bits are the processor's own).
fn energies(points: &[[f64; 3]], centres: [[f64; 3]; TRIES]) -> [f64; TRIES] {
    struct Sums<'a>(&'a [[f64; 3]], [[f64; TRIES]; 3]);
    impl Kernel for Sums<'_> {
        type Out = [f64; TRIES];

        #[inline(always)]
        fn run<const BYTES: usize>(self) -> [f64; TRIES] {
            let Sums(points, c) = self;
            let squares = |q: &[f64; 3], i: usize| -> [f64; 3] {
                std::array::from_fn(|k| {
                    let d = q[k] - c[k][i];
                    d * d
                })
            };
            let mut s = [0f64; TRIES];
            for q in points {
                for (i, s) in s.iter_mut().enumerate() {
                    let [x, y, z] = squares(q, i);
                    *s += x + y + z;
                }
            }
            let r2 = s.map(|s| s / points.len() as f64);
            let mut s = [0f64; TRIES];
            for q in points {
                for (i, s) in s.iter_mut().enumerate() {
                    let [x, y, z] = squares(q, i);
                    let e = y + x + z - r2[i];
                    *s += e * e;
                }
            }
            s
        }
    }
    let of = |k: usize| centres.map(|c| c[k]);
    wide::run(Sums(points, [of(0), of(1), of(2)]))
}

/// The mean distance of positions from the centre of their box (§26, §90), in the order of the file.
fn mean_radius(order: impl Iterator<Item = usize>, at: &[Four]) -> f64 {
    let (mut low, mut high) = ([10_000f64; 3], [-10_000f64; 3]);
    for p in at {
        for k in 0..3 {
            let c = E::wide(p[k]);
            if c > high[k] {
                high[k] = c;
            }
            if c < low[k] {
                low[k] = c;
            }
        }
    }
    let c: [f64; 3] = std::array::from_fn(|k| E::mul64(E::add64(low[k], high[k]), 0.5));
    let mut sum = 0.0;
    for v in order {
        let d: [f64; 3] = std::array::from_fn(|k| E::sub64(E::wide(at[v][k]), c[k]));
        let far = E::sqrt64(E::add64(
            E::add64(E::mul64(d[0], d[0]), E::mul64(d[1], d[1])),
            E::mul64(d[2], d[2]),
        ));
        sum = E::add64(sum, far);
    }
    E::div64(sum, at.len() as f64)
}

impl Shape {
    /// The distance of the vertices from the centre of their box, on average (`MRISaverageRadius`, §90).
    pub fn mean_radius(&self) -> f64 {
        mean_radius(self.in_file_order(), &self.at)
    }

    /// Every vertex put where `at` says, the distances forgotten.
    pub fn place(&mut self, at: Vec<Four>) {
        assert_eq!(at.len(), self.vertices(), "a position per vertex");
        self.forget_distances();
        self.at = at;
    }

    /// `MRIStranslate` (§16): the box and its centre moved with the vertices.
    pub fn translate(&mut self, by: [f32; 3]) {
        for p in &mut self.at {
            for k in 0..3 {
                p[k] = E::add(p[k], by[k]);
            }
        }
        let b = &mut self.bounds;
        for (k, &d) in by.iter().enumerate() {
            b.low[k] = E::add(d, b.low[k]);
            b.high[k] = if k == 2 {
                E::add(b.high[k], d)
            } else {
                E::add(d, b.high[k])
            };
            b.centre[k] = E::add(d, b.centre[k]);
        }
    }

    /// `MRISmoveOrigin` (§16): the centre of the box moved to `to`.
    pub fn move_centre(&mut self, to: [f32; 3]) {
        self.measure_bounds();
        let c = self.bounds.centre;
        self.translate(std::array::from_fn(|k| E::sub(to[k], c[k])));
        self.bounds.centre = to;
    }

    /// `MRISanisotropicScale`, and `MRISscaleBrain` with one factor (§16): every position scaled around the centre of the
    /// box, each axis by its own factor.
    pub fn scale_around_centre(&mut self, by: [f32; 3]) {
        self.measure_bounds();
        self.forget_distances();
        if by == [1.0; 3] {
            return;
        }
        let c = self.bounds.centre;
        let moved = |v: f32, k: usize| E::add(E::mul(E::sub(v, c[k]), by[k]), c[k]);
        for q in &mut self.at {
            for (k, v) in q[..3].iter_mut().enumerate() {
                *v = moved(*v, k);
            }
        }
        let b = &mut self.bounds;
        for k in 0..3 {
            let low = moved(b.low[k], k);
            let high = E::add(c[k], E::mul(by[k], E::sub(b.high[k], c[k])));
            (b.low[k], b.high[k]) = if low < high { (low, high) } else { (high, low) };
            b.centre[k] = E::mul(E::add(high, low), 0.5);
        }
    }

    /// `MRISscale` (§16): every position times `by`. FS-113: a negative factor turns the box upside down.
    pub fn scale(&mut self, p: &mut Process, by: f64) {
        self.forget_distances();
        let times = |c: f32| E::narrow(E::mul64(E::wide(c), by));
        for q in &mut self.at {
            for c in &mut q[..3] {
                *c = times(*c);
            }
        }
        let b = &mut self.bounds;
        b.low = b.low.map(times);
        let [x, y, z] = b.high;
        b.high = [times(x), times(y), E::narrow(E::mul64(by, E::wide(z)))];
        b.centre = b.centre.map(times);
        if by < 0.0 {
            if p.mode().reproduce() {
                p.note(
                    &FS_113,
                    "a negative scale leaves the box upside down, as in FreeSurfer",
                );
            } else {
                p.note(
                    &FS_113,
                    "a negative scale's box the right way up (FreeSurfer: upside down)",
                );
                std::mem::swap(&mut b.low, &mut b.high);
            }
        }
    }

    /// `MRISrotate` (§16): by `a` around z, `b` around y, `g` around x (radians).
    pub fn rotate(&mut self, p: &mut Process, a: f32, b: f32, g: f32) {
        use larmorx_core::math::{cosf, cosf_glibc, sinf, sinf_glibc};
        self.forget_distances();
        let mut both = |v: f32| {
            (
                p.libmf("sinf", v, sinf, sinf_glibc),
                p.libmf("cosf", v, cosf, cosf_glibc),
            )
        };
        let ((sa, ca), (sb, cb), (sg, cg)) = (both(a), both(b), both(g));
        let cacb = E::mul(ca, cb);
        let cacg = E::mul(ca, cg);
        let cacgsb = E::mul(cacg, sb);
        let sasg = E::mul(sg, sa);
        let cgsa = E::mul(cg, sa);
        let casbsg = E::mul(E::mul(sb, ca), sg);
        let cbsa = E::mul(cb, sa);
        let cgsasb = E::mul(sb, cgsa);
        let casg = E::mul(ca, sg);
        let sasbsg = E::mul(E::mul(sa, sb), sg);
        let cbcg = E::mul(cg, cb);
        let cbsg = E::mul(sg, cb);
        let k1 = E::sub(-cacgsb, sasg);
        let k2 = E::sub(cgsa, casbsg);
        let k3 = E::sub(cgsasb, casg);
        let k4 = E::add(cacg, sasbsg);
        for q in &mut self.at {
            let [x, y, z] = three(q);
            q[0] = E::add(E::add(E::mul(k1, z), E::mul(cacb, x)), E::mul(k2, y));
            q[1] = E::add(E::sub(E::mul(k3, z), E::mul(x, cbsa)), E::mul(k4, y));
            q[2] = E::add(E::add(E::mul(z, cbcg), E::mul(x, sb)), E::mul(y, cbsg));
        }
    }

    /// `MRISprojectOntoSphere` (§152.2): every vertex there is moved along its ray to `radius` (0: 100), the surface a
    /// sphere from then on; one that was none is centred first.
    pub fn project_onto_sphere(&mut self, radius: f64) {
        self.onto_sphere(radius);
        self.orient();
    }

    /// The vertices alone: the faces keep their measures.
    fn onto_sphere(&mut self, radius: f64) {
        let radius = if radius.abs() < f64::from(f32::EPSILON) {
            100.0
        } else {
            radius
        };
        if !matches!(self.kind, form::SPHERE | form::PARAMETERIZED_SPHERE) {
            self.move_centre([0.0; 3]);
        }
        self.radius = radius;
        self.forget_distances();
        fn onto<R: Real>(p: [f32; 3], radius: f64) -> [f32; 3] {
            let c = p.map(R::wide);
            let far = R::sqrt64(R::add64(
                R::add64(R::mul64(c[0], c[0]), R::mul64(c[1], c[1])),
                R::mul64(c[2], c[2]),
            ));
            let d = if far.abs() < f64::from(f32::EPSILON) {
                0.0
            } else {
                R::sub64(1.0, R::div64(radius, far))
            };
            c.map(|c| R::narrow(R::sub64(c, R::mul64(d, c))))
        }
        let ripped = self.ripped.take();
        for (v, q) in self.at.iter_mut().enumerate() {
            if ripped.as_ref().is_some_and(|r| r[v]) {
                continue;
            }
            let p = three(q);
            let mut to = onto::<Plain>(p, radius);
            if to.iter().any(|c| c.is_nan()) {
                to = onto::<Exact>(p, radius);
            }
            q[..3].copy_from_slice(&to);
        }
        self.ripped = ripped;
        if self.kind != form::PARAMETERIZED_SPHERE {
            self.kind = form::SPHERE;
        }
    }

    /// `mrisProjectSurface` (§154.3) of a sphere: every vertex back on it; any other kind stays as it is.
    pub fn project_back(&mut self) {
        if matches!(self.kind, form::SPHERE | form::PARAMETERIZED_SPHERE) {
            self.project_onto_sphere(self.radius);
        }
    }

    /// The same before measures: the faces' signs are left to them, unless somebody asks for the angles, whose signs only a projection
    /// turns.
    pub fn project_back_to_measure(&mut self) {
        if self.angle.is_some() {
            self.project_back();
        } else if matches!(self.kind, form::SPHERE | form::PARAMETERIZED_SPHERE) {
            self.onto_sphere(self.radius);
        }
    }

    /// `MRISevertSurface` (§144.7): the inside out, every face's first two corners swapped.
    pub fn evert(&mut self) {
        let faces = self.mesh.faces().iter().enumerate();
        let turned = faces
            .map(|(f, &[a, b, c])| {
                if self.is_face_ripped(f) {
                    [a, b, c]
                } else {
                    [b, a, c]
                }
            })
            .collect();
        self.mesh = std::sync::Arc::new(self.mesh.with_corners(turned));
    }

    /// Every x with the other sign (`all`), or those of the vertices that were not taken out (`MRISreverse`, §16), and every face's corners in
    /// the other order.
    pub fn mirror(&mut self, all: bool) {
        self.forget_distances();
        for v in 0..self.at.len() {
            if all || !self.is_ripped(v) {
                self.at[v][0] = -self.at[v][0];
            }
        }
        let faces = self.mesh.faces().iter().map(|&[a, b, c]| [c, b, a]);
        self.mesh = std::sync::Arc::new(self.mesh.with_corners(faces.collect()));
    }

    /// `MRISdisturbVertices` (§45): every x and y (never z) moved by a random number up to `by`, and the measures.
    pub fn disturb(&mut self, p: &mut Process, by: f64) -> Result<(), Stop> {
        self.forget_distances();
        let file: Vec<usize> = self.in_file_order().collect();
        for v in file {
            for k in 0..2 {
                let r = p.random_number(-by, by)?;
                let c = &mut self.at[v][k];
                *c = E::narrow(E::add64(E::wide(*c), r));
            }
        }
        self.measure(p)
    }

    /// `MRISreadOriginalProperties` (§124.7) once the file's positions are read: they become the original ones with their measures;
    /// the surface as it was measured again, its area the original one.
    pub fn take_original(&mut self, p: &mut Process, at: Vec<Four>) -> Result<(), Stop> {
        let kind = self.kind;
        let own = std::mem::replace(&mut self.at, at);
        self.forget_distances();
        self.sets.insert(set::TEMPORARY, own);
        self.kind = form::PATCH;
        self.set_original();
        self.measure(p)?;
        self.measure_triangles(p);
        self.store();
        self.kind = kind;
        self.back(p, set::TEMPORARY)?;
        self.measure(p)?;
        self.measure_triangles(p);
        // (on a sphere the faces turned over count no more)
        if matches!(self.kind, form::ELLIPSOID..=form::SPHERICAL_PATCH) {
            self.orient();
        }
        self.totals.original_area = self.totals.area;
        Ok(())
    }

    /// Every vertex's neighbours to three hops are from now on all it has in use (`mrisStoreVtotalInV3num`, §144.3).
    pub fn take_all_as_near(&mut self) {
        let rings = std::sync::Arc::make_mut(&mut self.rings);
        for (c, used) in rings.count.iter_mut().zip(&rings.used) {
            c[2] = c[usize::from((*used).max(1)) - 1];
        }
    }

    /// `MRIScenterSphere` (§19): the sphere that fits the vertices best moved to the origin and scaled to 100 mm. FS-114: a
    /// surface without a vertex is refused.
    pub fn centre_sphere(&mut self, p: &mut Process) -> Result<(), Stop> {
        p.put_err(b"Finding true center and radius of Spherical Surface...");
        if self.at.is_empty() {
            p.note(
                &FS_114,
                "a surface without a vertex refused (FreeSurfer searches its centre for ever)",
            );
            return p.error_exit(
                codes::BAD_PARM,
                b"MRIScenterSphere: the surface has no vertex, so it has no centre",
            );
        }
        let points: Vec<[f64; 3]> = self
            .in_file_order()
            .map(|v| three(&self.at[v]).map(E::wide))
            .collect();
        let n = points.len() as f64;
        let from = |q: &[f64; 3], c: [f64; 3]| -> [f64; 3] {
            std::array::from_fn(|k| E::sub64(q[k], c[k]))
        };
        let square = |c: [f64; 3]| {
            let mut s = 0.0;
            for q in &points {
                let [x, y, z] = from(q, c).map(|d| E::mul64(d, d));
                s = E::add64(s, E::add64(E::add64(x, y), z));
            }
            E::div64(s, n)
        };
        let energy = |c: [f64; 3], r2: f64| {
            let mut s = 0.0;
            for q in &points {
                let [x, y, z] = from(q, c).map(|d| E::mul64(d, d));
                let e = E::sub64(E::add64(E::add64(y, x), z), r2);
                s = E::add64(s, E::mul64(e, e));
            }
            s
        };
        let (mut low, mut high) = ([10_000f64; 3], [-10_000f64; 3]);
        for q in &points {
            for k in 0..3 {
                if q[k] > high[k] {
                    high[k] = q[k];
                }
                if q[k] < low[k] {
                    low[k] = q[k];
                }
            }
        }
        let mut c: [f64; 3] = std::array::from_fn(|k| E::mul64(E::add64(low[k], high[k]), 0.5));
        let mut r2 = square(c);
        let mut e = energy(c, r2);
        let origin = [0.0; 3];
        let at_origin = energy(origin, 10_000.0);
        if at_origin < e {
            (c, r2, e) = (origin, 10_000.0, at_origin);
        }
        let own = square(origin);
        let at_origin = energy(origin, own);
        if at_origin < e {
            (c, r2, e) = (origin, own, at_origin);
        }
        let size = |g: [f64; 3]| {
            let [x, y, z] = g.map(|g| E::mul64(g, g));
            E::sqrt64(E::add64(E::add64(x, y), z))
        };
        let mut last = E::add64(e, 1.0);
        let mut rounds = 0;
        while e < last {
            rounds += 1;
            if rounds > 100 {
                break;
            }
            last = e;
            let mut g = [0.0f64; 3];
            for q in &points {
                let d = from(q, c);
                let [x, y, z] = d.map(|d| E::mul64(d, d));
                let e = E::sub64(E::add64(E::add64(x, y), z), r2);
                g[0] = E::add64(g[0], E::mul64(d[0], e));
                g[1] = E::add64(g[1], E::mul64(d[1], e));
                g[2] = E::add64(g[2], E::mul64(e, d[2]));
            }
            let mut g = g.map(|g| E::div64(g, n));
            let d = size(g);
            if d > 1.0 {
                g = g.map(|g| E::div64(g, d));
            }
            let mut step = 2.0;
            let mut to = c;
            // (the next tries hang on nothing they find: eight at once, taken in their order)
            let mut tried = [f64::NAN; TRIES].into_iter();
            while e >= last {
                step = E::mul64(step, 0.5);
                let at = |step: f64| -> [f64; 3] {
                    std::array::from_fn(|k| E::add64(E::mul64(g[k], step), c[k]))
                };
                to = at(step);
                e = tried.next().filter(|e| !e.is_nan()).unwrap_or_else(|| {
                    let steps: [f64; TRIES] = std::array::from_fn(|k| step * 0.5f64.powi(k as i32));
                    tried = energies(&points, steps.map(at)).into_iter();
                    let first = tried.next().filter(|e| !e.is_nan());
                    // (a number that is none has x86-64's bits)
                    first.unwrap_or_else(|| energy(to, square(to)))
                });
                if E::mul64(step, size(g)) < 1e-11 {
                    break;
                }
            }
            if e < last {
                c = to;
                r2 = square(c);
            } else {
                e = energy(c, r2);
            }
        }
        let by = E::sqrt64(E::div64(10_000.0, r2));
        for q in &mut self.at {
            for k in 0..3 {
                let d = E::sub64(E::wide(q[k]), c[k]);
                q[k] = E::narrow(E::add64(E::mul64(d, by), 0.0));
            }
        }
        for _ in 0..2 {
            for q in &mut self.at {
                let [x, y, z] = three(q);
                let r2 = E::add(E::add(E::mul(y, y), E::mul(x, x)), E::mul(z, z));
                let by = E::div64(100.0, E::sqrt64(E::wide(r2)));
                for c in &mut q[..3] {
                    *c = E::narrow(E::mul64(E::wide(*c), by));
                }
            }
        }
        p.put_err(
            format!("done\nSurface centered at (0,0,0) with radius 100.0 in {rounds} iterations\n")
                .as_bytes(),
        );
        Ok(())
    }

    /// The current positions made the original ones (`MRISsetOriginalXYZfromXYZ`), the original distances forgotten.
    pub fn set_original(&mut self) {
        self.forget_original_distances();
        self.original_kind = self.kind;
        self.sets.insert(set::ORIGINAL, self.at.clone());
    }

    /// A set of positions kept, when it is.
    pub fn kept(&self, which: i32) -> Option<&[Four]> {
        self.sets.get(&which).map(Vec::as_slice)
    }

    /// `MRISsaveVertexPositions(surface, which)` (§25). The canonical set gives the surface its radius (§26).
    pub fn save(&mut self, p: &mut Process, which: i32) -> Result<(), Stop> {
        match which {
            set::ORIGINAL => self.set_original(),
            set::TEMPORARY | set::CANONICAL | set::INFLATED..=set::LAYER_IV => {
                self.sets.insert(which, self.at.clone());
                if which == set::CANONICAL {
                    let r = mean_radius(self.in_file_order(), &self.at);
                    self.radius = f64::from(p.nint(r) as f32);
                }
            }
            _ if self.at.is_empty() => {}
            _ => return Err(failed(p, METRIC, 3230, "false")),
        }
        Ok(())
    }

    /// `MRISrestoreVertexPositions(surface, which)` (§25): a set made the current positions; any number that names none
    /// gives the temporary one.
    pub fn back(&mut self, p: &mut Process, which: i32) -> Result<(), Stop> {
        let which = match which {
            set::ORIGINAL | set::CANONICAL | set::INFLATED..=set::LAYER_IV => which,
            _ => set::TEMPORARY,
        };
        if which == set::ORIGINAL {
            for kind in [self.kind, self.original_kind] {
                if along_sphere(kind).is_none() {
                    return Err(failed(p, "mrisurf_base.cpp", 63, "false"));
                }
            }
        }
        let at = self.positions(which).into_owned();
        self.distance.hops = 0;
        if self.kind == form::SPHERICAL_PATCH && which != set::CANONICAL {
            let mut given = at.clone();
            if matches!(which, set::TARGET | set::LAYER_IV) {
                let temporary = self.positions(set::TEMPORARY).into_owned();
                let differ = |v: usize| {
                    !self.is_ripped(v)
                        && (0..3).any(|k| given[v][k].to_bits() != temporary[v][k].to_bits())
                };
                if (0..at.len()).any(differ) {
                    if p.mode().reproduce() {
                        p.note(&FS_115, "the canonical positions taken from the temporary set, as in FreeSurfer");
                        given = temporary;
                    } else {
                        p.note(&FS_115, "the canonical positions taken from the set asked for (FreeSurfer: the temporary one)");
                    }
                }
            }
            let mut canonical = self.positions(set::CANONICAL).into_owned();
            for (v, c) in canonical.iter_mut().enumerate() {
                if !self.is_ripped(v) {
                    *c = given[v];
                }
            }
            self.sets.insert(set::CANONICAL, canonical);
        }
        self.at = at;
        self.measure_bounds();
        Ok(())
    }

    /// `MRISstoreMetricProperties` (§28): the measures kept as the original ones.
    pub fn store(&mut self) {
        for v in 0..self.vertices() {
            if !self.is_ripped(v) {
                self.original_area[v] = self.area[v];
            }
        }
        if let Some(values) = &self.distance.values {
            let made = self.original_distance.values.is_none();
            let to = self
                .original_distance
                .values
                .get_or_insert_with(|| vec![0.0; values.len()]);
            let without = made.then(|| vec![true; self.at.len()]);
            let mut without = without.or(self.original_distance.without.take());
            for v in 0..self.at.len() {
                let there = !self.ripped.as_ref().is_some_and(|r| r[v])
                    && !self.distance.without.as_ref().is_some_and(|w| w[v]);
                if there {
                    let places = self.rings.all_places(v);
                    to[places.clone()].copy_from_slice(&values[places]);
                    if let Some(w) = &mut without {
                        w[v] = false;
                    }
                }
            }
            self.original_distance.without = without.filter(|w| w.contains(&true));
        }
        for f in 0..self.face.len() {
            if !self.is_face_ripped(f) {
                self.face_original_area[f] = self.face[f][3];
            }
        }
        if let Some(a) = &self.angle {
            let mut to = self
                .original_angle
                .take()
                .unwrap_or_else(|| vec![[0.0; 3]; a.len()]);
            for (f, to) in to.iter_mut().enumerate() {
                if !self.is_face_ripped(f) {
                    *to = a[f];
                }
            }
            self.original_angle = Some(to);
        } else {
            self.original_angle = None;
        }
        self.totals.original_area = self.totals.area;
    }

    /// `MRISrestoreMetricProperties` (§28): the measures kept taken back.
    pub fn restore(&mut self) {
        for v in 0..self.vertices() {
            if !self.is_ripped(v) {
                self.area[v] = self.original_area[v];
            }
        }
        if let (Some(to), Some(from)) = (&mut self.distance.values, &self.original_distance.values)
        {
            for v in 0..self.at.len() {
                if !self.ripped.as_ref().is_some_and(|r| r[v]) {
                    let places = self.rings.all_places(v);
                    to[places.clone()].copy_from_slice(&from[places]);
                }
            }
        }
        for f in 0..self.face.len() {
            if !self.is_face_ripped(f) {
                self.face[f][3] = self.face_original_area[f];
            }
        }
        self.angle = self.original_angle.clone();
        self.totals.area = self.totals.original_area;
    }

    /// `MRISscaleDistances` (§20): the distances in use times `by`.
    pub fn scale_distances(&mut self, by: f32) {
        let Some(values) = &mut self.distance.values else {
            return;
        };
        for v in 0..self.at.len() {
            if !self.ripped.as_ref().is_some_and(|r| r[v]) {
                for d in &mut values[self.rings.all_places(v)] {
                    *d = E::mul(*d, by);
                }
            }
        }
    }

    /// `MRISpercentDistanceError` (§20).
    pub fn percent_distance_error(&self, p: &mut Process) -> Result<f64, Stop> {
        let scale = if self.patch {
            1.0
        } else {
            // (a NaN is not above 0)
            for (area, line, test) in [
                (self.totals.area, 1682, "mris->total_area > 0.0"),
                (self.totals.original_area, 1683, "mris->orig_area > 0.0"),
            ] {
                let some = area > 0.0;
                if !some {
                    return Err(failed(p, METRIC, line, test));
                }
            }
            E::wide(E::sqrt(E::div(self.totals.original_area, self.totals.area)))
        };
        let (mut distance, mut original, mut error) = (0.0f64, 0.0f64, 0.0f64);
        let mut n = 0i32;
        for v in self.in_file_order() {
            if self.is_ripped(v) {
                continue;
            }
            for i in self.rings.places(v, self.rings.used[v]) {
                let of = |d: &crate::shape::Distances| match d.values() {
                    Some(x) if d.has(v) => E::wide(x[i]),
                    _ => 0.0,
                };
                let d = E::mul64(of(&self.distance), scale);
                let o = of(&self.original_distance);
                distance = E::add64(distance, d);
                original = E::add64(original, o);
                error = E::add64(E::sub64(d, o).abs(), error);
                n += 1;
            }
        }
        if p.gdiag & larmorx_fs_core::process::DIAG_VERBOSE != 0 {
            for (sum, what) in [(distance, "dist"), (original, "dist_orig")] {
                if sum == 0.0 {
                    let t = format!("MRISpercentDistanceError called when all {what} zero\n");
                    p.put_err(t.as_bytes());
                }
            }
        }
        if n > 0 {
            original = E::div64(original, f64::from(n));
            error = E::div64(error, f64::from(n));
        }
        Ok(if original.abs() < f64::from(f32::EPSILON) {
            100_000.0
        } else {
            E::mul64(100.0, E::div64(error, original))
        })
    }

    /// `MRISzeroNegativeAreas` (§21): areas below 0 made 0.
    pub fn zero_negative_areas(&mut self) {
        for v in 0..self.vertices() {
            if !self.is_ripped(v) && self.area[v] < 0.0 {
                self.area[v] = 0.0;
            }
        }
        for f in 0..self.face.len() {
            if !self.is_face_ripped(f) && self.face[f][3] < 0.0 {
                self.face[f][3] = 0.0;
            }
        }
    }

    /// `MRISscaleBrainArea`: the surface scaled around its centre to its original area, and measured again.
    pub fn scale_to_original_area(&mut self, p: &mut Process) -> Result<(), Stop> {
        let t = &self.totals;
        let by = E::sqrt(E::div(t.original_area, E::add(t.area, t.negative_area)));
        self.scale_around_centre([by; 3]);
        self.measure(p)
    }
}
