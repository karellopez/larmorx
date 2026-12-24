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
/// `reproduce` gave the same): 19 cases, 32^3 volumes (one slice of 32 x 32, a mask 28 deep; the denoiser's
/// 14 x 12 x 10).
const OFFICIAL_SHA256: &str = "53a40358bf6527e90f40760bfb82f07958caceecd65658ab67c3a1a3f69d7439";
/// The port's default on Linux x64 (`cases_digest(Fix, 1)`): FS-1329 (the rescale's mask), FS-1328
/// and FS-1330 (clear errors, status 1), FS-1334, the correctly rounded C library functions
/// (ANTS-40 kept in both modes: FS-1335).
const FIX_SHA256: &str = "4b41a11b49a92c739707abefbffdb5d9621a06d060c2e36036f4d1fa3f186653";

/// One case's hash lines, in its own folder (a copy of the inputs written once in `inputs`).
fn case_lines(inputs: &std::path::Path, k: usize, mode: UpstreamDefects, threads: usize) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    for e in std::fs::read_dir(inputs).expect("the inputs") {
        let e = e.expect("an input");
        std::fs::copy(e.path(), dir.path().join(e.file_name())).expect("copied");
    }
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
    let inputs = tempfile::tempdir().expect("a folder");
    common::write_inputs(inputs.path());
    let at = inputs.path();
    let lines: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..common::CASES.len())
            .map(|k| sc.spawn(move || case_lines(at, k, mode, threads)))
            .collect();
        hs.into_iter().map(|h| h.join().expect("a case")).collect()
    });
    let mut h = Sha256::new();
    for l in &lines {
        h.update(l.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// `reproduce` on 2 threads: the official programs' outputs (their one-thread outputs: the same for
/// any thread count).
#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Reproduce, 2), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Fix, 1), FIX_SHA256);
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

/// FS-1335: FreeSurfer's N4 keeps the zero voxels in its log image in both modes (the command
/// line); the Rust interface's `correct_zeros` asks for ANTS-40's correction (the default mode only).
#[test]
fn the_rust_interface_can_correct_ants_40() {
    use larmorx_core::defects::{ANTS_40, FS_1335};
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_volumes::ants_n4::itk::{ItkImage, N4Settings, n4_correct};
    let size = [12usize, 10, 8];
    let mut data = Vec::new();
    for z in 0..8 {
        for y in 0..10 {
            for x in 0..12 {
                let v = 50 + (x * 7 + y * 13 + z * 29) % 17 + x;
                data.push(if x < 3 { 0.0 } else { v as f32 });
            }
        }
    }
    let identity = vec![
        vec![1.0, 0.0, 0.0],
        vec![0.0, 1.0, 0.0],
        vec![0.0, 0.0, 1.0],
    ];
    let image = ItkImage {
        data,
        grid: larmorx_image::ItkGrid::new(&size, &[2.0, 2.0, 2.5], &[0.0; 3], &identity),
    };
    let run = |mode: UpstreamDefects, correct_zeros: bool| {
        let mut g = Globals::new(mode);
        let s = N4Settings {
            iterations: vec![3, 2],
            shrink: 2,
            threads: 1,
            mode,
            glibc: mode.reproduce(),
            correct_zeros,
        };
        let out = n4_correct(&mut g, &image, None, &s)
            .expect("ran")
            .expect("no exception");
        (
            out,
            g.notices.contains(&FS_1335),
            g.notices.contains(&ANTS_40),
        )
    };
    let (kept, k1335, k40) = run(UpstreamDefects::Fix, false);
    let (corrected, c1335, c40) = run(UpstreamDefects::Fix, true);
    let (reproduced, r1335, r40) = run(UpstreamDefects::Reproduce, true);
    assert!((k1335, k40) == (true, false) && (c1335, c40) == (false, true));
    assert!((r1335, r40) == (true, false));
    assert_ne!(kept, corrected);
    assert_eq!(
        reproduced.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
        run(UpstreamDefects::Reproduce, false)
            .0
            .iter()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>()
    );
}

/// Prints both values and each case's lines (run on Linux x64 to record them: `cargo test --test
/// ants_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    let inputs = tempfile::tempdir().expect("a folder");
    common::write_inputs(inputs.path());
    for k in 0..common::CASES.len() {
        print!(
            "{}",
            case_lines(inputs.path(), k, UpstreamDefects::Reproduce, 1)
        );
    }
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce, 1));
    println!("fix {}", cases_digest(UpstreamDefects::Fix, 1));
}
