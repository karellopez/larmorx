// SPDX-License-Identifier: Apache-2.0
//! The two principal curvatures at a vertex: a paraboloid through its neighbours over its tangent plane
//! (`specs/freesurfer-surfio.md` §103, `specs/mris_fix_topology.md` §4c.6).

use larmorx_core::vnl_eigen::symmetric_eigensystem_f32_full;
use larmorx_core::vnl_svd_f32::vnl_svd_f32_full;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

/// The rows of a fit and the heights they are to give, as sums.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sums {
    /// The products of the rows' numbers, one with another: (0,0), (0,1), (0,2), (1,1), (1,2), (2,2).
    square: [f32; 6],
    /// Of the rows' numbers with the heights.
    height: [f32; 3],
}

impl Sums {
    #[inline(always)]
    pub fn add(&mut self, r: [f32; 3], h: f32) {
        let s = &mut self.square;
        s[0] += r[0] * r[0];
        s[1] += r[0] * r[1];
        s[2] += r[0] * r[2];
        s[3] += r[1] * r[1];
        s[4] += r[1] * r[2];
        s[5] += r[2] * r[2];
        for (to, r) in self.height.iter_mut().zip(r) {
            *to += r * h;
        }
    }

    /// The curvatures of the paraboloid; where the fit cannot be trusted the greatest and the least of the neighbours' own.
    pub fn solve(&self, p: &mut Process, high: f32, low: f32) -> Result<[f32; 2], Stop> {
        match self.solve_small(high, low) {
            Some(k) => Ok(k),
            None => self.solve_by_library(p, high, low),
        }
    }

    /// The same without the library's matrices: its operations one by one. None where one of its steps fails or has something to say.
    fn solve_small(&self, high: f32, low: f32) -> Option<[f32; 2]> {
        let [a, b, c, d, e, f] = self.square;
        let m = [a, b, c, b, d, e, c, e, f];
        if m.iter().all(|x| *x == 0.0) || m.iter().any(|x| !x.is_finite()) {
            return None;
        }
        let s = vnl_svd_f32_full(&m, 3, 3);
        if s.never_returns() || s.info != 0 {
            return None;
        }
        let w = [s.w[0], s.w[1], s.w[2]];
        // the condition number, of the values by their sizes
        let mut by_size = w;
        by_size.sort_by(|x, y| y.abs().total_cmp(&x.abs()));
        let (mut least, mut most) = (by_size[0], by_size[0]);
        for x in [by_size[1].abs(), by_size[2].abs()] {
            least = if x < least { x } else { least };
            most = if x > most { x } else { most };
        }
        let condition = if least < f32::EPSILON {
            1e8
        } else {
            most / least
        };
        // the inverse, V (1/w Uᵀ), without the values that are nearly nothing beside the largest
        let largest = w.into_iter().fold(0f32, |m, x| if x > m { x } else { m });
        let nothing = (1e-4 * f64::from(largest)) as f32;
        let by = w.map(|x| if x < nothing { 0.0 } else { 1.0 / x });
        let product = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| -> [[f32; 3]; 3] {
            std::array::from_fn(|r| {
                std::array::from_fn(|c| (0..3).fold(0f32, |s, k| s + a[r][k] * b[k][c]))
            })
        };
        let u: [[f32; 3]; 3] = std::array::from_fn(|c| std::array::from_fn(|r| s.u[c * 3 + r]));
        let v: [[f32; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| s.v[c * 3 + r]));
        let inverse_values = [[by[0], 0.0, 0.0], [0.0, by[1], 0.0], [0.0, 0.0, by[2]]];
        let inverse = product(v, product(inverse_values, u));
        let h = self.height;
        let fit = inverse.map(|r| (0..3).fold(0f32, |s, k| s + r[k] * h[k]));
        if f64::from(condition) >= 500_000.0 {
            return Some([high, low]);
        }
        let hessian = [
            fit[0] + fit[0],
            fit[1] + fit[1],
            fit[1] + fit[1],
            fit[2] + fit[2],
        ];
        if hessian.iter().any(|x| !x.is_finite()) {
            return None;
        }
        let e = symmetric_eigensystem_f32_full(&hessian, 2);
        if e.ierr != 0 || !e.notices.is_empty() {
            return None;
        }
        let k = [e.values[0], e.values[1]];
        // (the larger first; of two as large the first)
        Some(if k[0].abs() < k[1].abs() {
            [k[1], k[0]]
        } else {
            k
        })
    }

    fn solve_by_library(&self, p: &mut Process, high: f32, low: f32) -> Result<[f32; 2], Stop> {
        let [a, b, c, d, e, f] = self.square;
        let mut m = Matrix::zeros(3, 3, MATRIX_REAL);
        for (r, row) in [[a, b, c], [b, d, e], [c, e, f]].iter().enumerate() {
            for (k, v) in row.iter().enumerate() {
                m.set(r as i32 + 1, k as i32 + 1, *v);
            }
        }
        let condition = p.matrix_condition_number(&m);
        let Returned::New(inverse) = p.matrix_svd_inverse(&m, None)? else {
            return Ok([0.0; 2]);
        };
        let mut h = Matrix::zeros(3, 1, MATRIX_REAL);
        for (r, v) in self.height.iter().enumerate() {
            h.set(r as i32 + 1, 1, *v);
        }
        let Returned::New(fit) = p.matrix_multiply(Some(&inverse), Some(&h), None)? else {
            return Ok([0.0; 2]);
        };
        if f64::from(condition) >= 500_000.0 {
            return Ok([high, low]);
        }
        let [c1, c2, c3] = [fit.at(1, 1), fit.at(2, 1), fit.at(3, 1)];
        let mut hessian = Matrix::zeros(2, 2, MATRIX_REAL);
        hessian.set(1, 1, c1 + c1);
        hessian.set(1, 2, c2 + c2);
        hessian.set(2, 1, c2 + c2);
        hessian.set(2, 2, c3 + c3);
        let mut k = [0f32; 2];
        match p.matrix_eigen_system(&hessian, None)? {
            (Returned::New(_), Some(values)) if values.len() >= 2 => k = [values[0], values[1]],
            _ => {
                p.matrix_svd_eigen_values(&hessian, &mut k);
            }
        }
        Ok(k)
    }
}

