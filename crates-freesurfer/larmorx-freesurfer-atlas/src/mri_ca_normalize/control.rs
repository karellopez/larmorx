// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_normalize`'s control points (`mri_ca_normalize/mri_ca_normalize.cpp` 956-1682, 2178-2307
//! of FreeSurfer 8.2.0; track D's relay 62): the white matter samples of each normalization
//! structure ([`find_control_points`]: its bounding box divided into regions, each region's
//! likeliest uniform samples whose intensity is near the region's histogram peak), the unlikely
//! ones removed ([`discard_unlikely_control_points`]), and the control-point volume's frames
//! ([`copy_ctrl_points_to_volume`], [`copy_ctrl_points_from_volume`], [`fill_in_sample_means`]).
//!
//! FreeSurfer's samples share their mean arrays with the atlas's samples they are copied from; the
//! means a region sets are seen by every later copy until the class's means are put back. The
//! samples here are copies whose means are set at the same steps, which gives the same values on
//! every path (the means a region sets are always set again before they are read).
//!
//! Defects (`larmorx_core::defects`): FS-1461 (a sample moved to a uniform neighbour takes the
//! wrong slice), FS-1462 (a region's histogram written past its bins), FS-1463 (a histogram
//! without a peak), FS-1469 (`-fsamples`' outliers marked at another sample's voxel), FS-1472 (the
//! class means put back past the samples' arrays with several inputs).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;

use larmorx_core::defects::{FS_1461, FS_1462, FS_1463, FS_1469, FS_1472};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_alloc, histo_clear_bins_in_place, histo_find_end_of_peak,
    histo_find_highest_peak_in_region, histo_find_last_peak, histo_find_start_of_peak, histo_init,
    histo_smooth,
};
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::{file_name_remove_extension, nint};
use larmorx_freesurfer_gca::gca::{
    Gca, VERY_UNLIKELY, gca_prior_to_node, gca_source_voxel_to_prior, get_prior,
};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_gca::p2s::{gca_compute_log_sample_probability, prior_to_source};
use larmorx_freesurfer_gca::samples::{
    GcaSample, LogProbability, gca_find_gc, gca_find_prior_gc_in, gca_find_source_gc,
    template_to_prior_matrix,
};
use larmorx_freesurfer_gca::samplesio::{gca_rank_samples, gca_remove_outlying_samples};
use larmorx_freesurfer_gca::transform::{Transform, transform_invert};
use larmorx_freesurfer_mri::lta::MORPH_3D_TYPE;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc_sequence, mri_copy_header};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::io_frames::mri_write_frame;
use larmorx_freesurfer_volume::sample::sample_volume_frame;

use super::main::{Run, cf};

/// `MIN_WM_BIAS_PCT`, `MAX_WM_BIAS_PCT`, `DEFAULT_DESIRED_WHITE_MATTER_VALUE`.
pub const MIN_WM_BIAS_PCT: f64 = 0.8;
pub const MAX_WM_BIAS_PCT: f64 = 1.2;
pub const DEFAULT_DESIRED_WHITE_MATTER_VALUE: f64 = 110.0;
/// `DEFAULT_CLAMP` (`include/gca.h`).
const DEFAULT_CLAMP: f64 = 6.0;
/// `HISTO_WINDOW_SIZE`, `MIN_HISTO_PCT` (`include/mrinorm.h`).
const HISTO_WINDOW_SIZE: i32 = 7;
const MIN_HISTO_PCT: f32 = 0.15;

/// What [`find_control_points`] reads besides the samples: the atlas, the image, the transform,
/// the constant matrices and the settings.
pub struct Ctx<'a> {
    pub gca: &'a Gca,
    pub p2t: &'a Matrix,
    pub libm: &'a Libm,
    pub min_prior: f64,
    pub sample_fname: Option<&'a str>,
}

