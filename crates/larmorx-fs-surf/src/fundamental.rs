// SPDX-License-Identifier: Apache-2.0
//! How a surface bends at every vertex (`specs/freesurfer-surfio.md` §103): the quadratic surface over the tangent plane that fits the
//! neighbours' heights best, its two principal curvatures, their product and their mean, and the plane's axes turned along them; and the
//! edits of a number per vertex that programs make of a curvature (§22).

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

/// The curvatures of a surface's vertices.
#[derive(Clone, Debug, Default)]
pub struct Curvatures {
    /// The principal ones, the greater by size first (`k1`, `k2`).
    pub first: Vec<f32>,
    pub second: Vec<f32>,
    /// Their product and their mean (`K`, `H`).
    pub gauss: Vec<f32>,
    pub mean: Vec<f32>,
    /// The tangent planes' axes, along the principal directions where the fit was taken.
    pub planes: Planes,
    /// The least and the greatest product and mean, and the integral of the product over the surface.
    pub gauss_range: [f32; 2],
    pub mean_range: [f32; 2],
    pub gauss_total: f64,
}

/// What one vertex's fit gives.
enum Fit {
    /// The two curvatures and the principal directions (by rows).
    Whole([f32; 2], [[f32; 2]; 2]),
    /// The two curvatures alone.
    Rough([f32; 2]),
}

impl Shape {
    /// The curvatures of every vertex over the neighbours in use (`MRIScomputeSecondFundamentalForm`); none for a plane. A vertex that was
    /// taken out, or without neighbours, has zeros.
    pub fn curvatures(&self, p: &mut Process) -> Result<Option<Curvatures>, Stop> {
        if self.kind == form::PLANE {
            return Ok(None);
        }
        let n = self.vertices();
        let mut c = Curvatures {
            first: vec![0.0; n],
            second: vec![0.0; n],
            gauss: vec![0.0; n],
            mean: vec![0.0; n],
            planes: self.tangent_planes(),
            gauss_range: [10_000.0, -10_000.0],
            mean_range: [10_000.0, -10_000.0],
            gauss_total: 0.0,
        };
        let mut rows = Vec::new();
        for v in self.in_file_order() {
            if self.is_ripped(v) || self.rings.places(v, self.rings.used(v)).is_empty() {
                continue;
            }
            let [e1, e2] = c.planes[v];
            let k = self.rows_around(v, self.rings.used(v), [e1, e2], &mut rows);
            let (k1, k2) = match fit(p, &rows, k)? {
                Fit::Whole([k1, k2], [[a11, a12], [a21, a22]]) => {
                    let both = |x: f32, a: f32, y: f32, b: f32| E::add(E::mul(x, a), E::mul(y, b));
                    c.planes[v] = [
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
                    ];
                    (k1, k2)
                }
                Fit::Rough([k1, k2]) => {
                    let (g, h) = (E::mul(k1, k2), halfway(k1, k2));
                    (c.first[v], c.second[v], c.gauss[v], c.mean[v]) = (k1, k2, g, h);
                    continue;
                }
            };
            let (g, h) = (E::mul(k1, k2), halfway(k1, k2));
            (c.first[v], c.second[v], c.gauss[v], c.mean[v]) = (k1, k2, g, h);
            for (range, x) in [(&mut c.gauss_range, g), (&mut c.mean_range, h)] {
                range[0] = if x < range[0] { x } else { range[0] };
                range[1] = if x > range[1] { x } else { range[1] };
            }
            let of_vertex = E::mul64(E::mul64(E::wide(k1), E::wide(k2)), E::wide(self.area[v]));
            c.gauss_total = E::add64(of_vertex, c.gauss_total);
        }
        Ok(Some(c))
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
        let mut rows = Vec::new();
        for (v, to) in out.iter_mut().enumerate().filter(|(_, x)| x.is_nan()) {
            let plane = plane_of(three(&self.normal[v]));
            let k = self.rows_around(v, 3, plane, &mut rows);
            let (Fit::Whole([a, b], _) | Fit::Rough([a, b])) = fit(p, &rows, k)?;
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

    /// Vertex `v`'s rows of the fit over `hops` rings, `(u², 2uv, v², height)` a neighbour, and the greatest and least curvature of a line to one of them. A row that was not taken stands until the next one replaces it: the last may stay (§103.2).
    fn rows_around(
        &self,
        v: usize,
        hops: u8,
        [e1, e2]: [[f32; 3]; 2],
        rows: &mut Vec<[f32; 4]>,
    ) -> [f32; 2] {
        let near = self.rings.within(v, hops);
        rows.clear();
        rows.resize(near.len(), [0.0; 4]);
        let (mut taken, mut most, mut least) = (0, -10_000f32, 10_000f32);
        let (at, n) = (three(&self.at[v]), three(&self.normal[v]));
        for &w in near {
            if self.is_ripped(w as usize) {
                continue;
            }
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
            if square >= f32::EPSILON {
                let k = E::div(z, square);
                most = if k > most { k } else { most };
                least = if k < least { k } else { least };
                taken += 1;
            }
        }
        [most, least]
    }
}

/// `(k1 + k2) / 2`.
fn halfway(k1: f32, k2: f32) -> f32 {
    E::narrow(E::mul64(E::wide(E::add(k1, k2)), 0.5))
}

/// The curvatures of the surface that fits the rows best; `rough` are those of a fit that cannot be trusted (§103.3).
fn fit(p: &mut Process, rows: &[[f32; 4]], rough: [f32; 2]) -> Result<Fit, Stop> {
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
        return Ok(Fit::Whole([0.0; 2], [[1.0, 0.0], [0.0, 1.0]]));
    };
    let right = times(p, &u, &z)?;
    let c = times(p, &inverse, &right)?;
    if condition >= ILL {
        return Ok(Fit::Rough(rough));
    }
    let [c1, c2, c3] = [1, 2, 3].map(|i| E::add(c.at(i, 1), c.at(i, 1)));
    let mut bend = Matrix::zeros(2, 2, MATRIX_REAL);
    for (r, c, x) in [(1, 1, c1), (1, 2, c2), (2, 1, c2), (2, 2, c3)] {
        bend.set(r, c, x);
    }
    let (vectors, values) = p.matrix_eigen_system(&bend, None)?;
    if let (Some(e), Some(k)) = (vectors.new_object(), values) {
        let e = [[e.at(1, 1), e.at(1, 2)], [e.at(2, 1), e.at(2, 2)]];
        return Ok(Fit::Whole([k[0], k[1]], e));
    }
    let mut k = [0.0; 2];
    p.matrix_svd_eigen_values(&bend, &mut k);
    Ok(Fit::Rough(k))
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
