// SPDX-License-Identifier: Apache-2.0
//! The small matrices of the registration (`specs/freesurfer-robust.md` §4): products and inverses of
//! 4 x 4 transforms, the polar decomposition, the distances between two transforms, the principal
//! square root.

use larmorx_core::cplx::{C64, csqrt, cxx_div, cxx_mul};
use larmorx_core::defects::{FS_968, FS_969, FS_970};
use larmorx_core::lapack_zgees::{Zgees, xerbla_line, zgees_vn};
use larmorx_core::math::acos;
use larmorx_core::vnl_fixed::{determinant, inverse4};
use larmorx_core::vnl_matrix::{
    VnlCMatrix, VnlMatrix, matlab_print_long, matlab_print_long_complex,
};
use larmorx_core::vnl_svd::{suspicious_svdc, vnl_svd_full};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::{Process, Stop};

use crate::text::doubles;

/// A transform between voxels, row by row.
pub type M4 = [[f64; 4]; 4];

pub const IDENTITY: M4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Where the official build's VNL and FreeSurfer's own file lay: their messages name them.
const VNL: &str = "/home/rd521/4.13.2_ubuntu20/itk/4.13.2/src/ITK/";
const SOURCE: &str = "/home/rd521/space_freesurfer/build/docker_ubuntu22/trunk/rd521-8.2.0/mri_robust_register/MyMatrix.cpp";

/// `A B` of VNL's fixed matrices: each sum starts with its first product.
pub fn fixed(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let first = a[i][0] * b[0][j];
            (1..4).fold(first, |sum, k| sum + a[i][k] * b[k][j])
        })
    })
}

/// `A B` of VNL's other matrices: each sum starts from 0.
pub fn product(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| (0..4).fold(0.0, |sum, k| sum + a[i][k] * b[k][j]))
    })
}

pub fn inverse(m: &M4) -> M4 {
    inverse4(m)
}

/// The product of a transform and a point, each sum from its first product.
pub fn applied(m: &M4, v: &[f64; 4]) -> [f64; 4] {
    m.map(|r| (1..4).fold(r[0] * v[0], |sum, k| sum + r[k] * v[k]))
}

pub fn to_vnl(m: &M4) -> VnlMatrix {
    VnlMatrix::from_4x4(m)
}

/// A 4 x 4 matrix of VNL's.
pub fn of_vnl(m: &VnlMatrix) -> M4 {
    m.to_4x4().unwrap_or(IDENTITY)
}

/// FreeSurfer's matrix of single precision.
pub fn to_matrix(m: &M4) -> Matrix {
    let mut to = Matrix::zeros(4, 4, MATRIX_REAL);
    for (r, row) in (1..).zip(m) {
        for (c, v) in (1..).zip(row) {
            to.set(r, c, *v as f32);
        }
    }
    to
}

pub fn of_matrix(m: &Matrix) -> M4 {
    std::array::from_fn(|r| std::array::from_fn(|c| f64::from(m.at(r as i32 + 1, c as i32 + 1))))
}

/// The upper left 3 x 3 block.
pub fn block(m: &M4) -> VnlMatrix {
    let mut to = VnlMatrix::zeros(3, 3);
    for r in 0..3 {
        for c in 0..3 {
            *to.at_mut(r, c) = m[r][c];
        }
    }
    to
}

/// A transform in VNL's long format, with the empty line after it.
pub fn long(m: &M4, name: &str) -> String {
    matlab_print_long(&to_vnl(m), name) + "\n"
}

/// A number as C++ prints it.
pub fn short(v: f64) -> String {
    String::from_utf8_lossy(&doubles("%g", &[v])).into_owned()
}

pub fn say(p: &mut Process, what: &str) {
    p.put_out(format!("{what}\n").as_bytes());
}

pub fn complain(p: &mut Process, what: &str) {
    p.put_err(format!("{what}\n").as_bytes());
}

