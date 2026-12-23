// SPDX-License-Identifier: LicenseRef-FreeSurfer AND BSL-1.0
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The distance from a point to a triangle: Geometric Tools' point-triangle distance as FreeSurfer
//! 8.2.0 carries it (`include/utilsmath.h` 360-589, `Math::DistancePointToFace`; queue item
//! 3.5-19), translated from FreeSurfer's copy, whose notice is:
//!
//! Geometric Tools, LLC. Copyright (c) 1998-2010. Distributed under the Boost Software License,
//! Version 1.0 (`crates-freesurfer/LICENSES/BSL-1.0.txt`,
//! <http://www.boost.org/LICENSE_1_0.txt>). File Version: 4.10.0 (2009/11/18).
//!
//! The triangle's own terms are computed once ([`Triangle::new`]) and used for every point: the
//! same operations on the same values.

/// `Math::Dot`.
#[inline(always)]
pub(crate) fn dot(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A triangle prepared for [`Triangle::distance`].
#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    v0: [f64; 3],
    e0: [f64; 3],
    e1: [f64; 3],
    a00: f64,
    a01: f64,
    a11: f64,
    det: f64,
}

impl Triangle {
    /// The edges (differences of `float`s in `float`) and the products of the edges.
    #[inline]
    pub fn new(v0: &[f32; 3], v1: &[f32; 3], v2: &[f32; 3]) -> Triangle {
        let e0: [f64; 3] = std::array::from_fn(|i| f64::from(v1[i] - v0[i]));
        let e1: [f64; 3] = std::array::from_fn(|i| f64::from(v2[i] - v0[i]));
        let (a00, a01, a11) = (dot(&e0, &e0), dot(&e0, &e1), dot(&e1, &e1));
        Triangle {
            v0: std::array::from_fn(|i| f64::from(v0[i])),
            e0,
            e1,
            a00,
            a01,
            a11,
            det: (a00 * a11 - a01 * a01).abs(),
        }
    }

    /// The sum of the edges' squared lengths, for a caller's error bound.
    #[inline]
    pub(crate) fn size2(&self) -> f64 {
        self.a00 + self.a11
    }

    /// `DistancePointToFace(v0, v1, v2, pt)`: the squared distance as a quadratic of the two edge
    /// coordinates, minimised over the triangle by the seven regions of its plane; a negative
    /// rounding residue is 0. A triangle without area gives a NaN in its interior region.
    #[inline]
    pub fn distance(&self, pt: &[f64; 3]) -> f64 {
        let diff: [f64; 3] = std::array::from_fn(|i| self.v0[i] - pt[i]);
        let (a00, a01, a11, det) = (self.a00, self.a01, self.a11, self.det);
        let b0 = dot(&diff, &self.e0);
        let b1 = dot(&diff, &self.e1);
        let c = dot(&diff, &diff);
        let mut s = a01 * b1 - a11 * b0;
        let mut t = a01 * b0 - a00 * b1;
        // the ends and the inside of the two edges from v0, and the inside of the triangle
        let at_e0 = || a00 + 2.0 * b0 + c;
        let at_e1 = || a11 + 2.0 * b1 + c;
        let on_e0 = || {
            let s = -b0 / a00;
            b0 * s + c
        };
        let on_e1 = || {
            let t = -b1 / a11;
            b1 * t + c
        };
        let inside = |s: f64, t: f64| {
            s * (a00 * s + a01 * t + 2.0 * b0) + t * (a01 * s + a11 * t + 2.0 * b1) + c
        };
        let along_e0 = || {
            if b0 >= 0.0 {
                c
            } else if -b0 >= a00 {
                at_e0()
            } else {
                on_e0()
            }
        };
        let along_e1 = || {
            if b1 >= 0.0 {
                c
            } else if -b1 >= a11 {
                at_e1()
            } else {
                on_e1()
            }
        };
        let sqr = if s + t <= det {
            if s < 0.0 {
                if t < 0.0 {
                    // region 4
                    if b0 < 0.0 {
                        if -b0 >= a00 { at_e0() } else { on_e0() }
                    } else {
                        along_e1()
                    }
                } else {
                    // region 3
                    along_e1()
                }
            } else if t < 0.0 {
                // region 5
                along_e0()
            } else {
                // region 0: inside
                let inv = 1.0 / det;
                s *= inv;
                t *= inv;
                inside(s, t)
            }
        } else if s < 0.0 {
            // region 2
            let (t0, t1) = (a01 + b0, a11 + b1);
            if t1 > t0 {
                let (n, d) = (t1 - t0, a00 - 2.0 * a01 + a11);
                if n >= d {
                    at_e0()
                } else {
                    let s = n / d;
                    inside(s, 1.0 - s)
                }
            } else if t1 <= 0.0 {
                at_e1()
            } else if b1 >= 0.0 {
                c
            } else {
                on_e1()
            }
        } else if t < 0.0 {
            // region 6
            let (t0, t1) = (a01 + b1, a00 + b0);
            if t1 > t0 {
                let (n, d) = (t1 - t0, a00 - 2.0 * a01 + a11);
                if n >= d {
                    at_e1()
                } else {
                    let t = n / d;
                    inside(1.0 - t, t)
                }
            } else if t1 <= 0.0 {
                at_e0()
            } else if b0 >= 0.0 {
                c
            } else {
                on_e0()
            }
        } else {
            // region 1
            let n = a11 + b1 - a01 - b0;
            if n <= 0.0 {
                at_e1()
            } else {
                let d = a00 - 2.0 * a01 + a11;
                if n >= d {
                    at_e0()
                } else {
                    let s = n / d;
                    inside(s, 1.0 - s)
                }
            }
        };
        let sqr = if sqr < 0.0 { 0.0 } else { sqr };
        sqr.sqrt()
    }
}
