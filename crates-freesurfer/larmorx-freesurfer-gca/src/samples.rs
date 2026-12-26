// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas's sample points (`GCA_SAMPLE`) and what the linear registrations compute on them,
//! from `utils/gca.cpp` of FreeSurfer 8.2.0 (queue items 3.3-01 to 3.3-04; track C's relay 57,
//! for `mri_em_register`): the stable samples (`GCAfindStableSamples` with `gcaFindMaxPriors`,
//! `gcaFindIntensityBounds`, `gcaRegionStats`, `different_nbr_max_labels`, `gcaFindBestSample`,
//! `mriFillRegion`), every sample (`GCAfindAllSamples`, `GCAfindClosestValidGC`), the classes
//! (`GCAfindGC`, `GCAfindPriorGC`, `GCAfindSourceGC`, `get_node_prior`), the prior grid's points
//! in a volume (`GCApriorToVoxel`, `GCAgetPriorToSourceVoxelMatrix`, `GCApriorToSourceVoxel`) and
//! the samples' log probability under a linear transform (`GCAcomputeLogSampleProbability` with
//! `gcaComputeSampleLogDensity`, `GCAsampleMahDist` and `load_vals`), as the official build
//! compiles it (`FASTER_MRI_EM_REGISTER`: the prior's logarithm kept with the sample; the
//! reproducible reduction `BEVIN_GCACOMPUTELOGSAMPLEPROBABILITY_REPRODUCIBLE`).
//!
//! **Threads.** FreeSurfer sums the samples' log probabilities in at most 128 ranges, each in
//! order on one of OpenMP's threads, and adds the ranges' sums in order (`ROMP_Distributor`): the
//! answer does not depend on the thread count. [`LogProbability`] computes the ranges on the
//! run's threads the same way (one thread's answer for any count).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOMEMORY, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply, mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_ops::{matrix_inverse, vector_dot};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, Mri, mri_alloc};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::mp::{romp_partials, romp_total};
use larmorx_freesurfer_volume::cma::{
    Left_Lateral_Ventricle, Right_Lateral_Ventricle, is_caudate, is_thalamus, is_unknown, is_wm,
};
use larmorx_freesurfer_volume::sample::sample_volume_frame;
use larmorx_freesurfer_volume::talairachex::transform_with_matrix;

use crate::covar::{
    MIN_DET, covariance_determinant, load_covariance_matrix, load_inverse_covariance_matrix,
};
use crate::gca::{
    Gc1d, Gca, GcaPrior, gca_copy_dc_to_mri, gca_prior_to_node, gca_template_point_to_prior,
    get_prior, voxel_to_prior_matrix,
};

/// `MAX_DIFFERENT_LABELS` (`utils/gca.cpp`).
pub const MAX_DIFFERENT_LABELS: usize = 5000;
/// `MIN_UNKNOWN_DIST`: the half-width of the region an unknown sample fills.
const MIN_UNKNOWN_DIST: i32 = 2;
/// The log probability of a sample outside the volume (`BIG_AND_NEGATIVE`).
pub const OUTSIDE_LOG_P: f64 = -1_000_000.0;

/// `GCA_SAMPLE` (`include/gca.h`, `FASTER_MRI_EM_REGISTER`): a point of the prior grid, its
/// label, prior (and the prior's natural logarithm, kept with it), the class's means and
/// covariance (copies), the log probability last computed, the image voxel it last mapped to and
/// its tissue class.
#[derive(Clone, Debug, Default)]
pub struct GcaSample {
    pub xp: i32,
    pub yp: i32,
    pub zp: i32,
    pub label: i32,
    pub prior: f32,
    pub prior_log: f64,
    pub covars: Box<[f32]>,
    pub means: Box<[f32]>,
    pub log_p: f32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub tissue_class: i32,
    /// `-log(sqrt(covars[0]))`, the one-input density's constant, kept with the sample (computed
    /// by [`GcaSample::prepare`] with the run's logarithm; the same value FreeSurfer computes at
    /// each evaluation).
    pub nlsd: Option<f64>,
}

impl GcaSample {
    /// Keeps the one-input density's constant (`-log(sqrt(variance))`) with the sample.
    pub fn prepare(&mut self, libm: &Libm) {
        if let Some(&c) = self.covars.first() {
            self.nlsd = Some(-libm.log(f64::from(c).sqrt()));
        }
    }

    /// The one-input density's constant: kept, or computed.
    #[inline(always)]
    pub fn neg_log_sqrt_det(&self, libm: &Libm) -> f64 {
        match self.nlsd {
            Some(v) => v,
            None => -libm.log(f64::from(self.covars[0]).sqrt()),
        }
    }

    /// `gcas_setPrior(gcas, p)`: the prior and its logarithm (`log` of the `float` widened).
    pub fn set_prior(&mut self, libm: &Libm, p: f32) {
        self.prior = p;
        self.prior_log = libm.log(f64::from(p));
    }
}

/// `nint(f)` without the program's state: `None` when the rounded value is not an `int` (the
/// caller then takes FreeSurfer's path with its notices).
#[inline(always)]
fn nint_pure(f: f64) -> Option<i32> {
    let v = if f < 0.0 { f - 0.5 } else { f + 0.5 };
    if v > -2147483649.0 && v < 2147483648.0 {
        Some(v as i32)
    } else {
        None
    }
}

/// The class of `label` at node `(xn, yn, zn)` (`GCAfindGC`).
pub fn gca_find_gc(gca: &Gca, xn: i32, yn: i32, zn: i32, label: i32) -> Option<&Gc1d> {
    let node = gca.node(xn, yn, zn);
    let nl = (node.nlabels.max(0) as usize).min(node.labels.len());
    (0..nl)
        .find(|&n| i32::from(node.labels[n]) == label)
        .and_then(|n| node.gcs.get(n))
}

/// `GCAfindPriorGC(gca, xp, yp, zp, label)`: the class of `label` at the node of prior point
/// `(xp, yp, zp)` (`GCApriorToNode`'s code is always `NO_ERROR`).
pub fn gca_find_prior_gc_in<'a>(
    g: &mut Globals,
    gca: &'a Gca,
    xp: i32,
    yp: i32,
    zp: i32,
    label: i32,
) -> Option<&'a Gc1d> {
    let n = gca_prior_to_node(g, gca, [xp, yp, zp]);
    gca_find_gc(gca, n[0], n[1], n[2], label)
}

/// `get_node_prior(gca, label, xn, yn, zn)`: the prior of `label` at the prior point of node
/// `(xn, yn, zn)` (`getPrior`; `VERY_UNLIKELY` past the grid).
pub fn get_node_prior(g: &mut Globals, gca: &Gca, label: i32, xn: i32, yn: i32, zn: i32) -> f32 {
    let p = crate::gca::gca_node_to_prior(g, gca, [xn, yn, zn]);
    match gca.prior(p[0], p[1], p[2]) {
        Some(gcap) => get_prior(gcap, label),
        None => crate::gca::VERY_UNLIKELY,
    }
}

/// The voxel values of `mri` straight from its buffer where FreeSurfer's whole-coordinate sample
/// is the voxel itself (a type it reads that way: bytes, shorts, ints, floats); `None` for
/// another type or layout (the callers then sample through `MRIsampleVolumeFrame`).
#[derive(Clone, Copy)]
pub struct VoxelReader<'a> {
    data: &'a [u8],
    mtype: i32,
    w: i32,
    h: i32,
    d: i32,
    nframes: i32,
    row: usize,
    bpv: usize,
}

