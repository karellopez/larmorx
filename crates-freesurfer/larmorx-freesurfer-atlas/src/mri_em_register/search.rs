// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_em_register`'s searches: `local_GCAcomputeLogSampleProbability`
//! (`emregisterutils.cpp`), `find_optimal_translation` (`findtranslation.cpp`), and
//! `register_mri`, `find_optimal_transform` and `find_optimal_linear_xform`
//! (`mri_em_register.cpp` 1178-1644 and 2222-2482).
//!
//! **Threads.** FreeSurfer evaluates each grid point of a search on its own, one after the other
//! (the samples of each evaluation on OpenMP's threads). Here the grid points of a search are
//! evaluated on the run's threads, each on one thread (the samples' sum as FreeSurfer's
//! reproducible reduction gives it), and the best point is then picked in FreeSurfer's order: the
//! same answer for any thread count. What an evaluation leaves in the samples (the voxel each
//! sample last fell in) is replayed in the grid's order.

// FreeSurfer's index loops kept as written
#![allow(clippy::needless_range_loop)]

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1394, FS_1759};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, dot_float, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{
    X_ROTATION, Y_ROTATION, Z_ROTATION, matrix_identity, matrix_realloc_rotation,
};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_gca::criteria::{
    gca_compute_label_intensity_variance, gca_compute_number_of_good_fitting_samples,
};
use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::samples::{GcaSample, LogProbability};
use larmorx_freesurfer_mri::mri::Mri;

use super::grid;
use super::main::{Run, cf, inverse, print_matrix};

/// FreeSurfer's `MatrixMultiply` of two real 4 x 4 matrices (row by row), without the run's
/// state: each element [`dot_float`] of a row and a column.
pub fn mul44(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| dot_float(&a[r], &[b[0][c], b[1][c], b[2][c], b[3][c]]))
    })
}

/// The rows of a real 4 x 4 matrix.
pub fn rows_of(m: &Matrix) -> [[f32; 4]; 4] {
    larmorx_freesurfer_core::matrix::rows4x4(m).expect("a real 4 x 4 matrix")
}

/// A real 4 x 4 matrix of rows.
pub fn matrix_of_rows(rows: &[[f32; 4]; 4]) -> Matrix {
    let mut m = Matrix::real(4, 4);
    for r in 0..4 {
        for c in 0..4 {
            m.set_relt(r as i32 + 1, c as i32 + 1, rows[r][c]);
        }
    }
    m
}

