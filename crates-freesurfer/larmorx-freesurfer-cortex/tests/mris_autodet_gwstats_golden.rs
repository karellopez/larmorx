// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_autodet_gwstats`' golden cases on every platform: the program on volumes and surfaces
//! made with exact arithmetic (`mris_autodet_gwstats_golden/common.rs`), the SHA-256 of each
//! case's exit status, standard output (the working folder and `VmPeak` masked), standard error
//! (larmorx's notices left out) and outputs' digests, against the value FreeSurfer 8.2.0's
//! official program gives on the same inputs (`validation/probes/fs-autodet-gwstats/prog.py
//! --golden`, Linux x64) with `reproduce`, and against the port's own Linux x64 value with the
//! default (the cases FreeSurfer cannot be compared on, `fix_cases`, after them).

#[path = "mris_autodet_gwstats_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-22 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): 40 cases.
const OFFICIAL_SHA256: &str = "e714151f5788382e505dc59f719589b31cf6d18f9476b4d43ac8b706a605c09b";
/// The port's default on Linux x64: the 40 cases and the one of `fix_cases`.
const FIX_SHA256: &str = "6f2b9b0474745eaae9ec21a3829fcd0522610df59495452f2015759726715c27";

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
/// mris_autodet_gwstats_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", reproduce_digest());
    println!("fix {}", fix_digest());
}
