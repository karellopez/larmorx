// SPDX-License-Identifier: Apache-2.0
//! `-tl`: the thin white matter of the temporal lobe, found with an atlas of its own (`specs/mri_ca_label.md` §5.5).
//!
//! FreeSurfer's program always crashes in this step (FS-1440), so nothing can be compared with it: this is the method its
//! text describes. Where the text leaves something open: a column takes a pair only when its score is above 0; a closed gap
//! lies halfway between its two sides.

use rayon::prelude::*;

use super::field::Field;
use crate::gca::Atlas;
use crate::model::NO_CLASS;
use crate::renorm::NONE;

/// How far from the sheet of white matter a label is judged by its side of it.
const REACH: usize = 9;

/// The sheet itself, and white matter beside it.
const SHEET: u8 = 1;
const BESIDE: u8 = 2;

/// The class means of `lobe` made those of the same labels at the same places of `whole` (whose means follow the image).
pub fn take_means(lobe: &mut Atlas, whole: &Atlas) {
    let [nx, ny, nz] = lobe.node_dims;
    let there = |v: usize, a: usize| {
        let at = (v as f32 * lobe.node_spacing / whole.node_spacing).round() as usize;
        at.min(whole.node_dims[a] - 1)
    };
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let n = lobe.node_index(x, y, z);
                let from = whole.node_index(there(x, 0), there(y, 1), there(z, 2));
                for c in lobe.class_start[n] as usize..lobe.class_start[n + 1] as usize {
                    if let Some(k) = whole.class_of(from, lobe.class_label[c]) {
                        lobe.class_mean[c] = whole.class_mean[k];
                    }
                }
            }
        }
    }
}

/// Whether the atlas lists `label` at voxel `o`.
fn allows(f: &Field<'_>, o: usize, label: u16) -> bool {
    f.point[o] != NONE
        && f.listed(f.point[o])
            .any(|e| f.atlas.prior_label[e] == label)
}

/// The first known label of the lobe's atlas at a voxel.
fn sample(f: &Field<'_>, o: usize) -> Option<u16> {
    let p = f.point[o];
    (p != NONE)
        .then(|| {
            f.listed(p)
                .map(|e| f.atlas.prior_label[e])
                .find(|&l| l != 0)
        })
        .flatten()
}

/// The label whose class of the whole atlas a voxel's value fits best, whatever its prior.
fn likeliest(f: &Field<'_>, o: usize) -> Option<u16> {
    let p = f.point[o];
    if p == NONE {
        return None;
    }
    let v = f64::from(f.image[o]);
    let mut best = (f64::NEG_INFINITY, None);
    for e in f.listed(p) {
        let class = f.table.class[e];
        if class != NO_CLASS {
            let log = f.forms[class as usize].log_density(v);
            if log > best.0 {
                best = (log, Some(f.atlas.prior_label[e]));
            }
        }
    }
    best.1
}

/// The sheet of one hemisphere: each column's (x, z) pair of voxels, by the upper one's y.
fn sheet(labels: &[u16], score: &[u8], dims: [usize; 3], white: u16) -> Vec<Option<usize>> {
    let [w, h, d] = dims;
    let mut pairs = vec![None; w * d];
    let sum = |x: usize, y: usize, z: usize| {
        let o = (z * h + y) * w + x;
        u32::from(score[o]) + u32::from(score[o + w])
    };
    let mut seed = (0, [0; 3]);
    for z in 0..d {
        for y in 0..h - 1 {
            for x in 0..w {
                if labels[(z * h + y) * w + x] == white && sum(x, y, z) > seed.0 {
                    seed = (sum(x, y, z), [x, y, z]);
                }
            }
        }
    }
    if seed.0 == 0 {
        return pairs;
    }
    let most = [w - 1, h - 2, d - 1];
    let [x, y, z] = seed.1;
    pairs[z * w + x] = Some(y);
    let mut lo = seed.1.map(|v| v.saturating_sub(1));
    let mut hi = [0, 1, 2].map(|a| (seed.1[a] + 1).min(most[a]));
    loop {
        let mut added = Vec::new();
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                if pairs[z * w + x].is_some() {
                    continue;
                }
                let mut best = (0, 0);
                for y in lo[1]..=hi[1] {
                    let s = sum(x, y, z);
                    if s > best.0 {
                        best = (s, y);
                    }
                }
                if best.0 > 0 {
                    added.push([x, best.1, z]);
                }
            }
        }
        if added.is_empty() {
            return pairs;
        }
        let (from, to) = (lo, hi);
        for q in added {
            pairs[q[2] * w + q[0]] = Some(q[1]);
            for a in 0..3 {
                if q[a] == from[a] {
                    lo[a] = from[a].saturating_sub(1);
                }
                if q[a] == to[a] {
                    hi[a] = (to[a] + 1).min(most[a]);
                }
            }
        }
    }
}

