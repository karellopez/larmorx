// SPDX-License-Identifier: Apache-2.0
//! The metric properties (`MRIScomputeMetricProperties`, §38 to §42): the vertices' normals and areas, the faces' areas and
//! normals, the box, the distances, which faces are inside out.
//!
//! The faces are worked on sixteen side by side, and what each corner holds is added to its vertex in the order of the
//! faces, which is the order of the vertex's own list: the same sums as FreeSurfer's, vertex by vertex.

use larmorx_core::defects::FS_121;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::process::{Process, Stop};

use crate::real::{Exact, Plain, Real, less, three};
use crate::shape::{Box3, Four, Shape, form};
use crate::threads::{each, pieces, ranges};

/// The faces worked on side by side.
const LANES: usize = 16;

/// FNV-1a of the three numbers' bytes, as a move in -0.001 to 0.001 mm (§40's `h`).
pub(crate) fn shift(round: u32, vertex: u32, counter: u32) -> f32 {
    let mut hash: u64 = 0x811c_9dc5;
    for n in [round, vertex, counter] {
        for b in n.to_le_bytes() {
            hash = (hash ^ u64::from(b)).wrapping_mul(16_777_619);
        }
    }
    let f = (hash % (1 << 32)) as f64 / 4_294_967_295.0;
    (0.002 * f - 0.001) as f32
}

/// §40's cross product of the edge that comes into a corner and the one that goes out.
#[inline(always)]
fn cross<R: Real>(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        R::sub(R::mul(a[1], b[2]), R::mul(b[1], a[2])),
        R::sub(R::mul(b[0], a[2]), R::mul(a[0], b[2])),
        R::sub(R::mul(a[0], b[1]), R::mul(b[0], a[1])),
    ]
}

/// A vector's length, its squares added in order.
#[inline(always)]
fn length<R: Real>(v: [f32; 3]) -> f32 {
    R::sqrt(R::add(
        R::add(R::mul(v[0], v[0]), R::mul(v[1], v[1])),
        R::mul(v[2], v[2]),
    ))
}

/// `v` divided by its length where that is above 0.
#[inline(always)]
fn unit<R: Real>(v: [f32; 3]) -> [f32; 3] {
    let len = length::<R>(v);
    if len > 0.0 {
        v.map(|c| R::div(c, len))
    } else {
        v
    }
}

/// A face's three corners: each one's unit normal and, beside it, its area.
#[inline(always)]
fn corners<R: Real>(p: [[f32; 3]; 3]) -> [Four; 3] {
    let edges = [
        less::<R>(p[1], p[0]),
        less::<R>(p[2], p[1]),
        less::<R>(p[0], p[2]),
    ];
    let units = edges.map(unit::<R>);
    std::array::from_fn(|c| {
        let (a, b) = ((c + 2) % 3, c);
        let [x, y, z] = unit::<R>(cross::<R>(units[a], units[b]));
        let area = R::div(length::<R>(cross::<R>(edges[a], edges[b])), 2.0);
        [x, y, z, area]
    })
}

/// A face's unit normal and, beside it, its area (§41).
#[inline(always)]
fn face<R: Real>(p: [[f32; 3]; 3]) -> Four {
    let (a, b) = (less::<R>(p[1], p[0]), less::<R>(p[2], p[0]));
    let n = [
        R::sub(R::mul(b[2], a[1]), R::mul(a[2], b[1])),
        R::sub(R::mul(a[2], b[0]), R::mul(a[0], b[2])),
        R::sub(R::mul(a[0], b[1]), R::mul(a[1], b[0])),
    ];
    let s = n.map(|c| R::mul(c, c));
    let area = R::mul(R::sqrt(R::add(s[2], R::add(s[0], s[1]))), 0.5);
    let len = R::sqrt(R::add(R::add(s[1], s[0]), s[2]));
    let by = if len.abs() < f32::EPSILON {
        1.0
    } else {
        R::div(1.0, len)
    };
    [R::mul(n[0], by), R::mul(n[1], by), R::mul(by, n[2]), area]
}

