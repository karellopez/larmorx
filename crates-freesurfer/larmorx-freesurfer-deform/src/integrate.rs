// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's integration by epochs (`mris_sphere`; relay 72 of track D):
//! `utils/mrisurf_integrate.cpp`'s `MRISintegrate` (lines 407-760), `mrisIntegrationEpoch`
//! (lines 242-345) and `MRISquickSphere` (lines 2596-2723), with `utils/mrisurf_deform.cpp`'s
//! `mrisLogStatus` (lines 508-640) and `utils/mrisurf_sseTerms.cpp`'s `SseTerms_MRIS::Error`
//! (`mrisComputeError`, lines 2422-2502): [`integrate`], [`integration_epoch`], [`quick_sphere`],
//! [`log_status`], [`compute_error`]; `MRISunfold` (lines 2283-2590) and `utils/mrisurf_deform.cpp`'s
//! `mrisRemoveNegativeArea` (lines 2001-2143): [`unfold`], [`remove_negative_area`].

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_1538;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse::{add64, div, div64, mul64, sqrt64, sub64};
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::delta_angle;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{ORIGINAL_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{
    facenorm, metric, mp, nbhd, positions, props, props6, sampdist, topology, toprest, valmarks,
};

use crate::inflate::{bounded, open_log, write_snapshot};
use crate::parms::{
    INTEGRATE_ADAPTIVE, INTEGRATE_LINE_MINIMIZE, INTEGRATE_LM_SEARCH, INTEGRATE_MOMENTUM,
    IntegrationParms, log_integration_parms,
};
use crate::project::project_surface;
use crate::sse::{compute_sse, distance_error};
use crate::timestep::momentum_time_step;
use crate::{areaterms, curv, dxyz, linemin};

/// `IPFLAG_QUICK`: the tolerances are not scaled.
pub const IPFLAG_QUICK: i32 = 0x0004;
/// `IP_RETRY_INTEGRATION`: momentum steps between two line minimizations.
pub const IP_RETRY_INTEGRATION: i32 = 0x0040;
/// `IPFLAG_NOSCALE_TOL`.
pub const IPFLAG_NOSCALE_TOL: i32 = 0x8000;
/// `MAX_SMALL`, `TOTAL_SMALL` (`include/mrisurf_base.h`).
const MAX_SMALL: i32 = 50000;
const TOTAL_SMALL: f64 = 15000.0;
/// `RIGHT_HEMISPHERE`.
const RIGHT_HEMISPHERE: i32 = 1;

/// `%2.<p>f` of a value.
fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

fn hemi(mris: &Mris) -> &'static str {
    if mris.hemisphere == RIGHT_HEMISPHERE {
        "rh"
    } else {
        "lh"
    }
}

/// The log file `<hemi>.<base_name>.out` opened when none is (`w`, or `a` when `start_t` is not
/// 0); the name cut at 1,023 bytes with `<function>: Truncation on line <line>`.
pub(crate) fn ensure_log(
    io: &mut Io,
    dir: Option<&Path>,
    mris: &Mris,
    parms: &mut IntegrationParms,
    function: &str,
    line: i32,
) -> Result<(), Fatal> {
    if parms.fp.is_some() {
        return Ok(());
    }
    let name = bounded(
        io.err,
        format!("{}.{}.out", hemi(mris), parms.base_name),
        function,
        line,
    );
    open_log(io, dir, parms, &name, parms.start_t != 0)
}

/// `mrisLogIntegrationParms` into the log file (when one is open).
pub(crate) fn log_parms_fp(g: &Globals, io: &mut Io, mris: &Mris, parms: &mut IntegrationParms) {
    let first = !parms.log_first_done;
    parms.log_first_done = true;
    if let Some(mut fp) = parms.fp.take() {
        log_integration_parms(g, io.env, &mut fp, mris, parms, first);
        parms.fp = Some(fp);
    }
}

/// `mrisLogIntegrationParms` on standard error.
fn log_parms_err(g: &Globals, io: &mut Io, mris: &Mris, parms: &mut IntegrationParms) {
    let first = !parms.log_first_done;
    parms.log_first_done = true;
    log_integration_parms(g, io.env, &mut *io.err, mris, parms, first);
}

/// `SseTerms_MRIS::Error(parms, ...)` (`mrisComputeError`): the area and angle error sums over the
/// unripped faces (`area_scale * area - orig_area` in double, the scale `orig_area / total_area` in
/// `float`, 1 for a patch; each angle's `deltaAngle`; a sum that is not finite ends the program
/// with `sse (<area %f>, <angle %f>) is not finite at face <fno>!`), the correlation error
/// ([`crate::corr::correlation_error`]), the distance error when `l_dist` is set, the quadratic curvature SSE;
/// returned: the RMS area, angle (radians), curvature (0 on a plane), distance and correlation
/// errors (in `float`) and the SSE ([`compute_sse`]).
pub fn compute_error(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(f64, [f32; 5]), Fatal> {
    let area_scale = if mris.patch != 0 {
        1.0
    } else {
        f64::from(div(mris.orig_area, mris.total_area))
    };
    let (mut sse_area, mut sse_angle) = (0.0f64, 0.0f64);
    let mut ntriangles = 0i32;
    for fno in 0..usize::try_from(mris.nfaces).unwrap_or(0) {
        if mris.face(fno).ripflag != 0 {
            continue;
        }
        let orig_area = facenorm::get_face_norm(mris, fno).orig_area;
        ntriangles += 1;
        let face = mris.face(fno);
        let delta = sub64(
            mul64(area_scale, f64::from(face.area)),
            f64::from(orig_area),
        );
        sse_area = add64(sse_area, mul64(delta, delta));
        for ano in 0..3 {
            let d = f64::from(delta_angle(face.angle[ano], face.orig_angle[ano]));
            sse_angle = add64(sse_angle, mul64(d, d));
        }
        if !sse_area.is_finite() || !sse_angle.is_finite() {
            let ff =
                |x: f64| larmorx_freesurfer_core::cstd::format_double("%f", x).unwrap_or_default();
            log::error_exit(
                g,
                io.err,
                ERROR_BADPARM,
                &format!(
                    "sse ({}, {}) is not finite at face {fno}!\n",
                    ff(sse_area),
                    ff(sse_angle)
                ),
            )?;
        }
    }
    let sse_corr = crate::corr::correlation_error(g, io, mris, parms)?;
    let sse_dist = if f64::from(parms.l_dist).abs() < 1e-15 {
        0.0
    } else {
        distance_error(g, io, mris, parms)?
    };
    let sse_curv = curv::quadratic_curvature_sse(g, io, mris, f64::from(parms.l_curv))?;
    let mut total_neighbors = 0i32;
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        if mris.vertex(vno).ripflag == 0 {
            total_neighbors += i32::from(mris.topology(vno).vtotal) + 1;
        }
    }
    let nv = topology::valid_vertices(mris) as f32;
    let curv_rms = if mris.status != MrisStatus::PLANE {
        sqrt64(div64(sse_curv, f64::from(nv))) as f32
    } else {
        0.0
    };
    let dist_rms = sqrt64(div64(sse_dist, f64::from(total_neighbors))) as f32;
    let area_rms = sqrt64(div64(sse_area, f64::from(ntriangles))) as f32;
    let angle_rms = sqrt64(div64(sse_angle, f64::from(ntriangles * 3))) as f32;
    let corr_rms = sqrt64(div64(sse_corr, f64::from(nv))) as f32;
    let rms = compute_sse(g, sg, io, mris, parms)?;
    Ok((rms, [area_rms, angle_rms, curv_rms, dist_rms, corr_rms]))
}

