// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What FreeSurfer 8.2.0's tcsh scripts `seg2cc`, `mergeseg` and `fscalc` do besides running the
//! ported programs: the shell they run in ([`Sh`]: the environment with its `setenv`s, tcsh's
//! current folder and directory stack, the two streams), the lines they print and log (`echo`,
//! `tee -a`, `>>`), the system programs they call (`date`, `uname -a`, `pwd`, `mkdir -p`, `rm`,
//! `cat`), the helpers of FreeSurfer's they call whose decision is all they need (`UpdateNeeded`,
//! `fsr-checkxopts`, `fs_temp_dir`, `fs_time`), and the ported programs run in this process with
//! the settings the script would give them ([`Sh::run`]).
//!
//! Measured on Ubuntu 22.04 (tcsh 6.21.00, GNU coreutils 8.32, GNU time 1.9, procps 3.3.17): the
//! official scripts and small test scripts, `validation/probes/fs-scripts/`.
//!
//! - **tcsh's current folder** starts as `PWD` when it names the folder the script starts in,
//!   else that folder's physical name; `pushd <dir>` makes it `<dir>` (relative to it) with `.`
//!   and `..` taken off as text, links kept; `pushd` and `popd` print the stack (the current
//!   folder, then the saved ones, each followed by a blank, the home folder as `~`); a program run
//!   from the script starts in the folder's physical name, with `PWD` set to tcsh's name.
//! - **A pipeline's status** (`cmd | tee -a log`, tcsh's `anyerror`): the status of the last
//!   command that failed, else 0.
//! - **`date`** in the C locale (`%a %b %e %H:%M:%S %Z %Y`; other locales' texts are not
//!   reproduced: their lines carry the C locale's form), **`uname -a`** as Ubuntu's coreutils
//!   prints it on Linux (kernel name, host, release, version, the machine three times,
//!   `GNU/Linux`).
//! - **`fs_time`** (FreeSurfer's front end of GNU `time`): the command's output, then `Command
//!   exited with non-zero status <n>` when it failed and the resource line `@#@FSTIME
//!   <%Y:%m:%d:%H:%M:%S> <program> N <arguments> e <elapsed> S <system> U <user> P <cpu>% M
//!   <peak kB> F <major faults> R <minor faults> W 0 c <involuntary> w <voluntary> I <blocks in> O
//!   <blocks out> L <load 1> <load 5> <load 15>`, then `@#@FSLOADPOST <date> <program> N
//!   <arguments> <loads>`. The figures of a program run in this process are the process's own
//!   (`/proc/self`), so they describe the port, not FreeSurfer. Only on Linux with
//!   `/usr/bin/time`, as FreeSurfer's (elsewhere the command alone); `FS_TIME_ALLOW=0` runs the
//!   command alone; `FSTIME_LOAD=0` leaves the loads out.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use larmorx_core::defects::{Defect, FS_1277, FS_1278};
use larmorx_freesurfer_core::ctime;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::leave;
use larmorx_freesurfer_core::log::{errno_of, strerror};
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::run::{Environment, Program, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::version::get_build_stamp;

use crate::csh;

/// The end of a script: its exit status (its messages written).
pub type Flow<T = ()> = Result<T, u8>;

/// A log file (`$LF`): its name, and with `fixed` the file every line goes to (the default: the
/// name read from the folder the script started in); without, the name is read from tcsh's
/// current folder at each line, as FreeSurfer does.
#[derive(Clone, Debug)]
pub struct Log {
    pub name: String,
    pub fixed: Option<PathBuf>,
}

/// The shell a script runs in.
pub struct Sh<'a> {
    /// The script's name (`seg2cc`).
    pub name: &'static str,
    /// The script's own notices.
    pub g: Globals,
    pub threads: usize,
    /// The environment, with the script's `setenv`s.
    pub env: Environment,
    /// tcsh's current folder (absolute; links kept).
    pub cwd: PathBuf,
    /// The folders `pushd` saved.
    pub stack: Vec<PathBuf>,
    /// `--debug`: each program the script starts is named on standard error ([`Sh::starts`]).
    pub trace: bool,
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
}

/// Whether tcsh would read the text again as more than this one word or as another word: blanks,
/// new lines, patterns, braces, a leading `~` or `=`, or nothing at all (FS-1277).
pub fn read_again(w: &str) -> bool {
    w.is_empty()
        || w.contains([' ', '\t', '\n', '\r', '*', '?', '{'])
        || csh::has_pattern(w)
        || w.starts_with(['~', '='])
}

