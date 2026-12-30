// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The morph reinitialised with the structures' linear transforms (`mri_ca_register -align`'s
//! default; track A's relay 77, wave 3.3), from FreeSurfer 8.2.0's `utils/gcamorph.cpp`:
//! `GCAMreinitWithLTA` (11995-12281), `gcamComputeTargetGradient` (12283),
//! `gcamComputeOptimalTargetLinearTransform` (12308) and `gcamApplyLinearTransform` (12421).
//!
//! Each node whose label has a transform in the array gets a target (the transform applied to
//! its position); the morph is then moved towards the targets: linear steps (the least-squares
//! affine from the nodes to their targets, regularised towards the identity) until they gain
//! little, then one step along the targets' pull with the smoothness and Jacobian terms; over the
//! levels, the averages quartered.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_2460;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc, matrix_multiply};
use larmorx_freesurfer_core::matrix_decomp::matrix_svd_pseudo_inverse;
use larmorx_freesurfer_core::matrix_ops::{
    matrix_add, matrix_determinant, matrix_identity, matrix_inverse, matrix_scalar_mul,
};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_mri::lta::Lta;
use larmorx_freesurfer_mri::mri::Mri;

use crate::gca::Gca;
use crate::gcam::{
    CURRENT_POSITIONS, Gcam, ORIGINAL_POSITIONS, gcam_compute_metric_properties,
    gcam_compute_original_properties, gcam_copy_node_positions, gcam_store_metric_properties,
};
use crate::gcam_fots::gcam_find_optimal_time_step;
use crate::gcam_gradient::{gcam_compute_rms, gcam_limit_gradient_magnitude, gcam_smooth_gradient};
use crate::gcam_init::gca_set_vol_geom;
use crate::gcam_parms::GcamParms;
use crate::gcam_register::{gcam_check, gcam_show_compressed, ginvalid, open_log};
use crate::gcam_snapshot::write_snapshot;
use crate::gcam_step::gcam_apply_gradient;
use crate::gcam_terms::{gcam_clear_gradient, gcam_jacobian_term, gcam_smoothness_term};
use crate::gcam_uncompress::gcam_remove_compressed_nodes;

/// `GCAM_TARGET_DEFINED`: the node has a target position.
pub const GCAM_TARGET_DEFINED: i32 = 0x0010;

/// The end of a path that needs code not ported yet.
fn not_ported(g: &mut Globals, err: &mut dyn Write, what: &str) -> Result<(), Fatal> {
    let msg = format!("GCAMreinitWithLTA: {what} is not ported yet (larmorx)");
    log::error_exit(g, err, ERROR_BADPARM, &msg)
}

/// A 4-vector (`VectorAlloc(4)`) of a node's position as `float`s, its fourth element 1.
fn position(x: f64, y: f64, z: f64) -> Matrix {
    let mut v = Matrix::real(4, 1);
    v.set_relt(1, 1, x as f32);
    v.set_relt(2, 1, y as f32);
    v.set_relt(3, 1, z as f32);
    v.set_relt(4, 1, 1.0);
    v
}

/// `gcamComputeTargetGradient(gcam)`: each node's gradient the pull to its target (`target -
/// position`), 0 for a node without one.
pub fn gcam_compute_target_gradient(gcam: &mut Gcam) {
    for n in gcam.nodes.iter_mut() {
        if n.status & GCAM_TARGET_DEFINED != 0 {
            n.dx = (n.xs - n.x) as f32;
            n.dy = (n.ys - n.y) as f32;
            n.dz = (n.zs - n.z) as f32;
        } else {
            n.dx = 0.0;
            n.dy = 0.0;
            n.dz = 0.0;
        }
    }
}

/// `gcamApplyLinearTransform(gcam, m_L)`: each node's position (as `float`s) moved by `m_l`
/// (`MatrixMultiply`).
pub fn gcam_apply_linear_transform(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    m_l: Option<&Matrix>,
) -> Result<(), Fatal> {
    let mut v_dst = Matrix::real(4, 1);
    v_dst.set_relt(4, 1, 1.0);
    for i in 0..gcam.nodes.len() {
        let n = &gcam.nodes[i];
        let v_src = position(n.x, n.y, n.z);
        matrix_multiply(g, out, err, m_l, Some(&v_src), Some(&mut v_dst))?;
        let n = &mut gcam.nodes[i];
        n.x = f64::from(v_dst.relt(1, 1));
        n.y = f64::from(v_dst.relt(2, 1));
        n.z = f64::from(v_dst.relt(3, 1));
    }
    Ok(())
}

