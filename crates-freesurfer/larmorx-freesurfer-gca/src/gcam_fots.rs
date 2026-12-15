// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The time-step search of `mri_ca_register`'s integration (track A's relay 66; wave 3.3): from
//! gcamorph.cpp `gcamFindOptimalTimeStep` (8020; `GCAM_FOTS_OUTPUT` and `GCAM_FOTS_TIMERS` 0,
//! `SHOW_EXEC_LOC` 0) and `finitep` (7101).

use std::io::Write;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{matrix_inverse, matrix_transpose};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_mri::mri::Mri;

use crate::gca::Gca;
use crate::gcam::{GCAM_VALID, Gcam, gcam_compute_metric_properties};
use crate::gcam_gradient::gcam_compute_rms;
use crate::gcam_parms::GcamParms;
use crate::gcam_step::{gcam_apply_gradient, gcam_clear_momentum, gcam_undo_gradient};

/// `DZERO(x)` (`include/macros.h`): `|x| < 1e-15`.
fn dzero(x: f64) -> bool {
    x.abs() < 1e-15
}

/// `DEQUAL(a, b)`: `DZERO(a - b)`.
fn dequal(a: f64, b: f64) -> bool {
    dzero(a - b)
}

/// `FZERO(x)`: `|x| < FLT_EPSILON`.
fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// `finitep(f)` of a `double` (the parameter is a `float`: the value narrowed first).
fn finitep(f: f64) -> bool {
    (f as f32).is_finite()
}

/// `MatrixMultiply(m1, m2, NULL)`'s new product (`None` when it gives `NULL`).
fn product(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    m1: &Matrix,
    m2: &Matrix,
) -> Result<Option<Matrix>, Fatal> {
    Ok(
        match matrix_multiply(g, out, err, Some(m1), Some(m2), None)? {
            Ret::New(m) => Some(m),
            _ => None,
        },
    )
}

/// One trial step: the gradient applied with `parms.dt`, the RMS of the moved morph, the step
/// undone (the RMS's metric properties, `gcam.neg` among them, are the moved morph's).
#[allow(clippy::too_many_arguments)]
fn trial(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    parms: &GcamParms,
    undo: bool,
) -> Result<f64, Fatal> {
    gcam_apply_gradient(g, out, gcam, parms);
    let rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
    if undo {
        gcam_undo_gradient(g, out, gcam);
    }
    Ok(rms)
}

