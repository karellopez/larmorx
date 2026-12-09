// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_edit_wm_with_aseg`'s golden cases on every platform: the program on 32^3 volumes made with
//! integer arithmetic (`mri_edit_wm_with_aseg_golden/common.rs`; one of them `float` with NaNs and
//! infinities), the SHA-256 of each case's exit status, standard output, standard error (its time
//! and larmorx's notices left out) and outputs' digests, against the value FreeSurfer 8.2.0's
//! official program gives on the same inputs (`validation/probes/fs-editwm/prog.py --golden`,
//! Linux x64) with `reproduce`, and against the port's own Linux x64 value with the default.

#[path = "mri_edit_wm_with_aseg_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-11-24 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): nine cases.
const OFFICIAL_SHA256: &str = "edc6586833df4f36563a735d576040f1f25b041a4c3132b2cc5cd9a5130d56ef";
/// The port's default on Linux x64 (`cases_digest(Fix)`): `-keep-hailvcp`'s values taken (FS-1238),
/// no crash for an option without its value (FS-1239), status 1 for the unwritten output (FS-1240).
const FIX_SHA256: &str = "2731d00eaae2120fd385068587d8a6d7c01f98bafe63d61face3b2fd73e8d130";

fn cases_digest(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    let mut h = Sha256::new();
    for k in 0..common::cases().len() {
        let (status, text) = common::run_case(dir.path(), k, mode);
        // as prog.py --golden takes the official's text: without its last new lines
        h.update(format!(
            "case {k} {status}\n{}\n",
            text.trim_end_matches('\n')
        ));
        for name in common::OUTPUTS[k] {
            h.update(format!(
                "{name} {}\n",
                common::digest(&dir.path().join(name))
            ));
        }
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

/// Prints both values (run on Linux x64 to record them: `cargo test --test mri_edit_wm_with_aseg_golden --
/// --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce));
    println!("fix {}", cases_digest(UpstreamDefects::Fix));
}

/// Runs `args` on `threads` threads in `dir`: the exit status, the masked streams, larmorx's
/// notices (with their details) and `out.mgz`'s digest.
fn run_threads(
    dir: &std::path::Path,
    args: &[String],
    mode: UpstreamDefects,
    threads: usize,
) -> (u8, String, Vec<String>, String) {
    let _ = std::fs::remove_file(dir.join("out.mgz"));
    let (status, text, err) = common::run_args_threads(dir, args, mode, threads);
    let notices = err
        .lines()
        .filter(|l| l.starts_with("larmorx: "))
        .map(str::to_owned)
        .collect();
    (status, text, notices, common::digest(&dir.join("out.mgz")))
}

/// `KeepHAILVCP` (the loop FreeSurfer runs on OpenMP's threads, relay 61) gives one thread's answer
/// on 2, 3, 5 and 8 threads: the golden `-keep-hailvcp` case, and
/// `-keep-hailvcp` with values in range, a NaN (FS-12: the serial path), values that clamp and
/// values that do not read, in
/// both modes, each on one count in turn against one thread: the exit status, both streams,
/// larmorx's notices with their details and the output.
#[test]
fn the_thread_counts_give_one_thread_s_answer() {
    let io = ["wm.seg.mgz", "brain.mgz", "aseg.presurf.mgz", "out.mgz"];
    let mut lines: Vec<Vec<String>> = vec![common::cases()[5].clone()];
    // in `reproduce` the values stay among the arguments (FS-1238): `-lh -rh` (values that do not
    // read, 0, then the hemisphere options) reaches the loop there too
    for vals in [
        ["100", "200"],
        ["nan", "3"],
        ["300", "-7.6"],
        ["-lh", "-rh"],
    ] {
        let mut a = vec![
            "-keep-hailvcp".to_owned(),
            vals[0].to_owned(),
            vals[1].to_owned(),
        ];
        a.extend(io.iter().map(|s| (*s).to_owned()));
        lines.push(a);
    }
    // one folder (the messages name it); the cases write only `out.mgz`, removed before each run
    let d = tempfile::tempdir().expect("a folder");
    common::write_inputs(d.path());
    let mut noted = 0;
    for (k, args) in lines.iter().enumerate() {
        // in `reproduce` the values that read stop the program before the loop (FS-1238)
        let modes: &[UpstreamDefects] = if (1..4).contains(&k) {
            &[UpstreamDefects::Fix]
        } else {
            &[UpstreamDefects::Reproduce, UpstreamDefects::Fix]
        };
        for &mode in modes {
            let one = run_threads(d.path(), args, mode, 1);
            noted += usize::from(one.2.iter().any(|l| l.contains("upstream defect FS-12 ")));
            let threads = [2, 3, 5, 8][k % 4];
            let many = run_threads(d.path(), args, mode, threads);
            assert_eq!(many, one, "case {k} {args:?}, {mode:?}, {threads} threads");
        }
    }
    assert!(noted >= 1, "{noted}");
}
