// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mni152reg` on every platform (`mni152reg_golden/common.rs`): the SHA-256 of every case's status,
//! streams and files, against the value FreeSurfer 8.2.0's script gives on the same inputs
//! (`validation/probes/fs-blackbox-golden/golden.py`, Linux x64) with `reproduce`, and against the port's own Linux x64 value
//! with the default.

#[path = "mni152reg_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

const OFFICIAL_SHA256: &str = "40abeef9093c3bc519ecc0126f08c4cb43cdfabf86e17e38bda83321960769e1";
const FIX_SHA256: &str = "d45e6db105051f2701b5e20da9c5ee31ead85548d8d9d8b86d9713400324fe54";

#[test]
fn reproduce_gives_the_official_answers() {
    assert_eq!(
        common::golden().digest(UpstreamDefects::Reproduce, 1),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_answers_on_threads() {
    assert_eq!(common::golden().digest(UpstreamDefects::Fix, 3), FIX_SHA256);
}
