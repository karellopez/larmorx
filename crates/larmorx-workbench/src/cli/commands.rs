// SPDX-License-Identifier: Apache-2.0
//! The commands: what each takes, reads, does and writes.

use super::grammar::{Command, Kind, Opt, Param};
use super::run::Run;
use crate::metric::Metric;
use crate::ops;
use crate::ops::dilate::{Dilation, Method};
use crate::ops::distance::{Limits, Winding};
use crate::ops::resample::{self, Areas, Meshes};
use crate::report::{Failure, Report};
use crate::surface::Surface;

/// A command and what it does with its arguments.
pub type Entry = (Command, fn(&mut Run) -> Result<(), Failure>);

/// What the commands about a region of a surface take.
const REGION: &[Param] = &[
    (Kind::Surface, "surface", "the surface"),
    (Kind::Metric, "metric-in", "the region: values above 0"),
    (Kind::MetricOut, "metric-out", "output - the region changed"),
];

/// Areas of the vertices that are not the surface's own.
const AREAS: &[Opt] = &[Opt {
    switch: "-corrected-areas",
    help: "the vertices' areas from a metric, for a group's mean surface",
    params: &[(
        Kind::Metric,
        "area-metric",
        "the areas, in its first column",
    )],
    options: &[],
}];

/// Every command larmorx's clean room has, by its switch.
pub static COMMANDS: &[Entry] = &[
    (
        Command {
            switch: "-metric-mask",
            title: "KEEP A METRIC'S VALUES INSIDE A REGION",
            params: &[
                (Kind::Metric, "metric", "the values"),
                (
                    Kind::Metric,
                    "mask",
                    "the region: where its first column is above 0",
                ),
                (
                    Kind::MetricOut,
                    "metric-out",
                    "output - the values inside, 0 elsewhere",
                ),
            ],
            options: &[Opt {
                switch: "-column",
                help: "one column alone",
                params: &[(Kind::Text, "column", "its number, from 1, or its name")],
                options: &[],
            }],
            help: "Every value where the mask is 0, negative or no number becomes 0; the others stay as they are.",
        },
        metric_mask,
    ),
    (
        Command {
            switch: "-create-signed-distance-volume",
            title: "MAKE A VOLUME OF THE DISTANCES TO A SURFACE",
            params: &[
                (Kind::Surface, "surface", "the surface"),
                (
                    Kind::Text,
                    "refspace",
                    "a volume with the voxels to use, of which only the header is read",
                ),
                (
                    Kind::VolumeOut,
                    "outvol",
                    "output - the distances in millimetres, negative inside",
                ),
            ],
            options: &[
                Opt {
                    switch: "-roi-out",
                    help: "also which voxels got a distance",
                    params: &[(
                        Kind::VolumeOut,
                        "roi-vol",
                        "output - 1 where they did, else 0",
                    )],
                    options: &[],
                },
                Opt {
                    switch: "-fill-value",
                    help: "the value of the voxels without a distance",
                    params: &[(Kind::Number, "value", "the value (default 0)")],
                    options: &[],
                },
                Opt {
                    switch: "-exact-limit",
                    help: "how far distances are exact",
                    params: &[(Kind::Number, "dist", "in millimetres (default 5)")],
                    options: &[],
                },
                Opt {
                    switch: "-approx-limit",
                    help: "how far they go on, from voxel to voxel",
                    params: &[(Kind::Number, "dist", "in millimetres (default 20)")],
                    options: &[],
                },
                Opt {
                    switch: "-approx-neighborhood",
                    help: "how many voxels a step may go along each axis",
                    params: &[(Kind::Integer, "num", "the number (default 2)")],
                    options: &[],
                },
                Opt {
                    switch: "-winding",
                    help: "how the inside is told",
                    params: &[(
                        Kind::Text,
                        "method",
                        "EVEN_ODD (default), NEGATIVE, NONZERO or NORMALS",
                    )],
                    options: &[],
                },
            ],
            help: "Up to the exact limit, and a voxel beyond it, the distance is that of the nearest place of the surface; farther voxels get theirs by steps between voxels, a little too long. The inside is where a ray crosses the surface an odd number of times, or by one of the other methods.",
        },
        create_signed_distance_volume,
    ),
    (
        Command {
            switch: "-metric-dilate",
            title: "GIVE VERTICES WITHOUT DATA VALUES FROM THOSE NEAR THEM",
            params: &[
                (Kind::Metric, "metric", "the values"),
                (
                    Kind::Surface,
                    "surface",
                    "the surface, for distances along it",
                ),
                (
                    Kind::Number,
                    "distance",
                    "how far values are looked for, in millimetres",
                ),
                (
                    Kind::MetricOut,
                    "metric-out",
                    "output - the values with the holes filled",
                ),
            ],
            options: &[
                Opt {
                    switch: "-bad-vertex-roi",
                    help: "which vertices have no data, instead of those whose value is 0",
                    params: &[(
                        Kind::Metric,
                        "roi-metric",
                        "values above 0 in its first map: no data",
                    )],
                    options: &[Opt {
                        switch: "-match-maps",
                        help: "each map of the region serves the values' map of its number",
                        params: &[],
                        options: &[],
                    }],
                },
                Opt {
                    switch: "-data-roi",
                    help: "values come only from a region",
                    params: &[(Kind::Metric, "roi-metric", "the region: values above 0")],
                    options: &[],
                },
                Opt {
                    switch: "-column",
                    help: "one column alone",
                    params: &[(Kind::Text, "column", "its number, from 1, or its name")],
                    options: &[],
                },
                Opt {
                    switch: "-nearest",
                    help: "the nearest vertex's value",
                    params: &[],
                    options: &[],
                },
                Opt {
                    switch: "-linear",
                    help: "a value on the steepest slope between two vertices around",
                    params: &[],
                    options: &[],
                },
                Opt {
                    switch: "-exponent",
                    help: "how fast the weights of a mean fall with the distance",
                    params: &[(Kind::Number, "exponent", "the power (default 6)")],
                    options: &[],
                },
                Opt {
                    switch: "-corrected-areas",
                    help: "the vertices' areas from a metric, for a group's mean surface",
                    params: &[(
                        Kind::Metric,
                        "area-metric",
                        "the areas, in its first column",
                    )],
                    options: &[],
                },
                Opt {
                    switch: "-legacy-cutoff",
                    help: "the weights reach as far as in older versions",
                    params: &[],
                    options: &[],
                },
            ],
            help: "A vertex without data gets a mean of the values near it, weighted by area over a power of the distance along the surface. A vertex beside one with data always gets a value; one with none within the distance gets 0.",
        },
        metric_dilate,
    ),
    (
        Command {
            switch: "-metric-fill-holes",
            title: "FILL THE HOLES OF A REGION OF A SURFACE",
            params: REGION,
            options: AREAS,
            help: "What is outside the region falls into parts that no edge joins. The one with the largest area stays outside; the others are holes and become part of the region. The output is 1 inside and 0 outside.",
        },
        metric_fill_holes,
    ),
    (
        Command {
            switch: "-metric-remove-islands",
            title: "KEEP THE LARGEST PART OF A REGION OF A SURFACE",
            params: REGION,
            options: AREAS,
            help: "The region falls into parts that no edge joins. The output is 1 in the one with the largest area and 0 elsewhere.",
        },
        metric_remove_islands,
    ),
    (
        Command {
            switch: "-surface-affine-regression",
            title: "FIND THE AFFINE BETWEEN TWO SURFACES OF ONE MESH",
            params: &[
                (Kind::Surface, "source", "the surface to move"),
                (
                    Kind::Surface,
                    "target",
                    "the surface it should come nearest to",
                ),
                (Kind::Text, "affine-out", "output - the affine, as a text"),
            ],
            options: &[],
            help: "The affine transform, from millimetres to millimetres, that brings the vertices of the source nearest to the same vertices of the target (least squares).",
        },
        surface_affine_regression,
    ),
    (
        Command {
            switch: "-surface-apply-affine",
            title: "MOVE A SURFACE BY AN AFFINE",
            params: &[
                (Kind::Surface, "in-surf", "the surface"),
                (
                    Kind::Text,
                    "affine",
                    "a text of three or four rows of four numbers",
                ),
                (Kind::SurfaceOut, "out-surf", "output - the surface moved"),
            ],
            options: &[Opt {
                switch: "-flirt",
                help: "the affine is a matrix of FSL's FLIRT",
                params: &[
                    (Kind::Text, "source-volume", "the volume that was moved"),
                    (Kind::Text, "target-volume", "the volume it was moved to"),
                ],
                options: &[],
            }],
            help: "The affine goes from millimetres to millimetres, as NIfTI's headers mean them. With -flirt it is what FLIRT wrote for these two volumes, of which only the headers are read.",
        },
        surface_apply_affine,
    ),
    (
        Command {
            switch: "-surface-apply-warpfield",
            title: "MOVE A SURFACE BY A FIELD OF DISPLACEMENTS",
            params: &[
                (Kind::Surface, "in-surf", "the surface"),
                (
                    Kind::Text,
                    "warpfield",
                    "a volume of three maps: the displacements along x, y and z in millimetres",
                ),
                (Kind::SurfaceOut, "out-surf", "output - the surface moved"),
            ],
            options: &[Opt {
                switch: "-fnirt",
                help: "the field is one of FSL's FNIRT",
                params: &[(
                    Kind::Text,
                    "forward-warp",
                    "the field that goes the other way, for its grid",
                )],
                options: &[],
            }],
            help: "A surface needs the inverse of the field that moves the volume it lies in: volumes are pulled, surfaces are pushed.",
        },
        surface_apply_warpfield,
    ),
    (
        Command {
            switch: "-surface-modify-sphere",
            title: "GIVE A SPHERE ANOTHER RADIUS",
            params: &[
                (Kind::Surface, "sphere-in", "the sphere"),
                (
                    Kind::Number,
                    "radius",
                    "the distance of every vertex from the origin",
                ),
                (Kind::SurfaceOut, "sphere-out", "output - the sphere"),
            ],
            options: &[Opt {
                switch: "-recenter",
                help: "the middle of its box goes to the origin first",
                params: &[],
                options: &[],
            }],
            help: "Every vertex goes to the given distance from the origin in its own direction.",
        },
        surface_modify_sphere,
    ),
    (
        Command {
            switch: "-surface-sphere-project-unproject",
            title: "MOVE A SPHERE AS A REGISTRATION MOVED ANOTHER ONE",
            params: &[
                (
                    Kind::Surface,
                    "sphere-in",
                    "the sphere to move, aligned with the next one",
                ),
                (
                    Kind::Surface,
                    "sphere-project-to",
                    "the registration's sphere before it",
                ),
                (
                    Kind::Surface,
                    "sphere-unproject-from",
                    "the registration's sphere after it, on the same mesh",
                ),
                (
                    Kind::SurfaceOut,
                    "sphere-out",
                    "output - the first sphere after the registration",
                ),
            ],
            options: &[],
            help: "Every vertex goes where the nearest triangle of the sphere before the registration went. So two registrations can be put one after the other, or one be turned round.",
        },
        surface_sphere_project_unproject,
    ),
    (
        Command {
            switch: "-metric-resample",
            title: "TAKE A METRIC TO ANOTHER MESH",
            params: &[
                (
                    Kind::Metric,
                    "metric-in",
                    "the values, on the current sphere's mesh",
                ),
                (
                    Kind::Surface,
                    "current-sphere",
                    "a sphere in register with the next one",
                ),
                (
                    Kind::Surface,
                    "new-sphere",
                    "the sphere whose mesh the values go to",
                ),
                (Kind::Text, "method", "ADAP_BARY_AREA or BARYCENTRIC"),
                (
                    Kind::MetricOut,
                    "metric-out",
                    "output - the values on the new mesh",
                ),
            ],
            options: &[
                Opt {
                    switch: "-area-surfs",
                    help: "the vertices' areas from two surfaces",
                    params: &[
                        (
                            Kind::Surface,
                            "current-area",
                            "on the current sphere's mesh",
                        ),
                        (Kind::Surface, "new-area", "on the new sphere's mesh"),
                    ],
                    options: &[],
                },
                Opt {
                    switch: "-area-metrics",
                    help: "the vertices' areas from two metrics",
                    params: &[
                        (Kind::Metric, "current-area", "on the current sphere's mesh"),
                        (Kind::Metric, "new-area", "on the new sphere's mesh"),
                    ],
                    options: &[],
                },
                Opt {
                    switch: "-current-roi",
                    help: "only where there are data",
                    params: &[(Kind::Metric, "roi-metric", "the region: values above 0")],
                    options: &[],
                },
                Opt {
                    switch: "-valid-roi-out",
                    help: "also which new vertices got data",
                    params: &[(
                        Kind::MetricOut,
                        "roi-out",
                        "output - 1 where they did, else 0",
                    )],
                    options: &[],
                },
                Opt {
                    switch: "-largest",
                    help: "the value of the vertex with the largest weight instead of the mean",
                    params: &[],
                    options: &[],
                },
                Opt {
                    switch: "-bypass-sphere-check",
                    help: "the two may be any surfaces that follow one another",
                    params: &[],
                    options: &[],
                },
            ],
            help: "ADAP_BARY_AREA lets every value count by its vertex's area, also on a coarser mesh, and needs the areas; BARYCENTRIC takes the three vertices of the nearest triangle.",
        },
        metric_resample,
    ),
    (
        Command {
            switch: "-surface-resample",
            title: "TAKE A SURFACE TO ANOTHER MESH",
            params: &[
                (
                    Kind::Surface,
                    "surface-in",
                    "the surface, on the current sphere's mesh",
                ),
                (
                    Kind::Surface,
                    "current-sphere",
                    "a sphere in register with the next one",
                ),
                (
                    Kind::Surface,
                    "new-sphere",
                    "the sphere whose mesh the surface goes to",
                ),
                (Kind::Text, "method", "BARYCENTRIC or ADAP_BARY_AREA"),
                (
                    Kind::SurfaceOut,
                    "surface-out",
                    "output - the surface on the new mesh",
                ),
            ],
            options: &[
                Opt {
                    switch: "-area-surfs",
                    help: "the vertices' areas from two surfaces",
                    params: &[
                        (
                            Kind::Surface,
                            "current-area",
                            "on the current sphere's mesh",
                        ),
                        (Kind::Surface, "new-area", "on the new sphere's mesh"),
                    ],
                    options: &[],
                },
                Opt {
                    switch: "-area-metrics",
                    help: "the vertices' areas from two metrics",
                    params: &[
                        (Kind::Metric, "current-area", "on the current sphere's mesh"),
                        (Kind::Metric, "new-area", "on the new sphere's mesh"),
                    ],
                    options: &[],
                },
                Opt {
                    switch: "-bypass-sphere-check",
                    help: "the two may be any surfaces that follow one another",
                    params: &[],
                    options: &[],
                },
            ],
            help: "ADAP_BARY_AREA lets every value count by its vertex's area, also on a coarser mesh, and needs the areas; BARYCENTRIC takes the three vertices of the nearest triangle.",
        },
        surface_resample,
    ),
];

