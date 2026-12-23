// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The gradient of `mri_ca_register`'s registration (track A's relay 65; wave 3.3): from
//! gcamorph.cpp `gcamComputeGradient` (5750), `gcamLimitGradientMagnitude` (5896),
//! `gcamSmoothGradient` (7924), `gcamReadMRI` (7708, the gradient's fields), `fix_borders`
//! (16171), `gcamMaxGradient` (5873) and `GCAMcomputeRMS` (5618).

use std::io::Write;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE, verbose_on};
use larmorx_freesurfer_core::globals::{Globals, gcam_call};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_filter::conv::{mri_convolve_gaussian, mri_gaussian1d};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::arith::Pair;

use crate::gca::Gca;
use crate::gcam::{
    GCAM_POSITION_INVALID, GCAM_X_GRAD, GCAM_Y_GRAD, GCAM_Z_GRAD, Gcam, atlas_volume,
    cma_label_to_name, gcam_compute_metric_properties,
};
use crate::gcam_energy::gcam_compute_sse;
use crate::gcam_init::gc_of;
use crate::gcam_label::gcam_label_term;
use crate::gcam_option_terms::{
    gcam_area_term, gcam_distance_term, gcam_likelihood_term, gcam_map_term,
};
use crate::gcam_parms::GcamParms;
use crate::gcam_slabs::parts_mut;
use crate::gcam_snapshot::{write_gradient_files, write_ygrad};
use crate::gcam_terms::{
    gcam_clear_gradient, gcam_jacobian_term, gcam_log_likelihood_term, gcam_smoothness_term,
};
use crate::samples::load_vals;

/// `FZERO(x)`: `|x| < FLT_EPSILON`.
fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// `DZERO(x)`: `|x| < 1e-15`.
fn dzero(x: f64) -> bool {
    x.abs() < 1e-15
}

/// `gcamMaxGradient(gcam)`: the largest gradient norm (`double`; 0 without nodes).
pub fn gcam_max_gradient(gcam: &Gcam) -> f64 {
    let mut max_grad = 0.0f64;
    for n in &gcam.nodes {
        let (dx, dy, dz) = (f64::from(n.dx), f64::from(n.dy), f64::from(n.dz));
        let norm = sse::sqrt64(sse::add64(
            sse::add64(sse::mul64(dx, dx), sse::mul64(dy, dy)),
            sse::mul64(dz, dz),
        ));
        if norm > max_grad {
            max_grad = norm;
        }
    }
    max_grad
}

