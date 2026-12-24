// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The scripts of the longitudinal stream's start (queue item 3.7-06): [`rca_long_tp_init`] (a time point seen
//! from its base: `recon-all -long`), [`longmc`] (its images in the base's space), [`rca_base_init`] (the base
//! made from its time points: `recon-all -base`), [`mri_add_new_tp`] (a time point added to a finished base:
//! `recon-all -long ... -addtp`), [`make_upright`] (the base of a single time point) and [`fname2stem`].
//!
//! What they share is here: their log's head, lines and commands whose output goes into several files at
//! once (`|& tee -a a |& tee -a b`), a program run with its own two streams (`eval $cmd`).

pub mod fname2stem;
pub mod longmc;
pub mod make_upright;
pub mod mri_add_new_tp;
pub mod rca_base_init;
pub mod rca_long_tp_init;

use std::io::Write;
use std::path::{Path, PathBuf};

use larmorx_core::defects::{FS_1279, FS_1280, FS_1835, FS_1837, FS_2080};
use larmorx_freesurfer_volumes::csh::split_output;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh, canonical, reason};
use larmorx_freesurfer_volumes::seg2cc::main::dollar0;

use crate::recon_all::getxopts;
use crate::runner;

/// A script's words.
pub(crate) fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

/// `` `basename name` `` as the script keeps it (a flag in a name's place: `basename`'s message, nothing kept).
pub(crate) fn base_name(sh: &mut Sh, name: &str) -> String {
    let flag = name.strip_prefix('-').and_then(|f| f.chars().next());
    if let Some(c) = flag.filter(|c| *c != '-') {
        let why = if c == 's' {
            "option requires an argument"
        } else {
            "invalid option"
        };
        let _ = write!(
            sh.err,
            "basename: {why} -- '{c}'\nTry 'basename --help' for more information.\n"
        );
        return String::new();
    }
    split_output(&larmorx_freesurfer_volumes::csh::basename(name)).join(" ")
}

/// `-sd folder`: FreeSurfer's `setenv SUBJECTS_DIR = folder` has a word too many and ends the script.
pub(crate) fn subjects_dir(sh: &mut Sh, folder: &str) -> Flow {
    let name = sh.name;
    if sh.reproduce() {
        sh.notice(
            &FS_1837,
            format!("{name}: -sd ends the script (with status 0), as in FreeSurfer"),
        );
        let _ = writeln!(sh.err, "setenv: Too many arguments.");
        return Err(0);
    }
    sh.notice(
        &FS_1837,
        format!("{name}: -sd {folder} taken (FreeSurfer's script stops there)"),
    );
    sh.env.set("SUBJECTS_DIR", folder);
    Ok(())
}

/// The script's test of a subject it never set: tcsh's own message instead of the script's.
pub(crate) fn no_subject<T>(sh: &mut Sh, own: &str) -> Flow<T> {
    let name = sh.name;
    if sh.reproduce() {
        sh.notice(
            &FS_2080,
            format!("{name}: without a subject the shell's message, as in FreeSurfer"),
        );
        return sh.stop("subjid: Undefined variable.");
    }
    sh.notice(
        &FS_2080,
        format!(
            "{name}: without a subject the script's own message (FreeSurfer prints the shell's)"
        ),
    );
    sh.say(own);
    Err(1)
}

/// The subjects' folder with an absolute name when the script leaves the folder it started in.
pub(crate) fn subjects(sh: &mut Sh) -> Flow<String> {
    let sd = sh.var_or_stop("SUBJECTS_DIR")?;
    sh.check_name("SUBJECTS_DIR", &sd);
    if Path::new(&sd).is_absolute() || sd.starts_with('/') {
        return Ok(sd);
    }
    let name = sh.name;
    if sh.reproduce() {
        sh.notice(
            &FS_1280,
            format!("{name}: the relative SUBJECTS_DIR read again from inside the subject, as in FreeSurfer"),
        );
        return Ok(sd);
    }
    let full = canonical(&sh.cwd, &sd).to_string_lossy().into_owned();
    sh.env.set("SUBJECTS_DIR", &full);
    sh.notice(
        &FS_1280,
        format!("{name}: the relative SUBJECTS_DIR taken from the starting folder (FreeSurfer reads it again from inside the subject)"),
    );
    Ok(full)
}

