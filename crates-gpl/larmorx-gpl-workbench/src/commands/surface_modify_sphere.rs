// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-surface-modify-sphere` (`AlgorithmSurfaceModifySphere`).

use super::{Call, Command, Data};
use crate::Error;
use crate::maths::{as_x86, length, sub};
use crate::params::{Kind, Level};

/// How much farther than the nearest vertex the farthest may be before a sphere counts as odd.
const TOLERANCE: f32 = 1.05;

pub(super) const COMMAND: Command = Command {
    switch: "-surface-modify-sphere",
    short: "CHANGE RADIUS AND OPTIONALLY RECENTER A SPHERE",
    level,
    prose: "This command may be useful if you have used -surface-resample to resample a sphere, \
            which can suffer from problems generally not present in \
            -surface-sphere-project-unproject.  If the sphere should already be centered around the \
            origin, using -recenter may still shift it slightly before changing the radius, which \
            is likely to be undesireable.\n\nIf <sphere-in> is not close to spherical, or not \
            centered around the origin and -recenter is not used, a warning is printed.",
    run,
};

fn level() -> Level {
    Level::new()
        .input(Kind::Surface, "sphere-in", "the sphere to modify")
        .input(
            Kind::Double,
            "radius",
            "the radius the output sphere should have",
        )
        .output(Kind::Surface, "sphere-out", "the output sphere")
        .option(
            "-recenter",
            "recenter the sphere by means of the bounding box",
            Level::new(),
        )
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let mut sphere = call.take_surface("sphere-in");
    let radius = call.args.double("radius") as f32;
    let recenter = call.args.option("-recenter").is_some();
    let centre = if recenter {
        let (low, high) = sphere.bounds();
        std::array::from_fn(|i| (f64::from(low[i] + high[i]) * 0.5) as f32)
    } else {
        [0.0; 3]
    };
    let mut sizes: Option<(f32, f32)> = None;
    let (mut at_origin, mut no_number) = (false, false);
    for p in sphere.coordinates_mut().as_chunks_mut::<3>().0 {
        let from = sub(*p, centre);
        let r = length(from);
        if r == 0.0 || r.is_nan() {
            *p = [radius, 0.0, 0.0];
            let (said, what) = if r == 0.0 {
                (
                    &mut at_origin,
                    "found at least one vertex at origin, moved to +x position",
                )
            } else {
                (
                    &mut no_number,
                    "found at least one NaN vertex, moved to +x position",
                )
            };
            if !std::mem::replace(said, true) {
                call.log.warning(what);
            }
            continue;
        }
        let factor = as_x86(radius / r, [radius, r]);
        *p = from.map(|v| as_x86(v * factor, [v, factor]));
        sizes = Some(match sizes {
            None => (r, r),
            Some((least, most)) => (
                if r < least { r } else { least },
                if r > most { r } else { most },
            ),
        });
    }
    let Some((least, most)) = sizes else {
        return Err(Error::new(
            "all vertices were located at the origin, aborting",
        ));
    };
    if least * TOLERANCE < most {
        call.log.warning(if recenter {
            "input sphere is unusually irregular, inspect the input"
        } else {
            "input sphere is either unusually irregular or not centered, inspect the input"
        });
    }
    call.set_output("sphere-out", Data::Surface(sphere));
    Ok(())
}
