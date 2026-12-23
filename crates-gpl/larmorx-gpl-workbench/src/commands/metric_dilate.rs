// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-metric-dilate` (`AlgorithmMetricDilate`).

use larmorx_core::defects::{WB_21, WB_22};
use larmorx_core::math::Libm;
use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use super::{Call, Command, Data};
use crate::Error;
use crate::dilation::{Dilation, Method, Request};
use crate::files::metric::MetricFile;
use crate::params::{Kind, Level};

pub(super) const COMMAND: Command = Command {
    switch: "-metric-dilate",
    short: "DILATE A METRIC FILE",
    level,
    prose: include_str!("../text/metric-dilate.txt"),
    run,
};

fn level() -> Level {
    let one =
        |kind: Kind, name: &'static str, text: &'static str| Level::new().input(kind, name, text);
    Level::new()
        .input(Kind::Metric, "metric", "the metric to dilate")
        .input(Kind::Surface, "surface", "the surface to compute on")
        .input(Kind::Double, "distance", "distance in mm to dilate")
        .output(Kind::Metric, "metric-out", "the output metric")
        .option(
            "-bad-vertex-roi",
            "specify an roi of vertices to overwrite, rather than vertices with value zero",
            one(
                Kind::Metric,
                "roi-metric",
                "metric file, positive values denote vertices to have their values replaced",
            )
            .option(
                "-match-maps",
                "each map of the data file has a corresponding map in the bad vertex roi file",
                Level::new(),
            ),
        )
        .option(
            "-data-roi",
            "specify an roi of where there is data",
            one(
                Kind::Metric,
                "roi-metric",
                "metric file, positive values denote vertices that have data",
            ),
        )
        .option(
            "-column",
            "select a single column to dilate",
            one(Kind::Text, "column", "the column number or name"),
        )
        .option(
            "-nearest",
            "use the nearest good value instead of a weighted average",
            Level::new(),
        )
        .option(
            "-linear",
            "fill in values with linear interpolation along strongest gradient",
            Level::new(),
        )
        .option(
            "-exponent",
            "use a different exponent in the weighting function",
            one(
                Kind::Double,
                "exponent",
                "exponent 'n' to use in (area / (distance ^ n)) as the weighting function (default \
                 6)",
            ),
        )
        .option(
            "-corrected-areas",
            "vertex areas to use instead of computing them from the surface",
            one(
                Kind::Metric,
                "area-metric",
                "the corrected vertex areas, as a metric",
            ),
        )
        .option(
            "-legacy-cutoff",
            "use the v1.3.2 method of choosing how many vertices to use when calulating the \
             dilated value with weighted method",
            Level::new(),
        )
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let metric = call.take_metric("metric");
    let surface = call.take_surface("surface");
    let distance = call.args.double("distance") as f32;
    let given = |call: &mut Call<'_, '_>, switch: &str, name: &str| {
        let is_there = call.args.option(switch).is_some();
        is_there.then(|| call.take_metric(&format!("{switch}/{name}")))
    };
    let bad = given(call, "-bad-vertex-roi", "roi-metric");
    let matched = call
        .args
        .option("-bad-vertex-roi")
        .is_some_and(|o| o.option("-match-maps").is_some());
    let data = given(call, "-data-roi", "roi-metric");
    let column = match call.args.option("-column") {
        None => None,
        Some(option) => Some(
            metric
                .column_index(option.text("column"))
                .ok_or_else(|| Error::new("invalid column specified"))?,
        ),
    };
    let method = match (
        call.args.option("-nearest").is_some(),
        call.args.option("-linear").is_some(),
    ) {
        (true, true) => {
            return Err(Error::new(
                "-nearest and -linear may not be specified together",
            ));
        }
        (true, false) => Method::Nearest,
        (false, true) => Method::Linear,
        (false, false) => Method::Weighted,
    };
    let exponent = call
        .args
        .option("-exponent")
        .map_or(6.0, |o| o.double("exponent") as f32);
    let areas = given(call, "-corrected-areas", "area-metric");
    let old_cutoff = call.args.option("-legacy-cutoff").is_some();

    let vertices = surface.vertices();
    let fits = |metric: Option<&MetricFile>, text: &str| match metric {
        Some(m) if m.vertices() != vertices => Err(Error::new(text)),
        _ => Ok(()),
    };
    fits(
        Some(&metric),
        "surface and metric number of vertices do not match",
    )?;
    fits(
        bad.as_ref(),
        "bad vertex roi number of vertices does not match",
    )?;
    let maps = bad.as_ref().map_or(0, MetricFile::columns);
    if matched && maps != metric.columns() {
        // WB-22: the original has this check where it is never reached; it reads the column when
        // the region has it
        call.log.defect(&WB_22, "");
        if call.env.mode.fix() || column.is_none_or(|k| k >= maps) {
            return Err(Error::new(
                "match bad vertex maps was specified, but the number of maps in the bad vertex \
                 roi file doesn't match the number of maps in the data",
            ));
        }
    }
    fits(data.as_ref(), "data roi number of vertices does not match")?;
    fits(
        areas.as_ref(),
        "corrected areas metric number of vertices does not match",
    )?;
    if distance < 0.0 {
        return Err(Error::new("distance cannot be negative"));
    }
    if matched && column.is_none() {
        // the original takes the region's map -1
        call.log.defect(&WB_21, "");
    }
    let columns = column.map_or(0..metric.columns(), |k| k..k + 1);
    let request = Request {
        surface: &surface,
        distance,
        method,
        exponent,
        areas: areas.as_ref().map(|m| m.column(0)),
        old_cutoff,
        data: data.as_ref().map(|m| m.column(0)),
    };
    let libm = Libm::quiet(call.env.mode);
    let threads = resolve_threads(call.env.threads);
    let new = with_threads(threads, || {
        let dilation = Dilation::new(request, libm);
        match &bad {
            Some(bad) if method != Method::Linear && !matched => {
                let sources = dilation.sources(bad.column(0));
                columns
                    .clone()
                    .into_par_iter()
                    .map(|k| sources.applied(metric.column(k)))
                    .collect()
            }
            _ => {
                let columns: Vec<_> = columns
                    .clone()
                    .map(|k| {
                        let bad = bad.as_ref();
                        let bad = bad.map(|m| m.column(if matched { k } else { 0 }));
                        (metric.column(k), bad)
                    })
                    .collect();
                dilation.columns(&columns)
            }
        }
    })
    .map_err(|e| Error::new(e.to_string()))?;
    let mut out = MetricFile::from_columns(new, vertices, surface.structure());
    for (to, k) in columns.enumerate() {
        out.describe_column(to, metric.column_name(k), metric.palette(k));
    }
    call.set_output("metric-out", Data::Metric(out));
    Ok(())
}
