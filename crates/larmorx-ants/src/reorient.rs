// SPDX-License-Identifier: Apache-2.0
//! Vectors and diffusion tensors carried through a chain of transforms, as
//! `antsApplyTransforms -e vector`, `-e physical-vector` and `-e tensor` carry them.
//!
//! Ported from ANTs v2.6.5 (`Examples/antsApplyTransforms.cxx`: `CorrectImageVectorDirection`,
//! `CorrectImageTensorDirection`; `Utilities/itkPreservationOfVectorDirectionImageFilter.cxx`;
//! `Tensor/itkPreservationOfPrincipalDirectionTensorReorientationImageFilter.cxx`;
//! `Tensor/TensorFunctions.h`, `TensorLogAndExp`; `Tensor/itkDecomposeTensorFunction2.hxx`;
//! `Utilities/ReadWriteData.h`, `SetBackgroundMD`) and ITK v5.4.5
//! (`Modules/Core/Transform/include/itkTransform.hxx`,
//! `PreservationOfPrincipalDirectionDiffusionTensor3DReorientation`; `itkCompositeTransform.hxx`,
//! `TransformDiffusionTensor3D`; `Modules/Core/Common/include/itkVector.hxx`, `itkCrossHelper.h`).
//!
//! What ANTs does with a vector image: each vector, given in the moving image's index space, is
//! turned into the reference's ([`turn_vectors`]); its components are resampled as scalar images;
//! then, at each voxel of the reference, the vector goes to physical space (`-e vector`), is
//! multiplied by the rotation nearest to the chain's inverse Jacobian there (the product `U·Vᵀ`
//! of its singular vectors), and comes back to index space ([`reorient_vectors`]). A tensor
//! image is resampled as the logarithm of its tensors ([`log_tensors`], [`turn_tensors`]), and
//! each tensor of the exponential ([`exp_tensors`]) is turned by the preservation of its principal
//! direction, one transform of the chain after the other ([`reorient_tensors`]).
//!
//! **Images here are planar**: the first component of every voxel (x fastest), then the second.
//!
//! **The order of a chain (ANTS-187, ITK-120).** A chain maps a reference point through its
//! transforms `T₁` (first) to `Tₙ` (last), so a vector of the moving image comes back through
//! `J₁⁻¹·…·Jₙ⁻¹`: the inverse of the last transform's Jacobian acts first. ANTs' vector filter
//! multiplies them the other way round (`Jₙ⁻¹·…·J₁⁻¹`), and so does ITK's
//! `CompositeTransform::TransformDiffusionTensor3D`; the two differ whenever the rotations do not
//! commute (17° in the median for two rotations of about 35°, although the same two transforms
//! collapsed into one give the right answer). [`UpstreamDefects::Fix`] applies them in the
//! order of the mapping; [`UpstreamDefects::Reproduce`] in ANTs'.

use larmorx_core::defects::{self, Notices};
use larmorx_core::eigen_sym::self_adjoint_eigen_3;
use larmorx_core::vnl_eigen::{symmetric_eigensystem, symmetric_eigensystem_f32};
use larmorx_core::vnl_svd::vnl_svd;
use larmorx_core::{IndexFloor, Precision, math};
use larmorx_registration::field;
use larmorx_registration::space::mat_mat;
use larmorx_registration::transform::Xfm;
use larmorx_registration::{Matrix, Real, Space};
use rayon::prelude::*;

/// The number of components of a 3D diffusion tensor (its upper triangle row by row).
pub const TENSOR: usize = 6;

/// The voxels handled together by one task.
const BLOCK: usize = 1 << 12;

/// `reference directionᵀ · moving direction`: the matrix from the moving image's index axes to
/// the reference's.
fn between_index_spaces<const D: usize>(
    moving: &Matrix<f64, D>,
    reference: &Matrix<f64, D>,
) -> Matrix<f64, D> {
    mat_mat(&transposed(reference), moving)
}

fn transposed<const D: usize>(m: &Matrix<f64, D>) -> Matrix<f64, D> {
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}

