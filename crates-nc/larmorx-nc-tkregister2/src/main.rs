// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! The `larmorx-nc-tkregister2` command line: FreeSurfer 8.2.0's `tkregister2_cmdl` with its own
//! arguments (`larmorx-nc-tkregister2 freesurfer tkregister2_cmdl [original arguments]`), apart
//! from every other program because of its licence (`LICENSE`, printed by `--license`).
//!
//! It mirrors `larmorx-freesurfer`: the family `freesurfer` and the original program's name, its own
//! exit statuses 0 (success) and 2 (a usage error of this program), the original's statuses
//! otherwise, and larmorx's own options before the family (`larmorx_core::cli`), each one winning
//! over the environment variable it replaces.
#![forbid(unsafe_code)]

use std::io::{self, Write};
use std::process::ExitCode;

use larmorx_core::cli::{self, ReplicaOnly};
use larmorx_core::defects::EXIT_BAD_MODE;
use larmorx_freesurfer_core::run::Settings;
use larmorx_nc_tkregister2::{LICENSE, PROGRAMS};

const NAME: &str = "larmorx-nc-tkregister2";
const EXIT_USAGE: u8 = 2;
const EXIT_IO_ERROR: u8 = 1;
const FAMILY: &str = "freesurfer";

/// The agreement's acknowledgment and terms in short, in every help (its 2(b)).
const TERMS: &str = "\
A modified version (Rust) of FreeSurfer's tkregister2, Copyright (C) 2002-2011, CorTechs Labs, Inc.
(La Jolla, CA) and The General Hospital Corporation (Boston, MA), under the FreeSurfer/CorTechs
Software License Agreement: for non-commercial internal research and educational purposes by
not-for-profit entities only, not for research sponsored by a commercial entity, not for the
evaluation or treatment of patients, without any warranty. This product includes FreeSurfer
developed by CorTechs Labs, Inc. and The General Hospital Corporation. The whole agreement:
larmorx-nc-tkregister2 --license.
";

fn usage() -> String {
    format!(
        "{NAME} {version}: FreeSurfer 8.2.0's tkregister2_cmdl, bit for bit, with its own command line

{TERMS}
Usage: {NAME} [options] {FAMILY} tkregister2_cmdl [original arguments]
       {NAME} --version | --license | --help

Options (before the family; each one given wins over the environment variable it replaces):
  --n-threads N            accepted, changes nothing: the program runs on one thread
  --upstream-defects MODE  fix (default) or reproduce; replaces LARMORX_UPSTREAM_DEFECTS
  --implementation replica changes nothing: this program runs the replica only
  --license                Print the licence agreement
  -h, --help               Print this help
  -V, --version            Print the version
",
        version = env!("CARGO_PKG_VERSION"),
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let (mut out, mut err) = (io::stdout().lock(), io::stderr().lock());
    ExitCode::from(run(&args, &mut out, &mut err))
}

fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    // the conversions fs.io's readers and writers call in the crates above it
    larmorx_freesurfer_volume::image::register_io();
    larmorx_freesurfer_gca::register_io();
    let (given, k) = match cli::parse::<ReplicaOnly>(args) {
        Ok(parsed) => parsed,
        Err(message) => return usage_error(&message, err),
    };
    let given = given.overrides();
    let args = &args[k..];
    let written = match args.first().map(String::as_str) {
        Some("-V" | "--version") => writeln!(out, "{NAME} {}", env!("CARGO_PKG_VERSION")),
        Some("--license" | "--licence") => out.write_all(LICENSE.as_bytes()),
        Some("-h" | "--help") => out.write_all(usage().as_bytes()),
        Some(FAMILY) => {
            let Some(name) = args.get(1) else {
                return usage_error("missing freesurfer program (tkregister2_cmdl)", err);
            };
            let Some(p) = PROGRAMS.iter().find(|p| p.name == name) else {
                return usage_error(
                    &format!("unknown freesurfer program '{name}' (available: tkregister2_cmdl)"),
                    err,
                );
            };
            return match given.upstream_defects() {
                Ok(mode) => (p.run)(&args[2..], &Settings::of_process(1, mode), out, err),
                Err(e) => {
                    let _ = writeln!(err, "Error: {e}");
                    EXIT_BAD_MODE
                }
            };
        }
        Some(arg) => return usage_error(&format!("unknown command '{arg}'"), err),
        None => {
            let _ = err.write_all(usage().as_bytes());
            return EXIT_USAGE;
        }
    };
    if written.is_ok() { 0 } else { EXIT_IO_ERROR }
}

fn usage_error(message: &str, err: &mut dyn Write) -> u8 {
    let _ = writeln!(err, "error: {message}\n\nRun '{NAME} --help' for usage.");
    EXIT_USAGE
}
