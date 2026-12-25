// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on voxel values and their statistics on the command line
//! (`ImageMath_Templates.hxx`, ANTs v2.6.5); the computations are in
//! [`crate::image_math::values`].

use larmorx_core::defects;
use larmorx_image::ItkGrid;
use larmorx_registration::preprocess::histogram_match;

use super::{Context, OpError, Operation};
use crate::cli::cstd::{atof, format_g};
use crate::image::AntsImage;
use crate::image_math::values::{self, NeighborhoodStatistic};

const ALL: &[usize] = &[2, 3, 4];

macro_rules! op {
    ($name:literal, $dims:expr, $run:ident, $usage:literal) => {
        Operation {
            name: $name,
            dims: $dims,
            usage: $usage,
            run: $run,
        }
    };
}

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    op!("Byte", ALL, run_byte, "Byte Image : Convert to Byte image in [0,255]"),
    op!("WindowImage", ALL, run_window, "WindowImage InputImage windowMinimum windowMaximum outputMinimum outputMaximum"),
    op!("SigmoidImage", ALL, run_sigmoid, "SigmoidImage ImageIn [alpha=1.0] [beta=0.0]"),
    op!("FlattenImage", ALL, run_flatten, "FlattenImage Image %ofMax : Replaces values greater than %ofMax*Max to the value %ofMax*Max"),
    op!("Finite", ALL, run_finite, "Finite Image {replace-value=0} : replace non-finite values with finite-value (default = 0)"),
    op!("CorruptImage", ALL, run_corrupt, "CorruptImage Image {NoiseLevel=1} {Smoothing=1} : add uniform noise, then smooth"),
    op!("PValueImage", ALL, run_p_value, "PValueImage TValueImage {dof=1}"),
    op!("HistogramMatch", ALL, run_histogram_match, "HistogramMatch SourceImage ReferenceImage {NumberBins=255} {NumberPoints=64} {useThresholdAtMeanIntensity=0}"),
    op!("NeighborhoodStats", ALL, run_neighborhood_stats, "NeighborhoodStats inputImage whichStat radius : 0 mean, 1 min, 2 max, 3 variance, 4 sigma, 5 skewness, 6 kurtosis, 7 entropy"),
    op!("CorrelationUpdate", ALL, run_correlation_update, "CorrelationUpdate Image1 Image2 {RegionRadius=2} : In voxels, compute update that makes Image2 more like Image1"),
    op!("PearsonCorrelation", ALL, run_pearson, "PearsonCorrelation image1 image2 {mask} : r-value from intesities of two images"),
    op!("CountVoxelDifference", ALL, run_count_voxel_difference, "CountVoxelDifference Image1 Image2 Mask : the differences inside the mask, written to a text file"),
    op!("MinMaxMean", ALL, run_min_max_mean, "MinMaxMean Image : prints the minimum, the maximum and the mean"),
    op!("Where", ALL, run_where, "Where Image ValueToLookFor maskImage-option tolerance : The where function from IDL"),
    op!("SetOrGetPixel", &[2, 3], run_set_or_get_pixel, "SetOrGetPixel ImageIn Get/Set-Value IndexX IndexY {IndexZ} {usephysical=0}"),
    op!("MajorityVoting", ALL, run_majority_voting, "MajorityVoting LabelImage1 .. LabelImageN : Select label with most votes from candidates"),
    op!("MostLikely", ALL, run_most_likely, "MostLikely probabilityThreshold ProbabilityImages* : Select label from from maximum probabilistic segmentations"),
    op!("AverageLabels", &[2, 3], run_average_labels, "AverageLabels LabelImages* : the share of the images that have each label, one output per label"),
];

/// `ByteImage`: `ImageMath d out Byte image`.
fn run_byte(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let data = values::byte_image(&image.data, ctx.n_threads)?;
    ctx.write(&output, image.derived(data))?;
    Ok(())
}