/// `mrisLogStatus(mris, parms, fp, dt, old_sse)`: nothing without `DIAG_SHOW`. With the tangential
/// spring weight set: `<t %3.3d>: dt: <%2.4f>, sse: <%2.1f>  neg: <n> (%<%2.3f>:%<%2.2f>), avgs:
/// <n>, <%2.2f>%` (the SSE only when both distances are allocated, else 0; the change from
/// `old_sse` in percent when it is positive). Otherwise (a spherical patch prints nothing):
/// (with a correlation weight or several fields [`crate::corr::status_line`]'s line, then the
/// fields' own on standard output: [`crate::fields::status_fields`])
/// `<t %3.3d>: dt: <%2.2f>, sse: <%2.1f> (<area rms %2.3f>, <angle rms degrees %2.1f>, <dist rms
/// %2.3f>), neg: <n> (%<%2.3f>:%<%2.2f>), avgs: <n>` ([`compute_error`], only when both distances
/// are allocated); `neg` the negative faces, the percentages the negative area's share of the
/// total and of the original area.
#[allow(clippy::too_many_arguments)]
pub fn log_status(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    to_fp: bool,
    dt: f32,
    old_sse: f32,
) -> Result<(), Fatal> {
    if g.gdiag & DIAG_SHOW == 0 {
        return Ok(());
    }
    let do_sse = mris.dist_alloced_flags == 3;
    let negative = props::count_negative_faces(mris);
    let neg_pct = div64(
        mul64(100.0, f64::from(mris.neg_area)),
        f64::from(mris.neg_area + mris.total_area),
    );
    let neg_orig_pct = div64(
        mul64(100.0, f64::from(mris.neg_orig_area)),
        f64::from(mris.orig_area),
    );
    let borrowed = crate::fields::borrow_curvature_field(parms);
    let line = if parms.l_thick_min != 0.0
        || parms.l_thick_parallel != 0.0
        || parms.l_thick_normal != 0.0
        || parms.l_ashburner_triangle != 0.0
        || parms.l_tspring != 0.0
        || parms.l_thick_spring != 0.0
    {
        let sse = if do_sse {
            compute_sse(g, sg, io, mris, parms)? as f32
        } else {
            0.0
        };
        let pct_change = if old_sse > 0.0 {
            (100.0 * (old_sse - sse)) / old_sse
        } else {
            0.0
        };
        format!(
            "{:03}: dt: {}, sse: {}  neg: {negative} (%{}:%{}), avgs: {}, {}%\n",
            parms.t,
            f(f64::from(dt), 4),
            f(f64::from(sse), 1),
            f(neg_pct, 3),
            f(neg_orig_pct, 2),
            parms.n_averages,
            f(f64::from(pct_change), 2)
        )
    } else {
        let (sse, rms) = if do_sse {
            let (s, r) = compute_error(g, sg, io, mris, parms)?;
            (s as f32, r)
        } else {
            (0.0, [0.0; 5])
        };
        if borrowed {
            parms.l_corr = 0.0;
        }
        if mris.status == MrisStatus::SPHERICAL_PATCH {
            return Ok(());
        }
        // `DEGREES(x)`: `(360 x) / (2 M_PI)` in double
        let degrees = div64(mul64(360.0, f64::from(rms[1])), 2.0 * std::f64::consts::PI) as f32;
        let corr = crate::corr::status_line(
            parms,
            dt,
            sse,
            rms,
            degrees,
            negative,
            neg_pct,
            neg_orig_pct,
        );
        corr.unwrap_or_else(|| {
            format!(
                "{:03}: dt: {}, sse: {} ({}, {}, {}), neg: {negative} (%{}:%{}), avgs: {}\n",
                parms.t,
                f(f64::from(dt), 2),
                f(f64::from(sse), 1),
                f(f64::from(rms[0]), 3),
                f(f64::from(degrees), 1),
                f(f64::from(rms[3]), 3),
                f(neg_pct, 3),
                f(neg_orig_pct, 2),
                parms.n_averages
            )
        })
    };
    if to_fp {
        if let Some(fp) = parms.fp.as_mut() {
            let _ = fp.write_all(line.as_bytes());
        }
    } else {
        let _ = io.err.write_all(line.as_bytes());
    }
    crate::fields::status_fields(io.out, mris, parms);
    Ok(())
}

/// The integration types and weights `MRISintegrate` would reach without a ported routine: an
/// error naming the first (`MRISintegrate: <what> is not ported yet (larmorx)`, `ERROR_BADPARM`).
fn refuse_unported(g: &mut Globals, io: &mut Io, parms: &IntegrationParms) -> Result<(), Fatal> {
    let verbose_write =
        g.gdiag & DIAG_WRITE != 0 && parms.write_iterations > 0 && diag::verbose_on(g);
    let list = [
        (
            "the repulsive ratio term",
            !fzero(f64::from(parms.l_repulse_ratio)),
        ),
        (
            "the nonlinear spring term",
            !fzero(f64::from(parms.l_nlspring)),
        ),
        (
            "the nonlinear tangential spring term",
            !fzero(f64::from(parms.l_nltspring)),
        ),
        (
            "the thickness terms",
            parms.l_thick_min != 0.0
                || parms.l_thick_parallel != 0.0
                || parms.l_thick_normal != 0.0
                || parms.l_thick_spring != 0.0
                || parms.l_ashburner_triangle != 0.0,
        ),
        (
            "the gradient volumes of verbose diagnostics (dx<t>.mgz)",
            verbose_write,
        ),
        (
            "the removal of negative areas between steps",
            parms.remove_neg != 0,
        ),
    ];
    for (what, unported) in list {
        if unported {
            let msg = format!("MRISintegrate: {what} is not ported yet (larmorx)");
            log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        }
    }
    Ok(())
}