/// `gcamComputeOptimalTargetLinearTransform(gcam, m_L, reg)`: the affine `V U^+` from the nodes
/// with a target (`U`, their positions as `float`s, x outermost) to their targets (`V`),
/// `MatrixSVDPseudoInverse` for `U^+`; its last row set to (0, 0, 0, 1); then `reg I + (1 - reg)
/// L` (each scalar a `float`). `None` where FreeSurfer's matrix functions give `NULL` (their
/// messages printed).
pub fn gcam_compute_optimal_target_linear_transform(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
    m_l: Option<Matrix>,
    reg: f64,
) -> Result<Option<Matrix>, Fatal> {
    let ncols = gcam
        .nodes
        .iter()
        .filter(|n| n.status & GCAM_TARGET_DEFINED != 0)
        .count() as i32;
    let alloc = |g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write| {
        Ok::<Matrix, Fatal>(
            matrix_alloc(g, out, err, 4, ncols, MATRIX_REAL)?
                .unwrap_or_else(|| Matrix::real(4, ncols)),
        )
    };
    let mut m_u = alloc(g, out, err)?;
    let mut m_v = alloc(g, out, err)?;
    let mut col = 0;
    // the nodes are stored with z fastest, as FreeSurfer's x, y, z loops visit them
    for n in gcam.nodes.iter() {
        if n.status & GCAM_TARGET_DEFINED == 0 {
            continue;
        }
        col += 1;
        m_u.set_relt(1, col, n.x as f32);
        m_u.set_relt(2, col, n.y as f32);
        m_u.set_relt(3, col, n.z as f32);
        m_u.set_relt(4, col, 1.0);
        m_v.set_relt(1, col, n.xs as f32);
        m_v.set_relt(2, col, n.ys as f32);
        m_v.set_relt(3, col, n.zs as f32);
        m_v.set_relt(4, col, 1.0);
    }
    let Some(m_uinv) = matrix_svd_pseudo_inverse(g, out, err, &m_u, None)?.into_new() else {
        // MatrixMultiply(m_V, NULL, m_L): FreeSurfer's message, then the program ends
        matrix_multiply(g, out, err, Some(&m_v), None, None)?;
        return Ok(None);
    };
    let mut m_l = m_l.unwrap_or_else(|| Matrix::real(4, 4));
    if matrix_multiply(g, out, err, Some(&m_v), Some(&m_uinv), Some(&mut m_l))?.is_null() {
        return Ok(None);
    }
    m_l.set_relt(4, 1, 0.0);
    m_l.set_relt(4, 2, 0.0);
    m_l.set_relt(4, 3, 0.0);
    m_l.set_relt(4, 4, 1.0);
    let mut m_i = matrix_identity(g, out, err, m_l.rows, None)?.unwrap_new();
    let reg_f = reg as f32;
    let one_minus = (1.0 - reg) as f32;
    let copy = m_i.clone();
    matrix_scalar_mul(g, out, err, &copy, reg_f, Some(&mut m_i))?;
    let copy = m_l.clone();
    matrix_scalar_mul(g, out, err, &copy, one_minus, Some(&mut m_l))?;
    let copy = m_l.clone();
    matrix_add(g, out, err, &m_i, &copy, Some(&mut m_l))?;
    Ok(Some(m_l))
}

/// The log and standard-output line of a step (`%04d: dt=%2.6f, rms=%2.3f (%2.3f%%), neg=%d,
/// invalid=%d, <kind>`).
fn step_line(t: i32, dt: f64, rms: f64, pct: f64, gcam: &Gcam, kind: &str) -> String {
    format!(
        "{:04}: dt={}, rms={} ({}%), neg={}, invalid={}, {kind}",
        t,
        fmt_f(dt, 2, 6),
        fmt_f(rms, 2, 3),
        fmt_f(pct, 2, 3),
        gcam.neg,
        ginvalid(gcam)
    )
}

