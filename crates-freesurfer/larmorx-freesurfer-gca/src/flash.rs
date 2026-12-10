// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! FLASH atlases (track C's relay 59, for `mri_em_register -flash`, `-flash_parms` and atlases of
//! type FLASH or parameter): the FLASH signal model of `utils/flash.cpp` (`FLASHforwardModel`, its
//! derivatives `dFlash_dT1`, `dFlash_dPD`, the lookup tables `FlashBuildLookupTables` and
//! `compute_T1_PD`), and from `utils/gca.cpp` `GCAcreateFlashGCAfromParameterGCA`,
//! `GCAcreateFlashGCAfromFlashGCA`, `GCAregularizeCovarianceMatrices`, `GCAnormalizeMeans`,
//! `GCArenormalizeToFlash`, `GCAcopyDCToGCA` and `GCAalloc` (FreeSurfer 8.2.0).
//!
//! A parameter atlas holds each class's T1 (ms) and proton density; a FLASH atlas the class's
//! intensities in images of given repetition times, flip angles and echo times. Either is mapped
//! to the input images' sequence: the means through the signal model, the covariances through its
//! Jacobian.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mri-em-register.md`):
//! FS-1445 (an atlas without neighbour statistics: FreeSurfer crashes), FS-1446 (a source Jacobian
//! without a pseudo-inverse: FreeSurfer crashes), FS-1447 (more than 1000 tissue lines), FS-1448
//! (`-debug_label`'s means from memory never written), FS-1449 (a signal model of zero: FreeSurfer
//! stops with status 0).

// FreeSurfer's index loops kept as written
#![allow(clippy::needless_range_loop)]

use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1445, FS_1446, FS_1447, FS_1448, FS_1449};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, Fatal, NO_ERROR,
};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_decomp::matrix_pseudo_inverse;
use larmorx_freesurfer_core::matrix_ops::{
    matrix_identity, matrix_print, matrix_similarity_transform, matrix_transpose,
};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;

use crate::covar::{
    covariance_determinant, gca_fix_singular_covariance_matrices, load_covariance_matrix,
};
use crate::gca::{GCA_FLASH, Gc1d, Gca, GcaNode, GcaPrior, Nbrs, gca_alloc_max};
use crate::gcam::cma_label_to_name;

/// FreeSurfer's exit status after a segmentation fault (as the shell reports it).
const SEGFAULT: i32 = 139;
/// `GCA_NO_FLAGS`.
const GCA_NO_FLAGS: i32 = 0;
/// `DEFAULT_MAX_LABELS_PER_GCAN`.
const DEFAULT_MAX_LABELS_PER_GCAN: i32 = 4;
/// `MIN_DET` of `gca.cpp`.
const MIN_DET: f64 = 1e-7;
/// `MAX_GCA_LABELS`.
const MAX_GCA_LABELS: usize = 1000;
/// `flash.cpp`'s `MIN_T1`, `MAX_T1`, `T1_STEP_SIZE`.
const FLASH_MIN_T1: i32 = 10;
const FLASH_MAX_T1: i32 = 10000;
const T1_STEP_SIZE: i32 = 5;
/// `gca.cpp`'s `MIN_T1` of the covariance mapping.
const COV_MIN_T1: f64 = 50.0;

fn degrees(r: f64) -> f64 {
    r * 180.0 / std::f64::consts::PI
}

/// `DZERO(x)`: `fabs(x) < 1e-7` (`macros.h`).
fn dzero(x: f64) -> bool {
    x.abs() < 1e-7
}

/// `FZERO(x)`: `fabs(x) < FLT_EPSILON`.
fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// `FLASHforwardModel(T1, PD, TR, flip_angle, TE)`: `PD sin(a) (1 - E1) / (1 - cos(a) E1)` with
/// `E1 = exp(-TR / T1)` (`PD sin(a)` alone for a T1 within 1e-7 of 0); TE is not used.
pub fn flash_forward_model(libm: &Libm, t1: f64, pd: f64, tr: f64, fa: f64, _te: f64) -> f64 {
    let cfa = libm.cos(fa);
    let sfa = libm.sin(fa);
    let e1 = libm.exp(-tr / t1);
    let mut flash = pd * sfa;
    if !dzero(t1) {
        flash *= (1.0 - e1) / (1.0 - cfa * e1);
    }
    flash
}

/// `dFlash_dT1(T1, PD, TR, flip_angle, TE)`.
pub fn dflash_dt1(libm: &Libm, t1: f64, pd: f64, tr: f64, fa: f64, _te: f64) -> f64 {
    let e1 = libm.exp(tr / t1);
    let numer = e1 * pd * tr * (libm.cos(fa) - 1.0) * libm.sin(fa);
    let mut denom = t1 * (e1 - libm.cos(fa));
    denom *= denom;
    if dzero(denom) {
        denom = 0.0001;
    }
    numer / denom
}

/// `dFlash_dPD(T1, PD, TR, flip_angle, TE)`.
pub fn dflash_dpd(libm: &Libm, t1: f64, _pd: f64, tr: f64, fa: f64, _te: f64) -> f64 {
    let e1 = libm.exp(tr / t1);
    let numer = (e1 - 1.0) * libm.sin(fa);
    let mut denom = e1 - libm.cos(fa);
    if dzero(denom) {
        denom = 0.0001;
    }
    numer / denom
}

