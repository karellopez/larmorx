// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `rca_surfreg`' golden cases on every platform
//! (`rca_surfreg_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/rca_surfreg.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "rca_surfreg_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `rca_surfreg.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "0a69f4f664d3cbf4613d24da161812709c5dd88f9f89c27584b5ccb37b252cad";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "7dcb9e3dd2cc5ec6703b9097897f41df3180a6f87a49daa2e1a68b36a75fc7e9";

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(GOLDEN.reproduce_digest(), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(GOLDEN.fix_digest(), FIX_SHA256);
}

/// Without `FREESURFER_HOME` (FS-2023) the calls with an atlas of their own give the same; the others name
/// the file they need.
#[test]
fn without_an_installation_the_script_asks_for_the_atlas_alone() {
    let (same, needed) = GOLDEN.without_installation("rca-surfreg");
    println!("{same} the same, {needed} need a file of FreeSurfer's");
    assert!(same > 0 && needed > 0, "{same}, {needed}");
}

/// Prints both values (run on Linux x64 to record them: `-- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", GOLDEN.reproduce_digest());
    println!("fix {}", GOLDEN.fix_digest());
}
