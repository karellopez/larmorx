// SPDX-License-Identifier: Apache-2.0
//! Neighbourhood operators on `float` images: ITK v5.4.5's `NeighborhoodOperatorImageFilter`
//! (`Modules/Filtering/ImageFilterBase/include/itkNeighborhoodOperatorImageFilter.hxx`,
//! `Modules/Core/Common/include/itkNeighborhoodInnerProduct.hxx`), `ConvolutionImageFilter`
//! (`Modules/Filtering/Convolution/include/itkConvolutionImageFilter.hxx`, with
//! `itkNormalizeToConstantImageFilter.hxx`) and `LaplacianSharpeningImageFilter`
//! (`Modules/Filtering/ImageFeature/include/itkLaplacianSharpeningImageFilter.hxx`, with
//! `itkLaplacianOperator.hxx`), a voxel outside the image being the nearest one inside.
//!
//! ITK sums each voxel's products in the kernel's order in double. Here a whole row takes one
//! kernel element after the other: the same sums in the same order, in vector instructions.

use larmorx_core::parallel;
use rayon::prelude::*;

use crate::FilterError;
use crate::itk_math::almost_equal_f64;
use crate::statistics::{compensated_sum, minimum_maximum};
use crate::volume::{VolumeRef, strides};

/// The inner product of `weights` (a neighbourhood of `radius` along each axis, the first axis
/// fastest) with each voxel's neighbourhood, passed through `cast`.
pub fn correlate<O: Copy + Default + Send + Sync>(
    input: VolumeRef<'_, f32>,
    radius: &[usize],
    weights: &[f64],
    cast: impl Fn(f64) -> O + Sync,
    n_threads: usize,
) -> Result<Vec<O>, FilterError> {
    let d = input.dim();
    let places: usize = radius.iter().map(|r| 2 * r + 1).product();
    if radius.len() != d || weights.len() != places {
        return Err(FilterError::invalid(
            "the kernel does not have the image's dimensions",
        ));
    }
    if input.is_empty() {
        return Ok(Vec::new());
    }
    let (nx, rows) = (input.size[0], &input.size[1..]);
    let row_strides = strides(rows);
    let finite = input.data.iter().all(|v| v.is_finite());
    // Each element: its offsets along the other axes, along the rows, and its weight. One of 0 adds
    // nothing to finite values.
    let mut elements: Vec<(Vec<isize>, isize, f64)> = Vec::new();
    for (place, &w) in weights.iter().enumerate() {
        if finite && w == 0.0 {
            continue;
        }
        let mut rest = place;
        let offsets: Vec<isize> = radius
            .iter()
            .map(|&r| {
                let width = 2 * r + 1;
                let o = (rest % width) as isize - r as isize;
                rest /= width;
                o
            })
            .collect();
        elements.push((offsets[1..].to_vec(), offsets[0], w));
    }
    let mut out = vec![O::default(); input.len()];
    parallel::with_threads(n_threads, || {
        out.par_chunks_mut(nx).enumerate().for_each_init(
            || vec![0.0f64; nx],
            |sum, (row, out)| {
                sum.fill(0.0);
                let mut last: Option<(&[isize], usize)> = None;
                for (offsets, dx, w) in &elements {
                    let other = match last {
                        Some((o, r)) if o == offsets.as_slice() => r,
                        _ => {
                            let mut r = 0;
                            for a in 0..d - 1 {
                                let at = (row / row_strides[a]) % rows[a];
                                let at = (at as isize + offsets[a]).clamp(0, rows[a] as isize - 1);
                                r += at as usize * row_strides[a];
                            }
                            last = Some((offsets, r));
                            r
                        }
                    };
                    let line = &input.data[other * nx..(other + 1) * nx];
                    add_shifted(sum, line, *dx, *w);
                }
                for (o, &s) in out.iter_mut().zip(sum.iter()) {
                    *o = cast(s);
                }
            },
        );
    })?;
    Ok(out)
}

/// `sum[x] += w · line[x + dx]`, the index held inside the line.
fn add_shifted(sum: &mut [f64], line: &[f32], dx: isize, w: f64) {
    let n = line.len();
    let shift = dx.unsigned_abs().min(n);
    let (first, last) = (f64::from(line[0]), f64::from(line[n - 1]));
    if dx <= 0 {
        let (edge, inner) = sum.split_at_mut(shift);
        for s in edge {
            *s += w * first;
        }
        for (s, &v) in inner.iter_mut().zip(line) {
            *s += w * f64::from(v);
        }
    } else {
        let (inner, edge) = sum.split_at_mut(n - shift);
        for (s, &v) in inner.iter_mut().zip(&line[shift..]) {
            *s += w * f64::from(v);
        }
        for s in edge {
            *s += w * last;
        }
    }
}

