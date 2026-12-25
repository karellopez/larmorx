// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_segreg` on every platform (`mri_segreg_golden/common.rs`): the SHA-256 of every
//! case's status, streams and files, against the value FreeSurfer 8.2.0's program gives on the same inputs
//! (`validation/probes/fs-blackbox-golden/golden.py`, Linux x64) with `reproduce`, and against the port's own
//! Linux x64 value with the default, on three threads; the calls with random numbers with the default alone.

#[path = "mri_segreg_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

const OFFICIAL_SHA256: &str = "8ee0e0305e9e8da43f663d32613cccdf017b63302e2934ae26d5a87f910e6858";
const FIX_SHA256: &str = "981bb85d60edb1a826adb9e2561d6367c8339d9c946785014aecb3ca6948607c";
const SEEDED_SHA256: &str = "7415c282273c97a597dbc1de6e15f5d8f9af8435b488e6792034b207cf401086";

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

#[test]
fn seeded_random_numbers_are_the_recorded_ones() {
    assert_eq!(
        common::seeded().digest(UpstreamDefects::Fix, 2),
        SEEDED_SHA256
    );
}
