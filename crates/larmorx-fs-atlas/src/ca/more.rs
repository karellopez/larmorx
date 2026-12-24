// SPDX-License-Identifier: Apache-2.0
//! What `mri_ca_label`'s rarer options add (`specs/mri_ca_label.md` §5): the ventricles grown into dark
//! voxels (`-expand`), the white matter of another segmentation (`-wm`, `-fwm`) and the images of how
//! likely the labels are (`-write_probs`, `-write_likelihood`, `-wmsa_probs`).

use larmorx_fs_core::Process;
use larmorx_fs_core::volume::cma;
use rayon::prelude::*;

use super::field::Field;
use crate::em::cli::f as number;
use crate::model::NO_CLASS;
use crate::names::label_name;
use crate::renorm::NONE;

/// §5.15: `-log10` of the density of each voxel in its label's class (at least 1e-10).
pub fn likelihood(f: &Field<'_>, labels: &[u16]) -> Vec<f32> {
    labels
        .par_iter()
        .enumerate()
        .map(|(o, &l)| {
            let p = f.point[o];
            if p == NONE {
                return 0.0;
            }
            // (nothing where the voxel's own node has no such class)
            let Some(class) = f.atlas.class_of(f.table.node[p as usize] as usize, l) else {
                return 0.0;
            };
            let density = f.forms[class].density(f64::from(f.image[o]));
            let density = if density < 1e-15 { 1e-10 } else { density };
            -larmorx_core::math::log10_glibc(density) as f32
        })
        .collect()
}

/// §5.15, a pass: minus the logarithm of how likely the label of each voxel looked at was among its
/// neighbours when it was looked at (`before` the pass, `after` it; `rank`: the pass's order).
pub fn unlikeliness(
    f: &Field<'_>,
    before: &[u16],
    after: &[u16],
    rank: impl Fn(usize) -> Option<u64> + Sync,
    weight: f64,
) -> Vec<f32> {
    (0..after.len())
        .into_par_iter()
        .map(|o| {
            let Some(at) = rank(o) else {
                return 0.0;
            };
            let own = f.own(o, after[o]);
            if own.class == NO_CLASS {
                return -own.log as f32;
            }
            let never = f.never(o);
            let mut sum = 0.0;
            for (s, q) in f.beside_of(o).0.into_iter().enumerate() {
                let other = if q == o || rank(q).is_some_and(|r| r < at) {
                    after[q]
                } else {
                    before[q]
                };
                sum += f.log_side(own.class, s, other, never);
            }
            -(own.log + weight * sum) as f32
        })
        .collect()
}

/// §5.15: the three most probable labels of each voxel among its neighbours as they are labelled, each
/// followed by its share: six images.
pub fn shares(f: &Field<'_>, labels: &[u16]) -> Vec<Vec<f32>> {
    let all: Vec<[f32; 6]> = (0..labels.len())
        .into_par_iter()
        .map(|o| {
            let mut out = [-1.0, 0.0, -1.0, 0.0, -1.0, 0.0];
            let p = f.point[o];
            if p == NONE {
                return out;
            }
            let mut found: Vec<(u16, f32)> = f
                .listed(p)
                .map(|e| {
                    let l = f.atlas.prior_label[e];
                    let v = larmorx_core::math::exp_glibc(f.posterior(labels, o, l, 1.0));
                    (l, v as f32)
                })
                .collect();
            let sum: f64 = found.iter().map(|v| f64::from(v.1)).sum();
            found.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (k, (l, v)) in found.into_iter().take(3).enumerate() {
                out[2 * k] = f32::from(l);
                out[2 * k + 1] = if sum > 0.0 {
                    (f64::from(v) / sum) as f32
                } else {
                    // (every label too unlikely for single precision)
                    -0.0
                };
            }
            out
        })
        .collect();
    (0..6).map(|k| all.iter().map(|v| v[k]).collect()).collect()
}

/// §5.15: each voxel's prior of the hypointensities its node has a class of.
pub fn hypointensity_priors(f: &Field<'_>) -> Vec<f32> {
    f.point
        .par_iter()
        .map(|&p| {
            if p == NONE {
                return 0.0;
            }
            let n = f.table.node[p as usize] as usize;
            let range = f.atlas.class_start[n] as usize..f.atlas.class_start[n + 1] as usize;
            f.atlas.class_label[range]
                .iter()
                .filter(|&&l| cma::is_hypo(f64::from(l)))
                .fold(0.0, |s, &l| s + f.atlas.prior_weight(p as usize, l))
        })
        .collect()
}

/// A label's mean and variance over its classes, each weighted by `weights`.
fn label_mean(f: &Field<'_>, label: u16, weights: &[f32]) -> (f64, f64) {
    let (mut sum, mut spread, mut weight) = (0f64, 0f64, 0f64);
    for (c, &l) in f.atlas.class_label.iter().enumerate() {
        if l == label {
            sum += f64::from(weights[c]) * f64::from(f.atlas.class_mean[c]);
            spread += f64::from(weights[c]) * f64::from(f.atlas.class_cov[c]);
            weight += f64::from(weights[c]);
        }
    }
    if weight > 0.0 {
        (sum / weight, spread / weight)
    } else {
        (0.0, 0.0)
    }
}

