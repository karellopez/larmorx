// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The correlation of a surface's curvature with a template on the sphere, as a term of the
//! deformation (queue items 3.5-13 and 3.5-14; relay 78 of track C, for `mris_register`):
//! `utils/mrisurf_sseTerms.cpp`'s `SseTerms_MRIS::CorrelationError` (lines 1766-1869,
//! [`correlation_error`]) and `utils/mrisurf_compute_dxyz.cpp`'s `mrisComputeCorrelationTerm`
//! (lines 2962-3074, [`correlation_term`]); what `MRISintegrate`, `MRIScomputeSSE`,
//! `mrisComputeError` and `mrisLogStatus` of [`crate::integrate`] and [`crate::sse`] call:
//! [`gradient_terms`], [`weighted_errors`], [`status_line`].
//!
//! The template is two frames of a map ([`crate::parms::IntegrationParms::mrisp_template`]): the
//! mean at `frame_no` and the variance after it. The terms of several fields at once
//! (`IP_USE_MULTIFRAMES`) are [`crate::fields`]'s; the polar term of one field (`l_pcorr`, which
//! no caller weighs) is not ported: an error names it.
//!
//! Threads: FreeSurfer's own loops of these terms run on one thread at its reproducible level
//! (the only one it is built with); here each vertex's value is computed on the run's threads and
//! the sum made on one, in vertex order, so the result is the same at any thread count.

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::utils::fast_approx_atan2f_choice;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp_make::{NoAngle, Sampler, no_angle};
use larmorx_freesurfer_surf::{par, props};

use crate::parms::IntegrationParms;

/// `IP_USE_MULTIFRAMES` (`parms->flags`).
pub const IP_USE_MULTIFRAMES: i32 = 0x0080;
/// `D_DIST`: the derivatives' step along the tangent plane, in mean vertex distances.
pub(crate) const D_DIST: f64 = 0.1;
/// `DEFAULT_STD`: the standard deviation that stands for one of 0.
pub(crate) const DEFAULT_STD: f64 = 4.0;

/// `FIELD_LABEL` (`include/field_code.h`): one field of a registration of several.
#[derive(Clone, Debug, Default)]
pub struct FieldLabel {
    /// `field`: the field's code; `frame`: its place in the atlas; `type`: whether it is a
    /// distance field.
    pub field: i32,
    pub frame: i32,
    pub r#type: i32,
    pub l_corr: f32,
    pub l_pcorr: f32,
    /// `sse`: its error at the last evaluation.
    pub sse: f32,
    pub navgs: i32,
    pub which_norm: i32,
    pub name: Option<Vec<u8>>,
}

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// The polar term of one field (`mrisComputePolarCorrelationTerm`, `l_pcorr`), which no caller
/// weighs (`mris_register`'s fields have their own: [`crate::fields`]): an error naming it.
fn refuse_unported(
    g: &mut Globals,
    io: &mut Io,
    what: &str,
    parms: &IntegrationParms,
) -> Result<(), Fatal> {
    if !fzero(f64::from(parms.l_pcorr)) {
        let msg = format!("{what}: the polar correlation term is not ported yet (larmorx)");
        log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
    }
    Ok(())
}

/// The template's sampler for `what`; an error when the caller gave none (FreeSurfer reads through
/// a null pointer).
fn template<'a>(
    g: &mut Globals,
    io: &mut Io,
    what: &str,
    parms: &'a IntegrationParms,
) -> Result<Sampler<'a>, Fatal> {
    let atan2f = fast_approx_atan2f_choice(g, io.env, io.out);
    let Some(map) = &parms.mrisp_template else {
        let msg = format!("{what}: no template to correlate with");
        log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        return Err(Fatal::Exit(1));
    };
    Sampler::new(g, io, what, &map.0, parms.frame_no, true, atan2f)
}

