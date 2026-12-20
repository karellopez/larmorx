// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_euler_number`'s golden cases on every platform: the program on surfaces made with exact
//! arithmetic (`mris_euler_number_golden/common.rs`), the SHA-256 of each case's exit status,
//! standard output, standard error (larmorx's notices left out) and
//! outputs' digests, against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-euler-number/prog.py --golden`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default (the cases FreeSurfer cannot be
//! compared on, `fix_cases`, after them).

#[path = "mris_euler_number_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-20 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): 28 cases.
const OFFICIAL_SHA256: &str = "8a2d9c18e539cddd6762a172227f41723a9d7efc2a9225f7289d817a5d3a8aeb";
/// The port's default on Linux x64: the 28 cases (`fix_cases` holds none).
const FIX_SHA256: &str = "b8aac889ae1aefad23852145e32b6c672a23559e5ce1f787e179adf43f6d4d27";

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
/// mris_euler_number_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", reproduce_digest());
    println!("fix {}", fix_digest());
}
