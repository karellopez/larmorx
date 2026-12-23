// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_brainvol_stats`' golden cases on every platform (`mri_brainvol_stats_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mri_brainvol_stats.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mri_brainvol_stats_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mri_brainvol_stats.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "dbf43ead18a336a3e425722f68dbc261c090944130d26da048272d98499dde35";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "341473981796ed9eb5ae9df402ad12000af3df75d5f681d866016acc2651c162";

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
