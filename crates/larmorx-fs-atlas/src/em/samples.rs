// SPDX-License-Identifier: Apache-2.0
//! The atlas's samples (`specs/freesurfer-mri-em-register.md` §4.4): the thinned set the search
//! works on, and every prior point for the last alignment. A set is kept in columns.

use larmorx_fs_core::volume::cma;
use rayon::prelude::*;

use super::model::{NONE, Near};
use crate::gca::Atlas;

/// Samples in columns: a prior point each, with a label, its prior there and its class.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Samples {
    /// The prior point on each axis (whole numbers).
    pub point: [Vec<u16>; 3],
    pub label: Vec<u16>,
    pub prior: Vec<f32>,
    pub mean: Vec<f32>,
    pub variance: Vec<f32>,
    /// For an atlas of several inputs: how many, each sample's means, and its covariances (the upper
    /// triangle). `mean` and `variance` hold the first input's.
    pub inputs: usize,
    pub means: Vec<f32>,
    pub covariances: Vec<f32>,
}

impl Samples {
    pub fn len(&self) -> usize {
        self.label.len()
    }

    pub fn is_empty(&self) -> bool {
        self.label.is_empty()
    }

    /// A sample of the class `class` of the atlas (none: mean 0, variance 1).
    fn push(
        &mut self,
        atlas: &Atlas,
        point: [usize; 3],
        label: u16,
        prior: f32,
        class: Option<usize>,
    ) {
        let (n, ncov) = (atlas.ninputs, atlas.ncov());
        let (mean, variance) = class.map_or((0.0, 1.0), |c| {
            (atlas.class_mean[c * n], atlas.class_cov[c * ncov])
        });
        self.inputs = n;
        if n > 1 {
            match class {
                Some(c) => {
                    self.means
                        .extend_from_slice(&atlas.class_mean[c * n..(c + 1) * n]);
                    self.covariances
                        .extend_from_slice(&atlas.class_cov[c * ncov..(c + 1) * ncov]);
                }
                None => {
                    self.means.extend(std::iter::repeat_n(0.0, n));
                    let unit =
                        (0..n).flat_map(|r| (r..n).map(move |c| f32::from(u8::from(r == c))));
                    self.covariances.extend(unit);
                }
            }
        }
        for (column, v) in self.point.iter_mut().zip(point) {
            column.push(v as u16);
        }
        self.label.push(label);
        self.prior.push(prior);
        self.mean.push(mean);
        self.variance.push(variance);
    }

    fn append(&mut self, mut other: Samples) {
        for (a, b) in self.point.iter_mut().zip(&mut other.point) {
            a.append(b);
        }
        self.label.append(&mut other.label);
        self.prior.append(&mut other.prior);
        self.mean.append(&mut other.mean);
        self.variance.append(&mut other.variance);
        self.inputs = self.inputs.max(other.inputs);
        self.means.append(&mut other.means);
        self.covariances.append(&mut other.covariances);
    }
}

/// A label that may be a grid point's sample.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    label: u16,
    share: f32,
    /// The label's mean over the window, weighted as its share.
    mean: f32,
}

/// The labels summed over one window.
struct Window {
    weight: Vec<f32>,
    mean: Vec<f32>,
    seen: Vec<u16>,
}

/// The settings of a thinned set.
#[derive(Clone, Copy, Debug)]
pub struct Thinning {
    /// The spacing (mm) of the grid.
    pub spacing: f64,
    /// The prior threshold.
    pub prior: f64,
}

/// The prior points nearer to the lateral ventricles than `-vent_spacing` allows for a sample of white
/// matter, thalamus or caudate: their distances.
pub struct Ventricles {
    /// Each prior point's distance from the nearest one of a lateral ventricle, negative inside.
    pub distance: Vec<f32>,
    pub least: f32,
}

impl Ventricles {
    fn refuses(&self, label: u16, point: usize) -> bool {
        let l = f64::from(label);
        (cma::is_wm(l) || cma::is_thalamus(l) || cma::is_caudate(l))
            && self.distance[point] < self.least
    }
}