/// A face's three angles (§41), by FreeSurfer's table of arctangents.
fn angles(p: &mut Process, q: [[f32; 3]; 3], n: Four) -> [f32; 3] {
    type E = Exact;
    std::array::from_fn(|k| {
        let (o, u, w) = (q[k], q[(k + 2) % 3], q[(k + 1) % 3]);
        let (a, b) = (less::<E>(u, o), less::<E>(w, o));
        // (B x A) . n, the last product first
        let c = [
            E::sub(E::mul(b[1], a[2]), E::mul(b[2], a[1])),
            E::sub(E::mul(b[2], a[0]), E::mul(a[2], b[0])),
            E::sub(E::mul(b[0], a[1]), E::mul(b[1], a[0])),
        ];
        let t: [f32; 3] = std::array::from_fn(|k| E::mul(c[k], n[k]));
        let t = E::add(t[2], E::add(t[1], t[0]));
        let d: [f32; 3] = std::array::from_fn(|k| E::mul(a[k], b[k]));
        p.fast_approx_atan2f(t, E::add(d[2], E::add(d[0], d[1])))
    })
}

/// Whether a face's normal points inwards, seen from the origin (§42).
#[inline(always)]
fn inwards<R: Real>(p: [[f32; 3]; 3], n: Four) -> bool {
    let sum: [f32; 3] =
        std::array::from_fn(|k| R::mul(R::add(R::add(p[0][k], p[1][k]), p[2][k]), n[k]));
    R::add(R::add(sum[0], sum[1]), sum[2]) < 0.0
}

fn nan(v: &Four) -> bool {
    v.iter().any(|c| c.is_nan())
}

/// A face's sixteen neighbours in the list side by side: their corners by axis.
type Block = [[[f32; LANES]; 3]; 3];

#[inline(always)]
fn gather(at: &[Four], faces: &[[u32; 3]; LANES]) -> Block {
    let mut p: Block = [[[0.0; LANES]; 3]; 3];
    for (i, f) in faces.iter().enumerate() {
        for (k, &v) in f.iter().enumerate() {
            let q = &at[v as usize];
            for a in 0..3 {
                p[k][a][i] = q[a];
            }
        }
    }
    p
}

/// Every corner's normal and area, added to its vertex.
struct CornerSums<'a> {
    s: &'a Shape,
    to: &'a mut [Four],
}

impl Kernel for CornerSums<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let CornerSums { s, to } = self;
        let mut add = |i: usize, f: &[u32; 3], c: [Four; 3]| {
            if s.is_face_ripped(i) {
                return;
            }
            for (&v, c) in f.iter().zip(c) {
                let t = &mut to[v as usize];
                *t = std::array::from_fn(|k| t[k] + c[k]);
            }
        };
        let (blocks, rest) = s.mesh.faces().as_chunks::<LANES>();
        for (b, faces) in blocks.iter().enumerate() {
            let p = gather(&s.at, faces);
            let mut c = [[[0f32; LANES]; 4]; 3];
            for i in 0..LANES {
                let one = corners::<Plain>(p.map(|q| q.map(|a| a[i])));
                for k in 0..3 {
                    for a in 0..4 {
                        c[k][a][i] = one[k][a];
                    }
                }
            }
            for (i, f) in faces.iter().enumerate() {
                add(b * LANES + i, f, c.map(|q| q.map(|a| a[i])));
            }
        }
        let done = blocks.len() * LANES;
        for (i, f) in rest.iter().enumerate() {
            add(done + i, f, corners::<Plain>(s.places(f)));
        }
    }
}

/// The corners of a piece of the faces, for the threads to add up afterwards.
struct Corners<'a> {
    s: &'a Shape,
    first: usize,
    to: &'a mut [[Four; 3]],
}

impl Kernel for Corners<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let faces = &self.s.mesh.faces()[self.first..][..self.to.len()];
        let (blocks, rest) = faces.as_chunks::<LANES>();
        let (to, last) = self.to.split_at_mut(blocks.len() * LANES);
        for (faces, to) in blocks.iter().zip(to.chunks_exact_mut(LANES)) {
            let p = gather(&self.s.at, faces);
            for (i, to) in to.iter_mut().enumerate() {
                *to = corners::<Plain>(p.map(|q| q.map(|a| a[i])));
            }
        }
        for (f, to) in rest.iter().zip(last) {
            *to = corners::<Plain>(self.s.places(f));
        }
    }
}

/// A piece of the faces' normals and areas; the ripped ones keep theirs. With `signed` the faces that point inwards are
/// turned round.
struct Faces<'a> {
    at: &'a [Four],
    faces: &'a [[u32; 3]],
    ripped: Option<&'a [bool]>,
    signed: bool,
    to: &'a mut [Four],
}

