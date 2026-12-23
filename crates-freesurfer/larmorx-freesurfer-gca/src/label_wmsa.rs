// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! White matter hypointensities found from several contrasts (`mri_ca_label -wmsa`):
//! `GCAcomputeLabelMeansAndCovariances` and `GCAlabelWMandWMSAs` (`utils/gca.cpp` 19337-19684 of
//! FreeSurfer 8.2.0; queue item 3.6-10, track A's relay 80).
//!
//! The counts of FreeSurfer's 5 x 5 x 5 windows are taken for the whole volume at once where the
//! labels do not change, and a voxel's own small matrices are kept on the stack; the growth visits
//! only voxels beside a hypointensity. The order of the visits is FreeSurfer's (x, y, z).

use larmorx_core::defects::{FS_1435, FS_1436};
use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc};
use larmorx_freesurfer_core::matrix_ops::{
    matrix_add_into, matrix_determinant, matrix_inverse, matrix_scalar_mul_in_place,
};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_volume::cma::{
    Left_Caudate, Left_Cerebral_Cortex, Left_Cerebral_White_Matter, Left_WM_hypointensities,
    Right_Caudate, Right_Cerebral_Cortex, Right_Cerebral_White_Matter, Right_WM_hypointensities,
    Unknown, is_hypo, is_white_class,
};

use crate::covar::load_covariance_matrix;
use crate::gca::Gca;
use crate::gcalabel::{Extent, Ggca, Io, Labeler, Labels};
use crate::gcam::cma_label_to_name;
use crate::samples::get_node_prior;

/// `WSIZE * WSIZE * WSIZE` and `WHALF`.
const WINDOW: f64 = 125.0;
const WHALF: i32 = 2;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    format_double(fmt, x).unwrap_or_default()
}

/// `GCAcomputeLabelMeansAndCovariances(gca, label, &cov, &means)`: the means and covariances of a
/// label's classes over the atlas, each weighted by its prior at the node times the node's training
/// count; zeros without one.
pub fn gca_compute_label_means_and_covariances(
    io: &mut Io,
    gca: &Gca,
    label: i32,
) -> Result<(Matrix, Vec<f32>), Fatal> {
    let ni = gca.ninputs.max(0) as usize;
    let mut cov = matrix_alloc(io.g, io.out, io.err, gca.ninputs, gca.ninputs, MATRIX_REAL)?
        .ok_or(Fatal::Exit(139))?;
    let mut means = vec![0f32; ni];
    let mut total = 0.0f64;
    for x in 0..gca.node_width {
        for y in 0..gca.node_height {
            for z in 0..gca.node_depth {
                let gcan = gca.node(x, y, z);
                let nl = (gcan.nlabels.max(0) as usize)
                    .min(gcan.labels.len())
                    .min(gcan.gcs.len());
                for n in (0..nl).filter(|&n| i32::from(gcan.labels[n]) == label) {
                    let gc = &gcan.gcs[n];
                    let prior = get_node_prior(io.g, gca, label, x, y, z);
                    if prior == 0.0 {
                        continue;
                    }
                    let dof = f64::from(sse::mul(prior, gcan.total_training as f32));
                    for (m, &c) in means.iter_mut().zip(gc.means.iter()) {
                        *m = sse::add64(f64::from(*m), sse::mul64(dof, f64::from(c))) as f32;
                    }
                    let mut m =
                        load_covariance_matrix(io.g, io.out, io.err, &gc.covars, gca.ninputs)?
                            .ok_or(Fatal::Exit(139))?;
                    matrix_scalar_mul_in_place(io.g, io.out, io.err, &mut m, dof as f32)?;
                    let before = cov.clone();
                    matrix_add_into(io.g, io.out, io.err, &m, &before, &mut cov)?;
                    total = sse::add64(total, dof);
                }
            }
        }
    }
    if total > 0.0 {
        let s = sse::div64(1.0, total) as f32;
        matrix_scalar_mul_in_place(io.g, io.out, io.err, &mut cov, s)?;
        for m in &mut means {
            *m = sse::mul(*m, s);
        }
    }
    Ok((cov, means))
}

/// A tissue's means and inverse covariance.
struct Tissue {
    means: Vec<f32>,
    inv: Vec<f32>,
    /// `1 / (pow(2 pi, n / 2) sqrt(1 / det))`.
    scale: f64,
}