/// `name` made absolute from `cwd`, `.` and `..` taken off as text (tcsh's `pushd`).
pub fn canonical(cwd: &Path, name: &str) -> PathBuf {
    let full = if Path::new(name).is_absolute() || name.starts_with('/') {
        PathBuf::from(name)
    } else {
        cwd.join(name)
    };
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    let mut root = PathBuf::new();
    for c in full.components() {
        match c {
            std::path::Component::Prefix(_) | std::path::Component::RootDir => {
                root.push(c.as_os_str());
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::Normal(s) => parts.push(s.to_owned()),
        }
    }
    let mut p = root;
    for s in parts {
        p.push(s);
    }
    p
}

/// GNU coreutils' quoting of a name in its messages in the C locale (`'name'`).
fn quoted(name: &str) -> String {
    format!("'{name}'")
}

impl<'a> Sh<'a> {
    /// The shell of a script started with `settings` (its folder: `settings.dir`, else the
    /// process's).
    pub fn new(
        name: &'static str,
        settings: &Settings,
        out: &'a mut dyn Write,
        err: &'a mut dyn Write,
    ) -> Sh<'a> {
        // (its programs run in this process, which goes on after them)
        leave::goes_on();
        let start = match &settings.dir {
            Some(d) => d.clone(),
            None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        };
        let physical = csh::physical(&start)
            .map(PathBuf::from)
            .unwrap_or_else(|| start.clone());
        // tcsh starts in PWD when it names the same folder
        let cwd = match settings.env.get("PWD").map(PathBuf::from) {
            Some(p)
                if p.is_absolute()
                    && csh::physical(&p).map(PathBuf::from).as_ref() == Some(&physical) =>
            {
                p
            }
            _ => physical,
        };
        Sh {
            name,
            g: Globals::of(settings),
            threads: settings.threads,
            env: settings.env.clone(),
            cwd,
            stack: Vec::new(),
            trace: false,
            out,
            err,
        }
    }

    pub fn reproduce(&self) -> bool {
        self.g.notices.reproduce()
    }

    /// `--debug` (`-debug`, `-verbose`, `-echo`): FreeSurfer's scripts echo their own source line by line (tcsh's `set
    /// echo`), which is no result of theirs; larmorx's say so once and name each program they start, both modes alike.
    pub fn trace_on(&mut self) {
        if !self.trace {
            let _ = writeln!(
                self.err,
                "larmorx: {}: each program it starts is named here; tcsh's echo of the script's own lines is not reproduced",
                self.name
            );
        }
        self.trace = true;
    }

    /// The line of a program about to start, after [`Sh::trace_on`].
    pub fn starts(&mut self, prog: &str, args: &[String]) {
        if self.trace {
            let _ = writeln!(
                self.err,
                "larmorx: {}: {prog} {}",
                self.name,
                args.join(" ")
            );
        }
    }

    /// A notice of the script's.
    pub fn notice(&mut self, defect: &'static Defect, detail: impl Into<String>) {
        self.g.notices.add(defect, detail);
    }

    /// An environment variable's value (`None`: not set).
    pub fn var(&self, name: &str) -> Option<String> {
        self.env.get(name).map(|v| v.to_string_lossy().into_owned())
    }

    /// `$NAME` of the environment: its value, or tcsh's `NAME: Undefined variable.` (status 1).
    pub fn var_or_stop(&mut self, name: &str) -> Flow<String> {
        match self.var(name) {
            Some(v) => Ok(v),
            None => self.stop(&format!("{name}: Undefined variable.")),
        }
    }

    /// `$FREESURFER_HOME`, and with `sources` the script's `source $FREESURFER_HOME/sources.csh`, whose
    /// lines do nothing on Linux. With `reproduce` the script ends where the variable is not set, or the
    /// folder has no such file. By default (FS-2023) neither is asked for: the folder as given, empty where
    /// there is none, and what needs one of FreeSurfer's files says so where it reads it
    /// ([`Self::installed`]).
    pub fn home(&mut self, sources: bool) -> Flow<String> {
        let home = if self.reproduce() {
            self.var_or_stop("FREESURFER_HOME")?
        } else {
            self.var("FREESURFER_HOME").unwrap_or_default()
        };
        if !home.is_empty() || self.reproduce() {
            self.check_name("FREESURFER_HOME", &home);
        }
        let file = format!("{home}/sources.csh");
        if sources && self.reproduce() && !self.exists(&file) {
            return self.stop(&format!("{file}: No such file or directory."));
        }
        Ok(home)
    }

    /// A file of FreeSurfer's installation, needed here: its name, or by default an end that says so
    /// where there is no installation (FS-2023).
    pub fn installed(&mut self, home: &str, file: &str) -> Flow<String> {
        if home.is_empty() && !self.reproduce() {
            let line = format!(
                "{}: {file} of FreeSurfer's installation is needed, and FREESURFER_HOME is not set",
                self.name
            );
            return self.stop(&line);
        }
        Ok(format!("{home}/{file}"))
    }

    /// `cat $FREESURFER_HOME/build-stamp.txt` into a log; by default, where there is no such file, the
    /// version larmorx's programs are ported from (FS-2023).
    pub fn build_stamp(&mut self, home: &str) -> Vec<u8> {
        let file = format!("{home}/build-stamp.txt");
        if self.reproduce() || self.exists(&file) {
            return self.cat(&file).1;
        }
        format!("{}\n", get_build_stamp()).into_bytes()
    }

    /// tcsh's message on standard error, status 1.
    pub fn stop<T>(&mut self, line: &str) -> Flow<T> {
        let _ = writeln!(self.err, "{line}");
        Err(1)
    }

    /// FS-1277: a name tcsh would read again (blanks, patterns, ...): a notice; the name as given
    /// in both modes (tcsh's reading of it is not reproduced).
    pub fn check_name(&mut self, what: &str, value: &str) {
        if !read_again(value) {
            return;
        }
        let detail = if self.reproduce() {
            format!(
                "{}: tcsh's reading of {what} '{value}' (blanks, patterns, braces, ~, =N or an empty word) is not reproduced: the name as given, in both modes",
                self.name
            )
        } else {
            format!(
                "{}: {what} '{value}' read as given (FreeSurfer's tcsh reads it again as shell words)",
                self.name
            )
        };
        self.notice(&FS_1277, detail);
    }

    /// The physical name of tcsh's current folder (`/bin/pwd`).
    pub fn pwd(&self) -> String {
        csh::physical(&self.cwd).unwrap_or_else(|| self.cwd.to_string_lossy().into_owned())
    }

    /// `name` from tcsh's current folder.
    pub fn path(&self, name: &str) -> PathBuf {
        if Path::new(name).is_absolute() || name.starts_with('/') {
            PathBuf::from(name)
        } else {
            self.cwd.join(name)
        }
    }

    /// `-e name`.
    pub fn exists(&self, name: &str) -> bool {
        !name.is_empty() && std::fs::metadata(self.path(name)).is_ok()
    }

    /// `-dw name`: a folder the user may write into.
    pub fn dir_writable(&self, name: &str) -> bool {
        let p = self.path(name);
        match std::fs::metadata(&p) {
            Ok(m) if m.is_dir() => {
                larmorx_freesurfer_core::utils::directory_is_writable(None, &p.to_string_lossy())
            }
            _ => false,
        }
    }

    /// The bytes tcsh's `echo` prints for `words` (FS-1278: by default the words as written,
    /// joined by blanks, and a new line).
    pub fn echo_bytes(&mut self, words: &[String]) -> Vec<u8> {
        let mut plain = words.join(" ").into_bytes();
        plain.push(b'\n');
        // tcsh's reading is a Unix shell's (FreeSurfer runs there): elsewhere the lines as written
        if !cfg!(unix) {
            return plain;
        }
        let tcsh = csh::echo(words);
        if tcsh != plain {
            let line = String::from_utf8_lossy(&plain).trim_end().to_owned();
            if self.reproduce() {
                self.notice(
                    &FS_1278,
                    format!(
                        "{}: the line '{line}' printed through tcsh's echo, as in FreeSurfer",
                        self.name
                    ),
                );
                return tcsh;
            }
            self.notice(
                &FS_1278,
                format!(
                    "{}: the line '{line}' printed as written (FreeSurfer's echo reads -n and backslashes in it)",
                    self.name
                ),
            );
        }
        plain
    }

    /// `echo words`.
    pub fn echo(&mut self, words: &[String]) {
        let b = self.echo_bytes(words);
        let _ = self.out.write_all(&b);
        let _ = self.out.flush();
    }

    /// `echo "line"` (one word).
    pub fn say(&mut self, line: &str) {
        self.echo(&[line.to_owned()]);
    }

    /// The file a log line goes to now.
    fn log_path(&self, lf: &Log) -> Option<PathBuf> {
        if lf.name == "/dev/null" {
            return None;
        }
        Some(lf.fixed.clone().unwrap_or_else(|| self.path(&lf.name)))
    }

    /// `... | tee -a $LF` for `text` (GNU tee): standard output and the log; a log that cannot be
    /// opened: `tee: <name>: <reason>` and status 1 (standard output still written).
    pub fn tee(&mut self, lf: &Log, text: &[u8]) -> u8 {
        let _ = self.out.write_all(text);
        let _ = self.out.flush();
        match self.log_path(lf) {
            None => 0,
            Some(p) => match append_to(&p, text) {
                Ok(()) => 0,
                Err(e) => {
                    let _ = writeln!(self.err, "tee: {}: {}", lf.name, open_reason(&p, &e));
                    1
                }
            },
        }
    }

    /// What `f` gives to its sink on standard output and at the end of the log, as it comes (`... |& tee -a $LF` of
    /// a program that runs for minutes: the log grows): what `f` returns, and `tee`'s status.
    pub fn teeing<T>(
        &mut self,
        lf: &Log,
        f: impl FnOnce(&mut Self, &mut dyn FnMut(&[u8])) -> T,
    ) -> (T, u8) {
        let (mut file, why) = match self.log_path(lf) {
            None => (None, None),
            Some(p) => match open_to_add(&p) {
                Ok(f) => (Some(f), None),
                Err(e) => (None, Some(open_reason(&p, &e))),
            },
        };
        // (the shell's own stream is lent to the sink)
        let out = std::mem::replace(&mut self.out, Box::leak(Box::new(std::io::sink())));
        let end = f(self, &mut |b| {
            let _ = out.write_all(b);
            let _ = out.flush();
            if let Some(f) = &mut file {
                let _ = f.write_all(b);
            }
        });
        self.out = out;
        match why {
            None => (end, 0),
            Some(why) => {
                let _ = writeln!(self.err, "tee: {}: {why}", lf.name);
                (end, 1)
            }
        }
    }

    /// `prog args |& tee -a $LF` (`timed`: under `fs_time`), the programs of `tables`: the program's status and `tee`'s.
    pub fn tee_merged(
        &mut self,
        lf: &Log,
        tables: &[&[Program]],
        prog: &str,
        args: &[String],
        timed: bool,
    ) -> (u8, u8) {
        self.teeing(lf, |sh, sink| {
            let mut go = |sh: &mut Self| sh.run_merged_live(tables, prog, args, false, &mut *sink);
            if !timed {
                return go(sh);
            }
            let (status, tail) = sh.fs_time_with(prog, args.len(), go);
            sink(tail.as_bytes());
            status
        })
    }

    /// `prog args | tee -a $LF` (`timed`: under `fs_time`), a program of this crate, its standard error the script's:
    /// the program's status and `tee`'s.
    pub fn tee_program(&mut self, lf: &Log, prog: &str, args: &[String], timed: bool) -> (u8, u8) {
        self.teeing(lf, |sh, sink| {
            let go = |sh: &mut Self| {
                sh.starts(prog, args);
                let settings = sh.settings();
                let status = match crate::PROGRAMS.iter().find(|p| p.name == prog) {
                    Some(p) => (p.run)(args, &settings, &mut Given(&mut *sink), &mut *sh.err),
                    None => {
                        let _ = writeln!(sh.err, "{prog}: Command not found.");
                        1
                    }
                };
                let _ = sh.err.flush();
                status
            };
            if !timed {
                let mut go = go;
                return go(sh);
            }
            let (status, tail) = sh.fs_time_with(prog, args.len(), go);
            sink(tail.as_bytes());
            status
        })
    }

    /// `echo words | tee -a $LF`.
    pub fn tee_echo(&mut self, lf: &Log, words: &[String]) -> u8 {
        let b = self.echo_bytes(words);
        self.tee(lf, &b)
    }

    /// `echo "line" | tee -a $LF`.
    pub fn tee_say(&mut self, lf: &Log, line: &str) -> u8 {
        self.tee_echo(lf, &[line.to_owned()])
    }

    /// `echo "line" >> $LF`: tcsh's `<name>: <reason>.` and the end of the script when the log
    /// cannot be opened.
    pub fn append_say(&mut self, lf: &Log, line: &str) -> Flow {
        let b = self.echo_bytes(&[line.to_owned()]);
        match self.log_path(lf) {
            None => Ok(()),
            Some(p) => match append_to(&p, &b) {
                Ok(()) => Ok(()),
                Err(e) => {
                    let r = reason(&e);
                    self.stop(&format!("{}: {r}.", lf.name))
                }
            },
        }
    }

    /// `rm -f name` (GNU rm): nothing for a missing file; a folder: `rm: cannot remove 'name': Is
    /// a directory`.
    pub fn rm_f(&mut self, name: &str) {
        if name == "/dev/null" {
            return;
        }
        let p = self.path(name);
        match std::fs::symlink_metadata(&p) {
            Err(_) => {}
            Ok(m) if m.is_dir() => {
                let _ = writeln!(
                    self.err,
                    "rm: cannot remove {}: Is a directory",
                    quoted(name)
                );
            }
            Ok(_) => {
                if let Err(e) = std::fs::remove_file(&p) {
                    let _ = writeln!(
                        self.err,
                        "rm: cannot remove {}: {}",
                        quoted(name),
                        reason(&e)
                    );
                }
            }
        }
    }

    /// `rm name` (GNU rm, no option): a missing file `rm: cannot remove 'name': No such file or
    /// directory`.
    pub fn rm(&mut self, name: &str) {
        let p = self.path(name);
        match std::fs::symlink_metadata(&p) {
            Err(e) => {
                let _ = writeln!(
                    self.err,
                    "rm: cannot remove {}: {}",
                    quoted(name),
                    reason(&e)
                );
            }
            Ok(m) if m.is_dir() => {
                let _ = writeln!(
                    self.err,
                    "rm: cannot remove {}: Is a directory",
                    quoted(name)
                );
            }
            Ok(_) => {
                if let Err(e) = std::fs::remove_file(&p) {
                    let _ = writeln!(
                        self.err,
                        "rm: cannot remove {}: {}",
                        quoted(name),
                        reason(&e)
                    );
                }
            }
        }
    }

    /// `rm -rf name`.
    pub fn rm_rf(&mut self, name: &str) {
        let p = self.path(name);
        match std::fs::symlink_metadata(&p) {
            Err(_) => {}
            Ok(m) if m.is_dir() => {
                if let Err(e) = std::fs::remove_dir_all(&p) {
                    let _ = writeln!(
                        self.err,
                        "rm: cannot remove {}: {}",
                        quoted(name),
                        reason(&e)
                    );
                }
            }
            Ok(_) => {
                // (a link to a folder is removed as a folder on Windows)
                let _ = std::fs::remove_file(&p).or_else(|_| std::fs::remove_dir(&p));
            }
        }
    }

    /// `mkdir -p name` (GNU mkdir): its message and status 1 when a part is not a folder or
    /// cannot be made.
    pub fn mkdir_p(&mut self, name: &str) -> u8 {
        let p = self.path(name);
        if std::fs::metadata(&p).is_ok_and(|m| m.is_dir()) {
            return 0;
        }
        // the first part that is missing or not a folder
        let mut at = PathBuf::new();
        for c in p.components() {
            at.push(c.as_os_str());
            match std::fs::metadata(&at) {
                Ok(m) if m.is_dir() => continue,
                Ok(_) => {
                    // the last name an existing file: mkdir's EEXIST
                    let why = if at == p {
                        "File exists"
                    } else {
                        "Not a directory"
                    };
                    let shown = shown_part(name, &p, &at);
                    let _ = writeln!(
                        self.err,
                        "mkdir: cannot create directory {}: {why}",
                        quoted(&shown)
                    );
                    return 1;
                }
                Err(_) => {}
            }
            if let Err(e) = std::fs::create_dir(&at)
                && !std::fs::metadata(&at).is_ok_and(|m| m.is_dir())
            {
                let shown = shown_part(name, &p, &at);
                let r = if std::fs::symlink_metadata(&at).is_ok() {
                    "File exists".to_owned()
                } else {
                    reason(&e)
                };
                let _ = writeln!(
                    self.err,
                    "mkdir: cannot create directory {}: {r}",
                    quoted(&shown)
                );
                return 1;
            }
        }
        0
    }

    /// `cat file` into a buffer (GNU cat): its message `cat: <name>: <reason>` and status 1.
    pub fn cat(&mut self, name: &str) -> (u8, Vec<u8>) {
        let p = self.path(name);
        match std::fs::read(&p) {
            Ok(b) => (0, b),
            Err(e) => {
                let r = if std::fs::metadata(&p).is_ok_and(|m| m.is_dir()) {
                    "Is a directory".to_owned()
                } else {
                    reason(&e)
                };
                let _ = writeln!(self.err, "cat: {name}: {r}");
                (1, Vec::new())
            }
        }
    }

    /// `date` (C locale).
    pub fn date(&self) -> String {
        ctime::date_c(&self.env, ctime::now())
    }

    /// `date '+%Y:%m:%d:%H:%M:%S'` (fs_time's stamp).
    pub fn date_stamp(&self) -> String {
        let tm = ctime::localtime(&self.env, ctime::now());
        format!(
            "{}:{:02}:{:02}:{:02}:{:02}:{:02}",
            tm.year + 1900,
            tm.mon + 1,
            tm.mday,
            tm.hour,
            tm.min,
            tm.sec
        )
    }

    /// `uname -a`.
    pub fn uname_a(&self) -> String {
        uname_a(&self.env)
    }

    /// The directory stack's line (`dirs`): each folder and a blank, the home folder as `~`.
    fn stack_line(&self) -> String {
        let home = self.var("HOME").filter(|h| Path::new(h).is_absolute());
        // a folder separator after the home folder's name (on Windows `\` too)
        let sep = |c: Option<char>| c == Some('/') || (cfg!(windows) && c == Some('\\'));
        let show = |p: &Path| -> String {
            let s = p.to_string_lossy().into_owned();
            match &home {
                Some(h) => {
                    let h = h.trim_end_matches(['/', '\\']);
                    if s == h || s.strip_suffix(['/', '\\']) == Some(h) {
                        "~".to_owned()
                    } else if !h.is_empty() && s.starts_with(h) && sep(s[h.len()..].chars().next())
                    {
                        format!("~{}", &s[h.len()..])
                    } else {
                        s
                    }
                }
                None => s,
            }
        };
        let mut line = String::new();
        line.push_str(&show(&self.cwd));
        line.push(' ');
        for p in self.stack.iter().rev() {
            line.push_str(&show(p));
            line.push(' ');
        }
        line.push('\n');
        line
    }

    /// `pushd dir` (`print`: the stack's line on standard output); tcsh's message and the end of
    /// the script when the folder cannot be entered.
    pub fn pushd(&mut self, dir: &str, print: bool) -> Flow {
        if let Err(msg) = csh::enter(&self.cwd, dir) {
            return self.stop(&msg);
        }
        let new = canonical(&self.cwd, dir);
        let old = std::mem::replace(&mut self.cwd, new);
        self.stack.push(old);
        if print {
            let l = self.stack_line();
            let _ = self.out.write_all(l.as_bytes());
        }
        Ok(())
    }

    /// `popd`.
    pub fn popd(&mut self, print: bool) -> Flow {
        match self.stack.pop() {
            None => self.stop("popd: Directory stack empty."),
            Some(p) => {
                self.cwd = p;
                if print {
                    let l = self.stack_line();
                    let _ = self.out.write_all(l.as_bytes());
                }
                Ok(())
            }
        }
    }

    /// The settings of a program the script runs: its environment with `PWD` tcsh's folder, the
    /// folder's physical name.
    pub fn settings(&self) -> Settings {
        let mut env = self.env.clone();
        env.set("PWD", self.cwd.as_os_str());
        Settings {
            threads: self.threads,
            mode: self.g.notices.mode(),
            env,
            dir: Some(PathBuf::from(self.pwd())),
        }
    }

    /// A program run by name (the ported programs of this crate): its status and standard output
    /// (its standard error goes to the script's); a name that is none of them: tcsh's `<name>:
    /// Command not found.`, status 1.
    pub fn run(&mut self, prog: &str, args: &[String]) -> (u8, Vec<u8>) {
        self.starts(prog, args);
        let settings = self.settings();
        let mut buf = Vec::new();
        let status = match crate::PROGRAMS.iter().find(|p| p.name == prog) {
            Some(p) => (p.run)(args, &settings, &mut buf, &mut *self.err),
            None => {
                let _ = writeln!(self.err, "{prog}: Command not found.");
                1
            }
        };
        let _ = self.err.flush();
        (status, buf)
    }

    /// `prog args |& tee ...`: a program run by name with its two streams in one pipe, as the C
    /// library writes them there: standard error at once, standard output through its buffer of
    /// 4,096 bytes (a pipe's), passed on when full, when the program flushes it and at its end.
    /// The program's status, the pipe's bytes; larmorx's own notice lines (`larmorx: ...`) go to
    /// the script's standard error instead (they are not FreeSurfer's).
    pub fn run_merged(&mut self, prog: &str, args: &[String]) -> (u8, Vec<u8>) {
        self.run_merged_in(&[crate::PROGRAMS], prog, args)
    }

    /// [`Sh::run_merged`] with the programs of `tables` (the first of the name; a script of
    /// another crate gives its own programs and this crate's).
    pub fn run_merged_in(
        &mut self,
        tables: &[&[Program]],
        prog: &str,
        args: &[String],
    ) -> (u8, Vec<u8>) {
        let mut bytes = Vec::new();
        let status = self.run_merged_live(tables, prog, args, false, &mut |b| {
            bytes.extend_from_slice(b);
        });
        (status, bytes)
    }

    /// [`Sh::run_merged_in`] with the pipe's bytes given to `sink` as they come (a log that grows
    /// while a long program runs). `alone`: a fault of the port's own (a panic) is the program's end by
    /// `SIGABRT` (status 134), what it printed kept, and not the script's.
    pub fn run_merged_live(
        &mut self,
        tables: &[&[Program]],
        prog: &str,
        args: &[String],
        alone: bool,
        sink: &mut dyn FnMut(&[u8]),
    ) -> u8 {
        self.starts(prog, args);
        let settings = self.settings();
        let pipe = std::cell::RefCell::new(Pipe::default());
        let to = std::cell::RefCell::new(sink);
        let status = {
            let mut o = PipeOut(&pipe, &to);
            let mut e = PipeErr(&pipe, &to);
            let mut go = || match tables
                .iter()
                .flat_map(|t| t.iter())
                .find(|p| p.name == prog)
            {
                Some(p) => (p.run)(args, &settings, &mut o, &mut e),
                None => {
                    let _ = writeln!(e, "{prog}: Command not found.");
                    1
                }
            };
            larmorx_freesurfer_core::cstdout::by_lines(false, || {
                if alone {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(go)).unwrap_or(134)
                } else {
                    go()
                }
            })
        };
        let mut p = pipe.into_inner();
        p.end();
        (to.into_inner())(&p.bytes);
        let _ = self.err.write_all(&p.notes);
        let _ = self.err.flush();
        status
    }

    /// tcsh's line for a program of a pipeline that a signal ended (a ported program's status
    /// 128 + the signal, as where FreeSurfer's crashes): `Segmentation fault`, ...
    pub fn signal_line(&mut self, status: u8) {
        let line = match status {
            134 => "Abort",
            135 => "Bus error",
            136 => "Floating exception",
            137 => "Killed",
            139 => "Segmentation fault",
            _ => return,
        };
        // (a blank where tcsh would add `(core dumped)`)
        let _ = writeln!(self.err, "{line} ");
    }

    /// tcsh's `which <name>` for a program outside FreeSurfer (`bc`): the first `<folder>/<name>`
    /// of `PATH` that is an executable file, else `<name>: Command not found.` (both on standard
    /// output); `true` when found.
    pub fn which_line(&mut self, name: &str) -> (bool, String) {
        let path = self.var("PATH").unwrap_or_default();
        let sep = if cfg!(windows) { ';' } else { ':' };
        for d in path.split(sep) {
            let d = if d.is_empty() { "." } else { d };
            let full = format!("{d}/{name}");
            if is_executable(&self.path(&full)) {
                return (true, full);
            }
        }
        (false, format!("{name}: Command not found."))
    }

    /// `mv from to` (GNU mv): into `to` when it is a folder; its message and status 1 when the
    /// move fails.
    pub fn mv(&mut self, from: &str, to: &str) -> u8 {
        let src = self.path(from);
        let mut shown = to.to_owned();
        let mut dst = self.path(to);
        if from != "/dev/null"
            && std::fs::metadata(&dst).is_ok_and(|m| m.is_dir())
            && std::fs::symlink_metadata(&src).is_ok_and(|m| !m.is_dir())
        {
            let base = crate::csh::basename(from);
            shown = format!("{}/{base}", pathsep::trim_end_seps_str(to));
            dst = dst.join(base);
        }
        // /dev/null is never moved (Linux: its folder is the system's)
        let e = if from == "/dev/null" {
            Some("Permission denied".to_owned())
        } else {
            if let Err(e) = std::fs::symlink_metadata(&src) {
                let _ = writeln!(self.err, "mv: cannot stat {}: {}", quoted(from), reason(&e));
                return 1;
            }
            std::fs::rename(&src, &dst).err().map(|e| reason(&e))
        };
        match e {
            None => 0,
            Some(r) => {
                let _ = writeln!(
                    self.err,
                    "mv: cannot move {} to {}: {r}",
                    quoted(from),
                    quoted(&shown)
                );
                1
            }
        }
    }

    /// `rm -r name` (GNU rm): a missing name `rm: cannot remove 'name': No such file or
    /// directory`.
    pub fn rm_r(&mut self, name: &str) {
        let p = self.path(name);
        let r = match std::fs::symlink_metadata(&p) {
            Err(e) => Err(e),
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(&p),
            Ok(_) => std::fs::remove_file(&p),
        };
        if let Err(e) = r {
            let _ = writeln!(
                self.err,
                "rm: cannot remove {}: {}",
                quoted(name),
                reason(&e)
            );
        }
    }

    /// `fs_time prog args...` (module documentation) around `run`, which runs `prog` with its `nargs` arguments: its status, and the
    /// lines `fs_time` adds after its output.
    pub fn fs_time_with(
        &mut self,
        prog: &str,
        nargs: usize,
        run: impl FnOnce(&mut Self) -> u8,
    ) -> (u8, String) {
        // fs_time's setenvs reach the command
        if self.var("FS_TIME_ALLOW").is_none() {
            self.env.set("FS_TIME_ALLOW", "1");
        }
        if self.var("FSTIME_LOAD").is_none() {
            self.env.set("FSTIME_LOAD", "1");
        }
        let gnu_time = cfg!(target_os = "linux") && Path::new("/usr/bin/time").exists();
        if self.var("FS_TIME_ALLOW").as_deref() == Some("0") || !gnu_time {
            return (run(self), String::new());
        }
        let load = self.var("FSTIME_LOAD").as_deref() != Some("0");
        let loads = if load { load_averages() } else { None };
        let dt = self.date_stamp();
        let before = Usage::now();
        let t0 = Instant::now();
        let status = run(self);
        let mut out = String::new();
        let elapsed = t0.elapsed();
        let after = Usage::now();
        match status {
            0 => {}
            // (a program a signal ended has the shell's status, 128 and the signal)
            129..=159 => {
                out.push_str(&format!("Command terminated by signal {}\n", status - 128));
            }
            _ => out.push_str(&format!("Command exited with non-zero status {status}\n")),
        }
        let (u, s) = (
            after.utime.saturating_sub(before.utime),
            after.stime.saturating_sub(before.stime),
        );
        // ticks of 1/100 s
        let hund = |t: u64| format!("{}.{:02}", t / 100, t % 100);
        let r_ms = elapsed.as_millis() as u64;
        let pct = match ((u + s) * 10 * 100).checked_div(r_ms) {
            Some(p) => format!("{p}%"),
            None => "?%".to_owned(),
        };
        let upt = match &loads {
            Some(l) => format!("L {l}"),
            None => String::new(),
        };
        let line = format!(
            "@#@FSTIME  {dt} {prog} N {nargs} e {}.{:02} S {} U {} P {pct} M {} F {} R {} W 0 c {} w {} I {} O {} {upt}\n",
            elapsed.as_secs(),
            elapsed.subsec_millis() / 10,
            hund(s),
            hund(u),
            after.hwm_kb,
            after.majflt.saturating_sub(before.majflt),
            after.minflt.saturating_sub(before.minflt),
            after.nvcsw.saturating_sub(before.nvcsw),
            after.vcsw.saturating_sub(before.vcsw),
            after.read_blocks.saturating_sub(before.read_blocks),
            after.write_blocks.saturating_sub(before.write_blocks),
        );
        out.push_str(&line);
        if load && let Some(l) = load_averages() {
            let dt2 = self.date_stamp();
            out.push_str(&format!("@#@FSLOADPOST {dt2} {prog} N {nargs} {l}\n"));
        }
        (status, out)
    }

    /// `UpdateNeeded target sources...` (FreeSurfer's csh script): its output (`1` when the
    /// target is missing, a source is missing, or a source is newer than the target, else `0`)
    /// and status (1 for a missing source).
    pub fn update_needed(&self, target: &str, sources: &[String]) -> (String, u8) {
        let tp = self.path(target);
        let Ok(tm) = std::fs::metadata(&tp) else {
            return ("1".to_owned(), 0);
        };
        let t_mod = tm.modified().ok();
        for s in sources {
            let Ok(sm) = std::fs::metadata(self.path(s)) else {
                return ("1".to_owned(), 1);
            };
            // coreutils' test -nt: newer modification time (nanoseconds)
            if let (Some(a), Some(b)) = (sm.modified().ok(), t_mod)
                && a > b
            {
                return ("1".to_owned(), 0);
            }
        }
        ("0".to_owned(), 0)
    }

    /// `fsr-checkxopts file` (FreeSurfer's tcsh script): its message (`ERROR: cannot find
    /// <file>`, `ERROR: multiple occurrences of a command in expert options file <file>`) on
    /// standard output and its status: the lines without `#`, their first words (blank lines'
    /// empty), compared with the same without repeats.
    pub fn checkxopts(&mut self, file: &str) -> u8 {
        if !self.exists(file) {
            self.say(&format!("ERROR: cannot find {file}"));
            return 1;
        }
        let text = std::fs::read(self.path(file)).unwrap_or_default();
        let mut firsts: Vec<Vec<u8>> = Vec::new();
        if !text.is_empty() {
            let body = text.strip_suffix(b"\n").unwrap_or(&text);
            for line in body.split(|&b| b == b'\n') {
                if line.contains(&b'#') {
                    continue;
                }
                let first = line
                    .split(|&b| b == b' ' || b == b'\t')
                    .find(|w| !w.is_empty())
                    .unwrap_or(&[]);
                firsts.push(first.to_vec());
            }
        }
        let n1 = firsts.len();
        firsts.sort();
        firsts.dedup();
        if n1 != firsts.len() {
            self.say(&format!(
                "ERROR: multiple occurrences of a command in expert options file {file}"
            ));
            return 1;
        }
        0
    }

    /// `fs_temp_dir --scratch --base <base>` (FreeSurfer's program): a new folder
    /// `<base>/tmp.XXXXXX` (mode 0700), printed; its message and status 1 when it cannot be made.
    pub fn fs_temp_dir(&mut self, base: &str) -> (u8, String) {
        let mut env = self.env.clone();
        env.set("FS_TMPDIR", base);
        let dir = PathBuf::from(self.pwd());
        let mut g = Globals::new(self.g.notices.mode());
        match larmorx_freesurfer_core::utils::make_temp_dir(
            &mut g,
            &env,
            Some(&dir),
            &mut *self.err,
        ) {
            Ok(d) if !d.is_empty() => (0, d),
            _ => (1, String::new()),
        }
    }

    /// The script's notices, at its end.
    pub fn finish(&mut self, status: u8) -> u8 {
        let _ = self.out.flush();
        self.g.notices.print(self.err);
        status
    }
}

