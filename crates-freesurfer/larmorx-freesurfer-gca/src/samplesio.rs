// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! An atlas's samples written as volumes and used to normalize an image, from `utils/gca.cpp` of
//! FreeSurfer 8.2.0 (track C's relay 58, `mri_em_register`'s `-samples`, `-fsamples`, `-nsamples`
//! and `-norm`): `GCAwriteSamples`, `GCAtransformAndWriteSamples`,
//! `GCAtransformAndWriteSamplePvals`, `GCAtransformAndWriteSampleMeans` (with
//! `gcaComputeSampleConditionalDensity` and `mriFillRegion` of one voxel),
//! `GCAremoveOutlyingSamples`, `GCArankSamples` and `GCAnormalizeSamples`.
//!
//! Every writer takes a voxel-to-voxel transform (`t`, its inverse filled here as
//! `TransformInvert` fills it) and the atlas's prior-to-template matrix (`p2t`).
//!
//! Defects (`larmorx_core::defects`): FS-1388 (`GCAnormalizeSamples` on a volume of odd extent
//! reads its bias field past its end), FS-1389 (`GCAnormalizeSamples` of an `int` or `long`
//! volume gives no volume).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1388, FS_1389};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_UNSUPPORTED, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{Matrix, rows4x4};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::conv::{mri_convolve_gaussian, mri_gaussian1d};
use larmorx_freesurfer_filter::norm::{CONTROL_MARKED, CONTROL_NONE, mri_build_voronoi_diagram};
use larmorx_freesurfer_filter::normalize::{
    NormState, mri_3d_use_file_control_points, mri_norm_add_file_control_points,
};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, mri_alloc,
    mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, mri_clone};
use larmorx_freesurfer_volume::cma::{Brain_Stem, Left_undetermined, is_cerebellar_wm, is_wm};
use larmorx_freesurfer_volume::resize::{mri_downsample2, mri_upsample2};
use larmorx_freesurfer_volume::sample::sample_volume_frame;
use larmorx_freesurfer_volume::talairachex::transform_with_matrix;

use crate::gca::{
    Gca, gca_copy_dc_to_mri, gca_prior_to_node, gca_source_voxel_to_prior, get_prior,
};
use crate::histoscale::gca_label_mean;
use crate::samples::{
    GcaSample, OUTSIDE_LOG_P, gca_prior_to_source_voxel, gca_sample_mah_dist, load_vals,
    prior_to_source_matrix, sample_covariance_determinant, template_to_prior_matrix,
};
use crate::transform::{Transform, transform_invert, transform_set_mri_vol_geom_to_dst};

/// `NO_BIAS`, `MIN_BIAS`, `MAX_BIAS` (`GCAnormalizeSamples`' bias field, in thousandths).
const NO_BIAS: i32 = 1000;
const MIN_BIAS: f32 = 750.0;
const MAX_BIAS: f32 = 1250.0;
/// `DEFAULT_DESIRED_WHITE_MATTER_VALUE` (`include/mrinorm.h`).
const DEFAULT_DESIRED_WHITE_MATTER_VALUE: i32 = 110;

/// `MRIwrite(mri, fname)`: the writer's status.
#[allow(clippy::too_many_arguments)]
fn write(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    mri: &mut Mri,
    fname: &str,
) -> Result<i32, Fatal> {
    mri_write(g, out, err, env, dir, mri, fname, None, MGZ_INTENT_UNKNOWN)
}

/// The inverse of a voxel-to-voxel transform as `TransformInvert(transform, mri)` fills it, and
/// the prior-to-source matrix's rows (`GCAgetPriorToSourceVoxelMatrix`).
#[allow(clippy::too_many_arguments)]
fn prior_to_source_rows(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    t: &mut Transform,
    mri: &Mri,
    p2t: &Matrix,
) -> Result<[[f32; 4]; 4], Fatal> {
    transform_invert(g, out, err, env, dir, t, Some(mri))?;
    let inv = t.lta().inv_xforms[0].m_l.clone().expect("a filled inverse");
    let m = prior_to_source_matrix(g, out, err, &inv, p2t)?;
    Ok(rows4x4(&m).expect("a 4 x 4 real matrix"))
}