/// A message on standard error and the end of the program, exit status 1.
pub fn end(p: &mut Process, what: &str) -> Stop {
    complain(p, what);
    Stop::Exit(1)
}

/// VNL's decomposition `U W V^T`.
struct Svd {
    u: VnlMatrix,
    w: Vec<f64>,
    v: VnlMatrix,
    converged: bool,
}

/// VNL's decomposition with its warning; where it never returns, the end of the program.
fn svd(p: &mut Process, m: &VnlMatrix) -> Result<Svd, Stop> {
    let (rows, cols) = (m.rows, m.cols);
    let s = vnl_svd_full(&m.data, rows, cols);
    if s.never_returns() {
        let what = "MyMatrix: VNL's singular value decomposition never returns on this matrix (an infinite or NaN entry)";
        return Err(end(p, what));
    }
    if s.info != 0 {
        let text = suspicious_svdc(&m.data, rows, cols, s.info);
        let text = text.replace("Modules/ThirdParty", &format!("{VNL}Modules/ThirdParty"));
        p.put_err(text.as_bytes());
    }
    // (column by column)
    let of = |data: &[f64], rows: usize, cols: usize| {
        let mut to = VnlMatrix::zeros(rows, cols);
        for i in 0..rows {
            for j in 0..cols {
                *to.at_mut(i, j) = data[i + rows * j];
            }
        }
        to
    };
    let magnitude = |&w: &f64| if w.abs() <= 0.0 { 0.0 } else { w.abs() };
    Ok(Svd {
        u: of(&s.u, rows, cols),
        w: s.w.iter().map(magnitude).collect(),
        v: of(&s.v, cols, cols),
        converged: s.info == 0,
    })
}

/// `PolarDecomposition(A)`: the rotation `R` and the symmetric `S` of `A = R S`.
pub fn polar(p: &mut Process, a: &VnlMatrix) -> Result<(VnlMatrix, VnlMatrix), Stop> {
    let s = svd(p, a)?;
    if !s.converged {
        let what = "MyMatrix PolarDecomposition ERROR: SVD not possible?";
        return Err(end(p, what));
    }
    let turned = s.v.transpose();
    Ok((s.u.mul(&turned), s.v.scale_columns(&s.w).mul(&turned)))
}

/// `Polar2Decomposition(A)`: the rotation, the shear and the scales of `A = R S D`.
pub fn polar2(p: &mut Process, a: &VnlMatrix) -> Result<(VnlMatrix, VnlMatrix, Vec<f64>), Stop> {
    let (r, mut s) = polar(p, a)?;
    let mut scales = vec![0.0; s.cols];
    for (c, scale) in scales.iter_mut().enumerate() {
        *scale = s.at(c, c);
        for i in 0..s.rows {
            *s.at_mut(i, c) /= *scale;
        }
    }
    Ok((r, s, scales))
}

/// `AffineTransDistSq(a, b, r)`: the mean squared distance of two transforms over a ball.
pub fn affine_distance_squared(a: &M4, b: &M4, radius: f64) -> f64 {
    let mut d = [0, 1, 2, 3].map(|i| [0, 1, 2, 3].map(|j| a[i][j] - b[i][j]));
    let mut moved = 0.0;
    for i in 0..3 {
        moved += d[i][3] * d[i][3];
        d[i][3] = 0.0;
        d[3][i] = 0.0;
    }
    d[3][3] = 0.0;
    let across = [0, 1, 2, 3].map(|i| [0, 1, 2, 3].map(|j| d[j][i]));
    let square = product(&across, &d);
    let trace = 0.0 + square[0][0] + square[1][1] + square[2][2];
    0.2 * radius * radius * trace + moved
}

