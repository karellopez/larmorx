// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fsr-getxopts` (`scripts/fsr-getxopts`, 80 lines of tcsh, queue item 3.5-35): the expert options of
//! one program. `fsr-getxopts <key> <file> [<file> ...]` prints, on one line, the words after `<key>`
//! on every line whose first word is `<key>`, file after file, one blank between them (an empty line
//! when there are none); a line that holds `#` anywhere counts for nothing. A file that does not exist
//! ends it (`ERROR: cannot find <file>`, status 1); fewer than two arguments print nothing.
//!
//! The first word is compared as awk compares it: as numbers when both are numbers (`1.0` is `01`).
//! What tcsh does to an option's own text when the script keeps it (braces, `~`, `=N` expanded, a
//! backslash sequence in the printed line, an only option `-n`, which its `echo` takes for its own)
//! is reproduced; by default the options are printed as written (FS-1277, FS-1278; for the scripts
//! that take the options from it FS-1835).

use std::io::Write;

use larmorx_core::defects::{FS_1277, FS_1835};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh::{Shell, split_output};
use larmorx_freesurfer_volumes::script::{Flow, Sh};

/// The script's name.
pub const NAME: &str = "fsr-getxopts";

/// `fsr-getxopts`' entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    if args.len() < 2 {
        return Ok(());
    }
    for a in args {
        sh.check_name("the argument", a);
    }
    let words = found(sh, &args[0], &args[1..])?;
    sh.say(&words.join(" "));
    Ok(())
}

/// Whether awk takes the word for a number, and its value.
fn number(w: &str) -> Option<f64> {
    let plain = w
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'));
    if plain { w.parse().ok() } else { None }
}

/// What a script takes from `` `fsr-getxopts key files` ``: the options of `key`, a word each, as the
/// line passes through the script's `echo`. An only option `-n` is lost there (FS-1835: given by
/// default).
pub fn options(sh: &mut Sh, key: &str, files: &[String]) -> Flow<Vec<String>> {
    let all = found(sh, key, files)?;
    if all == ["-n"] {
        let how = if sh.reproduce() {
            "is lost, as in FreeSurfer"
        } else {
            "is given (FreeSurfer's fsr-getxopts loses it)"
        };
        sh.notice(
            &FS_1835,
            format!("{NAME}: the only option of {key}, -n, {how}"),
        );
        return Ok(if sh.reproduce() { Vec::new() } else { all });
    }
    let line = sh.echo_bytes(&[all.join(" ")]);
    Ok(if sh.reproduce() {
        split_output(&String::from_utf8_lossy(&line))
    } else {
        all
    })
}

/// The options of `key` in `files`, a word each.
fn found(sh: &mut Sh, key: &str, files: &[String]) -> Flow<Vec<String>> {
    let mut all = Vec::new();
    for file in files {
        if !sh.exists(file) {
            sh.say(&format!("ERROR: cannot find {file}"));
            return Err(1);
        }
        let (_, text) = sh.cat(file);
        let text = String::from_utf8_lossy(&text).into_owned();
        let mut found = Vec::new();
        for line in text.split('\n').filter(|l| !l.contains('#')) {
            let w = split_output(line);
            let is = w.first().is_some_and(|f| {
                f == key || matches!((number(f), number(key)), (Some(a), Some(b)) if a == b)
            });
            if is {
                found.extend(w);
            }
        }
        all.extend(kept(sh, found)?.into_iter().skip(1));
    }
    Ok(all)
}

/// The words as `set` keeps them: braces, `~` and `=N` expanded (FS-1277), by default as written.
fn kept(sh: &mut Sh, found: Vec<String>) -> Flow<Vec<String>> {
    let read = {
        let shell = Shell {
            env: &sh.env,
            cwd: sh.cwd.clone(),
            stack: Vec::new(),
        };
        let one = |w: &String| shell.expand_piece_with(w, false).map(|x| x.0);
        found.iter().map(one).collect::<Result<Vec<_>, _>>()
    };
    let read = match read {
        Ok(ws) => ws.concat(),
        Err(f) => {
            note(sh, &found.join(" "));
            if sh.reproduce() {
                let _ = sh.err.write_all(f.stderr.as_bytes());
                return Err(1);
            }
            return Ok(found);
        }
    };
    if read == found {
        return Ok(found);
    }
    note(sh, &found.join(" "));
    Ok(if sh.reproduce() { read } else { found })
}

fn note(sh: &mut Sh, line: &str) {
    let how = if sh.reproduce() {
        "read again as shell words, as in FreeSurfer"
    } else {
        "given as written (FreeSurfer's tcsh expands their braces, ~ and =N)"
    };
    sh.notice(&FS_1277, format!("{NAME}: the options '{line}' {how}"));
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn numbers_as_awk_takes_them() {
        assert_eq!(number("01"), number("1.0"));
        assert!(number("inf").is_none() && number("mri_x").is_none() && number("-").is_none());
    }
}
