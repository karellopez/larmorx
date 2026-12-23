// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on 4D time series (`ImageMath_Templates.hxx`, ANTs v2.6.5) with
//! ANTs' own filters behind them (`Utilities/`): a mask over every volume ([`mask_series`]),
//! volumes joined into a series ([`assemble`],
//! [`set_volume`]), the pair-wise differences of an alternating
//! series ([`simple_subtraction`], `itkAlternatingValueSimpleSubtractionImageFilter`), its two
//! halves ([`split_alternating`], `itkSplitAlternatingTimeSeriesImageFilter`) and the mean along
//! an axis ([`average_over_axis`], `itkAverageOverDimensionImageFilter`).

use larmorx_core::defects::{self, Notice, Notices, UpstreamDefects};
use larmorx_core::parallel;
use larmorx_image::FilterError;
use larmorx_image::itk_math::{almost_equal_f32, almost_equal_f64};
use larmorx_io::nifti::itk::ItkGeometry;
use rayon::prelude::*;

use super::grids::default_geometry;
use crate::image::{AntsImage, vnl_determinant};

/// `TimeSeriesMask`: every volume of `series` set to 0 where `mask` is 0 (within ITK's
/// `FloatAlmostEqual`), voxel by voxel of the mask's grid: a smaller mask leaves what is beyond
/// it. The mask has at most the series' size along each axis.
pub fn mask_series(series: &mut AntsImage<f32>, mask: &AntsImage<f32>) {
    let size = series.size().to_vec();
    let volume: usize = size[..size.len() - 1].iter().product();
    let own = larmorx_image::strides(&size);
    let mut inside = Vec::new();
    for (linear, &m) in mask.data.iter().enumerate() {
        if almost_equal_f32(m, 0.0) {
            let (mut rest, mut at) = (linear, 0);
            for (&n, &step) in mask.size().iter().zip(&own) {
                at += (rest % n) * step;
                rest /= n;
            }
            inside.push(at);
        }
    }
    for block in series.data.chunks_exact_mut(volume) {
        for &at in &inside {
            block[at] = 0.0;
        }
    }
}

/// `TimeSeriesAssemble`, one volume after the other: the series of `volumes` volumes on the
/// grid of `first`, along a new last axis of `spacing` and `origin`, all 0.
pub fn assemble(
    first: &AntsImage<f32>,
    volumes: usize,
    spacing: f64,
    origin: f64,
) -> Result<AntsImage<f32>, FilterError> {
    let n = first.len().saturating_mul(volumes);
    Ok(AntsImage {
        data: larmorx_core::alloc::filled(n, 0.0f32)
            .map_err(|e| FilterError::Invalid(e.to_string()))?,
        geometry: first
            .geometry
            .clone()
            .with_axis(volumes, spacing, origin)
            .stored_in_new_image(),
        meta: Default::default(),
    })
}

/// Writes `volume` as volume `t` of `series`. A smaller one fills the voxels it has (ANTS-181).
pub fn set_volume(series: &mut AntsImage<f32>, t: usize, volume: &AntsImage<f32>) {
    let size = series.size()[..series.dim() - 1].to_vec();
    let n: usize = size.iter().product();
    let block = &mut series.data[t * n..(t + 1) * n];
    if volume.size() == size {
        block.copy_from_slice(&volume.data);
        return;
    }
    let strides = larmorx_image::strides(&size);
    for (linear, &value) in volume.data.iter().enumerate() {
        let (mut rest, mut at) = (linear, 0);
        for (&n, &step) in volume.size().iter().zip(&strides) {
            at += (rest % n) * step;
            rest /= n;
        }
        block[at] = value;
    }
}

/// `TimeSeriesSimpleSubtraction`'s filter: volume `2k` minus volume `2k + 1` (a last volume
/// without a pair left out), with twice the repetition time.
pub fn simple_subtraction(
    series: &AntsImage<f32>,
    n_threads: usize,
) -> Result<AntsImage<f32>, FilterError> {
    let mut geometry = series.geometry.clone();
    let last = geometry.ndim - 1;
    let volume: usize = geometry.size[..last].iter().product();
    geometry.size[last] /= 2;
    geometry.spacing[last] *= 2.0;
    let mut data = vec![0.0f32; volume * geometry.size[last]];
    parallel::with_threads(n_threads, || {
        data.par_chunks_mut(volume)
            .zip(series.data.par_chunks_exact(2 * volume))
            .for_each(|(out, pair)| {
                let (a, b) = pair.split_at(volume);
                for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
                    *o = a - b;
                }
            });
    })?;
    Ok(AntsImage {
        data,
        geometry: geometry.stored_in_new_image(),
        meta: Default::default(),
    })
}

/// `SplitAlternatingTimeSeries`: the even and the odd volumes, the second series starting one
/// repetition time later, each with a volume every two repetition times. ANTs aborts here
/// (ANTS-184): its filter has no method for ITK 5's threading, and as written would leave the
/// series' own repetition time in the halves.
pub fn split_alternating(series: &AntsImage<f32>) -> [AntsImage<f32>; 2] {
    let g = &series.geometry;
    let last = g.ndim - 1;
    let volume: usize = g.size[..last].iter().product();
    let half = g.size[last] / 2;
    let tr = g.spacing[last];
    [0usize, 1].map(|k| {
        let mut geometry = g.clone();
        geometry.size[last] = half;
        geometry.origin[last] += k as f64 * tr;
        geometry.spacing[last] = 2.0 * tr;
        let data = (0..half)
            .flat_map(|t| {
                let at = (2 * t + k) * volume;
                series.data[at..at + volume].iter().copied()
            })
            .collect();
        AntsImage {
            data,
            geometry: geometry.stored_in_new_image(),
            meta: Default::default(),
        }
    })
}

