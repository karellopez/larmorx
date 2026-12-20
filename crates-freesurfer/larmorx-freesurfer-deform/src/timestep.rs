// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The momentum time step of a surface (`utils/mrisurf_timeStep.cpp`, queue item 3.4-07; relay
//! 66 of track D, for `mris_smooth`'s `-g` path): [`momentum_time_step`].

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::sse::{add, add64, div64, mul, mul64, sqrt, sqrt64, sub};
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