/// One lookup table of `flash.cpp` (`FLASH_LOOKUP_TABLE`): the signal model at T1 from 10 to
/// 10000 ms in steps of 5, proton density 1.
struct Table {
    tr: f64,
    alpha: f64,
    flash: Vec<f64>,
}

/// `flash.cpp`'s file statics: the lookup tables and the norms table `compute_T1_PD` makes on its
/// first call.
#[derive(Default)]
pub struct FlashTables {
    tables: Vec<Table>,
    norms: Option<Vec<f64>>,
}

impl FlashTables {
    /// `FlashBuildLookupTables(n, TRs, FAs, TEs)`: a table for each sequence not already held (the
    /// same TR and flip angle within `FLT_EPSILON`). More than 50: `<prog>: MAX_FLASH_VOLUMES 50
    /// exceeded`.
    pub fn build(
        &mut self,
        g: &mut Globals,
        err: &mut dyn Write,
        libm: &Libm,
        trs: &[f64],
        fas: &[f64],
        tes: &[f64],
    ) -> Result<(), Fatal> {
        for n in 0..trs.len() {
            if self.find(trs[n], fas[n]).is_some() {
                continue;
            }
            if self.tables.len() >= 50 {
                let p = g.progname.clone();
                log::error_exit(
                    g,
                    err,
                    larmorx_freesurfer_core::log::ERROR_NOMEMORY,
                    &format!("{p}: MAX_FLASH_VOLUMES 50 exceeded"),
                )?;
            }
            let step = f64::from(T1_STEP_SIZE);
            let size = ((f64::from(FLASH_MAX_T1) - f64::from(FLASH_MIN_T1)) / step) as usize + 1;
            let mut flash = vec![0f64; size];
            let mut t1 = f64::from(FLASH_MIN_T1);
            let mut i = 0usize;
            while t1 <= f64::from(FLASH_MAX_T1) {
                if i < size {
                    flash[i] = flash_forward_model(libm, t1, 1.0, trs[n], fas[n], tes[n]);
                }
                i += 1;
                t1 += step;
            }
            self.tables.push(Table {
                tr: trs[n],
                alpha: fas[n],
                flash,
            });
        }
        Ok(())
    }

    /// `find_lookup_table(TR, flip_angle)`.
    fn find(&self, tr: f64, alpha: f64) -> Option<&Table> {
        self.tables
            .iter()
            .find(|t| fzero(t.tr - tr) && fzero(t.alpha - alpha))
    }

    /// `FLASHforwardModelLookup(T1, PD, TR, flip_angle)` (`lookup_flash_value`): the table's entry
    /// at the nearest step (clamped to the table), times PD; without a table the model itself
    /// (TE 3).
    fn lookup(&self, g: &mut Globals, libm: &Libm, t1: f64, pd: f64, tr: f64, fa: f64) -> f64 {
        let Some(t) = self.find(tr, fa) else {
            return flash_forward_model(libm, t1, pd, tr, fa, 3.0);
        };
        let mut index = nint(g, (t1 - f64::from(FLASH_MIN_T1)) / f64::from(T1_STEP_SIZE));
        if index < 0 {
            index = 0;
        }
        if index as usize >= t.flash.len() {
            index = t.flash.len() as i32 - 1;
        }
        pd * t.flash[index as usize]
    }
}

/// What `compute_T1_PD` gives: T1 and PD, or FreeSurfer's stop (`exit(0)` after a message).
pub enum T1Pd {
    Found(f64, f64),
    /// The image vector of length 0: T1 and PD 10, `ERROR_BADPARM`.
    Zero,
}