/// `uname -a` (module documentation).
pub fn uname_a(env: &Environment) -> String {
    let u = system::uname(env);
    let (sys, node, rel, mach) = match &u {
        Some(u) => (
            u.sysname.as_str(),
            u.nodename.as_str(),
            u.release.as_str(),
            u.machine.as_str(),
        ),
        None => ("unknown", "unknown", "unknown", std::env::consts::ARCH),
    };
    let version = std::fs::read_to_string("/proc/sys/kernel/version")
        .map(|v| v.trim_end_matches('\n').to_owned())
        .unwrap_or_default();
    if sys == "Linux" {
        format!("{sys} {node} {rel} {version} {mach} {mach} {mach} GNU/Linux")
    } else {
        format!("{sys} {node} {rel} {version} {mach}")
    }
}

/// The part of `name` that `at` (a prefix of `full`, its absolute form) stands for, as GNU
/// mkdir names it: the name as given up to that part.
fn shown_part(name: &str, full: &Path, at: &Path) -> String {
    let rest = full
        .strip_prefix(at)
        .map(|r| r.components().count())
        .unwrap_or(0);
    let name = pathsep::trim_end_seps_str(name);
    let ends = name.bytes().enumerate().filter(|b| pathsep::is_sep(b.1));
    let mut ends: Vec<usize> = ends.map(|b| b.0).collect();
    ends.push(name.len());
    match ends.len().saturating_sub(rest) {
        0 => String::new(),
        keep => name[..ends[keep - 1]].to_owned(),
    }
}

