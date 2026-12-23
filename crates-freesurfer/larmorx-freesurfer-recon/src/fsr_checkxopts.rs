// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fsr-checkxopts` (`scripts/fsr-checkxopts`, 46 lines of tcsh, queue item 3.7-10): the check of an
//! expert-options file. `fsr-checkxopts <file>`: status 1 with `ERROR: cannot find <file>` when it
//! does not exist, or `ERROR: multiple occurrences of a command in expert options file <file>` when
//! two of its lines start with the same word (a line that holds `#` anywhere counts for nothing;
//! blank lines count as an empty word, so two of them are an error too, FS-1805: by default they
//! count for nothing); else, or without an argument, status 0 and no message.

use std::io::Write;

use larmorx_core::defects::FS_1805;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Sh, reason};

/// The script's name.
pub const NAME: &str = "fsr-checkxopts";

/// `fsr-checkxopts`' entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    crate::common::run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    match args.first() {
        None => Ok(()),
        Some(file) => check(sh, file),
    }
}

/// The check of `file` (its messages on standard output).
pub fn check(sh: &mut Sh, file: &str) -> Flow {
    sh.check_name("the file", file);
    if !sh.exists(file) {
        sh.say(&format!("ERROR: cannot find {file}"));
        return Err(1);
    }
    let path = sh.path(file);
    let text = if path.is_dir() {
        Err("Is a directory".to_owned())
    } else {
        std::fs::read(&path).map_err(|e| reason(&e))
    };
    let text = match text {
        Ok(t) => String::from_utf8_lossy(&t).into_owned(),
        Err(why) => {
            // the file is read twice
            for _ in 0..2 {
                let _ = writeln!(sh.err, "grep: {file}: {why}");
            }
            return Ok(());
        }
    };
    let mut firsts: Vec<&str> = text
        .split_terminator('\n')
        .filter(|l| !l.contains('#'))
        .map(|l| l.split([' ', '\t']).find(|w| !w.is_empty()).unwrap_or(""))
        .collect();
    firsts.sort_unstable();
    let repeated = |f: &[&str]| f.windows(2).any(|w| w[0] == w[1]);
    let as_read = repeated(&firsts);
    firsts.retain(|w| !w.is_empty());
    let commands = repeated(&firsts);
    if as_read != commands {
        let how = if sh.reproduce() {
            "taken for a repeated command, as in FreeSurfer"
        } else {
            "left out of the check (FreeSurfer takes them for a repeated command and stops)"
        };
        sh.notice(
            &FS_1805,
            format!("{}: the blank lines of {file} {how}", sh.name),
        );
    }
    if if sh.reproduce() { as_read } else { commands } {
        sh.say(&format!(
            "ERROR: multiple occurrences of a command in expert options file {file}"
        ));
        return Err(1);
    }
    Ok(())
}
