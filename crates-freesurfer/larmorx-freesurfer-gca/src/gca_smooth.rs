// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `GCAsmooth(gca, sigma)` (`utils/gca.cpp`, with `gcaBuildNbhdGCAN` and `gcaBuildNbhdGCAP`):
//! `mri_ca_register -gsmooth <sigma>`'s atlas, each node's classes and each prior point's label
//! priors replaced by Gaussian-weighted averages over a neighbourhood of `sigma` millimetres
//! (track A's relay 72).
//!
//! The new atlas is `GCAcopy`'s: a fresh atlas (`GCAalloc` with the source's spacings, its node
//! grid's extent `node_width * node_spacing` as the width, its flags) with the source's type,
//! voxel sizes, total training, direction cosines and acquisition parameters, and no colour
//! table. Each node of the source's node grid gets the classes of its neighbourhood
//! (`gcaBuildNbhdGCAN`): the labels with a trained class (`ntraining > 0`) in a window of
//! `1 + 2 ceil(3 sigma / node_spacing)` nodes, ascending, each class's means and covariances the
//! average of the window's classes of that label weighted by `exp(-d^2 / (2 s^2)) / W`
//! (`s = sigma / node_spacing` in `float`, `d` the offset in nodes, `W` the sum of the weights
//! that are not `FZERO`) times their training counts, its neighbour labels the union of theirs
//! with priors summed with the same weights and normalised; then every class's first covariance
//! is set to 25 (`GCAsmooth`). A node whose window has no trained class gets one class of label 0
//! (covariance 25). Each prior point gets its window's labels that the new atlas's node at the
//! point itself has a class for (`gcaBuildNbhdGCAP`, `s = sigma / prior_spacing`), their priors
//! summed with the weights and normalised to sum to 1, its training the weighted sum (an
//! untrained point weighs 1) rounded, at least 1; a point left without labels gets label 0 with
//! prior 1.
//!
//! FreeSurfer's neighbour-label table is a function static (`nbr_labels`, cleared only where it
//! was read); every entry a node sets is read and cleared within the same node, so each node's
//! sets here are its own (the same lists). Labels above the atlas's largest prior label
//! (`GCAmaxLabel`, a static of each builder, the first atlas's) are dropped, as FreeSurfer's
//! loops up to it drop them. The windows are walked only where they meet the grids (FreeSurfer
//! walks the whole window and skips the points outside, the same sums in the same order).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use larmorx_core::defects::{FS_1350, FS_2190};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOMEMORY, Fatal};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;

use crate::flash::gca_copy_dc_to_gca;
use crate::gca::{
    GCA_NO_MRF, GIBBS_NEIGHBORS, Gc1d, Gca, GcaNode, GcaPrior, Nbrs, gca_alloc_max,
    gca_prior_to_node,
};
use crate::histoscale::gca_check;

/// `GCA_NO_GCS` (`gca.h`): `GCAalloc` gives the nodes and prior points no room.
pub const GCA_NO_GCS: i32 = 0x0010;
/// `DEFAULT_MAX_LABELS_PER_GCAN` (`gca.cpp`): `GCAalloc`'s room per node and prior point.
const DEFAULT_MAX_LABELS_PER_GCAN: i32 = 4;
/// `MAX_LABELS_PER_GCAN` (`gca.cpp`).
const MAX_LABELS_PER_GCAN: usize = 50;
/// x86-64's status of a crash (signal 11).
const SEGFAULT: i32 = 139;

/// A grid's flat index of `(x, y, z)` (x-major), `None` outside it.
fn grid_index(dims: [i32; 3], x: i32, y: i32, z: i32) -> Option<usize> {
    if x < 0 || y < 0 || z < 0 || x >= dims[0] || y >= dims[1] || z >= dims[2] {
        return None;
    }
    Some(((x as usize * dims[1] as usize) + y as usize) * dims[2] as usize + z as usize)
}

