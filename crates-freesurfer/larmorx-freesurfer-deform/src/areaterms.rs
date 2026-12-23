// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The area terms of a surface's deformation (`mris_sphere`; relay 72 of track D):
//! `utils/mrisurf_compute_dxyz.cpp`'s `mrisComputeAngleAreaTerms` (lines 442-647),
//! `mrisComputeNonlinearAreaTerm` (lines 655-786) and `mrisComputeConvexityTerm`, and
//! `utils/mrisurf_sseTerms.cpp`'s `SseTerms_DistortedSurfaces::NonlinearAreaSSE` (lines 239-275):
//! [`angle_area_terms`], [`nonlinear_area_term`], [`convexity_term`], [`nonlinear_area_sse`].
//!
//! FreeSurfer runs the gradient terms on one thread (no OpenMP pragma; the convexity term's is at
//! the `experimental` level, which the official build runs serially) and the nonlinear area SSE
//! as a ROMP sum (128 ranges summed in order). The port computes each face's (or vertex's)
//! contribution on the run's threads and adds them to the gradient in FreeSurfer's order on one
//! thread ([`par::map_store`]), so every bit is the one thread's.

use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::NO_ERROR;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sub, sub64};
use larmorx_freesurfer_core::utils::delta_angle;
use larmorx_freesurfer_surf::aaa::MrisStatus;
use larmorx_freesurfer_surf::cols::{PosRip, Ring};
use larmorx_freesurfer_surf::facenorm;
use larmorx_freesurfer_surf::mp::{romp_partials, romp_total};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;

use crate::parms::IntegrationParms;

/// `%2.<p>f` of a value.
fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

fn nfaces(mris: &Mris) -> usize {
    usize::try_from(mris.nfaces).unwrap_or(0)
}

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// `DEGREES(x)`: `(360 x) / (2 M_PI)` in double.
fn degrees(x: f32) -> f64 {
    div64(mul64(360.0, f64::from(x)), 2.0 * std::f64::consts::PI)
}

/// `MAX_NEG_RATIO` (`400 / NEG_AREA_K`, in double).
pub fn max_neg_ratio(neg_area_k: f64) -> f64 {
    div64(400.0, neg_area_k)
}

/// The gradient terms' area scale (`METRIC_SCALE`): `orig_area / total_area` (in `float`) for a
/// sphere or a parameterized sphere that is not a patch, otherwise 1.
fn term_area_scale(mris: &Mris) -> f32 {
    if mris.patch != 0
        || (mris.status != MrisStatus::SPHERE && mris.status != MrisStatus::PARAMETERIZED_SPHERE)
    {
        1.0
    } else {
        div(mris.orig_area, mris.total_area)
    }
}

/// Every unripped face's deferred normal (and original area) computed, as `getFaceNorm` does when
/// a face loop reaches it: the loops below then read the cache as it stands.
fn resolve_face_norms(mris: &mut Mris) {
    for fno in 0..nfaces(mris) {
        if mris.face(fno).ripflag == 0 {
            facenorm::get_face_norm(mris, fno);
        }
    }
}

/// A face's normal and original area from the cache (after [`resolve_face_norms`]).
fn face_norm(mris: &Mris, fno: usize) -> ([f32; 3], f32) {
    let e = mris
        .faceNormCacheEntries
        .as_ref()
        .expect("MRIS::faceNormCacheEntries is NULL")[fno];
    ([e.nx, e.ny, e.nz], e.orig_area)
}

fn edge(mris: &Mris, a: usize, b: usize) -> [f32; 3] {
    let (va, vb) = (mris.vertex(a), mris.vertex(b));
    [sub(vb.x, va.x), sub(vb.y, va.y), sub(vb.z, va.z)]
}

/// `V3_CROSS_PRODUCT(a, b, c)` in `float`.
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        sub(mul(a[1], b[2]), mul(a[2], b[1])),
        sub(mul(a[2], b[0]), mul(a[0], b[2])),
        sub(mul(a[0], b[1]), mul(a[1], b[0])),
    ]
}

