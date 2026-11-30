// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_label2vol --new-aseg2vol` (`MRIseg2SegPVF`'s voxel loop) gives one thread's answer on any
//! thread count (relay 60 of track A, the loop on larmorx's threads): every golden and seed-1 probe
//! case that runs the loop (`tests/fs_label2vol/cases.rs`), in both modes, against 1 thread on 2,
//! 3, 5 or 8 (in turn, case by case: the test stays a few seconds in a debug build): the exit
//! status, both streams (the printed thread count masked), every written file, and the notices with
//! their details in order. The cases include labels the colour table lacks (the loop's errors),
//! labels without a tissue type, no sample per voxel and the tissue types' vote, on volumes up to
//! 12 columns.

#[path = "fs_label2vol/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;

/// `nthreads=<n>` masked as `nthreads=N` (the count FreeSurfer prints).
fn mask_threads(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("nthreads=") {
        out.push_str(&rest[..i + "nthreads=".len()]);
        out.push('N');
        rest = rest[i + "nthreads=".len()..].trim_start_matches(|c: char| c.is_ascii_digit());
    }
    out.push_str(rest);
    out
}

fn notices(n: &[larmorx_core::defects::Notice]) -> Vec<(&'static str, String)> {
    n.iter().map(|x| (x.defect.id, x.detail.clone())).collect()
}

/// The cases whose columns' notices differ (`cases::thread_cases`), on every count: a wrong
/// order of the threads' notices changes the first detail.
#[test]
fn the_notices_keep_the_columns_order() {
    let mut details = 0;
    for line in cases::thread_cases() {
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let dir = tempfile::tempdir().expect("a temporary folder");
            let (one, status, n1) = cases::run_threads_in(&line, mode, dir.path(), 1);
            assert!(one.contains("MRIseg2SegPVF(): Initilizing cache"), "{one}");
            details += n1.iter().filter(|n| n.defect.id == "FS-12").count();
            let want = (mask_threads(&one), status, notices(&n1));
            for threads in [2, 3, 5, 8] {
                let dir = tempfile::tempdir().expect("a temporary folder");
                let (t, st, nt) = cases::run_threads_in(&line, mode, dir.path(), threads);
                assert_eq!(
                    (mask_threads(&t), st, notices(&nt)),
                    want,
                    "{threads} threads, {mode:?}"
                );
            }
        }
    }
    assert!(details > 0);
}

#[test]
fn any_thread_count_gives_one_threads_answer() {
    let mut lines = cases::golden_cases();
    lines.extend(cases::generate(1, 600));
    let (mut ran, mut failed, mut noticed) = (0, 0, 0);
    for line in &lines {
        // only the lines that ask for the loop (the others never reach it)
        if !cases::parse(line)
            .args
            .iter()
            .any(|a| a == "--new-aseg2vol")
        {
            continue;
        }
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let dir = tempfile::tempdir().expect("a temporary folder");
            let (one, status, n1) = cases::run_threads_in(line, mode, dir.path(), 1);
            if !one.contains("MRIseg2SegPVF(): Initilizing cache") {
                break;
            }
            ran += 1;
            failed += usize::from(status != 0);
            noticed += usize::from(!n1.is_empty());
            let want = (mask_threads(&one), status, notices(&n1));
            for threads in [[2, 3, 5, 8][ran % 4]] {
                let dir = tempfile::tempdir().expect("a temporary folder");
                let (t, st, nt) = cases::run_threads_in(line, mode, dir.path(), threads);
                assert_eq!(
                    (mask_threads(&t), st, notices(&nt)),
                    want,
                    "{threads} threads, {mode:?}: {}",
                    &line[line.len().saturating_sub(300)..]
                );
            }
        }
    }
    println!("{ran} runs of the loop, {failed} ending with an error, {noticed} with notices");
    assert!(ran > 0 && failed > 0 && noticed > 0);
}
