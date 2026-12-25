// SPDX-License-Identifier: Apache-2.0
//! The transformations a registration can look for (`specs/freesurfer-robust.md` §11, §12): their
//! parameters, the 4 x 4 matrix of them, Powell's first steps, and the rotations they are made of.

use larmorx_core::math::Libm;
use larmorx_core::vnl_matrix::VnlMatrix;
use larmorx_fs_core::{Process, Stop};

use super::matrices::{IDENTITY, M4, end};

/// A rotation as the unit quaternion `a + b i + c j + d k`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quaternion {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
}

impl Quaternion {
    /// The rotation by `angle` about an axis of any length.
    pub fn about(angle: f64, v: [f64; 3], m: &Libm) -> Quaternion {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if length < 0.000_001 {
            return Quaternion {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 0.0,
            };
        }
        let half = angle / 2.0;
        let s = m.sin(half);
        let [b, c, d] = v.map(|v| s * v / length);
        Quaternion {
            a: m.cos(half),
            b,
            c,
            d,
        }
    }

    /// The rotation about `v` by its length.
    pub fn of_vector(v: [f64; 3], m: &Libm) -> Quaternion {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        Quaternion::about(length, v, m)
    }

    /// The rotations about the third, the second and the first axis, one after the other.
    pub fn of_angles(z: f64, y: f64, x: f64, m: &Libm) -> Quaternion {
        let about = |angle, axis| Quaternion::about(angle, axis, m);
        let first = about(x, [1.0, 0.0, 0.0]).times(&about(y, [0.0, 1.0, 0.0]));
        first.times(&about(z, [0.0, 0.0, 1.0]))
    }

    /// The rotation of a matrix (its largest part first: the others are quotients by it).
    pub fn of_matrix(m: &[[f64; 3]; 3]) -> Quaternion {
        let trace = m[0][0] + m[1][1] + m[2][2];
        if trace > 0.0 {
            let s = 0.5 / (trace + 1.0).sqrt();
            return Quaternion {
                a: 0.25 / s,
                b: (m[2][1] - m[1][2]) * s,
                c: (m[0][2] - m[2][0]) * s,
                d: (m[1][0] - m[0][1]) * s,
            };
        }
        let mut i = 0;
        for k in 1..3 {
            if m[k][k] > m[i][i] {
                i = k;
            }
        }
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let s = 2.0 * (1.0 + m[i][i] - m[j][j] - m[k][k]).sqrt();
        let mut v = [0.0; 3];
        v[i] = 0.25 * s;
        v[j] = (m[i][j] + m[j][i]) / s;
        v[k] = (m[i][k] + m[k][i]) / s;
        let [b, c, d] = v;
        Quaternion {
            a: (m[k][j] - m[j][k]) / s,
            b,
            c,
            d,
        }
    }

    pub fn times(&self, r: &Quaternion) -> Quaternion {
        let q = self;
        Quaternion {
            a: q.a * r.a - q.b * r.b - q.c * r.c - q.d * r.d,
            b: q.a * r.b + q.b * r.a + q.c * r.d - q.d * r.c,
            c: q.a * r.c - q.b * r.d + q.c * r.a + q.d * r.b,
            d: q.a * r.d + q.b * r.c - q.c * r.b + q.d * r.a,
        }
    }

    /// The rotation's matrix (of a quaternion of length 1).
    pub fn matrix(&self) -> [[f64; 3]; 3] {
        let Quaternion { a, b, c, d } = *self;
        let (aa, ab, ac, ad) = (a * a, a * b, a * c, a * d);
        let (bb, bc, bd) = (b * b, b * c, b * d);
        let (cc, cd, dd) = (c * c, c * d, d * d);
        [
            [aa + bb - cc - dd, 2.0 * (bc - ad), 2.0 * (bd + ac)],
            [2.0 * (bc + ad), aa - bb + cc - dd, 2.0 * (cd - ab)],
            [2.0 * (bd - ac), 2.0 * (cd + ab), aa - bb - cc + dd],
        ]
    }
}

/// What a transformation may change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Nothing,
    Translation,
    Rigid,
    Isoscale,
    Affine,
}

/// A transformation of so many parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub shape: Shape,
    /// In the plane of the columns and the rows only.
    pub flat: bool,
    /// The parameters of Powell's method (angles, scales and shears) instead of the linear step's.
    pub second: bool,
}

impl Model {
    /// How many parameters it has.
    pub fn count(&self) -> usize {
        match (self.shape, self.flat) {
            (Shape::Nothing, _) => 0,
            (Shape::Translation, true) => 2,
            (Shape::Translation, false) | (Shape::Rigid, true) => 3,
            (Shape::Rigid, false) | (Shape::Affine, true) => 6,
            (Shape::Isoscale, true) => 4,
            (Shape::Isoscale, false) => 7,
            (Shape::Affine, false) => 12,
        }
    }

    /// The parameters that change nothing.
    pub fn identity(&self) -> Vec<f64> {
        let mut to = vec![0.0; self.count()];
        let ones = match (self.shape, self.flat, self.second) {
            (Shape::Affine, true, true) => 3..5,
            (Shape::Affine, false, true) => 6..9,
            (Shape::Isoscale, true, true) => 3..4,
            (Shape::Isoscale, false, _) => 6..7,
            _ => 0..0,
        };
        to[ones].fill(1.0);
        to
    }

