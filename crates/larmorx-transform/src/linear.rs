// SPDX-License-Identifier: Apache-2.0
//! ITK's linear transforms (the `MatrixOffsetTransformBase` family).
//!
//! Every type maps a point as `y = M·x + offset`, with `offset = t + c − M·c` for the
//! translation `t` and centre of rotation `c`. Only the way `M` is built from the parameters
//! differs. Ported from ITK v5.4.5 (`Modules/Core/Transform`, `Modules/Core/Common/itkVersor`).

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::linalg::Mat3;
use larmorx_core::{ItkReal, Precision, math};

use crate::TransformError;

/// The kinds of linear transform larmorx reads, by their ITK class names (without the
/// `_double_3_3`/`_float_3_3` suffix).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinearKind {
    /// `AffineTransform`, `MatrixOffsetTransformBase`, `Rigid3DTransform`,
    /// `ScalableAffineTransform`, `FixedCenterOfRotationAffineTransform`: 9 matrix entries
    /// (row-major) and 3 translations.
    Affine,
    /// `CenteredAffineTransform`: 9 matrix entries, the centre, 3 translations.
    CenteredAffine,
    /// `CenteredEuler3DTransform`: 3 angles, the centre, 3 translations.
    CenteredEuler3D,
    /// `ComposeScaleSkewVersor3DTransform`: versor, 3 translations, 3 scales and 3 skews; the
    /// rotation times the scales times the skews.
    ComposeScaleSkewVersor3D,
    /// `VersorTransform`: a versor.
    Versor,
    /// `ScaleLogarithmicTransform`: the logarithms of 3 scales about the centre.
    ScaleLogarithmic,
    /// `Euler3DTransform`: angles about x, y, z (radians) and 3 translations.
    Euler3D,
    /// `VersorRigid3DTransform`: versor (vector part of a unit quaternion) and 3 translations.
    VersorRigid3D,
    /// `Similarity3DTransform`: versor, 3 translations and an isotropic scale.
    Similarity3D,
    /// `QuaternionRigidTransform`: a quaternion (x, y, z, w; not normalised) and 3
    /// translations.
    QuaternionRigid,
    /// `ScaleVersor3DTransform`: versor, 3 translations and 3 scales.
    ScaleVersor3D,
    /// `ScaleSkewVersor3DTransform`: versor, 3 translations, 3 scales and 6 skews.
    ScaleSkewVersor3D,
    /// `ScaleTransform`: 3 scales about the centre (its fixed parameters).
    Scale,
    /// `TranslationTransform`: 3 translations.
    Translation,
    /// `IdentityTransform`: no parameters.
    Identity,
}

impl LinearKind {
    /// The kind of an ITK class name such as `AffineTransform_float_3_3`.
    pub fn from_itk_name(name: &str) -> Option<LinearKind> {
        let base = name.split('_').next().unwrap_or(name);
        Some(match base {
            "AffineTransform"
            | "MatrixOffsetTransformBase"
            | "Rigid3DTransform"
            | "ScalableAffineTransform"
            | "FixedCenterOfRotationAffineTransform" => LinearKind::Affine,
            "CenteredAffineTransform" => LinearKind::CenteredAffine,
            "CenteredEuler3DTransform" => LinearKind::CenteredEuler3D,
            "ComposeScaleSkewVersor3DTransform" => LinearKind::ComposeScaleSkewVersor3D,
            "VersorTransform" => LinearKind::Versor,
            "ScaleLogarithmicTransform" => LinearKind::ScaleLogarithmic,
            "Euler3DTransform" => LinearKind::Euler3D,
            "VersorRigid3DTransform" => LinearKind::VersorRigid3D,
            "Similarity3DTransform" => LinearKind::Similarity3D,
            "QuaternionRigidTransform" => LinearKind::QuaternionRigid,
            "ScaleVersor3DTransform" => LinearKind::ScaleVersor3D,
            "ScaleSkewVersor3DTransform" => LinearKind::ScaleSkewVersor3D,
            "ScaleTransform" => LinearKind::Scale,
            "TranslationTransform" => LinearKind::Translation,
            "IdentityTransform" => LinearKind::Identity,
            _ => return None,
        })
    }

    fn n_parameters(self) -> usize {
        match self {
            LinearKind::Affine | LinearKind::ComposeScaleSkewVersor3D => 12,
            LinearKind::CenteredAffine => 15,
            LinearKind::CenteredEuler3D => 9,
            LinearKind::Euler3D | LinearKind::VersorRigid3D => 6,
            LinearKind::Similarity3D | LinearKind::QuaternionRigid => 7,
            LinearKind::ScaleVersor3D => 9,
            LinearKind::ScaleSkewVersor3D => 15,
            LinearKind::Translation
            | LinearKind::Scale
            | LinearKind::ScaleLogarithmic
            | LinearKind::Versor => 3,
            LinearKind::Identity => 0,
        }
    }
}

/// `std::exp` of `R`, correctly rounded.
pub(crate) fn exp<R: ItkReal>(x: R) -> R {
    match R::PRECISION {
        Precision::Double => R::from_f64(math::exp(x.to_f64())),
        Precision::Float => R::from_f64(f64::from(math::expf(x.to_f64() as f32))),
    }
}

/// `std::log` of `R`, correctly rounded.
pub(crate) fn log<R: ItkReal>(x: R) -> R {
    match R::PRECISION {
        Precision::Double => R::from_f64(math::log(x.to_f64())),
        Precision::Float => R::from_f64(f64::from(math::logf(x.to_f64() as f32))),
    }
}

