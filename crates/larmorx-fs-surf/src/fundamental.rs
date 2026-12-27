// SPDX-License-Identifier: Apache-2.0
//! How a surface bends at every vertex (`specs/freesurfer-surfio.md` §103): the quadratic surface over the tangent plane that fits the
//! neighbours' heights best, its two principal curvatures, their product and their mean, and the plane's axes turned along them; and the
//! edits of a number per vertex that programs make of a curvature (§22).
//!
//! Every vertex is fitted by itself, on every thread. The sums over its neighbours are FreeSurfer's floats in the list's order; one
//! decomposition of their 3 x 3 matrix gives both its condition and its inverse; and the two principal curvatures alone are written down in
//! double precision wherever that cannot give another float than the library's iteration. A vertex whose matrix cannot be decomposed that
//! way (a number that is none, no end of the iteration) is fitted again step by step, one after the other, with all that FreeSurfer's
//! library has to say about it.

use larmorx_core::{vnl_eigen, vnl_svd_f32};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::process::{Process, Stop};

use crate::real::{Exact, Real, less, three};
use crate::shape::{Shape, form};
use crate::terms::{Planes, plane_of};
use crate::threads::{each, pieces};

type E = Exact;

/// A fit whose matrix is worse conditioned than this is not taken.
const ILL: f32 = 500_000.0;
/// FreeSurfer looks at a list this many times at most, until four of its vertices are far enough.
const PASSES: usize = 102;
/// The vertices of one job.
const PIECE: usize = 512;

/// The curvatures of a surface's vertices.
#[derive(Clone, Debug, Default)]
pub struct Curvatures {
    /// The principal ones, the greater by size first (`k1`, `k2`).
    pub first: Vec<f32>,
    pub second: Vec<f32>,
    /// Their product and their mean (`K`, `H`).
    pub gauss: Vec<f32>,
    pub mean: Vec<f32>,
    /// The tangent planes' axes, along the principal directions where the fit was taken; none unless they were asked for.
    pub planes: Planes,
    /// The least and the greatest product and mean, and the integral of the product over the surface.
    pub gauss_range: [f32; 2],
    pub mean_range: [f32; 2],
    pub gauss_total: f64,
}

/// What a fit is asked for beside the curvatures.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    /// The square of the least distance in the tangent plane a neighbour counts from, mm² (0: every one that is not at the vertex itself).
    pub least: f64,
    /// The tangent planes' axes along the principal directions.
    pub directions: bool,
}

/// What one vertex's fit gives: the two curvatures, whether they count in the surface's sums, and the principal directions (by rows).
#[derive(Clone, Copy, Debug)]
struct Bend {
    of: [f32; 2],
    counts: bool,
    directions: Option<[[f32; 2]; 2]>,
}

/// A vertex's fit, or how it stands before there is one.
#[derive(Clone, Copy, Debug)]
enum Fit {
    /// Taken out, or without neighbours.
    None,
    Made(Bend),
    /// To be made step by step.
    Odd,
}

/// A row of the fit: the plane's coordinates' products and the height.
type Row = [f32; 4];

/// The rows' sums: `U'U`'s six numbers, `U'z`'s three.
#[derive(Default)]
struct Sums([f32; 9]);

impl Sums {
    #[inline(always)]
    fn add(&mut self, [a, b, c, z]: &Row) {
        let more = [
            a * a,
            a * b,
            a * c,
            b * b,
            b * c,
            c * c,
            a * z,
            b * z,
            c * z,
        ];
        for (to, x) in self.0.iter_mut().zip(more) {
            *to += x;
        }
    }

