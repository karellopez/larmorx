// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_register -bigventricles` (track A's relay 75; wave 3.3): from gcamorph.cpp
//! `GCAMregisterVentricles` (16814-17279), `most_likely_label` (17282-17300),
//! `GCAMcomputeVentricleExpansionGradient` (16718-16812), `grow_ventricles` (16661-16716) and
//! `gcamLabelToMRI` (16630-16655), and gca.cpp's `GCAcomputeVoxelLikelihoods` (12210-12229),
//! `GCAcomputeLabelPosterior` (20488-20517) and `GCAlabelProbability` (8745-8775) of a morph.
//!
//! The morph's inverse (`TransformInvert`, made by the caller before the first call) is the one
//! the image voxels are mapped through for the whole registration (FreeSurfer computes it once,
//! before the three calls); the atlas's prior points are mapped through the morph's current
//! positions.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cscan::ERANGE;
use larmorx_freesurfer_core::cstd::{double_to_int_x86, fmt_f, format_double};
use larmorx_freesurfer_core::diag::{BUILD_ROOT, DIAG_SHOW, DIAG_WRITE, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_add_sample, histo_alloc, histo_init, histo_plot, histo_robust_gaussian_fit,
    histo_smooth,
};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_filter::conv::mri_gaussian1d;
use larmorx_freesurfer_filter::fastmarch::{DTRANS_MODE_SIGNED, mri_distance_transform};
use larmorx_freesurfer_filter::segment::{
    mri_find_max_segment_number, mri_segment, mri_segment_fill,
};
use larmorx_freesurfer_filter::sobel::mri_sobel;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MAX_INDEX, MGZ_INTENT_UNKNOWN, MRI_SHORT, Mri, mri_alloc};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, Tri, mri_binarize, mri_clear, mri_clone};
use larmorx_freesurfer_volume::arith::{mri_subtract, mri_val_range};
use larmorx_freesurfer_volume::cma::{
    Fourth_Ventricle, Left_Caudate, Left_Inf_Lat_Vent, Left_Lateral_Ventricle, Right_Caudate,
    Right_Inf_Lat_Vent, Right_Lateral_Ventricle, Third_Ventricle, is_caudate, is_lat_vent,
    is_ventricle,
};
use larmorx_freesurfer_volume::labels::mri_max_in_nbhd;
use larmorx_freesurfer_volume::mrihisto::mri_histogram_label;
use larmorx_freesurfer_volume::mriset::{mri_dilate, mri_erode};
use larmorx_freesurfer_volume::resize::mri_set_resolution;
use larmorx_freesurfer_volume::sample::sample_volume;
use larmorx_freesurfer_volume::voxlist::vlst_create;

use crate::blur_ushort::blur_input;
use crate::covar::covariance_determinant;
use crate::gca::{Gca, gca_prior_to_node, gca_template_point_to_prior};
use crate::gcam::{
    CURRENT_POSITIONS, Gcam, SAVED2_POSITIONS, gcam_compute_metric_properties,
    gcam_copy_node_positions,
};
use crate::gcam_energy::{exp_errno, gca_mah_dist};
use crate::gcam_fots::gcam_find_optimal_time_step;
use crate::gcam_gradient::{gcam_compute_rms, gcam_limit_gradient_magnitude, gcam_smooth_gradient};
use crate::gcam_init::{GcLocator, gcam_compute_labels, gcam_compute_max_prior_labels};
use crate::gcam_parms::GcamParms;
use crate::gcam_parms::{GCAM_INTEGRATE_BOTH, GCAM_INTEGRATE_FIXED, GCAM_INTEGRATE_OPTIMAL};
use crate::gcam_register::{
    gcam_check, gcam_show_compressed, ginvalid, log_integration_parms, open_log,
};
use crate::gcam_snapshot::{write_gradient_files, write_snapshot};
use crate::gcam_step::{gcam_apply_gradient, gcam_clear_momentum};
use crate::gcam_terms::{
    gcam_clear_gradient, gcam_jacobian_term, gcam_log_likelihood_term, gcam_smoothness_term,
};
use crate::gcam_unfold::gcam_remove_negative_nodes;
use crate::histoscale::{gca_label_mean, gca_label_var};
use crate::p2s::PriorToSource;
use crate::samples::{
    VoxelReader, gca_find_closest_valid_gc, gca_find_gc, load_vals, prior_to_template_matrix,
    template_to_prior_matrix,
};
use crate::transform::transform_sample_gcam;

/// `DZERO(x)`: `|x| < 1e-15`.
fn dzero(x: f64) -> bool {
    x.abs() < 1e-15
}

/// `FZERO(x)`: `|x| < FLT_EPSILON`.
fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// `printf` of one `double` conversion (the formats here are all supported).
fn cf(fmt: &str, x: f64) -> String {
    format_double(fmt, x).expect("a supported format")
}

/// gcamorph.cpp's `EXP_K`, `DEFAULT_PYRAMID_LEVELS`, `MAX_PYRAMID_LEVELS`.
const EXP_K: f64 = 20.0;
const DEFAULT_PYRAMID_LEVELS: i32 = 3;
const MAX_PYRAMID_LEVELS: i32 = 20;

/// The end of a path that needs code not ported yet: FreeSurfer's context and "not ported yet".
fn not_ported(g: &mut Globals, err: &mut dyn Write, func: &str, what: &str) -> Result<(), Fatal> {
    let msg = format!("{func}: {what} is not ported yet (larmorx)");
    log::error_exit(g, err, ERROR_BADPARM, &msg)
}

/// What the image voxels and the atlas's prior points are mapped through: the morph (its inverse
/// index volumes for the voxels, its current positions for the prior points) and the atlas's
/// matrices (template voxel to prior, prior to template voxel).
struct Maps<'a> {
    gcam: &'a Gcam,
    gca: &'a Gca,
    tal: larmorx_freesurfer_core::affine::AffineMatrix,
    p2t: Matrix,
}