/// `MRISintegrate(mris, parms, n_averages)`: the steps taken.
///
/// With `DIAG_WRITE` and no log open, `<hemi>.<base_name>.out` opened (`w` at `start_t` 0, else
/// `a`) and the parameters logged. The tolerance `tol * sqrt((n_averages + 1) / 1024)` (`tol`
/// itself with `IPFLAG_QUICK` or `IPFLAG_NOSCALE_TOL`); with `DIAG_SHOW` `integrating with
/// navgs=<n> and tol=<%2.3e>`. The surface projected onto its kind, its metric properties, the SSE.
/// At `start_t` 0 the status ([`log_status`]; with `DIAG_WRITE` into the log too, and snapshot 0
/// with `write_iterations`). The vertex `Gdiag_no` prints its curvature and position.
///
/// Then up to `niterations` steps numbered on from `start_t`: the second fundamental form when
/// `l_curv` is set; the gradient cleared; the distance term, the area terms
/// ([`areaterms::angle_area_terms`]), the correlation terms ([`crate::corr::gradient_terms`]), the gradient averaged `n_averages` times, the spring,
/// tangential spring and quadratic curvature terms; the step (the line minimization, the line
/// search: [`linemin::line_minimize_search`], a momentum step, or an adaptive step:
/// [`crate::timestep::adaptive_time_step`]); the surface projected, its metric properties, the SSE. A step that lowers the SSE by
/// less than the tolerance (relatively) counts as small (50,000 in a row, or 15,000 in all, each
/// larger step taking back a quarter, end the steps); the status logged; with `DIAG_WRITE` and
/// `write_iterations` a snapshot every `write_iterations` steps; the steps end when the SSE is 0,
/// when its relative fall in percent is below the tolerance, or when the step was 0. The SSE at
/// the end is kept in `ending_sse`.
pub fn integrate(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    n_averages: i32,
) -> Result<i32, Fatal> {
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let show = g.gdiag & DIAG_SHOW != 0;
    if dwrite && parms.fp.is_none() {
        ensure_log(io, dir, mris, parms, "MRISintegrate", 421)?;
        log_parms_fp(g, io, mris, parms);
    }
    refuse_unported(g, io, parms)?;
    let write_iterations = parms.write_iterations;
    let mut niterations = parms.niterations;
    let tol = if parms.flags & IPFLAG_QUICK == 0 && parms.flags & IPFLAG_NOSCALE_TOL == 0 {
        mul64(
            parms.tol,
            sqrt64(div64(add64(f64::from(n_averages), 1.0), 1024.0)),
        )
    } else {
        parms.tol
    };
    let sse_thresh = tol;
    if show {
        let e = larmorx_freesurfer_core::cstd::format_double("%2.3e", tol).unwrap_or_default();
        let _ = writeln!(io.out, "integrating with navgs={n_averages} and tol={e}");
    }
    if parms.averager.is_some() {
        // (relay 79 of track C: the epoch's compact arrays, kept from the integration before)
        crate::trial::settle(g, sg, io, mris, parms)?;
    } else {
        project_surface(g, sg, io, mris)?;
        mp::compute_metric_properties(g, sg, io, mris)?;
        // relay 79 of track C (speed): the steps in compact arrays, where they serve
        crate::trial::begin(g, sg, io, mris, parms)?;
    }
    let mut sse = compute_sse(g, sg, io, mris, parms)?;
    parms.starting_sse = sse;
    let mut old_sse = sse;
    let mut delta_t = 0.0f64;
    niterations = niterations.wrapping_add(parms.start_t);
    parms.t = parms.start_t;
    if parms.start_t == 0 {
        log_status(g, sg, io, mris, parms, false, 0.0, -1.0)?;
        if dwrite {
            log_status(g, sg, io, mris, parms, true, 0.0, -1.0)?;
            if write_iterations > 0 {
                write_snapshot(g, io, dir, mris, parms, 0)?;
            }
        }
    }
    if g.gdiag_no >= 0 && g.gdiag_no < mris.nvertices {
        let v = mris.vertex(g.gdiag_no as usize);
        let _ = writeln!(
            io.out,
            "v {} curvature = {}, position = ({},{},{})",
            g.gdiag_no,
            f(f64::from(v.H), 5),
            f(f64::from(v.x), 3),
            f(f64::from(v.y), 3),
            f(f64::from(v.z), 3)
        );
    }
    let mut total_small = 0.0f64;
    let mut nsmall = 0i32;
    let mut t = parms.start_t;
    parms.t = t;
    while t < niterations {
        if !fzero(f64::from(parms.l_curv)) {
            props6::compute_second_fundamental_form(g, sg, io, dir, mris)?;
        }
        if !crate::trial::gradient(g, sg, io, mris, parms, n_averages)? {
            valmarks::clear_gradient(mris);
            dxyz::distance_term(g, sg, io, dir, mris, parms)?;
            let k = sg.neg_area_k;
            areaterms::angle_area_terms(g, io.out, mris, parms, k);
            crate::corr::gradient_terms(g, io, mris, parms)?;
            let averager = parms.averager.as_deref();
            crate::averages::average_gradients(g, sg, io, mris, averager, n_averages);
        }
        dxyz::spring_term(g, io.out, mris, f64::from(parms.l_spring));
        dxyz::tangential_spring_term(mris, f64::from(parms.l_tspring));
        curv::quadratic_curvature_term(g, io, dir, mris, f64::from(parms.l_curv))?;
        delta_t = match parms.integration_type {
            INTEGRATE_MOMENTUM => momentum_time_step(
                g,
                sg,
                io,
                mris,
                parms.momentum as f32,
                parms.dt as f32,
                tol as f32,
                parms.n_averages as f32,
            )?,
            INTEGRATE_ADAPTIVE => crate::timestep::adaptive_time_step(g, sg, io, mris, parms)?,
            INTEGRATE_LM_SEARCH => linemin::line_minimize_search(g, sg, io, dir, mris, parms)?,
            _ => linemin::line_minimize(g, sg, io, dir, mris, parms)?,
        };
        crate::trial::settle(g, sg, io, mris, parms)?;
        if g.gdiag_no >= 0 && diag::verbose_on(g) && g.gdiag_no < mris.nvertices {
            let h = mris.vertex(g.gdiag_no as usize).H;
            let _ = writeln!(
                io.out,
                "v {} curvature = {}",
                g.gdiag_no,
                f(f64::from(h), 3)
            );
        }
        sse = compute_sse(g, sg, io, mris, parms)?;
        if !fzero(old_sse) && div64(sub64(old_sse, sse), old_sse) < sse_thresh {
            nsmall += 1;
            if nsmall > MAX_SMALL {
                break;
            }
            total_small = add64(total_small, 1.0);
            if total_small > TOTAL_SMALL {
                break;
            }
        } else {
            if total_small > 0.0 {
                total_small = sub64(total_small, 0.25);
            }
            nsmall = 0;
        }
        parms.t += 1;
        log_status(
            g,
            sg,
            io,
            mris,
            parms,
            false,
            delta_t as f32,
            old_sse as f32,
        )?;
        if dwrite {
            log_status(g, sg, io, mris, parms, true, delta_t as f32, -1.0)?;
        }
        if show && (t + 1) % 10 == 0 && diag::verbose_on(g) {
            let mut e: Vec<u8> = Vec::new();
            props::print_tessellation_stats(g, sg, io, mris, &mut e)?;
            let _ = io.err.write_all(&e);
        }
        if write_iterations > 0 && (t + 1) % write_iterations == 0 && dwrite {
            write_snapshot(g, io, dir, mris, parms, t + 1)?;
        }
        if mris.status == MrisStatus::PLANE && mris.neg_area > 4.0 * mris.total_area {
            let msg = "MRISintegrate: flipping a flattened patch (mrisFlipPatch) is not ported yet (larmorx)";
            log::error_exit(g, io.err, ERROR_BADPARM, msg)?;
        }
        if fzero(sse) {
            break;
        }
        if (parms.integration_type == INTEGRATE_LINE_MINIMIZE
            || parms.integration_type == INTEGRATE_LM_SEARCH
            || parms.integration_type == INTEGRATE_MOMENTUM)
            && div64(mul64(100.0, sub64(old_sse, sse)), sse) < tol
        {
            break;
        }
        old_sse = sse;
        if fzero(delta_t) {
            break;
        }
        t += 1;
    }
    let _ = delta_t;
    parms.ending_sse = compute_sse(g, sg, io, mris, parms)?;
    if !parms.keep_mesh {
        crate::trial::end(g, sg, io, mris, parms)?;
    }
    Ok(parms.t - parms.start_t)
}

