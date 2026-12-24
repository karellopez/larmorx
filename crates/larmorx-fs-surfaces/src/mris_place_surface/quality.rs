// SPDX-License-Identifier: Apache-2.0
//! The four lines about a surface's triangles, their corners, edges and folds (`specs/freesurfer-surfio.md` §115, §116).

use larmorx_core::math;
use larmorx_core::x87::F80;
use larmorx_fs_core::Process;
use larmorx_fs_core::numbers::ListStats;
use larmorx_fs_surf::shape::{Four, Shape};

use super::text;

/// A vector and its length: in the x87's numbers, as FreeSurfer computes them, rounded to double precision at the end.
fn unit([x, y, z]: [F80; 3]) -> ([f64; 3], f64) {
    let long = (x * x + y * y + z * z).sqrt();
    if long == F80::ZERO {
        return ([0.0; 3], 0.0);
    }
    ([x, y, z].map(|c| (c / long).to_f64()), long.to_f64())
}

fn less(a: &Four, b: &Four) -> [F80; 3] {
    std::array::from_fn(|k| F80::from_f32(a[k]) - F80::from_f32(b[k]))
}

fn degrees(dot: f64) -> f64 {
    math::acos(dot) * 180.0 / std::f64::consts::PI
}

/// The lines, for a surface whose faces are measured.
pub(crate) fn tell(p: &mut Process, s: &Shape) {
    tell_after(p, s, Some(&s.at));
}

/// The same with the corners between the sides as they ran when the vertices were at `before`; without that they had no direction yet.
pub(crate) fn tell_after(p: &mut Process, s: &Shape, before: Option<&[Four]>) {
    let faces = s.mesh.faces();
    let at = |v: u32| &s.at[v as usize];
    let areas: Vec<f64> = s.face.iter().map(|f| f64::from(f[3])).collect();
    let normals: Vec<[f64; 3]> = faces
        .iter()
        .map(|f| {
            let (a, b) = (less(at(f[1]), at(f[0])), less(at(f[2]), at(f[1])));
            let n = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            n.map(|c| (c / long).to_f64())
        })
        .collect();
    let mut corners = Vec::with_capacity(3 * faces.len());
    for f in faces {
        // each side from its lower vertex to its higher one
        let sides: [([f64; 3], bool); 3] = std::array::from_fn(|k| {
            let (a, b) = (f[k], f[(k + 1) % 3]);
            let was = |v: u32| before.map_or(&[0.0; 4], |b| &b[v as usize]);
            (unit(less(was(a.max(b)), was(a.min(b)))).0, a < b)
        });
        for k in 0..3 {
            let ((u1, up1), (u2, up2)) = (sides[k], sides[(k + 2) % 3]);
            let sign = |up: bool| if up { 1.0 } else { -1.0 };
            // (the second side leads into this corner)
            let (d1, d2) = (sign(up1), sign(!up2));
            let mut dot = (u1[0] * d1) * (u2[0] * d2) + 0.0;
            dot += (u1[1] * d1) * (u2[1] * d2);
            dot += (d2 * u2[2]) * (d1 * u1[2]);
            corners.push(degrees(dot));
        }
    }
    let (mut lengths, mut folds) = (Vec::new(), Vec::new());
    for v in 0..s.vertices() as u32 {
        for &w in s.rings.within(v as usize, 1) {
            if w < v {
                continue;
            }
            lengths.push(unit(less(at(w), at(v))).1);
            let mut both = s.mesh.corners().of(v as usize).iter().map(|c| c.face());
            let mut next = || both.find(|&f| faces[f].contains(&w)).unwrap_or(0);
            let (a, b) = (normals[next()], normals[next()]);
            // (added up in the x87's numbers: observed where two faces lie nearly in one plane)
            let [x, y, z]: [F80; 3] =
                std::array::from_fn(|k| F80::from_f64(a[k]) * F80::from_f64(b[k]));
            let dot = (x + y + z).to_f64();
            folds.push(degrees(dot.clamp(-1.0, 1.0)));
        }
    }
    for (name, list) in [
        ("Area   ", &areas),
        ("Corner ", &corners),
        ("Edge   ", &lengths),
        ("Hinge  ", &folds),
    ] {
        if let ListStats::Stats([n, mean, spread, low, high]) =
            p.dlist_stats(Some(list), list.len() as i32)
        {
            p.put_out(
                format!(
                    "{name}{:7} {} {} {} {}\n",
                    n as i64,
                    text("%8.5f", mean),
                    text("%8.5f", spread),
                    text("%8.6f", low),
                    text("%8.4f", high)
                )
                .as_bytes(),
            );
        }
    }
}
