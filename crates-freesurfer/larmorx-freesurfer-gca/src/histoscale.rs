// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas's intensities against an image, from `utils/gca.cpp` of FreeSurfer 8.2.0 (queue items
//! 3.3-01 to 3.3-04; track C's relay 57, for `mri_em_register`): a label's mean
//! (`GCAlabelMean`) and histogram (`gcaGetLabelHistogram`), the image scaled to the atlas's
//! white matter (`GCAhistoScaleImageIntensities`), the means renormalized by label
//! (`GCAapplyRenormalization` with `gcaCheck`), the neighbour statistics freed (`GCAfreeGibbs`),
//! the atlas's mean image (`GCAmri`) and its most likely labels as a new volume
//! (`GCAbuildMostLikelyLabelVolume(gca, NULL)`'s allocation).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_22, FS_1385, FS_2198};
use larmorx_freesurfer_core::diag::check_finite;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_alloc, histo_clear_bins, histo_clear_zero_bin, histo_find_bin,
    histo_find_end_of_peak, histo_find_first_peak, histo_find_highest_peak_in_region,
    histo_find_last_peak, histo_find_next_valley, histo_robust_gaussian_fit, histo_smooth,
};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::conv::mri_mean;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri, MriRegion, mri_alloc_sequence};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_volume::arith::{
    Pair, mri_binarize, mri_copy_frame, mri_scalar_mul_frame, mri_val_range,
};
use larmorx_freesurfer_volume::cma::{
    Left_Cerebral_Cortex, Left_Cerebral_White_Matter, Right_Cerebral_Cortex,
    Right_Cerebral_White_Matter,
};
use larmorx_freesurfer_volume::conformed::mri_conformed;
use larmorx_freesurfer_volume::mrihisto::{mri_histogram, mri_histogram_region};
use larmorx_freesurfer_volume::mriset::{mri_mask, mri_voxels_in_label};
use larmorx_freesurfer_volume::skull::find_approximate_skull_bounding_box;

use crate::gca::{
    GCA_FLASH, GCA_NO_MRF, GCA_NORMAL, GCA_UNKNOWN, Gca, gca_copy_dc_to_mri, gca_voxel_to_node,
    gca_voxel_to_prior, voxel_to_prior_matrix,
};
use crate::gcam::cma_label_to_name;
use crate::likely::gca_build_most_likely_label_volume;
use crate::samples::{gca_find_gc, get_node_prior};

/// `GCA_NO_LH`, `GCA_NO_RH` (`include/gca.h`): the atlas holds one hemisphere.
pub const GCA_NO_LH: i32 = 0x0020;
pub const GCA_NO_RH: i32 = 0x0040;
/// `HISTO_WINDOW_SIZE`, `MIN_HISTO_PCT` (`include/mrinorm.h`).
const HISTO_WINDOW_SIZE: i32 = 7;
const MIN_HISTO_PCT: f32 = 0.15;
/// `MAX_PEAK_BINS`, `MIN_CONFORMED_WM_VAL`, `MAX_CONFORMED_WM_VAL`.
const MAX_PEAK_BINS: i32 = 40;
const MIN_CONFORMED_WM_VAL: i32 = 50;
const MAX_CONFORMED_WM_VAL: i32 = 240;

/// `GCAlabelMean(gca, label, means)`: the prior-weighted mean of `label`'s classes over the node
/// grid (z, then y, then x), each input's sum in `float`; zeros when the weights sum to 0.
pub fn gca_label_mean(g: &mut Globals, gca: &Gca, label: i32) -> Vec<f32> {
    let nu = gca.ninputs.max(0) as usize;
    let mut means = vec![0f32; nu.max(1)];
    let mut wt = 0.0f64;
    for zn in 0..gca.node_depth {
        for yn in 0..gca.node_height {
            for xn in 0..gca.node_width {
                let gcan = gca.node(xn, yn, zn);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for n in 0..nl {
                    if i32::from(gcan.labels[n]) != label {
                        continue;
                    }
                    let gc = &gcan.gcs[n];
                    let prior = get_node_prior(g, gca, label, xn, yn, zn);
                    if prior != 0.0 {
                        wt = sse::add64(wt, f64::from(prior));
                        for r in 0..nu {
                            means[r] = sse::add(means[r], sse::mul(gc.means[r], prior));
                        }
                    }
                }
            }
        }
    }
    if wt.abs() < f64::from(f32::EPSILON) {
        return means;
    }
    for m in means.iter_mut().take(nu) {
        *m = sse::div64(f64::from(*m), wt) as f32;
    }
    means
}