/// `gcamLimitGradientMagnitude(gcam, parms, mri)`: each node whose gradient plus its `j` vector
/// (`float` sums, the norm in `double`) is longer than `max_grad` has its gradient scaled to
/// `max_grad / norm` of itself (`scaling gradient @ (<x>, <y>, <z>) --> (..)` for the node at
/// `Gx`, `Gy`, `Gz`). With `DIAG_SHOW`, the largest norm's line: `   max grad <n> mm @ (<x>, <y>,
/// <z>), Invalid = <i>, Status = <s>, Area=<a>, new/orig=<r>, l=<label> vals(means) = <v> (<m>)
/// ...` (a distance map's line with `l_dtrans`: not ported yet).
#[allow(clippy::too_many_arguments)]
pub fn gcam_limit_gradient_magnitude(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: &Gca,
    parms: &GcamParms,
    mri: &Mri,
) -> Result<(), Fatal> {
    let (h, d) = (gcam.height, gcam.depth);
    let max_grad = f64::from(parms.max_grad);
    let (mut max_norm, mut xmax, mut ymax, mut zmax) = (0.0f64, 0, 0, 0);
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let du = d.max(0) as usize;
    let col = h.max(0) as usize * du;
    if col > 0 {
        // the columns of x shared out among the run's threads, each part's largest norm (the first
        // in node order) and its lines kept, then taken in order (relay 70; speed only: each node
        // scaled from its own values, the same first largest norm)
        let found = parts_mut(g.threads, &mut gcam.nodes, col, |first, part| {
            let (mut mn, mut xm, mut ym, mut zm) = (0.0f64, 0, 0, 0);
            let mut text = String::new();
            for (k, n) in part.iter_mut().enumerate() {
                let r = (first + k) % col;
                let (x, y, z) = (((first + k) / col) as i32, (r / du) as i32, (r % du) as i32);
                let dx = f64::from(sse::add(n.dx, n.jx));
                let dy = f64::from(sse::add(n.dy, n.jy));
                let dz = f64::from(sse::add(n.dz, n.jz));
                let norm = sse::sqrt64(sse::add64(
                    sse::add64(sse::mul64(dx, dx), sse::mul64(dy, dy)),
                    sse::mul64(dz, dz),
                ));
                if norm > mn {
                    (mn, xm, ym, zm) = (norm, x, y, z);
                }
                if norm > max_grad {
                    let scale = sse::div64(max_grad, norm);
                    n.dx = sse::mul64(f64::from(n.dx), scale) as f32;
                    n.dy = sse::mul64(f64::from(n.dy), scale) as f32;
                    n.dz = sse::mul64(f64::from(n.dz), scale) as f32;
                    if x == gx && y == gy && z == gz {
                        text.push_str(&format!(
                            "scaling gradient @ ({x}, {y}, {z}) --> ({}, {}, {})\n",
                            fmt_f(f64::from(n.dx), 2, 2),
                            fmt_f(f64::from(n.dy), 2, 2),
                            fmt_f(f64::from(n.dz), 2, 2)
                        ));
                    }
                }
            }
            (mn, xm, ym, zm, text)
        });
        for (mn, x, y, z, text) in found {
            if mn > max_norm {
                (max_norm, xmax, ymax, zmax) = (mn, x, y, z);
            }
            let _ = out.write_all(text.as_bytes());
        }
    }
    if g.gdiag & DIAG_SHOW != 0 && !gcam.nodes.is_empty() {
        let n = gcam.node(xmax, ymax, zmax).clone();
        let _ = write!(
            out,
            "   max grad {} mm @ ({xmax}, {ymax}, {zmax}), Invalid = {}, Status = {}, Area={}, new/orig={}, l={} ",
            fmt_f(max_norm, 2, 3),
            n.invalid,
            n.status,
            fmt_f(f64::from(n.area), 2, 3),
            fmt_f(f64::from(sse::div(n.area, n.orig_area)), 2, 3),
            cma_label_to_name(n.label)
        );
        if parms.l_dtrans > 0.0 {
            log::error_exit(
                g,
                err,
                ERROR_BADPARM,
                "gcamLimitGradientMagnitude: the distance map's line is not ported yet (larmorx)",
            )?;
        }
        let _ = write!(out, "vals(means) = ");
        let ni = gcam.ninputs.max(0);
        let mut vals = vec![0.0f32; ni.max(1) as usize];
        load_vals(
            g, err, mri, n.x as f32, n.y as f32, n.z as f32, &mut vals, ni,
        );
        for (r, v) in vals.iter().enumerate().take(ni as usize) {
            let m = n.gc.map_or(-0.0, |c| f64::from(gc_of(gca, c).means[r]));
            let _ = write!(out, "{} ({})  ", fmt_f(f64::from(*v), 2, 1), fmt_f(m, 2, 1));
        }
        let _ = writeln!(out);
    }
    Ok(())
}

fn fget(m: &Mri, i: usize) -> f32 {
    let c = m.chunk.as_ref().expect("a volume with voxels");
    f32::from_le_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]])
}

/// The gradient field `which` (`GCAM_X_GRAD`, `GCAM_Y_GRAD`, `GCAM_Z_GRAD`) of every node into
/// `m`, a float volume of the grid (`atlas_volume`): the bytes `GCAMwriteMRI`'s `MRIsetVoxVal`
/// loop writes (each node's `float`, valid or not, at voxel `(x, y, z)`), the slices shared out
/// among `threads` threads (relay 70; speed only: each voxel written once, from its node).
fn grad_into(gcam: &Gcam, which: i32, m: &mut Mri, threads: usize) {
    let (w, h, d) = (
        gcam.width.max(0) as usize,
        gcam.height.max(0) as usize,
        gcam.depth.max(0) as usize,
    );
    let plane = w * h * 4;
    if plane == 0 || d == 0 {
        return;
    }
    let nodes = &gcam.nodes;
    let c = m.chunk.as_mut().expect("a volume with voxels");
    let per = d.div_ceil(threads.clamp(1, d));
    let fill = |z0: usize, part: &mut [u8]| {
        for (dz, sl) in part.chunks_mut(plane).enumerate() {
            let z = z0 + dz;
            for y in 0..h {
                for x in 0..w {
                    let n = &nodes[(x * h + y) * d + z];
                    let v = match which {
                        GCAM_X_GRAD => n.dx,
                        GCAM_Y_GRAD => n.dy,
                        _ => n.dz,
                    };
                    let o = (y * w + x) * 4;
                    sl[o..o + 4].copy_from_slice(&v.to_le_bytes());
                }
            }
        }
    };
    if per >= d {
        fill(0, &mut c[..plane * d]);
        return;
    }
    let parts: Vec<(usize, &mut [u8])> =
        c[..plane * d].chunks_mut(per * plane).enumerate().collect();
    team::run(threads, parts, |(k, part)| fill(k * per, part));
}