/// `ConvolutionImageFilter<float>`: `input` convolved with the image `kernel` (of `kernel_size`),
/// whose voxels are divided by their sum when `normalize`. The kernel's centre along an axis of
/// `n` voxels is voxel `n / 2` (an even axis is made odd with zeros).
pub fn convolve(
    input: VolumeRef<'_, f32>,
    kernel: &[f32],
    kernel_size: &[usize],
    normalize: bool,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let count: usize = kernel_size.iter().product();
    if kernel.len() != count || kernel_size.len() != input.dim() || count == 0 {
        return Err(FilterError::SizeMismatch {
            what: "kernel",
            actual: kernel.len(),
            expected: count,
        });
    }
    let divisor = compensated_sum(kernel.iter().map(|&v| f64::from(v)));
    if normalize && divisor == 0.0 {
        return Err(FilterError::invalid(
            "The constant value used as denominator should not be set to zero",
        ));
    }
    let value = |v: f32| {
        let v = f64::from(v);
        if !normalize {
            v
        } else if almost_equal_f64(divisor, 0.0) {
            // `Functor::Div`.
            f64::MAX
        } else {
            v / divisor
        }
    };
    // Flipped along every axis, then a plane of zeros before the first of each even axis.
    let radius: Vec<usize> = kernel_size.iter().map(|n| n / 2).collect();
    let widths: Vec<usize> = radius.iter().map(|r| 2 * r + 1).collect();
    let mut weights = vec![0.0f64; widths.iter().product()];
    let places = strides(&widths);
    for (k, &v) in kernel.iter().rev().enumerate() {
        let (mut rest, mut at) = (k, 0);
        for (a, &n) in kernel_size.iter().enumerate() {
            at += (rest % n + widths[a] - n) * places[a];
            rest /= n;
        }
        weights[at] = value(v);
    }
    correlate(input, &radius, &weights, |s| s as f32, n_threads)
}

/// `LaplacianSharpeningImageFilter<float, float>`: the image minus its Laplacian rescaled to the
/// image's range, shifted to the image's mean and held in its range. `None` where ITK divides 0 by
/// 0: the Laplacian is the same everywhere (a constant image), and every voxel would be NaN.
pub fn laplacian_sharpening(
    input: VolumeRef<'_, f32>,
    use_image_spacing: bool,
    n_threads: usize,
) -> Result<Option<Vec<f32>>, FilterError> {
    let d = input.dim();
    if input.spacing.contains(&0.0) {
        return Err(FilterError::invalid("Image spacing cannot be zero"));
    }
    let count = input.len() as f64;
    let (minimum, maximum) = minimum_maximum(input.data, n_threads)?;
    let (minimum, maximum) = (f64::from(minimum), f64::from(maximum));
    let mean = compensated_sum(input.data.iter().map(|&v| f64::from(v))) / count;
    let scale = maximum - minimum;
    // The operator: 1/spacing² beside the centre along each axis.
    let places = 3usize.pow(d as u32);
    let mut weights = vec![0.0f64; places];
    let mut sum = 0.0f64;
    for a in 0..d {
        let inverse = if use_image_spacing {
            1.0 / input.spacing[a]
        } else {
            1.0
        };
        let squared = inverse * inverse;
        let step = 3usize.pow(a as u32);
        weights[places / 2 - step] = squared;
        weights[places / 2 + step] = squared;
        sum += 2.0 * squared;
    }
    weights[places / 2] = -sum;
    let mut laplacian = correlate(input, &vec![1; d], &weights, |s| s, n_threads)?;
    let (mut low, mut high) = (f64::MAX, -f64::MAX);
    for &v in &laplacian {
        if v < low {
            low = v;
        }
        if v > high {
            high = v;
        }
    }
    let range = high - low;
    if range == 0.0 {
        return Ok(None);
    }
    let factor = scale / range;
    for (l, &v) in laplacian.iter_mut().zip(input.data) {
        *l = f64::from(v) - ((*l - low) * factor + minimum);
    }
    let enhanced = compensated_sum(laplacian.iter().copied()) / count;
    Ok(Some(
        laplacian
            .iter()
            .map(|&v| {
                let shifted = v - enhanced + mean;
                // `std::clamp`: NaN passes.
                (if shifted < minimum {
                    minimum
                } else if maximum < shifted {
                    maximum
                } else {
                    shifted
                }) as f32
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kernel_of_one_voxel_moves_the_image() {
        let data: Vec<f32> = (0..24).map(|v| v as f32).collect();
        let v = VolumeRef::new(&data, &[6, 4], &[1.0, 1.0]);
        // The convolution with an impulse one voxel before the centre moves everything back.
        let out = convolve(v, &[1.0, 0.0, 0.0], &[3, 1], false, 1).unwrap();
        assert_eq!(&out[..6], [1.0, 2.0, 3.0, 4.0, 5.0, 5.0]);
        // The centre of an even kernel is the voxel after its middle.
        let out = convolve(v, &[1.0, 3.0], &[2, 1], true, 2).unwrap();
        assert_eq!(&out[..3], [0.25, 1.25, 2.25]);
        let out = convolve(v, &[0.5; 15], &[5, 3], true, 2).unwrap();
        assert!((out[8] - 8.0).abs() < 1e-6);
    }

    #[test]
    fn sharpening_keeps_the_range_and_stops_at_a_constant() {
        let data: Vec<f32> = (0..60).map(|v| ((v * 7) % 13) as f32).collect();
        let v = VolumeRef::new(&data, &[5, 4, 3], &[1.0, 2.0, 1.5]);
        let out = laplacian_sharpening(v, true, 2).unwrap().unwrap();
        assert!(out.iter().all(|x| (0.0..=12.0).contains(x)) && out != data);
        let flat = [2.0f32; 60];
        let v = VolumeRef::new(&flat, &[5, 4, 3], &[1.0, 2.0, 1.5]);
        assert_eq!(laplacian_sharpening(v, true, 2).unwrap(), None);
    }
}
