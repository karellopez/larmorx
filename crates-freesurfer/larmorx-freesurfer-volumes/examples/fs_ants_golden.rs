// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases' helpers for `validation/probes/fs-ants/prog.py --golden`:
//!
//!     fs_ants_golden inputs <dir>          writes the inputs into <dir>
//!     fs_ants_golden digest <file>         prints a written file's digest (the test's)
//!     fs_ants_golden mask <out> <err> <dir>  prints two streams masked as the test masks them
//!     fs_ants_golden cases                 the cases: <k> TAB <program> TAB <arguments> TAB <outputs>

#[path = "../tests/ants_golden/common.rs"]
mod common;

use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match (a.get(1).map(String::as_str), a.len()) {
        (Some("inputs"), 3) => common::write_inputs(Path::new(&a[2])),
        (Some("digest"), 3) => println!("{}", common::digest(Path::new(&a[2]))),
        (Some("mask"), 5) => {
            let o = std::fs::read_to_string(&a[2]).expect("a text");
            let e = std::fs::read_to_string(&a[3]).expect("a text");
            print!("{}", common::mask(&o, &e, &a[4]));
        }
        (Some("cases"), 2) => {
            for (k, c) in common::CASES.iter().enumerate() {
                println!(
                    "{k}\t{}\t{}\t{}",
                    c.program,
                    c.args.join(" "),
                    c.outputs.join(" ")
                );
            }
        }
        _ => {
            eprintln!(
                "usage: fs_ants_golden inputs <dir> | digest <file> | mask <out> <err> <dir> | cases"
            );
            std::process::exit(2);
        }
    }
}
