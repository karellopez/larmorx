// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The sum of squared errors of a surface's deformation (`utils/mrisurf_sseTerms.cpp`'s
//! `MRIScomputeSSE` for a surface, queue item 3.4-07; relay 69 of track D, for `mris_inflate`):
//! [`compute_sse`] with the terms its callers' weights reach (the area and angle errors, the
//! nonlinear area error of `mris_sphere` (relay 72: [`crate::areaterms::nonlinear_area_sse`], with
//! the process's `NEG_AREA_K` from [`SurfGlobals::neg_area_k`]), the distance error, the spring
//! and tangential spring energies), [`distance_error`],
//! [`spring_energy`], [`tangential_spring_energy`].
//!
//! A term whose weight is 0 is 0 (FreeSurfer computes only the weighted ones). The terms no ported
//! caller can weigh (the repulsion, thickness, intensity, curvature, sphere and volume terms) are
//! refused with an error naming them; the correlation terms are [`crate::corr`]'s (relay 78 of
//! track C), the Laplacian's [`crate::lap`]'s, the distances weighed by a smoothness that varies
//! [`crate::vsmooth`]'s and the caller's own error [`crate::external`]'s (relay 79).

use std::io::Write;

use larmorx_core::defects::{FS_1303, FS_1534, FS_1535};
use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADLOOP, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse::{add64, div, div64, mul64, sqrt, sqrt64, sub, sub64};
use larmorx_freesurfer_core::utils::delta_angle;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::facenorm;
use larmorx_freesurfer_surf::metric;
use larmorx_freesurfer_surf::mp::{romp_partials, romp_total};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;

use crate::dxyz::fix_missing;
use crate::parms::IntegrationParms;

/// `UNFOUND_DIST`: an original distance never found.
const UNFOUND_DIST: f32 = 1_000_000.0;
/// `mrisComputeDistanceError`'s `max_errs`.
const MAX_ERRS: i32 = 100;

/// `DZERO(d)`.
fn dzero(d: f64) -> bool {
    d.abs() < 1e-15
}

/// The vertex count as a `usize`.
fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// `SseTerms_DistortedSurfaces`' `area_scale`: 1 for a patch, else `orig_area / total_area` (in
/// `float`).
pub(crate) fn energy_area_scale(mris: &Mris) -> f64 {
    if mris.patch != 0 {
        1.0
    } else {
        f64::from(div(mris.orig_area, mris.total_area))
    }
}

/// The first `n` neighbours of a vertex.
fn nbrs(mris: &Mris, vno: usize, n: i16) -> &[i32] {
    let n = usize::try_from(n).unwrap_or(0);
    if n == 0 {
        return &[];
    }
    &mris
        .topology(vno)
        .v
        .as_deref()
        .expect("VERTEX_TOPOLOGY::v is NULL")[..n]
}

/// `mrisComputeSpringEnergy(mris)`: over the unripped vertices, `area_scale` times the sum of the
/// squares (`float`) of their first `vnum` current distances (in double).
pub fn spring_energy(mris: &Mris) -> f64 {
    let area_scale = energy_area_scale(mris);
    let mut sse = 0.0f64;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let vnum = usize::try_from(mris.topology(vno).vnum).unwrap_or(0);
        let mut v_sse = 0.0f64;
        if vnum > 0 {
            let dist = v.dist.as_deref().expect("VERTEX::dist is NULL");
            for &d in &dist[..vnum] {
                v_sse = add64(v_sse, f64::from(d * d));
            }
        }
        sse = add64(sse, mul64(area_scale, v_sse));
    }
    sse
}

/// `mrisComputeTangentialSpringEnergy(mris)`: over the unripped vertices, `area_scale` times the
/// sum over their 1-hop neighbours (ripped ones too) of the squared length of the offset less its
/// normal component (`float`).
pub fn tangential_spring_energy(mris: &Mris) -> f64 {
    use larmorx_freesurfer_core::sse::{add, mul};
    let area_scale = energy_area_scale(mris);
    let mut sse = 0.0f64;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let mut v_sse = 0.0f64;
        for &m in nbrs(mris, vno, mris.topology(vno).vnum) {
            let vn = mris.vertex(usize::try_from(m).expect("a neighbour outside the surface"));
            let mut d = [sub(vn.x, v.x), sub(vn.y, v.y), sub(vn.z, v.z)];
            let nc = add(add(mul(d[0], v.nx), mul(d[1], v.ny)), mul(d[2], v.nz));
            d = [
                sub(d[0], mul(nc, v.nx)),
                sub(d[1], mul(nc, v.ny)),
                sub(d[2], mul(nc, v.nz)),
            ];
            let dist_sq = add(add(mul(d[0], d[0]), mul(d[1], d[1])), mul(d[2], d[2]));
            v_sse = add64(v_sse, f64::from(dist_sq));
        }
        sse = add64(sse, mul64(area_scale, v_sse));
    }
    sse
}

