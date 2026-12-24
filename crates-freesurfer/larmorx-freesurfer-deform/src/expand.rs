// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's expansion outwards (`utils/mrisurf_timeStep.cpp`'s `MRISexpandSurface`, lines
//! 2056-2402; relay 73 of track D, for `mris_sphere -expand`): [`expand_surface`] on the path
//! `mris_sphere` takes (no thickness, one surface, a parameter block), with the files of a
//! diagnostic run (`-W`, relay 83: the distances to the targets and the surface of the targets).
//! Its integration steps, the thickness and the several-surface paths are not ported yet: a call
//! that would reach them ends with an error naming them.
//!
//! Defect (`larmorx_core::defects`): **FS-1536** (rule A): with no target weight (`l_location`
//! 0, as every `mris_sphere` call has) the step count is `nint` of an infinity or a NaN (x86-64:
//! -2147483648), and with no averages the spring weight becomes `0 x sqrt(0/0)`, a NaN; the
//! inflation after it then moves every vertex to NaN and the official program crashes (signal
//! 11), or, with `-iavgs` of 1 or more, its start time has wrapped to -2147483648 and the next
//! round runs 2^31 steps. larmorx takes no step and keeps the spring weight by default;
//! `reproduce` gives FreeSurfer's numbers, its crash's status and, for the endless round, an
//! error. **FS-1882** (a crash): with `-debug` and `-W` the status line goes to a log that nothing
//! has opened yet: `reproduce` ends as FreeSurfer (status 139), the default writes no line there.

use std::path::Path;

use larmorx_core::defects::{FS_1536, FS_1882};
use larmorx_freesurfer_core::cstd::{double_to_int_x86, fmt_f};
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{ORIGINAL_VERTICES, TARGET_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{curvfile, positions, readwrite, valmarks};

use crate::inflate::write_snapshot;
use crate::integrate::{log_parms_fp, log_status};
use crate::parms::{IntegrationParms, log_integration_parms};

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// `MAX_EXP_MM`: the largest move of one step.
const MAX_EXP_MM: f64 = 0.1;

fn unported(g: &mut Globals, io: &mut Io, what: &str) -> Result<i32, Fatal> {
    let msg = format!("MRISexpandSurface: {what} is not ported yet (larmorx)");
    log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
    Ok(NO_ERROR)
}

/// The files of a diagnostic run: each vertex's distance to its target (kept as its `d`), then the
/// surface at its targets, its positions kept.
fn write_targets(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &IntegrationParms,
    surf_no: i32,
) -> Result<(), Fatal> {
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    for v in &mut mris.vertices.as_deref_mut().unwrap_or(&mut [])[..nv] {
        let (x, y, z) = (v.x - v.targx, v.y - v.targy, v.z - v.targz);
        v.d = (x * x + y * y + z * z).sqrt();
    }
    let base = parms.base_name.as_str();
    let fname = format!("{base}.target_dist.{surf_no}.mgz");
    let _ = writeln!(io.out, "writing target surface distances to {fname}");
    curvfile::write_d(g, io, dir, mris, &fname)?;
    let fname = format!("{base}.targets.{surf_no}");
    let _ = writeln!(io.out, "writing target surface to {fname}");
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris, TARGET_VERTICES)?;
    readwrite::write(g, io, dir, mris, &fname)?;
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    Ok(())
}

