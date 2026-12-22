// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology -save <folder> <defect>`, `-movie` and `-mappings` on every platform: the
//! files of every patch the genetic and random searches save, and the search `-mappings` makes
//! before it ends (FS-1579) (`save_cases`), on the inputs of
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
const OFFICIAL_SHA256: &str = "3a9075e89a2a6789ede884f38f27e3d357359167ec78f2324fc08b5a39c9c0bf";
/// The case the default is checked on: `-mappings`' error (before the search); on the other the
/// default's files and streams are `reproduce`'s (the notices aside: `save_cases.py`'s fix cases).
const FIX_CASES: [usize; 1] = [1];
/// The port's default on Linux x64, on `FIX_CASES`.
const FIX_SHA256: &str = "4f7037d192b195af4982792029c4f3ac8345c1360bd8481a0f4678063480ddb9";

fn fix_cases() -> Vec<common::Case> {
    let cases = common::save_cases();
    FIX_CASES.iter().map(|&k| cases[k].clone()).collect()
}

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
        common::digest_of(&fix_cases(), dir.path(), UpstreamDefects::Fix, None),
        FIX_SHA256
    );
}

/// The snapshot's SHA-256 ([`common::digest`]), the port's own on Linux x64 (the same with
/// `reproduce`): an official program never runs with a diagnostic bit set (its licence check would
/// print the licence file), so there is no official value.
const SNAPSHOT_SHA256: &str = "ff0e0948a72d3e6cef85f0c03ca0951c73aa7186c1e9591672daa47e204ccf45";

/// Release builds only (the gates' and the orchestrator's runs): two more runs would take a debug
/// build past its few seconds per test file.
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn the_diagnostic_snapshot_leaves_the_result_as_it_is() {
    let case = common::snapshot_case();
    let run = |diag: bool| {
        let dir = tempfile::tempdir().expect("a folder");
        let mut env = common::ENV.to_vec();
        if diag {
            env.push(("DIAG", "0x1000000"));
        }
        let (status, text) = common::run_with(
            dir.path(),
            &case.args,
            &case.outputs,
            UpstreamDefects::Fix,
            1,
            &env,
        );
        let digests: Vec<String> = case
            .outputs
            .iter()
            .map(|name| common::digest(&dir.path().join(name)))
            .collect();
        (status, text, digests)
    };
    let (status, text, mut digests) = run(true);
    let (plain_status, plain_text, plain_digests) = run(false);
    let line = format!("writing surface snapshow to ./{}...\n", common::SNAPSHOT);
    assert_eq!(text.matches(&line).count(), 1);
    assert_eq!(digests.last().map(String::as_str), Some(SNAPSHOT_SHA256));
    // FS-1580: without FreeSurfer's edges left in use everything else is as without the bit
    *digests.last_mut().expect("the snapshot") = "absent".to_owned();
    assert_eq!(
        (status, text.replacen(&line, "", 1), digests),
        (plain_status, plain_text, plain_digests)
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
        common::digest_of(&fix_cases(), dir.path(), UpstreamDefects::Fix, None)
    );
}
