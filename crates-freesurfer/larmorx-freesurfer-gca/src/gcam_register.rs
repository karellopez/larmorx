// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! One level of `mri_ca_register`'s registration (track A's relay 66; wave 3.3): from
//! gcamorph.cpp `GCAMregisterLevel` (4650), `log_integration_parms` (4564), `gcamCheck` (12517),
//! `gcamShowCompressed` (12451), `GCAMcountCompressedNodes` (11557) and the start of
//! `GCAMremoveNegativeNodes` (9638).
//!
//! The paths a default `mri_ca_register` run takes are ported whole; those that need code not
//! ported yet (the lattice's uncompression, `-uncompress`; the removal of folds left after the
//! time step is halved; the snapshots and histograms of `-w`; the Jacobian constraint) end the
//! program with FreeSurfer's context and "not ported yet".

use std::io::Write;
use std::time::Instant;

use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_mri::mri::Mri;

use crate::gca::Gca;
use crate::gcam::{
    CURRENT_POSITIONS, GCAM_AREA_INVALID, GCAM_POSITION_INVALID, Gcam, SAVED2_POSITIONS,
    gcam_compute_metric_properties, gcam_compute_original_properties, gcam_copy_node_positions,
};
use crate::gcam_energy::{GCAM_BINARY_ZERO, GCAM_IGNORE_LIKELIHOOD, GCAM_LABEL_NODE};
use crate::gcam_fots::gcam_find_optimal_time_step;
use crate::gcam_gradient::{gcam_compute_gradient, gcam_compute_rms};
use crate::gcam_label::gcam_remove_status;
use crate::gcam_parms::{
    GCAM_INTEGRATE_BOTH, GCAM_INTEGRATE_FIXED, GCAM_INTEGRATE_OPTIMAL, GcamParms,
};
use crate::gcam_step::{gcam_apply_gradient, gcam_clear_momentum, gcam_undo_gradient};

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

/// The end of a path that needs code not ported yet: FreeSurfer's context and "not ported yet".
fn not_ported(g: &mut Globals, err: &mut dyn Write, what: &str) -> Result<(), Fatal> {
    let msg = format!("GCAMregisterLevel: {what} is not ported yet (larmorx)");
    log::error_exit(g, err, ERROR_BADPARM, &msg)
}

/// `log_integration_parms(fp, parms)`: the nonzero coefficients (`DZERO`), each `name=<v> ` with
/// two decimals (the elastic one with its Lamé constants), then on a new line the tolerance, time
/// step, `exp_k`, momentum, levels, iterations, label distance, averages, sigma, integration type,
/// relabelling and `neg=no` (`noneg` above 0), `yes` (0) or `yes+` (below 0).
pub fn log_integration_parms(fp: &mut dyn Write, parms: &GcamParms) {
    let mut s = String::new();
    if !dzero(parms.l_elastic) {
        s += &format!(
            "l_elastic={}, lambda={}, mu={} ",
            fmt_f(parms.l_elastic, 2, 2),
            fmt_f(parms.lame_lambda, 2, 2),
            fmt_f(parms.lame_mu, 2, 2)
        );
    }
    for (c, name) in [
        (parms.l_binary, "l_binary"),
        (parms.l_dtrans, "l_dtrans"),
        (parms.l_area_intensity, "l_area_intensity"),
        (parms.l_map, "l_map"),
        (parms.l_area_smoothness, "l_area_smoothness"),
        (parms.l_expansion, "l_expansion"),
        (parms.l_jacobian, "l_jacobian"),
        (parms.l_label, "l_label"),
        (parms.l_distance, "l_dist"),
        (parms.l_log_likelihood, "l_log_likelihood"),
        (parms.l_multiscale, "l_multiscale"),
        (parms.l_smoothness, "l_smoothness"),
        (parms.l_area, "l_area"),
    ] {
        if !dzero(c) {
            s += &format!("{name}={} ", fmt_f(c, 2, 2));
        }
    }
    let neg = if parms.noneg > 0 {
        "no"
    } else if parms.noneg == 0 {
        "yes"
    } else {
        "yes+"
    };
    s += &format!(
        "\ntol={}, dt={}, exp_k={}, momentum={}, levels={}, niter={}, lbl_dist={}, avgs={}, \
         sigma={},type={}, relabel={}, neg={neg}\n",
        cf("%2.2e", parms.tol),
        cf("%2.2e", parms.dt),
        fmt_f(parms.exp_k, 2, 1),
        fmt_f(f64::from(parms.momentum), 2, 2),
        parms.levels,
        parms.niterations,
        fmt_f(parms.label_dist, 2, 2),
        parms.navgs,
        fmt_f(parms.sigma, 2, 1),
        parms.integration_type,
        parms.relabel
    );
    let _ = fp.write_all(s.as_bytes());
}