/// `V3_DOT(a, a)` in `float`.
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    add(add(mul(a[0], b[0]), mul(a[1], b[1])), mul(a[2], b[2]))
}

fn scale_f(a: [f32; 3], s: f32) -> [f32; 3] {
    [mul(a[0], s), mul(a[1], s), mul(a[2], s)]
}

/// `V3_SCALAR_MUL(a, s, b)` with a double `s`: each product in double, stored as `float`.
fn scale_d(a: [f32; 3], s: f64) -> [f32; 3] {
    [
        mul64(f64::from(a[0]), s) as f32,
        mul64(f64::from(a[1]), s) as f32,
        mul64(f64::from(a[2]), s) as f32,
    ]
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [add(a[0], b[0]), add(a[1], b[1]), add(a[2], b[2])]
}

fn grad_add(mris: &mut Mris, vno: usize, d: [f32; 3]) {
    let v = mris.vertex_mut(vno);
    v.dx = add(v.dx, d[0]);
    v.dy = add(v.dy, d[1]);
    v.dz = add(v.dz, d[2]);
}

fn grad_sub(mris: &mut Mris, vno: usize, d: [f32; 3]) {
    let v = mris.vertex_mut(vno);
    v.dx = sub(v.dx, d[0]);
    v.dy = sub(v.dy, d[1]);
    v.dz = sub(v.dz, d[2]);
}

fn vno_of(i: i32) -> usize {
    usize::try_from(i).expect("a face's vertex outside the surface")
}

fn term_line(vno: usize, d: [f32; 3]) -> String {
    format!(
        "\tv {vno}, area/angle term = ({} {}, {})\n",
        f(f64::from(d[0]), 3),
        f(f64::from(d[1]), 3),
        f(f64::from(d[2]), 3)
    )
}

/// One face's moves of its three vertices by an area difference: `v0` by `delta (b x n - a x n)`,
/// `v1` by `-delta (b x n)`, `v2` by `delta (a x n)`, `a` and `b` the edges from `v0` to `v1` and
/// `v2`, `n` the face's normal.
struct AreaMoves {
    vs: [usize; 3],
    d: [[f32; 3]; 3],
}

/// `mrisComputeNonlinearAreaTerm(mris, parms)` with `NEG_AREA_K` = `neg_area_k`: nothing when
/// `l_nlarea` is 0. Each unripped face, in face order: `area` its area times the area scale (in
/// double; the scale `orig_area / total_area` in `float` for a sphere that is not a patch, else 1),
/// `ratio` that area clamped to `±400 / NEG_AREA_K`, `scale = l_nlarea / (1 + exp(NEG_AREA_K
/// ratio))`, `delta = scale (area - orig_area)` (all in double); the face's three vertices moved
/// by it (the products with the `float` cross products in double, stored as `float`). A face of
/// the vertex `Gdiag_no` prints `face <fno>, orig area <%2.2f>, area, <%2.2f>, delta = <scale
/// %2.2f>` and each of its vertices that is `Gdiag_no` its move `\tv <vno>, area/angle term =
/// (<x> <y>, <z>)` (`%2.3f`), on standard output.
pub fn nonlinear_area_term(
    g: &Globals,
    out: &mut dyn Write,
    mris: &mut Mris,
    parms: &IntegrationParms,
    neg_area_k: f64,
) -> i32 {
    let area_scale = f64::from(term_area_scale(mris));
    let l_nlarea = f64::from(parms.l_nlarea);
    if fzero(l_nlarea) {
        return NO_ERROR;
    }
    resolve_face_norms(mris);
    let m = max_neg_ratio(neg_area_k);
    let libm = g.libm_original();
    let value = |mris: &Mris, fno: usize| -> Option<(AreaMoves, [f64; 3])> {
        let face = mris.face(fno);
        if face.ripflag != 0 {
            return None;
        }
        let (n, orig_area) = face_norm(mris, fno);
        let vs = [vno_of(face.v[0]), vno_of(face.v[1]), vno_of(face.v[2])];
        let a = edge(mris, vs[0], vs[1]);
        let b = edge(mris, vs[0], vs[2]);
        let orig_area = f64::from(orig_area);
        let area = mul64(area_scale, f64::from(face.area));
        let mut ratio = area;
        if ratio > m {
            ratio = m;
        } else if ratio < -m {
            ratio = -m;
        }
        let scale = div64(l_nlarea, add64(1.0, libm.exp(mul64(neg_area_k, ratio))));
        let delta = mul64(mul64(scale, sub64(area, orig_area)), 1.0);
        let axn = cross(a, n);
        let bxn = cross(b, n);
        let d0 = scale_d(add3(scale_f(axn, -1.0), bxn), delta);
        let d1 = scale_d(bxn, -delta);
        let d2 = scale_d(axn, delta);
        Some((
            AreaMoves {
                vs,
                d: [d0, d1, d2],
            },
            [orig_area, area, scale],
        ))
    };
    let gdiag_no = g.gdiag_no;
    let mut lines = String::new();
    par::map_store(
        g.threads.max(1),
        nfaces(mris),
        mris,
        value,
        |mris, fno, t| {
            let Some((mv, pr)) = t else { return };
            let diag = mv.vs.iter().any(|&v| v as i32 == gdiag_no);
            if diag {
                lines.push_str(&format!(
                    "face {fno}, orig area {}, area, {}, delta = {}\n",
                    f(pr[0], 2),
                    f(pr[1], 2),
                    f(pr[2], 2)
                ));
            }
            for k in 0..3 {
                grad_add(mris, mv.vs[k], mv.d[k]);
                if mv.vs[k] as i32 == gdiag_no {
                    lines.push_str(&term_line(mv.vs[k], mv.d[k]));
                }
            }
        },
    );
    let _ = out.write_all(lines.as_bytes());
    NO_ERROR
}

