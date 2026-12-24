// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on 4D time series on the command line (`ImageMath_Templates.hxx`,
//! ANTs v2.6.5); the computations are in [`crate::image_math::series`].

use larmorx_core::defects;

use super::grids::{check_spacing, collapsed};
use super::values::{file_start, split_name};
use super::{Context, OpError, Operation};
use crate::image::AntsImage;
use crate::image_math::{grids, series};

const TIME: &[usize] = &[4];

macro_rules! op {
    ($name:literal, $run:ident, $usage:literal) => {
        Operation {
            name: $name,
            dims: TIME,
            usage: $usage,
            run: $run,
        }
    };
}

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    op!("nvols", run_nvols, "nvols 4D_TimeSeries.nii.gz : prints the number of volumes"),
    op!("TimeSeriesMask", run_mask, "TimeSeriesMask 4D_TimeSeries.nii.gz mask.nii.gz : 0 outside the mask in every volume"),
    op!("TimeSeriesAssemble", run_assemble, "TimeSeriesAssemble time_spacing time_origin *images.nii.gz : Outputs a 4D time-series image from a list of 3D volumes"),
    op!("TimeSeriesDisassemble", run_disassemble, "TimeSeriesDisassemble 4D_TimeSeries.nii.gz : Outputs n 3D image volumes for each time-point in time-series 4D image"),
    op!("TimeSeriesSubset", run_subset, "TimeSeriesSubset 4D_TimeSeries.nii.gz n : Outputs n 3D image sub-volumes extracted uniformly from the input time-series 4D image"),
    op!("TimeSeriesSimpleSubtraction", run_simple_subtraction, "TimeSeriesSimpleSubtraction image.nii.gz {mean=0} : the pair-wise differences of the volumes (or their mean)"),
    op!("SplitAlternatingTimeSeries", run_split, "SplitAlternatingTimeSeries image.nii.gz : Outputs 2 3D time series"),
    op!("AverageOverDimension", run_average, "AverageOverDimension image.nii.gz dimension : the mean along an axis (0 to 3)"),
    op!("PCASLQuantifyCBF", run_pcasl, "PCASLQuantifyCBF : (not implemented: ANTs does nothing for it)"),
];

/// `nvols` (`PrintHeader`): ANTs reads the series and prints nothing (ANTS-164).
fn run_nvols(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let fn1 = ctx.required(4)?.to_owned();
    if !ctx.fix() {
        let _: Option<AntsImage<f32>> = ctx.try_read(&fn1)?;
        ctx.notices
            .add(&defects::ANTS_164, "nvols prints nothing, as in ANTs");
        return Ok(());
    }
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let _ = writeln!(ctx.out, "{}", image.size()[3]);
    ctx.notices.add(
        &defects::ANTS_164,
        "nvols prints the number of volumes; ANTs prints nothing",
    );
    Ok(())
}

/// `TimeSeriesMask`: `ImageMath 4 out TimeSeriesMask series mask`; writes the series it read.
fn run_mask(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() <= 5 {
        return Err(ctx.too_few("a series and a mask"));
    }
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.required(5)?.to_owned();
    let mut image: AntsImage<f32> = ctx.read(&fn1)?;
    let mask: AntsImage<f32> = read_volume(ctx, &fn2)?;
    let volume = &image.size()[..3];
    if mask.size() != volume {
        let larger = mask.size().iter().zip(volume).any(|(m, v)| m > v);
        let sizes = format!("the mask {:?}, the volumes {volume:?}", mask.size());
        if larger || ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_07,
                format!("{sizes}: an error; ANTs masks the voxels they share, or writes outside the series"),
            );
            return Err(OpError::crash(format!(
                "larmorx: TimeSeriesMask: {sizes}: not the same grid (ANTS-07)"
            )));
        }
        ctx.notices.add(
            &defects::ANTS_07,
            format!("{sizes}: only the voxels they share are masked, as in ANTs"),
        );
    }
    series::mask_series(&mut image, &mask);
    ctx.write(&output, image)?;
    Ok(())
}

/// A 3D image, whatever the operation's dimension.
pub(super) fn read_volume(ctx: &mut Context<'_>, name: &str) -> Result<AntsImage<f32>, OpError> {
    let d = std::mem::replace(&mut ctx.dim, 3);
    let image = ctx.read(name);
    ctx.dim = d;
    image
}

