// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_expand` on every platform (`mris_expand_golden/common.rs`): the SHA-256 of every
//! case's status, streams and files, against the value FreeSurfer 8.2.0's program gives on the same inputs
//! (`validation/probes/fs-blackbox-golden/golden.py`, Linux x64) with `reproduce`, and against the port's own
//! Linux x64 value with the default, on three threads.

#[path = "mris_expand_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

const OFFICIAL_SHA256: &str = "46b145923863db611dbb4ca04fe6bb659d05c9552cdc82e7953897ee89813502";
const FIX_SHA256: &str = "f6180fc01de8f188acb23086f3a214a90b999774175b0485e82b67acd59b3daf";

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