impl<'a> VoxelReader<'a> {
    /// The reader of `mri` (`None` when its type or layout is not read straight).
    pub fn new(mri: &'a Mri) -> Option<VoxelReader<'a>> {
        let data = mri.chunk.as_deref()?;
        let (w, h, d, nf) = (mri.vg.width, mri.vg.height, mri.vg.depth, mri.nframes);
        let bpv = match mri.mtype {
            MRI_UCHAR => 1,
            MRI_SHORT => 2,
            MRI_INT | MRI_FLOAT => 4,
            _ => return None,
        };
        if mri.bytes_per_vox != bpv || w < 1 || h < 1 || d < 1 || nf < 1 {
            return None;
        }
        let row = usize::try_from(mri.vox_per_row).ok()?;
        let need = (d as usize)
            .checked_mul(nf as usize)?
            .checked_mul(h as usize)?
            .checked_mul(row)?
            .checked_mul(bpv)?;
        if row < w as usize || need > data.len() {
            return None;
        }
        Some(VoxelReader {
            data,
            mtype: mri.mtype,
            w,
            h,
            d,
            nframes: nf,
            row,
            bpv,
        })
    }

    /// The value of voxel `(x, y, z)` of `frame` as a `float` (inside the volume and its frames).
    #[inline(always)]
    pub fn at(&self, x: i32, y: i32, z: i32, frame: i32) -> f32 {
        debug_assert!(x >= 0 && x < self.w && y >= 0 && y < self.h && z >= 0 && z < self.d);
        debug_assert!(frame >= 0 && frame < self.nframes);
        let sl = (z + frame * self.d) as usize;
        let o = ((sl * self.h as usize + y as usize) * self.row + x as usize) * self.bpv;
        let b = &self.data[o..o + self.bpv];
        match self.mtype {
            MRI_UCHAR => f32::from(b[0]),
            MRI_SHORT => f32::from(i16::from_le_bytes([b[0], b[1]])),
            MRI_INT => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
            _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        }
    }

    /// The frames the volume holds.
    pub fn nframes(&self) -> i32 {
        self.nframes
    }
}

/// `load_vals(mri, x, y, z, vals, ninputs)` at whole coordinates inside the volume: each
/// input's `MRIsampleVolumeFrame` (the voxel) narrowed to `float`.
#[allow(clippy::too_many_arguments)]
pub fn load_vals(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f32,
    y: f32,
    z: f32,
    vals: &mut [f32],
    ninputs: i32,
) {
    for n in 0..ninputs {
        let mut v = 0.0f64;
        sample_volume_frame(
            g,
            err,
            mri,
            f64::from(x),
            f64::from(y),
            f64::from(z),
            n,
            &mut v,
        );
        vals[n as usize] = v as f32;
    }
}

/// `GCAsampleMahDist(gcas, vals, ninputs)`: the squared Mahalanobis distance of `vals` from the
/// sample's means. One input: `(v - mean)^2 / variance` in `float`; more: `MatrixInverse` of the
/// covariance (`singular covariance matrix!` ends the program), then `VectorDot`.
pub fn gca_sample_mah_dist(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    s: &GcaSample,
    vals: &[f32],
    ninputs: i32,
) -> Result<f64, Fatal> {
    if ninputs == 1 {
        let v = sse::sub(vals[0], s.means[0]);
        return Ok(f64::from(sse::div(sse::mul(v, v), s.covars[0])));
    }
    let nu = ninputs as usize;
    let Some(m_cov) = load_sample_covariance_matrix(g, out, err, &s.covars, ninputs)? else {
        return Ok(0.0);
    };
    let mut v_vals = larmorx_freesurfer_core::matrix::matrix_alloc(
        g,
        out,
        err,
        ninputs,
        1,
        larmorx_freesurfer_core::matrix::MATRIX_REAL,
    )?
    .expect("a vector of the inputs");
    for i in 0..nu {
        // VectorSubtract(v_means, v_vals, v_vals): means - vals
        v_vals.set_relt(i as i32 + 1, 1, sse::sub(s.means[i], vals[i]));
    }
    let Ret::New(inv) = matrix_inverse(g, out, err, Some(&m_cov), None)? else {
        log::error_exit(g, err, ERROR_BADPARM, "singular covariance matrix!")?;
        return Ok(0.0);
    };
    let prod = matrix_multiply(g, out, err, Some(&inv), Some(&v_vals), None)?
        .into_new()
        .expect("the product of a square matrix and a vector");
    Ok(f64::from(vector_dot(g, err, &v_vals, &prod)))
}

/// `sample_covariance_determinant(gcas, ninputs)`: the variance for one input, else
/// `MatrixDeterminant` of [`load_sample_covariance_matrix`] (in `float`, widened).
pub fn sample_covariance_determinant(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    s: &GcaSample,
    ninputs: i32,
) -> Result<f64, Fatal> {
    if ninputs == 1 {
        return Ok(f64::from(s.covars[0]));
    }
    let Some(m) = load_sample_covariance_matrix(g, out, err, &s.covars, ninputs)? else {
        return Ok(0.0);
    };
    Ok(f64::from(
        larmorx_freesurfer_core::matrix_ops::matrix_determinant(g, err, &m),
    ))
}

/// `load_sample_covariance_matrix(gcas, NULL, ninputs)`: a sample's covariance (its upper
/// triangle, row by row). FS-1450: FreeSurfer fills only the upper triangle (the lower stays 0),
/// so for several inputs the determinant and the Mahalanobis distance of the samples ignore half
/// the covariances; by default the matrix is symmetric (as the atlas's own loader makes it), noted
/// when an off-diagonal covariance is not 0 (reproduce: the lower triangle 0).
pub fn load_sample_covariance_matrix(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    covars: &[f32],
    ninputs: i32,
) -> Result<Option<Matrix>, Fatal> {
    let Some(mut m) = load_covariance_matrix(g, out, err, covars, ninputs)? else {
        return Ok(None);
    };
    if ninputs > 1 {
        let off = (1..=ninputs).any(|r| (1..r).any(|c| m.relt(r, c) != 0.0));
        if off {
            g.notices.add(
                &larmorx_core::defects::FS_1450,
                "a multispectral sample's covariance: FreeSurfer leaves its lower triangle 0 (its determinant and Mahalanobis distance ignore half the covariances)",
            );
            if g.notices.reproduce() {
                for r in 1..=ninputs {
                    for c in 1..r {
                        m.set_relt(r, c, 0.0);
                    }
                }
            }
        }
    }
    Ok(Some(m))
}

/// `gcaComputeSampleLogDensity(gcas, vals, ninputs)`: `-log(sqrt(det)) - 0.5 * distance` plus
/// the prior's logarithm (the one-input form of the official build: the same operations).
pub fn gca_compute_sample_log_density(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    s: &GcaSample,
    vals: &[f32],
    ninputs: i32,
) -> Result<f64, Fatal> {
    let det = sample_covariance_determinant(g, out, err, s, ninputs)?;
    let dist = gca_sample_mah_dist(g, out, err, s, vals, ninputs)?;
    let log_p = sse::sub64(-libm.log(det.sqrt()), sse::mul64(0.5, dist));
    Ok(sse::add64(log_p, s.prior_log))
}

/// The prior grid's points to the atlas's template voxels (`MatrixMultiply(gca->mri_tal__->
/// r_to_i__, gca->prior_i_to_r__)`): the same for every call, computed once.
pub fn prior_to_template_matrix(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
) -> Result<Matrix, Fatal> {
    let tal = gca.mri_tal.as_ref().expect("GCAsetup made it");
    let m = matrix_multiply(
        g,
        out,
        err,
        tal.vg.r_to_i.as_ref(),
        gca.prior_i_to_r.as_ref(),
        None,
    )?;
    Ok(m.into_new().expect("two 4 x 4 matrices"))
}

/// `GCAgetPriorToSourceVoxelMatrix(gca, mri, transform)` of a voxel-to-voxel transform whose
/// inverse is `inv`: `inv * m_prior2voxel` (`p2t`, [`prior_to_template_matrix`]).
pub fn prior_to_source_matrix(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    inv: &Matrix,
    p2t: &Matrix,
) -> Result<Matrix, Fatal> {
    let m = matrix_multiply(g, out, err, Some(inv), Some(p2t), None)?;
    Ok(m.into_new().expect("two 4 x 4 matrices"))
}

/// `GCApriorToSourceVoxelFloat` of a voxel-to-voxel transform (`m`: [`prior_to_source_matrix`]):
/// the point in `float` (`MatrixMultiply` of the prior point) and `ERROR_BADPARM` when it lies
/// outside `[0, extent - 1]`.
#[inline]
pub fn prior_to_source_voxel_float(m: &[[f32; 4]; 4], mri: &Mri, p: [i32; 3]) -> (i32, [f32; 3]) {
    let v = mul_rows4(m, [p[0] as f32, p[1] as f32, p[2] as f32, 1.0]);
    let (xc, yc, zc) = (f64::from(v[0]), f64::from(v[1]), f64::from(v[2]));
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let code = if xc < 0.0
        || yc < 0.0
        || zc < 0.0
        || xc > f64::from(w - 1)
        || yc > f64::from(h - 1)
        || zc > f64::from(d - 1)
    {
        ERROR_BADPARM
    } else {
        NO_ERROR
    };
    (code, [v[0], v[1], v[2]])
}

/// `GCApriorToSourceVoxel(gca, mri, transform, xp, yp, zp, ..)` of a voxel-to-voxel transform:
/// [`prior_to_source_voxel_float`], each coordinate then rounded with `nint`.
pub fn gca_prior_to_source_voxel(
    g: &mut Globals,
    m: &[[f32; 4]; 4],
    mri: &Mri,
    p: [i32; 3],
) -> (i32, [i32; 3]) {
    let (code, f) = prior_to_source_voxel_float(m, mri, p);
    let r = [
        nint(g, f64::from(f[0])),
        nint(g, f64::from(f[1])),
        nint(g, f64::from(f[2])),
    ];
    (code, r)
}

/// `GCAfindSourceGC(gca, mri, transform, x, y, z, label)` of a voxel-to-voxel transform with
/// matrix `m_l`: the source voxel to the template (`TransformWithMatrix`, narrowed to `float`),
/// to the prior grid (`tal`: [`voxel_to_prior_matrix`] of `mri_tal__`, `nint`, clamped), to its
/// node (`GCApriorToNode`), and the class of `label` there.
pub fn gca_find_source_gc<'a>(
    g: &mut Globals,
    gca: &'a Gca,
    tal: &larmorx_freesurfer_core::affine::AffineMatrix,
    m_l: &Matrix,
    v: [i32; 3],
    label: i32,
) -> Option<&'a Gc1d> {
    let t = transform_with_matrix(m_l, f64::from(v[0]), f64::from(v[1]), f64::from(v[2]));
    let (_, p) = gca_template_point_to_prior(g, gca, tal, [t[0] as f32, t[1] as f32, t[2] as f32]);
    let n = gca_prior_to_node(g, gca, p);
    gca_find_gc(gca, n[0], n[1], n[2], label)
}

