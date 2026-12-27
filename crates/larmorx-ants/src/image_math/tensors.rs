// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on diffusion tensors (ANTs v2.6.5, `Examples/ImageMath_Templates.hxx`,
//! `TensorFunctions` and `SmoothTensorImage`; `Tensor/TensorFunctions.h`), with ITK v5.4.5's
//! `itkSymmetricSecondRankTensor.hxx`.
//!
//! A tensor is its upper triangle row by row (`xx, xy, xz, yy, yz, zz`) in single precision; an
//! image of tensors holds one element after the other ([`Field`] of 6 components).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::eigen_sym::self_adjoint_eigen_3;
use larmorx_core::vnl_eigen::symmetric_eigensystem;
use larmorx_core::vnl_svd_f32::matmul_f32;
use larmorx_image::gaussian::{GaussianOrder, recursive_gaussian};
use larmorx_image::itk_math::almost_equal_f32;
use larmorx_image::{FilterError, VolumeRef};
use rayon::prelude::*;

use crate::image::Pixel;
use crate::image_math::fields::Field;
use crate::reorient::{self, TENSOR};

/// One tensor.
pub type Tensor = [f32; TENSOR];

/// A number of each tensor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// `TensorFA`.
    Anisotropy,
    /// `TensorFANumerator`: the root of the eigenvalues' squared deviations from their mean.
    Numerator,
    /// `TensorFADenominator`: the root of their sum of squares.
    Denominator,
    /// `TensorMeanDiffusion`: a third of the trace.
    Mean,
    /// `TensorRadialDiffusion`: the mean of the two smaller eigenvalues.
    Radial,
    /// `TensorEigenvalue`, `TensorAxialDiffusion`: the eigenvalue of this rank (0 the smallest).
    Eigenvalue(usize),
    /// The mean of the eigenvalues, computed from them (`TensorEigenvalue` with a rank above 2,
    /// ANTS-224).
    MeanEigenvalue,
}

/// The result of an operation on every tensor.
#[derive(Clone, Debug, PartialEq)]
pub struct Computed<T> {
    pub data: Vec<T>,
    /// Tensors ANTs takes for background although they are not 0 (ANTS-220).
    pub taken_for_background: usize,
    /// Colours beyond a byte (ANTS-06).
    pub beyond: usize,
}

fn matrix(t: &Tensor) -> [f64; 9] {
    let [xx, xy, xz, yy, yz, zz] = t.map(f64::from);
    [xx, xy, xz, xy, yy, yz, xz, yz, zz]
}

/// `vnl_symmetric_eigensystem<double>`: the eigenvalues (ascending) and the eigenvectors, one per
/// column.
fn eigen(t: &Tensor) -> ([f64; 3], [[f64; 3]; 3]) {
    let e = symmetric_eigensystem(&matrix(t), 3);
    (
        std::array::from_fn(|k| e.values[k]),
        std::array::from_fn(|i| std::array::from_fn(|j| e.vectors[i * 3 + j])),
    )
}

fn finite(t: &Tensor) -> bool {
    t.iter().all(|v| v.is_finite())
}

/// Where the tensor functions give 0 (`GetTensorADC`, `GetTensorRGB`,
/// `GetTensorPrincipalEigenvector`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ground {
    /// A tensor to compute.
    Tensor,
    /// NaN, an infinity, or 0.
    Nothing,
    /// **ANTS-220**: a tensor whose elements off the diagonal are 0 (within 1.2e-8: one along the
    /// image's axes), or whose norm is below 1e-9 (one in m²/s).
    TakenForNothing,
}

fn ground(t: &Tensor) -> Ground {
    if !finite(t) || t.iter().all(|&v| v == 0.0) {
        return Ground::Nothing;
    }
    let mut magnitude = 0.0f32;
    for v in t {
        magnitude += v * v;
    }
    if [t[1], t[2], t[4]].iter().all(|&v| almost_equal_f32(v, 0.0))
        || magnitude.sqrt() < 1.0e-9f64 as f32
    {
        return Ground::TakenForNothing;
    }
    Ground::Tensor
}