/// An I/O error's text as the C library gives it (Linux's `errno`).
pub fn reason(e: &std::io::Error) -> String {
    match errno_of(e) {
        Some(n) => strerror(n),
        None => e.to_string(),
    }
}

/// Whether `p` is a file the user may run (elsewhere than on Unix: a file).
fn is_executable(p: &Path) -> bool {
    match std::fs::metadata(p) {
        Ok(m) if m.is_file() => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                m.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                true
            }
        }
        _ => false,
    }
}

/// One pipe holding a program's two streams ([`Sh::run_merged`]).
#[derive(Default)]
struct Pipe {
    /// What the pipe holds.
    bytes: Vec<u8>,
    /// Standard output's buffer.
    out: Vec<u8>,
    /// The start of the current line of standard error, while its kind is not known.
    line: Vec<u8>,
    /// The current line of standard error: larmorx's notice (`Some(true)`), the program's
    /// (`Some(false)`), or not yet known.
    note: Option<bool>,
    /// larmorx's notice lines.
    notes: Vec<u8>,
}

const PIPE_BUFFER: usize = 4096;
const NOTE: &[u8] = b"larmorx: ";
/// The starts of the lines FreeSurfer's C++ programs write through `std::cerr` (`fs::error`,
/// `fs::warning`, `fs::fatal`, `ErrorPrintf`, `ErrorExit`): `std::cerr` is tied to `std::cout`,
/// which flushes standard output first.
const CERR: [&[u8]; 2] = [b"error: ", b"warning: "];