/// `FZERO(x)`: `fabs(x) < FLT_EPSILON`.
fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// `GCAmaxLabel(gca)`: the largest label of the prior points.
pub fn gca_max_label(gca: &Gca) -> i32 {
    let mut max_label = 0;
    for p in &gca.priors {
        let nl = (p.nlabels.max(0) as usize).min(p.labels.len());
        for &l in &p.labels[..nl] {
            max_label = max_label.max(i32::from(l));
        }
    }
    max_label
}

/// A window's geometry: the half width and `2 s^2` of `sigma` in a grid of spacing `spacing`
/// (`sigma /= spacing; wsize = 1 + 2 * (int)ceil(3 * sigma); whalf = ceil((float)(wsize - 1) /
/// 2.0)`, `two_sigma_sq = 2 * sigma * sigma` in `float`). Returns `(whalf, two_sigma_sq, wsize,
/// sigma)`.
fn window(g: &mut Globals, sigma: f32, spacing: f32, what: &str) -> (i32, f64, i32, f32) {
    let s = sse::div(sigma, spacing);
    let wsize = 1i32.wrapping_add(2i32.wrapping_mul(float_to_int(
        g,
        f64::from(sse::mul(3.0, s)).ceil(),
        what,
    )));
    let half = sse::div64(f64::from(wsize.wrapping_sub(1) as f32), 2.0).ceil();
    let whalf = float_to_int(g, half, what);
    let two_sigma_sq = f64::from(sse::mul(sse::mul(2.0, s), s));
    (whalf, two_sigma_sq, wsize, s)
}

/// The offsets `-whalf..=whalf` that keep `c + offset` within `0..n` (the others are skipped).
fn offsets(c: i32, whalf: i32, n: i32) -> std::ops::RangeInclusive<i64> {
    let lo = (-i64::from(whalf)).max(-i64::from(c));
    let hi = i64::from(whalf).min(i64::from(n) - 1 - i64::from(c));
    lo..=hi
}

/// The window's points within the grid `dims` around `c`, in FreeSurfer's order, with their
/// squared distance in grid steps (`xi * xi + yi * yi + zi * zi`, an `int`).
fn points(c: [i32; 3], whalf: i32, dims: [i32; 3]) -> Vec<([i32; 3], f64)> {
    let mut v = Vec::new();
    for xi in offsets(c[0], whalf, dims[0]) {
        for yi in offsets(c[1], whalf, dims[1]) {
            for zi in offsets(c[2], whalf, dims[2]) {
                let dsq = (xi * xi + yi * yi + zi * zi) as i32;
                v.push((
                    [c[0] + xi as i32, c[1] + yi as i32, c[2] + zi as i32],
                    f64::from(dsq),
                ));
            }
        }
    }
    v
}

/// The weights of a window's points: `exp(-dsq / two_sigma_sq)` summed over those that are not
/// `FZERO` (`total_wt`), then each point's `exp(-dsq / two_sigma_sq) / total_wt`, `None` where
/// `FZERO`.
fn weights(libm: &Libm, pts: &[([i32; 3], f64)], two_sigma_sq: f64) -> Vec<Option<f64>> {
    let mut total_wt = 0.0f64;
    for &(_, dsq) in pts {
        let wt = libm.exp(sse::div64(-dsq, two_sigma_sq));
        if fzero(wt) {
            continue;
        }
        total_wt = sse::add64(total_wt, wt);
    }
    pts.iter()
        .map(|&(_, dsq)| {
            let wt = sse::div64(libm.exp(sse::div64(-dsq, two_sigma_sq)), total_wt);
            (!fzero(wt)).then_some(wt)
        })
        .collect()
}

/// A class of `alloc_gcs(1, flags, ninputs)`: zero means and covariances, no neighbour labels
/// (an empty neighbour list unless `GCA_NO_MRF`).
fn empty_gc(flags: i32, ninputs: usize) -> Gc1d {
    Gc1d {
        means: vec![0.0; ninputs].into_boxed_slice(),
        covars: vec![0.0; ninputs * (ninputs + 1) / 2].into_boxed_slice(),
        nbrs: (flags & GCA_NO_MRF == 0).then(|| Box::new(Nbrs::default())),
        ..Gc1d::default()
    }
}

