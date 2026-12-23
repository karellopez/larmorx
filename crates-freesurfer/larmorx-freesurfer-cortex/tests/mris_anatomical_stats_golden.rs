// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_anatomical_stats`' golden cases on every platform (`mris_anatomical_stats_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mris_anatomical_stats.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mris_anatomical_stats_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mris_anatomical_stats.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "63ce337c0e2320e078f943085fe2585df7ce694dbd7b05cd8d88e5eb944d292e";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "3e90958c94625f5c9e1e0cad4858d0b4bd8dab2529f9175743a9f70b087b9566";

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
