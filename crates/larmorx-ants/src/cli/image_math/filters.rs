// SPDX-License-Identifier: Apache-2.0
//! ImageMath's filters on the command line (`ImageMath_Templates.hxx`, ANTs v2.6.5); the
//! computations are in [`crate::image_math::filters`] and `larmorx-image`.

use larmorx_core::defects;
use larmorx_image::convolution::{convolve, laplacian_sharpening};
use larmorx_image::itk_math::almost_equal_f32;

use super::labels::same_size;
use super::{Context, OpError, Operation};
use crate::cli::cstd::atof;
use crate::image::AntsImage;
use crate::image_math::confounds::invalid_nan;
use crate::image_math::filters::{self, PoissonOptions};

const ALL: &[usize] = &[2, 3, 4];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "Sharpen", dims: ALL, usage: "Sharpen ImageIn [useImageSpacing=(1)/0] : Apply a Laplacian sharpening filter", run: run_sharpen },
    Operation { name: "Canny", dims: ALL, usage: "Canny Image.ext sigma lowerThresh upperThresh : Canny edge detector", run: run_canny },
    Operation { name: "PeronaMalik", dims: ALL, usage: "PeronaMalik image #iterations conductance : anisotropic diffusion w/varying conductance param (0.25 by default)", run: run_perona_malik },
    Operation { name: "Convolve", dims: ALL, usage: "Convolve inputImage kernelImage {normalize=1} : convolve input image with kernel image", run: run_convolve },
    Operation { name: "InPaint", dims: ALL, usage: "InPaint image #iterations [reach in mm] : very simple inpainting --- assumes zero values should be inpainted", run: run_in_paint },
    Operation { name: "PoissonDiffusion", dims: ALL, usage: "PoissonDiffusion inputImage labelImage [sigma=1.0] [regionLabel=1] [numberOfIterations=500] [convergenceThreshold=1e-10] : Solves Poisson's equation in a designated region using non-zero sources", run: run_poisson },
];

/// `Sharpen`: `ImageMath d out Sharpen image [useImageSpacing=1]`.
fn run_sharpen(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let spacing = ctx.integer_or(5, 1)? != 0;
    let image: AntsImage<f32> = ctx.read(&name)?;
    let data = match laplacian_sharpening(image.view(), spacing, ctx.n_threads)? {
        Some(data) => data,
        None => {
            ctx.notices.add(
                &defects::ITK_163,
                if ctx.fix() {
                    "there is nothing to sharpen: the image is unchanged; ITK writes NaN"
                } else {
                    "there is nothing to sharpen: every voxel is NaN, as in ITK"
                },
            );
            if ctx.fix() {
                image.data.clone()
            } else {
                vec![invalid_nan() as f32; image.len()]
            }
        }
    };
    ctx.write(&output, image.derived(data))?;
    Ok(())
}

/// `Canny`: `ImageMath d out Canny image [sigma=1] [lower=0] [upper=0]` (−1: the default).
fn run_canny(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let mut sigma = ctx.number_or(5, 1.0) as f32;
    if sigma <= 0.0 {
        sigma = 0.5;
    }
    let threshold = |ctx: &Context<'_>, i: usize| {
        let t = ctx.number_or(i, -1.0) as f32;
        if almost_equal_f32(t, -1.0) { 0.0 } else { t }
    };
    let (lower, upper) = (threshold(ctx, 6), threshold(ctx, 7));
    let image: AntsImage<f32> = ctx.read(&name)?;
    let mode = ctx.notices.mode();
    let edges = filters::canny(image.view(), sigma, lower, upper, mode, ctx.n_threads)?;
    // Where the two may agree (no edge at all, or a small image) the other one is computed too.
    let named = sigma != 1.0
        && (image.len() > 1 << 20 && edges.iter().any(|e| *e != 0.0)
            || edges
                != filters::canny(
                    image.view(),
                    sigma,
                    lower,
                    upper,
                    super::labels::other(mode),
                    ctx.n_threads,
                )?);
    if named {
        ctx.notices.add(
            &defects::ANTS_227,
            if ctx.fix() {
                format!(
                    "the image is smoothed with the sigma {sigma}; ANTs takes it for the variance"
                )
            } else {
                format!("the image is smoothed with the variance {sigma}, as in ANTs")
            },
        );
    }
    ctx.write(&output, image.derived(edges))?;
    Ok(())
}

