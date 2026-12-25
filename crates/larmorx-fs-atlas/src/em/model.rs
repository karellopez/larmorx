// SPDX-License-Identifier: Apache-2.0
//! The atlas before the search (`specs/freesurfer-mri-em-register.md` §4.2 to §4.4): the variances'
//! repair, each prior point's most likely label, the points near other labels, the labels' modes and
//! the centre of the atlas's mean image.

use larmorx_fs_core::mri::types;
use rayon::prelude::*;

use super::cli::f;
use super::criteria::{determinant_and_inverse, matrix};
use crate::gca::Atlas;

/// The average variance of each input over the classes with enough data (§4.2 item 3).
fn average_variances(atlas: &Atlas) -> Vec<f64> {
    let (n, ncov) = (atlas.ninputs, atlas.ncov());
    let enough = 2.5 * (ncov + n) as f64;
    let (mut sums, mut count) = (vec![0f64; n], 0usize);
    for (tri, &training) in atlas.class_cov.chunks(ncov).zip(&atlas.class_ntrain) {
        let taken = if training == 0 {
            determinant_and_inverse(&matrix(tri, n, true), n).0 > 1.0
        } else {
            f64::from(training) * n as f64 > enough
        };
        if taken {
            let mut k = 0;
            for (r, s) in sums.iter_mut().enumerate() {
                *s += f64::from(tri[k]);
                k += n - r;
            }
            count += 1;
        }
    }
    sums.iter().map(|s| s / count.max(1) as f64).collect()
}

/// The line about the average variances, and the least determinant a covariance may have.
fn average_line(means: &[f64]) -> (String, f64) {
    let least = means.iter().product::<f64>() / 10f64.powi(means.len() as i32);
    let roots: String = means.iter().map(|v| f("%2.1f ", v.sqrt())).collect();
    let text = format!(
        "average std = {roots}  using min determinant for regularization = {}",
        f("%2.1f", least)
    );
    (text, least)
}

/// `v` added to every variance; the line about the averages before.
pub fn add_to_variances(atlas: &mut Atlas, v: f32) -> String {
    let (n, ncov) = (atlas.ninputs, atlas.ncov());
    let (text, _) = average_line(&average_variances(atlas));
    for tri in atlas.class_cov.chunks_mut(ncov) {
        let mut k = 0;
        for r in 0..n {
            tri[k] += v;
            k += n - r;
        }
    }
    text
}

/// §4.2 item 3 for an atlas of several inputs.
fn repair_covariances(atlas: &mut Atlas) -> [String; 2] {
    let (n, ncov) = (atlas.ninputs, atlas.ncov());
    let means = average_variances(atlas);
    let (text, least) = average_line(&means);
    let few = 2.0 * (ncov + n) as f64;
    let (mut singular, mut ill) = (0usize, 0usize);
    for (tri, &training) in atlas.class_cov.chunks_mut(ncov).zip(&atlas.class_ntrain) {
        let det = f64::from(determinant_and_inverse(&matrix(tri, n, true), n).0);
        if det <= 0.0 {
            singular += 1;
        } else if (f64::from(training) * (n as f64) < few && det < 0.1) || det < least {
            ill += 1;
        } else {
            continue;
        }
        let mut k = 0;
        for (r, m) in means.iter().enumerate() {
            tri[k] = (f64::from(tri[k]) + m) as f32;
            k += n - r;
        }
    }
    [
        text,
        format!("{singular} singular and {ill} ill-conditioned covariance matrices regularized"),
    ]
}

/// §4.2 item 3: the average variance added to the singular and the ill-conditioned classes; the two
/// lines printed.
pub fn repair_variances(atlas: &mut Atlas) -> [String; 2] {
    if atlas.ninputs > 1 {
        return repair_covariances(atlas);
    }
    // N = n (n + 1) / 2 + n for one input
    const N: f64 = 2.0;
    let (mut sum, mut n) = (0.0f64, 0usize);
    for (&v, &count) in atlas.class_cov.iter().zip(&atlas.class_ntrain) {
        if (count == 0 && v > 1.0) || f64::from(count) > 2.5 * N {
            sum += f64::from(v);
            n += 1;
        }
    }
    let average = if n > 0 { sum / n as f64 } else { 0.0 };
    let least = average / 10.0;
    let (mut singular, mut ill) = (0usize, 0usize);
    for (v, &count) in atlas.class_cov.iter_mut().zip(&atlas.class_ntrain) {
        let det = f64::from(*v);
        if det <= 0.0 {
            singular += 1;
        } else if (f64::from(count) < 2.0 * N && det < 0.1) || det < least {
            ill += 1;
        } else {
            continue;
        }
        // (added in double: a real atlas's likelihoods show it)
        *v = (f64::from(*v) + average) as f32;
    }
    [
        format!(
            "average std = {}  using min determinant for regularization = {}",
            f("%2.1f ", average.sqrt()),
            f("%2.1f", least)
        ),
        format!("{singular} singular and {ill} ill-conditioned covariance matrices regularized"),
    ]
}