impl Pipe {
    fn put_out(&mut self, b: &[u8]) {
        self.out.extend_from_slice(b);
        while self.out.len() >= PIPE_BUFFER {
            let rest = self.out.split_off(PIPE_BUFFER);
            let full = std::mem::replace(&mut self.out, rest);
            self.bytes.extend_from_slice(&full);
        }
    }
    fn flush_out(&mut self) {
        let o = std::mem::take(&mut self.out);
        self.bytes.extend_from_slice(&o);
    }
    fn put_err(&mut self, b: &[u8]) {
        for &c in b {
            match self.note {
                Some(true) => self.notes.push(c),
                Some(false) => self.bytes.push(c),
                None => {
                    self.line.push(c);
                    let l = &self.line;
                    let open = |p: &[u8]| p.starts_with(l) && l.len() < p.len();
                    if c != b'\n' && (open(NOTE) || CERR.iter().any(|p| open(p))) {
                        continue;
                    }
                    let note = l.starts_with(NOTE);
                    if CERR.iter().any(|p| l.starts_with(p)) {
                        self.flush_out();
                    }
                    let l = std::mem::take(&mut self.line);
                    if note {
                        self.notes.extend_from_slice(&l);
                    } else {
                        self.bytes.extend_from_slice(&l);
                    }
                    self.note = Some(note);
                }
            }
            if c == b'\n' {
                self.note = None;
            }
        }
    }
    fn end(&mut self) {
        self.flush_out();
        let l = std::mem::take(&mut self.line);
        self.bytes.extend_from_slice(&l);
    }
}

