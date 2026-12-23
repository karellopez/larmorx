// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The energies and gradient terms of the registration that only an option of `mri_ca_register`
//! weighs (track A's relay 84), from `gcamorph.cpp`: `-dist` (`gcamDistanceEnergy` 2487,
//! `gcamDistanceTerm` 2403: the nodes' distances to their neighbours kept as they were), `-area`
//! (`gcamAreaEnergy` 3862, `gcamAreaTerm` 2712, `gcamAreaTermAtNode` 3252: the nodes' volumes kept),
//! `-map` (`gcamMapEnergy` 9269, `gcamMapTerm` 9117: the input's likelihood under every class of a
//! node's atlas position) and `-likelihood` (`gcamLikelihoodTerm`: the blurred distance of the
//! input's neighbourhood to the node's class; its energy is the log-likelihood's).
//!
//! FreeSurfer runs these on one thread (`gcamMapTerm`'s loop is parallel only in its experimental
//! mode); the distance and area ones run on the call's threads here, each node's value from the
//! unchanged morph and the sums in the nodes' order: the same bits.

use std::io::Write;
use std::sync::atomic::AtomicBool;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cscan::ERANGE;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::DIAG_SHOW;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::conv::{mri_convolve_gaussian, mri_gaussian1d};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc_sequence};
use larmorx_freesurfer_mri::voxel::{
    mri_get_vox_dx, mri_get_vox_dy, mri_get_vox_dz, mri_get_vox_val, mri_set_vox_val,
};
use larmorx_freesurfer_volume::arith::{Pair, mri_extract_into};
use larmorx_freesurfer_volume::deriv::sample_volume_gradient_frame;
use larmorx_freesurfer_volume::resize::mri_change_type;

use crate::covar::{covariance_determinant, load_inverse_covariance_matrix, load_mean_vector};
use crate::gca::{Gca, gca_prior_to_node};
use crate::gcam::{GCAM_POSITION_INVALID, Gcam, GcamNode, cma_label_to_name};
use crate::gcam_energy::{GCAM_IGNORE_LIKELIHOOD, GCAM_NEVER_USE_LIKELIHOOD};
use crate::gcam_init::gc_of;
use crate::gcam_slabs::slab_rounds;
use crate::gcam_terms::{add_grad, add3, cross, dzero, fzero, grad_of, per_node, scale3, sub3};
use crate::gcam_ventricles::conditional_density;
use crate::samples::{gca_find_gc, load_vals};

/// `GCAM_IGNORE_DISTANCES`, `GCAM_DISCOUNT_LIKELIHOOD` (`gcamorph.h`): no function ported sets them.
const GCAM_IGNORE_DISTANCES: i32 = 0x0020;
const GCAM_DISCOUNT_LIKELIHOOD: i32 = 0x0040;

/// The length of `(dx, dy, dz)`.
fn length(d: [f64; 3]) -> f64 {
    sse::add64(
        sse::add64(sse::mul64(d[0], d[0]), sse::mul64(d[1], d[1])),
        sse::mul64(d[2], d[2]),
    )
    .sqrt()
}

/// A node's 26 neighbours in FreeSurfer's order (the indices clamped to the grid; the invalid ones
/// left out): the offset between them as they were (`orig`) and as they are, and each one's length.
fn neighbours(
    gcam: &Gcam,
    [x, y, z]: [i32; 3],
    n: &GcamNode,
    mut each: impl FnMut(f64, [f64; 3], f64),
) {
    for xk in -1..=1 {
        for yk in -1..=1 {
            for zk in -1..=1 {
                if (xk, yk, zk) == (0, 0, 0) {
                    continue;
                }
                let at = |v: i32, k: i32, n: i32| (v + k).max(0).min(n - 1);
                let m = gcam.node(
                    at(x, xk, gcam.width),
                    at(y, yk, gcam.height),
                    at(z, zk, gcam.depth),
                );
                if m.invalid != 0 {
                    continue;
                }
                let was = [
                    sse::sub64(n.origx, m.origx),
                    sse::sub64(n.origy, m.origy),
                    sse::sub64(n.origz, m.origz),
                ];
                let is = [
                    sse::sub64(n.x, m.x),
                    sse::sub64(n.y, m.y),
                    sse::sub64(n.z, m.z),
                ];
                each(length(was), is, length(is));
            }
        }
    }
}