/// `vnl_matrix_fixed::is_identity(1e-5)`.
fn is_identity<const D: usize>(m: &Matrix<f64, D>) -> bool {
    (0..D).all(|i| {
        (0..D).all(|j| {
            let deviation = if i == j {
                (m[i][j] - 1.0).abs()
            } else {
                m[i][j].abs()
            };
            deviation <= 0.00001
        })
    })
}

/// Splits planar `data` of `components` images into one mutable slice per component, and calls
/// `f` on blocks of voxels in parallel: `f(first voxel, the components' slices of the block)`.
pub(crate) fn for_blocks<R: Send>(
    data: &mut [R],
    components: usize,
    f: impl Fn(usize, &mut [&mut [R]]) + Sync,
) {
    let n = data.len() / components.max(1);
    if n == 0 {
        return;
    }
    let mut planes: Vec<std::slice::ChunksMut<'_, R>> =
        data.chunks_mut(n).map(|p| p.chunks_mut(BLOCK)).collect();
    let mut blocks: Vec<Vec<&mut [R]>> = Vec::with_capacity(n.div_ceil(BLOCK));
    for _ in 0..n.div_ceil(BLOCK) {
        blocks.push(
            planes
                .iter_mut()
                .map(|p| p.next().expect("equal planes"))
                .collect(),
        );
    }
    blocks
        .into_par_iter()
        .enumerate()
        .for_each(|(b, mut block)| f(b * BLOCK, &mut block));
}

/// `CorrectImageVectorDirection`: every vector of the moving image (planar, `D` components)
/// expressed on the reference image's index axes, `Dᵣᵀ·Dₘ·v` (each row summed from 0 in double,
/// stored in `R`); nothing where the two directions agree within 1e-5.
pub fn turn_vectors<R: Real, const D: usize>(
    data: &mut [R],
    moving: &Matrix<f64, D>,
    reference: &Matrix<f64, D>,
) {
    let m = between_index_spaces(moving, reference);
    if is_identity(&m) {
        return;
    }
    for_blocks(data, D, |_, c| {
        for v in 0..c[0].len() {
            let x: [f64; D] = std::array::from_fn(|k| c[k][v].to_f64());
            for i in 0..D {
                let mut s = 0.0f64;
                for k in 0..D {
                    s += m[i][k] * x[k];
                }
                c[i][v] = R::from_f64(s);
            }
        }
    });
}

/// `Vector2Matrix`: the symmetric matrix of an upper triangle row by row.
fn to_matrix<T: Copy>(t: &[T; TENSOR]) -> [[T; 3]; 3] {
    [[t[0], t[1], t[2]], [t[1], t[3], t[4]], [t[2], t[4], t[5]]]
}

/// `Matrix2Vector`: the upper triangle row by row.
fn to_tensor<T: Copy>(m: &[[T; 3]; 3]) -> [T; TENSOR] {
    [m[0][0], m[0][1], m[0][2], m[1][1], m[1][2], m[2][2]]
}

fn tensor_at<R: Real>(c: &[&mut [R]], v: usize) -> [R; TENSOR] {
    std::array::from_fn(|k| c[k][v])
}

fn set_tensor<R: Real>(c: &mut [&mut [R]], v: usize, t: &[R; TENSOR]) {
    for k in 0..TENSOR {
        c[k][v] = t[k];
    }
}

/// `m · t · mᵀ` of a tensor stored in `R`, in double.
fn turned<R: Real>(t: &[R; TENSOR], m: &Matrix<f64, 3>, mt: &Matrix<f64, 3>) -> [R; TENSOR] {
    let x = to_matrix(&t.map(|v| v.to_f64()));
    to_tensor(&mat_mat(&mat_mat(m, &x), mt)).map(R::from_f64)
}