type Sink<'p, 's> = &'p std::cell::RefCell<&'s mut dyn FnMut(&[u8])>;
struct PipeOut<'p, 's>(&'p std::cell::RefCell<Pipe>, Sink<'p, 's>);
struct PipeErr<'p, 's>(&'p std::cell::RefCell<Pipe>, Sink<'p, 's>);

/// Gives what the pipe holds to the sink.
fn pass_on(pipe: &std::cell::RefCell<Pipe>, to: Sink) {
    let b = std::mem::take(&mut pipe.borrow_mut().bytes);
    if !b.is_empty() {
        (to.borrow_mut())(&b);
    }
}

impl Write for PipeOut<'_, '_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().put_out(b);
        pass_on(self.0, self.1);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.borrow_mut().flush_out();
        pass_on(self.0, self.1);
        Ok(())
    }
}

impl Write for PipeErr<'_, '_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().put_err(b);
        pass_on(self.0, self.1);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Why `path` did not open, as Linux says it: a folder of its name that is a file is `Not a
/// directory` (ENOTDIR) on every system (Windows says `No such file or directory`).
fn open_reason(path: &Path, e: &std::io::Error) -> String {
    let file_parent = path
        .ancestors()
        .skip(1)
        .any(|a| std::fs::metadata(a).is_ok_and(|m| !m.is_dir()));
    if file_parent {
        "Not a directory".to_owned()
    } else {
        reason(e)
    }
}

