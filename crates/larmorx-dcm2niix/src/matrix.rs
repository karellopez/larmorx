// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! NIfTI's small matrices as dcm2niix computes with them (`nifti1_io_core.cpp`: R. W. Cox's
//! public-domain NIfTI functions with Chris Rorden's additions under the same terms).
//!
//! The original divides some numbers in the x87's `long double`; so does this ([`F80`]), or a last
//! bit would differ now and then.

use larmorx_core::x87::F80;

pub(crate) type Mat33 = [[f32; 3]; 3];
pub(crate) type Mat44 = [[f32; 4]; 4];

/// `1.0l / x` kept as a double.
fn inverse_of(x: f64) -> f64 {
    (F80::ONE / F80::from_f64(x)).to_f64()
}

/// `0.25l * x / y` kept as a double.
fn quarter(x: f64, y: f64) -> f64 {
    (F80::from_f64(0.25) * F80::from_f64(x) / F80::from_f64(y)).to_f64()
}

pub(crate) fn cross(u: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    [
        u[1] * v[2] - v[1] * u[2],
        -u[0] * v[2] + v[0] * u[2],
        u[0] * v[1] - v[0] * u[1],
    ]
}

/// Whether two numbers differ by no more than `FLT_EPSILON`.
pub(crate) fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= f32::EPSILON
}

/// Whether two numbers differ by no more than 0.0001 (GE's directions vary within a series).
pub(crate) fn nearly(a: f32, b: f32) -> bool {
    f64::from((a - b).abs()) <= 0.0001
}

pub(crate) fn dot(u: [f32; 3], v: [f32; 3]) -> f32 {
    u[0] * v[0] + v[1] * u[1] + v[2] * u[2]
}

pub(crate) fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// A vector of length 1, or the vector itself where it has none.
pub(crate) fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = length(v);
    if length <= f32::EPSILON {
        return v;
    }
    v.map(|x| x / length)
}

/// A matrix times a point.
pub(crate) fn times_point(v: [f32; 4], m: &Mat44) -> [f32; 4] {
    m.map(|row| {
        let mut sum = 0.0;
        for (a, b) in row.iter().zip(v) {
            sum += a * b;
        }
        sum
    })
}

pub(crate) fn mul33(a: &Mat33, b: &Mat33) -> Mat33 {
    a.map(|r| [0, 1, 2].map(|j| r[0] * b[0][j] + r[1] * b[1][j] + r[2] * b[2][j]))
}

pub(crate) fn mul44(a: &Mat44, b: &Mat44) -> Mat44 {
    a.map(|r| {
        [0, 1, 2, 3].map(|j| r[0] * b[0][j] + r[1] * b[1][j] + r[2] * b[2][j] + r[3] * b[3][j])
    })
}

/// A rotation part and an origin.
pub(crate) fn with_origin(m: &Mat33, origin: [f32; 3]) -> Mat44 {
    let row = |i: usize| [m[i][0], m[i][1], m[i][2], origin[i]];
    [row(0), row(1), row(2), [0.0, 0.0, 0.0, 1.0]]
}

pub(crate) fn rotation_part(m: &Mat44) -> Mat33 {
    let row = |i: usize| [m[i][0], m[i][1], m[i][2]];
    [row(0), row(1), row(2)]
}

fn determinant64(m: &Mat33) -> f64 {
    let r = m.map(|row| row.map(f64::from));
    r[0][0] * r[1][1] * r[2][2] - r[0][0] * r[2][1] * r[1][2] - r[1][0] * r[0][1] * r[2][2]
        + r[1][0] * r[2][1] * r[0][2]
        + r[2][0] * r[0][1] * r[1][2]
        - r[2][0] * r[1][1] * r[0][2]
}

pub(crate) fn determinant(m: &Mat33) -> f32 {
    determinant64(m) as f32
}

pub(crate) fn inverse(m: &Mat33) -> Mat33 {
    let r = m.map(|row| row.map(f64::from));
    let mut d = determinant64(m);
    if d != 0.0 {
        d = inverse_of(d);
    }
    [
        [
            d * (r[1][1] * r[2][2] - r[2][1] * r[1][2]),
            d * (-r[0][1] * r[2][2] + r[2][1] * r[0][2]),
            d * (r[0][1] * r[1][2] - r[1][1] * r[0][2]),
        ],
        [
            d * (-r[1][0] * r[2][2] + r[2][0] * r[1][2]),
            d * (r[0][0] * r[2][2] - r[2][0] * r[0][2]),
            d * (-r[0][0] * r[1][2] + r[1][0] * r[0][2]),
        ],
        [
            d * (r[1][0] * r[2][1] - r[2][0] * r[1][1]),
            d * (-r[0][0] * r[2][1] + r[2][0] * r[0][1]),
            d * (r[0][0] * r[1][1] - r[1][0] * r[0][1]),
        ],
    ]
    .map(|row| row.map(|x| x as f32))
}

