// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The momentum time step of a surface (`utils/mrisurf_timeStep.cpp`, queue item 3.4-07; relay
//! 66 of track D, for `mris_smooth`'s `-g` path): [`momentum_time_step`]; relay 72, for
//! `mris_sphere`: [`smoothing_time_step`], [`remove_overlap_with_smoothing`] and [`adaptive_time_step`].

use std::io::Write;

use larmorx_core::defects::FS_2197;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::sse::{add, add64, div64, mul, mul64, sqrt, sqrt64, sub, sub64};
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::dist;
use larmorx_freesurfer_surf::mris::Mris;

use crate::project::project_surface;

/// `MAX_MOMENTUM_MM` (`utils/mrisurf_timeStep.h`): the longest step of a vertex, in millimetres.
const MAX_MOMENTUM_MM: f64 = 1.0;

/// The line of the step's `MRISsetXYZ` (the macro's name: the official build's `__LINE__`).
const SET_XYZ_LINE: i32 = 977;

/// The file `MRISmomentumTimeStep`'s `MRISsetXYZ` names (`__FILE__`).
fn time_step_cpp() -> String {
    format!(
        "{}/utils/mrisurf_timeStep.cpp",
        larmorx_freesurfer_core::diag::BUILD_ROOT
    )
}

/// `%2.1f`, `%2.2f`, `%2.3f` of a value.
fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

/// One unripped vertex's momentum step ([`momentum_time_step`]): `odx = delta_t * dx + momentum *
/// odx` (and `ody`, `odz`; the second product in `float`, the sum in double, stored as `float`),
/// its length in `float` (`sqrtf`), scaled to length 1 when longer; the new position returned.
#[inline]
fn vertex_step(
    v: &mut larmorx_freesurfer_surf::mris::Vertex,
    delta_t: f64,
    momentum: f32,
) -> (f32, f32, f32) {
    let step = |d: f32, o: f32| -> f32 {
        add64(mul64(delta_t, f64::from(d)), f64::from(mul(momentum, o))) as f32
    };
    v.odx = step(v.dx, v.odx);
    v.ody = step(v.dy, v.ody);
    v.odz = step(v.dz, v.odz);
    let len2 = add(add(mul(v.odx, v.odx), mul(v.ody, v.ody)), mul(v.odz, v.odz));
    // `sqrt` of a `float` sum is `sqrtf` (the official build's `sqrtss`), widened to double
    let mut mag = f64::from(sqrt(len2));
    if mag > MAX_MOMENTUM_MM {
        mag = div64(MAX_MOMENTUM_MM, mag);
        v.odx = mul64(f64::from(v.odx), mag) as f32;
        v.ody = mul64(f64::from(v.ody), mag) as f32;
        v.odz = mul64(f64::from(v.odz), mag) as f32;
    }
    (add(v.x, v.odx), add(v.y, v.ody), add(v.z, v.odz))
}

