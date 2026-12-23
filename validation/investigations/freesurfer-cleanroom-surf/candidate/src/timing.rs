// SPDX-License-Identifier: Apache-2.0
//! `fs-surf-candidate time <what> <times> <file>`: the fastest of `<times>` calls on one surface file, in milliseconds:
//! `read` (`mris_read`), `contents` (`read_contents`), `counts`, `write` (`mris_write` to `<file>.timing`).

use std::process::ExitCode;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::{Environment, Process};
use larmorx_fs_surf::{read, write};

pub fn run(args: &[String]) -> ExitCode {
    let [what, times, file] = args else {
        eprintln!("usage: fs-surf-candidate time read|contents|counts|write <times> <file>");
        return ExitCode::from(2);
    };
    let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
    let name = file.as_bytes();
    let given = read::mris_read(&mut p, name, true).ok().flatten();
    let Some(given) = given else {
        eprintln!("{file}: not a surface");
        return ExitCode::FAILURE;
    };
    let mut best = f64::INFINITY;
    for _ in 0..times.parse().unwrap_or(1) {
        let t = Instant::now();
        let done = match what.as_str() {
            "read" => read::mris_read(&mut p, name, true).map(|s| s.is_some()),
            "contents" => read::read_contents(&mut p, name).map(|s| s.is_some()),
            "counts" => read::counts(&mut p, name).map(|s| s.is_some()),
            _ => write::mris_write(&mut p, &given, format!("{file}.timing").as_bytes())
                .map(|r| r == 0),
        };
        if done != Ok(true) {
            eprintln!("{what} failed");
            return ExitCode::FAILURE;
        }
        best = best.min(t.elapsed().as_secs_f64());
    }
    println!("{what} {:.3} ms", best * 1000.0);
    ExitCode::SUCCESS
}
