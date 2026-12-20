// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_remove_intersection` for
//! `validation/probes/fs-remove-intersection/prog.py --golden`: `inputs <dir>` writes the inputs,
//! `cases` lists the cases (number, arguments, outputs; one per line, tab-separated; the
//! default-only cases with `fix-cases`), `env` the environment of every run (`NAME=value` lines),
//! `digest <file>` prints an output's digest, `mask <stdout> <stderr>` the streams as the golden
//! hash takes them, `run <dir> <k> <fix|reproduce>` runs the port's case and prints its text.

#[path = "../tests/mris_remove_intersection_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match (a.get(1).map(String::as_str), a.len()) {
        (Some("inputs"), 3) => common::write_inputs(Path::new(&a[2])),
        (Some("digest"), 3) => println!("{}", common::digest(Path::new(&a[2]))),
        (Some("mask"), 4) => {
            let o = std::fs::read_to_string(&a[2]).expect("a text");
            let e = std::fs::read_to_string(&a[3]).expect("a text");
            print!("{}", common::mask(&o, &e));
        }
        (Some("env"), 2) => {
            for (k, v) in common::ENV {
                println!("{k}={v}");
            }
        }
        (Some(which @ ("cases" | "fix-cases")), 2) => {
            let cases = if which == "cases" {
                common::cases()
            } else {
                common::fix_cases()
            };
            for (k, c) in cases.iter().enumerate() {
                println!("{k}\t{}\t{}", c.args.join(" "), c.outputs.join(" "));
            }
        }
        (Some("run"), 5) => {
            let k: usize = a[3].parse().expect("k");
            let mode = match a[4].as_str() {
                "fix" => UpstreamDefects::Fix,
                _ => UpstreamDefects::Reproduce,
            };
            let c = common::cases().swap_remove(k);
            let (status, text) = common::run_args(Path::new(&a[2]), &c.args, &c.outputs, mode);
            println!("case {k} {status}\n{text}");
            for name in &c.outputs {
                println!("{name} {}", common::digest(&Path::new(&a[2]).join(name)));
            }
        }
        _ => {
            eprintln!(
                "usage: fs_remove_intersection_golden inputs <dir> | digest <file> | mask <out> <err> | env | cases | fix-cases | run <dir> <k> <mode>"
            );
            std::process::exit(2);
        }
    }
}