/// [`voxel_to_prior_matrix`] of the atlas's template volume (`gca->mri_tal__`), for
/// [`gca_find_source_gc`].
pub fn template_to_prior_matrix(gca: &Gca) -> larmorx_freesurfer_core::affine::AffineMatrix {
    voxel_to_prior_matrix(gca, gca.mri_tal.as_ref().expect("GCAsetup made it"))
}

/// The samples' log probability under one transform (`GCAcomputeLogSampleProbability` of a
/// voxel-to-voxel transform): what the calls of one registration share (the atlas's constant
/// matrix, the run's threads, the logarithm).
pub struct LogProbability<'a> {
    pub p2t: Matrix,
    pub threads: usize,
    pub libm: &'a Libm,
}

/// One sample's log probability at a voxel inside the volume, one input (the official build's
/// `gcaComputeSampleLogDensity_1_input`): `-log(sqrt(variance)) - 0.5 * (v - mean)^2 / variance`
/// plus the prior's logarithm, clamped below at `-clamp`.
#[inline(always)]
fn log_p_one(s: &GcaSample, neg_log_sqrt_det: f64, val: f32, clamp: f64) -> f64 {
    let v = sse::sub(val, s.means[0]);
    let dist = f64::from(sse::div(sse::mul(v, v), s.covars[0]));
    let log_p = sse::add64(
        sse::sub64(neg_log_sqrt_det, sse::mul64(0.5, dist)),
        s.prior_log,
    );
    if log_p < -clamp { -clamp } else { log_p }
}

/// The samples' mean log probability (as [`LogProbability::compute`]) without touching them, on
/// one thread (one input, a volume read straight): `rows` the prior-to-source matrix; each
/// sample's voxel when it falls inside the volume is recorded in `last` (what FreeSurfer leaves in
/// the sample). `None` when a coordinate is not an `int` after rounding.
pub fn mean_log_p_pure(
    gcas: &[GcaSample],
    rows: &[[f32; 4]; 4],
    reader: &VoxelReader,
    mri: &Mri,
    clamp: f64,
    libm: &Libm,
    last: &mut [Option<[i32; 3]>],
) -> Option<f32> {
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let n = gcas.len() as i32;
    let partials = romp_partials(0, n);
    let mut sums = Vec::with_capacity(partials.len());
    for &(lo, hi) in &partials {
        let mut sum = 0.0f64;
        for i in lo as usize..hi as usize {
            let s = &gcas[i];
            let v = mul_rows4(rows, [s.xp as f32, s.yp as f32, s.zp as f32, 1.0]);
            let x = nint_pure(f64::from(v[0]))?;
            let y = nint_pure(f64::from(v[1]))?;
            let z = nint_pure(f64::from(v[2]))?;
            let lp = if x >= 0 && x < w && y >= 0 && y < h && z >= 0 && z < d {
                last[i] = Some([x, y, z]);
                log_p_one(s, s.neg_log_sqrt_det(libm), reader.at(x, y, z, 0), clamp)
            } else {
                OUTSIDE_LOG_P
            };
            sum = sse::add64(sum, lp);
        }
        sums.push(sum);
    }
    Some(sse::div(romp_total(0.0, &sums) as f32, n as f32))
}