/// The eigenvalues as the anisotropy's functions take them: a negative smallest or largest one
/// replaced by the middle one.
fn repaired(t: &Tensor) -> [f64; 3] {
    let ([mut e1, e2, mut e3], _) = eigen(t);
    if e1 < 0.0 {
        e1 = e2;
    }
    if e3 < 0.0 {
        e3 = e2;
    }
    [e1, e2, e3]
}

fn numerator([e1, e2, e3]: [f64; 3]) -> f64 {
    let mean = (e1 + e2 + e3) / 3.0;
    ((e1 - mean) * (e1 - mean) + (e2 - mean) * (e2 - mean) + (e3 - mean) * (e3 - mean)).sqrt()
}

fn denominator([e1, e2, e3]: [f64; 3]) -> f64 {
    (e1 * e1 + e2 * e2 + e3 * e3).sqrt()
}

/// `GetTensorFA`: 0 where the trace is 0 (within 1.2e-8, ANTS-220).
fn anisotropy(t: &Tensor, mode: UpstreamDefects, taken: &mut usize) -> f32 {
    if t.iter().all(|&v| v == 0.0) {
        return 0.0;
    }
    if almost_equal_f32(t[0] + t[3] + t[5], 0.0) {
        *taken += 1;
        if mode.reproduce() {
            return 0.0;
        }
    }
    let e = repaired(t);
    let fa = ((3.0f64 / 2.0).sqrt() * numerator(e) / denominator(e)) as f32;
    if fa.is_nan() && mode.fix() { 0.0 } else { fa }
}