    /// The curvatures; `rough`: the greatest and the least of the heights over the squared distances, for a fit that cannot be trusted.
    fn solve(&self, rough: [f32; 2], directions: bool) -> Fit {
        let [a, b, c, d, e, f, x, y, z] = self.0;
        if self.0.iter().any(|v| !v.is_finite()) {
            return Fit::Odd;
        }
        let square = [a, b, c, b, d, e, c, e, f];
        let flat = Bend {
            of: [0.0; 2],
            counts: true,
            directions: Some([[1.0, 0.0], [0.0, 1.0]]),
        };
        if square.iter().all(|v| f64::from(v.abs()) <= 1e-11) {
            // (no inverse)
            return Fit::Made(flat);
        }
        let svd = vnl_svd_f32::vnl_svd_f32_full(&square, 3, 3);
        if svd.info != 0 {
            return Fit::Odd;
        }
        // the largest of the singular values and the smallest
        let w = [svd.w[0], svd.w[1], svd.w[2]];
        let most = w.iter().fold(0f32, |m, &v| if v > m { v } else { m });
        let low = w.iter().fold(most, |m, &v| if v < m { v } else { m });
        let condition = if low < f32::EPSILON { 1e8 } else { most / low };
        if condition >= ILL {
            return Fit::Made(Bend {
                of: rough,
                counts: false,
                directions: None,
            });
        }
        // V (W^-1 U'), then its product with U'z
        let least = (1e-4 * f64::from(most)) as f32;
        let one_over = w.map(|v| if v < least { 0.0 } else { 1.0 / v });
        let scaled = |k: usize, j: usize| one_over[k] * svd.u[k * 3 + j];
        let inverse = |i: usize, j: usize| {
            let v = |k: usize| svd.v[k * 3 + i];
            (v(0) * scaled(0, j) + v(1) * scaled(1, j)) + v(2) * scaled(2, j)
        };
        let by = |i: usize| (inverse(i, 0) * x + inverse(i, 1) * y) + inverse(i, 2) * z;
        let [p, q, r] = [by(0), by(1), by(2)].map(|c| c + c);
        if ![p, q, r].iter().all(|v| v.is_finite()) {
            return Fit::Odd;
        }
        principal([p, q, r], directions).map_or(Fit::Odd, Fit::Made)
    }
}

/// The eigenvalues of the symmetric matrix `a b / b d`, the greater by size first, as VNL gives them in floats, and its vectors when
/// they are asked for; none where VNL's iteration has no end.
fn principal([a, b, d]: [f32; 3], directions: bool) -> Option<Bend> {
    let made = |low: f32, high: f32, vectors: Option<[[f32; 2]; 2]>| {
        let turned = low.abs() < high.abs();
        let pair = |[x, y]: [f32; 2]| if turned { [y, x] } else { [x, y] };
        Some(Bend {
            of: pair([low, high]),
            counts: true,
            directions: vectors.map(|v| v.map(pair)),
        })
    };
    if !directions {
        let [x, y, z] = [a, b, d].map(f64::from);
        let (middle, half) = ((x + z) * 0.5, (x - z) * 0.5);
        let r = (half * half + y * y).sqrt();
        // (both ways are right to some units of the last place of a double beside the matrix's size)
        let unsure = 1e-13 * (middle.abs() + r);
        let sure = |v: f64| {
            let f = (v - unsure) as f32;
            (f == (v + unsure) as f32).then_some(f)
        };
        if let (Some(low), Some(high)) = (sure(middle - r), sure(middle + r)) {
            return made(low, high, None);
        }
    }
    let e = vnl_eigen::symmetric_eigensystem_f32_full(&[a, b, b, d], 2);
    if e.ierr != 0 {
        return None;
    }
    let v = |r: usize, c: usize| e.vectors[r * 2 + c];
    let vectors = [[v(0, 0), v(0, 1)], [v(1, 0), v(1, 1)]];
    made(e.values[0], e.values[1], Some(vectors))
}

impl Curvatures {
    fn new(n: usize) -> Curvatures {
        Curvatures {
            first: vec![0.0; n],
            second: vec![0.0; n],
            gauss: vec![0.0; n],
            mean: vec![0.0; n],
            planes: Planes::new(),
            gauss_range: [10_000.0, -10_000.0],
            mean_range: [10_000.0, -10_000.0],
            gauss_total: 0.0,
        }
    }

    /// Vertex `v`'s two principal curvatures, their product and their mean.
    pub fn set(&mut self, v: usize, [k1, k2]: [f32; 2]) {
        (self.first[v], self.second[v]) = (k1, k2);
        (self.gauss[v], self.mean[v]) = (E::mul(k1, k2), halfway(k1, k2));
    }
}

/// The plane's axes turned by the vectors of a fit.
fn turned([e1, e2]: [[f32; 3]; 2], [[a11, a12], [a21, a22]]: [[f32; 2]; 2]) -> [[f32; 3]; 2] {
    let both = |x: f32, a: f32, y: f32, b: f32| E::add(E::mul(x, a), E::mul(y, b));
    [
        [
            both(e2[0], a21, e1[0], a11),
            both(e1[1], a11, e2[1], a21),
            both(a21, e2[2], a11, e1[2]),
        ],
        [
            both(e1[0], a12, e2[0], a22),
            both(e1[1], a12, e2[1], a22),
            both(a12, e1[2], a22, e2[2]),
        ],
    ]
}

