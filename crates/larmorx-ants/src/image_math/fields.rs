// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on images of vectors, displacement fields among them (ANTs v2.6.5,
//! `Examples/ImageMath_Templates.hxx`): `vm`, `v+`, `v-`, `InvId`, `Lipschitz`,
//! `KinematicTensor`; with `Utilities/itkVectorFieldGradientImageFunction.hxx` and ITK v5.4.5's
//! `itkVectorLinearInterpolateImageFunction.hxx`.

use larmorx_core::IndexFloor;
use larmorx_core::defects::UpstreamDefects;
use larmorx_core::vnl_eigen::symmetric_eigensystem_f32;
use larmorx_core::vnl_svd_f32::{matmul_f32, vnl_inverse_f32};
use larmorx_image::FilterError;
use larmorx_image::grid::vnl_floor_f32;
use larmorx_io::nifti::itk::ItkGeometry;
use larmorx_registration::Space;
use larmorx_registration::space::mat_vec;
use rayon::prelude::*;

use crate::image::AntsImage;

/// An image of several values per voxel, one component after the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// The components' values, one image after the other, on the grid of `geometry`.
    pub image: AntsImage<f32>,
    /// Values per voxel.
    pub components: usize,
}

impl Field {
    /// The number of voxels.
    pub fn voxels(&self) -> usize {
        self.image.geometry.size.iter().product()
    }

    /// One component.
    pub fn component(&self, c: usize) -> &[f32] {
        let n = self.voxels();
        &self.image.data[c * n..(c + 1) * n]
    }

    /// The vector at `voxel`.
    fn at<const D: usize>(&self, n: usize, voxel: usize) -> [f32; D] {
        std::array::from_fn(|c| self.image.data[c * n + voxel])
    }

    /// A new scalar image on the same grid (no dictionary).
    pub fn scalar<T>(&self, data: Vec<T>) -> AntsImage<T> {
        assert_eq!(data.len(), self.voxels(), "voxel count mismatch");
        AntsImage {
            data,
            geometry: self.image.geometry.clone(),
            meta: Default::default(),
        }
    }

    /// A new image of `components` values per voxel on the same grid (no dictionary).
    pub fn derived(&self, data: Vec<f32>, components: usize) -> Field {
        assert_eq!(
            data.len(),
            self.voxels() * components,
            "voxel count mismatch"
        );
        Field {
            image: AntsImage {
                data,
                geometry: self.image.geometry.clone(),
                meta: Default::default(),
            },
            components,
        }
    }
}

pub(crate) fn space<const D: usize>(g: &ItkGeometry) -> Result<Space<D>, FilterError> {
    Space::new(
        std::array::from_fn(|k| g.size[k]),
        [0; D],
        std::array::from_fn(|k| g.spacing[k]),
        std::array::from_fn(|k| g.origin[k]),
        std::array::from_fn(|i| std::array::from_fn(|j| g.direction[i][j])),
    )
    .map_err(|e| FilterError::Invalid(e.description))
}

/// Runs `$f::<D>($args)` with `$d` as the dimension.
macro_rules! by_dimension {
    ($d:expr, $f:ident($($a:expr),*)) => {
        match $d {
            2 => $f::<2>($($a),*),
            3 => $f::<3>($($a),*),
            4 => $f::<4>($($a),*),
            d => Err(FilterError::Invalid(format!("{d} dimensions"))),
        }
    };
}

/// `InvId`: `|φ₂(φ₁(x)) − x|` at each voxel of the first field: how far the second displacement
/// field is from undoing the first. Beyond the second field's buffer its displacement is 0. ANTs
/// keeps the points in single precision.
pub fn inverse_identity(
    first: &Field,
    second: &Field,
    floor: &IndexFloor,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    by_dimension!(
        first.components,
        inverse_identity_in(first, second, floor, n_threads)
    )
}

