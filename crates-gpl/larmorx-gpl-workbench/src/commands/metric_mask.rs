// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-metric-mask` (`OperationMetricMask`).

use larmorx_core::defects::WB_08;

use super::{Call, Command, Data};
use crate::Error;
use crate::files::metric::MetricFile;
use crate::params::{Kind, Level};

pub(super) const COMMAND: Command = Command {
    switch: "-metric-mask",
    short: "MASK A METRIC FILE",
    level,
    prose: "By default, the output metric is a copy of the input metric, but with zeros wherever \
            the mask metric is zero or negative.  if -column is specified, the output contains \
            only one column, the masked version of the specified input column.",
    run,
};

fn level() -> Level {
    Level::new()
        .input(Kind::Metric, "metric", "the input metric")
        .input(Kind::Metric, "mask", "the mask metric")
        .output(Kind::Metric, "metric-out", "the output metric")
        .option(
            "-column",
            "select a single column",
            Level::new().input(Kind::Text, "column", "the column number or name"),
        )
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let mut metric = call.take_metric("metric");
    let mask = call.take_metric("mask");
    let vertices = metric.vertices();
    if mask.vertices() != vertices {
        return Err(Error::new(
            "mask metric must have the same number of vertices",
        ));
    }
    let columns = match call.args.option("-column") {
        None => 0..metric.columns(),
        Some(option) => {
            let k = metric
                .column_index(option.text("column"))
                .ok_or_else(|| Error::new("invalid column specified"))?;
            k..k + 1
        }
    };
    if mask.columns() == 0 {
        call.log.defect(&WB_08, "");
        return Err(Error::new("the mask metric has no column"));
    }
    let keep: Vec<bool> = mask.column(0).iter().map(|&v| v > 0.0).collect();
    let mut described = Vec::with_capacity(columns.len());
    let mut masked = Vec::with_capacity(columns.len());
    for k in columns {
        described.push((metric.column_name(k).to_owned(), metric.palette(k)));
        let mut values = metric.take_column(k);
        for (v, keep) in values.iter_mut().zip(&keep) {
            if !keep {
                *v = 0.0;
            }
        }
        masked.push(values);
    }
    let mut out = MetricFile::from_columns(masked, vertices, metric.structure());
    for (k, (name, palette)) in described.into_iter().enumerate() {
        out.describe_column(k, &name, palette);
    }
    call.set_output("metric-out", Data::Metric(out));
    Ok(())
}
