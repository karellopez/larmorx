// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A node's classes pooled over its neighbourhood and the class densities `mri_ca_register`'s
//! label term reads (track A's relay 65; wave 3.3): from gca.cpp `GCAbuildRegionalGCAN` (18291),
//! `GCAfreeRegionalGCAN` (18444: Rust frees the node), `GCAmaxLikelihoodLabel` (12231),
//! `GCAcomputeConditionalDensity` (12257) and `GCAcomputeConditionalLogDensity` (12308).

use std::collections::BTreeMap;
use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_volume::cma::MAX_CMA_LABELS;

use crate::covar::covariance_determinant;
use crate::gca::{Gc1d, Gca, GcaNode, GcaPrior, gca_node_to_prior, get_prior};
use crate::gcam_energy::gca_mah_dist;

/// One label's pooled statistics while the neighbourhood is read.
struct Pool {
    covars: Vec<f32>,
    means: Vec<f32>,
    prior: f32,
    ntraining: i32,
}

/// `GCAbuildRegionalGCAN(gca, xn, yn, zn, wsize)`: a node holding, for every label found at the
/// atlas nodes of the `wsize`-wide block around `(xn, yn, zn)` (cut at the node grid's faces; `x`,
/// then `y`, then `z`), one class whose mean and covariance are the classes' prior-weighted means
/// (each class's mean and covariance times the label's prior at the block node's prior point, summed
/// in `float` in the order met, then times `1 / (summed prior)` narrowed to `float`), its training
/// count the classes' summed counts; the labels in increasing order; its total training the block
/// nodes' summed totals. Labels above `MAX_CMA_LABELS` are left out (FreeSurfer's tables end there:
/// it writes past them).
pub fn gca_build_regional_gcan(
    g: &mut Globals,
    gca: &Gca,
    xn: i32,
    yn: i32,
    zn: i32,
    wsize: i32,
) -> GcaNode {
    let ni = gca.ninputs.max(0) as usize;
    let ncov = ni * (ni + 1) / 2;
    let empty = GcaPrior::default();
    let mut pools: BTreeMap<u16, Pool> = BTreeMap::new();
    let mut total_training = 0i32;
    let whalf = (wsize - 1) / 2;
    for xk in -whalf..=whalf {
        let xi = xn + xk;
        if xi < 0 || xi >= gca.node_width {
            continue;
        }
        for yk in -whalf..=whalf {
            let yi = yn + yk;
            if yi < 0 || yi >= gca.node_height {
                continue;
            }
            for zk in -whalf..=whalf {
                let zi = zn + zk;
                if zi < 0 || zi >= gca.node_depth {
                    continue;
                }
                let nbr = gca.node(xi, yi, zi);
                let [xp, yp, zp] = gca_node_to_prior(g, gca, [xi, yi, zi]);
                let gcap = gca.prior(xp, yp, zp).unwrap_or(&empty);
                let nl = (nbr.nlabels.max(0) as usize)
                    .min(nbr.labels.len())
                    .min(nbr.gcs.len());
                for n in 0..nl {
                    let label = nbr.labels[n];
                    let gc = &nbr.gcs[n];
                    let pool = pools.entry(label).or_insert_with(|| Pool {
                        covars: vec![0.0; ncov],
                        means: vec![0.0; ni],
                        prior: 0.0,
                        ntraining: 0,
                    });
                    pool.ntraining = pool.ntraining.wrapping_add(gc.ntraining);
                    let p = get_prior(gcap, i32::from(label));
                    pool.prior = sse::add(pool.prior, p);
                    for (acc, &c) in pool.covars.iter_mut().zip(gc.covars.iter()) {
                        *acc = sse::add(sse::mul(c, p), *acc);
                    }
                    for (acc, &m) in pool.means.iter_mut().zip(gc.means.iter()) {
                        *acc = sse::add(sse::mul(m, p), *acc);
                    }
                }
                total_training = total_training.wrapping_add(nbr.total_training);
            }
        }
    }
    let mut labels = Vec::new();
    let mut gcs = Vec::new();
    for (label, pool) in pools {
        if i32::from(label) > MAX_CMA_LABELS {
            continue;
        }
        let scale = (1.0 / f64::from(pool.prior)) as f32;
        labels.push(label);
        gcs.push(Gc1d {
            means: pool.means.iter().map(|&m| sse::mul(m, scale)).collect(),
            covars: pool.covars.iter().map(|&c| sse::mul(c, scale)).collect(),
            nbrs: None,
            ntraining: pool.ntraining,
            n_just_priors: 0,
            regularized: 0,
        });
    }
    let nlabels = labels.len() as i32;
    GcaNode {
        labels: labels.into(),
        gcs: gcs.into(),
        nlabels,
        max_labels: nlabels,
        total_training,
    }
}

/// `GCAcomputeConditionalDensity(gc, vals, ninputs, label)`: `(1 / (pow(2 pi, ninputs / 2) *
/// sqrt(det))) * exp(-0.5 * dist)`, `det` the covariance's determinant and `dist` the squared
/// Mahalanobis distance ([`gca_mah_dist`]).
pub fn gca_compute_conditional_density(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gc: &Gc1d,
    vals: &[f32],
    ninputs: i32,
) -> Result<f64, Fatal> {
    let dist = gca_mah_dist(g, out, err, gc, vals, ninputs)?;
    let det = covariance_determinant(g, out, err, &gc.covars, ninputs)?;
    let c = libm.pow(2.0 * std::f64::consts::PI, f64::from(ninputs) / 2.0);
    let a = sse::div64(1.0, sse::mul64(c, sse::sqrt64(det)));
    Ok(sse::mul64(a, libm.exp(sse::mul64(-0.5, dist))))
}

/// `GCAcomputeConditionalLogDensity(gc, vals, ninputs, label)`: `-log(sqrt(det)) - 0.5 * dist`.
pub fn gca_compute_conditional_log_density(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gc: &Gc1d,
    vals: &[f32],
    ninputs: i32,
) -> Result<f64, Fatal> {
    let det = covariance_determinant(g, out, err, &gc.covars, ninputs)?;
    let dist = gca_mah_dist(g, out, err, gc, vals, ninputs)?;
    Ok(sse::sub64(
        -libm.log(sse::sqrt64(det)),
        sse::mul64(0.5, dist),
    ))
}

/// `GCAmaxLikelihoodLabel(gcan, vals, ninputs, NULL)`: the label whose class has the largest
/// [`gca_compute_conditional_density`] (the last of equal densities, from the first class's);
/// `ERROR_BADPARM` itself for a node without labels.
pub fn gca_max_likelihood_label(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gcan: &GcaNode,
    vals: &[f32],
    ninputs: i32,
) -> Result<i32, Fatal> {
    let nl = (gcan.nlabels.max(0) as usize)
        .min(gcan.labels.len())
        .min(gcan.gcs.len());
    if gcan.nlabels == 0 || nl == 0 {
        return Ok(ERROR_BADPARM);
    }
    let mut best = i32::from(gcan.labels[0]);
    let mut max_p =
        gca_compute_conditional_density(g, out, err, libm, &gcan.gcs[0], vals, ninputs)?;
    for n in 1..nl {
        let p = gca_compute_conditional_density(g, out, err, libm, &gcan.gcs[n], vals, ninputs)?;
        if p >= max_p {
            max_p = p;
            best = i32::from(gcan.labels[n]);
        }
    }
    Ok(best)
}
