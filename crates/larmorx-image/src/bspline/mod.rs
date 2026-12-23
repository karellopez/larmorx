// SPDX-License-Identifier: Apache-2.0
//! ITK's B-spline control-point lattices: fitting scattered data, evaluating a lattice on an
//! image grid, and refining it (ITK v5.4.5, `Modules/Filtering/ImageGrid`):
//!
//! - [`fit`]: `BSplineScatteredDataPointSetToImageFilter` with one fitting level (Lee,
//!   Wolberg and Shin's B-spline approximation, with per-point weights), as N4 runs it. Its
//!   accumulation runs in ITK's single-thread order on any number of threads (see the
//!   module).
//! - [`evaluate`]: `BSplineControlPointImageFilter`'s reconstruction of a lattice on a grid of
//!   `size` voxels. ITK maps output index `i` to the parametric coordinate
//!   `spans · i / (size − 1)`, so the reconstruction depends on the sizes only, not on the
//!   grid's origin or spacing (except for the end-point tolerance).
//! - [`refine`]: `BSplineControlPointImageFilter::RefineControlPointLattice`, which doubles
//!   the lattice's resolution with [`kernel::refined_lattice_coefficients`].
//!
//! Lattices hold one `f32` per control point (`itk::Vector<float, 1>` in N4), in Fortran
//! order. The B-spline parameters are `f32` (`RealType` of both filters) and the kernels
//! `f64`, rounded to `f32` where ITK stores them, as in the C++ code.

pub mod fit;
pub mod kernel;

use std::ops::Range;

use rayon::prelude::*;

use crate::FilterError;
use crate::volume::strides;
pub use kernel::{Kernel, refined_lattice_coefficients};

/// `m_BSplineEpsilon` of both filters.
pub const BSPLINE_EPSILON: f32 = 1e-3;

/// A control-point lattice: one value per control point, Fortran order.
#[derive(Clone, Debug, PartialEq)]
pub struct Lattice {
    pub size: Vec<usize>,
    pub data: Vec<f32>,
}

impl Lattice {
    /// A lattice of zeros.
    pub fn zeros(size: &[usize]) -> Self {
        Lattice {
            size: size.to_vec(),
            data: vec![0.0; size.iter().product()],
        }
    }

    pub fn dim(&self) -> usize {
        self.size.len()
    }
}

/// The end-point tolerance `epsilon[i] = r · spacing · m_BSplineEpsilon` with
/// `r = spans / ((size − 1) · spacing)`, stored in float as ITK does.
fn epsilon(spans: usize, size: usize, spacing: f64) -> f32 {
    let r = (f64::from(spans as f32) / (f64::from((size - 1) as f32) * spacing)) as f32;
    (f64::from(r) * spacing * f64::from(BSPLINE_EPSILON)) as f32
}

/// The parametric coordinate ITK's reconstruction gives index `i` of an axis of `size`
/// voxels: `spans · i / (size − 1)` in float, pulled inside `[0, spans)` at the ends.
fn reconstruction_u(
    spans: usize,
    i: usize,
    size: usize,
    eps: f32,
    axis: usize,
) -> Result<f32, FilterError> {
    let s = spans as f32;
    let mut u = s * i as f32 / (size - 1) as f32;
    if (u - s).abs() <= eps {
        u = s - eps;
    }
    if u < 0.0 && u.abs() <= eps {
        u = 0.0;
    }
    if u < 0.0 || u >= s {
        return Err(FilterError::invalid(format!(
            "The collapse point component {u} is outside the corresponding parametric domain \
             of [0, {spans}) (axis {axis})"
        )));
    }
    Ok(u)
}

/// The `order + 1` kernel weights (`f32`) and the first control point for a parametric
/// coordinate `u`, as `CollapsePhiLattice` computes them: control point `floor(u) + k` gets
/// `B(u − (floor(u) + k) + (order − 1)/2)`.
pub(crate) fn collapse_weights(kernel: &Kernel, u: f32) -> (usize, Vec<f32>) {
    let order = kernel.order();
    let first = u as u32; // static_cast<unsigned int>(u)
    let half = 0.5 * f64::from((order as u32).wrapping_sub(1) as f32);
    let weights = (0..=order as u32)
        .map(|k| {
            let index = first + k;
            let v = (f64::from(u - index as f32) + half) as f32;
            kernel.evaluate(f64::from(v)) as f32
        })
        .collect();
    (first as usize, weights)
}