/// `gcamReadMRI(gcam, mri, which)` of a gradient field: each node whose position is valid takes
/// `sm`'s voxel `(x, y, z)` (frame 0, `float`), the columns of nodes shared out among `threads`
/// threads (relay 70; speed only: each node written once).
fn grad_from(gcam: &mut Gcam, which: i32, sm: &Mri, threads: usize) {
    let (w, h, d) = (
        gcam.width.max(0) as usize,
        gcam.height.max(0) as usize,
        gcam.depth.max(0) as usize,
    );
    let col = h * d;
    if col == 0 || w == 0 {
        return;
    }
    let per = w.div_ceil(threads.clamp(1, w));
    let read = |x0: usize, part: &mut [crate::gcam::GcamNode]| {
        for (dx, colm) in part.chunks_mut(col).enumerate() {
            let x = x0 + dx;
            for y in 0..h {
                for z in 0..d {
                    let n = &mut colm[y * d + z];
                    if n.invalid == GCAM_POSITION_INVALID {
                        continue;
                    }
                    let v = fget(sm, (z * h + y) * w + x);
                    match which {
                        GCAM_X_GRAD => n.dx = v,
                        GCAM_Y_GRAD => n.dy = v,
                        _ => n.dz = v,
                    }
                }
            }
        }
    };
    let nodes = &mut gcam.nodes[..w * col];
    if per >= w {
        read(0, nodes);
        return;
    }
    let parts: Vec<(usize, &mut [crate::gcam::GcamNode])> =
        nodes.chunks_mut(per * col).enumerate().collect();
    team::run(threads, parts, |(k, part)| read(k * per, part));
}

/// `gcamSmoothGradient(gcam, navgs)`: nothing for `navgs` at most 0. Each gradient field written
/// as a volume of the grid (`GCAMwriteMRI`), convolved with a Gaussian of sigma `sqrt(navgs * 2 /
/// pi)` (`MRIgaussian1d(.., 0)`, `MRIconvolveGaussian`) and read back into the nodes whose
/// position is valid (`gcamReadMRI`). With `Gx`, `Gy`, `Gz` set and `DIAG_SHOW`, `before smoothing
/// <n> times: grad = (..)` and `after smoothing ...` on standard output.
pub fn gcam_smooth_gradient(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    navgs: i32,
) -> Result<(), Fatal> {
    if navgs <= 0 {
        return Ok(());
    }
    let sigma = sse::sqrt64(sse::div64(
        f64::from(sse::mul(navgs as f32, 2.0)),
        std::f64::consts::PI,
    )) as f32;
    let kernel = mri_gaussian1d(g, out, err, sigma, 0)?;
    let show = |g: &Globals, out: &mut dyn Write, gcam: &Gcam, when: &str| {
        if g.gx >= 0 && g.gy >= 0 && g.gz >= 0 && g.gdiag & DIAG_SHOW != 0 {
            let n = gcam.node(g.gx, g.gy, g.gz);
            let _ = writeln!(
                out,
                "{when} smoothing {navgs} times: grad = ({}, {}, {})",
                fmt_f(f64::from(n.dx), 2, 3),
                fmt_f(f64::from(n.dy), 2, 3),
                fmt_f(f64::from(n.dz), 2, 3)
            );
        }
    };
    show(g, out, gcam, "before");
    let diag_write = g.gdiag & DIAG_WRITE != 0 && verbose_on(g);
    for which in [GCAM_X_GRAD, GCAM_Y_GRAD, GCAM_Z_GRAD] {
        // GCAMwriteMRI(gcam, NULL, which): the field into a float volume of the grid
        let mut m = atlas_volume(g, out, err, gcam, 1)?;
        grad_into(gcam, which, &mut m, g.threads);
        if diag_write {
            log::error_exit(
                g,
                err,
                ERROR_BADPARM,
                "gcamSmoothGradient: writing grad<n>_before.mgz is not ported yet (larmorx)",
            )?;
        }
        let sm = match mri_convolve_gaussian(g, out, err, Pair::New(&m), &kernel)? {
            Ret::New(s) => s,
            _ => return Ok(()),
        };
        grad_from(gcam, which, &sm, g.threads);
    }
    show(g, out, gcam, "after");
    Ok(())
}