/// `mrisComputeCorrelationError(mris, parms, 1)`: 0 without a correlation weight (`l_corr +
/// l_pcorr`, `FZERO`); else over the unripped vertices, in vertex order, the square of `(curv -
/// mean) / sd` (its magnitude with `abs_norm`), all in `double`: the mean the template's frame
/// `frame_no` in the vertex's direction, `sd` the root of the next frame's value there, 4 when
/// that root is 0 (`FZERO`). With `geometry_error` allocated each vertex's square is kept there.
pub fn correlation_error(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    let what = "mrisComputeCorrelationError";
    if fzero(f64::from(parms.l_corr + parms.l_pcorr)) {
        return Ok(0.0);
    }
    let mut geometry = parms.geometry_error.take();
    let s = template(g, io, what, parms)?;
    let radius = mris.radius as f32;
    let abs = parms.abs_norm != 0;
    const B: usize = 1024;
    let n = nverts(mris);
    let block = |b: usize| -> Result<Vec<(usize, f64)>, usize> {
        let mut out = Vec::with_capacity(B);
        for vno in b * B..n.min((b + 1) * B) {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let (target, var) = s
                .function_vals(radius, [v.x, v.y, v.z])
                .map_err(|NoAngle| vno)?;
            let mut std = var.sqrt();
            if fzero(std) {
                std = DEFAULT_STD;
            }
            out.push((vno, (f64::from(v.curv) - target) / std));
        }
        Ok(out)
    };
    let mut sse = 0.0f64;
    let mut bad: Option<usize> = None;
    par::map_blocks_ordered(g.threads.max(1), n.div_ceil(B), block, |r| match r {
        Err(vno) => bad = bad.or(Some(vno)),
        Ok(deltas) => {
            for (vno, delta) in deltas {
                let sq = delta * delta;
                if let Some(e) = geometry.as_mut().and_then(|e| e.get_mut(vno)) {
                    *e = sq as f32;
                }
                sse += if abs { delta.abs() } else { sq };
            }
        }
    });
    parms.geometry_error = geometry;
    if let Some(vno) = bad {
        return Err(no_angle(g, io, what, vno));
    }
    Ok(sse)
}

/// What one part of [`correlation_term`]'s vertices found: a vertex it could not finish (with
/// whether it had no angle), the largest gradient, the lines of the vertex `Gdiag_no`.
type PartFound = (Option<(usize, bool)>, f64, Option<String>);

/// `mrisComputeCorrelationTerm(mris, parms)`: nothing without `l_corr` (`FZERO`); the tangent
/// planes, then for each unripped vertex the template's mean and `sd` as in [`correlation_error`]
/// (`sd` in `float`), the coefficient `vsmooth (mean - curv) l_corr / sd` (`float`; `vsmooth` 1,
/// plus the vertex's smoothness when there is one), the mean's derivatives along the plane's two
/// axes by differences over a tenth of the mean vertex distance each way (`double`), and the
/// gradient less the coefficient times `du e1 + dv e2`. A gradient that is not finite ends the
/// program (`mrisComputeCorrelationTerm: delta is not finite at vno <n>`).
pub fn correlation_term(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &IntegrationParms,
) -> Result<(), Fatal> {
    let what = "mrisComputeCorrelationTerm";
    let l_corr = f64::from(parms.l_corr);
    if fzero(l_corr) {
        return Ok(());
    }
    props::compute_tangent_planes(g, io, mris);
    let s = template(g, io, what, parms)?;
    let d_dist = D_DIST * mris.avg_vertex_dist;
    let radius = mris.radius as f32;
    let n = nverts(mris);
    let gdiag_no = g.gdiag_no;
    let ps = par::parts(g.threads.max(1), n);
    let verts = &mut mris.vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
    let vsmoothness = parms.vsmoothness.as_deref();
    let found: Vec<PartFound> = par::run_parts(&ps, par::cut(verts, &ps), |lo, _, vs| {
        let mut max_mag = 0.0f64;
        let mut line = None;
        for (i, v) in vs.iter_mut().enumerate() {
            if v.ripflag != 0 {
                continue;
            }
            let vno = lo + i;
            let p = [v.x, v.y, v.z];
            let (e1, e2) = ([v.e1x, v.e1y, v.e1z], [v.e2x, v.e2y, v.e2z]);
            let Ok((target, var)) = s.function_vals(radius, p) else {
                return (Some((vno, true)), max_mag, line);
            };
            let mut std = (var as f32).sqrt();
            if fzero(f64::from(std)) {
                std = DEFAULT_STD as f32;
            }
            let delta = target - f64::from(v.curv);
            let vsmooth = vsmoothness.map_or(1.0f32, |s| (1.0 + f64::from(s[vno])) as f32);
            let coef = f64::from((f64::from(vsmooth) * delta * l_corr / f64::from(std)) as f32);
            let step = |e: [f32; 3]| e.map(|c| (f64::from(c) * d_dist) as f32);
            let (u, w) = (step(e1), step(e2));
            let at = |d: [f32; 3], sign: f32| {
                s.function_val(
                    radius,
                    [p[0] + sign * d[0], p[1] + sign * d[1], p[2] + sign * d[2]],
                )
            };
            let (Ok(up1), Ok(um1), Ok(vp1), Ok(vm1)) =
                (at(u, 1.0), at(u, -1.0), at(w, 1.0), at(w, -1.0))
            else {
                return (Some((vno, true)), max_mag, line);
            };
            let du = (up1 - um1) / (2.0 * d_dist);
            let dv = (vp1 - vm1) / (2.0 * d_dist);
            let t: [f64; 3] =
                std::array::from_fn(|k| coef * (du * f64::from(e1[k]) + dv * f64::from(e2[k])));
            v.dx = (f64::from(v.dx) - t[0]) as f32;
            v.dy = (f64::from(v.dy) - t[1]) as f32;
            v.dz = (f64::from(v.dz) - t[2]) as f32;
            let mag = f64::from((v.dx * v.dx + v.dy * v.dy + v.dz * v.dz).sqrt());
            if mag > max_mag {
                max_mag = mag;
            }
            if !v.dx.is_finite() || !v.dy.is_finite() || !v.dz.is_finite() {
                return (Some((vno, false)), max_mag, line);
            }
            if vno as i32 == gdiag_no {
                let f = |x: f64| fmt_f(x, 2, 2);
                line = Some(format!(
                    "l_corr({vno}): dx = ({}, {}, {}), vsmooth = {}\n",
                    f(t[0]),
                    f(t[1]),
                    f(t[2]),
                    fmt_f(f64::from(vsmooth), 2, 3)
                ));
            }
        }
        (None, max_mag, line)
    });
    let mut max_mag = 0.0f64;
    for (bad, mag, line) in found {
        max_mag = max_mag.max(mag);
        if let Some(l) = line {
            let _ = io.out.write_all(l.as_bytes());
        }
        match bad {
            None => {}
            Some((vno, true)) => return Err(no_angle(g, io, what, vno)),
            Some((vno, false)) => {
                let msg = format!("{what}: delta is not finite at vno {vno}");
                log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
            }
        }
    }
    if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        let _ = writeln!(io.out, "max gradient magnitude = {}", fmt_f(max_mag, 2, 5));
    }
    Ok(())
}