impl Faces<'_> {
    #[inline(always)]
    fn one<R: Real>(p: [[f32; 3]; 3], signed: bool) -> Four {
        let f = face::<R>(p);
        if signed && inwards::<R>(p, f) {
            f.map(|c| -c)
        } else {
            f
        }
    }
}

impl Kernel for Faces<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let signed = self.signed;
        let (blocks, rest) = self.faces.as_chunks::<LANES>();
        let done = blocks.len() * LANES;
        let (to, last) = self.to.split_at_mut(done);
        let skip = |i: usize| self.ripped.is_some_and(|r| r[i]);
        for (b, (faces, to)) in blocks.iter().zip(to.chunks_exact_mut(LANES)).enumerate() {
            let p = gather(self.at, faces);
            let mut n = [[0f32; LANES]; 4];
            for i in 0..LANES {
                let one = Faces::one::<Plain>(p.map(|q| q.map(|a| a[i])), signed);
                for a in 0..4 {
                    n[a][i] = one[a];
                }
            }
            for (i, to) in to.iter_mut().enumerate() {
                if !skip(b * LANES + i) {
                    *to = n.map(|a| a[i]);
                    if nan(to) {
                        *to = Faces::one::<Exact>(p.map(|q| q.map(|a| a[i])), signed);
                    }
                }
            }
        }
        for (i, (f, to)) in rest.iter().zip(last).enumerate() {
            if !skip(done + i) {
                *to = Faces::one::<Exact>(f.map(|v| three(&self.at[v as usize])), signed);
            }
        }
    }
}

/// A third of a sum of faces' areas (§40's `area / 3`).
#[inline(always)]
fn third(sum: f32) -> f32 {
    <Exact as Real>::narrow(<Exact as Real>::div64(<Exact as Real>::wide(sum), 3.0))
}

impl Shape {
    /// A face's corners' positions.
    #[inline(always)]
    fn places(&self, f: &[u32; 3]) -> [[f32; 3]; 3] {
        f.map(|v| three(&self.at[v as usize]))
    }

    /// The box around the vertices (§16).
    pub fn measure_bounds(&mut self) {
        let (mut low, mut high) = ([10_000f32; 3], [-10_000f32; 3]);
        for p in &self.at {
            for k in 0..3 {
                // (a NaN is neither above nor below)
                if p[k] > high[k] {
                    high[k] = p[k];
                }
                if p[k] < low[k] {
                    low[k] = p[k];
                }
            }
        }
        self.bounds = Box3 {
            low,
            high,
            centre: std::array::from_fn(|k| {
                <Exact as Real>::mul(0.5, <Exact as Real>::add(low[k], high[k]))
            }),
        };
    }

    /// The sums of each vertex's corners' normals and areas.
    fn corner_sums(&self) -> Vec<Four> {
        let n = self.vertices();
        let mut sum = vec![[0f32; 4]; n];
        if self.threads <= 1 {
            wide::run(CornerSums {
                s: self,
                to: &mut sum,
            });
            return sum;
        }
        let mut all = vec![[[0f32; 4]; 3]; self.mesh.faces().len()];
        each(self.threads, pieces(&mut all, 4096), |(first, to)| {
            wide::run(Corners { s: self, first, to });
        });
        let lists = self.mesh.corners();
        each(self.threads, pieces(&mut sum, 4096), |(first, sum)| {
            for (k, s) in sum.iter_mut().enumerate() {
                for c in lists.of(first + k) {
                    if !self.is_face_ripped(c.face()) {
                        let q = &all[c.face()][c.place()];
                        *s = std::array::from_fn(|k| s[k] + q[k]);
                    }
                }
            }
        });
        sum
    }

    /// One vertex's sum, with every NaN as the original's build gives it; whether it has a face.
    fn corner_sum(&self, v: usize) -> (Four, bool) {
        let mut s = [0f32; 4];
        let mut any = false;
        for c in self.mesh.corners().of(v) {
            if self.is_face_ripped(c.face()) {
                continue;
            }
            any = true;
            let q = corners::<Exact>(self.places(&self.mesh.faces()[c.face()]))[c.place()];
            s = std::array::from_fn(|k| <Exact as Real>::add(s[k], q[k]));
        }
        (s, any)
    }

