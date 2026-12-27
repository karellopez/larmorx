// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on perfusion and magnetization transfer images, and those that
//! interpolate a series in time, on the command line (`ImageMath_Templates.hxx`, ANTs v2.6.5);
//! the computations are in [`crate::image_math::perfusion`] and [`crate::image_math::timing`].

use larmorx_core::defects::{self, UpstreamDefects};

use super::grids::collapsed;
use super::{Context, OpError, Operation};
use crate::cli::cstd::{atof, format_g};
use crate::image::AntsImage;
use crate::image_math::perfusion::{self, Labelling, PulsedParameters};
use crate::image_math::timing::{self, InTime};
use crate::image_math::{grids, series};

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "TimeSeriesInterpolationSubtraction", dims: &[4], usage: "TimeSeriesInterpolationSubtraction image.nii.gz {linear|sinc|bspline} {mean=0} {control.nii.gz} {label.nii.gz} : the control minus the label volumes, both interpolated at the same times", run: run_subtraction },
    Operation { name: "SliceTimingCorrection", dims: &[4], usage: "SliceTimingCorrection image.nii.gz sliceTiming [sinc / bspline] [sincRadius=4 / bsplineOrder=3] : Outputs a slice-timing corrected 4D time series", run: run_slice_timing },
    Operation { name: "PASL", dims: &[3, 4], usage: "PASL 3D/4D_TimeSeries.nii.gz BoolFirstImageIsControl M0Image : computes the PASL model of CBF", run: run_pasl },
    Operation { name: "pCASL", dims: &[3, 4], usage: "pCASL 3D/4D_TimeSeries.nii.gz BoolFirstImageIsControl M0Image : computes the pCASL model of CBF", run: run_pcasl },
    Operation { name: "PASLQuantifyCBF", dims: &[3, 4], usage: "PASLQuantifyCBF mag_ratio.nii.gz M0Image [TI1=700] [TI2=1900] [T1blood=1664] [Lambda=0.9] [Alpha=0.95] [SliceDelay=45] : a CBF image in ml/100g/min", run: run_quantify },
    Operation { name: "MTR", dims: &[3], usage: "MTR M0Image M1Image [MaskImage] : the magnetization transfer ratio (M0-M1)/M0, within 0 and 1", run: run_mtr },
];

fn named(ctx: &mut Context<'_>, name: &str) -> Result<(), OpError> {
    if name.len() <= 3 && !ctx.fix() {
        return Err(ctx.too_few("an image name of more than 3 characters (ANTS-03)"));
    }
    Ok(())
}

/// `-` for a word an operation does not know and ANTs takes for its default without a word
/// (ANTS-205): an error unless reproducing.
fn unknown(ctx: &mut Context<'_>, word: &str, known: &str, ants: &str) -> Result<(), OpError> {
    if ctx.fix() {
        ctx.notices.add(
            &defects::ANTS_205,
            format!("'{word}' is an error; ANTs {ants} without a word"),
        );
        return Err(OpError::crash(format!(
            "larmorx: ImageMath {}: '{word}' is not {known} (ANTS-205)",
            ctx.op()
        )));
    }
    ctx.notices
        .add(&defects::ANTS_205, format!("'{word}': ANTs {ants}"));
    Ok(())
}

