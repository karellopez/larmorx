// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Workbench's small linear algebra in single precision (`Vector3D`, `MathFunctions`,
//! `FloatMatrix` over `MatrixFunctions`). Expressions keep the original's types: a product of two
//! `float`s is a `float` even where the sum it enters is a `double`.

/// A point or a direction (`Vector3D`).
pub type Vec3 = [f32; 3];

/// `a + b`.
pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `a - b`.
pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `a * s`.
pub fn scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// The dot product.
pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The cross product.
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The length.
pub fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}

/// The NaN x86-64 makes of an operation without an answer (Arm's processors make the positive one).
const NO_ANSWER: f32 = f32::from_bits(0xffc0_0000);

/// The result of an operation as x86-64 gives it, NaN included: the operands' own NaN, or
/// [`NO_ANSWER`] when neither is one.
#[inline]
pub fn as_x86(result: f32, operands: [f32; 2]) -> f32 {
    if result.is_nan() && !operands.iter().any(|v| v.is_nan()) {
        NO_ANSWER
    } else {
        result
    }
}

/// `std::min`, which keeps the first of the two when they cannot be compared.
#[inline]
pub(crate) fn least(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

/// `std::max`, which keeps the first of the two when they cannot be compared.
#[inline]
pub(crate) fn most(a: f32, b: f32) -> f32 {
    if a < b { b } else { a }
}

/// What a formula needs of a number: a processor's own (`f32`, `f64`), or [`X86`].
pub(crate) trait Number:
    Copy
    + std::ops::Add<Output = Self>
    + std::ops::Sub<Output = Self>
    + std::ops::Mul<Output = Self>
    + std::ops::Div<Output = Self>
{
    fn of(v: f32) -> Self;
    fn of_double(v: f64) -> Self;
    fn single(self) -> f32;
}

/// A number whose operations give x86-64's NaN: the first operand's that is one, or the negative
/// one where neither is (Arm's processors make the positive one). A formula is worked out in these
/// again when its result is NaN.
#[derive(Clone, Copy, Debug)]
pub(crate) struct X86<T>(T);

macro_rules! number {
    ($t:ty, $none:expr) => {
        impl Number for $t {
            #[inline(always)]
            fn of(v: f32) -> $t {
                <$t>::from(v)
            }
            #[inline(always)]
            fn of_double(v: f64) -> $t {
                v as $t
            }
            #[inline(always)]
            fn single(self) -> f32 {
                self as f32
            }
        }
        impl Number for X86<$t> {
            fn of(v: f32) -> Self {
                X86(<$t>::from(v))
            }
            fn of_double(v: f64) -> Self {
                X86(v as $t)
            }
            fn single(self) -> f32 {
                self.0 as f32
            }
        }
        number!($t, $none, Add, add);
        number!($t, $none, Sub, sub);
        number!($t, $none, Mul, mul);
        number!($t, $none, Div, div);
    };
    ($t:ty, $none:expr, $of:ident, $name:ident) => {
        impl std::ops::$of for X86<$t> {
            type Output = Self;
            fn $name(self, other: Self) -> Self {
                X86(if self.0.is_nan() {
                    self.0
                } else if other.0.is_nan() {
                    other.0
                } else {
                    let v = std::ops::$of::$name(self.0, other.0);
                    if v.is_nan() { $none } else { v }
                })
            }
        }
    };
}
number!(f32, NO_ANSWER);
number!(f64, f64::from_bits(0xfff8_0000_0000_0000));

/// Whether `a` is not below `b`, or one of the two is NaN.
#[inline(always)]
pub fn not_below(a: f32, b: f32) -> bool {
    a >= b || a.is_nan() || b.is_nan()
}

/// Whether a number is NaN or farther from 0 than `most`.
#[inline(always)]
pub fn is_beyond(v: f32, most: f32) -> bool {
    v.abs() > most || v.is_nan()
}

/// Whether a triangle has no inside but for the rounding of single precision: its height is at most a
/// millionth of its longest edge.
pub(crate) fn is_thin(corners: [Vec3; 3]) -> bool {
    let [a, b, c] = corners.map(|v| v.map(f64::from));
    let minus = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let square = |v: [f64; 3]| v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let (u, v) = (minus(b, a), minus(c, a));
    let across = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let longest = square(u).max(square(v)).max(square(minus(c, b)));
    square(across) <= 1e-12 * longest * longest
}

/// The square of the distance of two points.
pub fn distance_squared(a: Vec3, b: Vec3) -> f32 {
    let away = sub(a, b);
    dot(away, away)
}

/// The direction of length 1, and the length it had; a zero vector stays as it is.
pub fn normalize(a: Vec3) -> (Vec3, f32) {
    let len = length(a);
    if len == 0.0 {
        return (a, len);
    }
    ([a[0] / len, a[1] / len, a[2] / len], len)
}

/// The length of the way from a point to the nearest one of a line segment
/// (`distToLineSegment`).
pub(crate) fn distance_to_segment(p: Vec3, from: Vec3, to: Vec3) -> f32 {
    let (direction, whole) = normalize(sub(to, from));
    if whole == 0.0 {
        return length(sub(p, from));
    }
    let mut along = dot(direction, sub(p, from));
    if along < 0.0 {
        along = 0.0;
    }
    if along > whole {
        along = whole;
    }
    length(sub(p, add(from, scale(direction, along))))
}

/// The direction at right angles to a triangle, from the double precision that a sliver needs
/// (`normalVector`); `None` when the triangle has no area.
pub fn triangle_normal(v1: Vec3, v2: Vec3, v3: Vec3) -> Option<Vec3> {
    let a = sub(v3, v2).map(f64::from);
    let b = sub(v1, v2).map(f64::from);
    let n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (len != 0.0).then(|| n.map(|v| (v / len) as f32))
}

/// The direction each vertex faces: the sum of its triangles' normals, brought to length 1
/// (`SurfaceFile::computeNormals`).
pub(crate) fn vertex_normals(points: &[Vec3], triangles: &[[i32; 3]]) -> Vec<Vec3> {
    let mut sums = vec![[0.0f32; 3]; points.len()];
    for t in triangles {
        let [a, b, c] = t.map(|v| points[v as usize]);
        let normal = triangle_normal(a, b, c).unwrap_or_default();
        for &v in t {
            sums[v as usize] = add(sums[v as usize], normal);
        }
    }
    sums.into_iter().map(|n| normalize(n).0).collect()
}

/// The reduced row echelon form of a small matrix, with row pivots (`MatrixFunctions::rref`).
pub fn reduce<const C: usize>(m: &mut [[f64; C]]) {
    let mut done = 0;
    for i in 0..C {
        if done >= m.len() {
            break;
        }
        let (mut largest, mut pivot) = (0.0, None);
        for (j, row) in m.iter().enumerate().skip(done) {
            if row[i].abs() > largest {
                largest = row[i].abs();
                pivot = Some(j);
            }
        }
        let Some(pivot) = pivot else {
            continue;
        };
        m.swap(pivot, done);
        let by = m[done][i];
        m[done][i] = 1.0;
        for v in &mut m[done][i + 1..] {
            *v /= by;
        }
        let from = m[done];
        for (j, row) in m.iter_mut().enumerate() {
            if j != done {
                let factor = row[i];
                row[i] = 0.0;
                for k in i + 1..C {
                    row[k] -= factor * from[k];
                }
            }
        }
        done += 1;
    }
}

/// `quaternToMatrix`, from (w, x, y, z).
pub fn quaternion_to_matrix(q: [f32; 4]) -> [[f32; 3]; 3] {
    let length_squared = f64::from(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    let mult = if length_squared > 0.0 {
        2.0 / length_squared
    } else {
        0.0
    };
    let [w, x, y, z] = q.map(f64::from);
    let (mx, my, mz) = (x * mult, y * mult, z * mult);
    let (wx, wy, wz) = (w * mx, w * my, w * mz);
    let (xx, xy, xz) = (x * mx, x * my, x * mz);
    let (yy, yz, zz) = (y * my, y * mz, z * mz);
    [
        [1.0 - (yy + zz), xy - wz, xz + wy],
        [xy + wz, 1.0 - (xx + zz), yz - wx],
        [xz - wy, yz + wx, 1.0 - (xx + yy)],
    ]
    .map(|r| r.map(|v| v as f32))
}

/// `matrixToQuatern`: (w, x, y, z) of a rotation; `None` when the columns are not of length 1, not
/// at right angles or left-handed. The original only sees an angle that is too small (WB-13):
/// `obtuse_too` sees one that is too large as well.
pub fn matrix_to_quaternion(m: [[f32; 3]; 3], obtuse_too: bool) -> Option<[f32; 4]> {
    let within = |v: f32| v <= 0.0001;
    let column = |j: usize| normalize([m[0][j], m[1][j], m[2][j]]);
    let [(x, x_len), (y, y_len), (z, z_len)] = [column(0), column(1), column(2)];
    let lengths = [x_len, y_len, z_len];
    let angles = [dot(x, y), dot(x, z), dot(y, z)].map(|v| if obtuse_too { v.abs() } else { v });
    // (each comparison is false for NaN)
    if !(lengths.iter().all(|l| within((1.0 - l).abs()))
        && angles.iter().all(|&a| within(a))
        && dot(cross(x, y), z) >= 0.9)
    {
        return None;
    }
    let trace = f64::from(m[0][0] + m[1][1] + m[2][2]);
    let turned = |a: f32, b: f32, s: f64| (f64::from(a - b) * s) as f32;
    let shared = |a: f32, b: f32, s: f64| (f64::from(a + b) * s) as f32;
    // from the largest of the four, for the smallest error
    if trace >= 0.0 || trace.is_nan() {
        let r = (1.0 + trace).sqrt();
        let s = 0.5 / r;
        return Some([
            (0.5 * r) as f32,
            turned(m[2][1], m[1][2], s),
            turned(m[0][2], m[2][0], s),
            turned(m[1][0], m[0][1], s),
        ]);
    }
    let mut first = 0;
    if m[1][1] > m[0][0] {
        first = 1;
    }
    if m[2][2] > m[first][first] {
        first = 2;
    }
    let (i, j, k) = [(0, 1, 2), (1, 2, 0), (2, 0, 1)][first];
    let mut squared = 1.0;
    for (n, row) in m.iter().enumerate() {
        let d = f64::from(row[n]);
        squared += if n == first { d } else { -d };
    }
    let r = f64::sqrt(squared);
    let s = 0.5 / r;
    let mut q = [0.0; 4];
    q[0] = turned(m[k][j], m[j][k], s);
    q[1 + i] = (0.5 * r) as f32;
    q[1 + j] = shared(m[i][j], m[j][i], s);
    q[1 + k] = shared(m[k][i], m[i][k], s);
    Some(if q[0] < 0.0 { q.map(|v| -v) } else { q })
}

/// A 4 x 4 matrix, rows first (`FloatMatrix`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix(pub [[f32; 4]; 4]);

impl Matrix {
    /// The identity.
    pub const IDENTITY: Matrix = Matrix([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    /// The matrix product: each product a `float`, their sum a `double`.
    #[must_use]
    pub fn times(&self, right: &Matrix) -> Matrix {
        let mut out = [[0.0; 4]; 4];
        for (row, left) in out.iter_mut().zip(&self.0) {
            for (j, v) in row.iter_mut().enumerate() {
                let mut sum = 0.0f64;
                for (l, r) in left.iter().zip(&right.0) {
                    sum += f64::from(l * r[j]);
                }
                *v = sum as f32;
            }
        }
        Matrix(out)
    }

    /// Every element times `s`.
    #[must_use]
    pub fn scaled(&self, s: f32) -> Matrix {
        Matrix(self.0.map(|r| r.map(|v| v * s)))
    }

    /// The inverse: the identity beside the matrix, reduced to echelon form with row pivots, then
    /// the columns above the pivots cleared from the last row up (`rref_big`, which the original
    /// takes for a matrix this wide). A singular matrix gives what the elimination leaves.
    #[must_use]
    pub fn inverse(&self) -> Matrix {
        let mut m = [[0.0f32; 8]; 4];
        for (i, row) in m.iter_mut().enumerate() {
            row[..4].copy_from_slice(&self.0[i]);
            row[4 + i] = 1.0;
        }
        let mut pivots = Vec::with_capacity(4);
        let mut without = Vec::new();
        for i in 0..8 {
            let done = pivots.len();
            if done >= 4 {
                break;
            }
            let mut largest = 0.0;
            let mut pivot = None;
            for (j, row) in m.iter().enumerate().skip(done) {
                if row[i].abs() > largest {
                    pivot = Some(j);
                    largest = row[i].abs();
                }
            }
            let Some(pivot) = pivot else {
                without.push(i);
                continue;
            };
            m.swap(pivot, done);
            pivots.push(i);
            let by = m[done][i];
            m[done][i] = 1.0;
            for v in &mut m[done][i + 1..] {
                *v /= by;
            }
            let reduced = m[done];
            for row in &mut m[done + 1..] {
                let factor = row[i];
                row[i] = 0.0;
                for k in i + 1..8 {
                    row[k] -= factor * reduced[k];
                }
            }
        }
        let last = pivots.last().map_or(8, |&c| c + 1);
        for i in (1..pivots.len()).rev() {
            let from = m[i];
            for row in m[..i].iter_mut().rev() {
                let factor = row[pivots[i]];
                row[pivots[i]] = 0.0;
                let missing = without.iter().copied().filter(|&c| c > pivots[i]);
                for k in missing.chain(last..8) {
                    row[k] -= factor * from[k];
                }
            }
        }
        Matrix(m.map(|r| [r[4], r[5], r[6], r[7]]))
    }

    /// The columns: the images of the three axes and the offset (`getAffineVectors`).
    pub fn columns(&self) -> [Vec3; 4] {
        let m = &self.0;
        [0, 1, 2, 3].map(|j| [m[0][j], m[1][j], m[2][j]])
    }
}
