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

const OFFICIAL_SHA256: &str = "1b390f70e70fccdcd577b1fc71fbb910b62d93dc0f2f9310b2a01229d26a8781";
const FIX_SHA256: &str = "41984102bb097691852152e93412985ce946ed245338d36ee7f813bf6cae4503";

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
/// Without `FREESURFER_HOME` (FS-2023) every registration gives the same.
#[test]
fn without_an_installation_the_script_gives_the_same() {
    let (same, needed) = common::golden().without_installation();
    println!("{same} the same, {needed} need a file of FreeSurfer's");
    assert!(same > 0 && needed == 0, "{same}, {needed}");
}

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
