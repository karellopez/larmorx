// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Wave 3.5's tcsh scripts, on the shell model of `larmorx-freesurfer-volumes` (`script.rs`, `csh.rs`):
//! `fsr-getxopts` (queue item 3.5-35), `mri_mergelabels` (3.5-30), `vertexvol` (3.5-32), `label-cortex`
//! (3.5-28), `pctsurfcon` (3.5-33), `rca-surfreg` (3.5-31).
//!
//! What they share: the programs they run, in this process ([`run`], [`run_piped`]), and the first
//! lines of each (`sources.csh`).
//!
//! FreeSurfer's defects the scripts share with `seg2cc`, `mergeseg` and `fscalc`: FS-1274 (`-help` and
//! `-version` inside an argument), FS-1277 (names read again as shell words; not reproduced: a notice),
//! FS-1278 (lines through tcsh's `echo`).

use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;

use larmorx_freesurfer_core::ctime;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Program, Settings};
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};

pub mod fsr_getxopts;
pub mod label_cortex;
pub mod mri_mergelabels;
pub mod pctsurfcon;
pub mod rca_surfreg;
pub mod vertexvol;

/// The programs a script runs by name: this crate's, the volume programs, the topology crate's.
fn tables() -> [&'static [Program]; 3] {
    [
        crate::PROGRAMS,
        larmorx_freesurfer_volumes::PROGRAMS,
        larmorx_freesurfer_topology::PROGRAMS,
    ]
}

/// `prog args`: a program run by name with the script's own streams; its status.
pub fn run(sh: &mut Sh, prog: &str, args: &[String]) -> u8 {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = with(sh, prog, args, &mut out, &mut err);
    let _ = sh.err.write_all(&err);
    let _ = sh.out.write_all(&out);
    let _ = sh.out.flush();
    let _ = sh.err.flush();
    status
}

/// `prog args |& tee -a $LF`: a program's two streams in one pipe, on standard output and in the log as
/// they come: its status and `tee`'s: a compiled program's as [`Sh::run_merged_live`] orders them (its standard
/// output through the C library's buffer), a script's as it writes them. larmorx's own notice lines go to
/// the script's standard error.
pub fn run_piped(sh: &mut Sh, lf: &Log, prog: &str, args: &[String]) -> (u8, u8) {
    if !["fscalc", "mri_mergelabels"].contains(&prog) {
        return sh.tee_merged(lf, &tables(), prog, args, false);
    }
    let pipe = RefCell::new(Vec::new());
    let status = with(sh, prog, args, &mut Both(&pipe), &mut Both(&pipe));
    let (mut bytes, mut notes) = (Vec::new(), Vec::new());
    for line in pipe.into_inner().split_inclusive(|&b| b == b'\n') {
        if line.starts_with(b"larmorx: ") {
            notes.extend_from_slice(line);
        } else {
            bytes.extend_from_slice(line);
        }
    }
    let _ = sh.err.write_all(&notes);
    let t = sh.tee(lf, &bytes);
    (status, t)
}

/// `fs_time prog args |& tee -a $LF`: the same with the lines of `fs_time`.
pub fn run_timed(sh: &mut Sh, lf: &Log, prog: &str, args: &[String]) -> (u8, u8) {
    sh.tee_merged(lf, &tables(), prog, args, true)
}

/// `ln -sf <target> <name>` in the script's folder (GNU ln): a symbolic link in the place of what is
/// there; its status. Where links are not allowed (Windows without its developer mode) a copy.
pub fn link(sh: &mut Sh, target: &str, name: &str) -> (u8, Vec<u8>) {
    let at = sh.path(name);
    let _ = std::fs::remove_file(&at);
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, &at);
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(target, &at)
        .or_else(|_| std::fs::copy(sh.path(target), &at).map(|_| ()));
    match made {
        Ok(()) => (0, Vec::new()),
        Err(e) => {
            let why = larmorx_freesurfer_volumes::script::reason(&e);
            (
                1,
                format!("ln: failed to create symbolic link '{name}': {why}\n").into_bytes(),
            )
        }
    }
}

/// One of the two ends of a pipe that hold its text in the order it is written.
struct Both<'a>(&'a RefCell<Vec<u8>>);

impl Write for Both<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A program run by name in the script's folder and environment with these streams; tcsh's `<name>:
/// Command not found.` and 1 for a name that is none of the ported programs.
fn with(sh: &Sh, prog: &str, args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut env = sh.env.clone();
    env.set("PWD", sh.cwd.as_os_str());
    let settings = Settings {
        threads: sh.threads,
        mode: sh.g.notices.mode(),
        env,
        dir: Some(PathBuf::from(sh.pwd())),
    };
    if sh.trace {
        let _ = writeln!(err, "larmorx: {}: {prog} {}", sh.name, args.join(" "));
    }
    match tables().into_iter().flatten().find(|p| p.name == prog) {
        Some(p) => (p.run)(args, &settings, out, err),
        None => {
            let _ = writeln!(err, "{prog}: Command not found.");
            1
        }
    }
}

