// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `defect2seg` for `validation/probes/fs-defect2seg/prog.py`: `inputs <dir>`
//! writes the inputs, `cases` lists the cases (one JSON object a line: `k`, `args`, `env`, the
//! environment's changes, `null` for a variable unset), `env <dir> <k>` prints the case's
//! environment (`NAME=value` lines), `outcome <in> <dir> <status> <out> <err> <uname> <bin>` the
//! canonical text of a run in `<dir>` (a copy of `<in>`), `run <root> <k> <mode> <threads>` the
//! port's canonical text of case `k` (inputs in `<root>/in`).

#[path = "../tests/defect2seg_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match (a.get(1).map(String::as_str), a.len()) {
        (Some("inputs"), 3) => common::write_inputs(Path::new(&a[2])),
        (Some("cases"), 2) => {
            for (k, c) in common::cases().iter().enumerate() {
                let args: Vec<String> = c.args.iter().map(|w| json_str(w)).collect();
                let env: Vec<String> = c
                    .env
                    .iter()
                    .map(|(n, v)| {
                        format!(
                            "[{}, {}]",
                            json_str(n),
                            v.map_or("null".to_owned(), json_str)
                        )
                    })
                    .collect();
                println!(
                    "{{\"k\": {k}, \"args\": [{}], \"env\": [{}]}}",
                    args.join(", "),
                    env.join(", ")
                );
            }
        }
        (Some("env"), 4) => {
            let k: usize = a[3].parse().expect("k");
            let case = common::cases().swap_remove(k);
            let env = common::case_env(Path::new(&a[2]), &case);
            for (n, v) in env.iter() {
                println!("{}={}", n.to_string_lossy(), v.to_string_lossy());
            }
        }
        (Some("outcome"), 9) => {
            let inputs = common::input_digests(Path::new(&a[2]));
            let status: u8 = a[4].parse().expect("a status");
            let out = std::fs::read(&a[5]).expect("the output");
            let err = std::fs::read(&a[6]).expect("the errors");
            print!(
                "{}",
                common::outcome(Path::new(&a[3]), &inputs, status, &out, &err, &a[7], &a[8])
            );
        }
        (Some("run"), 6) => {
            let root = Path::new(&a[2]);
            let inputs = common::input_digests(&root.join("in"));
            let k: usize = a[3].parse().expect("k");
            let mode = match a[4].as_str() {
                "fix" => UpstreamDefects::Fix,
                _ => UpstreamDefects::Reproduce,
            };
            let threads: usize = a[5].parse().expect("threads");
            print!("{}", common::run_case(root, &inputs, k, mode, threads));
        }
        _ => {
            eprintln!(
                "usage: fs_defect2seg_golden inputs <dir> | cases | env <dir> <k> | outcome <in> <dir> <status> <out> <err> <uname> <bin> | run <root> <k> <mode> <threads>"
            );
            std::process::exit(2);
        }
    }
}
