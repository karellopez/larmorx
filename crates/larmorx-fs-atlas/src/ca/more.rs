// SPDX-License-Identifier: Apache-2.0
//! What `mri_ca_label`'s rarer options add (`specs/mri_ca_label.md` §5): the ventricles grown into dark
//! voxels (`-expand`), the white matter of another segmentation (`-wm`, `-fwm`) and the images of how
//! likely the labels are (`-write_probs`, `-write_likelihood`, `-wmsa_probs`).

use larmorx_core::defects::{FS_1427, FS_1428};
use larmorx_fs_core::Process;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::volume::Mri;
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

/// §5.13: the ventricles grown into the holes beside them, by steps, with the lines about it. `inside`: the
/// brain, above 0; `how`: the steps (below 1: no limit), the most voxels, §5.11's neighbours.
pub fn fix_ventricles(
    p: &mut Process,
    labels: &mut [i32],
    inside: &[f32],
    dims: [usize; 3],
    [steps, most, near]: [i32; 3],
    to_ras: &Matrix,
) {
    let mut say = |t: String| {
        p.put_out(t.as_bytes());
        p.put_out(b"\n");
    };
    say(format!(
        "Fixing vents  niters = {steps}  nmax = {most} topo = {near}"
    ));
    let [w, h, d] = dims;
    let holes: Vec<u32> = (0..labels.len() as u32)
        .filter(|&o| labels[o as usize] == 0 && inside[o as usize] > 0.0)
        .collect();
    let mut pieces = super::pieces::pieces(&holes, dims);
    // the largest is what lies outside
    if let Some(k) = (0..pieces.len()).max_by_key(|&k| (pieces[k].len(), usize::MAX - k)) {
        pieces.remove(k);
    }
    let mut open = vec![false; labels.len()];
    for &o in pieces.iter().flatten() {
        open[o as usize] = true;
    }
    for own in [4i32, 43] {
        say(format!("\nexpandSegIndices for segid {own}"));
        let mut all = labels.iter().filter(|&&l| l == own).count();
        say(format!("Iter   1 {all:6} {all:6} {:6}", 0));
        let mut added: Vec<usize> = Vec::new();
        let mut step = 1;
        while steps < 1 || step < steps {
            step += 1;
            let new: Vec<usize> = (0..labels.len())
                .into_par_iter()
                .filter(|&o| {
                    if !open[o] || labels[o] != 0 {
                        return false;
                    }
                    let at = [o % w, o / w % h, o / w / h];
                    (0..27).any(|k| {
                        let by = [k % 3, k / 3 % 3, k / 9].map(|v: i64| v - 1);
                        let far = by.iter().map(|v| v.abs()).sum::<i64>();
                        let q = [0, 1, 2].map(|a| at[a] as i64 + by[a]);
                        far > 0
                            && far <= i64::from(near)
                            && (0..3).all(|a| (0..dims[a] as i64).contains(&q[a]))
                            && labels[(q[2] as usize * h + q[1] as usize) * w + q[0] as usize]
                                == own
                    })
                })
                .collect();
            for &o in &new {
                labels[o] = own;
            }
            all += new.len();
            let n = new.len();
            added.extend(new);
            say(format!("Iter {step:3} {all:6} {n:6} {:6}", added.len()));
            if n == 0 || added.len() as i64 > i64::from(most) {
                break;
            }
        }
        if !added.is_empty() {
            let mut sum = [0.0f64; 3];
            for &o in &added {
                for (s, v) in sum.iter_mut().zip([o % w, o / w % h, o / w / h]) {
                    *s += v as f64;
                }
            }
            let c = sum.map(|v| v / added.len() as f64);
            let ras = [1, 2, 3].map(|r| {
                (1..=3)
                    .map(|k| f64::from(to_ras.at(r, k)) * c[k as usize - 1])
                    .sum::<f64>()
                    + f64::from(to_ras.at(r, 4))
            });
            for (name, v) in [("CRS", c), ("RAS", ras)] {
                let v = v.map(|v| number("%6.4f", v)).join(" ");
                say(format!("Centriod {name} {v}"));
            }
        }
        say(format!(
            "segid {own} niters {steps} nmax {most} topo {near}   nc {:5} ",
            added.len()
        ));
    }
    let _ = d;
}

/// The value's distance from a class's mean; of no class none.
fn distance(f: &Field<'_>, class: u32, v: f64) -> Option<f64> {
    (class != NO_CLASS).then(|| (v - f.forms[class as usize].mean).abs())
}

/// The first prior point of a node.
fn first_point(f: &Field<'_>, node: usize) -> usize {
    let [_, ny, nz] = f.atlas.node_dims;
    let at = [node / (ny * nz), node / nz % ny, node % nz];
    let p = [0, 1, 2].map(|a| f.atlas.prior_of_node(at[a], a));
    f.atlas.prior_index(p[0], p[1], p[2])
}

