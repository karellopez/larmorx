// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The gradient's terms of `mri_ca_register`'s registration (track A's relay 64; wave 3.3): from
//! gcamorph.cpp `gcamSmoothnessTerm` (6000), `gcamJacobianTerm` (2558),
//! `gcamJacobianTermAtNode` (2785), `gcamLogLikelihoodTerm` (1900), `zero_vals` (9887).
//!
//! Each term adds to every node's gradient (`dx`, `dy`, `dz`, `float`) a value computed from the
//! nodes' positions and metric properties, which the term does not change: FreeSurfer runs the
//! nodes on its threads (`assume_reproducible`), each writing only its own node; here the values
//! are computed on the call's threads from the unchanged nodes, then added in order. Defect
//! FS-1401 (`larmorx_core::defects`; `docs/findings/freesurfer-mri-ca-register.md`): the
//! Jacobian term's clipping never happens in the official build.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::io::Write;
use std::sync::atomic::AtomicBool;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cscan::ERANGE;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{BUILD_ROOT, DIAG_SHOW, verbose_on};
use larmorx_freesurfer_core::globals::{Globals, gcam_call};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, matrix_alloc, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{matrix_identity, matrix_scalar_mul};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::cma::is_unknown;
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume_frame};

use crate::covar::{covariance_determinant, load_inverse_covariance_matrix, load_mean_vector};
use crate::gca::Gca;
use crate::gcam::{GCAM_POSITION_INVALID, Gcam, GcamNode};
use crate::gcam_energy::{
    GCAM_IGNORE_LIKELIHOOD, GCAM_MIN_VAR, GCAM_NEVER_USE_LIKELIHOOD, NodeLabels, exp_errno,
};
use crate::gcam_init::gc_of;
use crate::gcam_slabs::{Window, parts, slab_rounds};

/// `jac_scale` (gcamorph.cpp 2557).
pub const JAC_SCALE: f32 = 10.0;
/// `AREA_NEIGHBORS`.
const AREA_NEIGHBORS: usize = 8;

/// `MAX_EXP` (gcamorph.cpp 234).
const MAX_EXP: f64 = 200.0;

pub(crate) fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// `DZERO(x)` (`include/macros.h`): `|x| < 1e-15`.
pub(crate) fn dzero(x: f64) -> bool {
    x.abs() < 1e-15
}

/// Every node's new gradient `f(gcam, x, y, z, text)` (x slowest), computed from the unchanged
/// morph on `threads` threads in chunks of columns ([`slab_rounds`]) and stored after each round;
/// the text each node printed written in node order.
pub(crate) fn per_node(
    threads: usize,
    out: &mut dyn Write,
    gcam: &mut Gcam,
    f: impl Fn(&Gcam, i32, i32, i32, &mut String) -> [f32; 3] + Sync,
) {
    let (h, d) = (gcam.height.max(0), gcam.depth.max(0));
    let hd = (h * d) as usize;
    let work = |gcam: &Gcam, lo: i32, hi: i32| {
        let mut v = Vec::with_capacity((hi - lo) as usize * hd);
        let mut t = String::new();
        for x in lo..hi {
            for y in 0..h {
                for z in 0..d {
                    v.push(f(gcam, x, y, z, &mut t));
                }
            }
        }
        (v, t)
    };
    slab_rounds(threads, gcam.width, gcam, work, |gcam, lo, _, (v, t)| {
        if !t.is_empty() {
            let _ = out.write_all(t.as_bytes());
        }
        let first = lo as usize * hd;
        for (n, [dx, dy, dz]) in gcam.nodes[first..first + v.len()].iter_mut().zip(v) {
            (n.dx, n.dy, n.dz) = (dx, dy, dz);
        }
    });
}

/// `gcamClearGradient(gcam)`: every node's gradient 0.
pub fn gcam_clear_gradient(gcam: &mut Gcam) {
    for n in &mut gcam.nodes {
        n.dx = 0.0;
        n.dy = 0.0;
        n.dz = 0.0;
    }
}

/// `node->dx += d` for a `double` `d`: the `float` widened, the sum narrowed (the new values).
pub(crate) fn add_grad(n: &GcamNode, d: [f64; 3]) -> [f32; 3] {
    [
        sse::add64(f64::from(n.dx), d[0]) as f32,
        sse::add64(f64::from(n.dy), d[1]) as f32,
        sse::add64(f64::from(n.dz), d[2]) as f32,
    ]
}

/// A node's gradient as it stands.
pub(crate) fn grad_of(n: &GcamNode) -> [f32; 3] {
    [n.dx, n.dy, n.dz]
}

/// `gcamSmoothnessTerm`: the work below with its call counted, as gcamorph.h's `gcamSmoothnessTerm_nCalls` and
/// `gcamSmoothnessTerm_tsec` count it (`mri_ca_register` prints them; relay 68 of track A).
pub fn gcam_smoothness_term(g: &Globals, out: &mut dyn Write, gcam: &mut Gcam, l_smoothness: f64) {
    let calls_t = std::time::Instant::now();
    if dzero(l_smoothness) {
        return gcam_smoothness_term_work(g, out, gcam, l_smoothness);
    }
    g.gcam_calls.add_call(gcam_call::SMOOTHNESS_TERM);
    gcam_smoothness_term_work(g, out, gcam, l_smoothness);
    g.gcam_calls.add_time(gcam_call::SMOOTHNESS_TERM, calls_t);
}