/// `TimeSeriesInterpolationSubtraction`.
fn run_subtraction(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let method = match ctx.arg(5).map(str::to_owned).as_deref() {
        None | Some("linear") => InTime::Linear,
        Some("sinc") => InTime::Sinc(4),
        Some("bspline") => InTime::BSpline(3),
        Some(other) => {
            unknown(
                ctx,
                other,
                "linear, sinc or bspline",
                "interpolates linearly",
            )?;
            InTime::Linear
        }
    };
    let mean = ctx.integer_or(6, 0)? > 0;
    named(ctx, &fn1)?;
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    if image.size()[3] % 2 == 1 {
        if !ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_198,
                "an odd number of volumes stops here, as in ANTs",
            );
            return Err(OpError::crash(
                "larmorx: TimeSeriesInterpolationSubtraction: an odd number of volumes; ANTs writes the last one outside its memory (ANTS-198)",
            ));
        }
        ctx.notices.add(
            &defects::ANTS_198,
            "the last volume of an odd number is the control's; ANTs writes it outside its memory",
        );
    }
    let mode = ctx.notices.mode();
    let run = |mode| timing::interpolated_subtraction(&image, method, ctx.n_threads, mode);
    let (out, notices) = run(mode)?;
    // Where it matters: label volumes that change in time.
    let volume: usize = image.size()[..3].iter().product();
    let labels: Vec<&[f32]> = image.data.chunks_exact(volume).skip(1).step_by(2).collect();
    let varies = labels.windows(2).any(|w| w[0] != w[1]);
    // (The interpolation's rounding can still tell the two places of a constant apart.)
    let differs = |mode| -> Result<bool, OpError> {
        let (other, _) = run(mode)?;
        Ok(other.label.data != out.label.data)
    };
    if varies
        || differs(if mode.fix() {
            UpstreamDefects::Reproduce
        } else {
            UpstreamDefects::Fix
        })?
    {
        ctx.notices.add(
            &defects::ANTS_197,
            if mode.fix() {
                "the label volumes stand one repetition time after the control's; ANTs places them two after"
            } else {
                "the label volumes stand two repetition times after the control's, one too late, as in ANTs"
            },
        );
    }
    ctx.notices.extend(notices);
    if mean {
        let (average, notices) = series::average_over_axis(&out.difference, 3, ctx.n_threads, mode)
            .map_err(|e| collapsed("TimeSeriesInterpolationSubtraction", &e))?;
        ctx.notices.extend(notices);
        ctx.write(&output, average)?;
    } else {
        ctx.write(&output, out.difference)?;
    }
    if let Some(name) = ctx.arg(7).map(str::to_owned) {
        ctx.write(&name, out.control)?;
        let Some(name) = ctx.arg(8).map(str::to_owned) else {
            if ctx.fix() {
                ctx.notices.add(
                    &defects::ANTS_198,
                    "only the control series is asked for and written; ANTs aborts after it",
                );
                return Ok(());
            }
            ctx.notices.add(
                &defects::ANTS_198,
                "a control series without a label series ends in an error, as in ANTs",
            );
            return Err(OpError::crash(
                "larmorx: TimeSeriesInterpolationSubtraction: no name for the label series; ANTs reads past its arguments (ANTS-198)",
            ));
        };
        ctx.write(&name, out.label)?;
    }
    Ok(())
}

/// `SliceTimingCorrection`: ANTs' filter has no method for ITK 5's threading, so it writes
/// nothing for any series and ends with exit status 0 (ANTS-199).
fn run_slice_timing(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 5 {
        let _ = writeln!(
            ctx.out,
            "Usage: ImageMath 4 out.nii.gz SliceTimingCorrection input.nii.gz [sliceTiming] [sinc/bspline] [sincRadius=4/bsplineOrder=3]"
        );
        return Err(ctx.too_few("a series"));
    }
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let mut delay = ctx.number_or(5, 0.0) as f32;
    let method = match ctx.arg(6).map(str::to_owned).as_deref() {
        None | Some("linear") => InTime::Linear,
        Some("sinc") => InTime::Sinc(ctx.integer_or(7, 4)? as u32 as usize),
        Some("bspline") => InTime::BSpline(ctx.integer_or(7, 3)? as u32),
        Some(other) => {
            unknown(
                ctx,
                other,
                "linear, sinc or bspline",
                "interpolates linearly",
            )?;
            InTime::Linear
        }
    };
    named(ctx, &fn1)?;
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let (slices, tr) = (image.size()[2], image.geometry.spacing[3]);
    let default = larmorx_image::itk_math::almost_equal_f32(delay, 0.0);
    if default {
        delay = (tr / slices as f64) as f32;
    }
    if !ctx.fix() {
        if delay * slices as f32 > tr as f32 {
            delay -= 1.0e-8;
        }
        let covered = slices as f64 * f64::from(delay);
        let left = tr - covered;
        if left < 0.0 {
            let _ = writeln!(
                ctx.out,
                "Timing diff = {}\nTiming coverage = {}\nVolume timing = {}\nSlice dimension = 2\nSlice Dimension Size = {slices}",
                format_g(left),
                format_g(covered),
                format_g(tr)
            );
        }
        ctx.notices.add(
            &defects::ANTS_199,
            "SliceTimingCorrection writes nothing, as in ANTs",
        );
        return Err(ctx.too_few("another program: ANTs' filter has no method for ITK 5's threading and writes nothing (ANTS-199)"));
    }
    // Exact where nothing is given; else the number as it is written.
    let delay = if default {
        tr / slices as f64
    } else {
        ctx.number_or(5, 0.0)
    };
    if delay < 0.0 || delay * slices as f64 > tr * (1.0 + 1e-6) {
        ctx.notices.add(
            &defects::ANTS_199,
            "a delay that does not fit is an error; ANTs writes nothing and exits 0",
        );
        return Err(OpError::crash(format!(
            "larmorx: SliceTimingCorrection: {slices} slices of {} do not fit in the volumes' time of {}",
            format_g(delay),
            format_g(tr)
        )));
    }
    let out = timing::slice_timing(&image, delay, method, ctx.n_threads)?;
    ctx.notices.add(
        &defects::ANTS_199,
        "the corrected series is written; ANTs writes nothing",
    );
    ctx.write(&output, out)?;
    Ok(())
}