/// `CorrectImageTensorDirection`: every tensor of the moving image expressed on the reference
/// image's index axes, `M·T·Mᵀ` with `M = Dᵣᵀ·Dₘ`; nothing where the directions agree within
/// 1e-5.
pub fn turn_tensors<R: Real, const D: usize>(
    data: &mut [R],
    moving: &Matrix<f64, D>,
    reference: &Matrix<f64, D>,
) {
    assert_eq!(D, 3, "diffusion tensors are three-dimensional");
    let m = between_index_spaces(moving, reference);
    if is_identity(&m) {
        return;
    }
    let m: Matrix<f64, 3> = std::array::from_fn(|i| std::array::from_fn(|j| m[i][j]));
    let mt = transposed(&m);
    for_blocks(data, TENSOR, |_, c| {
        for v in 0..c[0].len() {
            let t = turned(&tensor_at(c, v), &m, &mt);
            set_tensor(c, v, &t);
        }
    });
}

/// `SetBackgroundMD`: the tensors that are exactly 0 become `diffusivity`·I (`diffusivity` cast to
/// `R`).
pub fn set_background<R: Real>(data: &mut [R], diffusivity: f64) {
    let value = R::from_f64(diffusivity);
    for_blocks(data, TENSOR, |_, c| {
        for v in 0..c[0].len() {
            if (0..TENSOR).all(|k| c[k][v] == R::ZERO) {
                c[0][v] = value;
                c[3][v] = value;
                c[5][v] = value;
            }
        }
    });
}

/// `vnl_symmetric_eigensystem<R>`: the eigenvalues (ascending) and `V` row by row.
pub(crate) fn eigensystem<R: Real>(m: &[[R; 3]; 3]) -> ([f64; 3], [[R; 3]; 3]) {
    match R::PRECISION {
        Precision::Double => {
            let flat: Vec<f64> = m.iter().flatten().map(|v| v.to_f64()).collect();
            let e = symmetric_eigensystem(&flat, 3);
            (
                std::array::from_fn(|k| e.values[k]),
                std::array::from_fn(|i| std::array::from_fn(|j| R::from_f64(e.vectors[i * 3 + j]))),
            )
        }
        Precision::Float => {
            let flat: Vec<f32> = m.iter().flatten().map(|v| v.to_f64() as f32).collect();
            let (values, vectors, _) = symmetric_eigensystem_f32(&flat, 3);
            (
                std::array::from_fn(|k| f64::from(values[k])),
                std::array::from_fn(|i| {
                    std::array::from_fn(|j| R::from_f64(f64::from(vectors[i * 3 + j])))
                }),
            )
        }
    }
}

/// `vnl_matrix<R>` product, each entry summed from 0.
fn product<R: Real>(a: &[[R; 3]; 3], b: &[[R; 3]; 3]) -> [[R; 3]; 3] {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let mut s = R::ZERO;
            for k in 0..3 {
                s = s + a[i][k] * b[k][j];
            }
            s
        })
    })
}

/// `TensorLogAndExp`: `V·diag(log|λ|)·Vᵀ`, or `V·diag(exp λ)·Vᵀ`, of one tensor. As in ANTs, its
/// guards look at the first three elements only (`size(dtv)` is the matrix's dimension, 3): a
/// tensor with a NaN or an infinity there becomes 0, and one whose first row is 0 within
/// 1e-12 is returned as it is (the zero background of both domains: the exponential of a zero
/// matrix is not taken). For the logarithm a negative smallest or largest eigenvalue is replaced
/// by the middle one.
fn log_or_exp<R: Real>(t: &[R; TENSOR], logarithm: bool) -> [R; TENSOR] {
    let mut magnitude = 0.0f32;
    for v in &t[..3] {
        let f = v.to_f64() as f32;
        magnitude += f * f;
        if !f.is_finite() {
            return [R::ZERO; TENSOR];
        }
    }
    let magnitude = magnitude.sqrt();
    if magnitude < 1.0e-12f64 as f32 {
        return *t;
    }
    let (values, v) = eigensystem(&to_matrix(t));
    let [mut e1, e2, mut e3] = values;
    let diagonal = if logarithm {
        if e1 < 0.0 {
            e1 = e2;
        }
        if e3 < 0.0 {
            e3 = e2;
        }
        [e1, e2, e3].map(|e| math::log(e.abs()))
    } else {
        [e1, e2, e3].map(math::exp)
    }
    .map(R::from_f64);
    if diagonal.iter().any(|d| d.to_f64().is_nan()) {
        return [R::ZERO; TENSOR];
    }
    let z = R::ZERO;
    let d = [
        [diagonal[0], z, z],
        [z, diagonal[1], z],
        [z, z, diagonal[2]],
    ];
    let vt = std::array::from_fn(|i| std::array::from_fn(|j| v[j][i]));
    to_tensor(&product(&product(&v, &d), &vt))
}