/// `mrisIntegrationEpoch(mris, parms, base_averages)`: the steps taken. The ratio of the area
/// weight (`l_nlarea`, else `l_area`, `l_parea`, `l_spring`) to the distance weight (`l_corr`, else
/// `l_dist`) printed with `DIAG_SHOW` (`<num>/<denom> = <%2.3f>`) and logged with `DIAG_WRITE`
/// when the distance weight is not 0. Then for `n_averages` from `base_averages` down by quarters
/// until it equals `min_averages`: [`integrate`]; for a positive `n_averages` with
/// `IP_RETRY_INTEGRATION` and a line minimization, `taking momentum steps...`, 10 momentum steps
/// and the line minimization again; `start_t` advanced by each; on a sphere `scale` times
/// `dt_decrease` (at least 1). `n_averages` restored.
pub fn integration_epoch(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    base_averages: i32,
) -> Result<i32, Fatal> {
    let (sdenom, pdenom) = if !fzero(f64::from(parms.l_corr)) {
        ("corr", parms.l_corr)
    } else {
        ("dist", parms.l_dist)
    };
    let (snum, pnum) = if !fzero(f64::from(parms.l_nlarea)) {
        ("nlarea", parms.l_nlarea)
    } else if !fzero(f64::from(parms.l_area)) {
        ("area", parms.l_area)
    } else if !fzero(f64::from(parms.l_parea)) {
        ("parea", parms.l_parea)
    } else {
        ("spring", parms.l_spring)
    };
    let show = g.gdiag & DIAG_SHOW != 0;
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    if show {
        log_parms_err(g, io, mris, parms);
    }
    if dwrite {
        log_parms_fp(g, io, mris, parms);
    }
    if !fzero(f64::from(pdenom)) {
        let ratio = div(pnum, pdenom);
        let line = format!("{snum}/{sdenom} = {}\n", f(f64::from(ratio), 3));
        if show {
            let _ = io.out.write_all(line.as_bytes());
        }
        if dwrite {
            ensure_log(io, dir, mris, parms, "mrisIntegrationEpoch", 291)?;
            if let Some(fp) = parms.fp.as_mut() {
                let _ = fp.write_all(line.as_bytes());
            }
        }
    }
    let old_averages = parms.n_averages;
    let mut total_steps = 0i32;
    let mut n_averages = base_averages;
    parms.keep_mesh = true;
    loop {
        parms.n_averages = n_averages;
        let mut steps = integrate(g, sg, io, dir, mris, parms, n_averages)?;
        if n_averages > 0
            && parms.flags & IP_RETRY_INTEGRATION != 0
            && (parms.integration_type == INTEGRATE_LINE_MINIMIZE
                || parms.integration_type == INTEGRATE_LM_SEARCH)
        {
            let niter = parms.niterations;
            let integration_type = parms.integration_type;
            let _ = writeln!(io.out, "taking momentum steps...");
            parms.integration_type = INTEGRATE_MOMENTUM;
            parms.niterations = 10;
            parms.start_t += steps;
            total_steps += steps;
            steps = integrate(g, sg, io, dir, mris, parms, n_averages)?;
            parms.integration_type = integration_type;
            parms.niterations = niter;
            parms.start_t += steps;
            total_steps += steps;
            steps = integrate(g, sg, io, dir, mris, parms, n_averages)?;
        }
        parms.start_t += steps;
        total_steps += steps;
        let done = n_averages == parms.min_averages;
        if mris.status == MrisStatus::SPHERE {
            if show && diag::verbose_on(g) {
                let mut e: Vec<u8> = Vec::new();
                props::print_tessellation_stats(g, sg, io, mris, &mut e)?;
                let _ = io.err.write_all(&e);
            }
            parms.scale = mul64(parms.scale, parms.dt_decrease);
            if parms.scale < 1.0 {
                parms.scale = 1.0;
            }
        }
        if done {
            break;
        }
        n_averages /= 4;
    }
    parms.keep_mesh = false;
    crate::trial::end(g, sg, io, mris, parms)?;
    parms.n_averages = old_averages;
    Ok(total_steps)
}