impl Shape {
    /// The curvatures of every vertex over the neighbours in use, and the principal directions (`MRIScomputeSecondFundamentalForm`); none
    /// for a plane. A vertex that was taken out, or without neighbours, has zeros.
    pub fn curvatures(&self, p: &mut Process) -> Result<Option<Curvatures>, Stop> {
        if self.kind == form::PLANE {
            return Ok(None);
        }
        let near = |v: usize| self.rings.within(v, self.rings.used(v));
        let ask = Ask {
            directions: true,
            ..Ask::default()
        };
        self.curvatures_over(p, &near, ask).map(Some)
    }

    /// The curvatures of every vertex over the neighbours `near` gives; one that stands in a list twice counts twice.
    pub fn curvatures_over<'a>(
        &self,
        p: &mut Process,
        near: &(impl Fn(usize) -> &'a [u32] + Sync),
        ask: Ask,
    ) -> Result<Curvatures, Stop> {
        let n = self.vertices();
        let mut fits = vec![Fit::None; n];
        each(self.threads, pieces(&mut fits, PIECE), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                *to = self.fit(first + k, near(first + k), ask);
            }
        });
        let mut c = Curvatures::new(n);
        if ask.directions {
            c.planes = self.tangent_planes();
        }
        for v in self.in_file_order() {
            let bend = match fits[v] {
                Fit::None => continue,
                Fit::Made(bend) => bend,
                Fit::Odd => self.fit_step_by_step(p, v, near(v), ask.least)?,
            };
            c.set(v, bend.of);
            if ask.directions
                && let Some(d) = bend.directions
            {
                c.planes[v] = turned(c.planes[v], d);
            }
            if !bend.counts {
                continue;
            }
            for (range, x) in [
                (&mut c.gauss_range, c.gauss[v]),
                (&mut c.mean_range, c.mean[v]),
            ] {
                range[0] = if x < range[0] { x } else { range[0] };
                range[1] = if x > range[1] { x } else { range[1] };
            }
            let [k1, k2] = bend.of.map(E::wide);
            let of_vertex = E::mul64(E::mul64(k1, k2), E::wide(self.area[v]));
            c.gauss_total = E::add64(of_vertex, c.gauss_total);
        }
        Ok(c)
    }

    /// One neighbour's row, and the square of its distance in the plane.
    #[inline(always)]
    fn row(&self, v: usize, [e1, e2]: &[[f32; 3]; 2], w: u32) -> (Row, f32) {
        let (p, n, q) = (&self.at[v], &self.normal[v], &self.at[w as usize]);
        let y = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let u = f64::from((e1[0] * y[0] + e1[1] * y[1]) + e1[2] * y[2]);
        let t = f64::from((y[1] * e2[1] + y[0] * e2[0]) + y[2] * e2[2]);
        let z = (n[0] * y[0] + n[1] * y[1]) + n[2] * y[2];
        let row = [(u * u) as f32, ((u + u) * t) as f32, (t * t) as f32, z];
        (row, (t * t + u * u) as f32)
    }

    /// The fit at a vertex over a list.
    fn fit(&self, v: usize, near: &[u32], ask: Ask) -> Fit {
        if self.is_ripped(v) || near.is_empty() {
            return Fit::None;
        }
        let plane = plane_of(three(&self.normal[v]));
        let mut sums = Sums::default();
        let (mut most, mut least) = (-10_000f32, 10_000f32);
        let mut taken = 0;
        // (a neighbour too near leaves its numbers in the next row, where the next one that counts writes over them)
        let mut left: Option<Row> = None;
        for &w in near {
            if self.is_ripped(w as usize) {
                continue;
            }
            let (row, square) = self.row(v, &plane, w);
            if square >= f32::EPSILON && f64::from(square) > ask.least {
                sums.add(&row);
                let k = row[3] / square;
                most = if k > most { k } else { most };
                least = if k < least { k } else { least };
                taken += 1;
                left = None;
            } else {
                left = Some(row);
            }
        }
        let mut rough = [most, least];
        if taken < 4 && ask.least > 0.0 {
            let mut rows = Vec::new();
            rough = self.rows_around(v, near, plane, ask.least, &mut rows);
            sums = Sums::default();
            rows.iter().for_each(|r| sums.add(r));
        } else if let Some(row) = &left {
            sums.add(row);
        }
        sums.solve(rough, ask.directions)
    }

    /// The same with FreeSurfer's matrices, one step after the other.
    fn fit_step_by_step(
        &self,
        p: &mut Process,
        v: usize,
        near: &[u32],
        least: f64,
    ) -> Result<Bend, Stop> {
        let mut rows = Vec::new();
        let plane = plane_of(three(&self.normal[v]));
        let rough = self.rows_around(v, near, plane, least, &mut rows);
        solve_step_by_step(p, &rows, rough)
    }

    /// The mean curvature of every vertex over its three rings, worked out in double precision on every thread: what
    /// [`Shape::curvatures`] gives but for a float's last digits. A vertex whose fit is not far from ill conditioned, or that has a
    /// neighbour at its own place, is fitted FreeSurfer's way: such curvatures are thousands of times the others, and they set the
    /// deviation of all.
    pub fn mean_bends(&self, p: &mut Process) -> Result<Vec<f32>, Stop> {
        const ODD: f32 = f32::NAN;
        let mut out = vec![0f32; self.vertices()];
        each(self.threads, pieces(&mut out, 1024), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                *to = self.bend_at(first + k).unwrap_or(ODD);
            }
        });
        for (v, to) in out.iter_mut().enumerate().filter(|(_, x)| x.is_nan()) {
            let near = self.rings.within(v, 3);
            let [a, b] = match self.fit(v, near, Ask::default()) {
                Fit::Made(bend) => bend.of,
                _ => self.fit_step_by_step(p, v, near, 0.0)?.of,
            };
            *to = halfway(a, b);
        }
        Ok(out)
    }

    /// The mean curvature at a vertex; none for one that needs FreeSurfer's own fit.
    fn bend_at(&self, v: usize) -> Option<f32> {
        // (from here on a float's fit gives the same but for its last digits)
        const WELL: f64 = 1e-2;
        let [e1, e2] = plane_of(three(&self.normal[v])).map(|e| e.map(f64::from));
        let n = three(&self.normal[v]).map(f64::from);
        let at = three(&self.at[v]).map(f64::from);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (mut m, mut r) = ([0f64; 6], [0f64; 3]);
        for &w in self.rings.within(v, 3) {
            let q = three(&self.at[w as usize]);
            let y: [f64; 3] = std::array::from_fn(|k| f64::from(q[k]) - at[k]);
            let (u, t, z) = (dot(e1, y), dot(e2, y), dot(n, y));
            let (a, b, c) = (u * u, 2.0 * u * t, t * t);
            if a + c < 1e-6 {
                return None;
            }
            for (to, x) in m.iter_mut().zip([a * a, a * b, a * c, b * b, b * c, c * c]) {
                *to += x;
            }
            for (to, x) in r.iter_mut().zip([a, b, c]) {
                *to += x * z;
            }
        }
        let [aa, ab, ac, bb, bc, cc] = m;
        // the inverse's rows by minors, as far as the first and the last unknown need them
        let (m00, m01, m02) = (bb * cc - bc * bc, ac * bc - ab * cc, ab * bc - ac * bb);
        let (m22, m12) = (aa * bb - ab * ab, ab * ac - aa * bc);
        let det = aa * m00 + ab * m01 + ac * m02;
        let size = (aa + bb + cc) / 3.0;
        if det.is_nan() || det < WELL * size * size * size {
            return None;
        }
        let first = m00 * r[0] + m01 * r[1] + m02 * r[2];
        let last = m02 * r[0] + m12 * r[1] + m22 * r[2];
        Some(((first + last) / det) as f32)
    }

    /// Vertex `v`'s rows of the fit over a list, `(u², 2uv, v², height)` a neighbour, and the greatest and least curvature of a line to one
    /// of them. A row that was not taken stands until the next one replaces it: the last may stay (§103.2). Where fewer than four are
    /// farther than `least` (a square, mm²), again and again with those half as far, each time over what the time before left.
    fn rows_around(
        &self,
        v: usize,
        near: &[u32],
        [e1, e2]: [[f32; 3]; 2],
        mut least: f64,
        rows: &mut Vec<Row>,
    ) -> [f32; 2] {
        rows.clear();
        rows.resize(near.len(), [0.0; 4]);
        let (at, n) = (three(&self.at[v]), three(&self.normal[v]));
        let mut range = [0f32; 2];
        for _ in 0..PASSES {
            let mut taken = 0;
            range = [-10_000f32, 10_000f32];
            for &w in near.iter().filter(|&&w| !self.is_ripped(w as usize)) {
                let y = less::<E>(three(&self.at[w as usize]), at);
                let sum = |a: f32, b: f32, c: f32| E::add(E::add(a, b), c);
                let u = E::wide(sum(
                    E::mul(e1[0], y[0]),
                    E::mul(e1[1], y[1]),
                    E::mul(e1[2], y[2]),
                ));
                let t = E::wide(sum(
                    E::mul(y[1], e2[1]),
                    E::mul(y[0], e2[0]),
                    E::mul(y[2], e2[2]),
                ));
                let z = sum(E::mul(n[0], y[0]), E::mul(n[1], y[1]), E::mul(n[2], y[2]));
                let (uu, tt) = (E::mul64(u, u), E::mul64(t, t));
                rows[taken] = [
                    E::narrow(uu),
                    E::narrow(E::mul64(E::add64(u, u), t)),
                    E::narrow(tt),
                    z,
                ];
                let square = E::narrow(E::add64(tt, uu));
                // (a square that is no number is not below the bound, and not above the threshold either)
                if square >= f32::EPSILON && f64::from(square) > least {
                    let k = E::div(z, square);
                    range[0] = if k > range[0] { k } else { range[0] };
                    range[1] = if k < range[1] { k } else { range[1] };
                    taken += 1;
                }
            }
            if taken >= 4 || least <= 0.0 {
                break;
            }
            least *= 0.25;
        }
        range
    }
}