/// `gcamSmoothnessTerm(gcam, mri, l_smoothness)`: nothing when the coefficient is 0 (`DZERO`).
/// Each node not position-invalid moves towards its neighbours' displacements: the sum over its
/// 26 neighbours (indices clamped to the grid, position-invalid ones skipped) of their
/// displacement minus its own, times `l_smoothness`, over their number, added to its gradient.
/// With `Gx`, `Gy`, `Gz` at a node, `l_smoo: node(<x>,<y>,<z>): V=(..)` and `... DX=(..)` on
/// standard output (and each neighbour's with `DIAG_SHOW` and `DIAG_VERBOSE`).
fn gcam_smoothness_term_work(g: &Globals, out: &mut dyn Write, gcam: &mut Gcam, l_smoothness: f64) {
    if dzero(l_smoothness) {
        return;
    }
    let (h, d) = (gcam.height, gcam.depth);
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let verbose = g.gdiag & DIAG_SHOW != 0 && verbose_on(g);
    // the displacements in `double` of a chunk's columns padded with the clamped neighbours'
    // (gcam_slabs::Window): the 26 neighbours at fixed offsets, in FreeSurfer's order
    let work = |gcam: &Gcam, lo: i32, hi: i32| -> (Vec<[f32; 3]>, String) {
        let win = Window::new(gcam, lo, hi, |n| {
            [
                sse::sub64(n.x, n.origx),
                sse::sub64(n.y, n.origy),
                sse::sub64(n.z, n.origz),
            ]
        });
        let block = win.block();
        let mut v = Vec::with_capacity(((hi - lo) * h * d).max(0) as usize);
        let mut t = String::new();
        for x in lo..hi {
            for y in 0..h {
                for z in 0..d {
                    let n = gcam.node(x, y, z);
                    let i = win.index(x, y, z);
                    let Some([vx, vy, vz]) = win.get(i) else {
                        v.push(grad_of(n));
                        continue;
                    };
                    if x == gx && y == gy && z == gz {
                        let r = smoothness_at(gcam, x, y, z, l_smoothness, true, verbose, &mut t);
                        v.push(r.map_or(grad_of(n), |r| add_grad(n, r)));
                        continue;
                    }
                    let (mut dx, mut dy, mut dz) = (0.0f64, 0.0f64, 0.0f64);
                    let mut num = 0i32;
                    for (k, &o) in block.iter().enumerate() {
                        if k == 13 {
                            continue;
                        }
                        let Some([vnx, vny, vnz]) = win.get(i.wrapping_add_signed(o)) else {
                            continue;
                        };
                        dx = sse::add64(dx, sse::sub64(vnx, vx));
                        dy = sse::add64(dy, sse::sub64(vny, vy));
                        dz = sse::add64(dz, sse::sub64(vnz, vz));
                        num += 1;
                    }
                    if num != 0 {
                        let nf = f64::from(num);
                        dx = sse::div64(sse::mul64(dx, l_smoothness), nf);
                        dy = sse::div64(sse::mul64(dy, l_smoothness), nf);
                        dz = sse::div64(sse::mul64(dz, l_smoothness), nf);
                    }
                    v.push(add_grad(n, [dx, dy, dz]));
                }
            }
        }
        (v, t)
    };
    let hd = (h.max(0) * d.max(0)) as usize;
    slab_rounds(g.threads, gcam.width, gcam, work, |gcam, lo, _, (v, t)| {
        if !t.is_empty() {
            let _ = out.write_all(t.as_bytes());
        }
        let first = lo as usize * hd;
        for (n, [dx, dy, dz]) in gcam.nodes[first..first + v.len()].iter_mut().zip(v) {
            (n.dx, n.dy, n.dz) = (dx, dy, dz);
        }
    });
}

/// One node's smoothness term with its debugging lines (FreeSurfer's loop body; `None` for a
/// position-invalid node): the node at `Gx`, `Gy`, `Gz` takes this path.
#[allow(clippy::too_many_arguments)]
fn smoothness_at(
    gcam: &Gcam,
    x: i32,
    y: i32,
    z: i32,
    l_smoothness: f64,
    debug: bool,
    verbose: bool,
    t: &mut String,
) -> Option<[f64; 3]> {
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let n = gcam.node(x, y, z);
    if n.invalid == GCAM_POSITION_INVALID {
        return None;
    }
    let vx = sse::sub64(n.x, n.origx);
    let vy = sse::sub64(n.y, n.origy);
    let vz = sse::sub64(n.z, n.origz);
    let (mut dx, mut dy, mut dz) = (0.0f64, 0.0f64, 0.0f64);
    if debug {
        t.push_str(&format!(
            "l_smoo: node({x},{y},{z}): V=({},{},{})\n",
            fmt_f(vx, 2, 2),
            fmt_f(vy, 2, 2),
            fmt_f(vz, 2, 2)
        ));
    }
    let mut num = 0i32;
    for xk in -1..=1 {
        let xn = (x + xk).max(0).min(w - 1);
        for yk in -1..=1 {
            let yn = (y + yk).max(0).min(h - 1);
            for zk in -1..=1 {
                if xk == 0 && yk == 0 && zk == 0 {
                    continue;
                }
                let zn = (z + zk).max(0).min(d - 1);
                let nb = gcam.node(xn, yn, zn);
                if nb.invalid == GCAM_POSITION_INVALID {
                    continue;
                }
                let vnx = sse::sub64(nb.x, nb.origx);
                let vny = sse::sub64(nb.y, nb.origy);
                let vnz = sse::sub64(nb.z, nb.origz);
                dx = sse::add64(dx, sse::sub64(vnx, vx));
                dy = sse::add64(dy, sse::sub64(vny, vy));
                dz = sse::add64(dz, sse::sub64(vnz, vz));
                if debug && verbose {
                    t.push_str(&format!(
                        "\tnode({xn},{yn},{zn}): V=({},{},{}), DX=({},{},{})\n",
                        fmt_f(vnx, 2, 2),
                        fmt_f(vny, 2, 2),
                        fmt_f(vnz, 2, 2),
                        fmt_f(sse::sub64(vnx, vx), 2, 2),
                        fmt_f(sse::sub64(vny, vy), 2, 2),
                        fmt_f(sse::sub64(vnz, vz), 2, 2)
                    ));
                }
                num += 1;
            }
        }
    }
    if num != 0 {
        let nf = f64::from(num);
        dx = sse::div64(sse::mul64(dx, l_smoothness), nf);
        dy = sse::div64(sse::mul64(dy, l_smoothness), nf);
        dz = sse::div64(sse::mul64(dz, l_smoothness), nf);
    }
    if debug {
        t.push_str(&format!(
            "l_smoo: node({x},{y},{z}): DX=({},{},{})\n",
            fmt_f(dx, 2, 2),
            fmt_f(dy, 2, 2),
            fmt_f(dz, 2, 2)
        ));
    }
    Some([dx, dy, dz])
}