/// The thinned set of a pass and the line `total sample mean = ... (... zeros)`; `draw` gives the
/// program's next random number between 0 and 1 (`specs/freesurfer-core.md` §9).
pub fn thinned(
    atlas: &Atlas,
    near: &Near,
    how: Thinning,
    ventricles: Option<&Ventricles>,
    draw: &mut dyn FnMut() -> f64,
) -> (Samples, String) {
    let stride = (how.spacing / f64::from(atlas.prior_spacing)) as f32;
    let half = (stride / 2.0) as usize;
    let factor = if stride >= 2.5 {
        0.5f32
    } else if stride >= 1.5 {
        0.75
    } else {
        0.9
    };
    let dims = atlas.prior_dims;
    let grid = dims.map(|n| {
        let (mut v, mut out) = (0.0f32, Vec::new());
        while (v as usize) < n {
            out.push(v as usize);
            v += stride.max(f32::EPSILON);
        }
        out
    });
    let labels = usize::from(atlas.prior_label.iter().copied().max().unwrap_or(0)) + 1;
    let mut largest = vec![0f32; labels];
    for (&l, &v) in atlas.prior_label.iter().zip(&atlas.prior_value) {
        largest[usize::from(l)] = largest[usize::from(l)].max(v);
    }
    let least = how.prior as f32;
    let nodes = [0, 1, 2].map(|a| {
        (0..dims[a])
            .map(|p| atlas.node_of_prior(p, a))
            .collect::<Vec<_>>()
    });
    let class = |p: [usize; 3], label: u16| {
        let n = atlas.node_index(nodes[0][p[0]], nodes[1][p[1]], nodes[2][p[2]]);
        atlas.class_of(n, label)
    };
    let reach = |g: usize, n: usize| g.saturating_sub(half)..(g + half + 1).min(n);
    // each grid point's admitted labels, which do not depend on one another: on threads
    let admitted: Vec<Vec<Candidate>> = grid[0]
        .par_iter()
        .flat_map_iter(|&gx| {
            let mut w = Window {
                weight: vec![0.0; labels],
                mean: vec![0.0; labels],
                seen: Vec::new(),
            };
            let (grid, class, largest, reach) = (&grid, &class, &largest, &reach);
            grid[1]
                .iter()
                .flat_map(move |&gy| grid[2].iter().map(move |&gz| [gx, gy, gz]))
                .map(move |g| {
                    for &l in &w.seen {
                        w.weight[usize::from(l)] = 0.0;
                        w.mean[usize::from(l)] = 0.0;
                    }
                    w.seen.clear();
                    let mut total = 0.0f32;
                    for x in reach(g[0], dims[0]) {
                        for y in reach(g[1], dims[1]) {
                            for z in reach(g[2], dims[2]) {
                                let point = atlas.prior_index(x, y, z);
                                let training = atlas.prior_total[point] as f32;
                                total += training;
                                let range = atlas.prior_start[point] as usize
                                    ..atlas.prior_start[point + 1] as usize;
                                for i in range {
                                    let label = atlas.prior_label[i];
                                    let Some(c) = class([x, y, z], label) else {
                                        continue;
                                    };
                                    let l = usize::from(label);
                                    if !w.seen.contains(&label) {
                                        w.seen.push(label);
                                    }
                                    let v = atlas.prior_value[i] * training;
                                    w.weight[l] += v;
                                    w.mean[l] += v * atlas.class_mean[c * atlas.ninputs];
                                }
                            }
                        }
                    }
                    w.seen.sort_unstable();
                    let mut out = Vec::new();
                    for &label in &w.seen {
                        let l = usize::from(label);
                        let share = w.weight[l] / total;
                        let enough = if label == 0 {
                            share >= least && share >= 0.5 * largest[0] && near.at(g[0], g[1], g[2])
                        } else {
                            (share >= least || share >= factor * largest[l]) && share >= least / 2.0
                        };
                        let here = || atlas.prior_index(g[0], g[1], g[2]);
                        if enough && !ventricles.is_some_and(|v| v.refuses(label, here())) {
                            let mean = w.mean[l] / w.weight[l];
                            out.push(Candidate { label, share, mean });
                        }
                    }
                    out
                })
        })
        .collect();
    // the thinning, one point after the other
    let mut out = Samples::default();
    let mut counts = vec![0usize; labels];
    let (mut sum, mut known) = (0.0f64, 0usize);
    let mut unknown: Vec<[usize; 3]> = Vec::new();
    let mut lists = admitted.iter();
    for &gx in &grid[0] {
        for &gy in &grid[1] {
            for &gz in &grid[2] {
                let list = lists.next().expect("one list for each grid point");
                let mut best: Option<Candidate> = None;
                for &c in list {
                    let better = best.is_none_or(|b| {
                        b.label == 0
                            || c.share > b.share
                            || ((c.share - b.share).abs() < f32::EPSILON
                                && counts[usize::from(c.label)] < counts[usize::from(b.label)])
                    });
                    if better {
                        best = Some(c);
                    }
                }
                let n = out.len();
                if n > 0 {
                    let r = draw();
                    let taken = best.map_or(0, |b| counts[usize::from(b.label)]);
                    if r < taken as f64 / n as f64 {
                        continue;
                    }
                }
                let Some(best) = best else { continue };
                let mut found: Option<(f32, [usize; 3], usize)> = None;
                for x in reach(gx, dims[0]) {
                    for y in reach(gy, dims[1]) {
                        for z in reach(gz, dims[2]) {
                            let v = atlas.prior_of(atlas.prior_index(x, y, z), best.label);
                            if v > found.map_or(0.0, |f| f.0)
                                && let Some(c) = class([x, y, z], best.label)
                            {
                                found = Some((v, [x, y, z], c));
                            }
                        }
                    }
                }
                let Some((prior, point, c)) = found else {
                    continue;
                };
                if best.label != 0 {
                    sum += f64::from(best.mean);
                    known += 1;
                } else if stride < 2.0 {
                    // an unknown sample within 2 atlas voxels of an earlier one is left out (at a
                    // stride of 1 point only: observed)
                    let at = point.map(|v| (v as f32 * atlas.prior_spacing) as usize);
                    let taken = |u: &[usize; 3]| (0..3).all(|a| u[a].abs_diff(at[a]) <= 2);
                    if unknown.iter().any(taken) {
                        continue;
                    }
                    unknown.push(at);
                }
                counts[usize::from(best.label)] += 1;
                out.push(atlas, point, best.label, prior, Some(c));
            }
        }
    }
    let mean = if known > 0 {
        super::cli::f("%2.1f", sum / known as f64)
    } else {
        // (0 / 0 as x86-64 has it)
        "-nan".to_owned()
    };
    let line = format!("total sample mean = {mean} ({} zeros)", counts[0]);
    (out, line)
}

