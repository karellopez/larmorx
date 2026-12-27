// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations that make tables of a 4D series, on the command line
//! (`ImageMath_Templates.hxx`, ANTs v2.6.5); the computations are in
//! [`crate::image_math::confounds`].

use larmorx_core::defects;
use larmorx_image::itk_math::almost_equal_f32;

use super::series::{no_extension, read_volume};
use super::values::{file_start, split_name};
use super::{Context, OpError, Operation};
use crate::image::AntsImage;
use crate::image_math::confounds::{self, Series};
use crate::image_math::grids::default_geometry;

const TIME: &[usize] = &[4];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "TimeSeriesToMatrix", dims: TIME, usage: "TimeSeriesToMatrix 4D_TimeSeries.nii.gz mask : the voxels of the mask as a table (.csv), a row per volume and a column per voxel", run: run_matrix },
    Operation { name: "ComputeTimeSeriesLeverage", dims: TIME, usage: "ComputeTimeSeriesLeverage 4D_TimeSeries.nii.gz k_neighbors : a table (.csv) of each volume's leverage, raw and against its neighbours'", run: run_leverage },
    Operation { name: "ThreeTissueConfounds", dims: TIME, usage: "ThreeTissueConfounds 4D_TimeSeries.nii.gz LabelImage.nii.gz csf-label wm-label : the mean global, CSF and WM signals (<out>_compcorr.csv)", run: run_three_tissues },
    Operation { name: "CompCorrAuto", dims: TIME, usage: "CompCorrAuto 4D_TimeSeries.nii.gz LabelImage.nii.gz {n=4} : the global signal and n components of the most variable voxels, the series without them and its standard deviation", run: run_comp_corr },
];

/// The grid of a label image or a mask against the series' volumes. ANTs walks the label image and
/// reads the series at its indices: a smaller one is a part of the volume (an error by default,
/// ANTS-07), a larger one reads outside the series (an error in both modes).
fn check_grid(
    ctx: &mut Context<'_>,
    name: &str,
    size: &[usize],
    volume: &[usize],
    smaller_is_defined: bool,
) -> Result<(), OpError> {
    if size == volume {
        return Ok(());
    }
    let sizes = format!("'{name}' is {size:?}, the volumes {volume:?}");
    let larger = size.iter().zip(volume).any(|(a, b)| a > b);
    if ctx.fix() || larger || !smaller_is_defined {
        ctx.notices.add(
            &defects::ANTS_07,
            format!("{sizes}: an error; ANTs reads the voxels at the same indices, or outside the images"),
        );
        return Err(OpError::crash(format!(
            "larmorx: ImageMath {}: {sizes}: not the same grid (ANTS-07)",
            ctx.op()
        )));
    }
    ctx.notices.add(
        &defects::ANTS_07,
        format!("{sizes}: only the voxels they share are used, as in ANTs"),
    );
    Ok(())
}

/// The offsets in the volume of the voxels of `label` that `keep` keeps, in scan order.
fn voxels(label: &AntsImage<f32>, volume: &[usize], keep: impl Fn(f32) -> bool) -> Vec<usize> {
    let own = larmorx_image::strides(volume);
    let same = label.size() == volume;
    label
        .data
        .iter()
        .enumerate()
        .filter(|&(_, &l)| keep(l))
        .map(|(linear, _)| {
            if same {
                return linear;
            }
            let (mut rest, mut at) = (linear, 0);
            for (&n, &step) in label.size().iter().zip(&own) {
                at += (rest % n) * step;
                rest /= n;
            }
            at
        })
        .collect()
}

fn series(image: &AntsImage<f32>) -> Series<'_> {
    Series {
        data: &image.data,
        volume: image.size()[..3].iter().product(),
    }
}

/// An image the operation reads only when its name has more than 3 characters; it returns
/// without a word otherwise (exit status 0, ANTS-04).
fn named(ctx: &mut Context<'_>, name: &str) -> Result<(), OpError> {
    if name.len() <= 3 && !ctx.fix() {
        return Err(ctx.too_few("an image name of more than 3 characters (ANTS-03)"));
    }
    Ok(())
}