/// `Euler3DTransform::ComputeMatrix`: `Rz·Rx·Ry`, or `Rz·Ry·Rx` with `zyx`.
pub(crate) fn euler_matrix<R: ItkReal>(a: [R; 3], zyx: bool) -> [[R; 3]; 3] {
    let (zero, one) = (R::ZERO, R::ONE);
    // std::cos and std::sin of R.
    let (cx, sx) = (a[0].cos(), a[0].sin());
    let (cy, sy) = (a[1].cos(), a[1].sin());
    let (cz, sz) = (a[2].cos(), a[2].sin());
    let rx = [[one, zero, zero], [zero, cx, -sx], [zero, sx, cx]];
    let ry = [[cy, zero, sy], [zero, one, zero], [-sy, zero, cy]];
    let rz = [[cz, -sz, zero], [sz, cz, zero], [zero, zero, one]];
    if zyx {
        mul3(&mul3(&rz, &ry), &rx)
    } else {
        mul3(&mul3(&rz, &rx), &ry)
    }
}

/// A linear (affine) transform in ITK's representation, mapping LPS points.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearTransform {
    /// The ITK class name it was read as (kept for writing it back).
    pub itk_name: String,
    pub kind: LinearKind,
    pub parameters: Vec<f64>,
    pub fixed_parameters: Vec<f64>,
    pub matrix: Mat3,
    pub offset: [f64; 3],
}

/// A transform of ITK's matrix-offset family instantiated with the computation type `R`
/// (`MatrixOffsetTransformBase<R, 3, 3>` and its subclasses): `y = M·x + offset`, every
/// operation in `R`. `R = f64` is ANTs' default; `R = f32` is `antsApplyTransforms --float 1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatrixOffset<R> {
    pub matrix: [[R; 3]; 3],
    pub offset: [R; 3],
    /// `TranslationTransform`: it maps `x + offset`, with no matrix product, and inverts to
    /// `−offset`.
    pub translation_only: bool,
    /// `ScaleTransform`'s centre: it maps `(x − c)·s + c` axis by axis (its own
    /// `TransformPoint`, not `M·x + offset`), `s` the matrix's diagonal.
    pub scale_about: Option<[R; 3]>,
}

/// The matrix of a versor (`Versor<R>::GetMatrix`): each product of two components in `R`,
/// kept as double (`RealType`), the entries computed in double and stored as `R`.
fn versor_matrix<R: ItkReal>(x: R, y: R, z: R, w: R) -> [[R; 3]; 3] {
    let d = |a: R, b: R| (a * b).to_f64();
    let (xx, yy, zz) = (d(x, x), d(y, y), d(z, z));
    let (xy, xz, xw) = (d(x, y), d(x, z), d(x, w));
    let (yz, yw, zw) = (d(y, z), d(y, w), d(z, w));
    let r = R::from_f64;
    [
        [
            r(1.0 - 2.0 * (yy + zz)),
            r(2.0 * (xy - zw)),
            r(2.0 * (xz + yw)),
        ],
        [
            r(2.0 * (xy + zw)),
            r(1.0 - 2.0 * (xx + zz)),
            r(2.0 * (yz - xw)),
        ],
        [
            r(2.0 * (xz - yw)),
            r(2.0 * (yz + xw)),
            r(1.0 - 2.0 * (xx + yy)),
        ],
    ]
}

/// A versor's `(x, y, z, w)`.
type VersorParts<R> = (R, R, R, R);

/// The versor of ITK's versor-based transforms from the axis parameters `p` and their norm
/// (computed by the caller as its class does): the axis scaled down slightly when the norm
/// reaches 1 (`axis / (norm + ε·norm)`, a double division stored as `R`), then
/// `Versor<R>::Set(axis)`: `sin = |axis|` (summed and rooted in double, stored as `R`) and
/// `w = √(1 − sin²)` (in double, stored as `R`).
///
/// In float the scaled axis, rounded to float, can again be longer than 1, and ITK throws
/// ("Trying to initialize a Versor with a vector whose magnitude is greater than 1"; defect
/// ITK-10). With [`UpstreamDefects::Reproduce`] that is the error here too; with
/// [`UpstreamDefects::Fix`] the versor is computed as ITK computes it in double, then stored as
/// `R` (the second value says whether that happened).
pub(crate) fn versor<R: ItkReal>(
    p: [R; 3],
    norm: f64,
    mode: UpstreamDefects,
) -> Result<(VersorParts<R>, bool), TransformError> {
    const EPSILON: f64 = 1e-10;
    let mut v = p;
    if norm >= 1.0 - EPSILON {
        v = v.map(|c| R::from_f64(c.to_f64() / (norm + EPSILON * norm)));
    }
    let mut squared = 0.0f64;
    for c in v {
        squared += c.to_f64() * c.to_f64();
    }
    let sin = R::from_f64(squared.sqrt());
    if sin.to_f64() > 1.0 {
        if R::PRECISION == Precision::Double {
            return Err(TransformError::Invalid(
                "versor with magnitude greater than 1".into(),
            ));
        }
        if mode.reproduce() {
            return Err(TransformError::Invalid(
                "versor with magnitude greater than 1 in single precision, as ITK fails to load \
                 it (ITK-10; corrected, larmorx loads it)"
                    .into(),
            ));
        }
        let pd = p.map(|c| c.to_f64());
        let nd = (pd[0] * pd[0] + pd[1] * pd[1] + pd[2] * pd[2]).sqrt();
        let ((x, y, z, w), _) = versor::<f64>(pd, nd, UpstreamDefects::Reproduce)?;
        return Ok((
            (
                R::from_f64(x),
                R::from_f64(y),
                R::from_f64(z),
                R::from_f64(w),
            ),
            true,
        ));
    }
    // `std::sqrt(1.0 - sinangle2 * sinangle2)` with `sinangle2` a `ValueType`: the square in
    // R (in float for a float versor; differential random testing, 2026-10-25: larmorx squared
    // in double, and a float VersorRigid3D, Similarity3D or Scale(Skew)Versor3D transform could
    // map points an ulp away from ANTs' `--float 1`).
    let cos = R::from_f64((1.0 - (sin * sin).to_f64()).sqrt());
    Ok(((v[0], v[1], v[2], cos), false))
}