/// `CollapsePhiLattice` along `axis`: `out(…) = Σ_k lattice(…, first + k, …) · w[k]`, summed
/// in float from 0 in `k` order. `out` has the axes of `lattice` before `axis`.
fn collapse_into(out: &mut [f32], lattice: &[f32], first: usize, w: &[f32]) {
    out.fill(0.0);
    for (from, &wk) in lattice.chunks_exact(out.len()).skip(first).zip(w) {
        for (o, &v) in out.iter_mut().zip(from) {
            *o += v * wk;
        }
    }
}

/// `BSplineControlPointImageFilter` (`DynamicThreadedGenerateData`): the B-spline of `order`
/// with control points `lattice`, evaluated on a grid of `size` voxels with `spacing` (the
/// spacing only enters the end-point tolerance). Returns the values in Fortran order.
///
/// Each voxel collapses the lattice along the last axis first, down to the first, in float;
/// values do not depend on how the grid is split between threads.
pub fn evaluate(
    lattice: &Lattice,
    order: usize,
    size: &[usize],
    spacing: &[f64],
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let grid = Reconstruction::new(lattice, order, size, spacing)?;
    let mut out = vec![0.0f32; size.iter().product()];
    larmorx_core::parallel::with_threads(n_threads, || {
        out.par_chunks_mut(grid.plane_len())
            .enumerate()
            .for_each_init(Vec::new, |work, (p, dst)| grid.plane(p, dst, work));
    })?;
    Ok(out)
}

/// [`evaluate`] ready to give the grid's values a plane of the first two axes at a time (a row in
/// 2D), for a caller that does not need them all at once.
pub struct Reconstruction<'a> {
    lattice: &'a Lattice,
    size: Vec<usize>,
    /// Per axis and grid coordinate: the first control point and the weights.
    tables: Vec<Vec<(usize, Vec<f32>)>>,
    /// The first axis: its parts that reach the same control points, with the first of those.
    runs: Vec<(Range<usize>, usize)>,
    /// The first axis's weights, control point by control point.
    along: Vec<Vec<f32>>,
}

impl<'a> Reconstruction<'a> {
    pub fn new(
        lattice: &'a Lattice,
        order: usize,
        size: &[usize],
        spacing: &[f64],
    ) -> Result<Self, FilterError> {
        let d = lattice.dim();
        if size.len() != d || spacing.len() != d {
            return Err(FilterError::invalid(
                "the grid and the lattice differ in dimension",
            ));
        }
        if order == 0 {
            return Err(FilterError::invalid(
                "The spline order in each dimension must be greater than 0",
            ));
        }
        if size.iter().any(|&n| n < 2) {
            return Err(FilterError::invalid(
                "B-spline reconstruction needs at least 2 voxels along every axis",
            ));
        }
        if lattice.size.iter().any(|&n| n <= order) {
            return Err(FilterError::invalid(
                "The number of control points must be greater than the spline order.",
            ));
        }
        let kernel = Kernel::new(order);
        let mut tables: Vec<Vec<(usize, Vec<f32>)>> = Vec::with_capacity(d);
        for a in 0..d {
            let spans = lattice.size[a] - order;
            let eps = epsilon(spans, size[a], spacing[a]);
            let mut axis = Vec::with_capacity(size[a]);
            for i in 0..size[a] {
                let u = reconstruction_u(spans, i, size[a], eps, a)?;
                axis.push(collapse_weights(&kernel, u));
            }
            tables.push(axis);
        }
        let mut runs: Vec<(Range<usize>, usize)> = Vec::new();
        for (x, (first, _)) in tables[0].iter().enumerate() {
            match runs.last_mut() {
                Some((run, f)) if f == first => run.end = x + 1,
                _ => runs.push((x..x + 1, *first)),
            }
        }
        let weight = |k: usize| tables[0].iter().map(move |(_, w)| w[k]);
        let along = (0..=order).map(|k| weight(k).collect()).collect();
        Ok(Reconstruction {
            lattice,
            size: size.to_vec(),
            runs,
            along,
            tables,
        })
    }

    /// The values of one plane.
    pub fn plane_len(&self) -> usize {
        match self.size[..] {
            [n0, n1, _, ..] => n0 * n1,
            [n0, ..] => n0,
            [] => 0,
        }
    }

