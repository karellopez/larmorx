// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_em_register`'s golden cases on every platform: the program on a small atlas and head made
//! with integer arithmetic (`fs_emreg/cases.rs`' `golden_cases`: the default path, `-uns` with
//! `-mask`, `-lh -var`, `-renorm -robust`, `-t` with an `.xfm` output), the SHA-256 of each case's
//! line (exit status, standard output and error, every file written; the times and the memory
//! line masked), against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-emreg/check.py --golden`, Linux x64) with `reproduce`, and against the
//! port's own Linux x64 value with the default. The cases run side by side.

#[path = "fs_emreg/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-10 (relay 58) by `check.py --golden` from the official program on Linux x64:
/// 5 cases, each identical with the port's `reproduce`.
const OFFICIAL_SHA256: &str = "8b0724316ba8682f075f7e272ac07883747da596491b611d48c40d9bf6b72999";
/// The port's default on Linux x64 (the cases differ from `reproduce` where a defect it corrects
/// changed the result, with its notice).
const FIX_SHA256: &str = "edb82e4981d90d9d390504e70a09497cfb1e2a0994e7121876cd38ab3b46f599";

/// The cases run side by side (each in its own folder, with its own state), hashed in order;
/// `threads`: the port's thread count (`None`: the case's own, 1).
fn cases_digest(mode: UpstreamDefects, threads: Option<usize>) -> String {
    let lines = cases::golden_cases();
    let outs: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = lines
            .iter()
            .map(|line| {
                sc.spawn(move || match threads {
                    // the thread count the program prints is the one difference a count makes
                    Some(n) => cases::run_line_threads(line, mode, n)
                        .0
                        .replace(&format!("for OpenMP = {n} =="), "for OpenMP = 1 =="),
                    None => cases::run_line(line, mode).0,
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("a case")).collect()
    });
    let mut h = Sha256::new();
    for out in outs {
        h.update(out.as_bytes());
        h.update(b"\n");
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(
        cases_digest(UpstreamDefects::Reproduce, None),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Fix, None), FIX_SHA256);
}

/// FreeSurfer's OpenMP loops on three threads (the user's rule of 2026-11-30): the same outputs
/// as on one.
#[test]
fn three_threads_give_the_official_outputs() {
    assert_eq!(
        cases_digest(UpstreamDefects::Reproduce, Some(3)),
        OFFICIAL_SHA256
    );
}

/// Prints the values (run on Linux x64 to record them: `cargo test --test mri_em_register_golden
/// -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_values() {
    println!(
        "reproduce {}",
        cases_digest(UpstreamDefects::Reproduce, None)
    );
    println!("fix {}", cases_digest(UpstreamDefects::Fix, None));
}
