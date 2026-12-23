// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_ca_label` on every platform (`mris_ca_label_golden/common.rs`): the
//! SHA-256 of every case's status, streams and files, against the value FreeSurfer 8.2.0's program
//! gives on the same inputs (`validation/probes/fs-ca-label/golden.py`, Linux x64) with
//! `reproduce`, and against the port's own Linux x64 value with the default, on three threads.

#[path = "mris_ca_label_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

const OFFICIAL_SHA256: &str = "c986ca5b7199e0383a887895747dbe36cf8060276b766c1854aacafa60c4f756";
const FIX_SHA256: &str = "11f90ffb553e4a41eb68243234e47e19cf5d2992ea1fa4d2ee2ddc0fd03f7ad1";

fn digest(mode: UpstreamDefects, threads: usize) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let h = Sha256::digest(common::cases_text(dir.path(), mode, threads).as_bytes());
    h.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_answers() {
    assert_eq!(digest(UpstreamDefects::Reproduce, 1), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_answers_on_threads() {
    assert_eq!(digest(UpstreamDefects::Fix, 3), FIX_SHA256);
}