impl LogProbability<'_> {
    /// `GCAcomputeLogSampleProbability(gca, gcas, mri, transform, nsamples, clamp)` where the
    /// transform's inverse matrix is `inv`: each sample's prior point to the source voxel
    /// ([`prior_to_source_matrix`], `nint`), its value and log probability (clamped below at
    /// `-clamp`; `-1000000` outside the volume) stored in the sample with the voxel; the mean in
    /// `float` (`(float) total / nsamples`), the total summed as FreeSurfer's reproducible
    /// reduction does.
    #[allow(clippy::too_many_arguments)]
    pub fn compute(
        &self,
        g: &mut Globals,
        out: &mut dyn Write,
        err: &mut dyn Write,
        gca: &Gca,
        gcas: &mut [GcaSample],
        mri: &Mri,
        inv: &Matrix,
        clamp: f64,
    ) -> Result<f32, Fatal> {
        let n = gcas.len() as i32;
        let m = prior_to_source_matrix(g, out, err, inv, &self.p2t)?;
        let rows = rows4x4(&m).expect("a 4 x 4 real matrix");
        let fast = gca.ninputs == 1 && VoxelReader::new(mri).is_some();
        let partials = romp_partials(0, n);
        let sums = if fast {
            let reader = VoxelReader::new(mri).expect("checked");
            self.partial_sums_fast(gcas, &partials, &rows, &reader, mri, clamp)
        } else {
            None
        };
        let sums = match sums {
            Some(s) => s,
            None => {
                let mut s = Vec::with_capacity(partials.len());
                for &(lo, hi) in &partials {
                    let mut sum = 0.0f64;
                    for i in lo..hi {
                        let lp = self.one_slow(
                            g,
                            out,
                            err,
                            gca,
                            &mut gcas[i as usize],
                            mri,
                            &rows,
                            clamp,
                        )?;
                        sum = sse::add64(sum, lp);
                    }
                    s.push(sum);
                }
                s
            }
        };
        let total = romp_total(0.0, &sums);
        Ok(sse::div(total as f32, n as f32))
    }

    /// The ranges' sums on the run's threads (one input, a volume read straight); `None` when a
    /// sample's point is not an `int` after rounding (the caller then takes the serial path).
    fn partial_sums_fast(
        &self,
        gcas: &mut [GcaSample],
        partials: &[(i32, i32)],
        rows: &[[f32; 4]; 4],
        reader: &VoxelReader,
        mri: &Mri,
        clamp: f64,
    ) -> Option<Vec<f64>> {
        let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
        let libm = self.libm;
        let one = |s: &mut GcaSample| -> Option<f64> {
            let v = mul_rows4(rows, [s.xp as f32, s.yp as f32, s.zp as f32, 1.0]);
            let x = nint_pure(f64::from(v[0]))?;
            let y = nint_pure(f64::from(v[1]))?;
            let z = nint_pure(f64::from(v[2]))?;
            let lp = if x >= 0 && x < w && y >= 0 && y < h && z >= 0 && z < d {
                s.x = x;
                s.y = y;
                s.z = z;
                let nl = s.neg_log_sqrt_det(libm);
                log_p_one(s, nl, reader.at(x, y, z, 0), clamp)
            } else {
                OUTSIDE_LOG_P
            };
            s.log_p = lp as f32;
            Some(lp)
        };
        let run = |slice: &mut [GcaSample]| -> Option<f64> {
            let mut sum = 0.0f64;
            for s in slice.iter_mut() {
                sum = sse::add64(sum, one(s)?);
            }
            Some(sum)
        };
        // the ranges as disjoint slices, in order
        let mut slices: Vec<&mut [GcaSample]> = Vec::with_capacity(partials.len());
        let mut rest = gcas;
        for &(lo, hi) in partials {
            let (a, b) = rest.split_at_mut((hi - lo) as usize);
            slices.push(a);
            rest = b;
        }
        let threads = self.threads.max(1).min(slices.len().max(1));
        let mut sums = vec![0f64; slices.len()];
        if threads <= 1 {
            for (k, sl) in slices.into_iter().enumerate() {
                sums[k] = run(sl)?;
            }
            return Some(sums);
        }
        let results: Vec<Option<f64>> = team::map(threads, slices, run);
        for (k, r) in results.into_iter().enumerate() {
            sums[k] = r?;
        }
        Some(sums)
    }

    /// One sample with FreeSurfer's own functions (`nint` with its notices, `load_vals`,
    /// `gcaComputeSampleLogDensity`).
    #[allow(clippy::too_many_arguments)]
    fn one_slow(
        &self,
        g: &mut Globals,
        out: &mut dyn Write,
        err: &mut dyn Write,
        gca: &Gca,
        s: &mut GcaSample,
        mri: &Mri,
        rows: &[[f32; 4]; 4],
        clamp: f64,
    ) -> Result<f64, Fatal> {
        let v = mul_rows4(rows, [s.xp as f32, s.yp as f32, s.zp as f32, 1.0]);
        let x = nint(g, f64::from(v[0]));
        let y = nint(g, f64::from(v[1]));
        let z = nint(g, f64::from(v[2]));
        let inside =
            x >= 0 && x < mri.vg.width && y >= 0 && y < mri.vg.height && z >= 0 && z < mri.vg.depth;
        let lp = if inside {
            s.x = x;
            s.y = y;
            s.z = z;
            let mut vals = vec![0f32; gca.ninputs.max(1) as usize];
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
            let lp = gca_compute_sample_log_density(g, out, err, self.libm, s, &vals, gca.ninputs)?;
            if lp < -clamp { -clamp } else { lp }
        } else {
            OUTSIDE_LOG_P
        };
        s.log_p = lp as f32;
        Ok(lp)
    }
}

/// `gcaFindMaxPriors(gca, max_priors)`: each label's largest prior over the prior grid.
fn gca_find_max_priors(gca: &Gca) -> Vec<f32> {
    let mut max_priors = vec![0f32; MAX_DIFFERENT_LABELS];
    for x in 0..gca.prior_width {
        for y in 0..gca.prior_height {
            for z in 0..gca.prior_depth {
                let Some(gcap) = gca.prior(x, y, z) else {
                    continue;
                };
                let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                for n in 0..nl {
                    let label = gcap.labels[n] as usize;
                    if label < MAX_DIFFERENT_LABELS && gcap.priors[n] > max_priors[label] {
                        max_priors[label] = gcap.priors[n];
                    }
                }
            }
        }
    }
    max_priors
}

/// `gcaFindIntensityBounds(gca, pmin, pmax)`: over the classes of known labels whose prior is
/// at least 0.1, the smallest mean and the largest mean plus half the determinant's
/// `ninputs`-th root, per input (from 100000 and -100000).
fn gca_find_intensity_bounds(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gca: &Gca,
) -> Result<(Vec<f32>, Vec<f32>), Fatal> {
    let nu = gca.ninputs.max(0) as usize;
    let mut mn = vec![100000.0f32; nu];
    let mut mx = vec![-100000.0f32; nu];
    for x in 0..gca.node_width {
        for y in 0..gca.node_height {
            for z in 0..gca.node_depth {
                let gcan = gca.node(x, y, z);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for n in 0..nl {
                    let gc = &gcan.gcs[n];
                    let label = i32::from(gcan.labels[n]);
                    if label == 0 {
                        continue;
                    }
                    if f64::from(get_node_prior(g, gca, label, x, y, z)) < 0.1 {
                        continue;
                    }
                    let det = covariance_determinant(g, out, err, &gc.covars, gca.ninputs)?;
                    // 0.5 * pow(det, 1.0 / ninputs), narrowed to float
                    let offset =
                        sse::mul64(0.5, libm.pow(det, sse::div64(1.0, f64::from(gca.ninputs))))
                            as f32;
                    for r in 0..nu {
                        let top = sse::add(gc.means[r], offset);
                        if top > mx[r] {
                            mx[r] = top;
                        }
                        if gc.means[r] < mn[r] {
                            mn[r] = gc.means[r];
                        }
                    }
                }
            }
        }
    }
    Ok((mn, mx))
}

