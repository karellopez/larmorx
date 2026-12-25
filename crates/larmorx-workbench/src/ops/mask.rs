// SPDX-License-Identifier: Apache-2.0
//! `-metric-mask`: values kept inside a region (`specs/wb-metric-mask.md`).

use larmorx_core::defects;
use rayon::prelude::*;

use crate::metric::Metric;
use crate::report::{Failure, Report};

/// The values where the mask's first column is above 0, and 0 elsewhere; of all columns, or of one.
pub fn mask(
    mut metric: Metric,
    mask: &Metric,
    column: Option<usize>,
    report: &mut Report,
) -> Result<Metric, Failure> {
    if metric.vertices != mask.vertices {
        return Err(Failure::new(
            "mask metric must have the same number of vertices",
        ));
    }
    let Some(keep) = mask.first() else {
        // (Workbench's own answer is a crash)
        report.defect(&defects::WB_08, "a mask without a column is an error");
        return Err(Failure::new("the mask metric has no column"));
    };
    if let Some(c) = column {
        metric.columns = vec![metric.columns.swap_remove(c)];
    }
    metric.columns.par_iter_mut().for_each(|c| {
        c.palette = Some(c.settings());
        for (v, &m) in c.values.iter_mut().zip(keep) {
            *v = if m > 0.0 { *v } else { 0.0 };
        }
    });
    metric.provenance = None;
    Ok(metric)
}