/// `PeronaMalik`: `ImageMath d out PeronaMalik image [iterations=1] [conductance=0.25]`.
fn run_perona_malik(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let iterations = ctx.number_or(5, 1.0) as f32;
    let conductance = ctx.number_or(6, 0.25) as f32;
    if iterations.is_nan() || iterations <= -1.0 {
        return Err(OpError::crash(format!(
            "larmorx: PeronaMalik: {iterations} iterations (ANTs goes on for ever)"
        )));
    }
    let image: AntsImage<f32> = ctx.read(&name)?;
    let out = filters::perona_malik(image.view(), iterations as u64, conductance, ctx.n_threads)?;
    ctx.write(&output, image.derived(out))?;
    Ok(())
}

/// `Convolve`: `ImageMath d out Convolve image kernel [normalize=1]`.
fn run_convolve(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let kernel_name = ctx.required(5)?.to_owned();
    let normalize = ctx.integer_or(6, 1)? != 0;
    let image: AntsImage<f32> = ctx.read(&name)?;
    let kernel: AntsImage<f32> = ctx.read(&kernel_name)?;
    let out = convolve(
        image.view(),
        &kernel.data,
        kernel.size(),
        normalize,
        ctx.n_threads,
    )
    .map_err(|e| OpError::crash(format!("larmorx: Convolve: {e} (ANTs aborts: ITK throws)")))?;
    ctx.write(&output, image.derived(out))?;
    Ok(())
}

/// `InPaint`: `ImageMath d out InPaint image [iterations=1] [reach]`.
fn run_in_paint(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let iterations = ctx.number_or(5, 1.0) as f32;
    let reach = ctx.arg(6).map(|t| atof(t) as f32);
    let image: AntsImage<f32> = ctx.read(&name)?;
    let out = filters::in_paint(image.view(), iterations, reach, ctx.n_threads)?;
    ctx.write(&output, image.derived(out))?;
    Ok(())
}

/// `PoissonDiffusion`:
/// `ImageMath d out PoissonDiffusion image labels [sigma] [label] [iterations] [threshold]`.
fn run_poisson(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 6 {
        let _ = writeln!(
            ctx.out,
            "Usage error---not enough arguments.   See help menu."
        );
        return Err(OpError::crash(
            "larmorx: PoissonDiffusion needs an image and a label image (ANTs aborts here)",
        ));
    }
    let output = ctx.output().to_owned();
    let (name, labels_name) = (ctx.argv[4].clone(), ctx.argv[5].clone());
    let image: AntsImage<f32> = ctx.read(&name)?;
    let labels: AntsImage<i32> = ctx.read(&labels_name)?;
    let label = ctx.number_or(7, 1.0) as f32;
    let options = PoissonOptions {
        sigma: ctx.number_or(6, 1.0) as f32,
        iterations: ctx.integer_or(8, 500)? as u32,
        threshold: ctx.number_or(9, f64::from(1.0e-10f32)) as f32,
    };
    let size = image.size().to_vec();
    same_size(ctx, &labels_name, labels.size(), &size)?;
    // The threshold filter's bounds are integers.
    let label = <i32 as crate::image::Pixel>::from_f32(label);
    let region: Vec<bool> = labels.data.iter().map(|&l| l == label).collect();
    let mode = ctx.notices.mode();
    let p = filters::poisson_diffusion(image.view(), &region, &options, mode, ctx.n_threads)?;
    ctx.notices.extend(p.notices);
    if p.fell {
        ctx.notices.add(
            &defects::ANTS_228,
            if ctx.fix() {
                "the iterations go on where the region's mean falls; ANTs stops there"
            } else {
                "the iterations stop where the region's mean falls, as in ANTs"
            },
        );
    }
    ctx.write(&output, image.derived(p.data))?;
    Ok(())
}
