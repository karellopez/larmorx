// SPDX-License-Identifier: Apache-2.0
//! The atlas before the labelling (`specs/mri_ca_label.md` §4.2): what this program does to its means
//! that the registrations do not.

use rayon::prelude::*;

use super::table::is_white_hypo;
use crate::gca::Atlas;

/// The means smoothed over the nodes (§4.2 item 2), `times` times: every class's but the unknown
/// labels' become the mean of the same label's over the 27 nodes around, each weighted by the
/// label's prior at that node (`weights`: [`crate::renorm::class_priors`]).
pub fn smooth_means(a: &mut Atlas, weights: &[f32], times: usize) {
    let n = a.ninputs;
    let [nx, ny, nz] = a.node_dims;
    for _ in 0..times {
        let new: Vec<f32> = (0..a.nodes())
            .into_par_iter()
            .with_min_len(1024)
            .flat_map_iter(|node| {
                let (x, y, z) = (node / (ny * nz), (node / nz) % ny, node % nz);
                let mut out = Vec::new();
                for c in a.class_start[node] as usize..a.class_start[node + 1] as usize {
                    let l = a.class_label[c];
                    let own = &a.class_mean[c * n..(c + 1) * n];
                    if l == 0 {
                        out.extend_from_slice(own);
                        continue;
                    }
                    let mut sum = vec![0.0f64; n];
                    let mut weight = 0.0f64;
                    for xx in x.saturating_sub(1)..=(x + 1).min(nx - 1) {
                        for yy in y.saturating_sub(1)..=(y + 1).min(ny - 1) {
                            for zz in z.saturating_sub(1)..=(z + 1).min(nz - 1) {
                                let Some(k) = a.class_of(a.node_index(xx, yy, zz), l) else {
                                    continue;
                                };
                                // (each product in single precision, the sums in double)
                                let w = weights[k];
                                weight += f64::from(w);
                                for (i, s) in sum.iter_mut().enumerate() {
                                    *s += f64::from(w * a.class_mean[k * n + i]);
                                }
                            }
                        }
                    }
                    if weight.abs() < f64::from(f32::EPSILON) {
                        out.extend_from_slice(own);
                    } else {
                        out.extend(sum.iter().map(|s| (s / weight) as f32));
                    }
                }
                out
            })
            .collect();
        a.class_mean = new;
    }
}

/// `-nowmsa` (§5.1): at each prior point the first white matter hypointensity's prior made `1e-10` and the priors
/// divided by their sum, at each node the means of the first hypointensity's class -10,000.
pub fn remove_hypointensities(a: &mut Atlas) {
    let n = a.ninputs;
    for p in 0..a.priors() {
        let of = a.prior_start[p] as usize..a.prior_start[p + 1] as usize;
        if let Some(e) = of.clone().find(|&e| is_white_hypo(a.prior_label[e])) {
            a.prior_value[e] = 1e-10;
            let sum: f64 = a.prior_value[of.clone()]
                .iter()
                .map(|&v| f64::from(v))
                .sum();
            for v in &mut a.prior_value[of] {
                *v = (f64::from(*v) / sum) as f32;
            }
        }
    }
    for node in 0..a.nodes() {
        let of = a.class_start[node] as usize..a.class_start[node + 1] as usize;
        if let Some(c) = of.into_iter().find(|&c| is_white_hypo(a.class_label[c])) {
            a.class_mean[c * n..(c + 1) * n].fill(-10_000.0);
        }
    }
}
