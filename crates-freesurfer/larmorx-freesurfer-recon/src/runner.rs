// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! How recon-all runs a program: in its own process (every program this package has), or as a program
//! of its own, for one that may never be linked with FreeSurfer's code, or one that is not ported and
//! that the user's own FreeSurfer has. Which way a program takes is data ([`APART`]). Several programs
//! side by side ([`side_by_side`]), and the system's commands on files ([`file_command`]).

use std::cell::RefCell;
use std::io::{Read, Write};
use std::process::Stdio;
use std::sync::Arc;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh::basename;
use larmorx_freesurfer_volumes::script::Sh;

use crate::common::{copy, external};
use crate::registry;

/// A program of another package of larmorx's (`docs/licensing.md`), which runs as a process of its own.
pub struct Apart {
    pub prog: &'static str,
    /// larmorx's program that has it, in its family `freesurfer`.
    pub ours: &'static str,
    /// The environment variable that names that program's file.
    pub var: &'static str,
}

/// The programs that run apart.
pub const APART: &[Apart] = &[
    Apart {
        prog: "tkregister2_cmdl",
        ours: "larmorx-nc-tkregister2",
        var: "LARMORX_NC_TKREGISTER2_BIN",
    },
    Apart {
        prog: "talairach_avi",
        ours: "larmorx",
        var: "LARMORX_BIN",
    },
];

/// The file that has `prog` and the words before its arguments: larmorx's program where its variable, this
/// program's own folder or the `PATH` has it, else (no words) the user's own FreeSurfer's.
fn found_apart(sh: &mut Sh, a: &Apart) -> Option<(String, Vec<String>)> {
    let named = sh.var(a.var).filter(|p| !p.is_empty());
    let suffix = std::env::consts::EXE_SUFFIX;
    let beside = || {
        let here = std::env::current_exe().ok()?;
        let p = here.parent()?.join(format!("{}{suffix}", a.ours));
        p.is_file().then(|| p.to_string_lossy().into_owned())
    };
    let ours = named
        .or_else(beside)
        .or_else(|| elsewhere(sh, &format!("{}{suffix}", a.ours)));
    if let Some(path) = ours {
        let mode = if sh.reproduce() { "reproduce" } else { "fix" };
        let words = ["--upstream-defects", mode, "freesurfer", a.prog];
        return Some((path, words.map(str::to_owned).to_vec()));
    }
    elsewhere(sh, a.prog).map(|path| (path, Vec::new()))
}

/// The status a shell gives a program that ended by `SIGABRT`.
const ABORT: u8 = 134;

/// What runs instead of a program: its status and what it prints; `None`: the program itself.
pub type StandIn = Arc<dyn Fn(&Settings, &str, &[String]) -> Option<(u8, Vec<u8>)> + Send + Sync>;

thread_local! {
    static INSTEAD: RefCell<Option<StandIn>> = const { RefCell::new(None) };
}

/// Runs `f` with `stand_in` in the place of the programs of recon-all's steps, in this thread and the ones
/// that run side by side: for the comparison of whole runs with the script's, whose programs are
/// replaced in the same way.
pub fn with_stand_in<T>(stand_in: StandIn, f: impl FnOnce() -> T) -> T {
    let before = INSTEAD.replace(Some(stand_in));
    let done = f();
    INSTEAD.set(before);
    done
}

/// Whether the programs are replaced.
pub fn stand_in() -> bool {
    INSTEAD.with_borrow(Option::is_some)
}

/// Runs `prog`: its two streams, in the order they come, go to `sink` as they come; its status. A
/// fault of the port's own in the program is the program's crash (status 134), never recon-all's end.
pub fn run(sh: &mut Sh, prog: &str, args: &[String], sink: &mut dyn FnMut(&[u8])) -> u8 {
    if let Some(f) = INSTEAD.with_borrow(Clone::clone)
        && let Some((status, text)) = f(&sh.settings(), prog, args)
    {
        sink(&text);
        return status;
    }
    if let Some(a) = APART.iter().find(|a| a.prog == prog) {
        sh.starts(prog, args);
        let Some((path, before)) = found_apart(sh, a) else {
            sink(format!("{prog}: Command not found.\n").as_bytes());
            return 1;
        };
        if before.is_empty() {
            let _ = writeln!(
                sh.err,
                "larmorx: {}: {path} runs ({}, larmorx's program for {prog}, is not installed)",
                sh.name, a.ours
            );
        }
        return apart(sh, &path, &[&before[..], args].concat(), sink);
    }
    if FILE_COMMANDS.contains(&prog) {
        let (status, text) = aside(sh, |sh| file_command(sh, prog, args).unwrap_or(1));
        sink(&text);
        return status;
    }
    if registry::find(prog).is_none()
        && let Some(path) = elsewhere(sh, prog)
    {
        let _ = writeln!(
            sh.err,
            "larmorx: {}: {path} runs (larmorx has no port of {prog})",
            sh.name
        );
        return apart(sh, &path, args, sink);
    }
    sh.run_merged_live(registry::TABLES, prog, args, true, sink)
}