/// A log the call names: by default a relative name is read from the starting folder.
pub(crate) fn log(sh: &mut Sh, name: &str) -> Log {
    let relative = name != "/dev/null" && !Path::new(name).is_absolute() && !name.starts_with('/');
    let fixed = (relative && !sh.reproduce()).then(|| canonical(&sh.cwd, name));
    if relative {
        let who = sh.name;
        let how = if fixed.is_some() {
            "read from the starting folder (FreeSurfer reads it again from inside the subject)"
        } else {
            "read again from inside the subject, as in FreeSurfer"
        };
        sh.notice(&FS_1279, format!("{who}: the relative name {name} {how}"));
    }
    Log {
        name: name.to_owned(),
        fixed,
    }
}

/// Where the lines of a log go now; `None`: nowhere.
fn place(sh: &Sh, log: &Log) -> Option<PathBuf> {
    (log.name != "/dev/null").then(|| log.fixed.clone().unwrap_or_else(|| sh.path(&log.name)))
}

/// Opens `log` to add to it, or `tee`'s message.
fn open(sh: &Sh, log: &Log) -> Result<Option<std::fs::File>, String> {
    let Some(p) = place(sh, log) else {
        return Ok(None);
    };
    let file = if p.is_dir() {
        Err("Is a directory".to_owned())
    } else {
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&p)
            .map_err(|e| reason(&e))
    };
    file.map(Some)
        .map_err(|why| format!("tee: {}: {why}\n", log.name))
}

/// `text |& tee -a a |& tee -a b ...`: on standard output and at the end of each file; the message of a
/// `tee` that cannot open its file goes into the next one, the last one's to standard error. Status 1 then.
pub(crate) fn tee(sh: &mut Sh, to: &[&Log], text: &[u8]) -> u8 {
    let mut data = text.to_vec();
    let mut status = 0;
    for (k, l) in to.iter().enumerate() {
        match open(sh, l) {
            Ok(Some(mut f)) => {
                let _ = f.write_all(&data);
            }
            Ok(None) => {}
            Err(line) => {
                status = 1;
                if k + 1 == to.len() {
                    let _ = sh.err.write_all(line.as_bytes());
                } else {
                    data.splice(0..0, line.into_bytes());
                }
            }
        }
    }
    let _ = sh.out.write_all(&data);
    let _ = sh.out.flush();
    status
}

/// `echo "line" |& tee ...`.
pub(crate) fn say(sh: &mut Sh, to: &[&Log], line: &str) {
    let b = sh.echo_bytes(&[line.to_owned()]);
    tee(sh, to, &b);
}

/// `echo "<before><the command><after>" |& tee ...` (`before`, `after`: the script's own new lines).
pub(crate) fn show(sh: &mut Sh, to: &[&Log], before: &str, cmd: &[String], after: &str) {
    let b = sh.echo_bytes(&[cmd.join(" ")]);
    let line = String::from_utf8_lossy(&b).into_owned();
    let line = line.strip_suffix('\n').unwrap_or(&line);
    tee(sh, to, format!("{before}{line}{after}").as_bytes());
}

/// `$cmd |& tee -a a |& tee -a b ...` (`timed`: under `fs_time`): the output of the command goes on as it comes;
/// the last status of the line that is not 0.
pub(crate) fn run(sh: &mut Sh, to: &[&Log], timed: bool, cmd: &[String]) -> u8 {
    let mut files = Vec::new();
    let mut no_log = 0;
    let mut early = Vec::new();
    for (k, l) in to.iter().enumerate() {
        match open(sh, l) {
            Ok(f) => files.extend(f),
            Err(line) => {
                no_log = 1;
                if k + 1 == to.len() {
                    let _ = sh.err.write_all(line.as_bytes());
                } else {
                    early.push((files.len(), line));
                }
            }
        }
    }
    let out = std::mem::replace(&mut sh.out, Box::leak(Box::new(std::io::sink())));
    for (first, line) in early {
        for f in &mut files[first..] {
            let _ = f.write_all(line.as_bytes());
        }
        let _ = out.write_all(line.as_bytes());
    }
    let mut sink = |b: &[u8]| {
        for f in &mut files {
            let _ = f.write_all(b);
        }
        let _ = out.write_all(b);
        let _ = out.flush();
    };
    let go = |sh: &mut Sh| runner::run(sh, &cmd[0], &cmd[1..], &mut sink);
    let (status, tail) = if timed {
        sh.fs_time_with(&cmd[0], cmd.len() - 1, go)
    } else {
        let mut go = go;
        (go(sh), String::new())
    };
    sink(tail.as_bytes());
    sh.out = out;
    if status != 0 && !timed {
        sh.signal_line(status);
    }
    if status == 0 { no_log } else { status }
}

