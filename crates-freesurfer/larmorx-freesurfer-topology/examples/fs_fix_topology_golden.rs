// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_fix_topology` for `validation/probes/fs-fix-topology/prog.py`: the
//! inputs, the cases, the environment, the masking of the streams and the outputs' digests, as
//! `tests/mris_fix_topology_golden.rs` takes them.

#[path = "../tests/mris_fix_topology_golden/common.rs"]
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
        (
            Some(
                which
                @ ("cases" | "crossing-cases" | "extra-cases" | "greedy-cases" | "save-cases"),
            ),
            2,
        ) => {
            let cases = match which {
                "cases" => common::cases(),
                "crossing-cases" => common::crossing_cases(),
                "greedy-cases" => common::greedy_cases(),
                "save-cases" => common::save_cases(),
                _ => common::extra_cases(),
            };
            for (k, c) in cases.iter().enumerate() {
                println!("{k}\t{}\t{}", c.args.join(" "), c.outputs.join(" "));
            }
        }
        (Some("digests"), 3) => {
            let d = Path::new(&a[2]);
            println!(
                "reproduce {}",
                common::cases_digest(d, UpstreamDefects::Reproduce, None)
            );
            println!(
                "fix {}",
                common::cases_digest(d, UpstreamDefects::Fix, None)
            );
        }
        _ => {
            eprintln!(
                "usage: fs_fix_topology_golden inputs <dir> | digest <file> | mask <out> <err> | env | cases | crossing-cases | extra-cases | greedy-cases | save-cases | digests <dir>"
            );
            std::process::exit(2);
        }
    }
}
