// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `bbregister` on every platform (`bbregister_golden/common.rs`): the SHA-256 of every case's
//! status, streams and files, against the value FreeSurfer 8.2.0's script gives on the same inputs
//! (`validation/probes/fs-blackbox-golden/golden.py`, Linux x64) with `reproduce`, and against the port's own Linux
//! x64 value with the default, on three threads; and what the script says without `tkregister2_cmdl`.

#[path = "bbregister_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

const OFFICIAL_SHA256: &str = "b809e7590d2f13baa9a747969cc62112402b3891e7cd6d3485642da91408740b";
const FIX_SHA256: &str = "9c34f2a68d7b27bae72fe0481c19431666061f23aeac392ac7577366481e91a9";

#[test]
fn reproduce_gives_the_official_answers() {
    assert_eq!(
        common::golden().digest(UpstreamDefects::Reproduce, 1),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_answers_on_threads() {
    assert_eq!(common::golden().digest(UpstreamDefects::Fix, 3), FIX_SHA256);
}

/// `--lta` needs `tkregister2_cmdl`, a program of another licence: without it the script ends as tcsh does.
#[test]
fn without_tkregister2_the_script_says_so() {
    let g = common::golden();
    let dir = tempfile::tempdir().expect("a folder");
    g.write_inputs(dir.path());
    let args = "--init-reg reg.dat --mov func.mgh --t2 --lta out.lta --no-pass1 --no-brute2 --nsub 50 --nmax 1 --tol1d 1e-1";
    let args: Vec<String> = args.split_whitespace().map(str::to_owned).collect();
    let text = g.run_args(dir.path(), &args, UpstreamDefects::Fix, 1);
    assert!(text.starts_with("status 1\n"), "{text}");
    assert!(
        text.contains("tkregister2_cmdl --mov func.mgh --reg out.dat --noedit --ltaout out.lta\n")
    );
    assert!(text.contains("tkregister2_cmdl: Command not found.\n"));
}