/// §5.6, before the passes: cerebral white matter beside a pallidum and nearer to it in intensity becomes it.
pub fn pallidum(p: &mut Process, f: &Field<'_>, labels: &mut [u16]) {
    for own in [13u16, 52] {
        let new: Vec<(usize, usize)> = (0..labels.len())
            .into_par_iter()
            .filter_map(|o| {
                if !matches!(labels[o], 2 | 41) || f.point[o] == NONE {
                    return None;
                }
                let faces = f
                    .beside_of(o)
                    .0
                    .iter()
                    .filter(|&&q| labels[q] == own)
                    .count();
                if faces == 0 {
                    return None;
                }
                let v = f64::from(f.image[o]);
                let far = |l: u16| distance(f, f.own(o, l).class, v);
                let node = f.table.node[f.point[o] as usize] as usize;
                let taken = far(own)? < far(labels[o])?
                    && f.atlas.prior_weight(first_point(f, node), own) >= 0.01;
                taken.then_some((o, faces))
            })
            .collect();
        for &(o, _) in &new {
            labels[o] = own;
        }
        // (the program counts the faces)
        let n: usize = new.iter().map(|v| v.1).sum();
        let name = label_name(i32::from(own));
        p.put_out(format!("{n} labels changed to {name}\n").as_bytes());
    }
}

/// §5.6, after the passes: voxels at the cortex's edges become the nearer of cortex and white matter.
pub fn cortex_edges(p: &mut Process, f: &Field<'_>, labels: &mut [u16], weights: &[f32]) {
    let [gray, white] = [3u16, 2].map(|l| label_mean(f, l, weights));
    let shown = |v: (f64, f64)| {
        format!(
            "{} +- {}",
            number("%2.1f", v.0),
            number("%2.1f", v.1.sqrt())
        )
    };
    let text = format!(
        "cortex mean - gray {}, white {}\n",
        shown(gray),
        shown(white)
    );
    p.put_out(text.as_bytes());
    let mut changed = 0;
    for _ in 0..11 {
        let before = labels.to_vec();
        let new: Vec<(usize, u16)> = (0..before.len())
            .into_par_iter()
            .filter_map(|o| {
                let l = before[o];
                if !matches!(l, 0 | 2 | 3 | 41 | 42) || f.point[o] == NONE {
                    return None;
                }
                let side = if l == 0 {
                    super::gibbs::around(f.dims, o)
                        .map(|q| before[q])
                        .find(|&l| matches!(l, 2 | 3 | 41 | 42))?
                } else {
                    l
                };
                let pair = if matches!(side, 2 | 3) {
                    [3, 2]
                } else {
                    [42, 41]
                };
                let v = f64::from(f.image[o]);
                let node = f.table.node[f.point[o] as usize] as usize;
                let class = |l: u16| -> Option<u32> {
                    f.atlas.class_of(node, l).map(|c| c as u32).or_else(|| {
                        // the last face neighbour of that tissue
                        let q = f
                            .beside_of(o)
                            .0
                            .into_iter()
                            .rfind(|&q| q != o && before[q] == l)?;
                        let c = f.own(q, l).class;
                        (c != NO_CLASS).then_some(c)
                    })
                };
                let (mut best, mut far) = (None, f64::INFINITY);
                for l in pair {
                    let Some(c) = class(l) else { continue };
                    let form = &f.forms[c as usize];
                    let d = (v - form.mean).abs() / form.variance.sqrt();
                    if d < far {
                        (best, far) = (Some(l), d);
                    }
                }
                let new = best?;
                let own = f.own(o, l).class;
                let here = if own == NO_CLASS {
                    f64::INFINITY
                } else {
                    let form = &f.forms[own as usize];
                    (v - form.mean).abs() / form.variance.sqrt()
                };
                let possible = f.listed(f.point[o]).any(|e| f.atlas.prior_label[e] == new);
                (possible && new != l && far < 1.5 && far < 0.75 * here).then_some((o, new))
            })
            .collect();
        for &(o, l) in &new {
            labels[o] = l;
        }
        changed += new.len();
        if new.is_empty() {
            break;
        }
    }
    p.put_out(format!("{changed} labels changed to cortex...\n").as_bytes());
}