/// `GCAMN_SUB(a, b, v)`: `a - b` per axis in `double`, stored as `float`.
pub(crate) fn sub3(a: &GcamNode, b: &GcamNode) -> [f32; 3] {
    [
        sse::sub64(a.x, b.x) as f32,
        sse::sub64(a.y, b.y) as f32,
        sse::sub64(a.z, b.z) as f32,
    ]
}

/// `V3_CROSS_PRODUCT(a, b, c)` in `float`.
pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        sse::sub(sse::mul(a[1], b[2]), sse::mul(a[2], b[1])),
        sse::sub(sse::mul(a[2], b[0]), sse::mul(a[0], b[2])),
        sse::sub(sse::mul(a[0], b[1]), sse::mul(a[1], b[0])),
    ]
}

pub(crate) fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        sse::add(a[0], b[0]),
        sse::add(a[1], b[1]),
        sse::add(a[2], b[2]),
    ]
}

pub(crate) fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [sse::mul(a[0], s), sse::mul(a[1], s), sse::mul(a[2], s)]
}

/// `gcamJacobianTermAtNode(gcam, mri, l_jacobian, i, j, k, ..)`: the gradient of the Jacobian
/// energy at node `(i, j, k)` from the eight parallelepipeds it belongs to (four right-handed,
/// four left-handed; one past the grid's faces skipped, as one whose original area is 0 or one
/// with a position-invalid corner): each adds its cross products (all three for the node's own,
/// one for a neighbour's) times `invert * exp_k / orig_area / (1 + exp(min(exp_k * area /
/// orig_area, MAX_EXP)))` (in `float`), the sum times `l_jacobian`. With `Gx`, `Gy`, `Gz` at the
/// node, `l_jaco: node(<i>,<j>,<k>): area=.., orig_area=.., grad=(..)` on standard output.
#[allow(clippy::too_many_arguments)]
pub fn gcam_jacobian_term_at_node(
    libm: &Libm,
    gcam: &Gcam,
    l_jacobian: f64,
    i: i32,
    j: i32,
    k: i32,
    debug: Option<&mut String>,
) -> [f64; 3] {
    let uflow = AtomicBool::new(false);
    jacobian_term_at_node(libm, gcam, l_jacobian, i, j, k, debug, &uflow)
}