/// The angle moves of one face: for each angle `ano` the moves of `va`, `vb` (added) and `vo`
/// (subtracted), with the lines the vertex `Gdiag_no` prints.
struct AngleMoves {
    v: [[usize; 3]; 3],
    d: [[[f32; 3]; 3]; 3],
    /// Each angle's `(orig angle, angle, delta)` before the weight, for the diagnostic line.
    pr: [[f32; 3]; 3],
    /// The `v_sum` printed for `va` (the previous one: FreeSurfer prints the wrong vector there).
    va_print: [[f32; 3]; 3],
}

/// `mrisComputeAngleAreaTerms(mris, parms)` with `NEG_AREA_K` = `neg_area_k`: the nonlinear area
/// term first when `l_nlarea` is not 0 ([`nonlinear_area_term`]); nothing more when `l_area`,
/// `l_angle` and `l_parea` are 0. Each unripped face, in face order, with `area` its area times
/// the area scale (in `float`): `delta = l_parea (area - orig_area)` plus, for a face of area at
/// most 0, `l_area (area - orig_area)` (in `float`); its three vertices moved by it as in the
/// nonlinear term (all in `float`); then with `l_angle` each angle's difference from its original
/// (`deltaAngle`; 0 for an angle of at least 0 on a plane or a sphere) times `l_angle` moves the
/// angle's two other vertices along the edges' normals in the face's plane (each number times the
/// weighted difference, then over the squared edge length: `V3_SCALAR_MUL` is a macro without parentheses; 0 for an edge of length 0) and the angle's vertex by minus their sum. The vertex
/// `Gdiag_no` prints the face's numbers and its moves on standard output (for the angle's first
/// other vertex FreeSurfer prints the previous move's vector).
pub fn angle_area_terms(
    g: &Globals,
    out: &mut dyn Write,
    mris: &mut Mris,
    parms: &IntegrationParms,
    neg_area_k: f64,
) -> i32 {
    let area_scale = term_area_scale(mris);
    let (l_angle, l_area, l_parea) = (parms.l_angle, parms.l_area, parms.l_parea);
    if !fzero(f64::from(parms.l_nlarea)) {
        nonlinear_area_term(g, out, mris, parms, neg_area_k);
    }
    if fzero(f64::from(l_area)) && fzero(f64::from(l_angle)) && fzero(f64::from(l_parea)) {
        return NO_ERROR;
    }
    resolve_face_norms(mris);
    let status = mris.status;
    let flat_or_sphere = status == MrisStatus::PLANE
        || status == MrisStatus::SPHERE
        || status == MrisStatus::PARAMETERIZED_SPHERE;
    let angles = !fzero(f64::from(l_angle));
    let value = |mris: &Mris, fno: usize| -> Option<(AreaMoves, [f32; 3], Option<AngleMoves>)> {
        let face = mris.face(fno);
        if face.ripflag != 0 {
            return None;
        }
        let (n, orig_area) = face_norm(mris, fno);
        let vs = [vno_of(face.v[0]), vno_of(face.v[1]), vno_of(face.v[2])];
        let a = edge(mris, vs[0], vs[1]);
        let b = edge(mris, vs[0], vs[2]);
        let area = mul(area_scale, face.area);
        let mut delta = 0.0f32;
        if !fzero(f64::from(l_parea)) {
            delta = add(delta, mul(l_parea, sub(area, orig_area)));
        }
        if !fzero(f64::from(l_area)) && area <= 0.0 {
            delta = add(delta, mul(l_area, sub(area, orig_area)));
        }
        let axn = cross(a, n);
        let bxn = cross(b, n);
        let d0 = scale_f(add3(scale_f(axn, -1.0), bxn), delta);
        let d1 = scale_f(bxn, -delta);
        let d2 = scale_f(axn, delta);
        let mut am = None;
        if angles {
            let mut mv = AngleMoves {
                v: [[0; 3]; 3],
                d: [[[0.0; 3]; 3]; 3],
                pr: [[0.0; 3]; 3],
                va_print: [[0.0; 3]; 3],
            };
            let mut v_sum = d2;
            for ano in 0..3 {
                let (vo, va, vb) = match ano {
                    0 => (vs[0], vs[2], vs[1]),
                    1 => (vs[1], vs[0], vs[2]),
                    _ => (vs[2], vs[1], vs[0]),
                };
                let mut d = delta_angle(face.angle[ano], face.orig_angle[ano]);
                if face.angle[ano] >= 0.0 && flat_or_sphere {
                    d = 0.0;
                }
                mv.pr[ano] = [face.orig_angle[ano], face.angle[ano], d];
                let d = mul(d, l_angle);
                let ea = edge(mris, vo, va);
                let eb = edge(mris, vo, vb);
                let mut v_tmp = cross(ea, n);
                let len = dot(ea, ea);
                v_tmp = if fzero(f64::from(len)) {
                    scale_f(v_tmp, 0.0)
                } else {
                    v_tmp.map(|x| div(mul(x, d), len))
                };
                mv.va_print[ano] = v_sum;
                v_sum = cross(n, eb);
                let len = dot(eb, eb);
                v_sum = if fzero(f64::from(len)) {
                    scale_f(v_sum, 0.0)
                } else {
                    v_sum.map(|x| div(mul(x, d), len))
                };
                let d_vb = v_sum;
                v_sum = add3(v_tmp, v_sum);
                mv.v[ano] = [va, vb, vo];
                mv.d[ano] = [v_tmp, d_vb, v_sum];
            }
            am = Some(mv);
        }
        Some((
            AreaMoves {
                vs,
                d: [d0, d1, d2],
            },
            [orig_area, area, delta],
            am,
        ))
    };
    let gdiag_no = g.gdiag_no;
    let area_on = !fzero(f64::from(l_area));
    let mut lines = String::new();
    par::map_store(
        g.threads.max(1),
        nfaces(mris),
        mris,
        value,
        |mris, fno, t| {
            let Some((mv, pr, am)) = t else { return };
            let diag = mv.vs.iter().any(|&v| v as i32 == gdiag_no);
            if area_on && diag {
                lines.push_str(&format!(
                    "face {fno}, orig area {}, area, {}, delta = {}\n",
                    f(f64::from(pr[0]), 2),
                    f(f64::from(pr[1]), 2),
                    f(f64::from(pr[2]), 2)
                ));
            }
            for k in 0..3 {
                grad_add(mris, mv.vs[k], mv.d[k]);
                if mv.vs[k] as i32 == gdiag_no && area_on {
                    lines.push_str(&term_line(mv.vs[k], mv.d[k]));
                }
            }
            let Some(am) = am else { return };
            for ano in 0..3 {
                if diag {
                    let p = am.pr[ano];
                    lines.push_str(&format!(
                        "face {fno}, ano {ano}, orig angle {}, current angle {}, delta {}\n",
                        fmt_f(degrees(p[0]), 2, 1),
                        fmt_f(degrees(p[1]), 2, 1),
                        fmt_f(degrees(p[2]), 2, 1)
                    ));
                }
                let [va, vb, vo] = am.v[ano];
                let [d_va, d_vb, d_vo] = am.d[ano];
                grad_add(mris, va, d_va);
                if va as i32 == gdiag_no {
                    lines.push_str(&term_line(gdiag_no as usize, am.va_print[ano]));
                }
                grad_add(mris, vb, d_vb);
                if vb as i32 == gdiag_no {
                    lines.push_str(&term_line(gdiag_no as usize, d_vb));
                }
                grad_sub(mris, vo, d_vo);
                if vo as i32 == gdiag_no {
                    lines.push_str(&term_line(gdiag_no as usize, d_vo));
                }
            }
        },
    );
    let _ = out.write_all(lines.as_bytes());
    NO_ERROR
}

