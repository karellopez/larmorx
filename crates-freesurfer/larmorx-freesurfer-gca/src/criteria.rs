// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The two other criteria of a linear registration to an atlas, from `utils/gca.cpp` of
//! FreeSurfer 8.2.0 (track C's relay 58, `mri_em_register`'s `-robust` and `-var`):
//! `GCAcomputeNumberOfGoodFittingSamples` (minus the samples' Mahalanobis distances counted in
//! whole steps) and `GCAcomputeLabelIntensityVariance` (minus the square root of the labels' mean
//! intensity variance). Both take a voxel-to-voxel transform whose inverse is `inv`; FreeSurfer
//! runs them on one thread (their loops are serial in the official build).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{Matrix, mul_rows4, rows4x4};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::cma::MAX_CMA_LABELS;

use crate::gca::Gca;
use crate::samples::{
    GcaSample, OUTSIDE_LOG_P, gca_compute_sample_log_density, gca_prior_to_source_voxel,
    gca_sample_mah_dist, load_vals, prior_to_source_matrix,
};

/// `GCAcomputeNumberOfGoodFittingSamples(gca, gcas, mri, transform, nsamples)` where the
/// transform's inverse matrix is `inv` (`p2t`: the prior grid to the template's voxels): each
/// sample's prior point to its source voxel (`GCApriorToSourceVoxel`); inside the volume the
/// sample keeps the voxel and its log density (unclamped), and the total loses 1 for each of the
/// thresholds 1, 2, 3 and 4 its Mahalanobis distance (`sqrt` of the squared one) passes; outside,
/// the sample's log probability is -1000000 and the total loses 1. The total as a `float`.
#[allow(clippy::too_many_arguments)]
pub fn gca_compute_number_of_good_fitting_samples(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gca: &Gca,
    gcas: &mut [GcaSample],
    mri: &Mri,
    inv: &Matrix,
    p2t: &Matrix,
) -> Result<f32, Fatal> {
    let m = prior_to_source_matrix(g, out, err, inv, p2t)?;
    let rows = rows4x4(&m).expect("a 4 x 4 real matrix");
    let nu = gca.ninputs.max(1) as usize;
    let mut vals = vec![0f32; nu];
    let mut total = 0.0f64;
    for s in gcas.iter_mut() {
        let (code, [x, y, z]) = gca_prior_to_source_voxel(g, &rows, mri, [s.xp, s.yp, s.zp]);
        if code == NO_ERROR {
            s.x = x;
            s.y = y;
            s.z = z;
            load_vals(
                g,
                err,
                mri,
                x as f32,
                y as f32,
                z as f32,
                &mut vals,
                gca.ninputs,
            );
            let log_p = gca_compute_sample_log_density(g, out, err, libm, s, &vals, gca.ninputs)?;
            let dist = gca_sample_mah_dist(g, out, err, s, &vals, gca.ninputs)?.sqrt();
            for t in [1.0, 2.0, 3.0, 4.0] {
                if dist > t {
                    total = sse::sub64(total, 1.0);
                }
            }
            s.log_p = log_p as f32;
        } else {
            total = sse::sub64(total, 1.0);
            s.log_p = OUTSIDE_LOG_P as f32;
        }
    }
    Ok(total as f32)
}

/// `GCAcomputeLabelIntensityVariance(gca, gcas, mri, transform, nsamples)` where the transform's
/// inverse matrix is `inv`: each sample's prior point to its source voxel (`MatrixMultiply` of the
/// prior-to-source matrix, `nint`); inside the volume the sample keeps the voxel, its label's sum
/// and sum of squares (`float` squares) gain the first input's value, and a sample of a label above
/// 0 on a value below 20 adds 1000000 to the total; outside, the label's sum and sum of squares
/// gain 1000000. Then every label counted (0 to the largest label met) adds its variance (`sum of
/// squares / count - mean * mean`) to the total, and the result is `-sqrt(total / labels)` as a
/// `float`. A label outside the label table (FreeSurfer's arrays hold `MAX_CMA_LABELS`) is
/// counted in tables grown to hold it.
#[allow(clippy::too_many_arguments)]
pub fn gca_compute_label_intensity_variance(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
    gcas: &mut [GcaSample],
    mri: &Mri,
    inv: &Matrix,
    p2t: &Matrix,
) -> Result<f32, Fatal> {
    let m = prior_to_source_matrix(g, out, err, inv, p2t)?;
    let rows = rows4x4(&m).expect("a 4 x 4 real matrix");
    let size = gcas
        .iter()
        .map(|s| s.label.max(0) as usize + 1)
        .max()
        .unwrap_or(0)
        .max(MAX_CMA_LABELS as usize);
    let mut counts = vec![0i32; size];
    let mut means = vec![0f64; size];
    let mut vars = vec![0f64; size];
    let nu = gca.ninputs.max(1) as usize;
    let mut vals = vec![0f32; nu];
    let mut max_label = 0i32;
    let mut total = 0.0f64;
    for s in gcas.iter_mut() {
        let v = mul_rows4(&rows, [s.xp as f32, s.yp as f32, s.zp as f32, 1.0]);
        let x = nint(g, f64::from(v[0]));
        let y = nint(g, f64::from(v[1]));
        let z = nint(g, f64::from(v[2]));
        let label = s.label;
        if label > max_label {
            max_label = label;
        }
        let li = label.max(0) as usize;
        counts[li] += 1;
        if x >= 0 && x < mri.vg.width && y >= 0 && y < mri.vg.height && z >= 0 && z < mri.vg.depth {
            s.x = x;
            s.y = y;
            s.z = z;
            load_vals(
                g,
                err,
                mri,
                x as f32,
                y as f32,
                z as f32,
                &mut vals,
                gca.ninputs,
            );
            if label > 0 && vals[0] < 20.0 {
                total = sse::add64(total, 1_000_000.0);
            }
            means[li] = sse::add64(means[li], f64::from(vals[0]));
            vars[li] = sse::add64(vars[li], f64::from(sse::mul(vals[0], vals[0])));
        } else {
            means[li] = sse::add64(means[li], 1_000_000.0);
            vars[li] = sse::add64(vars[li], 1_000_000.0);
        }
    }
    let mut nlabels = 0i32;
    for label in 0..=max_label.max(-1) {
        let li = label as usize;
        if counts[li] > 0 {
            nlabels += 1;
            means[li] = sse::div64(means[li], f64::from(counts[li]));
            vars[li] = sse::sub64(
                sse::div64(vars[li], f64::from(counts[li])),
                sse::mul64(means[li], means[li]),
            );
            total = sse::add64(total, vars[li]);
        }
    }
    let total = sse::div64(total, f64::from(nlabels)).sqrt();
    Ok((-total) as f32)
}