/// The neighbourhood sizes whose distances are sampled: `max_nbrs` for each size from `nsize + 1`
/// to `nbhd_size` (`int nbrs[MAX_NBHD_SIZE]`, 200 entries).
fn sampled_nbrs(mris: &Mris, parms: &IntegrationParms) -> Vec<i32> {
    let mut nbrs = vec![0i32; 200];
    let lo = i32::from(mris.nsize) + 1;
    for i in lo..=parms.nbhd_size {
        if let Some(n) = usize::try_from(i).ok().and_then(|i| nbrs.get_mut(i)) {
            *n = parms.max_nbrs;
        }
    }
    nbrs
}

/// What the official `mris_sphere` does after writing the ring sizes past its 200-entry table
/// (FS-1538; measured on the official build, `validation/probes/fs-sphere/`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Overrun {
    /// Nothing seen (or corrected).
    None,
    /// `reproduce`: the quick sphere aborts when it returns (status 134).
    AbortAtEnd,
}

/// FS-1538: `nbhd_size` of 200 rings or more in the quick sphere (`quick`, with or without
/// `use_dists`) or the unfolding. From 458 rings the quick sphere without distances aborts at
/// its end; from 2,110 rings (2,118 with distances; the unfolding from 2,112) the official build
/// crashes before the computation (signal 11). Noted where FreeSurfer's run changes; `reproduce`
/// gives the abort (returned, for the caller's end) and the crash (here).
fn ring_overrun(
    g: &mut Globals,
    parms: &IntegrationParms,
    quick: bool,
    use_dists: bool,
) -> Result<Overrun, Fatal> {
    let n = parms.nbhd_size;
    let crash_from = match (quick, use_dists) {
        (true, false) => 2110,
        (true, true) => 2118,
        (false, _) => 2112,
    };
    let crash = n >= crash_from;
    let abort = !crash && quick && !use_dists && n >= 458;
    if !crash && !abort {
        return Ok(Overrun::None);
    }
    let what = if crash {
        "crashes (signal 11) before the computation"
    } else {
        "computes the sphere, then aborts (*** stack smashing detected ***, status 134)"
    };
    g.notices.add(
        &FS_1538,
        format!(
            "mris_sphere -vnum {n}: FreeSurfer writes the ring sizes past its 200-entry table and {what}"
        ),
    );
    if !g.notices.reproduce() {
        return Ok(Overrun::None);
    }
    if crash {
        return Err(Fatal::Exit(139));
    }
    Ok(Overrun::AbortAtEnd)
}

/// `<i>: <n> | ` for each sampled size, then a line end.
fn nbrs_line(mris: &Mris, parms: &IntegrationParms, nbrs: &[i32]) -> String {
    let mut s = String::new();
    for i in (i32::from(mris.nsize) + 1)..=parms.nbhd_size {
        let n = usize::try_from(i)
            .ok()
            .and_then(|i| nbrs.get(i))
            .copied()
            .unwrap_or(0);
        if n != 0 {
            s.push_str(&format!("{i}: {n} | "));
        }
    }
    s.push('\n');
    s
}

/// `MRISquickSphere(mris, parms, max_passes)` (`mris_sphere -q`).
///
/// A `nbhd_size` of 200 rings or more: FS-1538 ([`ring_overrun`]).
///
/// A quadrangle file's triangle links removed. Distances are used when `l_dist` or `l_nldist` is
/// set and `nbhd_size` exceeds the surface's neighbourhood; then the original surface's distances
/// to `max_nbrs` vertices of each larger ring are sampled ([`sampdist::sample_distances`]). With
/// `DIAG_WRITE` the log `<hemi>.<base_name>.out` opened and the parameters (and sampled sizes)
/// logged; with `DIAG_SHOW` the sizes on standard output and the parameters on standard error.
/// `IP_RETRY_INTEGRATION` set; unless `IPFLAG_QUICK`, `tol` becomes `tol * 1024 /
/// sqrt(n_averages + 1)`. Four epochs with `NEG_AREA_K` 10, 40, 160, 640 (the process's value times 4 each time):
/// each repeats `epoch <e> (K=<%2.1f>), pass <p>, starting sse = <%2.2f>`, an integration epoch
/// ([`integration_epoch`]) and `pass <p> complete, delta sse/iter = <%2.2f>/<steps> = <%2.5f>`
/// while the SSE's fall per step (relative) exceeds `tol`. `NEG_AREA_K` restored; `final distance
/// error %<%2.2f>`; the surface projected onto its kind. With `DIAG_SHOW` the status,
/// `optimization complete.` and `unfolding took <%2.2f> hours`; with `DIAG_WRITE` the hours, the
/// status and the distance error in the log (left open). `max_passes` is not used.
pub fn quick_sphere(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    max_passes: i32,
) -> Result<(), Fatal> {
    let _ = max_passes;
    let orig_k = sg.neg_area_k;
    let start = Timer::new();
    // relay 73 of track D (speed): the metric properties' copy kept from call to call, freed at
    // the end (the values are the same)
    sg.mp_retain();
    toprest::remove_triangle_links(g, sg, io, mris)?;
    let use_dists = (f64::from(parms.l_dist).abs() >= 1e-15
        || f64::from(parms.l_nldist).abs() >= 1e-15)
        && parms.nbhd_size > i32::from(mris.nsize);
    let nbrs = sampled_nbrs(mris, parms);
    let overrun = ring_overrun(g, parms, true, use_dists)?;
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let show = g.gdiag & DIAG_SHOW != 0;
    if dwrite {
        ensure_log(io, dir, mris, parms, "MRISquickSphere", 2622)?;
        log_parms_fp(g, io, mris, parms);
        if use_dists {
            let line = nbrs_line(mris, parms, &nbrs);
            if let Some(fp) = parms.fp.as_mut() {
                let _ = fp.write_all(line.as_bytes());
            }
        }
    }
    if show {
        if use_dists {
            let _ = io.out.write_all(nbrs_line(mris, parms, &nbrs).as_bytes());
        }
        log_parms_err(g, io, mris, parms);
    }
    if use_dists && i32::from(mris.nsize) < parms.nbhd_size {
        if show {
            let _ = write!(io.out, "resampling long-range distances");
        }
        positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
        positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
        sampdist::sample_distances(g, io, dir, mris, &nbrs, parms.nbhd_size)?;
        positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
        valmarks::clear_momentum(mris);
    }
    let base_averages = parms.n_averages;
    parms.flags |= IP_RETRY_INTEGRATION;
    if parms.flags & IPFLAG_QUICK == 0 {
        parms.tol = div64(
            mul64(parms.tol, 1024.0),
            sqrt64(add64(f64::from(base_averages), 1.0)),
        );
    }
    sg.neg_area_k = orig_k;
    for i in 0..4 {
        let mut passno = 0;
        loop {
            let last_sse = compute_sse(g, sg, io, mris, parms)?;
            let _ = writeln!(
                io.out,
                "epoch {} (K={}), pass {}, starting sse = {}",
                i + 1,
                fmt_f(sg.neg_area_k, 2, 1),
                passno + 1,
                f(last_sse, 2)
            );
            let niter = integration_epoch(g, sg, io, dir, mris, parms, base_averages)?;
            let sse = compute_sse(g, sg, io, mris, parms)?;
            let pct_change = div64(sub64(last_sse, sse), mul64(last_sse, f64::from(niter)));
            passno += 1;
            let _ = writeln!(
                io.out,
                "pass {passno} complete, delta sse/iter = {}/{niter} = {}",
                f(div64(sub64(last_sse, sse), last_sse), 2),
                fmt_f(pct_change, 2, 5)
            );
            // `while (pct_change > tol)`: a NaN change ends the passes too
            if pct_change.partial_cmp(&parms.tol) != Some(std::cmp::Ordering::Greater) {
                break;
            }
        }
        sg.neg_area_k = mul64(sg.neg_area_k, 4.0);
    }
    sg.neg_area_k = orig_k;
    let pct_error = metric::percent_distance_error(g, io, mris)?;
    let _ = writeln!(
        io.out,
        "final distance error %{}",
        f(f64::from(pct_error as f32), 2)
    );
    project_surface(g, sg, io, mris)?;
    let msec = start.milliseconds();
    let hours = f(f64::from(div(msec as f32, 1000.0 * 60.0 * 60.0)), 2);
    if show {
        log_status(g, sg, io, mris, parms, false, 0.0, -1.0)?;
        let _ = writeln!(io.out, "optimization complete.");
        let _ = writeln!(io.out, "unfolding took {hours} hours");
    }
    if dwrite {
        if let Some(fp) = parms.fp.as_mut() {
            let _ = writeln!(fp, "unfolding took {hours} hours");
        }
        log_status(g, sg, io, mris, parms, true, 0.0, -1.0)?;
        if let Some(fp) = parms.fp.as_mut() {
            let _ = writeln!(fp, "final distance error %{}", f(pct_error, 2));
        }
    }
    sg.mp_release();
    if overrun == Overrun::AbortAtEnd {
        // FS-1538 (reproduce): the stack check when the quick sphere returns
        let _ = io
            .err
            .write_all(b"*** stack smashing detected ***: terminated\n");
        return Err(Fatal::Exit(134));
    }
    Ok(())
}