    /// The vertices' normals and areas (§40); the vertices whose faces' corners have no direction together move, up to
    /// five times. The number of vertices that moved.
    ///
    /// With `crossed` the faces of each vertex that moves are crossed again ([`Shape::cross_face`]).
    pub(crate) fn measure_normals(&mut self, p: &mut Process, crossed: bool) -> usize {
        if let Some(r) = &self.ripped_faces {
            for (f, _) in self.mesh.faces().iter().zip(r).filter(|(_, r)| **r) {
                for v in f.map(|v| v as usize) {
                    // (the measures of a whole surface leave a ripped vertex as it is)
                    if crossed || !self.ripped.as_ref().is_some_and(|r| r[v]) {
                        self.border[v] = true;
                    }
                }
            }
        }
        let sums = self.corner_sums();
        // a vertex's normal and area taken from its sum, or not
        let settle = |s: &mut Shape, v: usize, mut sum: Four, exact: bool| {
            if !exact && nan(&sum) {
                sum = s.corner_sum(v).0;
            }
            let n = three(&sum);
            let len = length::<Exact>(n);
            if !(len > 0.0) && s.has_face(v) {
                return false;
            }
            s.area[v] = third(sum[3]);
            if s.original_area[v] < 0.0 {
                s.original_area[v] = s.area[v];
            }
            let [x, y, z] = unit::<Exact>(n);
            s.normal[v] = [x, y, z, 0.0];
            true
        };
        let mut kept = Vec::new();
        for (v, &sum) in sums.iter().enumerate() {
            if !self.is_ripped(v) && !settle(self, v, sum, false) {
                kept.push(v);
            }
        }
        // in the order of the file's numbers
        kept.sort_unstable_by_key(|&v| self.file_number(v));
        let first = kept.len();
        for round in 0..5 {
            if round > 0 {
                kept.retain(|&v| {
                    let sum = self.corner_sum(v).0;
                    !settle(self, v, sum, true)
                });
            }
            for &v in &kept {
                self.nudge(v, round);
                if crossed {
                    let mesh = self.mesh.clone();
                    for c in mesh.corners().of(v) {
                        self.cross_face(c.face());
                    }
                }
            }
        }
        if !kept.is_empty() {
            // (those of the fifth round are not looked at again)
            p.note(
                &FS_121,
                "a vertex without a normal after five moves keeps the one it had (FreeSurfer: memory contents)",
            );
        }
        first
    }

    fn has_face(&self, v: usize) -> bool {
        self.mesh
            .corners()
            .of(v)
            .iter()
            .any(|c| !self.is_face_ripped(c.face()))
    }

    /// One move of a vertex without a normal, its neighbours with it unless the surface is flat.
    fn nudge(&mut self, v: usize, round: u32) {
        let number = self.file_number(v);
        let mut counter = 0;
        let mut moved = |p: &mut Four, axes: usize| {
            for c in &mut p[..axes] {
                *c = <Exact as Real>::add(*c, shift(round, number, counter));
                counter += 1;
            }
        };
        if matches!(self.kind, form::PLANE | form::PATCH) {
            moved(&mut self.at[v], 2);
            return;
        }
        moved(&mut self.at[v], 3);
        for i in self.rings.places(v, 1) {
            moved(&mut self.at[self.rings.items[i] as usize], 3);
        }
    }

    /// `MRIScomputeNormals`: the vertices' normals and areas alone, the faces' normals left as cross products.
    pub fn measure_normals_alone(&mut self, p: &mut Process) {
        for f in 0..self.face.len() {
            if self.mesh.faces()[f]
                .iter()
                .any(|&v| !self.is_ripped(v as usize))
            {
                self.cross_face(f);
            }
        }
        self.measure_normals(p, true);
    }

    /// A face's normal as the cross product of two of its edges, not of unit length (§40).
    fn cross_face(&mut self, f: usize) {
        if !self.is_face_ripped(f) {
            let [a, b, c] = self.places(&self.mesh.faces()[f]);
            let [x, y, z] = cross::<Exact>(less::<Exact>(c, a), less::<Exact>(b, c));
            self.face[f] = [x, y, z, self.face[f][3]];
        }
    }