/// Which stored prior of each prior point is the largest (the last of equal ones): its index in
/// the atlas's priors, [`NONE`] for a point without labels.
pub fn most_likely(atlas: &Atlas) -> Vec<u32> {
    atlas
        .prior_start
        .windows(2)
        .map(|w| {
            let (mut best, mut at) = (f32::NEG_INFINITY, NONE);
            for i in w[0]..w[1] {
                let v = atlas.prior_value[i as usize];
                if v >= best {
                    (best, at) = (v, i);
                }
            }
            at
        })
        .collect()
}

/// Each prior point's label of the largest prior, the first of equal ones (0 without labels).
pub fn most_likely_first(atlas: &Atlas) -> Vec<u16> {
    atlas
        .prior_start
        .windows(2)
        .map(|w| {
            let (mut best, mut label) = (0f32, 0);
            for i in w[0] as usize..w[1] as usize {
                if atlas.prior_value[i] > best {
                    (best, label) = (atlas.prior_value[i], atlas.prior_label[i]);
                }
            }
            label
        })
        .collect()
}

/// No label.
pub const NONE: u32 = u32::MAX;

/// The label [`most_likely`] gives (0 for a point without labels).
pub fn label_at(atlas: &Atlas, likely: &[u32], point: usize) -> u16 {
    match likely[point] {
        NONE => 0,
        i => atlas.prior_label[i as usize],
    }
}

/// The prior points with another most likely label than 0 within `u` points on every axis (§4.4):
/// one bit per point, the lines along z as whole words.
pub struct Near {
    dims: [usize; 3],
    words: usize,
    bits: Vec<u64>,
}

impl Near {
    pub fn new(atlas: &Atlas, likely: &[u32], u: i32) -> Near {
        let dims = atlas.prior_dims;
        let [nx, ny, nz] = dims;
        let words = nz.div_ceil(64);
        let mut bits = vec![0u64; nx * ny * words];
        for (line, out) in bits.chunks_mut(words).enumerate() {
            for z in 0..nz {
                if label_at(atlas, likely, line * nz + z) != 0 {
                    out[z / 64] |= 1 << (z % 64);
                }
            }
        }
        let mut near = Near { dims, words, bits };
        for _ in 0..u.max(0) {
            near.grow();
        }
        near
    }

