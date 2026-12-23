// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-surface-affine-regression` (`AlgorithmSurfaceAffineRegression`).

use larmorx_core::defects::WB_17;

use super::{Call, Command};
use crate::Error;
use crate::files::affine::write_world;
use crate::files::surface::SurfaceFile;
use crate::maths::{Matrix, reduce};
use crate::params::{Kind, Level};
use crate::topology::same_mesh;

pub(super) const COMMAND: Command = Command {
    switch: "-surface-affine-regression",
    short: "REGRESS THE AFFINE TRANSFORM BETWEEN SURFACES ON THE SAME MESH",
    level,
    prose: "Use linear regression to compute an affine that minimizes the sum of squares of the \
            coordinate differences between the target surface and the warped source surface.  Note \
            that this has a bias to shrink the surface that is being warped.  The output is \
            written as a NIFTI 'world' matrix, see -convert-affine to convert it for use in other \
            software.",
    run,
};

fn level() -> Level {
    Level::new()
        .input(Kind::Surface, "source", "the surface to warp")
        .input(
            Kind::Surface,
            "target",
            "the surface to match the coordinates of",
        )
        .input(Kind::Text, "affine-out", "output - the output affine file")
}

/// The normal equations beside their right-hand sides: `source' source | source' target`, with a
/// column of ones behind the source's coordinates.
fn equations(source: &SurfaceFile, target: &SurfaceFile) -> [[f64; 7]; 4] {
    let (mut left, mut right) = ([[0.0f64; 4]; 4], [[0.0f64; 3]; 4]);
    let points = |s: &'_ SurfaceFile| s.coordinates().as_chunks::<3>().0.to_vec();
    for (s, t) in points(source).iter().zip(&points(target)) {
        for j in 0..3 {
            for k in 0..3 {
                left[j][k] += f64::from(s[j] * s[k]);
                right[k][j] += f64::from(t[j] * s[k]);
            }
            left[j][3] += f64::from(s[j]);
            left[3][j] += f64::from(s[j]);
            right[3][j] += f64::from(t[j]);
        }
        left[3][3] += 1.0;
    }
    std::array::from_fn(|r| {
        std::array::from_fn(|c| if c < 4 { left[r][c] } else { right[r][c - 4] })
    })
}

/// Whether the equations say nothing: a coordinate that is no number, or a source surface that lies
/// in a plane, where many affines are as good. (A surface a thirty-thousandth as thick as it is wide
/// still counts as one with a thickness.)
fn is_undetermined(equations: &[[f64; 7]; 4]) -> bool {
    let mut m = *equations;
    let whole: [f64; 4] = std::array::from_fn(|i| m[i][i]);
    if m.iter().flatten().any(|v| !v.is_finite()) {
        return true;
    }
    for i in 0..4 {
        let from = m[i];
        if from[i] <= whole[i] * 1e-9 {
            return true;
        }
        for row in &mut m[i + 1..] {
            let by = row[i] / from[i];
            row.iter_mut().zip(&from).for_each(|(v, f)| *v -= by * f);
        }
    }
    false
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let source = call.take_surface("source");
    let target = call.take_surface("target");
    let name = call.args.text("affine-out").to_owned();
    if !same_mesh(&target, &source) {
        return Err(Error::new("input surfaces must have vertex correspondence"));
    }
    let mut m = equations(&source, &target);
    if is_undetermined(&m) {
        call.log.defect(&WB_17, "");
        if call.log.fix() {
            return Err(Error::new(
                "the source surface lies in a plane or has vertices that are no numbers: no affine \
                 can be computed from it",
            ));
        }
    }
    reduce(&mut m);
    let mut out = Matrix::IDENTITY;
    for (i, row) in out.0[..3].iter_mut().enumerate() {
        *row = std::array::from_fn(|j| m[j][4 + i] as f32);
    }
    let dir = &call.env.dir;
    call.with_events(|events| write_world(dir, &name, &out, events))
}