/// §5.8: the ventricles grown ten times into voxels nearer to their mean in the image.
pub fn grow_ventricles(p: &mut Process, f: &Field<'_>, labels: &mut [u16], weights: &[f32]) {
    let is_ventricle = |l: u16| matches!(l, 4 | 5 | 43 | 44);
    let (mut n, mut sum, mut squares) = (0.0f64, 0.0f64, 0.0f64);
    for (&l, &v) in labels.iter().zip(f.image) {
        if is_ventricle(l) {
            let v = f64::from(v);
            (n, sum, squares) = (n + 1.0, sum + v, squares + v * v);
        }
    }
    let mean = sum / n;
    let spread = (squares / n - mean * mean).sqrt();
    let text = format!(
        "expanding ventricles using {} + 0.5 * {} = {} as threshold\n",
        number("%2.1f", mean),
        number("%2.1f", spread),
        number("%2.1f", mean + 0.5 * spread)
    );
    p.put_out(text.as_bytes());
    let mut means = std::collections::HashMap::new();
    for &l in labels.iter() {
        means.entry(l).or_insert_with(|| label_mean(f, l, weights));
    }
    let mut grown: Vec<bool> = labels.iter().map(|&l| is_ventricle(l)).collect();
    let mut last = 0;
    for _ in 0..10 {
        let new: Vec<usize> = (0..labels.len())
            .into_par_iter()
            .filter(|&o| {
                let l = labels[o];
                if grown[o] || matches!(l, 0 | 24 | 14) {
                    return false;
                }
                if !super::gibbs::around(f.dims, o).any(|q| grown[q]) {
                    return false;
                }
                let v = f64::from(f.image[o]);
                let (own, variance) = means[&l];
                (v - mean).abs() / spread < 0.5 * ((v - own).abs() / variance.sqrt())
            })
            .collect();
        for &o in &new {
            grown[o] = true;
        }
        last = new.len();
    }
    p.put_out(format!("adding {last} ventricular labels\n").as_bytes());
    let [w, h, d] = f.dims;
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let o = (z * h + y) * w + x;
                if !grown[o] || is_ventricle(labels[o]) {
                    continue;
                }
                let near = |a: usize, n: usize| a.saturating_sub(10)..(a + 11).min(n);
                let mut counts = [0u32; 5];
                const ORDER: [u16; 5] = [4, 43, 14, 5, 44];
                for k in near(z, d) {
                    for j in near(y, h) {
                        for i in near(x, w) {
                            let l = labels[(k * h + j) * w + i];
                            if let Some(c) = ORDER.iter().position(|&v| v == l) {
                                counts[c] += 1;
                            }
                        }
                    }
                }
                let most = (0..5).max_by_key(|&c| counts[c]).unwrap_or(0);
                labels[o] = ORDER[most];
            }
        }
    }
}

/// §5.10: the white matter's hypointensities given the non-white-matter ones' labels, and white matter as
/// dark as cortex too, until nothing changes.
pub fn dysplasias(p: &mut Process, f: &Field<'_>, labels: &mut [u16], weights: &[f32]) {
    let both = |a: u16, b: u16| (label_mean(f, a, weights).0 + label_mean(f, b, weights).0) / 2.0;
    let (white, gray) = (both(2, 41), both(3, 42));
    let text = format!(
        "checking for FCDS - global means: WM={}, GM={}\n",
        number("%2.0f", white),
        number("%2.0f", gray)
    );
    p.put_out(text.as_bytes());
    let reproduce = p.mode().reproduce();
    if !reproduce {
        p.note(
            &FS_1427,
            "-fcd: hypointensities keep their side (FreeSurfer makes them all the left's)",
        );
        p.note(
            &FS_1428,
            "-fcd: white matter compared with its own side's cortex and white matter",
        );
    }
    // the label a voxel gets, if another
    let changed = |o: usize, l: u16| -> Option<u16> {
        match l {
            77..=79 if reproduce => return Some(81),
            77 => return Some(80),
            78 => return Some(81),
            79 => return Some(82),
            _ => {}
        }
        if !cma::is_wm(f64::from(l)) || f.point[o] == NONE {
            return None;
        }
        let left = !cma::is_rh_class(f64::from(l));
        let new = if (reproduce && l == 2) || (!reproduce && left) {
            81
        } else {
            82
        };
        let own_gray = if left { 3 } else { 42 };
        let (point, v) = (f.point[o] as usize, f64::from(f.image[o]));
        if f.atlas.prior_weight(point, l) <= f.atlas.prior_weight(point, own_gray) {
            return None;
        }
        let (w, g) = if reproduce {
            let node = f.table.node[point] as usize;
            if f.atlas.class_of(node, 3).is_some() {
                return None;
            }
            (white, gray)
        } else {
            let mean = |l: u16, or: f64| match f.own(o, l).class {
                NO_CLASS => or,
                c => f.forms[c as usize].mean,
            };
            (mean(l, white), mean(own_gray, gray))
        };
        (1.3 * (v - g).abs() < (v - w).abs()).then_some(new)
    };
    loop {
        let new: Vec<(usize, u16)> = (0..labels.len())
            .into_par_iter()
            .filter_map(|o| changed(o, labels[o]).map(|l| (o, l)))
            .collect();
        for &(o, l) in &new {
            labels[o] = l;
        }
        p.put_out(format!("iter 0: {} changed\n", new.len()).as_bytes());
        if new.is_empty() {
            break;
        }
    }
}

/// The values a program that takes every volume for one of bytes reads (FS-1426): byte `x` of each row.
pub fn as_bytes(m: &Mri) -> Vec<f32> {
    let row = m.geom.width as usize;
    let bytes = m.voxels.as_deref().unwrap_or_default();
    let size = bytes.len() / (row * m.geom.height as usize * m.geom.depth as usize).max(1);
    bytes
        .chunks_exact(row * size.max(1))
        .flat_map(|r| r[..row].iter().map(|&v| f32::from(v)))
        .collect()
}
