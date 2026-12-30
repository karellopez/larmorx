// SPDX-License-Identifier: Apache-2.0
//! Two terms of a step that no other program has (`specs/mris_expand.md` §4): the push away from what lies ahead of a vertex (`-norm`), and
//! the pull towards its farthest neighbour (`-max_spring`).

use larmorx_core::math::Libm;
use larmorx_core::vnl_svd_f32::vnl_svd_f32;
use larmorx_fs_core::Process;
use larmorx_fs_surf::crossing::{Triangle, corners};
use larmorx_fs_surf::face_table::FaceTable;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, filled, pieces};

use super::watch;
use crate::mris_curvature::text;

/// How far ahead a face is looked for, and from how near it pushes, mm.
const AHEAD: f64 = 0.2;
const NEAR: f64 = 0.1;
/// The strongest push.
const MOST: f64 = 3.0;

type Point = [f64; 3];

fn less(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A direction of length 1; none for one of hardly any length.
fn unit(a: Point) -> Option<Point> {
    let long = dot(a, a).sqrt();
    (long >= f64::from(f32::EPSILON)).then(|| a.map(|c| c / long))
}

/// The inverse of a matrix, by rows, from its singular values in single precision (`MatrixSVDInverse`, `specs/freesurfer-maths.md` §17.5).
fn inverse(m: &[f32; 9]) -> Option<[f32; 9]> {
    if m.iter().all(|c| f64::from(c.abs()) <= 1e-11) {
        return None;
    }
    // (both by columns)
    let (u, w, v) = vnl_svd_f32(m, 3, 3)?;
    let most = w.iter().fold(0f32, |m, &w| if w > m { w } else { m });
    let least = (1e-4 * f64::from(most)) as f32;
    let by: [f32; 3] = std::array::from_fn(|i| if w[i] < least { 0.0 } else { 1.0 / w[i] });
    let sum = |t: [f32; 3]| ((0.0 + t[0]) + t[1]) + t[2];
    // (a factor of 0 times each other row stands in every sum of FreeSurfer's products, and changes none)
    let wu: [f32; 9] = std::array::from_fn(|k| by[k / 3] * u[k / 3 * 3 + k % 3]);
    Some(std::array::from_fn(|k| {
        sum(std::array::from_fn(|i| {
            v[i * 3 + k / 3] * wu[i * 3 + k % 3]
        }))
    }))
}

/// Where a ray meets a triangle (`specs/freesurfer-surfio.md` §136.6a). How far the triangle's plane lies is worked out in single precision: the
/// last digits of what comes of it are FreeSurfer's only so.
fn meets(from: Point, along: Point, t: &Triangle) -> Option<Point> {
    let b1 = less(t[1], t[0]);
    let b2 = cross(b1, cross(b1, less(t[2], t[0])));
    let (b1, b2) = (unit(b1)?, unit(b2)?);
    let row = |k: usize| [b1[k] as f32, b2[k] as f32, -along[k] as f32];
    let [a, b, c] = [row(0), row(1), row(2)];
    let m = inverse(&[a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]])?;
    let w = less(from, t[0]).map(|c| c as f32);
    let far = f64::from(((0.0 + m[6] * w[0]) + m[7] * w[1]) + m[8] * w[2]);
    let at: Point = std::array::from_fn(|k| from[k] + far * along[k]);
    for k in 0..3 {
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let l = unit(less(b, a))?;
        let c = less(c, a);
        let by = dot(l, c);
        let foot = l.map(|l| l * by);
        // (on the third corner's side of the edge, or on it)
        if dot(less(c, foot), less(less(at, a), foot)) <= -1e-15 {
            return None;
        }
    }
    Some(at)
}