fn run_pasl(ctx: &mut Context<'_>) -> Result<(), OpError> {
    run_flow(ctx, Labelling::Pulsed)
}

fn run_pcasl(ctx: &mut Context<'_>) -> Result<(), OpError> {
    run_flow(ctx, Labelling::PseudoContinuous)
}

/// `PASL` and `pCASL`: `ImageMath d out PASL series first-is-control [M0]`.
fn run_flow(ctx: &mut Context<'_>, labelling: Labelling) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let first = ctx.integer(5)? != 0;
    if let Some(list) = ctx.arg(7).map(str::to_owned) {
        unknown(
            ctx,
            &list,
            "an argument: the model's parameters are fixed",
            "ignores the parameter list its help names",
        )?;
    }
    named(ctx, &fn1)?;
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let last = image.size().len() - 1;
    let (volume_size, times) = (image.size()[..last].to_vec(), image.size()[last]);
    let op = ctx.op().to_owned();
    if !first && times < 2 {
        return Err(OpError::crash(format!(
            "larmorx: {op}: a series of one volume has no second one (ANTs aborts)"
        )));
    }
    let geometry = grids::without_last_axis(&image.geometry).map_err(|e| collapsed(&op, &e))?;
    let m0 = match ctx.arg(6).map(str::to_owned) {
        Some(name) if name.len() > 3 || (ctx.fix() && !name.is_empty()) => {
            let d = std::mem::replace(&mut ctx.dim, last);
            let m: Result<AntsImage<f32>, OpError> = ctx.read_long_required(&name);
            ctx.dim = d;
            Some(ctx.aligned(&name, &m?, &volume_size)?.into_owned())
        }
        _ => {
            let word = match labelling {
                Labelling::Pulsed => "calculatedM0",
                Labelling::PseudoContinuous => "calculated value",
            };
            let _ = writeln!(
                ctx.out,
                "Warning: using {word} as reference M0 value --- see see 'Impact of equilibrium magnetization of blood on ASL quantification' "
            );
            None
        }
    };
    let mode = ctx.notices.mode();
    let fix = mode.fix();
    let volume: usize = volume_size.iter().product();
    let slice: usize = volume_size[..2].iter().product();
    let run = |mode| {
        perfusion::blood_flow(
            &image.data,
            volume,
            slice,
            first,
            m0.as_deref(),
            labelling,
            mode,
            ctx.n_threads,
        )
    };
    let data = run(mode)?;
    let other = run(if fix {
        UpstreamDefects::Reproduce
    } else {
        UpstreamDefects::Fix
    })?;
    // Whether the models give different values somewhere (NaN has its own entry).
    let computed = data
        .iter()
        .zip(&other)
        .any(|(a, b)| a != b && !a.is_nan() && !b.is_nan());
    if computed && m0.as_ref().is_some_and(|m| m.iter().any(|&v| v != 0.0)) {
        ctx.notices.add(
            &defects::ANTS_200,
            if fix {
                "the M0 image's values are used; ANTs uses only its zeros and takes 2800 for the rest"
            } else {
                "the M0 image's values are not used: 2800 wherever it is not 0, as in ANTs"
            },
        );
    }
    if computed {
        ctx.notices.add(
            &defects::ANTS_201,
            match (labelling, fix) {
                (Labelling::Pulsed, true) => {
                    "the slice's delay is taken from the slice; ANTs takes it from the volume's number"
                }
                (Labelling::Pulsed, false) => {
                    "the slice's delay is taken from the volume's number, as in ANTs"
                }
                (Labelling::PseudoContinuous, true) => {
                    "the model of ANTs' help, with the control where it is said to be; ANTs computes another formula and takes the second volume of each pair for the control"
                }
                (Labelling::PseudoContinuous, false) => {
                    "ANTs' own formula, the second volume of each pair as the control, as in ANTs"
                }
            },
        );
    }
    let empty = m0.as_ref().map_or(0, |m| {
        m.iter()
            .filter(|&&v| larmorx_image::itk_math::almost_equal_f32(v, 0.0))
            .count()
    });
    let empty = if times < 2 { volume } else { empty };
    if empty > 0 {
        ctx.notices.add(
            &defects::ANTS_202,
            if fix {
                format!("{empty} voxels without a value are 0; ANTs writes NaN")
            } else {
                format!("{empty} voxels without a value are NaN, as in ANTs")
            },
        );
    }
    ctx.write(
        &output,
        AntsImage {
            data,
            geometry,
            meta: Default::default(),
        },
    )?;
    Ok(())
}

