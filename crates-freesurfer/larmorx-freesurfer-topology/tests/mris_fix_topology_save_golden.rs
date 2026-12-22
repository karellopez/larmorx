// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology -save <folder> <defect>` and `-movie` on every platform: the files of
//! every patch the genetic and random searches save (`save_cases`) on the inputs of
//! `mris_fix_topology_golden/common.rs` (a sphere with a handle), the SHA-256 of the exit status,
//! standard output (its times masked), standard error (larmorx's notices left out) and outputs'
//! digests, against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-fix-topology/prog.py --golden --save`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default.

#[path = "mris_fix_topology_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-22 by `prog.py --golden --save` from the official program on Linux x64 (the
/// port's `reproduce` gave the same, `--compare`).
const OFFICIAL_SHA256: &str = "c30cc308d2295122095e342725aacdf75b8fbde1a3f6576912a68a371fc7cce7";
/// The cases the default is checked on: the failed writes (their messages as the default gives
/// them); on the others the default's files and streams are `reproduce`'s (the notices aside:
/// `save_cases.py`'s fix case), and each case is a whole search (a debug build's seconds).
const FIX_CASES: std::ops::Range<usize> = 1..2;
/// The port's default on Linux x64, on `FIX_CASES`.
const FIX_SHA256: &str = "3d7e1d10070bdd4a90f277c18211256a940db039a96416309f82d2ee9c1af802";

#[test]
fn reproduce_gives_the_official_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        common::digest_of(
            &common::save_cases(),
            dir.path(),
            UpstreamDefects::Reproduce,
            None
        ),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        common::digest_of(
            &common::save_cases()[FIX_CASES],
            dir.path(),
            UpstreamDefects::Fix,
            None
        ),
        FIX_SHA256
    );
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test
/// mris_fix_topology_save_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    let dir = tempfile::tempdir().expect("a folder");
    let cases = common::save_cases();
    println!(
        "reproduce {}",
        common::digest_of(&cases, dir.path(), UpstreamDefects::Reproduce, None)
    );
    println!(
        "fix {}",
        common::digest_of(&cases[FIX_CASES], dir.path(), UpstreamDefects::Fix, None)
    );
}
