// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `-relabel_unlikely`: `GCArelabelUnlikely` with `find_unlikely_voxels_in_region` and
//! `change_unlikely_voxels` (`mri_ca_label/mri_ca_label.cpp` 4997-5310 of FreeSurfer 8.2.0; queue
//! item 3.6-08, track A's relay 79).
//!
//! Each voxel in a random order (`MRIcomputeVoxelPermutation`, five rounds at most) whose label is
//! not both its atlas position's most likely label and the first labelling's: the voxels of its
//! window with a prior below the threshold (hypointensities and voxels already at their most
//! likely label left out) that carry its own label take their most likely label at once, and keep
//! it when the window's mean Gibbs log posterior (`GCAwindowPosteriorLogProbability`) grows. A
//! voxel is visited again only when a change was kept within half a window of it in the round
//! before (`mri_unchanged`, eroded).
//!
//! FreeSurfer evaluates every voxel of both windows at each visit (243 to 1,458 posteriors); a
//! voxel's posterior depends on its own label and its six neighbours', so the port keeps each
//! one until one of those changes ([`Posteriors`]) and adds up the same numbers in the same order.

use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_gca::gcalabel::{Extent, Ggca, Io, Labeler, Labels, NBR_OFFSETS, Nearest};
use larmorx_freesurfer_gca::gibbs::{Place, erode_marks, voxel_permutation};
use larmorx_freesurfer_volume::cma::is_wmsa;

/// Each voxel's `GCAvoxelGibbsLogPosterior(.., 1)` at the labels as they are (a NaN: not taken yet,
/// or taken when a neighbour had another label).
pub struct Posteriors<'a> {
    p: Vec<f64>,
    near: Nearest<'a>,
}

impl<'a> Posteriors<'a> {
    pub fn new(ext: Extent) -> Posteriors<'a> {
        Posteriors {
            p: vec![f64::NAN; ext.n()],
            near: Nearest::default(),
        }
    }

    #[inline(always)]
    fn at(
        &mut self,
        io: &mut Io,
        lab: &Labeler<'a>,
        labs: &Labels,
        v: usize,
    ) -> Result<f64, Fatal> {
        let p = self.p[v];
        if !p.is_nan() {
            return Ok(p);
        }
        let p = lab.voxel_log_posterior(io, &mut self.near, labs, v, 1.0)?;
        self.p[v] = p;
        Ok(p)
    }

    /// The label of `v` changed: its posterior and its neighbours' are to be taken again.
    fn changed(&mut self, e: Extent, v: usize) {
        self.p[v] = f64::NAN;
        let [x, y, z] = e.xyz(v);
        for (dx, dy, dz) in NBR_OFFSETS {
            self.p[e.clamped(x + dx, y + dy, z + dz)] = f64::NAN;
        }
    }
}

/// `GCArelabelUnlikely(gca, mri_inputs, transform, mri, mri, mri_independent_posterior,
/// prior_thresh, whalf)` on `labs`; `independent`: the first labelling. Prints `<n> voxels changed
/// in iteration <i> of unlikely voxel relabeling` for each round, the last one a round without a
/// change (or the fifth).
#[allow(clippy::too_many_arguments)]
pub fn gca_relabel_unlikely<'a>(
    io: &mut Io,
    place: Place,
    lab: &Labeler<'a>,
    post: &mut Posteriors<'a>,
    labs: &mut Labels,
    independent: Option<&Labels>,
    prior_thresh: f64,
    whalf: i32,
    ggca: Ggca,
) -> Result<(), Fatal> {
    let _ = ggca;
    let e = labs.ext;
    let prior_label: Vec<i32> = (0..labs.v.len()).map(|v| lab.max_prior_label(v)).collect();
    // whether a voxel's label is one the window's search takes
    let unlikely = |labs: &Labels, v: usize| -> bool {
        let l = labs.v[v];
        l != prior_label[v] && !is_wmsa(l) && f64::from(lab.prior_of(v, l)) < prior_thresh
    };
    let mut flag: Vec<u8> = (0..labs.v.len())
        .map(|v| u8::from(unlikely(labs, v)))
        .collect();
    let mut unchanged = vec![0u8; e.n()];
    let mut order = Vec::new();
    // the window's voxels (a clamped one as often as it comes), and those to change
    let mut window: Vec<u32> = Vec::new();
    let mut change: Vec<u32> = Vec::new();
    for i in 0..5 {
        let mut nchanged = 0i32;
        voxel_permutation(io, place.env, e, &mut order)?;
        for &v in &order {
            let v = v as usize;
            if unchanged[v] == 1 {
                continue;
            }
            unchanged[v] = 1;
            let label = labs.v[v];
            if is_wmsa(label)
                || (label == prior_label[v] && independent.is_some_and(|p| p.v[v] == label))
            {
                continue;
            }
            let [x, y, z] = e.xyz(v);
            window.clear();
            let mut any = false;
            change.clear();
            for xk in -whalf..=whalf {
                for yk in -whalf..=whalf {
                    for zk in -whalf..=whalf {
                        let u = e.clamped(x + xk, y + yk, z + zk);
                        window.push(u as u32);
                        if flag[u] != 0 {
                            any = true;
                            if labs.v[u] == label {
                                change.push(u as u32);
                            }
                        }
                    }
                }
            }
            if !any {
                continue;
            }
            let mean = |io: &mut Io, post: &mut Posteriors<'a>, labs: &Labels| {
                let mut total = 0.0f64;
                for &u in &window {
                    total = sse::add64(total, post.at(io, lab, labs, u as usize)?);
                }
                Ok::<f64, Fatal>(sse::div64(total, window.len() as f64))
            };
            let before = mean(io, post, labs)?;
            for &u in &change {
                let u = u as usize;
                labs.set(u, prior_label[u]);
                post.changed(e, u);
            }
            let after = mean(io, post, labs)?;
            if after <= before {
                for &u in &change {
                    let u = u as usize;
                    labs.v[u] = label;
                    post.changed(e, u);
                }
            } else {
                for &u in &change {
                    flag[u as usize] = u8::from(unlikely(labs, u as usize));
                }
                unchanged[v] = 0;
                nchanged += change.len() as i32;
            }
        }
        let _ = writeln!(
            io.out,
            "{nchanged} voxels changed in iteration {i} of unlikely voxel relabeling"
        );
        if nchanged == 0 {
            break;
        }
        for _ in 0..whalf {
            erode_marks(&mut unchanged, e);
        }
    }
    Ok(())
}