/// `RigidTransDistSq(a, b)`: the squared distance of two rigid transforms.
pub fn rigid_distance_squared(p: &mut Process, a: &M4, b: Option<&M4>) -> Result<f64, Stop> {
    let d = match b {
        None => *a,
        Some(b) => {
            let s = svd(p, &to_vnl(a))?;
            if !s.converged {
                p.note(
                    &FS_968,
                    if p.mode().reproduce() {
                        "FreeSurfer's number"
                    } else {
                        "the end of the program"
                    },
                );
                if p.mode().fix() {
                    let what = "MyMatrix: no inverse of a matrix whose singular value decomposition did not converge (an infinite or NaN entry)";
                    return Err(end(p, what));
                }
            }
            let mut by = VnlMatrix::zeros(4, 4);
            for (i, w) in s.w.iter().enumerate() {
                *by.at_mut(i, i) = if *w == 0.0 { 0.0 } else { 1.0 / w };
            }
            let back = s.v.mul(&by).mul(&s.u.transpose());
            product(b, &of_vnl(&back))
        }
    };
    let moved = (0..3).fold(0.0, |t, i| t + d[i][3] * d[i][3]);
    let turned = rotation_size(p, &d);
    Ok(turned * turned + moved)
}

/// `RotMatrixLogNorm(m)`: how far a rotation turns.
fn rotation_size(p: &mut Process, m: &M4) -> f64 {
    let all: Vec<f64> = m.iter().flatten().copied().collect();
    let det = determinant(&all, 4);
    if (det - 1.0).abs() > 0.001 {
        complain(p, &format!("There is streching! det: {}", short(det)));
    }
    let mut t = 0.5 * ((0.0 + m[0][0] + m[1][1] + m[2][2]) - 1.0);
    if t > 1.0 {
        t = 1.0;
    }
    if t < -1.0 {
        t = -1.0;
    }
    std::f64::consts::SQRT_2 * acos(t)
}

fn is_diagonal(m: &VnlMatrix, eps: f64) -> bool {
    let mut sum = 0.0;
    for i in 1..m.rows {
        for j in (0..i).rev() {
            sum += m.at(i, j) * m.at(i, j);
            sum += m.at(j, i) * m.at(j, i);
        }
    }
    sum < eps
}

/// `SchurComplex(A)`: `(U, T)` of `A = U T U^H`.
pub fn schur(p: &mut Process, a: &VnlMatrix) -> Result<(VnlCMatrix, VnlCMatrix), Stop> {
    let n = a.rows;
    let reproduce = p.mode().reproduce();
    if n == 0 {
        let detail = if reproduce {
            "LAPACK's line and status 0"
        } else {
            "an error"
        };
        p.note(&FS_970, detail);
        if reproduce {
            p.put_out(xerbla_line("ZGEES", 6).as_bytes());
            return Err(Stop::Exit(0));
        }
        let what = "MyMatrix::SchurComplex: an empty matrix (FreeSurfer ends here with status 0 after LAPACK's message)";
        return Err(end(p, what));
    }
    if a.data.iter().any(|v| !v.is_finite()) {
        let detail = if reproduce {
            "FreeSurfer's result"
        } else {
            "an error"
        };
        p.note(&FS_969, detail);
        if !reproduce {
            let what = "MyMatrix::SchurComplex: the matrix has an infinite or NaN element (FreeSurfer goes on with LAPACK's failed or NaN result)";
            return Err(end(p, what));
        }
    }
    // (column by column)
    let mut t = vec![C64::ZERO; n * n];
    for i in 0..n {
        for j in 0..n {
            t[i + n * j] = C64::real(a.at(i, j));
        }
    }
    let mut w = vec![C64::ZERO; n];
    let mut u = vec![C64::ZERO; n * n];
    match zgees_vn(n, &mut t, &mut w, &mut u) {
        Zgees::Done(0) => {}
        Zgees::Done(info) => {
            let mut text = format!("{SOURCE}: info = {info}, something went wrong:\n{SOURCE}: ");
            let count = n as i32;
            text += &if info < 0 {
                format!(
                    "(internal error) the {}th argument had an illegal value",
                    -info
                )
            } else if info <= count {
                format!(
                    "the QR iteration failed, but the last {} eigenvalues may be correct",
                    count - info
                )
            } else if info == count + 1 {
                "EV could not be reordered (ill conditioned)".into()
            } else if info == count + 2 {
                "roundoff error -- maybe due to poor scaling".into()
            } else {
                "unknown error".into()
            };
            complain(p, &text);
        }
        Zgees::Xerbla(name, at) => {
            p.put_out(xerbla_line(name, at).as_bytes());
            return Err(Stop::Exit(0));
        }
        Zgees::NotPorted(_) => {
            let what = "MyMatrix::SchurComplex: LAPACK's ZLAQR0 (ZHSEQR's second attempt where ZLAHQR does not converge) is not ported yet";
            return Err(end(p, what));
        }
    }
    let rows = |of: &[C64]| {
        let mut to = VnlCMatrix::zeros(n, n);
        for i in 0..n {
            for j in 0..n {
                *to.at_mut(i, j) = of[i + n * j];
            }
        }
        to
    };
    Ok((rows(&u), rows(&t)))
}