/// `fix_borders(gcam)`: the gradient of every node on the grid's faces copied from the node one
/// step inside (the `z` faces, then `y`, then `x`).
pub fn fix_borders(gcam: &mut Gcam) {
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    if w < 2 || h < 2 || d < 2 {
        return;
    }
    let copy = |gcam: &mut Gcam, to: (i32, i32, i32), from: (i32, i32, i32)| {
        let f = gcam.node(from.0, from.1, from.2);
        let v = (f.dx, f.dy, f.dz);
        let t = gcam.node_mut(to.0, to.1, to.2);
        (t.dx, t.dy, t.dz) = v;
    };
    for x in 0..w {
        for y in 0..h {
            copy(gcam, (x, y, 0), (x, y, 1));
            copy(gcam, (x, y, d - 1), (x, y, d - 2));
        }
    }
    for x in 0..w {
        for z in 0..d {
            copy(gcam, (x, 0, z), (x, 1, z));
            copy(gcam, (x, h - 1, z), (x, h - 2, z));
        }
    }
    for y in 0..h {
        for z in 0..d {
            copy(gcam, (0, y, z), (1, y, z));
            copy(gcam, (w - 1, y, z), (w - 2, y, z));
        }
    }
}

/// The terms that no option of `mri_ca_register` weighs: each one's weight must be 0
/// (`DZERO`; the expansion and multiscale weights `FZERO`), else the term is not ported.
fn unported_terms(parms: &GcamParms) -> Option<&'static str> {
    [
        ("area intensity", dzero(parms.l_area_intensity)),
        ("binary", dzero(parms.l_binary)),
        ("expansion", fzero(parms.l_expansion)),
        ("distance transform", dzero(parms.l_dtrans)),
        ("multiscale", fzero(parms.l_multiscale)),
        ("elastic", dzero(parms.l_elastic)),
        ("area smoothness", dzero(parms.l_area_smoothness)),
        ("L-smoothness", dzero(parms.l_lsmoothness)),
        ("spring", dzero(parms.l_spring)),
    ]
    .into_iter()
    .find(|(_, zero)| !zero)
    .map(|(name, _)| name)
}

/// `gcamComputeGradient`: the work below with its call counted, as gcamorph.h's `gcamComputeGradient_nCalls` and
/// `gcamComputeGradient_tsec` count it (`mri_ca_register` prints them; relay 68 of track A).
#[allow(clippy::too_many_arguments)]
pub fn gcam_compute_gradient(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    mri_smooth: &Mri,
    parms: &GcamParms,
) -> Result<(), Fatal> {
    let calls_t = std::time::Instant::now();
    gcam_compute_gradient_work(g, out, err, env, gcam, gca, mri, mri_smooth, parms)?;
    g.gcam_calls.add(gcam_call::GRADIENT, calls_t);
    Ok(())
}

