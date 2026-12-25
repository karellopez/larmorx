// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_label2label`'s golden cases on every platform: the program on the inputs of
//! `mri_label2label_golden/common.rs`, the SHA-256 of each case's exit status, standard output
//! (`FREESURFER_HOME`'s line masked), standard error (larmorx's notices left out) and outputs,
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-label2label/prog.py --golden`, Linux x64) with `reproduce`, and against
//! the port's own Linux x64 value with the default; the same at 4 threads.

#[path = "mri_label2label_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-20 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): 93 cases (relay 67 added the path files, the source masks, the
/// barycentric fill, `--direct`, `--annot-fill-holes` and the icosahedron).
const OFFICIAL_SHA256: &str = "40ec72533787d6db9583b29e584707c43dcdb66c6104b6d84d6be3ea6ba5e871";
/// The port's default on Linux x64: FS-1453 (the point at the vertex count assigned), FS-1454
/// (`--to-scanner` converts), FS-1456 (`--paint` writes only the painted points, each with its own
/// statistic), FS-1458 (`--sample`'s message), FS-1491 (a point line that does not read: an error,
/// not glibc's abort), FS-1495 (a mask without its format read by its name), FS-1496 (a curvature
/// mask found in `SUBJECTS_DIR`), FS-1497 (an unreadable values file: an error), FS-1498 (masked
/// points keep their own positions), FS-1499 (the warning only for several paths; no path: an
/// error), FS-1500 (the fill's step is `delta`), FS-1501 (a delta that is not a number: an error),
/// FS-1502 (vertex -1 points left out of the fill's mask).
const FIX_SHA256: &str = "bf59a697924c3c9623189e10ba758e0f719a0e78c519454cdf7494bd7c274535";

fn digest(mode: UpstreamDefects, threads: usize) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    common::cases_digest(dir.path(), mode, threads)
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(digest(UpstreamDefects::Reproduce, 1), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(digest(UpstreamDefects::Fix, 1), FIX_SHA256);
}

/// Without `FREESURFER_HOME` (FS-2023) only the calls on an icosahedron ask for FreeSurfer's folder.
#[test]
fn without_an_installation_only_the_icosahedra_are_missed() {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let (same, needed) = common::without_installation(dir.path());
    println!("{same} the same, {needed} need a file of FreeSurfer's");
    assert!(same > 0 && needed > 0, "{same}, {needed}");
}

#[test]
fn four_threads_give_the_same_outputs() {
    assert_eq!(digest(UpstreamDefects::Reproduce, 4), OFFICIAL_SHA256);
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test mri_label2label_golden
/// -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", digest(UpstreamDefects::Reproduce, 1));
    println!("fix {}", digest(UpstreamDefects::Fix, 1));
}