/// `GCAMcountCompressedNodes(gcam, min_ratio)`: the metric properties computed, then the nodes
/// not invalid (area or position) with an area over its original one (each original not 0 by
/// `DZERO`; the ratio in `float`) below `min_ratio`.
pub fn gcam_count_compressed_nodes(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    min_ratio: f32,
) -> Result<i32, Fatal> {
    gcam_compute_metric_properties(g, out, err, env, gcam)?;
    let mut n = 0;
    for node in &gcam.nodes {
        if node.invalid == GCAM_AREA_INVALID || node.invalid == GCAM_POSITION_INVALID {
            continue;
        }
        let mut compressed = false;
        if !dzero(f64::from(node.orig_area1)) && node.area1 / node.orig_area1 < min_ratio {
            compressed = true;
        }
        if !dzero(f64::from(node.orig_area2)) && node.area2 / node.orig_area2 < min_ratio {
            compressed = true;
        }
        if compressed {
            n += 1;
        }
    }
    Ok(n)
}

/// `gcamShowCompressed(gcam, fp)`: the compressed counts at ratios 0.5, 0.25, 0.1 and 0.025
/// ([`gcam_count_compressed_nodes`]), printed when any is not 0; their sum returned.
pub fn gcam_show_compressed(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    fp: Option<&mut dyn Write>,
) -> Result<i32, Fatal> {
    let mut n = [0i32; 4];
    for (k, r) in [0.5f32, 0.25, 0.1, 0.025].into_iter().enumerate() {
        n[k] = gcam_count_compressed_nodes(g, out, err, env, gcam, r)?;
    }
    if n.iter().any(|&c| c != 0) {
        let line = format!(
            "{} nodes compressed > 0.5, {} > 0.25, {} > .1, {} > 0.025\n",
            n[0], n[1], n[2], n[3]
        );
        match fp {
            Some(fp) => {
                let _ = fp.write_all(line.as_bytes());
            }
            None => {
                let _ = out.write_all(line.as_bytes());
            }
        }
    }
    Ok(n.iter().sum())
}