/// The head of a script's own log, printed too.
pub(crate) fn head(sh: &mut Sh, own: &Log, title: &str, version: &str, args: &[String]) -> Flow {
    let home = sh.var_or_stop("FREESURFER_HOME")?;
    sh.append_say(own, title)?;
    let d = sh.date();
    sh.tee_say(own, &d);
    sh.tee_say(own, "");
    let sd = sh.var("SUBJECTS_DIR").unwrap_or_default();
    sh.tee_say(own, &format!("setenv SUBJECTS_DIR {sd}"));
    let pwd = sh.pwd();
    sh.tee_say(own, &format!("cd {pwd}"));
    let mut line = vec![dollar0(sh, &home, sh.name)];
    line.extend(args.iter().cloned());
    sh.tee_echo(own, &line);
    sh.tee_say(own, "");
    let (_, stamp) = sh.cat(&format!("{home}/build-stamp.txt"));
    sh.tee(own, &stamp);
    sh.tee_echo(own, &[version.to_owned()]);
    let u = sh.uname_a();
    sh.tee_say(own, &u);
    sh.tee_say(own, &format!("pid {}", std::process::id()));
    if let Some(job) = sh.var("PBS_JOBID") {
        sh.append_say(own, &format!("pbsjob {job}"))?;
    }
    Ok(())
}

/// `cd dir`.
pub(crate) fn cd(sh: &mut Sh, dir: &str) -> Flow {
    sh.pushd(dir, false)?;
    sh.stack.pop();
    Ok(())
}

/// `$PWD |& tee ...`.
pub(crate) fn folder(sh: &mut Sh, to: &[&Log]) {
    let d = format!("{}\n", sh.pwd());
    tee(sh, to, d.as_bytes());
}

/// `` `fsr-getxopts prog file` ``: the expert options of `prog`.
pub(crate) fn expert(sh: &mut Sh, prog: &str, file: Option<&str>) -> Vec<String> {
    let Some(file) = file else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(sh.path(file)) else {
        return words(&format!("ERROR: cannot find {file}"));
    };
    let all = getxopts::options(&text, prog);
    if all != ["-n"] {
        return all;
    }
    let (name, lost) = (sh.name, sh.reproduce());
    let how = if lost {
        "is lost, as in FreeSurfer"
    } else {
        "is given to it (FreeSurfer's script loses it)"
    };
    sh.notice(
        &FS_1835,
        format!("{name}: the expert option -n of {prog} {how}"),
    );
    if lost { Vec::new() } else { all }
}

/// `echo "ERROR:"; exit 1`.
pub(crate) fn error_exit<T>(sh: &mut Sh) -> Flow<T> {
    sh.say("ERROR:");
    Err(1)
}

/// The arguments again, for a flag that is none (`echo $cmdline`).
pub(crate) fn unrecognized<T>(sh: &mut Sh, flag: &str, args: &[String]) -> Flow<T> {
    sh.echo(&words(&format!("ERROR: Flag {flag} unrecognized.")));
    sh.echo(args);
    Err(1)
}

/// `touch name`: the time is the system's own for "now" (Linux's `UTIME_NOW`), as `touch`'s. A time taken
/// from the clock is a little later than the one the system gives a file written just after (its clock for
/// files moves in steps), which would then look older than the touched one.
pub(crate) fn touch(sh: &mut Sh, name: &str) {
    #[cfg(unix)]
    fn now(f: &std::fs::File) -> std::io::Result<()> {
        let now = rustix::fs::Timespec {
            tv_sec: 0,
            tv_nsec: rustix::fs::UTIME_NOW,
        };
        let times = rustix::fs::Timestamps {
            last_access: now,
            last_modification: now,
        };
        rustix::fs::futimens(f, &times).map_err(Into::into)
    }
    #[cfg(not(unix))]
    fn now(f: &std::fs::File) -> std::io::Result<()> {
        f.set_modified(std::time::SystemTime::now())
    }
    let done = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(sh.path(name))
        .and_then(|f| now(&f));
    if let Err(e) = done {
        let _ = writeln!(sh.err, "touch: cannot touch '{name}': {}", reason(&e));
    }
}
