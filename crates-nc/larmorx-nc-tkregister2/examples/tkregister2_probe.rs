// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! The port's side of the fs-tkregister2 probe (`validation/probes/fs-tkregister2/`):
//!
//!     tkregister2_probe cases | golden-cases        the case lines (`tests/tkregister2/cases.rs`)
//!     tkregister2_probe run <cases> fix|reproduce <folder>
//!                                                   one line per case: the answer, a tab, the
//!                                                   defects noted (comma-separated); each case in
//!                                                   its own `<folder>/case-<k>`, removed after it

#[path = "../tests/tkregister2/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => cases::all_cases().iter().for_each(|l| println!("{l}")),
        Some("golden-cases") => cases::golden_cases().iter().for_each(|l| println!("{l}")),
        Some("run") if args.len() == 5 => {
            let mode = if args[3] == "fix" {
                UpstreamDefects::Fix
            } else {
                UpstreamDefects::Reproduce
            };
            let root = std::path::Path::new(&args[4]);
            let text = std::fs::read_to_string(&args[2]).expect("cases");
            for (k, l) in text.lines().enumerate() {
                let dir = root.join(format!("case-{k}"));
                std::fs::create_dir_all(&dir).expect("a folder");
                let (text, ids) = cases::run_line_in(l, mode, &dir);
                std::fs::remove_dir_all(&dir).expect("the case's folder removed");
                println!("{text}\t{}", ids.join(","));
            }
        }
        _ => {
            eprintln!(
                "usage: tkregister2_probe cases | golden-cases | run <cases> fix|reproduce <folder>"
            );
            std::process::exit(2);
        }
    }
}