/// `WindowImage`: `ImageMath d out WindowImage image inMin inMax outMin outMax`.
fn run_window(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 9 {
        return Err(OpError::crash(
            "larmorx: WindowImage needs an input image and four numbers (ANTs aborts: it throws std::exception)",
        ));
    }
    let output = ctx.output().to_owned();
    let input = ctx.required(4)?.to_owned();
    let window = (ctx.number(5)? as f32, ctx.number(6)? as f32);
    let range = (ctx.number(7)? as f32, ctx.number(8)? as f32);
    let image: AntsImage<f32> = ctx.read(&input)?;
    // ANTS-173.
    if window.0 >= window.1 || window.0.is_nan() || window.1.is_nan() {
        let (low, high) = (format_g(f64::from(window.0)), format_g(f64::from(window.1)));
        if ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_173,
                format!("a window from {low} to {high}: an error; ANTs goes on"),
            );
            return Err(OpError::crash(format!(
                "larmorx: WindowImage: the window's minimum ({low}) must be below its maximum ({high})"
            )));
        }
        ctx.notices.add(
            &defects::ANTS_173,
            format!("a window from {low} to {high} is used as in ANTs"),
        );
    }
    let data = values::window_image(&image.data, window, range, ctx.n_threads)?;
    ctx.write(&output, image.derived(data))?;
    Ok(())
}

/// `SigmoidImage`: `ImageMath d out SigmoidImage image [alpha=1] [beta=0]`.
fn run_sigmoid(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let (alpha, beta) = (ctx.number_or(5, 1.0), ctx.number_or(6, 0.0));
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let data = values::sigmoid(&image.data, alpha, beta, ctx.n_threads)?;
    ctx.write(&output, image.derived(data))?;
    Ok(())
}

/// `FlattenImage`: `ImageMath d out FlattenImage image [fraction=1]`.
fn run_flatten(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fraction = ctx.number_or(5, 1.0) as f32;
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let data = values::flatten(&image.data, fraction, ctx.n_threads)?;
    ctx.write(&output, image.derived(data))?;
    Ok(())
}

/// `Finite`: `ImageMath d out Finite image [value=0]`; writes the image it read. ANTs reads the
/// value from the image's name (ANTS-166). ITK's NIfTI reader has already read NaN and
/// infinities as 0, so nothing is left to replace in a NIfTI image.
fn run_finite(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let ants = atof(&fn1) as f32;
    let given = ctx.number_or(5, 0.0) as f32;
    let mut image: AntsImage<f32> = ctx.read(&fn1)?;
    if ants.to_bits() != given.to_bits() && image.data.iter().any(|v| !v.is_finite()) {
        let (own, theirs) = (format_g(f64::from(given)), format_g(f64::from(ants)));
        let detail = if ctx.fix() {
            format!("non-finite values become {own}, as asked; ANTs makes them {theirs}")
        } else {
            format!("non-finite values become {theirs} (read from the image's name), as in ANTs")
        };
        ctx.notices.add(&defects::ANTS_166, detail);
    }
    let value = if ctx.fix() { given } else { ants };
    values::replace_non_finite(&mut image.data, value, ctx.n_threads)?;
    ctx.write(&output, image)?;
    Ok(())
}

/// `CorruptImage`: `ImageMath d out CorruptImage image [noise=1] [smoothing=1]`; without
/// smoothing it writes the image it read.
fn run_corrupt(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let noise = ctx.number_or(5, 1.0) as f32;
    let smooth = ctx.number_or(6, 1.0) as f32;
    let mut image: AntsImage<f32> = ctx.read(&fn1)?;
    let mode = ctx.notices.mode();
    let g = &image.geometry;
    let voxels = std::mem::take(&mut image.data);
    let (data, notices) = values::corrupt(
        voxels,
        &g.size,
        &g.spacing,
        noise,
        smooth,
        ctx.n_threads,
        mode,
    )?;
    ctx.notices.extend(notices);
    image.data = data;
    if smooth > 0.0 {
        image.meta = Default::default(); // a filter's output
    }
    ctx.write(&output, image)?;
    Ok(())
}

