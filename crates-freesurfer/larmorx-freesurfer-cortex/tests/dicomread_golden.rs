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
const OFFICIAL_SHA256: &str = "e3f53426bb4be158e6a9cb4915aa02fc8f0b33234192736b2940778cf7cff589";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "4d41dded41511eac7fa5421f3070483f6bc95d6ed634c5912631a4abb5d25756";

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