fn metric_mask(run: &mut Run) -> Result<(), Failure> {
    let metric = run.metric(run.given.text(0).to_owned())?;
    let mask = run.metric(run.given.text(1).to_owned())?;
    let mut column = None;
    if let Some(o) = run.given.option("-column")
        && metric.vertices == mask.vertices
    {
        column = metric.column(o.text(0));
        if column.is_none() {
            return Err(Failure::new("invalid column specified"));
        }
    }
    let out = run.work(|report| ops::mask::mask(metric, &mask, column, report))??;
    run.write_metric(run.given.text(2).to_owned(), &out)
}

fn create_signed_distance_volume(run: &mut Run) -> Result<(), Failure> {
    let surface = run.surface(run.given.text(0).to_owned())?;
    let grid = run.grid(run.given.text(1).to_owned())?;
    let given = &run.given;
    let number =
        |option: &str, usual: f32| given.option(option).map_or(usual, |o| o.number(0) as f32);
    let limits = Limits {
        winding: Winding::named(given.option("-winding").map_or("EVEN_ODD", |o| o.text(0)))?,
        exact: number("-exact-limit", 5.0),
        approximate: number("-approx-limit", 20.0),
        neighbourhood: given
            .option("-approx-neighborhood")
            .map_or(2, |o| o.integer(0) as i32),
    };
    let fill = number("-fill-value", 0.0);
    let out = run
        .work(|report| ops::distance::signed_distances(&surface, &grid, &limits, fill, report))??;
    let mut outputs = vec![(run.given.place(2), run.given.text(2).to_owned(), out.values)];
    if let Some(o) = run.given.option("-roi-out") {
        let region = out.known.iter().map(|&k| f32::from(u8::from(k))).collect();
        outputs.push((o.place(0), o.text(0).to_owned(), region));
    }
    outputs.sort_by_key(|o| o.0);
    outputs
        .into_iter()
        .try_for_each(|(_, name, values)| run.write_volume(name, &grid, &values))
}