/// `PValueImage`: `ImageMath d out PValueImage image [dof=1]`; writes the image it read.
fn run_p_value(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let dof = ctx.integer_or(5, 1)?;
    if dof <= 0 {
        if ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_171,
                format!("{dof} degrees of freedom: an error; ANTs goes on"),
            );
            return Err(OpError::crash(format!(
                "larmorx: PValueImage: {dof} degrees of freedom; it needs at least 1 ({}=reproduce goes on as ANTs does)",
                defects::ENV
            )));
        }
        ctx.notices.add(
            &defects::ANTS_171,
            format!("{dof} degrees of freedom are used as in ANTs"),
        );
    }
    let mut image: AntsImage<f32> = ctx.read(&fn1)?;
    // `unsigned int dof = std::stoi(...)`: a negative number wraps around.
    let mode = ctx.notices.mode();
    let notices = values::p_values(&mut image.data, dof as u32, ctx.n_threads, mode)?;
    ctx.notices.extend(notices);
    ctx.write(&output, image)?;
    Ok(())
}

/// `HistogramMatching`: `ImageMath d out HistogramMatch source reference [bins=255]
/// [points=64] [thresholdAtMean=0]`.
fn run_histogram_match(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.required(5)?.to_owned();
    let bins = ctx.integer_or(6, 255)?;
    let points = ctx.integer_or(7, 64)?;
    let at_mean = ctx.integer_or(8, 0)? != 0;
    let source: AntsImage<f32> = ctx.read(&fn1)?;
    let reference: AntsImage<f32> = ctx.read(&fn2)?;
    let (Ok(bins @ 1..), Ok(points)) = (usize::try_from(bins), usize::try_from(points)) else {
        return Err(OpError::crash(format!(
            "larmorx: HistogramMatch: {bins} bins and {points} match points (ANTs crashes: it needs at least 1 bin and no negative number)"
        )));
    };
    let data = histogram_match(&source.data, &reference.data, bins, points, at_mean);
    ctx.write(&output, source.derived(data))?;
    Ok(())
}

/// `NeighborhoodStats`: `ImageMath d out NeighborhoodStats image whichStat radius`.
fn run_neighborhood_stats(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let which = ctx.integer(5)? as u32;
    let radius = ctx.integer(6)?;
    let radius = usize::try_from(radius).map_err(|_| {
        OpError::crash(format!(
            "larmorx: NeighborhoodStats: a radius of {radius} (ANTs runs out of memory or crashes)"
        ))
    })?;
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let Some(statistic) = NeighborhoodStatistic::from_number(which) else {
        return Err(OpError::Reported {
            message: format!("Unrecognized option: {which}"),
            to_stderr: true,
        });
    };
    let mode = ctx.notices.mode();
    let result =
        values::neighborhood_statistics(image.view(), statistic, radius, ctx.n_threads, mode)?;
    for (there, defect, why) in [
        (
            result.lost_lines,
            &defects::ITK_95,
            "at the start of a line on an image this narrow",
        ),
        (result.nan, &defects::ITK_170, "after NaN"),
    ] {
        if !there || result.differing == Some(0) {
            continue;
        }
        let Some(n) = result.differing else {
            if mode.fix() {
                ctx.notices.add(defect, format!("the statistic of each voxel's box; ITK's moving histogram takes away values it does not hold {why} and ends ANTs"));
                continue;
            }
            return Err(OpError::crash(format!(
                "larmorx: NeighborhoodStats: ITK's moving histogram takes away values it does not hold {why}, which ends ANTs: an error ({})",
                defect.id
            )));
        };
        ctx.notices.add(
            defect,
            if mode.fix() {
                format!("{n} voxel(s) hold the statistic of their box; ITK's moving histogram gives that of another place {why}")
            } else {
                format!("{n} voxel(s) hold what ITK's moving histogram gives {why}, not the statistic of their box")
            },
        );
    }
    ctx.write(&output, image.derived(result.data))?;
    Ok(())
}

