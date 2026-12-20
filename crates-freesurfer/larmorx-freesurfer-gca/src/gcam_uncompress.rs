// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_register -uncompress` (track A's relay 75): gcamorph.cpp `gcamRemoveCompressedNodes`
//! (9502-9633), the lattice's compressed nodes relieved by Jacobian-only steps.

use std::io::Write;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::DIAG_SHOW;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_mri::mri::Mri;

use crate::gca::Gca;
use crate::gcam::Gcam;
use crate::gcam_fots::gcam_find_optimal_time_step;
use crate::gcam_gradient::{
    gcam_compute_gradient, gcam_compute_rms, gcam_max_gradient, gcam_smooth_gradient,
};
use crate::gcam_parms::GcamParms;
use crate::gcam_parms::{GCAM_INTEGRATE_BOTH, GCAM_INTEGRATE_FIXED, GCAM_INTEGRATE_OPTIMAL};
use crate::gcam_register::{gcam_count_compressed_nodes, gcam_show_compressed};
use crate::gcam_step::{gcam_apply_gradient, gcam_undo_gradient};

/// `DZERO(x)`: `|x| < 1e-15`.
fn dzero(x: f64) -> bool {
    x.abs() < 1e-15
}

/// `MIN(a, b)`: `a < b ? a : b`.
fn cmin<T: PartialOrd>(a: T, b: T) -> T {
    if a < b { a } else { b }
}