    /// Powell's first step along each parameter.
    pub fn steps(&self) -> Vec<f64> {
        const MOVE: f64 = 0.02;
        const SCALE: f64 = 0.01;
        let mut to = vec![0.001; self.count()];
        let (moves, scales): (&[usize], &[usize]) = match (self.shape, self.flat, self.second) {
            (Shape::Affine, true, false) => (&[2, 5], &[]),
            (Shape::Affine, true, true) => (&[0, 1], &[3, 4]),
            (Shape::Isoscale, true, true) => (&[0, 1], &[3]),
            (Shape::Isoscale | Shape::Rigid | Shape::Translation, true, _) => (&[0, 1], &[]),
            (Shape::Affine, false, false) => (&[3, 7, 11], &[]),
            (Shape::Affine, false, true) => (&[0, 1, 2], &[6, 7, 8]),
            (Shape::Isoscale, false, _) => (&[0, 1, 2], &[6]),
            (Shape::Rigid | Shape::Translation, false, _) => (&[0, 1, 2], &[]),
            (Shape::Nothing, _, _) => (&[], &[]),
        };
        moves.iter().for_each(|&i| to[i] = MOVE);
        scales.iter().for_each(|&i| to[i] = SCALE);
        to
    }

    /// The matrix of the parameters `q` (at least [`Model::count`] of them).
    pub fn matrix(&self, p: &mut Process, q: &[f64], m: &Libm) -> Result<M4, Stop> {
        let mut to = IDENTITY;
        let place = |to: &mut M4, by: [[f64; 3]; 3]| {
            for (to, by) in to.iter_mut().zip(by) {
                to[..3].copy_from_slice(&by);
            }
        };
        match (self.shape, self.flat, self.second) {
            (Shape::Nothing, _, _) => {}
            (Shape::Translation, flat, _) => {
                let n = if flat { 2 } else { 3 };
                (0..n).for_each(|r| to[r][3] = q[r]);
            }
            (Shape::Rigid, flat, second) => {
                let n = if flat { 2 } else { 3 };
                let turn = match (flat, second) {
                    (true, false) => Quaternion::of_vector([0.0, 0.0, q[2]], m),
                    (true, true) => Quaternion::of_angles(-q[2], 0.0, 0.0, m),
                    (false, false) => Quaternion::of_vector([q[3], q[4], q[5]], m),
                    (false, true) => Quaternion::of_angles(-q[5], q[4], -q[3], m),
                };
                place(&mut to, turn.matrix());
                (0..n).for_each(|r| to[r][3] = q[r]);
            }
            (Shape::Isoscale, true, false) => {
                to[0] = [1.0 + q[2], -q[3], 0.0, q[0]];
                to[1] = [q[3], 1.0 + q[2], 0.0, q[1]];
            }
            (Shape::Isoscale, true, true) => {
                let turn = Quaternion::of_angles(-q[2], 0.0, 0.0, m).matrix();
                for r in 0..2 {
                    (0..2).for_each(|c| to[r][c] = q[3] * turn[r][c]);
                    to[r][3] = q[r];
                }
            }
            (Shape::Isoscale, false, false) => {
                let what = " Isoscale in 3D not implemented yet, use ridig or affine";
                return Err(end(p, what));
            }
            (Shape::Isoscale, false, true) => {
                let turn = Quaternion::of_angles(-q[5], q[4], -q[3], m).matrix();
                place(&mut to, turn.map(|r| r.map(|v| v * q[6])));
                (0..3).for_each(|r| to[r][3] = q[r]);
            }
            (Shape::Affine, true, false) => {
                to[0] = [1.0 + q[0], q[1], 0.0, q[2]];
                to[1] = [q[3], 1.0 + q[4], 0.0, q[5]];
            }
            (Shape::Affine, false, false) => {
                for (k, to) in to.iter_mut().take(3).flatten().enumerate() {
                    *to += q[k];
                }
            }
            (Shape::Affine, flat, true) => {
                let mut scale = VnlMatrix::identity(3);
                let mut shear = VnlMatrix::identity(3);
                let turn = if flat {
                    *scale.at_mut(0, 0) = q[3];
                    *scale.at_mut(1, 1) = q[4];
                    *shear.at_mut(0, 1) = q[5];
                    Quaternion::of_angles(-q[2], 0.0, 0.0, m)
                } else {
                    (0..3).for_each(|i| *scale.at_mut(i, i) = q[6 + i]);
                    *shear.at_mut(0, 1) = q[9];
                    *shear.at_mut(0, 2) = q[10];
                    *shear.at_mut(1, 2) = q[11];
                    Quaternion::of_angles(-q[5], q[4], -q[3], m)
                };
                let turn = VnlMatrix {
                    rows: 3,
                    cols: 3,
                    data: turn.matrix().into_iter().flatten().collect(),
                };
                let by = shear.mul(&scale).mul(&turn);
                place(
                    &mut to,
                    std::array::from_fn(|r| std::array::from_fn(|c| by.at(r, c))),
                );
                let n = if flat { 2 } else { 3 };
                (0..n).for_each(|r| to[r][3] = q[r]);
            }
        }
        Ok(to)
    }
}