/// `CorrelationUpdate`: `ImageMath d out CorrelationUpdate image1 image2 [radius=2]`; writes
/// the first image as read a second time.
fn run_correlation_update(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let Some(fn2) = ctx.arg(5).map(str::to_owned) else {
        return Err(ctx.too_few("two images"));
    };
    let radius = ctx.integer_or(6, 2)?;
    let radius = usize::try_from(radius).map_err(|_| {
        OpError::crash(format!(
            "larmorx: CorrelationUpdate: a radius of {radius} (ANTs runs out of memory or crashes)"
        ))
    })?;
    let image1: AntsImage<f32> = ctx.read(&fn1)?;
    let Some(image2) = ctx.try_read::<f32>(&fn2)? else {
        // ANTs never looks at the second image where the first has no voxel far enough inside.
        if image1.size().iter().all(|&n| n >= 2 * radius + 2) {
            return Err(super::null_image(&fn2));
        }
        ctx.notices.add(
            &defects::ANTS_238,
            if ctx.fix() {
                "a second image that cannot be read is an error; ANTs goes on, as no voxel of the first is far enough inside to be compared"
            } else {
                "the second image cannot be read, and no voxel asks for it, as in ANTs"
            },
        );
        if ctx.fix() {
            return Err(super::null_image(&fn2));
        }
        let zeros = vec![0.0f32; image1.len()];
        ctx.write(&output, image1.with_data(zeros))?;
        return Ok(());
    };
    let b = ctx.aligned(&fn2, &image2, image1.size())?;
    let data = values::correlation_update(&image1.data, &b, image1.size(), radius, ctx.n_threads)?;
    ctx.write(&output, image1.with_data(data))?;
    Ok(())
}

/// `PearsonCorrelation`: `ImageMath d out PearsonCorrelation image1 image2 [mask]`; prints the
/// correlation and writes nothing.
fn run_pearson(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.required(5)?.to_owned();
    let image1: AntsImage<f32> = ctx.read(&fn1)?;
    let image2: AntsImage<f32> = ctx.read(&fn2)?;
    // The mask's voxels are visited, and the images read at their indices.
    let mode = ctx.notices.mode();
    let (r, notices) = match ctx.arg(6).map(str::to_owned) {
        Some(name) => {
            let mask: AntsImage<f32> = ctx.read(&name)?;
            let a = ctx.aligned(&fn1, &image1, mask.size())?;
            let b = ctx.aligned(&fn2, &image2, mask.size())?;
            values::pearson_correlation(&a, &b, Some(&mask.data), mode)
        }
        None => {
            let b = ctx.aligned(&fn2, &image2, image1.size())?;
            values::pearson_correlation(&image1.data, &b, None, mode)
        }
    };
    ctx.notices.extend(notices);
    let _ = writeln!(ctx.out, "{}", format_g(f64::from(r)));
    Ok(())
}

/// `CountVoxelDifference`: `ImageMath d out.txt CountVoxelDifference image1 image2 mask`.
fn run_count_voxel_difference(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.arg(5).unwrap_or("").to_owned();
    let mask = ctx.arg(6).unwrap_or("").to_owned();
    if fn2.is_empty() || mask.is_empty() {
        return Err(OpError::crash(
            "larmorx: CountVoxelDifference needs two images and a mask (ANTs crashes here: it uses the null image)",
        ));
    }
    let image1: AntsImage<f32> = ctx.read(&fn1)?;
    let image2: AntsImage<f32> = ctx.read(&fn2)?;
    let mask: AntsImage<f32> = ctx.read(&mask)?;
    let a = ctx.aligned(&fn1, &image1, mask.size())?;
    let b = ctx.aligned(&fn2, &image2, mask.size())?;
    let (d, notices) = values::voxel_differences(&a, &b, &mask.data, ctx.notices.mode());
    ctx.notices.extend(notices);
    ctx.write_text(&output, &d.text())
}