fn one_norm_of(m: &VnlMatrix) -> f64 {
    m.operator_one_norm()
}

/// `MatrixSqrt(A)`: the principal square root.
pub fn root(p: &mut Process, a: &VnlMatrix) -> Result<VnlMatrix, Stop> {
    const SMALL: f64 = 1e-14;
    let n = a.rows;
    let (u, t) = schur(p, a)?;
    let turned = u.conjugate_transpose();
    let s = if is_diagonal(&t.real(), SMALL) && is_diagonal(&t.imag(), SMALL) {
        let r: Vec<C64> = (0..n).map(|i| csqrt(t.at(i, i))).collect();
        u.scale_columns(&r).mul(&turned)
    } else {
        let mut r = VnlCMatrix::zeros(n, n);
        for j in 0..n {
            *r.at_mut(j, j) = csqrt(t.at(j, j));
            for i in (0..j).rev() {
                let sum =
                    (i + 1..j).fold(C64::ZERO, |sum, k| sum.add(cxx_mul(r.at(i, k), r.at(k, j))));
                *r.at_mut(i, j) = cxx_div(t.at(i, j).sub(sum), r.at(i, i).add(r.at(j, j)));
            }
        }
        u.mul(&r).mul(&turned)
    };
    let imaginary = one_norm_of(&s.imag());
    let m = s.real();
    let square = m.mul(&m).sub(a);
    if imaginary > 10.0 * n as f64 * f64::EPSILON * s.operator_one_norm() {
        let whole = u.mul(&t).mul(&turned).real().sub(a).fro_norm();
        let text = [
            "MyMatrix::MatrixSqrt Internal Error: ".to_string(),
            format!(" Result too imaginary to ignore! ( {} )", short(imaginary)),
            " Debug Info: ".to_string(),
            matlab_print_long(a, "A"),
            matlab_print_long_complex(&t, "T"),
            matlab_print_long_complex(&u, "U"),
            format!(" fro( real(U * T * U^*) - A) = {}\n", short(whole)),
            matlab_print_long_complex(&s, "Asqrt"),
            format!(
                " fro( real(sqrt(A)) ^2 - A)  = {}\n",
                short(square.fro_norm())
            ),
        ];
        return Err(end(p, &text.join("\n")));
    }
    let off = square.fro_norm();
    if off > 1e-10 {
        let text = [
            "MyMatrix::MatrixSqrt Internal Error: ".to_string(),
            "  Result not close enough to square root!".to_string(),
            format!("  Frobenius norm of difference: {}", short(off)),
            matlab_print_long(a, "A"),
            matlab_print_long(&m, "Asqrt"),
            matlab_print_long(&square, "Diff"),
        ];
        return Err(end(p, &text.join("\n")));
    }
    Ok(m)
}

/// [`root`] of a transform.
pub fn half(p: &mut Process, m: &M4) -> Result<M4, Stop> {
    Ok(of_vnl(&root(p, &to_vnl(m))?))
}