/// `prog args` in a script, its two streams the script's own; its status.
pub fn straight(sh: &mut Sh, prog: &str, args: &[String]) -> u8 {
    let out = std::mem::replace(&mut sh.out, Box::leak(Box::new(std::io::sink())));
    let status = captured(sh, prog, args, out);
    let _ = out.flush();
    sh.out = out;
    sh.signal_line(status);
    status
}

/// `prog args` with its standard output going to `to` (`` `prog args` ``, or a file), its standard error the
/// script's; its status.
pub fn captured(sh: &mut Sh, prog: &str, args: &[String], to: &mut dyn Write) -> u8 {
    let replaced = INSTEAD.with_borrow(Clone::clone);
    if let Some(f) = replaced
        && let Some((status, text)) = f(&sh.settings(), prog, args)
    {
        let _ = to.write_all(&text);
        return status;
    }
    let ported = registry::find(prog).filter(|_| !APART.iter().any(|a| a.prog == prog));
    let Some(p) = ported else {
        return run(sh, prog, args, &mut |b| {
            let _ = to.write_all(b);
        });
    };
    sh.starts(prog, args);
    let settings = sh.settings();
    let go = || (p.run)(args, &settings, to, &mut *sh.err);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(go)).unwrap_or(ABORT)
}

/// Whether recon-all has a way to run `prog`: ported, another package's, or on the user's `PATH`.
pub fn there_is(sh: &mut Sh, prog: &str) -> bool {
    stand_in()
        || registry::find(prog).is_some()
        || APART
            .iter()
            .any(|a| a.prog == prog && found_apart(sh, a).is_some())
        || FILE_COMMANDS.contains(&prog)
        || elsewhere(sh, prog).is_some()
}

/// A program of the user's: a file, or a name on the `PATH`.
fn elsewhere(sh: &mut Sh, prog: &str) -> Option<String> {
    if pathsep::has_sep_str(prog) {
        return sh.exists(prog).then(|| prog.to_owned());
    }
    let (found, path) = sh.which_line(prog);
    found.then_some(path)
}

/// The system's commands the steps use on files.
const FILE_COMMANDS: &[&str] = &["cp", "rm", "ln", "mv"];

/// `cp [-f] [-p] from to`, `cp names... folder`, `rm [-f | -Rf] names...`, `ln -s to [name]` or `mv -f [-v] from to` (GNU's), its messages on the shell's standard error: its
/// status; `None` for another command.
pub fn file_command(sh: &mut Sh, prog: &str, args: &[String]) -> Option<u8> {
    let (flags, names): (Vec<&String>, Vec<&String>) =
        args.iter().partition(|a| a.starts_with('-'));
    let has = |f: &str| flags.iter().any(|a| *a == f);
    match (prog, &names[..]) {
        ("cp", [from, to]) if !sh.path(to).is_dir() => {
            // (`-f`: a file there that cannot be written is removed first)
            if has("-f") && sh.path(to).is_file() {
                let locked = std::fs::OpenOptions::new().write(true).open(sh.path(to));
                if locked.is_err() && sh.exists(from) {
                    sh.rm_f(to);
                }
            }
            Some(copy(sh, from, to, has("-p")))
        }
        ("cp", [names @ .., folder]) if !names.is_empty() => {
            if !sh.path(folder).is_dir() {
                let _ = writeln!(sh.err, "cp: target '{folder}' is not a directory");
                return Some(1);
            }
            let mut status = 0;
            for n in names {
                status |= copy(sh, n, &format!("{folder}/{}", basename(n)), has("-p"));
            }
            Some(status)
        }
        ("ln", [to, name]) => Some(link(sh, to, name)),
        ("ln", [to]) => Some(link(sh, to, &basename(to))),
        ("mv", [from, to]) => {
            let status = sh.mv(from, to);
            if status == 0 && has("-v") {
                let to = if sh.path(to).is_dir() {
                    format!("{to}/{}", basename(from))
                } else {
                    (*to).clone()
                };
                let _ = writeln!(sh.err, "renamed '{from}' -> '{to}'");
            }
            Some(status)
        }
        ("rm", names) => {
            let mut status = 0;
            for n in names {
                let there = std::fs::symlink_metadata(sh.path(n)).is_ok();
                if has("-Rf") {
                    sh.rm_rf(n);
                } else if has("-f") {
                    sh.rm_f(n);
                } else {
                    sh.rm(n);
                }
                if std::fs::symlink_metadata(sh.path(n)).is_ok()
                    || !(there || has("-f") || has("-Rf"))
                {
                    status = 1;
                }
            }
            Some(status)
        }
        _ => None,
    }
}

