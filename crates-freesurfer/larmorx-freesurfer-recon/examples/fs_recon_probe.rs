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
//!     fs_recon_probe stand-ins                the programs that have a stand-in
//!     fs_recon_probe stand-in <program> ...   plays one (the case's folder is `HOME`)
//!     fs_recon_probe run <set> <k> <dir> <mode>   the port's run of a case with stand-ins in <dir>
//!     fs_recon_probe played <n> <n words> ...     recon-all with the arguments that follow the n words, every
//!                                             program played by the command they are (`recorded.py`)
//!
//!     fs_recon_probe call <dir> <mode> <args>...  recon-all in this process's folder and environment, its
//!                                             programs replaced by the stand-ins of the case in <dir>
//!     fs_recon_probe again <set> <mode> <rounds>  the cases (32 at a time in this process) whose text changes from
//!                                             one round to the next: a case that depends on the clock
//!     fs_recon_probe variables <set> <k> <dir> <mode>   recon-all's variables after its checks
//!     fs_recon_probe variables-text <dump> <dir>      a dump of them, what is not compared left out
//!     fs_recon_probe mask <file> <dir> <uname>          a text with what varies masked
//!
//! `<set>`: `helpers`, `flags`, `calls`, `random`, `records`, `steps`, `volumes`, `runs`, `random-runs`,
//! `surfaces`, `surface-runs`, `random-surfaces`, `last`, `last-runs`, `random-last`, `long`, `long-runs`,
//! `long-names`, `random-long`, `edits`.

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
        "volumes" => cases::volume_cases(),
        "runs" => cases::run_cases(),
        "surfaces" => cases::surface_cases(),
        "surface-runs" => cases::surface_run_cases(),
        "random-runs" => cases::random_run_cases(82),
        "random-surfaces" => cases::random_surface_cases(83),
        "last" => cases::last_cases(),
        "last-runs" => cases::last_run_cases(),
        "random-last" => cases::random_last_cases(84),
        "long" => cases::long_cases(),
        "long-names" => cases::long_name_cases(),
        "long-runs" => cases::long_run_cases(),
        "random-long" => cases::random_long_cases(85),
        "edits" => cases::edit_cases(),
        "sbatch" => cases::sbatch_cases(),
        _ if name.starts_with("random-long:") => {
            cases::random_long_cases(name[12..].parse().expect("a seed"))
        }
        _ if name.starts_with("random-last:") => {
            cases::random_last_cases(name[12..].parse().expect("a seed"))
        }
        // other random runs: random-runs:<seed>, random-surfaces:<seed>
        _ if name.starts_with("random-surfaces:") => {
            cases::random_surface_cases(name[16..].parse().expect("a seed"))
        }
        _ if name.starts_with("random-runs:") => {
            cases::random_run_cases(name[12..].parse().expect("a seed"))
        }
        _ => panic!("no set {name}"),
    }
}

