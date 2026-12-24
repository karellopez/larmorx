// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_concatenate_lta`, `mri_map_cpdat`, `mri_fuse_segmentations`,
//! `mri_compile_edits` and `mri_diff` (rule 10): one per path that ends well, on volumes of at most
//! 7 x 6 x 5 voxels made by the test itself; the same outputs on every platform, with `reproduce`
//! FreeSurfer 8.2.0's own (`validation/probes/fs-longitudinal/check.py --golden`, Linux x64,
//! 2026-12-23) and by default the same.

#[path = "fs_longitudinal/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

const SHA256: &str = "491a43476dfe1fc9babee75e44cb7fe7ddb6a84faeaf48ca3e2575852b3e7ff2";

#[test]
fn every_program_gives_freesurfers_outputs_in_both_modes() {
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        let mut h = Sha256::new();
        for line in cases::golden_cases() {
            h.update(cases::run_line(&line, mode).0.as_bytes());
            h.update(b"\n");
        }
        let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, SHA256, "{mode:?}");
    }
}
