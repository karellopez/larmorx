// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_binarize`'s golden cases on every platform: the program on 32^3 inputs made with integer
//! arithmetic (`mri_binarize_golden/common.rs`), the SHA-256 of each case's exit status, standard
//! output (the report's machine, user and folder masked) and outputs' digests, against the value
//! FreeSurfer 8.2.0's official program gives on the same inputs (`validation/probes/fs-binarize/
//! prog.py --golden`, Linux x64) with `reproduce`, and against the port's own Linux x64 value with
//! the default (the topology fix's case keeps the first voxel: FS-1022; the box without a pad holds
//! the mask's last voxels: FS-269).

#[path = "mri_binarize_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, mri_alloc_sequence};
use sha2::{Digest, Sha256};

/// Recorded 2026-11-23 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): seven cases, 32^3 inputs (2026-11-21: the first six,
/// 42a367a2dc0faa347eb31e6a315b95ac3098e1dd3f50a5b8c25691cf04d7a5d5).
const OFFICIAL_SHA256: &str = "76bdf3d94f233cad211f17a0e4ca5b0122fe6fc798a292543122ba4d163f0897";
/// The port's default on Linux x64 (`cases_digest(Fix)`, recorded with the official value; the
/// box of `--bb 0` holds the mask's last voxels, FS-269).
const FIX_SHA256: &str = "be04301f13838bbdf18d4ed1d06209755228937f1be1f748ddf8bb3606698216";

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

/// Prints both values (run on Linux x64 to record them: `cargo test --test mri_binarize_golden
/// -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce));
    println!("fix {}", cases_digest(UpstreamDefects::Fix));
}

/// The thread cases' extra inputs (32^3): `merge.mgz` (`float` 1.0, a NaN at column 1, row 3,
/// slice 20, 3e9 at column 6, row 2, slice 0 and -1e10 at column 9, row 1, slice 2: background
/// voxels, so the merge values are stored and their conversions note FS-12, the first in column
/// order the NaN), `multi.mgz` (three `int` frames of a pattern).
fn write_thread_inputs(dir: &Path) {
    let n = common::N;
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut o, mut e) = (std::io::sink(), std::io::sink());
    let mut merge =
        mri_alloc_sequence(&mut g, &mut o, &mut e, n, n, n, MRI_FLOAT, 1).expect("a volume");
    let mut multi =
        mri_alloc_sequence(&mut g, &mut o, &mut e, n, n, n, MRI_INT, 3).expect("a volume");
    {
        let c = merge.chunk.as_mut().expect("voxels");
        for (i, b) in c.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y, z) = ((i as i32) % n, (i as i32 / n) % n, i as i32 / (n * n));
            let v = match (x, y, z) {
                (1, 3, 20) => f32::from_bits(0x7fc0_0000),
                (6, 2, 0) => 3.0e9,
                (9, 1, 2) => -1.0e10,
                _ => 1.0,
            };
            b.copy_from_slice(&v.to_le_bytes());
        }
        let c = multi.chunk.as_mut().expect("voxels");
        for (i, b) in c.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let i = i as i32;
            let (x, y, z, f) = (i % n, (i / n) % n, (i / (n * n)) % n, i / (n * n * n));
            b.copy_from_slice(&((x * 7 + y * 13 + z * 29 + f * 5) % 9).to_le_bytes());
        }
    }
    let env = Environment::default();
    for (m, name) in [(&mut merge, "merge.mgz"), (&mut multi, "multi.mgz")] {
        let p = dir.join(name);
        mri_write(
            &mut g,
            &mut o,
            &mut e,
            &env,
            None,
            m,
            p.to_str().expect("a UTF-8 name"),
            None,
            -1,
        )
        .expect("written");
    }
}

/// The thread cases: the merge values' conversions (an `int` and a `uchar` output: FS-12's
/// notices in column order), the frame loop with a mask, edges and the count file, FreeSurfer's
/// own `--threads` (with `--match`: FS-1018), a merge volume with fewer frames than the input
/// (reads outside it: FreeSurfer's per-voxel functions), a `float` input with a NaN.
const THREAD_CASES: [&[&str]; 6] = [
    &[
        "--i",
        "seg.mgz",
        "--min",
        "2",
        "--merge",
        "merge.mgz",
        "--o",
        "out.mgz",
    ],
    &[
        "--i",
        "seg.mgz",
        "--min",
        "2",
        "--merge",
        "merge.mgz",
        "--uchar",
        "--o",
        "out.mgz",
    ],
    &[
        "--i",
        "multi.mgz",
        "--min",
        "3",
        "--mask",
        "t1.mgz",
        "--mask-thresh",
        "20",
        "--zero-edges",
        "--o",
        "out.mgz",
        "--count",
        "count.txt",
    ],
    &[
        "--i",
        "seg.mgz",
        "--match",
        "2",
        "41",
        "--threads",
        "4",
        "--o",
        "out.mgz",
    ],
    &[
        "--i",
        "multi.mgz",
        "--min",
        "1",
        "--merge",
        "seg.mgz",
        "--o",
        "out.mgz",
    ],
    &[
        "--i",
        "merge.mgz",
        "--max",
        "2",
        "--o",
        "out.mgz",
        "--count",
        "count.txt",
    ],
];