impl Tissue {
    /// `VectorDistance(means, vals)`: the squared distance.
    fn dist(&self, vals: &[f32]) -> f64 {
        let mut t = 0.0f32;
        for (&m, &v) in self.means.iter().zip(vals) {
            let d = sse::sub(m, v);
            t = sse::add(t, sse::mul(d, d));
        }
        f64::from(t)
    }

    /// `MatrixMahalanobisDistance(means, inv, vals)`.
    fn mah_dist(&self, vals: &[f32]) -> f64 {
        let n = self.means.len();
        let mut t = 0.0f32;
        for (r, row) in self.inv.chunks_exact(n).enumerate() {
            let mut s = 0.0f32;
            for (c, &a) in row.iter().enumerate() {
                s = sse::add(s, sse::mul(sse::sub(self.means[c], vals[c]), a));
            }
            t = sse::add(t, sse::mul(sse::sub(self.means[r], vals[r]), s));
        }
        f64::from(t)
    }

    /// Whether every input lies nearer to this tissue's mean than to the other's.
    fn nearer_in_all(&self, other: &[f32], vals: &[f32]) -> bool {
        vals.iter()
            .zip(&self.means)
            .zip(other)
            .all(|((&v, &a), &b)| {
                let farther = sse::sub(v, a).abs() >= sse::sub(v, b).abs();
                !farther
            })
    }
}

/// How many voxels of `on` lie in each voxel's 5 x 5 x 5 window (clamped at the faces).
fn window_counts(e: Extent, on: impl Fn(usize) -> bool) -> Vec<u8> {
    let mut v: Vec<u8> = (0..e.n()).map(|i| u8::from(on(i))).collect();
    let (w, h, d) = (e.w as usize, e.h as usize, e.d as usize);
    let mut line = Vec::new();
    let mut pass = |v: &mut [u8], start: usize, step: usize, n: usize| {
        line.clear();
        line.extend((0..n).map(|i| v[start + i * step]));
        for i in 0..n {
            let mut s = 0;
            for k in -WHALF..=WHALF {
                s += line[(i as i32 + k).clamp(0, n as i32 - 1) as usize];
            }
            v[start + i * step] = s;
        }
    };
    for z in 0..d {
        for y in 0..h {
            pass(&mut v, (z * h + y) * w, 1, w);
        }
    }
    for z in 0..d {
        for x in 0..w {
            pass(&mut v, z * h * w + x, w, h);
        }
    }
    for y in 0..h {
        for x in 0..w {
            pass(&mut v, y * w + x, w * h, d);
        }
    }
    v
}

impl Labels {
    /// `MRIlabelsInNbhd(mri, x, y, z, whalf, label)` for each of `labels`.
    pub fn in_nbhd<const N: usize>(&self, p: [i32; 3], whalf: i32, labels: [i32; N]) -> [i32; N] {
        let mut n = [0; N];
        for zk in -whalf..=whalf {
            for yk in -whalf..=whalf {
                for xk in -whalf..=whalf {
                    let l = self.v[self.ext.clamped(p[0] + xk, p[1] + yk, p[2] + zk)];
                    for (c, &x) in n.iter_mut().zip(&labels) {
                        *c += i32::from(l == x);
                    }
                }
            }
        }
        n
    }
}

