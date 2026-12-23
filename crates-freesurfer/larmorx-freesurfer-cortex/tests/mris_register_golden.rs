// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_register`'s golden cases on every platform: the program on the inputs of
//! `mris_register_golden/common.rs` (a sphere of 162 vertices and a template of 32 x 64 pixels),
//! the SHA-256 of each case's exit status, standard output (its times and memory masked), standard
//! error (larmorx's notices left out) and outputs' digests, against the value FreeSurfer 8.2.0's
//! official program gives on the same inputs (`validation/probes/fs-register/prog.py --golden`,
//! Linux x64) with `reproduce`, and against the port's own Linux x64 value with the default; the
//! first case at 1 and 4 threads (one answer; release builds).

#[path = "mris_register_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-22 by `prog.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "4ec1bd56ce5c05d27afe45b3b970459b9414f146fca6b108993d06bc0aaf2424";
/// The port's default on Linux x64 (the correctly rounded maths).
const FIX_SHA256: &str = "80746f9a6e6f748003b874cdaed44314302c8935c04b64ef34a61ba06595acec";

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

/// Release builds only: two more runs would take a debug build past its few seconds.
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn four_threads_give_the_one_thread_outputs() {
    let run = |threads| {
        let d = tempfile::tempdir().expect("a folder");
        let c = &common::cases()[0];
        common::run_case(d.path(), c, UpstreamDefects::Reproduce, Some(threads))
    };
    assert_eq!(run(4), run(1));
}

/// Prints both values (run on Linux x64 to record them).
#[test]
#[ignore = "prints the values to record"]
fn print_digests() {
    for (name, mode) in [
        ("reproduce", UpstreamDefects::Reproduce),
        ("fix", UpstreamDefects::Fix),
    ] {
        let dir = tempfile::tempdir().expect("a folder");
        println!("{name} {}", common::cases_digest(dir.path(), mode, None));
    }
}
