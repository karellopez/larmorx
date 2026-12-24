// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations that interpolate a series in time: the difference of the control and
//! the label volumes of an arterial spin labelling series at the same times
//! ([`interpolated_subtraction`], `TimeSeriesInterpolationSubtraction` with ANTs'
//! `Utilities/itkAlternatingValueDifferenceImageFilter`), and the correction of the slices'
//! acquisition times ([`slice_timing`], `SliceTimingCorrection`, whose filter,
//! `Utilities/itkSliceTimingCorrectionImageFilter`, never runs in ANTs 2.6.5).

use larmorx_core::defects::{Notice, Notices, UpstreamDefects};
use larmorx_core::parallel;
use larmorx_core::{IndexFloor, Precision};
use larmorx_image::FilterError;
use larmorx_interp::nd::{InterpolationNd, InterpolatorNd, MAX_SINC_RADIUS};
use larmorx_interp::{BSplineMirror, Window};
use larmorx_registration::Space;
use larmorx_registration::interp::at_cindex_with;
use rayon::prelude::*;

use crate::image::AntsImage;

fn invalid(message: impl Into<String>) -> FilterError {
    FilterError::Invalid(message.into())
}

/// How a series is interpolated in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InTime {
    Linear,
    /// A B-spline of this order (0 to 5).
    BSpline(u32),
    /// A Hamming-windowed sinc of this radius.
    Sinc(usize),
}

impl InTime {
    /// ANTs' `SetIndexPadding` for the interpolated subtraction: the volumes left out at each end.
    fn padding(self) -> usize {
        match self {
            InTime::Linear | InTime::BSpline(_) => 1,
            InTime::Sinc(radius) => radius,
        }
    }
}

fn space4(g: &larmorx_io::nifti::itk::ItkGeometry) -> Result<Space<4>, FilterError> {
    Space::new(
        std::array::from_fn(|k| g.size[k]),
        [0; 4],
        std::array::from_fn(|k| g.spacing[k]),
        std::array::from_fn(|k| g.origin[k]),
        std::array::from_fn(|i| std::array::from_fn(|j| g.direction[i][j])),
    )
    .map_err(|e| invalid(e.description))
}

/// The series on the times of the difference: `control − label`, the control and the label.
#[derive(Clone, Debug)]
pub struct Subtraction {
    pub difference: AntsImage<f32>,
    pub control: AntsImage<f32>,
    pub label: AntsImage<f32>,
}

