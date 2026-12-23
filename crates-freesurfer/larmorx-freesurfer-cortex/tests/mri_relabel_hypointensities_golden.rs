// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_relabel_hypointensities`' golden cases on every platform (`mri_relabel_hypointensities_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mri_relabel_hypointensities.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mri_relabel_hypointensities_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mri_relabel_hypointensities.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "3f45fdb0c9254f582e36ff2b1c408e9f4cf92af326fffa2257da9e3b87eb4639";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "fbd8d98ac642f2af179bd0a2fb998e67ca3fa995ce411816ff5283c32fc18f44";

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