/// `vnl_matrix_fixed` product `a · b` in `R`: each entry starts from the first product.
pub(crate) fn mul3<R: ItkReal>(a: &[[R; 3]; 3], b: &[[R; 3]; 3]) -> [[R; 3]; 3] {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let mut acc = a[i][0] * b[0][j];
            for k in 1..3 {
                acc = acc + a[i][k] * b[k][j];
            }
            acc
        })
    })
}

impl<R: ItkReal> MatrixOffset<R> {
    /// The transform ITK builds from a class's parameters and fixed parameters, as
    /// `TransformFileReaderTemplate<R>` reads it: `parameters` are cast to `R`
    /// (`static_cast`), the fixed parameters stay double until the centre is stored as `R`
    /// (`SetFixedParameters`), and the matrix and offset are computed in `R` by the class's
    /// `SetParameters`, `ComputeMatrix` and `ComputeOffset`. The caller has checked the number
    /// of parameters.
    pub fn from_itk(
        kind: LinearKind,
        parameters: &[f64],
        fixed_parameters: &[f64],
    ) -> Result<Self, TransformError> {
        Self::from_itk_mode(
            kind,
            parameters,
            fixed_parameters,
            UpstreamDefects::Reproduce,
        )
        .map(|(m, _)| m)
    }

