// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `fslregister` on every platform (`fslregister_golden/common.rs`): the SHA-256 of every case's status,
//! streams and files, against the value FreeSurfer 8.2.0's script gives on the same inputs
//! (`validation/probes/fs-blackbox-golden/golden.py`, Linux x64) with `reproduce`, and against the port's own Linux x64 value
//! with the default; what it says without FSL, and which program it takes.

#[path = "fslregister_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

const OFFICIAL_SHA256: &str = "1d22dc42865b84e12ec6f2542f832af47d32ad77a5d19be9d02affb92ed47158";
const FIX_SHA256: &str = "d6c7aa106d761c720eec35ac59e670064ef43666e1086971ceda209e7237b8ce";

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

/// FLIRT is a program of FSL's: without one the script ends as tcsh does, after its own two conversions.
#[test]
fn without_flirt_the_script_says_so() {
    let g = common::golden();
    let dir = tempfile::tempdir().expect("a folder");
    g.write_inputs(dir.path());
    let args = "--s a --mov func.mgh --reg out.dat --fsvol orig --tmp keep --noinitxfm --no-allow-swap --nolog";
    let args: Vec<String> = args.split_whitespace().map(str::to_owned).collect();
    let text = g.run_args(dir.path(), &args, UpstreamDefects::Reproduce, 1);
    assert!(text.starts_with("status 1\n"), "{text}");
    let flirt = "flirt.fsl -ref keep/refvol.fslregister.nii -in keep/movvol.fslregister.nii -bins 256 -cost corratio -dof 6 \
                 -searchrx -90 90 -searchry -90 90 -searchrz -90 90 -verbose 0 -omat keep/fslmat0.trans.mat -schedule ";
    assert!(text.contains(flirt), "{text}");
    assert!(
        text.contains("flirt.fsl: Command not found.\nERROR: flirt\n"),
        "{text}"
    );
}