/// A stream that gives what is written to it to a sink.
struct Given<'a>(&'a mut dyn FnMut(&[u8]));

impl Write for Given<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        (self.0)(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Opens `path` to add to it (created when missing).
fn open_to_add(path: &Path) -> std::io::Result<std::fs::File> {
    if std::fs::metadata(path).is_ok_and(|m| m.is_dir()) {
        return Err(std::io::Error::from(std::io::ErrorKind::IsADirectory));
    }
    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
}

/// Appends `text` to `path` (created when missing).
fn append_to(path: &Path, text: &[u8]) -> std::io::Result<()> {
    open_to_add(path)?.write_all(text)
}

/// The three load averages as procps' `uptime` prints them (`%.2f`, C locale), from
/// `/proc/loadavg`; `None` without it.
fn load_averages() -> Option<String> {
    let s = std::fs::read_to_string("/proc/loadavg").ok()?;
    let v: Vec<f64> = s
        .split_ascii_whitespace()
        .take(3)
        .filter_map(|w| w.parse().ok())
        .collect();
    (v.len() == 3).then(|| format!("{:.2} {:.2} {:.2}", v[0], v[1], v[2]))
}

/// The process's resource figures (`/proc/self`; zeros where they cannot be read).
#[derive(Default)]
struct Usage {
    utime: u64,
    stime: u64,
    minflt: u64,
    majflt: u64,
    hwm_kb: u64,
    vcsw: u64,
    nvcsw: u64,
    read_blocks: u64,
    write_blocks: u64,
}

impl Usage {
    fn now() -> Usage {
        let mut u = Usage::default();
        if let Ok(stat) = std::fs::read_to_string("/proc/self/stat")
            && let Some(close) = stat.rfind(')')
        {
            // the fields after the command's name, from field 3 (state)
            let f: Vec<&str> = stat[close + 1..].split_ascii_whitespace().collect();
            let at = |n: usize| f.get(n - 3).and_then(|v| v.parse().ok()).unwrap_or(0);
            u.minflt = at(10);
            u.majflt = at(12);
            u.utime = at(14);
            u.stime = at(15);
        }
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for l in status.lines() {
                let num = |l: &str| -> u64 {
                    l.split_ascii_whitespace()
                        .nth(1)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0)
                };
                if l.starts_with("VmHWM:") {
                    u.hwm_kb = num(l);
                } else if l.starts_with("voluntary_ctxt_switches:") {
                    u.vcsw = num(l);
                } else if l.starts_with("nonvoluntary_ctxt_switches:") {
                    u.nvcsw = num(l);
                }
            }
        }
        if let Ok(io) = std::fs::read_to_string("/proc/self/io") {
            for l in io.lines() {
                let num = |l: &str| -> u64 {
                    l.split_ascii_whitespace()
                        .nth(1)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0)
                };
                if l.starts_with("read_bytes:") {
                    u.read_blocks = num(l) / 512;
                } else if l.starts_with("write_bytes:") {
                    u.write_blocks = num(l) / 512;
                }
            }
        }
        u
    }
}

/// `bc -l`'s `<seconds>/3600` (20 decimals, truncated) printed by coreutils' `printf %5.2f`
/// (the decimal read as an x87 `long double`, rounded to two places), then read back as a word
/// (the leading blanks dropped): the scripts' `...-Run-Time-Hours`.
pub fn run_time_hours(seconds: i64) -> String {
    run_time_in(seconds, 3600)
}

/// [`run_time_hours`] for `bc -l`'s `<seconds>/<per>` (`per` above 0; 3600 for hours).
pub fn run_time_in(seconds: i64, per: u128) -> String {
    run_time_with(seconds, per, 2)
}

/// [`run_time_in`] with `places` decimals (1 to 9; `printf %6.3f`: 3).
pub fn run_time_with(seconds: i64, per: u128, places: u32) -> String {
    let neg = seconds < 0;
    let s = seconds.unsigned_abs() as u128;
    // the value in units of 1e-20 of `per` seconds, truncated as bc's scale 20
    let units = s * 100_000_000_000_000_000_000u128 / per;
    // printf rounds the long double nearest to it: ties of two places only when the hundredths'
    // rest is exactly half (5e17 units; so for other places), decided by the long double's side of
    // the decimal
    let step = 10u128.pow(20 - places);
    let hundredths = units / step;
    let rest = units % step;
    let half = step / 2;
    let up = match rest.cmp(&half) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => long_double_above(units, 20),
    };
    let h = hundredths + u128::from(up);
    let one = 10u128.pow(places);
    let width = places as usize;
    let text = format!("{}.{:0width$}", h / one, h % one);
    if neg { format!("-{text}") } else { text }
}