    /// [`MatrixOffset::from_itk`] with ITK-10 corrected ([`UpstreamDefects::Fix`]) or
    /// reproduced; the second value says whether the correction changed the transform.
    pub fn from_itk_mode(
        kind: LinearKind,
        parameters: &[f64],
        fixed_parameters: &[f64],
        mode: UpstreamDefects,
    ) -> Result<(Self, bool), TransformError> {
        let mut corrected = false;
        let p: Vec<R> = parameters.iter().map(|&v| R::from_f64(v)).collect();
        let (zero, one) = (R::ZERO, R::ONE);
        let identity = [[one, zero, zero], [zero, one, zero], [zero, zero, one]];
        let center: [R; 3] = match kind {
            LinearKind::Translation | LinearKind::Identity => [zero; 3],
            // Their centre is among the parameters.
            LinearKind::CenteredAffine => [p[9], p[10], p[11]],
            LinearKind::CenteredEuler3D => [p[3], p[4], p[5]],
            _ if fixed_parameters.len() >= 3 => {
                std::array::from_fn(|i| R::from_f64(fixed_parameters[i]))
            }
            _ => [zero; 3],
        };
        let (matrix, translation): ([[R; 3]; 3], [R; 3]) = match kind {
            LinearKind::Affine => (
                [[p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], p[8]]],
                [p[9], p[10], p[11]],
            ),
            LinearKind::Euler3D | LinearKind::CenteredEuler3D => {
                // The fourth fixed parameter (ComputeZYX) counts only when there are exactly
                // four (Euler3DTransform::SetFixedParameters).
                let zyx = fixed_parameters.len() == 4 && fixed_parameters[3] != 0.0;
                let t = if kind == LinearKind::Euler3D { 3 } else { 6 };
                (
                    euler_matrix([p[0], p[1], p[2]], zyx),
                    [p[t], p[t + 1], p[t + 2]],
                )
            }
            LinearKind::CenteredAffine => (
                [[p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], p[8]]],
                [p[12], p[13], p[14]],
            ),
            LinearKind::Versor => {
                // VersorTransform::SetParameters: Versor::Set of the vector as given (longer than
                // 1, ITK throws).
                let ((x, y, z, w), c) = versor([p[0], p[1], p[2]], 0.0, mode)?;
                corrected |= c;
                (versor_matrix(x, y, z, w), [zero; 3])
            }
            LinearKind::ComposeScaleSkewVersor3D => {
                // The versor as Similarity3D's; ComputeMatrix: R·(S·K).
                let mut norm = (p[0] * p[0]).to_f64();
                norm += (p[1] * p[1]).to_f64();
                norm += (p[2] * p[2]).to_f64();
                if norm > 0.0 {
                    norm = norm.sqrt();
                }
                let ((x, y, z, w), c) = versor([p[0], p[1], p[2]], norm, mode)?;
                corrected |= c;
                let scale = [[p[6], zero, zero], [zero, p[7], zero], [zero, zero, p[8]]];
                let skew = [[one, p[9], p[10]], [zero, one, p[11]], [zero, zero, one]];
                (
                    mul3(&versor_matrix(x, y, z, w), &mul3(&scale, &skew)),
                    [p[3], p[4], p[5]],
                )
            }
            LinearKind::VersorRigid3D => {
                // VersorRigid3DTransform::SetParameters: the norm of the parameters, summed
                // and rooted in R.
                let norm = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().to_f64();
                let ((x, y, z, w), c) = versor([p[0], p[1], p[2]], norm, mode)?;
                corrected |= c;
                (versor_matrix(x, y, z, w), [p[3], p[4], p[5]])
            }
            LinearKind::Similarity3D => {
                // Similarity3DTransform::SetParameters: the squares summed in double.
                let mut norm = (p[0] * p[0]).to_f64();
                norm += (p[1] * p[1]).to_f64();
                norm += (p[2] * p[2]).to_f64();
                if norm > 0.0 {
                    norm = norm.sqrt();
                }
                let ((x, y, z, w), c) = versor([p[0], p[1], p[2]], norm, mode)?;
                corrected |= c;
                let r = versor_matrix(x, y, z, w);
                (r.map(|row| row.map(|v| v * p[6])), [p[3], p[4], p[5]])
            }
            LinearKind::QuaternionRigid => {
                // QuaternionRigidTransform::ComputeMatrix: vnl_quaternion's
                // rotation_matrix_transpose of the conjugate (x, y, z negated), in R, the
                // quaternion as stored (never normalised).
                let (x, y, z, r) = (-p[0], -p[1], -p[2], p[3]);
                let (x2, xy, rx) = (x * x, x * y, r * x);
                let (y2, yz, ry) = (y * y, y * z, r * y);
                let (z2, zx, rz) = (z * z, z * x, r * z);
                let r2 = r * r;
                let two = R::from_f64(2.0);
                (
                    [
                        [r2 + x2 - y2 - z2, two * (xy + rz), two * (zx - ry)],
                        [two * (xy - rz), r2 - x2 + y2 - z2, two * (yz + rx)],
                        [two * (zx + ry), two * (yz - rx), r2 - x2 - y2 + z2],
                    ],
                    [p[4], p[5], p[6]],
                )
            }
            LinearKind::ScaleVersor3D | LinearKind::ScaleSkewVersor3D => {
                // Scale(Skew)Versor3DTransform::SetParameters: the versor as Similarity3D's
                // (the squares summed in double), then ComputeMatrix: the versor's matrix with
                // `scale - 1.0` added to the diagonal (in double, stored as R) and, with skews,
                // the skews added off the diagonal (in R).
                let mut norm = (p[0] * p[0]).to_f64();
                norm += (p[1] * p[1]).to_f64();
                norm += (p[2] * p[2]).to_f64();
                if norm > 0.0 {
                    norm = norm.sqrt();
                }
                let ((x, y, z, w), c) = versor([p[0], p[1], p[2]], norm, mode)?;
                corrected |= c;
                let mut m = versor_matrix(x, y, z, w);
                for i in 0..3 {
                    m[i][i] = R::from_f64(m[i][i].to_f64() + (p[6 + i].to_f64() - 1.0));
                }
                if kind == LinearKind::ScaleSkewVersor3D {
                    m[0][1] = m[0][1] + p[9];
                    m[0][2] = m[0][2] + p[10];
                    m[1][0] = m[1][0] + p[11];
                    m[1][2] = m[1][2] + p[12];
                    m[2][0] = m[2][0] + p[13];
                    m[2][1] = m[2][1] + p[14];
                }
                (m, [p[3], p[4], p[5]])
            }
            // ScaleTransform::ComputeMatrix: the identity with the scales on the diagonal.
            // ScaleLogarithmicTransform: the scales are the exponentials of the parameters.
            LinearKind::Scale | LinearKind::ScaleLogarithmic => {
                let s: [R; 3] = std::array::from_fn(|i| {
                    if kind == LinearKind::Scale {
                        p[i]
                    } else {
                        exp(p[i])
                    }
                });
                (
                    [[s[0], zero, zero], [zero, s[1], zero], [zero, zero, s[2]]],
                    [zero; 3],
                )
            }
            LinearKind::Translation => (identity, [p[0], p[1], p[2]]),
            LinearKind::Identity => (identity, [zero; 3]),
        };
        // ComputeOffset subtracts the terms of M·c one at a time.
        let offset = std::array::from_fn(|i| {
            let mut o = translation[i] + center[i];
            for (&m, &c) in matrix[i].iter().zip(&center) {
                o = o - m * c;
            }
            o
        });
        Ok((
            MatrixOffset {
                matrix,
                offset,
                translation_only: kind == LinearKind::Translation,
                scale_about: matches!(kind, LinearKind::Scale | LinearKind::ScaleLogarithmic)
                    .then_some(center),
            },
            corrected,
        ))
    }

    /// Maps a point (`TransformPoint`): each row of `M·x` summed from 0 in `R`, then
    /// `+ offset`; a translation adds its offset only.
    #[inline]
    pub fn transform_point(&self, p: [R; 3]) -> [R; 3] {
        if self.translation_only {
            return std::array::from_fn(|i| p[i] + self.offset[i]);
        }
        if let Some(c) = self.scale_about {
            return std::array::from_fn(|i| (p[i] - c[i]) * self.matrix[i][i] + c[i]);
        }
        let m = &self.matrix;
        std::array::from_fn(|i| {
            let mut sum = R::ZERO;
            for (&mij, &pj) in m[i].iter().zip(&p) {
                sum = sum + mij * pj;
            }
            sum + self.offset[i]
        })
    }

    /// The inverse (`GetInverseTransform`): for the matrix-offset classes a
    /// `MatrixOffsetTransformBase` with `M⁻¹` (`itk::Matrix<R>::GetInverse`) and offset
    /// `−(M⁻¹·offset)`; for a translation `−offset`. `None` where ITK finds the matrix
    /// singular.
    pub fn inverse(&self) -> Option<Self> {
        if self.translation_only {
            return Some(MatrixOffset {
                matrix: self.matrix,
                offset: self.offset.map(|o| -o),
                translation_only: true,
                scale_about: None,
            });
        }
        if let Some(c) = self.scale_about {
            // ScaleTransform::GetInverse: a ScaleTransform of the same centre with the scales
            // 1/s (in R), then ComputeMatrix and ComputeOffset.
            let (zero, one) = (R::ZERO, R::ONE);
            let s: [R; 3] = std::array::from_fn(|i| one / self.matrix[i][i]);
            let matrix = [[s[0], zero, zero], [zero, s[1], zero], [zero, zero, s[2]]];
            let offset = std::array::from_fn(|i| {
                let mut o = zero + c[i];
                for (&m, &cj) in matrix[i].iter().zip(&c) {
                    o = o - m * cj;
                }
                o
            });
            return Some(MatrixOffset {
                matrix,
                offset,
                translation_only: false,
                scale_about: Some(c),
            });
        }
        let inv = R::itk_inverse3(&self.matrix)?;
        let offset = std::array::from_fn(|i| {
            let mut sum = R::ZERO;
            for (&m, &o) in inv[i].iter().zip(&self.offset) {
                sum = sum + m * o;
            }
            -sum
        });
        Some(MatrixOffset {
            matrix: inv,
            offset,
            translation_only: false,
            scale_about: None,
        })
    }
}