/// `gcamComputeGradient(gcam, mri, mri_smooth, parms)`: the gradient cleared, the metric
/// properties, then the terms in FreeSurfer's order (map, label, area intensity, binary,
/// expansion, likelihood, distance transform, log-likelihood, multiscale, distance, elastic, area
/// smoothness, area, smoothness, L-smoothness, spring, Jacobian), the magnitude limit, the
/// smoothing over `navgs` and the faces. The terms no option of `mri_ca_register` weighs (area
/// intensity, binary, expansion, distance transform, multiscale, elastic, area smoothness,
/// L-smoothness, spring) end the program as not ported.
#[allow(clippy::too_many_arguments)]
fn gcam_compute_gradient_work(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    mri_smooth: &Mri,
    parms: &GcamParms,
) -> Result<(), Fatal> {
    // `static int i`: the calls before this one (the counter of gcamorph.h counts each call at
    // its end, as `i++` does)
    let i = g.gcam_calls.get(gcam_call::GRADIENT).0;
    if let Some(name) = unported_terms(parms) {
        log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            &format!("gcamComputeGradient: the {name} term is not ported yet (larmorx)"),
        )?;
    }
    gcam_clear_gradient(gcam);
    gcam_compute_metric_properties(g, out, err, env, gcam)?;
    gcam_map_term(g, out, err, gcam, gca, mri, mri_smooth, parms.l_map)?;
    gcam_label_term(
        g,
        out,
        err,
        gcam,
        gca,
        mri,
        parms.l_label,
        parms.label_dist,
        parms.twm.as_ref(),
    )?;
    gcam_likelihood_term(
        g,
        out,
        err,
        env,
        gcam,
        gca,
        mri,
        parms.l_likelihood,
        parms.sigma,
    )?;
    gcam_log_likelihood_term(
        g,
        out,
        err,
        gcam,
        gca,
        mri,
        mri_smooth,
        parms.l_log_likelihood,
    )?;
    gcam_distance_term(g, out, gcam, parms.l_distance);
    gcam_area_term(g, out, gcam, parms.l_area);
    gcam_smoothness_term(g, out, gcam, parms.l_smoothness);
    gcam_jacobian_term(g, out, err, gcam, parms.l_jacobian, parms.ratio_thresh);
    gcam_limit_gradient_magnitude(g, out, err, gcam, gca, parms, mri)?;
    let snapshots = parms.write_iterations > 0 && g.gdiag & DIAG_WRITE != 0;
    if snapshots && env.get("GCAM_YGRAD").is_some() && parms.l_label > 0.0 {
        write_ygrad(
            g,
            out,
            err,
            env,
            gcam,
            gca,
            mri,
            parms,
            "before",
            "y gradient",
            i,
        )?;
    }
    // the gradients with DIAG_WRITE and DIAG_VERBOSE, and with gcam_write_grad (`-write_grad`)
    // at its first ten calls (always when above 1); the smoothed input as s.mgz at the first
    let grad_files = (g.gdiag & DIAG_WRITE != 0 && verbose_on(g))
        || (g.gcam_write_grad != 0 && i < 10)
        || g.gcam_write_grad > 1;
    if grad_files {
        let prefix = format!("{}_", parms.base_name);
        write_gradient_files(g, out, err, env, gcam, parms, &prefix, "b", i)?;
        if i == 0 {
            let dir = parms.diag.as_ref().and_then(|d| d.dir.clone());
            let mut s = larmorx_freesurfer_mri::copy::mri_copy(g, out, err, mri_smooth, None)?
                .into_new()
                .expect("a copy");
            larmorx_freesurfer_io::mriio::mri_write(
                g,
                out,
                err,
                env,
                dir.as_deref(),
                &mut s,
                "s.mgz",
                None,
                larmorx_freesurfer_mri::mri::MGZ_INTENT_UNKNOWN,
            )?;
        }
    }
    gcam_smooth_gradient(g, out, err, gcam, parms.navgs)?;
    fix_borders(gcam);
    if snapshots && env.get("GCAM_YGRAD_AFTER").is_some() {
        write_ygrad(
            g,
            out,
            err,
            env,
            gcam,
            gca,
            mri,
            parms,
            "after",
            "smoothed y gradient",
            i,
        )?;
    }
    if grad_files {
        let prefix = format!("{}_", parms.base_name);
        write_gradient_files(g, out, err, env, gcam, parms, &prefix, "", i)?;
    }
    Ok(())
}

/// `GCAMcomputeRMS(gcam, mri, parms)`: `sqrt(sse / nodes)`, the node count a `float`
/// ([`gcam_compute_sse`]).
#[allow(clippy::too_many_arguments)]
pub fn gcam_compute_rms(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    parms: &GcamParms,
) -> Result<f64, Fatal> {
    crate::gcam_energy::check_gcam(out, gcam);
    let sse = gcam_compute_sse(g, out, err, env, gcam, gca, mri, parms)?;
    crate::gcam_energy::check_gcam(out, gcam);
    let nvox = (gcam.width * gcam.height * gcam.depth) as f32;
    Ok(sse::sqrt64(sse::div64(sse, f64::from(nvox))))
}