impl Maps<'_> {
    /// `GCAsourceVoxelToPrior` of a morph at the point `(x, y, z)` (`TransformSample`, the
    /// template point to the prior grid rounded): the code (`ERROR_BADPARM` outside the grid) and
    /// the point clamped into it. `GCAsourceVoxelToNode` passes `int`s, `GCAsourceFloatVoxelToPrior`
    /// `float`s (not clamped: its callers drop the point outside).
    fn source_to_prior(
        &self,
        g: &mut Globals,
        err: &mut dyn Write,
        x: f32,
        y: f32,
        z: f32,
    ) -> Result<(i32, [i32; 3]), Fatal> {
        let (_, t) = transform_sample_gcam(g, err, self.gcam, x, y, z)?;
        Ok(gca_template_point_to_prior(g, self.gca, &self.tal, t))
    }

    /// `GCAsourceVoxelToNode` of a morph: [`Self::source_to_prior`] of the voxel, the prior point
    /// (clamped) to its node (the code is always `NO_ERROR`).
    fn source_to_node(
        &self,
        g: &mut Globals,
        err: &mut dyn Write,
        v: [i32; 3],
    ) -> Result<[i32; 3], Fatal> {
        let (_, p) = self.source_to_prior(g, err, v[0] as f32, v[1] as f32, v[2] as f32)?;
        Ok(gca_prior_to_node(g, self.gca, p))
    }
}

/// `GCAcomputeConditionalDensity(gc, vals, ninputs, label)`, noting in `uflow` when its `exp`
/// would set `errno` to `ERANGE` (an underflow to 0).
#[allow(clippy::too_many_arguments)]
pub(crate) fn conditional_density(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gc: &crate::gca::Gc1d,
    vals: &[f32],
    ninputs: i32,
    uflow: &AtomicBool,
) -> Result<f64, Fatal> {
    let dist = gca_mah_dist(g, out, err, gc, vals, ninputs)?;
    let det = covariance_determinant(g, out, err, &gc.covars, ninputs)?;
    let c = libm.pow(2.0 * std::f64::consts::PI, f64::from(ninputs) / 2.0);
    let a = sse::div64(1.0, sse::mul64(c, sse::sqrt64(det)));
    Ok(sse::mul64(
        a,
        exp_errno(libm, sse::mul64(-0.5, dist), uflow),
    ))
}

/// `GCAlabelProbability(mri, gca, transform, x, y, z, label)` of a morph: the node of the point
/// with each coordinate converted to `int` (C's conversion, `GCAsourceVoxelToNode` takes
/// `int`s), the input's values at the point (trilinear), the node's class of `label` (or the
/// nearest valid one when it has none or no training), its density as a `float` (0 without a
/// class).
#[allow(clippy::too_many_arguments)]
fn label_probability(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    maps: &Maps,
    mri: &Mri,
    p: [f32; 3],
    label: i32,
    uflow: &AtomicBool,
) -> Result<f32, Fatal> {
    let v = [
        double_to_int_x86(f64::from(p[0])),
        double_to_int_x86(f64::from(p[1])),
        double_to_int_x86(f64::from(p[2])),
    ];
    let n = maps.source_to_node(g, err, v)?;
    let ninputs = maps.gca.ninputs;
    let mut vals = vec![0f32; ninputs.max(1) as usize];
    load_vals(g, err, mri, p[0], p[1], p[2], &mut vals, ninputs);
    let gc = match gca_find_gc(maps.gca, n[0], n[1], n[2], label) {
        Some(gc) if gc.ntraining != 0 => Some(gc),
        _ => gca_find_closest_valid_gc(g, out, err, maps.gca, n[0], n[1], n[2], label, false)?,
    };
    Ok(match gc {
        None => 0.0,
        Some(gc) => conditional_density(g, out, err, libm, gc, &vals, ninputs, uflow)? as f32,
    })
}

/// `GCAcomputeLabelPosterior(gca, transform, mri, x, y, z, label)` of a morph: the prior of the
/// point (`getGCAPfloat`: none outside the prior grid gives 0); `label`'s share (a `float`) of the
/// sum over the prior's labels of each label's probability ([`label_probability`]) times its
/// prior, `0.01 / total_training` when `label` is not among them (0 without training); the share
/// not divided when the sum is 0 (`FZERO`).
#[allow(clippy::too_many_arguments)]
fn label_posterior(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    maps: &Maps,
    mri: &Mri,
    p: [f32; 3],
    label: i32,
    uflow: &AtomicBool,
) -> Result<f32, Fatal> {
    // load_vals' values are read by nothing here
    let (code, pp) = maps.source_to_prior(g, err, p[0], p[1], p[2])?;
    if code != 0 {
        return Ok(0.0);
    }
    let Some(gcap) = maps.gca.prior(pp[0], pp[1], pp[2]) else {
        return Ok(0.0);
    };
    let mut plabel = if gcap.total_training > 0 {
        (0.01 / f64::from(gcap.total_training)) as f32
    } else {
        0.0
    };
    let mut ptotal = 0.0f32;
    let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
    for n in 0..nl {
        let olabel = i32::from(gcap.labels[n]);
        let prob = label_probability(g, out, err, libm, maps, mri, p, olabel, uflow)?;
        let pr = sse::mul(prob, gcap.priors[n]);
        if olabel == label {
            plabel = pr;
        }
        ptotal = sse::add(ptotal, pr);
    }
    if !fzero(f64::from(ptotal)) {
        plabel = sse::div(plabel, ptotal);
    }
    Ok(plabel)
}

/// `most_likely_label(gcam, transform, xp, yp, zp, mri)`: the label of the prior point (the
/// node's indices taken as the prior's) with the largest posterior at the prior point's image
/// voxel (`GCApriorToSourceVoxelFloat` of the morph: the nearest node's current position), the
/// first one on ties; -1 for a prior without labels.
#[allow(clippy::too_many_arguments)]
fn most_likely_label(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    maps: &Maps,
    mri: &Mri,
    xp: i32,
    yp: i32,
    zp: i32,
    uflow: &AtomicBool,
) -> Result<i32, Fatal> {
    let (mut max_p, mut best_label) = (-1.0f32, -1);
    let Some(gcap) = maps.gca.prior(xp, yp, zp) else {
        return Ok(best_label);
    };
    let pts = PriorToSource::Morph {
        gcam: maps.gcam,
        p2t: &maps.p2t,
    };
    let (_, v) = pts.voxel_float(mri, [xp, yp, zp]);
    let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
    for n in 0..nl {
        let label = i32::from(gcap.labels[n]);
        let p = label_posterior(g, out, err, libm, maps, mri, v, label, uflow)?;
        if p > max_p {
            max_p = p;
            best_label = label;
        }
    }
    Ok(best_label)
}