impl LinearTransform {
    /// A transform from an ITK class name, parameters and fixed parameters (the centre).
    pub fn from_itk(
        itk_name: &str,
        parameters: &[f64],
        fixed_parameters: &[f64],
    ) -> Result<Self, TransformError> {
        // ITK's names end with the input and output dimensions (`_3_3`). A transform of another
        // dimension inside a 3-D composite is cast blindly by ITK (ITK-17); larmorx refuses it.
        let mut dims = itk_name.rsplit('_').take(2);
        if let (Some(out), Some(input)) = (dims.next(), dims.next())
            && out.parse::<u32>().is_ok()
            && (out != "3" || input != "3")
        {
            return Err(TransformError::Invalid(format!(
                "{itk_name}: a transform of dimension {input}→{out}; 3-D transforms are read"
            )));
        }
        if itk_name.starts_with("AzimuthElevationToCartesianTransform") {
            // ITK-125: ITK reads twelve affine parameters it never uses.
            return Err(TransformError::Invalid(format!(
                "{itk_name}: a file does not hold the geometry of this transform (ITK maps through \
                 a default one, ITK-125)"
            )));
        }
        let kind = LinearKind::from_itk_name(itk_name)
            .ok_or_else(|| TransformError::Unsupported(itk_name.to_owned()))?;
        if parameters.len() != kind.n_parameters() {
            return Err(TransformError::Invalid(format!(
                "{itk_name} needs {} parameters, got {}",
                kind.n_parameters(),
                parameters.len()
            )));
        }
        if !matches!(kind, LinearKind::Translation | LinearKind::Identity)
            && !fixed_parameters.is_empty()
            && fixed_parameters.len() < 3
        {
            return Err(TransformError::Invalid(format!(
                "{itk_name} needs 3 fixed parameters (the centre)"
            )));
        }
        let m = MatrixOffset::<f64>::from_itk(kind, parameters, fixed_parameters)?;
        Ok(LinearTransform {
            itk_name: itk_name.to_owned(),
            kind,
            parameters: parameters.to_vec(),
            fixed_parameters: fixed_parameters.to_vec(),
            matrix: m.matrix,
            offset: m.offset,
        })
    }

    /// An affine transform `y = matrix·x + offset` (LPS), stored as ITK's
    /// `AffineTransform_double_3_3` with centre 0.
    pub fn from_matrix(matrix: Mat3, offset: [f64; 3]) -> Self {
        let mut parameters: Vec<f64> = matrix.iter().flatten().copied().collect();
        parameters.extend_from_slice(&offset);
        LinearTransform {
            itk_name: "AffineTransform_double_3_3".into(),
            kind: LinearKind::Affine,
            parameters,
            fixed_parameters: vec![0.0; 3],
            matrix,
            offset,
        }
    }

    /// The identity ANTs puts in a chain for `-t identity` (and for no `-t` at all): a
    /// `MatrixOffsetTransformBase` after `SetIdentity()` (`GetCompositeTransformFromParserOption`).
    pub fn identity_matrix_offset() -> Self {
        let matrix = larmorx_core::linalg::IDENTITY3;
        let mut parameters: Vec<f64> = matrix.iter().flatten().copied().collect();
        parameters.extend_from_slice(&[0.0; 3]);
        LinearTransform {
            itk_name: "MatrixOffsetTransformBase_double_3_3".into(),
            kind: LinearKind::Affine,
            parameters,
            fixed_parameters: vec![0.0; 3],
            matrix,
            offset: [0.0; 3],
        }
    }