/// Every sample (§4.4): each prior point's most likely label, those of label 0 only near other
/// labels; and how many had no class anywhere.
pub fn every(atlas: &Atlas, likely: &[u32], near: &Near) -> (Samples, usize) {
    let [nx, ny, nz] = atlas.prior_dims;
    let slabs: Vec<(Samples, usize)> = (0..nx)
        .into_par_iter()
        .map(|x| {
            let (mut out, mut without) = (Samples::default(), 0);
            for y in 0..ny {
                let at = [atlas.node_of_prior(x, 0), atlas.node_of_prior(y, 1)];
                for z in 0..nz {
                    let i = likely[atlas.prior_index(x, y, z)];
                    if i == NONE {
                        continue;
                    }
                    let label = atlas.prior_label[i as usize];
                    if label == 0 && !near.at(x, y, z) {
                        continue;
                    }
                    let node = [at[0], at[1], atlas.node_of_prior(z, 2)];
                    let class = atlas
                        .class_of(atlas.node_index(node[0], node[1], node[2]), label)
                        .or_else(|| nearest_class(atlas, node, label));
                    without += usize::from(class.is_none());
                    let prior = atlas.prior_value[i as usize];
                    out.push(atlas, [x, y, z], label, prior, class);
                }
            }
            (out, without)
        })
        .collect();
    let (mut all, mut without) = (Samples::default(), 0);
    for (s, n) in slabs {
        all.append(s);
        without += n;
    }
    (all, without)
}

/// The class of `label` with a positive variance at the node nearest to `node`.
fn nearest_class(atlas: &Atlas, node: [usize; 3], label: u16) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    let [nx, ny, nz] = atlas.node_dims;
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let d = x.abs_diff(node[0]).pow(2)
                    + y.abs_diff(node[1]).pow(2)
                    + z.abs_diff(node[2]).pow(2);
                if best.is_some_and(|b| b.0 <= d) {
                    continue;
                }
                if let Some(c) = atlas.class_of(atlas.node_index(x, y, z), label)
                    && atlas.class_cov[c * atlas.ncov()] > 0.0
                {
                    best = Some((d, c));
                }
            }
        }
    }
    best.map(|b| b.1)
}
