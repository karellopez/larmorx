// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_label2label`'s golden cases on every platform: the program on the inputs of
//! `mri_label2label_golden/common.rs`, the SHA-256 of each case's exit status, standard output
//! (`FREESURFER_HOME`'s line masked), standard error (larmorx's notices left out) and outputs,
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-label2label/prog.py --golden`, Linux x64) with `reproduce`, and against
//! the port's own Linux x64 value with the default; the same at 4 threads.

#[path = "mri_label2label_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-20 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): 48 cases.
const OFFICIAL_SHA256: &str = "ce74b4cc21c515c2153e71356e0ce0498e9d9a915cd86d0af50cb88b5107742b";
/// The port's default on Linux x64: FS-1453 (the point at the vertex count assigned), FS-1454
/// (`--to-scanner` converts), FS-1456 (`--paint` writes only the painted points, each with its own
/// statistic), FS-1458 (`--sample`'s message).
const FIX_SHA256: &str = "10caaed9266e60afaf13aea6fcddeda4a952777fb7d16818fc3adb93a84650db";

fn digest(mode: UpstreamDefects, threads: usize) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    common::cases_digest(dir.path(), mode, threads)
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(digest(UpstreamDefects::Reproduce, 1), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(digest(UpstreamDefects::Fix, 1), FIX_SHA256);
}

#[test]
fn four_threads_give_the_same_outputs() {
    assert_eq!(digest(UpstreamDefects::Reproduce, 4), OFFICIAL_SHA256);
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test mri_label2label_golden
/// -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", digest(UpstreamDefects::Reproduce, 1));
    println!("fix {}", digest(UpstreamDefects::Fix, 1));
}
