// SPDX-License-Identifier: Apache-2.0
//! ImageMath's metrics between two images on the command line (`ImageMath_Templates.hxx`,
//! `ImageMetrics`, ANTs v2.6.5); the computations are in [`crate::image_math::metrics`]. The value
//! is printed; the output's name is not used.

use larmorx_core::IndexFloor;
use larmorx_core::defects;

use super::{Context, OpError, Operation};
use crate::cli::cstd::format_g;
use crate::image::AntsImage;
use crate::image_math::metrics::{Metric, image_metric};

const ALL: &[usize] = &[2, 3, 4];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "NeighborhoodCorrelation", dims: ALL, usage: "NeighborhoodCorrelation image1.ext image2.ext {Optional-radius=5} {Optional-image-mask} : local correlations", run: run_metric },
    Operation { name: "NormalizedCorrelation", dims: ALL, usage: "NormalizedCorrelation image1.ext image2.ext {Optional-image-mask} : r-value from intensities of two images", run: run_metric },
    Operation { name: "Demons", dims: ALL, usage: "Demons image1.ext image2.ext {Optional-image-mask} : the mean squared difference", run: run_metric },
    Operation { name: "Mattes", dims: ALL, usage: "Mattes image1.ext image2.ext {Optional-number-bins=32} {Optional-image-mask} : mutual information", run: run_metric },
];

/// `ImageMath d out metric image1 image2 [radius | bins] [mask]`.
///
/// **ANTS-229** (`Demons`): ANTs returns before it computes anything, and prints nothing.
fn run_metric(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let op = ctx.op().to_owned();
    let (fn1, fn2) = (ctx.required(4)?.to_owned(), ctx.required(5)?.to_owned());
    let fixed = ctx.try_read::<f32>(&fn1)?;
    let moving = ctx.try_read::<f32>(&fn2)?;
    let (metric, mask_at) = match op.as_str() {
        "NeighborhoodCorrelation" => {
            let radius = ctx.integer_or(6, 5)?;
            let radius = usize::try_from(radius).map_err(|_| {
                OpError::crash(format!(
                    "larmorx: {op}: a radius of {radius} (ANTs reads outside its images)"
                ))
            })?;
            if radius == 0 {
                if ctx.fix() {
                    ctx.notices.add(
                        &defects::ANTS_232,
                        "a radius of 0 is an error; ANTs prints a number made of rounding errors",
                    );
                    return Err(OpError::crash(format!(
                        "larmorx: {op}: a window of one voxel has no correlation (ANTS-232)"
                    )));
                }
                ctx.notices.add(
                    &defects::ANTS_232,
                    "the correlations in windows of one voxel are made of rounding errors, as in ANTs",
                );
            }
            (Metric::Neighborhood { radius }, 7)
        }
        "Mattes" => {
            let bins = ctx.integer_or(6, 32)?;
            let bins = usize::try_from(bins)
                .map_err(|_| OpError::crash(format!("larmorx: {op}: {bins} bins (ANTs aborts)")))?;
            // ITK holds the number in its bounds.
            (Metric::Mattes { bins: bins.max(5) }, 7)
        }
        "Demons" => (Metric::Demons, 6),
        _ => (Metric::Normalized, 6),
    };
    let mask: Option<AntsImage<u8>> = match ctx.arg(mask_at).map(str::to_owned) {
        Some(name) => Some(ctx.read(&name)?),
        None => None,
    };
    if metric == Metric::Demons {
        if !ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_229,
                "Demons computes and prints nothing, as in ANTs",
            );
            return Ok(());
        }
        ctx.notices.add(
            &defects::ANTS_229,
            "Demons prints the mean squared difference; ANTs prints nothing",
        );
    }
    let missing = |name: &str| {
        OpError::crash(format!(
            "larmorx: {op}: cannot read image '{name}' (ANTs aborts: ITK's metric has no image)"
        ))
    };
    let fixed = fixed.ok_or_else(|| missing(&fn1))?;
    let moving = moving.ok_or_else(|| missing(&fn2))?;
    let floor = IndexFloor::new(ctx.notices.mode());
    let (value, warnings) = image_metric(
        &fixed,
        &moving,
        mask.as_ref(),
        metric,
        &floor,
        ctx.n_threads,
    )
    .map_err(|e| OpError::crash(format!("larmorx: {op}: {e} (ANTs aborts: ITK throws)")))?;
    floor.notice(&mut ctx.notices, "values of the moving image");
    for w in warnings {
        let _ = write!(ctx.err, "{w}");
    }
    let _ = writeln!(ctx.out, "{}", format_g(f64::from(value)));
    Ok(())
}
