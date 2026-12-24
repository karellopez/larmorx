// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_watershed` for `validation/probes/fs-watershed/golden.py`: `inputs
//! <dir>` writes the inputs, `cases` lists the cases (number, arguments, outputs; one per line,
//! tab-separated), `digest <file>` prints an output's digest, `mask <stdout> <stderr>` the streams
//! as the golden hash takes them, `run <dir> <fix|reproduce> <threads>` the port's golden text.

#[path = "../tests/mri_watershed_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match (a.get(1).map(String::as_str), a.len()) {
        (Some("inputs"), 3) => common::write_inputs(Path::new(&a[2])),
        (Some("digest"), 3) => println!("{}", common::digest(Path::new(&a[2]))),
        (Some("mask"), 4) => {
            let read =
                |p: &str| String::from_utf8_lossy(&std::fs::read(p).expect("a text")).into_owned();
            print!("{}", common::mask(&read(&a[2]), &read(&a[3])));
        }
        (Some("cases"), 2) => {
            for (k, c) in common::cases().iter().enumerate() {
                println!("{k}\t{}\t{}", c.join(" "), common::OUTPUTS[k].join(" "));
            }
        }
        (Some("run"), 5) => {
            let mode = match a[3].as_str() {
                "fix" => UpstreamDefects::Fix,
                _ => UpstreamDefects::Reproduce,
            };
            let n = a[4].parse().expect("a thread count");
            print!("{}", common::cases_text(Path::new(&a[2]), mode, n, "auto"));
        }
        _ => {
            eprintln!(
                "usage: fs_watershed_golden inputs <dir> | digest <file> | mask <out> <err> | cases | run <dir> <mode> <threads>"
            );
            std::process::exit(2);
        }
    }
}