/// `gcamLabelToMRI(gcam, mri, label)`: the nodes of `label` set to `label` in `mri` (a short
/// volume of the morph's grid, its voxel size the atlas's times the spacing, when none is given).
fn gcam_label_to_mri(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
    mri: Option<Mri>,
    label: i32,
) -> Result<Mri, Fatal> {
    let mut m = match mri {
        Some(m) => m,
        None => grid_volume(g, out, err, gcam)?,
    };
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                if gcam.node(x, y, z).label == label {
                    mri_set_vox_val(g, err, &mut m, x, y, z, 0, label as f32, 0)?;
                }
            }
        }
    }
    Ok(m)
}

/// A short volume of the morph's grid, its voxel size the atlas's times the spacing
/// (`MRIalloc`, `MRIsetResolution`, `MRIreInitCache`).
fn grid_volume(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
) -> Result<Mri, Fatal> {
    let mut m = mri_alloc(g, out, err, gcam.width, gcam.height, gcam.depth, MRI_SHORT)?;
    let sp = gcam.spacing as f32;
    mri_set_resolution(
        g,
        out,
        err,
        &mut m,
        sse::mul(gcam.atlas.xsize, sp),
        sse::mul(gcam.atlas.ysize, sp),
        sse::mul(gcam.atlas.zsize, sp),
    )?;
    Ok(m)
}

/// `GCAMcomputeVentricleExpansionGradient(gcam, mri, mri_vent, navgs)`: the gradient of the
/// nodes the ventricle volume (`mri_vent`, trilinear at the node's position) is above 0 at. The
/// atlas's lateral ventricles' threshold (the mean of the two means plus twice the square root
/// of the mean of the two variances, `float`); the morph's ventricle nodes (lateral, inferior
/// lateral, third and fourth) binarized on the morph's grid, its signed distance transform and
/// that's Sobel gradient. A node not labelled lateral ventricle gets the gradient (moving the
/// ventricles outward); a lateral ventricle node whose input (trilinear) is above the threshold
/// its negative. Other nodes keep theirs. The gradient files of `DIAG_WRITE` with `DIAG_VERBOSE`
/// or `-write_grad` are not ported yet.
#[allow(clippy::too_many_arguments)]
fn ventricle_expansion_gradient(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    mri_vent: &Mri,
    parms: &GcamParms,
) -> Result<(), Fatal> {
    let lh_means = gca_label_mean(g, gca, Left_Lateral_Ventricle);
    let rh_means = gca_label_mean(g, gca, Right_Lateral_Ventricle);
    let lh_var = gca_label_var(g, gca, Left_Lateral_Ventricle);
    let rh_var = gca_label_var(g, gca, Right_Lateral_Ventricle);
    let std = sse::sqrt64(f64::from(sse::add(lh_var[0], rh_var[0])) / 2.0) as f32;
    let thresh = sse::add(
        sse::div(sse::add(lh_means[0], rh_means[0]), 2.0),
        sse::mul(2.0, std),
    );
    let mut atlas = gcam_label_to_mri(g, out, err, gcam, None, Left_Lateral_Ventricle)?;
    for l in [
        Right_Lateral_Ventricle,
        Right_Inf_Lat_Vent,
        Left_Inf_Lat_Vent,
        Third_Ventricle,
        Fourth_Ventricle,
    ] {
        atlas = gcam_label_to_mri(g, out, err, gcam, Some(atlas), l)?;
    }
    mri_binarize(g, out, err, Pair::Same(&mut atlas), 1.0, 0.0, 1.0)?;
    let dist = mri_distance_transform(
        g,
        out,
        err,
        env,
        &atlas,
        None,
        1,
        -1.0,
        DTRANS_MODE_SIGNED,
        None,
    )?
    .into_new()
    .expect("a new distance map");
    drop(atlas);
    let grad = mri_sobel(g, out, err, &dist, None, None)?
        .into_new()
        .expect("a new gradient");
    drop(dist);
    // TIMER_INTERVAL_BEGIN(loop) ... TIMER_INTERVAL_END(loop): the node loop's time on standard
    // output
    let timer = Timer::new();
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let (nx, ny, nz, label) = {
                    let n = gcam.node(x, y, z);
                    (n.x, n.y, n.z, n.label)
                };
                let mut val = 0.0f64;
                sample_volume(g, err, mri_vent, nx, ny, nz, &mut val);
                if val <= 0.0 {
                    // FreeSurfer's branch for unknown nodes beside other labels does nothing
                    continue;
                }
                let sign = if !is_lat_vent(label) {
                    1.0f32
                } else {
                    sample_volume(g, err, mri, nx, ny, nz, &mut val);
                    if val > f64::from(thresh) {
                        -1.0
                    } else {
                        continue;
                    }
                };
                let d = [
                    mri_get_vox_val(g, err, &grad, x, y, z, 0, 0)?,
                    mri_get_vox_val(g, err, &grad, x, y, z, 1, 0)?,
                    mri_get_vox_val(g, err, &grad, x, y, z, 2, 0)?,
                ];
                let n = gcam.node_mut(x, y, z);
                if sign > 0.0 {
                    (n.dx, n.dy, n.dz) = (d[0], d[1], d[2]);
                } else {
                    (n.dx, n.dy, n.dz) = (-d[0], -d[1], -d[2]);
                }
            }
        }
    }
    let _ = writeln!(
        out,
        "{}",
        timer.interval_line(&format!("{BUILD_ROOT}/utils/gcamorph.cpp"), 16792)
    );
    // `static int i`, counted at each call
    g.vent_grad_calls += 1;
    let i = g.vent_grad_calls;
    if (g.gdiag & DIAG_WRITE != 0 && verbose_on(g))
        || (g.gcam_write_grad != 0 && i < 20)
        || g.gcam_write_grad > 1
    {
        write_gradient_files(g, out, err, env, gcam, parms, "", "", i)?;
    }
    Ok(())
}

