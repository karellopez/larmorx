// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature` without the surface an option needs beside its input (relay 85 of track D): FS-2260 (`-stretch` without
//! `smoothwm`) and FS-2261 (`-distance` without the sphere): FreeSurfer's end with `reproduce`
//! (`validation/probes/fs-place-surface/defaults.py` runs the official program), an error by default.

#[path = "mris_curvature_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects::{Fix, Reproduce};

#[test]
fn a_surface_that_is_not_there() {
    let dir = tempfile::tempdir().expect("a folder");
    let d = dir.path();
    common::write_inputs(d);
    // the input in a folder of its own
    std::fs::create_dir_all(d.join("alone")).expect("a folder");
    std::fs::copy(d.join("lh.ball"), d.join("alone/lh.ball")).expect("copied");
    for (option, theirs, ours, says) in [
        ("-stretch", 139, 1, "could not read surface file smoothwm"),
        (
            "-distance 5",
            0,
            255,
            "could not read canonical coordinates from ?h.sphere",
        ),
    ] {
        for (mode, status) in [(Reproduce, theirs), (Fix, ours)] {
            let args: Vec<String> = format!("-seed 1 {option} alone/lh.ball")
                .split_whitespace()
                .map(str::to_owned)
                .collect();
            let (got, text) = common::run_args(d, &args, &[], mode);
            assert_eq!(got, status, "{option}, {mode:?}: {text}");
            assert_eq!(
                text.contains(says),
                status != 0,
                "{option}, {mode:?}: {text}"
            );
        }
    }
}
