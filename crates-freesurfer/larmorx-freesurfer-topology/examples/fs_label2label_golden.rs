// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_label2label` for `validation/probes/fs-label2label/prog.py
//! --golden`: `inputs <dir>` writes the inputs, `cases` lists the cases (number, arguments,
//! outputs; one per line, tab-separated), `digest <file>` prints an output's digest, `mask
//! <stdout> <stderr>` the streams as the golden hash takes them, `run <dir> <k> <fix|reproduce>`
//! runs the port's case (on inputs written before).

#[path = "../tests/mri_label2label_golden/common.rs"]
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
        (Some("cases"), 2) => {
            for (k, (args, outs)) in common::cases().iter().enumerate() {
                println!("{k}\t{}\t{}", args.join(" "), outs.join(" "));
            }
        }
        (Some("run"), 5) => {
            let k: usize = a[3].parse().expect("k");
            let mode = match a[4].as_str() {
                "fix" => UpstreamDefects::Fix,
                _ => UpstreamDefects::Reproduce,
            };
            let (args, outs) = common::cases().swap_remove(k);
            let (status, text) = common::run_args(Path::new(&a[2]), &args, &outs, mode, 1);
            println!("case {k} {status}\n{text}");
        }
        _ => {
            eprintln!(
                "usage: fs_label2label_golden inputs <dir> | digest <file> | mask <out> <err> | cases | run <dir> <k> <mode>"
            );
            std::process::exit(2);
        }
    }
}
