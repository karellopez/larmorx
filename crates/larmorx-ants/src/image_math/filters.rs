// SPDX-License-Identifier: Apache-2.0
//! ImageMath's filters (ANTs v2.6.5, `Examples/ImageMath_Templates.hxx`): `PeronaMalik`,
//! `InPaint`, `Canny` and `PoissonDiffusion`; `Convolve` and `Sharpen` are
//! [`larmorx_image::convolution`]'s.

use larmorx_core::defects::{Notice, UpstreamDefects};
use larmorx_image::convolution::correlate;
use larmorx_image::diffusion::{DiffusionOptions, gradient_anisotropic_diffusion};
use larmorx_image::{FilterError, VolumeRef};

use super::gaussian::smooth_discrete;

/// `PeronaMalik`: `iterations` steps of anisotropic diffusion with a time step of
/// `0.4 / 2^(D + 1)` (less for voxels whose diagonal is below 0.4 mm).
pub fn perona_malik(
    input: VolumeRef<'_, f32>,
    iterations: u64,
    conductance: f32,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let mut diagonal = 0.0f64;
    for &s in input.spacing {
        diagonal += s * s;
    }
    let steps = f64::from(1u32 << (input.dim() + 1));
    let options = DiffusionOptions {
        iterations,
        time_step: (diagonal.sqrt() / steps).min(0.4 / steps),
        conductance: f64::from(conductance),
    };
    gradient_anisotropic_diffusion(input, &options, n_threads)
}

/// `InPaint`: `iterations` times, every voxel that is not above 0 becomes the mean of its `3^D`
/// neighbourhood weighted by the inverse of the squared distance (its own weight 1e-8; neighbours
/// farther than `reach` mm the weight 1e-8, too).
pub fn in_paint(
    image: VolumeRef<'_, f32>,
    iterations: f32,
    reach: Option<f32>,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let d = image.dim();
    let mut diagonal = 0.0f32;
    for &s in image.spacing {
        let s = s as f32;
        diagonal += s * s;
    }
    let reach = reach.unwrap_or(f64::from(diagonal).sqrt() as f32 * 2.0);
    let places = 3usize.pow(d as u32);
    // The places' coordinates on a grid of the image's spacing, from its first voxel.
    let point = |mut place: usize, axis: usize| {
        for _ in 0..axis {
            place /= 3;
        }
        image.spacing[axis] * (place % 3) as f64
    };
    let mut kernel = vec![0.0f32; places];
    let mut total = 0.0f32;
    for (place, weight) in kernel.iter_mut().enumerate() {
        let mut squares = 0.0f32;
        for a in 0..d {
            let off = (point(place, a) - point(places / 2, a)) as f32;
            squares += off * off;
        }
        if f64::from(squares).sqrt() as f32 > reach {
            squares = 1.0e8;
        }
        if squares > 0.0 {
            *weight = 1.0 / squares;
            total += *weight;
        }
        if place == places / 2 {
            *weight = 1.0e-8;
        }
    }
    // The convolution flips the kernel.
    let weights: Vec<f64> = kernel.iter().rev().map(|&w| f64::from(w / total)).collect();
    let mut out = image.data.to_vec();
    let mut i = 0u32;
    while (i as f32) < iterations {
        out = correlate(
            VolumeRef::new(&out, image.size, image.spacing),
            &vec![1; d],
            &weights,
            |s| s as f32,
            n_threads,
        )?;
        for (o, &v) in out.iter_mut().zip(image.data) {
            if v > 0.0 {
                *o = v;
            }
        }
        i += 1;
    }
    Ok(out)
}

/// `Canny`: the edges of the image smoothed by ITK's discrete Gaussian.
///
/// **ANTS-227.** ANTs gives its `sigma` to the filter as a variance; corrected, the variance is
/// `sigma²`.
pub fn canny(
    input: VolumeRef<'_, f32>,
    sigma: f32,
    lower: f32,
    upper: f32,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    use larmorx_image::discrete_gaussian::{DiscreteGaussianOptions, discrete_gaussian};
    let sigma = f64::from(sigma);
    let variance = if mode.fix() { sigma * sigma } else { sigma };
    let mut options = DiscreteGaussianOptions::new(input.dim(), variance);
    options.upstream_defects = mode;
    let smoothed = discrete_gaussian(input, &options, n_threads)?;
    larmorx_image::canny::canny_edges(&smoothed, input.size, lower, upper, n_threads)
}

/// The parameters of [`poisson_diffusion`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoissonOptions {
    pub sigma: f32,
    pub iterations: u32,
    pub threshold: f32,
}