/// `MRISexpandSurface(mris, distance, parms, use_thick, nsurfaces)` with a parameter block, no
/// thickness and one surface (`mris_sphere`'s call). Prints `MRISexpandSurface, use_thick <n>,
/// mri_dtrans 0` on standard output (with `DIAG_SHOW` the parameters on standard error and the
/// status line, with `DIAG_WRITE` both into the log); keeps the positions as the original ones
/// and clears the momentum (with `DIAG_WRITE`, write iterations and start time 0, the snapshot
/// 0); `nrounds = <log2(n_averages) - log2(min_averages + 1) + 2>` and the step count `niter`
/// (`2 |distance| / (l_location nrounds nsurfaces dt MAX_EXP_MM)` to the nearest integer); with
/// `Gdiag_no` the vertex's `moving outwards` line; each unripped vertex's target its original
/// position moved `distance` along its normal (with `Gdiag_no` the vertex's target; with
/// `DIAG_WRITE` every vertex's distance to its target into `<base_name>.target_dist.<n>.mgz` and the
/// surface at its targets into `<base_name>.targets.<n>`, each named first). Then for
/// `avgs` from `n_averages` halving while at least `min_averages`: the spring weight `l_spring x
/// sqrt(min_averages / n_averages)`, the line `***************** integrating with averages =
/// <avgs>, niter = <niter>, l_spring = <%2.3f> ***********************`, `niter` steps, the start
/// time advanced by `niter`, a stop after the round of 0 averages. A newline last (the vertex
/// smoothing of `smooth_averages` is not ported yet). FS-1536: see the module.
#[allow(clippy::too_many_arguments)]
pub fn expand_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    distance: f32,
    parms: &mut IntegrationParms,
    use_thick: i32,
    nsurfaces: i32,
) -> Result<i32, Fatal> {
    let _ = sg;
    let _ = writeln!(
        io.out,
        "MRISexpandSurface, use_thick {use_thick}, mri_dtrans 0"
    );
    let l_spring_orig = f64::from(parms.l_spring);
    if g.gdiag & DIAG_SHOW != 0 {
        let first = !parms.log_first_done;
        parms.log_first_done = true;
        log_integration_parms(g, io.env, &mut *io.err, mris, parms, first);
    }
    if g.gdiag & DIAG_WRITE != 0 {
        // into the log; `mris_sphere` has opened none here: no parameters, and the status line
        // (with `DIAG_SHOW` only) through a null pointer (FS-1882)
        if parms.fp.is_some() {
            log_parms_fp(g, io, mris, parms);
            log_status(g, sg, io, mris, parms, true, 0.0, -1.0)?;
        } else if g.gdiag & DIAG_SHOW != 0 {
            g.notices.add(
                &FS_1882,
                "MRISexpandSurface: a diagnostic run's status line for a log that is not open yet (FreeSurfer 8.2.0 crashes)",
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
        }
    }
    if g.gdiag & DIAG_SHOW != 0 {
        // `mrisLogStatus(mris, parms, stdout, 0, -1)`: the status line on standard output
        let mut sink = std::io::sink();
        let mut to_out = Io {
            out: &mut sink,
            err: &mut *io.out,
            env: io.env,
        };
        log_status(g, sg, &mut to_out, mris, parms, false, 0.0, -1.0)?;
    }
    if nsurfaces > 1 {
        return unported(g, io, "the expansion into several surfaces");
    }
    if use_thick != 0 {
        return unported(g, io, "the expansion by a share of the thickness");
    }
    positions::save_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    if parms.write_iterations > 0 && g.gdiag & DIAG_WRITE != 0 && parms.start_t == 0 {
        write_snapshot(g, io, dir, mris, parms, 0)?;
    }
    valmarks::clear_momentum(mris);
    let lg = |x: f64| larmorx_core::math::log2(x);
    let nrounds = double_to_int_x86(
        lg(f64::from(parms.n_averages)) - lg(f64::from(parms.min_averages + 1)) + 2.0,
    );
    let _ = writeln!(io.out, "nrounds = {nrounds}");
    // `2 * fabs(distance)` in float; `l_location * nrounds * nsurfaces` in float, then `dt` and
    // `MAX_EXP_MM` in double
    let num = 2.0f32 * distance.abs();
    let den =
        f64::from(parms.l_location * nrounds as f32 * nsurfaces as f32) * parms.dt * MAX_EXP_MM;
    let ratio = f64::from(num) / den;
    let fix = g.notices.fix();
    let niter = if ratio.is_finite() {
        nint(g, ratio)
    } else {
        g.notices.add(
            &FS_1536,
            if fix {
                "MRISexpandSurface: no target weight (or no rounds): its step count is not a number; no expansion step (FreeSurfer: -2147483648)"
            } else {
                "MRISexpandSurface: no target weight (or no rounds): its step count is not a number (-2147483648 on x86-64)"
            },
        );
        if fix { 0 } else { nint(g, ratio) }
    };
    if g.gdiag_no >= 0 {
        let _ = writeln!(
            io.out,
            "v {}: moving outwards {}mm",
            g.gdiag_no,
            fmt_f(f64::from(distance), 2, 2)
        );
    }
    for surf_no in 0..nsurfaces.max(0) {
        // the targets (FreeSurfer's loop is OpenMP at the experimental level: one thread)
        for v in mris.vertices.as_deref_mut().unwrap_or(&mut [])
            [..usize::try_from(mris.nvertices).unwrap_or(0)]
            .iter_mut()
        {
            if v.ripflag != 0 {
                continue;
            }
            v.targx = v.origx + v.nx * distance;
            v.targy = v.origy + v.ny * distance;
            v.targz = v.origz + v.nz * distance;
        }
        if g.gdiag_no >= 0 && g.gdiag_no < mris.nvertices {
            let v = mris.vertex(g.gdiag_no as usize);
            let _ = writeln!(
                io.out,
                "v{}, target - {} {} {}",
                g.gdiag_no,
                fmt_f(f64::from(v.targx), 2, 1),
                fmt_f(f64::from(v.targy), 2, 1),
                fmt_f(f64::from(v.targz), 2, 1)
            );
        }
        if g.gdiag & DIAG_WRITE != 0 {
            write_targets(g, io, dir, mris, parms, surf_no)?;
        }
        let mut avgs = parms.n_averages;
        while avgs >= parms.min_averages {
            // `l_spring_orig * sqrt((float)min_averages / (float)n_averages)`: the quotient and
            // its root in float
            let q = parms.min_averages as f32 / parms.n_averages as f32;
            let factor = if q.is_nan() && fix {
                g.notices.add(
                    &FS_1536,
                    "MRISexpandSurface: no averages: the spring weight's factor sqrt(0/0) taken as 1 (FreeSurfer: NaN, which makes the inflation after it crash)",
                );
                1.0
            } else {
                if q.is_nan() {
                    g.notices.add(
                        &FS_1536,
                        "MRISexpandSurface: no averages: the spring weight becomes NaN (0 x sqrt(0/0))",
                    );
                }
                q.sqrt()
            };
            parms.l_spring = (l_spring_orig * f64::from(factor)) as f32;
            let _ = writeln!(
                io.out,
                "***************** integrating with averages = {avgs}, niter = {niter}, l_spring = {} ***********************",
                fmt_f(f64::from(parms.l_spring), 2, 3)
            );
            // `for (n = start_t; n < start_t + niter; n++)` in int
            let end = parms.start_t.wrapping_add(niter);
            let steps = i64::from(end) - i64::from(parms.start_t);
            if steps > 0 {
                if niter < 0 {
                    // FS-1536: the start time wrapped by an earlier round
                    let msg = format!(
                        "MRISexpandSurface: FreeSurfer 8.2.0 runs {steps} steps here (its start time wrapped to {}); not reproduced (larmorx)",
                        parms.start_t
                    );
                    log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
                    return Ok(NO_ERROR);
                }
                return unported(g, io, "the expansion's integration steps");
            }
            parms.start_t = parms.start_t.wrapping_add(niter);
            if avgs == 0 {
                break;
            }
            avgs /= 2;
        }
        if parms.smooth_averages > 0 {
            return unported(
                g,
                io,
                "the smoothing of the vertex positions (smooth_averages)",
            );
        }
        let _ = writeln!(io.out);
    }
    Ok(NO_ERROR)
}