/// `neg_area_ratios`: the distance weights of `mrisRemoveNegativeArea`'s passes.
const NEG_AREA_RATIOS: [f32; 5] = [1e-6, 1e-5, 1e-3, 1e-2, 1e-1];
/// `MAX_NEG_AREA_PCT`.
pub const MAX_NEG_AREA_PCT: f32 = 0.005;

#[allow(clippy::too_many_arguments)]
/// `mrisRemoveNegativeArea(mris, parms, base_averages, min_area_pct, max_passes)`: the steps taken
/// (`max_passes` is not used).
///
/// With `DIAG_WRITE` and no log open, `<hemi>.<base_name>.out` opened and the parameters logged;
/// with `DIAG_SHOW` the parameters on standard error. Nothing when the negative area is at most
/// `min_area_pct` percent of the whole. Otherwise the area, parallel area, nonlinear area, spring,
/// distance and correlation weights set to 0; the term kept is the correlation (or else the
/// distance), the one removing negative area the area (`l_area` or `l_parea` set before), else the
/// nonlinear area, else the spring. Five passes: that term's weight 1, the kept one's 1e-6, 1e-5,
/// 1e-3, 1e-2, 1e-1 (with `DIAG_SHOW` `<num>/<denom> = <%2.3f>` on standard output, with
/// `DIAG_WRITE` in the log); each integrates ([`integrate`]) with `n_averages` from
/// `base_averages` down by quarters to 0, `start_t` advanced. The weights restored (the nonlinear
/// area's is not: it keeps the passes' value), `niterations`, `tol`, `n_averages` too.
pub fn remove_negative_area(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    base_averages: i32,
    min_area_pct: f32,
) -> Result<i32, Fatal> {
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let show = g.gdiag & DIAG_SHOW != 0;
    if dwrite && parms.fp.is_none() {
        ensure_log(io, dir, mris, parms, "mrisRemoveNegativeArea", 2017)?;
        log_parms_fp(g, io, mris, parms);
    }
    if show {
        log_parms_err(g, io, mris, parms);
    }
    let pct_neg = div64(
        mul64(100.0, f64::from(mris.neg_area)),
        f64::from(mris.neg_area + mris.total_area),
    ) as f32;
    if pct_neg <= min_area_pct {
        return Ok(0);
    }
    let tol = parms.tol;
    let niter = parms.niterations;
    let old_averages = parms.n_averages;
    let (l_area, l_parea, l_nlarea, l_spring, l_dist, l_corr) = (
        parms.l_area,
        parms.l_parea,
        parms.l_nlarea,
        parms.l_spring,
        parms.l_dist,
        parms.l_corr,
    );
    parms.l_area = 0.0;
    parms.l_parea = 0.0;
    parms.l_dist = 0.0;
    parms.l_corr = 0.0;
    parms.l_spring = 0.0;
    parms.l_nlarea = 0.0;
    let cmod = 1.0f32;
    let denom_corr = !fzero(f64::from(l_corr));
    let sdenom = if denom_corr { "corr" } else { "dist" };
    // 0 area, 1 nlarea, 2 spring
    let (snum, which) = if !fzero(f64::from(l_area)) {
        ("area", 0)
    } else if !fzero(f64::from(l_nlarea)) {
        ("nlarea", 1)
    } else if !fzero(f64::from(l_parea)) {
        ("area", 0)
    } else {
        ("spring", 2)
    };
    let mut total_steps = 0i32;
    // relay 82 of track D (speed): the compact arrays kept from one integration to the next (the
    // neighbours, the original areas and distances are the same in all)
    parms.keep_mesh = true;
    for ratio_d in NEG_AREA_RATIOS {
        match which {
            0 => parms.l_area = 1.0,
            1 => parms.l_nlarea = 1.0,
            _ => parms.l_spring = 1.0,
        }
        let denom = cmod * ratio_d;
        if denom_corr {
            parms.l_corr = denom;
        } else {
            parms.l_dist = denom;
        }
        let ratio = div(1.0, denom);
        let line = format!("{snum}/{sdenom} = {}\n", f(f64::from(ratio), 3));
        if show {
            let _ = io.out.write_all(line.as_bytes());
        }
        if dwrite && let Some(fp) = parms.fp.as_mut() {
            let _ = fp.write_all(line.as_bytes());
        }
        let mut n_averages = base_averages;
        loop {
            parms.n_averages = n_averages;
            let steps = integrate(g, sg, io, dir, mris, parms, n_averages)?;
            parms.start_t += steps;
            total_steps += steps;
            if n_averages == 0 {
                break;
            }
            n_averages /= 4;
        }
    }
    parms.keep_mesh = false;
    crate::trial::end(g, sg, io, mris, parms)?;
    parms.n_averages = old_averages;
    parms.l_area = l_area;
    parms.l_parea = l_parea;
    parms.l_spring = l_spring;
    parms.l_dist = l_dist;
    parms.l_corr = l_corr;
    parms.niterations = niter;
    parms.tol = tol;
    Ok(total_steps)
}

