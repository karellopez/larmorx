// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-surface-sphere-project-unproject` (`AlgorithmSurfaceSphereProjectUnproject`).

use larmorx_core::defects::{WB_11, WB_19};
use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use super::{Call, Command, Data};
use crate::Error;
use crate::closest::Barycentric;
use crate::maths::{Vec3, add, normalize, scale};
use crate::params::{Kind, Level};
use crate::quick::{Needs, Quick, QuickScratch, other_mode};
use crate::resampling::is_sphere;
use crate::topology::same_mesh;

/// The radius the spheres are brought to.
const RADIUS: f32 = 100.0;
/// How many vertices a thread takes at a time.
const AT_A_TIME: usize = 1024;

pub(super) const COMMAND: Command = Command {
    switch: "-surface-sphere-project-unproject",
    short: "COPY REGISTRATION DEFORMATIONS TO DIFFERENT SPHERE",
    level,
    prose: include_str!("../text/surface-sphere-project-unproject.txt"),
    run,
};

fn level() -> Level {
    Level::new()
        .input(
            Kind::Surface,
            "sphere-in",
            "a sphere with the desired output mesh, to apply the deformations to",
        )
        .input(
            Kind::Surface,
            "sphere-project-to",
            "<sphere-unproject-from>, but 'before' the deformation that is desired, i.e., is \
             aligned with <sphere-in>",
        )
        .input(
            Kind::Surface,
            "sphere-unproject-from",
            "<sphere-project-to>, deformed to the desired output registration",
        )
        .output(
            Kind::Surface,
            "sphere-out",
            "<sphere-in> after the deformations are applied",
        )
}

/// Whether two answers are the same number for number.
fn same(a: &Barycentric, b: &Barycentric) -> bool {
    a.vertices == b.vertices && a.weights.map(f32::to_bits) == b.weights.map(f32::to_bits)
}

/// Puts every vertex at the radius (`changeRadius`).
fn bring_to_radius(coordinates: &mut [f32]) {
    coordinates
        .par_chunks_mut(3 * AT_A_TIME)
        .flat_map_iter(|c| c.as_chunks_mut::<3>().0)
        .for_each(|p: &mut Vec3| *p = scale(normalize(*p).0, RADIUS));
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let mut sphere = call.take_surface("sphere-in");
    let mut project = call.take_surface("sphere-project-to");
    let mut unproject = call.take_surface("sphere-unproject-from");
    if !same_mesh(&project, &unproject) {
        return Err(Error::new(
            "projection sphere and unprojection sphere do not have vertex correspondence",
        ));
    }
    if !(is_sphere(&sphere)? && is_sphere(&project)? && is_sphere(&unproject)?) {
        return Err(Error::new(
            "all inputs must be spheres centered around the origin",
        ));
    }
    let mode = call.env.mode;
    let threads = resolve_threads(call.env.threads);
    let (changed, endless) = with_threads(threads, || {
        for s in [&mut sphere, &mut project, &mut unproject] {
            bring_to_radius(s.coordinates_mut());
        }
        let (points, triangles) = (project.coordinates(), project.triangle_list());
        let quick = Quick::new(points, triangles, mode);
        let other = quick
            .closest()
            .has_first_edge_without_length()
            .then(|| Quick::new(points, triangles, other_mode(mode)));
        let changed = sphere
            .coordinates_mut()
            .par_chunks_mut(3 * AT_A_TIME)
            .map_init(
                <(QuickScratch, QuickScratch)>::default,
                |scratch, points| {
                    let mut changed = 0;
                    for p in points.as_chunks_mut::<3>().0 {
                        let (d, found) = quick.barycentric(*p, Needs::Triangle, &mut scratch.0);
                        if let Some(other) = &other
                            && quick.depends_on_collapsed(*p, d)
                        {
                            let theirs = other.barycentric(*p, Needs::Triangle, &mut scratch.1).1;
                            changed += usize::from(!same(&found, &theirs));
                        }
                        let corner = |k: usize| {
                            let at = 3 * found.vertices[k] as usize;
                            let c = &unproject.coordinates()[at..at + 3];
                            scale([c[0], c[1], c[2]], found.weights[k])
                        };
                        *p = add(add(corner(0), corner(1)), corner(2));
                    }
                    changed
                },
            )
            .sum::<usize>();
        bring_to_radius(sphere.coordinates_mut());
        (changed, quick.closest().is_endless())
    })
    .map_err(|e| Error::new(e.to_string()))?;
    if endless {
        call.log.defect(&WB_19, "");
    }
    if changed > 0 {
        let what = if changed == 1 { "vertex" } else { "vertices" };
        call.log.defect(&WB_11, format!("{changed} {what}"));
    }
    sphere.set_structure(unproject.structure());
    call.set_output("sphere-out", Data::Surface(sphere));
    Ok(())
}
