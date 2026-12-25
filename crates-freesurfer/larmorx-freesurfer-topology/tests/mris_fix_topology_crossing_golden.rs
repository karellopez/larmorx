// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology`'s last step, the removal of faces that cut each other, on every platform
//! (FS-1756): the sphere with a handle of `mris_fix_topology_golden/common.rs`, whose white surface
//! also crosses itself far from the defect; without and with `-int`. FreeSurfer reports none left
//! and writes them all the same: the SHA-256 of its official program's run on the same inputs
//! (`validation/probes/fs-fix-topology/prog.py --golden --crossing`, Linux x64) with `reproduce`; the
//! default writes a surface without them, against the port's own Linux x64 value.

#[path = "mris_fix_topology_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-24 by `prog.py --golden --crossing` from the official program on Linux x64 (the
/// port's `reproduce` gave the same, `--compare`).
const OFFICIAL_SHA256: &str = "d724d6186a65cf33ad837d6863c23ffb045786a92378148e3c391ab0a1fb4902";
/// The port's default on Linux x64.
const FIX_SHA256: &str = "34424fdc86c00e93a22ee5d36439af2365f09be1bcd03ba87503e512b7860cc8";

#[test]
fn reproduce_gives_the_official_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        common::digest_of(
            &common::crossing_cases(),
            dir.path(),
            UpstreamDefects::Reproduce,
            None
        ),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        common::digest_of(
            &common::crossing_cases(),
            dir.path(),
            UpstreamDefects::Fix,
            None
        ),
        FIX_SHA256
    );
}

/// The default's two files: with `-int` the surface as the search left it, FreeSurfer's file (the
/// same with `reproduce`, with and without `-int`); without it another one, and a count.
#[test]
fn the_default_takes_the_crossings_out_of_the_file() {
    let dir = tempfile::tempdir().expect("a folder");
    let cases = common::crossing_cases();
    let run = |k: usize, mode| {
        let (status, text) =
            common::run_args(dir.path(), &cases[k].args, &cases[k].outputs, mode, 1);
        let b = std::fs::read(dir.path().join("golden/surf/lh.orig.premesh")).expect("a surface");
        assert_eq!(status, 0);
        // the positions and faces: from the counts to the tags, which name the arguments
        let at = b.windows(2).position(|w| w == b"\n\n").expect("a line") + 2;
        let n = |k: usize| u32::from_be_bytes(b[at + k..at + k + 4].try_into().expect("four"));
        let end = at + 8 + 12 * (n(0) + n(4)) as usize;
        (b[at..end].to_vec(), text)
    };
    let (fixed, text) = run(0, UpstreamDefects::Fix);
    assert!(text.contains("removing intersecting faces\n"));
    assert!(text.contains("terminating search with 0 intersecting\n"));
    let (kept, _) = run(1, UpstreamDefects::Fix);
    let (official, _) = run(0, UpstreamDefects::Reproduce);
    let (official_int, _) = run(1, UpstreamDefects::Reproduce);
    assert_ne!(fixed, kept);
    assert_eq!(official, kept);
    assert_eq!(official, official_int);
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test
/// mris_fix_topology_crossing_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    let dir = tempfile::tempdir().expect("a folder");
    let cases = common::crossing_cases();
    println!(
        "reproduce {}",
        common::digest_of(&cases, dir.path(), UpstreamDefects::Reproduce, None)
    );
    println!(
        "fix {}",
        common::digest_of(&cases, dir.path(), UpstreamDefects::Fix, None)
    );
}