/// The inputs of every case: they stay in the folder between cases.
const INPUTS: [&str; 4] = ["seg.mgz", "t1.mgz", "merge.mgz", "multi.mgz"];

/// A folder holding every input.
fn input_folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    write_thread_inputs(dir.path());
    dir
}

/// Runs `args` in `dir` (the earlier cases' outputs removed first) on `threads` threads: the exit
/// status, both streams, and each file written with its digest.
fn run_in(
    dir: &Path,
    args: &[String],
    mode: UpstreamDefects,
    threads: usize,
) -> (u8, String, String, Vec<(String, String)>) {
    let names = || -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .expect("the folder")
            .map(|e| {
                e.expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| !INPUTS.contains(&name.as_str()))
            .collect();
        v.sort();
        v
    };
    for name in names() {
        std::fs::remove_file(dir.join(name)).expect("an earlier output removed");
    }
    let (status, out, err) = common::run_args_threads(dir, args, mode, threads);
    let files = names()
        .into_iter()
        .map(|name| {
            let d = common::digest(&dir.join(&name));
            (name, d)
        })
        .collect();
    (status, out, err, files)
}

/// The loops FreeSurfer runs on OpenMP's threads (the binarisation and the count, relay 61) give
/// one thread's answer on 2, 3, 5 and 8 threads: the golden cases (but the surface's and the
/// topology fix's) and the thread cases in both modes, each on one count in turn against one thread: the exit status, both streams (larmorx's notices with
/// their details) and every file written.
#[test]
fn the_thread_counts_give_one_thread_s_answer() {
    // the golden cases but the surface's and the topology fix's (seconds in a debug build, the
    // same loops as the others before them)
    let mut lines: Vec<Vec<String>> = common::CASES
        .iter()
        .enumerate()
        .filter(|(k, _)| ![4, 5].contains(k))
        .map(|(_, c)| c)
        .chain(THREAD_CASES.iter())
        .map(|c| c.iter().map(|s| (*s).to_owned()).collect())
        .collect();
    lines.push(THREAD_CASES[0].iter().map(|s| (*s).to_owned()).collect());
    let (d1, dn) = (input_folder(), input_folder());
    let mut noted = 0;
    for (k, args) in lines.iter().enumerate() {
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let one = run_in(d1.path(), args, mode, 1);
            noted += usize::from(one.2.contains("upstream defect FS-12 "));
            let threads = [2, 3, 5, 8][k % 4];
            let many = run_in(dn.path(), args, mode, threads);
            assert_eq!(many, one, "case {k} {args:?}, {mode:?}, {threads} threads");
        }
    }
    assert!(noted >= 3, "{noted}");
}

/// `--rmin` and `--rmax` with NaNs of both signs kept as they are (`FS_LEAVE_NANS`): the signs FreeSurfer 8.2.0 prints
/// (its object code adds the sum of squares to the square, relay 82 of track D).
#[test]
fn the_signs_of_the_statistics_nans() {
    let dir = tempfile::tempdir().expect("a folder");
    for (first, second, line) in [
        (
            0x7fc0_0000_u32,
            0xffc0_0000_u32,
            "mean = -nan, std = nan, max = 63",
        ),
        (0xffc0_0000, 0x7fc0_0000, "mean = nan, std = -nan, max = 63"),
    ] {
        // a 4 x 4 x 4 float volume of 0 to 63 with the two NaNs, written byte by byte
        let mut mgh: Vec<u8> = [1i32, 4, 4, 4, 1, 3, 0]
            .iter()
            .flat_map(|v| v.to_be_bytes())
            .collect();
        mgh.extend(1i16.to_be_bytes());
        for v in [1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0i16] {
            mgh.extend(f32::from(v).to_be_bytes());
        }
        mgh.resize(284, 0);
        for i in 0..64u16 {
            let bits = match i {
                5 => first,
                40 => second,
                _ => f32::from(i).to_bits(),
            };
            mgh.extend(bits.to_be_bytes());
        }
        std::fs::write(dir.path().join("v.mgh"), mgh).expect("the volume");
        let args: Vec<String> = "--i v.mgh --rmin 1 --rmax 2 --o o.mgh"
            .split(' ')
            .map(str::to_owned)
            .collect();
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let (status, out, _) =
                common::run_args_env(dir.path(), &args, mode, 1, &[("FS_LEAVE_NANS", "1")]);
            assert_eq!(status, 0);
            assert!(out.lines().any(|l| l == line), "{line}: {out}");
        }
    }
}