    /// The values of plane `p` (of the axes above the first two, the first of them fastest); `work`
    /// is memory for the call, kept for the next one.
    ///
    /// The axes above the second are collapsed once per plane, the second once per row, the first
    /// per voxel: the same arithmetic as ITK's cached collapses. A row's voxels that reach the same
    /// control points are done side by side, control point after control point.
    pub fn plane(&self, p: usize, dst: &mut [f32], work: &mut Vec<f32>) {
        let d = self.size.len();
        let n0 = self.size[0];
        let lattice = &self.lattice.size;
        let mut coords = vec![0usize; d];
        let mut rest = p;
        let above = if d >= 3 { 2 } else { 1 };
        for (at, n) in coords.iter_mut().zip(&self.size).skip(above) {
            *at = rest % n;
            rest /= n;
        }
        // one after the other: the collapsed lattice, what it is made from, a row of it
        let part: usize = lattice[..d.saturating_sub(1).max(1)].iter().product();
        work.resize(2 * part + lattice[0], 0.0);
        let (mut current, rest) = work.split_at_mut(part);
        let (mut other, row) = rest.split_at_mut(part);
        let mut len = None;
        for a in (2..d).rev() {
            let (first, w) = &self.tables[a][coords[a]];
            let inner: usize = lattice[..a].iter().product();
            match len {
                None => collapse_into(&mut current[..inner], &self.lattice.data, *first, w),
                Some(outer) => {
                    std::mem::swap(&mut current, &mut other);
                    collapse_into(&mut current[..inner], &other[..outer], *first, w);
                }
            }
            len = Some(inner);
        }
        let above1 = len.map_or(&self.lattice.data[..], |len| &current[..len]);
        for (y, line) in dst.chunks_mut(n0).enumerate() {
            if d >= 2 {
                // In 2D the unit is one row, whose axis-1 coordinate is `p`.
                let y = if d >= 3 { y } else { coords[1] };
                let (first, w) = &self.tables[1][y];
                collapse_into(row, above1, *first, w);
            } else {
                row.copy_from_slice(above1);
            }
            for (run, first) in &self.runs {
                let line = &mut line[run.clone()];
                line.fill(0.0);
                for (along, &r) in self.along.iter().zip(&row[*first..]) {
                    for (v, &w) in line.iter_mut().zip(&along[run.clone()]) {
                        *v += r * w;
                    }
                }
            }
        }
    }
}

/// `NumberToIndex(number, size)` for a uniform `size` per axis: the digits of `number` in
/// base `base`, axis 0 the least significant.
fn number_to_index(number: usize, base: usize, d: usize, out: &mut [usize]) {
    let mut n = number;
    for o in out.iter_mut().take(d) {
        *o = n % base;
        n /= base;
    }
}