/// `MRISmomentumTimeStep(mris, momentum, dt, tol, n_averages)`: the step `delta_t = dt *
/// sqrt(n_averages + 1)` (in double). A rigid body: its angles' steps `da = delta_t * alpha +
/// momentum * da` (and `db`, `dg` from `beta`, `gamma`) and the surface rotated by them
/// (`MRISrotate`). Any other surface: its distances freed (`MRISfreeDistsButNotOrig`), then each
/// unripped vertex's step `odx = delta_t * dx + momentum * odx` (and `ody`, `odz`; the second
/// product in `float`, the sum in double, stored as `float`), its length taken in `float`
/// (relay 69: `sqrtf`, as the official build), scaled to length 1 when longer
/// (`MAX_MOMENTUM_MM`), added to the vertex's position (`MRISsetXYZ`); for the vertex `Gdiag_no`
/// first `moving v <vno> by (<odx>, <ody>, <odz>) dot=<step . normal>--><x, y, z>` and `n = (<nx,
/// ny, nz>), total dist=<|xyz - origxyz|>, total dot = <(xyz - origxyz) . normal>` on standard
/// output. Then the surface projected back onto its kind (`mrisProjectSurface`). Returns
/// `delta_t`. A spherical patch (its steps applied by `mrisApplyTopologyPreservingGradient`) is not
/// ported yet: the error ends the program.
#[allow(clippy::too_many_arguments)]
pub fn momentum_time_step(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    momentum: f32,
    dt: f32,
    _tol: f32,
    n_averages: f32,
) -> Result<f64, Fatal> {
    let delta_t = mul64(f64::from(dt), sqrt64(add64(f64::from(n_averages), 1.0)));
    if mris.status == MrisStatus::RIGID_BODY {
        // the angles: `delta_t * alpha + momentum * da` (the second product in float)
        let step = |a: f32, d: f32| -> f32 {
            add64(mul64(delta_t, f64::from(a)), f64::from(mul(momentum, d))) as f32
        };
        mris.da = step(mris.alpha, mris.da);
        mris.db = step(mris.beta, mris.db);
        mris.dg = step(mris.gamma, mris.dg);
        let (da, db, dg) = (mris.da, mris.db, mris.dg);
        coords::rotate(g, mris, da, db, dg);
        return Ok(delta_t);
    }
    if mris.status == MrisStatus::SPHERICAL_PATCH {
        let msg = "MRISmomentumTimeStep: a spherical patch's step (mrisApplyTopologyPreservingGradient) is not ported yet (larmorx)";
        log::error_exit(g, io.err, ERROR_BADPARM, msg)?;
        unreachable!("ErrorExit ends the program");
    }
    dist::free_dists_but_not_orig(mris);
    let file = time_step_cpp();
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let diag_here = usize::try_from(g.gdiag_no).is_ok_and(|d| d < n);
    if n > 0 && mris.dist_alloced_flags & 1 == 0 && !diag_here {
        // relay 70 of track D (speed): with the distances freed (no logic problem to report) and
        // no diagnostic vertex to print, each vertex's step and position are its own: parts of
        // the vertices on the run's threads (FreeSurfer's loop runs on one), the same values
        let ps = larmorx_freesurfer_surf::par::parts(g.threads, n);
        let verts = &mut mris.vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
        larmorx_freesurfer_surf::par::run_parts(
            &ps,
            larmorx_freesurfer_surf::par::cut(verts, &ps),
            |_, _, vs| {
                for v in vs.iter_mut() {
                    if v.ripflag != 0 {
                        continue;
                    }
                    let (x, y, z) = vertex_step(v, delta_t, momentum);
                    (v.x, v.y, v.z) = (x, y, z);
                }
            },
        );
        project_surface(g, sg, io, mris)?;
        return Ok(delta_t);
    }
    for vno in 0..n {
        let (x, y, z) = {
            let v = mris.vertex_mut(vno);
            if v.ripflag != 0 {
                continue;
            }
            vertex_step(v, delta_t, momentum)
        };
        if vno as i32 == g.gdiag_no {
            let v = mris.vertex(vno);
            let (dx, dy, dz) = (sub(v.x, v.origx), sub(v.y, v.origy), sub(v.z, v.origz));
            let dist = sqrt(add(add(mul(dx, dx), mul(dy, dy)), mul(dz, dz)));
            let dot = add(add(mul(dx, v.nx), mul(dy, v.ny)), mul(dz, v.nz));
            let sdot = add(add(mul(v.odx, v.nx), mul(v.ody, v.ny)), mul(v.odz, v.nz));
            let w = |x: f32, p: usize| f(f64::from(x), p);
            let _ = writeln!(
                io.out,
                "moving v {vno} by ({}, {}, {}) dot={}-->({}, {}, {})",
                w(v.odx, 2),
                w(v.ody, 2),
                w(v.odz, 2),
                w(sdot, 2),
                w(v.x, 1),
                w(v.y, 1),
                w(v.z, 1)
            );
            let _ = writeln!(
                io.out,
                "n = ({},{},{}), total dist={}, total dot = {}",
                w(v.nx, 1),
                w(v.ny, 1),
                w(v.nz, 1),
                w(dist, 3),
                w(dot, 3)
            );
        }
        coords::set_xyz(g, io, mris, vno as i32, x, y, z, &file, SET_XYZ_LINE)?;
    }
    project_surface(g, sg, io, mris)?;
    Ok(delta_t)
}

/// The line of `mrisSmoothingTimeStep`'s `MRISsetXYZ` (never reported: the distances are freed
/// before it).
const SMOOTH_SET_XYZ_LINE: i32 = 2599;