    /// The faces' normals and areas (§41), signed (§42) where the kind of surface has an inside.
    fn measure_faces(&mut self, signed: bool) {
        let mut to = std::mem::take(&mut self.face);
        let jobs = pieces(&mut to, 4096);
        each(self.threads, jobs, |(first, to)| {
            wide::run(Faces {
                at: &self.at,
                faces: &self.mesh.faces()[first..][..to.len()],
                ripped: self.ripped_faces.as_ref().map(|r| &r[first..]),
                signed,
                to,
            });
        });
        self.face = to;
    }

    /// The vertices' areas from their faces' (§41): of the faces there are, or of all (a plane's).
    fn measure_areas(&mut self, all: bool) {
        let mut sum = vec![0f32; self.vertices()];
        for (i, f) in self.mesh.faces().iter().enumerate() {
            if all || !self.is_face_ripped(i) {
                for &v in f {
                    let s = &mut sum[v as usize];
                    *s = <Exact as Real>::add(*s, self.face[i][3].abs_if(!all));
                }
            }
        }
        for (v, s) in sum.into_iter().enumerate() {
            if !self.is_ripped(v) {
                self.area[v] = third(s);
            }
        }
    }

    /// A reproducible sum over the faces there are (§41).
    fn over_faces(&self, term: impl Fn(usize) -> Option<f64>) -> f64 {
        let mut total = 0.0;
        for r in ranges(self.face.len()) {
            let mut part = 0.0;
            for f in r {
                if !self.is_face_ripped(f)
                    && let Some(t) = term(f)
                {
                    part = <Exact as Real>::add64(t, part);
                }
            }
            total = <Exact as Real>::add64(total, part);
        }
        total
    }

    /// The mean distance between neighbours, and its deviation (§41).
    fn measure_mean_distance(&mut self) {
        type E = Exact;
        let n = self.vertices();
        let order: Option<&[u32]> = self.order.as_ref().map(|o| o.new_of());
        let (mut sum, mut squares, mut count) = (0.0f64, 0.0f64, 0.0f64);
        if let Some(values) = self.distance.values() {
            for r in ranges(n) {
                let (mut s, mut q, mut c) = (0.0f64, 0.0f64, 0.0f64);
                for i in r {
                    let v = order.map_or(i, |o| o[i] as usize);
                    if self.is_ripped(v) {
                        continue;
                    }
                    let places = self.rings.places(v, 1);
                    for (&w, &d) in self.rings.items[places.clone()].iter().zip(&values[places]) {
                        if self.is_ripped(w as usize) {
                            continue;
                        }
                        let d = E::wide(d);
                        s = E::add64(s, d);
                        q = E::add64(E::mul64(d, d), q);
                        c += 1.0;
                    }
                }
                sum = E::add64(sum, s);
                squares = E::add64(squares, q);
                count += c;
            }
        }
        let mean = E::div64(sum, count);
        let spread = E::sub64(E::div64(squares, count), E::mul64(mean, mean));
        self.totals.distance = mean;
        self.totals.distance_deviation = E::sqrt64(E::div64(E::mul64(spread, count), count - 1.0));
    }

    /// `MRIScomputeMetricProperties` (§38): normals, box, distances at the hops in use, faces, vertices' areas, totals, the
    /// orientation. The vertices without a normal move first.
    pub fn measure(&mut self, p: &mut Process) -> Result<(), Stop> {
        type E = Exact;
        self.forget_distances();
        let ripped: Vec<(usize, Four)> = self.ripped.as_ref().map_or_else(Vec::new, |r| {
            let there = r.iter().enumerate().filter(|(_, r)| **r);
            there.map(|(v, _)| (v, self.at[v])).collect()
        });
        self.measure_normals(p, false);
        self.measure_bounds();
        self.measure_distances(p)?;
        // (the vertices' areas and the mean vertex area are those of the faces before they have a sign)
        let round = matches!(self.kind, form::ELLIPSOID..=form::SPHERICAL_PATCH);
        self.measure_faces(round);
        self.measure_areas(false);
        let total = E::narrow(self.over_faces(|f| Some(E::wide(self.face[f][3].abs_if(true)))));
        self.totals.vertex_area = E::wide(E::div(total, self.vertices() as f32));
        self.measure_mean_distance();
        self.totals.area = total;
        self.sum_signed(round);
        if matches!(self.kind, form::SPHERE..=form::RIGID_BODY) {
            let r = self.radius;
            self.totals.area = E::narrow(E::mul64(
                E::mul64(E::mul64(std::f64::consts::PI, r), r),
                4.0,
            ));
        }
        // (what a ripped vertex did in the measures' own copy of the surface does not come back)
        for (v, p) in ripped {
            self.at[v] = p;
        }
        Ok(())
    }