/// `GCAlabelVar(gca, label, vars)`: as [`gca_label_mean`] with the classes' covariances: input
/// `r`'s sum adds its variance (`covars[v] * prior`, `float`), divided by the summed priors
/// (`double`); zeros when they sum to 0.
///
/// FS-2198: with several inputs FreeSurfer adds the row's covariances with the later inputs too
/// (`reproduce`), so the first input's deviation, the one its callers use, is wrong or no number.
pub fn gca_label_var(g: &mut Globals, gca: &Gca, label: i32) -> Vec<f32> {
    let nu = gca.ninputs.max(0) as usize;
    // the rows' sums, as FreeSurfer's, and the variances alone
    let mut rows = vec![0f32; nu.max(1)];
    let mut vars = vec![0f32; nu.max(1)];
    let mut wt = 0.0f64;
    for zn in 0..gca.node_depth {
        for yn in 0..gca.node_height {
            for xn in 0..gca.node_width {
                let gcan = gca.node(xn, yn, zn);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for n in 0..nl {
                    if i32::from(gcan.labels[n]) != label {
                        continue;
                    }
                    let gc = &gcan.gcs[n];
                    let prior = get_node_prior(g, gca, label, xn, yn, zn);
                    if prior != 0.0 {
                        wt = sse::add64(wt, f64::from(prior));
                        let mut v = 0usize;
                        for r in 0..nu {
                            vars[r] = sse::add(vars[r], sse::mul(gc.covars[v], prior));
                            for _c in r..nu {
                                rows[r] = sse::add(rows[r], sse::mul(gc.covars[v], prior));
                                v += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    let reproduce = g.notices.reproduce();
    if rows[0].to_bits() != vars[0].to_bits() {
        let how = if reproduce {
            "with its covariances, as in FreeSurfer"
        } else {
            "alone (FreeSurfer adds its covariances with the other inputs)"
        };
        g.notices.add(
            &FS_2198,
            format!(
                "the deviation of {} from the first input's variance {how}: {} (the other way: {})",
                cma_label_to_name(label),
                spread(if reproduce { rows[0] } else { vars[0] }, wt),
                spread(if reproduce { vars[0] } else { rows[0] }, wt),
            ),
        );
    }
    let mut vars = if reproduce { rows } else { vars };
    if wt.abs() < f64::from(f32::EPSILON) {
        return vars;
    }
    for m in vars.iter_mut().take(nu) {
        *m = sse::div64(f64::from(*m), wt) as f32;
    }
    vars
}

/// A deviation from its variance's weighted sum, for a notice.
fn spread(sum: f32, wt: f64) -> String {
    let v = f64::from(sum) / wt;
    if v < 0.0 {
        "no number".to_owned()
    } else {
        cfmt::g(v.sqrt(), 4)
    }
}

/// `gcaGetLabelHistogram(gca, label, frame, 0)`: 256 bins of width 1 (`bins[b] = b`), each class
/// of `label` adding its prior to the bin of its mean (`nint`, clamped to the bins).
pub fn gca_get_label_histogram(
    g: &mut Globals,
    err: &mut dyn Write,
    gca: &Gca,
    label: i32,
    frame: usize,
) -> Result<Histogram, Fatal> {
    let mut h = histo_alloc(g, err, 256)?;
    for b in 0..h.nbins.max(0) as usize {
        h.bins[b] = b as f32;
    }
    for zn in 0..gca.node_depth {
        for yn in 0..gca.node_height {
            for xn in 0..gca.node_width {
                let gcan = gca.node(xn, yn, zn);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for n in 0..nl {
                    if i32::from(gcan.labels[n]) != label {
                        continue;
                    }
                    let gc = &gcan.gcs[n];
                    let prior = get_node_prior(g, gca, label, xn, yn, zn);
                    if prior != 0.0 {
                        let mut b = nint(g, f64::from(gc.means[frame]));
                        if b < 0 {
                            b = 0;
                        }
                        if b >= h.nbins {
                            b = h.nbins - 1;
                        }
                        let b = b as usize;
                        h.counts[b] = sse::add(h.counts[b], prior);
                    }
                }
            }
        }
    }
    Ok(h)
}

/// `GCAbuildMostLikelyLabelVolume(gca, NULL)`: a float volume on the prior grid (one frame per
/// input, voxel sizes the atlas's times the prior spacing, its geometry) holding each voxel's
/// most likely label.
pub fn gca_most_likely_label_volume(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
) -> Result<Mri, Fatal> {
    let mut m = mri_alloc_sequence(
        g,
        out,
        err,
        gca.prior_width,
        gca.prior_height,
        gca.prior_depth,
        MRI_FLOAT,
        gca.ninputs,
    )?;
    m.vg.xsize = sse::mul(gca.xsize, gca.prior_spacing);
    m.vg.ysize = sse::mul(gca.ysize, gca.prior_spacing);
    m.vg.zsize = sse::mul(gca.zsize, gca.prior_spacing);
    gca_copy_dc_to_mri(g, out, err, gca, &mut m)?;
    gca_build_most_likely_label_volume(g, err, gca, &mut m)?;
    Ok(m)
}

/// `bins[peak]` of a label's histogram: a label without classes (both hemispheres removed) has
/// no peak (-1), and FreeSurfer reads before the bins (FS-22, track D's relay 63): 0 in both
/// modes, noted.
fn peak_bin(g: &mut Globals, h: &Histogram, peak: i32) -> f32 {
    if peak >= 0
        && let Some(&v) = h.bins.get(peak as usize)
    {
        return v;
    }
    g.notices.add(
        &FS_22,
        format!("GCAhistoScaleImageIntensities: bin {peak}'s value read outside the histogram's arrays (0 used)"),
    );
    0.0
}

/// `float` `bins[b]` of a histogram as FreeSurfer's `int` (`(int)` truncation). Its callers
/// check `0 <= b < nbins` first, as FreeSurfer's do; the read still goes through [`peak_bin`]
/// (relay 63 of track C), so a bin outside the arrays is FS-22's 0 with its notice, never a
/// crash.
fn bin_int(g: &mut Globals, h: &Histogram, b: i32) -> i32 {
    peak_bin(g, h, b) as i32
}

/// The real-data threshold's bin and value of `GCAhistoScaleImageIntensities`: the end of the
/// smoothed histogram's first peak (where it falls below a quarter of the peak), the next valley
/// when that end lies more than `MAX_PEAK_BINS` bins above the peak, else `MAX_PEAK_BINS - 1`
/// bins above it; the value of that bin. When the histogram never rises again after its first
/// peak and its end lies that far above it, the next valley is -1 and FreeSurfer reads the
/// value before the bins (FS-22: the upper half of the allocator's size word, 0 on x86-64's
/// glibc; 0 in both modes with the notice, relay 63 of track C; it was a crash of the port).
fn real_data_threshold_bin(g: &mut Globals, h_smooth: &Histogram) -> (i32, f32) {
    let mri_peak = histo_find_first_peak(h_smooth, 5, 0.1);
    let mut min_real_bin = histo_find_end_of_peak(g, h_smooth, mri_peak, 0.25);
    if min_real_bin - mri_peak > MAX_PEAK_BINS {
        min_real_bin = histo_find_next_valley(g, h_smooth, mri_peak);
    }
    if min_real_bin - mri_peak > MAX_PEAK_BINS {
        min_real_bin = mri_peak + MAX_PEAK_BINS - 1;
    }
    (min_real_bin, peak_bin(g, h_smooth, min_real_bin))
}

/// `GCAhistoScaleImageIntensities(gca, mri, noskull)`: each input of `mri` scaled so that its
/// white matter peak (the last peak of the histogram of a box in the white matter of the
/// hemisphere the atlas holds more of, inside the skull's bounding box of the most T1-like input
/// smoothed by a 5-voxel mean, above the real-data threshold) lands on the atlas's white matter
/// mode (the peak of its label histogram). Prints each step as FreeSurfer does; ends the program
/// (`GCAhistoScaleImageIntensities: could not find wm peak`) when the peak is 0.
#[allow(clippy::too_many_arguments)]
pub fn gca_histo_scale_image_intensities(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &Gca,
    mri: &mut Mri,
    noskull: bool,
) -> Result<i32, Fatal> {
    let ni = gca.ninputs;
    let nu = ni.max(0) as usize;
    let no_lh = gca.flags & GCA_NO_LH != 0;
    let no_rh = gca.flags & GCA_NO_RH != 0;
    let wm_left = (!no_lh).then(|| gca_label_mean(g, gca, Left_Cerebral_White_Matter));
    let wm_right = (!no_rh).then(|| gca_label_mean(g, gca, Right_Cerebral_White_Matter));
    let mut wm_means = match (wm_left, wm_right) {
        (Some(l), _) => l,
        (None, right) => {
            // FS-1385: without the left hemisphere FreeSurfer prints a white matter mean it never
            // set; by default the right hemisphere's
            g.notices.add(
                &FS_1385,
                "GCAhistoScaleImageIntensities: an atlas without the left hemisphere: the white matter mean printed before its reset is never set (memory contents); 0 with reproduce, the right hemisphere's by default",
            );
            match right {
                Some(r) if !g.notices.reproduce() => r,
                _ => vec![0f32; nu.max(1)],
            }
        }
    };
    let mut gm_means = if !no_lh {
        gca_label_mean(g, gca, Left_Cerebral_Cortex)
    } else {
        vec![0f32; nu.max(1)]
    };
    for r in 0..nu {
        let wl = if no_lh {
            Right_Cerebral_White_Matter
        } else {
            Left_Cerebral_White_Matter
        };
        let h = gca_get_label_histogram(g, err, gca, wl, r)?;
        let peak = histo_find_highest_peak_in_region(&h, 0, h.nbins);
        let bp = peak_bin(g, &h, peak);
        let _ = writeln!(
            out,
            "resetting wm mean[{r}]: {} --> {}",
            cf("%2.0f", f64::from(wm_means[r])),
            cf("%2.0f", f64::from(bp))
        );
        wm_means[r] = bp;
        let gl = if no_lh {
            Right_Cerebral_Cortex
        } else {
            Left_Cerebral_Cortex
        };
        let h = gca_get_label_histogram(g, err, gca, gl, r)?;
        let peak = histo_find_highest_peak_in_region(&h, 0, h.nbins);
        gm_means[r] = peak_bin(g, &h, peak);
        let _ = writeln!(
            out,
            "resetting gm mean[{r}]: {} --> {}",
            cf("%2.0f", f64::from(gm_means[r])),
            cf("%2.0f", f64::from(gm_means[r]))
        );
    }
    let mut gray_white_cnr = sse::sub(wm_means[0], gm_means[0]);
    let mut max_t1 = 0usize;
    for r in 0..nu {
        let d = sse::sub(wm_means[r], gm_means[r]);
        if d > gray_white_cnr {
            max_t1 = r;
            gray_white_cnr = d;
        }
    }
    let _ = writeln!(out, "input volume #{} is the most T1-like", max_t1 + 1);
    let frame = copy_frame(g, out, err, mri, max_t1 as i32)?;
    let mri_frame = match mri_mean(g, out, err, &frame, None, 5)? {
        Ret::New(m) => m,
        _ => return Ok(ERROR_BADPARM),
    };
    drop(frame);
    let (_, fmin, fmax) = mri_val_range(g, err, &mri_frame)?;
    let nbins = nint(g, f64::from(sse::add(sse::sub(fmax, fmin), 1.0)));
    let mut h_mri = mri_histogram(g, err, &mri_frame, nbins)?;
    histo_clear_zero_bin(g, &mut h_mri);
    let h_smooth = histo_smooth(g, &h_mri, None, 2.0)
        .into_new()
        .expect("a new histogram");
    let (_, mut min_real_val) = real_data_threshold_bin(g, &h_smooth);
    let limit = if noskull { 0.25 } else { 0.5 };
    if f64::from(min_real_val) > limit * f64::from(fmax) {
        min_real_val = (limit * f64::from(fmax)) as f32;
    }
    let _ = writeln!(
        out,
        "using real data threshold={}",
        cf("%2.1f", f64::from(min_real_val))
    );
    let mut bx = MriRegion::default();
    find_approximate_skull_bounding_box(g, out, err, &mri_frame, min_real_val as i32, &mut bx)?;
    let _ = writeln!(
        out,
        "skull bounding box = ({}, {}, {}) --> ({}, {}, {})",
        bx.x,
        bx.y,
        bx.z,
        bx.x + bx.dx - 1,
        bx.y + bx.dy - 1,
        bx.z + bx.dz - 1
    );
    let mri_mask_vol =
        match mri_binarize(g, out, err, Pair::New(&mri_frame), min_real_val, 0.0, 1.0)? {
            Ret::New(m) => m,
            _ => return Ok(ERROR_BADPARM),
        };
    drop(mri_frame);
    let mri_seg = gca_most_likely_label_volume(g, out, err, gca)?;
    let left_wm = mri_voxels_in_label(g, err, &mri_seg, Left_Cerebral_White_Matter)?;
    let right_wm = mri_voxels_in_label(g, err, &mri_seg, Right_Cerebral_White_Matter)?;
    let label = if left_wm > 2 * right_wm {
        Left_Cerebral_White_Matter
    } else {
        Right_Cerebral_White_Matter
    };
    let _ = writeln!(out, "finding center of left hemi white matter");
    drop(mri_seg);
    let y0 = (bx.y + bx.dy / 3) as f32;
    let z0 = (bx.z + bx.dz / 2) as f32;
    let x0 = if label == Left_Cerebral_White_Matter {
        (bx.x + 2 * bx.dx / 3) as f32
    } else {
        (bx.x + bx.dx / 3) as f32
    };
    let _ = writeln!(
        out,
        "using ({}, {}, {}) as brain centroid of {}...",
        cf("%.0f", f64::from(x0)),
        cf("%.0f", f64::from(y0)),
        cf("%.0f", f64::from(z0)),
        cma_label_to_name(label)
    );
    bx.dx /= 4;
    bx.x = sse::sub(x0, (bx.dx / 2) as f32) as i32;
    bx.dy /= 4;
    bx.y = sse::sub(y0, (bx.dy / 2) as f32) as i32;
    bx.dz /= 4;
    bx.z = sse::sub(z0, (bx.dz / 2) as f32) as i32;
    let mut scales = vec![0f32; nu.max(1)];
    for r in 0..nu {
        let mut mri_frame = copy_frame(g, out, err, mri, r as i32)?;
        mri_mask(
            g,
            out,
            err,
            env,
            Pair::Same(&mut mri_frame),
            &mri_mask_vol,
            0,
            0.0,
        )?;
        let _ = writeln!(
            out,
            "mean wm in atlas = {}, using box ({},{},{}) --> ({}, {},{}) to find MRI wm",
            cf("%2.0f", f64::from(wm_means[r])),
            bx.x,
            bx.y,
            bx.z,
            bx.x + bx.dx - 1,
            bx.y + bx.dy - 1,
            bx.z + bx.dz - 1
        );
        let Ret::New(mut h_mri) = mri_histogram_region(g, err, &mri_frame, 0, None, &bx)? else {
            return Ok(g.gerror);
        };
        if ni == 1 {
            let src = h_mri.clone();
            histo_clear_bins(g, &src, Some(&mut h_mri), 0, min_real_val as i32);
        }
        histo_clear_zero_bin(g, &mut h_mri);
        let mut mri_peak = if ni == 1 || r == max_t1 {
            if mri_conformed(g, &mri.vg) != 0 {
                let src = h_mri.clone();
                histo_clear_bins(g, &src, Some(&mut h_mri), 0, MIN_CONFORMED_WM_VAL);
                let src = h_mri.clone();
                histo_clear_bins(g, &src, Some(&mut h_mri), MAX_CONFORMED_WM_VAL + 1, 255);
            }
            histo_find_last_peak(&h_mri, 2 * HISTO_WINDOW_SIZE, MIN_HISTO_PCT)
        } else {
            histo_find_highest_peak_in_region(&h_mri, 1, h_mri.nbins)
        };
        if h_mri.nbins <= mri_peak || mri_peak < 0 {
            let _ = writeln!(
                out,
                "WARNING: gca.c::GCAhistoScaleImageIntensities: h_mri->nbins={}, mri_peak={mri_peak}",
                h_mri.nbins
            );
            mri_peak = 0;
        } else {
            mri_peak = bin_int(g, &h_mri, mri_peak);
        }
        let _ = writeln!(out, "before smoothing, mri peak at {mri_peak}");
        let mut h_smooth = histo_smooth(g, &h_mri, None, 2.0)
            .into_new()
            .expect("a new histogram");
        let flash_t1 = gca.gtype == GCA_FLASH && mri.flip_angle.to_degrees_c() > 15.0;
        mri_peak = if ni == 1 && (gca.gtype == GCA_UNKNOWN || gca.gtype == GCA_NORMAL || flash_t1) {
            histo_find_last_peak(&h_smooth, HISTO_WINDOW_SIZE, MIN_HISTO_PCT)
        } else {
            histo_find_highest_peak_in_region(&h_smooth, 1, h_mri.nbins)
        };
        let mut std_thresh = 10.0f64;
        if let Some(v) = env.get("FS_HISTO_STD_THRESH") {
            std_thresh = larmorx_freesurfer_core::cstd::atof(v.to_string_lossy().as_bytes());
            let _ = writeln!(
                out,
                "FS_HISTO_STD_THRESH found in the environment resetting from 10 to {}",
                cf("%2.1f", std_thresh)
            );
        }
        if f64::from(mri.vg.xsize) < 0.9 {
            std_thresh = sse::mul64(std_thresh, 2.0);
        }
        let (_, mn, std) = histo_robust_gaussian_fit(g, err, dir, &mut h_smooth, 0.3)?;
        let (mn, std) = (mn.unwrap_or(0.0), std.unwrap_or(0.0));
        let _ = writeln!(
            out,
            "robust fit to distribution - {} +- {}",
            cf("%2.0f", mn),
            cf("%2.1f", std)
        );
        std_thresh = sse::mul64(std_thresh, sse::div64(mn, f64::from(wm_means[r])));
        if std > std_thresh {
            let _ = writeln!(
                out,
                "distribution too broad for accurate scaling - disabling"
            );
            mri_peak = histo_find_bin(g, &h_smooth, wm_means[r]);
        }
        if h_mri.nbins <= mri_peak || mri_peak < 0 {
            let _ = writeln!(
                out,
                "WARNING2: gca.c::GCAhistoScaleImageIntensities: h_mri->nbins={}, mri_peak={mri_peak}",
                h_mri.nbins
            );
            mri_peak = 0;
        } else {
            mri_peak = bin_int(g, &h_smooth, mri_peak);
        }
        let ratio = sse::div(wm_means[r], mri_peak as f32);
        let _ = writeln!(
            out,
            "after smoothing, mri peak at {mri_peak}, scaling input intensities by {}",
            cf("%2.3f", f64::from(ratio))
        );
        if mri_peak == 0 {
            log::error_exit(
                g,
                err,
                ERROR_BADPARM,
                "GCAhistoScaleImageIntensities: could not find wm peak",
            )?;
        }
        scales[r] = ratio;
    }
    for (r, &s) in scales.iter().enumerate().take(nu) {
        let _ = writeln!(
            out,
            "scaling channel {r} by {}",
            larmorx_core::cfmt::g(f64::from(s), 6)
        );
        mri_scalar_mul_frame(g, out, err, Pair::Same(mri), s, r as i32)?;
    }
    Ok(NO_ERROR)
}

/// `MRIcopyFrame(mri, NULL, frame, 0)`: a new one-frame volume holding `frame`.
fn copy_frame(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mri: &Mri,
    frame: i32,
) -> Result<Mri, Fatal> {
    match mri_copy_frame(g, out, err, Pair::New(mri), frame, 0)? {
        Ret::New(m) => Ok(m),
        _ => log::error_exit(g, err, ERROR_BADPARM, "MRIcopyFrame failed")
            .and_then(|_| unreachable!("error_exit ends the program")),
    }
}

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}

/// `DEGREES(rad)` as `macros.h` computes it: `(360.0 * rad) / (2.0 * M_PI)`.
trait Degrees {
    fn to_degrees_c(self) -> f64;
}

impl Degrees for f64 {
    fn to_degrees_c(self) -> f64 {
        sse::div64(sse::mul64(360.0, self), 2.0 * std::f64::consts::PI)
    }
}

/// `LABEL_PROB` and `compare_sort_probabilities`' order (by probability, the smaller first). Its
/// probability is a `float` (`include/gca.h`): `GCAapplyRenormalization`'s `double` means are
/// ranked as `float`s (relay 69 of track A: ranked as `double`s, two means within a `float`'s
/// precision kept another order and the order's repair moved them differently).
#[derive(Clone, Copy, Debug)]
struct LabelProb {
    label: i32,
    prob: f32,
    index: usize,
}

/// `gcaCheck(gca)`: every class's means and covariance and every prior checked finite
/// (`check_finite`'s message for each that is not); `ERROR_BADPARM` when one is not.
pub fn gca_check(g: &mut Globals, err: &mut dyn Write, gca: &Gca) -> i32 {
    let mut check_finite = |what: &str, v: f64| check_finite(g, err, what, v) != 0;
    let mut ret = NO_ERROR;
    let ni = gca.ninputs.max(0) as usize;
    for x in 0..gca.node_width {
        for y in 0..gca.node_height {
            for z in 0..gca.node_depth {
                let gcan = gca.node(x, y, z);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.gcs.len());
                for gc in gcan.gcs.iter().take(nl) {
                    let mut v = 0usize;
                    for r in 0..ni {
                        for _c in r..ni {
                            let a = check_finite("gcaCheckN1", f64::from(gc.means[r]));
                            let b = a
                                && check_finite(
                                    "gcaCheckN2",
                                    f64::from(gc.covars.get(v).copied().unwrap_or(0.0)),
                                );
                            if !a || !b {
                                ret = ERROR_BADPARM;
                            }
                            v += 1;
                        }
                    }
                }
            }
        }
    }
    for x in 0..gca.prior_width {
        for y in 0..gca.prior_height {
            for z in 0..gca.prior_depth {
                let Some(gcap) = gca.prior(x, y, z) else {
                    continue;
                };
                let nl = (gcap.nlabels.max(0) as usize).min(gcap.priors.len());
                for n in 0..nl {
                    if !check_finite("gcaCheck4", f64::from(gcap.priors[n])) {
                        ret = ERROR_BADPARM;
                    }
                }
            }
        }
    }
    ret
}

/// glibc's `qsort` by `compare_sort_probabilities` (the smaller probability first): FreeSurfer's
/// order of equal probabilities is glibc's merge sort's (stable for these small arrays), so a
/// stable sort gives it.
fn sort_ranks(r: &mut [LabelProb]) {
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

/// `GCAapplyRenormalization(gca, label_scales, label_offsets, frame)`: each class's mean of
/// `frame` becomes `mean * scale + offset` of its label (not below 0) where the label's scale is
/// not 0; where that changes the order of two labels' means at a node, both are moved toward
/// each other by their priors' shares (at least 1) until the order is restored (at most ten
/// times). Then `gcaCheck`.
#[allow(clippy::too_many_arguments)]
pub fn gca_apply_renormalization(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &mut Gca,
    label_scales: &[f32],
    label_offsets: &[f32],
    frame: usize,
    ggca_label: i32,
) -> i32 {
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
                let means_before: Vec<f64> = (0..nl)
                    .map(|i| f64::from(gca.nodes[idx].gcs[i].means[frame]))
                    .collect();
                let mut ranks_before: Vec<LabelProb> = (0..nl)
                    .map(|i| LabelProb {
                        label: labels[i],
                        prob: means_before[i] as f32,
                        index: i,
                    })
                    .collect();
                sort_ranks(&mut ranks_before);
                let mut means_after: Vec<f64> = (0..nl)
                    .map(|i| {
                        let l = labels[i] as usize;
                        let v = sse::add64(
                            sse::mul64(means_before[i], f64::from(label_scales[l])),
                            f64::from(label_offsets[l]),
                        );
                        if v < 0.0 { 0.0 } else { v }
                    })
                    .collect();
                let mut ranks_after: Vec<LabelProb> = (0..nl)
                    .map(|i| LabelProb {
                        label: labels[i],
                        prob: means_after[i] as f32,
                        index: i,
                    })
                    .collect();
                sort_ranks(&mut ranks_after);
                let mut niter = 0;
                let mut i: isize = 0;
                while (i as usize) < nl {
                    let iu = i as usize;
                    if ranks_before[iu].label != ranks_after[iu].label {
                        let Some(j) =
                            (0..nl).find(|&j| ranks_after[j].label == ranks_before[iu].label)
                        else {
                            i += 1;
                            continue;
                        };
                        let p = crate::gca::gca_node_to_prior(g, gca, [xn, yn, zn]);
                        let (pi, pj) = match gca.prior(p[0], p[1], p[2]) {
                            Some(gcap) => (
                                f64::from(crate::gca::get_prior(gcap, ranks_after[iu].label)),
                                f64::from(crate::gca::get_prior(gcap, ranks_after[j].label)),
                            ),
                            None => (0.0, 0.0),
                        };
                        let fz = |v: f64| v.abs() < f64::from(f32::EPSILON);
                        if fz(pi) && fz(pj) {
                            break;
                        }
                        let lambda = sse::div64(pi, sse::add64(pi, pj));
                        let ind_j = ranks_after[j].index;
                        let ind_i = ranks_after[iu].index;
                        let mut delta_j =
                            sse::mul64(sse::sub64(means_after[ind_j], means_after[ind_i]), lambda);
                        let mut delta_i = sse::mul64(
                            sse::sub64(means_after[ind_i], means_after[ind_j]),
                            sse::sub64(1.0, lambda),
                        );
                        if delta_j.abs() < 1.0 && delta_i.abs() < 1.0 {
                            if delta_j.abs() > delta_i.abs() && !fz(delta_j) {
                                delta_j = sse::div64(delta_j, delta_j.abs());
                            } else if !fz(delta_i) {
                                delta_i = sse::div64(delta_i, delta_i.abs());
                            }
                        }
                        if !delta_i.is_finite() || !delta_j.is_finite() {
                            break;
                        }
                        means_after[ind_j] = sse::sub64(means_after[ind_j], delta_j);
                        ranks_after[j].prob = means_after[ind_j] as f32;
                        means_after[ind_i] = sse::sub64(means_after[ind_i], delta_i);
                        ranks_after[iu].prob = means_after[ind_i] as f32;
                        // the diagnostic node's line (FreeSurfer prints the means at the ranks'
                        // positions and delta_i twice)
                        if xn == g.gx
                            && yn == g.gy
                            && zn == g.gz
                            && (ranks_after[iu].label == labels[iu]
                                || ranks_after[j].label == labels[j]
                                || ggca_label < 0)
                        {
                            let _ = writeln!(
                                out,
                                "ordering of labels {} and {} changed, modifying means by {} ({}) and {} ({})",
                                crate::gcam::cma_label_to_name(ranks_after[iu].label),
                                crate::gcam::cma_label_to_name(ranks_after[j].label),
                                cf("%2.0f", means_after[iu]),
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
                        continue;
                    }
                    i += 1;
                }
                for k in 0..nl {
                    if f64::from(label_scales[labels[k] as usize]).abs() < f64::from(f32::EPSILON) {
                        continue;
                    }
                    if [xn, yn, zn] == [g.gx, g.gy, g.gz]
                        && (ggca_label < 0 || ggca_label == labels[k])
                    {
                        let _ = writeln!(
                            out,
                            "scaling gc for label {} at ({xn}, {yn}, {zn}) from {} to {}",
                            crate::gcam::cma_label_to_name(labels[k]),
                            cf("%2.1f", means_before[k]),
                            cf("%2.1f", means_after[k])
                        );
                    }
                    gca.nodes[idx].gcs[k].means[frame] = means_after[k] as f32;
                    let v = f64::from(gca.nodes[idx].gcs[k].means[frame]);
                    check_finite(g, err, "after rescaling", v);
                }
            }
        }
    }
    gca_check(g, err, gca)
}

/// `GCAfreeGibbs(gca)`: the classes' neighbour statistics dropped and `GCA_NO_MRF` set (nothing
/// when it is already set).
pub fn gca_free_gibbs(gca: &mut Gca) -> i32 {
    if gca.flags & GCA_NO_MRF != 0 {
        return NO_ERROR;
    }
    for node in gca.nodes.iter_mut() {
        for gc in node.gcs.iter_mut() {
            gc.nbrs = None;
        }
    }
    gca.flags |= GCA_NO_MRF;
    NO_ERROR
}

/// `GCAmri(gca, mri)` on a given volume: every voxel of every input frame set to the prior-weighted
/// mean of the classes at its prior point's node (`MRIsetVoxVal`), its geometry made the atlas's
/// first (`GCAcopyDCToMRI`); voxels whose prior point or node lies outside the grids keep their
/// value.
pub fn gca_mri(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
    mri: &mut Mri,
) -> Result<(), Fatal> {
    gca_copy_dc_to_mri(g, out, err, gca, mri)?;
    let m = voxel_to_prior_matrix(gca, mri);
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    for frame in 0..gca.ninputs {
        for x in 0..w {
            for y in 0..h {
                for z in 0..d {
                    let (rp, p) = gca_voxel_to_prior(g, gca, &m, [x, y, z]);
                    if rp != NO_ERROR {
                        continue;
                    }
                    let (rn, n) = gca_voxel_to_node(g, gca, &m, [x, y, z]);
                    if rn != NO_ERROR {
                        continue;
                    }
                    let Some(gcap) = gca.prior(p[0], p[1], p[2]) else {
                        continue;
                    };
                    let mut val = 0.0f32;
                    let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                    for k in 0..nl {
                        if let Some(gc) =
                            gca_find_gc(gca, n[0], n[1], n[2], i32::from(gcap.labels[k]))
                        {
                            val = sse::add(val, sse::mul(gc.means[frame as usize], gcap.priors[k]));
                        }
                    }
                    mri_set_vox_val(g, err, mri, x, y, z, frame, val, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// The type of [`gca_mri`]'s new volume (`GCAmri(gca, NULL)`).
pub const GCA_MRI_TYPE: i32 = MRI_UCHAR;

#[cfg(test)]
mod tests {
    use larmorx_core::defects::{FS_22, UpstreamDefects};
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_core::histo::{Histogram, histo_alloc};

    use super::{bin_int, peak_bin, real_data_threshold_bin};

    /// A histogram of `n` bins, `bins[b] = b`, with the counts given.
    fn histo(counts: &[f32]) -> Histogram {
        let mut g = Globals::new(UpstreamDefects::Fix);
        let mut h = histo_alloc(&mut g, &mut std::io::sink(), counts.len() as i32).unwrap();
        for (b, &c) in counts.iter().enumerate() {
            h.bins[b] = b as f32;
            h.counts[b] = c;
        }
        h
    }

    /// The bins outside the arrays read as FS-22's 0 with the notice, in both modes; the bins
    /// inside as they are, without it.
    #[test]
    fn bins_outside_the_arrays_read_zero() {
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            let h = histo(&[1.0, 2.0, 3.0]);
            let mut g = Globals::new(mode);
            assert_eq!(peak_bin(&mut g, &h, 2), 2.0);
            assert_eq!(bin_int(&mut g, &h, 1), 1);
            assert!(!g.notices.contains(&FS_22));
            for b in [-1, 3, i32::MIN] {
                let mut g = Globals::new(mode);
                assert_eq!(peak_bin(&mut g, &h, b).to_bits(), 0.0f32.to_bits());
                assert_eq!(bin_int(&mut g, &h, b), 0);
                assert!(g.notices.contains(&FS_22), "{b}");
            }
        }
    }

    /// A smoothed histogram that never rises after its first peak (bin 0) and stays above a
    /// quarter of it for more than `MAX_PEAK_BINS` bins: no next valley, the threshold's bin is
    /// -1 (FreeSurfer reads before the bins); 0 with FS-22's notice. With a valley the bin is
    /// the valley's, without the notice.
    #[test]
    fn the_threshold_without_a_valley() {
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            let counts: Vec<f32> = (0..100).map(|b| (100 - b) as f32).collect();
            let mut g = Globals::new(mode);
            let (b, v) = real_data_threshold_bin(&mut g, &histo(&counts));
            assert_eq!((b, v.to_bits()), (-1, 0.0f32.to_bits()));
            assert!(g.notices.contains(&FS_22));
            // a valley at bin 30: the end of the peak (the last bin: every count up to the valley
            // stays above a quarter) lies more than 40 bins above it, the valley is the bin read;
            // a valley at bin 60 lies more than 40 bins above it too: bin 39
            for (valley, want) in [(30usize, 30), (60, 39)] {
                let mut c = counts.clone();
                c[valley] = 90.0;
                let mut g = Globals::new(mode);
                let (b, v) = real_data_threshold_bin(&mut g, &histo(&c));
                assert_eq!((b, v), (want, want as f32));
                assert!(!g.notices.contains(&FS_22));
            }
        }
    }
}
