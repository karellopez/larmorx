// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The gradient's terms of `mri_ca_register`'s registration (track A's relay 64; wave 3.3): from
//! gcamorph.cpp `gcamSmoothnessTerm` (6000), `gcamJacobianTerm` (2558) and
//! `gcamJacobianTermAtNode` (2785).
//!
//! Each term adds to every node's gradient (`dx`, `dy`, `dz`, `float`) a value computed from the
//! nodes' positions and metric properties, which the term does not change: FreeSurfer runs the
//! nodes on its threads (`assume_reproducible`), each writing only its own node; here the values
//! are computed on the call's threads from the unchanged nodes, then added in order. Defect
//! FS-1401 (`larmorx_core::defects`; `docs/findings/freesurfer-mri-ca-register.md`): the
//! Jacobian term's clipping never happens in the official build.

use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{BUILD_ROOT, DIAG_SHOW, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::sse;

use crate::gcam::{GCAM_POSITION_INVALID, Gcam, GcamNode};

/// `jac_scale` (gcamorph.cpp 2557).
pub const JAC_SCALE: f32 = 10.0;
/// `AREA_NEIGHBORS`.
const AREA_NEIGHBORS: usize = 8;

/// `MAX_EXP` (gcamorph.cpp 234).
const MAX_EXP: f64 = 200.0;

fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

fn dzero(x: f64) -> bool {
    x.abs() < f64::EPSILON
}

/// The values of `f(x, y, z)` for every node (x slowest), computed on `threads` threads in slabs
/// of `x`, with the text each printed (written in node order).
fn per_node<T: Send + Default + Clone>(
    threads: usize,
    out: &mut dyn Write,
    gcam: &Gcam,
    f: impl Fn(i32, i32, i32, &mut String) -> T + Sync,
) -> Vec<T> {
    let (w, h, d) = (gcam.width.max(0), gcam.height.max(0), gcam.depth.max(0));
    let slab = |x: i32| {
        let mut v = Vec::with_capacity((h * d) as usize);
        let mut t = String::new();
        for y in 0..h {
            for z in 0..d {
                v.push(f(x, y, z, &mut t));
            }
        }
        (v, t)
    };
    let nt = threads.clamp(1, 64).min(w.max(1) as usize);
    let parts: Vec<(Vec<T>, String)> = if nt <= 1 {
        (0..w).map(slab).collect()
    } else {
        let xs: Vec<i32> = (0..w).collect();
        let per = xs.len().div_ceil(nt);
        let slab = &slab;
        std::thread::scope(|sc| {
            let hs: Vec<_> = xs
                .chunks(per)
                .map(|c| sc.spawn(move || c.iter().map(|&x| slab(x)).collect::<Vec<_>>()))
                .collect();
            hs.into_iter()
                .flat_map(|h| h.join().expect("a gradient thread"))
                .collect()
        })
    };
    let mut all = Vec::with_capacity((w * h * d) as usize);
    for (v, t) in parts {
        if !t.is_empty() {
            let _ = out.write_all(t.as_bytes());
        }
        all.extend(v);
    }
    all
}

/// `gcamClearGradient(gcam)`: every node's gradient 0.
pub fn gcam_clear_gradient(gcam: &mut Gcam) {
    for n in &mut gcam.nodes {
        n.dx = 0.0;
        n.dy = 0.0;
        n.dz = 0.0;
    }
}

/// `node->dx += d` for a `double` `d`: the `float` widened, the sum narrowed.
fn add_grad(n: &mut GcamNode, d: [f64; 3]) {
    n.dx = sse::add64(f64::from(n.dx), d[0]) as f32;
    n.dy = sse::add64(f64::from(n.dy), d[1]) as f32;
    n.dz = sse::add64(f64::from(n.dz), d[2]) as f32;
}

/// `gcamSmoothnessTerm(gcam, mri, l_smoothness)`: nothing when the coefficient is 0 (`DZERO`).
/// Each node not position-invalid moves towards its neighbours' displacements: the sum over its
/// 26 neighbours (indices clamped to the grid, position-invalid ones skipped) of their
/// displacement minus its own, times `l_smoothness`, over their number, added to its gradient.
/// With `Gx`, `Gy`, `Gz` at a node, `l_smoo: node(<x>,<y>,<z>): V=(..)` and `... DX=(..)` on
/// standard output (and each neighbour's with `DIAG_SHOW` and `DIAG_VERBOSE`).
pub fn gcam_smoothness_term(g: &Globals, out: &mut dyn Write, gcam: &mut Gcam, l_smoothness: f64) {
    if dzero(l_smoothness) {
        return;
    }
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let verbose = g.gdiag & DIAG_SHOW != 0 && verbose_on(g);
    let view: &Gcam = gcam;
    let deltas = per_node(g.threads, out, view, |x, y, z, t| {
        let n = view.node(x, y, z);
        if n.invalid == GCAM_POSITION_INVALID {
            return None;
        }
        let debug = x == gx && y == gy && z == gz;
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
                    let nb = view.node(xn, yn, zn);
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
    });
    for (n, d) in gcam.nodes.iter_mut().zip(deltas) {
        if let Some(d) = d {
            add_grad(n, d);
        }
    }
}

/// `GCAMN_SUB(a, b, v)`: `a - b` per axis in `double`, stored as `float`.
fn sub3(a: &GcamNode, b: &GcamNode) -> [f32; 3] {
    [
        sse::sub64(a.x, b.x) as f32,
        sse::sub64(a.y, b.y) as f32,
        sse::sub64(a.z, b.z) as f32,
    ]
}

/// `V3_CROSS_PRODUCT(a, b, c)` in `float`.
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        sse::sub(sse::mul(a[1], b[2]), sse::mul(a[2], b[1])),
        sse::sub(sse::mul(a[2], b[0]), sse::mul(a[0], b[2])),
        sse::sub(sse::mul(a[0], b[1]), sse::mul(a[1], b[0])),
    ]
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [sse::add(a[0], b[0]), sse::add(a[1], b[1]), sse::add(a[2], b[2])]
}

fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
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
                ([i - 1, j, k], [i, j, k], [i - 1, j + 1, k], [i - 1, j, k + 1], 1)
            }
            2 => {
                if i + 1 >= w || j == 0 || k + 1 >= d {
                    continue;
                }
                ([i, j - 1, k], [i + 1, j - 1, k], [i, j, k], [i, j - 1, k + 1], 1)
            }
            3 => {
                if i + 1 >= w || j + 1 >= h || k == 0 {
                    continue;
                }
                ([i, j, k - 1], [i + 1, j, k - 1], [i, j + 1, k - 1], [i, j, k], 1)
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
                ([i + 1, j, k], [i, j, k], [i + 1, j - 1, k], [i + 1, j, k - 1], -1)
            }
            6 => {
                if i == 0 || j + 1 >= h || k == 0 {
                    continue;
                }
                ([i, j + 1, k], [i - 1, j + 1, k], [i, j, k], [i, j + 1, k - 1], -1)
            }
            _ => {
                if i == 0 || j == 0 || k + 1 >= d {
                    continue;
                }
                ([i, j, k + 1], [i - 1, j, k + 1], [i, j - 1, k + 1], [i, j, k], -1)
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
        let b = sse::div64(1.0, sse::add64(1.0, libm.exp(exponent)));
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

/// `gcamJacobianTerm(gcam, mri, l_jacobian, ratio_thresh)`: nothing when the coefficient is 0
/// (`DZERO`). With `DIAG_VERBOSE`, `  <n> nodes compressed more than <t>` on standard output (the
/// nodes not position-invalid whose area over a non-zero original area is below `ratio_thresh`);
/// a grid narrower than 4 prints `<file>:2628 width:<w> too small for parallelism` on standard
/// error once per process. Then each node not position-invalid adds
/// [`gcam_jacobian_term_at_node`] to its gradient. FreeSurfer's limit on a gradient much larger
/// than the largest gradient so far (`jac_scale` times it, for norms above 1) never applies in
/// its OpenMP build: the largest gradient is always read as 0 (FS-1401, kept: both modes).
pub fn gcam_jacobian_term(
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
    let view: &Gcam = gcam;
    let deltas = per_node(g.threads, out, view, |i, j, k, t| {
        if view.node(i, j, k).invalid == GCAM_POSITION_INVALID {
            return None;
        }
        let debug = (i == gx && j == gy && k == gz).then_some(t);
        Some(gcam_jacobian_term_at_node(
            &libm, view, l_jacobian, i, j, k, debug,
        ))
    });
    for (n, d) in gcam.nodes.iter_mut().zip(deltas) {
        if let Some(d) = d {
            add_grad(n, d);
        }
    }
}