/// The sum of absolute values. FreeSurfer takes these functions from its own nifticlib, compiled as
/// C, where `fabs` of a `float` is a `double` and the sum with it; in C++ it stays a `float`.
fn sum_abs<const N: usize>(values: [f32; N], double: bool) -> f32 {
    if double {
        values.iter().map(|v| f64::from(v.abs())).sum::<f64>() as f32
    } else {
        values[1..].iter().fold(values[0].abs(), |s, v| s + v.abs())
    }
}

fn largest(r: [f32; 3]) -> f32 {
    let mut most = r[0];
    for v in &r[1..] {
        if most < *v {
            most = *v;
        }
    }
    most
}

fn row_norm(m: &Mat33, double: bool) -> f32 {
    largest(m.map(|r| sum_abs(r, double)))
}

fn column_norm(m: &Mat33, double: bool) -> f32 {
    largest([0, 1, 2].map(|j| sum_abs([m[0][j], m[1][j], m[2][j]], double)))
}

/// The orthogonal matrix nearest to `a` (N. J. Higham's iteration).
fn polar(a: &Mat33, double: bool) -> Mat33 {
    let mut x = *a;
    let mut gam = determinant(&x);
    while gam == 0.0 {
        gam = (0.00001 * (0.001 + f64::from(row_norm(&x, double)))) as f32;
        for (i, row) in x.iter_mut().enumerate() {
            row[i] += gam;
        }
        gam = determinant(&x);
    }
    let mut dif = 1f32;
    let mut k = 0;
    loop {
        let y = inverse(&x);
        let (gam, gmi) = if f64::from(dif) > 0.3 {
            let alp = (row_norm(&x, double) * column_norm(&x, double)).sqrt();
            let bet = (row_norm(&y, double) * column_norm(&y, double)).sqrt();
            let gam = (bet / alp).sqrt();
            (gam, 1.0 / gam)
        } else {
            (1.0, 1.0)
        };
        let mut z = x;
        let mut change = [0f32; 9];
        for i in 0..3 {
            for j in 0..3 {
                z[i][j] = (0.5 * f64::from(gam * x[i][j] + gmi * y[j][i])) as f32;
                change[i * 3 + j] = z[i][j] - x[i][j];
            }
        }
        dif = sum_abs(change, double);
        k += 1;
        if k > 100 || f64::from(dif) < 3e-6 {
            return z;
        }
        x = z;
    }
}

/// The quaternion (b, c, d) of a voxel-to-world matrix and the sign of its third axis.
pub(crate) fn quaternion(m: &Mat44, double: bool) -> ([f32; 3], f32) {
    let mut r = rotation_part(m).map(|row| row.map(f64::from));
    for j in 0..3 {
        let mut length = (r[0][j] * r[0][j] + r[1][j] * r[1][j] + r[2][j] * r[2][j]).sqrt();
        if length == 0.0 {
            for (i, row) in r.iter_mut().enumerate() {
                row[j] = f64::from(u8::from(i == j));
            }
            length = 1.0;
        }
        for row in &mut r {
            row[j] /= length;
        }
    }
    let nearest = polar(&r.map(|row| row.map(|v| v as f32)), double);
    let mut r = nearest.map(|row| row.map(f64::from));
    let sign = if determinant64(&nearest) > 0.0 {
        1.0
    } else {
        for row in &mut r {
            row[2] = -row[2];
        }
        -1.0
    };
    let mut a = (F80::from_f64(r[0][0] + r[1][1] + r[2][2]) + F80::ONE).to_f64();
    let (b, c, d);
    if a > 0.5 {
        a = 0.5 * a.sqrt();
        b = quarter(r[2][1] - r[1][2], a);
        c = quarter(r[0][2] - r[2][0], a);
        d = quarter(r[1][0] - r[0][1], a);
    } else {
        let x = 1.0 + r[0][0] - (r[1][1] + r[2][2]);
        let y = 1.0 + r[1][1] - (r[0][0] + r[2][2]);
        let z = 1.0 + r[2][2] - (r[0][0] + r[1][1]);
        let (mut p, mut q, mut s);
        if x > 1.0 {
            p = 0.5 * x.sqrt();
            q = quarter(r[0][1] + r[1][0], p);
            s = quarter(r[0][2] + r[2][0], p);
            a = quarter(r[2][1] - r[1][2], p);
        } else if y > 1.0 {
            q = 0.5 * y.sqrt();
            p = quarter(r[0][1] + r[1][0], q);
            s = quarter(r[1][2] + r[2][1], q);
            a = quarter(r[0][2] - r[2][0], q);
        } else {
            s = 0.5 * z.sqrt();
            p = quarter(r[0][2] + r[2][0], s);
            q = quarter(r[1][2] + r[2][1], s);
            a = quarter(r[1][0] - r[0][1], s);
        }
        if a < 0.0 {
            (p, q, s) = (-p, -q, -s);
        }
        (b, c, d) = (p, q, s);
    }
    ([b as f32, c as f32, d as f32], sign)
}