/// `compute_T1_PD(n, image_vals, TRs, FAs, TEs, &T1, &PD)`: the T1 whose normalized signal
/// vector (through the lookup tables) lies nearest the normalized image vector, by halving the
/// T1 range around the best of three points until the points lie within 3 table steps; PD the
/// image vector's length over the model's. The norms table is made on the first call from that
/// call's sequences (FreeSurfer's static). FS-1449: a norm of 0 (or a PD not finite) ends
/// FreeSurfer with status 0 after a message; larmorx gives status 1 by default (reproduce: 0).
#[allow(clippy::too_many_arguments)]
pub fn compute_t1_pd(
    g: &mut Globals,
    out: &mut dyn Write,
    libm: &Libm,
    t: &mut FlashTables,
    image_vals: &[f32],
    trs: &[f64],
    fas: &[f64],
) -> Result<T1Pd, Fatal> {
    let nv = image_vals.len();
    let stop = |g: &mut Globals, out: &mut dyn Write, msg: String| -> Fatal {
        let _ = writeln!(out, "{msg}");
        let _ = out.flush();
        g.notices.add(
            &FS_1449,
            "compute_T1_PD: a FLASH signal of length 0: FreeSurfer stops with status 0",
        );
        if g.notices.reproduce() {
            Fatal::Exit(0)
        } else {
            Fatal::Exit(1)
        }
    };
    if t.norms.is_none() {
        let n =
            nint(g, f64::from((FLASH_MAX_T1 - FLASH_MIN_T1) / T1_STEP_SIZE)).max(0) as usize + 1;
        let mut norms = vec![0f64; n];
        let mut t1 = f64::from(FLASH_MIN_T1);
        let mut j = 0usize;
        while t1 < f64::from(FLASH_MAX_T1) {
            let mut norm_pred = 0.0f64;
            for i in 0..nv {
                let p = t.lookup(g, libm, t1, 1.0, trs[i], fas[i]);
                norm_pred += p * p;
            }
            norms[j] = norm_pred.sqrt();
            if fzero(norms[j]) {
                return Err(stop(g, out, format!("norms[{j}] is zero!")));
            }
            t1 += f64::from(T1_STEP_SIZE);
            j += 1;
        }
        t.norms = Some(norms);
    }
    let norms = t.norms.clone().expect("made above");
    let mut vals: Vec<f32> = image_vals.to_vec();
    let mut norm_im = 0.0f64;
    for &v in &vals {
        norm_im += f64::from(sse::mul(v, v));
    }
    norm_im = norm_im.sqrt();
    if fzero(norm_im) {
        return Ok(T1Pd::Zero);
    }
    for v in vals.iter_mut() {
        *v = (f64::from(*v) / norm_im) as f32;
    }
    let to_index = |g: &mut Globals, t1: f64| {
        nint(g, (t1 - f64::from(FLASH_MIN_T1)) / f64::from(T1_STEP_SIZE))
    };
    let norm_at = |j: i32| norms.get(j.max(0) as usize).copied().unwrap_or(0.0);
    let mut mid_t1 = f64::from((FLASH_MAX_T1 - FLASH_MIN_T1) / 2);
    let mut mid_j = to_index(g, mid_t1);
    let mut range = f64::from((FLASH_MAX_T1 - FLASH_MIN_T1) / 2);
    let mut mid_norm = norm_at(mid_j);
    let mut mid_sse = 0.0f64;
    for i in 0..nv {
        let p = t.lookup(g, libm, mid_t1, 1.0, trs[i], fas[i]) / mid_norm;
        let e = p - f64::from(vals[i]);
        mid_sse += e * e;
    }
    let mut best_t1 = mid_t1;
    let mut best_pd = norm_im / mid_norm;
    if fzero(mid_norm) {
        return Err(stop(
            g,
            out,
            format!("mid norm=0 at {mid_j} ({})", cfmt::f(mid_t1, 1)),
        ));
    }
    loop {
        let mut upper_t1 = mid_t1 + 0.5 * range;
        let mut lower_t1 = mid_t1 - 0.5 * range;
        if upper_t1 > f64::from(FLASH_MAX_T1) {
            upper_t1 = f64::from(FLASH_MAX_T1);
        }
        if lower_t1 < f64::from(FLASH_MIN_T1) {
            lower_t1 = f64::from(FLASH_MIN_T1);
        }
        let upper_j = to_index(g, upper_t1);
        let lower_j = to_index(g, lower_t1);
        let upper_norm = norm_at(upper_j);
        let lower_norm = norm_at(lower_j);
        if fzero(upper_norm) {
            return Err(stop(
                g,
                out,
                format!("upper norm=0 at {upper_j} ({})", cfmt::f(upper_t1, 1)),
            ));
        }
        if fzero(lower_norm) {
            return Err(stop(
                g,
                out,
                format!("lower norm=0 at {lower_j} ({})", cfmt::f(lower_t1, 1)),
            ));
        }
        let (mut lower_sse, mut upper_sse) = (0.0f64, 0.0f64);
        for i in 0..nv {
            let p = t.lookup(g, libm, upper_t1, 1.0, trs[i], fas[i]) / upper_norm;
            let e = p - f64::from(vals[i]);
            upper_sse += e * e;
            let p = t.lookup(g, libm, lower_t1, 1.0, trs[i], fas[i]) / lower_norm;
            let e = p - f64::from(vals[i]);
            lower_sse += e * e;
        }
        if lower_sse <= mid_sse && lower_sse <= upper_sse {
            mid_sse = lower_sse;
            mid_j = lower_j;
            mid_norm = lower_norm;
            mid_t1 = lower_t1;
            best_t1 = lower_t1;
            best_pd = norm_im / lower_norm;
        } else if upper_sse < mid_sse {
            mid_sse = upper_sse;
            mid_j = upper_j;
            mid_norm = upper_norm;
            mid_t1 = upper_t1;
            best_t1 = upper_t1;
            best_pd = norm_im / upper_norm;
        }
        let _ = mid_norm;
        if !best_pd.is_finite() {
            return Err(stop(
                g,
                out,
                format!("best_PD is not finite at {mid_j} ({})", cfmt::f(mid_t1, 1)),
            ));
        }
        range /= 2.0;
        if upper_j - lower_j <= 3 {
            break;
        }
    }
    Ok(T1Pd::Found(best_t1, best_pd))
}

