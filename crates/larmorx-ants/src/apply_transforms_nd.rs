// SPDX-License-Identifier: Apache-2.0
//! `antsApplyTransforms` in any dimension: [`crate::apply_transforms`]'s resampling
//! (`ResampleImageFilter<Image<R, D>, Image<R, D>, R>`, ITK v5.4.5) for 2D and 4D images and
//! transforms.
//!
//! The same computation as in 3D, step for step (see [`crate::apply_transforms`]): each output
//! voxel's point in double, stored as `Point<R>`; the chain in `R`; the continuous index in
//! double, stored as `R`; with linear transforms only, each scan line mapped by its two ends.
//! The interpolators are ITK's for the dimension: its linear interpolator has an optimised
//! path in 2D and sums over the 16 neighbours in 4D (`EvaluateUnoptimized`), so a 4D linear
//! interpolation can meet ITK-01 too.

use larmorx_core::defects::{Notice, Notices, UpstreamDefects};
use larmorx_core::{IndexFloor, Precision, same_value};
use larmorx_interp::BSplineMirror;
use larmorx_interp::nd::InterpolatorNd;
use larmorx_registration::interp::at_cindex_with;
use larmorx_registration::resample::{Interpolator, generic_label};
use larmorx_registration::transform::Xfm;
use larmorx_registration::{Image, Real, Space};
use rayon::prelude::*;

use crate::reorient::map_point;

/// What [`apply_transforms_nd`] resamples through.
pub struct NdProblem<'a, R, const D: usize> {
    pub input: &'a Space<D>,
    pub reference: &'a Space<D>,
    /// The chain in ITK's queue order (the last transform acts first on a reference point).
    pub queue: &'a [Xfm<R, D>],
    pub interpolation: &'a Interpolator<D>,
    /// The value of output voxels that map outside the input.
    pub default_value: R,
    pub n_threads: usize,
    pub upstream_defects: UpstreamDefects,
}

/// `CastPixelWithBoundsChecking`: in float the interpolated value clamped to ±`FLT_MAX`.
fn output_pixel<R: Real>(v: f64) -> R {
    if R::PRECISION == Precision::Double {
        return R::from_f64(v);
    }
    let max = R::MAX.to_f64();
    if v <= -max {
        -R::MAX
    } else if v >= max {
        R::MAX
    } else {
        R::from_f64(v)
    }
}

/// A reference voxel's continuous index in the input, and how many floors of the chain's
/// lookups differed from ITK's on the way (ITK-01).
#[derive(Clone, Copy)]
struct Mapped<R, const D: usize> {
    index: [R; D],
    differing: usize,
}

impl<R: Real, const D: usize> NdProblem<'_, R, D> {
    fn map(&self, index: &[i64; D], floor: &IndexFloor) -> [R; D] {
        let mut p = self.reference.index_to_point(index).map(R::from_f64);
        for t in self.queue.iter().rev() {
            p = map_point(t, &p, floor);
        }
        self.input.point_to_cindex::<R>(&p.map(|v| v.to_f64()))
    }

    /// The indices of output scan line `row`.
    fn row(&self, row: usize, linear: bool, out: &mut [Mapped<R, D>], floor: &IndexFloor) {
        let nx = out.len();
        let mut index = self.reference.index_of(row * nx);
        if linear {
            let first = index[0];
            let start = self.map(&index, floor);
            index[0] = first + nx as i64;
            let end = self.map(&index, floor);
            for (x, m) in out.iter_mut().enumerate() {
                let alpha = x as f64 / nx as f64;
                *m = Mapped {
                    index: std::array::from_fn(|d| {
                        R::from_f64(start[d].to_f64() + alpha * (end[d] - start[d]).to_f64())
                    }),
                    differing: 0,
                };
            }
        } else {
            let first = index[0];
            for (x, m) in out.iter_mut().enumerate() {
                index[0] = first + x as i64;
                let local = floor.local();
                *m = Mapped {
                    index: self.map(&index, &local),
                    differing: local.differing(),
                };
            }
        }
    }
}

