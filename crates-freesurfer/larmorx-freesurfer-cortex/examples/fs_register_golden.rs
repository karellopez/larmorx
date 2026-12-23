// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_register`'s golden inputs, digests and masked texts for
//! `validation/probes/fs-register/prog.py`, which runs the official program on the same inputs.

use std::path::Path;

#[path = "../tests/mris_register_golden/common.rs"]
mod common;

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
        (Some("env"), 2) => {
            for (k, v) in common::ENV {
                println!("{k}={v}");
            }
        }
        (Some(which @ ("cases" | "extra-cases" | "held-cases" | "write-cases")), 2) => {
            let cases = match which {
                "cases" => common::cases(),
                "extra-cases" => common::extra_cases(),
                "held-cases" => common::held_cases(),
                _ => common::write_cases(),
            };
            for (k, c) in cases.iter().enumerate() {
                println!(
                    "{k}\t{}\t{}\t{}",
                    c.args.join(" "),
                    c.outputs.join(" "),
                    c.env.join(" ")
                );
            }
        }
        _ => {
            eprintln!(
                "usage: fs_register_golden inputs <dir> | digest <file> | mask <out> <err> | env | cases | extra-cases | held-cases | write-cases"
            );
            std::process::exit(2);
        }
    }
}
