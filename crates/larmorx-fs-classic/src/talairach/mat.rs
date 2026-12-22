// SPDX-License-Identifier: Apache-2.0
//! 4 x 4 affine matrices (row-major, `f64`) and the registration's frame (spec §4.2).

/// A 4 x 4 matrix whose last row is `0 0 0 1`.
pub type Affine = [[f64; 4]; 4];

/// The identity.
pub const IDENTITY: Affine = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `a · b`.
pub fn mul(a: &Affine, b: &Affine) -> Affine {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j];
        }
    }
    m
}

/// The determinant of the 3 x 3 part.
pub fn det(m: &Affine) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// The inverse, or `None` when the 3 x 3 part is singular (or not finite).
pub fn inverse(m: &Affine) -> Option<Affine> {
    let d = det(m);
    if !d.is_finite() || d == 0.0 {
        return None;
    }
    let mut r = IDENTITY;
    for i in 0..3 {
        for j in 0..3 {
            let (a, b) = ((j + 1) % 3, (j + 2) % 3);
            let (c, e) = ((i + 1) % 3, (i + 2) % 3);
            r[i][j] = (m[a][c] * m[b][e] - m[a][e] * m[b][c]) / d;
        }
    }
    for i in 0..3 {
        r[i][3] = -(r[i][0] * m[0][3] + r[i][1] * m[1][3] + r[i][2] * m[2][3]);
    }
    Some(r)
}

/// The registration's frame of a grid of `dims` voxels of `mm` mm: `x = F v` for the voxel index
/// `v` (spec §4.2: the grid's middle voxel near the origin, the first two axes reversed).
pub fn frame(dims: [usize; 3], mm: [f64; 3]) -> Affine {
    let half = |a: usize| (dims[a] / 2) as f64;
    let mut f = IDENTITY;
    f[0][0] = -mm[0];
    f[0][3] = mm[0] * half(0);
    f[1][1] = -mm[1];
    f[1][3] = mm[1] * half(1);
    f[2][2] = mm[2];
    f[2][3] = mm[2] * (1.0 - dims[2].div_ceil(2) as f64);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inverse_undoes_the_matrix() {
        let m = [
            [0.9, 0.1, -0.2, 11.0],
            [0.05, 0.73, -0.3, 78.0],
            [-0.04, 0.32, 0.85, -23.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let p = mul(&m, &inverse(&m).unwrap());
        for i in 0..4 {
            for j in 0..4 {
                assert!((p[i][j] - IDENTITY[i][j]).abs() < 1e-13);
            }
        }
        assert!(inverse(&[[0.0; 4]; 4]).is_none());
    }

    #[test]
    fn frames_as_observed() {
        // spec §4.2: 256^3 at 1 mm, and the odd sizes of the probe's `frame` command
        let f = frame([256; 3], [1.0; 3]);
        assert_eq!([f[0][3], f[1][3], f[2][3]], [128.0, 128.0, -127.0]);
        let f = frame([175, 241, 257], [1.0; 3]);
        assert_eq!([f[0][3], f[1][3], f[2][3]], [87.0, 120.0, -128.0]);
        let f = frame([127, 129, 131], [2.0; 3]);
        assert_eq!([f[0][3], f[1][3], f[2][3]], [126.0, 128.0, -130.0]);
    }
}
