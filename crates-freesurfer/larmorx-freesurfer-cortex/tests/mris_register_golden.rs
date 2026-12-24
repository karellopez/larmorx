// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_register`'s golden cases on every platform: the program on the inputs of
//! `mris_register_golden/common.rs` (a sphere of 162 vertices and a template of 32 x 64 pixels),
//! the SHA-256 of each case's exit status, standard output (its times and memory masked), standard
//! error (larmorx's notices left out) and outputs' digests, against the value FreeSurfer 8.2.0's
//! official program gives on the same inputs (`validation/probes/fs-register/prog.py --golden`,
//! Linux x64) with `reproduce`, and against the port's own Linux x64 value with the default; the
//! first case at 1 and 4 threads (one answer; release builds), and the case no defect touches with
//! each `--rounding`.

#[path = "mris_register_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-22 by `prog.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "62a3dc8e8e698a098ea12157e02d1dd30f828c05b2cd0332a973f4cbcdf94d82";
/// The port's default on Linux x64 (the C library's own functions since 2026-12-23).
const FIX_SHA256: &str = "3bbe0d6f69076544b22c53560ab948b6256b53e3ce227f90e3e46f7961faf9fd";
/// [`UNTOUCHED`] with `--rounding exact` on Linux x64.
const EXACT_SHA256: &str = "6f9d0445ed581c27b7e02aa78e5028f2112d835db485180edc48ddf3bf22d86e";

/// The case whose run meets no defect that the default corrects (`-dist 0` with two fields added).
const UNTOUCHED: usize = 4;

/// [`UNTOUCHED`]'s text with `mode` and `--rounding`'s value.
fn untouched(mode: UpstreamDefects, rounding: &'static str) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    let mut c = common::cases().swap_remove(UNTOUCHED);
    c.env.push(rounding);
    common::run_case(dir.path(), &c, mode, None)
}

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

/// FreeSurfer's registration by default where no defect is corrected (the C library's own
/// functions), another one with the exactly rounded functions, in both modes.
#[test]
fn the_rounding_decides_the_registration() {
    let (fix, reproduce) = (UpstreamDefects::Fix, UpstreamDefects::Reproduce);
    let freesurfer = untouched(reproduce, "LARMORX_ROUNDING=auto");
    assert_eq!(untouched(fix, "LARMORX_ROUNDING=auto"), freesurfer);
    let exact = untouched(fix, "LARMORX_ROUNDING=exact");
    assert_ne!(exact, freesurfer);
    let digest = Sha256::digest(exact.as_bytes());
    let digest: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(digest, EXACT_SHA256);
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