/// `PASLQuantifyCBF`: `ImageMath d out PASLQuantifyCBF difference M0 [NAME=value ...]`. ANTs
/// aborts for every image (ANTS-203).
fn run_quantify(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let m0_name = ctx.required(5)?.to_owned();
    let mut p = PulsedParameters::default();
    for word in ctx.argv.get(6..).unwrap_or_default().to_vec() {
        let (name, value) = word.split_once('=').unwrap_or((&word, ""));
        let value = atof(value);
        match name {
            "TI1" => p.ti1 = value,
            "TI2" => p.ti2 = value,
            "T1blood" => p.t1_blood = value,
            "Lambda" => p.lambda = value,
            "Alpha" => p.alpha = value,
            "SliceDelay" => p.slice_delay = value,
            _ => unknown(
                ctx,
                &word,
                "TI1=, TI2=, T1blood=, Lambda=, Alpha= or SliceDelay=",
                "ignores it",
            )?,
        }
    }
    named(ctx, &fn1)?;
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    named(ctx, &m0_name)?;
    if !ctx.fix() {
        ctx.notices
            .add(&defects::ANTS_203, "PASLQuantifyCBF stops, as in ANTs");
        return Err(OpError::crash(
            "larmorx: PASLQuantifyCBF: ANTs aborts here for every image (its filter has no method for ITK 5's threading, ANTS-203)",
        ));
    }
    if [p.ti1, p.t1_blood, p.lambda, p.alpha]
        .iter()
        .any(|v| v.is_nan() || *v <= 0.0)
    {
        return Err(OpError::crash(
            "larmorx: PASLQuantifyCBF: TI1, T1blood, Lambda and Alpha must be above 0",
        ));
    }
    let d = std::mem::replace(&mut ctx.dim, 3);
    let m0: Result<AntsImage<f32>, OpError> = ctx.read_long_required(&m0_name);
    ctx.dim = d;
    let m0 = m0?;
    if m0.size() != &image.size()[..3] {
        return Err(OpError::crash(format!(
            "larmorx: PASLQuantifyCBF: the M0 image is {:?}, the volumes {:?}: not the same grid",
            m0.size(),
            &image.size()[..3]
        )));
    }
    let slice = m0.size()[0] * m0.size()[1];
    let data = perfusion::quantify_pulsed(&image.data, &m0.data, slice, &p, ctx.n_threads)?;
    ctx.notices
        .add(&defects::ANTS_203, "the blood flow is written; ANTs aborts");
    ctx.write(
        &output,
        AntsImage {
            data,
            geometry: image.geometry.clone().stored_in_new_image(),
            meta: Default::default(),
        },
    )?;
    Ok(())
}

/// `MTR`: `ImageMath 3 out MTR M0 M1 [mask]`.
fn run_mtr(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() <= 5 {
        return Err(ctx.too_few("the M0 and the M1 images"));
    }
    let output = ctx.output().to_owned();
    let names = [ctx.required(4)?.to_owned(), ctx.required(5)?.to_owned()];
    let m0: AntsImage<f32> = ctx.read(&names[0])?;
    let m1: AntsImage<f32> = ctx.read(&names[1])?;
    let mask: Option<AntsImage<f32>> = ctx
        .arg(6)
        .map(str::to_owned)
        .map(|n| ctx.read(&n))
        .transpose()?;
    let size = m0.size().to_vec();
    if let Some(m) = &mask
        && super::labels::other_size(ctx, &names[0], &size, m.size())?
    {
        // ANTs walks over the mask and reads and writes the images at its indices.
        super::labels::other_size(ctx, &names[1], m1.size(), m.size())?;
        let data = perfusion::transfer_ratio_apart(
            &m0.data,
            &size,
            (&m1.data, m1.size()),
            (&m.data, m.size()),
        );
        ctx.write(
            &output,
            AntsImage {
                data,
                geometry: m0.geometry.clone().stored_in_new_image(),
                meta: Default::default(),
            },
        )?;
        return Ok(());
    }
    let m1 = ctx.aligned(&names[1], &m1, &size)?.into_owned();
    let mode = ctx.notices.mode();
    let mask = mask.map(|m| m.data);
    let data = perfusion::transfer_ratio(&m0.data, &m1, mask.as_deref(), mode);
    let empty = (0..data.len())
        .filter(|&v| m0.data[v] == 0.0 && m1[v] == 0.0 && mask.as_ref().is_none_or(|m| m[v] > 0.0))
        .count();
    if empty > 0 {
        ctx.notices.add(
            &defects::ANTS_202,
            if mode.fix() {
                format!("{empty} voxels where both images are 0 are 0; ANTs writes NaN")
            } else {
                format!("{empty} voxels where both images are 0 are NaN, as in ANTs")
            },
        );
    }
    ctx.write(
        &output,
        AntsImage {
            data,
            geometry: m0.geometry.clone().stored_in_new_image(),
            meta: Default::default(),
        },
    )?;
    Ok(())
}