/// `TimeSeriesInterpolationSubtraction`: the even volumes of `series` (the control) and the odd
/// ones (the label) as series of their own, two repetition times apart, both interpolated at the
/// times of `series` except the first and last ones (one at each end; four with the sinc), and
/// their difference. The interpolation is in all four dimensions, as in ANTs.
///
/// ANTs places the first label volume two repetition times after the first control volume, one too
/// late ([`UpstreamDefects::Reproduce`], ANTS-197), and writes the last volume of a series of an
/// odd number outside its memory; here the control keeps it.
pub fn interpolated_subtraction(
    series: &AntsImage<f32>,
    method: InTime,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<(Subtraction, Vec<Notice>), FilterError> {
    let g = &series.geometry;
    let volume: usize = g.size[..3].iter().product();
    let times = g.size[3];
    let pad = method.padding();
    if times <= 2 * pad {
        return Err(invalid(format!(
            "a series of {times} volumes is too short: {pad} are left out at each end"
        )));
    }
    let tr = g.spacing[3];
    let part = |k: usize| -> Result<(AntsImage<f32>, Space<4>), FilterError> {
        let mut geometry = g.clone();
        geometry.size[3] = (times + 1 - k) / 2;
        geometry.spacing[3] = tr * 2.0;
        if k == 1 {
            geometry.origin[3] += if mode.fix() { tr } else { geometry.spacing[3] };
        }
        let geometry = geometry.stored_in_new_image();
        let mut data = Vec::with_capacity(geometry.size[3] * volume);
        for v in series.data.chunks_exact(volume).skip(k).step_by(2) {
            data.extend_from_slice(v);
        }
        let space = space4(&geometry)?;
        let meta = Default::default();
        Ok((
            AntsImage {
                data,
                geometry,
                meta,
            },
            space,
        ))
    };
    let (control, label) = (part(0)?, part(1)?);
    let mut geometry = g.clone();
    geometry.size[3] = times - 2 * pad;
    geometry.origin[3] += tr * pad as f64;
    let geometry = geometry.stored_in_new_image();
    let grid = space4(&geometry)?;
    let floor = IndexFloor::new(mode);
    let mirror = BSplineMirror::new(mode);
    let nx = g.size[0];
    let evaluated = |(image, space): &(AntsImage<f32>, Space<4>)| -> Result<Vec<f32>, FilterError> {
        let method = match method {
            InTime::Linear => None,
            InTime::BSpline(order) => Some(InterpolationNd::BSpline { order }),
            InTime::Sinc(_) => Some(InterpolationNd::WindowedSincEdge(Window::Hamming)),
        };
        let other = method
            .map(|m| {
                InterpolatorNd::with_precision(
                    &image.data,
                    space.size,
                    &m,
                    space.spacing,
                    Precision::Double,
                )
                .map(|i| {
                    let i = i.with_bspline_mirror(mirror.local());
                    if matches!(m, InterpolationNd::WindowedSincEdge(_)) {
                        i.with_sinc_radius(pad)
                    } else {
                        i
                    }
                })
                .map_err(|e| invalid(e.to_string()))
            })
            .transpose()?;
        let mut out = vec![0.0f32; grid.len()];
        out.par_chunks_mut(nx).enumerate().for_each(|(row, o)| {
            for (x, o) in o.iter_mut().enumerate() {
                let point = grid.index_to_point(&grid.index_of(row * nx + x));
                let c: [f64; 4] = space.point_to_cindex(&point);
                let at = |floor: &IndexFloor| -> f32 {
                    (match &other {
                        Some(i) => i.evaluate(c, floor),
                        None => at_cindex_with(space, &c, floor, |k| f64::from(image.data[k])),
                    }) as f32
                };
                let local = floor.local();
                *o = at(&local);
                let differing = local.differing();
                if differing > 0 {
                    let changed = at(&floor.alternative()).to_bits() != o.to_bits();
                    floor.record(differing, changed);
                }
            }
        });
        if let Some(i) = &other {
            mirror.absorb(i.bspline_mirror());
        }
        Ok(out)
    };
    let (c, l) = parallel::with_threads(n_threads, || {
        Ok::<_, FilterError>((evaluated(&control)?, evaluated(&label)?))
    })??;
    let difference = c.iter().zip(&l).map(|(a, b)| a - b).collect();
    let image = |data: Vec<f32>| AntsImage {
        data,
        geometry: geometry.clone(),
        meta: Default::default(),
    };
    let mut notices = Notices::new(mode);
    floor.notice(&mut notices, "output voxels");
    mirror.notice(&mut notices, "output voxels");
    Ok((
        Subtraction {
            difference: image(difference),
            control: image(c),
            label: image(l),
        },
        notices.into_vec(),
    ))
}

/// `SliceTimingCorrection`: slice `k` of volume `t`, acquired `k · delay` after the volume's start,
/// interpolated at the start itself; before the first acquisition of a slice stands its first value.
///
/// ANTs' filter does the same in four dimensions (on the voxels' own positions, so only time
/// counts), but repeats the second volume in place of the first and the last but one in place of the
/// last; it has never run with ITK 5 (ANTS-199), so there is nothing to compare with.
pub fn slice_timing(
    series: &AntsImage<f32>,
    delay: f64,
    method: InTime,
    n_threads: usize,
) -> Result<AntsImage<f32>, FilterError> {
    let size = series.size().to_vec();
    let slice = size[0] * size[1];
    let volume = slice * size[2];
    let (slices, times) = (size[2], size[3]);
    let tr = series.geometry.spacing[3];
    if let InTime::Sinc(r) = method
        && !(1..=MAX_SINC_RADIUS).contains(&r)
    {
        return Err(invalid(format!(
            "a sinc radius of {r} (1 to {MAX_SINC_RADIUS} are supported)"
        )));
    }
    let inner = match method {
        InTime::Linear => None,
        InTime::BSpline(order) => Some(InterpolationNd::<1>::BSpline { order }),
        InTime::Sinc(_) => Some(InterpolationNd::<1>::WindowedSincEdge(Window::Hamming)),
    };
    let floor = IndexFloor::new(UpstreamDefects::Fix);
    let columns: Vec<Vec<f32>> = parallel::with_threads(n_threads, || {
        (0..slices)
            .into_par_iter()
            .map(|z| {
                let shift = z as f64 * delay / tr;
                let at = |t: usize| (t as f64 - shift).max(0.0);
                let mut out = vec![0.0f32; slice * times];
                let mut one = vec![0.0f32; times];
                for v in 0..slice {
                    for (t, o) in one.iter_mut().enumerate() {
                        *o = series.data[t * volume + z * slice + v];
                    }
                    if let Some(m) = &inner {
                        let mut i = InterpolatorNd::with_precision(
                            &one,
                            [times],
                            m,
                            [tr],
                            Precision::Double,
                        )
                        .map_err(|e| invalid(e.to_string()))?;
                        if let InTime::Sinc(r) = method {
                            i = i.with_sinc_radius(r);
                        }
                        for t in 0..times {
                            out[t * slice + v] = i.evaluate([at(t)], &floor) as f32;
                        }
                    } else {
                        for t in 0..times {
                            let p = at(t);
                            let k = p.floor() as usize;
                            let w = p - k as f64;
                            let a = f64::from(one[k]);
                            let b = f64::from(one[(k + 1).min(times - 1)]);
                            out[t * slice + v] = (a + (b - a) * w) as f32;
                        }
                    }
                }
                Ok(out)
            })
            .collect::<Result<_, FilterError>>()
    })??;
    let mut data = Vec::with_capacity(volume * times);
    for t in 0..times {
        for c in &columns {
            data.extend_from_slice(&c[t * slice..(t + 1) * slice]);
        }
    }
    Ok(AntsImage {
        data,
        geometry: series.geometry.clone().stored_in_new_image(),
        meta: Default::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::grids::default_geometry;
    use super::*;

    fn series(size: [usize; 4], f: impl Fn(usize, usize) -> f32) -> AntsImage<f32> {
        let volume: usize = size[..3].iter().product();
        AntsImage {
            data: (0..volume * size[3])
                .map(|i| f(i % volume, i / volume))
                .collect(),
            geometry: default_geometry(&size),
            meta: Default::default(),
        }
    }

    #[test]
    fn the_label_is_taken_at_its_own_time() {
        // Both series are the same ramp in time: their difference at the same time is 0. ANTs'
        // label stands one repetition time late, a difference of 10.
        for times in [10, 11] {
            let s = series([3, 2, 2, times], |v, t| v as f32 + 10.0 * t as f32);
            let (fix, _) =
                interpolated_subtraction(&s, InTime::Linear, 2, UpstreamDefects::Fix).unwrap();
            assert_eq!(fix.difference.size(), [3, 2, 2, times - 2]);
            assert_eq!(fix.difference.geometry.origin[3], 1.0);
            // (The last time has no label after it: the nearest is held.)
            let inside = 12 * (times - 4);
            assert!(fix.difference.data[..inside].iter().all(|v| v.abs() < 1e-4));
        }
        let s = series([3, 2, 2, 10], |v, t| v as f32 + 10.0 * t as f32);
        let (ants, _) =
            interpolated_subtraction(&s, InTime::Linear, 1, UpstreamDefects::Reproduce).unwrap();
        assert!((ants.difference.data[12 * 3] - 10.0).abs() < 1e-4);
        assert!(interpolated_subtraction(&s, InTime::Sinc(5), 1, UpstreamDefects::Fix).is_err());
    }

    #[test]
    fn slices_move_back_to_the_start_of_their_volume() {
        // Slice z measures its ramp z/4 of a repetition time late.
        let s = series([2, 1, 4, 9], |v, t| {
            5.0 * (t as f32 + (v / 2) as f32 * 0.25)
        });
        // (A cubic B-spline's mirrored ends bend a ramp: its middle alone.)
        for (method, times, far) in [
            (InTime::Linear, 1..9, 1e-4),
            (InTime::BSpline(3), 4..5, 0.05),
            (InTime::BSpline(1), 1..9, 1e-4),
        ] {
            let out = slice_timing(&s, 0.25, method, 2).unwrap();
            for t in times {
                for v in 0..8 {
                    let got = out.data[t * 8 + v];
                    assert!(
                        (got - 5.0 * t as f32).abs() < far,
                        "{method:?} {t} {v} {got}"
                    );
                }
            }
            // Nothing before the first acquisition.
            assert!((out.data[6] - s.data[6]).abs() < 1e-4);
            // The first slice stays.
            assert!((out.data[8 * 3] - 15.0).abs() < 1e-4);
        }
        // A sinc keeps a constant within its window's ripple, whatever its radius.
        let flat = series([2, 1, 4, 9], |_, _| 100.0);
        for radius in [3, 4, 7] {
            let out = slice_timing(&flat, 0.25, InTime::Sinc(radius), 1).unwrap();
            assert!(out.data.iter().all(|v| (v - 100.0).abs() < 1.0));
        }
        assert!(slice_timing(&flat, 0.25, InTime::Sinc(0), 1).is_err());
        assert!(slice_timing(&flat, 0.25, InTime::BSpline(6), 1).is_err());
    }
}
