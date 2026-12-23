// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas's means renormalized to an image by each label's histogram peak (track A's relay 73,
//! for `mri_ca_register -renorm_map` and `-cross-sequence`): FreeSurfer 8.2.0's
//! `GCAmapRenormalize(gca, mri, transform)` (`utils/gca.cpp` 17323-17667) with
//! `GCAlabelCovariance` (14369-14412) for the one entry it reads.
//!
//! For each input frame: the frame's value range; for each label (from 0 up), its mode over the
//! atlas (`GCAlabelMode`) and its prior-weighted covariance; a label without a class of nonzero
//! node prior is skipped (its scale 1), the unknown labels and the inferior lateral ventricles
//! too (after the mode line `<name> (<l>): mode = <mode> +- <4 sd>`); otherwise every prior point
//! whose prior of the label is at least 0.5, mapped into the image (the voxel-to-voxel transform's
//! prior-to-source matrix, each coordinate `nint`-ed), adds its prior to the bin of the voxel's
//! value (256 bins of width `(max - min) / 255`, at least 1 for bytes and shorts; zero voxels
//! skipped); a label with at most 50 such points is skipped; the histogram's holes are filled,
//! a copy smoothed (sigma 1 bin), the label's scale is the smoothed histogram's highest peak over
//! its mode, then the peak near the mode (`HISTOfindCurrentPeak`, a window of 11 bins, 20 %)
//! over its mode, rejected (1) for a second peak of at least 90 % of it within 5 bins when the
//! label has fewer than 200 points and the peak fewer than 5 counts, and for a scale outside
//! `[0.5, 1.5]` (the lateral ventricles excepted). The loop stops after the first label above 100
//! that reaches its end. The inferior lateral ventricles then take `0.25 + 0.75` times their
//! lateral ventricle's scale, and every node's class means are scaled by their labels' scales,
//! the order of the means at each node kept as `GCAapplyRenormalization` keeps it (the pair that
//! swapped moved toward each other by their priors' shares, at least 1, at most ten repairs).
//!
//! FS-1352 (class a): FreeSurfer's label loop runs `l` up to `MAX_CMA_LABELS` inclusive and writes
//! `label_scales[l]` first: the last iteration writes one past the array, and GCC 8.4 (the
//! official build, `-O3`) drops the loop's end test altogether, so the loop ends only through the
//! break after a label above 100; an atlas with no such label (every recon-all atlas: its labels
//! end at 85) runs the loop past the array and the stack until the program crashes (signal 11,
//! seen on the small renormalization atlas and on the recon-all atlas). Corrected (rule A): the
//! loop ends after the last label (`MAX_CMA_LABELS - 1`), with a notice; `reproduce`: the crash
//! (standard output cut as stdio's buffer cuts it), after the lines of every label.
//!
//! FS-1353 (class a): the scale of a label that the loop does not reach (above the label that
//! ended it, in the first frame) and the mode of a label without covariance (printed for the
//! inferior lateral ventricles) are memory FreeSurfer never wrote; here a scale never written is
//! 1 (no renormalization, the loop's own mark for an unusable label) and such a mode is the
//! label's mode over the atlas, both with a notice (`reproduce` too: memory contents).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1352, FS_1353, FS_1357};
use larmorx_freesurfer_core::diag::DIAG_WRITE;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    histo_alloc, histo_clear_in_place, histo_copy, histo_fill_holes, histo_find_current_peak,
    histo_find_highest_peak_in_region, histo_find_next_peak, histo_find_previous_peak, histo_plot,
    histo_smooth,
};
use larmorx_freesurfer_core::log::{ERROR_BADPARM, Fatal, NO_ERROR, error_exit};
use larmorx_freesurfer_core::matrix::rows4x4;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::lta::LINEAR_VOX_TO_VOX;
use larmorx_freesurfer_mri::mri::{MRI_SHORT, MRI_UCHAR, Mri};
use larmorx_freesurfer_volume::arith::mri_val_range_frame;
use larmorx_freesurfer_volume::cma::{
    Left_Inf_Lat_Vent, Left_Lateral_Ventricle, MAX_CMA_LABELS, Right_Inf_Lat_Vent,
    Right_Lateral_Ventricle, is_inf_lat_vent, is_lat_vent, is_unknown,
};
use larmorx_freesurfer_volume::sample::sample_volume_frame;

use crate::edit::gca_label_mode;
use crate::gca::{Gca, gca_node_to_prior, get_prior};
use crate::gcam::cma_label_to_name;
use crate::p2s::PriorToSource;
use crate::samples::{get_node_prior, prior_to_source_matrix, prior_to_template_matrix};
use crate::transform::Transform;

/// A crash's status (SIGSEGV).
const SEGFAULT: i32 = 139;
/// `pthresh`: the smallest prior of the label a prior point must have to be counted.
const PTHRESH: f32 = 0.5;
/// `HISTOfindCurrentPeak`'s window (`WSIZE`) and the half window of the other peaks (`WHALF`).
const WSIZE: i32 = 11;
const WHALF: i32 = (WSIZE - 1) / 2;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}