/// `ln -s to name`: its message and status 1 when it fails; where the system has no such links (Windows
/// without the right), a copy.
pub fn link(sh: &mut Sh, to: &str, name: &str) -> u8 {
    let at = sh.path(name);
    #[cfg(unix)]
    let done = std::os::unix::fs::symlink(to, &at);
    #[cfg(windows)]
    let done = {
        // (a link to a folder is another kind of link here)
        let beside = at.parent().map_or_else(|| sh.path(to), |d| d.join(to));
        if beside.is_dir() {
            std::os::windows::fs::symlink_dir(to, &at).or_else(|_| copy_folder(&beside, &at))
        } else {
            std::os::windows::fs::symlink_file(to, &at)
                .or_else(|_| std::fs::copy(beside, &at).map(|_| ()))
        }
    };
    let Err(e) = done else { return 0 };
    let why = larmorx_freesurfer_volumes::script::reason(&e);
    let _ = writeln!(sh.err, "ln: failed to create symbolic link '{name}': {why}");
    1
}

/// A folder with everything in it.
#[cfg(windows)]
fn copy_folder(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let there = to.join(e.file_name());
        if e.path().is_dir() {
            copy_folder(&e.path(), &there)?;
        } else {
            std::fs::copy(e.path(), there)?;
        }
    }
    Ok(())
}

/// Runs `f` in a shell like `sh` with its messages kept apart: its status and them.
pub fn aside(sh: &Sh, f: impl FnOnce(&mut Sh) -> u8) -> (u8, Vec<u8>) {
    let mut err = Vec::new();
    let status = f(&mut like(sh, &mut std::io::sink(), &mut err));
    (status, err)
}

/// A shell with the folder, the environment and the threads of `sh`, and streams of its own.
fn like<'a>(sh: &Sh, out: &'a mut dyn Write, err: &'a mut dyn Write) -> Sh<'a> {
    Sh {
        name: sh.name,
        g: Globals::new(sh.g.notices.mode()),
        threads: sh.threads,
        env: sh.env.clone(),
        cwd: sh.cwd.clone(),
        stack: Vec::new(),
        trace: sh.trace,
        out,
        err,
    }
}

/// The end of one of several commands that ran side by side.
pub struct Ended {
    /// Its number (FreeSurfer prints its process's; here they are threads of one process).
    pub id: usize,
    pub status: u8,
    /// What it printed.
    pub text: Vec<u8>,
    /// larmorx's notices.
    pub notes: Vec<u8>,
}

/// The stack of a program that runs beside others: the main thread's.
const STACK: usize = 8 << 20;

/// A command that runs beside others, or one that has ended.
enum Started<'s> {
    Thread(std::thread::ScopedJoinHandle<'s, Ended>),
    Ended(Ended),
}

/// Runs the commands side by side, all at once, each with the call's own thread count; the commands on files
/// among them before the others, one after the other.
pub fn side_by_side(sh: &Sh, jobs: &[Vec<String>]) -> Vec<Ended> {
    let (name, mode, trace) = (sh.name, sh.g.notices.mode(), sh.trace);
    let (threads, env, cwd) = (sh.threads, sh.env.clone(), sh.cwd.clone());
    let one = |k: usize, job: &[String]| {
        let (mut text, mut notes) = (Vec::new(), Vec::new());
        let status = {
            let mut sh = Sh {
                name,
                g: Globals::new(mode),
                threads,
                env: env.clone(),
                cwd: cwd.clone(),
                stack: Vec::new(),
                trace,
                out: &mut std::io::sink(),
                err: &mut notes,
            };
            match job {
                [] => 0,
                [prog, args @ ..] => run(&mut sh, prog, args, &mut |b| text.extend_from_slice(b)),
            }
        };
        Ended {
            id: k + 1,
            status,
            text,
            notes,
        }
    };
    let one = &one;
    let instead = INSTEAD.with_borrow(Clone::clone);
    std::thread::scope(|scope| {
        let on_files = |job: &[String]| {
            job.first()
                .is_some_and(|p| FILE_COMMANDS.contains(&p.as_str()))
        };
        let end = |k: usize, why: &str| Ended {
            id: k + 1,
            status: ABORT,
            text: format!("{why}\n").into_bytes(),
            notes: Vec::new(),
        };
        let started: Vec<_> = jobs
            .iter()
            .enumerate()
            .map(|(k, job)| {
                if on_files(job) {
                    return Started::Ended(one(k, job));
                }
                let thread = std::thread::Builder::new().stack_size(STACK);
                let instead = instead.clone();
                let thread = thread.spawn_scoped(scope, move || {
                    INSTEAD.set(instead);
                    one(k, job)
                });
                match thread {
                    Ok(t) => Started::Thread(t),
                    Err(e) => Started::Ended(end(k, &e.to_string())),
                }
            })
            .collect();
        started
            .into_iter()
            .enumerate()
            .map(|(k, t)| match t {
                Started::Thread(t) => t.join().unwrap_or_else(|_| end(k, "Abort")),
                Started::Ended(e) => e,
            })
            .collect()
    })
}