/// `GCAalloc(ninputs, prior_spacing, node_spacing, width, height, depth, GCA_NO_FLAGS)`: an atlas
/// of the default geometry whose grids hold empty nodes and prior points (room for 4 classes per
/// node).
#[allow(clippy::too_many_arguments)]
pub fn gca_alloc(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    ninputs: i32,
    prior_spacing: f32,
    node_spacing: f32,
    whd: [i32; 3],
) -> Result<Gca, Fatal> {
    let mut gca = gca_alloc_max(
        g,
        out,
        err,
        ninputs,
        prior_spacing,
        node_spacing,
        whd,
        DEFAULT_MAX_LABELS_PER_GCAN,
        GCA_NO_FLAGS,
        None,
    )?;
    let nn = (gca.node_width.max(0) * gca.node_height.max(0) * gca.node_depth.max(0)) as usize;
    let np = (gca.prior_width.max(0) * gca.prior_height.max(0) * gca.prior_depth.max(0)) as usize;
    gca.nodes = (0..nn)
        .map(|_| GcaNode {
            max_labels: DEFAULT_MAX_LABELS_PER_GCAN,
            ..GcaNode::default()
        })
        .collect();
    gca.priors = (0..np).map(|_| GcaPrior::default()).collect();
    Ok(gca)
}

/// `GCAcopyDCToGCA(gca, gca_dst)`: the direction cosines, centre, the grids' matrices and
/// header volumes.
pub fn gca_copy_dc_to_gca(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Gca,
    dst: &mut Gca,
) -> Result<(), Fatal> {
    dst.x_r = src.x_r;
    dst.y_r = src.y_r;
    dst.z_r = src.z_r;
    dst.x_a = src.x_a;
    dst.y_a = src.y_a;
    dst.z_a = src.z_a;
    dst.x_s = src.x_s;
    dst.y_s = src.y_s;
    dst.z_s = src.z_s;
    dst.c_r = src.c_r;
    dst.c_a = src.c_a;
    dst.c_s = src.c_s;
    dst.node_i_to_r = src.node_i_to_r.clone();
    dst.node_r_to_i = src.node_r_to_i.clone();
    dst.prior_i_to_r = src.prior_i_to_r.clone();
    dst.prior_r_to_i = src.prior_r_to_i.clone();
    dst.tal_i_to_r = src.tal_i_to_r.clone();
    dst.tal_r_to_i = src.tal_r_to_i.clone();
    let copy = |g: &mut Globals,
                out: &mut dyn Write,
                err: &mut dyn Write,
                m: &Option<larmorx_freesurfer_mri::mri::Mri>|
     -> Result<Option<larmorx_freesurfer_mri::mri::Mri>, Fatal> {
        match m {
            Some(m) => Ok(larmorx_freesurfer_mri::copy::mri_copy(g, out, err, m, None)?.into_new()),
            None => Ok(None),
        }
    };
    dst.mri_prior = copy(g, out, err, &src.mri_prior)?;
    dst.mri_node = copy(g, out, err, &src.mri_node)?;
    dst.mri_tal = copy(g, out, err, &src.mri_tal)?;
    Ok(())
}

/// The prior grid copied from `src` into `dst` (the grids' common points).
fn copy_priors(src: &Gca, dst: &mut Gca) {
    for x in 0..dst.prior_width {
        for y in 0..dst.prior_height {
            for z in 0..dst.prior_depth {
                let Some(s) = src.prior(x, y, z) else {
                    continue;
                };
                let i = ((x * dst.prior_height + y) * dst.prior_depth + z) as usize;
                let d = &mut dst.priors[i];
                let nl = (s.nlabels.max(0) as usize).min(s.labels.len());
                d.nlabels = s.nlabels;
                if s.nlabels > d.max_labels {
                    d.max_labels = s.nlabels;
                }
                d.total_training = s.total_training;
                d.labels = s.labels[..nl].to_vec().into_boxed_slice();
                d.priors = s.priors[..nl.min(s.priors.len())]
                    .to_vec()
                    .into_boxed_slice();
            }
        }
    }
}