/// `mrisSmoothingTimeStep(mris, parms)` (`utils/mrisurf_timeStep.cpp` 2504-2607; relay 72 of track
/// D, for `mris_sphere`): the metric properties; the marks cleared; every vertex of a face of
/// negative area (ripped faces too) marked, its area set to -1; the marks dilated `max_nbrs`
/// times. Each marked vertex: the mean offset to its unripped 1-hop neighbours (in double, the
/// `float` positions widened) stored as its gradient (`float`); the vertex `Gdiag_no` prints each
/// neighbour's offset (`v <vno> --> <n> spring term:         (<x>, <y>, <z>)`) and the mean (`v
/// <vno> spring term:         (...)`); with `DIAG_SHOW` and verbose diagnostics the largest
/// components (`max delta = (<x>, <y>, <z>) [<length>]`). The current distances freed; each
/// unripped marked vertex moved by `dt` times its gradient (in double, stored as `float`); the
/// marks cleared.
pub fn smoothing_time_step(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    dt: f64,
    max_nbrs: i32,
) -> Result<(), Fatal> {
    use larmorx_freesurfer_surf::{discrete, mp};
    mp::compute_metric_properties(g, sg, io, mris)?;
    discrete::clear_marks(mris);
    let nf = usize::try_from(mris.nfaces).unwrap_or(0);
    for fno in 0..nf {
        if mris.face(fno).area < 0.0 {
            let vs = mris.face(fno).v;
            for vno in vs {
                let v = mris.vertex_mut(usize::try_from(vno).expect("a face's vertex"));
                v.area = -1.0;
                v.marked = 1;
            }
        }
    }
    discrete::dilate_marked(mris, max_nbrs);
    let (mut max_dx, mut max_dy, mut max_dz) = (0.0f64, 0.0f64, 0.0f64);
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    let gdiag_no = g.gdiag_no;
    for vno in 0..nv {
        if mris.vertex(vno).marked == 0 {
            continue;
        }
        let (x, y, z) = {
            let v = mris.vertex(vno);
            (f64::from(v.x), f64::from(v.y), f64::from(v.z))
        };
        let (mut dx, mut dy, mut dz) = (0.0f64, 0.0f64, 0.0f64);
        let mut n = 0i32;
        let vt = mris.topology(vno);
        let vnum = usize::try_from(vt.vnum).unwrap_or(0);
        let list: Vec<i32> = vt.v.as_deref().map_or(Vec::new(), |l| l[..vnum].to_vec());
        for m in list {
            let vn = mris.vertex(usize::try_from(m).expect("a neighbour"));
            if vn.ripflag == 0 {
                let (ox, oy, oz) = (
                    sub64(f64::from(vn.x), x),
                    sub64(f64::from(vn.y), y),
                    sub64(f64::from(vn.z), z),
                );
                if vno as i32 == gdiag_no {
                    let _ = writeln!(
                        io.out,
                        "v {vno} --> {m} spring term:         ({}, {}, {})",
                        f(ox, 3),
                        f(oy, 3),
                        f(oz, 3)
                    );
                }
                dx = add64(dx, ox);
                dy = add64(dy, oy);
                dz = add64(dz, oz);
                n += 1;
            }
        }
        if n > 0 {
            dx = div64(dx, f64::from(n));
            dy = div64(dy, f64::from(n));
            dz = div64(dz, f64::from(n));
        }
        let v = mris.vertex_mut(vno);
        (v.dx, v.dy, v.dz) = (dx as f32, dy as f32, dz as f32);
        if dx.abs() > max_dx.abs() {
            max_dx = dx;
        }
        if dy.abs() > max_dy.abs() {
            max_dy = dy;
        }
        if dz.abs() > max_dz.abs() {
            max_dz = dz;
        }
        if vno as i32 == gdiag_no {
            let _ = writeln!(
                io.out,
                "v {vno} spring term:         ({}, {}, {})",
                f(dx, 3),
                f(dy, 3),
                f(dz, 3)
            );
        }
    }
    if g.gdiag & larmorx_freesurfer_core::diag::DIAG_SHOW != 0
        && larmorx_freesurfer_core::diag::verbose_on(g)
    {
        let len = sqrt64(add64(
            add64(mul64(max_dx, max_dx), mul64(max_dy, max_dy)),
            mul64(max_dz, max_dz),
        ));
        let _ = writeln!(
            io.out,
            "max delta = ({}, {}, {}) [{}]",
            f(max_dx, 4),
            f(max_dy, 4),
            f(max_dz, 4),
            f(len, 3)
        );
    }
    dist::free_dists_but_not_orig(mris);
    let file = time_step_cpp();
    for vno in 0..nv {
        let (x, y, z) = {
            let v = mris.vertex(vno);
            if v.ripflag != 0 || v.marked == 0 {
                continue;
            }
            (
                add64(f64::from(v.x), mul64(f64::from(v.dx), dt)) as f32,
                add64(f64::from(v.y), mul64(f64::from(v.dy), dt)) as f32,
                add64(f64::from(v.z), mul64(f64::from(v.dz), dt)) as f32,
            )
        };
        coords::set_xyz(g, io, mris, vno as i32, x, y, z, &file, SMOOTH_SET_XYZ_LINE)?;
    }
    discrete::clear_marks(mris);
    Ok(())
}