/// `MatrixInverse` of a real 4 x 4 matrix without the run's state (VNL's closed form): `None`
/// where FreeSurfer's would fail (a zero determinant, an element that is not finite).
fn inverse_pure(m: &[[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let a: Vec<f32> = m.iter().flatten().copied().collect();
    if larmorx_core::vnl_fixed::determinant::<f32>(&a, 4) == 0.0 {
        return None;
    }
    let inv = larmorx_core::vnl_fixed::inverse::<f32>(&a, 4);
    if inv.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some(std::array::from_fn(|r| {
        std::array::from_fn(|c| inv[r * 4 + c])
    }))
}

/// What the searches share: the atlas, the samples, the input volume, the log probability's
/// constants, the clamp, and `local_GCAcomputeLogSampleProbability`'s transform (a function
/// static: its inverse kept from one call to the next).
pub struct Searcher<'a, 'p> {
    pub gca: &'a Gca,
    pub lp: &'a LogProbability<'p>,
    pub clamp: f64,
    pub local_inv: Option<larmorx_freesurfer_mri::lta::Lta>,
    pub criterion: Criterion,
    /// `G_wm_mean`, `G_gm_mean`, `G_fluid_mean` (`float`): `-exvivo`'s tissue means of the last
    /// evaluation.
    pub g_means: [f32; 3],
    /// The tissue means of each candidate of the last [`Searcher::evaluate`] (`-exvivo` only).
    pub cand_means: Vec<[f32; 3]>,
}

/// The criterion `local_GCAcomputeLogSampleProbability` computes: the samples' mean log
/// probability (the default), `-robust`'s count of well-fitting samples
/// (`GCAcomputeNumberOfGoodFittingSamples`, which wins over `-var`), or `-var`'s labels' intensity
/// variance (`GCAcomputeLabelIntensityVariance`), or `-exvivo`'s contrast of the tissue means
/// (`compute_tissue_modes`), which wins over the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Criterion {
    LogP,
    GoodFitting,
    Variance,
    Exvivo,
}

impl Searcher<'_, '_> {
    /// `local_GCAcomputeLogSampleProbability(gca, gcas, mri, m_L, nsamples, exvivo, clamp)`
    /// (the criterion of [`Criterion`]).
    pub fn local(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        gcas: &mut [GcaSample],
        mri: &Mri,
        m_l: &Matrix,
    ) -> Result<f64, Fatal> {
        let inv = inverse(g, r.out, r.err, &mut self.local_inv, m_l)?;
        let v = match self.criterion {
            Criterion::Exvivo => return self.tissue_modes(g, r, gcas, mri, &inv),
            Criterion::LogP => self
                .lp
                .compute(g, r.out, r.err, self.gca, gcas, mri, &inv, self.clamp),
            Criterion::GoodFitting => gca_compute_number_of_good_fitting_samples(
                g,
                r.out,
                r.err,
                self.lp.libm,
                self.gca,
                gcas,
                mri,
                &inv,
                &self.lp.p2t,
            ),
            Criterion::Variance => gca_compute_label_intensity_variance(
                g,
                r.out,
                r.err,
                self.gca,
                gcas,
                mri,
                &inv,
                &self.lp.p2t,
            ),
        }?;
        Ok(f64::from(v))
    }

    /// `-exvivo`'s criterion (`compute_tissue_modes`, then the expression of
    /// `local_GCAcomputeLogSampleProbability`): each sample's prior point to its source voxel
    /// (`GCApriorToSourceVoxel` through the transform's inverse `inv`); inside the volume the sample
    /// keeps the voxel and the first input's value there adds to its tissue class's sum (gray
    /// matter, white matter, fluid; `double`). Each sum over its count (1 when none) is a tissue
    /// mean, kept as `float` (`G_*_mean`), and the criterion is `(gm - wm)^2 + (gm - fluid)^2 +
    /// (fluid - wm)^2 + gm^2 - fluid^2` in `double`.
    fn tissue_modes(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        gcas: &mut [GcaSample],
        mri: &Mri,
        inv: &Matrix,
    ) -> Result<f64, Fatal> {
        use larmorx_freesurfer_volume::cma::{FLUID_CLASS, GM_CLASS, WM_CLASS};
        let m = larmorx_freesurfer_gca::samples::prior_to_source_matrix(
            g,
            r.out,
            r.err,
            inv,
            &self.lp.p2t,
        )?;
        let rows = rows_of(&m);
        let nu = self.gca.ninputs.max(1) as usize;
        let mut vals = vec![0f32; nu];
        let (mut ngm, mut nwm, mut nfluid) = (0i32, 0i32, 0i32);
        let (mut gm, mut wm, mut fluid) = (0.0f64, 0.0f64, 0.0f64);
        for s in gcas.iter_mut() {
            let (code, [x, y, z]) = larmorx_freesurfer_gca::samples::gca_prior_to_source_voxel(
                g,
                &rows,
                mri,
                [s.xp, s.yp, s.zp],
            );
            if code != larmorx_freesurfer_core::log::NO_ERROR {
                continue;
            }
            s.x = x;
            s.y = y;
            s.z = z;
            larmorx_freesurfer_gca::samples::load_vals(
                g,
                r.err,
                mri,
                x as f32,
                y as f32,
                z as f32,
                &mut vals,
                self.gca.ninputs,
            );
            let v = f64::from(vals[0]);
            if s.tissue_class == GM_CLASS {
                ngm += 1;
                gm = sse::add64(gm, v);
            } else if s.tissue_class == WM_CLASS {
                nwm += 1;
                wm = sse::add64(wm, v);
            } else if s.tissue_class == FLUID_CLASS {
                nfluid += 1;
                fluid = sse::add64(fluid, v);
            }
        }
        let (ngm, nwm, nfluid) = (ngm.max(1), nwm.max(1), nfluid.max(1));
        wm = sse::div64(wm, f64::from(nwm));
        gm = sse::div64(gm, f64::from(ngm));
        fluid = sse::div64(fluid, f64::from(nfluid));
        self.g_means = [wm as f32, gm as f32, fluid as f32];
        let sq = |a: f64| sse::mul64(a, a);
        let e = sse::add64(sq(sse::sub64(gm, wm)), sq(sse::sub64(gm, fluid)));
        let e = sse::add64(e, sq(sse::sub64(fluid, wm)));
        let e = sse::add64(e, sq(gm));
        Ok(sse::sub64(e, sq(fluid)))
    }

    /// The criterion at each of `cands` (matrices, in FreeSurfer's order), on the run's threads;
    /// what the evaluations leave in the samples (each sample's last voxel inside the volume) is
    /// applied in order. `None` when a candidate needs FreeSurfer's own path (a matrix whose
    /// inverse fails, a coordinate past `int`, a volume not read straight): the caller then
    /// evaluates in order with [`Searcher::local`].
    fn scan(&self, gcas: &mut [GcaSample], mri: &Mri, cands: &[[[f32; 4]; 4]]) -> Option<Vec<f32>> {
        if self.gca.ninputs != 1 || self.criterion != Criterion::LogP {
            return None;
        }
        let volume = grid::Volume::new(mri)?;
        let points = grid::Points::new(gcas, self.lp.libm);
        let p2t = rows_of(&self.lp.p2t);
        let n = cands.len();
        let threads = self.lp.threads.max(1).min(n.max(1));
        let block = n.div_ceil(threads).max(1);
        let clamp = self.clamp;
        let work = |lo: usize, hi: usize| -> Option<grid::Scanned> {
            let rows = cands[lo..hi]
                .iter()
                .map(|c| Some(mul44(&inverse_pure(c)?, &p2t)))
                .collect::<Option<Vec<_>>>()?;
            grid::scan(&points, volume, clamp, &rows)
        };
        let blocks: Vec<Option<grid::Scanned>> = if threads <= 1 {
            vec![work(0, n)]
        } else {
            std::thread::scope(|sc| {
                let hs: Vec<_> = (0..threads)
                    .map(|t| {
                        let (lo, hi) = ((t * block).min(n), ((t + 1) * block).min(n));
                        let work = &work;
                        sc.spawn(move || work(lo, hi))
                    })
                    .collect();
                hs.into_iter()
                    .map(|h| h.join().expect("a worker"))
                    .collect()
            })
        };
        let mut out = Vec::with_capacity(n);
        let mut lasts = Vec::with_capacity(blocks.len());
        for b in blocks {
            let (v, l) = b?;
            out.extend(v);
            lasts.push(l);
        }
        for l in lasts {
            for (s, p) in gcas.iter_mut().zip(l) {
                if let Some([x, y, z]) = p {
                    s.x = x;
                    s.y = y;
                    s.z = z;
                }
            }
        }
        Some(out)
    }

    /// The criterion at each candidate: [`Searcher::scan`], or in order with
    /// [`Searcher::local`] where it cannot.
    fn evaluate(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        gcas: &mut [GcaSample],
        mri: &Mri,
        cands: &[[[f32; 4]; 4]],
    ) -> Result<Vec<f64>, Fatal> {
        if let Some(v) = self.scan(gcas, mri, cands) {
            // the function static's last inverse, as FreeSurfer leaves it
            if let Some(last) = cands.last() {
                let m = matrix_of_rows(last);
                let _ = inverse(g, r.out, r.err, &mut self.local_inv, &m)?;
            }
            return Ok(v.into_iter().map(f64::from).collect());
        }
        let mut v = Vec::with_capacity(cands.len());
        self.cand_means.clear();
        for c in cands {
            let m = matrix_of_rows(c);
            v.push(self.local(g, r, gcas, mri, &m)?);
            if self.criterion == Criterion::Exvivo {
                self.cand_means.push(self.g_means);
            }
        }
        Ok(v)
    }
}

/// `MatrixMultiply(a, b, NULL)` of two real matrices.
fn mul(g: &mut Globals, r: &mut Run, a: &Matrix, b: &Matrix) -> Result<Matrix, Fatal> {
    Ok(matrix_multiply(g, r.out, r.err, Some(a), Some(b), None)?
        .into_new()
        .expect("two real matrices"))
}

/// `MatrixIdentity(4, NULL)`.
fn identity(g: &mut Globals, r: &mut Run) -> Result<Matrix, Fatal> {
    match matrix_identity(g, r.out, r.err, 4, None)? {
        Ret::New(m) => Ok(m),
        _ => unreachable!("MatrixIdentity without an output makes one"),
    }
}

/// `MatrixReallocRotation(4, angle, which, NULL)`.
fn rotation(g: &mut Globals, r: &mut Run, angle: f64, which: i32) -> Result<Matrix, Fatal> {
    match matrix_realloc_rotation(g, r.out, r.err, 4, angle as f32, which, None)? {
        Ret::New(m) => Ok(m),
        _ => unreachable!("MatrixReallocRotation without an output makes one"),
    }
}

/// `FZERO(f)`: `fabs(f) < FLT_EPSILON`.
pub fn fzero(f: f64) -> bool {
    f.abs() < f64::from(f32::EPSILON)
}

/// `find_optimal_translation(gca, gcas, mri, nsamples, m_L, min_trans, max_trans, trans_steps,
/// nreductions, clamp)`: a grid of translations (`trans_steps` steps from `min_trans` to
/// `max_trans` on each axis) applied before `m_L`, the best kept, the grid halved around it,
/// `nreductions + 1` times; `max log p = <p> @ (<x>, <y>, <z>)` after each.
#[allow(clippy::too_many_arguments)]
pub fn find_optimal_translation(
    g: &mut Globals,
    r: &mut Run,
    s: &mut Searcher,
    gcas: &mut [GcaSample],
    mri: &Mri,
    m_l: &mut Matrix,
    min_trans: f32,
    max_trans: f32,
    trans_steps: f32,
    nreductions: i32,
) -> Result<f64, Fatal> {
    let (mut min_trans, mut max_trans) = (min_trans, max_trans);
    let mut max_log_p = s.local(g, r, gcas, mri, m_l)?;
    let show = g.gdiag & larmorx_freesurfer_core::diag::DIAG_SHOW != 0;
    for _i in 0..=nreductions {
        let delta = f64::from(sse::div(sse::sub(max_trans, min_trans), trans_steps));
        if fzero(delta) {
            return Ok(max_log_p);
        }
        if show {
            let _ = write!(
                r.out,
                "scanning translations {}->{} (step {}) ",
                cfmt::f(f64::from(min_trans), 2),
                cfmt::f(f64::from(max_trans), 2),
                cfmt::f(delta, 1)
            );
            let _ = r.out.flush();
        }
        let base = rows_of(m_l);
        let axis = |lo: f32, hi: f32| {
            let mut v = Vec::new();
            let mut t = f64::from(lo);
            while t <= f64::from(hi) {
                v.push(t);
                t = sse::add64(t, delta);
            }
            v
        };
        let (xs, ys, zs) = (
            axis(min_trans, max_trans),
            axis(min_trans, max_trans),
            axis(min_trans, max_trans),
        );
        let mut pts = Vec::with_capacity(xs.len() * ys.len() * zs.len());
        let mut cands = Vec::with_capacity(pts.capacity());
        for &x in &xs {
            for &y in &ys {
                for &z in &zs {
                    let mut t = [[0f32; 4]; 4];
                    for k in 0..4 {
                        t[k][k] = 1.0;
                    }
                    t[0][3] = x as f32;
                    t[1][3] = y as f32;
                    t[2][3] = z as f32;
                    cands.push(mul44(&t, &base));
                    pts.push((x, y, z));
                }
            }
        }
        let vals = s.evaluate(g, r, gcas, mri, &cands)?;
        let (mut x_max, mut y_max, mut z_max) = (0.0f64, 0.0f64, 0.0f64);
        for (k, &v) in vals.iter().enumerate() {
            if v > max_log_p {
                max_log_p = v;
                (x_max, y_max, z_max) = pts[k];
            }
        }
        if show {
            let _ = writeln!(
                r.out,
                "max log p = {} @ ({}, {}, {})",
                cf("%12.6f", max_log_p),
                cf("%4.3f", x_max),
                cf("%4.3f", y_max),
                cf("%4.3f", z_max)
            );
        }
        let mut t = identity(g, r)?;
        t.set_relt(1, 4, x_max as f32);
        t.set_relt(2, 4, y_max as f32);
        t.set_relt(3, 4, z_max as f32);
        *m_l = mul(g, r, &t, m_l)?;
        max_log_p = s.local(g, r, gcas, mri, m_l)?;
        let _ = writeln!(
            r.out,
            "max log p = {} @ ({}, {}, {})",
            cf("%12.6f", max_log_p),
            cf("%4.3f", x_max),
            cf("%4.3f", y_max),
            cf("%4.3f", z_max)
        );
        let mean_trans = f64::from(sse::div(sse::add(max_trans, min_trans), 2.0));
        let d = f64::from(sse::div(sse::sub(max_trans, min_trans), 4.0));
        min_trans = sse::sub64(mean_trans, d) as f32;
        max_trans = sse::add64(mean_trans, d) as f32;
    }
    Ok(max_log_p)
}

/// The settings `find_optimal_linear_xform` reads from the program's file statics.
pub struct LinearSettings {
    pub rigid: bool,
    pub exvivo: bool,
}

/// `find_optimal_linear_xform(gca, gcas, mri, nsamples, m_L, m_origin, min_angle, max_angle,
/// min_scale, max_scale, min_trans, max_trans, angle_steps, scale_steps, trans_steps,
/// nreductions)`: a grid of scales (about the origin), rotations (y, x, then z, about the origin)
/// and translations applied before `m_L`; the best kept and the grid halved around it,
/// `nreductions` times.
#[allow(clippy::too_many_arguments)]
pub fn find_optimal_linear_xform(
    g: &mut Globals,
    r: &mut Run,
    s: &mut Searcher,
    set: &LinearSettings,
    gcas: &mut [GcaSample],
    mri: &Mri,
    m_l: &mut Matrix,
    m_origin: &Matrix,
    min_angle: f32,
    max_angle: f32,
    min_scale: f32,
    max_scale: f32,
    min_trans: f32,
    max_trans: f32,
    angle_steps: f32,
    scale_steps: f32,
    trans_steps: f32,
    nreductions: i32,
) -> Result<f64, Fatal> {
    let (mut min_angle, mut max_angle) = (min_angle, max_angle);
    let (mut min_scale, mut max_scale) = (min_scale, max_scale);
    let (mut min_trans, mut max_trans) = (min_trans, max_trans);
    if set.rigid {
        min_scale = 1.0;
        max_scale = 1.0;
    }
    let mut m_origin_inv = m_origin.clone();
    for k in 1..=3 {
        let v = m_origin_inv.relt(k, 4);
        m_origin_inv.set_relt(k, 4, sse::mul(v, -1.0));
    }
    let mut m_scale = identity(g, r)?;
    let mut max_log_p = s.local(g, r, gcas, mri, m_l)?;
    let show = g.gdiag & larmorx_freesurfer_core::diag::DIAG_SHOW != 0;
    for _i in 0..nreductions {
        let delta_trans = f64::from(sse::div(
            sse::sub(max_trans, min_trans),
            sse::sub(trans_steps, 1.0),
        ));
        let mut delta_scale = f64::from(sse::div(
            sse::sub(max_scale, min_scale),
            sse::sub(scale_steps, 1.0),
        ));
        if fzero(delta_scale) || set.rigid {
            delta_scale = f64::from(max_scale);
        }
        let delta_rot = if angle_steps == 1.0 {
            min_angle = 0.0;
            max_angle = 0.0;
            1.0
        } else {
            f64::from(sse::div(
                sse::sub(max_angle, min_angle),
                sse::sub(angle_steps, 1.0),
            ))
        };
        if show {
            let deg = |v: f64| sse::div64(sse::mul64(360.0, v), 2.0 * std::f64::consts::PI);
            let _ = write!(
                r.out,
                "  scanning {} degree nbhd ({})\n  scale {}->{} (step {}), trans {}->{} (step {})\n",
                cfmt::f(f64::from(deg(f64::from(max_angle)) as f32), 2),
                cfmt::f(f64::from(deg(delta_rot) as f32), 1),
                cfmt::f(f64::from(min_scale), 3),
                cfmt::f(f64::from(max_scale), 3),
                cfmt::f(delta_scale, 3),
                cfmt::f(f64::from(min_trans), 2),
                cfmt::f(f64::from(max_trans), 2),
                cfmt::f(delta_trans, 2)
            );
            let _ = r.out.flush();
        }
        // FS-1759: a range of one value (`-trans 0`, `-max_angle 0`) has a step of 0, which FreeSurfer
        // adds for ever; the value is looked at once, in both modes
        let mut single = false;
        let mut axis = |lo: f32, hi: f32, d: f64| {
            let mut v = Vec::new();
            let mut t = f64::from(lo);
            while t <= f64::from(hi) {
                v.push(t);
                if sse::add64(t, d) <= t {
                    single = true;
                    break;
                }
                t = sse::add64(t, d);
            }
            v
        };
        let scales = axis(min_scale, max_scale, delta_scale);
        let angles = axis(min_angle, max_angle, delta_rot);
        let trans = axis(min_trans, max_trans, delta_trans);
        if single {
            g.notices.add(
                &FS_1759,
                "mri_em_register: a range of the search is one value (-trans 0 or -max_angle 0): it is looked at once (FreeSurfer's search never ends)",
            );
        }
        let mut cands: Vec<[[f32; 4]; 4]> = Vec::new();
        let mut params: Vec<[f64; 9]> = Vec::new();
        for &xs in &scales {
            m_scale.set_relt(1, 1, xs as f32);
            for &ys in &scales {
                m_scale.set_relt(2, 2, ys as f32);
                for &zs in &scales {
                    m_scale.set_relt(3, 3, zs as f32);
                    m_scale.set_relt(1, 4, 0.0);
                    m_scale.set_relt(2, 4, 0.0);
                    m_scale.set_relt(3, 4, 0.0);
                    let tmp = mul(g, r, &m_scale, &m_origin_inv)?;
                    m_scale = mul(g, r, m_origin, &tmp)?;
                    for &xa in &angles {
                        let x_rot = rotation(g, r, xa, X_ROTATION)?;
                        for &ya in &angles {
                            let y_rot = rotation(g, r, ya, Y_ROTATION)?;
                            let tmp = mul(g, r, &y_rot, &x_rot)?;
                            for &za in &angles {
                                let z_rot = rotation(g, r, za, Z_ROTATION)?;
                                let rot = mul(g, r, &z_rot, &tmp)?;
                                let tmp2 = mul(g, r, &rot, &m_origin_inv)?;
                                let rot = mul(g, r, m_origin, &tmp2)?;
                                let tmp2 = mul(g, r, &m_scale, &rot)?;
                                let tmp3 = rows_of(&mul(g, r, &tmp2, m_l)?);
                                for &xt in &trans {
                                    for &yt in &trans {
                                        for &zt in &trans {
                                            let mut t = [[0f32; 4]; 4];
                                            for k in 0..4 {
                                                t[k][k] = 1.0;
                                            }
                                            t[0][3] = xt as f32;
                                            t[1][3] = yt as f32;
                                            t[2][3] = zt as f32;
                                            cands.push(mul44(&t, &tmp3));
                                            params.push([xs, ys, zs, xa, ya, za, xt, yt, zt]);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let vals = s.evaluate(g, r, gcas, mri, &cands)?;
        let mut best = [1.0f64, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        for (k, &v) in vals.iter().enumerate() {
            if v > max_log_p {
                if set.exvivo {
                    // the means of this candidate's evaluation (G_gm_mean, ...), as int
                    let [w, gm, f] = s.cand_means.get(k).copied().unwrap_or(s.g_means);
                    let i = |v: f32| larmorx_freesurfer_core::cstd::double_to_int_x86(f64::from(v));
                    let _ = writeln!(
                        r.out,
                        "current estimates G={}, W={}, F={}",
                        i(gm),
                        i(w),
                        i(f)
                    );
                }
                max_log_p = v;
                best = params[k];
            }
        }
        if show {
            let deg = |v: f64| sse::div64(sse::mul64(360.0, v), 2.0 * std::f64::consts::PI);
            let _ = writeln!(
                r.out,
                "  max log p = {} @ R=({},{},{}),S=({},{},{}), T=({},{},{})",
                cfmt::f(max_log_p, 3),
                cfmt::f(deg(best[3]), 3),
                cfmt::f(deg(best[4]), 3),
                cfmt::f(deg(best[5]), 3),
                cfmt::f(best[0], 3),
                cfmt::f(best[1], 3),
                cfmt::f(best[2], 3),
                cfmt::f(best[6], 1),
                cfmt::f(best[7], 1),
                cfmt::f(best[8], 1)
            );
        }
        m_scale.set_relt(1, 4, 0.0);
        m_scale.set_relt(2, 4, 0.0);
        m_scale.set_relt(3, 4, 0.0);
        m_scale.set_relt(1, 1, best[0] as f32);
        m_scale.set_relt(2, 2, best[1] as f32);
        m_scale.set_relt(3, 3, best[2] as f32);
        let tmp = mul(g, r, &m_scale, &m_origin_inv)?;
        m_scale = mul(g, r, m_origin, &tmp)?;
        let mean_scale = f64::from(sse::div(sse::add(max_scale, min_scale), 2.0));
        let ds = f64::from(sse::div(sse::sub(max_scale, min_scale), 4.0));
        min_scale = sse::sub64(mean_scale, ds) as f32;
        max_scale = sse::add64(mean_scale, ds) as f32;
        let x_rot = rotation(g, r, best[3], X_ROTATION)?;
        let y_rot = rotation(g, r, best[4], Y_ROTATION)?;
        let z_rot = rotation(g, r, best[5], Z_ROTATION)?;
        let tmp = mul(g, r, &y_rot, &x_rot)?;
        let rot = mul(g, r, &z_rot, &tmp)?;
        let tmp2 = mul(g, r, &rot, &m_origin_inv)?;
        let rot = mul(g, r, m_origin, &tmp2)?;
        let tmp2 = mul(g, r, &m_scale, &rot)?;
        let tmp3 = mul(g, r, &tmp2, m_l)?;
        let mut t = identity(g, r)?;
        t.set_relt(1, 4, best[6] as f32);
        t.set_relt(2, 4, best[7] as f32);
        t.set_relt(3, 4, best[8] as f32);
        *m_l = mul(g, r, &t, &tmp3)?;
        let mean_trans = f64::from(sse::div(sse::add(max_trans, min_trans), 2.0));
        let dt = f64::from(sse::div(sse::sub(max_trans, min_trans), 4.0));
        min_trans = sse::sub64(mean_trans, dt) as f32;
        max_trans = sse::add64(mean_trans, dt) as f32;
        let mean_angle = f64::from(sse::div(sse::add(max_angle, min_angle), 2.0));
        let da = f64::from(sse::div(sse::sub(max_angle, min_angle), 4.0));
        min_angle = sse::sub64(mean_angle, da) as f32;
        max_angle = sse::add64(mean_angle, da) as f32;
    }
    Ok(max_log_p)
}

/// What `find_optimal_transform` does after each iteration's linear search (`-w`'s snapshots):
/// called with the samples, the input, the matrix and the iteration's number.
pub type OnIter<'x> = dyn FnMut(&mut Globals, &mut Run, &mut [GcaSample], &Mri, &Matrix, i32) -> Result<(), Fatal>
    + 'x;

/// The search settings of `find_optimal_transform` (the program's file statics).
pub struct TransformSettings {
    pub scale_samples: i32,
    pub max_angle: f64,
    pub max_angles: i32,
    pub max_scale_pct: f32,
    pub max_trans: f64,
    pub min_scales: i32,
    pub tol: f64,
}

/// The nine-parameter search loop of `find_optimal_transform` (1489-1640): `find_optimal_linear_xform`
/// at scale 1, then a quarter of it each time an iteration does not improve the criterion by
/// more than the tolerance, until at least `MIN_SCALES` scales were taken without an
/// improvement, or the scale falls below the minimum. Returns the iterations taken.
#[allow(clippy::too_many_arguments)]
pub fn nine_parameter_search(
    g: &mut Globals,
    r: &mut Run,
    s: &mut Searcher,
    lin: &LinearSettings,
    t: &TransformSettings,
    gcas: &mut [GcaSample],
    mri: &Mri,
    m_l: &mut Matrix,
    m_origin: &Matrix,
    spacing: i32,
    max_log_p_in: f64,
    min_search_scale: f32,
    on_iter: &mut OnIter,
) -> Result<i32, Fatal> {
    let mut max_log_p = max_log_p_in;
    let max_angle = t.max_angle;
    let mut max_scale = f64::from(sse::add(1.0, t.max_scale_pct));
    let mut min_scale = f64::from(sse::sub(1.0, t.max_scale_pct));
    let (mut niter, mut nscales) = (0i32, 0i32);
    let mut scale = 1.0f64;
    let mut good_step = false;
    let mut done = false;
    loop {
        let start = Timer::new();
        let old_max = max_log_p;
        let _ = writeln!(r.out, "****************************************");
        let _ = writeln!(
            r.out,
            "Nine parameter search.  iteration {niter} nscales = {nscales} ..."
        );
        let _ = writeln!(r.out, "****************************************");
        let _ = r.out.flush();
        let trans = sse::mul64(sse::mul64(-scale, f64::from(spacing) / 16.0), t.max_trans);
        max_log_p = find_optimal_linear_xform(
            g,
            r,
            s,
            lin,
            gcas,
            mri,
            m_l,
            m_origin,
            (-(max_angle * scale)) as f32,
            (max_angle * scale) as f32,
            min_scale as f32,
            max_scale as f32,
            trans as f32,
            sse::mul64(sse::mul64(scale, f64::from(spacing) / 16.0), t.max_trans) as f32,
            t.max_angles as f32,
            t.scale_samples as f32,
            3.0,
            2,
        )?;
        let _ = r.out.flush();
        on_iter(g, r, gcas, mri, m_l, niter)?;
        let thresh = sse::add64(old_max, sse::mul64(t.tol, old_max).abs());
        let _ = writeln!(
            r.out,
            "Result so far: scale {}: max_log_p={}, old_max_log_p ={} (thresh={})",
            cfmt::f(scale, 3),
            cfmt::f(max_log_p, 3),
            cfmt::f(old_max, 3),
            cfmt::f(thresh, 1)
        );
        print_matrix(g, r, m_l);
        let _ = r.out.flush();
        // FS-1394: a criterion that is not a number never compares below the threshold: FreeSurfer
        // takes every iteration as a good step and never ends; by default it is no step
        let nan = max_log_p.is_nan();
        if nan {
            g.notices.add(
                &FS_1394,
                "mri_em_register: the nine-parameter search's criterion is not a number: FreeSurfer's search never ends",
            );
            if g.notices.reproduce() {
                let _ = writeln!(
                    r.err,
                    "mri_em_register: the nine-parameter search's criterion is not a number (FreeSurfer's search never ends)"
                );
                return Err(Fatal::Exit(1));
            }
        }
        if max_log_p < thresh || nan {
            scale = sse::mul64(scale, 0.25);
            if scale < f64::from(min_search_scale) {
                let _ = writeln!(
                    r.out,
                    "min search scale {} reached",
                    cfmt::f(f64::from(min_search_scale), 6)
                );
                break;
            }
            let delta = sse::div64(sse::sub64(max_scale, min_scale), 2.0);
            max_scale = sse::add64(1.0, sse::mul64(delta, scale));
            min_scale = sse::sub64(1.0, sse::mul64(delta, scale));
            done = !good_step;
            good_step = false;
            let _ = writeln!(r.out, "reducing scale to {}", cfmt::f(scale, 4));
            nscales += 1;
        } else {
            good_step = true;
        }
        let msec = start.milliseconds();
        let seconds = nint(g, f64::from(sse::div(msec as f32, 1000.0)));
        let _ = writeln!(
            r.out,
            "iteration took {} minutes and {} seconds.",
            seconds / 60,
            seconds % 60
        );
        niter += 1;
        if !(nscales < t.min_scales || !done) {
            break;
        }
    }
    Ok(niter)
}