/// `mrisComputeConvexityTerm(mris, l_convex)`: nothing when `l_convex` is 0. Each unripped vertex:
/// the mean offset `s` to its unripped 1-hop neighbours (`float`, neighbour by neighbour, divided
/// by their count when there are any), its normal component `nc = s . n` (0 when negative), and
/// `l_convex nc n` (in double, stored as `float`) added to the gradient; the vertex `Gdiag_no`
/// prints `v <vno> convexity term: (<x>, <y>, <z>)` (`%2.3f`) on standard output.
pub fn convexity_term(g: &Globals, out: &mut dyn Write, mris: &mut Mris, l_convex: f64) -> i32 {
    if fzero(l_convex) {
        return NO_ERROR;
    }
    // the positions and rip flags as columns (speed: the same values; no step moves a vertex)
    let pr = PosRip::of(mris);
    convexity_term_with(g, out, mris, l_convex, &pr, None)
}

/// [`convexity_term`] with the positions' and rip flags' columns of the surface as it is now
/// (`pr`) and, when given, its 1-hop lists in one array (`ring`): the same values (relay 73 of
/// track D: one set of columns for several terms of a step). Each vertex's term in plain
/// arithmetic first: the same operations in the same order give the same bits unless a NaN
/// arises, and any NaN on the way makes all three results NaN, so only then is the vertex
/// computed again with SSE's NaN rules.
pub fn convexity_term_with(
    g: &Globals,
    out: &mut dyn Write,
    mris: &mut Mris,
    l_convex: f64,
    pr: &PosRip,
    ring: Option<&Ring>,
) -> i32 {
    if fzero(l_convex) {
        return NO_ERROR;
    }
    let ring = ring.filter(|r| r.off.len() == nverts(mris) + 1);
    let value = |mris: &Mris, vno: usize| -> Option<[f64; 3]> {
        if pr.rip[vno] != 0 {
            return None;
        }
        let v = mris.vertex(vno);
        let [x, y, z] = pr.pos[vno];
        let list: &[i32] = match ring {
            Some(r) => r.list(vno),
            None => {
                let vt = mris.topology(vno);
                let vnum = usize::try_from(vt.vnum).unwrap_or(0);
                vt.v.as_deref().map_or(&[][..], |l| &l[..vnum])
            }
        };
        let (nx, ny, nz) = (v.nx, v.ny, v.nz);
        {
            let mut s = [0.0f32; 3];
            let mut n = 0i32;
            for &m in list {
                let j = vno_of(m);
                if pr.rip[j] == 0 {
                    let p = pr.pos[j];
                    s = [s[0] + (p[0] - x), s[1] + (p[1] - y), s[2] + (p[2] - z)];
                    n += 1;
                }
            }
            if n > 0 {
                let c = n as f32;
                s = [s[0] / c, s[1] / c, s[2] / c];
            }
            let mut nc = s[0] * nx + s[1] * ny + s[2] * nz;
            if nc < 0.0 {
                nc = 0.0;
            }
            let r = [
                l_convex * f64::from(nc * nx),
                l_convex * f64::from(nc * ny),
                l_convex * f64::from(nc * nz),
            ];
            if !(r[0].is_nan() || r[1].is_nan() || r[2].is_nan()) {
                return Some(r);
            }
        }
        let mut s = [0.0f32; 3];
        let mut n = 0i32;
        for &m in list {
            let j = vno_of(m);
            if pr.rip[j] == 0 {
                let p = pr.pos[j];
                s = [
                    add(s[0], sub(p[0], x)),
                    add(s[1], sub(p[1], y)),
                    add(s[2], sub(p[2], z)),
                ];
                n += 1;
            }
        }
        if n > 0 {
            let c = n as f32;
            s = [div(s[0], c), div(s[1], c), div(s[2], c)];
        }
        let mut nc = add(add(mul(s[0], v.nx), mul(s[1], v.ny)), mul(s[2], v.nz));
        if nc < 0.0 {
            nc = 0.0;
        }
        let s = [mul(nc, v.nx), mul(nc, v.ny), mul(nc, v.nz)];
        Some([
            mul64(l_convex, f64::from(s[0])),
            mul64(l_convex, f64::from(s[1])),
            mul64(l_convex, f64::from(s[2])),
        ])
    };
    let gdiag_no = g.gdiag_no;
    let mut lines = String::new();
    par::map_store(
        g.threads.max(1),
        nverts(mris),
        mris,
        value,
        |mris, vno, t| {
            let Some(d) = t else { return };
            let v = mris.vertex_mut(vno);
            v.dx = add64(f64::from(v.dx), d[0]) as f32;
            v.dy = add64(f64::from(v.dy), d[1]) as f32;
            v.dz = add64(f64::from(v.dz), d[2]) as f32;
            if vno as i32 == gdiag_no {
                lines.push_str(&format!(
                    "v {vno} convexity term: ({}, {}, {})\n",
                    f(d[0], 3),
                    f(d[1], 3),
                    f(d[2], 3)
                ));
            }
        },
    );
    let _ = out.write_all(lines.as_bytes());
    NO_ERROR
}

