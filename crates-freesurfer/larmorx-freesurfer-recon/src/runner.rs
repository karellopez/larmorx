// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! How recon-all runs a program: in its own process (every program this package has), or as a program
//! of its own, for one that may never be linked with FreeSurfer's code. Which way a program takes is
//! data ([`APART`]).

use std::io::Read;
use std::process::{Command, Stdio};

use larmorx_freesurfer_volumes::script::Sh;

use crate::registry;

/// The programs that run apart, with the command that has each: another package's program
/// (`docs/licensing.md`), found on the user's `PATH`.
pub const APART: &[(&str, &[&str])] = &[
    ("tkregister2_cmdl", &["larmorx-nc", "freesurfer"]),
    ("talairach_avi", &["larmorx", "freesurfer"]),
];

/// The status a shell gives a program that ended by `SIGABRT`.
const ABORT: u8 = 134;

/// Runs `prog`: its two streams, in the order they come, go to `sink` as they come; its status. A
/// fault of the port's own in the program is the program's crash (status 134), never recon-all's end.
pub fn run(sh: &mut Sh, prog: &str, args: &[String], sink: &mut dyn FnMut(&[u8])) -> u8 {
    match APART.iter().find(|(p, _)| *p == prog) {
        Some((_, with)) => apart(sh, with, prog, args, sink),
        None => sh.run_merged_live(registry::TABLES, prog, args, true, sink),
    }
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
    let env = sh.env.iter().map(|(k, v)| (k.clone(), v.clone()));
    let started = std::io::pipe().and_then(|(from, to)| {
        let child = Command::new(with[0])
            .args(&with[1..])
            .arg(prog)
            .args(args)
            .current_dir(sh.pwd())
            .env_clear()
            .envs(env)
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
        Ok(s) => s.code().map_or(ABORT, |c| c as u8),
        Err(_) => ABORT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::run::{Environment, Program, Settings};
    use std::io::Write;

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
