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

const OFFICIAL_SHA256: &str = "b6e7141295e2e8d1c1061da093678a0de72908031654df0441021e4c4288c853";
const FIX_SHA256: &str = "62c7b43ceecce353bed21705d61f64cfe4643d0d3abb28993557239d653dd5e2";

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