/// `LogTensorImageFilter`: the matrix logarithm of every tensor (`TensorLogAndExp`; a tensor
/// that is 0 stays 0).
pub fn log_tensors<R: Real>(data: &mut [R]) {
    each_tensor(data, |t| log_or_exp(t, true));
}

/// `ExpTensorImageFilter`: the matrix exponential of every tensor (a tensor that is 0 stays 0).
pub fn exp_tensors<R: Real>(data: &mut [R]) {
    each_tensor(data, |t| log_or_exp(t, false));
}

fn each_tensor<R: Real>(data: &mut [R], f: impl Fn(&[R; TENSOR]) -> [R; TENSOR] + Sync) {
    for_blocks(data, TENSOR, |_, c| {
        for v in 0..c[0].len() {
            let t = f(&tensor_at(c, v));
            set_tensor(c, v, &t);
        }
    });
}

/// `Vector<R, 3>::Normalize`: the norm in double; nothing below double's epsilon.
fn normalize<R: Real>(v: &mut [R; 3]) {
    let mut sum = 0.0f64;
    for x in v.iter() {
        sum += x.to_f64() * x.to_f64();
    }
    let norm = sum.sqrt();
    if norm < f64::EPSILON {
        return;
    }
    let inverse = 1.0 / norm;
    for x in v.iter_mut() {
        *x = R::from_f64(x.to_f64() * inverse);
    }
}

/// `Vector · Vector`: the products in `R`, summed in double, stored in `R`.
fn dot<R: Real>(a: &[R; 3], b: &[R; 3]) -> R {
    let mut s = 0.0f64;
    for k in 0..3 {
        s += (a[k] * b[k]).to_f64();
    }
    R::from_f64(s)
}

/// `Transform::PreservationOfPrincipalDirectionDiffusionTensor3DReorientation(tensor, J)`: the
/// eigenvector of the largest eigenvalue follows `J`; the second one follows it as far as it
/// stays perpendicular to the first; the third is their cross product; the eigenvalues stay.
pub fn preserve_principal_direction<R: Real>(
    tensor: &[R; TENSOR],
    jacobian: &Matrix<R, 3>,
) -> [R; TENSOR] {
    let e = self_adjoint_eigen_3(&to_matrix(tensor));
    let map = |v: &[R; 3]| -> [R; 3] {
        std::array::from_fn(|r| {
            let mut s = R::ZERO;
            for c in 0..3 {
                s = s + jacobian[r][c] * v[c];
            }
            s
        })
    };
    let mut ev1 = map(&e.vectors[2]);
    normalize(&mut ev1);
    let mut ev2 = map(&e.vectors[1]);
    let mut dp = dot(&ev2, &ev1).to_f64();
    if dp < 0.0 {
        ev2 = ev2.map(|v| v * -R::ONE);
        dp *= -1.0;
    }
    let along = R::from_f64(dp);
    ev2 = std::array::from_fn(|k| ev2[k] - ev1[k] * along);
    normalize(&mut ev2);
    let ev3 = [
        ev1[1] * ev2[2] - ev1[2] * ev2[1],
        ev1[2] * ev2[0] - ev1[0] * ev2[2],
        ev1[0] * ev2[1] - ev1[1] * ev2[0],
    ];
    let outer = |l: R, v: &[R; 3], i: usize, j: usize| l * v[i] * v[j];
    let rotated: [[R; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            outer(e.values[2], &ev1, i, j)
                + outer(e.values[1], &ev2, i, j)
                + outer(e.values[0], &ev3, i, j)
        })
    });
    to_tensor(&rotated)
}

