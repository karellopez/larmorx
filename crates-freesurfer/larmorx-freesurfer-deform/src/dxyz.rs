// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The gradient terms of a surface's deformation that `mris_inflate` reaches
//! (`utils/mrisurf_compute_dxyz.cpp`, queue item 3.4-05, and `utils/mrisurf_deform.cpp`'s
//! `mrisTearStressedRegions`, item 3.4-06; relay 69 of track D): [`distance_term`] (on the run's
//! threads, as FreeSurfer's OpenMP loop), [`normalized_spring_term`], [`spring_term`],
//! [`normal_spring_term`], [`tangential_spring_term`], [`tear_stressed_regions`].
//!
//! Each term adds to the vertices' gradient `dx, dy, dz`. Every operation keeps the C
//! expression's type (`float` or `double`) and order, with SSE's NaN rules
//! (`larmorx_freesurfer_core::sse`).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1308, FS_1309};
use larmorx_freesurfer_core::cstd::{atoi, fmt_f};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sqrt, sqrt64, sub, sub64};
use larmorx_freesurfer_core::utils::{LogicProblemResponse, cope_with_logic_problem2};
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::cols::{PosRip, Ring};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::TMP_VERTICES;
use larmorx_freesurfer_surf::{metric, par, positions, topology, toprest};

use crate::far;
use crate::parms::IntegrationParms;

/// `%2.2f`, `%2.3f` of a value.
fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

/// The vertex count as a `usize`.
fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// The first `n` entries of a vertex's neighbour list (`vt->v`), `n` its `vnum` or `vtotal`.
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

/// The METRIC_SCALE distance scale of the distance term: 1 for a patch; `sqrt(orig_area /
/// total_area)` for a sphere or a parameterized sphere; otherwise `sqrt(orig_area / (total_area -
/// neg_area))` while `neg_area < total_area`, else `sqrt(orig_area / total_area)` (all in
/// `float`).
fn distance_term_scale(mris: &Mris) -> f32 {
    if mris.patch != 0 {
        1.0
    } else if mris.status == MrisStatus::PARAMETERIZED_SPHERE || mris.status == MrisStatus::SPHERE {
        sqrt(div(mris.orig_area, mris.total_area))
    } else if mris.neg_area < mris.total_area {
        sqrt(div(mris.orig_area, sub(mris.total_area, mris.neg_area)))
    } else {
        sqrt(div(mris.orig_area, mris.total_area))
    }
}

/// The METRIC_SCALE scale of the spring terms: 1 for a patch, else `sqrt(orig_area /
/// total_area)` (in `float`).
pub(crate) fn spring_scale(mris: &Mris) -> f32 {
    if mris.patch != 0 {
        1.0
    } else {
        sqrt(div(mris.orig_area, mris.total_area))
    }
}

/// One vertex's distance term: its delta and the diagnostic lines of its neighbour loop.
struct DistValue {
    delta: [f32; 3],
    lines: Vec<String>,
}

/// The `copeWithLogicProblem` the distance functions call when their distances are missing
/// (`FREESURFER_fix_<function>`): `true` to compute them (`fix`).
pub(crate) fn fix_missing(
    g: &mut Globals,
    io: &mut Io,
    var: &str,
    msg: &str,
    line: i32,
    function: &str,
) -> Result<bool, Fatal> {
    let file = format!(
        "{}/utils/{}",
        larmorx_freesurfer_core::diag::BUILD_ROOT,
        if function == "mrisComputeDistanceTerm" {
            "mrisurf_compute_dxyz.cpp"
        } else {
            "mrisurf_sseTerms.cpp"
        }
    );
    let (r, _) = cope_with_logic_problem2(
        g,
        io.env,
        io.out,
        io.err,
        Some(var),
        msg,
        &file,
        line,
        function,
    )?;
    Ok(r == LogicProblemResponse::Fix)
}