/// `TimeSeriesToMatrix`: `ImageMath 4 out.csv TimeSeriesToMatrix series mask`.
fn run_matrix(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    // ANTs takes the extension from the name's first dot (ANTS-194).
    let own = &output[file_start(&output)..];
    let ants = own.find('.').map_or("", |i| &own[i..]);
    let last = own.rfind('.').map_or("", |i| &own[i..]);
    let mut extension = ants;
    if ants != last && [".csv", ".mha"].contains(&last) {
        if ctx.fix() {
            extension = last;
            ctx.notices.add(
                &defects::ANTS_194,
                format!("'{output}' is a {last} file; ANTs takes '{ants}' for its extension and writes nothing"),
            );
        } else {
            ctx.notices.add(
                &defects::ANTS_194,
                format!("'{ants}' is taken for the extension of '{output}' and nothing is written, as in ANTs"),
            );
        }
    }
    let table = match extension {
        ".csv" => true,
        ".mha" => false,
        _ => return Err(ctx.too_few("an output named .csv or .mha")),
    };
    let fn1 = ctx.required(4)?.to_owned();
    let mask_name = ctx.required(5)?.to_owned();
    named(ctx, &fn1)?;
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    named(ctx, &mask_name)?;
    let d = std::mem::replace(&mut ctx.dim, 3);
    let mask = ctx.read_long_required(&mask_name);
    ctx.dim = d;
    let mask: AntsImage<f32> = mask?;
    let volume = image.size()[..3].to_vec();
    check_grid(ctx, &mask_name, mask.size(), &volume, false)?;
    let inside = voxels(&mask, &volume, |v| v >= 0.5);
    if inside.is_empty() {
        return Err(ctx.too_few("a mask with a voxel of at least 0.5"));
    }
    let series = series(&image);
    if table {
        let text = confounds::matrix_csv(series, &inside, ctx.n_threads)?;
        return ctx.write_text(&output, &text);
    }
    // An image: a column per volume, a row per voxel of the mask.
    let times = series.times();
    let out = AntsImage {
        data: inside
            .iter()
            .flat_map(|&v| (0..times).map(move |t| series.at(v, t) as f32))
            .collect::<Vec<f32>>(),
        geometry: default_geometry(&[times, inside.len()]),
        meta: Default::default(),
    };
    ctx.write(&output, out)?;
    Ok(())
}

/// `ComputeTimeSeriesLeverage`: `ImageMath 4 out.csv ComputeTimeSeriesLeverage series k`.
fn run_leverage(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let neighbours = ctx.integer(5)? as u32;
    named(ctx, &fn1)?;
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    if neighbours > i32::MAX as u32 && ctx.fix() {
        return Err(OpError::crash(
            "larmorx: ComputeTimeSeriesLeverage: the number of neighbours is negative",
        ));
    }
    let fix = ctx.fix();
    let rows = confounds::leverage(series(&image), neighbours, !fix, ctx.n_threads)?;
    // The window's other end, or a NaN, in every table of a series that has neighbours at all.
    let other = confounds::leverage(series(&image), neighbours, fix, ctx.n_threads)?;
    let changed = rows
        .iter()
        .zip(&other)
        .filter(|(a, b)| a.1.to_bits() != b.1.to_bits())
        .count();
    if changed > 0 {
        ctx.notices.add(
            &defects::ANTS_196,
            if fix {
                format!("{changed} distances take the k/2 volumes on both sides (0 without a neighbour); ANTs leaves the last one out")
            } else {
                format!("{changed} distances leave out the last of the neighbours (NaN without one), as in ANTs")
            },
        );
    }
    ctx.write_text(&output, &confounds::leverage_csv(&rows))
}

/// The `unsigned int` ANTs makes of `argv[i]`, or the default.
fn label(ctx: &Context<'_>, i: usize, default: u32) -> Result<u32, OpError> {
    Ok(ctx.integer_or(i, default as i32)? as u32)
}

/// The series and the label image of the two operations below; ANTs reads both before anything.
fn read_both(ctx: &mut Context<'_>) -> Result<(AntsImage<f32>, AntsImage<f32>, String), OpError> {
    let fn1 = ctx.required(4)?.to_owned();
    let labels = ctx.required(5)?.to_owned();
    named(ctx, &fn1)?;
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    named(ctx, &labels)?;
    if labels.len() <= 3 {
        ctx.notices.add(
            &defects::ANTS_03,
            format!("the image '{labels}' is read like any other name; this ImageMath operation reads no name of 3 characters or fewer"),
        );
    }
    let label = read_volume(ctx, &labels)?;
    Ok((image, label, labels))
}

/// `ThreeTissueConfounds`: `ImageMath 4 out.nii.gz ThreeTissueConfounds series labels [csf=3]
/// [wm=1]`: writes `out_compcorr.csv`.
fn run_three_tissues(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    ctx.required(5)?;
    let csf = label(ctx, 6, 3)? as f32;
    let white = label(ctx, 7, 1)? as f32;
    let Some((stem, _)) = split_name(ctx, &output) else {
        return Err(no_extension("ThreeTissueConfounds", &output));
    };
    let (image, labels, name) = read_both(ctx)?;
    let volume = image.size()[..3].to_vec();
    check_grid(ctx, &name, labels.size(), &volume, true)?;
    let of = |l: f32| voxels(&labels, &volume, |v| almost_equal_f32(v, l));
    let (all, csf_voxels, white_voxels) =
        (voxels(&labels, &volume, |v| v > 0.0), of(csf), of(white));
    if all.is_empty() {
        return Err(ctx.too_few("a label image with voxels above 0"));
    }
    if white_voxels.is_empty() {
        return Err(ctx.too_few(&format!("voxels of the white matter's label {white}")));
    }
    if csf_voxels.is_empty() {
        return Err(OpError::crash(format!(
            "larmorx: ThreeTissueConfounds: no voxel has the CSF's label {csf} (ANTs writes its table outside its memory and crashes)"
        )));
    }
    refuse_endless(ctx, series(&image), &all)?;
    let columns = confounds::three_tissues(
        series(&image),
        &all,
        &csf_voxels,
        &white_voxels,
        ctx.n_threads,
    )?;
    let text = confounds::table_csv(&["GlobalSignal", "CSF", "WM"], &columns);
    ctx.write_text(&format!("{stem}_compcorr.csv"), &text)
}