/// `TransformPoint` of one transform, a field's lookups with the floor `floor` (ITK-01).
#[inline]
pub(crate) fn map_point<R: Real, const D: usize>(
    t: &Xfm<R, D>,
    p: &[R; D],
    floor: &IndexFloor,
) -> [R; D] {
    match t {
        Xfm::Field(f) => field::transform_point(&f.field, p, floor),
        other => other.transform_point(p),
    }
}

/// The inverse Jacobians of a queue's transforms at the points a reference point passes: entry
/// `k` is that of `queue[k]`, at the point the transforms after it in the queue (which act first)
/// have moved it to.
fn inverse_jacobians<R: Real, const D: usize>(
    queue: &[Xfm<R, D>],
    point: [f64; D],
    floor: &IndexFloor,
    out: &mut [Matrix<R, D>],
) {
    let mut p: [R; D] = point.map(R::from_f64);
    for (k, t) in queue.iter().enumerate().rev() {
        out[k] = t.inverse_jacobian_position(&p);
        if k > 0 {
            p = map_point(t, &p, floor);
        }
    }
}

/// `a · b` in `R`, each entry from the first product (`vnl_matrix_fixed`).
fn mat_mat_r<R: Real, const D: usize>(a: &Matrix<R, D>, b: &Matrix<R, D>) -> Matrix<R, D> {
    larmorx_registration::transform::mat_mat_r(a, b)
}

/// The chain's inverse Jacobian from its transforms' (`jacobians[k]` of `queue[k]`), multiplied
/// from the identity: in ANTs' order (`queue[0]⁻¹·…·queue[n−1]⁻¹`), or in the order of the
/// mapping (`queue[n−1]⁻¹·…·queue[0]⁻¹`).
fn chain_jacobian<R: Real, const D: usize>(
    jacobians: &[Matrix<R, D>],
    ants_order: bool,
) -> Matrix<R, D> {
    let mut m: Matrix<R, D> =
        std::array::from_fn(|i| std::array::from_fn(|j| if i == j { R::ONE } else { R::ZERO }));
    if ants_order {
        for j in jacobians.iter().rev() {
            m = mat_mat_r(j, &m);
        }
    } else {
        for j in jacobians {
            m = mat_mat_r(j, &m);
        }
    }
    m
}

/// The rotation nearest to `jacobian` as the vector filter takes it: `U·Vᵀ` of vnl's singular
/// value decomposition in double, `V`'s last column negated where that is a reflection.
fn rotation_of<R: Real, const D: usize>(jacobian: &Matrix<R, D>) -> Option<Matrix<f64, D>> {
    let flat: Vec<f64> = jacobian.iter().flatten().map(|v| v.to_f64()).collect();
    let (u, _, mut v) = vnl_svd(&flat, D, D)?;
    let compose = |v: &[f64]| -> Matrix<f64, D> {
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let mut s = 0.0f64;
                for k in 0..D {
                    s += u[i + D * k] * v[j + D * k];
                }
                s
            })
        })
    };
    let r = compose(&v);
    if larmorx_registration::space::determinant(&r) < 0.0 {
        for i in 0..D {
            v[i + D * (D - 1)] *= -1.0;
        }
        return Some(compose(&v));
    }
    Some(r)
}

fn mat_vec_first<const D: usize>(m: &Matrix<f64, D>, v: &[f64; D]) -> [f64; D] {
    std::array::from_fn(|i| {
        let mut s = m[i][0] * v[0];
        for k in 1..D {
            s += m[i][k] * v[k];
        }
        s
    })
}

/// How many voxels the order of a chain's rotations changes: those where the products of the
/// Jacobians in the two orders differ, once one voxel is known whose result differs (turning every
/// one twice to compare would cost as much as the turning).
#[derive(Default)]
struct OrderCount {
    seen: std::sync::atomic::AtomicBool,
    voxels: std::sync::atomic::AtomicUsize,
}