/// `gcamFindOptimalTimeStep(gcam, parms, mri)`: the time step along the gradient (the nodes' `dx`,
/// `dy`, `dz`) that gives the smallest RMS ([`gcam_compute_rms`]). The momentum cleared; `Gx`,
/// `Gy`, `Gz` and `Gdiag` saved, cleared (-1, 0) for the search and restored at its end.
///
/// The RMS of the morph as it stands is the first minimum, at time step 0. A coefficient `dt` of
/// 0 (`DZERO`) is taken as 1e-6 with `orig dt = 0 in gcamFindOptimalTimeStep` (`ErrorPrintf`);
/// the search starts at `(sqrt(navgs) + 1) * dt / 2560` and ends at `(sqrt(navgs) + 1) * dt *
/// 25600`, the steps multiplied by 4. Each step is applied, its RMS taken and undone. A step
/// with folded nodes (`gcam.neg > 0`) at the start of the range divides the start by 10 and is
/// tried again; with `noneg` 1 a step with folds ends the range; a smaller RMS is the new
/// minimum, and a minimum at the range's end multiplies the end by 10. While the minimum is at
/// the range's start (`DEQUAL`), the range moves down (start times 0.01, end 10 times the start),
/// at most 11 ranges, or until the start is 0 (`DEQUAL`).
///
/// Then four more steps, the minimum's step times 0.8, 0.6, 1.2 and 1.4 (each RMS a new minimum
/// when smaller and the morph has no folds or `noneg` is at most 0), and the least-squares
/// parabola `a dt^2 + 2 b dt + c` through the five (`float` matrices: `MatrixInverse` of `X^T
/// X`); when `a` is finite and not 0 (`FZERO`), the step `-b / a` is tried the same way. The
/// metric properties of the restored morph are computed, `parms.dt` set back (1e-6 when it was
/// 0), and the minimum's step returned.
///
/// `SHOW_NEG` in the environment prints `<n> negative nodes at dt=<dt>` for each step with
/// folds; `gcam_write_grad` above 1 lists the first ten folded nodes of each such step (`gcam(<x>,
/// <y>, <z>) neg, areas = <a1>, <a2>`).
#[allow(clippy::too_many_arguments)]
pub fn gcam_find_optimal_time_step(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    parms: &mut GcamParms,
    mri: &Mri,
) -> Result<f64, Fatal> {
    gcam_clear_momentum(gcam);
    let (gxs, gys, gzs, diag) = (g.gx, g.gy, g.gz, g.gdiag);
    (g.gx, g.gy, g.gz) = (-1, -1, -1);
    g.gdiag = 0;

    let mut min_rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
    let mut min_dt = 0.0f64;

    let mut orig_dt = parms.dt;
    if dzero(orig_dt) {
        orig_dt = 1e-6;
        log::error_printf(
            g,
            err,
            ERROR_BADPARM,
            "orig dt = 0 in gcamFindOptimalTimeStep",
        );
    }
    let scale = f64::from(parms.navgs).sqrt() + 1.0;
    let mut start_dt = scale * orig_dt / 2560.0;
    let mut max_dt = scale * orig_dt * 25600.0;
    let show_neg = env.get("SHOW_NEG").is_some();
    // FS-1481's count (R29.4; a measuring setting, not an option): with LARMORX_MEASURE_FS1481 set,
    // one line on standard error each time the range's first step folds the morph (relay 70)
    let measure_1481 = env.get("LARMORX_MEASURE_FS1481").is_some();

    let mut i = 0;
    loop {
        let first = i == 0;
        i += 1;
        if !first {
            start_dt *= 0.01;
        }
        if dequal(start_dt, 0.0) {
            break;
        }
        parms.dt = start_dt;
        while parms.dt <= max_dt {
            let rms = trial(g, out, err, env, gcam, gca, mri, parms, true)?;
            // FreeSurfer's suppression of negative gradients is switched off (`&& 0`)
            if gcam.neg > 0 && g.gcam_write_grad > 1 {
                let mut k = 0;
                for x in 0..gcam.width {
                    for y in 0..gcam.height {
                        for z in 0..gcam.depth {
                            let n = gcam.node(x, y, z);
                            if n.invalid == GCAM_VALID && n.area < 0.0 {
                                if k < 10 {
                                    let _ = writeln!(
                                        out,
                                        "gcam({x}, {y}, {z}) neg, areas = {}, {}",
                                        fmt_f(f64::from(n.area1), 2, 2),
                                        fmt_f(f64::from(n.area2), 2, 2)
                                    );
                                }
                                k += 1;
                            }
                        }
                    }
                }
            }
            if gcam.neg > 0 && show_neg {
                let _ = writeln!(
                    out,
                    "{} negative nodes at dt={}",
                    gcam.neg,
                    fmt_f(parms.dt, 2, 6)
                );
            }
            if gcam.neg > 0 && dequal(parms.dt, start_dt) {
                if measure_1481 {
                    let _ = writeln!(
                        err,
                        "FS-1481 measure: the first step folds {} nodes (noneg {}, dt {:e}, the search's best so far {:e})",
                        gcam.neg, parms.noneg, parms.dt, min_dt
                    );
                }
                start_dt *= 0.1;
                parms.dt /= 4.0;
                parms.dt *= 4.0;
                continue;
            }
            if gcam.neg != 0 && parms.noneg == 1 {
                break;
            }
            if rms < min_rms {
                min_rms = rms;
                min_dt = parms.dt;
            }
            if dequal(min_dt, max_dt) {
                max_dt *= 10.0;
            }
            parms.dt *= 4.0;
        }
        if i > 10 {
            break;
        }
        max_dt = start_dt * 10.0;
        if !dequal(min_dt, start_dt) {
            break;
        }
    }

    // the parabola through the minimum and four steps around it
    let mut dt_in = [0.0f64; 5];
    let mut rms_out = [0.0f64; 5];
    dt_in[0] = min_dt;
    rms_out[0] = min_rms;
    // dt_in[0] -+ dt_in[0] * .2 and .4, in FreeSurfer's order; the second checked before its undo
    for (k, sub, f, undo_first) in [
        (1, true, 0.2, true),
        (2, true, 0.4, false),
        (3, false, 0.2, true),
        (4, false, 0.4, true),
    ] {
        dt_in[k] = if sub {
            dt_in[0] - dt_in[0] * f
        } else {
            dt_in[0] + dt_in[0] * f
        };
        parms.dt = dt_in[k];
        let rms = trial(g, out, err, env, gcam, gca, mri, parms, undo_first)?;
        rms_out[k] = rms;
        if rms < min_rms && (gcam.neg == 0 || parms.noneg <= 0) {
            min_rms = rms;
            min_dt = parms.dt;
        }
        if !undo_first {
            gcam_undo_gradient(g, out, gcam);
        }
    }
    const N: i32 = 5;
    let mut m_x = matrix_alloc(g, out, err, N, 3, MATRIX_REAL)?.expect("a 5 x 3 matrix");
    let mut v_y = matrix_alloc(g, out, err, N, 1, MATRIX_REAL)?.expect("a vector of 5");
    for r in 1..=N {
        let dt = dt_in[r as usize - 1];
        m_x.set_relt(r, 1, (dt * dt) as f32);
        m_x.set_relt(r, 2, (2.0 * dt) as f32);
        m_x.set_relt(r, 3, 1.0);
        v_y.set_relt(r, 1, rms_out[r as usize - 1] as f32);
    }
    let m_xt = matrix_transpose(g, out, err, &m_x, None)?
        .into_new()
        .expect("the transpose of a 5 x 3 matrix");
    let m_xtx = product(g, out, err, &m_xt, &m_x)?;
    let inv = match matrix_inverse(g, out, err, m_xtx.as_ref(), None)? {
        Ret::New(inv) => Some(inv),
        _ => None,
    };
    if let Some(inv) = inv {
        let m_xty = product(g, out, err, &m_xt, &v_y)?;
        let m_p = match matrix_multiply(g, out, err, Some(&inv), m_xty.as_ref(), None)? {
            Ret::New(m) => m,
            _ => unreachable!("a 3 x 3 matrix times a 3 x 1 vector"),
        };
        // RVECTOR_ELT of the 3 x 1 result: `rptr[1][i]`, its i-th element
        let a = f64::from(m_p.relt(1, 1));
        let b = f64::from(m_p.relt(1, 2));
        if finitep(a) && !fzero(a) {
            parms.dt = -b / a;
            let rms = trial(g, out, err, env, gcam, gca, mri, parms, true)?;
            if rms < min_rms && (gcam.neg == 0 || parms.noneg <= 0) {
                min_rms = rms;
                min_dt = parms.dt;
            }
        }
    }
    // the "#FOTS#" line needs Gdiag, which is 0 here: it never prints (FS-1405)
    let _ = min_rms;

    gcam_compute_metric_properties(g, out, err, env, gcam)?;
    parms.dt = orig_dt;
    (g.gx, g.gy, g.gz) = (gxs, gys, gzs);
    g.gdiag = diag;
    Ok(min_dt)
}