/// The neighbour statistics of a source class (FS-1445: a source atlas without them makes
/// FreeSurfer crash; by default the class has none, noted; reproduce: status 139).
fn copy_nbrs(g: &mut Globals, gc: &Gc1d, what: &str) -> Result<Option<Box<Nbrs>>, Fatal> {
    match gc.nbrs.as_ref() {
        Some(b) => Ok(Some(b.clone())),
        None => {
            g.notices.add(
                &FS_1445,
                format!("{what}: an atlas without neighbour statistics: FreeSurfer reads lists it does not have and crashes"),
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
            Ok(None)
        }
    }
}

/// The diagnostic voxel's line of a mapped mean (`Gx`, `Gy`, `Gz`, `-debug_voxel`).
#[allow(clippy::too_many_arguments)]
fn debug_mean(
    out: &mut dyn Write,
    x: i32,
    y: i32,
    z: i32,
    label: i32,
    i: usize,
    fa: f64,
    t1: f64,
    pd: f64,
    mean: f32,
) {
    let _ = writeln!(
        out,
        "gcan({x}, {y}, {z}) {}: image[{i}] (fa={}) predicted mean ({},{}) --> {}",
        cma_label_to_name(label),
        cfmt::f(degrees(fa), 1),
        cfmt::f(t1, 1),
        cfmt::f(pd, 1),
        cfmt::f(f64::from(mean), 1)
    );
}

fn print_cov(g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write, m: &Matrix) {
    let _ = writeln!(out, "predicted covariance matrix:");
    let mut sink: Vec<u8> = Vec::new();
    let mut none = std::io::sink();
    matrix_print(g, Some(&mut sink), &mut none, err, Some(m), 5);
    let _ = out.write_all(&sink);
    let _ = out.flush();
}

/// `-debug_label`'s summary: each input's mean over the label's classes (FS-1448: FreeSurfer's
/// sums start from memory never written; here from 0, noted).
fn label_summary(g: &mut Globals, out: &mut dyn Write, label: i32, sums: &[f64], count: i32) {
    g.notices.add(
        &FS_1448,
        "-debug_label with a FLASH mapping: FreeSurfer's label means start from memory never written",
    );
    let _ = write!(
        out,
        "label {} ({label}): means = ",
        cma_label_to_name(label)
    );
    for &s in sums {
        let _ = write!(out, "{} ", cfmt::f(s / f64::from(count), 1));
    }
    let _ = writeln!(out);
}

/// The upper triangle of a covariance matrix, row by row.
fn upper(m: &Matrix, n: usize) -> Vec<f32> {
    let mut v = Vec::with_capacity(n * (n + 1) / 2);
    for i in 0..n {
        for j in i..n {
            v.push(m.relt(i as i32 + 1, j as i32 + 1));
        }
    }
    v
}

/// What both mappings share: the destination atlas allocated like the source, its priors copied.
fn new_like(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Gca,
    n: i32,
) -> Result<Gca, Fatal> {
    let mut dst = gca_alloc(
        g,
        out,
        err,
        n,
        src.prior_spacing,
        src.node_spacing,
        [
            (src.node_width as f32 * src.node_spacing) as i32,
            (src.node_height as f32 * src.node_spacing) as i32,
            (src.node_depth as f32 * src.node_spacing) as i32,
        ],
    )?;
    copy_priors(src, &mut dst);
    Ok(dst)
}

/// `GCAcreateFlashGCAfromParameterGCA(gca_T1PD, TR, fa, TE, nflash, lambda)`: a FLASH atlas of
/// `nflash` inputs from a parameter atlas (2 inputs, T1 and PD; another count ends the program:
/// `GCAcreateFlashGCAfromParameterGCA: input gca must be T1/PD (ninputs=<n>, should be 2`): the
/// priors copied; each class's label, training counts and neighbour statistics copied; T1 below 0
/// warned about; T1 at least 10 and PD at least 0; the means the signal model of each sequence
/// (`float`), the covariance the identity for a T1 below 50, else `J C J^T` with `J` the model's
/// Jacobian in T1 and PD (`float`); then `GCAregularizeCovarianceMatrices(lambda)`,
/// `GCAfixSingularCovarianceMatrices`, type FLASH and the source's geometry. The TRs, flip angles
/// and TEs of the new atlas stay 0.
#[allow(clippy::too_many_arguments)]
pub fn gca_create_flash_gca_from_parameter_gca(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    src: &Gca,
    tr: &[f64],
    fa: &[f64],
    te: &[f64],
    lambda: f64,
    ggca_label: i32,
) -> Result<Gca, Fatal> {
    if src.ninputs != 2 {
        log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            &format!(
                "GCAcreateFlashGCAfromParameterGCA: input gca must be T1/PD (ninputs={}, should be 2",
                src.ninputs
            ),
        )?;
    }
    let nflash = tr.len();
    let mut dst = new_like(g, out, err, src, nflash as i32)?;
    let mut label_means = vec![0f64; nflash];
    let mut label_count = 0i32;
    for x in 0..dst.node_width {
        for y in 0..dst.node_height {
            for z in 0..dst.node_depth {
                let s = src.node(x, y, z);
                let nl = (s.nlabels.max(0) as usize)
                    .min(s.labels.len())
                    .min(s.gcs.len());
                let mut gcs = Vec::with_capacity(nl);
                for n in 0..nl {
                    let gs = &s.gcs[n];
                    let nbrs = copy_nbrs(g, gs, "GCAcreateFlashGCAfromParameterGCA")?;
                    let label = i32::from(s.labels[n]);
                    let mut t1 = f64::from(gs.means[0]);
                    let mut pd = f64::from(gs.means[1]);
                    if t1 < 0.0 {
                        let _ = writeln!(out, "WARN: ******************************************");
                        let _ = writeln!(
                            out,
                            "WARN: ({x}, {y}, {z}) has T1 = {} < 0 and PD = {}",
                            cfmt::f(t1, 6),
                            cfmt::f(pd, 6)
                        );
                        let _ = writeln!(out, "WARN: nlabels = {}", s.nlabels);
                        for i in 0..nl {
                            let _ = writeln!(out, "WARN: {i}: label = {}", s.labels[i]);
                        }
                        let _ = writeln!(out, "WARN: make T1 = 10 msec");
                        let _ = writeln!(out, "WARN: ******************************************");
                    }
                    t1 = if t1 > 10.0 { t1 } else { 10.0 };
                    pd = if pd > 0.0 { pd } else { 0.0 };
                    if ggca_label == label {
                        label_count += 1;
                    }
                    let debug = x == g.gx
                        && y == g.gy
                        && z == g.gz
                        && (ggca_label < 0 || ggca_label == label);
                    let mut means = vec![0f32; nflash];
                    let mut jac = Matrix::real(nflash as i32, 2);
                    for i in 0..nflash {
                        means[i] = flash_forward_model(libm, t1, pd, tr[i], fa[i], te[i]) as f32;
                        if debug {
                            debug_mean(out, x, y, z, label, i, fa[i], t1, pd, means[i]);
                        }
                        jac.set_relt(
                            i as i32 + 1,
                            1,
                            dflash_dt1(libm, t1, pd, tr[i], fa[i], te[i]) as f32,
                        );
                        jac.set_relt(
                            i as i32 + 1,
                            2,
                            dflash_dpd(libm, t1, pd, tr[i], fa[i], te[i]) as f32,
                        );
                        if label == ggca_label {
                            label_means[i] += f64::from(means[i]);
                        }
                    }
                    let cov = if t1 < COV_MIN_T1 {
                        matrix_identity(g, out, err, nflash as i32, None)?.into_new()
                    } else {
                        let c = load_covariance_matrix(g, out, err, &gs.covars, 2)?;
                        let jt = matrix_transpose(g, out, err, &jac, None)?.into_new();
                        let tmp =
                            matrix_multiply(g, out, err, c.as_ref(), jt.as_ref(), None)?.into_new();
                        matrix_multiply(g, out, err, Some(&jac), tmp.as_ref(), None)?.into_new()
                    };
                    let cov = cov.expect("a covariance matrix");
                    if debug {
                        print_cov(g, out, err, &cov);
                    }
                    gcs.push(Gc1d {
                        means: means.into_boxed_slice(),
                        covars: upper(&cov, nflash).into_boxed_slice(),
                        nbrs,
                        ntraining: gs.ntraining,
                        n_just_priors: gs.n_just_priors,
                        regularized: 0,
                    });
                }
                set_node(&mut dst, x, y, z, s, gcs);
            }
        }
    }
    if ggca_label >= 0 {
        label_summary(g, out, ggca_label, &label_means, label_count);
    }
    gca_regularize_covariance_matrices(g, out, err, libm, &mut dst, lambda)?;
    gca_fix_singular_covariance_matrices(g, out, err, &mut dst)?;
    dst.gtype = GCA_FLASH;
    gca_copy_dc_to_gca(g, out, err, src, &mut dst)?;
    Ok(dst)
}