/// The `(r, r)` entry of `GCAlabelCovariance(gca, label, NULL)`: over the nodes (`z` outermost,
/// then `y`, then `x`), each class of `label` with a nonzero node prior adds its covariance entry
/// times the prior (`float`), the priors summed in `double` (`wt`); the sum times `(float)(1 /
/// wt)` (`wt` 1 when `FZERO`). `None` when no class counted (FreeSurfer's `NULL`).
pub fn gca_label_covariance_entry(g: &mut Globals, gca: &Gca, label: i32, r: usize) -> Option<f32> {
    let n = gca.ninputs.max(0) as usize;
    // the upper triangle row by row: the diagonal entry of row r
    let idx = r * n - r * r.saturating_sub(1) / 2;
    let mut total: Option<f32> = None;
    let mut wt = 0.0f64;
    for zn in 0..gca.node_depth {
        for yn in 0..gca.node_height {
            for xn in 0..gca.node_width {
                let gcan = gca.node(xn, yn, zn);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for k in 0..nl {
                    if i32::from(gcan.labels[k]) != label {
                        continue;
                    }
                    let prior = get_node_prior(g, gca, label, xn, yn, zn);
                    if prior != 0.0 {
                        wt = sse::add64(wt, f64::from(prior));
                        let c = gcan.gcs[k].covars.get(idx).copied().unwrap_or(0.0);
                        let v = sse::mul(c, prior);
                        total = Some(match total {
                            None => v,
                            Some(t) => sse::add(v, t),
                        });
                    }
                }
            }
        }
    }
    let t = total?;
    if fzero(wt) {
        wt = 1.0;
    }
    Some(sse::mul(t, sse::div64(1.0, wt) as f32))
}

/// The labels some node has a class of: the only ones `GCAlabelCovariance` can give a matrix
/// for (every other label's iteration ends at its `NULL` with scale 1 and nothing printed).
fn node_labels(gca: &Gca) -> Vec<bool> {
    let mut seen = vec![false; 65536];
    for node in &gca.nodes {
        let nl = (node.nlabels.max(0) as usize).min(node.labels.len());
        for &l in &node.labels[..nl] {
            seen[usize::from(l)] = true;
        }
    }
    seen
}

/// `GCAgetPriorToSourceVoxelMatrix(gca, mri, transform)`'s rows for a voxel-to-voxel transform
/// whose inverse was computed (`TransformInvert` in the program's `main`); another type is not
/// ported here.
pub fn prior_to_source_rows(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
    transform: &Transform,
    what: &str,
) -> Result<[[f32; 4]; 4], Fatal> {
    if transform.ttype != LINEAR_VOX_TO_VOX {
        let msg = format!(
            "{what}: a transform of type {} is not ported yet (larmorx)",
            transform.ttype
        );
        error_exit(g, err, ERROR_BADPARM, &msg)?;
    }
    let p2t = prior_to_template_matrix(g, out, err, gca)?;
    let inv = transform.lta().inv_xforms[0]
        .m_l
        .clone()
        .expect("an inverted voxel-to-voxel transform");
    let m = prior_to_source_matrix(g, out, err, &inv, &p2t)?;
    Ok(rows4x4(&m).expect("a 4 x 4 real matrix"))
}

/// `LABEL_PROB` ranked by `compare_sort_probabilities` (the smaller `float` first; glibc's merge
/// sort keeps equal ones in order, as a stable sort does).
#[derive(Clone, Copy)]
struct Rank {
    label: i32,
    prob: f32,
    index: usize,
}