/// `area_coefs` and `dist_coefs`: the weights of `MRISunfold`'s three epochs.
const AREA_COEFS: [f32; 3] = [1.0, 1.0, 0.1];
const DIST_COEFS: [f32; 3] = [0.1, 1.0, 1.0];

/// `MRISunfold(mris, parms, max_passes)` (`utils/mrisurf_integrate.cpp` 2283-2590): `mris_sphere`
/// without `-q`.
///
/// `MRISunfold() max_passes = <n> -------`, the parameters (`mrisLogIntegrationParms` on standard
/// output) and a line of dashes. A quadrangle file's triangle links removed. With `DIAG_WRITE` the
/// log opened and the parameters and sampled sizes logged; with `DIAG_SHOW` the sizes on standard
/// output and the parameters on standard error. Then `max_passes` passes: the original surface's
/// metric properties and its distances to `max_nbrs` vertices of each ring up to `nbhd_size`
/// sampled ([`sampdist::sample_distances`]), the current positions' metric properties, the
/// momentum cleared (`FS_MEASURE_DISTANCES` set: `outputting distance errors to distance.log...`,
/// each pair's original and sampled distance into `distance.log`, status 1); unless
/// `IPFLAG_QUICK`, `  mrisRemoveNegativeArea()` and the negative area removed
/// ([`remove_negative_area`] at `tol` 0.5 and at most 30 steps); then three epochs (the last
/// skipped on a sphere) with the distance and area (or nonlinear area) weights 0.1/1, 1/1, 1/0.1,
/// each after `pass <p>: epoch <e> of 3 starting distance error %<%2.2f>`. Then `unfolding complete -
/// removing small folds...`, `starting distance error %<%2.2f>`; the remaining folds removed with
/// the nonlinear area weight 1, the distance weight 0.1, `tol` 0.01 (`removing remaining folds...`;
/// the neighbourhood reset to 1 with its old mean neighbour count kept unless
/// `MRIS_SPHERE_NEW_BEHAVIOR` is set, at most 32 averages), the neighbourhood reset to 3; `final
/// distance error %<%2.2f>`; the surface projected; with `DIAG_SHOW`/`DIAG_WRITE` the status and
/// the hours; `MRISunfold() return, current seed <seed>`.
///
/// A `nbhd_size` of 200 rings or more: FS-1538 ([`ring_overrun`]).
pub fn unfold(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    max_passes: i32,
) -> Result<(), Fatal> {
    let _ = writeln!(io.out, "MRISunfold() max_passes = {max_passes} -------");
    {
        let first = !parms.log_first_done;
        parms.log_first_done = true;
        log_integration_parms(g, io.env, &mut *io.out, mris, parms, first);
    }
    let _ = writeln!(io.out, "--------------------");
    let use_nl_area = !fzero(f64::from(parms.l_nlarea));
    // relay 73 of track D (speed): the metric properties' copy kept from call to call, freed at
    // the end (the values are the same)
    sg.mp_retain();
    toprest::remove_triangle_links(g, sg, io, mris)?;
    let start = Timer::new();
    let nbrs = sampled_nbrs(mris, parms);
    ring_overrun(g, parms, false, false)?;
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let show = g.gdiag & DIAG_SHOW != 0;
    let unported = |g: &mut Globals, io: &mut Io, what: &str| -> Result<(), Fatal> {
        let msg = format!("MRISunfold: {what} is not ported yet (larmorx)");
        log::error_exit(g, io.err, ERROR_BADPARM, &msg)
    };
    if parms.complete_dist_mat != 0 {
        unported(
            g,
            io,
            "the complete distance matrix (MRIScomputeAllDistances)",
        )?;
    }
    if dwrite {
        ensure_log(io, dir, mris, parms, "MRISunfold", 2321)?;
        log_parms_fp(g, io, mris, parms);
        let line = nbrs_line(mris, parms, &nbrs);
        if let Some(fp) = parms.fp.as_mut() {
            let _ = fp.write_all(line.as_bytes());
        }
    }
    if show {
        let _ = io.out.write_all(nbrs_line(mris, parms, &nbrs).as_bytes());
        log_parms_err(g, io, mris, parms);
    }
    let base_averages = parms.n_averages;
    let niter = parms.niterations;
    for passno in 0..max_passes {
        if show {
            let _ = write!(io.out, "resampling long-range distances");
        }
        positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
        positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
        mp::compute_metric_properties(g, sg, io, mris)?;
        sampdist::sample_distances(g, io, dir, mris, &nbrs, parms.nbhd_size)?;
        positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
        mp::compute_metric_properties(g, sg, io, mris)?;
        valmarks::clear_momentum(mris);
        if io.env.get("FS_MEASURE_DISTANCES").is_some() {
            measure_distances(io, dir, mris);
            return Err(Fatal::Exit(1));
        }
        if io.env.get("FS_DISTURB_DISTANCES").is_some() {
            unported(g, io, "FS_DISTURB_DISTANCES (MRISdisturbOriginalDistances)")?;
        }
        if io.env.get("FS_SPHERE").is_some() || io.env.get("FS_PLANE").is_some() {
            unported(g, io, "FS_SPHERE and FS_PLANE (MRISstoreAnalyticDistances)")?;
        }
        if parms.flags & IPFLAG_QUICK == 0 {
            let tol = parms.tol;
            parms.tol = 0.5;
            if niter > 30 {
                parms.niterations = 30;
            }
            let _ = writeln!(io.out, "  mrisRemoveNegativeArea()");
            remove_negative_area(g, sg, io, dir, mris, parms, base_averages, MAX_NEG_AREA_PCT)?;
            parms.niterations = niter;
            parms.tol = tol;
        }
        for i in 0..3usize {
            if mris.status == MrisStatus::SPHERE && i == 2 {
                continue;
            }
            let pct_error = metric::percent_distance_error(g, io, mris)?;
            let pe = f(f64::from(pct_error as f32), 2);
            if dwrite && let Some(fp) = parms.fp.as_mut() {
                let _ = writeln!(
                    fp,
                    "pass {passno}: epoch {} of 3 starting distance error %{pe}",
                    i + 1
                );
            }
            let _ = writeln!(
                io.out,
                "pass {}: epoch {} of 3 starting distance error %{pe}",
                passno + 1,
                i + 1
            );
            parms.l_dist = DIST_COEFS[i];
            if use_nl_area {
                parms.l_nlarea = AREA_COEFS[i];
            } else {
                parms.l_area = AREA_COEFS[i];
            }
            // `ANGLE_AREA_SCALE * l_area`, ANGLE_AREA_SCALE 0.0
            parms.l_angle = (0.0 * f64::from(parms.l_area)) as f32;
            if i == 2 {
                parms.starting_sse = compute_sse(g, sg, io, mris, parms)?;
            }
            integration_epoch(g, sg, io, dir, mris, parms, base_averages)?;
        }
        if use_nl_area {
            parms.l_nlarea = AREA_COEFS[2];
        } else {
            parms.l_area = AREA_COEFS[2];
        }
        parms.l_dist = DIST_COEFS[2];
        parms.ending_sse = compute_sse(g, sg, io, mris, parms)?;
    }
    let _ = writeln!(io.out, "unfolding complete - removing small folds...");
    let pct_error = metric::percent_distance_error(g, io, mris)?;
    let pe = f(f64::from(pct_error as f32), 2);
    if dwrite && let Some(fp) = parms.fp.as_mut() {
        let _ = writeln!(fp, "starting distance error %{pe}");
    }
    let _ = writeln!(io.out, "starting distance error %{pe}");
    parms.l_nlarea = 1.0;
    parms.l_area = 0.0;
    parms.l_dist = 0.1;
    parms.l_angle = (0.0 * f64::from(parms.l_nlarea)) as f32;
    parms.niterations = niter;
    parms.tol = 1e-2;
    toprest::store_vtotal_in_v3num(mris);
    let _ = writeln!(io.out, "removing remaining folds...");
    let incorrect_avg_nbrs = mris.avg_nbrs;
    nbhd::reset_neighborhood_size(g, io, mris, 1)?;
    if io.env.get("MRIS_SPHERE_NEW_BEHAVIOR").is_none() {
        mris.avg_nbrs = incorrect_avg_nbrs;
    }
    let navgs = if base_averages > 32 {
        32
    } else {
        base_averages
    };
    remove_negative_area(g, sg, io, dir, mris, parms, navgs, MAX_NEG_AREA_PCT)?;
    nbhd::reset_neighborhood_size(g, io, mris, 3)?;
    if mris.status == MrisStatus::PLANE && parms.complete_dist_mat == 0 {
        unported(g, io, "the final smoothing of a plane")?;
    }
    let pct_error = metric::percent_distance_error(g, io, mris)?;
    let _ = writeln!(
        io.out,
        "final distance error %{}",
        f(f64::from(pct_error as f32), 2)
    );
    project_surface(g, sg, io, mris)?;
    let msec = start.milliseconds();
    let hours = f(f64::from(div(msec as f32, 1000.0 * 60.0 * 60.0)), 2);
    if show {
        log_status(g, sg, io, mris, parms, false, 0.0, -1.0)?;
        let _ = writeln!(io.out, "optimization complete.");
        let _ = writeln!(io.out, "unfolding took {hours} hours");
    }
    if dwrite {
        if let Some(fp) = parms.fp.as_mut() {
            let _ = writeln!(fp, "unfolding took {hours} hours");
        }
        log_status(g, sg, io, mris, parms, true, 0.0, -1.0)?;
        if let Some(fp) = parms.fp.as_mut() {
            let _ = writeln!(fp, "final distance error %{}", f(pct_error, 2));
        }
        parms.fp = None;
    }
    let _ = writeln!(
        io.out,
        "MRISunfold() return, current seed {}",
        larmorx_freesurfer_core::random::get_random_seed(g)
    );
    let _ = io.out.flush();
    sg.mp_release();
    Ok(())
}

