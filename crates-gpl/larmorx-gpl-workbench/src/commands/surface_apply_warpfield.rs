// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-surface-apply-warpfield` (`AlgorithmSurfaceApplyWarpfield`, `WarpfieldFile`).

use std::path::Path;

use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use super::{Call, Command, Data};
use crate::Error;
use crate::files::nifti::Header;
use crate::files::source::{Interpolation, SourceVolume};
use crate::log::Events;
use crate::maths::{Matrix, Vec3, add, scale, sub};
use crate::params::{Kind, Level};

pub(super) const COMMAND: Command = Command {
    switch: "-surface-apply-warpfield",
    short: "APPLY WARPFIELD TO SURFACE FILE",
    level,
    prose: include_str!("../text/surface-apply-warpfield.txt"),
    run,
};

fn level() -> Level {
    Level::new()
        .input(Kind::Surface, "in-surf", "the surface to transform")
        .input(Kind::Text, "warpfield", "the INVERSE warpfield")
        .output(Kind::Surface, "out-surf", "the output transformed surface")
        .option(
            "-fnirt",
            "MUST be used if using a fnirt warpfield",
            Level::new().input(Kind::Text, "forward-warp", "the forward warpfield"),
        )
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let mut surface = call.take_surface("in-surf");
    let warp = call.args.text("warpfield").to_owned();
    let forward = call
        .args
        .option("-fnirt")
        .map(|o| o.text("forward-warp").to_owned());
    let (env, threads) = (call.env, resolve_threads(call.env.threads));
    let moved = call.with_events(|events| {
        with_threads(threads, || {
            let field = Field::read(&env.dir, &warp, forward.as_deref(), events)?;
            field.moved(surface.coordinates().as_chunks::<3>().0, events)
        })
        .map_err(|e| Error::new(e.to_string()))?
    })?;
    surface
        .coordinates_mut()
        .copy_from_slice(moved.as_flattened());
    call.set_output("out-surf", Data::Surface(surface));
    Ok(())
}

/// A field of displacements in millimetres, one map for each axis.
struct Field {
    volume: SourceVolume,
    /// For FNIRT's field.
    fsl: Option<FromFsl>,
}

/// From FNIRT's coordinates to millimetres.
struct FromFsl {
    /// The field's own grid in FSL's coordinates.
    grid: Matrix,
    /// From FSL's coordinates of the image the field leads to.
    to_space: Matrix,
}

/// A volume's matrix to millimetres and to FSL's coordinates.
fn matrices(dir: &Path, name: &str, events: &mut Events) -> Result<[Matrix; 2], Error> {
    let (header, input) = Header::open(dir, name, events)?;
    let sform = header.sform(events);
    let fsl = header.fsl_space(events);
    input.close(events);
    Ok([sform, fsl?])
}

/// The sum of a matrix's columns, each times one of `v`, and its last one.
fn along(m: &Matrix, v: Vec3) -> Vec3 {
    let [x, y, z, offset] = m.columns();
    add(
        add(add(scale(x, v[0]), scale(y, v[1])), scale(z, v[2])),
        offset,
    )
}

impl Field {
    fn read(
        dir: &Path,
        warp: &str,
        forward: Option<&str>,
        events: &mut Events,
    ) -> Result<Field, Error> {
        let fsl = match forward {
            None => None,
            Some(forward) => {
                let [_, grid] = matrices(dir, warp, events)?;
                let [sform, fsl] = matrices(dir, forward, events)?;
                Some(FromFsl {
                    grid,
                    to_space: sform.times(&fsl.inverse()),
                })
            }
        };
        let volume = SourceVolume::read(dir, warp, events)?;
        let wrong = |what: &str| Err(Error::new(format!("volume file '{warp}' has {what}")));
        if volume.maps != 3 {
            return wrong("the wrong number of subvolumes for a warpfield");
        }
        if volume.components != 1 {
            return wrong("multiple components, which is not allowed in a warpfield");
        }
        Ok(Field { volume, fsl })
    }

    /// The points with the displacements at each.
    fn moved(mut self, points: &[Vec3], events: &mut Events) -> Result<Vec<Vec3>, Error> {
        if let Some(fsl) = self.fsl.take() {
            self.volume.displace(|voxel, given, place| {
                let own = along(&fsl.grid, voxel);
                sub(along(&fsl.to_space, add(own, given)), place)
            });
        }
        let space = &self.volume.space;
        let maps = [0, 1, 2].map(|map| {
            self.volume
                .sampler(map, 0, Interpolation::Trilinear, events)
        });
        points
            .par_iter()
            .with_min_len(1024)
            .map(|&p| {
                let at = space.to_index(p);
                let first = maps[0].inside(at).ok_or_else(|| {
                    Error::new("surface exceeds the bounding box of the warpfield")
                })?;
                Ok(add(p, [first, maps[1].at(at), maps[2].at(at)]))
            })
            .collect()
    }
}