/// recon-all in this process's folder and environment, its programs played by a command.
fn played(player: Vec<String>, args: &[String]) -> u8 {
    use larmorx_freesurfer_core::run::Settings;
    let play = move |s: &Settings, prog: &str, args: &[String]| {
        // recon-all's own look at its volumes, the registration's log, the version checks, and the scripts
        // that begin a base and a longitudinal time point (their programs are recorded, not they)
        let own = [
            "mri_info",
            "cp",
            "rm",
            "ln",
            "mv",
            "extract_talairach_avi_QA.awk",
            "rca-base-init",
            "rca-long-tp-init",
        ];
        if own.contains(&prog) || prog.starts_with("fs-check-") {
            return None;
        }
        let r = std::process::Command::new(&player[0])
            .args(&player[1..])
            .arg(prog)
            .args(args)
            .current_dir(s.dir.as_deref().expect("a folder"))
            .env_clear()
            .envs(s.env.iter().map(|(k, v)| (k.clone(), v.clone())))
            .output()
            .expect("the player");
        let mut text = r.stdout;
        text.extend_from_slice(&r.stderr);
        Some((r.status.code().unwrap_or(134) as u8, text))
    };
    let settings = Settings::of_process(1, larmorx_core::defects::UpstreamDefects::Reproduce);
    let recon = larmorx_freesurfer_recon::recon_all::run;
    larmorx_freesurfer_recon::runner::with_stand_in(std::sync::Arc::new(play), || {
        recon(
            args,
            &settings,
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        )
    })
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
                    "{{\"k\": {k}, \"quick\": {}, \"portable\": {}, \"recorded\": {}, \"stand_in\": {}, \"prog\": {}, \"args\": [{}], \"env\": {{{}}}}}",
                    cases::quick(c, k, all.len()),
                    cases::portable(c),
                    !cases::outside(c),
                    cases::replaced(c),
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
                if cases::quick(c, k, all.len()) && cases::portable(c) && !cases::outside(c) {
                    println!("@@@ {name} {k} {}\n{}", c.args.join(" "), run(c, mode).0);
                }
            }
        }
        ["stand-ins"] => println!(
            "{} {}",
            cases::stand_in::PROGRAMS.join(" "),
            cases::stand_in::LONGITUDINAL.join(" ")
        ),
        ["again", name, mode, rounds] => {
            let mode = if mode == "fix" {
                larmorx_core::defects::UpstreamDefects::Fix
            } else {
                larmorx_core::defects::UpstreamDefects::Reproduce
            };
            let all = set(name);
            let mut first: Vec<String> = Vec::new();
            for round in 0..rounds.parse().expect("a number") {
                let next = std::sync::atomic::AtomicUsize::new(0);
                let texts = std::sync::Mutex::new(vec![String::new(); all.len()]);
                std::thread::scope(|s| {
                    for _ in 0..32 {
                        s.spawn(|| {
                            loop {
                                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                let Some(c) = all.get(k) else { break };
                                let t = cases::run_case(c, mode).0;
                                texts.lock().expect("no fault")[k] = t;
                            }
                        });
                    }
                });
                let texts = texts.into_inner().expect("no fault");
                for (k, (a, b)) in first.iter().zip(&texts).enumerate() {
                    if a != b {
                        println!("CASE {k} {} (round {round})", all[k].args.join(" "));
                        let lines = a.lines().zip(b.lines()).filter(|(x, y)| x != y);
                        for (x, y) in lines.take(3) {
                            println!("- {x}\n+ {y}");
                        }
                    }
                }
                if round == 0 {
                    first = texts;
                }
            }
        }
        ["call", dir, mode, ..] => {
            let mode = if mode == "fix" {
                larmorx_core::defects::UpstreamDefects::Fix
            } else {
                larmorx_core::defects::UpstreamDefects::Reproduce
            };
            larmorx_freesurfer_recon::recon_all::own_process();
            let args: Vec<String> = a[3..].iter().map(|s| (*s).to_owned()).collect();
            let settings = larmorx_freesurfer_core::run::Settings::of_process(1, mode);
            let status = larmorx_freesurfer_recon::runner::with_stand_in(
                cases::player(Path::new(dir)),
                || {
                    larmorx_freesurfer_recon::recon_all::run(
                        &args,
                        &settings,
                        &mut std::io::stdout(),
                        &mut std::io::stderr(),
                    )
                },
            );
            std::process::exit(i32::from(status));
        }
        ["stand-in", prog, ..] => {
            let args: Vec<String> = a[2..].iter().map(|s| (*s).to_owned()).collect();
            let home = std::env::var("HOME").expect("the case's folder");
            let cwd = std::env::current_dir().expect("a folder");
            let call = cases::stand_in::Call {
                case: Path::new(&home),
                cwd: &cwd,
                env: &|k| std::env::var(k).unwrap_or_default(),
                prog,
                args: &args,
            };
            let (status, text) = call.play();
            std::io::Write::write_all(&mut std::io::stdout(), &text).expect("written");
            std::process::exit(i32::from(status));
        }
        ["run", name, k, dir, mode] => {
            let k: usize = k.parse().expect("a number");
            let mode = if mode == "fix" {
                larmorx_core::defects::UpstreamDefects::Fix
            } else {
                larmorx_core::defects::UpstreamDefects::Reproduce
            };
            larmorx_freesurfer_recon::recon_all::own_process();
            let (status, out, err) = cases::run_port(&set(name)[k], Path::new(dir), mode);
            std::io::Write::write_all(&mut std::io::stdout(), &out).expect("written");
            std::io::Write::write_all(&mut std::io::stderr(), &err).expect("written");
            std::process::exit(i32::from(status));
        }
        ["played", n, ..] => {
            let n: usize = n.parse().expect("a number");
            let words: Vec<String> = a[2..].iter().map(|s| (*s).to_owned()).collect();
            let (player, args) = words.split_at(n);
            larmorx_freesurfer_recon::recon_all::own_process();
            std::process::exit(i32::from(played(player.to_vec(), args)));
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