    /// This transform in double precision: its own matrix and offset.
    fn as_f64(&self) -> MatrixOffset<f64> {
        MatrixOffset {
            matrix: self.matrix,
            offset: self.offset,
            translation_only: self.kind == LinearKind::Translation,
            scale_about: matches!(self.kind, LinearKind::Scale | LinearKind::ScaleLogarithmic)
                .then(|| {
                    std::array::from_fn(|i| self.fixed_parameters.get(i).copied().unwrap_or(0.0))
                }),
        }
    }

    /// This transform instantiated with the computation type `R`, from its stored parameters,
    /// as ITK reads a transform file into the reader's precision. For `R = f64` it is this
    /// transform's own matrix and offset.
    pub fn with_precision<R: ItkReal>(&self) -> Result<MatrixOffset<R>, TransformError> {
        MatrixOffset::<R>::from_itk(self.kind, &self.parameters, &self.fixed_parameters)
    }

    /// [`LinearTransform::with_precision`] with ITK-10 corrected or reproduced
    /// ([`MatrixOffset::from_itk_mode`]).
    pub fn with_precision_mode<R: ItkReal>(
        &self,
        mode: UpstreamDefects,
    ) -> Result<(MatrixOffset<R>, bool), TransformError> {
        MatrixOffset::<R>::from_itk_mode(self.kind, &self.parameters, &self.fixed_parameters, mode)
    }

    /// Maps a point: `M·x + offset` (ITK's `MatrixOffsetTransformBase::TransformPoint`), or
    /// `x + offset` for a translation.
    pub fn transform_point(&self, p: [f64; 3]) -> [f64; 3] {
        self.as_f64().transform_point(p)
    }

    /// What `GetInverse` does to this transform's `inverse` after inverting the matrix: a
    /// `CenteredEuler3DTransform` takes its angles from the matrix and the matrix from its angles
    /// again (`ComputeMatrixParameters`), the offset kept; the other classes nothing.
    pub fn finish_inverse<R: ItkReal>(&self, mut inverse: MatrixOffset<R>) -> MatrixOffset<R> {
        if self.kind == LinearKind::CenteredEuler3D {
            let zyx = self.fixed_parameters.len() == 4 && self.fixed_parameters[3] != 0.0;
            inverse.matrix =
                euler_matrix(crate::itk_object::euler_angles(&inverse.matrix, zyx), zyx);
        }
        inverse
    }

