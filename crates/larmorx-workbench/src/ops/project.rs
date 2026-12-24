// SPDX-License-Identifier: Apache-2.0
//! `-surface-sphere-project-unproject`: a sphere moved as a registration moved another one
//! (`specs/wb-surface-sphere-project-unproject.md`).

use larmorx_core::defects;
use rayon::prelude::*;

use crate::mesh::same_mesh;
use crate::metadata::STRUCTURE;
use crate::nearest::{Flat, Nearest, Spot};
use crate::report::{Failure, Report};
use crate::spheres::{NoSphere, RADIUS, check, scaled_by_length};
use crate::surface::Surface;

/// Points whose places a thread works out at a time.
const SOME: usize = 1 << 12;

/// `sphere` where the registration from `to` to `from`, two spheres of one mesh, takes it.
pub fn project_unproject(
    mut sphere: Surface,
    to: &Surface,
    from: &Surface,
    report: &mut Report,
) -> Result<Surface, Failure> {
    if !same_mesh(to, from) {
        return Err(Failure::new(
            "projection sphere and unprojection sphere do not have vertex correspondence",
        ));
    }
    for points in [&sphere.points, &to.points, &from.points] {
        check(points).map_err(|why| {
            Failure::new(match why {
                NoSphere::Nan => "found NaN coordinate in an input sphere",
                NoSphere::Uneven => "all inputs must be spheres centered around the origin",
            })
        })?;
    }
    let points = scaled_by_length(&sphere.points);
    let (before, after) = (scaled_by_length(&to.points), scaled_by_length(&from.points));
    let triangles = &to.triangles;
    let place = |s: &Spot| {
        let corners = triangles[s.triangle as usize].map(|v| after[v as usize].map(f64::from));
        let p: [f64; 3] = std::array::from_fn(|k| {
            (0..3)
                .map(|i| f64::from(s.weights[i]) * corners[i][k])
                .sum()
        });
        let length = p.iter().map(|v| v * v).sum::<f64>().sqrt();
        p.map(|v| (v / length * f64::from(RADIUS)) as f32)
    };
    let places = |spots: &[Spot]| -> Vec<[f32; 3]> {
        spots.par_iter().with_min_len(SOME).map(place).collect()
    };
    let tree = Nearest::new(&before, triangles, Flat::Edges);
    if tree.crowded() {
        report.defect(
            &defects::WB_19,
            "a surface has 50 or more triangles at one place",
        );
    }
    let mut out = places(&tree.all(&points));
    if tree.odd() {
        let tree = Nearest::new(&before, triangles, Flat::AsFound);
        let spots = tree.all(&points);
        let other = places(&spots);
        let apart =
            |a: &[f32; 3], b: &[f32; 3]| !a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-4);
        let changed = out.iter().zip(&other).filter(|(a, b)| apart(a, b)).count();
        if changed > 0 {
            for (defect, n) in [&defects::WB_11, &defects::WB_25]
                .into_iter()
                .zip(tree.beyond(&spots))
            {
                if n > 0 {
                    report.defect(defect, format!("{changed} vertices go to another place"));
                }
            }
            if !report.fix() {
                out = other;
            }
        }
    }
    sphere.points = out;
    sphere.points_metadata.set(STRUCTURE, from.structure());
    Ok(sphere)
}