/// How far the nearest face that is none of a vertex's own lies along its normal, as FreeSurfer's table shows it, when it is near.
fn ahead(s: &Shape, table: &FaceTable, v: usize, wide: f64) -> Option<f64> {
    let (p, n) = (&s.at[v], &s.normal[v]);
    let faces = s.mesh.faces();
    let mut far = 0.0;
    while far < AHEAD {
        let q = std::array::from_fn(|k| (f64::from(n[k]) * far + f64::from(p[k])) as f32);
        let mut nearest = 10_000f64;
        let mut found = false;
        for &f in table.around(q) {
            let face = &faces[f as usize];
            if face.contains(&(v as u32)) {
                continue;
            }
            let from = [p[0], p[1], p[2]].map(f64::from);
            let Some(at) = meets(
                from,
                [n[0], n[1], n[2]].map(f64::from),
                &corners(&s.at, face),
            ) else {
                continue;
            };
            let o: [f32; 3] = std::array::from_fn(|k| (at[k] - from[k]) as f32);
            let long = f64::from(((o[0] * o[0] + o[1] * o[1]) + o[2] * o[2]).sqrt());
            let dot = (o[0] * n[0] + o[1] * n[1]) + o[2] * n[2];
            if dot >= 0.0 && long < nearest {
                (nearest, found) = (long, true);
            }
        }
        // (one that is not near is passed over, the next place asked)
        if found && nearest < NEAR {
            return Some(nearest);
        }
        far += wide / 2.0;
    }
    None
}

/// The push of every vertex back from a face just ahead of it.
pub(super) fn push(p: &mut Process, s: &Shape, d: &mut [Four], weight: f64, wide: f32) {
    if weight.abs() < f64::from(f32::EPSILON) {
        return;
    }
    let table = FaceTable::new(&s.mesh, &s.at, wide, |f| !s.is_face_ripped(f), s.threads);
    let maths = Libm::of(p.mode().reproduce(), !p.glibc07_noted());
    each(s.threads, pieces(d, 512), |(first, d)| {
        for (i, d) in d.iter_mut().enumerate() {
            let v = first + i;
            if s.is_ripped(v) {
                continue;
            }
            let Some(far) = ahead(s, &table, v, wide.into()) else {
                continue;
            };
            let near = (NEAR - far) / NEAR;
            let by = (weight * maths.exp(1.0 / (20.0 * (1.0 - near)))).min(MOST);
            for (d, n) in d[..3].iter_mut().zip(&s.normal[v]) {
                *d = (f64::from(*d) - by * f64::from(*n)) as f32;
            }
        }
    });
    if maths.differed() {
        p.note_glibc07("exp");
    }
    tell(p, s, &table, weight, wide.into());
}

/// What is told about the watched vertex: how far ahead a face lies, how strongly it pushes, which way.
fn tell(p: &mut Process, s: &Shape, table: &FaceTable, weight: f64, wide: f64) {
    let Some(v) = watch::watched(p, s.vertices()).filter(|&v| !s.is_ripped(v)) else {
        return;
    };
    let Some(far) = ahead(s, table, v, wide) else {
        return;
    };
    let maths = Libm::of(p.mode().reproduce(), false);
    let by = (weight * maths.exp(1.0 / (20.0 * (1.0 - (NEAR - far) / NEAR)))).min(MOST);
    let vector = s.normal[v].map(|n| (-by * f64::from(n)) as f32);
    p.put_out(
        format!(
            "v {v} surface self intersection at distance {}\n\t intersection scale {}, vector {}\n",
            text("%2.3f", far),
            text("%2.2f", by),
            watch::triple("%2.2f", &vector)
        )
        .as_bytes(),
    );
}

/// The pull of every vertex towards its farthest neighbour.
pub(super) fn draw_to_farthest(s: &Shape, d: &mut [Four], weight: f64) {
    if weight.abs() < f64::from(f32::EPSILON) {
        return;
    }
    let by = s.spring_scale() * weight as f32;
    let far = filled(s.threads, s.vertices(), |v| {
        let p = &s.at[v];
        let (mut most, mut way) = (-1f32, [0f32; 3]);
        for &w in s.rings.within(v, 1) {
            // (one that is left out counts too)
            let q = &s.at[w as usize];
            let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let long = ((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt();
            if long >= most {
                (most, way) = (long, e);
            }
        }
        way
    });
    for (v, (d, way)) in d.iter_mut().zip(far).enumerate() {
        if !s.is_ripped(v) {
            for k in 0..3 {
                d[k] += way[k] * by;
            }
        }
    }
}
