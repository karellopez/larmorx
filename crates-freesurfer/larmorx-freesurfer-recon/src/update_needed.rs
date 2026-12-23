// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `UpdateNeeded` (`scripts/UpdateNeeded`, 41 lines of csh, queue item 3.7-11): whether a file must
//! be made again. `UpdateNeeded <target> <source> [<source> ...]` prints `1` when the target does
//! not exist or a source's modification time is later than the target's (nanoseconds, as
//! coreutils' `test -nt`), else `0`; status 0. The sources are looked at in order until one is
//! newer: one that does not exist prints `1` with status 1. Fewer than two arguments: its usage
//! line, status 1.

use std::io::Write;

use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Sh};

/// The script's name.
pub const NAME: &str = "UpdateNeeded";

/// `UpdateNeeded`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    crate::common::run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    if args.len() < 2 {
        sh.say("UpdateNeeded TargetFile SourceFile <SourceFile2 ...> ");
        return Err(1);
    }
    for a in args {
        sh.check_name("the file", a);
    }
    let (answer, status) = sh.update_needed(&args[0], &args[1..]);
    sh.say(&answer);
    if status == 0 { Ok(()) } else { Err(status) }
}
