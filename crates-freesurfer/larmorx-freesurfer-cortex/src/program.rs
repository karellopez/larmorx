// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What the wave's programs share around their own `main` (larmorx's own code): the run's streams,
//! the first lines of every `main` (`handleVersionOption`, `ErrorInit`, `DiagInit`), the ends a
//! crash or a checked buffer gives (`reproduce`), an option without its value, and the files a
//! program keeps open until it ends.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::Defect;
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_core::version::handle_version_option;
use larmorx_freesurfer_surf::coords::Io;

use crate::stdout::Stdout;

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
pub const SEGFAULT: i32 = 139;
/// The status of a process ended by `SIGABRT`, as a shell reports it.
pub const ABORT: i32 = 134;

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut Stdout,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b Path>,
    /// A crash (`reproduce`) that loses the standard output not yet written out.
    pub lost: bool,
}

impl Run<'_, '_> {
    /// The library's view of the streams.
    pub fn io(&mut self) -> Io<'_> {
        Io {
            out: &mut *self.out,
            err: &mut *self.err,
            env: self.env,
        }
    }

    /// The end of a run by `SIGSEGV`.
    pub fn crash(&mut self) -> Fatal {
        self.lost = true;
        Fatal::Exit(SEGFAULT)
    }

    /// The end of a run by glibc's checked copy into a buffer too small.
    pub fn overflow(&mut self) -> Fatal {
        self.lost = true;
        let _ = self
            .err
            .write_all(b"*** buffer overflow detected ***: terminated\n");
        Fatal::Exit(ABORT)
    }
}

/// A program's own `main`: its original arguments (without the program's name).
pub type Main = fn(&mut Globals, &mut Run, &[String]) -> Result<(), Fatal>;

/// The entry point of the program `name`: its `main` run with its original arguments, the settings
/// and the two streams; the exit status. The notices of the run follow on standard error. Standard
/// output is written when the run ends; a crash (`reproduce`) loses what FreeSurfer had not
/// written out (all but its full 4,096-byte buffers).
pub fn run(
    name: &str,
    main: Main,
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    g.comm = larmorx_freesurfer_core::random::comm_of(name);
    let mut cout = Stdout::default();
    let mut cerr = LastByte {
        to: &mut *err,
        last: b'\n',
    };
    let (status, lost) = {
        let mut terr = log::TrackedErr::new(&g, &mut cerr);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
            lost: false,
        };
        let status = match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        };
        (status, r.lost || is_signal(status))
    };
    let text = if lost && g.notices.reproduce() {
        cout.before_a_crash()
    } else {
        cout.whole()
    };
    let _ = out.write_all(text);
    let _ = out.flush();
    if cerr.last != b'\n' && !g.notices.is_empty() {
        // (a crash in the middle of a line: the notices start on their own)
        let _ = cerr.write_all(b"\n");
    }
    g.notices.print(err);
    status
}

/// Standard error, with the last byte written.
struct LastByte<'a> {
    to: &'a mut dyn Write,
    last: u8,
}

impl Write for LastByte<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let n = self.to.write(b)?;
        if let Some(&x) = b[..n].last() {
            self.last = x;
        }
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

/// A status that a crash or an abort gives.
pub fn is_signal(status: u8) -> bool {
    i32::from(status) == SEGFAULT || i32::from(status) == ABORT
}

/// The first lines of a program's `main`: the version options (`handleVersionOption`: status 0 when
/// nothing else is given), `Progname`, `ErrorInit`, `DiagInit`; the arguments left (`argv[1]` first).
pub fn start(
    g: &mut Globals,
    r: &mut Run,
    name: &str,
    args: &[String],
) -> Result<Vec<String>, Fatal> {
    let argv: Vec<String> = std::iter::once(name.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, left) = handle_version_option(g, r.env, r.out, &argv, name);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    g.progname = left[0].clone();
    diag_init(g, r.env, r.out);
    Ok(left[1..].to_vec())
}

/// An option without its value at the end of the arguments, which FreeSurfer reads through a
/// `NULL` and crashes on: noted as `defect`; the end `reproduce` gives, or `<program>: option
/// <opt> needs <what>` on standard error and status 1.
pub fn missing_value(
    g: &mut Globals,
    r: &mut Run,
    defect: &'static Defect,
    name: &str,
    opt: &str,
    what: &str,
) -> Fatal {
    g.notices.add(
        defect,
        format!("{name}: option '{opt}' without its value: FreeSurfer reads a NULL argument and crashes (status 139)"),
    );
    if g.notices.reproduce() {
        return r.crash();
    }
    let _ = writeln!(r.err, "{name}: option {opt} needs {what}");
    Fatal::Exit(1)
}

/// A text file a program opens early and closes at its end (`fopen` "w" or "a"): created or
/// opened at once, its text written when it is closed (a crash keeps only its full buffers).
pub struct OutFile {
    file: std::fs::File,
    pub text: Stdout,
}

impl OutFile {
    /// `fopen(name, "w")`, or `"a"` with `append`; the error's `errno` (Linux's value) kept in `g`.
    pub fn open(g: &mut Globals, dir: Option<&Path>, name: &str, append: bool) -> Option<OutFile> {
        let mut o = std::fs::OpenOptions::new();
        if append {
            o.append(true).create(true);
        } else {
            o.write(true).create(true).truncate(true);
        }
        match o.open(resolve(dir, name)) {
            Ok(file) => Some(OutFile {
                file,
                text: Stdout::default(),
            }),
            Err(e) => {
                if let Some(n) = log::errno_of(&e) {
                    g.errno = n;
                }
                None
            }
        }
    }

    /// `fclose`, or what a crash leaves.
    pub fn close(mut self, crashed: bool) {
        let text = if crashed {
            self.text.before_a_crash()
        } else {
            self.text.whole()
        };
        let _ = self.file.write_all(text);
    }
}
