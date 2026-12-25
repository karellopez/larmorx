// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `defect2seg`'s golden cases on every platform: the script on the inputs of
//! `defect2seg_golden/common.rs`, the SHA-256 of every case's canonical text (exit status, both
//! streams and the files written, what varies from run to run masked), against the value
//! FreeSurfer 8.2.0's official script gives on the same inputs
//! (`validation/probes/fs-defect2seg/prog.py --golden`, Linux x64) with `reproduce`, and against
//! the port's own Linux x64 value with the default; the same at 4 threads.

#[path = "defect2seg_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-20 by `prog.py --compare` from the official script on Linux x64 (the port's
/// `reproduce` gave the same): 37 cases.
const OFFICIAL_SHA256: &str = "cef9651369083ce12265361692b6f46615bbf3652c166d334d3bda63574dd9d1";
/// The port's default on Linux x64: FS-1274, FS-1400 (through the point set's step), FS-1503 to
/// FS-1508.
const FIX_SHA256: &str = "7a8ce51bedb7203f42619f4e8f020a9d9ce47047410cd151abffe9424627c217";

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(
        common::cases_digest(UpstreamDefects::Reproduce, 1),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(common::cases_digest(UpstreamDefects::Fix, 1), FIX_SHA256);
}

/// Without `FREESURFER_HOME` (FS-2023) the script gives the same segmentation and lines.
#[test]
fn without_an_installation_the_script_gives_the_same() {
    let [with, without] = common::with_and_without_installation();
    assert!(with.starts_with("status 0\n"), "{with}");
    assert_eq!(with, without);
}

#[test]
fn four_threads_give_the_same_outputs() {
    assert_eq!(
        common::cases_digest(UpstreamDefects::Reproduce, 4),
        OFFICIAL_SHA256
    );
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test defect2seg_golden --
/// --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!(
        "reproduce {}",
        common::cases_digest(UpstreamDefects::Reproduce, 1)
    );
    println!("fix {}", common::cases_digest(UpstreamDefects::Fix, 1));
}