/// `MRImaxInNbhd(inputs, wsize, x, y, z, 0)` read straight from the volume's buffer (relay 76,
/// speed only: FreeSurfer's loop of `MRIgetVoxVal` calls was the growth's largest cost): the
/// window through the volume's own index tables, the largest value from -1e10 in `double` (NaNs
/// passed over), truncated to `int`. `None` where the library call must answer: a window past the
/// index tables (FS-323) or a maximum outside `int`'s range (FS-12's notices).
fn max_in_nbhd_fast(
    r: &VoxelReader,
    m: &Mri,
    wsize: i32,
    (x, y, z): (i32, i32, i32),
) -> Option<i32> {
    let whalf = (wsize - 1) / 2;
    let tables = [
        (m.xi.as_deref()?, m.vg.width, x),
        (m.yi.as_deref()?, m.vg.height, y),
        (m.zi.as_deref()?, m.vg.depth, z),
    ];
    for (t, n, c) in tables {
        let (lo, hi) = (
            i64::from(c) - i64::from(whalf),
            i64::from(c) + i64::from(whalf),
        );
        let k = lo + i64::from(MAX_INDEX);
        if k < 0
            || hi + i64::from(MAX_INDEX) >= t.len() as i64
            || hi >= i64::from(n) + i64::from(MAX_INDEX)
        {
            return None;
        }
    }
    let (xt, yt, zt) = (tables[0].0, tables[1].0, tables[2].0);
    let mut max_val = -1e10f64;
    for zk in -whalf..=whalf {
        let zi = Mri::index(zt, z + zk);
        for yk in -whalf..=whalf {
            let yi = Mri::index(yt, y + yk);
            for xk in -whalf..=whalf {
                let v = f64::from(r.at(Mri::index(xt, x + xk), yi, zi, 0));
                if v > max_val {
                    max_val = v;
                }
            }
        }
    }
    (max_val < 2147483648.0 && max_val > -2147483649.0).then_some(max_val as i32)
}

/// One pass of `grow_ventricles`: the ventricle volume dilated (into `dilated`, made at the first
/// pass), the border (dilated minus the volume, into `border`), and each border voxel (in the
/// voxel list's order) whose input window of `wsize` has its largest value below `thresh` added
/// to the ventricles; both work volumes cleared. The count added.
#[allow(clippy::too_many_arguments)]
fn grow_pass(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    vent: &mut Mri,
    inputs: &Mri,
    wsize: i32,
    thresh: i32,
    dilated: &mut Option<Mri>,
    border: &mut Option<Mri>,
) -> Result<i32, Fatal> {
    match dilated.as_mut() {
        None => {
            *dilated = Some(
                mri_dilate(g, out, err, Pair::New(vent))?
                    .into_new()
                    .expect("a new dilation"),
            );
        }
        Some(d) => {
            mri_dilate(g, out, err, Pair::Given(vent, d))?;
        }
    }
    let d = dilated.as_ref().expect("made above");
    match border.as_mut() {
        None => {
            *border = Some(
                mri_subtract(g, out, err, Tri::New(d, vent))?
                    .into_new()
                    .expect("a new difference"),
            );
        }
        Some(b) => {
            mri_subtract(g, out, err, Tri::Given(d, vent, b))?;
        }
    }
    let b = border.as_ref().expect("made above");
    let pts: Vec<[i32; 3]> = {
        let vl = vlst_create(g, out, err, b, 1.0, 1.0, None, 0, false)?;
        (0..vl.nvox.max(0) as usize)
            .map(|i| [vl.xi[i], vl.yi[i], vl.zi[i]])
            .collect()
    };
    let mut nadded = 0;
    let reader = VoxelReader::new(inputs);
    for p in pts {
        let fast = reader
            .as_ref()
            .and_then(|r| max_in_nbhd_fast(r, inputs, wsize, (p[0], p[1], p[2])));
        let max = match fast {
            Some(v) => v,
            None => mri_max_in_nbhd(g, err, inputs, wsize, p[0], p[1], p[2], 0)?,
        };
        if max < thresh {
            nadded += 1;
            mri_set_vox_val(g, err, vent, p[0], p[1], p[2], 0, 1.0, 0)?;
        }
    }
    mri_clear(g, err, dilated.as_mut().expect("made above"))?;
    mri_clear(g, err, border.as_mut().expect("made above"))?;
    Ok(nadded)
}

/// `grow_ventricles(mri_vent, mri_inputs, whalf, thresh)`: passes ([`grow_pass`]) with a window
/// of `2 whalf + 1` until one adds nothing, then one pass with each smaller window down to 1;
/// `pass <n> complete, <k> added` after each. The ventricles written as `v.mgz` in the run's
/// folder.
#[allow(clippy::too_many_arguments)]
fn grow_ventricles(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    vent: &mut Mri,
    inputs: &Mri,
    whalf: i32,
    thresh: i32,
) -> Result<(), Fatal> {
    let mut wsize = 2 * whalf + 1;
    let (mut dilated, mut border) = (None, None);
    let mut pass = 0;
    loop {
        let nadded = grow_pass(
            g,
            out,
            err,
            vent,
            inputs,
            wsize,
            thresh,
            &mut dilated,
            &mut border,
        )?;
        let _ = writeln!(out, "pass {pass} complete, {nadded} added");
        pass += 1;
        if nadded <= 0 {
            break;
        }
    }
    wsize -= 1;
    while wsize > 0 {
        let nadded = grow_pass(
            g,
            out,
            err,
            vent,
            inputs,
            wsize,
            thresh,
            &mut dilated,
            &mut border,
        )?;
        let _ = writeln!(out, "pass {pass} complete, {nadded} added");
        pass += 1;
        wsize -= 1;
    }
    mri_write(
        g,
        out,
        err,
        env,
        dir,
        vent,
        "v.mgz",
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    Ok(())
}

/// The ventricles' first estimate on the morph's grid: the nodes labelled a ventricle whose input
/// (trilinear at the node) is at or below `thresh`, each by its prior point's most likely label
/// ([`most_likely_label`]) into one volume per lateral and inferior lateral ventricle, and of each
/// the largest 6-connected segment (`MRIsegment`, `MRIfindMaxSegmentNumber`, `MRIsegmentFill`)
/// set to 1 in the result.
#[allow(clippy::too_many_arguments)]
fn atlas_ventricles(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    maps: &Maps,
    mri: &Mri,
    thresh: f32,
    uflow: &AtomicBool,
) -> Result<Mri, Fatal> {
    let gcam = maps.gcam;
    let mut atlas = grid_volume(g, out, err, gcam)?;
    let clone = |g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write, m: &Mri| {
        mri_clone(g, out, err, m, None).map(|r| r.into_new().expect("a new clone"))
    };
    let mut lhi = clone(g, out, err, &atlas)?;
    let mut rhi = clone(g, out, err, &atlas)?;
    let mut lh = clone(g, out, err, &atlas)?;
    let mut rh = clone(g, out, err, &atlas)?;
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                let mut val = 0.0f64;
                sample_volume(g, err, mri, n.x, n.y, n.z, &mut val);
                if val > f64::from(thresh) || !is_ventricle(n.label) {
                    continue;
                }
                let label = most_likely_label(g, out, err, libm, maps, mri, x, y, z, uflow)?;
                let target = if label == Left_Inf_Lat_Vent {
                    &mut lhi
                } else if label == Right_Inf_Lat_Vent {
                    &mut rhi
                } else if label == Left_Lateral_Ventricle {
                    &mut lh
                } else if label == Right_Lateral_Ventricle {
                    &mut rh
                } else {
                    continue;
                };
                mri_set_vox_val(g, err, target, x, y, z, 0, 1.0, 0)?;
            }
        }
    }
    // the prior points' densities set errno before the segments' messages
    if uflow.load(Ordering::Relaxed) {
        g.errno = ERANGE;
    }
    for m in [&lh, &rh, &rhi, &lhi] {
        let mseg = mri_segment(g, out, err, m, 1.0, 1.0)?;
        let n = mri_find_max_segment_number(&mseg);
        mri_segment_fill(g, out, err, &mseg, m, n, Some(&mut atlas), 1.0)?;
    }
    Ok(atlas)
}