/// `gcaBuildNbhdGCAN(gca, x, y, z, sigma)`: the node's neighbourhood classes (see the module's
/// documentation): `(labels, classes, total_training)`.
fn build_nbhd_gcan(
    g: &mut Globals,
    err: &mut dyn Write,
    libm: &Libm,
    gca: &Gca,
    c: [i32; 3],
    sigma: f32,
    max_label: i32,
) -> Result<(Vec<u16>, Vec<Gc1d>, i32), Fatal> {
    // `int wsize = (int)nint(3 * 2 * sigma) + 1;`, replaced below: only its conversion is seen
    let _ = nint(g, f64::from(sse::mul(6.0, sigma)));
    let (whalf, two_sigma_sq, wsize, s) = window(g, sigma, gca.node_spacing, "gcaBuildNbhdGCAN");
    let ni = gca.ninputs.max(0) as usize;
    let mrf = gca.flags & GCA_NO_MRF == 0;
    let dims = [gca.node_width, gca.node_height, gca.node_depth];
    let pts = points(c, whalf, dims);
    let wts = weights(libm, &pts, two_sigma_sq);
    // the labels with a trained class, and their neighbour labels
    let mut counts: BTreeMap<u16, u32> = BTreeMap::new();
    let mut nbr: BTreeMap<(usize, u16), BTreeSet<u16>> = BTreeMap::new();
    for (&(p, _), wt) in pts.iter().zip(&wts) {
        if wt.is_none() {
            continue;
        }
        let gcan = gca.node(p[0], p[1], p[2]);
        let nl = (gcan.nlabels.max(0) as usize)
            .min(gcan.labels.len())
            .min(gcan.gcs.len());
        for n in 0..nl {
            let gc = &gcan.gcs[n];
            if gc.ntraining <= 0 {
                continue;
            }
            let label = gcan.labels[n];
            *counts.entry(label).or_insert(0) += 1;
            if mrf && let Some(nb) = &gc.nbrs {
                for i in 0..GIBBS_NEIGHBORS {
                    let set = nbr.entry((i, label)).or_default();
                    set.extend(nb.of(i).0.iter().copied());
                }
            }
        }
    }
    let labels: Vec<u16> = counts
        .keys()
        .copied()
        .filter(|&l| i32::from(l) <= max_label)
        .collect();
    if labels.len() > MAX_LABELS_PER_GCAN {
        log::error_exit(
            g,
            err,
            ERROR_NOMEMORY,
            &format!(
                "gcaBuildNbhdGCAN({}, {}, {}, {wsize}, {:.3}): too many nbrs {} > {MAX_LABELS_PER_GCAN}",
                c[0],
                c[1],
                c[2],
                f64::from(s),
                labels.len()
            ),
        )?;
    }
    let mut gcs: Vec<Gc1d> = labels
        .iter()
        .map(|&l| {
            let mut gc = empty_gc(gca.flags, ni);
            if let Some(nb) = gc.nbrs.as_mut() {
                let mut all = Vec::new();
                for i in 0..GIBBS_NEIGHBORS {
                    let list: Vec<u16> = nbr
                        .get(&(i, l))
                        .map(|s| {
                            s.iter()
                                .copied()
                                .filter(|&m| i32::from(m) <= max_label)
                                .collect()
                        })
                        .unwrap_or_default();
                    nb.nlabels[i] = list.len() as i16;
                    all.extend(list);
                }
                nb.label_priors = vec![0.0; all.len()].into_boxed_slice();
                nb.labels = all.into_boxed_slice();
            }
            gc
        })
        .collect();
    // the statistics over the window
    let mut gc_training = vec![0.0f64; labels.len()];
    let mut total_training = 0.0f64;
    for (&(p, _), wt) in pts.iter().zip(&wts) {
        let Some(wt) = *wt else {
            continue;
        };
        let gcan = gca.node(p[0], p[1], p[2]);
        total_training = sse::add64(
            total_training,
            sse::mul64(wt, f64::from(gcan.total_training)),
        );
        let nl = (gcan.nlabels.max(0) as usize)
            .min(gcan.labels.len())
            .min(gcan.gcs.len());
        for n in 0..nl {
            let Some(n2) = labels.iter().position(|&l| l == gcan.labels[n]) else {
                continue;
            };
            let gc = &gcan.gcs[n];
            let tot = &mut gcs[n2];
            let nt = gc.ntraining as f32;
            let mut v = 0;
            for r in 0..ni {
                let add = sse::mul64(f64::from(sse::mul(gc.means[r], nt)), wt);
                tot.means[r] = sse::add64(f64::from(tot.means[r]), add) as f32;
                for _c in r..ni {
                    let add = sse::mul64(f64::from(sse::mul(gc.covars[v], nt)), wt);
                    tot.covars[v] = sse::add64(f64::from(tot.covars[v]), add) as f32;
                    v += 1;
                }
            }
            gc_training[n2] = sse::add64(gc_training[n2], sse::mul64(wt, f64::from(gc.ntraining)));
            if let (Some(src), Some(dst)) = (gc.nbrs.as_deref(), tot.nbrs.as_deref_mut()) {
                for i in 0..GIBBS_NEIGHBORS {
                    let (sl, sp) = src.of(i);
                    let start: usize = dst.nlabels[..i].iter().map(|&k| k as usize).sum();
                    let len = dst.nlabels[i] as usize;
                    for (m, &lp) in sl.iter().zip(sp) {
                        if let Some(n4) = dst.labels[start..start + len].iter().position(|x| x == m)
                        {
                            let k = start + n4;
                            dst.label_priors[k] = sse::add64(
                                f64::from(dst.label_priors[k]),
                                sse::mul64(wt, f64::from(lp)),
                            ) as f32;
                        }
                    }
                }
            }
        }
    }
    let total_training = nint(g, total_training);
    for (n, tot) in gcs.iter_mut().enumerate() {
        tot.ntraining = nint(g, gc_training[n]).max(1);
        let mut v = 0;
        for r in 0..ni {
            tot.means[r] = sse::div64(f64::from(tot.means[r]), gc_training[n]) as f32;
            for _c in r..ni {
                tot.covars[v] = sse::div64(f64::from(tot.covars[v]), gc_training[n]) as f32;
                v += 1;
            }
        }
        if let Some(nb) = tot.nbrs.as_deref_mut() {
            let mut start = 0usize;
            for i in 0..GIBBS_NEIGHBORS {
                let len = nb.nlabels[i] as usize;
                let mut norm = 0.0f64;
                for k in start..start + len {
                    norm = sse::add64(norm, f64::from(nb.label_priors[k]));
                }
                for k in start..start + len {
                    nb.label_priors[k] = sse::div64(f64::from(nb.label_priors[k]), norm) as f32;
                }
                start += len;
            }
        }
    }
    Ok((labels, gcs, total_training))
}