/// `GCAwriteSamples(gca, mri, gcas, nsamples, fname)`: a byte volume of `mri`'s extent and header
/// with the atlas's geometry (`GCAcopyDCToMRI`), each sample's prior point mapped to its voxel
/// (`GCApriorToVoxel`: the prior point's position plus half the prior spacing, `floor`ed) set to
/// its label (`Left-undetermined`, 29, for the unknown label and below), written.
#[allow(clippy::too_many_arguments)]
pub fn gca_write_samples(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &Gca,
    mri: &Mri,
    gcas: &[GcaSample],
    fname: &str,
) -> Result<i32, Fatal> {
    let mut dst = mri_alloc(
        g,
        out,
        err,
        mri.vg.width,
        mri.vg.height,
        mri.vg.depth,
        MRI_UCHAR,
    )?;
    mri_copy_header(g, out, err, mri, Some(&mut dst))?;
    gca_copy_dc_to_mri(g, out, err, gca, &mut dst)?;
    let m = larmorx_freesurfer_core::matrix::matrix_multiply(
        g,
        out,
        err,
        dst.vg.r_to_i.as_ref(),
        gca.prior_i_to_r.as_ref(),
        None,
    )?
    .into_new()
    .expect("two 4 x 4 matrices");
    let half = f64::from(gca.prior_spacing) / 2.0;
    for s in gcas {
        let v = transform_with_matrix(&m, f64::from(s.xp), f64::from(s.yp), f64::from(s.zp));
        let (xv, yv, zv) = (
            (v[0] + half).floor() as i32,
            (v[1] + half).floor() as i32,
            (v[2] + half).floor() as i32,
        );
        let label = if s.label > 0 {
            s.label
        } else {
            Left_undetermined
        };
        mri_set_vox_val(g, err, &mut dst, xv, yv, zv, 0, label as f32, 0)?;
    }
    write(g, out, err, env, dir, &mut dst, fname)?;
    Ok(NO_ERROR)
}

/// `GCAtransformAndWriteSamples(gca, mri, gcas, nsamples, fname, transform)`: a byte volume of
/// `mri`'s extent and header, each sample whose prior point maps inside it (through the
/// transform's inverse) set to its label (29 for the unknown label, 0 below), the sample keeping
/// that voxel; `writing samples to <fname>`, written.
#[allow(clippy::too_many_arguments)]
pub fn gca_transform_and_write_samples(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    _gca: &Gca,
    mri: &Mri,
    gcas: &mut [GcaSample],
    fname: &str,
    t: &mut Transform,
    p2t: &Matrix,
) -> Result<i32, Fatal> {
    let mut dst = mri_alloc(
        g,
        out,
        err,
        mri.vg.width,
        mri.vg.height,
        mri.vg.depth,
        MRI_UCHAR,
    )?;
    mri_copy_header(g, out, err, mri, Some(&mut dst))?;
    let rows = prior_to_source_rows(g, out, err, env, dir, t, mri, p2t)?;
    for s in gcas.iter_mut() {
        let (code, [xv, yv, zv]) = gca_prior_to_source_voxel(g, &rows, &dst, [s.xp, s.yp, s.zp]);
        if code != NO_ERROR {
            continue;
        }
        let label = if s.label > 0 {
            s.label
        } else if s.label == 0 {
            Left_undetermined
        } else {
            0
        };
        mri_set_vox_val(g, err, &mut dst, xv, yv, zv, 0, label as f32, 0)?;
        s.x = xv;
        s.y = yv;
        s.z = zv;
    }
    let _ = writeln!(out, "writing samples to {fname}");
    write(g, out, err, env, dir, &mut dst, fname)?;
    let _ = out.flush();
    Ok(NO_ERROR)
}

/// `gcaComputeSampleConditionalDensity(gcas, vals, ninputs, label)`: the sample's own Gaussian
/// (the label is not used) at `vals`: `1 / sqrt(det) * exp(-dist)` with `dist` the squared
/// Mahalanobis distance.
#[allow(clippy::too_many_arguments)]
fn sample_conditional_density(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    s: &GcaSample,
    vals: &[f32],
    ninputs: i32,
) -> Result<f64, Fatal> {
    let dist = gca_sample_mah_dist(g, out, err, s, vals, ninputs)?;
    let det = sample_covariance_determinant(g, out, err, s, ninputs)?;
    Ok(1.0 / det.sqrt() * libm.exp(-dist))
}