/// `MinMaxMean`: `ImageMath d out MinMaxMean image`. ANTs computes the three and prints nothing
/// (ANTS-164); larmorx prints them, as the line ANTs commented out would.
fn run_min_max_mean(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let fn1 = ctx.required(4)?.to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    // `ImageMomentsCalculator`'s total mass: the sum in double in memory order.
    let mass: f64 = image.data.iter().map(|&v| f64::from(v)).sum();
    if mass == 0.0 && !ctx.fix() {
        return Err(OpError::crash(
            "larmorx: MinMaxMean: Compute(): Total Mass of the image was zero. (ANTs aborts: ITK throws)",
        ));
    }
    if !ctx.fix() {
        ctx.notices
            .add(&defects::ANTS_164, "MinMaxMean prints nothing, as in ANTs");
        return Ok(());
    }
    let (min, max) = larmorx_image::statistics::minimum_maximum(&image.data, ctx.n_threads)?;
    let mean = image.size().iter().fold(mass as f32, |m, &n| m / n as f32);
    let g = |v: f32| format_g(f64::from(v));
    let _ = writeln!(ctx.out, "{} {} {}", g(min), g(max), g(mean));
    ctx.notices.add(
        &defects::ANTS_164,
        "MinMaxMean prints the minimum, the maximum and the mean; ANTs prints nothing",
    );
    Ok(())
}

/// `Where`: `ImageMath d out Where image value [mask] [tolerance]`. ANTs reads the images and
/// does nothing with them (ANTS-164); larmorx prints the index of each voxel within the
/// tolerance of the value (inside the mask, where it is positive) and their number, as the
/// lines ANTs commented out did; a tolerance of 0 finds the value itself.
fn run_where(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.arg(6).unwrap_or("").to_owned();
    let (value, tolerance) = (ctx.arg(5).map(str::to_owned), ctx.number_or(7, 0.0) as f32);
    if !ctx.fix() {
        let _: Option<AntsImage<f32>> = ctx.read_long(&fn1)?;
        if !fn2.is_empty() {
            let _: Option<AntsImage<f32>> = ctx.read_long(&fn2)?;
        }
        ctx.notices
            .add(&defects::ANTS_164, "Where prints nothing, as in ANTs");
        return Ok(());
    }
    let Some(value) = value else {
        return Err(OpError::crash(
            "larmorx: Where needs an image and the value to look for",
        ));
    };
    let value = atof(&value) as f32;
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let mask: Option<AntsImage<f32>> = match fn2.as_str() {
        "" => None,
        name => Some(ctx.read_long_required(name)?),
    };
    let mask = match &mask {
        Some(m) => Some(ctx.aligned(&fn2, m, image.size())?),
        None => None,
    };
    let mut n = 0u64;
    let mut index = vec![0usize; image.dim()];
    for (i, &v) in image.data.iter().enumerate() {
        let near = v == value || (v - value).abs() <= tolerance;
        if near && mask.as_ref().is_none_or(|m| m[i] > 0.0) {
            let text: Vec<String> = index.iter().map(ToString::to_string).collect();
            let _ = writeln!(ctx.out, "[{}]", text.join(", "));
            n += 1;
        }
        for (k, &extent) in index.iter_mut().zip(image.size()) {
            *k += 1;
            if *k < extent {
                break;
            }
            *k = 0;
        }
    }
    let shown = format_g(f64::from(value));
    let _ = writeln!(ctx.out, "{n} voxels have the value {shown}");
    ctx.notices.add(
        &defects::ANTS_164,
        "Where prints the voxels it finds; ANTs prints nothing",
    );
    Ok(())
}

