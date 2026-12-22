// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature_stats`' golden cases on every platform (`mris_curvature_stats_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mris_curvature_stats.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mris_curvature_stats_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mris_curvature_stats.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "de57060cbb923946791f7772bd879fa23d1a48d02f82b084a1ada183f6c13d29";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "336f609e768f9512122579b015028de6bce573c2ba4aab3eb5c771ea76f1936f";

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