/// `BSplineControlPointImageFilter::RefineControlPointLattice` with two levels on every axis:
/// the lattice of `order` refined to `2·(n − order) + order` control points per axis.
///
/// Each refined control point `2·i + o` (`o` ∈ {0, 1} per axis) is
/// `Σ_j lattice(i + j) · Π_axes c[o][j]` over `j` ∈ {0, …, order}^D in Fortran order (control
/// points past the lattice skipped), summed in float from 0.
pub fn refine(lattice: &Lattice, order: usize) -> Result<Lattice, FilterError> {
    let d = lattice.dim();
    let coefficients = refined_lattice_coefficients(order)
        .ok_or_else(|| FilterError::invalid("the refinement SVD did not converge"))?;
    let n = order + 1;
    let new_size: Vec<usize> = lattice.size.iter().map(|&s| 2 * s - order).collect();
    let mut refined = Lattice::zeros(&new_size);
    let in_strides = strides(&lattice.size);
    let out_strides = strides(&new_size);
    let n_terms = n.pow(d as u32);
    let mut off = vec![0usize; d];
    let mut off_psi = vec![0usize; d];
    // Even indices of the refined lattice, in Fortran order.
    let half_size: Vec<usize> = new_size.iter().map(|&s| s.div_ceil(2)).collect();
    let n_even: usize = half_size.iter().product();
    let mut idx = vec![0usize; d];
    for e in 0..n_even {
        let mut rest = e;
        for a in 0..d {
            idx[a] = 2 * (rest % half_size[a]);
            rest /= half_size[a];
        }
        for i in 0..(1usize << d) {
            number_to_index(i, 2, d, &mut off);
            if (0..d).any(|a| idx[a] + off[a] >= new_size[a]) {
                continue;
            }
            let mut sum = 0.0f32;
            for j in 0..n_terms {
                number_to_index(j, n, d, &mut off_psi);
                if (0..d).any(|a| idx[a] / 2 + off_psi[a] >= lattice.size[a]) {
                    continue;
                }
                let mut coeff = 1.0f32;
                for a in 0..d {
                    coeff *= coefficients[off[a] * n + off_psi[a]];
                }
                let mut at = 0;
                for a in 0..d {
                    at += (idx[a] / 2 + off_psi[a]) * in_strides[a];
                }
                sum += lattice.data[at] * coeff;
            }
            let mut at = 0;
            for a in 0..d {
                at += (idx[a] + off[a]) * out_strides[a];
            }
            refined.data[at] = sum;
        }
    }
    Ok(refined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_constant_lattice_reconstructs_a_constant() {
        let lattice = Lattice {
            size: vec![5, 4],
            data: vec![2.0; 20],
        };
        let out = evaluate(&lattice, 3, &[9, 7], &[1.0, 2.0], 2).unwrap();
        for v in out {
            assert!((v - 2.0).abs() < 1e-5, "{v}");
        }
    }

    /// ITK's collapses written plainly, a voxel at a time: the reference for [`Reconstruction`].
    fn plainly(lattice: &Lattice, order: usize, size: &[usize], spacing: &[f64]) -> Vec<f32> {
        let kernel = Kernel::new(order);
        let count: usize = size.iter().product();
        let value = |mut voxel: usize| {
            let mut tables = Vec::new();
            for (a, &n) in size.iter().enumerate() {
                let spans = lattice.size[a] - order;
                let eps = epsilon(spans, n, spacing[a]);
                let u = reconstruction_u(spans, voxel % n, n, eps, a).unwrap();
                tables.push(collapse_weights(&kernel, u));
                voxel /= n;
            }
            let mut current = lattice.data.clone();
            for (a, (first, w)) in tables.iter().enumerate().rev() {
                let inner: usize = lattice.size[..a].iter().product();
                let sum = |at: usize| {
                    let terms = w.iter().enumerate();
                    terms.fold(0f32, |s, (k, w)| s + current[at + (first + k) * inner] * w)
                };
                current = (0..inner).map(sum).collect();
            }
            current[0]
        };
        (0..count).map(value).collect()
    }

    #[test]
    fn a_grid_done_side_by_side_has_the_bits_of_one_done_voxel_by_voxel() {
        let sizes = [
            ([7usize, 5, 6, 4], [13usize, 9, 7, 3]),
            ([4, 4, 5, 5], [6, 31, 2, 5]),
        ];
        for (points, grid) in sizes {
            for d in 1..=4 {
                for order in 1..=3 {
                    let size = points[..d].to_vec();
                    let count: usize = size.iter().product();
                    let value = |i: usize| ((i * 7919) % 1009) as f32 / 77.0 - 6.0;
                    let lattice = Lattice {
                        size,
                        data: (0..count).map(value).collect(),
                    };
                    let spacing = &[1.5, 1.0, 0.7, 2.0][..d];
                    let expected = plainly(&lattice, order, &grid[..d], spacing);
                    for threads in [1, 3] {
                        let got = evaluate(&lattice, order, &grid[..d], spacing, threads).unwrap();
                        assert_eq!(got, expected, "{d}D, order {order}");
                    }
                }
            }
        }
    }

    #[test]
    fn refinement_keeps_the_function() {
        // A smooth lattice; its refinement must describe nearly the same spline.
        let size = [5usize, 6, 4];
        let data: Vec<f32> = (0..120).map(|i| ((i * 7) % 11) as f32 * 0.1).collect();
        let lattice = Lattice {
            size: size.to_vec(),
            data,
        };
        let fine = refine(&lattice, 3).unwrap();
        assert_eq!(fine.size, [7, 9, 5]);
        let grid = [13usize, 11, 9];
        let a = evaluate(&lattice, 3, &grid, &[1.0; 3], 1).unwrap();
        let b = evaluate(&fine, 3, &grid, &[1.0; 3], 3).unwrap();
        for (x, y) in a.iter().zip(&b) {
            assert!((x - y).abs() < 1e-4, "{x} {y}");
        }
    }
}