/// `FZERO(x)`.
fn fz(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// `MRIsampleVolumeFrame(mri, x, y, z, frame, &val)` at a voxel.
fn sample(g: &mut Globals, r: &mut Run, mri: &Mri, x: i32, y: i32, z: i32, frame: i32) -> f64 {
    let mut val = 0.0f64;
    sample_volume_frame(
        g,
        r.err,
        mri,
        f64::from(x),
        f64::from(y),
        f64::from(z),
        frame,
        &mut val,
    );
    val
}

/// `gcas_bounding_box(gcas, nsamples, ..)`: the samples' voxels' extent (`(1000000, 1000000,
/// 1000000) --> (-1, -1, -1)` for none).
fn gcas_bounding_box(gcas: &[GcaSample]) -> [i32; 6] {
    let (mut xmin, mut ymin, mut zmin) = (1000000, 1000000, 1000000);
    let (mut xmax, mut ymax, mut zmax) = (-1, -1, -1);
    for s in gcas {
        xmin = xmin.min(s.x);
        ymin = ymin.min(s.y);
        zmin = zmin.min(s.z);
        xmax = xmax.max(s.x);
        ymax = ymax.max(s.y);
        zmax = zmax.max(s.z);
    }
    [xmin, ymin, zmin, xmax, ymax, zmax]
}

/// `min_region_prior(gca, xp, yp, zp, wsize, label)`: the smallest prior of `label` in the prior
/// points within `(wsize - 1) / (2 prior_spacing)` of `(xp, yp, zp)` (inside the grid).
fn min_region_prior(gca: &Gca, p: [i32; 3], wsize: i32, label: i32) -> f64 {
    let own = gca.prior(p[0], p[1], p[2]);
    let mut min_prior = f64::from(own.map_or(VERY_UNLIKELY, |gcap| get_prior(gcap, label)));
    let whalf = (sse::div((wsize - 1) as f32, sse::mul(gca.prior_spacing, 2.0))) as i32;
    for xi in -whalf..=whalf {
        let xk = p[0] + xi;
        if xk < 0 || xk >= gca.prior_width {
            continue;
        }
        for yi in -whalf..=whalf {
            let yk = p[1] + yi;
            if yk < 0 || yk >= gca.prior_height {
                continue;
            }
            for zi in -whalf..=whalf {
                let zk = p[2] + zi;
                if zk < 0 || zk >= gca.prior_depth {
                    continue;
                }
                if let Some(gcap) = gca.prior(xk, yk, zk) {
                    let prior = f64::from(get_prior(gcap, label));
                    if prior < min_prior {
                        min_prior = prior;
                    }
                }
            }
        }
    }
    min_prior
}

/// `uniform_region(gca, mri, transform, x, y, z, wsize, gcas, nsigma)`: whether every input of
/// `mri` is uniform in the `wsize`-wide window around `(x, y, z)` (border voxels repeated): no
/// voxel differs from the centre, and the window's range is no wider, than `nsigma` standard
/// deviations of the class of the sample's label there (the deviation kept within 5 % to 10 % of
/// the centre's value). False where the atlas has no such class.
#[allow(clippy::too_many_arguments)]
fn uniform_region(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    tal: &larmorx_freesurfer_core::affine::AffineMatrix,
    map: &SourceMap,
    t: &mut Transform,
    mri: &Mri,
    v: [i32; 3],
    wsize: i32,
    label: i32,
    nsigma: f32,
) -> Result<bool, Fatal> {
    let gc = match map {
        SourceMap::Matrix(m_l) => gca_find_source_gc(g, gca, tal, m_l, v, label),
        SourceMap::Morph => {
            // `GCAsourceVoxelToNode` through the morph (`TransformSample`), relay 64 of track D
            let (_, p) = gca_source_voxel_to_prior(g, r.out, r.err, r.env, gca, tal, t, v)?;
            let n = gca_prior_to_node(g, gca, p);
            gca_find_gc(gca, n[0], n[1], n[2], label)
        }
    };
    let Some(gc) = gc else {
        return Ok(false);
    };
    let ni = gca.ninputs.max(0) as usize;
    let whalf = (wsize - 1) / 2;
    let (xt, yt, zt) = (
        mri.xi.as_deref().expect("an allocated volume"),
        mri.yi.as_deref().expect("an allocated volume"),
        mri.zi.as_deref().expect("an allocated volume"),
    );
    let mut d = 0usize;
    for n in 0..ni {
        // the n-th diagonal element of the covariance matrix
        let var = gc.covars.get(d).copied().unwrap_or(0.0);
        d += ni - n;
        let mut sigma = f64::from(var).sqrt();
        let val0 = sample(g, r, mri, v[0], v[1], v[2], n as i32);
        if sigma < sse::mul64(0.05, val0) {
            sigma = sse::mul64(0.05, val0);
        }
        if sigma > sse::mul64(0.1, val0) {
            sigma = sse::mul64(0.1, val0);
        }
        let (mut min_val, mut max_val) = (val0, val0);
        let thresh = sse::mul64(f64::from(nsigma), sigma);
        for xk in -whalf..=whalf {
            let xi = Mri::index(xt, v[0] + xk);
            for yk in -whalf..=whalf {
                let yi = Mri::index(yt, v[1] + yk);
                for zk in -whalf..=whalf {
                    let zi = Mri::index(zt, v[2] + zk);
                    let val = sample(g, r, mri, xi, yi, zi, n as i32);
                    if val < min_val {
                        min_val = val;
                    }
                    if val > max_val {
                        max_val = val;
                    }
                    if (val - val0).abs() > thresh || (max_val - min_val).abs() > thresh {
                        return Ok(false);
                    }
                }
            }
        }
    }
    Ok(true)
}

/// How `GCAfindSourceGC` maps a source voxel to the atlas: a voxel-to-voxel transform's matrix,
/// or a morph (through the transform itself: `TransformSample`).
enum SourceMap {
    Matrix(Matrix),
    Morph,
}

/// [`SourceMap`] of the program's transform.
fn source_map(t: &Transform) -> SourceMap {
    if t.ttype == MORPH_3D_TYPE {
        return SourceMap::Morph;
    }
    SourceMap::Matrix(
        t.lta().xforms[0]
            .m_l
            .clone()
            .expect("a linear transform read from a file has its matrix"),
    )
}

/// `hsmooth->bins[b]` (FS-1463: a bin outside the histogram, -1 when no peak was found, reads
/// memory FreeSurfer does not own; 0 here, in both modes, noted).
fn bin_at(g: &mut Globals, h: &Histogram, b: i32, what: &str) -> f32 {
    if b >= 0
        && let Some(&v) = h.bins.get(b as usize)
    {
        return v;
    }
    g.notices.add(
        &FS_1463,
        format!(
            "{what}: a histogram bin {b} outside its {} bins read (0 used)",
            h.nbins
        ),
    );
    0.0
}

/// One region's histogram statistics (`find_control_points` 1180-1267): for each input the
/// samples of value 0 dropped, the histogram of the others' values (bins by whole intensity,
/// smoothed with a sigma of 2) and its highest peak above bin 0 as the region's mean. `None` for
/// an input whose histogram has no peak (FreeSurfer's `break`: the means of that input are the sum
/// of its values, those of later inputs not computed).
#[allow(clippy::too_many_arguments)]
fn region_means(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    mri: &Mri,
    region: &mut Vec<GcaSample>,
    histo: &mut Histogram,
    hsmooth: &mut Histogram,
    means: &mut [f64],
    label: i32,
) -> Result<(), Fatal> {
    let ni = gca.ninputs.max(0) as usize;
    for n in 0..ni {
        larmorx_freesurfer_core::histo::histo_clear_in_place(histo);
        let nb = histo.nbins;
        histo_init(g, r.err, Some(histo), nb, 0.0, 255.0)?;
        let nb = hsmooth.nbins;
        histo_init(g, r.err, Some(hsmooth), nb, 0.0, 255.0)?;
        let (mut sum, mut sum2) = (0.0f64, 0.0f64);
        let mut i = 0usize;
        while i < region.len() {
            let s = &region[i];
            let val = sample(g, r, mri, s.x, s.y, s.z, n as i32);
            if fz(val) {
                region.remove(i);
                continue;
            }
            let b = val as i32;
            match usize::try_from(b)
                .ok()
                .filter(|&b| b < histo.nbins as usize)
            {
                Some(b) => histo.counts[b] += 1.0,
                None => {
                    g.notices.add(
                        &FS_1462,
                        format!(
                            "mri_ca_normalize: a region's histogram of {} bins counts the intensity {val}, past its bins",
                            histo.nbins
                        ),
                    );
                    if !g.notices.reproduce() && b >= 0 {
                        // the histogram grows to hold it
                        let len = b as usize + 1;
                        histo.counts.resize(len, 0.0);
                        histo.bins.resize(len, 0.0);
                        histo.nbins = len as i32;
                        histo.max_bins = histo.max_bins.max(len as i32);
                        histo.counts[b as usize] += 1.0;
                    }
                }
            }
            sum = sse::add64(sum, val);
            sum2 = sse::add64(sum2, sse::mul64(val, val));
            i += 1;
        }
        if hsmooth.nbins < histo.nbins {
            // the default's grown histogram: the smoothed one matches it
            let len = histo.nbins as usize;
            hsmooth.counts.resize(len, 0.0);
            hsmooth.bins.resize(len, 0.0);
            hsmooth.max_bins = hsmooth.max_bins.max(histo.nbins);
            hsmooth.nbins = histo.nbins;
        }
        histo_smooth(g, histo, Some(hsmooth), 2.0);
        let nb = hsmooth.nbins;
        let peak = histo_find_highest_peak_in_region(hsmooth, 1, nb);
        if peak < 0 {
            means[n] = sum;
            if n + 1 < ni {
                g.notices.add(
                    &FS_1463,
                    "mri_ca_normalize: a region's histogram has no peak: FreeSurfer leaves the means of the later inputs as before (never set at first; 0 here)",
                );
            }
            return Ok(());
        }
        let (mut mean, mut var) = (0.0f64, 0.0f64);
        for s in region.iter() {
            if s.label < 0 {
                continue;
            }
            let val = sample(g, r, mri, s.x, s.y, s.z, n as i32);
            mean = sse::add64(mean, val);
            var = sse::add64(var, sse::mul64(val, val));
        }
        let ns = region.len() as f64;
        mean = sse::div64(mean, ns);
        var = sse::sub64(sse::div64(var, ns), sse::mul64(mean, mean));
        means[n] = f64::from(peak);
        if verbose_on(g) {
            let _ = writeln!(
                r.out,
                "\tlabel {}[{n}]: {} +- {}",
                cma_label_to_name(label),
                cf("%2.1f", means[n]),
                cf("%2.1f", var.sqrt())
            );
        }
    }
    Ok(())
}

/// `find_control_points(gca, gcas, total_samples, &norm_samples, nregions, label, mri_in,
/// transform, min_prior, ctrl_point_pct, sample_fname)`: the control points of structure `label`
/// (see the module); `range`: the input's `MRIvalRange`.
#[allow(clippy::too_many_arguments)]
pub fn find_control_points(
    g: &mut Globals,
    r: &mut Run,
    c: &Ctx,
    gcas_total: &[GcaSample],
    nregions: i32,
    label: i32,
    mri_in: &Mri,
    t: &mut Transform,
    range: (f32, f32),
) -> Result<Vec<GcaSample>, Fatal> {
    let gca = c.gca;
    let mut mri_ctrl = None;
    let mut fname_only = String::new();
    if let Some(sf) = c.sample_fname {
        let mut m = mri_alloc_sequence(
            g,
            r.out,
            r.err,
            mri_in.vg.width,
            mri_in.vg.height,
            mri_in.vg.depth,
            MRI_FLOAT,
            2,
        )?;
        mri_copy_header(g, r.out, r.err, mri_in, Some(&mut m))?;
        fname_only = file_name_remove_extension(sf);
        mri_ctrl = Some(m);
    }
    // MRIvalRange of the input: the same for the structures of one pass (computed once there)
    let (fmin, fmax) = range;
    let nbins = larmorx_freesurfer_gca::gca::to_int(
        g,
        f64::from(sse::add(sse::sub(fmax, fmin), 1.0)),
        "mri_ca_normalize",
    );
    let mut histo = histo_alloc(g, r.err, nbins)?;
    let mut hsmooth = histo_alloc(g, r.err, nbins)?;
    let mut gcas: Vec<GcaSample> = Vec::new();
    for s in gcas_total {
        if s.label != label {
            continue;
        }
        if let Some(m) = mri_ctrl.as_mut() {
            mri_set_vox_val(g, r.err, m, s.x, s.y, s.z, 0, 1.0, 0)?;
        }
        gcas.push(s.clone());
    }
    let _ = writeln!(
        r.out,
        "found {} control points for structure...",
        gcas.len()
    );
    if gcas.is_empty() {
        return Ok(Vec::new());
    }
    let nsamples = gcas.len();
    let [xmin, ymin, zmin, xmax, ymax, zmax] = gcas_bounding_box(&gcas);
    let _ = writeln!(
        r.out,
        "bounding box ({xmin}, {ymin}, {zmin}) --> ({xmax}, {ymax}, {zmax})"
    );
    let tal = template_to_prior_matrix(gca);
    if let Some(m) = mri_ctrl.as_mut() {
        for x in 0..m.vg.width {
            for y in 0..m.vg.height {
                for z in 0..m.vg.depth {
                    let (code, p) =
                        gca_source_voxel_to_prior(g, r.out, r.err, r.env, gca, &tal, t, [x, y, z])?;
                    // getGCAP gives no prior point outside the grid: getPrior's VERY_UNLIKELY
                    let prior = match (code == NO_ERROR)
                        .then(|| gca.prior(p[0], p[1], p[2]))
                        .flatten()
                    {
                        Some(gcap) => get_prior(gcap, label),
                        None => VERY_UNLIKELY,
                    };
                    mri_set_vox_val(g, r.err, m, x, y, z, 1, prior, 0)?;
                }
            }
        }
    }
    let map = source_map(t);
    let ni = gca.ninputs.max(0) as usize;
    let mut means = vec![0.0f64; ni];
    let mut gcas_norm: Vec<GcaSample> = Vec::new();
    let (prior_wsize, image_wsize) = (5, 3);
    let lp = LogProbability {
        p2t: c.p2t.clone(),
        threads: g.threads.max(1),
        libm: c.libm,
    };
    let show = g.gdiag & DIAG_SHOW != 0 && verbose_on(g);
    for x in 0..nregions {
        for y in 0..nregions {
            for z in 0..nregions {
                let mut nsigma = 1.0f64;
                let mut region: Vec<GcaSample>;
                loop {
                    region = Vec::new();
                    for i in 0..nsamples {
                        let xi = nregions.wrapping_mul(gcas[i].x - xmin) / (xmax - xmin + 1);
                        let yi = nregions.wrapping_mul(gcas[i].y - ymin) / (ymax - ymin + 1);
                        let zi = nregions.wrapping_mul(gcas[i].z - zmin) / (zmax - zmin + 1);
                        let (mut xv, mut yv, mut zv) = (gcas[i].x, gcas[i].y, gcas[i].z);
                        if xi != x
                            || yi != y
                            || zi != z
                            || f64::from(gcas[i].prior) < f64::from(c.min_prior as f32)
                        {
                            continue;
                        }
                        if min_region_prior(
                            gca,
                            [gcas[i].xp, gcas[i].yp, gcas[i].zp],
                            prior_wsize,
                            label,
                        ) < 0.5
                        {
                            if let Some(m) = mri_ctrl.as_mut() {
                                mri_set_vox_val(g, r.err, m, xv, yv, zv, 0, 2.0, 0)?;
                            }
                            continue;
                        }
                        let val_t1 = sample(g, r, mri_in, xv, yv, zv, 0);
                        let (lo, hi) = if gca.ninputs > 1 {
                            (
                                MIN_WM_BIAS_PCT * DEFAULT_DESIRED_WHITE_MATTER_VALUE,
                                MAX_WM_BIAS_PCT * DEFAULT_DESIRED_WHITE_MATTER_VALUE,
                            )
                        } else {
                            // be more conservative
                            (
                                0.75 * MIN_WM_BIAS_PCT * DEFAULT_DESIRED_WHITE_MATTER_VALUE,
                                1.25 * MAX_WM_BIAS_PCT * DEFAULT_DESIRED_WHITE_MATTER_VALUE,
                            )
                        };
                        if val_t1 < lo || val_t1 > hi {
                            if let Some(m) = mri_ctrl.as_mut() {
                                mri_set_vox_val(g, r.err, m, xv, yv, zv, 0, 3.0, 0)?;
                            }
                            continue;
                        }
                        let lab = gcas[i].label;
                        if !uniform_region(
                            g,
                            r,
                            gca,
                            &tal,
                            &map,
                            t,
                            mri_in,
                            [xv, yv, zv],
                            image_wsize,
                            lab,
                            nsigma as f32,
                        )? {
                            let mut found = false;
                            'search: for xk in -1..=1 {
                                for yk in -1..=1 {
                                    for zk in -1..=1 {
                                        if uniform_region(
                                            g,
                                            r,
                                            gca,
                                            &tal,
                                            &map,
                                            t,
                                            mri_in,
                                            [xv + xk, yv + yk, zv + zk],
                                            image_wsize,
                                            lab,
                                            nsigma as f32,
                                        )? {
                                            // a neighbouring voxel is uniform: the sample moves
                                            // there (FS-1461: FreeSurfer's slice offset is the
                                            // row's)
                                            found = true;
                                            let dz = if yk != zk {
                                                g.notices.add(
                                                    &FS_1461,
                                                    "mri_ca_normalize: a control point moved to a uniform neighbour takes the neighbour's row offset as its slice offset",
                                                );
                                                if g.notices.reproduce() { yk } else { zk }
                                            } else {
                                                zk
                                            };
                                            xv += xk;
                                            yv += yk;
                                            zv += dz;
                                            if show {
                                                let _ = writeln!(
                                                    r.out,
                                                    "moving control point ({xv}, {yv}, {zv}) to ({}, {}, {}) for uniformity",
                                                    gcas[i].x, gcas[i].y, gcas[i].z
                                                );
                                            }
                                            gcas[i].x = xv;
                                            gcas[i].y = yv;
                                            gcas[i].z = zv;
                                            break 'search;
                                        }
                                    }
                                }
                            }
                            if !found {
                                if let Some(m) = mri_ctrl.as_mut() {
                                    mri_set_vox_val(g, r.err, m, xv, yv, zv, 0, 4.0, 0)?;
                                }
                                continue;
                            }
                        }
                        if let Some(m) = mri_ctrl.as_mut() {
                            mri_set_vox_val(g, r.err, m, xv, yv, zv, 0, 5.0, 0)?;
                        }
                        region.push(gcas[i].clone());
                    }
                    nsigma *= 1.1;
                    if !(region.len() < 8 && nsigma < 3.0) {
                        break;
                    }
                }
                if region.len() < 8 {
                    // can't reliably estimate statistics
                    continue;
                }
                if verbose_on(g) {
                    let _ = writeln!(
                        r.out,
                        "\t{} total samples found in region ({x}, {y}, {z})",
                        region.len()
                    );
                }
                region_means(
                    g,
                    r,
                    gca,
                    mri_in,
                    &mut region,
                    &mut histo,
                    &mut hsmooth,
                    &mut means,
                    label,
                )?;
                // ignore the atlas's means: use the image's (otherwise the bias field misleads)
                for s in region.iter_mut() {
                    for k in 0..ni.min(s.means.len()) {
                        s.means[k] = means[k] as f32;
                    }
                }
                if t.ttype == MORPH_3D_TYPE {
                    // relay 64 of track D: the samples' log probability through the morph
                    let m = prior_to_source(
                        g, r.out, r.err, r.env, r.dir, t, mri_in, c.p2t, false, true,
                    )?;
                    gca_compute_log_sample_probability(
                        g,
                        r.out,
                        r.err,
                        c.libm,
                        gca,
                        &mut region,
                        mri_in,
                        &m,
                        DEFAULT_CLAMP,
                    )?;
                } else {
                    transform_invert(g, r.out, r.err, r.env, r.dir, t, Some(mri_in))?;
                    let inv = t.lta().inv_xforms[0].m_l.clone().expect("a filled inverse");
                    lp.compute(
                        g,
                        r.out,
                        r.err,
                        gca,
                        &mut region,
                        mri_in,
                        &inv,
                        DEFAULT_CLAMP,
                    )?;
                }
                let ordered = gca_rank_samples(&region);
                gca_remove_outlying_samples(
                    g,
                    r.out,
                    r.err,
                    r.env,
                    r.dir,
                    gca,
                    &mut region,
                    mri_in,
                    t,
                    c.p2t,
                    3.0,
                )?;
                let mut used_in_region = 0;
                for i in 0..region.len() {
                    let j = ordered[i];
                    if region[j].label != label {
                        // an outlier (FS-1469: FreeSurfer marks the voxel of the i-th sample)
                        if let Some(m) = mri_ctrl.as_mut() {
                            let k = if i != j {
                                g.notices.add(
                                    &FS_1469,
                                    "mri_ca_normalize -fsamples: an outlier's mark is written at the voxel of another sample of its region",
                                );
                                if g.notices.reproduce() { i } else { j }
                            } else {
                                j
                            };
                            let s = &region[k];
                            mri_set_vox_val(g, r.err, m, s.x, s.y, s.z, 0, 1.0, 0)?;
                        }
                        continue;
                    }
                    gcas_norm.push(region[j].clone());
                    used_in_region += 1;
                }
                if used_in_region == 0 && !region.is_empty() {
                    let j = ordered[0];
                    let s = &region[j];
                    let _ = writeln!(
                        r.out,
                        "forcing use of sample {j} @ ({}, {}, {})",
                        s.x, s.y, s.z
                    );
                    gcas_norm.push(region[j].clone());
                    used_in_region += 1;
                }
                if verbose_on(g) {
                    let _ = writeln!(r.out, "\t{used_in_region} samples used in region");
                }
            }
        }
    }
    if let Some(m) = mri_ctrl.as_ref() {
        let name = cma_label_to_name(label);
        let f = format!("{fname_only}_init_label{label}.labels.mgz");
        let _ = writeln!(r.out, "writing initial sample points for {name} to {f}");
        mri_write_frame(g, r.out, r.err, r.env, r.dir, m, &f, 0)?;
        let f = format!("{fname_only}_init_label{label}.priors.mgz");
        let _ = writeln!(r.out, "writing initial label priors for {name} to {f}");
        mri_write_frame(g, r.out, r.err, r.env, r.dir, m, &f, 1)?;
    }
    // put the atlas's means back into the samples
    put_back_means(g, gca, &mut gcas_norm, true);
    Ok(gcas_norm)
}