/// `mrisComputeDistanceTerm(mris, parms)`. Missing current or original distances are computed
/// only when `FREESURFER_fix_mrisComputeDistanceTerm` is set (`copeWithLogicProblem`); the
/// nonlinear distance term would come first (its weight is 0 in every ported caller). Nothing
/// when `l_dist` is 0. Each unripped vertex with neighbours (`vtotal`, its whole neighbourhood),
/// on the run's threads (FreeSurfer's OpenMP loop: each vertex reads positions no iteration
/// writes, so the result is the one thread's): for each unripped neighbour at a nonzero offset,
/// the unit offset times `dist - dist_orig / scale` summed; the sum times `1 / avg_nbrs`, its
/// normal component taken out; `l_dist` times it added to the gradient (all in `float`). With the
/// environment's `VDIAG1` and `VDIAG2` a pair of neighbours prints its values; the vertex
/// `Gdiag_no` prints its term and writes `v<vno>_dist_<call %04d>.log` (its neighbours' original
/// and current distances) in the current folder.
pub fn distance_term(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<i32, Fatal> {
    let _ = sg;
    // (relay 79 of track C: FreeSurfer's step before this term; nothing without `vsmoothness`)
    crate::vsmooth::coefficients(g, mris, parms);
    if mris.dist_alloced_flags & 1 == 0
        && fix_missing(
            g,
            io,
            "FREESURFER_fix_mrisComputeDistanceTerm",
            "should have computed distances already",
            2522,
            "mrisComputeDistanceTerm",
        )?
    {
        metric::compute_vertex_distances(g, io, mris)?;
    }
    if mris.dist_alloced_flags & 2 == 0
        && fix_missing(
            g,
            io,
            "FREESURFER_fix_mrisComputeDistanceTerm",
            "should have computed dist_origs already",
            2530,
            "mrisComputeDistanceTerm",
        )?
    {
        metric::compute_original_vertex_distances(g, io, mris)?;
    }
    let diag_vno1 = io
        .env
        .get("VDIAG1")
        .map_or(-1, |s| atoi(s.as_encoded_bytes()));
    let diag_vno2 = io
        .env
        .get("VDIAG2")
        .map_or(-1, |s| atoi(s.as_encoded_bytes()));
    if !fzero(f64::from(parms.l_nldist)) {
        nonlinear_distance_term(g, io.out, mris, parms);
    }
    let l_dist = parms.l_dist;
    if f64::from(l_dist).abs() < 1e-15 {
        return Ok(NO_ERROR);
    }
    let norm = div(1.0, mris.avg_nbrs);
    let scale = distance_term_scale(mris);
    let gdiag_no = g.gdiag_no;
    let show = g.gdiag & larmorx_freesurfer_core::diag::DIAG_SHOW != 0;
    let threads = g.threads.max(1);
    let n = nverts(mris);
    // the neighbours' positions and flags from columns (speed, relay 69): no step of the loop
    // moves a vertex or changes a flag
    let pr = PosRip::of_threads(mris, threads);
    // relay 82 of track D (speed): without a ripped vertex, the many neighbours of a vertex several
    // at a time; a NaN among the sums (then only) by the loop below, with SSE's rules
    let whole = pr.rip.iter().all(|&r| r == 0);
    let value = |m: &Mris, vno: usize| -> Option<DistValue> {
        let vt = m.topology(vno);
        let v = m.vertex(vno);
        if v.ripflag != 0 || vt.vtotal <= 0 {
            return None;
        }
        let (vx, vy, vz) = (v.x, v.y, v.z);
        let pair = vno as i32 == diag_vno1 || vno as i32 == diag_vno2;
        let mut lines = Vec::new();
        let mut d = [0.0f32; 3];
        let dist = v.dist.as_deref().expect("VERTEX::dist is NULL");
        let dist_orig = v.dist_orig.as_deref();
        let mut list = nbrs(m, vno, vt.vtotal);
        if whole
            && !pair
            && list.len() >= far::MANY
            && let Some(orig) = dist_orig
        {
            let s = far::pull_list(&pr.pos, [vx, vy, vz], list, (orig, dist), scale);
            if !s.iter().any(|x| x.is_nan()) {
                d = s;
                list = &[];
            }
        }
        for (k, &vn_no) in list.iter().enumerate() {
            let j = usize::try_from(vn_no).expect("a neighbour outside the surface");
            if pr.rip[j] != 0 {
                continue;
            }
            let p = pr.pos[j];
            let dist_orig_n = dist_orig.map_or(0.0, |o| o[k]);
            let d0 = div(dist_orig_n, scale);
            let dt = dist[k];
            let delta = sub(dt, d0);
            let mut y = [sub(p[0], vx), sub(p[1], vy), sub(p[2], vz)];
            let len_sq = add(add(mul(y[0], y[0]), mul(y[1], y[1])), mul(y[2], y[2]));
            if f64::from(len_sq).abs() < 1e-15 {
                continue;
            }
            // V3_NORMALIZE: `len = sqrt(...)` in float, 1 when FZERO, else 1 / len
            let len = sqrt(len_sq);
            let s = if fzero(f64::from(len)) {
                1.0
            } else {
                div(1.0, len)
            };
            y = [mul(y[0], s), mul(y[1], s), mul(y[2], s)];
            y = [mul(y[0], delta), mul(y[1], delta), mul(y[2], delta)];
            d = [add(y[0], d[0]), add(y[1], d[1]), add(y[2], d[2])];
            if pair
                && ((vno as i32 == diag_vno1 && vn_no == diag_vno2)
                    || (vno as i32 == diag_vno2 && vn_no == diag_vno1))
            {
                lines.push(format!(
                    "nbr {k} ({vn_no:06}) @ ({}, {}, {}), d0 {}, dt {}, delta {}\n\ty={}, {}, {})",
                    f(f64::from(p[0]), 2),
                    f(f64::from(p[1]), 2),
                    f(f64::from(p[2]), 2),
                    f(f64::from(d0), 2),
                    f(f64::from(dt), 2),
                    f(f64::from(delta), 3),
                    f(f64::from(y[0]), 3),
                    f(f64::from(y[1]), 3),
                    f(f64::from(y[2]), 3)
                ));
            }
        }
        d = [mul(d[0], norm), mul(d[1], norm), mul(d[2], norm)];
        let diag = vno as i32 == gdiag_no || vno as i32 == diag_vno1;
        if diag && show {
            lines.push(format!(
                "total delta=({}, {}, {})",
                f(f64::from(d[0]), 3),
                f(f64::from(d[1]), 3),
                f(f64::from(d[2]), 3)
            ));
        }
        // take out the normal component: `nc = n . delta`, `n * -nc` added
        let nc = add(add(mul(v.nx, d[0]), mul(v.ny, d[1])), mul(v.nz, d[2]));
        let neg = -nc;
        let nn = [mul(v.nx, neg), mul(v.ny, neg), mul(v.nz, neg)];
        d = [add(d[0], nn[0]), add(d[1], nn[1]), add(d[2], nn[2])];
        Some(DistValue { delta: d, lines })
    };
    let mut out_lines: Vec<String> = Vec::new();
    let mut log_vno: Option<usize> = None;
    par::map_store(threads, n, mris, value, |m, vno, t| {
        let Some(t) = t else { return };
        out_lines.extend(t.lines);
        let v = m.vertex_mut(vno);
        v.dx = add(v.dx, mul(l_dist, t.delta[0]));
        v.dy = add(v.dy, mul(l_dist, t.delta[1]));
        v.dz = add(v.dz, mul(l_dist, t.delta[2]));
        if vno as i32 == gdiag_no || vno as i32 == diag_vno1 {
            out_lines.push(format!(
                "v {vno}, distance term: ({}, {}, {})",
                f(f64::from(v.dx), 3),
                f(f64::from(v.dy), 3),
                f(f64::from(v.dz), 3)
            ));
        }
        if vno as i32 == gdiag_no {
            log_vno = Some(vno);
        }
    });
    for l in &out_lines {
        let _ = writeln!(io.out, "{l}");
    }
    if let Some(vno) = log_vno {
        write_distance_log(g, dir, mris, parms, vno, scale)?;
    }
    Ok(NO_ERROR)
}

/// The vertex `Gdiag_no`'s log of a distance-term call: `v<vno>_dist_<call %04d>.log`, one line
/// per neighbour `<i %03d>: <vno %05d>, <dist_orig %f>   <dist %f>   <dist - dist_orig / scale
/// %f>` (FreeSurfer's static call count, from 0). FS-1309: FreeSurfer writes without checking that
/// the file was created and crashes where it was not; larmorx writes nothing then (`reproduce`:
/// the crash's status 139).
fn write_distance_log(
    g: &mut Globals,
    dir: Option<&Path>,
    mris: &Mris,
    parms: &mut IntegrationParms,
    vno: usize,
    scale: f32,
) -> Result<(), Fatal> {
    let name = format!("v{vno}_dist_{:04}.log", parms.dist_log_iter);
    parms.dist_log_iter += 1;
    let v = mris.vertex(vno);
    let vt = mris.topology(vno);
    let mut s = String::new();
    let dist = v.dist.as_deref().expect("VERTEX::dist is NULL");
    for (i, &n) in nbrs(mris, vno, vt.vtotal).iter().enumerate() {
        let o = v.dist_orig.as_deref().map_or(0.0f32, |o| o[i]);
        let e = sub(dist[i], div(o, scale));
        s.push_str(&format!(
            "{i:03}: {n:05}, {:.6}   {:.6}   {:.6}\n",
            f64::from(o),
            f64::from(dist[i]),
            f64::from(e)
        ));
    }
    let path = match dir {
        Some(d) => d.join(&name),
        None => Path::new(&name).to_path_buf(),
    };
    if std::fs::write(path, s).is_err() {
        g.notices.add(
            &FS_1309,
            format!("{name} cannot be created: nothing written (FreeSurfer writes through the missing file and crashes)"),
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(139));
        }
    }
    Ok(())
}