/// `gcaRegionStats(gca, x, y, z, wsize, priors, vars, means)`: over the prior points within
/// `wsize` of `(x, y, z)`, each label's training-weighted prior, variance (determinant) and means.
#[allow(clippy::too_many_arguments)]
fn gca_region_stats(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
    x: i32,
    y: i32,
    z: i32,
    wsize: i32,
    priors: &mut [f32],
    vars: &mut [f32],
    means: &mut [f32],
) -> Result<(), Fatal> {
    let nu = gca.ninputs.max(0) as usize;
    priors.fill(0.0);
    vars.fill(0.0);
    means.fill(0.0);
    let mut total_training = 0i32;
    let mut touched: Vec<usize> = Vec::new();
    for xk in -wsize..=wsize {
        let xi = x + xk;
        if xi < 0 || xi >= gca.prior_width {
            continue;
        }
        for yk in -wsize..=wsize {
            let yi = y + yk;
            if yi < 0 || yi >= gca.prior_height {
                continue;
            }
            for zk in -wsize..=wsize {
                let zi = z + zk;
                if zi < 0 || zi >= gca.prior_depth {
                    continue;
                }
                let Some(gcap) = gca.prior(xi, yi, zi) else {
                    continue;
                };
                total_training = total_training.wrapping_add(gcap.total_training);
                let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                for n in 0..nl {
                    let label = i32::from(gcap.labels[n]);
                    if label as usize > MAX_DIFFERENT_LABELS {
                        let _ = writeln!(
                            out,
                            "ERROR: label = {label} > {MAX_DIFFERENT_LABELS} n = {n}, xyzi = {xi} {yi} {zi}"
                        );
                    }
                    if let Some(gc) = gca_find_prior_gc_in(g, gca, xi, yi, zi, label) {
                        let l = label as usize;
                        let dof = sse::mul(gcap.priors[n], gcap.total_training as f32);
                        let det = covariance_determinant(g, out, err, &gc.covars, gca.ninputs)?;
                        // vars[label] += dof * det: float widened times the double, narrowed
                        vars[l] =
                            sse::add64(f64::from(vars[l]), sse::mul64(f64::from(dof), det)) as f32;
                        for r in 0..nu {
                            let k = l * nu + r;
                            means[k] = sse::add(means[k], sse::mul(dof, gc.means[r]));
                        }
                        priors[l] = sse::add(priors[l], dof);
                        touched.push(l);
                    }
                }
            }
        }
    }
    touched.sort_unstable();
    touched.dedup();
    for &l in &touched {
        let dof = priors[l];
        if dof > 0.0 {
            vars[l] = sse::div(vars[l], dof);
            priors[l] = sse::div(priors[l], total_training as f32);
            for r in 0..nu {
                means[l * nu + r] = sse::div(means[l * nu + r], dof);
            }
        }
    }
    Ok(())
}

/// The most likely label of a prior point as [`different_nbr_max_labels`] takes it: the last of the
/// largest priors, from the first one on (`None`: the point has no label).
fn nbr_max_label(gcap: &GcaPrior) -> Option<i32> {
    let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
    if nl == 0 {
        return None;
    }
    let mut max_p = f64::from(gcap.priors[0]);
    let mut max_label = i32::from(gcap.labels[0]);
    for n in 1..nl {
        if f64::from(gcap.priors[n]) >= max_p {
            max_label = i32::from(gcap.labels[n]);
            max_p = f64::from(gcap.priors[n]);
        }
    }
    Some(max_label)
}

/// Whether [`different_nbr_max_labels`] of label 0 is above 0 at each prior point (by column, row and
/// slice, the slices innermost): the points of another most likely label, spread by `wsize` points along
/// one axis after the other, so that the work does not grow with the neighbourhood.
fn near_other_labels(gca: &Gca, wsize: i32) -> Vec<bool> {
    let dims = [gca.prior_width, gca.prior_height, gca.prior_depth].map(|n| n.max(0) as usize);
    let mut near = Vec::with_capacity(dims.iter().product());
    for x in 0..gca.prior_width {
        for y in 0..gca.prior_height {
            near.extend((0..gca.prior_depth).map(|z| {
                let label = gca.prior(x, y, z).and_then(nbr_max_label);
                wsize >= 0 && label.is_some_and(|l| l != 0)
            }));
        }
    }
    let w = wsize.max(0) as usize;
    let strides = [dims[1] * dims[2], dims[2], 1];
    for (axis, &stride) in strides.iter().enumerate() {
        let n = dims[axis];
        // the lines along this axis begin where its index is 0
        for start in (0..near.len()).filter(|i| i / stride % n == 0) {
            let line: Vec<bool> = (0..n).map(|k| near[start + k * stride]).collect();
            // how many steps a point's value still reaches, forwards and then backwards
            for backwards in [false, true] {
                let mut left = 0;
                for k in 0..n {
                    let k = if backwards { n - 1 - k } else { k };
                    if line[k] {
                        left = w + 1;
                    }
                    if left > 0 {
                        near[start + k * stride] = true;
                        left -= 1;
                    }
                }
            }
        }
    }
    near
}

/// `different_nbr_max_labels(gca, x, y, z, wsize, label)`: the prior points within `wsize` of
/// `(x, y, z)` whose most likely label (the last of the largest priors) is not `label`.
pub fn different_nbr_max_labels(gca: &Gca, x: i32, y: i32, z: i32, wsize: i32, label: i32) -> i32 {
    let mut nbrs = 0;
    for xk in -wsize..=wsize {
        let xi = x + xk;
        if xi < 0 || xi >= gca.prior_width {
            continue;
        }
        for yk in -wsize..=wsize {
            let yi = y + yk;
            if yi < 0 || yi >= gca.prior_height {
                continue;
            }
            for zk in -wsize..=wsize {
                let zi = z + zk;
                if zi < 0 || zi >= gca.prior_depth {
                    continue;
                }
                let max_label = gca.prior(xi, yi, zi).and_then(nbr_max_label);
                if max_label.is_some_and(|l| l != label) {
                    nbrs += 1;
                }
            }
        }
    }
    nbrs
}

/// `gcaFindBestSample(gca, x, y, z, label, wsize, gcas)`: within `wsize` of `(x, y, z)` the prior
/// point with the largest prior for `label` whose node has a class for it; the sample made from
/// it (the class's means and covariance copied, the prior and its logarithm). `None` after
/// `could not find GC1D for label <l> at (<x>,<y>,<z>)` (`ERROR_BADPARM`) when there is none.
#[allow(clippy::too_many_arguments)]
fn gca_find_best_sample(
    g: &mut Globals,
    err: &mut dyn Write,
    libm: &Libm,
    gca: &Gca,
    x: i32,
    y: i32,
    z: i32,
    label: i32,
    wsize: i32,
) -> Option<GcaSample> {
    let mut max_prior = 0.0f32;
    let mut best: Option<(&Gc1d, [i32; 3])> = None;
    for xk in -wsize..=wsize {
        let xi = x + xk;
        if xi < 0 || xi >= gca.prior_width {
            continue;
        }
        for yk in -wsize..=wsize {
            let yi = y + yk;
            if yi < 0 || yi >= gca.prior_height {
                continue;
            }
            for zk in -wsize..=wsize {
                let zi = z + zk;
                if zi < 0 || zi >= gca.prior_depth {
                    continue;
                }
                let Some(gcap) = gca.prior(xi, yi, zi) else {
                    continue;
                };
                let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                for n in 0..nl {
                    if i32::from(gcap.labels[n]) != label {
                        continue;
                    }
                    let prior = gcap.priors[n];
                    let nd = gca_prior_to_node(g, gca, [xi, yi, zi]);
                    let Some(gc) = gca_find_gc(gca, nd[0], nd[1], nd[2], label) else {
                        continue;
                    };
                    if prior > max_prior {
                        max_prior = prior;
                        best = Some((gc, [xi, yi, zi]));
                    }
                }
            }
        }
    }
    let Some((gc, p)) = best else {
        log::error_printf(
            g,
            err,
            ERROR_BADPARM,
            &format!("could not find GC1D for label {label} at ({x},{y},{z})\n"),
        );
        return None;
    };
    let nu = gca.ninputs.max(0) as usize;
    let ncov = nu * (nu + 1) / 2;
    let mut s = GcaSample {
        xp: p[0],
        yp: p[1],
        zp: p[2],
        label,
        means: gc.means.iter().take(nu).copied().collect(),
        covars: gc.covars.iter().take(ncov).copied().collect(),
        ..GcaSample::default()
    };
    s.set_prior(libm, max_prior);
    s.prepare(libm);
    Some(s)
}

