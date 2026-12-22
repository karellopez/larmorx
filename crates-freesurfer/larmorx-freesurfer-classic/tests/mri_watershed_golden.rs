// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_watershed`'s golden cases on every platform (`mri_watershed_golden/common.rs`: a head of
//! 88^3 voxels, its atlas, a small sphere and a small template): the SHA-256 of each case's exit
//! status, streams (larmorx's notices left out) and outputs' digests, against the value
//! FreeSurfer 8.2.0's code gives on the same inputs (`validation/probes/fs-watershed/golden.py`:
//! the harness `ws_unit`, Linux x64) with `reproduce`, and against the port's own Linux x64 value
//! with the default; the same at any thread count.

#[path = "mri_watershed_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

const OFFICIAL_SHA256: &str = "f37f6ff7dc7697f4e602acac1a20a3e99bdab8f362107380385a564f72c9f121";
const FIX_SHA256: &str = "b91583a707a05d06e87e7835e698ced8b02f706967a436e1860b6b74e0e500ce";

fn cases_digest(mode: UpstreamDefects, threads: usize) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let text = common::cases_text(dir.path(), mode, threads);
    let h = Sha256::digest(text.as_bytes());
    h.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Reproduce, 1), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs_on_threads() {
    assert_eq!(cases_digest(UpstreamDefects::Fix, 3), FIX_SHA256);
}
