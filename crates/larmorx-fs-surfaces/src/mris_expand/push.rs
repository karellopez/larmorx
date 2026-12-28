// SPDX-License-Identifier: Apache-2.0
//! Two terms of a step that no other program has (`specs/mris_expand.md` §4): the push away from what lies ahead of a vertex (`-norm`), and
//! the pull towards its farthest neighbour (`-max_spring`).

use larmorx_core::math::Libm;
use larmorx_fs_core::Process;
use larmorx_fs_surf::crossing::{Triangle, corners};
use larmorx_fs_surf::face_table::FaceTable;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, filled, pieces};

/// How far ahead a face is looked for, and from how near it pushes, mm.
const AHEAD: f64 = 0.2;
const NEAR: f64 = 0.1;
/// The strongest push.
const MOST: f64 = 3.0;

/// Where a ray meets a triangle.
fn meets(from: [f64; 3], along: [f64; 3], t: &Triangle) -> Option<[f64; 3]> {
    let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (u, v) = (less(t[1], t[0]), less(t[2], t[0]));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let (a, b) = (-dot(n, less(from, t[0])), dot(n, along));
    if n == [0.0; 3] || b.abs() < 1e-8 {
        return None;
    }
    let r = a / b;
    if r < 0.0 {
        return None;
    }
    let at: [f64; 3] = std::array::from_fn(|k| from[k] + r * along[k]);
    let w = less(at, t[0]);
    let (uu, uv, vv, wu, wv) = (dot(u, u), dot(u, v), dot(v, v), dot(w, u), dot(w, v));
    let d = uv * uv - uu * vv;
    let s = (uv * wv - vv * wu) / d;
    if !(0.0..=1.0).contains(&s) {
        return None;
    }
    let t = (uv * wu - uu * wv) / d;
    (t >= 0.0 && s + t <= 1.0).then_some(at)
}

/// How far the nearest face that is none of a vertex's own lies along its normal, as FreeSurfer's table shows it.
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
            let long = f64::from((o[0] * o[0] + o[1] * o[1]) + o[2] * o[2]).sqrt();
            let dot = (o[0] * n[0] + o[1] * n[1]) + o[2] * n[2];
            if dot >= 0.0 && long < nearest {
                (nearest, found) = (long, true);
            }
        }
        if found {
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
            let Some(far) = ahead(s, &table, v, wide.into()).filter(|far| *far < NEAR) else {
                continue;
            };
            let by = (weight * maths.exp(1.0 / (20.0 * far / NEAR))).min(MOST);
            for (d, n) in d[..3].iter_mut().zip(&s.normal[v]) {
                *d -= (by * f64::from(*n)) as f32;
            }
        }
    });
    if maths.differed() {
        p.note_glibc07("exp");
    }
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
            if s.is_ripped(w as usize) {
                continue;
            }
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
