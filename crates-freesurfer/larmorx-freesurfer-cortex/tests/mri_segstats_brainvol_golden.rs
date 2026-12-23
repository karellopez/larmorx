// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_segstats`' golden cases without the brain volume cache, on every platform
//! (`mri_segstats_brainvol_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mri_segstats.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mri_segstats_brainvol_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mri_segstats.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "d33250dcde85edf99ccb50735b61be3fa358bbc571b0f3bc010fbae7f1e6a4d4";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "c6a47bb034c1729883a757fb6eb27d02019bade69279edec0389447f561582ee";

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
