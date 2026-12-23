// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_cor2label`' golden cases on every platform (`mri_cor2label_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mri_cor2label.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mri_cor2label_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mri_cor2label.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "fd2daa2ee900a9032039fc0a729f66eec60f5243ce01592c5cd1260d151c9fb6";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "6213bbd60d0ad3ea817dd2c97c5f1f212a5886650f249b13c29eebd65123d0f5";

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