fn no_distances(n: &GcamNode) -> bool {
    n.invalid == GCAM_POSITION_INVALID || n.status & GCAM_IGNORE_DISTANCES != 0
}

/// The sum over every node, in their order from one accumulator, of what `f` gives (`None`: nothing),
/// with the texts it prints: the values on the call's threads.
fn sum_nodes(
    threads: usize,
    out: &mut dyn Write,
    gcam: &Gcam,
    f: impl Fn(&Gcam, [i32; 3], &mut String) -> Option<f64> + Sync,
) -> f64 {
    let mut sum = 0.0f64;
    let work = |(): &(), lo: i32, hi: i32| {
        let (mut v, mut t) = (Vec::new(), String::new());
        for x in lo..hi {
            for y in 0..gcam.height {
                for z in 0..gcam.depth {
                    v.extend(f(gcam, [x, y, z], &mut t));
                }
            }
        }
        (v, t)
    };
    slab_rounds(threads, gcam.width, &mut (), work, |(), _, _, (v, t)| {
        let _ = out.write_all(t.as_bytes());
        for e in v {
            sum = sse::add64(sum, e);
        }
    });
    sum
}

/// `gcamDistanceEnergy(gcam, mri)`: over the nodes, the squared differences of their distances to
/// their neighbours from what they were.
pub fn gcam_distance_energy(g: &Globals, out: &mut dyn Write, gcam: &Gcam) -> f64 {
    let debug = [g.gx, g.gy, g.gz];
    sum_nodes(g.threads, out, gcam, |gcam, at, t| {
        let n = gcam.node(at[0], at[1], at[2]);
        if no_distances(n) {
            return None;
        }
        let mut e = 0.0f64;
        neighbours(gcam, at, n, |d0, _, d| {
            let error = sse::sub64(d0, d);
            e = sse::add64(e, sse::mul64(error, error));
        });
        if at == debug {
            let [x, y, z] = at;
            *t += &format!(
                "E_dist: node({x},{y},{z}) distance sse {}\n",
                fmt_f(e, 2, 3)
            );
        }
        Some(e)
    })
}

/// `gcamDistanceTerm(gcam, mri, l_distance)`: each node moved towards the distances its neighbours
/// had.
pub fn gcam_distance_term(g: &Globals, out: &mut dyn Write, gcam: &mut Gcam, l_distance: f64) {
    if dzero(l_distance) {
        return;
    }
    let debug = [g.gx, g.gy, g.gz];
    per_node(g.threads, out, gcam, |gcam, x, y, z, t| {
        let n = gcam.node(x, y, z);
        if no_distances(n) {
            return grad_of(n);
        }
        let mut delta = [0.0f64; 3];
        neighbours(gcam, [x, y, z], n, |d0, is, d| {
            if fzero(d) {
                return;
            }
            let error = sse::div64(sse::sub64(d, d0), d);
            for (a, b) in delta.iter_mut().zip(is) {
                *a = sse::sub64(*a, sse::mul64(error, b));
            }
        });
        let delta = delta.map(|d| sse::mul64(d, l_distance));
        if [x, y, z] == debug {
            let [a, b, c] = delta.map(|d| fmt_f(d, 2, 2));
            *t += &format!("l_dist: node({x},{y},{z}) distance term ({a},{b},{c})\n");
        }
        add_grad(n, delta)
    });
}

