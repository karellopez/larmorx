// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The images `mri_ca_label` writes beside its labels (`utils/gca.cpp` of FreeSurfer 8.2.0; queue
//! item 3.6-10, track A's relay 80): `GCAcomputeLikelihoodImage` (20069-20093,
//! `-write_likelihood`), `GCAcomputeTopNProbabilities` (3390-3466, `-write_probs`) with
//! `gcaGibbsLogPosterior` (21289-21377), `GCAsampleToVolWMSAprob` (22547-22603, `-wmsa_probs`).
//!
//! Each voxel on its own: slices on the run's threads, a few at a time (no second whole image).

use larmorx_core::defects::{FS_1430, FS_2191};
use larmorx_freesurfer_core::diag::check_finite;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_volume::arith::mri_clone_by_space;
use larmorx_freesurfer_volume::cma::is_hypo;
use larmorx_freesurfer_volume::frames::mri_clone_different_type;

use crate::gca::{GIBBS_NEIGHBORS, GcaPrior, get_prior};
use crate::gcalabel::{BIG_AND_NEGATIVE, ERANGE, Io, Labeler, Labels, fzero};

/// A crash's status (SIGSEGV).
const SEGFAULT: i32 = 139;

impl Labeler<'_> {
    /// `f(self, io, voxel) -> value` of every voxel, a few slices at a time on the run's threads,
    /// each block handed to `store` in order.
    fn image<T: Send + Clone + Default>(
        &self,
        io: &mut Io,
        f: impl Fn(&Self, &mut Io, usize) -> Result<T, Fatal> + Sync,
        mut store: impl FnMut(&mut Io, [i32; 3], &T) -> Result<(), Fatal>,
    ) -> Result<(), Fatal> {
        let e = self.ext();
        let plane = e.w as usize * e.h as usize;
        let block = io.g.threads.max(1) * 4;
        for z0 in (0..e.d as usize).step_by(block) {
            let n = block.min(e.d as usize - z0);
            let mut buf = vec![T::default(); n * plane];
            self.slabs(io, plane, &mut buf, |s, io, first, part| {
                for (k, dst) in part.iter_mut().enumerate() {
                    *dst = f(s, io, (z0 + first) * plane + k)?;
                }
                Ok(())
            })?;
            for (k, v) in buf.iter().enumerate() {
                store(io, e.xyz(z0 * plane + k), v)?;
            }
        }
        Ok(())
    }

    /// `GCAcomputeLikelihoodImage(gca, mri_inputs, mri_labeled, transform)`: a `float` volume of the
    /// inputs' frames; in the first, `-log10` of the density of each voxel's values in its node's
    /// class of its label (a density within 1e-15 of 0 taken as 1e-10; 0 where the node has no such
    /// class).
    pub fn likelihood_image(
        &self,
        io: &mut Io,
        mri_inputs: &Mri,
        labs: &Labels,
    ) -> Result<Mri, Fatal> {
        let mut dst = mri_clone_different_type(io.g, io.out, io.err, mri_inputs, MRI_FLOAT)?;
        self.image(
            io,
            |s, io, v| {
                let Some(gc) = s.source_class(v, labs.v[v]) else {
                    return Ok(None);
                };
                let mut p = s.density(io, gc, s.vals.at(v))?;
                if p.abs() < 1e-15 {
                    p = 1e-10;
                }
                Ok(Some(-s.libm.log10(p) as f32))
            },
            |io, [x, y, z], v| match v {
                Some(v) => mri_set_vox_val(io.g, io.err, &mut dst, x, y, z, 0, *v, 0).map(drop),
                None => Ok(()),
            },
        )?;
        Ok(dst)
    }

    /// `gcaGibbsLogPosterior(gca, mri_labels, vals, label, x, y, z, gcap, gcan, transform)` with
    /// voxel `v` itself labelled `label` (a face's neighbour outside the volume is the voxel):
    /// `10 * BIG_AND_NEGATIVE` when the node has no class of the label, else the log density plus the
    /// logs of the class's priors of the six neighbours' labels and of the label's prior.
    fn node_log_posterior(
        &self,
        io: &mut Io,
        labs: &Labels,
        v: usize,
        label: i32,
        gcap: &GcaPrior,
    ) -> Result<f64, Fatal> {
        let ni = self.map.node_index(v);
        let Some(c) = self.find_class(ni, label) else {
            return Ok(10.0 * BIG_AND_NEGATIVE);
        };
        let mut lp = self.log_density(io, &c, self.vals.at(v))?;
        if !lp.is_finite() {
            check_finite(
                io.g,
                io.err,
                "GCAvoxelGibbsLogPosterior: conditional log density",
                lp,
            );
        }
        let total = self.node(ni).map_or(0, |n| n.total_training);
        let mut nbr_prior = 0.0f64;
        let mut nbrs = self.neighbours(&labs.v, v);
        let e = self.ext();
        let [x, y, z] = e.xyz(v);
        let faces = [
            x + 1 == e.w,
            x == 0,
            y + 1 == e.h,
            y == 0,
            z + 1 == e.d,
            z == 0,
        ];
        for (n, face) in nbrs.iter_mut().zip(faces) {
            if face {
                *n = label;
            }
        }
        match &c.gc.nbrs {
            None => {
                io.g.notices.add(
                    &FS_1430,
                    "GCAcomputeTopNProbabilities: an atlas without neighbour statistics: each neighbour taken as never seen",
                );
                if io.g.notices.reproduce() {
                    return Err(Fatal::Exit(SEGFAULT));
                }
                for _ in 0..GIBBS_NEIGHBORS {
                    nbr_prior = sse::add64(nbr_prior, f64::from(self.unseen(io, total)));
                }
            }
            Some(b) => {
                for (i, nbr) in nbrs.into_iter().enumerate() {
                    let (ls, ps) = b.of(i);
                    match ls.iter().position(|&l| i32::from(l) == nbr) {
                        Some(j) => {
                            let l = if fzero(f64::from(ps[j])) {
                                self.unseen(io, total)
                            } else {
                                self.libm.logf(ps[j])
                            };
                            nbr_prior = sse::add64(nbr_prior, f64::from(l));
                            if !nbr_prior.is_finite() {
                                check_finite(
                                    io.g,
                                    io.err,
                                    "gcaGibbsLogPosterior: label_priors",
                                    nbr_prior,
                                );
                            }
                        }
                        None => {
                            nbr_prior = sse::add64(nbr_prior, f64::from(self.unseen(io, total)));
                        }
                    }
                }
            }
        }
        let prior = self.libm.logf(get_prior(gcap, label));
        lp = sse::add64(lp, sse::add64(nbr_prior, f64::from(prior)));
        if !lp.is_finite() {
            check_finite(io.g, io.err, "GCAvoxelGibbsLogPosterior: final", lp);
        }
        Ok(lp)
    }

    /// `GCAcomputeTopNProbabilities(mri_inputs, gca, mri_labels, NULL, transform, N)`: a `float`
    /// volume of `2 N` frames: at each voxel with a prior the `N` most probable labels of its prior
    /// point among its neighbours as they are labelled ([`Self::node_log_posterior`], exponentiated),
    /// each label with its share of the labels' sum, in decreasing order (equal ones in the
    /// prior's order; a label without a class at the node: label -1, probability 0; places past the
    /// labels: -1 and 0). Where every probability underflows the shares are 0.
    pub fn top_n_probabilities<const N: usize>(
        &self,
        io: &mut Io,
        mri_inputs: &Mri,
        labs: &Labels,
    ) -> Result<Mri, Fatal> {
        let mut dst =
            mri_clone_by_space(io.g, io.out, io.err, mri_inputs, MRI_FLOAT, 2 * N as i32)?;
        self.image(
            io,
            |s, io, v| {
                let Some(gcap) = s.map.gcap(s.gca, v) else {
                    return Ok(None);
                };
                let nl = (gcap.nlabels.max(0) as usize)
                    .min(gcap.labels.len())
                    .min(gcap.priors.len());
                let ni = s.map.node_index(v);
                let mut probs: Vec<(i32, f32)> = Vec::with_capacity(nl);
                let mut total = 0.0f64;
                for &l in &gcap.labels[..nl] {
                    let l = i32::from(l);
                    if s.find_class(ni, l).is_none() {
                        probs.push((-1, 0.0));
                        continue;
                    }
                    let lp = s.node_log_posterior(io, labs, v, l, gcap)?;
                    let e = s.libm.exp(lp);
                    if lp.is_finite() && (e == 0.0 || e.is_infinite()) {
                        io.g.errno = ERANGE;
                    }
                    let p = e as f32;
                    probs.push((l, p));
                    total = sse::add64(total, f64::from(p));
                }
                if total > 0.0 {
                    for p in &mut probs {
                        // negative, for the sort in increasing order
                        p.1 = sse::div64(f64::from(p.1), -total) as f32;
                    }
                }
                // qsort (glibc's merge sort for these sizes: equal ones keep their order)
                probs.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                let mut top = [(-1.0f32, 0.0f32); N];
                for (t, p) in top.iter_mut().zip(&probs) {
                    *t = (p.0 as f32, -p.1);
                }
                Ok(Some(top))
            },
            |io, [x, y, z], v| {
                for (n, (l, p)) in v.iter().flatten().enumerate() {
                    let f = 2 * n as i32;
                    mri_set_vox_val(io.g, io.err, &mut dst, x, y, z, f, *l, 0)?;
                    mri_set_vox_val(io.g, io.err, &mut dst, x, y, z, f + 1, *p, 0)?;
                }
                Ok(())
            },
        )?;
        Ok(dst)
    }

    /// `GCAsampleToVolWMSAprob(mri, gca, transform, NULL)`: a one-frame `float` volume of each voxel's
    /// prior of the hypointensities: the sum over the labels its node has a class of (0 without one); FreeSurfer
    /// gives the last one's alone (FS-2191).
    pub fn wmsa_prior_image(&self, io: &mut Io, mri: &Mri) -> Result<Mri, Fatal> {
        let mut dst = mri_clone_by_space(io.g, io.out, io.err, mri, MRI_FLOAT, 1)?;
        self.image(
            io,
            |s, _, v| {
                let (Some(gcap), Some(node)) = (s.map.gcap(s.gca, v), s.node(s.map.node_index(v)))
                else {
                    return Ok((0.0f32, 0.0f32));
                };
                let nl = (node.nlabels.max(0) as usize).min(node.labels.len());
                let hypo = node.labels[..nl].iter().map(|&l| i32::from(l));
                let priors = hypo.filter(|&l| is_hypo(l)).map(|l| get_prior(gcap, l));
                let (last, sum) = priors.fold((0.0f32, 0.0f64), |(_, sum), p| {
                    (p, sse::add64(sum, f64::from(p)))
                });
                Ok((last, sum as f32))
            },
            |io, [x, y, z], &(last, sum)| {
                let mut v = last;
                if last != sum {
                    io.g.notices.add(
                        &FS_2191,
                        "a voxel whose node has several hypointensity classes (-wmsa_probs)",
                    );
                    if io.g.notices.fix() {
                        v = sum;
                    }
                }
                mri_set_vox_val(io.g, io.err, &mut dst, x, y, z, 0, v, 0).map(drop)
            },
        )?;
        Ok(dst)
    }
}
