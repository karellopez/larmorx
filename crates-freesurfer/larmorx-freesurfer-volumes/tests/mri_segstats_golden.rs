// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_segstats`'s golden cases on every platform: the program on 32^3 inputs made with integer
//! arithmetic (`mri_segstats_golden/common.rs`), the SHA-256 of each case's exit status, standard
//! output (the report's machine, user and folder masked) and outputs' digests, against the value
//! FreeSurfer 8.2.0's official program gives on the same inputs (`validation/probes/fs-segstats/
//! prog.py --golden`, Linux x64) with `reproduce`, and against the port's own Linux x64 value with
//! the default.

#[path = "mri_segstats_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-11-22 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): seven cases, 32^3 inputs.
const OFFICIAL_SHA256: &str = "580141bcfeb2d1f7fe638ad61d685a15a7846f6c7df953fb42a3859ff3eef5f0";
/// The port's default on Linux x64 (`cases_digest(Fix)`, recorded with the official value: no defect
/// of the program changes these cases).
const FIX_SHA256: &str = "580141bcfeb2d1f7fe638ad61d685a15a7846f6c7df953fb42a3859ff3eef5f0";

fn cases_digest(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let mut h = Sha256::new();
    for k in 0..common::CASES.len() {
        let (status, text) = common::run_case(dir.path(), k, mode);
        h.update(format!("case {k} {status}\n{text}\n"));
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

/// Prints both values (run on Linux x64 to record them: `cargo test --test mri_segstats_golden
/// -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce));
    println!("fix {}", cases_digest(UpstreamDefects::Fix));
}

/// A `float` segmentation for the thread test: the golden labels with a NaN and 3e9 among them
/// (FS-12's notices of every id's statistics).
fn write_float_seg(dir: &std::path::Path) {
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_core::run::Environment;
    use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
    use larmorx_freesurfer_mri::mri::{MRI_FLOAT, mri_alloc_sequence};
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut o, mut e) = (std::io::sink(), std::io::sink());
    let env = Environment::default();
    let p = dir.join("seg.mgz");
    let seg = mri_read_volume(
        &mut g,
        &mut o,
        &mut e,
        &env,
        None,
        p.to_str().expect("UTF-8"),
    )
    .expect("read")
    .expect("a volume");
    let n = common::N;
    let mut f =
        mri_alloc_sequence(&mut g, &mut o, &mut e, n, n, n, MRI_FLOAT, 1).expect("a volume");
    let src = seg.chunk.as_ref().expect("voxels");
    let dst = f.chunk.as_mut().expect("voxels");
    for (i, (d, s)) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src.as_chunks::<4>().0)
        .enumerate()
    {
        let v = match i {
            1000 => f32::from_bits(0x7fc0_0000),
            5000 => 3.0e9,
            _ => i32::from_le_bytes(*s) as f32,
        };
        d.copy_from_slice(&v.to_le_bytes());
    }
    let q = dir.join("segf.mgz");
    mri_write(
        &mut g,
        &mut o,
        &mut e,
        &env,
        None,
        &mut f,
        q.to_str().expect("UTF-8"),
        None,
        -1,
    )
    .expect("written");
}

/// The ids' statistics (the loop FreeSurfer runs on OpenMP's threads; the port's since relay 49)
/// give one thread's answer on 2, 3, 5 and 8 threads (relay 61: the notices merged in the ids'
/// order): every golden case (the partial-volume case without `--pv`: seconds in a debug build)
/// and a `float` segmentation with a NaN and a value beyond `int` (FS-12 in every id's
/// statistics), in both modes, each on one count in turn against one thread: the exit status,
/// both streams (larmorx's notices with their details) and every file written.
#[test]
fn the_thread_counts_give_one_thread_s_answer() {
    let (d1, dn) = (
        tempfile::tempdir().expect("a folder"),
        tempfile::tempdir().expect("a folder"),
    );
    for d in [&d1, &dn] {
        common::write_inputs(d.path());
        write_float_seg(d.path());
    }
    let mut cases: Vec<(Vec<String>, Vec<&str>)> = (0..common::CASES.len())
        .map(|k| {
            let args: Vec<String> = common::CASES[k]
                .iter()
                .filter(|a| **a != "--pv")
                .map(|s| (*s).to_owned())
                .collect();
            (args, common::OUTPUTS[k].to_vec())
        })
        .collect();
    // `--pv`'s volume left behind as a positional argument: drop it with the option
    if let Some(i) = cases[1].0.iter().position(|a| a == "--sum") {
        let pv_at = i + 2;
        if cases[1].0.get(pv_at).is_some_and(|a| a == "t1.mgz") {
            cases[1].0.remove(pv_at);
        }
    }
    cases.push((
        [
            "--seg", "segf.mgz", "--sum", "s7.stats", "--in", "t1.mgz", "--id", "2", "41", "3",
            "17", "--robust", "10",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect(),
        vec!["s7.stats"],
    ));
    let mut noted = 0;
    for (k, (args, outs)) in cases.iter().enumerate() {
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let threads = [2, 3, 5, 8][k % 4];
            let run = |dir: &std::path::Path, t: usize| {
                let (status, text, err) = common::run_args_threads(dir, args, mode, t);
                let files: Vec<String> = outs
                    .iter()
                    .map(|name| common::digest(&dir.join(name)))
                    .collect();
                (status, text, err, files)
            };
            let one = run(d1.path(), 1);
            noted += usize::from(one.2.contains("upstream defect FS-12 "));
            let many = run(dn.path(), threads);
            assert_eq!(many, one, "case {k} {args:?}, {mode:?}, {threads} threads");
        }
    }
    assert!(noted >= 2, "{noted}");
}