/// `mrisComputeDistanceError(mris, parms)`. Missing distances are computed only with
/// `FREESURFER_fix_mrisComputeDistanceError` set. The scale: 1 for a patch; `sqrt(orig_area /
/// total_area)` for a parameterized sphere; else `sqrt(orig_area / (total_area - neg_area))` while
/// `neg_area < total_area`, otherwise `sqrt(orig_area / total_area)` (in `float`). Over the
/// unripped vertices and their unripped neighbours (`vtotal`) with a found original distance, the
/// sum of `(scale * dist - dist_orig)^2` (in double), vertex by vertex, as FreeSurfer's
/// reproducible sum (128 fixed ranges of vertices, on the run's threads; the ranges' sums in order). An original distance of 0
/// beyond the surface's allowance (`nvertices * avg_nbrs * 0.001`, 0.01 for a sphere) prints
/// `v[<vno>]->dist_orig[<n>] = <%f>!!!!, count_dist_orig_zeros:<count>` on standard error; past
/// 100 of them the zero distances are listed (`>>> dump of head zeroes`, at most 31) and the
/// program ends (`mrisComputeDistanceError: Too many errors!`, `ERROR_BADLOOP`).
///
/// FS-1303 (rule A): FreeSurfer's list reads each vertex's neighbour and distance at the index
/// of the neighbour that failed, not at its own (beyond a shorter list: memory past it); larmorx
/// lists each vertex's own zero distances; `reproduce` uses FreeSurfer's index, an index past a
/// vertex's list read as no zero distance.
pub fn distance_error(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    if mris.dist_alloced_flags & 1 == 0
        && fix_missing(
            g,
            io,
            "FREESURFER_fix_mrisComputeDistanceError",
            "should have computed distances already",
            1558,
            "mrisComputeDistanceError",
        )?
    {
        metric::compute_vertex_distances(g, io, mris)?;
    }
    if mris.dist_alloced_flags & 2 == 0
        && fix_missing(
            g,
            io,
            "FREESURFER_fix_mrisComputeDistanceError",
            "should have computed dist_origs already",
            1566,
            "mrisComputeDistanceError",
        )?
    {
        metric::compute_original_vertex_distances(g, io, mris)?;
    }
    if mris.dist_alloced_flags & 1 == 0 && reads_freed_dists(mris, |o| o < UNFOUND_DIST) {
        freed_dists(g, io, mris, "mrisComputeDistanceError")?;
    }
    let dist_scale: f64 = if mris.patch != 0 {
        1.0
    } else if mris.status == MrisStatus::PARAMETERIZED_SPHERE {
        f64::from(sqrt(div(mris.orig_area, mris.total_area)))
    } else if mris.neg_area < mris.total_area {
        f64::from(sqrt(div(
            mris.orig_area,
            sub(mris.total_area, mris.neg_area),
        )))
    } else {
        f64::from(sqrt(div(mris.orig_area, mris.total_area)))
    };
    let sphere =
        mris.status == MrisStatus::PARAMETERIZED_SPHERE || mris.status == MrisStatus::SPHERE;
    let per = if sphere { 0.01 } else { 0.001 };
    let acceptable = (f64::from(mris.nvertices as f32 * mris.avg_nbrs) * per) as i32;
    let rip: Vec<i8> = (0..nverts(mris)).map(|v| mris.vertex(v).ripflag).collect();
    // FreeSurfer's reproducible sum (`ROMP_Distributor`): the vertices in up to 128 fixed ranges,
    // each summed from 0 on the run's threads, the ranges' sums added in order to 0; each range
    // also says whether it met an original distance of 0
    let ranges = romp_partials(0, mris.nvertices);
    let plain = |m: &Mris, lo: usize, hi: usize| {
        let mut sum = 0.0f64;
        let mut zero = false;
        for vno in lo..hi {
            if rip[vno] != 0 {
                continue;
            }
            let v = m.vertex(vno);
            let list = nbrs(m, vno, m.topology(vno).vtotal);
            // relay 73 of track D (speed): the lists taken once per vertex, and plain arithmetic
            // first: the same operations in the same order give the same bits unless a NaN
            // arises, and a NaN reaches the vertex's sum (a sum or product with a NaN is a NaN),
            // so only a NaN sum is computed again with SSE's NaN rules
            let orig = v.dist_orig.as_deref();
            let mut dist: Option<&[f32]> = None;
            let mut v_sse = 0.0f64;
            for (n, &vn_vno) in list.iter().enumerate() {
                if rip[usize::try_from(vn_vno).expect("a neighbour outside the surface")] != 0 {
                    continue;
                }
                let dist_orig_n = orig.map_or(0.0f32, |o| o[n]);
                if dist_orig_n >= UNFOUND_DIST {
                    continue;
                }
                zero |= dzero(f64::from(dist_orig_n));
                let d =
                    *dist.get_or_insert_with(|| v.dist.as_deref().expect("VERTEX::dist is NULL"));
                let delta = dist_scale * f64::from(d[n]) - f64::from(dist_orig_n);
                v_sse += delta * delta;
            }
            if v_sse.is_nan() {
                v_sse = 0.0;
                let d = v.dist.as_deref().expect("VERTEX::dist is NULL");
                for (n, &vn_vno) in list.iter().enumerate() {
                    if rip[usize::try_from(vn_vno).expect("a neighbour outside the surface")] != 0 {
                        continue;
                    }
                    let dist_orig_n = orig.map_or(0.0f32, |o| o[n]);
                    if dist_orig_n >= UNFOUND_DIST {
                        continue;
                    }
                    let delta = sub64(mul64(dist_scale, f64::from(d[n])), f64::from(dist_orig_n));
                    v_sse = add64(v_sse, mul64(delta, delta));
                }
            }
            sum = add64(sum, v_sse);
        }
        (sum, zero)
    };
    let threads = g.threads.max(1);
    // (relay 79 of track C: with a smoothness that varies each vertex's distances are weighed)
    let parts = if parms.vsmoothness.is_some() {
        crate::vsmooth::weighted_distances(
            mris,
            parms,
            &rip,
            dist_scale,
            UNFOUND_DIST,
            &ranges,
            threads,
        )
    } else {
        par::map_ranges(threads, &ranges, &*mris, plain)
    };
    if parts.iter().any(|p| p.1) {
        // the zero distances' messages, in vertex order (FreeSurfer's one-thread order; its
        // threads share the count and print in any order)
        let mut zeros = 0i32;
        let mut err_cnt = 0i32;
        for vno in 0..nverts(mris) {
            if rip[vno] != 0 {
                continue;
            }
            let v = mris.vertex(vno);
            for (n, &vn_vno) in nbrs(mris, vno, mris.topology(vno).vtotal)
                .iter()
                .enumerate()
            {
                if rip[usize::try_from(vn_vno).expect("a neighbour outside the surface")] != 0 {
                    continue;
                }
                let dist_orig_n = v.dist_orig.as_deref().map_or(0.0f32, |o| o[n]);
                if dist_orig_n >= UNFOUND_DIST || !dzero(f64::from(dist_orig_n)) {
                    continue;
                }
                let over = zeros > acceptable;
                zeros += 1;
                if over {
                    let _ = writeln!(
                        io.err,
                        "v[{vno}]->dist_orig[{n}] = {:.6}!!!!, count_dist_orig_zeros:{zeros}",
                        f64::from(dist_orig_n)
                    );
                    let _ = io.err.flush();
                    err_cnt += 1;
                    if err_cnt > MAX_ERRS {
                        dump_zeros(g, io, mris, &rip, n)?;
                        log::error_exit(
                            g,
                            io.err,
                            ERROR_BADLOOP,
                            "mrisComputeDistanceError: Too many errors!\n",
                        )?;
                    }
                }
            }
        }
    }
    let sums: Vec<f64> = parts.iter().map(|p| p.0).collect();
    let sse_dist = romp_total(0.0, &sums);
    Ok(sse_dist)
}

