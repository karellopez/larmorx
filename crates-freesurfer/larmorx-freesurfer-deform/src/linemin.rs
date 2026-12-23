// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The line minimization of a surface's deformation (`mris_inflate -lm`; relay 71 of track D):
//! `utils/mrisurf_integrate.cpp`'s `mrisLineMinimize` (lines 1689-1965) with
//! `utils/mrisurf_deform.cpp`'s `MRISapplyGradient` (lines 948-957) and
//! `MRIScomputeSSE_asThoughGradientApplied` (lines 995-1042, whose `MRIS_MP` form FreeSurfer
//! turns off): [`line_minimize`], [`apply_gradient`], [`sse_as_though_gradient_applied`]; relay 72:
//! `mrisLineMinimizeSearch` ([`line_minimize_search`], for `mris_sphere -lm`).

use std::path::Path;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{fzero, matrix_inverse, matrix_transpose};
use larmorx_freesurfer_core::sse::{add, add64, div64, mul, mul64, sqrt64, sub64};
use larmorx_freesurfer_core::utils::file_name;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{metric, mp};

use crate::parms::{IntegrationParms, NO_PROJECTION};
use crate::project::project_surface;
use crate::sse::compute_sse;

/// `PROJECT_ELLIPSOID`, `PROJECT_SPHERE`.
const PROJECT_ELLIPSOID: i32 = 1;
const PROJECT_SPHERE: i32 = 3;
/// `MAX_MM` (`MAX_DIM / 10.0f`, `MAX_DIM` = `DEFAULT_B` = 122), `MAX_PLANE_MM`, `MIN_MM`.
const MAX_MM: f32 = 122.0 / 10.0;
const MAX_PLANE_MM: f32 = 100.0 * 10.0;
const MIN_MM: f64 = 0.001;
/// The integration flags of other gradient steps: the first's is not ported, the other two's is
/// [`crate::keeparea`]'s (relay 79 of track C).
const IPFLAG_PRESERVE_TOPOLOGY_CONVEXHULL: i32 = 0x1000;
pub const IPFLAG_PRESERVE_SPHERICAL_POSITIVE_AREA: i32 = 0x2000;
const IPFLAG_MAXIMIZE_SPHERICAL_POSITIVE_AREA: i32 = 0x4000;

/// `%2.3f`, `%2.1f`, `%2.2f`.
fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// `MRISapplyGradient(mris, dt)`: the current positions saved (`MRISstoreCurrentPositions`); a
/// rigid body rotated by `dt` times its angles (`MRISrotate`, the angles in `float`), any other
/// surface's unripped vertices moved by `dt` times their gradient
/// ([`coords::translate_along_vertex_dxdydz`]).
pub fn apply_gradient(g: &mut Globals, io: &mut Io, mris: &mut Mris, dt: f64) -> Result<(), Fatal> {
    metric::store_current_positions(g, io, mris)?;
    if mris.status == MrisStatus::RIGID_BODY {
        let a = mul64(dt, f64::from(mris.alpha)) as f32;
        let b = mul64(dt, f64::from(mris.beta)) as f32;
        let c = mul64(dt, f64::from(mris.gamma)) as f32;
        coords::rotate(g, mris, a, b, c);
    } else {
        coords::translate_along_vertex_dxdydz(mris, dt);
    }
    Ok(())
}

/// `MRIScomputeSSE_asThoughGradientApplied(mris, delta_t, parms, ctx)` as FreeSurfer 8.2.0 runs
/// it (its other form is switched off in the source): the gradient applied ([`apply_gradient`]),
/// the surface projected onto its kind ([`project_surface`]), its metric properties computed, the
/// SSE ([`compute_sse`]), then the positions restored (`MRISrestoreOldPositions`). The metric
/// properties stay those of the moved surface (or, where [`crate::trial::Mesh`] gives the error,
/// what they were: every caller computes them anew before it reads them).
pub fn sse_as_though_gradient_applied(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    delta_t: f64,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    // relay 79 of track C (speed): the same error without moving the surface, where the
    // integration's compact copy can give it
    if let Some(mut mesh) = parms.mesh.take() {
        let sse = mesh.sse_at(g, sg, io, mris, parms, delta_t)?;
        parms.mesh = Some(mesh);
        if let Some(sse) = sse {
            sg.mp_calls = sg.mp_calls.wrapping_add(1);
            parms.log_sse_count += 1;
            return Ok(sse);
        }
    }
    crate::trial::forget(parms);
    apply_gradient(g, io, mris, delta_t)?;
    project_surface(g, sg, io, mris)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    let sse = compute_sse(g, sg, io, mris, parms)?;
    metric::restore_old_positions(g, io, mris)?;
    crate::trial::forget(parms);
    Ok(sse)
}

