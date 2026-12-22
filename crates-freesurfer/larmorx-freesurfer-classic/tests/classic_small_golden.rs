// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `talairach_afd`, `mri_matrix_multiply`, `avi2talxfm`,
//! `extract_talairach_avi_QA.awk` and `fs_temp_dir` on every platform
//! (`classic_small_golden/common.rs`): the SHA-256 of every case's status, streams and files,
//! against the value FreeSurfer 8.2.0's programs give on the same inputs
//! (`validation/probes/fs-classic-small/check.py --golden`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default.

#[path = "classic_small_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

const OFFICIAL_SHA256: &str = "779901b9c970030536b96a6fefdf0f965dfbb2616dbabd42e1d69dbca3262c4a";
const FIX_SHA256: &str = "b94928e745be39b86e5338f630931ae999a9a1bc31d3bcb42e36d78a068822fa";

fn digest(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let h = Sha256::digest(common::cases_text(dir.path(), mode).as_bytes());
    h.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_answers() {
    assert_eq!(digest(UpstreamDefects::Reproduce), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_answers() {
    assert_eq!(digest(UpstreamDefects::Fix), FIX_SHA256);
}