/// The class means (and with `covars` the covariances) of each sample's label at its prior point
/// put back into it (`find_control_points` 1359-1379, `fill_in_sample_means`). FS-1472: with
/// several inputs FreeSurfer copies as many means as covariances (`n (n + 1) / 2`), past the
/// samples' and the classes' arrays of means; larmorx copies the means (`n`), in both modes,
/// noted.
fn put_back_means(g: &mut Globals, gca: &Gca, gcas: &mut [GcaSample], covars: bool) {
    let ni = gca.ninputs.max(0) as usize;
    let nv = ni * (ni + 1) / 2;
    for s in gcas.iter_mut() {
        let Some(gc) = gca_find_prior_gc_in(g, gca, s.xp, s.yp, s.zp, s.label) else {
            continue;
        };
        if nv > ni {
            g.notices.add(
                &FS_1472,
                format!("mri_ca_normalize: {ni} inputs: FreeSurfer copies {nv} class means into each control point's {ni}"),
            );
        }
        let n = ni.min(s.means.len()).min(gc.means.len());
        s.means[..n].copy_from_slice(&gc.means[..n]);
        if covars {
            let n = nv.min(s.covars.len()).min(gc.covars.len());
            s.covars[..n].copy_from_slice(&gc.covars[..n]);
        }
    }
}