/// `(k1 + k2) / 2`.
fn halfway(k1: f32, k2: f32) -> f32 {
    E::narrow(E::mul64(E::wide(E::add(k1, k2)), 0.5))
}

/// The curvatures of the surface that fits the rows best; `rough` are those of a fit that cannot be trusted (§103.3).
fn solve_step_by_step(p: &mut Process, rows: &[Row], rough: [f32; 2]) -> Result<Bend, Stop> {
    let rough_one = |of: [f32; 2]| Bend {
        of,
        counts: false,
        directions: None,
    };
    let n = rows.len() as i32;
    let mut u = Matrix::zeros(3, n, MATRIX_REAL);
    let mut z = Matrix::zeros(n, 1, MATRIX_REAL);
    let mut whole = Matrix::zeros(n, 3, MATRIX_REAL);
    for (i, r) in rows.iter().enumerate() {
        let i = i as i32 + 1;
        for c in 1..=3 {
            u.set(c, i, r[c as usize - 1]);
            whole.set(i, c, r[c as usize - 1]);
        }
        z.set(i, 1, r[3]);
    }
    let times = |p: &mut Process, a: &Matrix, b: &Matrix| -> Result<Matrix, Stop> {
        let m = p.matrix_multiply(Some(a), Some(b), None)?.new_object();
        Ok(m.unwrap_or_else(|| Matrix::zeros(a.rows, b.cols, MATRIX_REAL)))
    };
    let square = times(p, &u, &whole)?;
    let condition = p.matrix_condition_number(&square);
    let Some(inverse) = p.matrix_svd_inverse(&square, None)?.new_object() else {
        return Ok(Bend {
            of: [0.0; 2],
            counts: true,
            directions: Some([[1.0, 0.0], [0.0, 1.0]]),
        });
    };
    let right = times(p, &u, &z)?;
    let c = times(p, &inverse, &right)?;
    if condition >= ILL {
        return Ok(rough_one(rough));
    }
    let [c1, c2, c3] = [1, 2, 3].map(|i| E::add(c.at(i, 1), c.at(i, 1)));
    let mut bend = Matrix::zeros(2, 2, MATRIX_REAL);
    for (r, c, x) in [(1, 1, c1), (1, 2, c2), (2, 1, c2), (2, 2, c3)] {
        bend.set(r, c, x);
    }
    let (vectors, values) = p.matrix_eigen_system(&bend, None)?;
    if let (Some(e), Some(k)) = (vectors.new_object(), values) {
        return Ok(Bend {
            of: [k[0], k[1]],
            counts: true,
            directions: Some([[e.at(1, 1), e.at(1, 2)], [e.at(2, 1), e.at(2, 2)]]),
        });
    }
    let mut k = [0.0; 2];
    p.matrix_svd_eigen_values(&bend, &mut k);
    Ok(rough_one(k))
}

