// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What this crate's scripts share: how they end, how they read `-help` and `-version`, the lines
//! they copy to a log.

use std::io::Write;

use larmorx_core::defects::FS_1274;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh, reason};

/// Runs a script's `main` in its shell: its status, its notices last.
pub fn run_script(
    name: &'static str,
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
    main: impl FnOnce(&mut Sh, &[String]) -> Flow,
) -> u8 {
    let mut sh = Sh::new(name, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

/// Whether the script takes its arguments for a call of `-help` (or `-version`): FreeSurfer's
/// scripts look for the text anywhere in them (FS-1274); by default only the argument itself, with
/// one or two dashes, counts.
pub fn asks_for(sh: &mut Sh, args: &[String], what: &str) -> bool {
    let anywhere = args.iter().any(|a| a.contains(what));
    let itself = args
        .iter()
        .any(|a| a == what || a.strip_prefix('-') == Some(what));
    if anywhere != itself {
        let arg = args.iter().find(|a| a.contains(what)).cloned();
        let how = if sh.reproduce() {
            format!("read as {what}, as in FreeSurfer")
        } else {
            format!("read as given (FreeSurfer takes it for {what})")
        };
        let detail = format!(
            "{}: the argument '{}' {how}",
            sh.name,
            arg.unwrap_or_default()
        );
        sh.notice(&FS_1274, detail);
    }
    if sh.reproduce() { anywhere } else { itself }
}

/// `text` as it is, to standard output (the script's own `\n` in an `echo`).
pub fn raw(sh: &mut Sh, text: &str) {
    let _ = sh.out.write_all(text.as_bytes());
}

/// `... | tee -a $LF` of the script's own text (a new line added).
pub fn tee_line(sh: &mut Sh, lf: &Log, line: &str) {
    sh.tee(lf, format!("{line}\n").as_bytes());
}

/// `$argv[1]; shift`, or the script's message when no argument is left.
pub fn next_arg(sh: &mut Sh, args: &[String], k: &mut usize, flag: &str) -> Flow<String> {
    match args.get(*k) {
        Some(a) => {
            *k += 1;
            Ok(a.clone())
        }
        None => {
            sh.say(&format!("ERROR: flag {flag} requires one argument"));
            Err(1)
        }
    }
}

/// The words of a file (`` `cat file` ``), with cat's message when it cannot be read.
pub fn words_of(sh: &mut Sh, file: &str) -> Vec<String> {
    let (_, text) = sh.cat(file);
    larmorx_freesurfer_volumes::csh::split_output(&String::from_utf8_lossy(&text))
}

/// `--debug` (tcsh's `verbose` and `echo`; recon-all's `-debug`, `-verbose`, `-echo`): FreeSurfer's trace of its own lines on standard error
/// is not reproduced.
pub fn trace_note(sh: &mut Sh) {
    let _ = writeln!(
        sh.err,
        "larmorx: {}: the script's trace of its own lines is not reproduced",
        sh.name
    );
}

/// A variable in a condition (`if($V)`): an empty value and 0 are false, another number is true,
/// anything else ends the script as tcsh does.
pub fn truth(sh: &mut Sh, value: &str) -> Flow<bool> {
    if value.is_empty() {
        return Ok(false);
    }
    match value.parse::<i64>() {
        Ok(n) => Ok(n != 0),
        Err(_) => sh.stop("if: Expression Syntax."),
    }
}

/// `... > file`: tcsh's `<name>: <reason>.` and the end of the script when it cannot be written.
pub fn write_file(sh: &mut Sh, file: &str, text: &str) -> Flow {
    if file == "/dev/null" {
        return Ok(());
    }
    match std::fs::write(sh.path(file), text) {
        Ok(()) => Ok(()),
        Err(e) => {
            let r = reason(&e);
            sh.stop(&format!("{file}: {r}."))
        }
    }
}

/// `cp from to` (GNU cp, one file): its message and status 1 when it fails.
pub fn cp(sh: &mut Sh, from: &str, to: &str) -> u8 {
    copy(sh, from, to, false)
}

/// [`cp`]; `times`: `-p`, the copy keeps the file's times.
pub fn copy(sh: &mut Sh, from: &str, to: &str, times: bool) -> u8 {
    let (src, dst) = (sh.path(from), sh.path(to));
    let why = match std::fs::metadata(&src) {
        Err(e) => format!("cannot stat '{from}': {}", reason(&e)),
        Ok(m) if m.is_dir() => format!("-r not specified; omitting directory '{from}'"),
        Ok(m) => match std::fs::File::open(&src) {
            Err(e) => format!("cannot open '{from}' for reading: {}", reason(&e)),
            Ok(mut r) => {
                let mut new = std::fs::OpenOptions::new();
                new.write(true).create(true).truncate(true);
                #[cfg(unix)]
                {
                    // a new file gets the mode of the old one, as far as the mask allows
                    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
                    new.mode(m.permissions().mode() & 0o777);
                }
                let done = new.open(&dst).and_then(|mut w| {
                    std::io::copy(&mut r, &mut w)?;
                    if times {
                        w.set_modified(m.modified()?)?;
                    }
                    Ok(())
                });
                match done {
                    Ok(()) => return 0,
                    Err(e) => format!("cannot create regular file '{to}': {}", reason(&e)),
                }
            }
        },
    };
    let _ = writeln!(sh.err, "cp: {why}");
    1
}

/// A program of the system's (`id`, `free`, `ls`, `mail`), as the script would start it: its environment
/// and its folder.
pub fn external(sh: &Sh, prog: &str) -> std::process::Command {
    let mut c = std::process::Command::new(prog);
    c.current_dir(sh.pwd())
        .env_clear()
        .envs(sh.env.iter().map(|(k, v)| (k.clone(), v.clone())));
    c
}

/// `/tmp`, or where the system keeps temporary files when it has no such folder (Windows).
pub fn tmp_dir(sh: &Sh) -> String {
    if cfg!(windows) {
        ["TMP", "TEMP"]
            .iter()
            .find_map(|v| sh.var(v))
            .unwrap_or_else(|| std::env::temp_dir().to_string_lossy().into_owned())
    } else {
        "/tmp".to_owned()
    }
}