fn metric_dilate(run: &mut Run) -> Result<(), Failure> {
    let metric = run.metric(run.given.text(0).to_owned())?;
    let surface = run.surface(run.given.text(1).to_owned())?;
    let bad = run.metric_of("-bad-vertex-roi")?;
    let data = run.metric_of("-data-roi")?;
    let areas = run.metric_of("-corrected-areas")?;
    let given = &run.given;
    let column = match given.option("-column") {
        None => None,
        Some(o) => Some(
            metric
                .column(o.text(0))
                .ok_or_else(|| Failure::new("invalid column specified"))?,
        ),
    };
    let method = match (given.has("-nearest"), given.has("-linear")) {
        (true, true) => {
            return Err(Failure::new(
                "-nearest and -linear may not be specified together",
            ));
        }
        (true, _) => Method::Nearest,
        (_, true) => Method::Linear,
        _ => Method::Weighted {
            exponent: given
                .option("-exponent")
                .map_or(6.0, |o| o.number(0) as f32),
            short: given.has("-legacy-cutoff"),
        },
    };
    let how = Dilation {
        distance: given.number(2) as f32,
        method,
        bad: bad.as_ref(),
        match_maps: given
            .option("-bad-vertex-roi")
            .is_some_and(|o| o.has("-match-maps")),
        data: data.as_ref(),
        areas: areas.as_ref(),
    };
    let out = run.work(|report| ops::dilate::dilate(metric, &surface, column, &how, report))??;
    run.write_metric(run.given.text(3).to_owned(), &out)
}