/// The mean and the deviation of the numbers of the vertices that are there, in the file's order.
fn spread(s: &Shape, v: &[f32]) -> (f64, f64) {
    let (mut sum, mut n) = (0.0, 0u32);
    let there = || s.in_file_order().filter(|&i| !s.is_ripped(i));
    for i in there() {
        sum = E::add64(sum, E::wide(v[i]));
        n += 1;
    }
    let mean = E::div64(sum, f64::from(n));
    let mut squares = 0.0;
    for i in there() {
        let d = E::sub64(E::wide(v[i]), mean);
        squares = E::add64(squares, E::mul64(d, d));
    }
    (mean, E::sqrt64(E::div64(squares, f64::from(n))))
}

/// `MRISnormalizeCurvature` by the mean: a number a vertex less their mean, over their deviation, and the line that says both.
pub fn normalize(p: &mut Process, s: &Shape, v: &mut [f32]) {
    let (mean, deviation) = spread(s, v);
    let text = |x: f64| String::from_utf8_lossy(&sprintf_f64(b"%2.3f", x)).into_owned();
    p.put_out(
        format!(
            "curvature mean = {}, std = {}\n",
            text(mean),
            text(deviation)
        )
        .as_bytes(),
    );
    for (i, x) in v.iter_mut().enumerate() {
        if !s.is_ripped(i) {
            *x = E::narrow(E::div64(E::sub64(E::wide(*x), mean), deviation));
        }
    }
}

