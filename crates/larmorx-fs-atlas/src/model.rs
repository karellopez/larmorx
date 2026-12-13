// SPDX-License-Identifier: Apache-2.0
//! The atlas's model before the registration (spec §4.2) and the initial morph's labels and
//! classes with the nearest-class search (§4.3).

use rayon::prelude::*;

use crate::gca::Atlas;

/// "No class" in a node's class index.
pub const NO_CLASS: u32 = u32::MAX;

/// Step 3 (`-NOVAR`, the default): every class's covariance becomes `25 I`.
pub fn no_variances(atlas: &mut Atlas) {
    let n = atlas.ninputs;
    let ncov = atlas.ncov();
    for cov in atlas.class_cov.chunks_exact_mut(ncov) {
        let mut k = 0;
        for r in 0..n {
            for c in r..n {
                cov[k] = if r == c { 25.0 } else { 0.0 };
                k += 1;
            }
        }
    }
}

/// The full covariance matrix of class `c` (row-major, `n x n`, `f64`).
pub fn covariance(atlas: &Atlas, c: usize) -> Vec<f64> {
    let n = atlas.ninputs;
    let ncov = atlas.ncov();
    let tri = &atlas.class_cov[c * ncov..(c + 1) * ncov];
    let mut m = vec![0.0f64; n * n];
    let mut k = 0;
    for r in 0..n {
        for col in r..n {
            m[r * n + col] = tri[k] as f64;
            m[col * n + r] = tri[k] as f64;
            k += 1;
        }
    }
    m
}

/// The determinant and inverse of an `n x n` matrix (Gauss-Jordan with partial pivoting, `f64`);
/// `None` when it is singular.
pub fn det_inverse(m: &[f64], n: usize) -> (f64, Option<Vec<f64>>) {
    let mut a = m.to_vec();
    let mut inv = vec![0.0f64; n * n];
    for i in 0..n {
        inv[i * n + i] = 1.0;
    }
    let mut det = 1.0f64;
    for col in 0..n {
        let piv = (col..n)
            .max_by(|&x, &y| a[x * n + col].abs().total_cmp(&a[y * n + col].abs()))
            .unwrap_or(col);
        let pv = a[piv * n + col];
        if pv == 0.0 || !pv.is_finite() {
            return (0.0, None);
        }
        if piv != col {
            for k in 0..n {
                a.swap(piv * n + k, col * n + k);
                inv.swap(piv * n + k, col * n + k);
            }
            det = -det;
        }
        det *= pv;
        for k in 0..n {
            a[col * n + k] /= pv;
            inv[col * n + k] /= pv;
        }
        for r in 0..n {
            if r != col {
                let f = a[r * n + col];
                if f != 0.0 {
                    for k in 0..n {
                        a[r * n + k] -= f * a[col * n + k];
                        inv[r * n + k] -= f * inv[col * n + k];
                    }
                }
            }
        }
    }
    (det, Some(inv))
}

/// Step 4 (`-REGULARIZE r`): the mean diagonal variance per input over the classes with enough
/// data, printed as `average std[<i>] = %2.1f`, and each covariance becomes
/// `(1 - r) S + r diag(mean)`. Returns the lines to print.
pub fn regularize_covariances(atlas: &mut Atlas, r: f64) -> Vec<String> {
    let n = atlas.ninputs;
    let ncov = atlas.ncov();
    let nclass = atlas.class_label.len();
    let enough_limit = 2.5 * (ncov + n) as f64;
    let mut sums = vec![0.0f64; n];
    let mut count = 0usize;
    for c in 0..nclass {
        let ntrain = atlas.class_ntrain[c];
        let enough = if ntrain == 0 {
            det_inverse(&covariance(atlas, c), n).0 > 1.0
        } else {
            (ntrain as f64) * (n as f64) > enough_limit
        };
        if !enough {
            continue;
        }
        count += 1;
        let tri = &atlas.class_cov[c * ncov..(c + 1) * ncov];
        let mut k = 0;
        for row in 0..n {
            for col in row..n {
                if row == col {
                    sums[row] += tri[k] as f64;
                }
                k += 1;
            }
        }
    }
    let means: Vec<f64> = sums.iter().map(|s| s / count.max(1) as f64).collect();
    let lines = means
        .iter()
        .enumerate()
        .map(|(i, m)| {
            format!(
                "average std[{i}] = {}",
                String::from_utf8_lossy(&larmorx_fs_core::clib::printf::sprintf_f64(
                    b"%2.1f",
                    m.sqrt()
                ))
            )
        })
        .collect();
    for cov in atlas.class_cov.chunks_exact_mut(ncov) {
        let mut k = 0;
        for row in 0..n {
            for col in row..n {
                let v = (1.0 - r) * cov[k] as f64 + if row == col { r * means[row] } else { 0.0 };
                cov[k] = v as f32;
                k += 1;
            }
        }
    }
    lines
}

