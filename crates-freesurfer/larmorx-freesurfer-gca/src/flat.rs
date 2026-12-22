// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A one-input atlas laid out for `GCAvoxelGibbsLogPosterior`'s lookups (larmorx's own layout of
//! what fs.gca holds; track A's relay 79, for `mri_ca_label`'s speed): the nodes' class labels, the
//! classes' neighbour lists and the logs of their priors, the priors' logs, each one array after
//! the other in place of FreeSurfer's million small ones. The values are those
//! [`crate::gcalabel::Labeler::voxel_log_posterior`] takes: `logf` of `getPrior`'s value, of a
//! neighbour's prior (`log(0.1 / total_training)` for one within `FLT_EPSILON` of 0) and of a
//! neighbour never seen.
//!
//! What depends on the means and covariances (they change during the program) is not here.

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::sse;

use crate::gca::{GIBBS_NEIGHBORS, Gca, VERY_UNLIKELY, get_prior};
use crate::gcalabel::fzero;

/// The start of a class without neighbour lists in [`Flat::nbr_first`].
const NO_LISTS: u32 = u32::MAX;

/// See the module.
pub struct Flat {
    /// Each node's first class (one more entry than nodes).
    first: Vec<u32>,
    labels: Vec<u16>,
    /// Each class's six lists in `nbr_labels` and `nbr_logs`: list `i` is `[i]..[i + 1]`.
    nbr_first: Vec<[u32; GIBBS_NEIGHBORS + 1]>,
    nbr_labels: Vec<u16>,
    nbr_logs: Vec<f32>,
    /// Each node's `log(0.1f / (float)total_training)`.
    unseen: Vec<f32>,
    /// Each prior point's first label (one more entry than points).
    prior_first: Vec<u32>,
    prior_labels: Vec<u16>,
    /// `log(getPrior(gcap, label))` of a point's labels, and of a label it has not.
    prior_logs: Vec<f32>,
    prior_unseen: Vec<f32>,
}

impl Flat {
    /// `None` for an atlas of several inputs, one whose lists are not as long as their counts say,
    /// or one past the indices' room.
    pub fn new(gca: &Gca, libm: &Libm) -> Option<Flat> {
        if gca.ninputs != 1 {
            return None;
        }
        let mut f = Flat {
            first: Vec::with_capacity(gca.nodes.len() + 1),
            labels: Vec::new(),
            nbr_first: Vec::new(),
            nbr_labels: Vec::new(),
            nbr_logs: Vec::new(),
            unseen: Vec::with_capacity(gca.nodes.len()),
            prior_first: Vec::with_capacity(gca.priors.len() + 1),
            prior_labels: Vec::new(),
            prior_logs: Vec::new(),
            prior_unseen: Vec::with_capacity(gca.priors.len()),
        };
        f.first.push(0);
        for n in &gca.nodes {
            if n.nlabels != n.labels.len() as i32 || n.labels.len() != n.gcs.len() {
                return None;
            }
            let unseen = libm.logf(sse::div(0.1, n.total_training as f32));
            f.unseen.push(unseen);
            for (&l, gc) in n.labels.iter().zip(n.gcs.iter()) {
                f.labels.push(l);
                let Some(b) = &gc.nbrs else {
                    f.nbr_first.push([NO_LISTS; GIBBS_NEIGHBORS + 1]);
                    continue;
                };
                let mut at = [f.nbr_labels.len() as u32; GIBBS_NEIGHBORS + 1];
                for i in 0..GIBBS_NEIGHBORS {
                    let (ls, ps) = b.of(i);
                    if ls.len() != ps.len() || ls.len() != b.nlabels[i].max(0) as usize {
                        return None;
                    }
                    f.nbr_labels.extend_from_slice(ls);
                    f.nbr_logs.extend(ps.iter().map(|&p| {
                        if fzero(f64::from(p)) {
                            unseen
                        } else {
                            libm.logf(p)
                        }
                    }));
                    at[i + 1] = u32::try_from(f.nbr_labels.len()).ok()?;
                }
                f.nbr_first.push(at);
            }
            f.first.push(u32::try_from(f.labels.len()).ok()?);
        }
        f.prior_first.push(0);
        for p in &gca.priors {
            if i32::from(p.nlabels) != p.labels.len() as i32 || p.labels.len() != p.priors.len() {
                return None;
            }
            for &l in p.labels.iter() {
                f.prior_labels.push(l);
                f.prior_logs.push(libm.logf(get_prior(p, i32::from(l))));
            }
            f.prior_unseen.push(libm.logf(if p.total_training > 0 {
                sse::div(0.1, p.total_training as f32)
            } else {
                VERY_UNLIKELY
            }));
            f.prior_first
                .push(u32::try_from(f.prior_labels.len()).ok()?);
        }
        Some(f)
    }

    /// The labels of prior point `p`.
    #[inline(always)]
    pub fn labels_at(&self, p: usize) -> &[u16] {
        &self.prior_labels[self.prior_first[p] as usize..self.prior_first[p + 1] as usize]
    }

    /// `log(getPrior(..))` of `label` at prior point `p`.
    #[inline(always)]
    pub fn prior_log(&self, p: usize, label: i32) -> f32 {
        let o = self.prior_first[p] as usize;
        match self
            .labels_at(p)
            .iter()
            .position(|&l| i32::from(l) == label)
        {
            Some(n) => self.prior_logs[o + n],
            None => self.prior_unseen[p],
        }
    }

    /// The class of `label` at a node (its index in the atlas's classes, node after node).
    #[inline(always)]
    pub fn class(&self, node: usize, label: i32) -> Option<usize> {
        let (a, b) = (self.first[node] as usize, self.first[node + 1] as usize);
        self.labels[a..b]
            .iter()
            .position(|&l| i32::from(l) == label)
            .map(|n| a + n)
    }

    /// The first class of a node.
    pub fn first(&self, node: usize) -> usize {
        self.first[node] as usize
    }

    /// The sum of the logs of class `c`'s priors of the six neighbours' labels, in order; the
    /// labels it has not seen there take the voxel's node's.
    #[inline(always)]
    pub fn neighbours_log(&self, c: usize, node: usize, nbrs: &[i32; GIBBS_NEIGHBORS]) -> f64 {
        let at = &self.nbr_first[c];
        let unseen = f64::from(self.unseen[node]);
        if at[0] == NO_LISTS {
            return unseen;
        }
        let mut sum = 0.0f64;
        for (i, &l) in nbrs.iter().enumerate() {
            let (a, b) = (at[i] as usize, at[i + 1] as usize);
            sum += match self.nbr_labels[a..b]
                .iter()
                .position(|&x| i32::from(x) == l)
            {
                Some(j) => f64::from(self.nbr_logs[a + j]),
                None => unseen,
            };
        }
        sum
    }
}