/// `MRISremoveOverlapWithSmoothing(mris, parms)` (`utils/mrisurf_timeStep.cpp` 2415-2502; relay 72
/// of track D, for `mris_sphere`): `dt` 0.99, `max_nbrs` 0, `t` from `start_t`; with `DIAG_WRITE`
/// and no log open, `<hemi>.<base_name>.out` opened for appending. `-01: dt=0.0000, <n %3d>
/// negative triangles  VmPeak <kB>`; then while negative faces remain: every 100th step its line
/// in the log, `<t %03d>: dt=<%2.4f>, <n %3d> negative triangles` on standard output, a smoothing
/// step ([`smoothing_time_step`]), the surface projected, its metric properties, the negative faces
/// counted. A new lowest count is remembered; otherwise every 10th step since it `dt` shrinks by
/// 5 % (while above 0.01), or 50 steps after it (and 25 after the last widening) the smoothed
/// neighbourhood widens once (`expanding nbhd size to 1`, `dt` back to 0.99); 1,000 steps without a
/// new lowest count end the loop (`terminating loop due to lack of progress`); an unchanged count
/// more than 26 times in a row also widens it; the loop ends after `niterations` steps. Then
/// `<t %03d>: <n> negative triangles` when some remain, the log closed, and `start_t` (and `t`)
/// the step count plus `start_t`.
pub fn remove_overlap_with_smoothing(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mris: &mut Mris,
    parms: &mut crate::parms::IntegrationParms,
) -> Result<i32, Fatal> {
    use larmorx_freesurfer_surf::{mp, props};
    // relay 73 of track D (speed): the metric properties' copy kept from step to step, freed at
    // the end (the values are the same)
    sg.mp_retain();
    parms.dt = 0.99;
    parms.max_nbrs = 0;
    let mut min_neg_iter = 0i32;
    let mut last_expand = 0i32;
    parms.t = parms.start_t;
    let mut negative = props::count_negative_faces(mris);
    let mut min_neg = negative;
    let mut same = 0i32;
    if g.gdiag & larmorx_freesurfer_core::diag::DIAG_WRITE != 0 && parms.fp.is_none() {
        let hemi = if mris.hemisphere == 1 { "rh" } else { "lh" };
        let name = crate::inflate::bounded(
            io.err,
            format!("{hemi}.{}.out", parms.base_name),
            "MRISremoveOverlapWithSmoothing",
            2432,
        );
        crate::inflate::open_log(io, dir, parms, &name, true)?;
    }
    let peak = larmorx_freesurfer_core::utils::get_vm_peak(g);
    let _ = writeln!(
        io.out,
        "{:03}: dt={}, {negative:3} negative triangles  VmPeak {peak}",
        -1,
        f(0.0, 4)
    );
    // relay 79 of track C (speed): the steps on the few vertices they move, where that serves
    let mut patch = crate::overlap::Patch::of(g, sg, io, mris).filter(|p| p.count() == negative);
    while negative > 0 {
        let old_neg = negative;
        if parms.t % 100 == 0
            && let Some(fp) = parms.fp.as_mut()
        {
            let _ = writeln!(
                fp,
                "{:03}: dt={}, {negative} negative triangles",
                parms.t,
                f(parms.dt, 4)
            );
        }
        let _ = writeln!(
            io.out,
            "{:03}: dt={}, {negative:3} negative triangles",
            parms.t,
            f(parms.dt, 4)
        );
        let served = match patch.as_mut() {
            Some(p) => p.step(g, sg, io, mris, parms.dt, parms.max_nbrs)?,
            None => false,
        };
        parms.t += 1;
        if let Some(p) = patch.as_ref().filter(|_| served) {
            negative = p.count();
        } else {
            smoothing_time_step(g, sg, io, mris, parms.dt, parms.max_nbrs)?;
            project_surface(g, sg, io, mris)?;
            mp::compute_metric_properties(g, sg, io, mris)?;
            negative = props::count_negative_faces(mris);
            patch = crate::overlap::Patch::of(g, sg, io, mris).filter(|p| p.count() == negative);
        }
        if negative < min_neg {
            min_neg = negative;
            min_neg_iter = parms.t;
        } else if (parms.t - min_neg_iter) % 10 == 0 && parms.t > min_neg_iter {
            if parms.dt > 0.01 {
                parms.dt = mul64(parms.dt, 0.95);
            }
        } else if parms.t > min_neg_iter + 50 && parms.t > last_expand + 25 {
            if parms.max_nbrs < 1 {
                parms.dt = 0.99;
                parms.max_nbrs += 1;
                let _ = writeln!(io.out, "expanding nbhd size to {}", parms.max_nbrs);
            }
            last_expand = parms.t;
            same = 0;
        }
        if parms.t > min_neg_iter + 1000 {
            let _ = writeln!(io.out, "terminating loop due to lack of progress");
            break;
        }
        if old_neg == negative {
            let was = same;
            same += 1;
            if was > 25 && parms.max_nbrs < 1 {
                parms.max_nbrs += 1;
                parms.dt = 0.99;
                let _ = writeln!(io.out, "expanding nbhd size to {}", parms.max_nbrs);
                last_expand = parms.t;
                same = 0;
            }
        } else {
            same = 0;
        }
        if parms.t - parms.start_t > parms.niterations {
            break;
        }
        let _ = io.out.flush();
    }
    if let Some(p) = patch.as_mut() {
        p.end(g, sg, io, mris)?;
    }
    if negative > 0 {
        let _ = writeln!(io.out, "{:03}: {negative} negative triangles", parms.t);
    }
    parms.fp = None;
    parms.t += parms.start_t;
    parms.start_t = parms.t;
    sg.mp_release();
    Ok(0)
}

