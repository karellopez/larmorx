// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fs-check-os` (`scripts/fs-check-os`, 210 lines of tcsh, queue item 3.7-13): whether this system
//! is one a study allows. `fs-check-os --check [--v] [--sd <folder>]`: status 1 when
//! `$SUBJECTS_DIR/fs-allowed-os.txt` exists and none of its words is this system's name, else 0; no
//! message without `--v`. `--get` prints the name: `/etc/os-release`'s `PRETTY_NAME` without
//! quotes and brackets, its blanks as dashes (`Ubuntu-22.04.4-LTS`); a system without that file
//! (macOS, Windows) has an empty name, which no list holds. `--no-check` (or `FS_CHECK_OS` 0):
//! always 0.
//!
//! Without `--check` and `FS_CHECK_OS` the script ends with `setenv: Too many arguments.`, status 1
//! (FS-1806; by default it does the check, as its help says).

use std::io::Write;

use larmorx_core::defects::FS_1806;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh::split_output;
use larmorx_freesurfer_volumes::script::{Flow, Sh, reason};

use crate::common::{asks_for, next_arg, raw, words_of};

/// The script's name.
pub const NAME: &str = "fs-check-os";
/// The text after `BEGINHELP` in the script.
const HELP: &str = include_str!("fs-check-os.help.txt");
const OS_RELEASE: &str = "/etc/os-release";

/// `fs-check-os`' entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    crate::common::run_script(NAME, args, settings, out, err, main)
}

/// This system's name (`fs-check-os --get`), with grep's message when the system has no
/// `/etc/os-release`.
pub fn os_name(sh: &mut Sh) -> String {
    let text = match std::fs::read_to_string(OS_RELEASE) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(sh.err, "grep: {OS_RELEASE}: {}", reason(&e));
            return String::new();
        }
    };
    let lines: Vec<String> = text
        .lines()
        .filter(|l| l.contains("PRETTY_NAME"))
        .map(|l| {
            l.replace("PRETTY_NAME=", "")
                .replace(['"', '(', ')'], "")
                .replace(' ', "-")
        })
        .collect();
    split_output(&lines.join("\n")).join(" ")
}

fn usage(sh: &mut Sh, help: bool) -> Flow {
    raw(
        sh,
        "\nfs-check-os (checks against SUBJECTS_DIR/fs-allowed-os.txt)\n --check : do the check\n \
         --get : get the current OS string (removes spaces and parentheses)\n --v : turn on \
         verbosity\n --no-check : setenv FS_CHECK_OS 0\n --sd SUBJECTS_DIR\n --debug\n --help\n\n",
    );
    if help {
        raw(sh, "$Id$\n");
        raw(sh, HELP);
    }
    Err(1)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    sh.var_or_stop("FREESURFER_HOME")?;
    if args.is_empty() {
        return usage(sh, false);
    }
    if asks_for(sh, args, "-help") {
        return usage(sh, true);
    }
    if asks_for(sh, args, "-version") {
        raw(sh, "$Id$\n");
        return Ok(());
    }
    for a in args {
        sh.check_name("the argument", a);
    }
    let mut verbose = false;
    let mut k = 0;
    while k < args.len() {
        let flag = args[k].clone();
        k += 1;
        match flag.as_str() {
            "--v" => verbose = true,
            "--get" => {
                let name = os_name(sh);
                sh.say(&name);
                return Ok(());
            }
            "--check" => sh.env.set("FS_CHECK_OS", "1"),
            "--no-check" => sh.env.set("FS_CHECK_OS", "0"),
            "--sd" => {
                let d = next_arg(sh, args, &mut k, &flag)?;
                sh.env.set("SUBJECTS_DIR", d);
            }
            "--debug" => crate::common::trace_note(sh),
            _ => {
                sh.say(&format!("ERROR: Flag {flag} unrecognized."));
                sh.echo(args);
                return Err(1);
            }
        }
    }
    let Some(subjects) = sh.var("SUBJECTS_DIR") else {
        sh.say("ERROR: SUBJETS_DIR not defined");
        return Err(1);
    };
    check(sh, &subjects, verbose)
}

/// The check itself, its answer the status.
fn check(sh: &mut Sh, subjects: &str, verbose: bool) -> Flow {
    let wanted = match sh.var("FS_CHECK_OS") {
        Some(v) => v,
        None if sh.reproduce() => {
            sh.notice(
                &FS_1806,
                format!("{NAME}: neither --check nor FS_CHECK_OS: ends as in FreeSurfer"),
            );
            return sh.stop("setenv: Too many arguments.");
        }
        None => {
            sh.notice(
                &FS_1806,
                format!("{NAME}: neither --check nor FS_CHECK_OS: the check is made (FreeSurfer stops with 'setenv: Too many arguments.')"),
            );
            "1".to_owned()
        }
    };
    if !crate::common::truth(sh, &wanted)? {
        if verbose {
            sh.say("Exiting with 0 because FS_CHECK_OS is 0");
        }
        return Ok(());
    }
    let list = format!("{subjects}/fs-allowed-os.txt");
    if !sh.exists(&list) {
        if verbose {
            sh.say(&format!("Exiting with 0 because {list} does not exist"));
        }
        return Ok(());
    }
    let now = os_name(sh);
    if verbose {
        sh.say(&format!("Current OS is {now}"));
        sh.say("Allowable OSs are:");
        let (_, text) = sh.cat(&list);
        let _ = sh.out.write_all(&text);
    }
    if words_of(sh, &list).iter().any(|w| *w == now) {
        if verbose {
            sh.say(&format!("Exiting with 0 because found a match to {now}"));
        }
        return Ok(());
    }
    if verbose {
        sh.say(&format!(
            "Exiting with 1 because could not find a match to {now}"
        ));
    }
    Err(1)
}