/// `gcamAreaEnergy(gcam)`: over the valid nodes, the squared difference of their volume from the
/// original one.
pub fn gcam_area_energy(g: &Globals, out: &mut dyn Write, gcam: &Gcam) -> f64 {
    let debug = [g.gx, g.gy, g.gz];
    sum_nodes(g.threads, out, gcam, |gcam, at, t| {
        let n = gcam.node(at[0], at[1], at[2]);
        if n.invalid != 0 {
            return None;
        }
        let error = f64::from(sse::sub(n.area, n.orig_area));
        if at == debug {
            let [x, y, z] = at;
            *t += &format!(
                "E_area: node({x},{y},{z}): area={}, error={}\n",
                fmt_f(f64::from(n.area), 2, 4),
                fmt_f(error, 2, 3)
            );
        }
        Some(sse::mul64(error, error))
    })
}

/// `V3_NORM(v)`: over its length (`float`; 1 for one of 0), in `double`.
fn norm3(v: [f32; 3]) -> [f32; 3] {
    let len = sse::add(
        sse::add(sse::mul(v[0], v[0]), sse::mul(v[1], v[1])),
        sse::mul(v[2], v[2]),
    )
    .sqrt();
    let len = f64::from(len);
    let len = if fzero(len) { 1.0 } else { len };
    v.map(|x| sse::div64(f64::from(x), len) as f32)
}

/// The eight parallelepipeds a node is a corner of (`gcamAreaTermAtNode`'s `n`): the offset of the
/// one's own node, and the direction of its three edges.
const CORNERS: [([i32; 3], i32); 8] = [
    ([0, 0, 0], 1),
    ([-1, 0, 0], 1),
    ([0, -1, 0], 1),
    ([0, 0, -1], 1),
    ([0, 0, 0], -1),
    ([1, 0, 0], -1),
    ([0, 1, 0], -1),
    ([0, 0, 1], -1),
];

/// `gcamAreaTermAtNode(gcam, l_area, i, j, k, ...)`.
fn area_term_at_node(gcam: &Gcam, l_area: f64, at: [i32; 3]) -> [f64; 3] {
    let size = [gcam.width, gcam.height, gcam.depth];
    let node = |p: [i32; 3]| gcam.node(p[0], p[1], p[2]);
    let mut grad = [0.0f32; 3];
    for (k, (offset, step)) in CORNERS.iter().enumerate() {
        let own = [0, 1, 2].map(|a| at[a] + offset[a]);
        let edge = |a: usize| {
            let mut p = own;
            p[a] += step;
            p
        };
        let inside = |p: [i32; 3]| (0..3).all(|a| (0..size[a]).contains(&p[a]));
        let ends = [edge(0), edge(1), edge(2)];
        if !inside(own) || !ends.iter().all(|&p| inside(p)) {
            continue;
        }
        let n = node(own);
        if fzero(f64::from(n.orig_area)) {
            continue;
        }
        let ends = ends.map(node);
        if n.invalid == GCAM_POSITION_INVALID
            || ends.iter().any(|m| m.invalid == GCAM_POSITION_INVALID)
        {
            continue;
        }
        let [vi, vj, vk] = ends.map(|m| sub3(m, n));
        let delta = sse::mul64(
            f64::from(*step),
            sse::sub64(f64::from(n.orig_area), f64::from(n.area)),
        ) as f32;
        let add = match k {
            0 | 4 => {
                let t = add3(cross(vi, vj), cross(vj, vk));
                scale3(norm3(add3(cross(vk, vi), t)), -delta)
            }
            1 | 5 => scale3(norm3(cross(vj, vk)), delta),
            2 | 6 => scale3(norm3(cross(vk, vi)), delta),
            _ => scale3(norm3(cross(vi, vj)), delta),
        };
        grad = add3(add, grad);
    }
    grad.map(|v| sse::mul64(l_area, f64::from(v)))
}

/// `gcamAreaTerm(gcam, l_area)`: each node (valid positions, an original volume) moved towards the
/// original volume of the parallelepipeds it is a corner of.
pub fn gcam_area_term(g: &Globals, out: &mut dyn Write, gcam: &mut Gcam, l_area: f64) {
    if dzero(l_area) {
        return;
    }
    let debug = [g.gx, g.gy, g.gz];
    per_node(g.threads, out, gcam, |gcam, x, y, z, t| {
        let n = gcam.node(x, y, z);
        if n.invalid == GCAM_POSITION_INVALID || fzero(f64::from(n.orig_area)) {
            return grad_of(n);
        }
        let d = area_term_at_node(gcam, l_area, [x, y, z]);
        if [x, y, z] == debug {
            let [a, b, c] = d.map(|d| fmt_f(d, 2, 3));
            *t += &format!(
                "l_area: node({x},{y},{z}): area={}, orig_area={}, grad=({a},{b},{c})\n",
                fmt_f(f64::from(n.area), 2, 4),
                fmt_f(f64::from(n.orig_area), 2, 4)
            );
        }
        add_grad(n, d)
    });
}