/// `GCAtransformAndWriteSamplePvals(gca, mri, gcas, nsamples, fname, transform)`: a `float`
/// volume of `mri`'s extent and header with the transform's destination geometry
/// (`TransformSetMRIVolGeomToDst`); each sample whose prior point maps inside gets its label's
/// posterior there (its density times its label's prior over the same density times every prior
/// of its prior point, when that sum is not 0), and keeps that voxel; `writing sample pvals to
/// <fname>`, written.
#[allow(clippy::too_many_arguments)]
pub fn gca_transform_and_write_sample_pvals(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    libm: &Libm,
    gca: &Gca,
    mri: &Mri,
    gcas: &mut [GcaSample],
    fname: &str,
    t: &mut Transform,
    p2t: &Matrix,
) -> Result<i32, Fatal> {
    let mut dst = mri_alloc(
        g,
        out,
        err,
        mri.vg.width,
        mri.vg.height,
        mri.vg.depth,
        MRI_FLOAT,
    )?;
    mri_copy_header(g, out, err, mri, Some(&mut dst))?;
    transform_set_mri_vol_geom_to_dst(g, err, t, &mut dst)?;
    let rows = prior_to_source_rows(g, out, err, env, dir, t, mri, p2t)?;
    let nu = gca.ninputs.max(1) as usize;
    let mut vals = vec![0f32; nu];
    for s in gcas.iter_mut() {
        let (code, [xv, yv, zv]) = gca_prior_to_source_voxel(g, &rows, &dst, [s.xp, s.yp, s.zp]);
        if code != NO_ERROR {
            continue;
        }
        let Some(gcap) = gca.prior(s.xp, s.yp, s.zp) else {
            continue;
        };
        load_vals(
            g,
            err,
            mri,
            xv as f32,
            yv as f32,
            zv as f32,
            &mut vals,
            gca.ninputs,
        );
        let mut pval = sample_conditional_density(g, out, err, libm, s, &vals, gca.ninputs)?;
        pval = sse::mul64(pval, f64::from(get_prior(gcap, s.label)));
        let mut total = 0.0f64;
        let nl = (gcap.nlabels.max(0) as usize).min(gcap.priors.len());
        for i in 0..nl {
            let p = sample_conditional_density(g, out, err, libm, s, &vals, gca.ninputs)?;
            total = sse::add64(total, sse::mul64(p, f64::from(gcap.priors[i])));
        }
        if total.abs() >= 1e-15 {
            pval = sse::div64(pval, total);
        }
        mri_set_vox_val(g, err, &mut dst, xv, yv, zv, 0, pval as f32, 0)?;
        s.x = xv;
        s.y = yv;
        s.z = zv;
    }
    let _ = writeln!(out, "writing sample pvals to {fname}");
    write(g, out, err, env, dir, &mut dst, fname)?;
    let _ = out.flush();
    Ok(NO_ERROR)
}

/// `GCAtransformAndWriteSampleMeans(gca, mri, gcas, nsamples, fname, transform)`: a `float`
/// volume of the atlas's inputs as frames, `mri`'s extent and header, each sample whose prior
/// point maps inside holding its class's means, the sample keeping that voxel; `writing sample
/// pvals to <fname>` (FreeSurfer's words), written.
#[allow(clippy::too_many_arguments)]
pub fn gca_transform_and_write_sample_means(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &Gca,
    mri: &Mri,
    gcas: &mut [GcaSample],
    fname: &str,
    t: &mut Transform,
    p2t: &Matrix,
) -> Result<i32, Fatal> {
    let mut dst = mri_alloc_sequence(
        g,
        out,
        err,
        mri.vg.width,
        mri.vg.height,
        mri.vg.depth,
        MRI_FLOAT,
        gca.ninputs,
    )?;
    mri_copy_header(g, out, err, mri, Some(&mut dst))?;
    let rows = prior_to_source_rows(g, out, err, env, dir, t, mri, p2t)?;
    for s in gcas.iter_mut() {
        let (code, [xv, yv, zv]) = gca_prior_to_source_voxel(g, &rows, &dst, [s.xp, s.yp, s.zp]);
        if code != NO_ERROR {
            continue;
        }
        for f in 0..gca.ninputs.max(0) {
            mri_set_vox_val(g, err, &mut dst, xv, yv, zv, f, s.means[f as usize], 0)?;
        }
        s.x = xv;
        s.y = yv;
        s.z = zv;
    }
    let _ = writeln!(out, "writing sample pvals to {fname}");
    write(g, out, err, env, dir, &mut dst, fname)?;
    let _ = out.flush();
    Ok(NO_ERROR)
}

