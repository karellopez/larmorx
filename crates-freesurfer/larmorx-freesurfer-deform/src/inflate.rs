// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's inflation (`utils/mrisurf_integrate.cpp`'s `MRISinflateBrain`, lines 2727-2955,
//! and `utils/mrisurf_io.cpp`'s `mrisWriteSnapshot`, lines 2221-2359; queue items 3.4-07 and
//! 3.1's surface I/O; relay 69 of track D, for `mris_inflate`): [`inflate_brain`],
//! [`write_snapshot`].

use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse::{div, mul64, sqrt, sqrt64};
use larmorx_freesurfer_core::utils::file_name_path;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{
    metric, mp, props, props2, props4, props7, readwrite, sfile, toprest, valmarks,
};

use crate::dxyz;
use crate::parms::{INTEGRATE_MOMENTUM, IntegrationParms, log_integration_parms};
use crate::sse::compute_sse;
use crate::timestep::momentum_time_step;

/// `STRLEN`.
const STRLEN: usize = 1024;
/// The hemisphere codes (`include/mrisurf.h`).
const LEFT_HEMISPHERE: i32 = 0;
const RIGHT_HEMISPHERE: i32 = 1;
const BOTH_HEMISPHERES: i32 = 3;

/// `snprintf(buf, STRLEN, ...)` of `s`: past 1,023 bytes cut, with `<function>: Truncation on
/// line <line>` on standard error.
fn bounded(err: &mut dyn Write, s: String, function: &str, line: i32) -> String {
    if s.len() < STRLEN {
        return s;
    }
    let _ = writeln!(err, "{function}: Truncation on line {line}");
    let mut s = s;
    let mut cut = STRLEN - 1;
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    s.truncate(cut);
    s
}

/// `%2.3f`, `%2.4f`.
fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

/// `mrisWriteSnapshot(mris, parms, t)`: the snapshot's base `<folder of the surface's file
/// name>/<lh|rh|both|unknown>.<base_name>`; with `.geo` in it, `<base before .geo><t
/// %04d>.geo`, else `<base><t %04d>` (each cut at 1,023 bytes with `mrisWriteSnapshot:
/// Truncation on line <line>`). With `DIAG_SHOW` `writing <name>` (no line end) on standard
/// output; the surface written (`MRISwrite`); with `DIAG_SHOW` `done.`. With verbose diagnostics
/// and an area weight, the area error as `<base><t %04d>.area_error`. A patch's snapshot (its
/// patch file and curvature) belongs to `mris_inflate -explode` (not ported yet), as do the
/// thickness weights' vector field, a parameterized sphere's and the correlation's files.
pub fn write_snapshot(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &IntegrationParms,
    t: i32,
) -> Result<i32, Fatal> {
    const F: &str = "mrisWriteSnapshot";
    let hemi = match mris.hemisphere {
        LEFT_HEMISPHERE => "lh",
        BOTH_HEMISPHERES => "both",
        RIGHT_HEMISPHERE => "rh",
        _ => "unknown",
    };
    let path = file_name_path(&mris.fname);
    let base_name = bounded(
        io.err,
        format!("{path}/{hemi}.{}", parms.base_name),
        F,
        2243,
    );
    let fname = if let Some(at) = base_name.find(".geo") {
        bounded(io.err, format!("{}{t:04}.geo", &base_name[..at]), F, 2250)
    } else {
        bounded(io.err, format!("{base_name}{t:04}"), F, 2257)
    };
    let show = g.gdiag & DIAG_SHOW != 0;
    if show {
        let _ = write!(io.out, "writing {fname}");
    }
    if mris.patch != 0
        || parms.l_thick_normal > 0.0
        || parms.l_thick_parallel > 0.0
        || parms.l_thick_min > 0.0
        || parms.l_thick_spring != 0.0
    {
        let msg = "mrisWriteSnapshot: a patch's or a thickness field's snapshot is not ported yet (larmorx)";
        log::error_exit(g, io.err, ERROR_BADPARM, msg)?;
    }
    readwrite::write(g, io, dir, mris, &fname)?;
    if show {
        let _ = writeln!(io.out, "done.");
    }
    if mris.status == MrisStatus::PARAMETERIZED_SPHERE && diag::verbose_on(g) {
        let msg =
            "mrisWriteSnapshot: a parameterized sphere's snapshot is not ported yet (larmorx)";
        log::error_exit(g, io.err, ERROR_BADPARM, msg)?;
    }
    if !fzero(f64::from(parms.l_area)) && diag::verbose_on(g) {
        let name = bounded(io.err, format!("{base_name}{t:04}.area_error"), F, 2338);
        if show {
            let _ = write!(io.out, " {name}...");
        }
        sfile::write_area_error(g, io, dir, mris, &name)?;
    }
    if !fzero(f64::from(parms.l_corr)) && diag::verbose_on(g) {
        let name = bounded(io.err, format!("{base_name}{t:04}.angle_error"), F, 2350);
        if show {
            let _ = write!(io.out, " {name}...");
        }
        sfile::write_angle_error(g, io, dir, mris, &name)?;
    }
    Ok(NO_ERROR)
}

