// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_label2annot`' golden cases on every platform (`mris_label2annot_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/mris_label2annot.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "mris_label2annot_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `mris_label2annot.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "a87e68cdc7a7d76bf0e9b2cabe547f30e6c2139f5318202993d07dcd6edb04b7";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "046f987c5b3f818466ea821bf5681c847cca383d3752ccca4e50e874039535a3";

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