/// A destination node: the source's label count, training count and labels, the new classes.
fn set_node(dst: &mut Gca, x: i32, y: i32, z: i32, s: &GcaNode, gcs: Vec<Gc1d>) {
    let i = ((x * dst.node_height + y) * dst.node_depth + z) as usize;
    let d = &mut dst.nodes[i];
    let nl = gcs.len();
    d.nlabels = s.nlabels;
    d.total_training = s.total_training;
    if s.nlabels > d.max_labels {
        d.max_labels = s.nlabels;
    }
    d.labels = s.labels[..nl].to_vec().into_boxed_slice();
    d.gcs = gcs.into_boxed_slice();
}

/// `GCAcreateFlashGCAfromFlashGCA(gca_flash_src, TR, fa, TE, nflash)`: a FLASH atlas for new
/// sequences from one for others: the source's lookup tables built; each class's T1 and PD from
/// its means (`compute_T1_PD`; at least 10 and 0), the means the signal model of each new
/// sequence, the covariance the identity for a T1 below 50, else the source covariance taken to
/// T1 and PD through the pseudo-inverse of the source Jacobian, then to the new sequences through
/// theirs; `GCAfixSingularCovarianceMatrices`, type FLASH, the new sequences' parameters and the
/// source's geometry.
#[allow(clippy::too_many_arguments)]
pub fn gca_create_flash_gca_from_flash_gca(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    src: &Gca,
    tr: &[f64],
    fa: &[f64],
    te: &[f64],
    ggca_label: i32,
) -> Result<Gca, Fatal> {
    let ns = src.ninputs.max(0) as usize;
    let (str_, sfa, ste) = (
        src.trs[..ns.min(src.trs.len())].to_vec(),
        src.fas[..ns.min(src.fas.len())].to_vec(),
        src.tes[..ns.min(src.tes.len())].to_vec(),
    );
    let mut tables = FlashTables::default();
    tables.build(g, err, libm, &str_, &sfa, &ste)?;
    let nflash = tr.len();
    let mut dst = new_like(g, out, err, src, nflash as i32)?;
    for n in 0..nflash {
        dst.trs[n] = tr[n];
        dst.fas[n] = fa[n];
        dst.tes[n] = te[n];
    }
    let mut label_means = vec![0f64; nflash];
    let mut label_count = 0i32;
    for x in 0..dst.node_width {
        for y in 0..dst.node_height {
            for z in 0..dst.node_depth {
                let s = src.node(x, y, z);
                let nl = (s.nlabels.max(0) as usize)
                    .min(s.labels.len())
                    .min(s.gcs.len());
                let mut gcs = Vec::with_capacity(nl);
                for n in 0..nl {
                    let gs = &s.gcs[n];
                    let nbrs = copy_nbrs(g, gs, "GCAcreateFlashGCAfromFlashGCA")?;
                    let label = i32::from(s.labels[n]);
                    let (mut t1, mut pd) = match compute_t1_pd(
                        g,
                        out,
                        libm,
                        &mut tables,
                        &gs.means[..ns],
                        &str_,
                        &sfa,
                    )? {
                        T1Pd::Found(a, b) => (a, b),
                        T1Pd::Zero => (f64::from(FLASH_MIN_T1), f64::from(FLASH_MIN_T1)),
                    };
                    t1 = if t1 > 10.0 { t1 } else { 10.0 };
                    pd = if pd > 0.0 { pd } else { 0.0 };
                    if ggca_label == label {
                        label_count += 1;
                    }
                    let mut means = vec![0f32; nflash];
                    let mut jd = Matrix::real(nflash as i32, 2);
                    for i in 0..nflash {
                        means[i] = flash_forward_model(libm, t1, pd, tr[i], fa[i], te[i]) as f32;
                        jd.set_relt(
                            i as i32 + 1,
                            1,
                            dflash_dt1(libm, t1, pd, dst.trs[i], dst.fas[i], dst.tes[i]) as f32,
                        );
                        jd.set_relt(
                            i as i32 + 1,
                            2,
                            dflash_dpd(libm, t1, pd, dst.trs[i], dst.fas[i], dst.tes[i]) as f32,
                        );
                        if label == ggca_label {
                            label_means[i] += f64::from(means[i]);
                        }
                    }
                    let mut js = Matrix::real(ns as i32, 2);
                    for i in 0..ns {
                        js.set_relt(
                            i as i32 + 1,
                            1,
                            dflash_dt1(libm, t1, pd, str_[i], sfa[i], ste[i]) as f32,
                        );
                        js.set_relt(
                            i as i32 + 1,
                            2,
                            dflash_dpd(libm, t1, pd, str_[i], sfa[i], ste[i]) as f32,
                        );
                    }
                    let cov = if t1 < COV_MIN_T1 {
                        matrix_identity(g, out, err, nflash as i32, None)?.into_new()
                    } else {
                        let c = load_covariance_matrix(g, out, err, &gs.covars, ns as i32)?;
                        let Some(pinv) = matrix_pseudo_inverse(g, out, err, &js, None)?.into_new()
                        else {
                            g.notices.add(
                                &FS_1446,
                                format!("GCAcreateFlashGCAfromFlashGCA: node ({x}, {y}, {z}): the source Jacobian has no pseudo-inverse: FreeSurfer crashes"),
                            );
                            if g.notices.reproduce() {
                                return Err(Fatal::Exit(SEGFAULT));
                            }
                            let id = matrix_identity(g, out, err, nflash as i32, None)?.into_new();
                            gcs.push(Gc1d {
                                means: means.into_boxed_slice(),
                                covars: upper(&id.expect("an identity"), nflash).into_boxed_slice(),
                                nbrs,
                                ntraining: gs.ntraining,
                                n_just_priors: gs.n_just_priors,
                                regularized: 0,
                            });
                            continue;
                        };
                        let c = c.expect("a covariance matrix");
                        let t1pd =
                            matrix_similarity_transform(g, out, err, &c, &pinv, None)?.into_new();
                        let t1pd = t1pd.expect("a T1/PD covariance");
                        matrix_similarity_transform(g, out, err, &t1pd, &jd, None)?.into_new()
                    };
                    let cov = cov.expect("a covariance matrix");
                    gcs.push(Gc1d {
                        means: means.into_boxed_slice(),
                        covars: upper(&cov, nflash).into_boxed_slice(),
                        nbrs,
                        ntraining: gs.ntraining,
                        n_just_priors: gs.n_just_priors,
                        regularized: 0,
                    });
                }
                set_node(&mut dst, x, y, z, s, gcs);
            }
        }
    }
    if ggca_label >= 0 {
        label_summary(g, out, ggca_label, &label_means, label_count);
    }
    gca_fix_singular_covariance_matrices(g, out, err, &mut dst)?;
    dst.gtype = GCA_FLASH;
    gca_copy_dc_to_gca(g, out, err, src, &mut dst)?;
    Ok(dst)
}