/// The list of zero original distances before `mrisComputeDistanceError` ends the program: each
/// unripped vertex's zero distances to unripped neighbours, `v[<vno>]->dist_orig[<i>] = <%f>!!!!,
/// count_dist_orig_zeros:<k>`, ending after the 31st. FS-1303: FreeSurfer reads every vertex at
/// the failing neighbour's index `n_fail` instead of `i` (`reproduce`).
fn dump_zeros(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    rip: &[i8],
    n_fail: usize,
) -> Result<(), Fatal> {
    let _ = writeln!(io.err, ">>> dump of head zeroes ");
    let reproduce = g.notices.reproduce();
    g.notices.add(
        &FS_1303,
        "mrisComputeDistanceError: the list of zero original distances before 'Too many errors!' reads every vertex at the failing neighbour's index in FreeSurfer; larmorx lists each vertex's own".to_owned(),
    );
    let mut count = 0;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let vt = mris.topology(vno);
        let total = usize::try_from(vt.vtotal).unwrap_or(0);
        let all = vt.v.as_deref().unwrap_or(&[]);
        for i in 0..total {
            let k = if reproduce { n_fail } else { i };
            // an index past the vertex's list (FreeSurfer: memory past it) reads as no zero
            let (Some(&vn), Some(o)) = (
                all.get(k),
                v.dist_orig
                    .as_deref()
                    .map_or(Some(0.0), |o| o.get(k).copied()),
            ) else {
                continue;
            };
            if rip
                .get(usize::try_from(vn).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(0)
                != 0
            {
                continue;
            }
            if !dzero(f64::from(o)) {
                continue;
            }
            count += 1;
            let _ = writeln!(
                io.err,
                "v[{vno}]->dist_orig[{i}] = {:.6}!!!!, count_dist_orig_zeros:{count}",
                f64::from(o)
            );
            if count > 30 {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// The SSE's area and angle sums over the unripped faces (only when `l_angle`, `l_area` or
/// `l_parea` is not 0): `delta = area_scale * area - orig_area` (in double) squared into the area
/// sum, and into the negative-area sum for a face of negative area; each angle's
/// `deltaAngle(angle, orig_angle)` squared (0 for a non-negative angle) into the angle sum. A sum
/// that is not finite ends the program (`sse not finite at face <fno>!`, `ERROR_BADPARM`).
fn area_angle_sums(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    area_scale: f64,
) -> Result<(f64, f64, f64), Fatal> {
    let (mut angle, mut neg, mut area) = (0.0f64, 0.0f64, 0.0f64);
    let nf = usize::try_from(mris.nfaces).unwrap_or(0);
    for fno in 0..nf {
        if mris.face(fno).ripflag != 0 {
            continue;
        }
        let orig_area = facenorm::get_face_norm(mris, fno).orig_area;
        let face = mris.face(fno);
        let delta = sub64(
            mul64(area_scale, f64::from(face.area)),
            f64::from(orig_area),
        );
        if face.area < 0.0 {
            neg = add64(neg, mul64(delta, delta));
        }
        area = add64(area, mul64(delta, delta));
        for ano in 0..3 {
            let a = face.angle[ano];
            let mut d = f64::from(delta_angle(a, face.orig_angle[ano]));
            if a >= 0.0 {
                d = 0.0;
            }
            angle = add64(angle, mul64(d, d));
        }
        if !area.is_finite() || !angle.is_finite() {
            log::error_exit(
                g,
                io.err,
                ERROR_BADPARM,
                &format!("sse not finite at face {fno}!\n"),
            )?;
        }
    }
    Ok((angle, neg, area))
}

/// `CURV_SCALE`: the curvature weight's scale in the SSE.
const CURV_SCALE: f64 = 1000.0;

/// `mrisComputeSphereError(mris, l_sphere, r0)`: 0 when `l_sphere` is 0; otherwise, over the
/// unripped vertices in vertex order, the squared difference between `r0` and the vertex's distance
/// from the middle of the surface's bounding box (`(lo + hi) / 2` in `float`; the distance in
/// double), summed in double (not weighted: the SSE weighs it). FreeSurfer's loop is serial
/// (`experimental`); the port computes the squares in blocks on the run's threads and sums them on
/// one in vertex order.
pub fn sphere_error(mris: &Mris, l_sphere: f64, r0: f64, threads: usize) -> f64 {
    if fzero(l_sphere) {
        return 0.0;
    }
    let half = |lo: f32, hi: f32| {
        f64::from(larmorx_freesurfer_core::sse::div(
            larmorx_freesurfer_core::sse::add(lo, hi),
            2.0,
        ))
    };
    let x0 = half(mris.xlo, mris.xhi);
    let y0 = half(mris.ylo, mris.yhi);
    let z0 = half(mris.zlo, mris.zhi);
    let term = |vno: usize| -> Option<f64> {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            return None;
        }
        let x = sub64(f64::from(v.x), x0);
        let y = sub64(f64::from(v.y), y0);
        let z = sub64(f64::from(v.z), z0);
        let r = sqrt64(add64(add64(mul64(x, x), mul64(y, y)), mul64(z, z)));
        let del = sub64(r0, r);
        Some(mul64(del, del))
    };
    const B: usize = 1024;
    let n = nverts(mris);
    let mut sse = 0.0f64;
    let block = |b: usize| -> Vec<f64> { (b * B..n.min((b + 1) * B)).filter_map(term).collect() };
    par::map_blocks_ordered(threads, n.div_ceil(B), block, |ts| {
        for t in ts {
            sse = add64(sse, t);
        }
    });
    sse
}

/// `MRIScomputeSSE(mris, parms)`: the weighted sum of the error terms in FreeSurfer's order. With
/// `FREESURFER_logSSE` set at its first call, every call prints `logSSE:<count> `, the distance
/// state of vertex 0 when `l_dist` is set, each non-zero weighted term (`new <name> : <%f> `) and
/// `new sum = <%f> ` on standard output.
pub fn compute_sse(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    // relay 79 of track C (speed): the error known since the surface moved, or computed from the
    // integration's compact copy, the same bits
    if let Some(mut mesh) = parms.mesh.take() {
        if mesh.known.is_none() {
            mesh.known = mesh.sse_here(g, sg, io, mris, parms)?;
        }
        let known = mesh.known;
        parms.mesh = Some(mesh);
        if let Some(sse) = known {
            parms.log_sse_count += 1;
            return Ok(sse);
        }
    }
    for (name, w) in [
        ("l_repulse", parms.l_repulse),
        ("l_repulse_ratio", parms.l_repulse_ratio),
        ("l_tsmooth", parms.l_tsmooth),
        ("l_thick_min", parms.l_thick_min),
        ("l_thick_parallel", parms.l_thick_parallel),
        ("l_thick_normal", parms.l_thick_normal),
        ("l_thick_spring", parms.l_thick_spring),
        ("l_nlspring", parms.l_nlspring),
        ("l_intensity", parms.l_intensity),
        ("l_location", parms.l_location),
        ("l_targetpointset", parms.l_targetpointset),
        ("l_dura", parms.l_dura),
        ("l_histo", parms.l_histo),
        ("l_grad", parms.l_grad),
        ("l_shrinkwrap", parms.l_shrinkwrap),
        ("l_expandwrap", parms.l_expandwrap),
    ] {
        if !fzero(f64::from(w)) {
            let msg = format!("MRIScomputeSSE: the {name} term is not ported yet (larmorx)");
            log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        }
    }
    let area_scale = if mris.patch != 0 || mris.noscale != 0 {
        1.0
    } else {
        f64::from(div(mris.orig_area, mris.total_area))
    };
    let (mut neg_area, mut area) = (0.0, 0.0);
    if !fzero(f64::from(parms.l_angle))
        || !fzero(f64::from(parms.l_area))
        || !fzero(f64::from(parms.l_parea))
    {
        let (_, n, a) = area_angle_sums(g, io, mris, area_scale)?;
        (neg_area, area) = (n, a);
    }
    let sse_nl_area = if fzero(f64::from(parms.l_nlarea)) {
        0.0
    } else {
        crate::areaterms::nonlinear_area_sse(
            mris,
            energy_area_scale(mris),
            sg.neg_area_k,
            g.threads,
            &g.libm_original(),
        )
    };
    let sse_nl_dist = if dzero(f64::from(parms.l_nldist)) {
        0.0
    } else {
        // FS-1535: FreeSurfer's routine returns the tangential spring energy
        g.notices.add(
            &FS_1535,
            "the nonlinear distance error: FreeSurfer counts the tangential spring energy",
        );
        if g.notices.reproduce() {
            tangential_spring_energy(mris)
        } else {
            nonlinear_distance_sse(g, io, mris)?
        }
    };
    let sse_dist = if dzero(f64::from(parms.l_dist)) {
        0.0
    } else {
        distance_error(g, io, mris, parms)?
    };
    let sse_spring = if dzero(f64::from(parms.l_spring)) {
        0.0
    } else {
        spring_energy(mris)
    };
    let sse_lap = if dzero(f64::from(parms.l_lap)) {
        0.0
    } else {
        crate::lap::laplacian_energy(mris, energy_area_scale(mris), g.threads)
    };
    let sse_tspring = if dzero(f64::from(parms.l_tspring)) {
        0.0
    } else {
        tangential_spring_energy(mris)
    };
    let sse_curv = if dzero(f64::from(parms.l_curv)) {
        0.0
    } else {
        crate::curv::quadratic_curvature_sse(g, io, mris, f64::from(parms.l_curv))?
    };
    let sse_sphere = if dzero(f64::from(parms.l_sphere)) {
        0.0
    } else {
        sphere_error(
            mris,
            f64::from(parms.l_sphere),
            f64::from(parms.a),
            g.threads,
        )
    };
    // `l_curv_scaled`: the curvature weight times CURV_SCALE (1000), in double
    let l_curv_scaled = mul64(f64::from(parms.l_curv), CURV_SCALE);
    // the weighted terms in SSE_TERMS' order (the others are 0)
    let [sse_corr, sse_fields] = crate::corr::weighted_errors(g, io, mris, parms)?;
    let sse_init = crate::external::external_sse(g, io, mris, parms)?;
    let terms: [(&str, f64); 13] = [
        ("sse_init", sse_init),
        ("sse_area", mul64(f64::from(parms.l_parea), area)),
        ("sse_neg_area", mul64(f64::from(parms.l_area), neg_area)),
        ("sse_nl_area", mul64(f64::from(parms.l_nlarea), sse_nl_area)),
        ("sse_nl_dist", mul64(f64::from(parms.l_nldist), sse_nl_dist)),
        ("sse_dist", mul64(f64::from(parms.l_dist), sse_dist)),
        ("sse_spring", mul64(f64::from(parms.l_spring), sse_spring)),
        ("sse_lap", mul64(f64::from(parms.l_lap), sse_lap)),
        (
            "sse_tspring",
            mul64(f64::from(parms.l_tspring), sse_tspring),
        ),
        ("sse_curv", mul64(l_curv_scaled, sse_curv)),
        ("sse_corr", sse_corr),
        ("sse_sphere", mul64(f64::from(parms.l_sphere), sse_sphere)),
        ("sse_vectorCorrelationError", sse_fields),
    ];
    let mut sse = 0.0f64;
    for &(_, t) in &terms {
        sse = add64(sse, t);
    }
    if parms.log_sse_count == 0 {
        parms.log_sse = io.env.get("FREESURFER_logSSE").is_some();
    }
    parms.log_sse_count += 1;
    if parms.log_sse {
        log_sse(io.out, mris, parms, &terms, sse);
    }
    Ok(sse)
}

/// The lines `FREESURFER_logSSE` prints for one call.
pub(crate) fn log_sse(
    out: &mut dyn Write,
    mris: &Mris,
    parms: &IntegrationParms,
    terms: &[(&str, f64)],
    sse: f64,
) {
    let ff = |x: f64| format_double("%f", x).unwrap_or_default();
    let elt = |name: &str, x: f32| format!(" {name}:{}\n", ff(f64::from(x)));
    let mut s = format!("logSSE:{} \n", parms.log_sse_count);
    if parms.l_dist != 0.0 {
        let avail = mris.dist_alloced_flags & 1 != 0;
        s.push_str(&elt("dist_avail", if avail { 1.0 } else { 0.0 }));
        if avail {
            let v = mris.vertex(0);
            let total = usize::try_from(mris.topology(0).vtotal).unwrap_or(0);
            for n in 0..total {
                let d = v.dist.as_deref().map_or(0.0, |d| d[n]);
                let o = v.dist_orig.as_deref().map_or(0.0, |o| o[n]);
                s.push_str(&elt("dist_n", d));
                s.push_str(&elt("dist_orig_n", o));
            }
        }
        s.push_str(&elt("mris->patch", mris.patch as f32));
        s.push_str(&elt("mris->status", mris.status.0 as f32));
        s.push_str(&elt("mris->orig_area", mris.orig_area));
        s.push_str(&elt("mris->total_area", mris.total_area));
        s.push_str(&elt("mris->neg_area", mris.neg_area));
    }
    for &(name, t) in terms {
        if t != 0.0 {
            s.push_str(&format!("new {name} : {} \n", ff(t)));
        }
    }
    s.push_str(&format!("new sum = {} \n", ff(sse)));
    let _ = out.write_all(s.as_bytes());
}

/// `SseTerms_DistortedSurfaces::NonlinearDistanceSSE` (`utils/mrisurf_sseTerms.cpp` 215-237; relay
/// 72 of track D, for `mris_sphere -NLDIST`): the scale 1 for a patch, else `sqrtf(orig_area /
/// total_area)` for a parameterized sphere, `sqrtf(orig_area / (total_area - neg_area))` while
/// `neg_area < total_area`, else `sqrtf(orig_area / total_area)` (widened); over the unripped
/// vertices and each of their first `vtotal` neighbours whose original distance is not FZERO,
/// `log(1 + exp(scale dist / dist_orig))` (double; glibc's `exp` and `log`) summed per vertex, the
/// vertices' sums summed in order.
pub fn nonlinear_distance_sse(g: &mut Globals, io: &mut Io, mris: &mut Mris) -> Result<f64, Fatal> {
    if mris.dist_alloced_flags & 1 == 0 && reads_freed_dists(mris, |o| !fzero(f64::from(o))) {
        freed_dists(g, io, mris, "mrisComputeNonlinearDistanceSSE")?;
    }
    let scale = f64::from(if mris.patch != 0 {
        1.0
    } else if mris.status == MrisStatus::PARAMETERIZED_SPHERE {
        sqrt(div(mris.orig_area, mris.total_area))
    } else if mris.neg_area < mris.total_area {
        sqrt(div(mris.orig_area, sub(mris.total_area, mris.neg_area)))
    } else {
        sqrt(div(mris.orig_area, mris.total_area))
    });
    let libm = g.libm_original();
    let mut sse = 0.0f64;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let total = usize::try_from(mris.topology(vno).vtotal).unwrap_or(0);
        let mut v_sse = 0.0f64;
        for n in 0..total {
            let o = v.dist_orig.as_deref().map_or(0.0, |o| o[n]);
            if fzero(f64::from(o)) {
                continue;
            }
            let d = v.dist.as_deref().map_or(0.0, |d| d[n]);
            let ratio = div64(mul64(scale, f64::from(d)), f64::from(o));
            let delta = libm.log(add64(1.0, libm.exp(ratio)));
            v_sse = add64(v_sse, delta);
        }
        sse = add64(sse, v_sse);
    }
    Ok(sse)
}

/// Whether an error loop would read a freed current distance: an unripped vertex with an unripped
/// neighbour among its first `vtotal` whose original distance passes `read` (the loop reads the
/// current distance only then).
fn reads_freed_dists(mris: &Mris, read: impl Fn(f32) -> bool) -> bool {
    (0..nverts(mris)).any(|vno| {
        let v = mris.vertex(vno);
        v.ripflag == 0
            && v.dist.is_none()
            && nbrs(mris, vno, mris.topology(vno).vtotal)
                .iter()
                .enumerate()
                .any(|(n, &j)| {
                    let j = usize::try_from(j).expect("a neighbour outside the surface");
                    mris.vertex(j).ripflag == 0
                        && read(v.dist_orig.as_deref().map_or(0.0, |o| o[n]))
                })
    })
}

/// FS-1534: an error loop about to read the freed current distances (FreeSurfer reads through the
/// null pointer: a crash). `reproduce`: exit status 139; by default the distances computed first,
/// as `FREESURFER_fix_mrisComputeDistanceError` would, with a notice.
fn freed_dists(g: &mut Globals, io: &mut Io, mris: &mut Mris, function: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1534,
        format!(
            "{function}: the current distances are freed: FreeSurfer reads through a null pointer"
        ),
    );
    if g.notices.reproduce() {
        return Err(Fatal::Exit(139));
    }
    metric::compute_vertex_distances(g, io, mris)?;
    Ok(())
}
