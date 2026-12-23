// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_place_surface` for `validation/probes/fs-place-surface/prog.py`:
//! `inputs <dir>` writes the inputs, `cases`, `unit-cases` and `placed-cases` list them (number, arguments,
//! outputs; tab-separated), `env` the environment of every run, `digest <file>` prints an output's
//! digest, `mask <stdout> <stderr>` the streams as the golden hash takes them (`unit-mask`: up to
//! the last positioning), `run <dir> <k> <mode>`, `place <dir> <k> <mode>` and `unit <dir> <k> <mode>`
//! run the port's case; `step-cases` lists the time step's cases and `step <mode> <threads> <slow|fast>
//! <case>` runs one in the current folder.

#[path = "../tests/mris_place_surface_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_deform::asynch::Stepper;

fn mode(s: &str) -> UpstreamDefects {
    match s {
        "fix" => UpstreamDefects::Fix,
        _ => UpstreamDefects::Reproduce,
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match (a.get(1).map(String::as_str), a.len()) {
        (Some("inputs"), 3) => common::write_inputs(Path::new(&a[2])),
        (Some("digest"), 3) => println!("{}", common::digest(Path::new(&a[2]))),
        (Some(m @ ("mask" | "unit-mask")), 4) => {
            let read =
                |p: &str| String::from_utf8_lossy(&std::fs::read(p).expect("a text")).into_owned();
            let t = common::mask(&read(&a[2]), &read(&a[3]));
            print!(
                "{}",
                if m == "mask" {
                    t
                } else {
                    common::until_placed(&t)
                }
            );
        }
        (Some("env"), 2) => {
            for (k, v) in common::ENV {
                println!("{k}={v}");
            }
        }
        (Some(which @ ("cases" | "unit-cases" | "placed-cases")), 2) => {
            let cases = match which {
                "cases" => common::cases(),
                "unit-cases" => common::unit_cases(),
                _ => common::placed_cases(),
            };
            for (k, c) in cases.iter().enumerate() {
                println!("{k}\t{}\t{}", c.args.join(" "), c.outputs.join(" "));
            }
        }
        (Some(which @ ("run" | "place")), 5) => {
            let mut cases = match which {
                "run" => common::cases(),
                _ => common::placed_cases(),
            };
            let c = cases.swap_remove(a[3].parse().expect("k"));
            let (status, text) =
                common::run_args(Path::new(&a[2]), &c.args, &c.outputs, mode(&a[4]));
            println!("{status}\n{text}");
        }
        (Some("unit"), 5) => {
            let c = common::unit_cases().swap_remove(a[3].parse().expect("k"));
            let (lines, text) = common::probe_args(Path::new(&a[2]), &c.args, mode(&a[4]));
            print!("{lines}{text}");
        }
        (Some("step-cases"), 2) => {
            for c in common::step_cases() {
                println!("{}", c.args.join(" "));
            }
        }
        // step <mode> <threads> <slow|fast> <surface> <seed> <pinch> <tries> <step>
        (Some("step"), 10) => {
            let threads = a[3].parse().expect("a thread count");
            let here = Path::new(".");
            let (text, counts) = common::step_lines(
                here,
                &a[5..],
                mode(&a[2]),
                threads,
                Stepper::new(a[4] == "slow"),
            );
            print!("{text}");
            eprintln!("{counts:?}");
        }
        _ => {
            eprintln!("usage: see the file");
            std::process::exit(2);
        }
    }
}
