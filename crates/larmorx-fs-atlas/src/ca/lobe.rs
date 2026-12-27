// SPDX-License-Identifier: Apache-2.0
//! `-tl`: the thin white matter of the temporal lobe, found with an atlas of its own (`specs/mri_ca_label.md` §5.5).
//!
//! FreeSurfer's program always crashes in this step (FS-1440), so nothing can be compared with it: this is the method its
//! text describes. Each side has marks of its own.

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
                        let (n, of) = (lobe.ninputs, whole.ninputs);
                        for i in 0..n.min(of) {
                            lobe.class_mean[c * n + i] = whole.class_mean[k * of + i];
                        }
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
    let mut best = (f64::NEG_INFINITY, None);
    for e in f.listed(p) {
        let class = f.table.class[e];
        if class != NO_CLASS {
            let log = f.log_density(class as usize, o);
            if log > best.0 {
                best = (log, Some(f.atlas.prior_label[e]));
            }
        }
    }
    best.1
}

/// The sheet of one hemisphere: each column's (x, z) pair of voxels, by the upper one's y. `labels`: each voxel's of the
/// lobe's own atlas.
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

/// Every voxel of a volume in order (x, z, y), each looked at in place: how many `change` marked.
fn sweep(
    mark: &mut [u8],
    dims: [usize; 3],
    value: u8,
    change: impl Fn(&[u8], [usize; 3], usize) -> bool,
) -> usize {
    let [w, h, d] = dims;
    let mut n = 0;
    for x in 0..w {
        for z in 0..d {
            for y in 0..h {
                let o = (z * h + y) * w + x;
                if mark[o] == 0 && change(mark, [x, y, z], o) {
                    mark[o] = value;
                    n += 1;
                }
            }
        }
    }
    n
}

/// One hemisphere's sheet with its holes and steps closed.
fn closed(pairs: &[Option<usize>], dims: [usize; 3]) -> Vec<u8> {
    let [w, h, d] = dims;
    let wh = w * h;
    let mut mark = vec![0u8; wh * d];
    for (column, y) in pairs.iter().enumerate() {
        if let Some(y) = y {
            let o = (column / w * h + y) * w + column % w;
            (mark[o], mark[o + w]) = (SHEET, SHEET);
        }
    }
    let hole = |m: &[u8], [x, _, z]: [usize; 3], o: usize| {
        (x > 0 && x + 1 < w && m[o - 1] != 0 && m[o + 1] != 0)
            || (z > 0 && z + 1 < d && m[o - wh] != 0 && m[o + wh] != 0)
    };
    while sweep(&mut mark, dims, SHEET, hole) > 0 {}
    let step = |m: &[u8], [_, y, z]: [usize; 3], o: usize| {
        if y == 0 || y + 1 == h {
            return false;
        }
        // (one of the slices beside this one, at the height of `q`)
        let aside = |q: usize| (z + 1 < d && m[q + wh] != 0) || (z > 0 && m[q - wh] != 0);
        (m[o + w] != 0 && aside(o - w)) || (m[o - w] != 0 && aside(o + w))
    };
    while sweep(&mut mark, dims, SHEET, step) > 0 {}
    mark
}

/// The step on both sides of `labels`: how many voxels changed.
pub fn relabel(whole: &Field<'_>, lobe: &Field<'_>, labels: &mut [u16]) -> usize {
    let dims = whole.dims;
    let [w, h, d] = dims;
    if h < 2 {
        return 0;
    }
    let (own, score): (Vec<u16>, Vec<u8>) = (0..labels.len())
        .into_par_iter()
        .with_min_len(4096)
        .map(|o| {
            sample(lobe, o).map_or((0, 0), |l| {
                let log = lobe.own(o, l).log.max(-6.0);
                let score = (5100.0 * larmorx_core::math::exp_glibc(log)).min(255.0);
                (l, score.round() as u8)
            })
        })
        .unzip();
    let before = labels.to_vec();
    for (white, cortex, hippocampus, ventricle) in [(2u16, 3u16, 17u16, 4u16), (41, 42, 53, 43)] {
        let mut mark = closed(&sheet(&own, &score, dims, white), dims);
        for _ in 0..3 {
            let near = |m: &[u8], _: [usize; 3], o: usize| {
                whole.beside_of(o).0.iter().any(|&q| m[q] != 0)
                    && matches!(likeliest(whole, o), Some(2 | 41))
            };
            sweep(&mut mark, dims, BESIDE, near);
        }
        for x in 0..w {
            for z in 0..d {
                let at = |y: usize| (z * h + y) * w + x;
                for y in (0..h).filter(|&y| mark[at(y)] == SHEET) {
                    for o in (y.saturating_sub(REACH)..y).map(at) {
                        if labels[o] == cortex && allows(whole, o, hippocampus) {
                            labels[o] = hippocampus;
                        }
                    }
                    for o in (y + 1..(y + 1 + REACH).min(h)).map(at) {
                        let inner = labels[o] == hippocampus || labels[o] == ventricle;
                        if inner && allows(lobe, o, cortex) {
                            labels[o] = cortex;
                        }
                    }
                }
            }
        }
        for (o, _) in mark.iter().enumerate().filter(|(_, m)| **m != 0) {
            if own[o] != 0 {
                labels[o] = own[o];
            }
        }
    }
    labels.iter().zip(&before).filter(|(a, b)| a != b).count()
}