/// `mrisComputeNormalizedSpringTerm(mris, l_spring)`: nothing when `l_spring` is 0. Each unripped
/// vertex with unripped 1-hop neighbours (in vertex order): the mean offset to them (`float`)
/// times the scale (1 for a patch, else `sqrt(orig_area / total_area)`); `l_spring` times its
/// normal component summed in double, `l_spring` times it added to the gradient (in double,
/// stored as `float`); the vertex `Gdiag_no` prints `v <vno> spring norm term: (<x>, <y>, <z>)`.
/// Then the mean normal component over the unripped vertices (`MRISvalidVertices`, in `float`)
/// times each vertex's normal is taken from its gradient.
pub fn normalized_spring_term(
    g: &Globals,
    out: &mut dyn Write,
    mris: &mut Mris,
    l_spring: f64,
) -> i32 {
    if fzero(l_spring) {
        return NO_ERROR;
    }
    let pr = PosRip::of(mris);
    normalized_spring_term_with(g, out, mris, l_spring, &pr, None)
}

/// [`normalized_spring_term`] with the positions' and rip flags' columns of the surface as it is
/// now (`pr`) and, when given, its 1-hop lists in one array (`ring`, [`Ring::of`]): the same
/// values (relay 73 of track D: one set of columns for several terms of a step).
pub fn normalized_spring_term_with(
    g: &Globals,
    out: &mut dyn Write,
    mris: &mut Mris,
    l_spring: f64,
    pr: &PosRip,
    ring: Option<&Ring>,
) -> i32 {
    if fzero(l_spring) {
        return NO_ERROR;
    }
    let dist_scale = spring_scale(mris);
    let num = f64::from(topology::valid_vertices(mris));
    let n = nverts(mris);
    if n == 0 {
        // `dot_avg` 0/num, nothing to change
        return NO_ERROR;
    }
    let ring = ring.filter(|r| r.off.len() == n + 1);
    // relay 70 of track D (speed): each part of the vertices on its own thread, its vertices'
    // terms added to their own gradients; the dot products' terms come back in vertex order and
    // are summed here as FreeSurfer's loop sums them, so the result is the one thread's at any
    // count (FreeSurfer runs this loop on one thread)
    let ps = par::parts(g.threads, n);
    let gdiag_no = g.gdiag_no;
    let Mris {
        vertices,
        vertices_topology,
        ..
    } = &mut *mris;
    let tops = &vertices_topology
        .as_deref()
        .expect("MRIS::vertices_topology is NULL")[..n];
    let verts = &mut vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
    let parts = par::run_parts(&ps, par::cut(verts, &ps), |lo, hi, vs| {
        let mut terms = Vec::with_capacity(hi - lo);
        let mut line = None;
        for (k, v) in vs.iter_mut().enumerate() {
            let vno = lo + k;
            if pr.rip[vno] != 0 {
                continue;
            }
            let c = pr.pos[vno];
            let list: &[i32] = if let Some(r) = ring {
                r.list(vno)
            } else {
                let vnum = usize::try_from(tops[vno].vnum).unwrap_or(0);
                if vnum == 0 {
                    &[]
                } else {
                    &tops[vno].v.as_deref().expect("VERTEX_TOPOLOGY::v is NULL")[..vnum]
                }
            };
            // plain arithmetic first: the same operations in the same order give the same bits
            // unless a NaN arises, and a NaN reaches the sum (a difference or sum with a NaN is
            // a NaN), so only a NaN sum is computed again with SSE's NaN rules
            let mut s = [0.0f32; 3];
            let mut count = 0i32;
            for &m in list {
                let j = usize::try_from(m).expect("a neighbour outside the surface");
                if pr.rip[j] != 0 {
                    continue;
                }
                let p = pr.pos[j];
                s = [
                    s[0] + (p[0] - c[0]),
                    s[1] + (p[1] - c[1]),
                    s[2] + (p[2] - c[2]),
                ];
                count += 1;
            }
            if count == 0 {
                continue;
            }
            for i in 0..3 {
                if s[i].is_nan() {
                    let mut e = 0.0f32;
                    for &m in list {
                        let j = usize::try_from(m).expect("a neighbour outside the surface");
                        if pr.rip[j] == 0 {
                            e = add(e, sub(pr.pos[j][i], c[i]));
                        }
                    }
                    s[i] = e;
                }
            }
            let multiplier = div(dist_scale, count as f32);
            let (sx, sy, sz) = (
                mul(s[0], multiplier),
                mul(s[1], multiplier),
                mul(s[2], multiplier),
            );
            let dot = add(add(mul(v.nx, sx), mul(v.ny, sy)), mul(v.nz, sz));
            terms.push(mul64(l_spring, f64::from(dot)));
            let (px, py, pz) = (
                mul64(l_spring, f64::from(sx)),
                mul64(l_spring, f64::from(sy)),
                mul64(l_spring, f64::from(sz)),
            );
            v.dx = add64(f64::from(v.dx), px) as f32;
            v.dy = add64(f64::from(v.dy), py) as f32;
            v.dz = add64(f64::from(v.dz), pz) as f32;
            if vno as i32 == gdiag_no {
                line = Some(format!(
                    "v {vno} spring norm term: ({}, {}, {})",
                    f(px, 3),
                    f(py, 3),
                    f(pz, 3)
                ));
            }
        }
        (terms, line)
    });
    let mut dot_total = 0.0f64;
    for (terms, line) in parts {
        for t in terms {
            dot_total = add64(dot_total, t);
        }
        // the loop prints nothing else: the vertex's line after it is in the same place
        if let Some(l) = line {
            let _ = writeln!(out, "{l}");
        }
    }
    let dot_avg = div64(dot_total, num) as f32;
    par::run_parts(&ps, par::cut(verts, &ps), |_, _, vs| {
        for v in vs.iter_mut() {
            if v.ripflag != 0 {
                continue;
            }
            v.dx = sub(v.dx, mul(dot_avg, v.nx));
            v.dy = sub(v.dy, mul(dot_avg, v.ny));
            v.dz = sub(v.dz, mul(dot_avg, v.nz));
        }
    });
    NO_ERROR
}

