// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-surface-apply-affine` (`AlgorithmSurfaceApplyAffine`).

use super::{Call, Command, Data};
use crate::Error;
use crate::files::affine::{read_flirt, read_world};
use crate::maths::{add, scale};
use crate::params::{Kind, Level};

pub(super) const COMMAND: Command = Command {
    switch: "-surface-apply-affine",
    short: "APPLY AFFINE TRANSFORM TO SURFACE FILE",
    level,
    prose: "For flirt matrices, you must use the -flirt option, because flirt matrices are not a \
            complete description of the coordinate transform they represent.  If the -flirt option \
            is not present, the affine must be a nifti 'world' affine, which can be obtained with \
            the -convert-affine command, or aff_conv from the 4dfp suite.",
    run,
};

fn level() -> Level {
    Level::new()
        .input(Kind::Surface, "in-surf", "the surface to transform")
        .input(Kind::Text, "affine", "the affine file")
        .output(Kind::Surface, "out-surf", "the output transformed surface")
        .option(
            "-flirt",
            "MUST be used if affine is a flirt affine",
            Level::new()
                .input(
                    Kind::Text,
                    "source-volume",
                    "the source volume used when generating the affine",
                )
                .input(
                    Kind::Text,
                    "target-volume",
                    "the target volume used when generating the affine",
                ),
        )
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let mut surface = call.take_surface("in-surf");
    let affine = call.args.text("affine").to_owned();
    let dir = &call.env.dir;
    let flirt = call.args.option("-flirt").map(|o| {
        (
            o.text("source-volume").to_owned(),
            o.text("target-volume").to_owned(),
        )
    });
    let matrix = call.with_events(|events| match &flirt {
        Some((source, target)) => read_flirt(dir, &affine, source, target, events),
        None => read_world(dir, &affine, events),
    })?;
    let [x, y, z, offset] = matrix.columns();
    for p in surface.coordinates_mut().chunks_exact_mut(3) {
        let moved = add(
            add(add(scale(x, p[0]), scale(y, p[1])), scale(z, p[2])),
            offset,
        );
        p.copy_from_slice(&moved);
    }
    call.set_output("out-surf", Data::Surface(surface));
    Ok(())
}