/// The step on both sides of `labels`: how many voxels changed.
pub fn relabel(whole: &Field<'_>, lobe: &Field<'_>, labels: &mut [u16]) -> usize {
    let dims = whole.dims;
    let [w, h, d] = dims;
    if h < 2 {
        return 0;
    }
    let score: Vec<u8> = (0..labels.len())
        .into_par_iter()
        .with_min_len(4096)
        .map(|o| {
            sample(lobe, o).map_or(0, |l| {
                let log = lobe.own(o, l).log.max(-6.0);
                (5100.0 * larmorx_core::math::exp_glibc(log))
                    .min(255.0)
                    .round() as u8
            })
        })
        .collect();
    let before = labels.to_vec();
    for (white, cortex, hippocampus, ventricle) in [(2u16, 3u16, 17u16, 4u16), (41, 42, 53, 43)] {
        let mut pairs = sheet(labels, &score, dims, white);
        let of = |v: &[Option<usize>], x: usize, z: usize| v[z * w + x];
        // gaps of one column
        let open = pairs.clone();
        for z in 0..d {
            for x in 0..w {
                if of(&open, x, z).is_some() {
                    continue;
                }
                let across = (x > 0 && x + 1 < w)
                    .then(|| of(&open, x - 1, z).zip(of(&open, x + 1, z)))
                    .flatten();
                let along = (z > 0 && z + 1 < d)
                    .then(|| of(&open, x, z - 1).zip(of(&open, x, z + 1)))
                    .flatten();
                if let Some((a, b)) = across.or(along) {
                    pairs[z * w + x] = Some(a.midpoint(b));
                }
            }
        }
        let mut mark = vec![0u8; labels.len()];
        let mut found = Vec::new();
        for z in 0..d {
            for x in 0..w {
                let Some(y) = of(&pairs, x, z) else { continue };
                found.push([x, y, z]);
                // (a step to the next slice is filled in this column)
                let next = (z + 1 < d).then(|| of(&pairs, x, z + 1)).flatten();
                let to = next.unwrap_or(y);
                for y in y.min(to + 1)..=(y + 1).max(to) {
                    mark[(z * h + y) * w + x] = SHEET;
                }
            }
        }
        for _ in 0..3 {
            let more: Vec<usize> = (0..mark.len())
                .into_par_iter()
                .with_min_len(4096)
                .filter(|&o| {
                    mark[o] == 0
                        && whole.beside_of(o).0.iter().any(|&q| mark[q] != 0)
                        && matches!(likeliest(whole, o), Some(2 | 41))
                })
                .collect();
            for o in more {
                mark[o] = BESIDE;
            }
        }
        for &[x, y, z] in &found {
            let at = |y: usize| (z * h + y) * w + x;
            for up in y.saturating_sub(REACH)..y {
                let o = at(up);
                if labels[o] == cortex && allows(whole, o, hippocampus) {
                    labels[o] = hippocampus;
                }
            }
            for down in y + 2..(y + 2 + REACH).min(h) {
                let o = at(down);
                if (labels[o] == hippocampus || labels[o] == ventricle) && allows(lobe, o, cortex) {
                    labels[o] = cortex;
                }
            }
        }
        for (o, _) in mark.iter().enumerate().filter(|(_, m)| **m == SHEET) {
            if let Some(l) = sample(lobe, o) {
                labels[o] = l;
            }
        }
    }
    labels.iter().zip(&before).filter(|(a, b)| a != b).count()
}