/// The sum of a vertex's offsets to its unripped 1-hop neighbours (`float`, neighbour by
/// neighbour) and their count.
fn nbr_offsets(mris: &Mris, pr: &PosRip, vno: usize) -> ([f32; 3], i32) {
    let [x, y, z] = pr.pos[vno];
    let mut s = [0.0f32; 3];
    let mut count = 0;
    for &m in nbrs(mris, vno, mris.topology(vno).vnum) {
        let j = usize::try_from(m).expect("a neighbour outside the surface");
        if pr.rip[j] == 0 {
            let p = pr.pos[j];
            s = [
                add(s[0], sub(p[0], x)),
                add(s[1], sub(p[1], y)),
                add(s[2], sub(p[2], z)),
            ];
            count += 1;
        }
    }
    (s, count)
}

/// `mrisComputeSpringTerm(mris, l_spring)`: nothing when `l_spring` is 0. Each unripped vertex
/// that is not a border vertex with a positive area (in vertex order): the mean offset to its
/// unripped 1-hop neighbours, as `scale * s / n` (`float`; 1 for a patch, else `sqrt(orig_area /
/// total_area)`), times `l_spring` (in double, stored as `float`), added to the gradient; the
/// vertex `Gdiag_no` prints `v <vno> spring term:         (<x>, <y>, <z>)`.
pub fn spring_term(g: &Globals, out: &mut dyn Write, mris: &mut Mris, l_spring: f64) -> i32 {
    if fzero(l_spring) {
        return NO_ERROR;
    }
    let dist_scale = spring_scale(mris);
    let pr = PosRip::of(mris);
    for vno in 0..nverts(mris) {
        {
            let v = mris.vertex(vno);
            if v.ripflag != 0 || (v.border != 0 && v.neg == 0) {
                continue;
            }
        }
        let (mut s, count) = nbr_offsets(mris, &pr, vno);
        if count > 0 {
            let c = count as f32;
            s = [
                div(mul(dist_scale, s[0]), c),
                div(mul(dist_scale, s[1]), c),
                div(mul(dist_scale, s[2]), c),
            ];
        }
        let s = [
            mul64(f64::from(s[0]), l_spring) as f32,
            mul64(f64::from(s[1]), l_spring) as f32,
            mul64(f64::from(s[2]), l_spring) as f32,
        ];
        let v = mris.vertex_mut(vno);
        v.dx = add(v.dx, s[0]);
        v.dy = add(v.dy, s[1]);
        v.dz = add(v.dz, s[2]);
        if vno as i32 == g.gdiag_no {
            let _ = writeln!(
                out,
                "v {vno} spring term:         ({}, {}, {})",
                f(f64::from(s[0]), 3),
                f(f64::from(s[1]), 3),
                f(f64::from(s[2]), 3)
            );
        }
    }
    NO_ERROR
}

