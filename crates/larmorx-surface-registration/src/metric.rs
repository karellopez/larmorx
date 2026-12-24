// SPDX-License-Identifier: Apache-2.0
//! The cortex's own measure on the sphere: how large the sphere draws a small disc of cortex, in every
//! direction. FreeSurfer's sphere draws some places larger than others, and around a lesion, where
//! cortex is gone, it draws what is left out of shape. A price on distortion that begins from the
//! sphere keeps all that; one that begins from the cortex does not (Fischl, Sereno, Tootell and Dale,
//! Human Brain Mapping 8, 1999, keep the cortex's own distances).
//!
//! At a place `N = G G'` is the measure: `G` takes a step along the cortex (mm) to its step along the
//! sphere. A person's is set against the average person's at the place it lies on, so that nothing is
//! asked where the person's sphere is like everybody's.

use crate::icosphere::Icosphere;
use crate::locate::Mesh;
use crate::maps::{Field, pyramid};
use crate::vec3::{V3, cross, dot, sub, unit};
use crate::{Error, fill};

/// A measure at every vertex: the six numbers of a symmetric 3 by 3 matrix, `xx xy xz yy yz zz`.
pub type Measure = Vec<[f64; 6]>;

/// A measure on one of the regular meshes, to be read anywhere.
pub struct Measured {
    fields: [Field; 6],
}

impl Measured {
    /// `measure`, of `mesh`'s vertices with these weights, averaged on the regular mesh `level`.
    pub fn new(
        ico: &Icosphere,
        mesh: &Mesh,
        measure: &[[f64; 6]],
        weight: Option<&[f64]>,
        level: usize,
    ) -> Result<Measured, Error> {
        if measure.len() != mesh.points.len() {
            return Err(Error::Input(format!(
                "a measure of {} vertices for {}",
                measure.len(),
                mesh.points.len()
            )));
        }
        // a vertex without a measure (its trace is 0) says nothing, as one without weight
        let known: Vec<f64> = (0..measure.len())
            .map(|v| {
                let m = measure[v];
                let said = m[0] + m[3] + m[5] > 0.0;
                f64::from(u8::from(said)) * weight.map_or(1.0, |w| w[v])
            })
            .collect();
        let fields = std::array::from_fn(|k| {
            let one: Vec<f64> = measure.iter().map(|m| m[k]).collect();
            let mut map = pyramid(mesh, &one, Some(&known), ico).swap_remove(level);
            for (v, (value, w)) in map.value.iter_mut().zip(&map.weight).enumerate() {
                // where nothing is known a disc is drawn as large as itself
                let p = ico.points[v];
                let (i, j) = [(0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 2)][k];
                let plain = f64::from(u8::from(i == j)) - p[i] * p[j];
                if *w <= 0.0 {
                    *value = plain;
                }
            }
            Field::new(ico, level, &map.value)
        });
        Ok(Measured { fields })
    }

    /// The measure at `p` along the directions `b`: `n11, n12, n22`; none where it says nothing.
    fn at(&self, ico: &Icosphere, p: V3, b: &[V3; 2]) -> Option<[f64; 3]> {
        let m: [f64; 6] = std::array::from_fn(|k| self.fields[k].value(ico, p));
        let times = |v: V3| {
            [
                m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
                m[1] * v[0] + m[3] * v[1] + m[4] * v[2],
                m[2] * v[0] + m[4] * v[1] + m[5] * v[2],
            ]
        };
        let (u, v) = (times(b[0]), times(b[1]));
        let n = [dot(b[0], u), dot(b[0], v), dot(b[1], v)];
        let sound = n[0] > 1e-3 && n[2] > 1e-3 && n[0] * n[2] - n[1] * n[1] > 1e-6;
        sound.then_some(n)
    }
}

