// SPDX-License-Identifier: Apache-2.0
//! The 4 x 4 matrices of the search: products and inverses in double precision, a kept transform in
//! single precision (as the file and FreeSurfer hold it, spec §3.5).

use super::cli::Rows;

/// A 4 x 4 matrix in double precision, row by row.
pub type Mat = [[f64; 4]; 4];

pub const IDENTITY: Mat = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `a b`.
pub fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut m = [[0.0; 4]; 4];
    for (r, row) in m.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c] + a[r][3] * b[3][c];
        }
    }
    m
}

/// The matrix in double precision.
pub fn wide(a: &Rows) -> Mat {
    a.map(|r| r.map(f64::from))
}

/// The matrix in single precision.
pub fn narrow(a: &Mat) -> Rows {
    a.map(|r| r.map(|v| v as f32))
}

/// The inverse of an affine map (the last row taken as `0 0 0 1`), `None` when it has none.
pub fn inverse(a: &Mat) -> Option<Mat> {
    let c = |i: usize, j: usize| {
        let (r, s) = ((i + 1) % 3, (i + 2) % 3);
        let (u, v) = ((j + 1) % 3, (j + 2) % 3);
        a[r][u] * a[s][v] - a[r][v] * a[s][u]
    };
    let det = a[0][0] * c(0, 0) + a[0][1] * c(0, 1) + a[0][2] * c(0, 2);
    if !det.is_finite() || det == 0.0 {
        return None;
    }
    let mut m = IDENTITY;
    for (i, row) in m.iter_mut().take(3).enumerate() {
        for (j, v) in row.iter_mut().take(3).enumerate() {
            *v = c(j, i) / det;
        }
        row[3] = -(row[0] * a[0][3] + row[1] * a[1][3] + row[2] * a[2][3]);
    }
    Some(m)
}

/// `a b^-1` (the options `-l a b`, §3.4); a `b` without an inverse counts as the identity.
pub fn times_inverse(a: &Rows, b: &Rows) -> Rows {
    let b = inverse(&wide(b)).unwrap_or(IDENTITY);
    narrow(&mul(&wide(a), &b))
}

/// The translation by `t`.
pub fn translation(t: [f64; 3]) -> Mat {
    let mut m = IDENTITY;
    for (row, v) in m.iter_mut().zip(t) {
        row[3] = v;
    }
    m
}

/// The products in single precision, each element a sum from 0 in the order of the inner index
/// (`specs/freesurfer-maths.md` §8.1): the transforms a search keeps are made with them, so that
/// they are FreeSurfer's own (its transforms' fifteen digits: observed).
pub mod single {
    use super::super::cli::Rows;

    pub const IDENTITY: Rows = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    /// `a b`.
    pub fn mul(a: &Rows, b: &Rows) -> Rows {
        let mut m = [[0f32; 4]; 4];
        for (r, row) in m.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                for k in 0..4 {
                    *v += a[r][k] * b[k][c];
                }
            }
        }
        m
    }

    /// Where `m` puts the point `p`.
    #[inline(always)]
    pub fn place(m: &Rows, p: [f32; 3]) -> [f32; 3] {
        [0, 1, 2].map(|a| m[a][0] * p[0] + m[a][1] * p[1] + m[a][2] * p[2] + m[a][3])
    }

    /// The translation by `t`.
    pub fn translation(t: [f64; 3]) -> Rows {
        let mut m = IDENTITY;
        for (row, v) in m.iter_mut().zip(t) {
            row[3] = v as f32;
        }
        m
    }

    /// `m` made about the point `o`: `T(o) (m T(-o))`.
    pub fn about(o: [f64; 3], m: &Rows) -> Rows {
        mul(&translation(o), &mul(m, &translation(o.map(|v| -v))))
    }

    /// The scales `s` on the diagonal.
    pub fn scales(s: [f64; 3]) -> Rows {
        let mut m = IDENTITY;
        for (k, v) in s.into_iter().enumerate() {
            m[k][k] = v as f32;
        }
        m
    }

    /// `R_z(c) (R_y(b) R_x(a))` (§4.6's three rotations).
    pub fn rotation([a, b, c]: [f64; 3]) -> Rows {
        use larmorx_core::math::{cosf, sinf};
        let math = |v: f64| (cosf(v as f32), sinf(v as f32));
        let mut x = IDENTITY;
        let (co, si) = math(a);
        (x[1][1], x[1][2], x[2][1], x[2][2]) = (co, si, -si, co);
        let mut y = IDENTITY;
        let (co, si) = math(b);
        (y[0][0], y[0][2], y[2][0], y[2][2]) = (co, -si, si, co);
        let mut z = IDENTITY;
        let (co, si) = math(c);
        (z[0][0], z[0][1], z[1][0], z[1][1]) = (co, si, -si, co);
        mul(&z, &mul(&y, &x))
    }

    /// VNL's closed-form inverse (`specs/freesurfer-maths.md` §8.8); none for a determinant of 0 or
    /// an element that is not finite.
    pub fn inverse(m: &Rows) -> Option<Rows> {
        let a = m.as_flattened();
        if larmorx_core::vnl_fixed::determinant::<f32>(a, 4) == 0.0 {
            return None;
        }
        let v = larmorx_core::vnl_fixed::inverse::<f32>(a, 4);
        let mut out = IDENTITY;
        out.as_flattened_mut().copy_from_slice(&v);
        v.iter().all(|x| x.is_finite()).then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_affine_map_times_its_inverse_is_the_identity() {
        let m = mul(
            &translation([3.0, -7.5, 11.0]),
            &wide(&single::mul(
                &single::about([10.0, 20.0, 30.0], &single::rotation([0.2, -0.3, 0.4])),
                &single::scales([1.1, 0.9, 1.3]),
            )),
        );
        let i = mul(&m, &inverse(&m).unwrap());
        for (r, row) in i.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                assert!((v - IDENTITY[r][c]).abs() < 1e-12, "{r} {c} {v}");
            }
        }
        assert!(inverse(&wide(&single::scales([1.0, 0.0, 1.0]))).is_none());
    }

    #[test]
    fn a_rotation_leaves_its_centre() {
        let m = wide(&single::about(
            [10.0, 20.0, 30.0],
            &single::rotation([0.2, -0.3, 0.4]),
        ));
        for (r, o) in [10.0, 20.0, 30.0].into_iter().enumerate() {
            let v = m[r][0] * 10.0 + m[r][1] * 20.0 + m[r][2] * 30.0 + m[r][3];
            assert!((v - o).abs() < 1e-5);
        }
    }
}