fn inverse_identity_in<const D: usize>(
    first: &Field,
    second: &Field,
    floor: &IndexFloor,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let a = space::<D>(&first.image.geometry)?;
    let b = space::<D>(&second.image.geometry)?;
    let (n, m) = (first.voxels(), second.voxels());
    let strides = b.strides();
    let end: [i64; D] = std::array::from_fn(|k| b.size[k] as i64 - 1);
    let limits: [f32; D] = std::array::from_fn(|k| (b.size[k] as f64 - 0.5) as f32);
    let error = |voxel: usize, floor: &IndexFloor| -> f32 {
        let x = a.index_to_point(&a.index_of(voxel));
        let v = first.at::<D>(n, voxel);
        let xt: [f32; D] = std::array::from_fn(|k| (x[k] + f64::from(v[k])) as f32);
        let from_origin = std::array::from_fn(|k| f64::from(xt[k]) - b.origin[k]);
        let index = mat_vec(&b.point_to_index, &from_origin).map(|c| c as f32);
        let mut displacement = [0.0f32; D];
        if (0..D).all(|k| index[k] >= -0.5 && index[k] < limits[k]) {
            let base: [i64; D] = std::array::from_fn(|k| {
                floor.pick(i64::from(vnl_floor_f32(index[k])), f64::from(index[k]))
            });
            // `InternalComputationType` is the coordinates' type, float.
            let distance: [f32; D] = std::array::from_fn(|k| index[k] - base[k] as f32);
            let mut sum = [0.0f64; D];
            let mut total = 0.0f64;
            for corner in 0..1usize << D {
                let (mut overlap, mut at) = (1.0f32, 0usize);
                for k in 0..D {
                    let place = if corner >> k & 1 == 1 {
                        overlap *= distance[k];
                        (base[k] + 1).min(end[k])
                    } else {
                        overlap = (f64::from(overlap) * (1.0 - f64::from(distance[k]))) as f32;
                        base[k].max(0)
                    };
                    at += place as usize * strides[k];
                }
                if overlap != 0.0 {
                    let input = second.at::<D>(m, at);
                    for (s, v) in sum.iter_mut().zip(input) {
                        *s += f64::from(overlap * v);
                    }
                    total += f64::from(overlap);
                }
                if total == 1.0 {
                    break;
                }
            }
            displacement = sum.map(|s| s as f32);
        }
        let mut squares = 0.0f64;
        for k in 0..D {
            let y = xt[k] + displacement[k];
            let off = f64::from(y) - x[k];
            squares += off * off;
        }
        squares.sqrt() as f32
    };
    let out = larmorx_core::parallel::with_threads(n_threads, || {
        (0..n)
            .into_par_iter()
            .with_min_len(1 << 12)
            .map(|v| floor.checked(|f| error(v, f), larmorx_core::itk_real::same_value))
            .collect()
    })?;
    Ok(out)
}

/// `Lipschitz`: at each voxel the largest ratio `|φ(x) − φ(y)| / |x − y|` over all other voxels
/// `y`, in single precision. The work grows with the square of the number of voxels, as in ANTs;
/// here a pair costs no square root and no division unless it can be the largest.
pub fn lipschitz(field: &Field, n_threads: usize) -> Result<Vec<f32>, FilterError> {
    by_dimension!(field.components, lipschitz_in(field, n_threads))
}

