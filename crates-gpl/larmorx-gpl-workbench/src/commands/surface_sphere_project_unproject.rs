// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-surface-sphere-project-unproject` (`AlgorithmSurfaceSphereProjectUnproject`).

use larmorx_core::defects::{UpstreamDefects, WB_11};
use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use super::{Call, Command, Data};
use crate::Error;
use crate::closest::{Barycentric, Closest, Scratch};
use crate::files::surface::SurfaceFile;
use crate::maths::{Vec3, add, length, normalize, scale};
use crate::params::{Kind, Level};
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

/// Whether the vertices are at one distance from the origin, to a thousandth (`checkSphere`).
fn is_sphere(surface: &SurfaceFile) -> Result<bool, Error> {
    let (mut least, mut most) = (f32::MAX, 0.0f32);
    for p in surface.coordinates().as_chunks().0 {
        let r = length(*p);
        if r.is_nan() {
            return Err(Error::new("found NaN coordinate in an input sphere"));
        }
        least = least.min(r);
        most = most.max(r);
    }
    Ok(least * 1.001 > most)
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
    let other = match mode {
        UpstreamDefects::Fix => UpstreamDefects::Reproduce,
        UpstreamDefects::Reproduce => UpstreamDefects::Fix,
    };
    let threads = resolve_threads(call.env.threads);
    let changed = with_threads(threads, || {
        for s in [&mut sphere, &mut project, &mut unproject] {
            bring_to_radius(s.coordinates_mut());
        }
        let closest = Closest::new(project.coordinates(), project.triangle_list());
        // WB-11 is rare: both answers are looked for only where it can change one
        let doubtful = closest.has_first_edge_without_length();
        let changed = sphere
            .coordinates_mut()
            .par_chunks_mut(3 * AT_A_TIME)
            .map_init(Scratch::default, |scratch, points| {
                let mut changed = 0;
                for p in points.as_chunks_mut::<3>().0 {
                    let found = closest.barycentric(*p, scratch, mode);
                    changed += usize::from(
                        doubtful && !same(&found, &closest.barycentric(*p, scratch, other)),
                    );
                    let corner = |k: usize| {
                        let at = 3 * found.vertices[k] as usize;
                        let c = &unproject.coordinates()[at..at + 3];
                        scale([c[0], c[1], c[2]], found.weights[k])
                    };
                    *p = add(add(corner(0), corner(1)), corner(2));
                }
                changed
            })
            .sum::<usize>();
        bring_to_radius(sphere.coordinates_mut());
        changed
    })
    .map_err(|e| Error::new(e.to_string()))?;
    if changed > 0 {
        let what = if changed == 1 { "vertex" } else { "vertices" };
        call.log.defect(&WB_11, format!("{changed} {what}"));
    }
    sphere.set_structure(unproject.structure());
    call.set_output("sphere-out", Data::Surface(sphere));
    Ok(())
}
