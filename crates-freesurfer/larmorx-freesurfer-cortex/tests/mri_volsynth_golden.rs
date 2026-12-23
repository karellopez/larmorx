// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_volsynth`' golden cases on every platform
//! (`mri_volsynth_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mri_volsynth.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mri_volsynth_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mri_volsynth.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "b7bb4c518ec0e8a18d8562080bc63b3736b743c1504efbd48aae06198af24a0f";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "a1ddd3631a1292b9e455f62d3bf63fecd5bf35af4feda6f233047ffce57c38c8";

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(GOLDEN.reproduce_digest(), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(GOLDEN.fix_digest(), FIX_SHA256);
}

/// Prints both values (run on Linux x64 to record them: `-- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", GOLDEN.reproduce_digest());
    println!("fix {}", GOLDEN.fix_digest());
}
