// SPDX-License-Identifier: Apache-2.0
//! Three numbers as a vector.

pub type V3 = [f64; 3];

#[inline(always)]
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline(always)]
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline(always)]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline(always)]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline(always)]
pub fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// The direction of `a`.
#[inline(always)]
pub fn unit(a: V3) -> V3 {
    scale(a, 1.0 / dot(a, a).sqrt())
}

/// Two directions along the sphere at `y` (a unit vector), at right angles.
#[inline(always)]
pub fn frame(y: V3) -> [V3; 2] {
    // the coordinate axis farthest from y (the first of equals), made perpendicular
    let (x, a, z) = (y[0].abs(), y[1].abs(), y[2].abs());
    let e = if x <= a && x <= z {
        [1.0, 0.0, 0.0]
    } else if a <= z {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let t = unit(cross(e, y));
    [t, cross(y, t)]
}