/// Whether the likelihood looks at a node.
fn no_likelihood(n: &GcamNode) -> bool {
    n.invalid == GCAM_POSITION_INVALID
        || n.status & (GCAM_IGNORE_LIKELIHOOD | GCAM_NEVER_USE_LIKELIHOOD) != 0
}

/// The atlas's node of a place of its prior grid, and the labels there (`GCApriorToNode`'s answer
/// is always that the node is there).
fn labels_at(g: &mut Globals, gca: &Gca, at: [i32; 3]) -> ([i32; 3], usize) {
    let node = gca_prior_to_node(g, gca, at);
    let n = gca
        .prior(at[0], at[1], at[2])
        .map_or(0, |p| (p.nlabels.max(0) as usize).min(p.labels.len()));
    (node, n)
}

/// `gcamMapEnergy(gcam, mri)`: over the nodes, minus the logarithm of the input's summed density
/// under every class of the node's atlas position.
#[allow(clippy::too_many_arguments)]
pub fn gcam_map_energy(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
    gca: &Gca,
    mri: &Mri,
) -> Result<f64, Fatal> {
    let ni = gcam.ninputs;
    let libm = Libm::quiet(g.mode());
    let uflow = AtomicBool::new(false);
    let mut vals = vec![0f32; ni.max(0) as usize];
    let show = g.gdiag & DIAG_SHOW != 0;
    let mut sum = 0.0f64;
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                if no_likelihood(n) {
                    continue;
                }
                let debug = show && (x, y, z) == (g.gx, g.gy, g.gz);
                let ([xn, yn, zn], nl) = labels_at(g, gca, [x, y, z]);
                let at = [n.x as f32, n.y as f32, n.z as f32];
                load_vals(g, err, mri, at[0], at[1], at[2], &mut vals, ni);
                let mut p = 0.0f64;
                for k in 0..nl {
                    let prior = gca.prior(x, y, z).expect("labels found there");
                    let label = i32::from(prior.labels[k]);
                    let Some(gc) = gca_find_gc(gca, xn, yn, zn, label) else {
                        continue;
                    };
                    let one = conditional_density(g, out, err, &libm, gc, &vals, ni, &uflow)?;
                    if debug {
                        let _ = writeln!(
                            out,
                            "E_map: node({x},{y},{z}), label {}: p={} ({})",
                            cma_label_to_name(label),
                            fmt_f(one, 2, 3),
                            fmt_f(f64::from(prior.priors[k]), 2, 3)
                        );
                    }
                    p = sse::add64(p, one);
                }
                if debug {
                    let _ = writeln!(
                        out,
                        "E_map: node({x},{y},{z}), -log(p)={}",
                        fmt_f(-libm.log(p), 2, 3)
                    );
                }
                if fzero(p) {
                    p = 1e-6;
                }
                sum = sse::sub64(sum, libm.log(p));
            }
        }
    }
    if uflow.into_inner() {
        g.errno = ERANGE;
    }
    Ok(sum)
}