/// `GCAregularizeCovarianceMatrices(gca, lambda)`: the average variance of each input over the
/// classes with enough training (a class never trained with a determinant above 1, or trained
/// more than 2.5 times its parameters) printed as `average std = <s> ...  using min determinant
/// for regularization = <d>` (`%2.1f`), then `lambda` added to every class's variances.
pub fn gca_regularize_covariance_matrices(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gca: &mut Gca,
    lambda: f64,
) -> Result<i32, Fatal> {
    let ni = gca.ninputs;
    let nu = ni.max(0) as usize;
    let nparams = (ni * (ni + 1)) / 2 + ni;
    let mut vars = vec![0f64; nu.max(1)];
    let mut num = 0i32;
    for k in 0..gca.nodes.len() {
        let nl = (gca.nodes[k].nlabels.max(0) as usize).min(gca.nodes[k].gcs.len());
        for n in 0..nl {
            let gc = &gca.nodes[k].gcs[n];
            let det = covariance_determinant(g, out, err, &gc.covars, ni)?;
            if (gc.ntraining == 0 && det > 1.0)
                || f64::from(gc.ntraining.wrapping_mul(ni)) > 2.5 * f64::from(nparams)
            {
                if let Some(m) = load_covariance_matrix(g, out, err, &gc.covars, ni)? {
                    for r in 0..nu {
                        vars[r] += f64::from(m.relt(r as i32 + 1, r as i32 + 1));
                    }
                }
                num += 1;
            }
        }
    }
    if num >= 1 {
        let _ = write!(out, "average std = ");
        let mut min_det = 1.0f64;
        for r in 0..nu {
            vars[r] /= f64::from(num as f32);
            let _ = write!(out, "{} ", cfmt::f(vars[r].sqrt(), 1));
            min_det *= vars[r];
        }
        min_det /= libm.pow(10.0, f64::from(ni));
        let _ = writeln!(
            out,
            "  using min determinant for regularization = {}",
            cfmt::f(min_det, 1)
        );
    } else {
        let _ = MIN_DET;
    }
    for node in gca.nodes.iter_mut() {
        let nl = (node.nlabels.max(0) as usize).min(node.gcs.len());
        for gc in node.gcs[..nl].iter_mut() {
            let mut v = 0usize;
            for r in 0..nu {
                for c in r..nu {
                    if r == c {
                        if let Some(cv) = gc.covars.get_mut(v) {
                            *cv = (f64::from(*cv) + lambda) as f32;
                        }
                    }
                    v += 1;
                }
            }
        }
    }
    Ok(NO_ERROR)
}