/// One number per tensor; 0 for a tensor with NaN or an infinity, and for one of zeros.
pub fn measure(
    field: &Field,
    what: Measure,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<Computed<f32>, FilterError> {
    each(field, 1, n_threads, |t, out: &mut [f32], count| {
        out[0] = match what {
            Measure::Mean => {
                let mean = (t[0] + t[3] + t[5]) / 3.0f32;
                if mean.is_nan() { 0.0 } else { mean }
            }
            _ if !finite(t) => 0.0,
            Measure::Anisotropy => anisotropy(t, mode, &mut count.0),
            Measure::Numerator => numerator(repaired(t)) as f32,
            Measure::Denominator => denominator(repaired(t)) as f32,
            Measure::Radial | Measure::Eigenvalue(_) | Measure::MeanEigenvalue => {
                if skipped(t, mode, &mut count.0) {
                    0.0
                } else {
                    let (e, _) = eigen(t);
                    match what {
                        Measure::Eigenvalue(k) => e[k] as f32,
                        Measure::MeanEigenvalue => ((e[0] + e[1] + e[2]) / 3.0) as f32,
                        _ => ((e[1] + e[0]) / 2.0) as f32,
                    }
                }
            }
        };
    })
}

/// Whether the tensor is background in this mode, counting ANTS-220's.
fn skipped(t: &Tensor, mode: UpstreamDefects, taken: &mut usize) -> bool {
    match ground(t) {
        Ground::Tensor => false,
        Ground::Nothing => true,
        Ground::TakenForNothing => {
            *taken += 1;
            mode.reproduce()
        }
    }
}

/// `TensorToVector`, `TensorToVectorComponent`: the unit eigenvector of the eigenvalue of rank
/// `which` (2 the largest), three components one after the other. With `used`, only that component
/// says where ANTS-220 changes something.
pub fn eigenvectors(
    field: &Field,
    which: usize,
    used: Option<usize>,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<Computed<f32>, FilterError> {
    each(field, 3, n_threads, |t, out: &mut [f32], count| {
        let ground = ground(t);
        if ground == Ground::Nothing {
            return;
        }
        let (_, v) = eigen(t);
        if ground == Ground::TakenForNothing {
            count.0 += usize::from(used.is_none_or(|c| v[c][which] as f32 != 0.0));
            if mode.reproduce() {
                return;
            }
        }
        for (o, row) in out.iter_mut().zip(&v) {
            *o = row[which] as f32;
        }
    })
}

/// `TensorColor`: the principal direction's absolute components as red, green and blue, times the
/// anisotropy; black where `mask` is not above 0.
pub fn colours(
    field: &Field,
    mask: Option<&[f32]>,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<Computed<u8>, FilterError> {
    let mut masked;
    let field = match mask {
        None => field,
        Some(mask) => {
            masked = field.clone();
            let n = field.voxels();
            for plane in masked.image.data.chunks_mut(n) {
                for (v, &m) in plane.iter_mut().zip(mask) {
                    if m.is_nan() || m <= 0.0 {
                        *v = 0.0;
                    }
                }
            }
            &masked
        }
    };
    each(field, 3, n_threads, |t, out: &mut [u8], count| {
        if skipped(t, mode, &mut count.0) {
            return;
        }
        let m = matrix(t).map(|v| v as f32);
        let rows = [[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]];
        let (_, v) = reorient::eigensystem::<f32>(&rows);
        let fa = anisotropy(t, mode, &mut 0);
        for (o, row) in out.iter_mut().zip(&v) {
            let value = row[2].abs() * fa * 255.0;
            if !u8::defined(f64::from(value)) {
                count.1 += 1;
            }
            *o = if mode.fix() {
                u8::from_f64_clamped(f64::from(value))
            } else {
                u8::from_f32(value)
            };
        }
    })
}

/// How a tensor's frame changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    /// `TensorToPhysicalSpace`: from the image's axes, by the direction.
    Physical([[f64; 3]; 3]),
    /// `TensorToLocalSpace`: from the physical axes, by the direction's inverse.
    Local([[f64; 3]; 3]),
    /// `ValidTensor`: none.
    Same,
}

/// The tensors with their eigenvalues' absolute values, in another frame.
///
/// **ANTS-221** (`TensorToPhysicalSpace`, `TensorToLocalSpace`). ITK gives the eigenvectors as
/// rows; ANTs turns the matrix's columns and puts the product together as if they had been the
/// eigenvectors: `Vᵀ·Dᵀ·|Λ|·D·V` for `D·Vᵀ·|Λ|·V·Dᵀ`. With the direction of an image in RAS+ the
/// tensors do not change at all, where the elements xz and yz change their signs.
///
/// **ANTS-222** (`ValidTensor`). ANTs never fills the matrix of the eigenvalues: every tensor is 0.
///
/// Where the two agree (the image's own axes, or a direction that is its own transpose), both modes
/// give ANTs' last digits.
///
/// Returns the tensors, and whether ANTs' differ from the corrected ones.
pub fn reframed(
    field: &Field,
    frame: Frame,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<(Vec<f32>, bool), FilterError> {
    let turned = |t: &Tensor, mode: UpstreamDefects| {
        if mode.reproduce() {
            ants_reframed(t, frame)
        } else {
            right_reframed(t, frame)
        }
    };
    let other = if mode.fix() {
        UpstreamDefects::Reproduce
    } else {
        UpstreamDefects::Fix
    };
    let far = |a: f32, b: f32| (a - b).abs() > 1.0e-4 * (a.abs() + b.abs());
    // The columns and the rows of a matrix along the image's own axes are the same.
    let differs = AtomicBool::new(false);
    let compared = match frame {
        Frame::Same => true,
        Frame::Physical(m) | Frame::Local(m) => {
            (0..3).any(|i| (0..3).any(|j| m[i][j] != f64::from(u8::from(i == j))))
        }
    };
    let ants =
        |t: &Tensor, out: &mut [f32], _: &mut _| out.copy_from_slice(&ants_reframed(t, frame));
    if !compared {
        return Ok((each(field, TENSOR, n_threads, ants)?.data, false));
    }
    let computed = each(field, TENSOR, n_threads, |t, out: &mut [f32], _| {
        let own = turned(t, mode);
        // Once one tensor differs, the others need no second look.
        if !differs.load(Relaxed) {
            let theirs = turned(t, other);
            if own.iter().zip(&theirs).any(|(&a, &b)| far(a, b)) {
                differs.store(true, Relaxed);
            }
        }
        out.copy_from_slice(&own);
    })?;
    if mode.fix() && !differs.load(Relaxed) {
        return Ok((each(field, TENSOR, n_threads, ants)?.data, false));
    }
    Ok((computed.data, differs.into_inner()))
}

/// The tensor with its eigenvalues' absolute values, its eigenvectors turned.
fn right_reframed(t: &Tensor, frame: Frame) -> Tensor {
    if !finite(t) {
        return [0.0; TENSOR];
    }
    let (e, v) = eigen(t);
    let turn = |k: usize| -> [f64; 3] {
        let x: [f64; 3] = std::array::from_fn(|i| v[i][k]);
        match frame {
            Frame::Same => x,
            Frame::Physical(m) | Frame::Local(m) => {
                std::array::from_fn(|i| (0..3).map(|j| m[i][j] * x[j]).sum())
            }
        }
    };
    let axes = [turn(0), turn(1), turn(2)];
    let element = |i: usize, j: usize| {
        (0..3)
            .map(|k| e[k].abs() * axes[k][i] * axes[k][j])
            .sum::<f64>() as f32
    };
    [
        element(0, 0),
        element(0, 1),
        element(0, 2),
        element(1, 1),
        element(1, 2),
        element(2, 2),
    ]
}

/// ANTs' arithmetic, in single precision.
fn ants_reframed(t: &Tensor, frame: Frame) -> Tensor {
    let m = matrix(t).map(|v| v as f32);
    let e = self_adjoint_eigen_3(&[[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]]);
    let mut v = e.vectors;
    let mut values = [[0.0f32; 3]; 3];
    if let Frame::Physical(d) | Frame::Local(d) = frame {
        for i in 0..3 {
            values[i][i] = e.values[i].abs();
            let column: [f32; 3] = std::array::from_fn(|j| e.vectors[j][i]);
            for (r, row) in d.iter().enumerate() {
                let mut sum = 0.0f64;
                for (a, &b) in row.iter().zip(&column) {
                    sum += a * f64::from(b);
                }
                v[r][i] = sum as f32;
            }
        }
    }
    // `vnl_matrix_fixed<float, 3, 3>`'s products: the first term, then the others added.
    let product = |a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]| -> [[f32; 3]; 3] {
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let mut s = a[i][0] * b[0][j];
                s += a[i][1] * b[1][j];
                s += a[i][2] * b[2][j];
                s
            })
        })
    };
    let vt: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| v[j][i]));
    let r = product(&product(&vt, &values), &v);
    [r[0][0], r[0][1], r[0][2], r[1][1], r[1][2], r[2][2]]
}

