// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_normalize`'s golden cases on every platform: the program on the fs-emreg probe's small
//! atlas and head (`fs_canorm/cases.rs`' `golden_cases`: recon-all's call with `-c` and `-mask`, a
//! float input with two regions, `-f`'s control points with `-fsamples`, `-aseg`, `-r`'s
//! precomputed control points; then through a nonlinear morph of the atlas's nodes, `morph.m3z`,
//! recon-all's call and the float input with `-fsamples`: relay 64), the SHA-256 of each case's line (exit status, standard output and
//! error, every file written; the times masked, the volumes' command lines left out), against the
//! value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-canorm/check.py --golden`, Linux x64) with `reproduce`, and against the
//! port's own Linux x64 value with the default. The cases run side by side.

#[path = "fs_canorm/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-15 (relay 64 of track D; relay 62's 5 cases and two through a morph) by
/// `check.py --golden` from the official program on Linux x64: 7 cases, each identical with the
/// port's `reproduce`.
const OFFICIAL_SHA256: &str = "d14150f08e8af10a784c1e8ff7183f1e03f5566706ad2dd6f4a952a5c9fccb58";
/// The port's default on Linux x64 (the cases differ from `reproduce` where a defect it corrects
/// changed the result, with its notice).
const FIX_SHA256: &str = "34ff983d722e5d2a059fd531f227bea40aaac032a6c5d9ecdd6cb76d10efea11";

/// The cases run side by side (each in its own folder, with its own state), hashed in order;
/// `threads`: the port's thread count (`None`: the case's own, 1).
fn cases_digest(mode: UpstreamDefects, threads: Option<usize>) -> String {
    let lines = cases::golden_cases();
    let outs: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = lines
            .iter()
            .map(|line| {
                sc.spawn(move || match threads {
                    Some(n) => cases::run_line_threads(line, mode, n).0,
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

/// Prints the values (run on Linux x64 to record them: `cargo test --test
/// mri_ca_normalize_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_values() {
    println!(
        "reproduce {}",
        cases_digest(UpstreamDefects::Reproduce, None)
    );
    println!("fix {}", cases_digest(UpstreamDefects::Fix, None));
}
