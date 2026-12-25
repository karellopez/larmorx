// SPDX-License-Identifier: Apache-2.0
//! Canny's edges: ITK v5.4.5's `CannyEdgeDetectionImageFilter<float, float>`
//! (`Modules/Filtering/ImageFeature/include/itkCannyEdgeDetectionImageFilter.hxx`, with
//! `itkZeroCrossingImageFilter.hxx`) after its Gaussian: the second derivative along the gradient,
//! its zero crossings where the third derivative is not positive, and hysteresis thresholds on the
//! gradient there. Derivatives are differences of neighbouring voxels, whatever the spacing.

use larmorx_core::parallel;
use rayon::prelude::*;

use crate::FilterError;
use crate::volume::strides;

/// The rows of voxels around one row: each neighbour's row, held inside the image.
struct Rows<'a> {
    image: &'a [f32],
    size: &'a [usize],
    strides: Vec<usize>,
}

impl<'a> Rows<'a> {
    fn new(image: &'a [f32], size: &'a [usize]) -> Self {
        Rows {
            image,
            size,
            strides: strides(size),
        }
    }

    /// The row `steps` (axis, up or down; axes above the first) from the row at `voxel`.
    fn row(&self, voxel: usize, steps: &[(usize, bool)]) -> &'a [f32] {
        let mut v = voxel;
        for &(axis, up) in steps {
            let at = voxel / self.strides[axis] % self.size[axis];
            if up && at + 1 < self.size[axis] {
                v += self.strides[axis];
            } else if !up && at > 0 {
                v -= self.strides[axis];
            }
        }
        &self.image[v..v + self.size[0]]
    }

    /// The rows below and above along each axis (the row itself along the first).
    fn beside(&self, voxel: usize) -> Vec<[&'a [f32]; 2]> {
        (0..self.size.len())
            .map(|a| {
                if a == 0 {
                    [self.row(voxel, &[]); 2]
                } else {
                    [
                        self.row(voxel, &[(a, false)]),
                        self.row(voxel, &[(a, true)]),
                    ]
                }
            })
            .collect()
    }
}

/// `NeighborhoodInnerProduct` with the first derivative's operator (½, 0, −½).
#[inline]
fn first(before: f32, here: f32, after: f32) -> f32 {
    let mut s = 0.0f64;
    s += 0.5 * f64::from(before);
    s += 0.0 * f64::from(here);
    s += -0.5 * f64::from(after);
    s as f32
}

/// The second derivative's operator (1, −2, 1).
#[inline]
fn second(before: f32, here: f32, after: f32) -> f32 {
    let mut s = 0.0f64;
    s += f64::from(before);
    s += -2.0 * f64::from(here);
    s += f64::from(after);
    s as f32
}

/// The edges of `smoothed` (the image after ITK's Gaussian, of `size`, 2 to 4 axes): 1 on an edge
/// whose gradient is above `upper`, and on the edges connected with it (in the `3^D`
/// neighbourhood) whose gradient is above `lower`; 0 elsewhere.
pub fn canny_edges(
    smoothed: &[f32],
    size: &[usize],
    lower: f32,
    upper: f32,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let d = size.len();
    let n: usize = size.iter().product();
    if smoothed.len() != n {
        return Err(FilterError::SizeMismatch {
            what: "smoothed image",
            actual: smoothed.len(),
            expected: n,
        });
    }
    if n == 0 {
        return Ok(Vec::new());
    }
    let nx = size[0];
    let mut along = vec![0.0f32; n];
    let mut gradient = vec![0.0f32; n];
    parallel::with_threads(n_threads, || {
        let image = Rows::new(smoothed, size);
        along
            .par_chunks_mut(nx)
            .enumerate()
            .for_each(|(r, out)| second_along_gradient(&image, r * nx, out));
        let derivative = Rows::new(&along, size);
        gradient
            .par_chunks_mut(nx)
            .enumerate()
            .for_each(|(r, out)| falling_gradient(&image, &derivative, r * nx, out));
        gradient
            .par_chunks_mut(nx)
            .enumerate()
            .for_each(|(r, out)| zero_crossings(&derivative, r * nx, out));
    })?;
    drop(along);
    Ok(hysteresis(&gradient, size, d, lower, upper))
}

/// `ComputeCannyEdge` of a row.
fn second_along_gradient(image: &Rows<'_>, voxel: usize, out: &mut [f32]) {
    let d = image.size.len();
    let nx = image.size[0];
    let here = image.row(voxel, &[]);
    let beside = image.beside(voxel);
    // The four rows across each pair of axes: (−i, −j), (−i, +j), (+i, −j), (+i, +j).
    let mut pairs = Vec::new();
    for i in 0..d - 1 {
        for j in i + 1..d {
            let corner = |up_i: bool, up_j: bool| {
                if i == 0 {
                    image.row(voxel, &[(j, up_j)])
                } else {
                    image.row(voxel, &[(i, up_i), (j, up_j)])
                }
            };
            pairs.push((
                i,
                j,
                [
                    corner(false, false),
                    corner(false, true),
                    corner(true, false),
                    corner(true, true),
                ],
            ));
        }
    }
    for (x, o) in out.iter_mut().enumerate() {
        let (down, up) = (x.saturating_sub(1), (x + 1).min(nx - 1));
        let mut dx = [0.0f32; 4];
        let mut dxx = [0.0f32; 4];
        for (a, rows) in beside.iter().enumerate() {
            let (before, after) = if a == 0 {
                (here[down], here[up])
            } else {
                (rows[0][x], rows[1][x])
            };
            dx[a] = first(before, here[x], after);
            dxx[a] = second(before, here[x], after);
        }
        let mut derivative = 0.0f32;
        for (i, j, c) in &pairs {
            let (before, after) = if *i == 0 { (down, up) } else { (x, x) };
            let mixed = (0.25 * f64::from(c[0][before])
                - 0.25 * f64::from(c[1][before])
                - 0.25 * f64::from(c[2][after])
                + 0.25 * f64::from(c[3][after])) as f32;
            derivative = (f64::from(derivative)
                + 2.0 * f64::from(dx[*i]) * f64::from(dx[*j]) * f64::from(mixed))
                as f32;
        }
        let mut magnitude = 0.0001f64 as f32;
        for a in 0..d {
            derivative += dx[a] * dx[a] * dxx[a];
            magnitude += dx[a] * dx[a];
        }
        *o = derivative / magnitude;
    }
}