/// [`run`] with everything the program printed.
pub fn output(sh: &mut Sh, prog: &str, args: &[String]) -> (u8, Vec<u8>) {
    let mut bytes = Vec::new();
    let status = run(sh, prog, args, &mut |b| bytes.extend_from_slice(b));
    (status, bytes)
}

/// Runs a file with its two streams in one pipe, given to `sink` as they come; larmorx's own notice lines go to
/// the script's standard error, as those of a program of this process.
fn apart(sh: &mut Sh, path: &str, args: &[String], sink: &mut dyn FnMut(&[u8])) -> u8 {
    let started = std::io::pipe().and_then(|(from, to)| {
        let child = external(sh, path)
            .args(args)
            .stdin(Stdio::null())
            .stdout(to.try_clone()?)
            .stderr(to)
            .spawn()?;
        Ok((from, child))
    });
    let Ok((mut from, mut child)) = started else {
        sink(format!("{path}: Command not found.\n").as_bytes());
        return 1;
    };
    let mut lines = Lines::default();
    let mut buf = [0u8; 4096];
    while let Ok(n) = from.read(&mut buf) {
        if n == 0 {
            break;
        }
        let (text, notes) = lines.sort(&buf[..n]);
        sink(&text);
        let _ = sh.err.write_all(&notes);
    }
    sink(&lines.start);
    match child.wait() {
        Ok(s) => s.code().map_or_else(|| signal(&s), |c| c as u8),
        Err(_) => ABORT,
    }
}

/// The start of larmorx's notice lines.
const NOTE: &[u8] = b"larmorx: ";

/// A program's output as it comes, larmorx's notice lines taken out.
#[derive(Default)]
struct Lines {
    /// The start of a line that may be a notice.
    start: Vec<u8>,
    /// The line it is in: a notice or not (`None`: at its start).
    note: Option<bool>,
}

impl Lines {
    /// The program's own part of `bytes`, and the notices'.
    fn sort(&mut self, bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let (mut text, mut notes) = (Vec::new(), Vec::new());
        for &b in bytes {
            let note = match self.note {
                Some(n) => n,
                None => {
                    self.start.push(b);
                    if NOTE.starts_with(&self.start) && self.start.len() < NOTE.len() {
                        continue;
                    }
                    let n = self.start == NOTE;
                    let to = if n { &mut notes } else { &mut text };
                    to.append(&mut self.start);
                    self.note = (b != b'\n').then_some(n);
                    continue;
                }
            };
            if note { &mut notes } else { &mut text }.push(b);
            if b == b'\n' {
                self.note = None;
            }
        }
        (text, notes)
    }
}

/// The shell's status of a program a signal ended.
fn signal(s: &std::process::ExitStatus) -> u8 {
    #[cfg(unix)]
    if let Some(n) = std::os::unix::process::ExitStatusExt::signal(s) {
        return 128 + n as u8;
    }
    let _ = s;
    ABORT
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::run::{Environment, Program};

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
        let status = apart(&mut sh, "no-such-larmorx", &[], &mut |b| {
            got.extend_from_slice(b);
        });
        assert_eq!(
            (status, got.as_slice()),
            (1, &b"no-such-larmorx: Command not found.\n"[..])
        );
        assert!(!there_is(&mut sh, "talairach_avi"));
        assert!(there_is(&mut sh, "mri_convert"));
        assert!(!there_is(&mut sh, "mri_synthstrip"));
    }

    /// larmorx's notices among a program's lines, whatever pieces they come in.
    #[test]
    fn the_notices_of_a_program_apart() {
        let whole = b"larmor\nlarmorx: a note\none\n\nlarmorx: b\ntwo larmorx: c\nlar";
        for size in 1..=whole.len() {
            let mut l = Lines::default();
            let (mut text, mut notes) = (Vec::new(), Vec::new());
            for piece in whole.chunks(size) {
                let (t, n) = l.sort(piece);
                text.extend(t);
                notes.extend(n);
            }
            text.extend(l.start);
            assert_eq!(text, b"larmor\none\n\ntwo larmorx: c\nlar");
            assert_eq!(notes, b"larmorx: a note\nlarmorx: b\n");
        }
    }
}