/// The atlas-based threshold and its message: the mean of the lateral ventricles' means and the
/// caudates' means (`float` sums halved), their mean the threshold (`float`); the ventricles'
/// standard deviation the square root of the mean of the two variances (a `float`, also kept as
/// `std`), the caudates' likewise (`double`).
struct AtlasThreshold {
    thresh: f32,
    std: f32,
    vmean: f64,
    vsigma: f64,
    cmean: f64,
    csigma: f64,
}

fn atlas_threshold(g: &mut Globals, out: &mut dyn Write, gca: &Gca) -> AtlasThreshold {
    let lh_means = gca_label_mean(g, gca, Left_Lateral_Ventricle);
    let rh_means = gca_label_mean(g, gca, Right_Lateral_Ventricle);
    let rh_var = gca_label_var(g, gca, Right_Lateral_Ventricle);
    let lh_var = gca_label_var(g, gca, Left_Lateral_Ventricle);
    let cmeans_lh = gca_label_mean(g, gca, Left_Caudate);
    let cmeans_rh = gca_label_mean(g, gca, Right_Caudate);
    let cmean = f64::from(sse::div(sse::add(cmeans_lh[0], cmeans_rh[0]), 2.0));
    let vmean = f64::from(sse::div(sse::add(lh_means[0], rh_means[0]), 2.0));
    let thresh = sse::div64(sse::add64(vmean, cmean), 2.0) as f32;
    let std = sse::sqrt64(f64::from(sse::add(lh_var[0], rh_var[0])) / 2.0) as f32;
    let vsigma = f64::from(std);
    let rh_var = gca_label_var(g, gca, Right_Caudate);
    let lh_var = gca_label_var(g, gca, Left_Caudate);
    let csigma = sse::sqrt64(f64::from(sse::add(lh_var[0], rh_var[0])) / 2.0);
    let _ = writeln!(
        out,
        "using threshold {} from atlas ventricle ({} +- {}) and caudate ({} +- {}) distributions for initial ventricular estimate",
        cf("%2.1f", f64::from(thresh)),
        cf("%2.1f", vmean),
        cf("%2.1f", vsigma),
        cf("%2.1f", cmean),
        cf("%2.1f", csigma)
    );
    AtlasThreshold {
        thresh,
        std,
        vmean,
        vsigma,
        cmean,
        csigma,
    }
}

/// The image's histograms and first ventricle estimate: at each input voxel the labels of its
/// node (`GCAsourceVoxelToNode` through the morph's inverse) and their densities at the voxel's
/// values (`GCAcomputeVoxelLikelihoods`); the voxel's value added to the ventricles' histogram when
/// the most likely is a ventricle, to the caudates' when a caudate; then the voxel marked in the
/// ventricle volume (a clone of the input) when its prior point lies on the grid, is 1 in the
/// atlas's estimate and its value is at or below `thresh`. One mapping serves both lookups
/// (FreeSurfer maps the same point twice, without a side effect once the morph is inverted).
#[allow(clippy::too_many_arguments)]
fn image_histograms(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    maps: &Maps,
    mri: &Mri,
    atlas: &Mri,
    thresh: f32,
    hv: &mut Histogram,
    hc: &mut Histogram,
    uflow: &AtomicBool,
) -> Result<Mri, Fatal> {
    let mut vent = mri_clone(g, out, err, mri, None)?
        .into_new()
        .expect("a new clone");
    let gca = maps.gca;
    let ninputs = gca.ninputs;
    let mut vals = vec![0f32; ninputs.max(1) as usize];
    for x in 0..mri.vg.width {
        for y in 0..mri.vg.height {
            for z in 0..mri.vg.depth {
                let (code, p) = maps.source_to_prior(g, err, x as f32, y as f32, z as f32)?;
                let n = gca_prior_to_node(g, gca, p);
                load_vals(
                    g, err, mri, x as f32, y as f32, z as f32, &mut vals, ninputs,
                );
                let gcan = gca.node(n[0], n[1], n[2]);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                let (mut max_label, mut lmax) = (-1i32, -100000.0f64);
                for k in 0..nl {
                    let l = conditional_density(
                        g,
                        out,
                        err,
                        libm,
                        &gcan.gcs[k],
                        &vals,
                        ninputs,
                        uflow,
                    )?;
                    if l > lmax {
                        lmax = l;
                        max_label = i32::from(gcan.labels[k]);
                    }
                }
                let v = mri_get_vox_val(g, err, mri, x, y, z, 0, 0)?;
                if is_ventricle(max_label) {
                    histo_add_sample(g, hv, v, -1.0, -1.0);
                }
                if is_caudate(max_label) {
                    histo_add_sample(g, hc, v, -1.0, -1.0);
                }
                if code != 0 {
                    continue;
                }
                if mri_get_vox_val(g, err, atlas, p[0], p[1], p[2], 0, 0)? > 0.0 && v <= thresh {
                    mri_set_vox_val(g, err, &mut vent, x, y, z, 0, 1.0, 0)?;
                }
            }
        }
    }
    if uflow.load(Ordering::Relaxed) {
        g.errno = ERANGE;
    }
    Ok(vent)
}

