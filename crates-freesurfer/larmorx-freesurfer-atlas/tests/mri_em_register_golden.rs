// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_em_register`'s golden cases on every platform: the program on a small atlas and head made
//! with integer arithmetic (`fs_emreg/cases.rs`' `golden_cases`: the default path, `-uns` with
//! `-mask`, `-lh -var`, `-renorm -robust`, `-t` with an `.xfm` output; `-exvivo`'s atlas update
//! and writer, a two-sequence FLASH atlas mapped to other sequences, `-w`'s snapshots), the SHA-256 of each case's
//! line (exit status, standard output and error, every file written; the times and the memory
//! line masked), against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-emreg/check.py --golden`, Linux x64) with `reproduce`, and against the
//! port's own Linux x64 value with the default. The cases run side by side.

#[path = "fs_emreg/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-10 (relay 59) by `check.py --golden` from the official program on Linux x64:
/// 8 cases, each identical with the port's `reproduce`.
const OFFICIAL_SHA256: &str = "949fd04e3877f589d1e81cca13c9942deb6e509a36910d63f6f2ba58bab58f63";
/// The port's default on Linux x64 (the cases differ from `reproduce` where a defect it corrects
/// changed the result, with its notice).
const FIX_SHA256: &str = "4ee23cac9de5937106ff55871391b85b964fe22664819b1320b97b678880f73c";

/// The options without their values (FS-1375) and an output that cannot be written (FS-1488):
/// `check.py --missing`'s value of the official program (2026-12-23, relay 80; 34 cases), and the
/// port's default on Linux x64.
const MISSING_SHA256: &str = "b5e6e4311f4f0df904495f89292a163e8ef8d079106009b23da5c54bbd31a4a4";
const MISSING_FIX_SHA256: &str = "9e8d14fe60580df701179eaaf2f35791639c7982bd6545ea9f58e1bc536d344a";

/// [`digest_of`] the golden cases.
fn cases_digest(mode: UpstreamDefects, threads: Option<usize>) -> String {
    digest_of(cases::golden_cases(), mode, threads)
}

/// The cases run side by side (each in its own folder, with its own state), hashed in order;
/// `threads`: the port's thread count (`None`: the case's own, 1).
fn digest_of(lines: Vec<String>, mode: UpstreamDefects, threads: Option<usize>) -> String {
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

/// A missing value, an output that cannot be written: FreeSurfer's answers with `reproduce`, a
/// clear error and status 1 by default.
#[test]
fn missing_values_and_unwritten_outputs() {
    let of = |m| digest_of(cases::missing_cases(), m, None);
    assert_eq!(of(UpstreamDefects::Reproduce), MISSING_SHA256);
    assert_eq!(of(UpstreamDefects::Fix), MISSING_FIX_SHA256);
}

/// FS-1759: a range of one value is looked at once, fewer than one step is an error, in both modes
/// (FreeSurfer's program never ends on these calls, so they have no official value).
#[test]
fn a_search_without_a_step_ends() {
    for (k, line) in cases::range_cases().iter().enumerate() {
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            let (text, ids) = cases::run_line(line, mode);
            let status = if k < 2 { "EXIT 0 " } else { "EXIT 1 " };
            assert!(text.starts_with(status), "{k}: {}", &text[..200]);
            assert!(ids.contains(&"FS-1759"), "{k}: {ids:?}");
            assert_eq!(text.contains("needs at least one step"), k >= 2, "{k}");
        }
    }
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
    let of = |m| digest_of(cases::missing_cases(), m, None);
    println!("missing reproduce {}", of(UpstreamDefects::Reproduce));
    println!("missing fix {}", of(UpstreamDefects::Fix));
}
