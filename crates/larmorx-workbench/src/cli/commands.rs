// SPDX-License-Identifier: Apache-2.0
//! The commands: what each takes, reads, does and writes.

use super::grammar::{Command, Kind, Opt};
use super::run::Run;
use crate::ops;
use crate::report::Failure;

/// A command and what it does with its arguments.
pub type Entry = (Command, fn(&mut Run) -> Result<(), Failure>);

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
        let source = run.grid(source)?;
        let target = run.grid(target)?;
        m = ops::affine::of_flirt(&m, &source, &target);
    }
    let out = run.work(|_| ops::affine::apply(surface, &m))?;
    run.write_surface(run.given.text(2).to_owned(), &out)
}

fn surface_modify_sphere(run: &mut Run) -> Result<(), Failure> {
    let sphere = run.surface(run.given.text(0).to_owned())?;
    let (radius, recentre) = (run.given.number(1) as f32, run.given.has("-recenter"));
    let out = ops::sphere::modify(sphere, radius, recentre, &mut run.report)?;
    run.write_surface(run.given.text(2).to_owned(), &out)
}
