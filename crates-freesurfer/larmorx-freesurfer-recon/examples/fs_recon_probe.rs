// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's cases for `validation/probes/fs-recon-all/check.py`:
//!
//!     fs_recon_probe cases <set>              one JSON object per line: k, prog, args, env
//!     fs_recon_probe inputs <set> <k> <dir>   writes the case's fixture into <dir>
//!     fs_recon_probe outcome <dir> <status> <out> <err> <uname>   a run's canonical text
//!     fs_recon_probe port <set> <k> <mode>    the text of the recorded test's run of a case
//!     fs_recon_probe texts <set> <mode>       the same for the quick cases every system runs
//!     fs_recon_probe notices <err>            the defects a port's run names (and UNMODELLED)
//!
//!     fs_recon_probe variables <set> <k> <dir> <mode>   recon-all's variables after its checks
//!     fs_recon_probe variables-text <dump> <dir>      a dump of them, what is not compared left out
//!     fs_recon_probe mask <file> <dir> <uname>          a text with what varies masked
//!
//! `<set>`: `helpers`, `flags`, `calls`, `random`, `records`, `steps`.

#[path = "../tests/fs_recon/cases.rs"]
mod cases;

use std::path::Path;

fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn set(name: &str) -> Vec<cases::Case> {
    match name {
        "helpers" => cases::helper_cases(),
        "flags" => cases::flag_cases(),
        "calls" => cases::call_cases(),
        "random" => cases::random_cases(),
        "records" => cases::record_cases(),
        "steps" => cases::step_cases(),
        _ => panic!("no set {name}"),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let read = |p: &str| std::fs::read(p).expect("a file");
    match a[..] {
        ["cases", name] => {
            let all = set(name);
            for (k, c) in all.iter().enumerate() {
                let args: Vec<String> = c.args.iter().map(|s| json(s)).collect();
                let env: Vec<String> = cases::env_of(c, Path::new("<D>"))
                    .iter()
                    .map(|(k, v)| format!("{}: {}", json(k), json(v)))
                    .collect();
                println!(
                    "{{\"k\": {k}, \"quick\": {}, \"portable\": {}, \"recorded\": {}, \"prog\": {}, \"args\": [{}], \"env\": {{{}}}}}",
                    cases::quick(k, all.len()),
                    cases::portable(c),
                    !cases::outside(c),
                    json(c.prog),
                    args.join(", "),
                    env.join(", ")
                );
            }
        }
        ["inputs", name, k, dir] => {
            let k: usize = k.parse().expect("a number");
            cases::write_fixture(Path::new(dir), &set(name)[k]);
        }
        ["outcome", dir, status, out, err, uname] => {
            let status = status.parse().expect("a status");
            let t = cases::outcome(Path::new(dir), status, &read(out), &read(err), uname);
            print!("{t}");
        }
        ["variables", name, k, dir, mode] => {
            let k: usize = k.parse().expect("a number");
            let mode = if mode == "fix" {
                larmorx_core::defects::UpstreamDefects::Fix
            } else {
                larmorx_core::defects::UpstreamDefects::Reproduce
            };
            let (status, out, err, vars) =
                cases::run_variables(&set(name)[k], Path::new(dir), mode);
            std::fs::write(format!("{dir}/../out"), out).expect("written");
            std::fs::write(format!("{dir}/../err"), err).expect("written");
            std::fs::write(format!("{dir}/../vars"), vars).expect("written");
            println!("{status}");
        }
        ["variables-text", file, dir] => {
            let dump = String::from_utf8_lossy(&read(file)).into_owned();
            print!("{}", cases::variables_text(&dump, Path::new(dir)));
        }
        ["mask", file, dir, uname] => print!("{}", cases::mask(&read(file), Path::new(dir), uname)),
        ["port", name, k, mode] => {
            let k: usize = k.parse().expect("a number");
            let mode = if mode == "fix" {
                larmorx_core::defects::UpstreamDefects::Fix
            } else {
                larmorx_core::defects::UpstreamDefects::Reproduce
            };
            print!("{}", cases::run_case(&set(name)[k], mode).0);
        }
        ["texts", name, mode] => {
            let mode = if mode == "fix" {
                larmorx_core::defects::UpstreamDefects::Fix
            } else {
                larmorx_core::defects::UpstreamDefects::Reproduce
            };
            let run: fn(&cases::Case, _) -> (String, Vec<String>) =
                if ["calls", "flags", "random"].contains(&name) {
                    cases::variables_case
                } else {
                    cases::run_case
                };
            let all = set(name);
            for (k, c) in all.iter().enumerate() {
                if cases::quick(k, all.len()) && cases::portable(c) && !cases::outside(c) {
                    println!("@@@ {name} {k} {}\n{}", c.args.join(" "), run(c, mode).0);
                }
            }
        }
        ["notices", err] => println!("{}", cases::notices(&read(err)).join(" ")),
        _ => {
            eprintln!(
                "usage: fs_recon_probe cases <set> | inputs <set> <k> <dir> | outcome ... | notices <err>"
            );
            std::process::exit(2);
        }
    }
}