/// `mrisLineMinimize(mris, parms)`: one step along the gradient whose length minimizes the SSE.
///
/// Over the unripped vertices, the gradient's length per vertex (its squared length in `float`,
/// the root in double): the largest, their sum and the sum of the squares (`grad` its root). A
/// largest length of 0 returns 0 (nothing moves). The longest step `max_dt`: `MAX_MM` (12.2 mm)
/// over the mean length for a sphere or ellipsoid projection, `100 MAX_MM` over the largest for no
/// projection, `MAX_PLANE_MM` (1,000 mm) over the largest otherwise; the shortest `min_dt`: 0.001
/// mm over the mean. The starting SSE; then the steps `min_dt`, 10 `min_dt`, ... below `max_dt`,
/// each SSE computed as though the step were taken ([`sse_as_though_gradient_applied`]), the last
/// step whose SSE is at most the lowest so far kept; none (a kept step of 0) takes `min_dt / 10`
/// and its SSE. Around the kept step `t`, the SSEs at `t / 2` and `3t / 2`; a quadratic
/// `a t² + 2 b t + c` fitted to the three points through FreeSurfer's `float` matrices (`(XᵀX)⁻¹
/// Xᵀy`; a singular `XᵀX` prints `singular matrix in quadratic form` on standard error and adds no
/// point). Otherwise the point (0, starting SSE) is added, and when `a` is finite and not 0 the
/// step `-b / a` (in `float`) is tried if it lies strictly between a tenth and ten times `t`. Of
/// the points, the first with the lowest SSE is taken: a plane surface has its mean gradient taken
/// out of every gradient (in double, stored as `float`); the gradient is applied with that step
/// ([`apply_gradient`]), which is returned.
///
/// With `DIAG_WRITE` and verbose diagnostics an empty file `<base name's file name><t+1 %04d>.dat`
/// and the SSE along 100 steps up to `max_dt` in `nn<...>.dat` (`<dt %f>  <sse %f>  <predicted
/// %f>`); with `DIAG_SHOW` and verbose diagnostics the search's lines on standard output. The
/// gradient is applied so that no triangle turns over
/// ([`crate::keeparea::apply_gradient_preserving_areas`]) with
/// `IPFLAG_PRESERVE_SPHERICAL_POSITIVE_AREA` or `IPFLAG_MAXIMIZE_SPHERICAL_POSITIVE_AREA`; the
/// step that preserves a spherical patch's topology (`IPFLAG_PRESERVE_TOPOLOGY_CONVEXHULL`) is
/// not ported: it ends with an error naming it.
pub fn line_minimize(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    if mris.status == MrisStatus::SPHERICAL_PATCH
        && parms.flags & IPFLAG_PRESERVE_TOPOLOGY_CONVEXHULL != 0
    {
        let msg =
            "mrisLineMinimize: a topology-preserving gradient step is not ported yet (larmorx)";
        log::error_exit(g, io.err, ERROR_BADPARM, msg)?;
    }
    let dwrite_verbose = g.gdiag & DIAG_WRITE != 0 && diag::verbose_on(g);
    let show_verbose = g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g);
    let path = |name: &str| match dir {
        Some(d) => d.join(name),
        None => Path::new(name).to_path_buf(),
    };
    if dwrite_verbose {
        // opened for writing and never written (nor closed)
        let name = format!("{}{:04}.dat", file_name(&parms.base_name), parms.t + 1);
        let _ = std::fs::File::create(path(&name));
    }
    crate::trial::new_line(parms);
    let (mut max_delta, mut sum_sq, mut sum_delta) = (0.0f64, 0.0f64, 0.0f64);
    let mut n = 0i32;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let (dx, dy, dz) = (v.dx, v.dy, v.dz);
        let sq = f64::from(add(add(mul(dx, dx), mul(dy, dy)), mul(dz, dz)));
        let delta = sqrt64(sq);
        sum_sq = add64(sum_sq, sq);
        sum_delta = add64(sum_delta, delta);
        n += 1;
        if max_delta < delta {
            max_delta = delta;
        }
    }
    let grad = sqrt64(sum_sq);
    let mean_delta = div64(sum_delta, f64::from(n));
    if fzero(max_delta) {
        return Ok(0.0);
    }
    let max_dt = match parms.projection {
        PROJECT_SPHERE | PROJECT_ELLIPSOID => div64(f64::from(MAX_MM), mean_delta),
        NO_PROJECTION => div64(mul64(100.0, f64::from(MAX_MM)), max_delta),
        _ => div64(f64::from(MAX_PLANE_MM), max_delta),
    };
    let min_dt = div64(MIN_MM, mean_delta);
    let mut dt_in: Vec<f64> = Vec::with_capacity(5);
    let mut sse_out: Vec<f64> = Vec::with_capacity(5);
    let starting_sse = compute_sse(g, sg, io, mris, parms)?;
    if dwrite_verbose {
        let name = format!("nn{}{:04}.dat", file_name(&parms.base_name), parms.t + 1);
        let mut s = String::new();
        let delta = div64(max_dt, 100.0);
        let mut delta_t = delta;
        while delta_t <= max_dt {
            let predicted = sub64(starting_sse, mul64(grad, delta_t));
            let sse = sse_as_though_gradient_applied(g, sg, io, mris, delta_t, parms)?;
            s.push_str(&format!("{delta_t:.6}  {sse:.6}  {predicted:.6}\n"));
            delta_t = add64(delta_t, delta);
        }
        let _ = std::fs::write(path(&name), s);
    }
    let mut min_sse = starting_sse;
    let mut min_delta = 0.0f64;
    let mut delta_t = min_dt;
    while delta_t < max_dt {
        let sse = sse_as_though_gradient_applied(g, sg, io, mris, delta_t, parms)?;
        if sse <= min_sse {
            min_sse = sse;
            min_delta = delta_t;
        }
        delta_t = mul64(delta_t, 10.0);
    }
    if fzero(min_delta) {
        delta_t = div64(min_dt, 10.0);
        let sse = sse_as_though_gradient_applied(g, sg, io, mris, delta_t, parms)?;
        min_sse = sse;
        min_delta = delta_t;
    }
    delta_t = min_delta;
    if show_verbose {
        let _ = writeln!(
            io.out,
            "grad={}, max_del={}, mean={}, max_dt={}, starting dt={}, min_dt={}",
            f(f64::from(grad as f32), 3),
            f(f64::from(max_delta as f32), 3),
            f(mean_delta, 3),
            f(f64::from(max_dt as f32), 1),
            f(f64::from(delta_t as f32), 3),
            f(min_dt, 3)
        );
    }
    let dt0 = sub64(min_delta, div64(min_delta, 2.0));
    let dt2 = add64(min_delta, div64(min_delta, 2.0));
    let sse0 = sse_as_though_gradient_applied(g, sg, io, mris, dt0, parms)?;
    let sse2 = sse_as_though_gradient_applied(g, sg, io, mris, dt2, parms)?;
    sse_out.extend([sse0, min_sse, sse2]);
    dt_in.extend([dt0, min_delta, dt2]);
    let nn = dt_in.len() as i32;
    let mut m_x = Matrix::real(nn, 3);
    let mut v_y = Matrix::real(nn, 1);
    for i in 1..=nn {
        let t = dt_in[(i - 1) as usize];
        m_x.set_relt(i, 1, mul64(t, t) as f32);
        m_x.set_relt(i, 2, mul64(2.0, t) as f32);
        m_x.set_relt(i, 3, 1.0);
        v_y.set_relt(i, 1, sse_out[(i - 1) as usize] as f32);
    }
    let m_xt = matrix_transpose(g, io.out, io.err, &m_x, None)?.unwrap_new();
    let m_xtx = matrix_multiply(g, io.out, io.err, Some(&m_xt), Some(&m_x), None)?.unwrap_new();
    match matrix_inverse(g, io.out, io.err, Some(&m_xtx), None)?.into_new() {
        None => {
            let _ = writeln!(io.err, "singular matrix in quadratic form");
        }
        Some(inv) => {
            let m_xty =
                matrix_multiply(g, io.out, io.err, Some(&m_xt), Some(&v_y), None)?.unwrap_new();
            let m_p =
                matrix_multiply(g, io.out, io.err, Some(&inv), Some(&m_xty), None)?.unwrap_new();
            // RVECTOR_ELT(mP, i): row 1's i-th element (the column vector's i-th, contiguous)
            let a = f64::from(m_p.relt(1, 1));
            let b = f64::from(m_p.relt(1, 2));
            let c = f64::from(m_p.relt(1, 3));
            if show_verbose {
                let _ = writeln!(
                    io.out,
                    "(a,b,c) = ({}, {}, {}), predicted min at {}",
                    f(a, 3),
                    f(b, 3),
                    f(c, 3),
                    f(div64(-b, a), 3)
                );
            }
            dt_in.push(0.0);
            sse_out.push(starting_sse);
            if a.is_finite() && !fzero(a) {
                let new_min_delta = div64(-b, a) as f32;
                let t = f64::from(new_min_delta);
                if t < mul64(10.0, min_delta) && t > div64(min_delta, 10.0) {
                    let sse = sse_as_though_gradient_applied(g, sg, io, mris, t, parms)?;
                    dt_in.push(t);
                    sse_out.push(sse);
                }
            }
        }
    }
    if show_verbose {
        let _ = write!(io.out, "sses: {}  ", f(sse_out[0], 2));
    }
    let mut min_i = 0usize;
    let mut min_sse = sse_out[0];
    for (i, &s) in sse_out.iter().enumerate().skip(1) {
        if show_verbose {
            let _ = write!(io.out, "{}  ", f(s, 2));
        }
        if min_sse > s {
            min_sse = s;
            min_i = i;
        }
    }
    if show_verbose {
        let _ = writeln!(io.out, "min {min_i} ({})", f(dt_in[min_i], 3));
    }
    if mris.status == MrisStatus::PLANE {
        remove_translation(mris);
    }
    if parms.flags
        & (IPFLAG_PRESERVE_SPHERICAL_POSITIVE_AREA | IPFLAG_MAXIMIZE_SPHERICAL_POSITIVE_AREA)
        != 0
    {
        crate::keeparea::apply_gradient_preserving_areas(g, io, mris, dt_in[min_i])?;
    } else {
        apply_gradient(g, io, mris, dt_in[min_i])?;
    }
    Ok(dt_in[min_i])
}

