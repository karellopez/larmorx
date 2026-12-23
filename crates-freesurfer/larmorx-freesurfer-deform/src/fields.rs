// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The correlation of several fields with a template on the sphere (queue item 3.5-14; relay 79 of
//! track C, for `mris_register -addframe`, `-overlay` and `-distance`): `utils/mrisurf_sseTerms.cpp`'s
//! `SseTerms_MRIS::VectorCorrelationError` (lines 2189-2282, [`vector_correlation_error`]),
//! `utils/mrisurf_compute_dxyz.cpp`'s `mrisComputeVectorCorrelationTerm` (3078-3220,
//! [`vector_correlation_term`]) and `mrisComputePolarVectorCorrelationTerm` (3445-3617,
//! [`polar_vector_correlation_term`]), and `mrisLogStatus`'s parts for several fields
//! (`utils/mrisurf_deform.cpp` 517-530 and 592-620, [`borrow_curvature_field`], [`status_fields`]).
//!
//! A field (`parms->fields[n]`, [`crate::corr::FieldLabel`]) has its place in the atlas (`frame`:
//! three frames of the map, mean, variance and count) and two weights: `l_corr` for the pull of
//! each vertex and `l_pcorr` for a rotation of the whole sphere. Its values hang on the vertices
//! ([`ValsVp`](larmorx_freesurfer_surf::valrest::ValsVp)'s `vals`).
//!
//! Threads: FreeSurfer's loops run on one thread; here each vertex's values are computed on the
//! run's threads and the sums made on one, in vertex order: the same result at any thread count.

use std::io::Write;

use larmorx_core::defects::FS_1767;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp_fields::FieldSampler;
use larmorx_freesurfer_surf::mrisp_make::{NoAngle, no_angle};
use larmorx_freesurfer_surf::valrest::vals_vp;
use larmorx_freesurfer_surf::{par, props, topology};

use crate::corr::{D_DIST, DEFAULT_STD, FieldLabel, IP_USE_MULTIFRAMES};
use crate::parms::IntegrationParms;
use crate::register::IMAGES_PER_SURFACE;

/// `D_ANGLE`: `RADIANS(0.25)`, the rotation the polar derivatives are taken over.
const D_ANGLE: f64 = (2.0 * std::f64::consts::PI * 0.25) / 360.0;
/// `CURVATURE_CORR_FRAME`.
const CURVATURE_CORR_FRAME: i32 = 2;
/// The vertices whose values are computed together before they are summed.
const BLOCK: usize = 1024;

/// The fields in use: their indices among `parms->fields`, their means' and variances' frames
/// (one after the other), their weights.
struct Used {
    ind: Vec<usize>,
    frames: Vec<i32>,
    corrs: Vec<f64>,
}

impl Used {
    /// The fields whose `weight` is not 0 (`FZERO`).
    fn of(parms: &IntegrationParms, weight: impl Fn(&FieldLabel) -> f32) -> Used {
        let mut u = Used {
            ind: Vec::new(),
            frames: Vec::new(),
            corrs: Vec::new(),
        };
        for (n, f) in parms.fields.iter().enumerate() {
            let w = f64::from(weight(f));
            if fzero(w) {
                continue;
            }
            let fno = f.frame.wrapping_mul(IMAGES_PER_SURFACE);
            u.ind.push(n);
            u.frames.extend([fno, fno.wrapping_add(1)]);
            u.corrs.push(w);
        }
        u
    }

    fn len(&self) -> usize {
        self.ind.len()
    }
}

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// Every vertex's values of the fields in use, vertex after vertex (0 for a vertex without them).
fn sources(mris: &Mris, ind: &[usize]) -> Vec<f64> {
    let mut out = Vec::with_capacity(nverts(mris) * ind.len());
    for vno in 0..nverts(mris) {
        let vp = vals_vp(mris.vertex(vno)).map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
        for &i in ind {
            let x = vp.as_ref().and_then(|v| v.vals.get(i).copied());
            out.push(f64::from(x.unwrap_or(0.0)));
        }
    }
    out
}

/// The sampler of the template's frames for the fields in use.
fn sampler<'a>(
    g: &mut Globals,
    io: &mut Io,
    what: &str,
    parms: &'a IntegrationParms,
    mris: &Mris,
    frames: &[i32],
) -> Result<FieldSampler<'a>, Fatal> {
    let Some(map) = &parms.mrisp_template else {
        let msg = format!("{what}: no template to correlate with");
        log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        return Err(Fatal::Exit(1));
    };
    FieldSampler::new(g, io, what, &map.0, mris.radius, frames)
}