    /// The inverse transform (ITK's `GetInverseTransform`): `M⁻¹`, offset `−M⁻¹·offset`; a
    /// translation's inverse is the translation by `−offset`.
    pub fn inverse(&self) -> Result<LinearTransform, TransformError> {
        if self.kind == LinearKind::Identity {
            return Ok(self.clone());
        }
        let inv = self
            .as_f64()
            .inverse()
            .ok_or_else(|| TransformError::Invalid("singular linear transform".into()))?;
        let inv = self.finish_inverse(inv);
        if self.kind == LinearKind::Translation {
            return Ok(LinearTransform {
                itk_name: self.itk_name.clone(),
                kind: LinearKind::Translation,
                parameters: inv.offset.to_vec(),
                fixed_parameters: self.fixed_parameters.clone(),
                matrix: inv.matrix,
                offset: inv.offset,
            });
        }
        Ok(LinearTransform::from_matrix(inv.matrix, inv.offset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
    }

    #[test]
    fn affine_with_center() {
        // 90° about z with centre (1, 0, 0) and translation (0, 0, 5).
        let t = LinearTransform::from_itk(
            "AffineTransform_float_3_3",
            &[0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 5.0],
            &[1.0, 0.0, 0.0],
        )
        .unwrap();
        assert!(close(
            t.transform_point([1.0, 0.0, 0.0]),
            [1.0, 0.0, 5.0],
            1e-15
        ));
        assert!(close(
            t.transform_point([2.0, 0.0, 0.0]),
            [1.0, 1.0, 5.0],
            1e-15
        ));
        let inv = t.inverse().unwrap();
        assert!(close(
            inv.transform_point(t.transform_point([3.0, -2.0, 7.0])),
            [3.0, -2.0, 7.0],
            1e-12
        ));
    }

    /// `Versor<float>::Set`: the cosine from the sine squared in float (`itk-transforms:trial3:85`,
    /// where the square in double moved the versor's w by an ulp).
    #[test]
    fn a_float_versor_squares_its_sine_in_float() {
        let p = [-0.1490712f32, 0.2981424, 0.298142];
        let norm = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() as f64;
        let ((_, _, _, w), _) = versor(p, norm, UpstreamDefects::Fix).unwrap();
        let squared: f64 = p.iter().map(|&c| f64::from(c) * f64::from(c)).sum();
        let sin = squared.sqrt() as f32;
        assert_eq!(w, (1.0 - f64::from(sin * sin)).sqrt() as f32);
        assert_ne!(w, (1.0 - f64::from(sin) * f64::from(sin)).sqrt() as f32);
    }

    /// The quaternion and scaled-versor classes antsApplyTransforms read but could not evaluate
    /// (differential random testing, 2026-10-25, `itk-transforms:20261025:282`): a unit
    /// quaternion is the versor's rotation; scales of 1 and skews of 0 add nothing.
    #[test]
    fn quaternion_and_scaled_versors() {
        let s = (0.2f64).sin();
        let c = (0.2f64).cos();
        let centre = [1.0, -2.0, 0.5];
        let versor = LinearTransform::from_itk(
            "VersorRigid3DTransform_double_3_3",
            &[0.0, 0.0, s, 1.0, 2.0, 3.0],
            &centre,
        )
        .unwrap();
        let quaternion = LinearTransform::from_itk(
            "QuaternionRigidTransform_double_3_3",
            &[0.0, 0.0, s, c, 1.0, 2.0, 3.0],
            &centre,
        )
        .unwrap();
        let scaled = LinearTransform::from_itk(
            "ScaleVersor3DTransform_double_3_3",
            &[0.0, 0.0, s, 1.0, 2.0, 3.0, 1.0, 1.0, 1.0],
            &centre,
        )
        .unwrap();
        let skewed = LinearTransform::from_itk(
            "ScaleSkewVersor3DTransform_double_3_3",
            &[
                0.0, 0.0, s, 1.0, 2.0, 3.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            ],
            &centre,
        )
        .unwrap();
        for p in [[0.0, 0.0, 0.0], [3.0, -1.0, 2.5]] {
            let v = versor.transform_point(p);
            assert!(close(quaternion.transform_point(p), v, 1e-12), "{p:?}");
            assert_eq!(scaled.transform_point(p), v);
            assert_eq!(skewed.transform_point(p), v);
        }
        // Scales and skews: x scaled by 2 about the centre, y sheared by x.
        let t = LinearTransform::from_itk(
            "ScaleSkewVersor3DTransform_float_3_3",
            &[
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 1.0, 1.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0,
            ],
            &[0.0; 3],
        )
        .unwrap();
        assert!(close(
            t.transform_point([1.0, 1.0, 1.0]),
            [2.0, 1.5, 1.0],
            1e-6
        ));
        // ScaleTransform maps (p − c)·s + c itself, and inverts to the scales 1/s.
        let scale = LinearTransform::from_itk(
            "ScaleTransform_double_3_3",
            &[1.2, 0.8, 1.0],
            &[0.5, -1.5, 2.0],
        )
        .unwrap();
        let p = [0.3, 0.7, -0.1];
        let expected: [f64; 3] = std::array::from_fn(|i| {
            let (s, c) = ([1.2, 0.8, 1.0][i], [0.5, -1.5, 2.0][i]);
            (p[i] - c) * s + c
        });
        assert_eq!(scale.transform_point(p), expected);
        let m = scale.with_precision::<f64>().unwrap();
        assert_eq!(m.transform_point(p), expected);
        let back = m.inverse().unwrap().transform_point(expected);
        assert!(close(back, p, 1e-15), "{back:?}");
    }

    #[test]
    fn rotation_parameterisations_agree() {
        // A rotation of 0.4 rad about z, as Euler angles and as a versor.
        let e = LinearTransform::from_itk(
            "Euler3DTransform_double_3_3",
            &[0.0, 0.0, 0.4, 1.0, 2.0, 3.0],
            &[0.0; 3],
        )
        .unwrap();
        let s = (0.2f64).sin();
        let v = LinearTransform::from_itk(
            "VersorRigid3DTransform_double_3_3",
            &[0.0, 0.0, s, 1.0, 2.0, 3.0],
            &[0.0; 3],
        )
        .unwrap();
        let p = [3.0, -1.0, 2.0];
        assert!(close(e.transform_point(p), v.transform_point(p), 1e-12));
        let sim = LinearTransform::from_itk(
            "Similarity3DTransform_double_3_3",
            &[0.0, 0.0, s, 1.0, 2.0, 3.0, 2.0],
            &[0.0; 3],
        )
        .unwrap();
        let q = sim.transform_point(p);
        assert!(close(
            q,
            std::array::from_fn(
                |i| 2.0 * (v.transform_point(p)[i] - [1.0, 2.0, 3.0][i]) + [1.0, 2.0, 3.0][i]
            ),
            1e-12
        ));
        // ZYX order differs from the default ZXY when rotating about two axes.
        let zxy = LinearTransform::from_itk(
            "Euler3DTransform_double_3_3",
            &[0.3, 0.2, 0.0, 0.0, 0.0, 0.0],
            &[0.0; 3],
        )
        .unwrap();
        let zyx = LinearTransform::from_itk(
            "Euler3DTransform_double_3_3",
            &[0.3, 0.2, 0.0, 0.0, 0.0, 0.0],
            &[0.0, 0.0, 0.0, 1.0],
        )
        .unwrap();
        assert!(!close(zxy.transform_point(p), zyx.transform_point(p), 1e-6));
    }

    #[test]
    fn errors() {
        assert!(matches!(
            LinearTransform::from_itk("BSplineTransform_double_3_3", &[], &[]),
            Err(TransformError::Unsupported(_))
        ));
        assert!(
            LinearTransform::from_itk("AffineTransform_double_3_3", &[1.0; 3], &[0.0; 3]).is_err()
        );
        assert!(
            LinearTransform::from_itk("TranslationTransform_double_3_3", &[1.0, 2.0, 3.0], &[])
                .is_ok()
        );
    }
    /// The double-precision code before the precision became a type parameter (2026-10-11),
    /// kept to prove that `MatrixOffset::<f64>` computes the same bits.
    mod legacy {
        use larmorx_core::linalg::{self, Mat3};
        use larmorx_core::math;

        fn versor_matrix(x: f64, y: f64, z: f64, w: f64) -> Mat3 {
            let (xx, yy, zz) = (x * x, y * y, z * z);
            let (xy, xz, xw) = (x * y, x * z, x * w);
            let (yz, yw, zw) = (y * z, y * w, z * w);
            [
                [1.0 - 2.0 * (yy + zz), 2.0 * (xy - zw), 2.0 * (xz + yw)],
                [2.0 * (xy + zw), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - xw)],
                [2.0 * (xz - yw), 2.0 * (yz + xw), 1.0 - 2.0 * (xx + yy)],
            ]
        }

        fn versor(p: &[f64]) -> (f64, f64, f64, f64) {
            let mut v = [p[0], p[1], p[2]];
            let norm = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            const EPSILON: f64 = 1e-10;
            if norm >= 1.0 - EPSILON {
                v = v.map(|c| c / (norm + EPSILON * norm));
            }
            let sin2 = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            (v[0], v[1], v[2], (1.0 - sin2 * sin2).sqrt())
        }

        /// `(matrix, offset, inverse matrix, inverse offset)` as the old `from_itk` and
        /// `inverse` computed them.
        pub fn matrix_offset(
            kind: &str,
            p: &[f64],
            c: [f64; 3],
            zyx: bool,
        ) -> (Mat3, [f64; 3], Mat3, [f64; 3]) {
            let (matrix, translation): (Mat3, [f64; 3]) = match kind {
                "affine" => (
                    [[p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], p[8]]],
                    [p[9], p[10], p[11]],
                ),
                "euler" => {
                    let (cx, sx) = (math::cos(p[0]), math::sin(p[0]));
                    let (cy, sy) = (math::cos(p[1]), math::sin(p[1]));
                    let (cz, sz) = (math::cos(p[2]), math::sin(p[2]));
                    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
                    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
                    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
                    let m = if zyx {
                        linalg::mul3(&linalg::mul3(&rz, &ry), &rx)
                    } else {
                        linalg::mul3(&linalg::mul3(&rz, &rx), &ry)
                    };
                    (m, [p[3], p[4], p[5]])
                }
                "versor" => {
                    let (x, y, z, w) = versor(p);
                    (versor_matrix(x, y, z, w), [p[3], p[4], p[5]])
                }
                _ => {
                    let (x, y, z, w) = versor(p);
                    let r = versor_matrix(x, y, z, w);
                    (r.map(|row| row.map(|v| v * p[6])), [p[3], p[4], p[5]])
                }
            };
            let offset: [f64; 3] = std::array::from_fn(|i| {
                let mut o = translation[i] + c[i];
                for (m, c) in matrix[i].iter().zip(c) {
                    o -= m * c;
                }
                o
            });
            let inv = linalg::inverse3_itk(&matrix).unwrap();
            let inv_offset: [f64; 3] = std::array::from_fn(|i| {
                -(inv[i][0] * offset[0] + inv[i][1] * offset[1] + inv[i][2] * offset[2])
            });
            (matrix, offset, inv, inv_offset)
        }
    }

