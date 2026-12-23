// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `dicomread`' golden cases on every platform
//! (`dicomread_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/dicomread.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "dicomread_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `dicomread.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "6790ea3831372e7f184a9e5c99b390a0bb2f7fa62dd835ff2315416fc7868a80";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "92feac5953c7420b538b96b16a7170e5380bdb72270b324a918744ab5c5ddec7";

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