/// A plane's global translation taken out of the gradient: the unripped vertices' mean gradient
/// (sums in double over the `float` gradients; a count of 0 taken as 1) taken from each unripped
/// vertex's (in double, stored as `float`).
fn remove_translation(mris: &mut Mris) {
    let (mut dx, mut dy, mut dz) = (0.0f64, 0.0f64, 0.0f64);
    let mut nv = 0i32;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        dx = add64(dx, f64::from(v.dx));
        dy = add64(dy, f64::from(v.dy));
        dz = add64(dz, f64::from(v.dz));
        nv += 1;
    }
    if nv == 0 {
        nv = 1;
    }
    let nv = f64::from(nv);
    (dx, dy, dz) = (div64(dx, nv), div64(dy, nv), div64(dz, nv));
    for vno in 0..nverts(mris) {
        let v = mris.vertex_mut(vno);
        if v.ripflag != 0 {
            continue;
        }
        v.dx = sub64(f64::from(v.dx), dx) as f32;
        v.dy = sub64(f64::from(v.dy), dy) as f32;
        v.dz = sub64(f64::from(v.dz), dz) as f32;
    }
}

/// `mrisLineMinimizeSearch(mris, parms)` (`utils/mrisurf_integrate.cpp` 1973-2129; relay 72 of track
/// D, for `mris_sphere -lm`): a binary search along the gradient; the total step taken.
///
/// Over the unripped vertices, each gradient's length (its square in `float`, the root in double):
/// the largest, the sum, the sum of the squares, and the count of lengths that are not FZERO (the
/// mean divides the sum by it). A largest length that is FZERO returns 0. The longest step
/// `max_dt` and the shortest `min_dt` as [`line_minimize`]'s. The starting SSE; the steps
/// `min_dt`, 10 `min_dt`, ... below `max_dt`, each SSE taken on the moved, projected surface (the
/// positions restored after, the metric properties not): the last at most the lowest so far is the
/// start `t0`; none (FZERO) takes `min_dt / 10` (its SSE computed the same way). With `DIAG_SHOW` and
/// verbose diagnostics the search's line. Then from the starting SSE, while the step `t` is at
/// least `min_dt`: the gradient applied with `t`, the surface projected, its metric properties,
/// the SSE; at most the lowest so far: kept (the total grows by `t`; an ellipsoid projection whose
/// total plus `t` passes `max_dt` stops the growth), else the step undone (the positions restored,
/// projected, their metric properties) and the growth stopped; a total plus `t` of at least 10
/// `t0` stops the growth too; `t` doubles while growing, else halves. With the write bit and
/// verbose diagnostics the file `<base name's file name><t + 1 %04d>.dat` is created empty.
pub fn line_minimize_search(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    if g.gdiag & DIAG_WRITE != 0 && diag::verbose_on(g) {
        let name = format!("{}{:04}.dat", file_name(&parms.base_name), parms.t + 1);
        let path = match dir {
            Some(d) => d.join(&name),
            None => Path::new(&name).to_path_buf(),
        };
        let _ = std::fs::File::create(path);
    }
    let (mut max_delta, mut sum_sq, mut sum_delta) = (0.0f64, 0.0f64, 0.0f64);
    let mut n = 0i32;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let (dx, dy, dz) = (v.dx, v.dy, v.dz);
        let sq = f64::from(add(add(mul(dx, dx), mul(dy, dy)), mul(dz, dz)));
        let delta = sqrt64(sq);
        sum_sq = add64(sum_sq, sq);
        sum_delta = add64(sum_delta, delta);
        if !fzero(delta) {
            n += 1;
        }
        if max_delta < delta {
            max_delta = delta;
        }
    }
    let mean_delta = div64(sum_delta, f64::from(n as f32));
    let grad = sqrt64(sum_sq);
    if fzero(max_delta) {
        return Ok(0.0);
    }
    let max_dt = match parms.projection {
        PROJECT_SPHERE | PROJECT_ELLIPSOID => div64(f64::from(MAX_MM), mean_delta),
        NO_PROJECTION => div64(mul64(100.0, f64::from(MAX_MM)), max_delta),
        _ => div64(f64::from(MAX_PLANE_MM), max_delta),
    };
    let min_dt = div64(MIN_MM, mean_delta);
    let starting_sse = compute_sse(g, sg, io, mris, parms)?;
    let mut min_sse = starting_sse;
    let mut min_delta = 0.0f64;
    let mut delta_t = min_dt;
    while delta_t < max_dt {
        let sse = sse_as_though_gradient_applied(g, sg, io, mris, delta_t, parms)?;
        if sse <= min_sse {
            min_sse = sse;
            min_delta = delta_t;
        }
        delta_t = mul64(delta_t, 10.0);
    }
    if fzero(min_delta) {
        min_delta = div64(min_dt, 10.0);
        sse_as_though_gradient_applied(g, sg, io, mris, min_delta, parms)?;
    }
    let mut delta_t = min_delta;
    if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        let _ = writeln!(
            io.out,
            "grad={}, max_del={}, mean={}, max_dt={}, starting dt={}, min_dt={}",
            f(f64::from(grad as f32), 3),
            f(f64::from(max_delta as f32), 3),
            f(mean_delta, 3),
            f(f64::from(max_dt as f32), 1),
            f(f64::from(delta_t as f32), 3),
            f(min_dt, 3)
        );
    }
    let mut increasing = true;
    let mut total_delta = 0.0f64;
    let mut min_sse = starting_sse;
    loop {
        apply_gradient(g, io, mris, delta_t)?;
        project_surface(g, sg, io, mris)?;
        mp::compute_metric_properties(g, sg, io, mris)?;
        let sse = compute_sse(g, sg, io, mris, parms)?;
        if sse <= min_sse {
            if parms.projection == PROJECT_ELLIPSOID && add64(total_delta, delta_t) > max_dt {
                increasing = false;
            }
            min_sse = sse;
            total_delta = add64(total_delta, delta_t);
        } else {
            increasing = false;
            metric::restore_old_positions(g, io, mris)?;
            project_surface(g, sg, io, mris)?;
            mp::compute_metric_properties(g, sg, io, mris)?;
        }
        if add64(total_delta, delta_t) >= mul64(10.0, min_delta) {
            increasing = false;
        }
        delta_t = if increasing {
            mul64(delta_t, 2.0)
        } else {
            mul64(delta_t, 0.5)
        };
        if delta_t < min_dt {
            break;
        }
    }
    Ok(total_delta)
}