/// `mriFillRegion(mri, x, y, z, frame, fill_val, whalf)` (and gcamorph.cpp's, of frame 0: the
/// snapshots' label samples): the cube of half-width `whalf` around
/// `(x, y, z)` set to `fill_val`, its coordinates clamped by the volume's index tables.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mri_fill_region(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    x: i32,
    y: i32,
    z: i32,
    frame: i32,
    fill_val: f32,
    whalf: i32,
) -> Result<(), Fatal> {
    let (xt, yt, zt) = (
        mri.xi.clone().expect("index tables"),
        mri.yi.clone().expect("index tables"),
        mri.zi.clone().expect("index tables"),
    );
    for xk in -whalf..=whalf {
        let xi = Mri::index(&xt, x + xk);
        for yk in -whalf..=whalf {
            let yi = Mri::index(&yt, y + yk);
            for zk in -whalf..=whalf {
                let zi = Mri::index(&zt, z + zk);
                mri_set_vox_val(g, err, mri, xi, yi, zi, frame, fill_val, 0)?;
            }
        }
    }
    Ok(())
}

/// `GCApriorToVoxel(gca, mri, xp, yp, zp, ..)`: the prior point through `prior_i_to_r__` and
/// `mri`'s `r_to_i__` (`MatrixMultiply`, then `TransformWithMatrix`), plus half the prior
/// spacing, `floor`ed. FreeSurfer's bounds check is ignored (its code is always `NO_ERROR`).
fn gca_prior_to_voxel(m: &Matrix, gca: &Gca, p: [i32; 3]) -> [i32; 3] {
    let v = transform_with_matrix(m, f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
    let half = f64::from(gca.prior_spacing) / 2.0;
    [
        (v[0] + half).floor() as i32,
        (v[1] + half).floor() as i32,
        (v[2] + half).floor() as i32,
    ]
}

/// `GCAfindStableSamples(gca, &nsamples, min_spacing, min_prior, exclude_list,
/// unknown_nbr_spacing, vent_spacing)`: samples on a grid of `min_spacing` (in the prior grid's
/// steps, `stride = min_spacing / prior_spacing`), each the best class of the most likely label
/// of its region (a label is skipped where its prior is below `min_prior` and below a factor of
/// its largest prior, or below half of `min_prior`, or excluded; white matter, thalamus and
/// caudate within `vent_spacing` of the atlas's lateral ventricles; unknown only next to other
/// labels and not excluded, and once in each 5-voxel cube of the image grid), a label already
/// sampled more often than this one kept only with a random draw (`randomNumber`). Prints the
/// unknown intensity bounds and `total sample mean = <m> (<n> zeros)`.
#[allow(clippy::too_many_arguments)]
pub fn gca_find_stable_samples(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    libm: &Libm,
    gca: &Gca,
    min_spacing: i32,
    min_prior: f32,
    exclude_list: Option<&[i32]>,
    unknown_nbr_spacing: i32,
    vent_spacing: i32,
) -> Result<Vec<GcaSample>, Fatal> {
    if gca.max_label as usize >= MAX_DIFFERENT_LABELS {
        log::error_exit(
            g,
            err,
            larmorx_freesurfer_core::log::ERROR_UNSUPPORTED,
            &format!(
                "GCAfindStableSamples: max label {} too large ({MAX_DIFFERENT_LABELS})\n",
                gca.max_label
            ),
        )?;
    }
    let nu = gca.ninputs.max(0) as usize;
    let vent = if vent_spacing > 0 {
        Some(ventricle_distance(g, out, err, env, gca)?)
    } else {
        None
    };
    let vent_dist = vent.as_ref();
    let max_priors = gca_find_max_priors(gca);
    let (min_unknown, max_unknown) = gca_find_intensity_bounds(g, out, err, libm, gca)?;
    let _ = write!(out, "bounding unknown intensity as < ");
    for v in &min_unknown {
        let _ = write!(out, "{} ", larmorx_core::cfmt::f(f64::from(*v), 1));
    }
    let _ = write!(out, "or > ");
    for v in &max_unknown {
        let _ = write!(out, "{} ", larmorx_core::cfmt::f(f64::from(*v), 1));
    }
    let _ = writeln!(out);
    let mut label_counts = vec![0i32; MAX_DIFFERENT_LABELS];
    let (width, height, depth) = (gca.prior_width, gca.prior_height, gca.prior_depth);
    // the samples' room (FreeSurfer allocates one per prior point)
    let room = i64::from(width) * i64::from(height) * i64::from(depth);
    if room < 0 {
        log::error_exit(
            g,
            err,
            ERROR_NOMEMORY,
            "GCAfindStableSamples: could not allocate samples\n",
        )?;
    }
    let ps = gca.prior_spacing;
    let mut mri_filled = mri_alloc(
        g,
        out,
        err,
        (width as f32 * ps) as i32,
        (height as f32 * ps) as i32,
        (depth as f32 * ps) as i32,
        MRI_UCHAR,
    )?;
    mri_filled.vg.xsize = gca.xsize;
    mri_filled.vg.ysize = gca.ysize;
    mri_filled.vg.zsize = gca.zsize;
    gca_copy_dc_to_mri(g, out, err, gca, &mut mri_filled)?;
    // GCApriorToVoxelReal's matrix: mri->r_to_i__ times gca->prior_i_to_r__
    let p2v = matrix_multiply(
        g,
        out,
        err,
        mri_filled.vg.r_to_i.as_ref(),
        gca.prior_i_to_r.as_ref(),
        None,
    )?
    .into_new()
    .expect("two 4 x 4 matrices");
    let prior_stride = sse::div(min_spacing as f32, ps);
    let prior_factor: f32 = if prior_stride >= 2.5 {
        0.5
    } else if prior_stride >= 1.5 {
        0.75
    } else {
        0.9
    };
    let half = (prior_stride / 2.0) as i32;
    let mut total_means = vec![0f32; nu.max(1)];
    let mut priors = vec![0f32; MAX_DIFFERENT_LABELS];
    let mut vars = vec![0f32; MAX_DIFFERENT_LABELS];
    let mut means = vec![0f32; MAX_DIFFERENT_LABELS * nu.max(1)];
    let mut gcas: Vec<GcaSample> = Vec::new();
    let (mut nzeros, mut nfound) = (0i32, 0i32);
    let mut x = 0.0f32;
    while x < width as f32 {
        let xi = x as i32;
        let mut y = 0.0f32;
        while y < height as f32 {
            let yi = y as i32;
            let mut z = 0.0f32;
            while z < depth as f32 {
                let zi = z as i32;
                gca_region_stats(
                    g,
                    out,
                    err,
                    gca,
                    xi,
                    yi,
                    zi,
                    half,
                    &mut priors,
                    &mut vars,
                    &mut means,
                )?;
                let unknown_ok = exclude_list.is_some_and(|e| e[0] == 0);
                let mut best_label: i32 =
                    // (the neighbourhood last: it is the long one)
                    if unknown_ok
                        && priors[0] >= min_prior
                        && f64::from(priors[0]) >= 0.5 * f64::from(max_priors[0])
                        && different_nbr_max_labels(gca, xi, yi, zi, unknown_nbr_spacing, 0) > 0
                    {
                        0
                    } else {
                        -1
                    };
                let mut max_prior = -1.0f32;
                for label in 1..MAX_DIFFERENT_LABELS {
                    let pl = priors[label];
                    if (pl < min_prior && pl < sse::mul(prior_factor, max_priors[label]))
                        || f64::from(pl) < 0.5 * f64::from(min_prior)
                        || exclude_list.is_some_and(|e| e.get(label).is_some_and(|&v| v > 0))
                    {
                        continue;
                    }
                    let l = label as i32;
                    if (is_wm(l) || is_thalamus(l) || is_caudate(l))
                        && let Some(vd) = vent_dist
                    {
                        let mut val = 0.0f32;
                        if xi >= 0
                            && yi >= 0
                            && zi >= 0
                            && xi < vd.vg.width
                            && yi < vd.vg.height
                            && zi < vd.vg.depth
                        {
                            val = mri_get_vox_val(g, err, vd, xi, yi, zi, 0, 0)?;
                        }
                        if f64::from(val) < f64::from(vent_spacing) {
                            continue;
                        }
                    }
                    let fequal = f64::from(sse::sub(pl, max_prior)).abs() < f64::from(f32::EPSILON);
                    if best_label == 0
                        || pl > max_prior
                        || (fequal
                            && best_label >= 0
                            && label_counts[best_label as usize] > label_counts[label])
                    {
                        best_label = l;
                        max_prior = pl;
                    }
                }
                let mut skip = false;
                if nfound > 0 {
                    let p =
                        larmorx_freesurfer_core::random::random_number(g, env, out, err, 0.0, 1.0)?;
                    if best_label < 0 {
                        // FS-1372: FreeSurfer reads label_counts[-1] (memory before the array);
                        // nothing follows for a point without a label, whatever it holds
                        skip = true;
                    } else if p < sse::div64(
                        f64::from(label_counts[best_label as usize]),
                        f64::from(nfound),
                    ) {
                        skip = true;
                    }
                }
                if !skip && best_label >= 0 {
                    if best_label == 0 {
                        if let Some(s) =
                            gca_find_best_sample(g, err, libm, gca, xi, yi, zi, 0, half)
                        {
                            // FS-1373: FreeSurfer's test of the region's mean against the unknown
                            // intensity bounds compares the arrays' addresses; the official build
                            // always passes it ("disabled check")
                            let v = gca_prior_to_voxel(&p2v, gca, [xi, yi, zi]);
                            let inside = v[0] >= 0
                                && v[1] >= 0
                                && v[2] >= 0
                                && v[0] < mri_filled.vg.width
                                && v[1] < mri_filled.vg.height
                                && v[2] < mri_filled.vg.depth;
                            if inside
                                && mri_get_vox_val(g, err, &mri_filled, v[0], v[1], v[2], 0, 0)?
                                    == 0.0
                            {
                                mri_fill_region(
                                    g,
                                    err,
                                    &mut mri_filled,
                                    v[0],
                                    v[1],
                                    v[2],
                                    0,
                                    1.0,
                                    MIN_UNKNOWN_DIST,
                                )?;
                                nzeros += 1;
                                label_counts[0] += 1;
                                nfound += 1;
                                gcas.push(s);
                            }
                        }
                    } else if let Some(s) =
                        gca_find_best_sample(g, err, libm, gca, xi, yi, zi, best_label, half)
                    {
                        let l = best_label as usize;
                        for r in 0..nu {
                            total_means[r] = sse::add(total_means[r], means[l * nu + r]);
                        }
                        label_counts[l] += 1;
                        nfound += 1;
                        gcas.push(s);
                    }
                }
                z = sse::add(z, prior_stride);
            }
            y = sse::add(y, prior_stride);
        }
        x = sse::add(x, prior_stride);
    }
    let mean = sse::div(total_means[0], sse::sub(nfound as f32, nzeros as f32));
    let _ = writeln!(
        out,
        "total sample mean = {} ({nzeros} zeros)",
        larmorx_core::cfmt::f(f64::from(mean), 1)
    );
    if env.get("GCA_WRITE_CLASS").is_some() {
        write_classes(g, &label_counts);
    }
    Ok(gcas)
}

/// `GCAfindStableSamples`' distance to the atlas's lateral ventricles: its most likely labels
/// (`GCAbuildMostLikelyLabelVolume(gca, NULL)`), the two lateral ventricles copied into a clone
/// and binarized at 1, then `MRIdistanceTransform(.., 1, width, DTRANS_MODE_SIGNED, NULL)`.
fn ventricle_distance(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gca: &Gca,
) -> Result<Mri, Fatal> {
    use larmorx_freesurfer_filter::fastmarch::{DTRANS_MODE_SIGNED, mri_distance_transform};
    use larmorx_freesurfer_volume::arith::{Pair, mri_binarize, mri_clone};
    use larmorx_freesurfer_volume::mriset::mri_copy_label;
    let labels = crate::histoscale::gca_most_likely_label_volume(g, out, err, gca)?;
    let Ret::New(mut vent) = mri_clone(g, out, err, &labels, None)? else {
        unreachable!("MRIclone without a destination makes one")
    };
    mri_copy_label(g, err, &labels, &mut vent, Left_Lateral_Ventricle)?;
    mri_copy_label(g, err, &labels, &mut vent, Right_Lateral_Ventricle)?;
    mri_binarize(g, out, err, Pair::Same(&mut vent), 1.0, 0.0, 1.0)?;
    let w = vent.vg.width;
    match mri_distance_transform(
        g,
        out,
        err,
        env,
        &vent,
        None,
        1,
        w as f32,
        DTRANS_MODE_SIGNED,
        None,
    )? {
        Ret::New(d) => Ok(d),
        _ => log::error_exit(g, err, ERROR_BADPARM, "MRIdistanceTransform failed")
            .and_then(|_| unreachable!("error_exit ends the program")),
    }
}

/// `GCA_WRITE_CLASS`'s `classes.dat` (each label sampled and its count), in the working
/// directory; nothing when it cannot be opened.
fn write_classes(g: &mut Globals, label_counts: &[i32]) {
    let _ = g;
    if let Ok(mut f) = std::fs::File::create("classes.dat") {
        for (n, &c) in label_counts.iter().enumerate() {
            if c > 0 {
                let _ = writeln!(f, "{n}  {c}");
            }
        }
    }
}

/// `GCAfindClosestValidGC(gca, x0, y0, z0, label, check_var)`: the class of `label` nearest to
/// node `(x0, y0, z0)` with training samples (and, with `check_var`, a determinant above
/// `MIN_DET`), searched in rings of growing size, then over the whole grid.
#[allow(clippy::too_many_arguments)]
pub fn gca_find_closest_valid_gc<'a>(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &'a Gca,
    x0: i32,
    y0: i32,
    z0: i32,
    label: i32,
    check_var: bool,
) -> Result<Option<&'a Gc1d>, Fatal> {
    let (nw, nh, nd) = (gca.node_width, gca.node_height, gca.node_depth);
    let dist_of = |x: i32, y: i32, z: i32| {
        f64::from((x - x0) * (x - x0) + (y - y0) * (y - y0) + (z - z0) * (z - z0)).sqrt()
    };
    let mut min_dist = f64::from(nw + nh + nd);
    let mut wsize = 1;
    let mut gc_min: Option<&Gc1d> = None;
    loop {
        for x in x0 - wsize..=x0 + wsize {
            if x < 0 || x >= nw {
                continue;
            }
            for y in y0 - wsize..=y0 + wsize {
                if y < 0 || y >= nh {
                    continue;
                }
                for z in z0 - wsize..=z0 + wsize {
                    if z < 0 || z >= nd {
                        continue;
                    }
                    let dist = dist_of(x, y, z);
                    if dist < f64::from(wsize - 2) {
                        continue;
                    }
                    let gcan = gca.node(x, y, z);
                    let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                    for n in 0..nl {
                        if i32::from(gcan.labels[n]) != label {
                            continue;
                        }
                        let gc = &gcan.gcs[n];
                        let mut det = covariance_determinant(g, out, err, &gc.covars, gca.ninputs)?;
                        if load_inverse_covariance_matrix(g, out, err, &gc.covars, gca.ninputs)?
                            .is_none()
                        {
                            det = -1.0;
                        }
                        if (check_var && det <= MIN_DET) || gc.ntraining == 0 {
                            continue;
                        }
                        if dist < min_dist {
                            gc_min = Some(gc);
                            min_dist = dist;
                            if (dist - 1.0).abs() < f64::from(f32::EPSILON) {
                                return Ok(gc_min);
                            }
                        }
                    }
                }
            }
        }
        wsize += 2;
        if wsize > nw.max(nh).max(nd) {
            break;
        }
        if gc_min.is_some() {
            break;
        }
    }
    if gc_min.is_some() {
        return Ok(gc_min);
    }
    let mut x = 0;
    while x < nw && min_dist > 1.0 {
        let mut y = 0;
        while y < nh && min_dist > 1.0 {
            let mut z = 0;
            while z < nd && min_dist > 1.0 {
                let gcan = gca.node(x, y, z);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                let mut n = 0;
                while n < nl && min_dist > 1.0 {
                    if i32::from(gcan.labels[n]) == label {
                        let gc = &gcan.gcs[n];
                        let det = covariance_determinant(g, out, err, &gc.covars, gca.ninputs)?;
                        if !((check_var && det <= 0.0) || gc.ntraining == 0) {
                            let dist = dist_of(x, y, z);
                            if dist < min_dist {
                                gc_min = Some(gc);
                                min_dist = dist;
                            }
                        }
                    }
                    n += 1;
                }
                z += 1;
            }
            y += 1;
        }
        x += 1;
    }
    Ok(gc_min)
}

