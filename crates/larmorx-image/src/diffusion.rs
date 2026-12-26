// SPDX-License-Identifier: Apache-2.0
//! Perona and Malik's anisotropic diffusion: ITK v5.4.5's
//! `GradientAnisotropicDiffusionImageFilter<float, float>`
//! (`Modules/Filtering/AnisotropicSmoothing/include/itkGradientNDAnisotropicDiffusionFunction.hxx`,
//! `itkScalarAnisotropicDiffusionFunction.hxx`, `itkAnisotropicDiffusionImageFilter.hxx`;
//! `Modules/Core/FiniteDifference/include/itkDenseFiniteDifferenceImageFilter.hxx`).
//!
//! ITK computes the flow between two neighbours twice, once from each side, with the same
//! operands: here once. The flows stay in double, as ITK's.

// The loops over the axes index several arrays of one entry an axis.
#![allow(clippy::needless_range_loop)]

use larmorx_core::{math, parallel};
use rayon::prelude::*;

use crate::FilterError;
use crate::volume::{VolumeRef, strides};

/// The parameters of [`gradient_anisotropic_diffusion`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiffusionOptions {
    pub iterations: u64,
    pub time_step: f64,
    pub conductance: f64,
}

/// `iterations` steps of the diffusion, derivatives in physical units.
pub fn gradient_anisotropic_diffusion(
    input: VolumeRef<'_, f32>,
    options: &DiffusionOptions,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let grid = Grid::new(input.size, input.spacing);
    let mut image = input.data.to_vec();
    if image.is_empty() {
        return Ok(image);
    }
    let mut update = vec![0.0f32; image.len()];
    for _ in 0..options.iterations {
        let average = grid.average_gradient(&image);
        // `m_K` passes through the image's type.
        let k = f64::from(
            (average * options.conductance * options.conductance * f64::from(-2.0f32)) as f32,
        );
        parallel::with_threads(n_threads, || {
            let slab = grid.slab(rayon::current_num_threads());
            update
                .par_chunks_mut(slab)
                .enumerate()
                .for_each(|(s, update)| grid.change(&image, s * slab, update, k));
            image
                .par_chunks_mut(1 << 14)
                .zip(update.par_chunks(1 << 14))
                .for_each(|(image, update)| {
                    for (v, &u) in image.iter_mut().zip(update) {
                        *v += (f64::from(u) * options.time_step) as f32;
                    }
                });
        })?;
    }
    Ok(image)
}

const MAX: usize = 4;

struct Grid {
    d: usize,
    size: [usize; MAX],
    stride: [usize; MAX],
    /// `1 / spacing`.
    scale: [f64; MAX],
}

impl Grid {
    fn new(size: &[usize], spacing: &[f64]) -> Grid {
        let d = size.len();
        assert!((1..=MAX).contains(&d), "1 to {MAX} axes");
        let mut g = Grid {
            d,
            size: [1; MAX],
            stride: [0; MAX],
            scale: [1.0; MAX],
        };
        g.size[..d].copy_from_slice(size);
        g.stride[..d].copy_from_slice(&strides(size));
        for (s, &v) in g.scale.iter_mut().zip(spacing) {
            *s = 1.0 / v;
        }
        g
    }

    /// The voxels one task handles: whole hyperplanes of the last axis.
    fn slab(&self, tasks: usize) -> usize {
        let last = self.d - 1;
        let planes = self.size[last].div_ceil(tasks.max(1) * 4).max(1);
        planes * self.stride[last]
    }

    /// `CalculateAverageGradientMagnitudeSquared`: the mean square of the central differences. The
    /// sum runs over the voxels inside the image's border first, then over the border's faces, as
    /// ITK's: the order decides its last bits.
    fn average_gradient(&self, image: &[f32]) -> f64 {
        let mut sum = 0.0f64;
        let mut region = |start: [usize; MAX], size: [usize; MAX]| {
            if size.contains(&0) {
                return;
            }
            let rows = size[1] * size[2] * size[3];
            for row in 0..rows {
                let at = [
                    start[0],
                    start[1] + row % size[1],
                    start[2] + row / size[1] % size[2],
                    start[3] + row / size[1] / size[2],
                ];
                let first: usize = (1..MAX).map(|a| at[a] * self.stride[a]).sum();
                for x in start[0]..start[0] + size[0] {
                    let v = first + x;
                    for a in 0..self.d {
                        let c = if a == 0 { x } else { at[a] };
                        let up = v + if c + 1 < self.size[a] {
                            self.stride[a]
                        } else {
                            0
                        };
                        let down = v - if c > 0 { self.stride[a] } else { 0 };
                        let half = f64::from(image[up] - image[down]) / f64::from(-2.0f32);
                        let g = half * self.scale[a];
                        sum += g * g;
                    }
                }
            }
        };
        // `ImageBoundaryFacesCalculator` with a radius of 1.
        let mut inner = ([0; MAX], self.size);
        for a in 0..self.d {
            inner.0[a] = 1;
            inner.1[a] = self.size[a].saturating_sub(2);
        }
        region(inner.0, inner.1);
        let (mut start, mut size) = ([0; MAX], self.size);
        for a in 0..self.d {
            let mut face = |at: usize, start: &[usize; MAX], size: &[usize; MAX]| {
                let (mut s, mut n) = (*start, *size);
                s[a] = at;
                n[a] = 1;
                region(s, n);
            };
            face(0, &start, &size);
            start[a] = 1;
            size[a] -= 1;
            if self.size[a] > 1 {
                face(self.size[a] - 1, &start, &size);
                size[a] -= 1;
            }
        }
        sum / image.len() as f64
    }

