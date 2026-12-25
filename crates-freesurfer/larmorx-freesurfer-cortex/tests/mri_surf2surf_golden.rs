// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_surf2surf` on every platform (`mri_surf2surf_golden/common.rs`): the SHA-256 of
//! every case's status, streams and files, against the value FreeSurfer 8.2.0's program gives on the
//! same inputs (`validation/probes/fs-blackbox-golden/golden.py`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default, on three threads.

#[path = "mri_surf2surf_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

const OFFICIAL_SHA256: &str = "feeeca6a6623eabac19173d6020e9c4938fda50a0d47157fabfe8da974e39cbb";
const FIX_SHA256: &str = "40e51fd8df39f9b11bc31fcb609215b57f18e0db8dd7142c2920a3bf9bf5ee74";

#[test]
fn reproduce_gives_the_official_answers() {
    assert_eq!(
        common::GOLDEN.digest(UpstreamDefects::Reproduce, 1),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_answers_on_threads() {
    assert_eq!(common::GOLDEN.digest(UpstreamDefects::Fix, 3), FIX_SHA256);
}

/// Without `FREESURFER_HOME` (FS-2023) every call gives the same: none here reads an icosahedron.
#[test]
fn without_an_installation_the_program_gives_the_same() {
    let (same, needed) = common::GOLDEN.without_installation();
    println!("{same} the same, {needed} need a file of FreeSurfer's");
    assert!(same > 0 && needed == 0, "{same}, {needed}");
}