/// `GCAremoveOutlyingSamples(gca, gcas, mri, transform, nsamples, nsigma)`: every sample of a
/// label above 0 whose prior point maps inside the volume and whose Mahalanobis distance there is
/// at least `nsigma` gets the log probability -1000000 and the unknown label. The count removed.
#[allow(clippy::too_many_arguments)]
pub fn gca_remove_outlying_samples(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &Gca,
    gcas: &mut [GcaSample],
    mri: &Mri,
    t: &mut Transform,
    p2t: &Matrix,
    nsigma: f32,
) -> Result<i32, Fatal> {
    let rows = prior_to_source_rows(g, out, err, env, dir, t, mri, p2t)?;
    let nu = gca.ninputs.max(1) as usize;
    let mut vals = vec![0f32; nu];
    let mut nremoved = 0;
    for s in gcas.iter_mut() {
        if s.label <= 0 {
            continue;
        }
        let (code, [x, y, z]) = gca_prior_to_source_voxel(g, &rows, mri, [s.xp, s.yp, s.zp]);
        if code != NO_ERROR {
            continue;
        }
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
        let dist = gca_sample_mah_dist(g, out, err, s, &vals, gca.ninputs)?.sqrt();
        if dist >= f64::from(nsigma) {
            nremoved += 1;
            s.log_p = OUTSIDE_LOG_P as f32;
            s.label = 0;
        }
    }
    Ok(nremoved)
}

/// `GCArankSamples(gca, gcas, nsamples, ordered_indices)`: the samples' indices from the most to
/// the least likely (glibc's `qsort` by `compare_sort_probabilities`, a stable merge sort for
/// these arrays, read backwards: equal log probabilities in decreasing index order).
pub fn gca_rank_samples(gcas: &[GcaSample]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..gcas.len()).collect();
    idx.sort_by(|&a, &b| {
        let (pa, pb) = (gcas[a].log_p, gcas[b].log_p);
        if pa > pb {
            std::cmp::Ordering::Greater
        } else if pa < pb {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    });
    idx.reverse();
    idx
}

/// The bias field's value at `(x, y, z)`: inside the field its voxel; outside it (FS-1388: a
/// volume of odd extent, whose field down- and upsampled is a voxel short) FreeSurfer reads on
/// through the field's memory: with `reproduce` the voxel that flat position names (`NO_BIAS`
/// past its end), by default the nearest voxel of the field.
fn bias_at(
    g: &mut Globals,
    err: &mut dyn Write,
    bias: &Mri,
    x: i32,
    y: i32,
    z: i32,
) -> Result<f32, Fatal> {
    let (w, h, d) = (bias.vg.width, bias.vg.height, bias.vg.depth);
    if x < w && y < h && z < d {
        return mri_get_vox_val(g, err, bias, x, y, z, 0, 0);
    }
    g.notices.add(
        &FS_1388,
        "GCAnormalizeSamples: a volume of odd extent: its bias field is a voxel short and FreeSurfer reads past it",
    );
    if g.notices.reproduce() {
        // a column past a row's end reads on into the next row (the rows lie one after the
        // other); a row or slice past the end reads memory the field does not own (NO_BIAS here)
        if y < h && z < d {
            let flat = (i64::from(z) * i64::from(h) + i64::from(y)) * i64::from(w) + i64::from(x);
            let (x2, rest) = ((flat % i64::from(w)) as i32, flat / i64::from(w));
            let (y2, z2) = ((rest % i64::from(h)) as i32, (rest / i64::from(h)) as i32);
            if z2 < d {
                return mri_get_vox_val(g, err, bias, x2, y2, z2, 0, 0);
            }
        }
        return Ok(NO_BIAS as f32);
    }
    mri_get_vox_val(g, err, bias, x.min(w - 1), y.min(h - 1), z.min(d - 1), 0, 0)
}

