// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of this crate's small programs for
//! `validation/probes/fs-classic-small/check.py --golden`: `inputs <dir>` writes the inputs, `cases`
//! lists the cases (the program and its arguments, tab-separated), `text <dir> <status> <stdout>
//! <stderr>` prints a case's golden text from its streams' files and its folder (whose outputs it
//! removes), `run <dir> <fix|reproduce>` the port's.

#[path = "../tests/classic_small_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let read = |p: &str| String::from_utf8_lossy(&std::fs::read(p).expect("a text")).into_owned();
    match (a.get(1).map(String::as_str), a.len()) {
        (Some("inputs"), 3) => common::write_inputs(Path::new(&a[2])),
        (Some("cases"), 2) => {
            for (p, w) in common::CASES {
                println!("{p}\t{}", w.join("\t"));
            }
        }
        (Some("text"), 6) => {
            let status = a[3].parse().expect("a status");
            print!(
                "{}",
                common::text_of(Path::new(&a[2]), status, &read(&a[4]), &read(&a[5]))
            );
        }
        (Some("run"), 4) => {
            let mode = match a[3].as_str() {
                "fix" => UpstreamDefects::Fix,
                _ => UpstreamDefects::Reproduce,
            };
            print!("{}", common::cases_text(Path::new(&a[2]), mode));
        }
        _ => {
            eprintln!(
                "usage: fs_classic_small_golden inputs <dir> | cases | text <dir> <status> <out> <err> | run <dir> <mode>"
            );
            std::process::exit(2);
        }
    }
}