    /// `MatrixOffset::<f64>` gives the bits of the double-precision code it replaced, for every
    /// class, centred, with and without ZYX, and their inverses.
    #[test]
    fn the_generic_double_path_equals_the_old_code() {
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        for _ in 0..2000 {
            let c = [next() * 50.0, next() * 50.0, next() * 50.0];
            let fixed = [c[0], c[1], c[2]];
            for (kind, name, n) in [
                ("affine", "AffineTransform_double_3_3", 12),
                ("euler", "Euler3DTransform_double_3_3", 6),
                ("versor", "VersorRigid3DTransform_double_3_3", 6),
                ("similarity", "Similarity3DTransform_double_3_3", 7),
            ] {
                let mut p: Vec<f64> = (0..n).map(|_| next()).collect();
                if kind == "affine" {
                    for d in 0..3 {
                        p[4 * d] += 1.0;
                    }
                }
                if kind == "similarity" {
                    p[6] = 1.0 + 0.2 * p[6];
                }
                let t0 = if kind == "affine" { 9 } else { 3 };
                for t in p.iter_mut().skip(t0).take(3) {
                    *t *= 20.0;
                }
                for zyx in [false, true] {
                    if zyx && kind != "euler" {
                        continue;
                    }
                    let f: Vec<f64> = if zyx {
                        vec![c[0], c[1], c[2], 1.0]
                    } else {
                        fixed.to_vec()
                    };
                    let old = legacy::matrix_offset(kind, &p, c, zyx);
                    let new = LinearTransform::from_itk(name, &p, &f).unwrap();
                    assert_eq!(new.matrix, old.0, "{kind} matrix");
                    assert_eq!(new.offset, old.1, "{kind} offset");
                    let inv = new.inverse().unwrap();
                    assert_eq!(inv.matrix, old.2, "{kind} inverse");
                    assert_eq!(inv.offset, old.3, "{kind} inverse offset");
                    // The float instantiation is close to it, except for versors whose axis
                    // reaches norm 1: there w = √(1 − sin²) is ill-conditioned, and in float
                    // the scaled axis can even round back above 1, which ITK rejects.
                    let axis_norm = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                    let versor_kind = kind == "versor" || kind == "similarity";
                    if versor_kind && axis_norm > 0.9 {
                        continue;
                    }
                    if let Ok(single) = new.with_precision::<f32>() {
                        for (row, exact) in single.matrix.iter().zip(&new.matrix) {
                            for (&a, &b) in row.iter().zip(exact) {
                                assert!((f64::from(a) - b).abs() <= 1e-6 * b.abs().max(1.0));
                            }
                        }
                    }
                }
            }
        }
    }
}