/// The geometry of an image without `axis` (the filter's `SetDirectionCollapseToSubmatrix`).
fn without_axis(g: &ItkGeometry, axis: usize) -> Result<ItkGeometry, FilterError> {
    let keep: Vec<usize> = (0..g.ndim).filter(|&k| k != axis).collect();
    let size: Vec<usize> = keep.iter().map(|&k| g.size[k]).collect();
    let mut out = default_geometry(&size);
    out.source = g.source;
    for (i, &a) in keep.iter().enumerate() {
        out.spacing[i] = g.spacing[a];
        out.origin[i] = g.origin[a];
        for (j, &b) in keep.iter().enumerate() {
            out.direction[i][j] = g.direction[a][b];
        }
    }
    if almost_equal_f64(vnl_determinant(&out.direction), 0.0) {
        return Err(FilterError::Invalid(
            "Invalid submatrix extracted for collapsed direction.".into(),
        ));
    }
    Ok(out.stored_in_new_image())
}

/// The mean of `image` along `axis`, the sums in float in the axis' order. ANTs divides by one
/// more than the number of values (ANTS-180, [`UpstreamDefects::Reproduce`]).
pub fn average_over_axis(
    image: &AntsImage<f32>,
    axis: usize,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<(AntsImage<f32>, Vec<Notice>), FilterError> {
    let g = &image.geometry;
    let geometry = without_axis(g, axis)?;
    let n = g.size[axis];
    let divisor = if mode.fix() { n as f32 } else { (n + 1) as f32 };
    let step: usize = g.size[..axis].iter().product();
    let mut data = vec![0.0f32; image.data.len() / n.max(1)];
    parallel::with_threads(n_threads, || {
        data.par_chunks_mut(step)
            .zip(image.data.par_chunks(step * n))
            .for_each(|(out, block)| {
                for plane in block.chunks_exact(step) {
                    for (o, &v) in out.iter_mut().zip(plane) {
                        *o += v;
                    }
                }
                for o in out.iter_mut() {
                    *o /= divisor;
                }
            });
    })?;
    // The divisor changes every sum but 0, an infinity and NaN.
    let mut notices = Notices::new(mode);
    if data.iter().any(|v| *v != 0.0 && v.is_finite()) {
        notices.add(
            &defects::ANTS_180,
            if mode.fix() {
                format!(
                    "the mean of {n} values is their sum over {n}; ANTs divides by {}",
                    n + 1
                )
            } else {
                format!("the sum of {n} values is divided by {}, as in ANTs", n + 1)
            },
        );
    }
    let out = AntsImage {
        data,
        geometry,
        meta: Default::default(),
    };
    Ok((out, notices.into_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(size: &[usize], data: Vec<f32>) -> AntsImage<f32> {
        AntsImage {
            data,
            geometry: default_geometry(size),
            meta: Default::default(),
        }
    }

    #[test]
    fn pairs_halves_and_means() {
        let s = image(&[2, 1, 1, 5], (1..=10).map(|v| v as f32).collect());
        let d = simple_subtraction(&s, 2).unwrap();
        assert_eq!(
            (d.data.clone(), d.size()),
            (vec![-2.0; 4], &[2, 1, 1, 2][..])
        );
        assert_eq!(d.geometry.spacing[3], 2.0);
        let [a, b] = split_alternating(&s);
        assert_eq!(a.data, [1.0, 2.0, 5.0, 6.0]);
        assert_eq!(b.data, [3.0, 4.0, 7.0, 8.0]);
        assert_eq!((b.geometry.origin[3], b.geometry.spacing[3]), (1.0, 2.0));
        let (fix, _) = average_over_axis(&s, 3, 1, UpstreamDefects::Fix).unwrap();
        assert_eq!(
            (fix.data.clone(), fix.size()),
            (vec![5.0, 6.0], &[2, 1, 1][..])
        );
        let (ants, notices) = average_over_axis(&s, 3, 1, UpstreamDefects::Reproduce).unwrap();
        assert_eq!(ants.data, [25.0 / 6.0, 5.0]);
        assert_eq!(notices.len(), 1);
        let (x, _) = average_over_axis(&s, 0, 1, UpstreamDefects::Fix).unwrap();
        assert_eq!((x.data[1], x.size()), (3.5, &[1, 1, 5][..]));
    }

    #[test]
    fn a_mask_and_a_series_of_volumes() {
        let v = [
            image(&[2, 1, 1], vec![1.0, 2.0]),
            image(&[1, 1, 1], vec![3.0]),
        ];
        let mut s = assemble(&v[0], 2, 2.0, 0.5).unwrap();
        for (t, volume) in v.iter().enumerate() {
            set_volume(&mut s, t, volume);
        }
        assert_eq!(s.data, [1.0, 2.0, 3.0, 0.0]);
        assert_eq!((s.geometry.spacing[3], s.geometry.origin[3]), (2.0, 0.5));
        mask_series(&mut s, &image(&[2, 1, 1], vec![0.0, 1.0]));
        assert_eq!(s.data, [0.0, 2.0, 0.0, 0.0]);
    }
}