fn lipschitz_in<const D: usize>(field: &Field, n_threads: usize) -> Result<Vec<f32>, FilterError> {
    let grid = space::<D>(&field.image.geometry)?;
    let n = field.voxels();
    let points: Vec<[f64; D]> = (0..n)
        .map(|v| grid.index_to_point(&grid.index_of(v)))
        .collect();
    let moved: Vec<[f64; D]> = (0..n)
        .map(|v| {
            let d = field.at::<D>(n, v);
            std::array::from_fn(|k| points[v][k] + f64::from(d[k]))
        })
        .collect();
    let squared = |a: &[f64; D], b: &[f64; D]| {
        let mut s = 0.0;
        for k in 0..D {
            s += (b[k] - a[k]) * (b[k] - a[k]);
        }
        s
    };
    let out = larmorx_core::parallel::with_threads(n_threads, || {
        (0..n)
            .into_par_iter()
            .map(|v| {
                let (x, xt) = (&points[v], &moved[v]);
                let mut largest = 0.0f32;
                // A pair whose squared ratio is below this cannot exceed `largest`: the ratio's
                // roundings are far below the 1e-6 taken off.
                let mut bound = 0.0f64;
                for (w, (y, yt)) in points.iter().zip(&moved).enumerate() {
                    let (above, below) = (squared(xt, yt), squared(x, y));
                    if above < bound * below || w == v {
                        continue;
                    }
                    let ratio = (above.sqrt() / below.sqrt()) as f32;
                    if ratio > largest {
                        largest = ratio;
                        bound = f64::from(ratio) * f64::from(ratio) * (1.0 - 1.0e-6);
                    }
                }
                largest
            })
            .collect()
    })?;
    Ok(out)
}

/// What `KinematicTensor` computes (its last argument).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strain {
    /// `d`: the deformation gradient's elements on and above the diagonal.
    DeformationGradient,
    /// `l`: `(FᵀF − I) / 2`.
    Lagrangian,
    /// `e`: `(I − (FFᵀ)⁻¹) / 2`.
    Eulerian,
    /// `rc`: `FᵀF`.
    RightCauchyGreen,
    /// `lc`: `FFᵀ`.
    LeftCauchyGreen,
    /// `rs`: the square root of `FᵀF`.
    RightStretch,
    /// `ls`: the square root of `FFᵀ`.
    LeftStretch,
}

impl Strain {
    /// The operation's word for it.
    pub fn from_name(name: &str) -> Option<Strain> {
        Some(match name {
            "d" => Strain::DeformationGradient,
            "l" => Strain::Lagrangian,
            "e" => Strain::Eulerian,
            "rc" => Strain::RightCauchyGreen,
            "lc" => Strain::LeftCauchyGreen,
            "rs" => Strain::RightStretch,
            "ls" => Strain::LeftStretch,
            _ => return None,
        })
    }
}

/// `KinematicTensor`: a strain tensor of the displacement field at each voxel (its upper triangle
/// row by row, one element after the other).
///
/// **ANTS-225.** ANTs differentiates along the image's axes and takes the result for physical
/// (the vectors are): wrong in every image whose axes are not the physical ones, every NIfTI file
/// in RAS+ among them. Its matrix is the deformation gradient's transpose, which `l`, `e` and
/// `lc` take for the gradient itself; `ls` computes `rs`; and beside the image's border the
/// derivatives' missing neighbours are replaced by the last ones inside, which halves a constant
/// gradient at the border. Corrected: physical derivatives, the definitions above, and
/// differences of the voxels there are.
pub fn kinematic_tensor(
    field: &Field,
    strain: Strain,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    match field.components {
        2 => kinematic_in::<2>(field, strain, mode, n_threads),
        3 => kinematic_in::<3>(field, strain, mode, n_threads),
        d => Err(FilterError::Invalid(format!("{d} dimensions"))),
    }
}

fn kinematic_in<const D: usize>(
    field: &Field,
    strain: Strain,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let grid = space::<D>(&field.image.geometry)?;
    let n = field.voxels();
    let elements = D * (D + 1) / 2;
    by_voxel(n, elements, n_threads, |v, out| {
        let m = if mode.fix() {
            strain_tensor(&gradient(field, &grid, v), strain)
        } else {
            ants_strain_tensor(&ants_gradient(field, &grid, v), strain, D)
        };
        let mut at = 0;
        for i in 0..D {
            let row = &m[i * D + i..(i + 1) * D];
            out[at..at + row.len()].copy_from_slice(row);
            at += row.len();
        }
    })
}