fn sort_ranks(r: &mut [Rank]) {
    r.sort_by(|a, b| {
        if a.prob > b.prob {
            std::cmp::Ordering::Greater
        } else if a.prob < b.prob {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    });
}

/// `GCAmapRenormalize(gca, mri, transform)` (see the module) with the transform's prior-to-source
/// map (`pts`: a voxel-to-voxel transform's rows, or a morph); `dir`: the folder the diagnostic label's plots go to (`-V <label>`: `h.plt` and
/// `hs.plt` of that label's histogram and its smoothed copy).
#[allow(clippy::too_many_arguments)]
pub fn gca_map_renormalize(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&Path>,
    gca: &mut Gca,
    mri: &Mri,
    pts: &PriorToSource,
) -> Result<(), Fatal> {
    let n = MAX_CMA_LABELS as usize;
    // FreeSurfer's arrays persist across the frames; `None`: never written (FS-1353)
    let mut label_scales: Vec<Option<f32>> = vec![None; n];
    let mut label_modes: Vec<Option<f32>> = vec![None; n];
    let present = node_labels(gca);
    let ninputs = gca.ninputs.max(1) as usize;
    for frame in 0..mri.nframes.max(0) {
        let fr = frame as usize;
        let _ = writeln!(out, "renormalizing input #{frame}");
        let (fmin, fmax) = match mri_val_range_frame(g, err, mri, frame)? {
            (_, Some(r)) => r,
            (_, None) => (0.0, 0.0),
        };
        let nbins = 256;
        let mut h = histo_alloc(g, err, nbins)?;
        let mut hs = match histo_copy(g, &h, None) {
            Ret::New(c) => c,
            _ => unreachable!("HISTOcopy without an output makes one"),
        };
        let mut ended = false;
        for l in 0..MAX_CMA_LABELS {
            let lu = l as usize;
            label_scales[lu] = Some(1.0);
            if !present[lu] {
                // GCAlabelCovariance's NULL: no class of the label anywhere
                continue;
            }
            let modes = gca_label_mode(g, gca, l);
            let mode = modes.get(fr).copied().unwrap_or(0.0);
            let Some(var) = gca_label_covariance_entry(g, gca, l, fr.min(ninputs - 1)) else {
                continue;
            };
            let std = sse::mul(4.0, sse::sqrt(var));
            label_modes[lu] = Some(mode);
            if is_unknown(l) || is_inf_lat_vent(l) {
                continue;
            }
            let _ = writeln!(
                out,
                "{} ({l}): mode = {} +- {}",
                cma_label_to_name(l),
                cf("%2.2f", f64::from(mode)),
                cf("%2.1f", f64::from(std))
            );
            let diag_label = l == g.gdiag_no;
            if fzero(f64::from(mode)) {
                continue;
            }
            histo_clear_in_place(&mut h);
            h.bin_size = (f64::from(sse::sub(fmax, fmin)) / 255.0) as f32;
            if h.bin_size < 1.0 && (mri.mtype == MRI_UCHAR || mri.mtype == MRI_SHORT) {
                h.bin_size = 1.0;
            }
            for i in 0..nbins as usize {
                h.bins[i] = sse::mul((i + 1) as f32, h.bin_size);
            }
            let mut num = 0i32;
            for xp in 0..gca.prior_width {
                for yp in 0..gca.prior_height {
                    for zp in 0..gca.prior_depth {
                        let Some(gcap) = gca.prior(xp, yp, zp) else {
                            continue;
                        };
                        let prior = get_prior(gcap, l);
                        if prior < PTHRESH {
                            continue;
                        }
                        let (code, [x, y, z]) = pts.voxel(g, mri, [xp, yp, zp]);
                        if code != NO_ERROR {
                            continue;
                        }
                        let mut val = 0.0f64;
                        sample_volume_frame(
                            g,
                            err,
                            mri,
                            f64::from(x),
                            f64::from(y),
                            f64::from(z),
                            frame,
                            &mut val,
                        );
                        if fzero(val) {
                            // skull stripped
                            continue;
                        }
                        let mut bin = nint(
                            g,
                            sse::div64(sse::sub64(val, f64::from(fmin)), f64::from(h.bin_size)),
                        );
                        if bin >= h.nbins {
                            bin = h.nbins - 1;
                        } else if bin < 0 {
                            bin = 0;
                        }
                        let b = bin as usize;
                        h.counts[b] = sse::add(h.counts[b], prior);
                        num += 1;
                    }
                }
            }
            if num <= 50 {
                // not enough to estimate the density reliably
                continue;
            }
            histo_fill_holes(g, &mut h);
            if diag_label {
                histo_plot(&h, dir, "h.plt");
                if g.gdiag & DIAG_WRITE != 0 {
                    // the label's sampled voxels marked 128 in a clone of the image, `fsamples<l>.mgz`
                    error_exit(
                        g,
                        err,
                        ERROR_BADPARM,
                        "GCAmapRenormalize: the diagnostic label's fsamples volume is not ported yet (larmorx)",
                    )?;
                }
            }
            let _ = histo_smooth(g, &h, Some(&mut hs), 1.0);
            if diag_label {
                histo_plot(&hs, dir, "hs.plt");
            }
            let bin_value = |hh: &larmorx_freesurfer_core::histo::Histogram, b: i32| {
                if b >= 0 {
                    hh.bins.get(b as usize).copied().unwrap_or(0.0)
                } else {
                    0.0
                }
            };
            let peak = bin_value(&h, histo_find_highest_peak_in_region(&h, 0, h.nbins));
            let mut smooth_peak =
                bin_value(&hs, histo_find_highest_peak_in_region(&hs, 0, hs.nbins));
            let mut scale = sse::div(smooth_peak, mode);
            label_scales[lu] = Some(scale);
            let _ = writeln!(
                out,
                "{} ({l}): peak at {}, smooth at {} ({num} voxels), scaling by {}",
                cma_label_to_name(l),
                cf("%2.2f", f64::from(peak)),
                cf("%2.2f", f64::from(smooth_peak)),
                cf("%2.2f", f64::from(scale))
            );
            let b0 = nint(g, f64::from(sse::div(sse::sub(mode, fmin), hs.bin_size)));
            let bin = histo_find_current_peak(&hs, b0, WSIZE, 0.2);
            // FreeSurfer reads bins[bin] before it tests bin < 0 (the value is not used then)
            smooth_peak = bin_value(&hs, bin);
            if bin < 0 || smooth_peak <= 0.0 {
                continue;
            }
            let bu = bin as usize;
            if num < 200 && hs.counts[bu] < 5.0 {
                // not very much data: check for another peak
                let mut rejected = false;
                for other in [
                    histo_find_previous_peak(g, &hs, bin, WHALF),
                    histo_find_next_peak(g, &hs, bin, WHALF),
                ] {
                    if other >= 0
                        && f64::from(sse::div(hs.counts[other as usize], hs.counts[bu])) > 0.9
                    {
                        let _ = writeln!(
                            out,
                            "!!!!!!!!!additional peak detected at {} (was {}) - unreliable estimate...",
                            cf("%2.1f", f64::from(hs.bins[other as usize])),
                            cf("%2.1f", f64::from(hs.bins[bu]))
                        );
                        label_scales[lu] = Some(1.0);
                        rejected = true;
                        break;
                    }
                }
                if rejected {
                    continue;
                }
            }
            scale = sse::div(smooth_peak, mode);
            if (scale < 0.5 || scale > 1.5) && !is_lat_vent(l) {
                let _ = writeln!(
                    out,
                    "!!!!!!! rejecting excessive scaling {}",
                    cf("%2.2f", f64::from(scale))
                );
                scale = 1.0;
            }
            label_scales[lu] = Some(scale);
            let _ = writeln!(
                out,
                "{} ({l}): AFTER PRIOR: peak at {}, smooth at {} ({num} voxels), scaling by {}",
                cma_label_to_name(l),
                cf("%2.2f", f64::from(peak)),
                cf("%2.2f", f64::from(smooth_peak)),
                cf("%2.2f", f64::from(scale))
            );
            if l > 100 {
                ended = true;
                break;
            }
        }
        if !ended {
            g.notices.add(
                &FS_1352,
                "GCAmapRenormalize: no label above 100 ended the label loop: FreeSurfer's loop runs past its arrays and the stack and crashes".to_string(),
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
        }
        for (inf, lat) in [
            (Left_Inf_Lat_Vent, Left_Lateral_Ventricle),
            (Right_Inf_Lat_Vent, Right_Lateral_Ventricle),
        ] {
            let lat_scale = scale_or_one(g, &label_scales, lat);
            let s = (0.25 + 0.75 * f64::from(lat_scale)) as f32;
            label_scales[inf as usize] = Some(s);
            let m = match label_modes[inf as usize] {
                Some(m) => m,
                None => {
                    g.notices.add(
                        &FS_1353,
                        format!("GCAmapRenormalize: label {inf} has no class: FreeSurfer prints a mode it never computed (memory contents); larmorx prints the label's mode over the atlas"),
                    );
                    gca_label_mode(g, gca, inf).get(fr).copied().unwrap_or(0.0)
                }
            };
            let _ = writeln!(
                out,
                "{} ({inf}): scaling by {} = {} (based on {} for lateral ventricle)",
                cma_label_to_name(inf),
                cf("%2.2f", f64::from(s)),
                cf("%2.1f", f64::from(sse::mul(m, s))),
                cf("%2.2f", f64::from(lat_scale))
            );
        }
        scale_nodes(g, out, gca, &label_scales, fr);
    }
    Ok(())
}

/// A label's scale; one never written (FS-1353) is 1, with a notice.
fn scale_or_one(g: &mut Globals, label_scales: &[Option<f32>], l: i32) -> f32 {
    match label_scales.get(l.max(0) as usize).copied().flatten() {
        Some(s) => s,
        None => {
            g.notices.add(
                &FS_1353,
                format!("GCAmapRenormalize: label {l}'s scale was never computed (the label loop ended before it, or the label is beyond its arrays): FreeSurfer reads memory it never wrote; larmorx scales by 1"),
            );
            1.0
        }
    }
}

/// `scaling gc for label <name> at (<node>) from <mean> to <mean>` for the node `-debug_voxel` names
/// (its voxel's numbers taken as a node's, as FreeSurfer compares them).
fn report_scaling(
    g: &Globals,
    out: &mut dyn Write,
    node: [i32; 3],
    label: i32,
    [before, after]: [f64; 2],
) {
    let [x, y, z, l] = g.ggca;
    if node == [x, y, z] && (l < 0 || l == label) {
        let _ = writeln!(
            out,
            "scaling gc for label {} at ({x}, {y}, {z}) from {} to {}",
            cma_label_to_name(label),
            cf("%2.1f", before),
            cf("%2.1f", after)
        );
    }
}

/// `GCAmapRenormalize`'s last part for `frame`: each node's class means times their labels'
/// scales (`double`), the order of the means kept (see the module); a label whose scale is
/// `FZERO` keeps its mean.
fn scale_nodes(
    g: &mut Globals,
    out: &mut dyn Write,
    gca: &mut Gca,
    label_scales: &[Option<f32>],
    frame: usize,
) {
    let (nw, nh, nd) = (gca.node_width, gca.node_height, gca.node_depth);
    for xn in 0..nw {
        for yn in 0..nh {
            for zn in 0..nd {
                let Some(idx) = crate::covar::node_index(gca, xn, yn, zn) else {
                    continue;
                };
                let nl = (gca.nodes[idx].nlabels.max(0) as usize).min(gca.nodes[idx].gcs.len());
                if nl == 0 {
                    continue;
                }
                let labels: Vec<i32> = (0..nl)
                    .map(|i| i32::from(gca.nodes[idx].labels[i]))
                    .collect();
                let scales: Vec<f32> = labels
                    .iter()
                    .map(|&l| scale_or_one(g, label_scales, l))
                    .collect();
                let means_before: Vec<f64> = (0..nl)
                    .map(|i| f64::from(gca.nodes[idx].gcs[i].means[frame]))
                    .collect();
                let mut ranks_before: Vec<Rank> = (0..nl)
                    .map(|i| Rank {
                        label: labels[i],
                        prob: means_before[i] as f32,
                        index: i,
                    })
                    .collect();
                sort_ranks(&mut ranks_before);
                let mut means_after: Vec<f64> = (0..nl)
                    .map(|i| sse::mul64(means_before[i], f64::from(scales[i])))
                    .collect();
                let mut ranks_after: Vec<Rank> = (0..nl)
                    .map(|i| Rank {
                        label: labels[i],
                        prob: means_after[i] as f32,
                        index: i,
                    })
                    .collect();
                sort_ranks(&mut ranks_after);
                let mut niter = 0;
                let mut i = 0usize;
                while i < nl {
                    if ranks_before[i].label == ranks_after[i].label {
                        i += 1;
                        continue;
                    }
                    // two have swapped: put them back in order
                    let Some(j) = (0..nl).find(|&j| ranks_after[j].label == ranks_before[i].label)
                    else {
                        i += 1;
                        continue;
                    };
                    let p = gca_node_to_prior(g, gca, [xn, yn, zn]);
                    let (pi, pj) = match gca.prior(p[0], p[1], p[2]) {
                        Some(gcap) => (
                            f64::from(get_prior(gcap, ranks_after[i].label)),
                            f64::from(get_prior(gcap, ranks_after[j].label)),
                        ),
                        None => (0.0, 0.0),
                    };
                    if fzero(pi) && fzero(pj) {
                        // both labels will never happen
                        break;
                    }
                    let lambda = sse::div64(pi, sse::add64(pi, pj));
                    let ind_j = ranks_after[j].index;
                    let ind_i = ranks_after[i].index;
                    let mut delta_j =
                        sse::mul64(sse::sub64(means_after[ind_j], means_after[ind_i]), lambda);
                    let mut delta_i = sse::mul64(
                        sse::sub64(means_after[ind_i], means_after[ind_j]),
                        sse::sub64(1.0, lambda),
                    );
                    if delta_j.abs() < 1.0 && delta_i.abs() < 1.0 {
                        // this would move one mean to the other side of the other
                        if delta_j.abs() > delta_i.abs() && !fzero(delta_j) {
                            delta_j = sse::div64(delta_j, delta_j.abs());
                        } else if !fzero(delta_i) {
                            delta_i = sse::div64(delta_i, delta_i.abs());
                        }
                    }
                    if !delta_i.is_finite() || !delta_j.is_finite() {
                        break;
                    }
                    means_after[ind_j] = sse::sub64(means_after[ind_j], delta_j);
                    ranks_after[j].prob = means_after[ind_j] as f32;
                    means_after[ind_i] = sse::sub64(means_after[ind_i], delta_i);
                    ranks_after[i].prob = means_after[ind_i] as f32;
                    // the debugging node's line (-debug_node; FreeSurfer prints the means at the
                    // ranks' positions and delta_i twice)
                    if xn == g.gx
                        && yn == g.gy
                        && zn == g.gz
                        && (ranks_after[i].label == labels[i]
                            || ranks_after[j].label == labels[j]
                            || g.ggca[3] < 0)
                    {
                        let _ = writeln!(
                            out,
                            "ordering of labels {} and {} changed, modifying means by {} ({}) and {} ({})",
                            cma_label_to_name(ranks_after[i].label),
                            cma_label_to_name(ranks_after[j].label),
                            cf("%2.0f", means_after[i]),
                            cf("%2.1f", delta_i),
                            cf("%2.0f", means_after[j]),
                            cf("%2.1f", delta_i)
                        );
                    }
                    sort_ranks(&mut ranks_after);
                    i = 0;
                    let over = niter > 9;
                    niter += 1;
                    if over {
                        break;
                    }
                }
                for k in 0..nl {
                    if fzero(f64::from(scales[k])) {
                        continue;
                    }
                    report_scaling(
                        g,
                        out,
                        [xn, yn, zn],
                        labels[k],
                        [means_before[k], means_after[k]],
                    );
                    gca.nodes[idx].gcs[k].means[frame] = means_after[k] as f32;
                }
            }
        }
    }
}

/// `GCAmapRenormalizeByClass(gca, mri, transform)` (`utils/gca.cpp` 17669-17977; `mri_ca_register
/// -cross-sequence-new`): for each input frame, each tissue class (CSF, grey matter, white
/// matter) gets a scale from its histogram, as [`gca_map_renormalize`]'s labels do (the class's
/// mode over the atlas, `GCAclassMode`; the line `<CSF|GM|WM> (<c>): mode = ...`): every voxel of
/// the image whose value is not zero and whose node does not hold only an unknown label adds the
/// prior of its most probable label (the largest prior times conditional density over the node's
/// classes, the first of equal ones) when that label belongs to the class and its prior is at
/// least 0.5; at most 50 such voxels leave the class's scale 1; else the smoothed histogram's
/// highest peak over the mode. Each label from 0 to the atlas's largest prior label whose mode is
/// not zero then takes its class's scale, the white-and-grey structures a mix (ventral DC 0.2 grey,
/// thalamus and pallidum 0.6, putamen 0.8), the inferior lateral ventricles the CSF scale, the
/// hippocampus, amygdala, accumbens and cerebellar cortex the grey scale, the cerebellar white
/// matter and the brain stem the white scale, any other 1 (`<name> (<l>): scaling by <s> = <new>
/// (was <mode>)`); a label without a mode scale 1, silently. Every node's class means are scaled,
/// the order of the means kept by moving a swapped pair to their average plus and minus a quarter
/// of their original difference (at most ten repairs). FS-1357: a node label above the largest
/// prior label has a scale FreeSurfer never wrote (here 1, with a notice).
#[allow(clippy::too_many_arguments, non_upper_case_globals)]
pub fn gca_map_renormalize_by_class(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &larmorx_freesurfer_core::run::Environment,
    dir: Option<&Path>,
    gca: &mut Gca,
    mri: &Mri,
    transform: &mut Transform,
) -> Result<(), Fatal> {
    use larmorx_freesurfer_volume::cma::*;
    let libm = larmorx_core::math::Libm::quiet(g.mode());
    let tal = crate::samples::template_to_prior_matrix(gca);
    let max_label = crate::gca_smooth::gca_max_label(gca);
    let n = MAX_CMA_LABELS as usize;
    let mut label_scales: Vec<Option<f32>> = vec![None; n];
    let ninputs = gca.ninputs.max(1);
    for frame in 0..mri.nframes.max(0) {
        let fr = frame as usize;
        let _ = writeln!(out, "renormalizing input #{frame}");
        let (fmin, fmax) = match mri_val_range_frame(g, err, mri, frame)? {
            (_, Some(r)) => r,
            (_, None) => (0.0, 0.0),
        };
        let nbins = 256;
        let mut h = histo_alloc(g, err, nbins)?;
        let mut hs = match histo_copy(g, &h, None) {
            Ret::New(c) => c,
            _ => unreachable!("HISTOcopy without an output makes one"),
        };
        let mut class_scales = [1.0f32; NTISSUE_CLASSES as usize];
        let name = |c: i32| match c {
            CSF_CLASS => "CSF",
            GM_CLASS => "GM",
            _ => "WM",
        };
        for c in 0..NTISSUE_CLASSES {
            let cu = c as usize;
            class_scales[cu] = 1.0;
            let modes = crate::edit::gca_class_mode(g, gca, c);
            let mode = modes.get(fr).copied().unwrap_or(0.0);
            let _ = writeln!(
                out,
                "{} ({c}): mode = {}",
                name(c),
                cf("%2.2f", f64::from(mode))
            );
            if fzero(f64::from(mode)) {
                continue;
            }
            histo_clear_in_place(&mut h);
            h.bin_size = (f64::from(sse::sub(fmax, fmin)) / 255.0) as f32;
            if h.bin_size < 1.0 && (mri.mtype == MRI_UCHAR || mri.mtype == MRI_SHORT) {
                h.bin_size = 1.0;
            }
            for i in 0..nbins as usize {
                h.bins[i] = sse::mul((i + 1) as f32, h.bin_size);
            }
            let mut num = 0i32;
            let mut vals = vec![0.0f32; ninputs as usize];
            for x in 0..mri.vg.width {
                for y in 0..mri.vg.height {
                    for z in 0..mri.vg.depth {
                        // GCAsourceVoxelToNode (its code always NO_ERROR), then getGCAP: two
                        // lookups of the same point. A linear transform gives it twice without a
                        // side effect (one lookup here); a morph samples twice, and a morph that
                        // was never inverted prints its error at each (relay 74: FreeSurfer's two
                        // lines per voxel with -cross-sequence-new and a previous morph)
                        let is_morph =
                            transform.ttype == larmorx_freesurfer_mri::lta::MORPH_3D_TYPE;
                        if is_morph {
                            crate::gca::gca_source_voxel_to_prior(
                                g,
                                out,
                                err,
                                env,
                                gca,
                                &tal,
                                transform,
                                [x, y, z],
                            )?;
                        }
                        let (pc, p) = crate::gca::gca_source_voxel_to_prior(
                            g,
                            out,
                            err,
                            env,
                            gca,
                            &tal,
                            transform,
                            [x, y, z],
                        )?;
                        if pc != NO_ERROR {
                            continue;
                        }
                        let nn = crate::gca::gca_prior_to_node(g, gca, p);
                        let Some(gcap) = gca.prior(p[0], p[1], p[2]) else {
                            continue;
                        };
                        let gcan = gca.node(nn[0], nn[1], nn[2]);
                        let nl = (gcan.nlabels.max(0) as usize).min(gcan.gcs.len());
                        if nl == 1 && is_unknown(i32::from(gcan.labels[0])) {
                            continue;
                        }
                        crate::samples::load_vals(
                            g, err, mri, x as f32, y as f32, z as f32, &mut vals, ninputs,
                        );
                        let val = f64::from(vals[fr.min(vals.len() - 1)]);
                        if fzero(val) {
                            // skull stripped
                            continue;
                        }
                        let mut max_p = f64::NEG_INFINITY;
                        let mut max_p_label = 0i32;
                        for k in 0..nl {
                            let l = i32::from(gcan.labels[k]);
                            let d = crate::regional::gca_compute_conditional_density(
                                g,
                                out,
                                err,
                                &libm,
                                &gcan.gcs[k],
                                &vals,
                                ninputs,
                            )?;
                            let p = sse::mul64(d, f64::from(get_prior(gcap, l)));
                            if k == 0 || p > max_p {
                                max_p = p;
                                max_p_label = l;
                            }
                        }
                        if !is_class(max_p_label, c) {
                            continue;
                        }
                        let prior = get_prior(gcap, max_p_label);
                        if prior < PTHRESH {
                            continue;
                        }
                        let mut bin = nint(
                            g,
                            sse::div64(sse::sub64(val, f64::from(fmin)), f64::from(h.bin_size)),
                        );
                        if bin >= h.nbins {
                            bin = h.nbins - 1;
                        } else if bin < 0 {
                            bin = 0;
                        }
                        let b = bin as usize;
                        h.counts[b] = sse::add(h.counts[b], prior);
                        num += 1;
                    }
                }
            }
            if num <= 50 {
                continue;
            }
            histo_fill_holes(g, &mut h);
            if c == g.gdiag_no {
                histo_plot(&h, dir, "h.plt");
            }
            let _ = histo_smooth(g, &h, Some(&mut hs), 1.0);
            if c == g.gdiag_no {
                histo_plot(&hs, dir, "hs.plt");
            }
            let pk = histo_find_highest_peak_in_region(&h, 0, h.nbins);
            let spk = histo_find_highest_peak_in_region(&hs, 0, hs.nbins);
            let peak = if pk >= 0 { h.bins[pk as usize] } else { 0.0 };
            let smooth_peak = if spk >= 0 { hs.bins[spk as usize] } else { 0.0 };
            class_scales[cu] = sse::div(smooth_peak, mode);
            let _ = writeln!(
                out,
                "{} ({c}): peak at {}, smooth at {} ({num} voxels), scaling by {}",
                name(c),
                cf("%2.2f", f64::from(peak)),
                cf("%2.2f", f64::from(smooth_peak)),
                cf("%2.2f", f64::from(class_scales[cu]))
            );
        }
        let (gm, wm, csf) = (
            f64::from(class_scales[GM_CLASS as usize]),
            f64::from(class_scales[WM_CLASS as usize]),
            f64::from(class_scales[CSF_CLASS as usize]),
        );
        let mix = |k: f64| sse::add64(sse::mul64(k, gm), sse::mul64(1.0 - k, wm)) as f32;
        for l in 0..=max_label.min(MAX_CMA_LABELS - 1) {
            let lu = l as usize;
            let mode = crate::edit::gca_label_mode(g, gca, l)
                .get(fr)
                .copied()
                .unwrap_or(0.0);
            if fzero(f64::from(mode)) {
                // no real data
                label_scales[lu] = Some(1.0);
                continue;
            }
            let s = if is_gray_class(l) {
                gm as f32
            } else if is_csf_class(l) {
                csf as f32
            } else if is_white_class(l) {
                wm as f32
            } else {
                match l {
                    Right_VentralDC | Left_VentralDC => mix(0.2),
                    Left_Thalamus | Right_Thalamus => mix(0.6),
                    Left_Pallidum | Right_Pallidum => mix(0.6),
                    Left_Putamen | Right_Putamen => mix(0.8),
                    Left_Inf_Lat_Vent | Right_Inf_Lat_Vent => csf as f32,
                    Left_Hippocampus
                    | Right_Hippocampus
                    | Left_Amygdala
                    | Right_Amygdala
                    | Left_Accumbens_area
                    | Right_Accumbens_area
                    | Left_Cerebellum_Cortex
                    | Left_Cerebellum_Exterior
                    | Right_Cerebellum_Cortex
                    | Right_Cerebellum_Exterior
                    | Right_Cerebral_Exterior
                    | Left_Cerebral_Exterior => gm as f32,
                    Right_Cerebellum_White_Matter | Left_Cerebellum_White_Matter | Brain_Stem => {
                        wm as f32
                    }
                    _ => 1.0,
                }
            };
            label_scales[lu] = Some(s);
            let _ = writeln!(
                out,
                "{} ({l}): scaling by {} = {} (was {})",
                cma_label_to_name(l),
                cf("%2.2f", f64::from(s)),
                cf("%2.1f", f64::from(sse::mul(mode, s))),
                cf("%2.1f", f64::from(mode))
            );
        }
        scale_nodes_by_class(g, out, gca, &label_scales, fr);
    }
    Ok(())
}

/// `GCAmapRenormalizeByClass`'s last part for `frame` (see [`gca_map_renormalize_by_class`]).
fn scale_nodes_by_class(
    g: &mut Globals,
    out: &mut dyn Write,
    gca: &mut Gca,
    label_scales: &[Option<f32>],
    frame: usize,
) {
    for xn in 0..gca.node_width {
        for yn in 0..gca.node_height {
            for zn in 0..gca.node_depth {
                let Some(idx) = crate::covar::node_index(gca, xn, yn, zn) else {
                    continue;
                };
                let nl = (gca.nodes[idx].nlabels.max(0) as usize).min(gca.nodes[idx].gcs.len());
                if nl == 0 {
                    continue;
                }
                let labels: Vec<i32> = (0..nl)
                    .map(|i| i32::from(gca.nodes[idx].labels[i]))
                    .collect();
                let scales: Vec<f32> = labels
                    .iter()
                    .map(|&l| match label_scales.get(l.max(0) as usize).copied().flatten() {
                        Some(s) => s,
                        None => {
                            g.notices.add(
                                &FS_1357,
                                format!("GCAmapRenormalizeByClass: label {l} of the atlas's classes is above its largest prior label: FreeSurfer scales it by memory it never wrote; larmorx by 1"),
                            );
                            1.0
                        }
                    })
                    .collect();
                let means_before: Vec<f64> = (0..nl)
                    .map(|i| f64::from(gca.nodes[idx].gcs[i].means[frame]))
                    .collect();
                let mut ranks_before: Vec<Rank> = (0..nl)
                    .map(|i| Rank {
                        label: labels[i],
                        prob: means_before[i] as f32,
                        index: i,
                    })
                    .collect();
                sort_ranks(&mut ranks_before);
                let mut means_after: Vec<f64> = (0..nl)
                    .map(|i| sse::mul64(means_before[i], f64::from(scales[i])))
                    .collect();
                let mut ranks_after: Vec<Rank> = (0..nl)
                    .map(|i| Rank {
                        label: labels[i],
                        prob: means_after[i] as f32,
                        index: i,
                    })
                    .collect();
                sort_ranks(&mut ranks_after);
                let mut niter = 0;
                let mut i = 0usize;
                while i < nl {
                    if ranks_before[i].label == ranks_after[i].label {
                        i += 1;
                        continue;
                    }
                    let j = (0..nl)
                        .find(|&j| ranks_after[j].label == ranks_before[i].label)
                        .unwrap_or(nl - 1);
                    let (ai, bi) = (ranks_after[i].index, ranks_before[i].index);
                    let diff = sse::sub64(means_before[ai], means_before[bi]);
                    let avg = sse::div64(sse::add64(means_after[ai], means_after[bi]), 2.0);
                    means_after[ai] = sse::add64(avg, sse::div64(diff, 4.0));
                    ranks_after[i].prob = means_after[ai] as f32;
                    let aj = ranks_after[j].index;
                    means_after[aj] = sse::sub64(avg, sse::div64(diff, 4.0));
                    ranks_after[j].prob = means_after[aj] as f32;
                    sort_ranks(&mut ranks_after);
                    i = 0;
                    let over = niter > 9;
                    niter += 1;
                    if over {
                        break;
                    }
                }
                for k in 0..nl {
                    if fzero(f64::from(scales[k])) {
                        continue;
                    }
                    report_scaling(
                        g,
                        out,
                        [xn, yn, zn],
                        labels[k],
                        [means_before[k], means_after[k]],
                    );
                    gca.nodes[idx].gcs[k].means[frame] = means_after[k] as f32;
                }
            }
        }
    }
}