/// The measure of `sphere` (any radius) as a drawing of `cortex` on the same mesh, scaled so that the whole
/// cortex is as large as the sphere of radius 1.
pub fn measure(sphere: &[V3], cortex: &[V3], faces: &[[u32; 3]]) -> Measure {
    let points: Vec<V3> = sphere.iter().map(|&p| unit(p)).collect();
    let mut sums = vec![[0.0; 7]; points.len()];
    let mut whole = 0.0;
    for f in faces {
        let [a, b, c] = f.map(|v| cortex[v as usize]);
        let (e1, e2) = (sub(b, a), sub(c, a));
        let (g11, g12, g22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
        let det = g11 * g22 - g12 * g12;
        if det <= 0.0 {
            continue;
        }
        let area = 0.5 * det.sqrt();
        whole += area;
        let [a, b, c] = f.map(|v| points[v as usize]);
        let (p1, p2) = (sub(b, a), sub(c, a));
        // P (M'M)^-1 P', times the area: the inverse of the cortex's lengths between the sphere's steps
        let s = area / det;
        let mut k = 0;
        for i in 0..3 {
            for j in i..3 {
                let v = g22 * p1[i] * p1[j] - g12 * (p1[i] * p2[j] + p2[i] * p1[j])
                    + g11 * p2[i] * p2[j];
                for &w in f {
                    sums[w as usize][k] += s * v;
                }
                k += 1;
            }
        }
        for &w in f {
            sums[w as usize][6] += area;
        }
    }
    // (lengths grow by the root of the areas' ratio)
    let size = whole / (4.0 * std::f64::consts::PI);
    sums.iter()
        .map(|s| std::array::from_fn(|k| if s[6] > 0.0 { size * s[k] / s[6] } else { 0.0 }))
        .collect()
}

/// A symmetric 2 by 2 matrix's root, and that root's inverse.
fn roots([a, b, c]: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let d = (a * c - b * b).sqrt();
    let t = (a + c + 2.0 * d).sqrt();
    let r = [(a + d) / t, b / t, (c + d) / t];
    (r, [r[2] / d, -r[1] / d, r[0] / d])
}

/// `p q p` of two symmetric matrices.
fn both([a, b, c]: [f64; 3], [x, y, z]: [f64; 3]) -> [f64; 3] {
    let (u, v) = (a * x + b * y, a * y + b * z);
    let (s, t) = (b * x + c * y, b * y + c * z);
    [u * a + v * b, u * b + v * c, s * b + t * c]
}

/// The most a length may differ from the sphere's, as a factor: what is larger is a fault of the surface.
const MOST: f64 = 2.5;

/// A symmetric matrix with its two eigenvalues brought between `1 / MOST^2` and `MOST^2`.
fn limited([a, b, c]: [f64; 3]) -> [f64; 3] {
    let (middle, half) = (0.5 * (a + c), (0.25 * (a - c) * (a - c) + b * b).sqrt());
    let cut = |v: f64| v.clamp(1.0 / (MOST * MOST), MOST * MOST);
    let (high, low) = (cut(middle + half), cut(middle - half));
    if half < 1e-12 {
        return [high, 0.0, high];
    }
    // the matrix is its middle and a turned (1, 0; 0, -1)
    let (m, h) = (0.5 * (high + low), 0.5 * (high - low) / half);
    let t = 0.5 * (a - c) * h;
    [m + t, b * h, m - t]
}

/// For each triangle of `level`, how the person's cortex there measures it against the average person's where `y`
/// lays it: the lengths of its two sides and their product, `r11, r12, r22`, in place of those on the sphere.
/// `much`: 0 leaves the sphere's, 1 takes the cortex's.
pub fn sides(
    ico: &Icosphere,
    level: usize,
    y: &[V3],
    person: &Measured,
    average: &Measured,
    much: f64,
) -> Vec<[f64; 3]> {
    let faces = &ico.levels[level].faces;
    let mut out = vec![[0.0; 3]; faces.len()];
    fill(&mut out, |f| {
        let corners = |of: &[V3]| faces[f].map(|v| of[v as usize]);
        let basis = |[a, b, c]: [V3; 3]| {
            let (e1, e2) = (sub(b, a), sub(c, a));
            let n = unit(cross(e1, e2));
            let b1 = unit(e1);
            let b2 = cross(n, b1);
            // the sides in the basis: e1 = (s, 0), e2 = (x, h)
            let sides = [dot(e1, b1), dot(e2, b1), dot(e2, b2)];
            (
                [b1, b2],
                sides,
                unit([a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]]),
            )
        };
        let (from, [s, x, h], middle) = basis(corners(&ico.points));
        let plain = [s * s, s * x, x * x + h * h];
        let (to, [s1, x1, h1], there) = basis(corners(y));
        let (Some(own), Some(theirs)) =
            (person.at(ico, middle, &from), average.at(ico, there, &to))
        else {
            return plain;
        };
        // the turn nearest to the movement here: of the matrix (p q; 0 r), which takes the one basis'
        // sides to the other's
        let (p, r) = (s1 / s, h1 / h);
        let q = (x1 - p * x) / h;
        let (c, d) = (p + r, -q);
        let l = (c * c + d * d).sqrt();
        let (c, d) = (c / l, d / l);
        // the average's measure in the first basis: turned back
        let [a11, a12, a22] = theirs;
        let theirs = [
            c * c * a11 + 2.0 * c * d * a12 + d * d * a22,
            c * d * (a22 - a11) + (c * c - d * d) * a12,
            d * d * a11 - 2.0 * c * d * a12 + c * c * a22,
        ];
        // R = B^1/2 N^-1 B^1/2 with B the average's measure and N the person's: 1 where both are alike,
        // larger where this person has more cortex than the sphere shows
        let det = own[0] * own[2] - own[1] * own[1];
        let inverse = [own[2] / det, -own[1] / det, own[0] / det];
        let mut metric = limited(both(roots(theirs).0, inverse));
        if much < 1.0 {
            // (the two ends' straight line in the root's sense is enough for an experiment)
            let root = roots(metric).0;
            let part = [
                1.0 + much * (root[0] - 1.0),
                much * root[1],
                1.0 + much * (root[2] - 1.0),
            ];
            metric = both(part, [1.0, 0.0, 1.0]);
        }
        let [m11, m12, m22] = metric;
        let along = |a: [f64; 2], b: [f64; 2]| {
            a[0] * (m11 * b[0] + m12 * b[1]) + a[1] * (m12 * b[0] + m22 * b[1])
        };
        let (e1, e2) = ([s, 0.0], [x, h]);
        [along(e1, e1), along(e1, e2), along(e2, e2)]
    });
    // the whole sphere stays as large as it is
    let double = |v: &[f64; 3]| (v[0] * v[2] - v[1] * v[1]).max(0.0).sqrt();
    let [now] = crate::sum(out.len(), |f| [double(&out[f])]);
    let [was] = crate::sum(out.len(), |f| {
        let [a, b, c] = faces[f].map(|v| ico.points[v as usize]);
        let n = cross(sub(b, a), sub(c, a));
        [dot(n, n).sqrt()]
    });
    let size = was / now;
    out.iter_mut().for_each(|v| *v = v.map(|x| x * size));
    out
}