/// The surface, the regions and the areas of a command about regions, done by `change`.
fn region(
    run: &mut Run,
    change: fn(&Surface, Metric, Option<&Metric>, &mut Report) -> Result<Metric, Failure>,
) -> Result<(), Failure> {
    let surface = run.surface(run.given.text(0).to_owned())?;
    let metric = run.metric(run.given.text(1).to_owned())?;
    let areas = run.metric_of("-corrected-areas")?;
    let out = run.work(|report| change(&surface, metric, areas.as_ref(), report))??;
    run.write_metric(run.given.text(2).to_owned(), &out)
}

fn metric_fill_holes(run: &mut Run) -> Result<(), Failure> {
    region(run, ops::region::fill_holes)
}

fn metric_remove_islands(run: &mut Run) -> Result<(), Failure> {
    region(run, ops::region::remove_islands)
}

fn surface_affine_regression(run: &mut Run) -> Result<(), Failure> {
    let source = run.surface(run.given.text(0).to_owned())?;
    let target = run.surface(run.given.text(1).to_owned())?;
    let m = run.work(|report| ops::regression::regression(&source, &target, report))??;
    run.write_affine(run.given.text(2).to_owned(), &ops::regression::text(&m))
}

fn surface_apply_affine(run: &mut Run) -> Result<(), Failure> {
    let surface = run.surface(run.given.text(0).to_owned())?;
    let mut m = run.affine(run.given.text(1).to_owned())?;
    if let Some(o) = run.given.option("-flirt") {
        let (source, target) = (o.text(0).to_owned(), o.text(1).to_owned());
        let source = run.spaces(source)?;
        let target = run.spaces(target)?;
        m = ops::affine::of_flirt(&m, &source, &target);
    }
    let out = run.work(|_| ops::affine::apply(surface, &m))?;
    run.write_surface(run.given.text(2).to_owned(), &out)
}

