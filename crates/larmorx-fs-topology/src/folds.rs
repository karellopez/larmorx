// SPDX-License-Identifier: Apache-2.0
//! The angle a surface is folded by along its edges, and the vertices of the edges it is folded sharply at
//! (`specs/freesurfer-surfio.md` §115, §120.4).

use larmorx_core::math;
use larmorx_core::x87::F80;
use larmorx_fs_core::Process;
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::filled;

/// An edge: its ends, the third corners of its two faces, and the faces.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Edge {
    pub vertices: [u32; 4],
    pub faces: [u32; 2],
}

/// Every edge of a closed surface; where one has not two faces FreeSurfer's list stops with a message: that edge as far as it is known, no
/// later one.
pub(crate) fn edges(p: &mut Process, mesh: &Mesh) -> Vec<Edge> {
    let (near, own, faces) = (mesh.neighbours(), mesh.corners(), mesh.faces());
    let mut all = Vec::with_capacity(faces.len() * 3 / 2);
    for v in 0..mesh.vertices() as u32 {
        for &w in near.of(v as usize) {
            if w < v {
                continue;
            }
            let both = own.of(v as usize).iter().map(|c| c.face() as u32);
            let mut both = both.filter(|&f| faces[f as usize].contains(&w));
            let mut e = Edge {
                vertices: [v, w, 0, 0],
                faces: [0; 2],
            };
            let mut n = 0;
            for (to, f) in e.faces.iter_mut().zip(both.by_ref()) {
                *to = f;
                n += 1;
            }
            let wrong = if n < 2 {
                Some(format!(
                    "ERROR: MRISedges(): not enough faces {v} {w} k={n}\n"
                ))
            } else {
                both.next().map(|third| {
                    let place = |u: u32, f: u32| {
                        let list = own.of(u as usize).iter();
                        list.map(|c| c.face() as u32)
                            .position(|g| g == f)
                            .unwrap_or(0)
                    };
                    let (i, j) = (place(v, third), place(w, third));
                    format!("ERROR: MRISedges(): too many faces: {v} {w} n={i}, m={j}, k=2\n")
                })
            };
            if let Some(t) = wrong {
                p.put_out(t.as_bytes());
                all.push(e);
                return all;
            }
            for k in 0..2 {
                let third = faces[e.faces[k] as usize]
                    .iter()
                    .find(|&&u| u != v && u != w);
                e.vertices[2 + k] = third.copied().unwrap_or(0);
            }
            all.push(e);
        }
    }
    all
}

/// The cosine of the angle between two faces' normals in the x87's numbers, as FreeSurfer has it.
fn cosine_x87(at: &[Four], f: &[u32; 3], g: &[u32; 3]) -> f64 {
    let normal = |f: &[u32; 3]| {
        let less = |a: u32, b: u32| -> [F80; 3] {
            let (a, b) = (&at[a as usize], &at[b as usize]);
            std::array::from_fn(|k| F80::from_f32(a[k]) - F80::from_f32(b[k]))
        };
        let (a, b) = (less(f[1], f[0]), less(f[2], f[1]));
        let c = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let long = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        c.map(|c| (c / long).to_f64())
    };
    let (a, b) = (normal(f), normal(g));
    let [x, y, z]: [F80; 3] = std::array::from_fn(|k| F80::from_f64(a[k]) * F80::from_f64(b[k]));
    (x + y + z).to_f64()
}

/// Which edges are folded by more than `sharp` degrees at the positions `at`.
pub(crate) fn sharp_edges(
    mesh: &Mesh,
    edges: &[Edge],
    at: &[Four],
    sharp: f64,
    threads: usize,
) -> Vec<bool> {
    // (nearly every edge is told in double precision; one that is within a hair of the angle in FreeSurfer's own numbers)
    const HAIR: f64 = 1e-11;
    let faces = mesh.faces();
    let normal: Vec<[f64; 3]> = filled(threads, faces.len(), |f| {
        let [a, b, c] = faces[f].map(|v| at[v as usize].map(f64::from));
        let (a, b): ([f64; 3], [f64; 3]) = (
            std::array::from_fn(|k| b[k] - a[k]),
            std::array::from_fn(|k| c[k] - b[k]),
        );
        let c = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let by = 1.0 / (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        c.map(|c| c * by)
    });
    let limit = if (0.0..=180.0).contains(&sharp) {
        math::cos(sharp.to_radians())
    } else {
        f64::NAN
    };
    filled(threads, edges.len(), |e| {
        let [f, g] = edges[e].faces.map(|f| f as usize);
        let (a, b) = (&normal[f], &normal[g]);
        let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        if (dot - limit).abs() > HAIR {
            return dot < limit;
        }
        let dot = cosine_x87(at, &faces[f], &faces[g]).clamp(-1.0, 1.0);
        math::acos(dot) * 180.0 / std::f64::consts::PI > sharp
    })
}