/// The mean offset of a vertex to its unripped 1-hop neighbours (`s / n` in `float` when there
/// are any) and the component along its normal, `nc = s . n`.
fn mean_offset_and_normal(mris: &Mris, pr: &PosRip, vno: usize) -> ([f32; 3], f32, [f32; 3]) {
    let (mut s, count) = nbr_offsets(mris, pr, vno);
    if count > 0 {
        let c = count as f32;
        s = [div(s[0], c), div(s[1], c), div(s[2], c)];
    }
    let v = mris.vertex(vno);
    let n = [v.nx, v.ny, v.nz];
    let nc = add(add(mul(s[0], n[0]), mul(s[1], n[1])), mul(s[2], n[2]));
    (s, nc, n)
}

/// `mrisComputeNormalSpringTerm(mris, l_spring)`: nothing when `l_spring` is 0. Each unripped
/// vertex (in vertex order, border vertices too): the mean offset to its unripped 1-hop
/// neighbours, its normal component `nc`, and `l_spring * nc * n` (in double, stored as `float`)
/// added to the gradient.
pub fn normal_spring_term(mris: &mut Mris, l_spring: f64) {
    if fzero(l_spring) {
        return;
    }
    let pr = PosRip::of(mris);
    for vno in 0..nverts(mris) {
        let mut d = [0.0f32; 3];
        if mris.vertex(vno).ripflag == 0 {
            let (_, nc, n) = mean_offset_and_normal(mris, &pr, vno);
            let k = mul64(l_spring, f64::from(nc));
            d = [
                mul64(k, f64::from(n[0])) as f32,
                mul64(k, f64::from(n[1])) as f32,
                mul64(k, f64::from(n[2])) as f32,
            ];
        }
        let v = mris.vertex_mut(vno);
        v.dx = add(v.dx, d[0]);
        v.dy = add(v.dy, d[1]);
        v.dz = add(v.dz, d[2]);
    }
}

/// `mrisComputeTangentialSpringTerm(mris, l_spring)`: nothing when `l_spring` is 0. Each unripped
/// vertex that is not a border vertex with a positive area (in vertex order): the mean offset `s`
/// to its unripped 1-hop neighbours less its normal component, `l_spring * (s - nc n)` (in double,
/// stored as `float`), added to the gradient.
pub fn tangential_spring_term(mris: &mut Mris, l_spring: f64) {
    if fzero(l_spring) {
        return;
    }
    let pr = PosRip::of(mris);
    for vno in 0..nverts(mris) {
        let mut d = [0.0f32; 3];
        let skip = {
            let v = mris.vertex(vno);
            v.ripflag != 0 || (v.border != 0 && v.neg == 0)
        };
        if !skip {
            let (s, nc, n) = mean_offset_and_normal(mris, &pr, vno);
            for k in 0..3 {
                d[k] = mul64(l_spring, f64::from(sub(s[k], mul(nc, n[k])))) as f32;
            }
        }
        let v = mris.vertex_mut(vno);
        v.dx = add(v.dx, d[0]);
        v.dy = add(v.dy, d[1]);
        v.dz = add(v.dz, d[2]);
    }
}

