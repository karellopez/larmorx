// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-metric-fill-holes` (`AlgorithmMetricFillHoles`) and `-metric-remove-islands`
//! (`AlgorithmMetricRemoveIslands`): the largest connected part of a region, or of what is outside.

use larmorx_core::defects::WB_20;
use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use super::{Call, Command, Data};
use crate::Error;
use crate::files::metric::MetricFile;
use crate::params::{Kind, Level};
use crate::resampling::vertex_areas;
use crate::topology::{Neighbours, edges};

pub(super) const FILL_HOLES: Command = Command {
    switch: "-metric-fill-holes",
    short: "FILL HOLES IN AN ROI METRIC",
    level,
    prose: "Finds all connected areas that are not included in the ROI, and writes ones into all \
            but the largest one, in terms of surface area.",
    run: |call| run(call, false),
};

pub(super) const REMOVE_ISLANDS: Command = Command {
    switch: "-metric-remove-islands",
    short: "REMOVE ISLANDS FROM AN ROI METRIC",
    level,
    prose: "Finds all connected areas in the ROI, and zeros out all but the largest one, in terms \
            of surface area.",
    run: |call| run(call, true),
};

fn level() -> Level {
    Level::new()
        .input(
            Kind::Surface,
            "surface",
            "the surface to use for neighbor information",
        )
        .input(Kind::Metric, "metric-in", "the input ROI metric")
        .output(Kind::Metric, "metric-out", "the output ROI metric")
        .option(
            "-corrected-areas",
            "vertex areas to use instead of computing them from the surface",
            Level::new().input(
                Kind::Metric,
                "area-metric",
                "the corrected vertex areas, as a metric",
            ),
        )
}

/// The connected parts of the vertices that `belongs` takes, each with its area, by their first
/// vertex.
fn parts(
    vertices: usize,
    neighbours: &Neighbours,
    areas: &[f32],
    belongs: impl Fn(usize) -> bool,
) -> Vec<(f32, Vec<u32>)> {
    let mut parts = Vec::new();
    let mut used = vec![false; vertices];
    let mut stack = Vec::new();
    for first in 0..vertices {
        if used[first] || !belongs(first) {
            continue;
        }
        used[first] = true;
        // (the area adds up from 0 in the order the vertices are found in)
        let (mut area, mut members) = (0.0 + areas[first], vec![first as u32]);
        stack.push(first);
        while let Some(v) = stack.pop() {
            for &w in neighbours.of(v) {
                let w = w as usize;
                if !used[w] && belongs(w) {
                    used[w] = true;
                    members.push(w as u32);
                    area += areas[w];
                    stack.push(w);
                }
            }
        }
        parts.push((area, members));
    }
    parts
}

/// The part with the largest area, the first one among equals. `cut`: every area but the first one
/// as a whole number (WB-20).
fn largest(parts: &[(f32, Vec<u32>)], cut: bool) -> Option<usize> {
    let mut best = (parts.first()?.0, 0);
    for (k, (area, _)) in parts.iter().enumerate().skip(1) {
        let area = if cut { whole(*area) } else { *area };
        if area > best.0 {
            best = (area, k);
        }
    }
    Some(best.1)
}

/// A number cut to an `int` as x86-64 does it: what does not fit is the smallest one.
fn whole(v: f32) -> f32 {
    let fits = v > -2_147_483_904.0 && v < 2_147_483_648.0;
    (if fits { v as i32 } else { i32::MIN }) as f32
}

fn run(call: &mut Call<'_, '_>, inside: bool) -> Result<(), Error> {
    let surface = call.take_surface("surface");
    let metric = call.take_metric("metric-in");
    let vertices = surface.vertices();
    let given = call
        .args
        .option("-corrected-areas")
        .is_some()
        .then(|| call.take_metric("-corrected-areas/area-metric"));
    if metric.vertices() != vertices {
        return Err(Error::new(
            "metric file has different number of nodes than the surface",
        ));
    }
    let areas = match given {
        None => vertex_areas(&surface),
        Some(areas) if areas.vertices() != vertices => {
            return Err(Error::new(
                "corrected vertex area metric file has different number of nodes than the surface",
            ));
        }
        Some(mut areas) => areas.take_column(0),
    };
    let neighbours = Neighbours::new(vertices, &edges(vertices, surface.triangles()));
    let fix = call.env.mode.fix();
    let column = |k: usize| {
        let roi = metric.column(k);
        let parts = parts(vertices, &neighbours, &areas, |v| (roi[v] > 0.0) == inside);
        let [cut, right] = [true, false].map(|cut| largest(&parts, cut));
        let mut values = vec![f32::from(u8::from(!inside)); vertices];
        if let Some(best) = if fix { right } else { cut } {
            for &v in &parts[best].1 {
                values[v as usize] = f32::from(u8::from(inside));
            }
        }
        (values, cut != right)
    };
    let columns: Vec<(Vec<f32>, bool)> = with_threads(resolve_threads(call.env.threads), || {
        (0..metric.columns()).into_par_iter().map(column).collect()
    })
    .map_err(|e| Error::new(e.to_string()))?;
    let changed = columns.iter().filter(|c| c.1).count();
    if changed > 0 {
        let s = if changed == 1 { "" } else { "s" };
        call.log.defect(&WB_20, format!("{changed} column{s}"));
    }
    let columns = columns.into_iter().map(|c| c.0).collect();
    let mut out = MetricFile::from_columns(columns, vertices, metric.structure());
    for k in 0..metric.columns() {
        out.name_column(k, metric.column_name(k));
    }
    call.set_output("metric-out", Data::Metric(out));
    Ok(())
}