/// [`gcam_jacobian_term_at_node`], noting in `uflow` an `exp` that would set `errno` to `ERANGE`
/// (relay 71).
#[allow(clippy::too_many_arguments)]
fn jacobian_term_at_node(
    libm: &Libm,
    gcam: &Gcam,
    l_jacobian: f64,
    i: i32,
    j: i32,
    k: i32,
    debug: Option<&mut String>,
    uflow: &AtomicBool,
) -> [f64; 3] {
    if dzero(l_jacobian) {
        return [0.0; 3];
    }
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let mut grad = [0.0f32; 3];
    for n in 0..AREA_NEIGHBORS {
        // the parallelepiped's corner node and its three edges' ends
        let (c, ci, cj, ck, invert): ([i32; 3], [i32; 3], [i32; 3], [i32; 3], i32) = match n {
            0 => {
                if i + 1 >= w || j + 1 >= h || k + 1 >= d {
                    continue;
                }
                ([i, j, k], [i + 1, j, k], [i, j + 1, k], [i, j, k + 1], 1)
            }
            1 => {
                if i == 0 || j + 1 >= h || k + 1 >= d {
                    continue;
                }
                (
                    [i - 1, j, k],
                    [i, j, k],
                    [i - 1, j + 1, k],
                    [i - 1, j, k + 1],
                    1,
                )
            }
            2 => {
                if i + 1 >= w || j == 0 || k + 1 >= d {
                    continue;
                }
                (
                    [i, j - 1, k],
                    [i + 1, j - 1, k],
                    [i, j, k],
                    [i, j - 1, k + 1],
                    1,
                )
            }
            3 => {
                if i + 1 >= w || j + 1 >= h || k == 0 {
                    continue;
                }
                (
                    [i, j, k - 1],
                    [i + 1, j, k - 1],
                    [i, j + 1, k - 1],
                    [i, j, k],
                    1,
                )
            }
            4 => {
                if i == 0 || j == 0 || k == 0 {
                    continue;
                }
                ([i, j, k], [i - 1, j, k], [i, j - 1, k], [i, j, k - 1], -1)
            }
            5 => {
                if i + 1 >= w || j == 0 || k == 0 {
                    continue;
                }
                (
                    [i + 1, j, k],
                    [i, j, k],
                    [i + 1, j - 1, k],
                    [i + 1, j, k - 1],
                    -1,
                )
            }
            6 => {
                if i == 0 || j + 1 >= h || k == 0 {
                    continue;
                }
                (
                    [i, j + 1, k],
                    [i - 1, j + 1, k],
                    [i, j, k],
                    [i, j + 1, k - 1],
                    -1,
                )
            }
            _ => {
                if i == 0 || j == 0 || k + 1 >= d {
                    continue;
                }
                (
                    [i, j, k + 1],
                    [i - 1, j, k + 1],
                    [i, j - 1, k + 1],
                    [i, j, k],
                    -1,
                )
            }
        };
        let gn = gcam.node(c[0], c[1], c[2]);
        let gni = gcam.node(ci[0], ci[1], ci[2]);
        let gnj = gcam.node(cj[0], cj[1], cj[2]);
        let gnk = gcam.node(ck[0], ck[1], ck[2]);
        let (orig_area, area) = if invert > 0 {
            (f64::from(gn.orig_area1), f64::from(gn.area1))
        } else {
            (f64::from(gn.orig_area2), f64::from(gn.area2))
        };
        if fzero(orig_area) {
            continue;
        }
        if [gn, gni, gnj, gnk]
            .iter()
            .any(|x| x.invalid == GCAM_POSITION_INVALID)
        {
            continue;
        }
        let vi = sub3(gni, gn);
        let vj = sub3(gnj, gn);
        let vk = sub3(gnk, gn);
        // `float ratio = area / orig_area`
        let ratio = sse::div64(area, orig_area) as f32;
        let mut exponent = sse::mul64(gcam.exp_k, f64::from(ratio));
        if exponent > MAX_EXP {
            exponent = MAX_EXP;
        }
        // `float delta = (invert * exp_k / orig_area) * (1.0 / (1.0 + exp(exponent)))`
        let a = sse::div64(sse::mul64(f64::from(invert), gcam.exp_k), orig_area);
        let b = sse::div64(1.0, sse::add64(1.0, exp_errno(libm, exponent, uflow)));
        let delta = sse::mul64(a, b) as f32;
        let tmp = match n {
            0 | 4 => {
                let jxk = cross(vj, vk);
                let kxi = cross(vk, vi);
                let ixj = cross(vi, vj);
                let t = add3(ixj, jxk);
                let t = add3(kxi, t);
                scale3(t, -delta)
            }
            1 | 5 => scale3(cross(vj, vk), delta),
            2 | 6 => scale3(cross(vk, vi), delta),
            _ => scale3(cross(vi, vj), delta),
        };
        grad = add3(tmp, grad);
    }
    let out = [
        sse::mul64(l_jacobian, f64::from(grad[0])),
        sse::mul64(l_jacobian, f64::from(grad[1])),
        sse::mul64(l_jacobian, f64::from(grad[2])),
    ];
    if let Some(t) = debug {
        let n = gcam.node(i, j, k);
        t.push_str(&format!(
            "l_jaco: node({i},{j},{k}): area={}, orig_area={}, grad=({},{},{})\n",
            fmt_f(f64::from(n.area), 2, 4),
            fmt_f(f64::from(n.orig_area), 2, 4),
            fmt_f(out[0], 2, 3),
            fmt_f(out[1], 2, 3),
            fmt_f(out[2], 2, 3)
        ));
    }
    out
}

/// `gcamJacobianTerm`: the work below with its call counted, as gcamorph.h's `gcamJacobianTerm_nCalls` and
/// `gcamJacobianTerm_tsec` count it (`mri_ca_register` prints them; relay 68 of track A).
pub fn gcam_jacobian_term(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    l_jacobian: f64,
    ratio_thresh: f64,
) {
    let calls_t = std::time::Instant::now();
    if dzero(l_jacobian) {
        return gcam_jacobian_term_work(g, out, err, gcam, l_jacobian, ratio_thresh);
    }
    gcam_jacobian_term_work(g, out, err, gcam, l_jacobian, ratio_thresh);
    g.gcam_calls.add(gcam_call::JACOBIAN_TERM, calls_t);
}