/// `SetOrGetPixel`: `ImageMath d out SetOrGetPixel image (Get | value) x y [z]
/// [physical=0]`; the image it read is written with the voxel set. `Get` prints nothing in ANTs
/// (ANTS-164), and a position outside the image does nothing (ANTS-165).
fn run_set_or_get_pixel(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let what = ctx.required(5)?.to_owned();
    let d = ctx.dim;
    let mut position = Vec::with_capacity(d);
    for axis in 0..d {
        position.push(ctx.number(6 + axis)? as f32);
    }
    let physical = ctx.integer_or(6 + d, 0)? != 0;
    let mut image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let index: Vec<i64> = if physical {
        let g = &image.geometry;
        let grid = ItkGrid::new(&g.size, &g.spacing, &g.origin, &g.direction);
        let point: Vec<f64> = position.iter().map(|&p| f64::from(p)).collect();
        grid.point_to_index(&point)?
    } else {
        // `(long int)` of a float: x86-64's truncation.
        position
            .iter()
            .map(|&p| crate::image::x86_to_i64(f64::from(p)))
            .collect()
    };
    // Compared in float, as ANTs does.
    let inside = index
        .iter()
        .zip(image.size())
        .all(|(&i, &n)| i as f32 >= 0.0 && i as f32 <= (n - 1) as f32);
    let offset = if inside {
        let strides = larmorx_image::strides(image.size());
        let o: i64 = index
            .iter()
            .zip(&strides)
            .map(|(&i, &s)| i * s as i64)
            .sum();
        usize::try_from(o).ok().filter(|&o| o < image.len())
    } else {
        None
    };
    let text: Vec<String> = index.iter().map(ToString::to_string).collect();
    let text = format!("[{}]", text.join(", "));
    let Some(offset) = offset else {
        if ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_165,
                format!(
                    "the voxel {text} is outside the image: an error; ANTs does nothing and exits 0"
                ),
            );
            return Err(OpError::crash(format!(
                "larmorx: SetOrGetPixel: the voxel {text} is outside the image"
            )));
        }
        ctx.notices.add(
            &defects::ANTS_165,
            format!("the voxel {text} is outside the image: nothing is done, as in ANTs"),
        );
        return Ok(());
    };
    if what == "Get" {
        if ctx.fix() {
            let _ = writeln!(ctx.out, "{}", format_g(f64::from(image.data[offset])));
            ctx.notices.add(
                &defects::ANTS_164,
                "SetOrGetPixel prints the voxel's value; ANTs prints nothing",
            );
        } else {
            ctx.notices.add(
                &defects::ANTS_164,
                "SetOrGetPixel prints nothing, as in ANTs",
            );
        }
        return Ok(());
    }
    image.data[offset] = atof(&what) as f32;
    ctx.write(&output, image)?;
    Ok(())
}

/// The name of `MajorityVoting`'s second image: `_Mask` before the output's extension. ANTs
/// counts back from the last `.`, `n` or `i` of the name (ANTS-168), which is right for
/// `.nii.gz` only; `None` where it aborts.
fn mask_name(output: &str, ants: bool) -> Option<String> {
    let at = if ants {
        output
            .rfind(['.', 'n', 'i'])
            .and_then(|p| p.checked_sub(".nii".len()))?
    } else {
        let file = file_start(output);
        let name = &output[file..];
        let stem = name.strip_suffix(".gz").unwrap_or(name);
        file + stem.rfind('.').unwrap_or(stem.len())
    };
    output
        .is_char_boundary(at)
        .then(|| format!("{}_Mask{}", &output[..at], &output[at..]))
}