/// Step 6 (`-REGULARIZE_MEAN m`): each label's global mean is the prior-weighted mean of its
/// classes' means over the node grid (each class weighted by its label's stored prior at the node's
/// own prior point; classes of prior 0 left out); each class of a label above 0 gets
/// `m global + (1 - m) own`.
pub fn regularize_means(atlas: &mut Atlas, m: f64) {
    let n = atlas.ninputs;
    let maxlabel = atlas.class_label.iter().copied().max().unwrap_or(0) as usize;
    let mut sum = vec![0.0f64; (maxlabel + 1) * n];
    let mut wsum = vec![0.0f64; maxlabel + 1];
    let [nx, ny, nz] = atlas.node_dims;
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let node = atlas.node_index(x, y, z);
                let pp = atlas.prior_index(
                    atlas.prior_of_node(x, 0),
                    atlas.prior_of_node(y, 1),
                    atlas.prior_of_node(z, 2),
                );
                for c in atlas.class_start[node] as usize..atlas.class_start[node + 1] as usize {
                    let l = atlas.class_label[c];
                    let w = atlas.prior_weight(pp, l) as f64;
                    if w == 0.0 {
                        continue;
                    }
                    wsum[l as usize] += w;
                    for i in 0..n {
                        sum[l as usize * n + i] += w * atlas.class_mean[c * n + i] as f64;
                    }
                }
            }
        }
    }
    for c in 0..atlas.class_label.len() {
        let l = atlas.class_label[c] as usize;
        if l == 0 {
            continue;
        }
        for i in 0..n {
            // §4.2 step 6: a label whose weights sum below 2^-23 in magnitude is not divided
            let global = if wsum[l].abs() < f64::from(f32::EPSILON) {
                sum[l * n + i]
            } else {
                sum[l * n + i] / wsum[l]
            };
            let own = atlas.class_mean[c * n + i] as f64;
            atlas.class_mean[c * n + i] = (m * global + (1.0 - m) * own) as f32;
        }
    }
}

/// Each prior point's label of largest prior (ties: the later stored label; a label of prior 0
/// can win; no labels: label 0).
pub fn max_prior_labels(atlas: &Atlas) -> Vec<u16> {
    (0..atlas.priors())
        .into_par_iter()
        .with_min_len(4096)
        .map(|p| {
            let (a, b) = (
                atlas.prior_start[p] as usize,
                atlas.prior_start[p + 1] as usize,
            );
            let mut best: Option<(f32, u16)> = None;
            for i in a..b {
                let v = atlas.prior_value[i];
                if best.is_none_or(|(bv, _)| v >= bv) {
                    best = Some((v, atlas.prior_label[i]));
                }
            }
            best.map_or(0, |(_, l)| l)
        })
        .collect()
}

/// The first class of `label` at node-grid point `n` with at least one training sample.
fn trained_class(atlas: &Atlas, n: usize, label: u16) -> Option<usize> {
    (atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize)
        .find(|&c| atlas.class_label[c] == label && atlas.class_ntrain[c] >= 1)
}

/// The nearest-class search (spec §4.3, MUST: the scan order decides ties) around node-grid
/// point `c` for `label`.
pub fn nearest_class(atlas: &Atlas, c: [usize; 3], label: u16) -> Option<usize> {
    let dims = atlas.node_dims;
    let maxdim = *dims.iter().max().unwrap_or(&1) as i64;
    let ci = c.map(|v| v as i64);
    let mut w: i64 = 1;
    loop {
        let lo = [0, 1, 2].map(|a| (ci[a] - w).max(0));
        let hi = [0, 1, 2].map(|a| (ci[a] + w).min(dims[a] as i64 - 1));
        let skip = w - 2;
        let skip2 = if skip > 0 { skip * skip } else { -1 };
        let mut best: Option<(i64, usize)> = None;
        'scan: for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    let d2 = (x - ci[0]).pow(2) + (y - ci[1]).pow(2) + (z - ci[2]).pow(2);
                    if d2 < skip2 {
                        continue;
                    }
                    let node = atlas.node_index(x as usize, y as usize, z as usize);
                    if let Some(k) = trained_class(atlas, node, label) {
                        if best.is_none_or(|(bd, _)| d2 < bd) {
                            best = Some((d2, k));
                        }
                        if d2 == 1 {
                            break 'scan;
                        }
                    }
                }
            }
        }
        if let Some((_, k)) = best {
            return Some(k);
        }
        if w > maxdim {
            break;
        }
        w += 2;
    }
    let mut best: Option<(i64, usize)> = None;
    for x in 0..dims[0] as i64 {
        for y in 0..dims[1] as i64 {
            for z in 0..dims[2] as i64 {
                let node = atlas.node_index(x as usize, y as usize, z as usize);
                if let Some(k) = trained_class(atlas, node, label) {
                    let d2 = (x - ci[0]).pow(2) + (y - ci[1]).pow(2) + (z - ci[2]).pow(2);
                    if best.is_none_or(|(bd, _)| d2 < bd) {
                        best = Some((d2, k));
                    }
                    if d2 <= 1 {
                        return Some(k);
                    }
                }
            }
        }
    }
    best.map(|(_, k)| k)
}

/// The labels and classes of the morph's nodes (spec §4.3), one per prior point: the label of
/// largest prior and its class at the node-grid point holding it, or the nearest-class search's.
pub fn node_labels_and_classes(atlas: &Atlas) -> (Vec<u16>, Vec<u32>) {
    let labels = max_prior_labels(atlas);
    let [px, py, pz] = atlas.prior_dims;
    let classes: Vec<u32> = (0..atlas.priors())
        .into_par_iter()
        .with_min_len(1024)
        .map(|p| {
            let x = p / (py * pz);
            let y = (p / pz) % py;
            let z = p % pz;
            let _ = px;
            let c = [
                atlas.node_of_prior(x, 0),
                atlas.node_of_prior(y, 1),
                atlas.node_of_prior(z, 2),
            ];
            let label = labels[p];
            let node = atlas.node_index(c[0], c[1], c[2]);
            let has_labels = atlas.prior_start[p + 1] > atlas.prior_start[p];
            let direct = if has_labels {
                (atlas.class_start[node] as usize..atlas.class_start[node + 1] as usize)
                    .find(|&k| atlas.class_label[k] == label)
            } else {
                None
            };
            direct
                .or_else(|| nearest_class(atlas, c, label))
                .map_or(NO_CLASS, |k| k as u32)
        })
        .collect();
    (labels, classes)
}
