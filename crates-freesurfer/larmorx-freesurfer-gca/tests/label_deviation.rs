// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A label's variance over an atlas of several inputs (`GCAlabelVar`, for `mri_ca_label -bigventricles`
//! and `mri_ca_register -bigventricles`): by default the first input's own, with `reproduce` FreeSurfer's
//! sum of its covariances' row (FS-2198). The whole program beside FreeSurfer's:
//! `validation/probes/fs-calabel/program.py --only bigventricles-two`.

#[path = "careg/probe.rs"]
mod probe;

use larmorx_core::defects::{FS_2198, UpstreamDefects};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_gca::histoscale::{gca_label_mean, gca_label_var};
use larmorx_freesurfer_gca::read::gca_read;

#[test]
fn the_first_inputs_variance_is_its_own() {
    let dir = tempfile::tempdir().expect("a folder");
    probe::renorm2_inputs(dir.path());
    let ventricle = 4;
    let of = |mode, reversed: bool| {
        let mut g = Globals::new(mode);
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let mut gca = gca_read(&mut g, &mut o, &mut e, Some(dir.path()), "renorm2.gca")
            .expect("no failure")
            .expect("the atlas");
        if reversed {
            // the inputs vary against each other, more than either alone
            for gc in gca.nodes.iter_mut().flat_map(|n| &mut n.gcs) {
                gc.covars[1] = -30.0;
            }
        }
        assert_eq!(gca_label_mean(&mut g, &gca, ventricle).len(), 2);
        let v = gca_label_var(&mut g, &gca, ventricle);
        assert!(g.notices.contains(&FS_2198));
        v
    };
    let (own, sum) = (
        of(UpstreamDefects::Fix, false),
        of(UpstreamDefects::Reproduce, false),
    );
    // the made atlas: variances 20 to 24 and three more for the second input, covariances 1 to 3
    assert!((20.0..=24.0).contains(&own[0]) && (23.0..=27.0).contains(&own[1]));
    assert!((1.0..=3.0).contains(&(sum[0] - own[0])), "{own:?} {sum:?}");
    // the last row of a covariance has no other entry
    assert_eq!(sum[1], own[1]);
    assert_eq!(of(UpstreamDefects::Fix, true), own);
    assert!(of(UpstreamDefects::Reproduce, true)[0] < 0.0);
}
