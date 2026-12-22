// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The options about white matter hypointensities: `GCAremoveWMSA` (`-nowmsa`;
//! `mri_ca_label/mri_ca_label.cpp` 4495-4567 of FreeSurfer 8.2.0; queue item 3.6-08, track A's
//! relay 79).

use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::gcalabel::fzero;
use larmorx_freesurfer_volume::cma::is_hypo;

/// `GCAremoveWMSA(gca)`: at each prior point the first hypointensity label's prior made 1e-10 and
/// the priors divided by their sum; at each node the first hypointensity class's means made
/// -10,000.
pub fn gca_remove_wmsa(gca: &mut Gca) {
    for p in gca.priors.iter_mut() {
        let nl = (p.nlabels.max(0) as usize)
            .min(p.labels.len())
            .min(p.priors.len());
        let Some(n) = p.labels[..nl].iter().position(|&l| is_hypo(i32::from(l))) else {
            continue;
        };
        p.priors[n] = 1e-10;
        let mut total = 0.0f64;
        for &x in &p.priors[..nl] {
            total = sse::add64(total, f64::from(x));
        }
        if !fzero(total) {
            for x in p.priors[..nl].iter_mut() {
                *x = sse::div64(f64::from(*x), total) as f32;
            }
        }
    }
    let ninputs = gca.ninputs.max(0) as usize;
    for node in gca.nodes.iter_mut() {
        let nl = (node.nlabels.max(0) as usize)
            .min(node.labels.len())
            .min(node.gcs.len());
        if let Some(n) = node.labels[..nl]
            .iter()
            .position(|&l| is_hypo(i32::from(l)))
        {
            let m = &mut node.gcs[n].means;
            let k = ninputs.min(m.len());
            m[..k].fill(-1e4);
        }
    }
}