/// Whether the 64-bit-mantissa binary number nearest to `units * 10^-places` (round half to
/// even) is above it.
fn long_double_above(units: u128, places: u32) -> bool {
    // value = units / 10^places = m * 2^e with m of 64 bits: find e so that 2^63 <= units *
    // 2^-e / 10^places < 2^64, compare the rounded m * 2^e with the value exactly
    if units == 0 {
        return false;
    }
    let den = num_pow10(places);
    // scale = 2^k numerator or denominator
    let mut e: i32 = 0;
    // value * 2^-e in [2^63, 2^64)
    let ge = |num: &Big, den: &Big, bits: u32| -> bool { num.ge(&den.shl(bits)) };
    let mut num = Big::from(units);
    let mut d = den.clone();
    // bring value into [2^63, 2^64)
    loop {
        if !ge(&num, &d, 63) {
            num = num.shl(1);
            e -= 1;
        } else if ge(&num, &d, 64) {
            d = d.shl(1);
            e += 1;
        } else {
            break;
        }
    }
    let _ = e;
    // m = floor(num / d), remainder r
    let (m, r) = num.divmod_small(&d);
    let twice_r = r.shl(1);
    match twice_r.cmp(&d) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => m & 1 == 1,
    }
}

fn num_pow10(p: u32) -> Big {
    let mut b = Big::from(1);
    for _ in 0..p {
        b = b.mul_small(10);
    }
    b
}

/// A small unsigned big integer (base 2^32 limbs, little end first) for [`long_double_above`].
#[derive(Clone, Debug, PartialEq, Eq)]
struct Big(Vec<u32>);

impl Big {
    fn from(v: u128) -> Big {
        let mut l = Vec::new();
        let mut v = v;
        while v > 0 {
            l.push(v as u32);
            v >>= 32;
        }
        Big(l)
    }
    fn trim(mut self) -> Big {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }
    fn mul_small(&self, k: u32) -> Big {
        let mut carry = 0u64;
        let mut out = Vec::with_capacity(self.0.len() + 1);
        for &x in &self.0 {
            let t = u64::from(x) * u64::from(k) + carry;
            out.push(t as u32);
            carry = t >> 32;
        }
        if carry > 0 {
            out.push(carry as u32);
        }
        Big(out).trim()
    }
    fn shl(&self, bits: u32) -> Big {
        let words = (bits / 32) as usize;
        let b = bits % 32;
        let mut out = vec![0u32; words];
        let mut carry = 0u32;
        for &x in &self.0 {
            if b == 0 {
                out.push(x);
            } else {
                out.push((x << b) | carry);
                carry = x >> (32 - b);
            }
        }
        if carry > 0 {
            out.push(carry);
        }
        Big(out).trim()
    }
    fn cmp(&self, o: &Big) -> std::cmp::Ordering {
        let (a, b) = (self.clone().trim(), o.clone().trim());
        a.0.len()
            .cmp(&b.0.len())
            .then_with(|| a.0.iter().rev().cmp(b.0.iter().rev()))
    }
    fn ge(&self, o: &Big) -> bool {
        self.cmp(o) != std::cmp::Ordering::Less
    }
    fn sub(&self, o: &Big) -> Big {
        let mut out = Vec::with_capacity(self.0.len());
        let mut borrow = 0i64;
        for i in 0..self.0.len() {
            let mut t = i64::from(self.0[i]) - borrow - i64::from(*o.0.get(i).unwrap_or(&0));
            borrow = 0;
            if t < 0 {
                t += 1 << 32;
                borrow = 1;
            }
            out.push(t as u32);
        }
        Big(out).trim()
    }
    /// `(self / d, self % d)` for a quotient below 2^64 (long division by bits).
    fn divmod_small(&self, d: &Big) -> (u64, Big) {
        let mut q = 0u64;
        let mut r = self.clone();
        for bit in (0..64).rev() {
            let t = d.shl(bit);
            if r.ge(&t) {
                r = r.sub(&t);
                q |= 1 << bit;
            }
        }
        (q, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program that prints a buffer's worth of lines, looks at the log it goes to, and ends.
    fn slow(args: &[String], _: &Settings, out: &mut dyn Write, _: &mut dyn Write) -> u8 {
        let g = Globals::new(larmorx_core::defects::UpstreamDefects::Fix);
        let streams = larmorx_freesurfer_core::cstdout::streams(&g, out);
        {
            let mut o = streams.out();
            for k in 0..1000 {
                let _ = writeln!(o, "line {k}");
            }
        }
        let so_far = std::fs::read_to_string(&args[0]).expect("the log");
        std::fs::write(&args[1], so_far.lines().next().unwrap_or("")).expect("written");
        streams.finish(false);
        0
    }

    /// The first lines of a program are in the log while it runs.
    #[test]
    fn the_log_grows_while_a_program_runs() {
        let dir = tempfile::tempdir().expect("a folder");
        let settings = Settings {
            threads: 1,
            mode: larmorx_core::defects::UpstreamDefects::Fix,
            env: Environment::default(),
            dir: Some(dir.path().to_path_buf()),
        };
        let name = |n: &str| dir.path().join(n).to_string_lossy().into_owned();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut sh = Sh::new("test", &settings, &mut out, &mut err);
        let lf = Log {
            name: name("log"),
            fixed: None,
        };
        let table = [Program {
            name: "slow",
            run: slow,
        }];
        let args = [name("log"), name("seen")];
        let ends = sh.tee_merged(&lf, &[&table], "slow", &args, false);
        assert_eq!(ends, (0, 0));
        assert_eq!(std::fs::read_to_string(name("seen")).unwrap(), "line 0");
        let log = std::fs::read(name("log")).unwrap();
        assert_eq!(log, out);
        assert!(log.ends_with(b"line 999\n"));
    }

    #[test]
    fn canonical_names() {
        let c = Path::new("/a/b");
        assert_eq!(canonical(c, "x/../y"), PathBuf::from("/a/b/y"));
        assert_eq!(canonical(c, "../../.."), PathBuf::from("/"));
        assert_eq!(canonical(c, "/p/./q/"), PathBuf::from("/p/q"));
    }

    #[test]
    fn hours_as_printf_prints_them() {
        // measured: `printf %5.2f $(echo <s>/3600 | bc -l)` in the C locale
        for (secs, h) in [
            (0, "0.00"),
            (17, "0.00"),
            (18, "0.00"),
            (54, "0.01"),
            (90, "0.03"),
            (126, "0.04"),
            (162, "0.05"),
            (198, "0.05"),
            (1818, "0.50"),
            (3600, "1.00"),
        ] {
            assert_eq!(run_time_hours(secs), h, "{secs} s");
        }
    }

    /// Three places, recon-all's (`printf %6.3f` of coreutils 8.32).
    #[test]
    fn hours_with_three_places() {
        for (secs, h) in [
            (0, "0.000"),
            (1, "0.000"),
            (2, "0.001"),
            (9, "0.002"),
            (27, "0.007"),
            (45, "0.013"),
            (63, "0.018"),
            (81, "0.023"),
            (99, "0.027"),
            (7533, "2.092"),
            (17999, "5.000"),
            (10260, "2.850"),
            (86409, "24.003"),
            (999999, "277.777"),
        ] {
            assert_eq!(run_time_with(secs, 3600, 3), h, "{secs} s");
        }
    }

    #[test]
    fn read_again_forms() {
        assert!(read_again("a b") && read_again("a*") && read_again("~x") && read_again(""));
        assert!(!read_again("/a/b-c.mgz") && !read_again("x["));
    }
}
