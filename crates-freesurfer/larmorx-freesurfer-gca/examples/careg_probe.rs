// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The port's side of `validation/probes/fs-careg/` (track A's relay 64; the code is
//! `tests/careg/probe.rs`, shared with the test `careg_official`):
//!
//!     careg_probe <fix|reproduce> <threads> <input> <mask|-> <gca> <transform|-> <op> ...
//!     careg_probe small <dir>      (writes the official test's small inputs into <dir>)
//!     careg_probe renorm <dir>     (writes the renormalization case's inputs into <dir>)
//!     careg_probe mapren <dir>     (the -renorm_map case: mapren.gca, mapren.mgh, mapren.lta)
//!     careg_probe histolib <dir>   (a small label_scales.dat for -histo-norm)
//!     careg_probe renorm2 <dir>    (the same with two inputs: renorm2.gca, renorm2a.mgh, renorm2b.mgh)
//!     careg_probe gradin <dir>     (relay 78: gradf.mgh, gx.mgh, gy.mgh, gz.mgh from <dir>/renorm2a.mgh)

#[path = "../tests/careg/probe.rs"]
mod probe;

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::Environment;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "small" {
        probe::small_inputs(std::path::Path::new(&args[2]));
        return;
    }
    if args.len() == 3 && args[1] == "renorm" {
        probe::renorm_inputs(std::path::Path::new(&args[2]));
        return;
    }
    if args.len() == 3 && args[1] == "mapren" {
        probe::mapren_inputs(std::path::Path::new(&args[2]));
        return;
    }
    if args.len() == 3 && args[1] == "histolib" {
        probe::histolib_file(std::path::Path::new(&args[2]));
        return;
    }
    if args.len() == 3 && args[1] == "renorm2" {
        probe::renorm2_inputs(std::path::Path::new(&args[2]));
        return;
    }
    if args.len() == 3 && args[1] == "gradin" {
        probe::gradient_reference_inputs(std::path::Path::new(&args[2]));
        return;
    }
    if args.len() < 8 {
        eprintln!(
            "usage: careg_probe <fix|reproduce> <threads> <input> <mask|-> <gca> <transform|-> <op> ..."
        );
        std::process::exit(2);
    }
    let mode = if args[1] == "reproduce" {
        UpstreamDefects::Reproduce
    } else {
        UpstreamDefects::Fix
    };
    let threads = args[2].parse().unwrap_or(1);
    let env = Environment::from_pairs(std::env::vars().filter(|(k, _)| {
        matches!(
            k.as_str(),
            "FS_SKIP_TAGS"
                | "SHOW_NEG"
                | "GCAM_CHECK"
                | "FS_LEAVE_NANS"
                | "FREESURFER_HOME"
                | "FS_LICENSE"
        )
    }));
    let (status, out, err) = probe::run(mode, threads, &args[3..], None, &env);
    let _ = std::io::stdout().write_all(&out);
    let _ = std::io::stderr().write_all(&err);
    std::process::exit(status);
}