fn surface_apply_warpfield(run: &mut Run) -> Result<(), Failure> {
    let surface = run.surface(run.given.text(0).to_owned())?;
    let name = run.given.text(1).to_owned();
    let mut fnirt = None;
    if let Some(o) = run.given.option("-fnirt") {
        let forward = o.text(0).to_owned();
        fnirt = Some((run.spaces(name.clone())?, run.spaces(forward)?));
    }
    let field = run.volume(name)?;
    let out = run.work(|report| {
        ops::warpfield::apply(surface, field, fnirt.as_ref().map(|f| (&f.0, &f.1)), report)
    })??;
    run.write_surface(run.given.text(2).to_owned(), &out)
}

fn surface_modify_sphere(run: &mut Run) -> Result<(), Failure> {
    let sphere = run.surface(run.given.text(0).to_owned())?;
    let (radius, recentre) = (run.given.number(1) as f32, run.given.has("-recenter"));
    let out = ops::sphere::modify(sphere, radius, recentre, &mut run.report)?;
    run.write_surface(run.given.text(2).to_owned(), &out)
}

fn surface_sphere_project_unproject(run: &mut Run) -> Result<(), Failure> {
    let sphere = run.surface(run.given.text(0).to_owned())?;
    let to = run.surface(run.given.text(1).to_owned())?;
    let from = run.surface(run.given.text(2).to_owned())?;
    let out = run.work(|report| ops::project::project_unproject(sphere, &to, &from, report))??;
    run.write_surface(run.given.text(3).to_owned(), &out)
}