/// Calls `f(voxel, its values)` for each of `n` voxels and gathers `values` values each, one component after the other.
pub(super) fn by_voxel<T: Copy + Default + Send + Sync>(
    n: usize,
    values: usize,
    n_threads: usize,
    f: impl Fn(usize, &mut [T]) + Sync,
) -> Result<Vec<T>, FilterError> {
    const BLOCK: usize = 1 << 12;
    let mut data = vec![T::default(); n * values];
    if n == 0 {
        return Ok(data);
    }
    larmorx_core::parallel::with_threads(n_threads, || {
        let mut planes: Vec<_> = data.chunks_mut(n).map(|p| p.chunks_mut(BLOCK)).collect();
        let blocks: Vec<Vec<&mut [T]>> = (0..n.div_ceil(BLOCK))
            .map(|_| {
                planes
                    .iter_mut()
                    .map(|p| p.next().expect("equal planes"))
                    .collect()
            })
            .collect();
        blocks
            .into_par_iter()
            .enumerate()
            .for_each(|(b, mut block)| {
                let mut out = vec![T::default(); values];
                for k in 0..block[0].len() {
                    out.fill(T::default());
                    f(b * BLOCK + k, &mut out);
                    for (plane, v) in block.iter_mut().zip(&out) {
                        plane[k] = *v;
                    }
                }
            });
    })?;
    Ok(data)
}

/// `EvaluateDeformationGradientTensorAtIndex`: row `i` the derivatives of the vector along the
/// image's axis `i`, plus the identity.
fn ants_gradient<const D: usize>(field: &Field, grid: &Space<D>, voxel: usize) -> Vec<f32> {
    let n = field.voxels();
    let strides = grid.strides();
    let at = grid.index_of(voxel);
    let x = field.at::<D>(n, voxel);
    let mut f = Vec::with_capacity(D * D);
    for i in 0..D {
        let (last, step) = (grid.size[i] as i64 - 1, strides[i]);
        let beside = |k: i64, or: [f32; D]| {
            if (0..=last).contains(&(at[i] + k)) {
                field.at::<D>(n, (voxel as i64 + k * step as i64) as usize)
            } else {
                or
            }
        };
        let next = beside(1, x);
        let after = beside(2, next);
        let previous = beside(-1, x);
        let before = beside(-2, previous);
        let weight = 1.0f32 / (12.0f32 * 1.0f32 * grid.spacing[i] as f32);
        for j in 0..D {
            f.push(weight * (-after[j] + 8.0f32 * next[j] - 8.0f32 * previous[j] + before[j]));
        }
        f[i * D + i] += 1.0;
    }
    f
}

/// ANTs' strain of its gradient `f`, in single precision.
fn ants_strain_tensor(f: &[f32], strain: Strain, d: usize) -> Vec<f32> {
    let transposed: Vec<f32> = (0..d * d).map(|k| f[k % d * d + k / d]).collect();
    match strain {
        Strain::DeformationGradient => f.to_vec(),
        Strain::Lagrangian => {
            let mut e = matmul_f32(&transposed, d, d, f, d);
            for (k, v) in e.iter_mut().enumerate() {
                if k % (d + 1) == 0 {
                    *v -= 1.0;
                }
                *v *= 0.5;
            }
            e
        }
        Strain::Eulerian => {
            let b = matmul_f32(f, d, d, &transposed, d);
            let mut e = vnl_inverse_f32(&b, d).unwrap_or_else(|| vec![f32::NAN; d * d]);
            for (k, v) in e.iter_mut().enumerate() {
                *v = -*v;
                if k % (d + 1) == 0 {
                    *v += 1.0;
                }
                *v *= 0.5;
            }
            e
        }
        Strain::RightCauchyGreen | Strain::LeftCauchyGreen => matmul_f32(f, d, d, &transposed, d),
        Strain::RightStretch | Strain::LeftStretch => {
            let c = matmul_f32(f, d, d, &transposed, d);
            let (values, v, _) = symmetric_eigensystem_f32(&c, d);
            let mut u = vec![0.0f32; d * d];
            for (k, value) in values.iter().enumerate() {
                let lambda = value.sqrt();
                for i in 0..d {
                    for j in 0..d {
                        u[i * d + j] += lambda * v[i * d + k] * v[j * d + k];
                    }
                }
            }
            u
        }
    }
}