/// `GCAfindAllSamples(gca, &nsamples, exclude_list, unknown_nbr_spacing)`: a sample at every
/// prior point whose most likely label (the last of the largest priors) is not excluded and is
/// not unknown away from other labels; its class at the point's node (or the closest valid one;
/// none: mean 0, unit variance, counted in `those with gc cannot be found = <n>`).
pub fn gca_find_all_samples(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gca: &Gca,
    exclude_list: Option<&[i32]>,
    unknown_nbr_spacing: i32,
) -> Result<Vec<GcaSample>, Fatal> {
    let nu = gca.ninputs.max(0) as usize;
    let ncov = nu * (nu + 1) / 2;
    let mut gcas = Vec::new();
    let mut badcount = 0;
    let mut near = near_other_labels(gca, unknown_nbr_spacing).into_iter();
    for x in 0..gca.prior_width {
        for y in 0..gca.prior_height {
            for z in 0..gca.prior_depth {
                let near_other = near.next().expect("a value a prior point");
                let Some(gcap) = gca.prior(x, y, z) else {
                    continue;
                };
                let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                if nl == 0 {
                    continue;
                }
                let mut max_p = 0.0f32;
                let mut max_label = 0i32;
                for n in 0..nl {
                    if gcap.priors[n] >= max_p {
                        max_p = gcap.priors[n];
                        max_label = i32::from(gcap.labels[n]);
                    }
                }
                if exclude_list.is_some_and(|e| e.get(max_label as usize).is_some_and(|&v| v > 0)) {
                    continue;
                }
                if is_unknown(max_label) && !near_other {
                    continue;
                }
                let ps = gca.prior_spacing;
                let mut s = GcaSample {
                    xp: x,
                    yp: y,
                    zp: z,
                    x: sse::div(sse::mul(x as f32, ps), gca.xsize) as i32,
                    y: sse::div(sse::mul(y as f32, ps), gca.ysize) as i32,
                    z: sse::div(sse::mul(z as f32, ps), gca.zsize) as i32,
                    label: max_label,
                    ..GcaSample::default()
                };
                s.set_prior(libm, max_p);
                let mut gc = gca_find_prior_gc_in(g, gca, x, y, z, max_label);
                if gc.is_none() {
                    let nd = gca_prior_to_node(g, gca, [x, y, z]);
                    gc = gca_find_closest_valid_gc(
                        g, out, err, gca, nd[0], nd[1], nd[2], max_label, false,
                    )?;
                }
                match gc {
                    Some(gc) => {
                        s.means = gc.means.iter().take(nu).copied().collect();
                        s.covars = gc.covars.iter().take(ncov).copied().collect();
                    }
                    None => {
                        badcount += 1;
                        s.means = vec![0.0; nu].into_boxed_slice();
                        let mut c = vec![0.0f32; ncov];
                        let mut v = 0;
                        for r in 0..nu {
                            for k in r..nu {
                                c[v] = if k == r { 1.0 } else { 0.0 };
                                v += 1;
                            }
                        }
                        s.covars = c.into_boxed_slice();
                    }
                }
                s.prepare(libm);
                gcas.push(s);
            }
        }
    }
    if badcount > 0 {
        let _ = writeln!(out, "**************************************");
        let _ = writeln!(out, "those with gc cannot be found = {badcount}");
        let _ = writeln!(out, "**************************************");
    }
    Ok(gcas)
}

