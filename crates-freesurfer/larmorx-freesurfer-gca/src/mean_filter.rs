// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `GCAmeanFilterConditionalDensities` (`utils/gca.cpp` 11336-11478 of FreeSurfer 8.2.0; queue
//! item 3.6-09, track A's relay 79, for `mri_ca_label -align` and `-a`): the classes' means
//! smoothed over the node grid.
//!
//! FreeSurfer goes through every node for every label up to the largest (its volume of means kept
//! from one label to the next); here only the nodes within one node of the label are visited, in
//! the same order and with the same sums. **FS-1424:** where a class's priors around it add up to
//! less than `FLT_EPSILON` FreeSurfer writes no mean for the node and then gives the class what
//! the volume of means holds there: the mean of the last label smoothed at the node (0 before
//! any), another structure's intensity. By default the class keeps its own mean.

use larmorx_core::defects::FS_1424;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_volume::cma::is_unknown;

use crate::gca::{Gca, gca_node_to_prior, get_prior};
use crate::gcalabel::fzero;

/// `GCAmeanFilterConditionalDensities(gca, navgs)`: `navgs` times, for each label but the unknown
/// ones, each class of the label given the mean of the label's classes in the 3 x 3 x 3 nodes
/// around it weighted by the label's prior there (`get_node_prior`), in `double`, kept as `float`.
pub fn gca_mean_filter_conditional_densities(g: &mut Globals, gca: &mut Gca, navgs: f32) {
    let (w, h, d) = (gca.node_width, gca.node_height, gca.node_depth);
    let ni = gca.ninputs.max(0) as usize;
    let nn = gca.nodes.len();
    let at = |x: i32, y: i32, z: i32| ((x * h + y) * d + z) as usize;
    // each label's nodes (the first class of the label at each), in the grid's order, with
    // get_node_prior's prior (the priors do not change)
    let mut of: Vec<Vec<(u32, u16, f32)>> = Vec::new();
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let i = at(x, y, z);
                let node = &gca.nodes[i];
                let nl = (node.nlabels.max(0) as usize)
                    .min(node.labels.len())
                    .min(node.gcs.len());
                for n in 0..nl {
                    let l = node.labels[n];
                    if node.labels[..n].contains(&l) || is_unknown(i32::from(l)) {
                        continue;
                    }
                    let p = gca_node_to_prior(g, gca, [x, y, z]);
                    let prior = match gca.prior(p[0], p[1], p[2]) {
                        Some(gcap) => get_prior(gcap, i32::from(l)),
                        None => crate::gca::VERY_UNLIKELY,
                    };
                    if of.len() <= usize::from(l) {
                        of.resize(usize::from(l) + 1, Vec::new());
                    }
                    of[usize::from(l)].push((i as u32, n as u16, prior));
                }
            }
        }
    }
    let mut means = vec![0f32; nn * ni];
    // the label's classes around the node being smoothed: the class's index and prior where the
    // stamp is the label's
    let mut stamp = vec![0u32; nn];
    let mut here = vec![(0u16, 0f32); nn];
    let (mut seen, mut wrote) = (vec![0u32; nn], vec![0u32; nn]);
    let mut round = 0u32;
    let mut sums = vec![0f64; ni];
    let mut kept = 0usize;
    let mut niter = 0i32;
    while (niter as f32) < navgs {
        niter += 1;
        for list in of.iter().filter(|l| !l.is_empty()) {
            round += 1;
            for &(i, n, p) in list {
                stamp[i as usize] = round;
                here[i as usize] = (n, p);
            }
            for &(i, _, _) in list {
                let i = i as usize as i32;
                let (cx, cy, cz) = (i / (h * d), i / d % h, i % d);
                for x in (cx - 1).max(0)..=(cx + 1).min(w - 1) {
                    for y in (cy - 1).max(0)..=(cy + 1).min(h - 1) {
                        for z in (cz - 1).max(0)..=(cz + 1).min(d - 1) {
                            let t = at(x, y, z);
                            if seen[t] == round {
                                continue;
                            }
                            seen[t] = round;
                            sums.fill(0.0);
                            let mut wt = 0.0f64;
                            for x1 in (x - 1).max(0)..=(x + 1).min(w - 1) {
                                for y1 in (y - 1).max(0)..=(y + 1).min(h - 1) {
                                    for z1 in (z - 1).max(0)..=(z + 1).min(d - 1) {
                                        let j = at(x1, y1, z1);
                                        if stamp[j] != round {
                                            continue;
                                        }
                                        let (n, prior) = here[j];
                                        if prior == 0.0 {
                                            continue;
                                        }
                                        let m = &gca.nodes[j].gcs[usize::from(n)].means;
                                        for (s, &m) in sums.iter_mut().zip(m.iter()) {
                                            *s = sse::add64(*s, f64::from(sse::mul(prior, m)));
                                        }
                                        wt = sse::add64(wt, f64::from(prior));
                                    }
                                }
                            }
                            if fzero(wt) {
                                // the label did not occur here
                                continue;
                            }
                            for (f, &s) in sums.iter().enumerate() {
                                means[t * ni + f] = sse::div64(s, wt) as f32;
                            }
                            wrote[t] = round;
                        }
                    }
                }
            }
            for &(i, n, _) in list {
                let i = i as usize;
                if wrote[i] != round {
                    kept += 1;
                    if !g.notices.reproduce() {
                        continue;
                    }
                }
                let gc = &mut gca.nodes[i].gcs[usize::from(n)];
                gc.means.copy_from_slice(&means[i * ni..(i + 1) * ni]);
            }
        }
    }
    if kept > 0 {
        g.notices.add(
            &FS_1424,
            format!("GCAmeanFilterConditionalDensities: {kept} class means whose priors add up to about 0 (FreeSurfer gives them another label's mean)"),
        );
    }
}