/// The deformation gradient `F` (row `i`: the derivatives of the mapping's coordinate `i` along
/// the physical axes), from differences of the voxels inside the image: five points where there are
/// two on each side, three or two nearer the border.
fn gradient<const D: usize>(field: &Field, grid: &Space<D>, voxel: usize) -> [[f64; D]; D] {
    let n = field.voxels();
    let strides = grid.strides();
    let at = grid.index_of(voxel);
    let value = |j: usize, i: usize, k: i64| {
        f64::from(field.component(j)[(voxel as i64 + k * strides[i] as i64) as usize])
    };
    debug_assert_eq!(field.image.data.len(), n * D);
    // `along[i][j]`: the derivative of component j along the image's axis i, per millimetre.
    let along: [[f64; D]; D] = std::array::from_fn(|i| {
        let (before, after) = (at[i], grid.size[i] as i64 - 1 - at[i]);
        std::array::from_fn(|j| {
            let v = |k| value(j, i, k);
            let difference = match (before.min(2), after.min(2)) {
                (2, 2) => (8.0 * (v(1) - v(-1)) - (v(2) - v(-2))) / 12.0,
                (1.., 1..) => (v(1) - v(-1)) / 2.0,
                (0, 2) => (4.0 * v(1) - v(2) - 3.0 * v(0)) / 2.0,
                (2, 0) => (3.0 * v(0) - 4.0 * v(-1) + v(-2)) / 2.0,
                (0, 1) => v(1) - v(0),
                (1, 0) => v(0) - v(-1),
                _ => 0.0,
            };
            difference / grid.spacing[i]
        })
    });
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let mut d = if i == j { 1.0 } else { 0.0 };
            for (a, derivative) in along.iter().enumerate() {
                d += grid.inverse_direction[a][j] * derivative[i];
            }
            d
        })
    })
}

/// The strain tensor of the deformation gradient `f`, row by row.
fn strain_tensor<const D: usize>(f: &[[f64; D]; D], strain: Strain) -> Vec<f32> {
    let transposed: [[f64; D]; D] = std::array::from_fn(|i| std::array::from_fn(|j| f[j][i]));
    let product = larmorx_registration::space::mat_mat::<D>;
    let identity = |i: usize, j: usize| if i == j { 1.0 } else { 0.0 };
    let right = || product(&transposed, f);
    let left = || product(f, &transposed);
    let root = |m: [[f64; D]; D]| -> [[f64; D]; D] {
        let flat: Vec<f64> = m.iter().flatten().copied().collect();
        let e = larmorx_core::vnl_eigen::symmetric_eigensystem(&flat, D);
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                (0..D)
                    .map(|k| {
                        e.values[k].max(0.0).sqrt() * e.vectors[i * D + k] * e.vectors[j * D + k]
                    })
                    .sum()
            })
        })
    };
    let m: [[f64; D]; D] = match strain {
        // As ANTs lays it out: element (i, j) the derivative of coordinate j along axis i.
        Strain::DeformationGradient => transposed,
        Strain::Lagrangian => {
            let c = right();
            std::array::from_fn(|i| std::array::from_fn(|j| (c[i][j] - identity(i, j)) / 2.0))
        }
        Strain::Eulerian => {
            let b: Vec<f64> = left().iter().flatten().copied().collect();
            let inverse =
                larmorx_core::vnl_svd::vnl_inverse(&b, D).unwrap_or_else(|| vec![f64::NAN; D * D]);
            std::array::from_fn(|i| {
                std::array::from_fn(|j| (identity(i, j) - inverse[i * D + j]) / 2.0)
            })
        }
        Strain::RightCauchyGreen => right(),
        Strain::LeftCauchyGreen => left(),
        Strain::RightStretch => root(right()),
        Strain::LeftStretch => root(left()),
    };
    m.iter().flatten().map(|&v| v as f32).collect()
}

