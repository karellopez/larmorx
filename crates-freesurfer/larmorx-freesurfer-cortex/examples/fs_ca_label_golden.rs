// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_ca_label` for `validation/probes/fs-ca-label/golden.py`: `inputs <dir>`
//! writes the inputs, `cases` lists the cases (the arguments, tab-separated), `text <dir> <status>
//! <stdout> <stderr>` prints a case's golden text from its streams' files and its folder (whose
//! outputs it removes), `run <dir> <fix|reproduce>` the port's.

#[path = "../tests/mris_ca_label_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let read = |p: &str| String::from_utf8_lossy(&std::fs::read(p).expect("a text")).into_owned();
    match (a.get(1).map(String::as_str), a.len()) {
        (Some("inputs"), 3) => common::write_inputs(Path::new(&a[2])),
        (Some("cases"), 2) => {
            for w in common::CASES {
                println!("{}", w.join("\t"));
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
            print!("{}", common::cases_text(Path::new(&a[2]), mode, 1));
        }
        _ => {
            eprintln!(
                "usage: fs_ca_label_golden inputs <dir> | cases | text <dir> <status> <out> <err> | run <dir> <mode>"
            );
            std::process::exit(2);
        }
    }
}