/// `mrisAdaptiveTimeStep(mris, parms)` (`utils/mrisurf_timeStep.cpp` 253-292; relay 72 of track D, for
/// `mris_sphere -adaptive`): the SSE before; the current positions stored; a momentum step
/// ([`momentum_time_step`] with the momentum, `dt`, `tol` and `n_averages` as `float`); the SSE
/// after. When it rose: the momentum cleared, `dt` times `dt_decrease` (at least `base_dt`); when it
/// rose by more than `error_ratio`, with `DIAG_SHOW` `sse increased by <%2.0f>%, undoing time
/// step...`, `dt` back to `base_dt` (when above), the step undone (the stored positions back) and the
/// surface projected onto its kind. When it fell: `dt` times `dt_increase`. The step's length is
/// returned. FS-2197: FreeSurfer's SSE after the step still has the areas of before it; by default the moved
/// surface's metric properties are made first.
pub fn adaptive_time_step(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut crate::parms::IntegrationParms,
) -> Result<f64, Fatal> {
    use larmorx_freesurfer_surf::{metric, mp, valmarks};
    let starting_sse = crate::sse::compute_sse(g, sg, io, mris, parms)?;
    metric::store_current_positions(g, io, mris)?;
    let delta_t = momentum_time_step(
        g,
        sg,
        io,
        mris,
        parms.momentum as f32,
        parms.dt as f32,
        parms.tol as f32,
        parms.n_averages as f32,
    )?;
    g.notices.add(
        &FS_2197,
        "-adaptive: a step is judged by the energy of the moved surface (FreeSurfer's still has the areas of before the step)",
    );
    if !g.notices.reproduce() {
        mp::compute_metric_properties(g, sg, io, mris)?;
    }
    let sse = crate::sse::compute_sse(g, sg, io, mris, parms)?;
    if sse > starting_sse {
        valmarks::clear_momentum(mris);
        parms.dt = mul64(parms.dt, parms.dt_decrease);
        if parms.dt <= parms.base_dt {
            parms.dt = parms.base_dt;
        }
        if div64(sse, starting_sse) > parms.error_ratio {
            if g.gdiag & larmorx_freesurfer_core::diag::DIAG_SHOW != 0 {
                let pct = mul64(div64(f64::from(sse as f32), starting_sse), 100.0);
                let _ = writeln!(
                    io.out,
                    "sse increased by {}%, undoing time step...",
                    fmt_f(pct, 2, 0)
                );
            }
            if parms.dt > parms.base_dt {
                parms.dt = parms.base_dt;
            }
            metric::restore_old_positions(g, io, mris)?;
            project_surface(g, sg, io, mris)?;
        }
    } else {
        parms.dt = mul64(parms.dt, parms.dt_increase);
    }
    Ok(delta_t)
}
