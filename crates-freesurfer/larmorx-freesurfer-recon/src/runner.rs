// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! How recon-all runs a program: in its own process (every program this package has), or as a program
//! of its own, for one that may never be linked with FreeSurfer's code. Which way a program takes is
//! data ([`APART`]).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::Command;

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

/// A program's status and its two streams, in the order they came.
pub fn run(sh: &mut Sh, prog: &str, args: &[String]) -> (u8, Vec<u8>) {
    if let Some((_, with)) = APART.iter().find(|(p, _)| *p == prog) {
        return apart(sh, with, prog, args);
    }
    let done = catch_unwind(AssertUnwindSafe(|| {
        sh.run_merged_in(registry::TABLES, prog, args)
    }));
    // a fault of the port's own is the program's crash, never recon-all's end
    done.unwrap_or((ABORT, b"Abort\n".to_vec()))
}

fn apart(sh: &mut Sh, with: &[&str], prog: &str, args: &[String]) -> (u8, Vec<u8>) {
    let env = sh.env.iter().map(|(k, v)| (k.clone(), v.clone()));
    let out = Command::new(with[0])
        .args(&with[1..])
        .arg(prog)
        .args(args)
        .current_dir(sh.pwd())
        .env_clear()
        .envs(env)
        .output();
    match out {
        Ok(mut o) => {
            o.stdout.append(&mut o.stderr);
            (o.status.code().map_or(ABORT, |c| c as u8), o.stdout)
        }
        Err(_) => (1, format!("{prog}: Command not found.\n").into_bytes()),
    }
}
