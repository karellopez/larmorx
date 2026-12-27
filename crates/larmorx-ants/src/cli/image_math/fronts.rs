// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations that move fronts, on the command line (`ImageMath_Templates.hxx`, ANTs
//! v2.6.5); the computations are in [`crate::image_math::fronts`].

use larmorx_core::defects;
use larmorx_image::fast_marching::TopologyCheck;

use super::labels::{other_size, same_size};
use super::values::split_name;
use super::{Context, OpError, Operation};
use crate::image::AntsImage;
use crate::image_math::fronts::{self, Propagation};

const ALL: &[usize] = &[2, 3, 4];
const FLAT: &[usize] = &[2, 3];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "PropagateLabelsThroughMask", dims: ALL, usage: "PropagateLabelsThroughMask speed/binaryimagemask.nii.gz initiallabelimage.nii.gz Optional-Stopping-Value 0/1/2 : the labels grown through the mask; topology kept: 1 strict, 2 no handles", run: run_propagate },
    Operation { name: "oldPropagateLabelsThroughMask", dims: FLAT, usage: "oldPropagateLabelsThroughMask speed/binaryimagemask.nii.gz initiallabelimage.nii.gz Optional-Stopping-Value 0/1/2 : the same with ANTs' older filter, and its times (_speed) and fronts (_label)", run: run_old_propagate },
    Operation { name: "FastMarchingSegmentation", dims: ALL, usage: "FastMarchingSegmentation : ANTs has disabled it: see PropagateLabelsThroughMask", run: run_disabled },
    Operation { name: "FastMarchingExtension", dims: ALL, usage: "FastMarchingExtension speedimage.ext labelimage.ext valueimage.ext : the values of the label's contour carried through the image", run: run_extension },
];

/// ITK-160: a front that ends an axis of the image.
fn border_notice(ctx: &mut Context<'_>, border: bool) {
    if border {
        ctx.notices.add(
            &defects::ITK_160,
            if ctx.fix() {
                "the fronts leave the image's border voxels; ITK's stop there"
            } else {
                "the fronts stop at the image's border voxels, as ITK's"
            },
        );
    }
}

fn run_propagate(ctx: &mut Context<'_>) -> Result<(), OpError> {
    propagate(ctx, Propagation::Itk)
}

fn run_old_propagate(ctx: &mut Context<'_>) -> Result<(), OpError> {
    propagate(ctx, Propagation::Ants)
}

/// `ImageMath d out PropagateLabelsThroughMask speed labels [stop=100] [topology=0]`.
fn propagate(ctx: &mut Context<'_>, operation: Propagation) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let speed_name = ctx.required(4)?.to_owned();
    let labels_name = ctx.required(5)?.to_owned();
    let stop = ctx.number_or(6, 100.0) as f32;
    let check = match ctx.integer_or(7, 0)? {
        1 => TopologyCheck::Strict,
        2 => TopologyCheck::NoHandles,
        _ => TopologyCheck::Nothing,
    };
    let speed: AntsImage<f32> = ctx.read(&speed_name)?;
    let labels: AntsImage<f32> = ctx.read(&labels_name)?;
    let size = labels.size().to_vec();
    let apart = other_size(ctx, &speed_name, speed.size(), &size)?;
    let names = match operation {
        Propagation::Itk => None,
        Propagation::Ants => Some(split_name(ctx, &output).ok_or_else(|| {
            OpError::crash(format!(
                "larmorx: {}: the output '{output}' has no extension (ANTs aborts: std::string::substr throws)",
                ctx.op()
            ))
        })?),
    };
    if check != TopologyCheck::Nothing && ctx.dim == 4 {
        let op = ctx.op().to_owned();
        let _ = writeln!(
            ctx.err,
            "larmorx: {op}: topology is checked in 2D and 3D only (as in ITK)"
        );
    }
    let mode = ctx.notices.mode();
    let p = if apart {
        fronts::propagate_apart(speed.view(), labels.view(), operation, check, stop)?
    } else {
        fronts::propagate_labels(speed.view(), &labels.data, operation, check, stop, mode)?
    };
    border_notice(ctx, p.border);
    if p.components {
        ctx.notices.add(
            &defects::ITK_161,
            if ctx.fix() {
                "separate parts of a label may merge (topology 2); ITK's filter knows no part that grew and keeps them apart"
            } else {
                "separate parts of a label do not merge (topology 2), as in ITK"
            },
        );
    }
    if p.refused > 0 {
        ctx.notices.add(
            &defects::ANTS_215,
            format!(
                "{} voxels the topology check refuses {}",
                p.refused,
                if ctx.fix() {
                    "are not labelled; ANTs labels them"
                } else {
                    "are labelled all the same, as in ANTs"
                }
            ),
        );
    }
    let grown = labels.with_data(p.labels);
    let Some((stem, extension)) = names else {
        ctx.write(&output, grown)?;
        return Ok(());
    };
    let label_grid = speed.derived(vec![0u8; speed.len()]);
    ctx.write(&format!("{stem}_speed{extension}"), speed.with_data(p.time))?;
    ctx.write(&output, grown)?;
    let Some(front) = p.front else {
        return Err(OpError::crash(format!(
            "larmorx: {}: no label above 0 in the mask: no front to write (ANTs crashes here)",
            ctx.op()
        )));
    };
    ctx.write(
        &format!("{stem}_label{extension}"),
        label_grid.with_data(front),
    )?;
    Ok(())
}

/// `ImageMath d out FastMarchingSegmentation ...`: ANTs prints that it is disabled, and exits 0.
fn run_disabled(ctx: &mut Context<'_>) -> Result<(), OpError> {
    Err(OpError::Reported {
        message: format!(
            "{}{} This function has been disabled --- see PropagateLabelsThroughMask ",
            ctx.output(),
            ctx.argc()
        ),
        to_stderr: false,
    })
}

/// `ImageMath d out FastMarchingExtension speed labels values`.
fn run_extension(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 7 {
        return Err(ctx.too_few("a speed image, a label image and a value image"));
    }
    let output = ctx.output().to_owned();
    let names = [4, 5, 6].map(|i| ctx.argv[i].clone());
    let speed: AntsImage<f32> = ctx.read(&names[0])?;
    let labels: AntsImage<f32> = ctx.read(&names[1])?;
    let values: AntsImage<f32> = ctx.read(&names[2])?;
    let size = labels.size().to_vec();
    same_size(ctx, &names[0], speed.size(), &size)?;
    same_size(ctx, &names[2], values.size(), &size)?;
    let mode = ctx.notices.mode();
    let e = fronts::extend_values(speed.view(), &labels.data, &values.data, mode)?;
    border_notice(ctx, e.border);
    if e.unwritten > 0 {
        ctx.notices.add(
            &defects::ITK_162,
            format!(
                "{} voxels inside the label {}",
                e.unwritten,
                if ctx.fix() {
                    "keep their values; ITK never writes them (memory)"
                } else {
                    "are 0: ITK never writes them (memory)"
                }
            ),
        );
    }
    ctx.write(&output, speed.derived(e.values))?;
    Ok(())
}