/// ANTS-237: ANTs dies of values whose variance is beyond single precision.
fn refuse_endless(
    ctx: &mut Context<'_>,
    series: confounds::Series<'_>,
    voxels: &[usize],
) -> Result<(), OpError> {
    let n = confounds::endless_deviations(series, voxels, ctx.n_threads)?;
    if n == 0 {
        return Ok(());
    }
    ctx.notices.add(
        &defects::ANTS_237,
        if ctx.fix() {
            format!("{n} voxels vary beyond single precision, which their histogram takes; ANTs dies of it")
        } else {
            format!("{n} voxels vary beyond single precision: an error; ANTs dies of it")
        },
    );
    if ctx.fix() {
        return Ok(());
    }
    Err(OpError::crash(format!(
        "larmorx: ImageMath {}: {n} voxels vary beyond single precision; ANTs counts them outside its histogram and dies (ANTS-237)",
        ctx.op()
    )))
}

/// `CompCorrAuto`: `ImageMath 4 out.nii.gz CompCorrAuto series labels [n=4]`: writes
/// `out_compcorr.csv`, `out_corrected.nii.gz` and `out_variance.nii.gz`.
fn run_comp_corr(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    ctx.required(5)?;
    let components = label(ctx, 6, 4)? as usize;
    let Some((stem, extension)) = split_name(ctx, &output) else {
        return Err(no_extension("CompCorrAuto", &output));
    };
    let (mut image, labels, name) = read_both(ctx)?;
    let volume = image.size()[..3].to_vec();
    check_grid(ctx, &name, labels.size(), &volume, true)?;
    // The brain is label 1; ANTs counts those voxels and then fills its matrix with every voxel
    // above 0 (ANTS-204).
    let brain = voxels(&labels, &volume, |v| almost_equal_f32(v, 1.0));
    let positive = voxels(&labels, &volume, |v| v > 0.0).len();
    if brain.is_empty() {
        return Err(ctx.too_few("voxels of label 1, the brain"));
    }
    if positive != brain.len() {
        let what = format!("{} voxels have other labels than 1", positive - brain.len());
        if !ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_204,
                format!("{what}: an error; ANTs writes them outside its memory"),
            );
            return Err(OpError::crash(format!(
                "larmorx: CompCorrAuto: {what}; ANTs writes them outside its memory (ANTS-204)"
            )));
        }
        ctx.notices.add(
            &defects::ANTS_204,
            format!("{what} and are left out; ANTs writes them outside its memory"),
        );
    }
    let times = image.size()[3];
    if components > times {
        return Err(OpError::crash(format!(
            "larmorx: CompCorrAuto: {components} components of {times} volumes (ANTs reads outside its memory)"
        )));
    }
    refuse_endless(ctx, series(&image), &brain)?;
    let Some(out) = confounds::comp_corr(series(&image), &brain, components, ctx.n_threads)? else {
        return Err(OpError::crash(
            "larmorx: CompCorrAuto: no voxel of the brain varies in time (ANTs writes a table of memory it never set)",
        ));
    };
    if out.constant > 0 {
        ctx.notices.add(
            &defects::ANTS_204,
            format!(
                "{} series that never change are 0 in the corrected image; ANTs fills them with random numbers seeded by the clock",
                out.constant
            ),
        );
    }
    let headers: Vec<String> = std::iter::once("GlobalSignal".to_owned())
        .chain((1..=components).map(|k| format!("CompCorrVec{k}")))
        .collect();
    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
    let text = confounds::table_csv(&headers, &out.columns);
    ctx.write_text(&format!("{stem}_compcorr.csv"), &text)?;
    let whole: usize = volume.iter().product();
    for (row, block) in out
        .corrected
        .chunks_exact(brain.len())
        .zip(image.data.chunks_exact_mut(whole))
    {
        for (&v, &c) in brain.iter().zip(row) {
            block[v] = c;
        }
    }
    let mut deviation = AntsImage {
        data: vec![0.0f32; labels.data.len()],
        geometry: labels.geometry.clone(),
        meta: labels.meta.clone(),
    };
    let own = labels
        .data
        .iter()
        .enumerate()
        .filter(|&(_, &v)| almost_equal_f32(v, 1.0));
    for ((v, _), &d) in own.zip(&out.deviation) {
        deviation.data[v] = d;
    }
    ctx.write(&format!("{stem}_corrected{extension}"), image)?;
    ctx.write(&format!("{stem}_variance{extension}"), deviation)?;
    Ok(())
}