/// `std::max(a, b)` and `std::min(a, b)` on doubles (`a < b ? b : a`, `b < a ? b : a`): a NaN
/// second argument gives the first.
fn cmax(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}

fn cmin(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// `mrisComputeNonlinearAreaSSE(mris)` with `NEG_AREA_K` = `neg_area_k`: over the unripped faces,
/// `ratio = min(max(-400 / K, area_scale area), 400 / K)` (a NaN area gives `-400 / K`; the scale
/// `orig_area / total_area` in `float`, 1 for a patch) and the error `log(1 + exp(K ratio)) / K -
/// ratio` (in double), summed as FreeSurfer's ROMP sum (the faces cut into at most 128 ranges,
/// each summed in order, the ranges' sums added in order to 0); the ranges are summed on the
/// run's threads.
pub fn nonlinear_area_sse(
    mris: &Mris,
    area_scale: f64,
    neg_area_k: f64,
    threads: usize,
    libm: &Libm,
) -> f64 {
    let m = max_neg_ratio(neg_area_k);
    let ranges = romp_partials(0, mris.nfaces);
    let partials = par::map_ranges(threads.max(1), &ranges, mris, |mris, lo, hi| {
        let mut sse = 0.0f64;
        for fno in lo..hi {
            let face = mris.face(fno);
            if face.ripflag != 0 {
                continue;
            }
            let ratio = cmin(cmax(-m, mul64(area_scale, f64::from(face.area))), m);
            let e = libm.exp(mul64(neg_area_k, ratio));
            let error = sub64(div64(libm.log(add64(1.0, e)), neg_area_k), ratio);
            sse = add64(sse, error);
        }
        sse
    });
    romp_total(0.0, &partials)
}
