// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_jacobian`'s golden cases on every platform: the program on surfaces
//! made with exact arithmetic (`mris_jacobian_golden/common.rs`), the SHA-256 of each
//! case's exit status, standard output, standard error
//! (larmorx's notices left out) and outputs' digests, against the value FreeSurfer 8.2.0's
//! official program gives on the same inputs (`validation/probes/fs-jacobian/prog.py
//! --golden`, Linux x64) with `reproduce`, and against the port's own Linux x64 value with the
//! default (the cases FreeSurfer cannot be compared on, `fix_cases`, after them).

#[path = "mris_jacobian_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-22 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): 21 cases.
const OFFICIAL_SHA256: &str = "3f97e5731a92916cb46deb29cce3281b4b7ce6bcfd4f707738ef011dacfff513";
/// The port's default on Linux x64: the 21 cases and the one of `fix_cases`.
const FIX_SHA256: &str = "9959c8d0ac92d638e3da1fee21efd0bc9717499999314139c7dff47e68755010";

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
/// mris_jacobian_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", reproduce_digest());
    println!("fix {}", fix_digest());
}