/// The terms of one step of `MRISintegrate` after the area terms and before the gradient's
/// averaging: [`correlation_term`], the several fields' ([`crate::fields::gradient_terms`]), the
/// Laplacian's ([`crate::lap::laplacian_term`]); the polar term of one field is refused.
pub fn gradient_terms(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &IntegrationParms,
) -> Result<(), Fatal> {
    refuse_unported(g, io, "MRISintegrate", parms)?;
    correlation_term(g, io, mris, parms)?;
    crate::fields::gradient_terms(g, io, mris, parms)?;
    crate::lap::laplacian_term(g, io.out, mris, f64::from(parms.l_lap));
    Ok(())
}

/// `MRIScomputeSSE`'s two correlation terms, weighted: `sse_corr` (the weight `l_corr + l_pcorr`)
/// and `sse_vectorCorrelationError` (the several fields' together,
/// [`crate::fields::vector_correlation_error`], with `IP_USE_MULTIFRAMES`).
pub fn weighted_errors(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    parms: &mut IntegrationParms,
) -> Result<[f64; 2], Fatal> {
    refuse_unported(g, io, "MRIScomputeSSE", parms)?;
    let l_corr = f64::from(parms.l_corr + parms.l_pcorr);
    let one = if l_corr.abs() < 1e-15 {
        0.0
    } else {
        l_corr * correlation_error(g, io, mris, parms)?
    };
    let several = if parms.flags & IP_USE_MULTIFRAMES != 0 {
        crate::fields::vector_correlation_error(g, io, mris, parms)?
    } else {
        0.0
    };
    Ok([one, several])
}

/// `mrisLogStatus`' line for a surface with a correlation weight: `<t %3.3d>: dt: <%2.3f>, sse:
/// <%2.1f> (<area rms %2.3f>, <angle rms degrees %2.1f>, <dist rms %2.3f>, <corr rms %2.3f>), neg:
/// <n> (%<%2.2f>:%<%2.2f>), avgs: <n>`, also with several fields; `None` without either (the
/// caller's line then).
#[allow(clippy::too_many_arguments)]
pub fn status_line(
    parms: &IntegrationParms,
    dt: f32,
    sse: f32,
    rms: [f32; 5],
    degrees: f32,
    negative: i32,
    neg_pct: f64,
    neg_orig_pct: f64,
) -> Option<String> {
    if fzero(f64::from(parms.l_corr))
        && fzero(f64::from(parms.l_pcorr))
        && parms.flags & IP_USE_MULTIFRAMES == 0
    {
        return None;
    }
    let f = |x: f64, p: usize| fmt_f(x, 2, p);
    Some(format!(
        "{:03}: dt: {}, sse: {} ({}, {}, {}, {}), neg: {negative} (%{}:%{}), avgs: {}\n",
        parms.t,
        f(f64::from(dt), 3),
        f(f64::from(sse), 1),
        f(f64::from(rms[0]), 3),
        f(f64::from(degrees), 1),
        f(f64::from(rms[3]), 3),
        f(f64::from(rms[4]), 3),
        f(neg_pct, 2),
        f(neg_orig_pct, 2),
        parms.n_averages
    ))
}