#[cfg(test)]
#[allow(clippy::needless_range_loop)]
mod tests {
    use super::*;
    use crate::image_math::grids::default_geometry;

    /// The field `u(x) = (F − I)·x` on a turned grid.
    fn affine_field(f: &[[f64; 3]; 3]) -> Field {
        let mut g = default_geometry(&[5, 4, 6]);
        g.spacing = vec![1.5, 2.0, 1.0];
        g.direction = vec![
            vec![-0.8, 0.6, 0.0],
            vec![-0.6, -0.8, 0.0],
            vec![0.0, 0.0, 1.0],
        ];
        let grid = space::<3>(&g).unwrap();
        let n = grid.len();
        let mut data = vec![0.0f32; 3 * n];
        for v in 0..n {
            let x = grid.index_to_point(&grid.index_of(v));
            for i in 0..3 {
                let mut u = -x[i];
                for j in 0..3 {
                    u += f[i][j] * x[j];
                }
                data[i * n + v] = u as f32;
            }
        }
        Field {
            image: AntsImage {
                data,
                geometry: g,
                meta: Default::default(),
            },
            components: 3,
        }
    }

    #[test]
    fn strains_of_a_known_deformation() {
        let f = [[1.1, 0.2, 0.0], [-0.1, 0.9, 0.05], [0.0, 0.1, 1.2]];
        let field = affine_field(&f);
        let n = field.voxels();
        let c: Vec<Vec<f64>> = (0..3)
            .map(|i| {
                (0..3)
                    .map(|j| (0..3).map(|k| f[k][i] * f[k][j]).sum())
                    .collect()
            })
            .collect();
        let b: Vec<Vec<f64>> = (0..3)
            .map(|i| {
                (0..3)
                    .map(|j| (0..3).map(|k| f[i][k] * f[j][k]).sum())
                    .collect()
            })
            .collect();
        let upper = [(0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 2)];
        for (strain, truth) in [
            (Strain::RightCauchyGreen, &c),
            (Strain::LeftCauchyGreen, &b),
        ] {
            let t = kinematic_tensor(&field, strain, UpstreamDefects::Fix, 2).unwrap();
            for (e, (i, j)) in upper.iter().enumerate() {
                for v in 0..n {
                    assert!((f64::from(t[e * n + v]) - truth[*i][*j]).abs() < 1e-5);
                }
            }
        }
        // The stretch tensors squared are the Cauchy-Green tensors.
        for (strain, truth) in [(Strain::RightStretch, &c), (Strain::LeftStretch, &b)] {
            let t = kinematic_tensor(&field, strain, UpstreamDefects::Fix, 1).unwrap();
            let u = |i: usize, j: usize| {
                let e = upper
                    .iter()
                    .position(|p| *p == (i.min(j), i.max(j)))
                    .unwrap();
                f64::from(t[e * n])
            };
            for i in 0..3 {
                for j in 0..3 {
                    let s: f64 = (0..3).map(|k| u(i, k) * u(k, j)).sum();
                    assert!((s - truth[i][j]).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn a_field_and_its_inverse() {
        // Two translations that undo each other, in single precision.
        let mut forward = affine_field(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        forward.image.data.fill(0.25);
        let mut back = forward.clone();
        back.image.data.fill(-0.25);
        let floor = IndexFloor::new(UpstreamDefects::Fix);
        let e = inverse_identity(&forward, &back, &floor, 2).unwrap();
        // At the border, too: a point is inside the image until half a voxel beyond its last ones.
        assert!(e.iter().all(|&v| v < 1e-6));
    }

    #[test]
    fn the_lipschitz_constant_of_a_scaling() {
        let field = affine_field(&[[1.5, 0.0, 0.0], [0.0, 1.5, 0.0], [0.0, 0.0, 1.5]]);
        let l = lipschitz(&field, 2).unwrap();
        assert!(l.iter().all(|&v| (v - 1.5).abs() < 1e-5));
    }
}