impl OrderCount {
    /// Whether a voxel must still be turned both ways: `differ` its products, `exact` its results.
    fn check(&self, differ: bool, exact: impl FnOnce() -> bool) -> usize {
        use std::sync::atomic::Ordering::Relaxed;
        if differ && !self.seen.load(Relaxed) && exact() {
            self.seen.store(true, Relaxed);
        }
        usize::from(differ)
    }

    fn add(&self, n: usize) {
        self.voxels
            .fetch_add(n, std::sync::atomic::Ordering::Relaxed);
    }

    fn into_inner(self) -> usize {
        if self.seen.into_inner() {
            self.voxels.into_inner()
        } else {
            0
        }
    }
}

/// What [`reorient_vectors`] and [`reorient_tensors`] need to know of the chain and the grid.
pub struct Reorientation<'a, R, const D: usize> {
    /// The grid of the resampled image (the reference's).
    pub space: &'a Space<D>,
    /// The chain in ITK's queue order: the last transform acts first on a reference point.
    pub queue: &'a [Xfm<R, D>],
    /// Whether the transforms' inverse Jacobians are applied in ANTs' order (ANTS-187, ITK-120
    /// reproduced) or in the order of the mapping.
    pub ants_order: bool,
}

impl<R: Real, const D: usize> Reorientation<'_, R, D> {
    /// The inverse Jacobians when they are the same everywhere.
    fn constant(&self, floor: &IndexFloor) -> Option<Vec<Matrix<R, D>>> {
        self.queue
            .iter()
            .all(Xfm::has_constant_jacobian)
            .then(|| self.at(0, floor))
    }

    /// The inverse Jacobians at voxel `v`.
    fn at(&self, v: usize, floor: &IndexFloor) -> Vec<Matrix<R, D>> {
        let mut out = vec![[[R::ZERO; D]; D]; self.queue.len()];
        let point = self.space.index_to_point(&self.space.index_of(v));
        inverse_jacobians(self.queue, point, floor, &mut out);
        out
    }
}

/// `PreservationOfVectorDirectionImageFilter`: every vector of `data` (planar, on the
/// reference grid) turned by the rotation of the chain's inverse Jacobian at its voxel; with
/// `physical` the vectors are in LPS millimetres (`-e physical-vector`), else in the
/// reference's index space (`-e vector`: taken to physical space first and back afterwards). A
/// vector with a NaN or an infinity, or shorter than `R`'s epsilon, stays as it is.
///
/// Returns how many vectors the order of the transforms (ANTS-187) changes.
pub fn reorient_vectors<R: Real, const D: usize>(
    data: &mut [R],
    chain: &Reorientation<'_, R, D>,
    physical: bool,
    floor: &IndexFloor,
) -> usize {
    let direction = chain.space.direction;
    let back = transposed(&direction);
    let both = chain.queue.len() > 1;
    // The rotation, and the chain's Jacobian in the other order where it differs.
    let rotations = |j: &[Matrix<R, D>]| {
        let own = chain_jacobian(j, chain.ants_order);
        let other = both
            .then(|| chain_jacobian(j, !chain.ants_order))
            .filter(|o| *o != own);
        (rotation_of(&own), other)
    };
    let constant = chain.constant(floor).map(|j| rotations(&j));
    let changed = OrderCount::default();
    for_blocks(data, D, |first, c| {
        let mut here = 0usize;
        for v in 0..c[0].len() {
            let x: [R; D] = std::array::from_fn(|k| c[k][v]);
            let mut norm = R::ZERO;
            let mut finite = true;
            for e in &x {
                if !e.to_f64().is_finite() {
                    finite = false;
                    break;
                }
                norm = norm + *e * *e;
            }
            if !finite || norm.sqrt() < R::EPSILON {
                continue;
            }
            let (rotation, other) = match &constant {
                Some((r, o)) => (*r, *o),
                None => rotations(&chain.at(first + v, floor)),
            };
            let xf: [f64; D] = std::array::from_fn(|k| x[k].to_f64());
            let start = if physical {
                xf
            } else {
                mat_vec_first(&direction, &xf)
            };
            let turn = |r: &Option<Matrix<f64, D>>| -> [R; D] {
                let Some(r) = r else { return x };
                let y = mat_vec_first(r, &start);
                let y = if physical {
                    y
                } else {
                    mat_vec_first(&back, &y)
                };
                y.map(R::from_f64)
            };
            let y = turn(&rotation);
            here += changed.check(other.is_some(), || {
                other.is_some_and(|o| turn(&rotation_of(&o)) != y)
            });
            for k in 0..D {
                c[k][v] = y[k];
            }
        }
        changed.add(here);
    });
    changed.into_inner()
}

