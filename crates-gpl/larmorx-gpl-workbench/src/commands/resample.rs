// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-metric-resample` (`AlgorithmMetricResample`) and `-surface-resample`
//! (`AlgorithmSurfaceResample`).

use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use super::{Call, Command, Data};
use crate::Error;
use crate::files::metric::MetricFile;
use crate::files::surface::SurfaceFile;
use crate::params::{Kind, Level};
use crate::resampling::{Areas, Method, Request, Resampling, vertex_areas};

pub(super) const METRIC: Command = Command {
    switch: "-metric-resample",
    short: "RESAMPLE A METRIC FILE TO A DIFFERENT MESH",
    level: metric_level,
    prose: include_str!("../text/metric-resample.txt"),
    run: run_metric,
};

pub(super) const SURFACE: Command = Command {
    switch: "-surface-resample",
    short: "RESAMPLE A SURFACE TO A DIFFERENT MESH",
    level: surface_level,
    prose: include_str!("../text/surface-resample.txt"),
    run: run_surface,
};

/// The metadata entry that says which file one is.
const UNIQUE_ID: &str = "UniqueID";
const AREA_SURFACES: &str = "-area-surfs";
const AREA_METRICS: &str = "-area-metrics";
const ANY_SHAPE: &str = "-bypass-sphere-check";

/// The two ways to give the vertices' areas; `kind` is what the areas' surfaces are called.
fn area_options(level: Level, kind: [&'static str; 2]) -> Level {
    level
        .option(
            AREA_SURFACES,
            "specify surfaces to do vertex area correction based on",
            Level::new()
                .input(Kind::Surface, "current-area", kind[0])
                .input(Kind::Surface, "new-area", kind[1]),
        )
        .option(
            AREA_METRICS,
            "specify vertex area metrics to do area correction based on",
            Level::new()
                .input(
                    Kind::Metric,
                    "current-area",
                    "a metric file with vertex areas for <current-sphere> mesh",
                )
                .input(
                    Kind::Metric,
                    "new-area",
                    "a metric file with vertex areas for <new-sphere> mesh",
                ),
        )
}

fn any_shape_option(level: Level) -> Level {
    level.option(
        ANY_SHAPE,
        "ADVANCED: allow the current and new 'spheres' to have arbitrary shape as long as they \
         follow the same contour",
        Level::new(),
    )
}

fn metric_level() -> Level {
    let level = Level::new()
        .input(
            Kind::Metric,
            "metric-in",
            "the metric file to resample, typically a native-mesh metric",
        )
        .input(
            Kind::Surface,
            "current-sphere",
            "a sphere surface that is in register with <new-sphere> and has the mesh that the \
             metric is currently on, typically a registered native-mesh sphere, such as \
             {subject}.L.sphere.MSMAll.native.surf.gii",
        )
        .input(
            Kind::Surface,
            "new-sphere",
            "a sphere surface that the desired output mesh, typically a standard sphere, such as \
             L.sphere.32k_fs_LR.surf.gii",
        )
        .input(Kind::Text, "method", "the method name")
        .output(Kind::Metric, "metric-out", "the output metric");
    let level = area_options(
        level,
        [
            "a relevant anatomical surface with <current-sphere> mesh",
            "a relevant anatomical surface with <new-sphere> mesh",
        ],
    )
    .option(
        "-current-roi",
        "use an input roi on the current mesh to exclude non-data vertices",
        Level::new().input(Kind::Metric, "roi-metric", "the roi, as a metric file"),
    )
    .option(
        "-valid-roi-out",
        "output the ROI of vertices that got data from valid source vertices",
        Level::new().output(Kind::Metric, "roi-out", "the output roi as a metric"),
    )
    .option(
        "-largest",
        "use only the value of the vertex with the largest weight",
        Level::new(),
    );
    any_shape_option(level)
}

fn surface_level() -> Level {
    let level = Level::new()
        .input(
            Kind::Surface,
            "surface-in",
            "the surface file to resample, typically a native-mesh anatomical or inflated surface",
        )
        .input(
            Kind::Surface,
            "current-sphere",
            "a sphere surface that is in register with <new-sphere> and uses the mesh that the \
             input surface is currently on, typically a registered native-mesh sphere, such as \
             {subject}.L.sphere.MSMAll.native.surf.gii",
        )
        .input(
            Kind::Surface,
            "new-sphere",
            "a sphere surface that has the desired output mesh, typically a standard sphere, such \
             as L.sphere.32k_fs_LR.surf.gii",
        )
        .input(Kind::Text, "method", "the method name")
        .output(Kind::Surface, "surface-out", "the output surface file");
    let level = area_options(
        level,
        [
            "a relevant surface with <current-sphere> mesh",
            "a relevant surface with <new-sphere> mesh",
        ],
    );
    any_shape_option(level)
}

fn method(call: &Call<'_, '_>) -> Result<Method, Error> {
    Method::from_name(call.args.text("method")).ok_or_else(|| Error::new("invalid method name"))
}

/// The areas of the current and the new vertices, from the options.
fn areas(call: &mut Call<'_, '_>, method: Method) -> Result<Option<[Vec<f32>; 2]>, Error> {
    let mut areas = None;
    let unneeded = |call: &mut Call<'_, '_>, switch: &str| {
        if method == Method::Barycentric {
            call.log.info(&format!(
                "This method does not use area correction, {switch} is not needed"
            ));
        }
    };
    if call.args.option(AREA_SURFACES).is_some() {
        unneeded(call, AREA_SURFACES);
        areas = Some(
            ["current-area", "new-area"]
                .map(|name| vertex_areas(&call.take_surface(&format!("{AREA_SURFACES}/{name}")))),
        );
    }
    if call.args.option(AREA_METRICS).is_some() {
        if areas.is_some() {
            return Err(Error::new(
                "only one of -area-surfs and -area-metrics can be specified",
            ));
        }
        unneeded(call, AREA_METRICS);
        areas = Some(["current-area", "new-area"].map(|name| {
            let mut metric = call.take_metric(&format!("{AREA_METRICS}/{name}"));
            if metric.columns() == 0 {
                Vec::new()
            } else {
                metric.take_column(0)
            }
        }));
    }
    Ok(areas)
}

/// Checks that the areas are there and fit the two meshes, when the method needs them.
fn check_areas<'a>(
    areas: Option<&'a [Vec<f32>; 2]>,
    method: Method,
    current: &SurfaceFile,
    new: &SurfaceFile,
) -> Result<Option<Areas<'a>>, Error> {
    if method == Method::Barycentric {
        return Ok(None);
    }
    let Some([a, b]) = areas else {
        return Err(Error::new(
            "specified method does area correction, but no vertex area data given",
        ));
    };
    if a.len() != current.vertices() {
        return Err(Error::new(
            "current vertex area data has different number of nodes than current sphere",
        ));
    }
    if b.len() != new.vertices() {
        return Err(Error::new(
            "new vertex area data has different number of nodes than new sphere",
        ));
    }
    Ok(Some((a, b)))
}