/// The curvatures at a vertex of a surface, over its neighbours in use.
fn at_vertex(p: &mut Process, s: &Shape, v: usize) -> Result<[f32; 2], Stop> {
    let near = s.rings.within(v, s.rings.used(v));
    if near.is_empty() {
        return Ok([0.0; 2]);
    }
    let [e1, e2] = s.tangent_plane(v);
    let (at, n) = (s.at[v], s.normal[v]);
    // (a neighbour that is refused leaves its numbers in the next one's place, and at the end they count: the matrix has a row for each)
    let mut left = None;
    let mut sums = Sums::default();
    let (mut low, mut high) = (10_000f32, -10_000f32);
    let mut taken = 0;
    for &w in near {
        let q = s.at[w as usize];
        let y = [q[0] - at[0], q[1] - at[1], q[2] - at[2]];
        let u = f64::from((e1[0] * y[0] + e1[1] * y[1]) + e1[2] * y[2]);
        let v = f64::from((y[1] * e2[1] + y[0] * e2[0]) + y[2] * e2[2]);
        let row = [(u * u) as f32, ((u + u) * v) as f32, (v * v) as f32];
        let height = (n[0] * y[0] + n[1] * y[1]) + n[2] * y[2];
        let square = (v * v + u * u) as f32;
        if square >= f32::EPSILON {
            let k = height / square;
            if k > high {
                high = k;
            }
            if k < low {
                low = k;
            }
            taken += 1;
            left = None;
            sums.add(row, height);
        } else {
            left = Some((row, height));
        }
    }
    if let Some((row, height)) = left
        && taken < near.len()
    {
        sums.add(row, height);
    }
    sums.solve(p, high, low)
}

/// Every vertex's two curvatures.
pub(crate) fn of_surface(p: &mut Process, s: &Shape) -> Result<Vec<[f32; 2]>, Stop> {
    let mut map = vec![[0f32; 2]; s.vertices()];
    // (each piece with a process of its own, which prints nothing: one that has something to say is done again with ours)
    let mut spoke = vec![false; s.vertices().div_ceil(1024)];
    let mode = p.mode();
    let jobs = pieces(&mut map, 1024).into_iter().zip(&mut spoke);
    each(s.threads, jobs.collect(), |((first, to), spoke)| {
        let mut own = Process::silent(larmorx_fs_core::Environment::default(), mode);
        for (i, to) in to.iter_mut().enumerate() {
            match at_vertex(&mut own, s, first + i) {
                Ok(k) => *to = k,
                Err(_) => *spoke = true,
            }
        }
        *spoke |= !own.take_notices().is_empty();
    });
    for (k, _) in spoke.iter().enumerate().filter(|(_, s)| **s) {
        for (v, to) in map.iter_mut().enumerate().skip(k * 1024).take(1024) {
            *to = at_vertex(p, s, v)?;
        }
    }
    Ok(map)
}

/// Two directions across a unit normal, as the patches' curvatures take them, and whether each has a length.
#[inline(always)]
pub(crate) fn across(n: &Four) -> ([[f32; 3]; 2], [bool; 2]) {
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let square = |a: [f32; 3]| (a[0] * a[0] + a[1] * a[1]) + a[2] * a[2];
    let unit = |a: [f32; 3]| {
        let l = square(a).sqrt();
        if l < f32::EPSILON {
            (a, false)
        } else {
            (a.map(|c| c / l), true)
        }
    };
    let n = [n[0], n[1], n[2]];
    let mut e = cross(n, [1.0, 0.0, 0.0]);
    if square(e) < f32::EPSILON {
        e = cross(n, [0.0, 1.0, 0.0]);
    }
    let (e1, first) = unit(e);
    // (the second from the first before it is made unit: observed)
    let (e2, second) = unit(cross(n, e));
    ([e1, e2], [first, second])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The short way beside the library's, on paraboloids of every steepness, thin rings of neighbours, neighbours on a line.
    #[test]
    fn the_short_way_is_the_librarys() {
        let mut p = Process::silent(
            larmorx_fs_core::Environment::default(),
            larmorx_core::defects::UpstreamDefects::Reproduce,
        );
        let mut state = 7u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(state >> 8) / f64::from(1 << 23) - 1.0
        };
        let mut short = 0;
        for i in 0..20_000 {
            let mut sums = Sums::default();
            let (flat, bend) = ([1.0, 1e-2, 1e-4, 0.0][i % 4], [1.0, 0.1, 10.0][i % 3]);
            for _ in 0..2 + i % 7 {
                let (u, v) = (draw(), flat * draw());
                let h = bend * (0.3 * u * u - 0.2 * u * v + 0.1 * v * v) + 0.01 * draw();
                sums.add(
                    [(u * u) as f32, (2.0 * u * v) as f32, (v * v) as f32],
                    h as f32,
                );
            }
            let want = sums.solve_by_library(&mut p, 3.0, -2.0).unwrap();
            if let Some(k) = sums.solve_small(3.0, -2.0) {
                short += 1;
                assert_eq!(k.map(f32::to_bits), want.map(f32::to_bits), "{sums:?}");
            }
        }
        assert!(short > 19_000, "{short} of 20,000 the short way");
    }
}
