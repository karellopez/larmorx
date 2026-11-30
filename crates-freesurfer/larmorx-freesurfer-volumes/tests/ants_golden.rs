// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `AntsN4BiasFieldCorrectionFs`' and `AntsDenoiseImageFs`' golden cases on every platform: the
//! programs on 32^3 inputs made with integer arithmetic (`ants_golden/common.rs`), the SHA-256 of
//! each case's exit status, standard output, standard error (larmorx's notices left out, ITK's
//! object addresses and the folder masked) and outputs' digests, against the value FreeSurfer
//! 8.2.0's official programs give on the same inputs (`validation/probes/fs-ants/prog.py
//! --golden`, Linux x64) with `reproduce`, and against the port's own Linux x64 value with the
//! default. The cases run side by side (each in its own folder) to stay fast in a debug build.

#[path = "ants_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-11-30 by `prog.py --golden` from the official programs on Linux x64 (the port's
/// `reproduce` gave the same): 19 cases, 32^3 volumes (one slice of 32 x 32, a mask 28 deep).
const OFFICIAL_SHA256: &str = "d8b2ad684a1a34e6997ebd520c8a6c9b1596cb69825d585ac11787382708ffea";
/// The port's default on Linux x64 (`cases_digest(Fix, 1)`): ANTS-40 (the zero voxels left out of
/// N4's log image), FS-1329 (the rescale's mask), FS-1328 and FS-1330 (clear errors, status 1).
const FIX_SHA256: &str = "cdf8b26b8ef722b8f6bdf4940dc7842406087fd800e09a3eb5d3615a0a7ceb28";

/// One case's hash lines, in its own folder.
fn case_lines(k: usize, mode: UpstreamDefects, threads: usize) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let (status, text) = common::run_case(dir.path(), k, mode, threads);
    // as prog.py --golden takes the official's text: without its last new lines
    let mut s = format!("case {k} {status}\n{}\n", text.trim_end_matches('\n'));
    for name in common::CASES[k].outputs {
        s.push_str(&format!(
            "{name} {}\n",
            common::digest(&dir.path().join(name))
        ));
    }
    s
}

fn cases_digest(mode: UpstreamDefects, threads: usize) -> String {
    let lines: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..common::CASES.len())
            .map(|k| sc.spawn(move || case_lines(k, mode, threads)))
            .collect();
        hs.into_iter().map(|h| h.join().expect("a case")).collect()
    });
    let mut h = Sha256::new();
    for l in &lines {
        h.update(l.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Reproduce, 1), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Fix, 1), FIX_SHA256);
}

/// The same outputs on several threads (the one-thread result for any count).
#[test]
fn threads_give_the_same_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Reproduce, 3), OFFICIAL_SHA256);
}

/// FS-1331: a negative iteration count is refused by default (FreeSurfer runs about 4.3 billion
/// iterations: not a golden case).
#[test]
fn negative_iterations_are_refused_by_default() {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let args: Vec<String> = ["-i", "vf.mgz", "-o", "out.mgz", "-t", "-3"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let settings = larmorx_freesurfer_core::run::Settings {
        threads: 1,
        mode: UpstreamDefects::Fix,
        env: larmorx_freesurfer_core::run::Environment::default(),
        dir: Some(dir.path().to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status =
        larmorx_freesurfer_volumes::ants_n4::main::run(&args, &settings, &mut out, &mut err);
    let err = String::from_utf8_lossy(&err);
    assert_eq!(status, 1);
    assert!(
        err.contains("cannot be negative") && err.contains("FS-1331"),
        "{err}"
    );
    assert!(!dir.path().join("out.mgz").exists());
}

/// FS-1332: `-e 3` prints FreeSurfer's warning and gives the one-thread output (FreeSurfer's
/// depends on the thread count: not a golden case).
#[test]
fn threads_option_gives_the_one_thread_output() {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let run = |extra: &[&str], out: &str| {
        let mut args: Vec<String> = ["-i", "vf.mgz", "-o", out, "-t", "3", "3"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        args.extend(extra.iter().map(|s| (*s).to_owned()));
        let settings = larmorx_freesurfer_core::run::Settings {
            threads: 1,
            mode: UpstreamDefects::Reproduce,
            env: larmorx_freesurfer_core::run::Environment::default(),
            dir: Some(dir.path().to_path_buf()),
        };
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let status =
            larmorx_freesurfer_volumes::ants_n4::main::run(&args, &settings, &mut o, &mut e);
        (
            status,
            String::from_utf8_lossy(&o).into_owned(),
            String::from_utf8_lossy(&e).into_owned(),
        )
    };
    let (s1, o1, _) = run(&["-e", "1"], "one.mgz");
    let (s3, o3, e3) = run(&["-e", "3"], "three.mgz");
    assert_eq!((s1, s3), (0, 0));
    assert!(!o1.contains("non-deterministic"));
    assert!(
        o3.starts_with("threads 3 > 1 -- ITK routines may be non-deterministic\n"),
        "{o3}"
    );
    assert!(e3.contains("FS-1332"), "{e3}");
    assert_eq!(
        std::fs::read(dir.path().join("one.mgz")).expect("written"),
        std::fs::read(dir.path().join("three.mgz")).expect("written")
    );
}

/// Prints both values and each case's lines (run on Linux x64 to record them: `cargo test --test
/// ants_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    for k in 0..common::CASES.len() {
        print!("{}", case_lines(k, UpstreamDefects::Reproduce, 1));
    }
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce, 1));
    println!("fix {}", cases_digest(UpstreamDefects::Fix, 1));
}