/// `mrisTearStressedRegions(mris, parms)`: FreeSurfer's count of its calls raised (a `static`, kept
/// in `parms.tear_calls`); the positions saved (`TMP_VERTICES`), each vertex's `oripflag` set to its
/// `ripflag` and the ripped vertices counted. Each vertex not ripped before the call (in vertex
/// order) has a stress: the mean distance, in double, from its saved position to those of its 1-hop
/// neighbours (`vnum`, as the list stands then) not ripped before the call. Without `explode_flag`
/// it changes nothing. With it (`mris_inflate -explode`): the largest stress kept; a vertex whose
/// stress is at least `stressthresh` is counted, makes the surface a patch and has its links
/// removed ([`toprest::remove_link`]): all of them by default; FreeSurfer walks the list while each
/// removal shortens it, so it removes every other one (FS-1308, `reproduce`). Then the ripped
/// vertices' faces removed (`MRISremoveRipped`). With `explode_flag`: `max stress = <%2.2f>, nrip =
/// <n>, nv = <nvertices>, nf = <nfaces>`; at the first call with a negative threshold the threshold
/// becomes the largest stress (`!!!!!!!!! setting thresh flag to <%2.2f>`); from the first call on
/// the Euler counts `euler # = v-e+f = 2g-2: <v> - <e> + <f> = <euler> --> <2 - euler> holes` (all
/// on standard output).
pub fn tear_stressed_regions(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<i32, Fatal> {
    parms.tear_calls = parms.tear_calls.wrapping_add(1);
    let ncalls = parms.tear_calls;
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    let mut nrip = 0i32;
    for vno in 0..nverts(mris) {
        let v = mris.vertex_mut(vno);
        if v.ripflag != 0 {
            nrip += 1;
        }
        v.oripflag = v.ripflag;
    }
    let explode = parms.explode_flag != 0;
    let mut max_stress = 0.0f64;
    if explode {
        let reproduce = g.notices.reproduce();
        let mut skipped = 0usize;
        for vno in 0..nverts(mris) {
            if mris.vertex(vno).oripflag != 0 {
                continue;
            }
            let v = mris.vertex(vno);
            let (x, y, z) = (f64::from(v.tx), f64::from(v.ty), f64::from(v.tz));
            let (mut sd, mut n) = (0.0f64, 0i32);
            for &m in nbrs(mris, vno, mris.topology(vno).vnum) {
                let vn = mris.vertex(usize::try_from(m).expect("a neighbour outside the surface"));
                if vn.oripflag != 0 {
                    continue;
                }
                let dx = sub64(f64::from(vn.tx), x);
                let dy = sub64(f64::from(vn.ty), y);
                let dz = sub64(f64::from(vn.tz), z);
                let d = sqrt64(add64(add64(mul64(dx, dx), mul64(dy, dy)), mul64(dz, dz)));
                sd = add64(sd, d);
                n += 1;
            }
            if n == 0 {
                continue;
            }
            let stress = div64(sd, f64::from(n));
            if stress > max_stress {
                max_stress = stress;
            }
            if stress >= parms.stressthresh {
                nrip += 1;
                mris.patch = 1;
                if reproduce {
                    // FreeSurfer's walk: `for (m = 0; m < vt->vnum; m++)` over the shrinking list
                    let mut m = 0usize;
                    while m < usize::try_from(mris.topology(vno).vnum).unwrap_or(0) {
                        let to = nbrs(mris, vno, mris.topology(vno).vnum)[m];
                        toprest::remove_link(g, sg, io.err, mris, vno, to as usize);
                        m += 1;
                    }
                } else {
                    let list = nbrs(mris, vno, mris.topology(vno).vnum).to_vec();
                    let walked = list.len().div_ceil(2);
                    skipped += list.len() - walked;
                    for to in list {
                        toprest::remove_link(g, sg, io.err, mris, vno, to as usize);
                    }
                }
            }
        }
        if skipped > 0 {
            g.notices.add(
                &FS_1308,
                format!("mris_inflate -explode: every link of each torn vertex removed ({skipped} more than FreeSurfer, which removes every other one)"),
            );
        }
    }
    toprest::remove_ripped(g, sg, io, mris)?;
    if explode {
        let _ = writeln!(
            io.out,
            "max stress = {}, nrip = {nrip}, nv = {}, nf = {}",
            f(max_stress, 2),
            mris.nvertices,
            mris.nfaces
        );
        if ncalls == EXPLODE_ITER && parms.stressthresh < 0.0 {
            parms.stressthresh = max_stress;
            let _ = writeln!(
                io.out,
                "!!!!!!!!! setting thresh flag to {}",
                f(parms.stressthresh, 2)
            );
        }
        if ncalls >= EXPLODE_ITER {
            let c = toprest::compute_euler_number(mris);
            let _ = writeln!(
                io.out,
                "euler # = v-e+f = 2g-2: {} - {} + {} = {} --> {} holes",
                c.nvertices,
                c.nedges,
                c.nfaces,
                c.euler,
                2 - c.euler
            );
        }
    }
    Ok(NO_ERROR)
}

/// `mrisComputeExpansionTerm(mris, l_expand)`: nothing when `l_expand` is 0; each unripped vertex
/// pushed along its normal by `l_expand` (in double, stored as `float`); the vertex `Gdiag_no`
/// prints `v <vno> expansion term: (<%2.3f>, <%2.3f>, <%2.3f>)`.
pub fn expansion_term(g: &Globals, out: &mut dyn Write, mris: &mut Mris, l_expand: f64) -> i32 {
    if fzero(l_expand) {
        return NO_ERROR;
    }
    for vno in 0..nverts(mris) {
        let v = mris.vertex_mut(vno);
        if v.ripflag != 0 {
            continue;
        }
        let e = [
            mul64(l_expand, f64::from(v.nx)),
            mul64(l_expand, f64::from(v.ny)),
            mul64(l_expand, f64::from(v.nz)),
        ];
        v.dx = add64(f64::from(v.dx), e[0]) as f32;
        v.dy = add64(f64::from(v.dy), e[1]) as f32;
        v.dz = add64(f64::from(v.dz), e[2]) as f32;
        if vno as i32 == g.gdiag_no {
            let _ = writeln!(
                out,
                "v {vno} expansion term: ({}, {}, {})",
                f(e[0], 3),
                f(e[1], 3),
                f(e[2], 3)
            );
        }
    }
    NO_ERROR
}

/// `EXPLODE_ITER`: the tear's call from which the Euler counts are printed.
const EXPLODE_ITER: i32 = 1;

/// `mrisComputeSphereTerm(mris, l_sphere, radius, explode_flag)`: nothing when `l_sphere` is 0.
/// The centre is the middle of the surface's bounding box (`(lo + hi) / 2` in `float`); a negative
/// radius becomes the largest distance of an unripped vertex from it plus 1. Each unripped vertex
/// at a nonzero distance `r` from the centre (in `float`) is pulled along its unit direction from
/// the centre by `l_sphere` times `(radius - r) / radius` (1 with `explode_flag`), in double, stored
/// as `float`; the vertex `Gdiag_no` prints `v <vno> sphere    term: (<dx>, <dy>, <dz>), r=<%2.2f>`
/// (its gradient after the term). FreeSurfer's loop is serial; the port computes each vertex's pull
/// on the run's threads and stores them in vertex order (no vertex reads another's).
pub fn sphere_term(
    g: &Globals,
    out: &mut dyn Write,
    mris: &mut Mris,
    l_sphere: f64,
    radius: f32,
    explode_flag: i32,
) -> i32 {
    if fzero(l_sphere) {
        return NO_ERROR;
    }
    let half = |lo: f32, hi: f32| div(add(lo, hi), 2.0);
    let x0 = half(mris.xlo, mris.xhi);
    let y0 = half(mris.ylo, mris.yhi);
    let z0 = half(mris.zlo, mris.zhi);
    let n = nverts(mris);
    let mut radius = radius;
    let dist = |x: f32, y: f32, z: f32| -> f32 {
        let (x, y, z) = (sub(x, x0), sub(y, y0), sub(z, z0));
        sqrt(add(add(mul(x, x), mul(y, y)), mul(z, z)))
    };
    if radius < 0.0 {
        radius = 0.0;
        for vno in 0..n {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let r = dist(v.x, v.y, v.z);
            if r > radius {
                radius = r;
            }
        }
        radius = add(radius, 1.0);
    }
    let gdiag_no = g.gdiag_no;
    let value = |m: &Mris, vno: usize| -> Option<(f32, [f32; 3])> {
        let v = m.vertex(vno);
        if v.ripflag != 0 {
            return None;
        }
        let (x, y, z) = (sub(v.x, x0), sub(v.y, y0), sub(v.z, z0));
        let r = sqrt(add(add(mul(x, x), mul(y, y)), mul(z, z)));
        if fzero(f64::from(r)) {
            return None;
        }
        let (x, y, z) = (div(x, r), div(y, r), div(z, r));
        let r = if explode_flag != 0 {
            1.0
        } else {
            div(sub(radius, r), radius)
        };
        let k = mul64(f64::from(r), l_sphere);
        let d = [
            add64(f64::from(v.dx), mul64(k, f64::from(x))) as f32,
            add64(f64::from(v.dy), mul64(k, f64::from(y))) as f32,
            add64(f64::from(v.dz), mul64(k, f64::from(z))) as f32,
        ];
        Some((r, d))
    };
    let mut lines = Vec::new();
    par::map_store(g.threads.max(1), n, mris, value, |m, vno, t| {
        let Some((r, d)) = t else { return };
        let v = m.vertex_mut(vno);
        (v.dx, v.dy, v.dz) = (d[0], d[1], d[2]);
        if vno as i32 == gdiag_no {
            lines.push(format!(
                "v {vno} sphere    term: ({}, {}, {}), r={}",
                f(f64::from(d[0]), 3),
                f(f64::from(d[1]), 3),
                f(f64::from(d[2]), 3),
                f(f64::from(r), 2)
            ));
        }
    });
    for l in lines {
        let _ = writeln!(out, "{l}");
    }
    NO_ERROR
}

/// `mrisComputeNonlinearDistanceTerm(mris, parms)` (`utils/mrisurf_compute_dxyz.cpp` 2726-2832;
/// relay 72 of track D, for `mris_sphere -NLDIST`): nothing when `l_nldist` is FZERO. The scale: 1
/// for a patch, `sqrtf(orig_area / total_area)` for a parameterized sphere, else `sqrtf(orig_area /
/// (total_area - neg_area))` while `neg_area < total_area`, else `sqrtf(orig_area / total_area)`.
/// Each unripped vertex with neighbours (its first `vtotal`), in vertex order: for each unripped
/// neighbour, `e = scale dist - dist_orig`, the unit offset (`float`; an offset whose squared length
/// is DZERO skipped; the reciprocal of its length 1 when FZERO); unless the original distance is
/// FZERO, `e` times `1 / (1 + expf(-dt / d0))` (`float`, glibc's `expf`); the offset times `e`
/// summed; the sum times `1 / avg_nbrs`, its normal component taken out; `l_nldist` times it added
/// to the gradient (all in `float`). The vertex `Gdiag_no` prints its neighbours' lines and total
/// with `DIAG_SHOW` and its term always.
pub fn nonlinear_distance_term(
    g: &Globals,
    out: &mut dyn Write,
    mris: &mut Mris,
    parms: &IntegrationParms,
) -> i32 {
    let l_dist = parms.l_nldist;
    if fzero(f64::from(l_dist)) {
        return NO_ERROR;
    }
    let norm = div(1.0, mris.avg_nbrs);
    let scale = if mris.patch != 0 {
        1.0
    } else if mris.status == MrisStatus::PARAMETERIZED_SPHERE {
        sqrt(div(mris.orig_area, mris.total_area))
    } else if mris.neg_area < mris.total_area {
        sqrt(div(mris.orig_area, sub(mris.total_area, mris.neg_area)))
    } else {
        sqrt(div(mris.orig_area, mris.total_area))
    };
    let show = g.gdiag & larmorx_freesurfer_core::diag::DIAG_SHOW != 0;
    let verbose = larmorx_freesurfer_core::diag::verbose_on(g);
    if show && verbose {
        let _ = writeln!(out, "distance scale = {}", f(f64::from(scale), 3));
    }
    for vno in 0..nverts(mris) {
        let vt = mris.topology(vno);
        let v = mris.vertex(vno);
        let vnum = vt.vtotal;
        if v.ripflag != 0 || vnum <= 0 {
            continue;
        }
        let diag = vno as i32 == g.gdiag_no;
        let mut delta = [0.0f32; 3];
        let nrm = [v.nx, v.ny, v.nz];
        let p = [v.x, v.y, v.z];
        if diag && show && verbose {
            let _ = writeln!(
                out,
                "computing distance term for v {vno} @ ({}, {}, {})",
                f(f64::from(p[0]), 2),
                f(f64::from(p[1]), 2),
                f(f64::from(p[2]), 2)
            );
        }
        for (n, &m) in nbrs(mris, vno, vnum).iter().enumerate() {
            let vn = mris.vertex(usize::try_from(m).expect("a neighbour"));
            if vn.ripflag != 0 {
                continue;
            }
            let d0 = v.dist_orig.as_deref().map_or(0.0, |o| o[n]);
            let dt = mul(scale, v.dist.as_deref().map_or(0.0, |d| d[n]));
            let mut e = sub(dt, d0);
            let mut y = [sub(vn.x, p[0]), sub(vn.y, p[1]), sub(vn.z, p[2])];
            let sq = add(add(mul(y[0], y[0]), mul(y[1], y[1])), mul(y[2], y[2]));
            if f64::from(sq).abs() < 1e-15 {
                continue;
            }
            let mut len = sqrt64(f64::from(sq)) as f32;
            len = if fzero(f64::from(len)) {
                1.0
            } else {
                div(1.0, len)
            };
            y = [mul(y[0], len), mul(y[1], len), mul(y[2], len)];
            if !fzero(f64::from(d0)) {
                let ratio = div(dt, d0);
                let k = div(
                    1.0,
                    add(1.0, larmorx_core::math::expf_glibc(mul(-1.0, ratio))),
                );
                e = mul(e, k);
            }
            y = [mul(y[0], e), mul(y[1], e), mul(y[2], e)];
            delta = [
                add(y[0], delta[0]),
                add(y[1], delta[1]),
                add(y[2], delta[2]),
            ];
            if diag && show {
                let _ = writeln!(
                    out,
                    "nbr {n} ({m:06}) @ ({}, {}, {}), d0 {}, dt {}, delta {}\n\ty={}, {}, {})",
                    f(f64::from(vn.x), 2),
                    f(f64::from(vn.y), 2),
                    f(f64::from(vn.z), 2),
                    f(f64::from(d0), 2),
                    f(f64::from(dt), 2),
                    f(f64::from(e), 3),
                    f(f64::from(y[0]), 3),
                    f(f64::from(y[1]), 3),
                    f(f64::from(y[2]), 3)
                );
            }
        }
        delta = [
            mul(delta[0], norm),
            mul(delta[1], norm),
            mul(delta[2], norm),
        ];
        if diag && show {
            let _ = writeln!(
                out,
                "total delta=({}, {}, {})",
                f(f64::from(delta[0]), 3),
                f(f64::from(delta[1]), 3),
                f(f64::from(delta[2]), 3)
            );
        }
        let nc = add(
            add(mul(nrm[0], delta[0]), mul(nrm[1], delta[1])),
            mul(nrm[2], delta[2]),
        );
        let nn = [mul(nrm[0], -nc), mul(nrm[1], -nc), mul(nrm[2], -nc)];
        delta = [
            add(delta[0], nn[0]),
            add(delta[1], nn[1]),
            add(delta[2], nn[2]),
        ];
        let v = mris.vertex_mut(vno);
        v.dx = add(v.dx, mul(l_dist, delta[0]));
        v.dy = add(v.dy, mul(l_dist, delta[1]));
        v.dz = add(v.dz, mul(l_dist, delta[2]));
        if diag {
            let _ = writeln!(
                out,
                "v {vno}, distance term: ({}, {}, {})",
                f(f64::from(v.dx), 3),
                f(f64::from(v.dy), 3),
                f(f64::from(v.dz), 3)
            );
        }
    }
    NO_ERROR
}