/// `fill_in_sample_means(gcas, gca, nsamples)` (`-long`'s control points): the class means put
/// back as [`put_back_means`] (without the covariances).
pub fn fill_in_sample_means(g: &mut Globals, gca: &Gca, gcas: &mut [GcaSample]) {
    put_back_means(g, gca, gcas, false);
}

/// `discard_unlikely_control_points(gca, gcas, nsamples, mri_in, transform, name)`: for each
/// input the histogram of the samples' values (beyond the first input only those whose first
/// input is in the white matter range), smoothed; its brightest peak (one input) or highest
/// peak, cleared and searched again (at most 7 times) until the peak's ratio to the samples'
/// means is within 0.5..2; its extent (to 1 % of the peak) limited to the white matter range
/// (`<name>: limiting intensities to <lo> --> <hi>`); the samples outside it (or, with several
/// inputs, whose first input is outside the range) get the unknown label;
/// `<n> of <total> (<pct>%) samples deleted`.
#[allow(clippy::too_many_arguments)]
pub fn discard_unlikely_control_points(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    gcas: &mut [GcaSample],
    mri_in: &Mri,
    name: &str,
    extra_norm_range: f64,
    ranges: &[Option<(f32, f32)>],
) -> Result<(), Fatal> {
    let nsamples = gcas.len();
    if nsamples == 0 {
        return Ok(());
    }
    let min_t1 = (1.0 - extra_norm_range) * MIN_WM_BIAS_PCT * DEFAULT_DESIRED_WHITE_MATTER_VALUE;
    let max_t1 = (1.0 + extra_norm_range) * MAX_WM_BIAS_PCT * DEFAULT_DESIRED_WHITE_MATTER_VALUE;
    let mut num = 0i32;
    for n in 0..gca.ninputs.max(0) {
        let mut niter = 0;
        // MRIvalRangeFrame of the input: the same for the structures of one pass
        let (fmin, fmax) = ranges
            .get(n as usize)
            .copied()
            .flatten()
            .unwrap_or((0.0, 0.0));
        let nb = nint(g, f64::from(sse::sub(fmax, fmin))).wrapping_add(1);
        let mut h = histo_init(g, r.err, None, nb, f64::from(fmin), f64::from(fmax))?.unwrap_new();
        for s in gcas.iter() {
            let val = sample(g, r, mri_in, s.x, s.y, s.z, n);
            if n >= 1 {
                let val_t1 = sample(g, r, mri_in, s.x, s.y, s.z, 0);
                if val_t1 < min_t1 || val_t1 > max_t1 {
                    continue;
                }
            }
            let b = nint(g, val - f64::from(fmin));
            match usize::try_from(b).ok().filter(|&b| b < h.counts.len()) {
                Some(b) => h.counts[b] += 1.0,
                None => g.notices.add(
                    &FS_1462,
                    format!("mri_ca_normalize: a histogram of {} bins counts the bin {b}, outside its bins (dropped)", h.nbins),
                ),
            }
        }
        // check whether the peak is unlikely
        let mut hsmooth = histo_smooth(g, &h, None, 2.0).unwrap_new();
        let (mut start, mut end);
        loop {
            let peak = if gca.ninputs == 1 {
                // the brightest peak: with one input it is T1-weighted
                histo_find_last_peak(&hsmooth, HISTO_WINDOW_SIZE, MIN_HISTO_PCT)
            } else {
                histo_find_highest_peak_in_region(&hsmooth, 0, h.nbins - 1)
            };
            end = histo_find_end_of_peak(g, &hsmooth, peak, 0.01);
            start = histo_find_start_of_peak(g, &hsmooth, peak, 0.01);
            let pv = bin_at(g, &hsmooth, peak, "discard_unlikely_control_points");
            let mut mean_ratio = 0.0f64;
            for s in gcas.iter() {
                let m = s.means.get(n as usize).copied().unwrap_or(0.0);
                mean_ratio = sse::add64(mean_ratio, f64::from(sse::div(pv, m)));
            }
            mean_ratio = sse::div64(mean_ratio, nsamples as f64);
            let lo = bin_at(g, &hsmooth, start, "discard_unlikely_control_points");
            let hi = bin_at(g, &hsmooth, end, "discard_unlikely_control_points");
            histo_clear_bins_in_place(&mut hsmooth, f2i(lo), f2i(hi));
            let was = niter;
            niter += 1;
            if was > 5 {
                break;
            }
            if !(mean_ratio < 0.5 || mean_ratio > 2.0) {
                break;
            }
        }
        if f64::from(sse::add(fmin, start as f32)) < min_t1 {
            start = (min_t1 - f64::from(fmin)) as i32;
        }
        if f64::from(sse::add(fmin, end as f32)) > max_t1 {
            end = (max_t1 - f64::from(fmin)) as i32;
        }
        let _ = writeln!(
            r.out,
            "{name}: limiting intensities to {} --> {}",
            cf("%2.1f", f64::from(sse::add(fmin, start as f32))),
            cf("%2.1f", f64::from(sse::add(fmin, end as f32)))
        );
        for s in gcas.iter_mut() {
            let val = sample(g, r, mri_in, s.x, s.y, s.z, n);
            let d = val - f64::from(fmin);
            if d < f64::from(start) || d > f64::from(end) {
                num += 1;
                s.label = 0;
            } else if gca.ninputs > 1 {
                // the first input (norm.mgz) must be in the white matter
                let v0 = sample(g, r, mri_in, s.x, s.y, s.z, 0);
                if v0 < min_t1 || v0 > max_t1 {
                    num += 1;
                    s.label = 0;
                }
            }
        }
    }
    let pct = sse::div(sse::mul(100.0, num as f32), nsamples as f32);
    let _ = writeln!(
        r.out,
        "{num} of {nsamples} ({}%) samples deleted",
        cf("%2.1f", f64::from(pct))
    );
    Ok(())
}