/// `gcamMapTerm(gcam, mri, mri_smooth, l_map)`: each node moved up the summed density of the input
/// under every class of its atlas position, along the smoothed input's normalised gradient.
#[allow(clippy::too_many_arguments)]
pub fn gcam_map_term(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    mri_smooth: &Mri,
    l_map: f64,
) -> Result<(), Fatal> {
    if dzero(l_map) {
        return Ok(());
    }
    let ni = gcam.ninputs;
    let libm = Libm::quiet(g.mode());
    let uflow = AtomicBool::new(false);
    let mut vals = vec![0f32; ni.max(0) as usize];
    let mut del = Matrix::real(3, ni);
    // (a covariance that cannot be inverted leaves the inverse before it in place)
    let mut inv = Matrix::real(ni, ni);
    let show = g.gdiag & DIAG_SHOW != 0;
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                if no_likelihood(n) {
                    continue;
                }
                let debug = show && (x, y, z) == (g.gx, g.gy, g.gz);
                let ([xn, yn, zn], nl) = labels_at(g, gca, [x, y, z]);
                let at = [n.x, n.y, n.z];
                let place = at.map(|v| v as f32);
                load_vals(g, err, mri, place[0], place[1], place[2], &mut vals, ni);
                let mut d = [0.0f64; 3];
                for k in 0..ni {
                    let [dx, dy, dz] = &mut d;
                    sample_volume_gradient_frame(
                        g, err, mri_smooth, at[0], at[1], at[2], dx, dy, dz, k,
                    );
                    let norm = length(d);
                    if !fzero(norm) {
                        d = d.map(|v| sse::div64(v, norm));
                    }
                    for (row, v) in (1..).zip(d) {
                        del.set_relt(row, k + 1, v as f32);
                    }
                }
                let two = |d: [f64; 3]| d.map(|v| fmt_f(v, 2, 2));
                if debug {
                    let [a, b, c] = two(d);
                    let _ = writeln!(out, "l_map: node({x},{y},{z}), delI=({a}, {b}, {c})");
                }
                d = [0.0; 3];
                let mut p = 0.0f64;
                for k in 0..nl {
                    let prior = gca.prior(x, y, z).expect("labels found there");
                    let label = i32::from(prior.labels[k]);
                    let Some(gc) = gca_find_gc(gca, xn, yn, zn, label) else {
                        continue;
                    };
                    let mut means = load_mean_vector(g, out, err, gc, ni)?.expect("the means");
                    if let Some(m) = load_inverse_covariance_matrix(g, out, err, &gc.covars, ni)? {
                        inv = m;
                    }
                    let one = conditional_density(g, out, err, &libm, gc, &vals, ni, &uflow)?;
                    for (row, v) in (1..).zip(&vals) {
                        means.set_relt(row, 1, sse::sub(means.relt(row, 1), *v));
                    }
                    let from = means.clone();
                    matrix_multiply(g, out, err, Some(&inv), Some(&from), Some(&mut means))?;
                    let grad = matrix_multiply(g, out, err, Some(&del), Some(&means), None)?
                        .into_new()
                        .expect("a 3 x 1 product");
                    let part = [1, 2, 3].map(|row| sse::mul64(one, f64::from(grad.relt(row, 1))));
                    if debug {
                        let [a, b, c] = part.map(|v| fmt_f(v, 2, 1));
                        let _ = writeln!(
                            out,
                            "l_map: node({x},{y},{z}), label {}: p={} ({}), D=({a},{b},{c})",
                            cma_label_to_name(label),
                            fmt_f(one, 2, 3),
                            fmt_f(f64::from(prior.priors[k]), 2, 3)
                        );
                    }
                    for (a, b) in d.iter_mut().zip(part) {
                        *a = sse::add64(*a, b);
                    }
                    p = sse::add64(p, one);
                }
                if dzero(p) {
                    p = 1e-6;
                }
                let over = sse::div64(1.0, p);
                d = d.map(|v| sse::mul64(v, over));
                if debug {
                    let [a, b, c] = two(d);
                    let _ = writeln!(
                        out,
                        "l_map: node({x},{y},{z}), 1/p={}, grad=({a},{b},{c})",
                        fmt_f(over, 2, 3)
                    );
                }
                let n = gcam.node_mut(x, y, z);
                [n.dx, n.dy, n.dz] = add_grad(n, d.map(|v| sse::mul64(l_map, v)));
            }
        }
    }
    if uflow.into_inner() {
        g.errno = ERANGE;
    }
    Ok(())
}

