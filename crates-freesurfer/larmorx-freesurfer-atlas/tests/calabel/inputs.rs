// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The synthetic atlases of `mri_ca_label`'s probe and tests (track A's relay 79): fs.gca's
//! (`tests/careg/probe.rs`) with neighbour statistics.

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_gca::gca::{GCA_NO_MRF, GIBBS_NEIGHBORS, Nbrs};
use larmorx_freesurfer_gca::gca_write::gca_write;
use larmorx_freesurfer_gca::read::gca_read;

/// `calabel_probe statistics <in.gca> <out.gca>`: the atlas with neighbour statistics (the
/// synthetic atlases of fs-careg have none): beside class `n` of a node, neighbour `i` has the
/// node's labels but one (left out when `n + i` is a multiple of 5), the class's own seen
/// (4 + i) / 8 of the time and the others the rest in equal parts. Plain arithmetic: the same file on
/// every platform.
pub fn add_statistics(dir: Option<&Path>, from: &str, to: &str) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let Ok(Some(mut gca)) = gca_read(&mut g, &mut out, &mut err, dir, from) else {
        panic!("no atlas {from}");
    };
    gca.flags &= !GCA_NO_MRF;
    for node in gca.nodes.iter_mut() {
        let labels = node.labels.to_vec();
        for (n, gc) in node.gcs.iter_mut().enumerate() {
            let mut b = Nbrs {
                nlabels: [0; GIBBS_NEIGHBORS],
                labels: Box::new([]),
                label_priors: Box::new([]),
            };
            let (mut ls, mut ps) = (Vec::new(), Vec::new());
            for i in 0..GIBBS_NEIGHBORS {
                let keep: Vec<u16> = labels
                    .iter()
                    .enumerate()
                    .filter(|&(k, _)| k == n || (n + i) % 5 != 0 || k != (n + 1) % labels.len())
                    .map(|(_, &l)| l)
                    .collect();
                let own = (4 + i) as f32 / 8.0;
                let rest = (1.0 - own) / (keep.len().max(2) - 1) as f32;
                b.nlabels[i] = keep.len() as i16;
                for l in keep {
                    ps.push(if l == labels[n] { own } else { rest });
                    ls.push(l);
                }
            }
            b.labels = ls.into();
            b.label_priors = ps.into();
            gc.nbrs = Some(Box::new(b));
        }
    }
    gca_write(&mut g, &mut out, &mut err, dir, &gca, to);
}