/// `gcamJacobianTerm(gcam, mri, l_jacobian, ratio_thresh)`: nothing when the coefficient is 0
/// (`DZERO`). With `DIAG_VERBOSE`, `  <n> nodes compressed more than <t>` on standard output (the
/// nodes not position-invalid whose area over a non-zero original area is below `ratio_thresh`);
/// a grid narrower than 4 prints `<file>:2628 width:<w> too small for parallelism` on standard
/// error once per process. Then each node not position-invalid adds
/// [`gcam_jacobian_term_at_node`] to its gradient. FreeSurfer's limit on a gradient much larger
/// than the largest gradient so far (`jac_scale` times it, for norms above 1) never applies in
/// its OpenMP build: the largest gradient is always read as 0 (FS-1401, kept: both modes).
fn gcam_jacobian_term_work(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    l_jacobian: f64,
    ratio_thresh: f64,
) {
    if dzero(l_jacobian) {
        return;
    }
    if verbose_on(g) {
        let mut num = 0;
        for n in &gcam.nodes {
            if n.invalid == GCAM_POSITION_INVALID || fzero(f64::from(n.orig_area)) {
                continue;
            }
            if sse::div64(f64::from(n.area), f64::from(n.orig_area)) < ratio_thresh {
                num += 1;
            }
        }
        let _ = writeln!(
            out,
            "  {num} nodes compressed more than {}",
            fmt_f(ratio_thresh, 2, 2)
        );
    }
    if gcam.width < 4 && !g.gcam_jacterm_width_reported {
        g.gcam_jacterm_width_reported = true;
        let _ = writeln!(
            err,
            "{BUILD_ROOT}/utils/gcamorph.cpp:2628 width:{} too small for parallelism",
            gcam.width
        );
    }
    let libm = Libm::quiet(g.mode());
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let uflow = AtomicBool::new(false);
    per_node(g.threads, out, gcam, |view, i, j, k, t| {
        let n = view.node(i, j, k);
        if n.invalid == GCAM_POSITION_INVALID {
            return grad_of(n);
        }
        let debug = (i == gx && j == gy && k == gz).then_some(t);
        add_grad(
            n,
            jacobian_term_at_node(&libm, view, l_jacobian, i, j, k, debug, &uflow),
        )
    });
    // an `exp` that underflowed sets `errno` (the one-thread answer for any thread count)
    if uflow.into_inner() {
        g.errno = ERANGE;
    }
}

/// `MAX_ERROR` (gcamorph.cpp's log-likelihood term).
const MAX_ERROR: f32 = 1000.0;

/// `FSIGN(f)`: -1 below 0, else 1.
fn fsign(f: f32) -> f32 {
    if f < 0.0 { -1.0 } else { 1.0 }
}

/// A hasher of `f32` bits for the memo of inverse variances: one multiplication (relay 66: speed
/// only; the standard hasher cost about 15 % of the term).
#[derive(Default)]
struct BitsHasher(u64);

