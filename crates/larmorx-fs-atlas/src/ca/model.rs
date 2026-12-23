// SPDX-License-Identifier: Apache-2.0
//! The atlas before the labelling (`specs/mri_ca_label.md` §4.2): what this program does to its means
//! that the registrations do not.

use rayon::prelude::*;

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