/// `gcamLikelihoodTerm(gcam, mri, mri_smooth, l_likelihood, parms)` (one input): in a cube of about
/// four `sigma` around each node that has a class, the distance of the input from the class's mean in
/// its standard deviations, blurred by a Gaussian of `sigma`; the node moved down its slope at the
/// centre. A cube that starts before the volume keeps the voxels of the cube before it there (one
/// buffer for all nodes); one that ends past it is passed over. Several inputs end the program
/// (`vector-based likelihood not written yet`).
#[allow(clippy::too_many_arguments)]
pub fn gcam_likelihood_term(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    l_likelihood: f64,
    sigma: f64,
) -> Result<(), Fatal> {
    if dzero(l_likelihood) {
        return Ok(());
    }
    let mut len = nint(g, 4.0 * sigma).wrapping_add(1);
    if len % 2 == 0 {
        len += 1;
    }
    let half = (len - 1) / 2;
    let mut input = if mri.mtype == MRI_FLOAT {
        mri_copy(g, out, err, mri, None)?.unwrap_new()
    } else {
        mri_change_type(g, out, err, env, mri, MRI_FLOAT, 0.0, 0.0, 1)?.expect("a float volume")
    };
    let size = [input.vg.width, input.vg.height, input.vg.depth];
    let mut cube = mri_alloc_sequence(g, out, err, len, len, len, MRI_FLOAT, gcam.ninputs)?;
    let kernel = mri_gaussian1d(g, out, err, sigma as f32, 0)?;
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                let Some(class) = n.gc.filter(|_| !no_likelihood(n)) else {
                    continue;
                };
                let status = n.status;
                let at = [n.x, n.y, n.z];
                let centre = at.map(|v| nint(g, v));
                if (0..3).any(|a| centre[a].wrapping_add(half) >= size[a]) {
                    continue;
                }
                let first = centre.map(|v| v - half);
                let all = [len; 3];
                mri_extract_into(g, out, err, &mut input, Some(&mut cube), first, all, [0; 3])?;
                if gcam.ninputs != 1 {
                    log::error_exit(
                        g,
                        err,
                        ERROR_UNSUPPORTED,
                        "vector-based likelihood not written yet",
                    )?;
                }
                let gc = gc_of(gca, class);
                let (var, mean) = (gc.covars[0], gc.means[0]);
                for xi in 0..len {
                    for yi in 0..len {
                        for zi in 0..len {
                            let v = mri_get_vox_val(g, err, &cube, xi, yi, zi, 0, 0)?;
                            let d = sse::sub(v, mean);
                            let v = sse::div(sse::mul(d, d), var).sqrt();
                            mri_set_vox_val(g, err, &mut cube, xi, yi, zi, 0, v, 0)?;
                        }
                    }
                }
                mri_convolve_gaussian(g, out, err, Pair::Same(&mut cube), &kernel)?;
                let mut d = [
                    mri_get_vox_dx(g, err, &cube, half, half, half, 0)?,
                    mri_get_vox_dy(g, err, &cube, half, half, half, 0)?,
                    mri_get_vox_dz(g, err, &cube, half, half, half, 0)?,
                ]
                .map(|v| f64::from(-v));
                if status & GCAM_DISCOUNT_LIKELIHOOD != 0 {
                    d = d.map(|v| sse::mul64(v, 0.1));
                }
                let n = gcam.node_mut(x, y, z);
                [n.dx, n.dy, n.dz] = add_grad(n, d.map(|v| sse::mul64(l_likelihood, v)));
                if (x, y, z) == (g.gx, g.gy, g.gz) {
                    let [a, b, c] = [n.dx, n.dy, n.dz].map(|v| fmt_f(f64::from(v), 2, 2));
                    let det = covariance_determinant(g, out, err, &gc.covars, gcam.ninputs)?;
                    let _ = writeln!(
                        out,
                        "l_like: node({x},{y},{z}): dp=({a},{b},{c}), node {}+-{}",
                        fmt_f(f64::from(mean), 2, 2),
                        fmt_f(det.sqrt(), 2, 2)
                    );
                }
            }
        }
    }
    Ok(())
}