/// `MajorityVoting`: `ImageMath d out MajorityVoting [fraction] labels...` on `int` images. The
/// first operand is a fraction when it is no image that can be read.
fn run_majority_voting(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let first: Option<AntsImage<i32>> = ctx.try_read(&fn1)?;
    let start = if first.is_some() { 4 } else { 5 };
    let fraction = first.is_none().then(|| atof(&fn1) as f32);
    let names: Vec<String> = ctx.argv[start.min(ctx.argc())..].to_vec();
    if names.len() <= 1 {
        return Err(ctx.too_few("at least two label images"));
    }
    let mut images: Vec<AntsImage<i32>> = first.into_iter().collect();
    for name in &names[images.len()..] {
        images.push(ctx.read(name)?);
    }
    if images.iter().any(|i| i.data.iter().any(|&l| l < 0)) {
        // ANTS-186: memory ANTs never wrote, so nothing to reproduce.
        if !ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_186,
                "a negative label: refused (ANTs' result depends on memory outside its votes)",
            );
            return Err(OpError::crash(
                "larmorx: MajorityVoting: a negative label (ANTs counts its votes outside its array, ANTS-186)",
            ));
        }
        ctx.notices.add(
            &defects::ANTS_186,
            "negative labels are voted for like any other; ANTs counts their votes outside its array",
        );
    }
    let size = images[0].size().to_vec();
    let mut aligned = Vec::with_capacity(images.len());
    for (name, image) in names.iter().zip(&images) {
        aligned.push(ctx.aligned(name, image, &size)?);
    }
    let labels: Vec<&[i32]> = aligned.iter().map(|v| v.as_ref()).collect();
    let (data, mask) = values::majority_vote(&labels, fraction, ctx.n_threads)?;
    let (voted, mask) = (images[0].derived(data), images[0].derived(mask));
    ctx.write(&output, voted)?;
    if fraction.is_none() {
        return Ok(());
    }
    let (ants, own) = (mask_name(&output, true), mask_name(&output, false));
    if ants != own {
        let shown = ants.as_deref().unwrap_or("nothing (it aborts)");
        ctx.notices.add(
            &defects::ANTS_168,
            if ctx.fix() {
                format!(
                    "the mask is written to '{}'; ANTs writes {shown}",
                    own.as_deref().unwrap_or("")
                )
            } else {
                format!("the mask is written to {shown}, as in ANTs")
            },
        );
    }
    let Some(name) = (if ctx.fix() { own } else { ants }) else {
        return Err(OpError::crash(format!(
            "larmorx: MajorityVoting: no name for the mask of '{output}' (ANTs aborts: std::string::insert throws)"
        )));
    };
    ctx.write(&name, mask)?;
    Ok(())
}

/// `MostLikely`: `ImageMath d out MostLikely threshold probabilities...`; an `int` image.
fn run_most_likely(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let threshold = ctx.number(4)? as f32;
    let names: Vec<String> = ctx.argv[5..].to_vec();
    if names.is_empty() {
        return Err(OpError::crash(
            "larmorx: MostLikely needs a threshold and at least one image (ANTs aborts: ITK cannot write an empty image)",
        ));
    }
    // One image at a time, as ANTs.
    let AntsImage { data, geometry, .. } = ctx.read::<f32>(&names[0])?;
    let mut votes = values::MostLikely::new(data.len(), threshold);
    votes.add(&data, ctx.n_threads)?;
    drop(data);
    for name in &names[1..] {
        let image: AntsImage<f32> = ctx.read(name)?;
        let v = ctx.aligned(name, &image, &geometry.size)?;
        votes.add(&v, ctx.n_threads)?;
    }
    let labels = AntsImage {
        data: votes.labels(),
        geometry,
        meta: Default::default(),
    };
    ctx.write(&output, labels)?;
    Ok(())
}

/// Where the file's name starts in a path.
pub(super) fn file_start(path: &str) -> usize {
    path.rfind(std::path::is_separator).map_or(0, |p| p + 1)
}

/// `path` in two at the first dot from `from` on.
fn split_at_dot(path: &str, from: usize) -> Option<(String, String)> {
    let at = from + path[from..].find('.')?;
    Some((path[..at].to_owned(), path[at..].to_owned()))
}