/// The tissue class `mark_gcas_classes` gives a label (`mri_em_register`): gray matter, white
/// matter, fluid, other.
pub fn tissue_class(label: i32) -> i32 {
    use larmorx_freesurfer_volume::cma::{is_fluid, is_gray_matter, is_white_matter};
    if is_gray_matter(label) {
        1
    } else if is_white_matter(label) {
        2
    } else if is_fluid(label) {
        6
    } else {
        7
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The spread map says of every prior point what the search around it says: points without a label
    /// among them, equal and missing (NaN) priors, neighbourhoods up to wider than the grid, one that is
    /// empty, and priors cut short in the file.
    #[test]
    fn near_other_labels_is_the_search_around_each_point() {
        let mut seed = 7u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % n
        };
        for (dims, known, cut) in [([9, 7, 11], 40, 0), ([5, 12, 6], 6, 25), ([1, 8, 3], 3, 0)] {
            let n = (dims[0] * dims[1] * dims[2]) as usize;
            let priors = (0..n - cut).map(|_| {
                let nl = if next(9) == 0 { 0 } else { 1 + next(3) };
                let labels = (0..nl)
                    .map(|_| if next(known) == 0 { 17 } else { 0 })
                    .collect();
                let values = (0..nl).map(|_| match next(8) {
                    0 => f32::from_bits(0x7fc0_0000),
                    k => (k / 2) as f32 * 0.25,
                });
                GcaPrior {
                    labels,
                    priors: values.collect(),
                    nlabels: nl as i16,
                    ..GcaPrior::default()
                }
            });
            let gca = Gca {
                prior_width: dims[0],
                prior_height: dims[1],
                prior_depth: dims[2],
                priors: priors.collect(),
                ..Gca::default()
            };
            for wsize in [-1, 0, 1, 2, 5, 20] {
                let mut near = near_other_labels(&gca, wsize).into_iter();
                for x in 0..dims[0] {
                    for y in 0..dims[1] {
                        for z in 0..dims[2] {
                            let around = different_nbr_max_labels(&gca, x, y, z, wsize, 0) > 0;
                            assert_eq!(near.next(), Some(around), "{wsize} at {x} {y} {z}");
                        }
                    }
                }
                assert_eq!(near.next(), None);
            }
        }
    }
}