/// `PreservationOfPrincipalDirectionTensorReorientationImageFilter` with
/// `CompositeTransform::TransformDiffusionTensor3D`: every tensor of `data` (planar, on the
/// reference grid's index axes) taken to physical space, turned by each transform's inverse
/// Jacobian in turn ([`preserve_principal_direction`]), and brought back. A tensor whose trace is
/// not positive, or with a NaN or an infinity, becomes 0 (ANTs' filter keeps it aside, then
/// writes the empty tensor it never filled).
///
/// Returns how many tensors the order of the transforms (ITK-120) changes.
///
/// `D` is 3 (tensors are three-dimensional; the parameter lets the callers that are written for
/// any dimension use it).
pub fn reorient_tensors<R: Real, const D: usize>(
    data: &mut [R],
    chain: &Reorientation<'_, R, D>,
    floor: &IndexFloor,
) -> usize {
    assert_eq!(D, 3, "diffusion tensors are three-dimensional");
    fn three<T: Copy, const D: usize>(m: &Matrix<T, D>) -> Matrix<T, 3> {
        std::array::from_fn(|i| std::array::from_fn(|j| m[i][j]))
    }
    let direction = three(&chain.space.direction);
    let back = transposed(&direction);
    let both = chain.queue.len() > 1;
    let constant = chain.constant(floor);
    // A tensor that is not turned is 0, taken to the voxel axes like the others: the signs of its
    // zeros are the direction's.
    let null = turned(&[R::ZERO; TENSOR], &back, &direction);
    let changed = OrderCount::default();
    for_blocks(data, TENSOR, |first, c| {
        let mut here = 0usize;
        for v in 0..c[0].len() {
            let t = tensor_at(c, v);
            let trace = (t[0] + t[3] + t[5]).to_f64();
            if trace <= 0.0 || !t.iter().all(|x| x.to_f64().is_finite()) {
                set_tensor(c, v, &null);
                continue;
            }
            let start = turned(&t, &direction, &back);
            let local;
            let jacobians = match &constant {
                Some(j) => j,
                None => {
                    local = chain.at(first + v, floor);
                    &local
                }
            };
            let turn = |ants_order: bool| -> [R; TENSOR] {
                let mut y = start;
                if ants_order {
                    for j in jacobians.iter().rev() {
                        y = preserve_principal_direction(&y, &three(j));
                    }
                } else {
                    for j in jacobians {
                        y = preserve_principal_direction(&y, &three(j));
                    }
                }
                let y = y.map(|x| if x.to_f64().is_finite() { x } else { R::ZERO });
                turned(&y, &back, &direction)
            };
            // Where the order does not matter (outside a field, whose Jacobian there is the
            // identity), ANTs' own: the same rounding.
            let differ =
                both && chain_jacobian(jacobians, true) != chain_jacobian(jacobians, false);
            let y = turn(chain.ants_order || !differ);
            if differ {
                here += changed.check(true, || turn(!chain.ants_order) != y);
            }
            set_tensor(c, v, &y);
        }
        changed.add(here);
    });
    changed.into_inner()
}