/// The voxel-to-world matrix a header's quaternion stands for (`nifti_quatern_to_mat44`).
pub(crate) fn from_quaternion(h: &crate::NiftiHeader) -> Mat44 {
    let [mut b, mut c, mut d] = [h.quatern_b, h.quatern_c, h.quatern_d].map(f64::from);
    let mut a = (F80::ONE - F80::from_f64(b * b + c * c + d * d)).to_f64();
    if a < 1e-7 {
        a = inverse_of((b * b + c * c + d * d).sqrt());
        (b, c, d) = (b * a, c * a, d * a);
        a = 0.0; // half a turn
    } else {
        a = a.sqrt();
    }
    let size = |v: f32| if v > 0.0 { f64::from(v) } else { 1.0 };
    let (x, y, mut z) = (size(h.pixdim[1]), size(h.pixdim[2]), size(h.pixdim[3]));
    if h.pixdim[0] < 0.0 {
        z = -z;
    }
    let twice =
        |v: f64, size: f64| (F80::from_f64(2.0) * F80::from_f64(v) * F80::from_f64(size)).to_f32();
    with_origin(
        &[
            [
                ((a * a + b * b - c * c - d * d) * x) as f32,
                twice(b * c - a * d, y),
                twice(b * d + a * c, z),
            ],
            [
                twice(b * c + a * d, x),
                ((a * a + c * c - b * b - d * d) * y) as f32,
                twice(c * d - a * b, z),
            ],
            [
                twice(b * d - a * c, x),
                twice(c * d + a * b, y),
                ((a * a + d * d - c * c - b * b) * z) as f32,
            ],
        ],
        [h.qoffset_x, h.qoffset_y, h.qoffset_z],
    )
}

/// The voxel-to-patient matrix of DICOM's directions (entries 1 to 6), position and voxel size
/// (entries 1 to 3).
pub(crate) fn from_dicom(orient: &[f32; 7], position: &[f32; 4], size: &[f32; 4]) -> Mat44 {
    let unit = |v: [f32; 3], otherwise: [f32; 3]| {
        let length = f64::from(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
        if length > 0.0 {
            let scale = inverse_of(length.sqrt()) as f32;
            v.map(|x| x * scale)
        } else {
            otherwise
        }
    };
    let row = unit([orient[1], orient[2], orient[3]], [1.0, 0.0, 0.0]);
    let col = unit([orient[4], orient[5], orient[6]], [0.0, 1.0, 0.0]);
    let slice = [
        row[1] * col[2] - row[2] * col[1],
        row[2] * col[0] - row[0] * col[2],
        row[0] * col[1] - row[1] * col[0],
    ];
    let mut q = [0, 1, 2].map(|i| [row[i], col[i], slice[i]]);
    if determinant(&q) < 0.0 {
        for r in &mut q {
            r[2] = -r[2];
        }
    }
    let scale = [
        [size[1], 0.0, 0.0],
        [0.0, size[2], 0.0],
        [0.0, 0.0, size[3]],
    ];
    with_origin(&mul33(&q, &scale), [position[1], position[2], position[3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quaternions() {
        let m = |d: [f32; 3]| {
            with_origin(
                &[[d[0], 0.0, 0.0], [0.0, d[1], 0.0], [0.0, 0.0, d[2]]],
                [0.0; 3],
            )
        };
        assert_eq!(quaternion(&m([2.0, 3.0, 4.0]), false), ([0.0; 3], 1.0));
        assert_eq!(
            quaternion(&m([-2.0, 3.0, 4.0]), false),
            ([0.0, 1.0, 0.0], -1.0)
        );
        // Directions of length 0 are patched.
        assert_eq!(quaternion(&m([0.0, 0.0, 0.0]), true), ([0.0; 3], 1.0));
    }

    #[test]
    fn a_plane_turned() {
        let m = from_dicom(
            &[0.0, 0.0, 2.0, 0.0, 0.0, 0.0, -1.0],
            &[f32::NAN, 1.0, 2.0, 3.0],
            &[0.0, 2.0, 3.0, 4.0],
        );
        assert_eq!(m[1], [2.0, 0.0, 0.0, 2.0]);
        assert_eq!(m[2], [0.0, -3.0, 0.0, 3.0]);
        assert_eq!(m[0], [0.0, 0.0, -4.0, 1.0]);
    }
}