/// `gcamCheck(gcam, mri)`: nothing without `GCAM_CHECK` in the environment. With it, the
/// original properties computed ([`gcam_compute_original_properties`]: the metric properties of
/// the original positions), the mean original area (`float`) of the nodes with a label, not
/// binary-zero and not area-invalid (both areas each), and the first node with a label and not
/// binary-zero whose original areas differ from it by more than 1 % printed: `node(<x>, <y>,
/// <z>): orig areas (<a1>, <a2>, <a>), should be <mean>`.
pub fn gcam_check(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
) -> Result<(), Fatal> {
    if env.get("GCAM_CHECK").is_none() {
        return Ok(());
    }
    gcam_compute_original_properties(g, out, err, env, gcam)?;
    let mut num = 0i32;
    let mut orig_area = 0.0f32;
    for n in &gcam.nodes {
        if n.label == 0 || n.status & GCAM_BINARY_ZERO != 0 || n.invalid == GCAM_AREA_INVALID {
            continue;
        }
        num += 2;
        orig_area += n.orig_area1 + n.orig_area2;
    }
    if num == 0 {
        return Ok(());
    }
    orig_area /= num as f32;
    let lim = 0.01 * f64::from(orig_area);
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                if n.label == 0 || n.status & GCAM_BINARY_ZERO != 0 {
                    continue;
                }
                let dif1 = (n.orig_area1 - orig_area).abs();
                let dif2 = (n.orig_area2 - orig_area).abs();
                if f64::from(dif1) > lim || f64::from(dif2) > lim {
                    let _ = writeln!(
                        out,
                        "node({x}, {y}, {z}): orig areas ({}, {}, {}), should be {}",
                        fmt_f(f64::from(n.orig_area1), 2, 3),
                        fmt_f(f64::from(n.orig_area2), 2, 3),
                        fmt_f(f64::from(n.orig_area), 2, 3),
                        fmt_f(f64::from(orig_area), 2, 3)
                    );
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// `GCAMremoveNegativeNodes(gcam, mri, parms)`: nothing when the morph has no folded node; the
/// removal of folds itself (`GCAMremoveSingularitiesAndReadWarpFromMRI` and the Jacobian-only
/// descent) is not ported yet.
pub fn gcam_remove_negative_nodes(
    g: &mut Globals,
    err: &mut dyn Write,
    gcam: &Gcam,
) -> Result<(), Fatal> {
    if gcam.neg <= 0 {
        return Ok(());
    }
    log::error_exit(
        g,
        err,
        ERROR_BADPARM,
        "GCAMremoveNegativeNodes: the removal of folds is not ported yet (larmorx)",
    )
}

/// gcamorph.cpp's `Ginvalid` after the last metric properties of the morph as it stands: its
/// nodes with an invalid position or area (each counted once).
fn ginvalid(gcam: &Gcam) -> i32 {
    gcam.nodes.iter().filter(|n| n.invalid != 0).count() as i32
}

/// `(sqrt(navgs) + 1.0f) * dt`: the time step a search starts around.
fn scaled_dt(navgs: i32, dt: f64) -> f64 {
    (f64::from(navgs).sqrt() + 1.0) * dt
}

/// `GCAMregisterLevel(gcam, mri, mri_smooth, parms)`: the descent at one level of smoothing.
///
/// The momentum cleared; with a log (`log`, FreeSurfer's `parms->log_fp`) the voxel thickness,
/// averages and relabelling, then the integration parameters ([`log_integration_parms`], also on
/// standard output with `DIAG_SHOW`). The label-node and ignore-likelihood marks removed, the
/// first RMS printed (`GCAMRegisterLevel(): init RMS <%g>`) and logged (`0000: dt=0.000, ...`).
///
/// Then up to `niterations` steps from `start_t`: the marks removed, the gradient
/// ([`gcam_compute_gradient`]); with the optimal integration (or both, while it is the optimal
/// turn) the time step searched from `(sqrt(navgs) + 1) * dt` ([`gcam_find_optimal_time_step`]),
/// with the fixed one that step itself (both: twice the small steps allowed and half the
/// tolerance on the fixed turn). The positions saved, the step taken, the metric properties
/// computed; with folds and `noneg` 1 the step taken again from the saved positions without
/// momentum, halving the time step while folds remain (at most 51 halvings, then the saved
/// positions back). The folds left are removed ([`gcam_remove_negative_nodes`]) with `noneg` 0
/// or more. The new RMS and its percentage change; a change of 0 or less undoes the step (and
/// ends the level unless uncompressing). A change below the tolerance while not increasing
/// counts a small step: enough of them (or no gain) switch the integration type with both, or end
/// the level (two switches without a good step, or with one type); a change at the tolerance or
/// more is a good step. Each step prints an empty line (with `Gdiag`, first the step's
/// `#GCMRL#` line with its timings) and logs its line. `start_t` advances by the steps taken;
/// the time step is set back.
#[allow(clippy::too_many_arguments)]
pub fn gcam_register_level(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    mri_smooth: &Mri,
    parms: &mut GcamParms,
    mut log: Option<&mut dyn Write>,
) -> Result<i32, Fatal> {
    let mut which = if parms.integration_type == GCAM_INTEGRATE_FIXED {
        GCAM_INTEGRATE_FIXED
    } else {
        GCAM_INTEGRATE_OPTIMAL
    };
    let mut max_small = parms.nsmall;
    gcam_clear_momentum(gcam);
    let orig_dt = parms.dt;
    let mut nsmall = 0;
    let mut pct_change = 0.0f64;
    let mut increasing = false;
    let mut done = 0;
    if let Some(fp) = log.as_mut() {
        let _ = writeln!(
            fp,
            "GCAMregisterLevel: using voxel thickness {}, navgs={}, relabel={}",
            fmt_f(f64::from(mri.vg.xsize), 2, 1),
            parms.navgs,
            parms.relabel
        );
        log_integration_parms(*fp, parms);
        let _ = fp.flush();
    }
    if g.gdiag & DIAG_SHOW != 0 {
        log_integration_parms(out, parms);
    }
    if parms.start_t == 0 && parms.l_area_smoothness > 0.0 && g.gdiag & DIAG_WRITE != 0 {
        not_ported(g, err, "the Jacobian histogram")?;
    }
    if parms.write_iterations != 0 && g.gdiag & DIAG_WRITE != 0 && parms.start_t == 0 {
        not_ported(g, err, "write_snapshot")?;
    }
    if parms.uncompress != 0 {
        not_ported(g, err, "gcamRemoveCompressedNodes")?;
    }
    gcam_remove_status(gcam, GCAM_LABEL_NODE);
    gcam_remove_status(gcam, GCAM_IGNORE_LIKELIHOOD);
    let mut last_rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
    let _ = writeln!(out, "GCAMRegisterLevel(): init RMS {}", cf("%g", last_rms));
    if let Some(fp) = log.as_mut() {
        let _ = writeln!(
            fp,
            "0000: dt={}, rms={}, neg={}, invalid={}",
            fmt_f(0.0, 2, 3),
            fmt_f(last_rms, 2, 3),
            gcam.neg,
            ginvalid(gcam)
        );
        let _ = fp.flush();
    }
    let orig_j = parms.l_jacobian;
    let mut tol = parms.tol;
    let (mut good_step, mut good_step_ever) = (false, false);
    if g.gdiag & DIAG_SHOW != 0 {
        gcam_show_compressed(g, out, err, env, gcam, None)?;
    }
    gcam_check(g, out, err, env, gcam)?;

    let mut n = parms.start_t;
    while n < parms.start_t + parms.niterations {
        let timer = Instant::now();
        gcam_remove_status(gcam, GCAM_LABEL_NODE);
        gcam_remove_status(gcam, GCAM_IGNORE_LIKELIHOOD);
        let t0 = timer.elapsed().as_millis();
        gcam_compute_gradient(g, out, err, env, gcam, gca, mri, mri_smooth, parms)?;
        let t_gradient = (timer.elapsed().as_millis() - t0) as f64 / 1000.0;
        parms.l_jacobian = orig_j;
        if g.gdiag & DIAG_WRITE != 0 && verbose_on(g) && env.get("DEBUG").is_some() {
            not_ported(g, err, "gcamWriteDiagnostics")?;
        }
        let mut t_fots = 0.0f64;
        let min_dt;
        match parms.integration_type {
            GCAM_INTEGRATE_OPTIMAL => {
                parms.dt = scaled_dt(parms.navgs, orig_dt);
                min_dt = gcam_find_optimal_time_step(g, out, err, env, gcam, gca, parms, mri)?;
                parms.dt = min_dt;
            }
            GCAM_INTEGRATE_FIXED => {
                parms.dt = scaled_dt(parms.navgs, orig_dt);
                min_dt = parms.dt;
            }
            GCAM_INTEGRATE_BOTH => {
                if which == GCAM_INTEGRATE_OPTIMAL {
                    crate::gcam_energy::check_gcam(out, gcam);
                    parms.dt = scaled_dt(parms.navgs, orig_dt);
                    let t1 = timer.elapsed().as_millis();
                    min_dt = gcam_find_optimal_time_step(g, out, err, env, gcam, gca, parms, mri)?;
                    t_fots = (timer.elapsed().as_millis() - t1) as f64 / 1000.0;
                    crate::gcam_energy::check_gcam(out, gcam);
                    parms.dt = min_dt;
                    max_small = parms.nsmall;
                    tol = parms.tol;
                } else {
                    max_small = 2 * parms.nsmall;
                    tol = parms.tol / 2.0;
                    min_dt = 0.0;
                }
            }
            t => {
                min_dt = parms.dt;
                let msg = format!("GCAMregisterLevel: unknown integration type {t}");
                log::error_exit(g, err, ERROR_BADPARM, &msg)?;
            }
        }
        let _ = min_dt;
        gcam_copy_node_positions(g, err, gcam, CURRENT_POSITIONS, SAVED2_POSITIONS);
        gcam_apply_gradient(g, out, gcam, parms);
        gcam_compute_metric_properties(g, out, err, env, gcam)?;
        gcam_check(g, out, err, env, gcam)?;
        if parms.constrain_jacobian != 0 {
            not_ported(g, err, "gcamConstrainJacobian")?;
        }
        if g.gdiag & DIAG_SHOW != 0 {
            gcam_show_compressed(g, out, err, env, gcam, None)?;
        }
        if g.gdiag & DIAG_WRITE != 0 && verbose_on(g) {
            not_ported(g, err, "writing test.m3z")?;
        }
        if parms.uncompress != 0 {
            not_ported(g, err, "gcamRemoveCompressedNodes")?;
        }
        if gcam.neg > 0 && parms.noneg == 1 {
            let mut i = 0;
            if g.gdiag & DIAG_SHOW != 0 {
                let _ = writeln!(
                    out,
                    "{:03}: {} negative nodes - clearing momentum...",
                    i + 1,
                    gcam.neg
                );
            }
            gcam_copy_node_positions(g, err, gcam, SAVED2_POSITIONS, CURRENT_POSITIONS);
            gcam_clear_momentum(gcam);
            gcam_compute_metric_properties(g, out, err, env, gcam)?;
            gcam_apply_gradient(g, out, gcam, parms);
            gcam_compute_metric_properties(g, out, err, env, gcam)?;
            while gcam.neg > 0 {
                parms.dt *= 0.5;
                if g.gdiag & DIAG_SHOW != 0 {
                    let _ = writeln!(
                        out,
                        "{:03}: {} negative nodes - reducing timestep to {}...",
                        i + 1,
                        gcam.neg,
                        fmt_f(parms.dt, 2, 6)
                    );
                }
                gcam_undo_gradient(g, out, gcam);
                gcam_compute_metric_properties(g, out, err, env, gcam)?;
                gcam_apply_gradient(g, out, gcam, parms);
                gcam_compute_metric_properties(g, out, err, env, gcam)?;
                i += 1;
                if i > 50 {
                    if gcam.neg > 0 {
                        gcam_copy_node_positions(g, err, gcam, SAVED2_POSITIONS, CURRENT_POSITIONS);
                        gcam_compute_metric_properties(g, out, err, env, gcam)?;
                    }
                    break;
                }
            }
        }
        let min_dt = parms.dt;
        if parms.noneg >= 0 {
            gcam_remove_negative_nodes(g, err, gcam)?;
            if gcam.neg > 0 {
                let _ = writeln!(
                    out,
                    "---------- unfolding failed - restoring original position --------------------"
                );
                gcam_copy_node_positions(g, err, gcam, SAVED2_POSITIONS, CURRENT_POSITIONS);
                gcam_compute_metric_properties(g, out, err, env, gcam)?;
            }
        }
        if parms.l_area_smoothness > 0.0 && g.gdiag & DIAG_WRITE != 0 {
            not_ported(g, err, "the Jacobian histogram")?;
        }
        if parms.write_iterations > 0
            && (n + 1) % parms.write_iterations == 0
            && g.gdiag & DIAG_WRITE != 0
        {
            not_ported(g, err, "write_snapshot")?;
        }
        let mut rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
        let last_pct_change = pct_change;
        pct_change = if fzero(last_rms) {
            0.0
        } else {
            100.0 * (last_rms - rms) / last_rms
        };
        if pct_change < last_pct_change || fzero(pct_change) {
            if increasing && g.gdiag & DIAG_SHOW != 0 {
                let _ = writeln!(out, "pct change decreased");
            }
            increasing = false;
        } else {
            increasing = true;
        }
        if pct_change <= 0.0 {
            if g.gdiag & DIAG_SHOW != 0 {
                let _ = writeln!(out, "rms increased - undoing step...");
            }
            increasing = false;
            if parms.constrain_jacobian == 0 {
                if parms.uncompress == 0 {
                    done = 1;
                }
                gcam_copy_node_positions(g, err, gcam, SAVED2_POSITIONS, CURRENT_POSITIONS);
                gcam_compute_metric_properties(g, out, err, env, gcam)?;
                rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
            }
        }
        if let Some(fp) = log.as_mut() {
            let _ = writeln!(
                fp,
                "{:04}: dt={}, rms={} ({}%), neg={}, invalid={}",
                n + 1,
                fmt_f(min_dt, 2, 6),
                fmt_f(rms, 2, 3),
                fmt_f(pct_change, 2, 3),
                gcam.neg,
                ginvalid(gcam)
            );
            let _ = fp.flush();
        }
        let mut stop = false;
        if pct_change < tol && !increasing {
            if max_small > 1 && g.gdiag & DIAG_SHOW != 0 {
                let _ = writeln!(
                    out,
                    "\tpct change < tol {}, nsmall = {} of {max_small}",
                    fmt_f(tol, 2, 3),
                    nsmall + 1
                );
            }
            gcam_check(g, out, err, env, gcam)?;
            // the regridding branch is switched off (`&& 0`), after its count of compressed nodes
            if good_step_ever && parms.regrid > 1 {
                let r = parms.ratio_thresh as f32;
                gcam_count_compressed_nodes(g, out, err, env, gcam, r)?;
            }
            nsmall += 1;
            if nsmall >= max_small || pct_change <= 0.0 {
                if parms.integration_type == GCAM_INTEGRATE_BOTH {
                    if !good_step {
                        done += 1;
                    }
                    if done >= 2 {
                        // the regridding branch is switched off (`&& 0`)
                        n += 1;
                        stop = true;
                    } else {
                        if which == GCAM_INTEGRATE_FIXED {
                            increasing = false;
                            which = GCAM_INTEGRATE_OPTIMAL;
                            parms.dt = scaled_dt(parms.navgs, orig_dt);
                            if parms.uncompress != 0 {
                                not_ported(g, err, "gcamRemoveCompressedNodes")?;
                            }
                        } else {
                            increasing = false;
                            pct_change = 0.0;
                            which = GCAM_INTEGRATE_FIXED;
                            if !dzero(min_dt) {
                                parms.dt = min_dt;
                            } else {
                                parms.dt = scaled_dt(parms.navgs, orig_dt);
                            }
                        }
                        if g.gdiag & DIAG_SHOW != 0 {
                            let kind = if which == GCAM_INTEGRATE_FIXED {
                                "fixed"
                            } else {
                                "optimal"
                            };
                            let _ = writeln!(
                                out,
                                "\tswitching integration type to {kind} (done={done})"
                            );
                        }
                        good_step = false;
                        nsmall = 0;
                        gcam_clear_momentum(gcam);
                    }
                } else {
                    n += 1;
                    stop = true;
                }
            }
        } else if pct_change >= tol {
            good_step = true;
            good_step_ever = true;
            done = 0;
            nsmall = 0;
        }
        if stop {
            break;
        }
        if g.gdiag != 0 {
            let _ = write!(
                out,
                "#GCMRL# {:4} dt {} rms {} {}% neg {}  invalid {} tFOTS {} tGradient {} tsec {}",
                n,
                fmt_f(min_dt, 10, 6),
                fmt_f(rms, 6, 3),
                fmt_f(pct_change, 6, 3),
                gcam.neg,
                ginvalid(gcam),
                fmt_f(t_fots, 6, 4),
                fmt_f(t_gradient, 6, 4),
                fmt_f(timer.elapsed().as_millis() as f64 / 1000.0, 6, 4)
            );
        }
        let _ = writeln!(out);
        let _ = out.flush();
        last_rms = rms;
        if parms.label_dist < 0.0 {
            parms.label_dist = 0.0;
        }
        if g.gprofile > 0 && n >= g.gprofile {
            let _ = writeln!(out, "exiting to generate profiling results");
            return Err(Fatal::Exit(0));
        }
        n += 1;
    }
    parms.start_t = n;
    parms.dt = orig_dt;
    Ok(0)
}
