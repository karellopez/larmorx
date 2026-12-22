// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology`'s greedy search on every platform: the program's default without `-ga`
//! (the greedy retessellation, then the long edges divided) on the inputs of
//! `mris_fix_topology_golden/common.rs` (a sphere with a handle), the SHA-256 of the exit status,
//! standard output (its times masked), standard error (larmorx's notices left out) and outputs'
//! digests, against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-fix-topology/prog.py --golden --greedy`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default.

#[path = "mris_fix_topology_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-22 by `prog.py --golden --greedy` from the official program on Linux x64 (the
/// port's `reproduce` gave the same, `--compare`).
const OFFICIAL_SHA256: &str = "064e85deadcf464b7131f01e67002f2287b3a637b2c6b5a8331c9a9cb7ffd20b";
/// The port's default on Linux x64 (a failed assertion ends with status 1, FS-03).
const FIX_SHA256: &str = "4602cfb0545c1eba439bdae33a0c89881e99d1c6a1600b61cb5c18f79b8d0f5c";

#[test]
fn reproduce_gives_the_official_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        common::digest_of(
            &common::greedy_cases(),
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
            &common::greedy_cases(),
            dir.path(),
            UpstreamDefects::Fix,
            None
        ),
        FIX_SHA256
    );
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test
/// mris_fix_topology_greedy_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    let dir = tempfile::tempdir().expect("a folder");
    let cases = common::greedy_cases();
    println!(
        "reproduce {}",
        common::digest_of(&cases, dir.path(), UpstreamDefects::Reproduce, None)
    );
    println!(
        "fix {}",
        common::digest_of(&cases, dir.path(), UpstreamDefects::Fix, None)
    );
}
