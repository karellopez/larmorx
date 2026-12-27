// SPDX-License-Identifier: Apache-2.0
//! Whether two edges cross on the sphere (`specs/freesurfer-surfio.md` §36): great-circle arcs between vertices, each with its plane's
//! normal kept, so that a pair costs four dot products.

use larmorx_fs_surf::shape::Four;

type Point = [f64; 3];

/// An edge on the sphere: its ends and the normal of the plane through them and the centre.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Arc {
    ends: [Point; 2],
    normal: Point,
}

#[inline(always)]
fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - b[1] * a[2],
        a[2] * b[0] - b[2] * a[0],
        a[0] * b[1] - b[0] * a[1],
    ]
}

#[inline(always)]
pub(super) fn dot(a: Point, b: Point) -> f64 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

#[inline(always)]
fn less(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Below this a product of an end and the other arc's normal is too small to be trusted.
pub(super) const SMALL: f64 = 1e-7;

impl Arc {
    #[inline(always)]
    pub fn new(a: &Four, b: &Four) -> Arc {
        let ends = [a, b].map(|p| [p[0], p[1], p[2]].map(f64::from));
        Arc {
            ends,
            normal: cross(ends[0], ends[1]),
        }
    }

    /// The normal of its plane.
    pub fn normal(&self) -> [f64; 3] {
        self.normal
    }

    /// The middle of the edge, the sum of its ends rounded to single precision, and the edge from its first end, rounded likewise.
    fn middle(&self) -> (Point, Point) {
        let [a, b] = self.ends.map(|p| p.map(|c| c as f32));
        (
            std::array::from_fn(|k| f64::from(a[k] + b[k]) / 2.0),
            std::array::from_fn(|k| f64::from(b[k] - a[k])),
        )
    }

    /// Whether this arc crosses `other`, which has no end in common with it.
    #[inline(always)]
    pub fn crosses(&self, other: &Arc) -> bool {
        let a = [
            dot(self.ends[0], other.normal),
            dot(self.ends[1], other.normal),
            dot(other.ends[0], self.normal),
            dot(other.ends[1], self.normal),
        ];
        // (nearly every pair ends here)
        let (p, q) = (a[0] * a[1], a[2] * a[3]);
        if (a[0].abs() >= SMALL)
            & (a[1].abs() >= SMALL)
            & (a[2].abs() >= SMALL)
            & (a[3].abs() >= SMALL)
        {
            return p < 0.0 && q < 0.0;
        }
        self.crosses_nearly(other)
    }

    /// The same where an end lies nearly in the other arc's plane.
    #[cold]
    fn crosses_nearly(&self, other: &Arc) -> bool {
        let (m0, e0) = self.middle();
        let (m1, e1) = other.middle();
        let (n0, n1) = (cross(m0, e0), cross(m1, e1));
        let u = [
            less(self.ends[0], m1),
            less(self.ends[1], m1),
            less(other.ends[0], m0),
            less(other.ends[1], m0),
        ];
        let (p, q) = (dot(u[0], n1) * dot(u[1], n1), dot(u[2], n0) * dot(u[3], n0));
        if p > 0.0 {
            return false;
        }
        if p < 0.0 {
            return q <= 0.0 || q.is_nan();
        }
        if q > 0.0 {
            return false;
        }
        if q < 0.0 {
            return true;
        }
        // in one plane: whether they overlap in it
        let sum: Point = std::array::from_fn(|k| ((u[0][k] + u[1][k]) + u[2][k]) + u[3][k]);
        let n2 = cross(sum, n0);
        let c = u.map(|u| dot(u, n2));
        let least = |x: f64, y: f64| if x < y { x } else { y };
        let most = |x: f64, y: f64| if x > y { x } else { y };
        most(c[2], c[3]) >= least(c[0], c[1]) && least(c[2], c[3]) <= most(c[0], c[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(v: [f64; 3]) -> Four {
        let l = dot(v, v).sqrt();
        let [x, y, z] = v.map(|c| (100.0 * c / l) as f32);
        [x, y, z, 0.0]
    }

    #[test]
    fn arcs_that_cross_touch_and_miss() {
        let arc = |a, b| Arc::new(&on(a), &on(b));
        let x = arc([1.0, -0.1, 0.0], [1.0, 0.1, 0.0]);
        for (other, want) in [
            (arc([1.0, 0.0, -0.1], [1.0, 0.0, 0.1]), true),
            (arc([1.0, 0.2, -0.1], [1.0, 0.2, 0.1]), false),
            (arc([1.0, 0.0, 0.05], [1.0, 0.0, 0.1]), false),
            // an end on the other
            (arc([1.0, 0.0, 0.0], [1.0, 0.0, 0.1]), true),
            // along each other over a piece: no crossing for FreeSurfer, which measures each arc from the other's middle; and apart
            (arc([1.0, 0.05, 0.0], [1.0, 0.3, 0.0]), false),
            (arc([1.0, 0.2, 0.0], [1.0, 0.3, 0.0]), false),
            // on the other side of the sphere, where the two great circles meet again: one like the other for this test
            (arc([-1.0, 0.01, -0.1], [-1.0, 0.0, 0.1]), true),
        ] {
            assert_eq!(x.crosses(&other), want, "{other:?}");
            assert_eq!(other.crosses(&x), want, "{other:?}");
        }
    }
}