/// `gcamRemoveCompressedNodes(gcam, mri, parms, compression_ratio)`: nothing without compressed
/// nodes ([`gcam_count_compressed_nodes`] at the ratio). Otherwise every term's weight 0 but the
/// Jacobian's (1), no averaging, `exp_k` 5, the time step 1e-6; ` starting rms=<%2.5f>,
/// compressed=<n>, removing compressions in lattice....` (with a log, `starting: ` and the
/// compressed counts there). Then up to 150 steps: the gradient (the input as its own smoothed
/// copy), the smoothing over 0 averages, the largest gradient (1 when 0); an optimal step searched
/// from the smaller of a tenth of the lattice spacing (the atlas's smallest voxel size) and a
/// hundredth of it over the largest gradient, or a fixed step of a tenth of the spacing (at
/// least 1e-6); the step taken, the RMS and the compressed count; a new fold with `noneg` 1 and
/// no fold at the start undoes the step. `  iter <i>, <O|F> dt=<%2.6f>: new compressed <n>,
/// old_compressed <n>, delta <n>, rms=<%2.5f>`; no compressed node left ends it; a change below
/// the tolerance without fewer compressed nodes switches optimal to fixed steps, and the third
/// such fixed step back to optimal (ending when no step was good since); more than ten fixed
/// steps switch back too. With a log `ending <i>: ` and the counts (a newline when none). The
/// parameters set back.
#[allow(clippy::too_many_arguments)]
pub fn gcam_remove_compressed_nodes(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    parms: &mut GcamParms,
    compression_ratio: f32,
    mut log: Option<&mut dyn Write>,
) -> Result<(), Fatal> {
    let saved = parms.clone();
    let mut new_compressed =
        gcam_count_compressed_nodes(g, out, err, env, gcam, compression_ratio)?;
    if new_compressed <= 0 {
        return Ok(());
    }
    parms.l_distance = 0.0;
    parms.l_log_likelihood = 0.0;
    parms.l_spring = 0.0;
    parms.l_multiscale = 0.0;
    parms.l_area_intensity = 0.0;
    parms.l_expansion = 0.0;
    parms.l_area_smoothness = 0.0;
    parms.l_binary = 0.0;
    parms.l_area = 0.0;
    parms.l_elastic = 0.0;
    parms.l_smoothness = 0.0;
    parms.l_label = 0.0;
    parms.navgs = 0;
    parms.l_jacobian = 1.0;
    parms.ratio_thresh = f64::from(compression_ratio);
    parms.exp_k = 5.0;
    // iterate between fixed and optimal, starting with optimal
    parms.integration_type = GCAM_INTEGRATE_BOTH;
    let mut integration_type = GCAM_INTEGRATE_OPTIMAL;
    let orig_dt = 1e-6;
    parms.dt = orig_dt;
    let start_neg = gcam.neg;
    let mut rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
    let _ = writeln!(
        out,
        " starting rms={}, compressed={new_compressed}, removing compressions in lattice....",
        fmt_f(rms, 2, 5)
    );
    if g.gdiag & DIAG_SHOW != 0 {
        gcam_show_compressed(g, out, err, env, gcam, None)?;
    }
    if let Some(fp) = log.as_mut() {
        let _ = write!(fp, "starting: ");
        gcam_show_compressed(g, out, err, env, gcam, Some(&mut **fp))?;
    }
    let (mut done, mut good_step, mut nsmall, mut i, mut nfixed) = (false, false, 0, 0, 0);
    let a = &gcam.atlas;
    let lattice_spacing = f64::from(cmin(a.xsize, cmin(a.ysize, a.zsize)));
    loop {
        let old_compressed = new_compressed;
        gcam_compute_gradient(g, out, err, env, gcam, gca, mri, mri, parms)?;
        gcam_smooth_gradient(g, out, err, gcam, parms.navgs)?;
        let mut max_grad = gcam_max_gradient(gcam);
        if dzero(max_grad) {
            max_grad = 1.0;
        }
        let min_dt = if integration_type == GCAM_INTEGRATE_OPTIMAL {
            parms.dt = 0.1 * lattice_spacing;
            parms.dt = cmin(parms.dt, 0.01 * lattice_spacing / max_grad);
            gcam_find_optimal_time_step(g, out, err, env, gcam, gca, parms, mri)?
        } else {
            nfixed += 1;
            let m = 0.1 * lattice_spacing;
            if m < orig_dt { orig_dt } else { m }
        };
        parms.dt = min_dt;
        gcam_apply_gradient(g, out, gcam, parms);
        let last_rms = rms;
        rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
        new_compressed = gcam_count_compressed_nodes(g, out, err, env, gcam, compression_ratio)?;
        if gcam.neg > 0 && start_neg == 0 && parms.noneg == 1 {
            gcam_undo_gradient(g, out, gcam);
            rms = last_rms;
            new_compressed = old_compressed;
        }
        parms.dt = orig_dt;
        let pct_change = 100.0 * (last_rms - rms) / last_rms;
        let delta = old_compressed - new_compressed;
        i += 1;
        let kind = if integration_type == GCAM_INTEGRATE_OPTIMAL {
            'O'
        } else {
            'F'
        };
        let _ = writeln!(
            out,
            "  iter {i}, {kind} dt={}: new compressed {new_compressed}, old_compressed {old_compressed}, delta {delta}, rms={}",
            fmt_f(min_dt, 2, 6),
            fmt_f(rms, 2, 5)
        );
        if g.gdiag & DIAG_SHOW != 0 {
            gcam_show_compressed(g, out, err, env, gcam, None)?;
        }
        if new_compressed == 0 {
            break;
        }
        // until the compressed nodes stop decreasing (at least three steps)
        if pct_change < parms.tol && delta <= 0 {
            if integration_type == GCAM_INTEGRATE_FIXED {
                let was = nsmall;
                nsmall += 1;
                if was > 1 {
                    if !good_step {
                        done = true;
                    }
                    integration_type = GCAM_INTEGRATE_OPTIMAL;
                    good_step = false;
                    let _ = writeln!(out, "switching integration type to optimal");
                }
            } else {
                let _ = writeln!(out, "switching integration type to fixed");
                nfixed = 0;
                integration_type = GCAM_INTEGRATE_FIXED;
            }
        } else {
            nsmall = 0;
            good_step = true;
        }
        if nfixed > 10 {
            let _ = writeln!(out, "switching integration type to optimal");
            good_step = false;
            nfixed = 0;
            integration_type = GCAM_INTEGRATE_OPTIMAL;
        }
        if done || i >= 150 {
            break;
        }
    }
    if let Some(fp) = log.as_mut() {
        let _ = write!(fp, "ending {i}: ");
        if gcam_show_compressed(g, out, err, env, gcam, Some(&mut **fp))? == 0 {
            let _ = writeln!(fp);
        }
        let _ = fp.flush();
    }
    *parms = saved;
    Ok(())
}