    /// The totals of the faces with their signs (§42).
    fn sum_signed(&mut self, round: bool) {
        type E = Exact;
        self.totals.negative_area = 0.0;
        self.totals.negative_original_area = 0.0;
        if round {
            let area = |f: usize| self.face[f][3];
            let positive = |f: usize| area(f) >= 0.0;
            let sums = [
                self.over_faces(|f| positive(f).then(|| E::wide(area(f)))),
                self.over_faces(|f| (!positive(f)).then(|| E::wide(-area(f)))),
                self.over_faces(|f| (!positive(f)).then(|| E::wide(self.face_original_area[f]))),
            ];
            [
                self.totals.area,
                self.totals.negative_area,
                self.totals.negative_original_area,
            ] = sums.map(E::narrow);
        } else if self.kind == form::PLANE {
            self.orient_plane();
        }
    }

    /// `MRISupdateEllipsoidSurface` (§42 alone, a projection's last step): the faces as they are turned round where they point
    /// inwards at the present positions, and their totals.
    pub(crate) fn orient(&mut self) {
        for f in 0..self.face.len() {
            if !self.is_face_ripped(f)
                && inwards::<Exact>(self.places(&self.mesh.faces()[f]), self.face[f])
            {
                self.face[f] = self.face[f].map(|c| -c);
                let n = self.face.len();
                let a = &mut self.angle.get_or_insert_with(|| vec![[0.0; 3]; n])[f];
                *a = a.map(|c| -c);
            }
        }
        self.sum_signed(true);
    }

    /// A plane's faces and vertices that look down turned round (§42).
    fn orient_plane(&mut self) {
        type E = Exact;
        let (mut area, mut negative, mut original) = (0f32, 0f32, 0f32);
        for f in 0..self.face.len() {
            if self.is_face_ripped(f) {
                continue;
            }
            if self.face[f][2] < 0.0 {
                self.face[f] = self.face[f].map(|c| -c);
            }
            let a = self.face[f][3];
            if a >= 0.0 {
                area = E::add(a, area);
            } else {
                negative = E::sub(negative, a);
                original = E::add(original, self.face_original_area[f]);
            }
        }
        self.totals.area = area;
        self.totals.negative_area = negative;
        self.totals.negative_original_area = original;
        for v in 0..self.vertices() {
            if !self.is_ripped(v) {
                let down = self.normal[v][2] < 0.0;
                if down {
                    self.normal[v][2] = -self.normal[v][2];
                }
                self.inverted[v] = down;
            }
        }
        self.measure_areas(true);
    }

    /// `MRIScomputeTriangleProperties` (§41 and §42 on the surface itself): the faces' areas, normals and angles, the vertices'
    /// areas, the totals.
    pub fn measure_triangles(&mut self, p: &mut Process) {
        self.measure_faces(false);
        let mut angle = self
            .angle
            .take()
            .unwrap_or_else(|| vec![[0.0; 3]; self.face.len()]);
        for (f, to) in angle.iter_mut().enumerate() {
            if !self.is_face_ripped(f) {
                *to = angles(p, self.places(&self.mesh.faces()[f]), self.face[f]);
            }
        }
        self.angle = Some(angle);
        self.measure_areas(false);
        self.totals.area = <Exact as Real>::narrow(
            self.over_faces(|f| Some(<Exact as Real>::wide(self.face[f][3]))),
        );
    }

    /// The faces inside out (`MRIScountNegativeTriangles`).
    pub fn faces_inside_out(&self) -> usize {
        (0..self.face.len())
            .filter(|&f| !self.is_face_ripped(f) && self.face[f][3] < 0.0)
            .count()
    }
}

/// A face's area without its sign, where the sign is not wanted yet.
trait Unsigned {
    fn abs_if(self, on: bool) -> Self;
}

impl Unsigned for f32 {
    #[inline(always)]
    fn abs_if(self, on: bool) -> f32 {
        // (a NaN keeps its sign: only a number was turned round)
        if on && self < 0.0 { -self } else { self }
    }
}