/// The log line of a step (`%04d: dt=%2.6f, rms=%2.3f (%2.3f%%), neg=%d, invalid=%d, PA,
/// navgs=%d`), to the log and with `DIAG_SHOW` to standard output.
#[allow(clippy::too_many_arguments)]
fn step_line(
    g: &Globals,
    out: &mut dyn Write,
    log: &mut Option<Box<dyn Write>>,
    t: i32,
    dt: f64,
    rms: f64,
    pct: f64,
    gcam: &Gcam,
    navgs: i32,
) {
    let line = format!(
        "{:04}: dt={}, rms={} ({}%), neg={}, invalid={}, PA, navgs={}",
        t,
        fmt_f(dt, 2, 6),
        fmt_f(rms, 2, 3),
        fmt_f(pct, 2, 3),
        gcam.neg,
        ginvalid(gcam),
        navgs
    );
    if let Some(fp) = log.as_mut() {
        let _ = writeln!(fp, "{line}");
        let _ = fp.flush();
    }
    if g.gdiag & DIAG_SHOW != 0 {
        let _ = writeln!(out, "{line}");
    }
}

/// `GCAMregisterVentricles(gcam, mri, parms)`: the morph's ventricles registered to the image's
/// (`mri_ca_register -bigventricles`, three calls).
///
/// The input blurred by `sigma` (`MRIconvolveGaussian`; FS-1486 for an unsigned 16-bit input).
/// The atlas's threshold ([`atlas_threshold`]), the atlas's ventricle estimate
/// ([`atlas_ventricles`]; `ventricles.atlas.mgz` with `DIAG_WRITE`), the image's histograms and
/// estimate ([`image_histograms`]). The histograms' robust Gaussian fits (`HISTOrobustGaussianFit`
/// at 0.1; their smoothed copies plotted with `DIAG_WRITE`) give a new threshold: when the
/// caudates' mean is below the ventricles' mean plus two deviations, the smaller of that mean
/// plus three deviations and `(3 vmean + 2 cmean) / 5` with the atlas's caudate mean (`caudate
/// distribution could not be robustly estimated ...`), else the deviations' weighted mean of the
/// two means (`using robust Gaussian fitting ...`); kept when below the atlas threshold plus four
/// deviations, else that (`reducing threshold to ...`). The estimate eroded, grown with windows 7
/// and 9 ([`grow_ventricles`], the threshold converted to `int`), its histogram
/// (`MRIhistogramLabel`; `ventricles.image.mgz` and its plot with `DIAG_WRITE`).
///
/// Then the descent: `min_sigma` 0.4 when 0, `exp_k` and the levels as `GCAMregister` sets them;
/// with `DIAG_WRITE` the log (`expanding ventricular system` and the parameters: the caller's,
/// `log_fp`, FreeSurfer's `parms->log_fp`, when it gives one, else `<base_name>.log` opened as
/// `GCAMregister` opens it; without `DIAG_WRITE` the caller's is dropped); the node labels
/// (relabelled from the input when `relabel_avgs >= navgs` and relabelling, else the most likely
/// priors). `pass 1 of ventricular alignment`, then for `navgs` from its value down to 0 (each a
/// quarter of the last; after the level at `min_avgs` or below none more), the smoothness weight
/// the original over `sqrt(navgs) + 1`, steps until the RMS change is at or below the tolerance:
/// the positions saved, the gradient (the expansion gradient, log-likelihood, smoothness,
/// L-smoothness, spring and Jacobian terms, the magnitude limit, the smoothing over `navgs`), the
/// optimal time step from `(sqrt(navgs) + 1) dt` (0: fixed steps of that size for the rest of the
/// level), the step, the folds removed (`unfolding failed ...` and the saved positions back when
/// some remain), the RMS: an increase undoes the step (`rms increased (dt=...) - undoing
/// step...`) and ends the level. `end_rms <%2.3f>, pct change = <%2.1f>%`; `navgs`, `sigma` and
/// the smoothness weight set back (the time step is not: the next call starts from the last
/// one), `start_t` advanced by the steps; `ventricular registration complete` (and the log
/// closed).
#[allow(clippy::too_many_arguments)]
pub fn gcam_register_ventricles(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gcam: &mut Gcam,
    gca: &Gca,
    loc: &GcLocator,
    mri: &Mri,
    parms: &mut GcamParms,
    log_fp: Option<Box<dyn Write>>,
) -> Result<i32, Fatal> {
    let libm = Libm::quiet(g.mode());
    let kernel = mri_gaussian1d(g, out, err, parms.sigma as f32, 100)?;
    let mri_smooth = blur_input(
        g,
        out,
        err,
        mri,
        &kernel,
        "GCAMregisterVentricles' blurred input",
    )?;
    drop(kernel);
    let at = atlas_threshold(g, out, gca);
    let mut thresh = at.thresh;
    let std = at.std;
    let (mut vmean, mut vsigma, mut cmean, mut csigma) = (at.vmean, at.vsigma, at.cmean, at.csigma);

    let p2t = prior_to_template_matrix(g, out, err, gca)?;
    let uflow = AtomicBool::new(false);
    let (mut vent, mut hv, mut hc) = {
        let maps = Maps {
            gcam,
            gca,
            tal: template_to_prior_matrix(gca),
            p2t,
        };
        let mut atlas = atlas_ventricles(g, out, err, &libm, &maps, mri, thresh, &uflow)?;
        if g.gdiag & DIAG_WRITE != 0 {
            let _ = writeln!(out, "writing ventricular labels to ventricles.atlas.mgz");
            mri_write(
                g,
                out,
                err,
                env,
                dir,
                &mut atlas,
                "ventricles.atlas.mgz",
                None,
                MGZ_INTENT_UNKNOWN,
            )?;
        }
        let (_, _fmin, fmax) = mri_val_range(g, err, mri)?;
        let nbins = double_to_int_x86(f64::from(fmax.ceil()));
        let mut hv = histo_alloc(g, err, nbins)?;
        let nb = hv.nbins;
        histo_init(g, err, Some(&mut hv), nb, 0.0, f64::from(nb - 1))?;
        let mut hc = histo_alloc(g, err, nbins)?;
        let nb = hc.nbins;
        histo_init(g, err, Some(&mut hc), nb, 0.0, f64::from(nb - 1))?;
        let uflow2 = AtomicBool::new(false);
        let vent = image_histograms(
            g, out, err, &libm, &maps, mri, &atlas, thresh, &mut hv, &mut hc, &uflow2,
        )?;
        (vent, hv, hc)
    };
    let fit = histo_robust_gaussian_fit(g, err, dir, &mut hv, 0.1)?;
    if let Some(m) = fit.1 {
        vmean = m;
    }
    if let Some(s) = fit.2 {
        vsigma = s;
    }
    let fit = histo_robust_gaussian_fit(g, err, dir, &mut hc, 0.1)?;
    if let Some(m) = fit.1 {
        cmean = m;
    }
    if let Some(s) = fit.2 {
        csigma = s;
    }
    if g.gdiag & DIAG_WRITE != 0 {
        let hvs = histo_smooth(g, &hv, None, 2.0).into_new().expect("a copy");
        let hcs = histo_smooth(g, &hc, None, 2.0).into_new().expect("a copy");
        histo_plot(&hv, dir, "h.vent.plt");
        histo_plot(&hvs, dir, "hs.vent.plt");
        histo_plot(&hc, dir, "h.caudate.plt");
        histo_plot(&hcs, dir, "hs.caudate.plt");
    }
    let new_thresh: f32;
    if cmean < sse::add64(vmean, sse::mul64(2.0, vsigma)) {
        // the caudates' mean must be wrong: the atlas's
        let cmeans_lh = gca_label_mean(g, gca, Left_Caudate);
        let cmeans_rh = gca_label_mean(g, gca, Right_Caudate);
        cmean = f64::from(sse::div(sse::add(cmeans_lh[0], cmeans_rh[0]), 2.0));
        let a = sse::add64(vmean, sse::mul64(3.0, vsigma));
        let b = sse::div64(
            sse::add64(sse::mul64(3.0, vmean), sse::mul64(2.0, cmean)),
            5.0,
        );
        new_thresh = (if a < b { a } else { b }) as f32;
        let _ = writeln!(
            out,
            "caudate distribution could not be robustly estimated - using atlas caudate ({}) and ventricle density ({} + 2*{}) to set threshold {}",
            cf("%2.1f", cmean),
            cf("%2.1f", vmean),
            cf("%2.1f", vsigma),
            cf("%2.1f", f64::from(new_thresh))
        );
    } else {
        new_thresh = sse::div64(
            sse::add64(sse::mul64(csigma, vmean), sse::mul64(vsigma, cmean)),
            sse::add64(csigma, vsigma),
        ) as f32;
        let _ = writeln!(
            out,
            "using robust Gaussian fitting - new thresh at {} (V: {} +- {}, C: {} +- {}, )",
            cf("%2.1f", f64::from(new_thresh)),
            cf("%2.1f", vmean),
            cf("%2.1f", vsigma),
            cf("%2.1f", cmean),
            cf("%2.1f", csigma)
        );
    }
    // a sanity check: not too large, and the caudate still findable with huge ventricles
    let limit = sse::add(thresh, sse::mul(4.0, std));
    if new_thresh < limit {
        thresh = new_thresh;
    } else {
        thresh = limit;
        let _ = writeln!(
            out,
            "reducing threshold to {}",
            cf("%2.1f", f64::from(thresh))
        );
    }
    mri_erode(g, out, err, Pair::Same(&mut vent))?;
    let ithresh = double_to_int_x86(f64::from(thresh));
    grow_ventricles(g, out, err, env, dir, &mut vent, mri, 3, ithresh)?;
    grow_ventricles(g, out, err, env, dir, &mut vent, mri, 4, ithresh)?;
    drop(hv);
    let hv2 = mri_histogram_label(g, err, mri, &vent, 1, 0)?;
    if g.gdiag & DIAG_WRITE != 0 {
        let _ = writeln!(out, "writing ventricular labels to ventricles.image.mgz");
        mri_write(
            g,
            out,
            err,
            env,
            dir,
            &mut vent,
            "ventricles.image.mgz",
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
        histo_plot(&hv2, dir, "h.vent2.plt");
    }
    drop((hc, hv2));
    if fzero(parms.min_sigma) {
        parms.min_sigma = 0.4;
    }
    let orig_dt = parms.dt;
    let l_orig_smooth = parms.l_smoothness;
    if dzero(parms.exp_k) {
        parms.exp_k = EXP_K;
    }
    if parms.levels < 0 {
        parms.levels = DEFAULT_PYRAMID_LEVELS;
    } else if parms.levels >= MAX_PYRAMID_LEVELS {
        parms.levels = MAX_PYRAMID_LEVELS;
    }
    gcam.exp_k = parms.exp_k;
    let mut log = if g.gdiag & DIAG_WRITE != 0 {
        let mut f = log_fp.or_else(|| open_log(dir, parms).map(|f| Box::new(f) as Box<dyn Write>));
        if let Some(fp) = f.as_mut() {
            let _ = writeln!(fp, "expanding ventricular system");
            log_integration_parms(fp, parms);
        }
        f
    } else {
        None
    };
    if g.gdiag & DIAG_SHOW != 0 {
        log_integration_parms(out, parms);
    }
    let base_sigma = parms.sigma;
    if parms.relabel_avgs >= parms.navgs && parms.relabel != 0 {
        gcam_compute_labels(g, out, err, gcam, Some(gca), mri, loc)?;
    } else {
        gcam_compute_max_prior_labels(g, out, err, gcam, Some(gca), loc)?;
    }
    let tol = parms.tol;
    if parms.write_iterations != 0 && g.gdiag & DIAG_WRITE != 0 && parms.start_t == 0 {
        write_snapshot(g, out, err, env, gcam, gca, mri, parms, 0)?;
    }
    let mut n = 0i32;
    let passno = 1;
    let _ = writeln!(out, "pass {passno} of ventricular alignment");
    if let Some(fp) = log.as_mut() {
        let _ = writeln!(
            fp,
            "ventricle registration, pass {passno} of ventricular alignment"
        );
    }
    let start_rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
    let navgs = parms.navgs;
    let mut fixed_steps = 0;
    while parms.navgs >= 0 {
        parms.l_smoothness = l_orig_smooth / (f64::from(parms.navgs).sqrt() + 1.0);
        let mut which = if parms.integration_type == GCAM_INTEGRATE_OPTIMAL
            || parms.integration_type == GCAM_INTEGRATE_BOTH
        {
            GCAM_INTEGRATE_OPTIMAL
        } else {
            GCAM_INTEGRATE_FIXED
        };
        let mut last_rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
        if parms.start_t == 0 && n == 0 {
            step_line(
                g,
                out,
                &mut log,
                parms.start_t,
                0.0,
                last_rms,
                0.0,
                gcam,
                navgs,
            );
        }
        loop {
            gcam_copy_node_positions(g, err, gcam, CURRENT_POSITIONS, SAVED2_POSITIONS);
            gcam_clear_gradient(gcam);
            ventricle_expansion_gradient(g, out, err, env, gcam, gca, mri, &vent, parms)?;
            gcam_log_likelihood_term(
                g,
                out,
                err,
                gcam,
                gca,
                mri,
                &mri_smooth,
                parms.l_log_likelihood,
            )?;
            gcam_smoothness_term(g, out, gcam, parms.l_smoothness);
            if !dzero(parms.l_lsmoothness) {
                not_ported(g, err, "GCAMregisterVentricles", "gcamLSmoothnessTerm")?;
            }
            if !dzero(parms.l_spring) {
                not_ported(g, err, "GCAMregisterVentricles", "gcamSpringTerm")?;
            }
            gcam_jacobian_term(g, out, err, gcam, parms.l_jacobian, parms.ratio_thresh);
            gcam_limit_gradient_magnitude(g, out, err, gcam, gca, parms, mri)?;
            gcam_smooth_gradient(g, out, err, gcam, parms.navgs)?;
            let scaled = (f64::from(parms.navgs).sqrt() + 1.0) * orig_dt;
            let min_dt;
            if which == GCAM_INTEGRATE_OPTIMAL {
                parms.dt = scaled;
                let m = gcam_find_optimal_time_step(g, out, err, env, gcam, gca, parms, mri)?;
                if fzero(m) {
                    // a momentum step
                    fixed_steps += 1;
                    which = GCAM_INTEGRATE_FIXED;
                    parms.dt = scaled;
                    min_dt = scaled;
                } else {
                    fixed_steps = 0;
                    min_dt = m;
                }
                parms.dt = min_dt;
            } else {
                fixed_steps += 1;
                parms.dt = scaled;
                min_dt = scaled;
            }
            gcam_apply_gradient(g, out, gcam, parms);
            gcam_compute_metric_properties(g, out, err, env, gcam)?;
            gcam_check(g, out, err, env, gcam)?;
            if parms.constrain_jacobian != 0 {
                not_ported(g, err, "GCAMregisterVentricles", "gcamConstrainJacobian")?;
            }
            if g.gdiag & DIAG_SHOW != 0 {
                gcam_show_compressed(g, out, err, env, gcam, None)?;
            }
            gcam_remove_negative_nodes(g, out, err, env, gcam, gca, mri, parms)?;
            if gcam.neg > 0 {
                let _ = writeln!(
                    out,
                    "---------- unfolding failed - restoring original position --------------------"
                );
                gcam_copy_node_positions(g, err, gcam, SAVED2_POSITIONS, CURRENT_POSITIONS);
                gcam_compute_metric_properties(g, out, err, env, gcam)?;
            }
            if parms.uncompress != 0 {
                not_ported(
                    g,
                    err,
                    "GCAMregisterVentricles",
                    "gcamRemoveCompressedNodes",
                )?;
            }
            let rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
            let pct_change = 100.0 * (last_rms - rms) / last_rms;
            if pct_change < 0.0 {
                let _ = writeln!(
                    out,
                    "rms increased (dt={}) - undoing step...",
                    fmt_f(min_dt, 2, 4)
                );
                gcam_copy_node_positions(g, err, gcam, SAVED2_POSITIONS, CURRENT_POSITIONS);
                gcam_compute_metric_properties(g, out, err, env, gcam)?;
                gcam_clear_momentum(gcam);
                // `continue` in FreeSurfer's do-while: the test `pct_change > tol` ends the level
                break;
            }
            if pct_change < 2.0 * tol
                && parms.integration_type == GCAM_INTEGRATE_BOTH
                && fixed_steps > 5
            {
                let _ = writeln!(out, "switching integration type back to optimal");
                which = GCAM_INTEGRATE_OPTIMAL;
            }
            if parms.write_iterations > 0
                && (n + 1) % parms.write_iterations == 0
                && g.gdiag & DIAG_WRITE != 0
            {
                let t = parms.start_t + n + 1;
                write_snapshot(g, out, err, env, gcam, gca, mri, parms, t)?;
            }
            last_rms = rms;
            step_line(
                g,
                out,
                &mut log,
                parms.start_t + n + 1,
                min_dt,
                rms,
                pct_change,
                gcam,
                parms.navgs,
            );
            n += 1;
            if pct_change <= tol {
                break;
            }
        }
        if parms.navgs <= parms.min_avgs {
            break;
        }
        parms.navgs /= 4;
    }
    let end_rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
    let pct = 100.0 * (start_rms - end_rms) / (start_rms + end_rms);
    let _ = writeln!(
        out,
        "end_rms {}, pct change = {}%",
        fmt_f(end_rms, 2, 3),
        fmt_f(pct, 2, 1)
    );
    if let Some(fp) = log.as_mut() {
        let _ = writeln!(
            fp,
            "end_rms {}, pct change = {}%",
            fmt_f(end_rms, 2, 3),
            fmt_f(pct, 2, 1)
        );
    }
    parms.navgs = navgs;
    parms.sigma = base_sigma;
    parms.l_smoothness = l_orig_smooth;
    parms.start_t += n;
    let _ = writeln!(out, "ventricular registration complete");
    if let Some(fp) = log.as_mut() {
        let _ = writeln!(fp, "ventricular registration complete");
    }
    Ok(0)
}