impl Hasher for BitsHasher {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(8) ^ u64::from(b)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (self.0 ^ u64::from(v)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

/// `MatrixMultiply` of 1 x 1 matrices (`float`, the sum from 0).
fn mul1(a: f32, b: f32) -> f32 {
    sse::add(0.0, sse::mul(a, b))
}

/// [`gcam_log_likelihood_term_work`] of several inputs (relay 71), node by node in FreeSurfer's
/// order on the calling thread (one answer for any thread count): each input sampled at the node's
/// position as `float`s (`load_vals`), the class's means and the inverse of its covariance
/// (`MatrixInverse`; without a class, zero means and the identity over `MIN_VAR`), each input's
/// normalised gradient of the smoothed volume (`MRIsampleVolumeGradientFrame`: central
/// differences of trilinear samples a voxel away) as a column of a 3 x inputs matrix, each mean
/// less the input's value (at most 1000 either way), times the inverse covariance; an unknown
/// label whose inputs are all 0 keeps at most 0.5 in the first element; the gradient matrix times
/// it, added to the node's gradient times the coefficient (`MatrixMultiply`'s `float`s).
#[allow(clippy::too_many_arguments)]
fn ll_term_inputs(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    mri_smooth: &Mri,
    l_log_likelihood: f64,
) -> Result<(), Fatal> {
    let ni = gcam.ninputs;
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let labels = NodeLabels::new(gcam, g.threads);
    let (xs, ys, zs) = (
        f64::from(mri_smooth.vg.xsize),
        f64::from(mri_smooth.vg.ysize),
        f64::from(mri_smooth.vg.zsize),
    );
    let new_matrix = |g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write, r, c| {
        matrix_alloc(g, out, err, r, c, MATRIX_REAL).map(|m| m.expect("a small matrix"))
    };
    let mut del = new_matrix(g, out, err, 3, ni)?;
    let mut vals = vec![0f32; ni.max(0) as usize];
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                if n.invalid == GCAM_POSITION_INVALID
                    || n.status & (GCAM_IGNORE_LIKELIHOOD | GCAM_NEVER_USE_LIKELIHOOD) != 0
                    || (is_unknown(n.label) && labels.uniform(n.label, x, y, z))
                {
                    continue;
                }
                let (nx, ny, nz) = (n.x, n.y, n.z);
                let (px, py, pz) = (nx as f32, ny as f32, nz as f32);
                for (k, v) in vals.iter_mut().enumerate() {
                    let mut d = 0.0f64;
                    sample_volume_frame(
                        g,
                        err,
                        mri,
                        f64::from(px),
                        f64::from(py),
                        f64::from(pz),
                        k as i32,
                        &mut d,
                    );
                    *v = d as f32;
                }
                let gcr = n.gc;
                let (mut means, inv) = match gcr {
                    Some(r) => {
                        let gc = gc_of(gca, r);
                        let means = load_mean_vector(g, out, err, gc, ni)?.expect("the means");
                        let Some(inv) =
                            load_inverse_covariance_matrix(g, out, err, &gc.covars, ni)?
                        else {
                            log::error_exit(
                                g,
                                err,
                                ERROR_BADPARM,
                                "gcamLogLikelihoodTerm: a singular class covariance is not ported yet (larmorx)",
                            )?;
                            return Ok(());
                        };
                        (means, inv)
                    }
                    None => {
                        let means = new_matrix(g, out, err, ni, 1)?;
                        let Ret::New(id) = matrix_identity(g, out, err, ni, None)? else {
                            unreachable!("a small identity");
                        };
                        let inv = match matrix_scalar_mul(
                            g,
                            out,
                            err,
                            &id,
                            (1.0f64 / GCAM_MIN_VAR) as f32,
                            None,
                        )? {
                            Ret::New(m) => m,
                            _ => unreachable!("a small product"),
                        };
                        (means, inv)
                    }
                };
                let (mut dx, mut dy, mut dz) = (0.0f64, 0.0f64, 0.0f64);
                for k in 0..ni {
                    let mut s = [0.0f64; 6];
                    let s6 = [
                        (nx + 1.0, ny, nz),
                        (nx - 1.0, ny, nz),
                        (nx, ny + 1.0, nz),
                        (nx, ny - 1.0, nz),
                        (nx, ny, nz + 1.0),
                        (nx, ny, nz - 1.0),
                    ];
                    for (j, p) in s6.iter().enumerate() {
                        sample_volume_frame(g, err, mri_smooth, p.0, p.1, p.2, k, &mut s[j]);
                    }
                    dx = sse::div64(sse::sub64(s[0], s[1]), sse::mul64(2.0, xs));
                    dy = sse::div64(sse::sub64(s[2], s[3]), sse::mul64(2.0, ys));
                    dz = sse::div64(sse::sub64(s[4], s[5]), sse::mul64(2.0, zs));
                    let norm = sse::add64(
                        sse::add64(sse::mul64(dx, dx), sse::mul64(dy, dy)),
                        sse::mul64(dz, dz),
                    )
                    .sqrt();
                    if !fzero(norm) {
                        dx = sse::div64(dx, norm);
                        dy = sse::div64(dy, norm);
                        dz = sse::div64(dz, norm);
                    }
                    del.set_relt(1, k + 1, dx as f32);
                    del.set_relt(2, k + 1, dy as f32);
                    del.set_relt(3, k + 1, dz as f32);
                    let mut e = sse::sub(means.relt(k + 1, 1), vals[k as usize]);
                    if e.abs() > MAX_ERROR {
                        e = sse::mul(MAX_ERROR, fsign(e));
                    }
                    means.set_relt(k + 1, 1, e);
                }
                // MatrixMultiply(m_inv_cov, v_means, v_means): FreeSurfer copies v_means first
                let src = means.clone();
                matrix_multiply(g, out, err, Some(&inv), Some(&src), Some(&mut means))?;
                let debug = x == gx && y == gy && z == gz;
                if is_unknown(n.label) && vals.iter().all(|&v| fzero(f64::from(v))) {
                    if debug {
                        let _ = writeln!(
                            out,
                            "discounting unknown label at ({x}, {y}, {z}) due to skull strip difference"
                        );
                    }
                    if means.relt(1, 1) > 0.5 {
                        means.set_relt(1, 1, 0.5);
                    }
                }
                let Ret::New(grad) = matrix_multiply(g, out, err, Some(&del), Some(&means), None)?
                else {
                    unreachable!("a 3 x 1 product");
                };
                let add = |d: f32, gr: f32| {
                    sse::add64(f64::from(d), sse::mul64(l_log_likelihood, f64::from(gr))) as f32
                };
                let nd = gcam.node_mut(x, y, z);
                nd.dx = add(nd.dx, grad.relt(1, 1));
                nd.dy = add(nd.dy, grad.relt(2, 1));
                nd.dz = add(nd.dz, grad.relt(3, 1));
                if debug {
                    let (ndx, ndy, ndz) = (nd.dx, nd.dy, nd.dz);
                    let (m, sd) = match gcr {
                        Some(r) => {
                            let gc = gc_of(gca, r);
                            let d = covariance_determinant(g, out, err, &gc.covars, ni)?;
                            (f64::from(gc.means[0]), d.sqrt())
                        }
                        None => (0.0, 0.0),
                    };
                    let _ = writeln!(
                        out,
                        "ll_like: node({x},{y},{z})-->vox({},{},{}): dI=({},{},{}), grad=({},{},{}), node {}+-{}, MRI={}",
                        fmt_f(dx, 2, 0),
                        fmt_f(dy, 2, 0),
                        fmt_f(dz, 2, 0),
                        fmt_f(nx, 2, 1),
                        fmt_f(ny, 2, 1),
                        fmt_f(nz, 2, 1),
                        fmt_f(f64::from(ndx), 2, 2),
                        fmt_f(f64::from(ndy), 2, 2),
                        fmt_f(f64::from(ndz), 2, 2),
                        fmt_f(m, 2, 2),
                        fmt_f(sd, 2, 2),
                        fmt_f(f64::from(vals[0]), 2, 1)
                    );
                }
            }
        }
    }
    Ok(())
}

