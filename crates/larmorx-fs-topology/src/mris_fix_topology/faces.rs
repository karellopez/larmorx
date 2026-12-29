// SPDX-License-Identifier: Apache-2.0
//! Triangles on the sphere (`specs/mris_fix_topology.md` §4b step 10): what lies in one, and which way it looks.

use larmorx_fs_surf::shape::Four;

fn less(a: &Four, b: &Four) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]].map(f64::from)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

/// A triangle on the sphere, each side as a plane through its middle and the sphere's.
pub(crate) struct Triangle([([f64; 3], [f64; 3], f64); 3]);

impl Triangle {
    pub fn new(q: [&Four; 3]) -> Triangle {
        Triangle([(0, 1, 2), (1, 2, 0), (2, 0, 1)].map(|(i, j, k)| {
            let middle: [f64; 3] = std::array::from_fn(|a| f64::from((q[j][a] + q[k][a]) / 2.0));
            let along = less(q[k], q[j]);
            let n = [
                middle[1] * along[2] - along[1] * middle[2],
                middle[2] * along[0] - along[2] * middle[0],
                middle[0] * along[1] - along[0] * middle[1],
            ];
            let from: [f64; 3] = std::array::from_fn(|a| f64::from(q[i][a]) - middle[a]);
            (middle, n, dot(from, n))
        }))
    }

    /// Whether a point lies on every side where the opposite corner does (`specs/freesurfer-surfio.md` §97).
    pub fn holds(&self, p: &Four) -> bool {
        self.0.iter().all(|(middle, n, sign)| {
            let d: [f64; 3] = std::array::from_fn(|a| f64::from(p[a]) - middle[a]);
            sign * dot(d, *n) >= 0.0
        })
    }
}

/// A face's direction at its corner `k`: its two sides there made unit, one across the other.
pub(crate) fn at_corner(q: [&Four; 3], k: usize) -> [f32; 3] {
    let unit = |a: [f32; 3]| {
        let l = ((a[0] * a[0] + a[1] * a[1]) + a[2] * a[2]).sqrt();
        if l > 0.0 { a.map(|c| c / l) } else { a }
    };
    let less = |a: &Four, b: &Four| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let [q0, q, q1] = [(k + 2) % 3, k, (k + 1) % 3].map(|k| q[k]);
    let (x, y) = (unit(less(q, q0)), unit(less(q1, q)));
    [
        x[1] * y[2] - y[1] * x[2],
        x[2] * y[0] - y[2] * x[0],
        x[0] * y[1] - y[0] * x[1],
    ]
}

/// Whether a new face is to be turned at its corner `k`: its direction there on the original surface (`at`), seen from the sphere's middle
/// to the face's on the sphere (`q`). So half of the faces are turned for no reason of theirs, and turned again by [`is_turned`]; what is
/// left of it is which corner stands first in a face whose corners lie nearly on a line.
pub(crate) fn looks_inwards(at: [&Four; 3], q: [&Four; 3], k: usize) -> bool {
    let n = at_corner(at, k);
    let c: [f32; 3] = std::array::from_fn(|a| ((q[1][a] + q[2][a]) / 2.0 + q[0][a]) / 2.0);
    (n[0] * c[0] + n[1] * c[1]) + n[2] * c[2] < 0.0
}

/// Whether a face looks away from its own corner `k`, which lies on the sphere.
pub(crate) fn leaves_corner(q: [&Four; 3], k: usize) -> bool {
    let (n, c) = (at_corner(q, k), q[k]);
    (n[0] * c[0] + n[1] * c[1]) + n[2] * c[2] < 0.0
}

/// Whether a face looks to the sphere's middle, by the sum of its corners.
pub(crate) fn is_turned(q: [&Four; 3]) -> bool {
    let less = |a: &Four, b: &Four| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let (x, y) = (less(q[1], q[0]), less(q[2], q[0]));
    let n = [
        x[1] * y[2] - x[2] * y[1],
        x[2] * y[0] - x[0] * y[2],
        x[0] * y[1] - x[1] * y[0],
    ];
    let c: [f32; 3] = std::array::from_fn(|a| (q[0][a] + q[1][a]) + q[2][a]);
    (n[0] * c[0] + n[1] * c[1]) + n[2] * c[2] < 0.0
}
