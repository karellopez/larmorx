// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_volmask` on every platform (`mris_volmask_golden/common.rs`): the SHA-256 of
//! every case's status, streams and files, against the value FreeSurfer 8.2.0's program gives on the
//! same inputs (`validation/probes/fs-blackbox-golden/golden.py`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default, on three threads.

#[path = "mris_volmask_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

const OFFICIAL_SHA256: &str = "e95e71a87dd7d46217b57d5c5e4d90aec160dbe27bd4799b0d3bdb24ecee726d";
const FIX_SHA256: &str = "fec704c7fc9690ac74b6414c576e5160d3da2d110f9eae9ca6970bc1297eff65";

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