/// `gcamLogLikelihoodTerm`: the work below with its call counted, as gcamorph.h's `gcamLogLikelihoodTerm_nCalls` and
/// `gcamLogLikelihoodTerm_tsec` count it (`mri_ca_register` prints them; relay 68 of track A).
#[allow(clippy::too_many_arguments)]
pub fn gcam_log_likelihood_term(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    mri_smooth: &Mri,
    l_log_likelihood: f64,
) -> Result<(), Fatal> {
    let calls_t = std::time::Instant::now();
    if dzero(l_log_likelihood) {
        return gcam_log_likelihood_term_work(
            g,
            out,
            err,
            gcam,
            gca,
            mri,
            mri_smooth,
            l_log_likelihood,
        );
    }
    gcam_log_likelihood_term_work(g, out, err, gcam, gca, mri, mri_smooth, l_log_likelihood)?;
    g.gcam_calls.add(gcam_call::LL_TERM, calls_t);
    Ok(())
}

/// `gcamLogLikelihoodTerm(gcam, mri, mri_smooth, l_log_likelihood)` (one input): nothing when the
/// coefficient is 0 (`DZERO`). For each node not position-invalid, not ignoring the likelihood,
/// and not an unknown label whose whole 3 x 3 x 3 block shares its label: the input's value at
/// the node (`load_vals`), the smoothed input's gradient there (`MRIsampleVolumeGradientFrame`,
/// central differences of trilinear samples, normalised unless its norm is 0 by `FZERO`), the
/// class's mean minus the value (limited to +-1000) times the class's inverse variance
/// (`MatrixInverse`; without a class 0 times 1/4), for an unknown label at a value of 0 at most 0.5
/// (a skull-strip difference); the gradient times it times `l_log_likelihood` added to the node's
/// (in `float` through `double`). With `Gx`, `Gy`, `Gz` at a node, `discounting unknown label ...`
/// and `ll_like: node(..)-->vox(..): dI=(..), grad=(..), node <m>+-<s>, MRI=<v>` on standard
/// output (FreeSurfer prints the gradient as `vox` and the position as `dI`). Several inputs end
/// the program as not ported yet.
#[allow(clippy::too_many_arguments)]
fn gcam_log_likelihood_term_work(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    mri_smooth: &Mri,
    l_log_likelihood: f64,
) -> Result<(), Fatal> {
    if dzero(l_log_likelihood) {
        return Ok(());
    }
    if gcam.ninputs != 1 {
        return ll_term_inputs(g, out, err, gcam, gca, mri, mri_smooth, l_log_likelihood);
    }
    // each class variance's inverse (`MatrixInverse` of the 1 x 1 covariance), once per value
    let mut inverse: HashMap<u32, f32, BuildHasherDefault<BitsHasher>> = HashMap::default();
    // the variances in the nodes' order of first appearance, found on the run's threads (each
    // part's in its order, then the parts in order: relay 70, speed only)
    let firsts = parts(g.threads, &gcam.nodes, 1, |_, part| {
        let mut seen: HashSet<u32, BuildHasherDefault<BitsHasher>> = HashSet::default();
        let mut order = Vec::new();
        for n in part {
            if let Some(r) = n.gc {
                let var = gc_of(gca, r).covars[0];
                if seen.insert(var.to_bits()) {
                    order.push(var);
                }
            }
        }
        order
    });
    for var in firsts.into_iter().flatten() {
        if let std::collections::hash_map::Entry::Vacant(e) = inverse.entry(var.to_bits()) {
            match load_inverse_covariance_matrix(g, out, err, &[var], 1)? {
                Some(m) => {
                    e.insert(m.relt(1, 1));
                }
                None => {
                    log::error_exit(
                        g,
                        err,
                        ERROR_BADPARM,
                        "gcamLogLikelihoodTerm: a singular class covariance is not ported yet (larmorx)",
                    )?;
                }
            }
        }
    }
    let inv_none = sse::mul(1.0, (1.0f64 / GCAM_MIN_VAR) as f32);
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let bytes = VolumeSampler::new(mri);
    let smooth_bytes = VolumeSampler::new(mri_smooth);
    let labels = NodeLabels::new(gcam, g.threads);
    let labels = &labels;
    let (xs, ys, zs) = (
        f64::from(mri_smooth.vg.xsize),
        f64::from(mri_smooth.vg.ysize),
        f64::from(mri_smooth.vg.zsize),
    );
    // one node's gradient term (`None`: skipped; `Err`: a sample needs the program's state)
    let node_term = |view: &Gcam,
                     x: i32,
                     y: i32,
                     z: i32,
                     sample: &mut dyn FnMut(&Mri, f64, f64, f64) -> Option<f64>,
                     t: &mut String|
     -> Result<Option<[f32; 3]>, ()> {
        let n = view.node(x, y, z);
        if n.invalid == GCAM_POSITION_INVALID
            || n.status & (GCAM_IGNORE_LIKELIHOOD | GCAM_NEVER_USE_LIKELIHOOD) != 0
            || (is_unknown(n.label) && labels.uniform(n.label, x, y, z))
        {
            return Ok(None);
        }
        let (px, py, pz) = (n.x as f32, n.y as f32, n.z as f32);
        let val = sample(mri, f64::from(px), f64::from(py), f64::from(pz)).ok_or(())? as f32;
        let (mut mean, inv) = match n.gc {
            Some(r) => {
                let gc = gc_of(gca, r);
                (gc.means[0], inverse[&gc.covars[0].to_bits()])
            }
            None => (0.0f32, inv_none),
        };
        let s6 = [
            (n.x + 1.0, n.y, n.z),
            (n.x - 1.0, n.y, n.z),
            (n.x, n.y + 1.0, n.z),
            (n.x, n.y - 1.0, n.z),
            (n.x, n.y, n.z + 1.0),
            (n.x, n.y, n.z - 1.0),
        ];
        let mut s = [0.0f64; 6];
        for (k, p) in s6.iter().enumerate() {
            s[k] = sample(mri_smooth, p.0, p.1, p.2).ok_or(())?;
        }
        let mut dx = sse::div64(sse::sub64(s[0], s[1]), sse::mul64(2.0, xs));
        let mut dy = sse::div64(sse::sub64(s[2], s[3]), sse::mul64(2.0, ys));
        let mut dz = sse::div64(sse::sub64(s[4], s[5]), sse::mul64(2.0, zs));
        let norm = sse::add64(
            sse::add64(sse::mul64(dx, dx), sse::mul64(dy, dy)),
            sse::mul64(dz, dz),
        )
        .sqrt();
        if !fzero(norm) {
            dx = sse::div64(dx, norm);
            dy = sse::div64(dy, norm);
            dz = sse::div64(dz, norm);
        }
        let del = [dx as f32, dy as f32, dz as f32];
        mean = sse::sub(mean, val);
        if mean.abs() > MAX_ERROR {
            mean = sse::mul(MAX_ERROR, fsign(mean));
        }
        let mut v = mul1(inv, mean);
        let debug = x == gx && y == gy && z == gz;
        if is_unknown(n.label) && fzero(f64::from(val)) {
            if debug {
                t.push_str(&format!(
                    "discounting unknown label at ({x}, {y}, {z}) due to skull strip difference\n"
                ));
            }
            if v > 0.5 {
                v = 0.5;
            }
        }
        let grad = [mul1(del[0], v), mul1(del[1], v), mul1(del[2], v)];
        let add = |d: f32, gr: f32| {
            sse::add64(f64::from(d), sse::mul64(l_log_likelihood, f64::from(gr))) as f32
        };
        let new = [add(n.dx, grad[0]), add(n.dy, grad[1]), add(n.dz, grad[2])];
        if debug {
            let (m, sd) = n.gc.map_or((0.0, 0.0), |r| {
                let gc = gc_of(gca, r);
                (f64::from(gc.means[0]), f64::from(gc.covars[0]).sqrt())
            });
            t.push_str(&format!(
                "ll_like: node({x},{y},{z})-->vox({},{},{}): dI=({},{},{}), grad=({},{},{}), node {}+-{}, MRI={}\n",
                fmt_f(dx, 2, 0),
                fmt_f(dy, 2, 0),
                fmt_f(dz, 2, 0),
                fmt_f(n.x, 2, 1),
                fmt_f(n.y, 2, 1),
                fmt_f(n.z, 2, 1),
                fmt_f(f64::from(new[0]), 2, 2),
                fmt_f(f64::from(new[1]), 2, 2),
                fmt_f(f64::from(new[2]), 2, 2),
                fmt_f(m, 2, 2),
                fmt_f(sd, 2, 2),
                fmt_f(f64::from(val), 2, 1)
            ));
        }
        Ok(Some(new))
    };
    let fast = |view: &Gcam, x: i32, y: i32, z: i32, t: &mut String| {
        let mut sample = |m: &Mri, px: f64, py: f64, pz: f64| {
            let b = if std::ptr::eq(m, mri) {
                bytes
            } else {
                smooth_bytes
            };
            b.and_then(|b| b.try_sample(m, px, py, pz, 0))
        };
        node_term(view, x, y, z, &mut sample, t)
    };
    let (h, d) = (gcam.height.max(0), gcam.depth.max(0));
    let hd = (h * d) as usize;
    // each node's new gradient (`Err`: a sample past the fast readers)
    let work = |view: &Gcam, lo: i32, hi: i32| {
        let mut v: Vec<Result<[f32; 3], ()>> = Vec::with_capacity((hi - lo) as usize * hd);
        let mut t = String::new();
        let mut text = String::new();
        for x in lo..hi {
            for y in 0..h {
                for z in 0..d {
                    text.clear();
                    let r = fast(view, x, y, z, &mut text);
                    if r.is_ok() {
                        t.push_str(&text);
                    }
                    v.push(r.map(|r| r.unwrap_or_else(|| grad_of(view.node(x, y, z)))));
                }
            }
        }
        (v, t)
    };
    slab_rounds(g.threads, gcam.width, gcam, work, |gcam, lo, _, (v, t)| {
        if !t.is_empty() {
            let _ = out.write_all(t.as_bytes());
        }
        let first = lo as usize * hd;
        for (k, r) in v.into_iter().enumerate() {
            let new = match r {
                Ok(new) => Some(new),
                Err(()) => {
                    // FreeSurfer's samplers with the program's state
                    let i = (first + k) as i32;
                    let (x, y, z) = (i / (h * d), (i / d) % h, i % d);
                    let mut text = String::new();
                    let mut sample = |m: &Mri, px: f64, py: f64, pz: f64| {
                        let mut v = 0.0f64;
                        sample_volume_frame(g, err, m, px, py, pz, 0, &mut v);
                        Some(v)
                    };
                    let r = node_term(gcam, x, y, z, &mut sample, &mut text).unwrap_or(None);
                    let _ = out.write_all(text.as_bytes());
                    r
                }
            };
            if let Some([dx, dy, dz]) = new {
                let n = &mut gcam.nodes[first + k];
                (n.dx, n.dy, n.dz) = (dx, dy, dz);
            }
        }
    });
    Ok(())
}