/// `gcaBuildNbhdGCAP(gca, x, y, z, sigma, gca_smooth)`: the prior point's neighbourhood labels
/// and priors (see the module's documentation): `(labels, priors, total_training)`.
fn build_nbhd_gcap(
    g: &mut Globals,
    libm: &Libm,
    gca: &Gca,
    c: [i32; 3],
    sigma: f32,
    smooth: &Gca,
    max_label: i32,
) -> (Vec<u16>, Vec<f32>, i32) {
    let (whalf, two_sigma_sq, _, _) = window(g, sigma, gca.prior_spacing, "gcaBuildNbhdGCAP");
    let dims = [gca.prior_width, gca.prior_height, gca.prior_depth];
    let pts = points(c, whalf, dims);
    let wts = weights(libm, &pts, two_sigma_sq);
    // the point's own node in the new atlas: the labels it has a class for
    let [xn, yn, zn] = gca_prior_to_node(g, gca, c);
    let ratio = sse::div(gca.node_spacing, smooth.node_spacing);
    let to2 = |g: &mut Globals, v: i32| {
        float_to_int(g, f64::from(sse::mul(v as f32, ratio)), "gcaBuildNbhdGCAP")
    };
    let n2 = [to2(g, xn), to2(g, yn), to2(g, zn)];
    let node2 = smooth.node(n2[0], n2[1], n2[2]);
    let nl2 = (node2.nlabels.max(0) as usize).min(node2.labels.len());
    let kept = |l: u16| node2.labels[..nl2].contains(&l);
    let mut counts: BTreeMap<u16, u32> = BTreeMap::new();
    for (&(p, _), wt) in pts.iter().zip(&wts) {
        if wt.is_none() {
            continue;
        }
        let Some(gcap) = gca.prior(p[0], p[1], p[2]) else {
            continue;
        };
        let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
        for &l in &gcap.labels[..nl] {
            if kept(l) {
                *counts.entry(l).or_insert(0) += 1;
            }
        }
    }
    let labels: Vec<u16> = counts
        .keys()
        .copied()
        .filter(|&l| i32::from(l) <= max_label)
        .collect();
    let mut priors = vec![0.0f32; labels.len()];
    let mut total_training = 0.0f64;
    for (&(p, _), wt) in pts.iter().zip(&wts) {
        let Some(wt) = *wt else {
            continue;
        };
        let Some(gcap) = gca.prior(p[0], p[1], p[2]) else {
            continue;
        };
        let nl = (gcap.nlabels.max(0) as usize)
            .min(gcap.labels.len())
            .min(gcap.priors.len());
        for n in 0..nl {
            let l = gcap.labels[n];
            if !kept(l) {
                continue;
            }
            let Some(k) = labels.iter().position(|&x| x == l) else {
                continue;
            };
            priors[k] = sse::add64(
                f64::from(priors[k]),
                sse::mul64(wt, f64::from(gcap.priors[n])),
            ) as f32;
        }
        total_training = sse::add64(
            total_training,
            if gcap.total_training == 0 {
                wt
            } else {
                sse::mul64(wt, f64::from(gcap.total_training))
            },
        );
    }
    let _ = nint(g, total_training);
    let total_training = nint(g, total_training).max(1);
    let mut norm = 0.0f64;
    for &p in &priors {
        norm = sse::add64(norm, f64::from(p));
    }
    for p in priors.iter_mut() {
        *p = sse::div64(f64::from(*p), norm) as f32;
    }
    (labels, priors, total_training)
}