/// `ITKTensorToFSL` and `FSLTensorToITK`: the tensors mirrored in the first axis,
/// `R·T·Rᵀ` with `vnl_matrix<float>`'s products (a NaN reaches the elements it is multiplied
/// with).
pub fn mirrored(field: &Field, n_threads: usize) -> Result<Vec<f32>, FilterError> {
    const MIRROR: [f32; 9] = [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    each(field, TENSOR, n_threads, |t, out: &mut [f32], _| {
        let m = matrix(t).map(|v| v as f32);
        let r = matmul_f32(&matmul_f32(&MIRROR, 3, 3, &m, 3), 3, 3, &MIRROR, 3);
        out.copy_from_slice(&[r[0], r[1], r[2], r[4], r[5], r[8]]);
    })
    .map(|c| c.data)
}

/// `SmoothTensorImage`: the tensors' matrix logarithms smoothed by `RecursiveGaussianImageFilter`
/// with `sigma` (mm), and their exponentials.
///
/// **ANTS-223.** The filter works along one axis, and ANTs runs it once: the image is smoothed
/// along its first axis only. Corrected, along all three (the last first, then the others, as
/// ITK's smoothing filter does).
pub fn smooth(
    field: &mut Field,
    sigma: f64,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<(), FilterError> {
    larmorx_core::parallel::with_threads(n_threads, || {
        reorient::log_tensors(&mut field.image.data);
    })?;
    let n = field.voxels();
    let (size, spacing) = (
        field.image.geometry.size.clone(),
        field.image.geometry.spacing.clone(),
    );
    let axes: &[usize] = if mode.fix() { &[2, 0, 1] } else { &[0] };
    for plane in field.image.data.chunks_mut(n) {
        for &axis in axes {
            let smoothed = recursive_gaussian(
                VolumeRef::new(plane, &size, &spacing),
                axis,
                sigma,
                GaussianOrder::Zero,
                false,
                n_threads,
            )?;
            plane.copy_from_slice(&smoothed);
        }
    }
    larmorx_core::parallel::with_threads(n_threads, || {
        reorient::exp_tensors(&mut field.image.data);
    })?;
    Ok(())
}

/// Calls `f(tensor, its values, (ANTS-220, ANTS-06))` for every tensor and gathers `values` values
/// each, one component after the other (0 where `f` writes none).
fn each<T: Copy + Default + Send + Sync>(
    field: &Field,
    values: usize,
    n_threads: usize,
    f: impl Fn(&Tensor, &mut [T], &mut (usize, usize)) + Sync,
) -> Result<Computed<T>, FilterError> {
    const BLOCK: usize = 1 << 12;
    if field.components != TENSOR {
        return Err(FilterError::Invalid(format!(
            "{} values per voxel, not a tensor's 6",
            field.components
        )));
    }
    let n = field.voxels();
    let mut data = vec![T::default(); n * values];
    let mut count = (0, 0);
    if n == 0 {
        return Ok(Computed {
            data,
            taken_for_background: 0,
            beyond: 0,
        });
    }
    let t: [&[f32]; TENSOR] = std::array::from_fn(|c| field.component(c));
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
        count = blocks
            .into_par_iter()
            .enumerate()
            .map(|(b, mut block)| {
                let mut count = (0, 0);
                let mut out = vec![T::default(); values];
                for k in 0..block[0].len() {
                    let tensor: Tensor = std::array::from_fn(|c| t[c][b * BLOCK + k]);
                    out.fill(T::default());
                    f(&tensor, &mut out, &mut count);
                    for (plane, v) in block.iter_mut().zip(&out) {
                        plane[k] = *v;
                    }
                }
                count
            })
            .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    })?;
    Ok(Computed {
        data,
        taken_for_background: count.0,
        beyond: count.1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::AntsImage;
    use crate::image_math::grids::default_geometry;

    const FIX: UpstreamDefects = UpstreamDefects::Fix;
    const REPRODUCE: UpstreamDefects = UpstreamDefects::Reproduce;

    fn field(tensors: &[Tensor]) -> Field {
        let n = tensors.len();
        let data = (0..6 * n).map(|k| tensors[k % n][k / n]).collect();
        Field {
            image: AntsImage {
                data,
                geometry: default_geometry(&[n, 1, 1]),
                meta: Default::default(),
            },
            components: 6,
        }
    }

    #[test]
    fn a_tensor_along_the_axes_is_a_tensor() {
        let f = field(&[[3.0, 0.0, 0.0, 1.0, 0.0, 1.0], [0.0; 6]]);
        let axial = |mode| {
            let m = measure(&f, Measure::Eigenvalue(2), mode, 1).unwrap();
            (m.data, m.taken_for_background)
        };
        assert_eq!(axial(FIX), (vec![3.0, 0.0], 1));
        assert_eq!(axial(REPRODUCE), (vec![0.0, 0.0], 1)); // ANTS-220
        let v = eigenvectors(&f, 2, None, FIX, 1).unwrap().data;
        assert_eq!([v[0].abs(), v[2], v[4]], [1.0, 0.0, 0.0]);
        let fa = measure(&f, Measure::Anisotropy, REPRODUCE, 1).unwrap().data;
        assert!((fa[0] - (4.0f32 / 11.0).sqrt()).abs() < 1e-6 && fa[1] == 0.0);
    }

    #[test]
    fn a_tensor_in_the_physical_frame() {
        // The image's first two axes point to the left and to the back: xz and yz change sign.
        let d = [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
        let t = [2.0, 0.25, 0.5, 1.5, 0.125, 1.0];
        let f = field(&[t]);
        let out = reframed(&f, Frame::Physical(d), FIX, 1).unwrap().0;
        let expected = [2.0, 0.25, -0.5, 1.5, -0.125, 1.0];
        for (a, b) in out.iter().zip(expected) {
            assert!((a - b).abs() < 1e-6, "{out:?}");
        }
        let ants = reframed(&f, Frame::Physical(d), REPRODUCE, 1).unwrap().0;
        assert!((ants[2] - 0.5).abs() < 1e-6); // ANTS-221
        assert_eq!(reframed(&f, Frame::Same, REPRODUCE, 1).unwrap().0, [0.0; 6]); // ANTS-222
        let valid = reframed(&f, Frame::Same, FIX, 1).unwrap().0;
        assert!(valid.iter().zip(t).all(|(a, b)| (a - b).abs() < 1e-6));
    }
}
