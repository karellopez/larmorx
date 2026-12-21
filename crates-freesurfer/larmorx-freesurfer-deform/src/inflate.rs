// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's inflation (`utils/mrisurf_integrate.cpp`'s `MRISinflateBrain`, lines 2727-2955,
//! and `MRISinflateToSphere`, lines 2961-3092, and `utils/mrisurf_io.cpp`'s `mrisWriteSnapshot`,
//! lines 2221-2359; queue items 3.4-07 and 3.1's surface I/O; relays 69 and 71 of track D, for
//! `mris_inflate`): [`inflate_brain`], [`inflate_to_sphere`], [`write_snapshot`].

use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse::{div, div64, mul64, sqrt, sqrt64};
use larmorx_freesurfer_core::utils::file_name_path;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::cols::PosRip;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{
    curvfile, metric, mp, props, props2, props4, props7, readwrite, sfile, toprest, valcopy,
    valfile, valmarks,
};

use larmorx_core::defects::{FS_1307, FS_1536};

use crate::parms::{
    INTEGRATE_ADAPTIVE, INTEGRATE_LM_SEARCH, INTEGRATE_MOMENTUM, IntegrationParms,
    log_integration_parms,
};
use crate::sse::compute_sse;
use crate::timestep::momentum_time_step;
use crate::{curv, dxyz, linemin};

/// `STRLEN`.
const STRLEN: usize = 1024;
/// The hemisphere codes (`include/mrisurf.h`).
const LEFT_HEMISPHERE: i32 = 0;
const RIGHT_HEMISPHERE: i32 = 1;
const BOTH_HEMISPHERES: i32 = 3;