/// The notice of ANTS-187 (vectors) or ITK-120 (tensors) for `n` changed voxels.
pub fn order_notice(notices: &mut Notices, n: usize, tensors: bool) {
    if n == 0 {
        return;
    }
    let (what, defect) = if tensors {
        ("tensor(s)", &defects::ITK_120)
    } else {
        ("vector(s)", &defects::ANTS_187)
    };
    let detail = if notices.fix() {
        format!(
            "{n} {what} are turned by the chain's transforms in the order they map the image; ANTs \
             applies their rotations in the opposite order"
        )
    } else {
        format!(
            "{n} {what} are turned by the chain's rotations in the opposite order of the mapping, \
             as ANTs turns them"
        )
    };
    notices.add(defect, detail);
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_registration::transform::{Kind, LinearXfm};

    fn rotation(angles: [f64; 3]) -> Xfm<f64, 3> {
        let mut l = LinearXfm::<f64, 3>::new(Kind::Euler3D { zyx: false });
        l.set_parameters(&[angles[0], angles[1], angles[2], 0.0, 0.0, 0.0])
            .unwrap();
        Xfm::Linear(l)
    }

    fn matrix(x: &Xfm<f64, 3>) -> Matrix<f64, 3> {
        let Xfm::Linear(l) = x else { panic!() };
        l.matrix
    }

    /// Two rotations in a chain turn a vector and a tensor as the one rotation they make
    /// together does (the order of the mapping); ANTs' order does not.
    #[test]
    fn a_chain_turns_as_its_collapsed_transform() {
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let space = Space::<3>::new([1, 1, 1], [0; 3], [1.0; 3], [0.0; 3], identity).unwrap();
        // Queue order: the last acts first on a point, so the chain maps x to A·(B·x).
        let queue = [rotation([0.3, -0.2, 0.5]), rotation([-0.4, 0.6, 0.1])];
        let mut both = LinearXfm::<f64, 3>::new(Kind::Affine);
        both.set_matrix(mat_mat(&matrix(&queue[0]), &matrix(&queue[1])));
        let collapsed = [Xfm::Linear(both)];
        let floor = IndexFloor::itk();
        let run = |queue: &[Xfm<f64, 3>], ants_order: bool| {
            let chain = Reorientation {
                space: &space,
                queue,
                ants_order,
            };
            let mut v = vec![1.0, -2.0, 0.5];
            let n = reorient_vectors(&mut v, &chain, true, &floor);
            let mut t = vec![3.0, 0.2, -0.1, 1.0, 0.3, 0.5];
            let k = reorient_tensors(&mut t, &chain, &floor);
            (v, t, n, k)
        };
        let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12);
        let one = run(&collapsed, false);
        let right = run(&queue, false);
        let ants = run(&queue, true);
        assert!(close(&one.0, &right.0) && close(&one.1, &right.1));
        assert!(!close(&one.0, &ants.0) && !close(&one.1, &ants.1));
        assert_eq!((one.2, one.3, right.2, right.3), (0, 0, 1, 1));
    }

    #[test]
    fn logarithm_and_exponential_are_inverse() {
        let t = [0.0011, 0.0002, -0.0001, 0.0007, 0.00005, 0.0004];
        let mut d = t.to_vec();
        log_tensors(&mut d);
        assert!(d[0] < -6.0);
        exp_tensors(&mut d);
        for (a, b) in d.iter().zip(t) {
            assert!((a - b).abs() < 1e-15, "{a} {b}");
        }
        // The background stays 0 in both domains; with a diffusivity it is that times I.
        let mut z = vec![0.0f32; 6];
        exp_tensors(&mut z);
        assert_eq!(z, vec![0.0; 6]);
        set_background(&mut z, 0.5);
        assert_eq!(z, vec![0.5, 0.0, 0.0, 0.5, 0.0, 0.5]);
    }

    /// The principal direction follows the Jacobian; the eigenvalues stay.
    #[test]
    fn the_principal_direction_is_preserved() {
        let t = [5.0, 0.0, 0.0, 2.0, 0.0, 1.0];
        let shear = [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let y = preserve_principal_direction(&t, &shear);
        // e1 = x goes to (1, 1, 0)/√2: 5·½ + 2·½ on the diagonal, (5 − 2)/2 beside it.
        for (a, b) in y.iter().zip([3.5, 1.5, 0.0, 3.5, 0.0, 1.0]) {
            assert!((a - b).abs() < 1e-14, "{y:?}");
        }
    }
}
