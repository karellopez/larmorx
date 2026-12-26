// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_convert`' golden cases on every platform (`mris_convert_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mris_convert.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mris_convert_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mris_convert.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "9a5fe0c8379778135a3e330fa7521b968c1a1f6976c1599cf8e424e03a85da7e";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "36e2dc6921ac6030bf50e0d111e72084e38296240947fa28fe73b7baadc49c6d";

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