/// `source $FREESURFER_HOME/sources.csh` (nothing of it matters on Linux): the installation's folder,
/// or tcsh's message and the end of the script.
pub fn sources(sh: &mut Sh) -> Flow<String> {
    let home = sh.var_or_stop("FREESURFER_HOME")?;
    sh.check_name("FREESURFER_HOME", &home);
    let file = format!("{home}/sources.csh");
    if !sh.exists(&file) {
        return sh.stop(&format!("{file}: No such file or directory."));
    }
    Ok(home)
}

/// `set <name> = $argv[1]; shift`: the option's value, or `ERROR: flag <flag> requires one argument`
/// and status 1.
pub fn value(sh: &mut Sh, args: &[String], at: &mut usize, flag: &str) -> Flow<String> {
    match args.get(*at) {
        Some(v) => {
            *at += 1;
            Ok(v.clone())
        }
        None => {
            sh.say(&format!("ERROR: flag {flag} requires one argument"));
            Err(1)
        }
    }
}

/// The words of `text` (`$v` unquoted).
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

/// `Y`date +%Y`.M`date +%m`.D`date +%d`.H`date +%H`.M`date +%M``.
pub fn stamp(sh: &Sh) -> String {
    let t = ctime::localtime(&sh.env, ctime::now());
    format!(
        "Y{}.M{:02}.D{:02}.H{:02}.M{:02}",
        t.year + 1900,
        t.mon + 1,
        t.mday,
        t.hour,
        t.min
    )
}

/// `date '+%s'`.
pub fn now_seconds() -> i64 {
    ctime::now()
}

/// `ls -l <name>` (GNU ls, C locale) of a file: its line; `ls: cannot access '<name>': No such file or
/// directory` on standard error and nothing for a file that is not there (or elsewhere than on Unix,
/// where it has no owner to name).
pub fn listing(sh: &mut Sh, name: &str) -> String {
    #[cfg(unix)]
    if let Ok(m) = std::fs::metadata(sh.path(name)) {
        return long_line(sh, name, &m);
    }
    let _ = writeln!(
        sh.err,
        "ls: cannot access '{name}': No such file or directory"
    );
    String::new()
}

#[cfg(unix)]
fn long_line(sh: &Sh, name: &str, m: &std::fs::Metadata) -> String {
    use std::os::unix::fs::MetadataExt;
    let mode: String = (0..9)
        .map(|k| {
            if m.mode() >> (8 - k) & 1 == 1 {
                ['r', 'w', 'x'][k % 3]
            } else {
                '-'
            }
        })
        .collect();
    // (the third field of the user's or group's line)
    let named = |file: &str, id: u32| {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        text.lines()
            .find_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                (f.get(2).and_then(|v| v.parse().ok()) == Some(id)).then(|| f[0].to_owned())
            })
            .unwrap_or_else(|| id.to_string())
    };
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let t = ctime::localtime(&sh.env, m.mtime());
    let now = ctime::now();
    // half a Gregorian year
    let recent = m.mtime() <= now && now - m.mtime() < 31_556_952 / 2;
    let when = if recent {
        format!("{:02}:{:02}", t.hour, t.min)
    } else {
        format!(" {}", t.year + 1900)
    };
    format!(
        "-{mode} {} {} {} {} {} {:2} {when} {name}\n",
        m.nlink(),
        named("/etc/passwd", m.uid()),
        named("/etc/group", m.gid()),
        m.size(),
        MONTHS[t.mon as usize % 12],
        t.mday
    )
}

/// `` `IsLTA --r <file>` ``: whether `lta_convert --inlta <file> --outlta <temporary>` can read it.
pub fn is_lta(sh: &mut Sh, file: &str) -> bool {
    let mut g = Globals::new(sh.g.notices.mode());
    let here = PathBuf::from(sh.pwd());
    let folder = larmorx_freesurfer_core::utils::make_temp_dir(
        &mut g,
        &sh.env,
        Some(&here),
        &mut std::io::sink(),
    );
    let Ok(folder) = folder else {
        return false;
    };
    let args = ["--inlta", file, "--outlta", &format!("{folder}/x.lta")].map(str::to_owned);
    let status = with(
        sh,
        "lta_convert",
        &args,
        &mut std::io::sink(),
        &mut std::io::sink(),
    );
    let _ = std::fs::remove_dir_all(sh.path(&folder));
    status == 0
}