/// `GCAMreinitWithLTA(gcam, lta, mri, parms)` (`mri_ca_register -align` with the array of the
/// structures' transforms; `log` FreeSurfer's `parms->log_fp`).
///
/// With `DIAG_WRITE` the log is the caller's or else `<base_name>.log` (written anew when
/// `start_t` is 0, else appended to); without it none (the caller's dropped). The morph's size must
/// be the atlas's prior grid (`GCA_MORPH (..) must agree with GCA prior (..)` and `Exiting ....`,
/// `ERROR_BADPARM`); its spacing becomes the atlas's prior spacing (as an `int`), its `exp_k` the
/// parameters'. The RMS (the log's `%04d: dt=0.000000, rms=%2.3f, neg=%d, invalid=%d`; a snapshot
/// with `-W` and `DIAG_WRITE`, `start_t` counted). Each node whose label has a transform in the
/// array (the first) gets that transform's image of its position (as `float`s) as its target and
/// the target flag; every other node's target is its position; `log_p` 0. The positions become the
/// original ones, the metric properties computed and stored. Then for each level from `levels`
/// down to 0, the averages from `navgs`, quartered after each level (below 1: the end): linear
/// steps (the optimal target transform regularised by 0.9 applied; `rms increased - undoing
/// step...` with its inverse when the RMS without smoothness terms does not fall; `%04d: dt=..,
/// rms=.. (..%), neg=.., invalid=.., LIN` on standard output and the log) while the change exceeds
/// a tenth of the tolerance, the first round's making the positions the original ones each time
/// and composing the morph's affine (`det of total affine transform updated to be %2.3f`); then a
/// step along the targets' pull with the smoothness and Jacobian terms, the gradient limited and
/// smoothed, the optimal time step from `dt` (compressed nodes removed with `-uncompress`; `PA,
/// navgs=<n>` in the log, also on standard output with `DIAG_SHOW`), repeated with the linear
/// steps while the change exceeds the tolerance. `dt` set back. Not ported (status 1): the binary
/// term (`l_binary`), `DIAG_VERBOSE`'s matrices, an array of no transforms, no node with a
/// transform.
#[allow(clippy::too_many_arguments)]
pub fn gcam_reinit_with_lta(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gcam: &mut Gcam,
    gca: &Gca,
    lta: &Lta,
    mri: &Mri,
    parms: &mut GcamParms,
    log: &mut Option<std::fs::File>,
) -> Result<i32, Fatal> {
    if g.gdiag & DIAG_WRITE != 0 {
        if log.is_none() {
            *log = open_log(dir, parms);
        }
    } else {
        *log = None;
    }
    if parms.l_binary != 0.0 {
        not_ported(g, err, "the binary term (l_binary)")?;
    }
    if verbose_on(g) {
        not_ported(g, err, "DIAG_VERBOSE's matrices")?;
    }
    if lta.num_xforms <= 0 || lta.xforms.is_empty() {
        // FreeSurfer averages the array's transforms from its first, which does not exist
        not_ported(g, err, "an array of no transforms")?;
    }
    let mut lin_parms = parms.clone();
    lin_parms.l_smoothness = 0.0;
    lin_parms.l_elastic = 0.0;
    lin_parms.l_expansion = 0.0;
    lin_parms.l_distance = 0.0;
    lin_parms.l_lsmoothness = 0.0;
    lin_parms.l_spring = 0.0;
    // (FreeSurfer's average of the array's transforms is computed and its product never used)
    gca_set_vol_geom(gca, &mut gcam.atlas);
    if gcam.width != gca.prior_width
        || gcam.height != gca.prior_height
        || gcam.depth != gca.prior_depth
    {
        let _ = writeln!(
            err,
            "GCA_MORPH ({}, {}, {}) must agree with GCA prior ({}, {}, {})",
            gcam.width, gcam.height, gcam.depth, gca.prior_width, gca.prior_height, gca.prior_depth
        );
        log::error_exit(g, err, ERROR_BADPARM, "Exiting ....\n")?;
    }
    gcam.spacing = gca.prior_spacing as i32;
    gcam.exp_k = parms.exp_k;
    // FreeSurfer keeps the RMS values, their change, `orig_dt` and the step in `float`s
    let mut last_rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)? as f32;
    if let Some(fp) = log.as_mut() {
        let _ = writeln!(
            fp,
            "{:04}: dt={}, rms={}, neg={}, invalid={}",
            parms.start_t,
            fmt_f(0.0, 2, 6),
            fmt_f(f64::from(last_rms), 2, 3),
            gcam.neg,
            ginvalid(gcam)
        );
        let _ = fp.flush();
    }
    if parms.write_iterations > 0 && g.gdiag & DIAG_WRITE != 0 {
        // snap before changing initialization
        let t = parms.start_t;
        parms.start_t += 1;
        write_snapshot(g, out, err, env, gcam, gca, mri, parms, t)?;
    }
    // compute target positions from the label-specific transforms
    let mut v_dst = Matrix::real(4, 1);
    v_dst.set_relt(4, 1, 1.0);
    let mut any = false;
    for i in 0..gcam.nodes.len() {
        let n = &gcam.nodes[i];
        let k = lta
            .xforms
            .iter()
            .take(lta.num_xforms.max(0) as usize)
            .position(|t| t.label == n.label);
        if let Some(k) = k {
            let v_src = position(n.x, n.y, n.z);
            matrix_multiply(
                g,
                out,
                err,
                lta.xforms[k].m_l.as_ref(),
                Some(&v_src),
                Some(&mut v_dst),
            )?;
            let n = &mut gcam.nodes[i];
            let (xd, yd, zd) = (
                f64::from(v_dst.relt(1, 1)),
                f64::from(v_dst.relt(2, 1)),
                f64::from(v_dst.relt(3, 1)),
            );
            n.dx = (xd - n.x) as f32;
            n.dy = (yd - n.y) as f32;
            n.dz = (zd - n.z) as f32;
            n.xs = xd;
            n.ys = yd;
            n.zs = zd;
            n.status |= GCAM_TARGET_DEFINED;
            any = true;
        } else {
            let n = &mut gcam.nodes[i];
            n.xs = n.x;
            n.ys = n.y;
            n.zs = n.z;
        }
        gcam.nodes[i].log_p = 0.0;
    }
    if !any {
        not_ported(g, err, "no node with a transform of the array")?;
    }
    // FS-2460: FreeSurfer puts the positions aside in the targets' place after each linear step of the first round
    let kept = !g.notices.reproduce();
    let targets: Vec<[f64; 3]> = if kept {
        gcam.nodes.iter().map(|n| [n.xs, n.ys, n.zs]).collect()
    } else {
        Vec::new()
    };
    let with_targets = |gcam: &mut Gcam| {
        for (n, t) in gcam.nodes.iter_mut().zip(&targets) {
            [n.xs, n.ys, n.zs] = *t;
        }
    };
    g.notices.add(
        &FS_2460,
        if kept {
            "the nodes drawn to where their structures' affines put them, in every step (FreeSurfer loses those places after the first)"
        } else {
            "the places where the structures' affines put the nodes are lost after the first linear step, as in FreeSurfer"
        },
    );
    // recompute original properties
    gcam_copy_node_positions(g, err, gcam, CURRENT_POSITIONS, ORIGINAL_POSITIONS);
    gcam_compute_metric_properties(g, out, err, env, gcam)?;
    gcam_store_metric_properties(g, out, err, env, gcam)?;
    let orig_dt = parms.dt as f32;
    let mut m_l: Option<Matrix> = None;
    let mut first = true;
    let mut navgs = parms.navgs;
    let mut level = parms.levels;
    while level >= 0 {
        loop {
            let mut pct_change: f32;
            loop {
                gcam_clear_gradient(gcam);
                with_targets(gcam);
                m_l = gcam_compute_optimal_target_linear_transform(
                    g,
                    out,
                    err,
                    gcam,
                    m_l.take(),
                    0.9,
                )?;
                let lin_rms =
                    gcam_compute_rms(g, out, err, env, gcam, gca, mri, &lin_parms)? as f32;
                gcam_apply_linear_transform(g, out, err, gcam, m_l.as_ref())?;
                let mut rms =
                    gcam_compute_rms(g, out, err, env, gcam, gca, mri, &lin_parms)? as f32;
                pct_change = (100.0 * f64::from(lin_rms - rms) / f64::from(lin_rms)) as f32;
                if pct_change <= 0.0 {
                    let _ = writeln!(out, "rms increased - undoing step...");
                    let m_inv = match m_l.as_ref() {
                        Some(m) => matrix_inverse(g, out, err, Some(m), None)?.into_new(),
                        None => None,
                    };
                    gcam_apply_linear_transform(g, out, err, gcam, m_inv.as_ref())?;
                    rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)? as f32;
                    if let Some(m) = m_l.as_mut() {
                        matrix_identity(g, out, err, 4, Some(m))?;
                    }
                }
                if parms.write_iterations > 0 && g.gdiag & DIAG_WRITE != 0 {
                    write_snapshot(g, out, err, env, gcam, gca, mri, parms, parms.start_t)?;
                }
                let line = step_line(
                    parms.start_t,
                    0.0,
                    f64::from(rms),
                    f64::from(pct_change),
                    gcam,
                    "LIN",
                );
                if let Some(fp) = log.as_mut() {
                    let _ = writeln!(fp, "{line}");
                    let _ = fp.flush();
                }
                let _ = writeln!(out, "{line}");
                let _ = out.flush();
                gcam_check(g, out, err, env, gcam)?;
                parms.start_t += 1;
                if first {
                    // haven't ever taken a nonlinear step, so can update metric properties and
                    // use this as initial conditions
                    gcam_copy_node_positions(g, err, gcam, CURRENT_POSITIONS, ORIGINAL_POSITIONS);
                    gcam_compute_metric_properties(g, out, err, env, gcam)?;
                    gcam_store_metric_properties(g, out, err, env, gcam)?;
                    gcam_compute_original_properties(g, out, err, env, gcam)?;
                    if let Some(affine) = gcam.m_affine.take() {
                        let mut updated = affine.clone();
                        matrix_multiply(
                            g,
                            out,
                            err,
                            m_l.as_ref(),
                            Some(&affine),
                            Some(&mut updated),
                        )?;
                        let det = f64::from(matrix_determinant(g, err, &updated));
                        let _ = writeln!(
                            out,
                            "det of total affine transform updated to be {}",
                            fmt_f(det, 2, 3)
                        );
                        gcam.m_affine = Some(updated);
                    }
                }
                if f64::from(pct_change) <= parms.tol * 0.1 {
                    break;
                }
            }
            first = false;
            gcam_clear_gradient(gcam);
            last_rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)? as f32;
            with_targets(gcam);
            gcam_compute_target_gradient(gcam);
            gcam_smoothness_term(g, out, gcam, parms.l_smoothness);
            gcam_jacobian_term(g, out, err, gcam, parms.l_jacobian, parms.ratio_thresh);
            gcam_limit_gradient_magnitude(g, out, err, gcam, gca, parms, mri)?;
            gcam_smooth_gradient(g, out, err, gcam, navgs)?;
            parms.dt = f64::from(orig_dt);
            let min_dt =
                gcam_find_optimal_time_step(g, out, err, env, gcam, gca, parms, mri)? as f32;
            parms.dt = f64::from(min_dt);
            gcam_apply_gradient(g, out, gcam, parms);
            if g.gdiag & DIAG_SHOW != 0 {
                gcam_show_compressed(g, out, err, env, gcam, None)?;
            }
            if parms.uncompress != 0 {
                let ratio = parms.ratio_thresh as f32;
                gcam_remove_compressed_nodes(
                    g,
                    out,
                    err,
                    env,
                    gcam,
                    gca,
                    mri,
                    parms,
                    ratio,
                    log.as_mut().map(|f| f as &mut dyn Write),
                )?;
            }
            if parms.write_iterations > 0 && g.gdiag & DIAG_WRITE != 0 {
                write_snapshot(g, out, err, env, gcam, gca, mri, parms, parms.start_t)?;
            }
            let rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)? as f32;
            pct_change = (100.0 * f64::from(last_rms - rms) / f64::from(last_rms)) as f32;
            last_rms = rms;
            let line = format!(
                "{}, navgs={navgs}",
                step_line(
                    parms.start_t,
                    f64::from(min_dt),
                    f64::from(rms),
                    f64::from(pct_change),
                    gcam,
                    "PA"
                )
            );
            if let Some(fp) = log.as_mut() {
                let _ = writeln!(fp, "{line}");
                let _ = fp.flush();
            }
            if g.gdiag & DIAG_SHOW != 0 {
                let _ = writeln!(out, "{line}");
            }
            parms.start_t += 1;
            if f64::from(pct_change) <= parms.tol {
                break;
            }
        }
        navgs /= 4;
        if navgs < 1 {
            break;
        }
        level -= 1;
    }
    let _ = last_rms;
    parms.dt = f64::from(orig_dt);
    Ok(NO_ERROR)
}