/// Works out the weights and what `take` makes of them, on the call's threads.
fn resampled<T: Send>(
    call: &mut Call<'_, '_>,
    request: &Request<'_>,
    take: impl FnOnce(&Resampling) -> T + Send,
) -> Result<T, Error> {
    let threads = resolve_threads(call.env.threads);
    call.with_events(|events| {
        with_threads(threads, || {
            Resampling::new(request, events).map(|weights| take(&weights))
        })
        .map_err(|e| Error::new(e.to_string()))?
    })
}

fn run_metric(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let metric = call.take_metric("metric-in");
    let current = call.take_surface("current-sphere");
    let new = call.take_surface("new-sphere");
    let method = method(call)?;
    let areas = areas(call, method)?;
    let roi = call
        .args
        .option("-current-roi")
        .is_some()
        .then(|| call.take_metric("-current-roi/roi-metric"));
    if metric.vertices() != current.vertices() {
        return Err(Error::new(
            "input metric has different number of nodes than input sphere",
        ));
    }
    if roi
        .as_ref()
        .is_some_and(|r| r.vertices() != current.vertices())
    {
        return Err(Error::new(
            "roi metric has different number of nodes than input sphere",
        ));
    }
    let request = Request {
        method,
        current: &current,
        new: &new,
        areas: check_areas(areas.as_ref(), method, &current, &new)?,
        roi: roi.as_ref().map(|r| r.column(0)),
        any_shape: call.args.option(ANY_SHAPE).is_some(),
    };
    let largest = call.args.option("-largest").is_some();
    let (columns, covered) = resampled(call, &request, |weights| {
        let columns: Vec<Vec<f32>> = (0..metric.columns())
            .into_par_iter()
            .map(|k| {
                if largest {
                    weights.largest(metric.column(k))
                } else {
                    weights.means(metric.column(k))
                }
            })
            .collect();
        (columns, weights.covered())
    })?;
    let mut out = MetricFile::from_columns(columns, new.vertices(), metric.structure());
    for k in 0..metric.columns() {
        out.describe_column(k, metric.column_name(k), metric.palette(k));
    }
    call.set_output("metric-out", Data::Metric(out));
    let covered = MetricFile::from_columns(vec![covered], new.vertices(), metric.structure());
    call.set_option_output("-valid-roi-out", "roi-out", Data::Metric(covered));
    Ok(())
}

fn run_surface(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let surface = call.take_surface("surface-in");
    let current = call.take_surface("current-sphere");
    let new = call.take_surface("new-sphere");
    let method = method(call)?;
    let areas = areas(call, method)?;
    if surface.vertices() != current.vertices() {
        return Err(Error::new(
            "input surface has different number of nodes than input sphere",
        ));
    }
    let request = Request {
        method,
        current: &current,
        new: &new,
        areas: check_areas(areas.as_ref(), method, &current, &new)?,
        roi: None,
        any_shape: call.args.option(ANY_SHAPE).is_some(),
    };
    let points = resampled(call, &request, |weights| {
        weights.points(surface.coordinates().as_chunks().0)
    })?;
    // the new sphere's file, but for the coordinates and what says which surface it is; of its own
    // metadata, a file keeps its `UniqueID` when they are replaced
    let mut out = new;
    let before = std::mem::take(&mut out.gifti.metadata);
    let id = before.get(UNIQUE_ID);
    if !id.is_empty() {
        out.gifti.metadata.set(UNIQUE_ID, id);
    }
    out.set_structure(surface.structure());
    out.set_types(surface.types());
    out.coordinates_mut().copy_from_slice(points.as_flattened());
    call.set_output("surface-out", Data::Surface(out));
    Ok(())
}