/// `FS_MEASURE_DISTANCES`: `outputting distance errors to distance.log...` on standard output and,
/// for each unripped vertex and each unripped neighbour of its whole neighbourhood, `<original
/// distance %2.4f>  <sampled original distance %2.4f>` (the first from the original positions,
/// `float` differences squared and summed, its root in double stored as `float`) into
/// `distance.log` in the current folder.
fn measure_distances(io: &mut Io, dir: Option<&Path>, mris: &Mris) {
    let _ = writeln!(io.out, "outputting distance errors to distance.log...");
    let mut s = String::new();
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let vt = mris.topology(vno);
        let total = usize::try_from(vt.vtotal).unwrap_or(0);
        let list = vt.v.as_deref().map_or(&[][..], |l| &l[..total]);
        for (n, &m) in list.iter().enumerate() {
            let vn = mris.vertex(usize::try_from(m).expect("a neighbour"));
            if vn.ripflag != 0 {
                continue;
            }
            let (dx, dy, dz) = (vn.origx - v.origx, vn.origy - v.origy, vn.origz - v.origz);
            let d = (f64::from(dx * dx + dy * dy + dz * dz)).sqrt() as f32;
            let o = v.dist_orig.as_deref().map_or(0.0, |o| o[n]);
            s.push_str(&format!("{}  {}\n", f(f64::from(d), 4), f(f64::from(o), 4)));
        }
    }
    let path = match dir {
        Some(d) => d.join("distance.log"),
        None => Path::new("distance.log").to_path_buf(),
    };
    let _ = std::fs::write(path, s);
}