/// `TimeSeriesAssemble`: `ImageMath 4 out TimeSeriesAssemble spacing origin volumes...`.
fn run_assemble(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() <= 6 {
        return Err(ctx.too_few("a time spacing, a time origin and at least one volume"));
    }
    let output = ctx.output().to_owned();
    let spacing = f64::from(ctx.number(4)? as f32);
    let origin = f64::from(ctx.number(5)? as f32);
    let names: Vec<String> = ctx.argv[6..].to_vec();
    // The series is allocated once and filled volume by volume, as in ANTs.
    let first = read_volume(ctx, &names[0])?;
    let size = first.size().to_vec();
    check_spacing("TimeSeriesAssemble", spacing)?;
    let mut out = series::assemble(&first, names.len(), spacing, origin)?;
    series::set_volume(&mut out, 0, &first);
    drop(first);
    for (t, name) in names.iter().enumerate().skip(1) {
        let v = read_volume(ctx, name)?;
        if v.size() != size {
            let sizes = format!("'{name}' is {:?}, the first volume {size:?}", v.size());
            let larger = v.size().iter().zip(&size).any(|(a, b)| a > b);
            if larger || ctx.fix() {
                ctx.notices.add(
                    &defects::ANTS_181,
                    format!("{sizes}: an error; ANTs copies the voxels by their indices"),
                );
                return Err(OpError::crash(format!(
                    "larmorx: TimeSeriesAssemble: {sizes} (ANTS-181)"
                )));
            }
            ctx.notices.add(
                &defects::ANTS_181,
                format!(
                    "{sizes}: its voxels are copied by their indices and the rest is 0, as in ANTs"
                ),
            );
        }
        series::set_volume(&mut out, t, &v);
    }
    ctx.write(&output, out)?;
    Ok(())
}

/// The name without a dot that an operation cannot number.
pub(super) fn no_extension(op: &str, output: &str) -> OpError {
    OpError::crash(format!(
        "larmorx: {op}: the output '{output}' has no extension (ANTs aborts: std::string::substr throws)"
    ))
}

/// `TimeSeriesDisassemble`: `ImageMath 4 out.nii.gz TimeSeriesDisassemble series`: writes
/// `out1000.nii.gz`, `out1001.nii.gz` and so on.
fn run_disassemble(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    if fn1.len() <= 3 && !ctx.fix() {
        return Err(ctx.too_few("an image name of more than 3 characters (ANTS-03)"));
    }
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    // The name is split at the first dot of the file's name (unlike the operations below).
    let folder = file_start(&output);
    let Some(dot) = output[folder..].find('.').map(|p| folder + p) else {
        return Err(no_extension("TimeSeriesDisassemble", &output));
    };
    for t in 0..image.size()[3] {
        let v = grids::extract(&image, t).map_err(|e| collapsed("TimeSeriesDisassemble", &e))?;
        let name = format!("{}{}{}", &output[..dot], 1000 + t, &output[dot..]);
        ctx.write(&name, v)?;
    }
    Ok(())
}

/// `TimeSeriesSubset`: `ImageMath 4 out.nii.gz TimeSeriesSubset series n`: writes
/// `out100.nii.gz` and so on, volumes `trunc(i · volumes / n)`.
fn run_subset(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let asked = ctx.integer(5)? as u32 as usize;
    let Some((stem, extension)) = split_name(ctx, &output) else {
        return Err(no_extension("TimeSeriesSubset", &output));
    };
    if fn1.len() <= 3 && !ctx.fix() {
        return Err(ctx.too_few("an image name of more than 3 characters (ANTS-03)"));
    }
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let volumes = image.size()[3];
    if asked == 0 && ctx.fix() {
        ctx.notices.add(
            &defects::ANTS_183,
            "0 volumes: an error; ANTs writes nothing and exits 0",
        );
        return Err(OpError::crash(
            "larmorx: TimeSeriesSubset: 0 volumes asked for",
        ));
    }
    if asked == 0 {
        ctx.notices.add(
            &defects::ANTS_183,
            "0 volumes: nothing is written, as in ANTs",
        );
    }
    let (n, step) = if asked >= volumes {
        (volumes, 1.0)
    } else {
        (asked, volumes as f32 / asked as f32)
    };
    for i in 0..n {
        let t = ((i as f32 * step) as usize).min(volumes - 1);
        let v = grids::extract(&image, t).map_err(|e| collapsed("TimeSeriesSubset", &e))?;
        ctx.write(&format!("{stem}{}{extension}", 100 + i), v)?;
    }
    Ok(())
}