/// `GCAnormalizeMeans(gca, target)`: each class's means scaled so that their length is
/// `target` (a length within `FLT_EPSILON` of 0 left alone).
pub fn gca_normalize_means(gca: &mut Gca, target: f32) -> i32 {
    let ni = gca.ninputs.max(0) as usize;
    for node in gca.nodes.iter_mut() {
        let nl = (node.nlabels.max(0) as usize).min(node.gcs.len());
        for gc in node.gcs[..nl].iter_mut() {
            let mut norm = 0.0f64;
            for f in 0..ni {
                let v = f64::from(gc.means[f]);
                norm += v * v;
            }
            norm = norm.sqrt() / f64::from(target);
            if fzero(norm) {
                norm = 1.0;
            }
            for f in 0..ni {
                gc.means[f] = (f64::from(gc.means[f]) / norm) as f32;
            }
        }
    }
    NO_ERROR
}

/// `GCArenormalizeToFlash(gca, tissue_parms_fname, mri)` in the folder `dir`: each line of the
/// file (`fgetl`: comments and blank lines skipped) a label, T1 and PD (`%d %f %f`), its intensity
/// the signal model at the volume's TR and flip angle (TE 3), then `GCArenormalizeIntensities`.
/// A file that cannot be opened: `GCArenormalizeToFlash: could not open tissue parms file <f>`
/// (`ERROR_NOFILE`); a line that does not parse: `GCArenormalizeToFlash: could not parse <n>th
/// line <line> in <f>` (`ERROR_BADFILE`), nothing renormalized. FS-1447: more than 1000 lines
/// write past FreeSurfer's tables; larmorx keeps them all, in both modes, noted.
#[allow(clippy::too_many_arguments)]
pub fn gca_renormalize_to_flash(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&Path>,
    libm: &Libm,
    gca: &mut Gca,
    fname: &str,
    mri: &larmorx_freesurfer_mri::mri::Mri,
    ggca_label: i32,
) -> Result<i32, Fatal> {
    use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
    let tr = mri.tr;
    let alpha = mri.flip_angle as f32;
    let path = larmorx_freesurfer_core::utils::resolve(dir, fname);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if log::errno_of(&e) == Some(21) => {
            g.errno = 21;
            Vec::new()
        }
        Err(e) => {
            g.errno = log::errno_of(&e).unwrap_or(2);
            log::error_printf(
                g,
                err,
                ERROR_NOFILE,
                &format!("GCArenormalizeToFlash: could not open tissue parms file {fname}"),
            );
            return Ok(ERROR_NOFILE);
        }
    };
    let mut cur = std::io::Cursor::new(&bytes[..]);
    let mut labels = Vec::new();
    let mut intensities = Vec::new();
    let mut k = 0usize;
    while let Some(line) = larmorx_freesurfer_core::utils::fgetl(&mut cur, 1023) {
        let mut b = Bytes::new(&line);
        let mut sc = Scanf::new(&mut b);
        let mut errno = g.errno;
        let l = sc.d(&mut errno, true);
        sc.text(&mut errno, b" ");
        let t1 = if l.is_some() {
            sc.f(&mut errno, true)
        } else {
            None
        };
        sc.text(&mut errno, b" ");
        let pd = if t1.is_some() {
            sc.f(&mut errno, true)
        } else {
            None
        };
        sc.finish(&mut errno);
        g.errno = errno;
        let (Some(l), Some(t1), Some(pd)) = (l, t1, pd) else {
            log::error_printf(
                g,
                err,
                ERROR_BADFILE,
                &format!(
                    "GCArenormalizeToFlash: could not parse {}th line {} in {fname}",
                    k + 1,
                    String::from_utf8_lossy(&line)
                ),
            );
            return Ok(ERROR_BADFILE);
        };
        if k == MAX_GCA_LABELS {
            g.notices.add(
                &FS_1447,
                format!("GCArenormalizeToFlash: {fname} holds more than {MAX_GCA_LABELS} lines: FreeSurfer writes past its tables"),
            );
        }
        labels.push(l);
        intensities.push(flash_forward_model(
            libm,
            f64::from(t1),
            f64::from(pd),
            f64::from(tr),
            f64::from(alpha),
            3.0,
        ) as f32);
        k += 1;
    }
    crate::edit::gca_renormalize_intensities(g, out, err, gca, &labels, &intensities, ggca_label)?;
    Ok(NO_ERROR)
}
