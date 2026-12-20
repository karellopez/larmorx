// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remove_intersection`'s golden cases on every platform: the program on surfaces made with
//! exact arithmetic (`mris_remove_intersection_golden/common.rs`), the SHA-256 of each case's exit
//! status, standard output, standard error (larmorx's notices and the removal's time left out) and
//! outputs' digests, against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-remove-intersection/prog.py --golden`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default (the cases FreeSurfer cannot be
//! compared on, `fix_cases`, after them).

#[path = "mris_remove_intersection_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-20 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): 38 cases.
const OFFICIAL_SHA256: &str = "b127ca642e3b140a65f0ec95b9ee858d9a98bf32c77e553343d1d7aa3a96a520";
/// The port's default on Linux x64: the 38 cases, then the 5 of `fix_cases`.
const FIX_SHA256: &str = "0b0be889f818ebc32170e3123f1b854083cf18b91843a02b98da274b855bb99d";

fn reproduce_digest() -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::cases_digest(dir.path(), &common::cases(), UpstreamDefects::Reproduce)
}

fn fix_digest() -> String {
    let dir = tempfile::tempdir().expect("a folder");
    let mut cases = common::cases();
    cases.extend(common::fix_cases());
    common::cases_digest(dir.path(), &cases, UpstreamDefects::Fix)
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(reproduce_digest(), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(fix_digest(), FIX_SHA256);
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test
/// mris_remove_intersection_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", reproduce_digest());
    println!("fix {}", fix_digest());
}