/// §5.7: the left, then the right lateral ventricle grown in place into voxels nearer to its mean than
/// to their own class's, beside a plane of it, with the lines about them.
pub fn expand_ventricles(p: &mut Process, f: &Field<'_>, labels: &mut [u16], weights: &[f32]) {
    let [w, h, _] = f.dims;
    let step = [1usize, w, w * h];
    let dims = f.dims.map(|v| v as i64);
    for own in [4u16, 43] {
        let (mean, variance) = label_mean(f, own, weights);
        let text = format!(
            "ventricle intensity = {}  +- {}\n",
            number("%2.1f", mean),
            number("%2.1f", variance.sqrt())
        );
        p.put_out(text.as_bytes());
        let mut changed = 0;
        let Some(mut around) = bounds(labels, own, f.dims) else {
            continue;
        };
        for _ in 0..31 {
            // the box a voxel wider, where the volume has it
            let lo = around[0].map(|v| v.saturating_sub(1));
            let hi = [0, 1, 2].map(|a| (around[1][a] + 1).min(f.dims[a] - 1));
            let mut n = 0;
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for x in lo[0]..=hi[0] {
                        let o = (z * h + y) * w + x;
                        if labels[o] == own {
                            continue;
                        }
                        let at = [x as i64, y as i64, z as i64];
                        let plane = |axis: usize, by: i64| {
                            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                            let mut n = 0;
                            for i in -2..=2i64 {
                                for j in -2..=2i64 {
                                    let mut q = at;
                                    q[axis] += by;
                                    q[u] += i;
                                    q[v] += j;
                                    let q = [0, 1, 2].map(|a| q[a].clamp(0, dims[a] - 1) as usize);
                                    let i = q[0] * step[0] + q[1] * step[1] + q[2] * step[2];
                                    n += u32::from(labels[i] == own);
                                }
                            }
                            n
                        };
                        let beside = (0..3).any(|a| plane(a, 1) >= 12 || plane(a, -1) >= 12);
                        if !beside {
                            continue;
                        }
                        let v = f64::from(f.image[o]);
                        let class = f.own(o, labels[o]).class;
                        let far = |m: f64| (v - m) * (v - m);
                        let there = if class == NO_CLASS {
                            10_000.0
                        } else {
                            far(f.forms[class as usize].mean)
                        };
                        if 2.0 * far(mean) < there {
                            labels[o] = own;
                            n += 1;
                            for a in 0..3 {
                                let q = [x, y, z][a];
                                around[0][a] = around[0][a].min(q);
                                around[1][a] = around[1][a].max(q);
                            }
                        }
                    }
                }
            }
            changed += n;
            if n == 0 {
                break;
            }
        }
        let name = label_name(i32::from(own));
        p.put_out(format!("{changed} labels changed to {name}\n").as_bytes());
    }
}

/// The first and the last voxel of a label on each axis.
fn bounds(labels: &[u16], own: u16, [w, h, _]: [usize; 3]) -> Option<[[usize; 3]; 2]> {
    let mut out: Option<[[usize; 3]; 2]> = None;
    for (o, _) in labels.iter().enumerate().filter(|v| *v.1 == own) {
        let at = [o % w, o / w % h, o / w / h];
        let b = out.get_or_insert([at, at]);
        for a in 0..3 {
            b[0][a] = b[0][a].min(at[a]);
            b[1][a] = b[1][a].max(at[a]);
        }
    }
    out
}

/// §5.4: the voxels of another segmentation's white matter that are white matter here from now on; which,
/// and how many were not before.
pub fn white_matter(f: &Field<'_>, labels: &mut [u16], other: &[f32]) -> (Vec<usize>, usize) {
    let [w, h, d] = f.dims;
    let (mut out, mut changed) = (Vec::new(), 0);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let o = (z * h + y) * w + x;
                let l = f64::from(labels[o]);
                if !(5.0..200.0).contains(&other[o])
                    || !(cma::is_cortex(l)
                        || cma::is_wm(l)
                        || cma::is_hippo(l)
                        || cma::is_amygdala(l))
                {
                    continue;
                }
                let p = f.point[o];
                if p == NONE {
                    continue;
                }
                let white = f
                    .listed(p)
                    .filter(|&e| cma::is_wm(f64::from(f.atlas.prior_label[e])))
                    .map(|e| f.atlas.prior_value[e])
                    .next_back();
                if white.is_none_or(|v| v < 0.1) {
                    continue;
                }
                let (mut left, mut right) = (0, 0);
                for k in z.saturating_sub(1)..(z + 2).min(d) {
                    for j in y.saturating_sub(1)..(y + 2).min(h) {
                        for i in x.saturating_sub(1)..(x + 2).min(w) {
                            match labels[(k * h + j) * w + i] {
                                2 | 3 => left += 1,
                                41 | 42 => right += 1,
                                _ => {}
                            }
                        }
                    }
                }
                let new = if right > left { 41 } else { 2 };
                changed += usize::from(labels[o] != new);
                labels[o] = new;
                out.push(o);
            }
        }
    }
    (out, changed)
}