/// A `float` passed as an `int` argument (C's conversion, toward 0; the bins' values are small).
fn f2i(v: f32) -> i32 {
    v as i32
}

/// `copy_ctrl_points_to_volume(gcas, nsamples, mri_ctrl, frame)`: each sample's label in frame
/// `frame` and its first mean in frame `frame + nframes / 2`.
pub fn copy_ctrl_points_to_volume(
    g: &mut Globals,
    r: &mut Run,
    gcas: &[GcaSample],
    mri_ctrl: &mut Mri,
    frame: i32,
) -> Result<(), Fatal> {
    let nregions = mri_ctrl.nframes / 2;
    for s in gcas {
        let m0 = s.means.first().copied().unwrap_or(0.0);
        mri_set_vox_val(g, r.err, mri_ctrl, s.x, s.y, s.z, frame, s.label as f32, 0)?;
        mri_set_vox_val(g, r.err, mri_ctrl, s.x, s.y, s.z, frame + nregions, m0, 0)?;
    }
    Ok(())
}

/// `copy_ctrl_points_from_volume(gca, transform, &nsamples, mri_ctrl, frame)`: a sample at each
/// voxel whose frame `frame` holds a label above 0 (the value made an `int`), x fastest last:
/// its label, its one mean from frame `frame + nframes / 2`, its prior point where the voxel maps
/// inside the prior grid (else 0).
pub fn copy_ctrl_points_from_volume(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    t: &mut Transform,
    mri_ctrl: &Mri,
    frame: i32,
) -> Result<Vec<GcaSample>, Fatal> {
    let nregions = mri_ctrl.nframes / 2;
    let tal = template_to_prior_matrix(gca);
    let mut gcas = Vec::new();
    for x in 0..mri_ctrl.vg.width {
        for y in 0..mri_ctrl.vg.height {
            for z in 0..mri_ctrl.vg.depth {
                let v = mri_get_vox_val(g, r.err, mri_ctrl, x, y, z, frame, 0)?;
                let label =
                    larmorx_freesurfer_gca::gca::to_int(g, f64::from(v), "mri_ca_normalize");
                if label <= 0 {
                    continue;
                }
                let mean = mri_get_vox_val(g, r.err, mri_ctrl, x, y, z, frame + nregions, 0)?;
                let mut s = GcaSample {
                    x,
                    y,
                    z,
                    label,
                    means: vec![mean].into_boxed_slice(),
                    ..GcaSample::default()
                };
                let (code, p) =
                    gca_source_voxel_to_prior(g, r.out, r.err, r.env, gca, &tal, t, [x, y, z])?;
                if code == NO_ERROR {
                    s.xp = p[0];
                    s.yp = p[1];
                    s.zp = p[2];
                }
                gcas.push(s);
            }
        }
    }
    Ok(gcas)
}