/// `MRISnormalizeCurvature` by the median: a number a vertex less the middle one of all, over the deviation from it.
pub fn median_normalize(p: &mut Process, s: &Shape, v: &mut [f32]) {
    let mut sorted: Vec<f32> = v.to_vec();
    if sorted.is_empty() {
        return;
    }
    sorted.sort_by(f32::total_cmp);
    let median = E::wide(sorted[sorted.len() / 2]);
    let (mut squares, mut n) = (0.0, 0u32);
    for i in s.in_file_order().filter(|&i| !s.is_ripped(i)) {
        let d = E::sub64(E::wide(v[i]), median);
        squares = E::add64(squares, E::mul64(d, d));
        n += 1;
    }
    let deviation = E::sqrt64(E::div64(squares, f64::from(n)));
    let text = |x: f64| String::from_utf8_lossy(&sprintf_f64(b"%2.3f", x)).into_owned();
    p.put_out(
        format!(
            "curvature median = {}, std = {}\n",
            text(median),
            text(deviation)
        )
        .as_bytes(),
    );
    for (i, x) in v.iter_mut().enumerate() {
        if !s.is_ripped(i) {
            *x = E::narrow(E::div64(E::sub64(E::wide(*x), median), deviation));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    use super::*;
    use crate::mesh::Mesh;

    /// A sheet pinched into a line in one place, where some fits have hardly an answer: the quick curvatures are the others'.
    #[test]
    fn quick_and_exact() {
        let sink = || Box::new(std::io::sink());
        let mut p = Process::new(
            Environment::new(),
            UpstreamDefects::Reproduce,
            sink(),
            sink(),
        );
        let n = 40u32;
        let mut at = Vec::new();
        for i in 0..n {
            for j in 0..n {
                let (x, y) = (i as f32, j as f32);
                let wave = ((i * 7 + j * 13) % 11) as f32 / 11.0;
                let pinch = if (16..24).contains(&i) { 1e-3 } else { 1.0 };
                at.push([x, y * pinch, wave * pinch, 0.0]);
            }
        }
        let of = |i: u32, j: u32| i * n + j;
        let mut faces = Vec::new();
        for i in 0..n - 1 {
            for j in 0..n - 1 {
                let (a, b, c, d) = (of(i, j), of(i + 1, j), of(i + 1, j + 1), of(i, j + 1));
                faces.extend([[a, b, c], [a, c, d]]);
            }
        }
        let mesh = Arc::new(Mesh::new(at.len(), faces));
        let mut s = Shape::new(mesh, at, 2);
        s.measure(&mut p).expect("the measures");
        let quick = s.mean_bends(&mut p).expect("the curvatures");
        s.set_hops(&mut p, 3).expect("three rings");
        let bent = s.curvatures(&mut p).expect("the curvatures");
        let exact = bent.expect("a surface").mean;
        let (mut far, mut large) = (0f32, 0f32);
        for (a, b) in quick.iter().zip(&exact) {
            far = far.max((a - b).abs() / b.abs().max(1.0));
            large = large.max(b.abs());
        }
        assert!(far < 1e-3 && large > 10.0, "{far} {large}");
    }
}