/// The two parts an operation joins its numbered outputs' names from: ANTs splits the whole
/// path at its first dot (ANTS-170), larmorx the file's name. `None` without a dot (ANTs
/// aborts: `std::string::substr` throws).
pub(super) fn split_name(ctx: &mut Context<'_>, output: &str) -> Option<(String, String)> {
    let ants = split_at_dot(output, 0);
    let own = split_at_dot(output, file_start(output));
    if ants != own {
        ctx.notices.add(
            &defects::ANTS_170,
            if ctx.fix() {
                "the outputs are named from the file's name; ANTs splits the whole path at its first dot"
            } else {
                "the outputs' names split the whole path at its first dot, as in ANTs"
            },
        );
    }
    if ctx.fix() { own } else { ants }
}

/// `AverageLabels`: `ImageMath d out.nii.gz AverageLabels labels...` on `int` images: one image
/// per label, `out0001.nii.gz` and so on. ANTs crashes at the first label above 0 (ANTS-169).
fn run_average_labels(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let names: Vec<String> = ctx.argv[4..].to_vec();
    let mut images: Vec<AntsImage<i32>> = Vec::with_capacity(names.len());
    let split = split_name(ctx, &output);
    let Some((stem, extension)) = split else {
        return Err(OpError::crash(format!(
            "larmorx: AverageLabels: the output '{output}' has no extension (ANTs aborts: std::string::substr throws)"
        )));
    };
    for name in &names {
        images.push(ctx.read(name)?);
    }
    if images.iter().all(|i| i.data.iter().all(|&l| l <= 0)) {
        return Ok(()); // no label: nothing to write, in ANTs too
    }
    if !ctx.fix() {
        ctx.notices.add(
            &defects::ANTS_169,
            "AverageLabels stops at the first label, as in ANTs",
        );
        return Err(OpError::crash(
            "larmorx: AverageLabels: ANTs crashes here (it writes into images it never stored, ANTS-169)",
        ));
    }
    let size = images[0].size().to_vec();
    let mut aligned = Vec::with_capacity(images.len());
    for (name, image) in names.iter().zip(&images) {
        aligned.push(ctx.aligned(name, image, &size)?);
    }
    let labels: Vec<&[i32]> = aligned.iter().map(|v| v.as_ref()).collect();
    let fractions = values::label_fractions(&labels, ctx.n_threads)?;
    for (k, data) in fractions.into_iter().enumerate() {
        ctx.write(
            &format!("{stem}{:04}{extension}", k + 1),
            images[0].derived(data),
        )?;
    }
    ctx.notices.add(
        &defects::ANTS_169,
        "AverageLabels writes one image per label; ANTs crashes",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbered_names() {
        let joined = |s: Option<(String, String)>| s.map(|(a, b)| format!("{a}|{b}"));
        let path = "/data/v1.2/out.nii.gz";
        // ANTS-170: ANTs splits the folder's name.
        assert_eq!(
            joined(split_at_dot(path, 0)).unwrap(),
            "/data/v1|.2/out.nii.gz"
        );
        let own = split_at_dot(path, file_start(path));
        assert_eq!(joined(own).unwrap(), "/data/v1.2/out|.nii.gz");
        assert_eq!(split_at_dot("/data/v1.2/out", 11), None);
    }

    #[test]
    fn mask_names() {
        let ants = |s| mask_name(s, true);
        assert_eq!(ants("out.nii.gz").unwrap(), "out_Mask.nii.gz");
        assert_eq!(ants("out.nii").unwrap(), "ou_Maskt.nii");
        assert_eq!(ants("out.mha"), None);
        let own = |s| mask_name(s, false).unwrap();
        assert_eq!(own("out.nii.gz"), "out_Mask.nii.gz");
        assert_eq!(own("/a.b/out.nii"), "/a.b/out_Mask.nii");
        assert_eq!(own("out.mha"), "out_Mask.mha");
    }
}
