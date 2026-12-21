// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology`'s golden cases on every platform: the program on the inputs of
//! `mris_fix_topology_golden/common.rs` (a sphere with a handle), the SHA-256 of each case's exit
//! status, standard output (its times masked), standard error (larmorx's notices left out) and
//! outputs' digests, against the value FreeSurfer 8.2.0's official program gives on the same
//! inputs (`validation/probes/fs-fix-topology/prog.py --golden`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default; the first case without `-threads 1` at
//! 1 and 4 threads (one answer; release builds).

#[path = "mris_fix_topology_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-21 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same, `--compare`: 3 cases).
const OFFICIAL_SHA256: &str = "8cabc48aa3771bb54b23f8291e0658e534f31b58d980cb3c4797a1ad141b0613";
/// The port's default on Linux x64 (the correctly rounded maths and FS-627's sum).
const FIX_SHA256: &str = "f754d0e3dba621be03cc31cc468b825757e1e0760fc3232c8009752fadb2ac7e";

#[test]
fn reproduce_gives_the_official_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        common::cases_digest(dir.path(), UpstreamDefects::Reproduce, None),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        common::cases_digest(dir.path(), UpstreamDefects::Fix, None),
        FIX_SHA256
    );
}

/// Release builds only (the gates' and the orchestrator's runs): two more full runs would take a
/// debug build past its few seconds per test file.
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn four_threads_give_the_one_thread_outputs() {
    let d1 = tempfile::tempdir().expect("a folder");
    let d4 = tempfile::tempdir().expect("a folder");
    assert_eq!(
        common::cases_digest(d4.path(), UpstreamDefects::Reproduce, Some(4)),
        common::cases_digest(d1.path(), UpstreamDefects::Reproduce, Some(1))
    );
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test
/// mris_fix_topology_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    let dir = tempfile::tempdir().expect("a folder");
    println!(
        "reproduce {}",
        common::cases_digest(dir.path(), UpstreamDefects::Reproduce, None)
    );
    println!(
        "fix {}",
        common::cases_digest(dir.path(), UpstreamDefects::Fix, None)
    );
}