/// `INTEGRATION_PARMS_openFp(parms, name, mode)`: the log file opened (`w` truncates, `a`
/// appends); a failure prints `<file>:<line> Error opening parms.fp using filename <name> mode
/// <mode>` on standard error and ends the program with status 1.
fn open_log(
    io: &mut Io,
    dir: Option<&Path>,
    parms: &mut IntegrationParms,
    name: &str,
    append: bool,
) -> Result<(), Fatal> {
    let path = match dir {
        Some(d) => d.join(name),
        None => Path::new(name).to_path_buf(),
    };
    let r = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .append(append)
        .truncate(!append)
        .open(path);
    match r {
        Ok(file) => {
            parms.fp = Some(file);
            Ok(())
        }
        Err(_) => {
            let _ = writeln!(
                io.err,
                "{}/utils/mrisurf_metricProperties.cpp:8934 Error opening parms.fp using filename {name} mode {}",
                larmorx_freesurfer_core::diag::BUILD_ROOT,
                if append { "a" } else { "w" }
            );
            Err(Fatal::Exit(1))
        }
    }
}

/// `MRISinflateBrain(mris, parms)`.
///
/// A quadrangle file's triangle links removed. With `DIAG_WRITE` the log `<base_name>.out`
/// opened (`w`, or `a` when `start_t` is not 0) and the parameters logged; with `DIAG_SHOW` logged
/// on standard error. The metric properties; with `write_iterations` and `DIAG_WRITE` (and
/// `start_t` 0) snapshot 0. The current positions become the original ones and their distances
/// are computed; the SSE (its value unused) and the RMS height above the tangent planes. When
/// `start_t` is 0: `\rstep 000: RMS=<%2.3f> (target=<%2.3f>)   ` on standard output (with
/// `DIAG_SHOW` `000: dt: 0.0000, rms height=<target>, avgs=<n>`; with `DIAG_WRITE` the same
/// numbers without a line end in the log) and the curvature cleared (it accumulates the sulcal
/// depth).
///
/// Then, for `n_averages` from `parms.n_averages` down by halves to 0 (nothing when negative),
/// with `l_dist = l_dist0 * sqrt(n_averages)` (in double, stored as `float`), up to
/// `niterations` steps, numbered on from `start_t`: the stressed regions torn
/// ([`dxyz::tear_stressed_regions`]); the gradient cleared; the distance term; the gradient
/// averaged `n_averages` times; the normal, tangential and plain spring terms; the normalized
/// spring term; a momentum time step (`n_averages` given as 0); the step's normal component
/// added to the curvature; the metric properties; the SSE; the RMS height. Every 5th step `\rstep
/// <n %03d>: RMS=<%2.3f> (target=<%2.3f>)   ` (with `DIAG_SHOW` `<n %3.3d>: dt: <%2.4f>, rms
/// height=<%2.3f>, avgs=<n>, l_dist=<%2.2f>`; with `DIAG_WRITE` that line in the log); with
/// `scale` above 0 the brain rescaled to its original area (with its message and the
/// tessellation's statistics on standard error); with `write_iterations` and `DIAG_WRITE` a
/// snapshot every `write_iterations` steps; the steps end once the RMS height is below the target
/// (`desired_rms_height`), and so do the passes; `start_t` keeps the step reached. Then
/// `\ninflation complete.` on standard output, the log closed.
///
/// The line minimizations and the adaptive steps (`mris_inflate -lm`), the sphere, expansion,
/// curvature and nonlinear terms and the exploding form (`-explode`) are not ported yet: a weight
/// or a type that needs them ends with an error naming it.
pub fn inflate_brain(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<i32, Fatal> {
    for (what, unported) in [
        ("the exploding form (-explode)", parms.explode_flag != 0),
        (
            "a line minimization or adaptive step (-lm)",
            parms.integration_type != INTEGRATE_MOMENTUM,
        ),
        ("the sphere term", !fzero(f64::from(parms.l_sphere))),
        ("the expansion term", !fzero(f64::from(parms.l_expand))),
        (
            "the curvature term (-curv)",
            !fzero(f64::from(parms.l_curv)),
        ),
        (
            "the nonlinear spring term",
            !fzero(f64::from(parms.l_nlspring)),
        ),
        (
            "the nonlinear tangential spring term",
            !fzero(f64::from(parms.l_nltspring)),
        ),
        ("the Laplacian term", !fzero(f64::from(parms.l_lap))),
        (
            "the nonlinear distance term",
            !fzero(f64::from(parms.l_nldist)),
        ),
    ] {
        if unported {
            let msg = format!("MRISinflateBrain: {what} is not ported yet (larmorx)");
            log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        }
    }
    let write_iterations = parms.write_iterations;
    toprest::remove_triangle_links(g, sg, io, mris)?;
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let show = g.gdiag & DIAG_SHOW != 0;
    if dwrite {
        let fname = bounded(
            io.err,
            format!("{}.out", parms.base_name),
            "MRISinflateBrain",
            2777,
        );
        open_log(io, dir, parms, &fname, parms.start_t != 0)?;
        let first = !parms.log_first_done;
        parms.log_first_done = true;
        if let Some(mut fp) = parms.fp.take() {
            log_integration_parms(g, io.env, &mut fp, mris, parms, first);
            parms.fp = Some(fp);
        }
    }
    if show {
        let first = !parms.log_first_done;
        parms.log_first_done = true;
        log_integration_parms(g, io.env, &mut *io.err, mris, parms, first);
    }
    // relay 70 of track D (speed): the metric properties' copy kept from step to step, freed at
    // the end (the values are the same)
    sg.mp_retain();
    mp::compute_metric_properties(g, sg, io, mris)?;
    let niterations = parms.niterations;
    let desired_rms_height = parms.desired_rms_height;
    if parms.start_t == 0 && parms.write_iterations > 0 && dwrite {
        write_snapshot(g, io, dir, mris, parms, 0)?;
    }
    coords::set_original_xyz_from_xyz(mris);
    metric::compute_original_vertex_distances(g, io, mris)?;
    compute_sse(g, io, mris, parms)?;
    let mut rms_height = props2::rms_tp_height(g, io, mris);
    if parms.start_t == 0 {
        if show {
            let _ = writeln!(
                io.out,
                "000: dt: 0.0000, rms height={}, avgs={}",
                f(desired_rms_height, 3),
                parms.n_averages
            );
        } else {
            let _ = write!(
                io.out,
                "\rstep 000: RMS={} (target={})   ",
                f(rms_height, 3),
                f(desired_rms_height, 3)
            );
        }
        if dwrite && let Some(fp) = parms.fp.as_mut() {
            let _ = write!(
                fp,
                "000: dt: 0.0000, rms height={}, avgs={}",
                f(rms_height, 3),
                parms.n_averages
            );
        }
        metric::clear_curvature(mris);
    }
    let l_dist = f64::from(parms.l_dist);
    let mut n_averages = parms.n_averages;
    while n_averages >= 0 {
        parms.l_dist = mul64(l_dist, sqrt64(f64::from(n_averages))) as f32;
        let mut n = parms.start_t;
        while n < parms.start_t.wrapping_add(niterations) {
            dxyz::tear_stressed_regions(g, sg, io, mris, parms)?;
            valmarks::clear_gradient(mris);
            dxyz::distance_term(g, sg, io, dir, mris, parms)?;
            props7::average_gradients(g, sg, io, mris, n_averages);
            dxyz::normal_spring_term(mris, f64::from(parms.l_nspring));
            dxyz::tangential_spring_term(mris, f64::from(parms.l_tspring));
            dxyz::spring_term(g, io.out, mris, f64::from(parms.l_spring));
            dxyz::normalized_spring_term(g, io.out, mris, f64::from(parms.l_spring_norm));
            let delta_t = momentum_time_step(
                g,
                sg,
                io,
                mris,
                parms.momentum as f32,
                parms.dt as f32,
                parms.tol as f32,
                0.0,
            )?;
            props4::track_total_distance(mris, true);
            mp::compute_metric_properties(g, sg, io, mris)?;
            compute_sse(g, io, mris, parms)?;
            rms_height = props2::rms_tp_height(g, io, mris);
            if (n + 1) % 5 == 0 {
                let line = format!(
                    "{:03}: dt: {}, rms height={}, avgs={n_averages}, l_dist={}",
                    n + 1,
                    f(f64::from(delta_t as f32), 4),
                    f(f64::from(rms_height as f32), 3),
                    f(f64::from(parms.l_dist), 2)
                );
                if show {
                    let _ = writeln!(io.out, "{line}");
                } else {
                    let _ = write!(
                        io.out,
                        "\rstep {:03}: RMS={} (target={})   ",
                        n + 1,
                        f(rms_height, 3),
                        f(desired_rms_height, 3)
                    );
                }
                if dwrite && let Some(fp) = parms.fp.as_mut() {
                    let _ = writeln!(fp, "{line}");
                }
            }
            if parms.scale > 0.0 {
                mp::compute_metric_properties(g, sg, io, mris)?;
                let ratio = sqrt(div(
                    mris.orig_area,
                    larmorx_freesurfer_core::sse::add(mris.total_area, mris.neg_area),
                ));
                let _ = writeln!(
                    io.out,
                    "rescaling brain to retain original surface area {} ({}), current {}",
                    fmt_f(f64::from(mris.orig_area), 2, 0),
                    f(f64::from(ratio), 2),
                    fmt_f(f64::from(mris.total_area), 2, 1)
                );
                mp::scale_brain_area(g, sg, io, mris)?;
                mp::compute_metric_properties(g, sg, io, mris)?;
                let mut e: Vec<u8> = Vec::new();
                props::print_tessellation_stats(g, sg, io, mris, &mut e)?;
                let _ = io.err.write_all(&e);
            }
            if parms.write_iterations > 0 && (n + 1) % write_iterations == 0 && dwrite {
                write_snapshot(g, io, dir, mris, parms, n + 1)?;
            }
            if rms_height < desired_rms_height {
                break;
            }
            n += 1;
        }
        parms.start_t = n;
        if n_averages == 0 || rms_height < desired_rms_height {
            break;
        }
        n_averages /= 2;
    }
    sg.mp_release();
    let _ = write!(io.out, "\ninflation complete.\n");
    if dwrite {
        parms.fp = None;
    }
    Ok(NO_ERROR)
}