/// `GCAsmooth(gca, sigma)`: the smoothed atlas (see the module's documentation). FreeSurfer's new
/// prior points have no room when the atlas has `GCA_NO_GCS`; a point left without labels is
/// then written through a null pointer (FS-1350: a crash, status 139, in `reproduce`; by default
/// label 0 with prior 1, as every other such point, with a notice).
pub fn gca_smooth(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
    sigma: f64,
) -> Result<Gca, Fatal> {
    let sigma = sigma as f32;
    let libm = g.libm_quiet();
    // GCAcopy: GCAalloc with the source's spacings, flags and node grid's extent
    let ext = |g: &mut Globals, n: i32| {
        float_to_int(
            g,
            f64::from(sse::mul(n as f32, gca.node_spacing)),
            "GCAcopy",
        )
    };
    let whd = [
        ext(g, gca.node_width),
        ext(g, gca.node_height),
        ext(g, gca.node_depth),
    ];
    let max_labels = if gca.flags & GCA_NO_GCS != 0 {
        0
    } else {
        DEFAULT_MAX_LABELS_PER_GCAN
    };
    let mut s = gca_alloc_max(
        g,
        out,
        err,
        gca.ninputs,
        gca.prior_spacing,
        gca.node_spacing,
        whd,
        max_labels,
        gca.flags,
        None,
    )?;
    let nn = (s.node_width.max(0) as usize)
        * (s.node_height.max(0) as usize)
        * (s.node_depth.max(0) as usize);
    let np = (s.prior_width.max(0) as usize)
        * (s.prior_height.max(0) as usize)
        * (s.prior_depth.max(0) as usize);
    s.nodes = (0..nn)
        .map(|_| GcaNode {
            max_labels,
            ..GcaNode::default()
        })
        .collect();
    s.priors = (0..np)
        .map(|_| GcaPrior {
            max_labels: max_labels as i16,
            ..GcaPrior::default()
        })
        .collect();
    s.ninputs = gca.ninputs;
    s.gtype = gca.gtype;
    s.xsize = gca.xsize;
    s.ysize = gca.ysize;
    s.zsize = gca.zsize;
    s.total_training = gca.total_training;
    gca_copy_dc_to_gca(g, out, err, gca, &mut s)?;
    s.trs.clone_from(&gca.trs);
    s.fas.clone_from(&gca.fas);
    s.tes.clone_from(&gca.tes);
    let max_label = gca_max_label(gca);
    let ni = gca.ninputs.max(0) as usize;
    // the nodes
    for xn in 0..gca.node_width {
        for yn in 0..gca.node_height {
            for zn in 0..gca.node_depth {
                let (mut labels, mut gcs, total_training) =
                    build_nbhd_gcan(g, err, &libm, gca, [xn, yn, zn], sigma, max_label)?;
                if labels.is_empty() {
                    labels.push(0);
                    let mut gc = empty_gc(gca.flags, ni);
                    if let Some(c) = gc.covars.first_mut() {
                        *c = 25.0;
                    }
                    gcs.push(gc);
                }
                for gc in gcs.iter_mut() {
                    // copy_gcs keeps means, covariances, training and neighbours; the rest of
                    // alloc_gcs's class stays zero
                    gc.n_just_priors = 0;
                    gc.regularized = 0;
                    if let Some(c) = gc.covars.first_mut() {
                        *c = 25.0;
                    }
                }
                let Some(i) = grid_index([s.node_width, s.node_height, s.node_depth], xn, yn, zn)
                else {
                    continue;
                };
                let node = &mut s.nodes[i];
                node.nlabels = labels.len() as i32;
                node.labels = labels.into_boxed_slice();
                node.gcs = gcs.into_boxed_slice();
                node.total_training = total_training;
            }
        }
    }
    // the prior points
    for xp in 0..gca.prior_width {
        for yp in 0..gca.prior_height {
            for zp in 0..gca.prior_depth {
                let (mut labels, mut priors, total_training) =
                    build_nbhd_gcap(g, &libm, gca, [xp, yp, zp], sigma, &s, max_label);
                let Some(i) =
                    grid_index([s.prior_width, s.prior_height, s.prior_depth], xp, yp, zp)
                else {
                    continue;
                };
                if labels.is_empty() {
                    if s.priors[i].max_labels == 0 {
                        g.notices.add(
                            &FS_1350,
                            format!("GCAsmooth: prior point ({xp}, {yp}, {zp}) of an atlas with GCA_NO_GCS left without labels: FreeSurfer writes label 0 through a null pointer"),
                        );
                        if g.notices.reproduce() {
                            return Err(Fatal::Exit(SEGFAULT));
                        }
                    }
                    labels.push(0);
                    priors.push(1.0);
                }
                let p = &mut s.priors[i];
                p.nlabels = labels.len() as i16;
                p.labels = labels.into_boxed_slice();
                p.priors = priors.into_boxed_slice();
                // (GCAsmooth forgets the point's training count: GCAalloc's 0 stays)
                g.notices.add(
                    &FS_2190,
                    "the smoothed atlas's training counts of the prior points",
                );
                if g.notices.fix() {
                    p.total_training = total_training;
                }
            }
        }
    }
    gca_check(g, err, &s);
    Ok(s)
}