/// `ThreadedCompute2ndDerivativePos` of a row: the gradient's magnitude where the second
/// derivative does not grow along the gradient, 0 elsewhere.
fn falling_gradient(image: &Rows<'_>, derivative: &Rows<'_>, voxel: usize, out: &mut [f32]) {
    let d = image.size.len();
    let nx = image.size[0];
    let (here, here1) = (image.row(voxel, &[]), derivative.row(voxel, &[]));
    let (beside, beside1) = (image.beside(voxel), derivative.beside(voxel));
    for (x, o) in out.iter_mut().enumerate() {
        let (down, up) = (x.saturating_sub(1), (x + 1).min(nx - 1));
        let mut dx = [0.0f32; 4];
        let mut dx1 = [0.0f32; 4];
        let mut magnitude = 0.0001f64 as f32;
        for a in 0..d {
            let (b, u) = if a == 0 { (down, up) } else { (x, x) };
            dx[a] = first(beside[a][0][b], here[x], beside[a][1][u]);
            magnitude += dx[a] * dx[a];
            dx1[a] = first(beside1[a][0][b], here1[x], beside1[a][1][u]);
        }
        let magnitude = f64::from(magnitude).sqrt() as f32;
        let mut growth = 0.0f32;
        for a in 0..d {
            growth += dx1[a] * (dx[a] / magnitude);
        }
        *o = f32::from(u8::from(growth <= 0.0)) * magnitude;
    }
}

/// `ZeroCrossingImageFilter` of a row, multiplied into `out`: a voxel is a crossing where a
/// neighbour through a face has the other sign (or 0 where it has none) and is farther from 0, or
/// as far and after it.
fn zero_crossings(derivative: &Rows<'_>, voxel: usize, out: &mut [f32]) {
    let d = derivative.size.len();
    let nx = derivative.size[0];
    let here = derivative.row(voxel, &[]);
    let beside = derivative.beside(voxel);
    for (x, o) in out.iter_mut().enumerate() {
        let (down, up) = (x.saturating_sub(1), (x + 1).min(nx - 1));
        let this = here[x];
        let crosses = |that: f32| {
            (this < 0.0 && that > 0.0)
                || (this > 0.0 && that < 0.0)
                || (this == 0.0 && that != 0.0)
                || (this != 0.0 && that == 0.0)
        };
        let before = (0..d).any(|a| {
            let that = beside[a][0][if a == 0 { down } else { x }];
            crosses(that) && this.abs() < that.abs()
        });
        let edge = before
            || (0..d).any(|a| {
                let that = beside[a][1][if a == 0 { up } else { x }];
                crosses(that) && this.abs() <= that.abs()
            });
        *o *= f32::from(u8::from(edge));
    }
}

/// `HysteresisThresholding`.
fn hysteresis(gradient: &[f32], size: &[usize], d: usize, lower: f32, upper: f32) -> Vec<f32> {
    let step = strides(size);
    let mut out = vec![0.0f32; gradient.len()];
    let mut front: Vec<usize> = Vec::new();
    let places = 3usize.pow(d as u32);
    for seed in 0..gradient.len() {
        if out[seed] == 1.0 || gradient[seed].is_nan() || gradient[seed] <= upper {
            continue;
        }
        out[seed] = 1.0;
        front.push(seed);
        while let Some(v) = front.pop() {
            'places: for place in 0..places {
                let (mut rest, mut w) = (place, v);
                for a in 0..d {
                    let at = v / step[a] % size[a];
                    match rest % 3 {
                        0 if at == 0 => continue 'places,
                        0 => w -= step[a],
                        2 if at + 1 == size[a] => continue 'places,
                        2 => w += step[a],
                        _ => {}
                    }
                    rest /= 3;
                }
                if gradient[w] > lower && out[w] != 1.0 {
                    out[w] = 1.0;
                    front.push(w);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_of_a_smooth_step() {
        // A sigmoid along x: one plane of edges, at its steepest place.
        let size = [20, 6, 5];
        let image: Vec<f32> = (0..600)
            .map(|v| {
                let x = (v % 20) as f32 - 9.7;
                50.0 * x / (1.0 + x.abs())
            })
            .collect();
        let one = canny_edges(&image, &size, 1.0, 5.0, 1).unwrap();
        assert_eq!(one, canny_edges(&image, &size, 1.0, 5.0, 3).unwrap());
        for (v, &e) in one.iter().enumerate() {
            assert_eq!(e == 1.0, v % 20 == 10, "{v}");
        }
        assert!(
            canny_edges(&image, &size, 1.0, 100.0, 1)
                .unwrap()
                .iter()
                .all(|&e| e == 0.0)
        );
    }

    #[test]
    fn weak_edges_need_a_strong_one() {
        let gradient = [0.0, 3.0, 2.0, 2.0, 0.0, 2.0];
        let out = hysteresis(&gradient, &[6], 1, 1.0, 2.5);
        assert_eq!(out, [0.0, 1.0, 1.0, 1.0, 0.0, 0.0]);
    }
}