/// `mrisComputeVectorCorrelationError(mris, parms, 1)`: over the fields whose `l_corr + l_pcorr`
/// is not 0, the weight times the sum over the unripped vertices of `((value - mean) / sd)^2` (in
/// `double`): the mean and the root of the variance the template's in the vertex's direction, 4
/// for a root of 0, at least 0.01 for a distance field. Each field's own sum is kept in it (`sse`,
/// `float`). 0 without a field in use.
pub fn vector_correlation_error(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    let what = "mrisComputeVectorCorrelationError";
    let used = Used::of(parms, |f| f.l_corr + f.l_pcorr);
    let nf = used.len();
    if nf == 0 {
        return Ok(0.0);
    }
    let src = sources(mris, &used.ind);
    let distance: Vec<bool> = used
        .ind
        .iter()
        .map(|&i| parms.fields[i].r#type != 0)
        .collect();
    let s = sampler(g, io, what, parms, mris, &used.frames)?;
    let n = nverts(mris);
    let block = |b: usize| -> Result<Vec<f64>, usize> {
        let mut out = Vec::with_capacity(BLOCK * nf);
        for vno in b * BLOCK..n.min((b + 1) * BLOCK) {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let c = s.cell([v.x, v.y, v.z]).map_err(|NoAngle| vno)?;
            for k in 0..nf {
                let target = s.value(2 * k, &c);
                let mut std = s.value(2 * k + 1, &c).sqrt();
                if fzero(std) {
                    std = DEFAULT_STD;
                }
                if distance[k] {
                    std = if 0.01 > std { 0.01 } else { std };
                }
                let delta = (src[vno * nf + k] - target) / std;
                out.push(delta * delta);
            }
        }
        Ok(out)
    };
    let mut sses = vec![0.0f64; nf];
    let mut bad: Option<usize> = None;
    par::map_blocks_ordered(g.threads.max(1), n.div_ceil(BLOCK), block, |r| match r {
        Err(vno) => bad = bad.or(Some(vno)),
        Ok(sq) => {
            for v in sq.chunks_exact(nf) {
                for (a, &b) in sses.iter_mut().zip(v) {
                    *a += b;
                }
            }
        }
    });
    if let Some(vno) = bad {
        return Err(no_angle(g, io, what, vno));
    }
    let mut sse = 0.0f64;
    for (k, &i) in used.ind.iter().enumerate() {
        parms.fields[i].sse = sses[k] as f32;
        sse += used.corrs[k] * sses[k];
    }
    Ok(sse)
}

/// `mrisComputeVectorCorrelationTerm(mris, parms)`: nothing without a field with `l_corr`; the
/// tangent planes, then for each unripped vertex and each such field `delta = l_corr (mean -
/// value) / sd` (`sd` in `float`, 4 for 0), the mean's derivatives along the plane's axes by
/// differences over a tenth of the mean vertex distance each way, and the gradient less `delta
/// (du e1 + dv e2)`. A gradient that is not finite ends the program
/// (`mrisComputeVectorCorrelationTerm: delta is not finite at vno <n>`).
pub fn vector_correlation_term(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &IntegrationParms,
) -> Result<(), Fatal> {
    let what = "mrisComputeVectorCorrelationTerm";
    let used = Used::of(parms, |f| f.l_corr);
    let nf = used.len();
    if nf == 0 {
        return Ok(());
    }
    let d_dist = D_DIST * mris.avg_vertex_dist;
    props::compute_tangent_planes(g, io, mris);
    let src = sources(mris, &used.ind);
    let s = sampler(g, io, what, parms, mris, &used.frames)?;
    let n = nverts(mris);
    let ps = par::parts(g.threads.max(1), n);
    let verts = &mut mris.vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
    type Part = (Option<(usize, bool)>, f64);
    let found: Vec<Part> = par::run_parts(&ps, par::cut(verts, &ps), |lo, _, vs| {
        let mut max_mag = 0.0f64;
        for (i, v) in vs.iter_mut().enumerate() {
            if v.ripflag != 0 {
                continue;
            }
            let vno = lo + i;
            let p = [v.x, v.y, v.z];
            let (e1, e2) = ([v.e1x, v.e1y, v.e1z], [v.e2x, v.e2y, v.e2z]);
            let step = |e: [f32; 3]| e.map(|c| (f64::from(c) * d_dist) as f32);
            let (u, w) = (step(e1), step(e2));
            let to = |d: [f32; 3], sign: f32| {
                s.cell([p[0] + sign * d[0], p[1] + sign * d[1], p[2] + sign * d[2]])
            };
            let (Ok(c), Ok(up), Ok(um), Ok(vp), Ok(vm)) =
                (s.cell(p), to(u, 1.0), to(u, -1.0), to(w, 1.0), to(w, -1.0))
            else {
                return (Some((vno, true)), max_mag);
            };
            for k in 0..nf {
                let mut std = s.value(2 * k + 1, &c).sqrt() as f32;
                if fzero(f64::from(std)) {
                    std = DEFAULT_STD as f32;
                }
                let delta =
                    used.corrs[k] * (s.value(2 * k, &c) - src[vno * nf + k]) / f64::from(std);
                let du = (s.value(2 * k, &up) - s.value(2 * k, &um)) / (2.0 * d_dist);
                let dv = (s.value(2 * k, &vp) - s.value(2 * k, &vm)) / (2.0 * d_dist);
                let t: [f64; 3] = std::array::from_fn(|a| {
                    delta * (du * f64::from(e1[a]) + dv * f64::from(e2[a]))
                });
                v.dx = (f64::from(v.dx) - t[0]) as f32;
                v.dy = (f64::from(v.dy) - t[1]) as f32;
                v.dz = (f64::from(v.dz) - t[2]) as f32;
            }
            let mag = f64::from((v.dx * v.dx + v.dy * v.dy + v.dz * v.dz).sqrt());
            if mag > max_mag {
                max_mag = mag;
            }
            if !v.dx.is_finite() || !v.dy.is_finite() || !v.dz.is_finite() {
                return (Some((vno, false)), max_mag);
            }
        }
        (None, max_mag)
    });
    let mut max_mag = 0.0f64;
    for (bad, mag) in found {
        max_mag = max_mag.max(mag);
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

/// `mrisComputePolarVectorCorrelationTerm(mris, parms)`: nothing without a field with `l_pcorr`;
/// for each such field the sums over the unripped vertices of `(mean - value) / sd` times the
/// mean's derivatives over turns of a quarter of a degree each way around z, y and x; minus the
/// weighted sums are the surface's `alpha`, `beta` and `gamma` (`float`, one field after the
/// other), divided by the count of the unripped vertices.
///
/// FS-1767: every unripped vertex's gradient is then **replaced** by the sphere's radius times the
/// three angles, the same vector for every vertex and none of the other terms left (the angles
/// are read as a shift, not as a turn); kept in both modes, noted.
pub fn polar_vector_correlation_term(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &IntegrationParms,
) -> Result<(), Fatal> {
    let what = "mrisComputePolarVectorCorrelationTerm";
    let used = Used::of(parms, |f| f.l_pcorr);
    let nf = used.len();
    if nf == 0 {
        return Ok(());
    }
    g.notices.add(
        &FS_1767,
        "a field's polar weight (l_pcorr) replaces every vertex's gradient by one vector, the turn's three angles read as a shift, so the other terms do not pull",
    );
    let src = sources(mris, &used.ind);
    let s = sampler(g, io, what, parms, mris, &used.frames)?;
    let n = nverts(mris);
    let m = &*mris;
    let block = |b: usize| -> Result<Vec<[f64; 3]>, usize> {
        let mut out = Vec::with_capacity(BLOCK * nf);
        for vno in b * BLOCK..n.min((b + 1) * BLOCK) {
            let v = m.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let [x, y, z] = [v.x, v.y, v.z];
            let c = s.cell([x, y, z]).map_err(|NoAngle| vno)?;
            let part = |a: f32| (f64::from(a) * D_ANGLE) as f32;
            // around z, y and x
            let turns = [
                [part(y), part(-x), 0.0],
                [part(-z), 0.0, part(x)],
                [0.0, part(-z), part(y)],
            ];
            let mut cells = Vec::with_capacity(3);
            for d in turns {
                let minus = s
                    .cell([x - d[0], y - d[1], z - d[2]])
                    .map_err(|NoAngle| vno)?;
                let plus = s
                    .cell([x + d[0], y + d[1], z + d[2]])
                    .map_err(|NoAngle| vno)?;
                cells.push((minus, plus));
            }
            for k in 0..nf {
                let mut std = s.value(2 * k + 1, &c).sqrt() as f32;
                if fzero(f64::from(std)) {
                    std = DEFAULT_STD as f32;
                }
                let delta = (s.value(2 * k, &c) - src[vno * nf + k]) / f64::from(std);
                out.push(std::array::from_fn(|a| {
                    let (minus, plus) = &cells[a];
                    let slope = (s.value(2 * k, plus) - s.value(2 * k, minus)) / (2.0 * D_ANGLE);
                    delta * slope
                }));
            }
        }
        Ok(out)
    };
    let mut sums = vec![[0.0f64; 3]; nf];
    let mut bad: Option<usize> = None;
    par::map_blocks_ordered(g.threads.max(1), n.div_ceil(BLOCK), block, |r| match r {
        Err(vno) => bad = bad.or(Some(vno)),
        Ok(ds) => {
            for v in ds.chunks_exact(nf) {
                for (a, b) in sums.iter_mut().zip(v) {
                    for k in 0..3 {
                        a[k] += b[k];
                    }
                }
            }
        }
    });
    if let Some(vno) = bad {
        return Err(no_angle(g, io, what, vno));
    }
    let mut angles = [0.0f32; 3];
    for (c, s) in used.corrs.iter().zip(&sums) {
        for (a, &d) in angles.iter_mut().zip(s) {
            *a = (f64::from(*a) - c * d) as f32;
        }
    }
    let nv = topology::valid_vertices(mris) as f32;
    let r = mris.radius as f32;
    let [alpha, beta, gamma] = angles.map(|a| a / nv);
    (mris.alpha, mris.beta, mris.gamma) = (alpha, beta, gamma);
    for vno in 0..n {
        let v = mris.vertex_mut(vno);
        if v.ripflag == 0 {
            (v.dx, v.dy, v.dz) = (r * alpha, r * beta, r * gamma);
        }
    }
    Ok(())
}

/// The terms of several fields in one step of `MRISintegrate`, after the correlation term.
pub fn gradient_terms(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &IntegrationParms,
) -> Result<(), Fatal> {
    if parms.flags & IP_USE_MULTIFRAMES != 0 {
        vector_correlation_term(g, io, mris, parms)?;
        polar_vector_correlation_term(g, io, mris, parms)?;
    }
    Ok(())
}

/// `mrisLogStatus`'s look for a field of the curvature (`just for your information`): with several
/// fields and no `l_corr`, the first field that is the curvature lends its frame (`frame_no`) and
/// a weight of 1 to the correlation error of the line. Whether it did: the caller then takes the
/// weight back.
pub fn borrow_curvature_field(parms: &mut IntegrationParms) -> bool {
    if parms.flags & IP_USE_MULTIFRAMES == 0 || !fzero(f64::from(parms.l_corr)) {
        return false;
    }
    let Some(f) = parms
        .fields
        .iter()
        .find(|f| f.field == CURVATURE_CORR_FRAME)
    else {
        return false;
    };
    parms.frame_no = f.frame.wrapping_mul(IMAGES_PER_SURFACE);
    parms.l_corr = 1.0;
    true
}

/// `mrisLogStatus`'s line of the fields, on standard output after a status line with several
/// fields: `  (<n>: <sse %2.3f> : <rms %2.3f>)` for each field in use, then a line end.
pub fn status_fields(out: &mut dyn Write, mris: &Mris, parms: &IntegrationParms) {
    if parms.flags & IP_USE_MULTIFRAMES == 0 {
        return;
    }
    let nv = topology::valid_vertices(mris) as f32;
    let mut line = String::new();
    for (n, f) in parms.fields.iter().enumerate() {
        if fzero(f64::from(f.l_corr + f.l_pcorr)) {
            continue;
        }
        line.push_str(&format!(
            "  ({n}: {} : {})",
            fmt_f(f64::from(f.sse), 2, 3),
            fmt_f(f64::from((f.sse / nv).sqrt()), 2, 3)
        ));
    }
    let _ = writeln!(out, "{line}");
}
