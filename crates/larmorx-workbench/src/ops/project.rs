// SPDX-License-Identifier: Apache-2.0
//! `-surface-sphere-project-unproject`: a sphere moved as a registration moved another one
//! (`specs/wb-surface-sphere-project-unproject.md`).

use larmorx_core::defects;
use rayon::prelude::*;

use crate::mesh::same_mesh;
use crate::metadata::STRUCTURE;
use crate::nearest::{Flat, Nearest, Spot};
use crate::report::{Failure, Report};
use crate::spheres::{NoSphere, RADIUS, check, scaled};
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
    let points = scaled(&sphere.points);
    let (before, after) = (scaled(&to.points), scaled(&from.points));
    let triangles = &to.triangles;
    let find = |flat| Nearest::new(&before, triangles, flat).all(&points);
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
    let mut out = places(&find(Flat::Edges));
    // WB-11: triangles that Workbench takes for half-lines
    if triangles
        .iter()
        .any(|t| before[t[0] as usize] == before[t[1] as usize])
    {
        let other = places(&find(Flat::HalfLine));
        let changed = out
            .iter()
            .zip(&other)
            .filter(|(a, b)| !a.iter().zip(*b).all(|(x, y)| (x - y).abs() <= 1e-3))
            .count();
        if changed > 0 {
            report.defect(
                &defects::WB_11,
                format!("{changed} vertices go to another place"),
            );
            if !report.fix() {
                out = other;
            }
        }
    }
    sphere.points = out;
    sphere.points_metadata.set(STRUCTURE, from.structure());
    Ok(sphere)
}