/// The result of [`poisson_diffusion`].
#[derive(Clone, Debug, PartialEq)]
pub struct Poisson {
    pub data: Vec<f32>,
    /// Whether ANTs' comparison stops at a falling mean and the result is another for it (ANTS-228).
    pub fell: bool,
    pub notices: Vec<Notice>,
}

/// `PoissonDiffusion`: Laplace's equation in `region`, by smoothing again and again with a
/// Gaussian, the voxels from 0.2 to 1e9 (the sources) set back to their values each time, until
/// the region's mean changes by less than `threshold`; 0 outside the region.
///
/// **ANTS-228.** ANTs compares the signed change: a falling mean ends the iterations. Corrected,
/// its size.
pub fn poisson_diffusion(
    input: VolumeRef<'_, f32>,
    region: &[bool],
    options: &PoissonOptions,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<Poisson, FilterError> {
    let source = |v: f32| (0.2f64 as f32..=1.0e9).contains(&v);
    let count = region.iter().filter(|&&r| r).count() as f64;
    let mut data = input.data.to_vec();
    let (mut change, mut last) = (f32::MAX, 0.0f32);
    let mut fell = false;
    // What ANTs' comparison stops with, where the corrected one goes on.
    let mut stopped: Option<Vec<f32>> = None;
    let mut notices = Vec::new();
    for _ in 0..options.iterations {
        let goes_on = if mode.fix() {
            change.abs() >= options.threshold
        } else {
            change >= options.threshold
        };
        if !goes_on {
            break;
        }
        if !fell && change < options.threshold {
            fell = true;
            stopped = Some(data.clone());
        }
        let (smoothed, more) = smooth_discrete(
            VolumeRef::new(&data, input.size, input.spacing),
            Some(&[options.sigma]),
            n_threads,
            mode,
        )?;
        if notices.is_empty() {
            notices = more;
        }
        data = smoothed;
        let mut sum = 0.0f64;
        for (&v, &r) in data.iter().zip(region) {
            if r {
                sum += f64::from(v);
            }
        }
        // `GetMean` of a label that is not there: 0.
        let mean = if count > 0.0 {
            (sum / count) as f32
        } else {
            0.0
        };
        change = mean - last;
        last = mean;
        for (o, &v) in data.iter_mut().zip(input.data) {
            if source(v) {
                *o = v;
            }
        }
    }
    // Where ANTs stops, with the change still above the threshold in size.
    fell |= mode.reproduce() && change < options.threshold && change.abs() >= options.threshold;
    if let Some(stopped) = stopped {
        let inside = |(_, r): &((&f32, &f32), &bool)| **r;
        fell = (data.iter().zip(&stopped).zip(region))
            .filter(inside)
            .any(|((a, b), _)| a != b);
    }
    for (o, &r) in data.iter_mut().zip(region) {
        if !r {
            *o = 0.0;
        }
    }
    if fell && mode.reproduce() {
        // Said only where the iterations left out would have changed something.
        let further = poisson_diffusion(input, region, options, UpstreamDefects::Fix, n_threads)?;
        fell = further.data != data;
    }
    Ok(Poisson {
        data,
        fell,
        notices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holes_are_filled_from_their_sides() {
        let mut data = vec![4.0f32; 125];
        data[62] = 0.0;
        data[0] = -1.0;
        let v = VolumeRef::new(&data, &[5, 5, 5], &[1.0, 1.0, 2.0]);
        let out = in_paint(v, 3.0, None, 2).unwrap();
        assert!((out[62] - 4.0).abs() < 1e-5 && out[1] == 4.0);
        assert!(out[0] > 3.0);
        assert_eq!(in_paint(v, 0.0, None, 2).unwrap(), data);
    }

    #[test]
    fn a_potential_between_two_plates() {
        // Sources of 1 and 2 at the ends of a rod: a straight line between them.
        let (n, m) = (13usize, 3usize);
        let mut data = vec![0.0f32; n * m];
        for y in 0..m {
            data[y * n] = 1.0;
            data[y * n + n - 1] = 2.0;
        }
        let region = vec![true; n * m];
        let options = PoissonOptions {
            sigma: 1.0,
            iterations: 5000,
            threshold: 0.0,
        };
        let size = [n, m];
        let v = VolumeRef::new(&data, &size, &[1.0, 1.0]);
        let p = poisson_diffusion(v, &region, &options, UpstreamDefects::Fix, 1).unwrap();
        for x in 0..n {
            let expected = 1.0 + x as f32 / (n - 1) as f32;
            assert!(
                (p.data[n + x] - expected).abs() < 0.06,
                "{x}: {}",
                p.data[n + x]
            );
        }
    }
}