/// Resamples `volumes` (one or more images on the input grid, one after the other, x fastest)
/// onto the reference grid. Returns as many volumes in the same layout, and the notices of
/// the defects that changed a value (ITK-01, ITK-98).
pub fn apply_transforms_nd<R: Real, const D: usize>(
    volumes: &[R],
    problem: &NdProblem<'_, R, D>,
) -> Result<(Vec<R>, Vec<Notice>), String> {
    let n_in = problem.input.len();
    let n_out = problem.reference.len();
    if n_in == 0 || !volumes.len().is_multiple_of(n_in) {
        return Err(format!(
            "the input has {} values, which is not a whole number of {n_in}-voxel images",
            volumes.len()
        ));
    }
    let count = volumes.len() / n_in;
    if n_out == 0 || count == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let nx = problem.reference.size[0];
    let mode = problem.upstream_defects;
    let linear = problem.queue.iter().all(Xfm::is_linear);
    let floor = IndexFloor::new(mode);
    let floor = &floor;
    let mirror = BSplineMirror::new(mode);
    let mirror = &mirror;
    let output = larmorx_core::parallel::with_threads(problem.n_threads, || {
        let empty = Mapped {
            index: [R::ZERO; D],
            differing: 0,
        };
        // Several volumes: every voxel is mapped once.
        let cached: Option<Vec<Mapped<R, D>>> = (count > 1).then(|| {
            let mut all = vec![empty; n_out];
            all.par_chunks_mut(nx)
                .enumerate()
                .for_each(|(row, out)| problem.row(row, linear, out, floor));
            all
        });
        let mut output = vec![R::ZERO; n_out * count];
        for (volume, out) in volumes.chunks_exact(n_in).zip(output.chunks_mut(n_out)) {
            // The generic-label interpolator reads an image: the volume on its grid.
            let label = matches!(problem.interpolation, Interpolator::GenericLabel)
                .then(|| Image::new(problem.input.clone(), volume.to_vec()));
            let other = match problem.interpolation {
                Interpolator::Other(method) => Some(
                    InterpolatorNd::with_precision(
                        volume,
                        problem.input.size,
                        method,
                        problem.input.spacing,
                        R::PRECISION,
                    )
                    .map_err(|e| e.to_string())?
                    .with_bspline_mirror(mirror.local()),
                ),
                _ => None,
            };
            let space = problem.input;
            let value = |c: &[R; D], floor: &IndexFloor| -> R {
                if !space.is_inside_buffer(c) {
                    return problem.default_value;
                }
                output_pixel(match problem.interpolation {
                    Interpolator::Linear => at_cindex_with(space, c, floor, |o| volume[o].to_f64()),
                    Interpolator::NearestNeighbor => {
                        let index: [i64; D] =
                            std::array::from_fn(|k| c[k].itk_round_half_up().max(0));
                        volume[space.offset(&index)].to_f64()
                    }
                    Interpolator::GenericLabel => {
                        generic_label(label.as_ref().expect("prepared"), c, floor)
                    }
                    Interpolator::Other(_) => other
                        .as_ref()
                        .expect("prepared")
                        .evaluate(c.map(|v| v.to_f64()), floor),
                })
            };
            out.par_chunks_mut(nx).enumerate().for_each_init(
                || vec![empty; nx],
                |buffer, (row, out_row)| {
                    let mapped: &[Mapped<R, D>] = match &cached {
                        Some(all) => &all[row * nx..(row + 1) * nx],
                        None => {
                            problem.row(row, linear, buffer, floor);
                            buffer
                        }
                    };
                    for (x, (o, m)) in out_row.iter_mut().zip(mapped).enumerate() {
                        let local = floor.local();
                        *o = value(&m.index, &local);
                        let differing = m.differing + local.differing();
                        if differing > 0 {
                            let other = floor.alternative();
                            let index = if m.differing > 0 {
                                let voxel = problem.reference.index_of(row * nx + x);
                                problem.map(&voxel, &other)
                            } else {
                                m.index
                            };
                            let changed = !same_value(o, &value(&index, &other));
                            floor.record(differing, changed);
                        }
                    }
                },
            );
            if let Some(i) = &other {
                mirror.absorb(i.bspline_mirror());
            }
        }
        Ok::<_, String>(output)
    })
    .map_err(|e| e.to_string())??;
    let mut notices = Notices::new(mode);
    floor.notice(&mut notices, "output voxels");
    mirror.notice(&mut notices, "output voxels");
    Ok((output, notices.into_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ApplyTransformsOptions, apply_transforms};
    use larmorx_core::{Grid3, Precision};
    use larmorx_interp::nd::InterpolationNd;
    use larmorx_interp::{Interpolation, Window};
    use larmorx_registration::transform::{Kind, LinearXfm};
    use larmorx_transform::{LinearTransform, Transform, TransformChain};

    /// In 3D it gives the bits of the 3D path, with every interpolator.
    #[test]
    fn three_dimensions_match_the_3d_path() {
        let size = [9usize, 8, 7];
        let input: Vec<f64> = (0..size.iter().product::<usize>())
            .map(|i| ((i * 37) % 101) as f64 * 0.25)
            .collect();
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let (si, sr) = ([1.5, 1.2, 2.0], [1.1, 1.3, 1.7]);
        let (oi, or) = ([-5.0, -4.0, -6.0], [-4.0, -3.5, -5.0]);
        let (gi, gr) = (
            Grid3::new(size, si, oi, identity).unwrap(),
            Grid3::new([8, 7, 6], sr, or, identity).unwrap(),
        );
        let (a, b) = (
            Space::<3>::new(size, [0; 3], si, oi, identity).unwrap(),
            Space::<3>::new([8, 7, 6], [0; 3], sr, or, identity).unwrap(),
        );
        let p = [
            1.05, 0.1, -0.05, -0.1, 0.95, 0.1, 0.05, 0.02, 1.0, 0.5, -0.25, 0.75,
        ];
        let chain = TransformChain::new([(
            Transform::Linear(
                LinearTransform::from_itk("AffineTransform_double_3_3", &p, &[1.0, 2.0, 3.0])
                    .unwrap(),
            ),
            false,
        )])
        .unwrap();
        let mut l = LinearXfm::<f64, 3>::new(Kind::Affine);
        l.set_parameters(&p).unwrap();
        l.set_center([1.0, 2.0, 3.0]);
        let queue = [Xfm::Linear(l)];
        let cases = [
            (Interpolation::Linear, Interpolator::Linear),
            (
                Interpolation::NearestNeighbor,
                Interpolator::NearestNeighbor,
            ),
            (Interpolation::GenericLabel, Interpolator::GenericLabel),
            (
                Interpolation::BSpline { order: 3 },
                Interpolator::Other(InterpolationNd::BSpline { order: 3 }),
            ),
            (
                Interpolation::WindowedSinc(Window::Lanczos),
                Interpolator::Other(InterpolationNd::WindowedSinc(Window::Lanczos)),
            ),
        ];
        for (three, any) in cases {
            let (x, _) = apply_transforms(
                &input,
                &gi,
                &gr,
                &chain,
                &ApplyTransformsOptions {
                    interpolation: three.clone(),
                    default_value: -1.0,
                    n_threads: 1,
                    precision: Precision::Double,
                    upstream_defects: UpstreamDefects::Reproduce,
                },
            )
            .unwrap();
            for n_threads in [1, 3] {
                let (y, _) = apply_transforms_nd(
                    &input,
                    &NdProblem {
                        input: &a,
                        reference: &b,
                        queue: &queue,
                        interpolation: &any,
                        default_value: -1.0,
                        n_threads,
                        upstream_defects: UpstreamDefects::Reproduce,
                    },
                )
                .unwrap();
                assert!(
                    x.iter().zip(&y).all(|(p, q)| p.to_bits() == q.to_bits()),
                    "{three:?}"
                );
            }
        }
    }
}