impl Labeler<'_> {
    fn tissue(
        &self,
        io: &mut Io,
        cov: &Matrix,
        means: Vec<f32>,
        label: i32,
    ) -> Result<Tissue, Fatal> {
        let n = means.len();
        let inv = matrix_inverse(io.g, io.out, io.err, Some(cov), None)?.into_new();
        let Some(inv) = inv else {
            let _ = io.out.flush();
            let m = format!(
                "{}: could not compute inverse covariance for {} ({label})",
                io.g.progname,
                cma_label_to_name(label)
            );
            log::error_exit(io.g, io.err, ERROR_BADPARM, &m)?;
            return Err(Fatal::Exit(1));
        };
        let det = f64::from(matrix_determinant(io.g, io.err, &inv));
        let c = self.libm.pow(2.0 * std::f64::consts::PI, n as f64 / 2.0);
        let scale = sse::div64(1.0, sse::mul64(c, sse::sqrt64(sse::div64(1.0, det))));
        let inv = (1..=n as i32)
            .flat_map(|r| (1..=n as i32).map(move |c| (r, c)))
            .map(|(r, c)| inv.relt(r, c))
            .collect();
        Ok(Tissue { means, inv, scale })
    }

    /// `compute_conditional_density(inv, means, vals)`.
    fn tissue_density(&self, t: &Tissue, vals: &[f32]) -> f64 {
        sse::mul64(t.scale, self.libm.exp(sse::mul64(-0.5, t.mah_dist(vals))))
    }

    /// Whether the voxel's prior point can be white matter (a prior above 0.1) or a hypointensity.
    fn wm_or_hypo_possible(&self, io: &mut Io, v: usize) -> Result<bool, Fatal> {
        let Some(p) = self.map.gcap(self.gca, v) else {
            io.g.notices.add(
                &FS_1436,
                "GCAlabelWMandWMSAs: a voxel outside the atlas among white matter",
            );
            if io.g.notices.reproduce() {
                return Err(Fatal::Exit(139));
            }
            return Ok(false);
        };
        let nl = (p.nlabels.max(0) as usize)
            .min(p.labels.len())
            .min(p.priors.len());
        Ok((0..nl).any(|n| {
            let l = i32::from(p.labels[n]);
            (is_white_class(l) && f64::from(p.priors[n]) > 0.1) || is_hypo(l)
        }))
    }

    /// `GCAlabelWMandWMSAs(gca, mri_inputs, mri_src_labels, NULL, transform)` on `labs`: for each
    /// side, white matter voxels deep in the white matter (90 % of the 125 voxels around) become
    /// hypointensities where the values are likelier under the hypointensities' Gaussian over the
    /// atlas, nearer to its mean (both distances) and nearer in every input (or by more than a
    /// factor 2 in both distances); then three passes grow them: a white matter, caudate or unknown
    /// voxel that touches one, deep in white matter, caudate, hypointensities or unknown voxels,
    /// without cortex beside it, becomes one where every input is nearer to their mean than to its
    /// own tissue's (white matter: or three times nearer in all).
    ///
    /// FS-1435: the white matter's covariance is overwritten by the caudate's before it is used.
    /// FS-1436: a voxel outside the atlas's prior grid is read through a null pointer.
    pub fn label_wm_and_wmsas(
        &self,
        io: &mut Io,
        labs: &mut Labels,
        ggca: Ggca,
    ) -> Result<(), Fatal> {
        let src = labs.clone();
        let e = labs.ext;
        let order = || {
            (0..e.w).flat_map(move |x| (0..e.h).flat_map(move |y| (0..e.d).map(move |z| [x, y, z])))
        };
        io.g.notices.add(
            &FS_1435,
            "GCAlabelWMandWMSAs: the white matter's covariance (FreeSurfer: the caudate's)",
        );
        let reproduce = io.g.notices.reproduce();
        for (wm_l, wmsa_l, caudate_l, gm_l) in [
            (
                Left_Cerebral_White_Matter,
                Left_WM_hypointensities,
                Left_Caudate,
                Left_Cerebral_Cortex,
            ),
            (
                Right_Cerebral_White_Matter,
                Right_WM_hypointensities,
                Right_Caudate,
                Right_Cerebral_Cortex,
            ),
        ] {
            let stats =
                |io: &mut Io, l: i32| gca_compute_label_means_and_covariances(io, self.gca, l);
            let (cov_un, mean_un) = stats(io, Unknown)?;
            let (mut cov_wm, mean_wm) = stats(io, wm_l)?;
            let (cov_caudate, mean_caudate) = stats(io, caudate_l)?;
            let (cov_wmsa, mean_wmsa) = stats(io, wmsa_l)?;
            if reproduce {
                cov_wm = cov_caudate;
            }
            let wm = self.tissue(io, &cov_wm, mean_wm, wm_l)?;
            // only that it has an inverse is asked
            let un = self.tissue(io, &cov_un, mean_un, Unknown)?;
            let wmsa = self.tissue(io, &cov_wmsa, mean_wmsa, wmsa_l)?;

            let near = window_counts(e, |i| src.v[i] == wm_l || src.v[i] == wmsa_l);
            for [x, y, z] in order() {
                let v = e.at(x, y, z);
                let mut label = src.v[v];
                if label != wm_l && label != wmsa_l && label != Unknown {
                    continue;
                }
                let here = ggca.at(x, y, z);
                let n = f64::from(near[v]);
                if here {
                    let [nwm, nwmsa] = src.in_nbhd([x, y, z], WHALF, [wm_l, wmsa_l]);
                    let _ = writeln!(
                        io.out,
                        "({x}, {y}, {z}) - {} (nbrs = {nwm} + {nwmsa} = {}%)",
                        cma_label_to_name(label),
                        cf("%2.2f", n * 100.0 / WINDOW)
                    );
                }
                if label == Unknown {
                    if n < 0.5 * WINDOW {
                        continue;
                    }
                    let [nun] = src.in_nbhd([x, y, z], WHALF, [Unknown]);
                    if n + f64::from(nun) < 0.9 * WINDOW {
                        continue;
                    }
                } else if n < 0.9 * WINDOW {
                    continue;
                }
                if !self.wm_or_hypo_possible(io, v)? {
                    continue;
                }
                let vals = self.vals.at(v);
                let pwm = self.tissue_density(&wm, vals);
                let pwmsa = self.tissue_density(&wmsa, vals);
                if here {
                    let _ = writeln!(
                        io.out,
                        "         - pwm = {}, pwmsa = {}",
                        cf("%2.3e", pwm),
                        cf("%2.3e", pwmsa)
                    );
                }
                if label == wm_l && pwmsa > pwm {
                    let (wm_dist, wmsa_dist) = (wm.dist(vals), wmsa.dist(vals));
                    let (wm_mdist, wmsa_mdist) = (wm.mah_dist(vals), wmsa.mah_dist(vals));
                    if here {
                        let _ = writeln!(
                            io.out,
                            "         - wm_dist = {}, wmsa_dist = {}, mdists = ({}, {})",
                            cf("%2.0f", wm_dist),
                            cf("%2.0f", wmsa_dist),
                            cf("%2.0f", wm_mdist),
                            cf("%2.0f", wmsa_mdist)
                        );
                    }
                    if wm_dist > wmsa_dist
                        && wm_mdist > wmsa_mdist
                        && (wmsa.nearer_in_all(&wm.means, vals)
                            || (2.0 * wmsa_dist < wm_dist && 2.0 * wmsa_mdist < wm_mdist))
                    {
                        label = wmsa_l;
                    }
                }
                labs.set(v, label);
            }

            for _ in 0..3 {
                let tmp = labs.clone();
                // the voxels that touch a hypointensity, kept as the labels change
                let mut beside = vec![false; e.n()];
                let mark = |beside: &mut [bool], v: usize| {
                    let [x, y, z] = e.xyz(v);
                    for zk in -1..=1 {
                        for yk in -1..=1 {
                            for xk in -1..=1 {
                                beside[e.clamped(x + xk, y + yk, z + zk)] = true;
                            }
                        }
                    }
                };
                for v in (0..e.n()).filter(|&v| labs.v[v] == wmsa_l) {
                    mark(&mut beside, v);
                }
                for [x, y, z] in order() {
                    let v = e.at(x, y, z);
                    let label = labs.v[v];
                    if !beside[v] || (label != wm_l && label != Unknown && label != caudate_l) {
                        continue;
                    }
                    if !self.wm_or_hypo_possible(io, v)? {
                        continue;
                    }
                    let [nwm, nwmsa, nun, ncaudate] =
                        tmp.in_nbhd([x, y, z], WHALF, [wm_l, wmsa_l, Unknown, caudate_l]);
                    if f64::from(ncaudate + nwm + nwmsa + nun) < 0.9 * WINDOW {
                        continue;
                    }
                    let [ngm] = tmp.in_nbhd([x, y, z], 1, [gm_l]);
                    if ngm > 0 || nwm + nwmsa == 0 {
                        continue;
                    }
                    let vals = self.vals.at(v);
                    let (wm_dist, wmsa_dist) = (wm.dist(vals), wmsa.dist(vals));
                    if ggca.at(x, y, z) {
                        let _ = writeln!(
                            io.out,
                            "         - wm_dist = {}, wmsa_dist = {}",
                            cf("%2.0f", wm_dist),
                            cf("%2.0f", wmsa_dist)
                        );
                    }
                    let own = if label == caudate_l {
                        &mean_caudate
                    } else if label == wm_l {
                        &wm.means
                    } else {
                        &un.means
                    };
                    if wmsa.nearer_in_all(own, vals) || (label == wm_l && wmsa_dist * 3.0 < wm_dist)
                    {
                        labs.set(v, wmsa_l);
                        mark(&mut beside, v);
                    }
                }
            }
        }
        Ok(())
    }
}