/// The areas that the options of a resampling command name.
fn resampling_areas(run: &mut Run) -> Result<Vec<(Areas, Areas)>, Failure> {
    let mut out = Vec::new();
    if let Some(o) = run.given.option("-area-surfs") {
        let (a, b) = (o.text(0).to_owned(), o.text(1).to_owned());
        out.push((
            Areas::Surface(run.surface(a)?),
            Areas::Surface(run.surface(b)?),
        ));
    }
    if let Some(o) = run.given.option("-area-metrics") {
        let (a, b) = (o.text(0).to_owned(), o.text(1).to_owned());
        out.push((Areas::Metric(run.metric(a)?), Areas::Metric(run.metric(b)?)));
    }
    Ok(out)
}

/// The method and the areas it needs; `vertices` and `what`: the input's, which must be the current
/// sphere's.
fn resampling_method(
    run: &mut Run,
    mut areas: Vec<(Areas, Areas)>,
) -> Result<(resample::Method, Option<(Areas, Areas)>), Failure> {
    let method = resample::Method::named(run.given.text(3))?;
    if method == resample::Method::Barycentric && !areas.is_empty() {
        let which = if run.given.has("-area-surfs") {
            "-area-surfs"
        } else {
            "-area-metrics"
        };
        run.report.info(format!(
            "This method does not use area correction, {which} is not needed"
        ));
    }
    if areas.len() > 1 {
        return Err(Failure::new(
            "only one of -area-surfs and -area-metrics can be specified",
        ));
    }
    Ok((method, areas.pop()))
}

fn metric_resample(run: &mut Run) -> Result<(), Failure> {
    let metric = run.metric(run.given.text(0).to_owned())?;
    let current = run.surface(run.given.text(1).to_owned())?;
    let new = run.surface(run.given.text(2).to_owned())?;
    let areas = resampling_areas(run)?;
    let region = run.metric_of("-current-roi")?;
    let (method, areas) = resampling_method(run, areas)?;
    if metric.vertices != current.points.len() {
        return Err(Failure::new(
            "input metric has different number of nodes than input sphere",
        ));
    }
    if region
        .as_ref()
        .is_some_and(|r| r.vertices != current.points.len())
    {
        return Err(Failure::new(
            "roi metric has different number of nodes than input sphere",
        ));
    }
    let largest = run.given.has("-largest");
    let meshes = Meshes {
        current: &current,
        new: &new,
        method,
        areas,
        region: region.as_ref().map(|r| r.first().unwrap_or_default()),
        any_surfaces: run.given.has("-bypass-sphere-check"),
    };
    let (out, valid) = run.work(|report| {
        let weights = meshes.weights(report)?;
        Ok(ops::resample::metric(metric, &weights, largest, report))
    })??;
    let mut outputs = vec![(run.given.place(4), run.given.text(4).to_owned(), out)];
    if let Some(o) = run.given.option("-valid-roi-out") {
        outputs.push((o.place(0), o.text(0).to_owned(), valid));
    }
    outputs.sort_by_key(|o| o.0);
    outputs
        .into_iter()
        .try_for_each(|(_, name, metric)| run.write_metric(name, &metric))
}

fn surface_resample(run: &mut Run) -> Result<(), Failure> {
    let surface = run.surface(run.given.text(0).to_owned())?;
    let current = run.surface(run.given.text(1).to_owned())?;
    let new = run.surface(run.given.text(2).to_owned())?;
    let areas = resampling_areas(run)?;
    let (method, areas) = resampling_method(run, areas)?;
    if surface.points.len() != current.points.len() {
        return Err(Failure::new(
            "input surface has different number of nodes than input sphere",
        ));
    }
    let any_surfaces = run.given.has("-bypass-sphere-check");
    let out = run.work(|report| {
        let weights = Meshes {
            current: &current,
            new: &new,
            method,
            areas,
            region: None,
            any_surfaces,
        }
        .weights(report)?;
        Ok(ops::resample::surface(&surface, new, &weights, report))
    })??;
    run.write_surface(run.given.text(4).to_owned(), &out)
}