/// `GCAnormalizeSamples(mri_in, gca, gcas, nsamples, transform, ctl_point_fname)`: a bias field
/// (in thousandths, 1000 by default) from the samples of a label above 0 (29 and 61 made unknown)
/// at the voxels their prior points map to (the mean over the inputs of `1000 * mean / value`, a
/// value of 0 taken as 1), and from the control points of `ctl_point_fname` (each voxel's most
/// likely white matter, cerebellar white matter or brain stem class, clamped to 750..1250; or
/// `1000 * 110 / value` of the most T1-like input without samples); its outliers (beyond 4
/// standard deviations, `bias field = <mean> +- <sd>`, `<n> of <total> control points
/// discarded`) reset; spread by a Voronoi diagram, smoothed (downsampled by 2, a Gaussian of 16,
/// upsampled, a Gaussian of 2); each input voxel times its bias (bytes clamped to 0..255 and
/// rounded, shorts and unsigned shorts rounded and wrapped). FS-1389: another type gives
/// `GCAnormalizeSamples: unsupported input type <t>` and no volume.
#[allow(clippy::too_many_arguments)]
pub fn gca_normalize_samples(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    mri_in: &Mri,
    gca: &Gca,
    gcas: &mut [GcaSample],
    t: &mut Transform,
    p2t: &Matrix,
    ctl_point_fname: Option<&str>,
) -> Result<Option<Mri>, Fatal> {
    let nsamples = gcas.len();
    let mut t1_index = 0i32;
    if nsamples == 0 {
        let mut wm_means = gca_label_mean(
            g,
            gca,
            larmorx_freesurfer_volume::cma::Left_Cerebral_White_Matter,
        );
        let tmp = gca_label_mean(
            g,
            gca,
            larmorx_freesurfer_volume::cma::Right_Cerebral_White_Matter,
        );
        let gm_means = gca_label_mean(g, gca, larmorx_freesurfer_volume::cma::Left_Cerebral_Cortex);
        let mut cnr = sse::sub(wm_means[0], gm_means[0]);
        for r in 0..gca.ninputs.max(0) as usize {
            wm_means[r] = sse::div(sse::add(wm_means[r], tmp[r]), 2.0);
            let d = sse::sub(wm_means[r], gm_means[r]);
            if d > cnr {
                t1_index = r as i32;
                cnr = d;
            }
        }
        let _ = writeln!(
            out,
            "using volume {t1_index} as most T1-weighted for normalization"
        );
    }
    let (width, height, depth) = (mri_in.vg.width, mri_in.vg.height, mri_in.vg.depth);
    let Ret::New(mri_dst) = mri_clone(g, out, err, mri_in, None)? else {
        unreachable!("MRIclone without a destination makes one")
    };
    let mut ctrl = mri_alloc(g, out, err, width, height, depth, MRI_UCHAR)?;
    mri_copy_header(g, out, err, mri_in, Some(&mut ctrl))?;
    let mut bias = mri_alloc(g, out, err, width, height, depth, MRI_SHORT)?;
    mri_copy_header(g, out, err, mri_in, Some(&mut bias))?;
    if let Some(f) = ctl_point_fname {
        let mut st = NormState::default();
        mri_3d_use_file_control_points(g, out, err, env, dir, &mut st, &mut ctrl, f)?;
        mri_norm_add_file_control_points(g, out, err, &mut st, &mut ctrl, CONTROL_MARKED, None)?;
    }
    let tal = template_to_prior_matrix(gca);
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                mri_set_vox_val(g, err, &mut bias, x, y, z, 0, NO_BIAS as f32, 0)?;
                if mri_get_vox_val(g, err, &ctrl, x, y, z, 0, 0)? != CONTROL_MARKED as f32 {
                    continue;
                }
                if nsamples == 0 {
                    let mut val = 0.0f64;
                    sample_volume_frame(
                        g,
                        err,
                        mri_in,
                        f64::from(x),
                        f64::from(y),
                        f64::from(z),
                        t1_index,
                        &mut val,
                    );
                    let b = (f64::from(NO_BIAS * DEFAULT_DESIRED_WHITE_MATTER_VALUE) / val) as f32;
                    let v = nint(g, f64::from(b)) as i16;
                    mri_set_vox_val(g, err, &mut bias, x, y, z, 0, f32::from(v), 0)?;
                    continue;
                }
                // GCAsourceVoxelToNode (its code always NO_ERROR), then getGCAP: the prior point
                // when the voxel maps inside the prior grid
                let (_, p) = gca_source_voxel_to_prior(g, out, err, env, gca, &tal, t, [x, y, z])?;
                let n = gca_prior_to_node(g, gca, p);
                let (pc, pp) =
                    gca_source_voxel_to_prior(g, out, err, env, gca, &tal, t, [x, y, z])?;
                if pc != NO_ERROR {
                    continue;
                }
                let Some(gcap) = gca.prior(pp[0], pp[1], pp[2]) else {
                    continue;
                };
                let gcan = gca.node(n[0], n[1], n[2]);
                let mut max_p = 0.0f64;
                let mut max_n: i32 = -1;
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for k in 0..nl {
                    let l = i32::from(gcan.labels[k]);
                    if !is_wm(l) && !is_cerebellar_wm(l) && l != Brain_Stem {
                        continue;
                    }
                    let pr = f64::from(get_prior(gcap, l));
                    if pr >= max_p {
                        max_p = pr;
                        max_n = k as i32;
                    }
                }
                if max_n < 0 {
                    continue;
                }
                let gc = &gcan.gcs[max_n as usize];
                let mut b = 0.0f32;
                for input in 0..gca.ninputs.max(0) {
                    let mut val = 0.0f64;
                    sample_volume_frame(
                        g,
                        err,
                        mri_in,
                        f64::from(x),
                        f64::from(y),
                        f64::from(z),
                        input,
                        &mut val,
                    );
                    if val.abs() < f64::from(f32::EPSILON) {
                        val = 1.0;
                    }
                    b = (f64::from(b)
                        + f64::from(NO_BIAS as f32) * (f64::from(gc.means[input as usize]) / val))
                        as f32;
                }
                b = sse::div(b, gca.ninputs as f32);
                if b < MIN_BIAS {
                    b = MIN_BIAS;
                }
                if b > MAX_BIAS {
                    b = MAX_BIAS;
                }
                let v = nint(g, f64::from(b)) as i16;
                mri_set_vox_val(g, err, &mut bias, x, y, z, 0, f32::from(v), 0)?;
            }
        }
    }
    let rows = prior_to_source_rows(g, out, err, env, dir, t, mri_in, p2t)?;
    for s in gcas.iter_mut() {
        let (code, [xv, yv, zv]) =
            gca_prior_to_source_voxel(g, &rows, &mri_dst, [s.xp, s.yp, s.zp]);
        if code != NO_ERROR {
            continue;
        }
        if s.label == 29 || s.label == 61 {
            s.label = 0;
        }
        if s.label > 0 {
            mri_set_vox_val(g, err, &mut ctrl, xv, yv, zv, 0, CONTROL_MARKED as f32, 0)?;
            let mut b = 0.0f32;
            for input in 0..gca.ninputs.max(0) {
                let mut val = 0.0f64;
                sample_volume_frame(
                    g,
                    err,
                    mri_in,
                    f64::from(xv),
                    f64::from(yv),
                    f64::from(zv),
                    input,
                    &mut val,
                );
                if val.abs() < f64::from(f32::EPSILON) {
                    val = 1.0;
                }
                b = (f64::from(b)
                    + f64::from(NO_BIAS as f32) * (f64::from(s.means[input as usize]) / val))
                    as f32;
            }
            b = sse::div(b, gca.ninputs as f32);
            let v = nint(g, f64::from(b)) as i16;
            mri_set_vox_val(g, err, &mut bias, xv, yv, zv, 0, f32::from(v), 0)?;
        } else {
            mri_set_vox_val(g, err, &mut ctrl, xv, yv, zv, 0, CONTROL_NONE as f32, 0)?;
        }
    }
    // the outliers
    let (mut mean, mut sigma) = (0.0f64, 0.0f64);
    let mut num = 0i32;
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                if mri_get_vox_val(g, err, &ctrl, x, y, z, 0, 0)? == CONTROL_MARKED as f32 {
                    num += 1;
                    let b = mri_get_vox_val(g, err, &bias, x, y, z, 0, 0)?;
                    mean = sse::add64(mean, f64::from(b));
                    sigma = sse::add64(sigma, f64::from(sse::mul(b, b)));
                }
            }
        }
    }
    if num > 0 {
        mean = sse::div64(mean, f64::from(num));
        sigma = sse::sub64(sse::div64(sigma, f64::from(num)), sse::mul64(mean, mean)).sqrt();
        let _ = writeln!(
            out,
            "bias field = {} +- {}",
            cf("%2.3f", mean / f64::from(NO_BIAS)),
            cf("%2.3f", sigma / f64::from(NO_BIAS))
        );
    }
    let (mut total, mut ndisc) = (0i32, 0i32);
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                if mri_get_vox_val(g, err, &ctrl, x, y, z, 0, 0)? == CONTROL_MARKED as f32 {
                    let b = mri_get_vox_val(g, err, &bias, x, y, z, 0, 0)?;
                    total += 1;
                    if (f64::from(b) - mean).abs() > sse::mul64(4.0, sigma) {
                        mri_set_vox_val(g, err, &mut ctrl, x, y, z, 0, CONTROL_NONE as f32, 0)?;
                        ndisc += 1;
                        mri_set_vox_val(g, err, &mut bias, x, y, z, 0, NO_BIAS as f32, 0)?;
                    }
                }
            }
        }
    }
    let _ = writeln!(out, "{ndisc} of {total} control points discarded");
    {
        // FreeSurfer passes the field as both source and destination; the source is read only at
        // the control voxels before they are written
        let src = larmorx_freesurfer_mri::copy::mri_copy(g, out, err, &bias, None)?
            .into_new()
            .expect("a copy");
        mri_build_voronoi_diagram(g, out, err, &src, &mut ctrl, Some(&mut bias))?;
    }
    let bias = {
        let Ret::New(down) = mri_downsample2(g, out, err, &bias, None)? else {
            unreachable!("MRIdownsample2 without a destination makes one")
        };
        let kernel = mri_gaussian1d(g, out, err, 16.0, 100)?;
        let Ret::New(smooth) = mri_convolve_gaussian(g, out, err, Pair::New(&down), &kernel)?
        else {
            unreachable!("MRIconvolveGaussian without a destination makes one")
        };
        let Ret::New(up) = mri_upsample2(g, out, err, &smooth, None)? else {
            unreachable!("MRIupsample2 without a destination makes one")
        };
        let kernel = mri_gaussian1d(g, out, err, 2.0, 100)?;
        let Ret::New(smooth) = mri_convolve_gaussian(g, out, err, Pair::New(&up), &kernel)? else {
            unreachable!("MRIconvolveGaussian without a destination makes one")
        };
        smooth
    };
    let mut mri_dst = mri_dst;
    let ty = mri_in.mtype;
    if !matches!(ty, MRI_UCHAR | MRI_SHORT | MRI_USHRT | MRI_FLOAT) {
        g.notices.add(
            &FS_1389,
            format!("GCAnormalizeSamples: a volume of type {ty}: FreeSurfer gives no volume"),
        );
        log::error_printf(
            g,
            err,
            ERROR_UNSUPPORTED,
            &format!("GCAnormalizeSamples: unsupported input type {ty}"),
        );
        return Ok(None);
    }
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                let b = sse::div(bias_at(g, err, &bias, x, y, z)?, NO_BIAS as f32);
                for input in 0..gca.ninputs.max(0) {
                    let mut val = 0.0f64;
                    sample_volume_frame(
                        g,
                        err,
                        mri_in,
                        f64::from(x),
                        f64::from(y),
                        f64::from(z),
                        input,
                        &mut val,
                    );
                    val = sse::mul64(val, f64::from(b));
                    let v = match ty {
                        MRI_UCHAR => {
                            let c = if val < 0.0 {
                                0.0
                            } else if val > 255.0 {
                                255.0
                            } else {
                                val
                            };
                            f32::from(nint(g, c) as u8)
                        }
                        MRI_SHORT => f32::from(nint(g, val) as i16),
                        MRI_USHRT => f32::from(nint(g, val) as u16),
                        _ => val as f32,
                    };
                    mri_set_vox_val(g, err, &mut mri_dst, x, y, z, input, v, 0)?;
                }
            }
        }
    }
    Ok(Some(mri_dst))
}

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}
