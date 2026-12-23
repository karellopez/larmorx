// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! How recon-all runs a program: in its own process (every program this package has), or as a program
//! of its own, for one that may never be linked with FreeSurfer's code, or one that is not ported and
//! that the user's own FreeSurfer has. Which way a program takes is data ([`APART`]). Several programs
//! side by side ([`side_by_side`]), and the system's commands on files ([`file_command`]).

use std::cell::RefCell;
use std::io::{Read, Write};
use std::process::Stdio;
use std::sync::Arc;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::Sh;

use crate::common::{copy, external};
use crate::registry;

/// The programs that run apart, with the command that has each: another package's program
/// (`docs/licensing.md`), found on the user's `PATH`.
pub const APART: &[(&str, &[&str])] = &[
    ("tkregister2_cmdl", &["larmorx-nc", "freesurfer"]),
    ("talairach_avi", &["larmorx", "freesurfer"]),
];

/// The status a shell gives a program that ended by `SIGABRT`.
const ABORT: u8 = 134;

/// What runs instead of a program: its status and what it prints; `None`: the program itself.
pub type StandIn = Arc<dyn Fn(&Settings, &str, &[String]) -> Option<(u8, Vec<u8>)> + Send + Sync>;

thread_local! {
    static INSTEAD: RefCell<Option<StandIn>> = const { RefCell::new(None) };
}

/// Runs `f` with `stand_in` in the place of the programs of recon-all's steps, in this thread and the ones
/// that run side by side: for the comparison of whole runs with the script's, whose programs are
/// replaced in the same way.
pub fn with_stand_in<T>(stand_in: StandIn, f: impl FnOnce() -> T) -> T {
    let before = INSTEAD.replace(Some(stand_in));
    let done = f();
    INSTEAD.set(before);
    done
}

/// Whether the programs are replaced.
pub fn stand_in() -> bool {
    INSTEAD.with_borrow(Option::is_some)
}

/// Runs `prog`: its two streams, in the order they come, go to `sink` as they come; its status. A
/// fault of the port's own in the program is the program's crash (status 134), never recon-all's end.
pub fn run(sh: &mut Sh, prog: &str, args: &[String], sink: &mut dyn FnMut(&[u8])) -> u8 {
    if let Some(f) = INSTEAD.with_borrow(Clone::clone)
        && let Some((status, text)) = f(&sh.settings(), prog, args)
    {
        sink(&text);
        return status;
    }
    if let Some((_, with)) = APART.iter().find(|(p, _)| *p == prog) {
        return apart(sh, with, prog, args, sink);
    }
    if FILE_COMMANDS.contains(&prog) {
        let (status, text) = aside(sh, |sh| file_command(sh, prog, args).unwrap_or(1));
        sink(&text);
        return status;
    }
    if registry::find(prog).is_none()
        && let (true, path) = sh.which_line(prog)
    {
        let _ = writeln!(
            sh.err,
            "larmorx: {}: {prog} is not ported: {path} runs",
            sh.name
        );
        return apart(sh, &[path.as_str()], "", args, sink);
    }
    sh.run_merged_live(registry::TABLES, prog, args, true, sink)
}

/// Whether recon-all has a way to run `prog`: ported, another package's, or on the user's `PATH`.
pub fn there_is(sh: &mut Sh, prog: &str) -> bool {
    stand_in()
        || registry::find(prog).is_some()
        || APART.iter().any(|(p, _)| *p == prog)
        || FILE_COMMANDS.contains(&prog)
        || sh.which_line(prog).0
}

/// The system's commands the steps use on files.
const FILE_COMMANDS: &[&str] = &["cp", "rm"];

/// `cp [-p] from to` or `rm [-f] names...` (GNU's), its messages on the shell's standard error: its
/// status; `None` for another command.
pub fn file_command(sh: &mut Sh, prog: &str, args: &[String]) -> Option<u8> {
    let (flags, names): (Vec<&String>, Vec<&String>) =
        args.iter().partition(|a| a.starts_with('-'));
    let has = |f: &str| flags.iter().any(|a| *a == f);
    match (prog, &names[..]) {
        ("cp", [from, to]) => Some(copy(sh, from, to, has("-p"))),
        ("rm", names) => {
            let mut status = 0;
            for n in names {
                let there = std::fs::symlink_metadata(sh.path(n)).is_ok();
                if has("-f") {
                    sh.rm_f(n);
                } else {
                    sh.rm(n);
                }
                if std::fs::symlink_metadata(sh.path(n)).is_ok() || !(there || has("-f")) {
                    status = 1;
                }
            }
            Some(status)
        }
        _ => None,
    }
}

/// Runs `f` in a shell like `sh` with its messages kept apart: its status and them.
pub fn aside(sh: &Sh, f: impl FnOnce(&mut Sh) -> u8) -> (u8, Vec<u8>) {
    let mut err = Vec::new();
    let status = f(&mut like(sh, &mut std::io::sink(), &mut err));
    (status, err)
}

/// A shell with the folder, the environment and the threads of `sh`, and streams of its own.
fn like<'a>(sh: &Sh, out: &'a mut dyn Write, err: &'a mut dyn Write) -> Sh<'a> {
    Sh {
        name: sh.name,
        g: Globals::new(sh.g.notices.mode()),
        threads: sh.threads,
        env: sh.env.clone(),
        cwd: sh.cwd.clone(),
        stack: Vec::new(),
        out,
        err,
    }
}

