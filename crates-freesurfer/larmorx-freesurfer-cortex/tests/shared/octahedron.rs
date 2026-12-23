// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A closed surface with whole coordinates and any number of vertices, for the golden cases (the
//! same as `mris_ca_label_golden`'s).
#![allow(dead_code)]

use std::collections::BTreeMap;

/// The octahedron |x| + |y| + |z| = n: its lattice points and its triangles, turned outwards.
pub fn octahedron(n: i32) -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let mut index: BTreeMap<[i32; 3], i32> = BTreeMap::new();
    let mut points = Vec::new();
    let mut faces = Vec::new();
    for s in 0..8 {
        let sign = [1 - 2 * (s & 1), 1 - (s & 2), 1 - ((s & 4) >> 1)];
        let mut at = |a: i32, b: i32| {
            let p = [sign[0] * a, sign[1] * b, sign[2] * (n - a - b)];
            *index.entry(p).or_insert_with(|| {
                points.push(p);
                points.len() as i32 - 1
            })
        };
        let out = sign[0] * sign[1] * sign[2] > 0;
        let mut face = |f: [i32; 3]| faces.push(if out { f } else { [f[0], f[2], f[1]] });
        for a in 0..n {
            for b in 0..n - a {
                face([at(a, b), at(a + 1, b), at(a, b + 1)]);
                if a + b + 1 < n {
                    face([at(a + 1, b), at(a + 1, b + 1), at(a, b + 1)]);
                }
            }
        }
    }
    (points, faces)
}
