// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_coreg`'s golden cases on every platform: the program on small volumes made with integer
//! arithmetic (`fs_coreg/cases.rs`' `golden_cases`: fMRIPrep's call with a reference mask and a
//! narrowed brute-force search, the 12-parameter schema with every output and an initial
//! registration, the 2-D schema with the centroids and RAS-to-RAS output, `--mat2par`, `--lrrev`
//! and `--landmarks` with its point set), the SHA-256 of each case's line (exit status, standard output and error, every file
//! written; the times and the machine's names masked), against the value FreeSurfer 8.2.0's
//! official program gives on the same inputs (`validation/probes/fs-coreg/check.py --golden`,
//! Linux x64) with `reproduce`, and against the port's own Linux x64 value with the default.
//! The cases run side by side, so the debug build's test takes a few seconds.

#[path = "fs_coreg/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-11-25 (relay 52, from the clean commit 32e612e0) by `check.py --golden` from the
/// official program on Linux x64: 6 cases, each identical with the port's `reproduce`.
const OFFICIAL_SHA256: &str = "233a6061d1dbe00586051b1ca1b8ed03ae60a5e95de0e03acb66fd5a6292f979";
/// The port's default on Linux x64 (two cases differ from `reproduce`, with their notices).
const FIX_SHA256: &str = "f7c0b4b8373ad7642bb989c963ec6a9dca513859443d7406329e1f4b01db1d7c";

/// The cases run side by side (each in its own folder, with its own state), hashed in order.
fn cases_digest(mode: UpstreamDefects) -> String {
    cases_digest_on(mode, None)
}

/// [`cases_digest`] with the port on `threads` threads (`None`: the case's own count, 1).
fn cases_digest_on(mode: UpstreamDefects, threads: Option<usize>) -> String {
    let lines = cases::golden_cases();
    let outs: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = lines
            .iter()
            .map(|line| {
                sc.spawn(move || match threads {
                    // the thread count FreeSurfer prints (`nthreads <n>`, the line's newlines
                    // escaped as `\x0a`) is the one difference a count makes
                    Some(n) => cases::run_line_threads(line, mode, n)
                        .0
                        .replace(&format!("\\x0anthreads {n}\\x0a"), "\\x0anthreads 1\\x0a"),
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
    assert_eq!(cases_digest(UpstreamDefects::Reproduce), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Fix), FIX_SHA256);
}

/// FreeSurfer's OpenMP loops on three threads (the user's rule of 2026-11-30, track C relay 54):
/// the same outputs as on one.
#[test]
fn three_threads_give_the_official_outputs() {
    assert_eq!(
        cases_digest_on(UpstreamDefects::Reproduce, Some(3)),
        OFFICIAL_SHA256
    );
}

/// Prints the values (run on Linux x64 to record them: `cargo test --test mri_coreg_golden --
/// --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce));
    println!("fix {}", cases_digest(UpstreamDefects::Fix));
}