/// `snprintf(buf, STRLEN, ...)` of `s`: past 1,023 bytes cut, with `<function>: Truncation on
/// line <line>` on standard error.
pub(crate) fn bounded(err: &mut dyn Write, s: String, function: &str, line: i32) -> String {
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
/// and an area weight, the area error as `<base><t %04d>.area_error`. A patch (`mris_inflate
/// -explode`) is written as a surface, then `\nwriting patch to <name>.patch` and its patch file
/// (`MRISwritePatch`), then its `d` values as its curvature (`MRISdToCurv`), `\nwriting curvature to
/// <name>.curv` and that curvature file (`MRISwriteCurvature`), all on standard output. The
/// thickness weights' vector field and a parameterized sphere's files are not ported yet.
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
    if mris.patch != 0 {
        // the surface, then its patch and its `d` values as a curvature beside it
        readwrite::write(g, io, dir, mris, &fname)?;
        let patch = format!("{fname}.patch");
        let _ = writeln!(io.out, "\nwriting patch to {patch}");
        valfile::write_patch(g, io, dir, mris, &patch);
        let curv = format!("{fname}.curv");
        valcopy::d_to_curv(mris);
        let _ = writeln!(io.out, "\nwriting curvature to {curv}");
        curvfile::write_curvature(g, io, dir, mris, &curv, None)?;
    } else if parms.l_thick_normal > 0.0
        || parms.l_thick_parallel > 0.0
        || parms.l_thick_min > 0.0
        || parms.l_thick_spring != 0.0
    {
        let msg = "mrisWriteSnapshot: a thickness field's snapshot is not ported yet (larmorx)";
        log::error_exit(g, io.err, ERROR_BADPARM, msg)?;
    } else {
        readwrite::write(g, io, dir, mris, &fname)?;
    }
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
pub(crate) fn open_log(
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

/// The integration types no ported caller reaches and the weights `MRISinflateBrain` (`sphere`
/// false) or `MRISinflateToSphere` (`sphere` true) would read without a ported term: an error naming
/// the first (`<function>: <what> is not ported yet (larmorx)`, `ERROR_BADPARM`).
fn refuse_unported(
    g: &mut Globals,
    io: &mut Io,
    parms: &IntegrationParms,
    function: &str,
    sphere: bool,
) -> Result<(), Fatal> {
    let mut list = vec![
        (
            "the line search (mrisLineMinimizeSearch)",
            parms.integration_type == INTEGRATE_LM_SEARCH,
        ),
        (
            "the adaptive time step (mrisAdaptiveTimeStep)",
            parms.integration_type == INTEGRATE_ADAPTIVE,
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
    ];
    if sphere {
        list.push((
            "the repulsive ratio term",
            !fzero(f64::from(parms.l_repulse_ratio)),
        ));
    } else {
        list.push((
            "the nonlinear distance term",
            !fzero(f64::from(parms.l_nldist)),
        ));
    }
    for (what, unported) in list {
        if unported {
            let msg = format!("{function}: {what} is not ported yet (larmorx)");
            log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        }
    }
    Ok(())
}

/// The integration step of `MRISinflateBrain` and `MRISinflateToSphere`: the momentum step
/// (`MRISmomentumTimeStep(mris, momentum, dt, tol, 0)`, its `float` arguments) for
/// `INTEGRATE_MOMENTUM`, the line minimization ([`linemin::line_minimize`]) for every other type
/// (the line search and the adaptive step are refused before: [`refuse_unported`]).
fn time_step(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    if parms.integration_type == INTEGRATE_MOMENTUM {
        return momentum_time_step(
            g,
            sg,
            io,
            mris,
            parms.momentum as f32,
            parms.dt as f32,
            parms.tol as f32,
            0.0,
        );
    }
    linemin::line_minimize(g, sg, io, dir, mris, parms)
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
/// ([`dxyz::tear_stressed_regions`]; with `explode_flag` the original area set and the surface
/// renumbered without its ripped faces and vertices, which FreeSurfer refuses while the surface
/// holds its distances: the failed assertion, FS-1307); the gradient cleared; the distance,
/// sphere and expansion terms; the gradient averaged `n_averages` times; the normal and
/// tangential spring terms, the quadratic curvature term ([`curv::quadratic_curvature_term`]), the
/// plain and normalized spring terms; the integration step (a momentum step with `n_averages`
/// given as 0, or for any other type the line minimization, [`linemin::line_minimize`]); the
/// step's old normal component added to the curvature; the metric properties; the SSE; the RMS
/// height. Every 5th step `\rstep
/// <n %03d>: RMS=<%2.3f> (target=<%2.3f>)   ` (with `DIAG_SHOW` `<n %3.3d>: dt: <%2.4f>, rms
/// height=<%2.3f>, avgs=<n>, l_dist=<%2.2f>`; with `DIAG_WRITE` that line in the log); with
/// `scale` above 0 the brain rescaled to its original area (with its message and the
/// tessellation's statistics on standard error); with `write_iterations` and `DIAG_WRITE` a
/// snapshot every `write_iterations` steps; the steps end once the RMS height is below the target
/// (`desired_rms_height`), and so do the passes; `start_t` keeps the step reached. Then
/// `\ninflation complete.` on standard output, the log closed.
///
/// The line search and the adaptive step and the nonlinear, nonlinear tangential, Laplacian and
/// nonlinear distance terms are not ported (no option of `mris_inflate` reaches them): a type or
/// weight that needs them ends with an error naming it ([`refuse_unported`]).
pub fn inflate_brain(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<i32, Fatal> {
    refuse_unported(g, io, parms, "MRISinflateBrain", false)?;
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
    compute_sse(g, sg, io, mris, parms)?;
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
            if parms.explode_flag != 0 {
                metric::set_orig_area(mris);
                if mris.dist_alloced_flags != 0 {
                    g.notices.add(
                        &FS_1307,
                        "mris_inflate -explode: the torn surface's renumbering refuses its vertex distances (FreeSurfer's failed assertion): the run ends here",
                    );
                }
                toprest::renumber_removing_ripped_faces_and_vertices(g, sg, io, mris)?;
            }
            valmarks::clear_gradient(mris);
            dxyz::distance_term(g, sg, io, dir, mris, parms)?;
            dxyz::sphere_term(
                g,
                io.out,
                mris,
                f64::from(parms.l_sphere),
                parms.a,
                parms.explode_flag,
            );
            dxyz::expansion_term(g, io.out, mris, f64::from(parms.l_expand));
            props7::average_gradients(g, sg, io, mris, n_averages);
            dxyz::normal_spring_term(mris, f64::from(parms.l_nspring));
            dxyz::tangential_spring_term(mris, f64::from(parms.l_tspring));
            curv::quadratic_curvature_term(g, io, dir, mris, f64::from(parms.l_curv))?;
            dxyz::spring_term(g, io.out, mris, f64::from(parms.l_spring));
            dxyz::normalized_spring_term(g, io.out, mris, f64::from(parms.l_spring_norm));
            let delta_t = time_step(g, sg, io, dir, mris, parms)?;
            props4::track_total_distance(mris, true);
            mp::compute_metric_properties(g, sg, io, mris)?;
            compute_sse(g, sg, io, mris, parms)?;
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
                    let _ = io.out.flush();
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

/// `MRISinflateToSphere(mris, parms)` (`utils/mrisurf_integrate.cpp` lines 2961-3092; relay 71 of
/// track D, for `mris_inflate -sphere`).
///
/// `Entering MRISinflateToSphere()` on standard output; a quadrangle file's triangle links removed.
/// With `DIAG_WRITE` the log `<rh|lh>.<base_name>.out` (`rh` for a right hemisphere, else `lh`; cut
/// at 1,023 bytes with `MRISinflateToSphere: Truncation on line 2980`) opened when no log is open
/// (`w`, or `a` when `start_t` is not 0) and the parameters logged; with `DIAG_SHOW` logged on
/// standard error. The metric properties computed and stored as the reference. The RMS radial
/// error: the root of the sphere error ([`crate::sse::sphere_error`] with weight 1 and radius
/// `parms.a`) over the vertex count; `inflating to sphere (rms error < <tol a / 100 %2.2f>)`. With
/// `write_iterations` and `DIAG_WRITE` (and `start_t` 0) snapshot 0. The SSE (its value unused).
/// When `start_t` is 0: `000: dt: 0.0000, rms radial error=<%2.3f>, avgs=<n>` (and in the log),
/// the curvature cleared (it collects the sulcal depth).
///
/// Then, for `n_averages` from `parms.n_averages` down by quarters to 0 (nothing when negative),
/// with `parms.n_averages` set to it and `parms.dt` to `(sqrtf(n_averages) + 1) * dt` (the first
/// `dt`), up to `niterations` steps numbered on from `start_t`: the gradient cleared; the distance,
/// sphere and expansion terms; the tangential spring term; the gradient averaged `n_averages`
/// times; the spring and normalized spring terms; the integration step (momentum or line
/// minimization); the step's normal component added to the curvature (`mrisTrackTotalDistance`);
/// the metric properties; the SSE; the RMS radial error. Every 5th step `<n %03d>/<last>: dt:
/// <%2.4f>, rms radial error=<%2.3f>, avgs=<n>` (and in the log without `/<last>`); with
/// `write_iterations` and `DIAG_WRITE` a snapshot every `write_iterations` steps; the steps end
/// once `100 rms / a` is below `tol`, and so do the passes; `start_t` keeps the step reached;
/// between passes `reducing # of averages to <n / 4>`. Then `\nspherical inflation complete.`, the
/// log closed.
pub fn inflate_to_sphere(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<i32, Fatal> {
    let _ = writeln!(io.out, "Entering MRISinflateToSphere()");
    refuse_unported(g, io, parms, "MRISinflateToSphere", true)?;
    toprest::remove_triangle_links(g, sg, io, mris)?;
    let write_iterations = parms.write_iterations;
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let show = g.gdiag & DIAG_SHOW != 0;
    if dwrite {
        let hemi = if mris.hemisphere == RIGHT_HEMISPHERE {
            "rh"
        } else {
            "lh"
        };
        let fname = bounded(
            io.err,
            format!("{hemi}.{}.out", parms.base_name),
            "MRISinflateToSphere",
            2980,
        );
        if parms.fp.is_none() {
            open_log(io, dir, parms, &fname, parms.start_t != 0)?;
        }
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
    sg.mp_retain();
    mp::compute_metric_properties(g, sg, io, mris)?;
    let niterations = parms.niterations;
    metric::store_metric_properties(mris);
    let a = f64::from(parms.a);
    let radial = |g: &Globals, mris: &Mris| {
        sqrt64(div64(
            crate::sse::sphere_error(mris, 1.0, a, g.threads),
            f64::from(mris.nvertices),
        ))
    };
    let mut rms = radial(g, mris);
    let _ = writeln!(
        io.out,
        "inflating to sphere (rms error < {})",
        f(div64(mul64(parms.tol, a), 100.0), 2)
    );
    if parms.start_t == 0 && parms.write_iterations > 0 && dwrite {
        write_snapshot(g, io, dir, mris, parms, 0)?;
    }
    compute_sse(g, sg, io, mris, parms)?;
    let mut n_averages = parms.n_averages;
    if parms.start_t == 0 {
        let _ = writeln!(
            io.out,
            "000: dt: 0.0000, rms radial error={}, avgs={n_averages}",
            f(f64::from(rms as f32), 3)
        );
        if dwrite && let Some(fp) = parms.fp.as_mut() {
            let _ = writeln!(
                fp,
                "000: dt: 0.0000, rms radial error={}, avgs={n_averages}",
                f(rms, 3)
            );
        }
        metric::clear_curvature(mris);
    }
    let base_dt = parms.dt;
    // relay 73 of track D (speed): the 1-hop lists in one array while the steps change none (no
    // tearing without `explode`), the positions' columns once per step for the convexity and the
    // normalized spring terms (no term between them moves a vertex)
    if parms.explode_flag == 0 {
        sg.ring_retain(mris);
    }
    let columns = parms.l_convex != 0.0 || parms.l_spring_norm != 0.0;
    while n_averages >= 0 {
        parms.n_averages = n_averages;
        let root = larmorx_freesurfer_core::sse::add(sqrt(n_averages as f32), 1.0);
        parms.dt = mul64(f64::from(root), base_dt);
        let last = parms.start_t.wrapping_add(niterations);
        let mut n = parms.start_t;
        while n < last {
            valmarks::clear_gradient(mris);
            dxyz::distance_term(g, sg, io, dir, mris, parms)?;
            dxyz::sphere_term(
                g,
                io.out,
                mris,
                f64::from(parms.l_sphere),
                parms.a,
                parms.explode_flag,
            );
            dxyz::expansion_term(g, io.out, mris, f64::from(parms.l_expand));
            let pr = columns.then(|| PosRip::of(mris));
            match &pr {
                Some(pr) => crate::areaterms::convexity_term_with(
                    g,
                    io.out,
                    mris,
                    f64::from(parms.l_convex),
                    pr,
                    sg.ring.as_ref(),
                ),
                None => {
                    crate::areaterms::convexity_term(g, io.out, mris, f64::from(parms.l_convex))
                }
            };
            dxyz::tangential_spring_term(mris, f64::from(parms.l_tspring));
            props7::average_gradients(g, sg, io, mris, n_averages);
            dxyz::spring_term(g, io.out, mris, f64::from(parms.l_spring));
            match &pr {
                Some(pr) => dxyz::normalized_spring_term_with(
                    g,
                    io.out,
                    mris,
                    f64::from(parms.l_spring_norm),
                    pr,
                    sg.ring.as_ref(),
                ),
                None => {
                    dxyz::normalized_spring_term(g, io.out, mris, f64::from(parms.l_spring_norm))
                }
            };
            let delta_t = time_step(g, sg, io, dir, mris, parms)?;
            props4::track_total_distance(mris, false);
            if parms.l_spring.is_nan() && g.notices.reproduce() {
                // FS-1536 (-expand): the NaN spring weight has moved the vertices to NaN, and
                // FreeSurfer's metric properties crash in the fast arctangent (signal 11)
                g.notices.add(
                    &FS_1536,
                    "the inflation's spring weight is NaN: FreeSurfer's metric properties crash on the NaN positions (signal 11)",
                );
                return Err(Fatal::Exit(139));
            }
            mp::compute_metric_properties(g, sg, io, mris)?;
            compute_sse(g, sg, io, mris, parms)?;
            rms = radial(g, mris);
            if (n + 1) % 5 == 0 {
                let dt = f(f64::from(delta_t as f32), 4);
                let r = f(f64::from(rms as f32), 3);
                let _ = writeln!(
                    io.out,
                    "{:03}/{last}: dt: {dt}, rms radial error={r}, avgs={n_averages}",
                    n + 1
                );
                if dwrite && let Some(fp) = parms.fp.as_mut() {
                    let _ = writeln!(
                        fp,
                        "{:03}: dt: {dt}, rms radial error={r}, avgs={n_averages}",
                        n + 1
                    );
                }
            }
            if parms.write_iterations > 0 && (n + 1) % write_iterations == 0 && dwrite {
                write_snapshot(g, io, dir, mris, parms, n + 1)?;
            }
            if div64(mul64(100.0, rms), a) < parms.tol {
                break;
            }
            n += 1;
        }
        parms.start_t = n;
        if n_averages == 0 || div64(mul64(100.0, rms), a) < parms.tol {
            break;
        }
        let _ = writeln!(io.out, "reducing # of averages to {}", n_averages / 4);
        n_averages /= 4;
    }
    sg.mp_release();
    sg.ring_release();
    let _ = write!(io.out, "\nspherical inflation complete.\n");
    if dwrite {
        parms.fp = None;
    }
    Ok(NO_ERROR)
}