/// `TimeSeriesSimpleSubtraction`: `ImageMath 4 out TimeSeriesSimpleSubtraction series
/// [mean=0]`.
fn run_simple_subtraction(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let mean = ctx.integer_or(5, 0)? > 0;
    if fn1.len() <= 3 && !ctx.fix() {
        return Err(ctx.too_few("an image name of more than 3 characters (ANTS-03)"));
    }
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    if image.size()[3] < 2 {
        return Err(OpError::crash(
            "larmorx: TimeSeriesSimpleSubtraction: a series of one volume has no pair (ANTs aborts: ITK cannot write an empty image)",
        ));
    }
    let pairs = series::simple_subtraction(&image, ctx.n_threads)?;
    if !mean {
        ctx.write(&output, pairs)?;
        return Ok(());
    }
    let mode = ctx.notices.mode();
    let (out, notices) = series::average_over_axis(&pairs, 3, ctx.n_threads, mode)
        .map_err(|e| collapsed("TimeSeriesSimpleSubtraction", &e))?;
    ctx.notices.extend(notices);
    ctx.write(&output, out)?;
    Ok(())
}

/// `SplitAlternatingTimeSeries`: `ImageMath 4 out.nii.gz SplitAlternatingTimeSeries series`:
/// writes `out0.nii.gz` and `out1.nii.gz`. ANTs aborts for every series (ANTS-184).
fn run_split(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let Some((stem, extension)) = split_name(ctx, &output) else {
        return Err(no_extension("SplitAlternatingTimeSeries", &output));
    };
    if fn1.len() <= 3 && !ctx.fix() {
        return Err(ctx.too_few("an image name of more than 3 characters (ANTS-03)"));
    }
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    if image.size()[3] < 2 {
        return Err(OpError::crash(
            "larmorx: SplitAlternatingTimeSeries: a series of one volume has no halves (ANTs aborts: ITK cannot write an empty image)",
        ));
    }
    if !ctx.fix() {
        ctx.notices.add(
            &defects::ANTS_184,
            "SplitAlternatingTimeSeries stops, as in ANTs",
        );
        return Err(OpError::crash(
            "larmorx: SplitAlternatingTimeSeries: ANTs aborts here for every series (its filter has no method for ITK 5's threading, ANTS-184)",
        ));
    }
    ctx.notices.add(
        &defects::ANTS_184,
        "the two halves are written; ANTs aborts",
    );
    for (k, half) in series::split_alternating(&image).into_iter().enumerate() {
        ctx.write(&format!("{stem}{k}{extension}"), half)?;
    }
    Ok(())
}

/// `AverageOverDimension`: `ImageMath 4 out AverageOverDimension series axis`.
fn run_average(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 6 {
        return Err(ctx.too_few("an image and an axis"));
    }
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let axis = ctx.integer(5)?;
    if fn1.len() <= 3 && !ctx.fix() {
        return Err(ctx.too_few("an image name of more than 3 characters (ANTS-03)"));
    }
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let Some(axis) = usize::try_from(axis).ok().filter(|&a| a < 4) else {
        return Err(OpError::crash(format!(
            "larmorx: AverageOverDimension: axis {axis} of a 4-dimensional image (ANTs aborts or writes outside its memory)"
        )));
    };
    let mode = ctx.notices.mode();
    let (out, notices) = series::average_over_axis(&image, axis, ctx.n_threads, mode)
        .map_err(|e| collapsed("AverageOverDimension", &e))?;
    ctx.notices.extend(notices);
    ctx.write(&output, out)?;
    Ok(())
}

/// `PCASLQuantifyCBF`: ANTs' dispatch table names it and does nothing (its call is commented
/// out, ANTS-182).
fn run_pcasl(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.fix() {
        ctx.notices.add(
            &defects::ANTS_182,
            "PCASLQuantifyCBF is an error; ANTs does nothing and exits 0",
        );
        return Err(OpError::crash(
            "larmorx: PCASLQuantifyCBF is not implemented in ANTs (pCASL is the operation that computes the CBF)",
        ));
    }
    ctx.notices.add(
        &defects::ANTS_182,
        "PCASLQuantifyCBF does nothing, as in ANTs",
    );
    Ok(())
}