    /// One more point on every axis.
    fn grow(&mut self) {
        let [nx, ny, nz] = self.dims;
        let w = self.words;
        let last = if nz.is_multiple_of(64) {
            u64::MAX
        } else {
            (1u64 << (nz % 64)) - 1
        };
        for line in self.bits.chunks_mut(w) {
            let old: Vec<u64> = line.to_vec();
            for (k, v) in line.iter_mut().enumerate() {
                *v |= old[k] << 1 | old[k] >> 1;
                if k > 0 {
                    *v |= old[k - 1] >> 63;
                }
                if k + 1 < w {
                    *v |= old[k + 1] << 63;
                }
            }
            line[w - 1] &= last;
        }
        for (step, count, outer) in [(w, ny, nx), (w * ny, nx, 1)] {
            for o in 0..outer {
                let block = &mut self.bits[o * step * count..(o + 1) * step * count];
                let old = block.to_vec();
                for i in 0..count {
                    for j in [i.wrapping_sub(1), i + 1] {
                        if j < count {
                            for k in 0..step {
                                block[i * step + k] |= old[j * step + k];
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn at(&self, x: usize, y: usize, z: usize) -> bool {
        let line = (x * self.dims[1] + y) * self.words;
        self.bits[line + z / 64] >> (z % 64) & 1 != 0
    }
}

/// A label's mean and mode over its classes (§4.3 item 1), each class weighted by the label's prior
/// at its node's own prior point; the mode the first of the highest whole-number bins (0..255).
pub fn mean_and_mode(atlas: &Atlas, label: u16) -> (f64, i32) {
    mean_and_mode_of(atlas, label, 0)
}

/// [`mean_and_mode`] of one of several inputs.
pub fn mean_and_mode_of(atlas: &Atlas, label: u16, input: usize) -> (f64, i32) {
    let mut bins = [0f32; 256];
    let (mut sum, mut weight) = (0.0f64, 0.0f64);
    let [nx, ny, nz] = atlas.node_dims;
    for x in 0..nx {
        let px = atlas.prior_of_node(x, 0);
        for y in 0..ny {
            let py = atlas.prior_of_node(y, 1);
            for z in 0..nz {
                let Some(c) = atlas.class_of(atlas.node_index(x, y, z), label) else {
                    continue;
                };
                let point = atlas.prior_index(px, py, atlas.prior_of_node(z, 2));
                let w = atlas.prior_weight(point, label);
                let mean = atlas.class_mean[c * atlas.ninputs + input];
                bins[mean.round().clamp(0.0, 255.0) as usize] += w;
                sum += f64::from(w) * f64::from(mean);
                weight += f64::from(w);
            }
        }
    }
    let (mut best, mut at) = (0.0f32, 0);
    for (b, &v) in bins.iter().enumerate() {
        if v > best {
            (best, at) = (v, b as i32);
        }
    }
    let mean = if weight > 0.0 { sum / weight } else { 0.0 };
    (mean, at)
}

/// The prior point nearest to each voxel's place on each axis, for a grid of `extent` voxels of
/// `sizes` with the atlas's middle.
pub fn nearest_points(atlas: &Atlas, extent: [usize; 3], sizes: [f32; 3]) -> [Vec<usize>; 3] {
    [0, 1, 2].map(|a| {
        let n = atlas.prior_dims[a];
        let g = &atlas.geometry;
        let whole = [g.width, g.height, g.depth][a] as f32;
        (0..extent[a])
            .map(|v| {
                // (in single precision, which decides the halves: observed)
                let place = (v as f32 - extent[a] as f32 / 2.0) * sizes[a] + whole / 2.0;
                let p = (f64::from(place) / f64::from(atlas.prior_spacing)).round();
                (p.max(0.0) as usize).min(n - 1)
            })
            .collect()
    })
}

/// The mean of one input of a prior point's likeliest label (the last of the largest prior).
pub fn likeliest_mean_at(atlas: &Atlas, p: [usize; 3], input: usize) -> Option<f32> {
    let node = [0, 1, 2].map(|a| atlas.node_of_prior(p[a], a));
    let n = atlas.node_index(node[0], node[1], node[2]);
    let point = atlas.prior_index(p[0], p[1], p[2]);
    let mut most = (0.0f32, None);
    for i in atlas.prior_start[point] as usize..atlas.prior_start[point + 1] as usize {
        if atlas.prior_value[i] >= most.0 {
            most = (atlas.prior_value[i], Some(atlas.prior_label[i]));
        }
    }
    // (a node has several classes of the unknown label once labels were taken out: the last one counts)
    let classes = atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize;
    most.1
        .and_then(|l| classes.rev().find(|&c| atlas.class_label[c] == l))
        .map(|c| atlas.class_mean[c * atlas.ninputs + input])
}

/// The atlas's mean of one input at a prior point: over its labels, prior times class mean.
pub fn mean_at(atlas: &Atlas, p: [usize; 3], input: usize) -> f32 {
    let node = [0, 1, 2].map(|a| atlas.node_of_prior(p[a], a));
    let n = atlas.node_index(node[0], node[1], node[2]);
    let point = atlas.prior_index(p[0], p[1], p[2]);
    let mut v = 0.0f32;
    for i in atlas.prior_start[point] as usize..atlas.prior_start[point + 1] as usize {
        if let Some(c) = atlas.class_of(n, atlas.prior_label[i]) {
            v += atlas.prior_value[i] * atlas.class_mean[c * atlas.ninputs + input];
        }
    }
    v
}

/// The centre of mass of the atlas's mean image on a grid of the input's `extent` and voxel `sizes`
/// with the atlas's middle (§4.6; for other grids than the atlas's: observed): a voxel holds the sum
/// over the labels of its nearest prior point of prior times class mean, as the input's type `kind`
/// stores it (a byte a whole number of 0..255, a float the number itself: observed).
pub fn centre(atlas: &Atlas, extent: [usize; 3], sizes: [f32; 3], kind: i32) -> [f64; 3] {
    // how many voxels of each axis have a prior point as their nearest, and the sum of their places
    let points = nearest_points(atlas, extent, sizes);
    let axes: [Vec<(f64, f64)>; 3] = [0, 1, 2].map(|a| {
        let mut out = vec![(0.0, 0.0); atlas.prior_dims[a]];
        for (v, &p) in points[a].iter().enumerate() {
            let (count, sum) = &mut out[p];
            *count += 1.0;
            *sum += v as f64;
        }
        out
    });
    let [nx, ny, nz] = atlas.prior_dims;
    // (sums of whole numbers are exact, so in any order; those of real numbers are added in the
    // points' order)
    let slab = |x: usize| -> [f64; 4] {
        let mut sum = [0.0f64; 4];
        for y in 0..ny {
            for z in 0..nz {
                let v = mean_at(atlas, [x, y, z], 0);
                let v = f64::from(match kind {
                    types::UCHAR => v.round().clamp(0.0, 255.0),
                    types::FLOAT => v,
                    _ => v.round(),
                });
                let (a, b, c) = (axes[0][x], axes[1][y], axes[2][z]);
                sum[0] += v * a.1 * b.0 * c.0;
                sum[1] += v * a.0 * b.1 * c.0;
                sum[2] += v * a.0 * b.0 * c.1;
                sum[3] += v * a.0 * b.0 * c.0;
            }
        }
        sum
    };
    let slabs: Vec<[f64; 4]> = (0..nx).into_par_iter().map(slab).collect();
    let [x, y, z, total] = slabs.iter().fold([0.0; 4], |a, b| {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
    });
    let at = [x, y, z];
    if total > 0.0 {
        at.map(|v| v / total)
    } else {
        [0.0; 3]
    }
}

/// How many prior points have each of two labels as their most likely one.
pub fn count_labels(atlas: &Atlas, likely: &[u32], labels: [u16; 2]) -> [usize; 2] {
    let mut out = [0; 2];
    for point in 0..likely.len() {
        let l = label_at(atlas, likely, point);
        for (n, &k) in out.iter_mut().zip(&labels) {
            *n += usize::from(l == k);
        }
    }
    out
}

/// The line `bounding unknown intensity as < ... or > ... ` (§4.4; the options spec's §4a for several
/// inputs).
pub fn unknown_bounds(atlas: &Atlas) -> String {
    let (n, ncov) = (atlas.ninputs, atlas.ncov());
    let (mut lo, mut hi) = (vec![100_000.0f64; n], vec![-100_000.0f64; n]);
    let [nx, ny, nz] = atlas.node_dims;
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let node = atlas.node_index(x, y, z);
                let point = atlas.prior_index(
                    atlas.prior_of_node(x, 0),
                    atlas.prior_of_node(y, 1),
                    atlas.prior_of_node(z, 2),
                );
                for c in atlas.class_start[node] as usize..atlas.class_start[node + 1] as usize {
                    let label = atlas.class_label[c];
                    if label == 0 || atlas.prior_weight(point, label) < 0.1 {
                        continue;
                    }
                    let tri = &atlas.class_cov[c * ncov..(c + 1) * ncov];
                    let spread = if n == 1 {
                        f64::from(tri[0])
                    } else {
                        let det = determinant_and_inverse(&matrix(tri, n, true), n).0;
                        larmorx_core::math::pow(f64::from(det), 1.0 / n as f64)
                    };
                    for r in 0..n {
                        let mean = f64::from(atlas.class_mean[c * n + r]);
                        lo[r] = lo[r].min(mean);
                        hi[r] = hi[r].max(mean + 0.5 * spread);
                    }
                }
            }
        }
    }
    let text = |v: &[f64]| v.iter().map(|&v| f("%2.1f ", v)).collect::<String>();
    format!(
        "bounding unknown intensity as < {}or > {}",
        text(&lo),
        text(&hi)
    )
}