/// The end of one of several commands that ran side by side.
pub struct Ended {
    /// Its number (FreeSurfer prints its process's; here they are threads of one process).
    pub id: usize,
    pub status: u8,
    /// What it printed.
    pub text: Vec<u8>,
    /// larmorx's notices.
    pub notes: Vec<u8>,
}

/// The stack of a program that runs beside others: the main thread's.
const STACK: usize = 8 << 20;

/// Runs the commands side by side, all at once, each with the call's own thread count.
pub fn side_by_side(sh: &Sh, jobs: &[Vec<String>]) -> Vec<Ended> {
    let (name, mode) = (sh.name, sh.g.notices.mode());
    let (threads, env, cwd) = (sh.threads, sh.env.clone(), sh.cwd.clone());
    let one = |k: usize, job: &[String]| {
        let (mut text, mut notes) = (Vec::new(), Vec::new());
        let status = {
            let mut sh = Sh {
                name,
                g: Globals::new(mode),
                threads,
                env: env.clone(),
                cwd: cwd.clone(),
                stack: Vec::new(),
                out: &mut std::io::sink(),
                err: &mut notes,
            };
            match job {
                [] => 0,
                [prog, args @ ..] => run(&mut sh, prog, args, &mut |b| text.extend_from_slice(b)),
            }
        };
        Ended {
            id: k + 1,
            status,
            text,
            notes,
        }
    };
    let one = &one;
    let instead = INSTEAD.with_borrow(Clone::clone);
    std::thread::scope(|scope| {
        let started: Vec<_> = jobs
            .iter()
            .enumerate()
            .map(|(k, job)| {
                let thread = std::thread::Builder::new().stack_size(STACK);
                let instead = instead.clone();
                thread.spawn_scoped(scope, move || {
                    INSTEAD.set(instead);
                    one(k, job)
                })
            })
            .collect();
        let end = |k: usize, why: &str| Ended {
            id: k + 1,
            status: ABORT,
            text: format!("{why}\n").into_bytes(),
            notes: Vec::new(),
        };
        started
            .into_iter()
            .enumerate()
            .map(|(k, t)| match t {
                Ok(t) => t.join().unwrap_or_else(|_| end(k, "Abort")),
                Err(e) => end(k, &e.to_string()),
            })
            .collect()
    })
}

/// [`run`] with everything the program printed.
pub fn output(sh: &mut Sh, prog: &str, args: &[String]) -> (u8, Vec<u8>) {
    let mut bytes = Vec::new();
    let status = run(sh, prog, args, &mut |b| bytes.extend_from_slice(b));
    (status, bytes)
}

fn apart(
    sh: &mut Sh,
    with: &[&str],
    prog: &str,
    args: &[String],
    sink: &mut dyn FnMut(&[u8]),
) -> u8 {
    let started = std::io::pipe().and_then(|(from, to)| {
        let child = external(sh, with[0])
            .args(&with[1..])
            .args(Some(prog).filter(|p| !p.is_empty()))
            .args(args)
            .stdin(Stdio::null())
            .stdout(to.try_clone()?)
            .stderr(to)
            .spawn()?;
        Ok((from, child))
    });
    let Ok((mut from, mut child)) = started else {
        sink(format!("{prog}: Command not found.\n").as_bytes());
        return 1;
    };
    let mut buf = [0u8; 4096];
    while let Ok(n) = from.read(&mut buf) {
        if n == 0 {
            break;
        }
        sink(&buf[..n]);
    }
    match child.wait() {
        Ok(s) => s.code().map_or_else(|| signal(&s), |c| c as u8),
        Err(_) => ABORT,
    }
}

/// The shell's status of a program a signal ended.
fn signal(s: &std::process::ExitStatus) -> u8 {
    #[cfg(unix)]
    if let Some(n) = std::os::unix::process::ExitStatusExt::signal(s) {
        return 128 + n as u8;
    }
    let _ = s;
    ABORT
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::run::{Environment, Program};

    fn faulty(_: &[String], _: &Settings, out: &mut dyn Write, _: &mut dyn Write) -> u8 {
        let _ = writeln!(out, "before");
        panic!("a fault of the port's own");
    }

    /// A panic in a program is its own end: what it printed is kept, the script goes on.
    #[test]
    fn a_fault_is_the_programs_end() {
        let settings = Settings {
            threads: 1,
            mode: UpstreamDefects::Fix,
            env: Environment::default(),
            dir: Some(std::env::temp_dir()),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut sh = Sh::new("test", &settings, &mut out, &mut err);
        let table = [Program {
            name: "faulty",
            run: faulty,
        }];
        let mut got = Vec::new();
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let status = sh.run_merged_live(&[&table], "faulty", &[], true, &mut |b| {
            got.extend_from_slice(b);
        });
        std::panic::set_hook(hook);
        assert_eq!((status, got.as_slice()), (134, &b"before\n"[..]));
        let (status, got) = output(&mut sh, "no-such-program", &[]);
        assert_eq!(status, 1);
        assert_eq!(got, b"no-such-program: Command not found.\n");
    }

    #[test]
    fn a_program_apart_that_is_not_installed() {
        let settings = Settings {
            threads: 1,
            mode: UpstreamDefects::Fix,
            env: Environment::default(),
            dir: Some(std::env::temp_dir()),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut sh = Sh::new("test", &settings, &mut out, &mut err);
        let mut got = Vec::new();
        let status = apart(&mut sh, &["no-such-larmorx"], "x", &[], &mut |b| {
            got.extend_from_slice(b);
        });
        assert_eq!(
            (status, got.as_slice()),
            (1, &b"x: Command not found.\n"[..])
        );
    }
}