    /// `ComputeUpdate` of the voxels from `first` on: the flow out of each voxel along each axis
    /// minus the flow into it.
    fn change(&self, image: &[f32], first: usize, update: &mut [f32], k: f64) {
        let nx = self.size[0];
        let d = self.d;
        // The flows out of the voxels one step before along each axis but the first.
        let mut before: Vec<Vec<f64>> = (0..d)
            .map(|a| vec![0.0f64; if a == 0 { 0 } else { self.stride[a] }])
            .collect();
        let mut flow = vec![0.0f64; nx];
        let mut delta = vec![0.0f64; nx];
        let start_plane = first / self.stride[d - 1];
        if d > 1 && start_plane > 0 {
            // Another task's last hyperplane: its flow into this one.
            let from = first - self.stride[d - 1];
            for (r, row) in before[d - 1].chunks_mut(nx).enumerate() {
                self.flow(image, from + r * nx, d - 1, k, row);
            }
        }
        for (r, out) in update.chunks_mut(nx).enumerate() {
            let voxel = first + r * nx;
            delta.fill(0.0);
            for a in 0..d {
                self.flow(image, voxel, a, k, &mut flow);
                if a == 0 {
                    let mut into = 0.0;
                    for (d, &f) in delta.iter_mut().zip(&flow) {
                        *d += f - into;
                        into = f;
                    }
                } else {
                    let at = voxel / self.stride[a] % self.size[a];
                    let row = voxel % self.stride[a];
                    let into = &mut before[a][row..row + nx];
                    for ((d, &f), into) in delta.iter_mut().zip(&flow).zip(into) {
                        // Nothing flows into the image's first voxels.
                        *d += f - if at > 0 { *into } else { 0.0 };
                        *into = f;
                    }
                }
            }
            for (o, &v) in out.iter_mut().zip(&delta) {
                *o = v as f32;
            }
        }
    }

    /// The flow from each voxel of the row at `voxel` to the next one along `axis`: the difference
    /// times `exp(|gradient|² / k)`, the gradient's other components the mean of the central
    /// differences at both voxels. 0 out of the image.
    fn flow(&self, image: &[f32], voxel: usize, axis: usize, k: f64, flow: &mut [f64]) {
        let nx = self.size[0];
        let at: [usize; MAX] = std::array::from_fn(|a| {
            if a < self.d {
                voxel / self.stride[a] % self.size[a]
            } else {
                0
            }
        });
        if axis > 0 && at[axis] + 1 == self.size[axis] {
            flow.fill(0.0);
            return;
        }
        let step = self.stride[axis];
        // The steps up and down along the other axes, inside the image.
        let up = |a: usize, c: usize| {
            if c + 1 < self.size[a] {
                self.stride[a]
            } else {
                0
            }
        };
        let down = |a: usize, c: usize| if c > 0 { self.stride[a] } else { 0 };
        for (x, f) in flow.iter_mut().enumerate() {
            let v = voxel + x;
            if axis == 0 && x + 1 == nx {
                *f = 0.0;
                continue;
            }
            let forward = f64::from(image[v + step] - image[v]) * self.scale[axis];
            let mut others = 0.0f64;
            for a in 0..self.d {
                if a == axis {
                    continue;
                }
                let c = if a == 0 { x } else { at[a] };
                let (up, down) = (up(a, c), down(a, c));
                let here = f64::from((image[v + up] - image[v - down]) / 2.0f32) * self.scale[a];
                let there = f64::from((image[v + step + up] - image[v + step - down]) / 2.0f32)
                    * self.scale[a];
                let s = here + there;
                others += f64::from(0.25f32) * (s * s);
            }
            let conductance = if k == 0.0 {
                0.0
            } else {
                math::exp((forward * forward + others) / k)
            };
            *f = forward * conductance;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPTIONS: DiffusionOptions = DiffusionOptions {
        iterations: 5,
        time_step: 0.025,
        conductance: 0.5,
    };

    #[test]
    fn small_steps_go_and_edges_stay() {
        // A step of 100 with a ripple of 1 on both sides.
        let (nx, ny, nz) = (16, 9, 7);
        let data: Vec<f32> = (0..nx * ny * nz)
            .map(|v| {
                let ripple = if v % 2 == 0 { 0.5 } else { -0.5 };
                (if v % nx < 8 { 0.0 } else { 100.0 }) + ripple
            })
            .collect();
        let size = [nx, ny, nz];
        let v = VolumeRef::new(&data, &size, &[1.0, 1.0, 1.0]);
        let one = gradient_anisotropic_diffusion(v, &OPTIONS, 1).unwrap();
        let four = gradient_anisotropic_diffusion(v, &OPTIONS, 4).unwrap();
        assert_eq!(one, four);
        let mean: f64 = one.iter().map(|&x| f64::from(x)).sum::<f64>() / one.len() as f64;
        assert!((mean - 50.0).abs() < 1e-3);
        let at = |x: usize| one[4 * nx * ny / ny + 3 * nx * ny + x];
        assert!(at(8) - at(7) > 95.0 && (at(3) - at(4)).abs() < 0.9);
    }

    #[test]
    fn a_constant_image_stays() {
        let data = [3.0f32; 24];
        let v = VolumeRef::new(&data, &[4, 3, 2], &[1.0, 1.0, 1.0]);
        assert_eq!(
            gradient_anisotropic_diffusion(v, &OPTIONS, 2).unwrap(),
            data
        );
    }
}
