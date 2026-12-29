// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's programs as steps of a script: functions of this process, each with streams of its own.
//!
//! A step's standard output is held back as the C library holds what goes into a pipe (in blocks of 4,096 bytes, or until the program
//! flushes it: what comes after that is held again) and its standard error is not, so the lines come in the order in which a script's log
//! has them. A program that crashes loses what it held. `validation/investigations/freesurfer-cleanroom-scripts/order.py` compares the
//! order with FreeSurfer's, program by program.

use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, mpsc};

use larmorx_core::defects::{Notice, UpstreamDefects};
use larmorx_fs_core::files::Here;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::strings::file_name_only;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::{ABORTED, Body, CRASHED};

/// What a pipe's stream holds before it is written.
const BLOCK: usize = 4096;

/// Programs in the place of the clean rooms, by name.
pub type StandIns = fn(&[u8]) -> Option<Body>;

static STAND_INS: OnceLock<StandIns> = OnceLock::new();

/// From now on the scripts of this process run what `find` gives for a program's name, and the clean rooms for the others: how a test sees the
/// commands of a script whose programs take minutes.
#[doc(hidden)]
pub fn stand_in(find: StandIns) {
    let _ = STAND_INS.set(find);
}

/// The programs that write their output out at the end of every line (observed: a line of standard error stands behind all that was said before it).
const LINE_BY_LINE: [&str; 3] = [
    "mri_map_cpdat",
    "mri_robust_register",
    "mri_robust_template",
];

/// The program that writes its output out again and again in its loops, where its clean room does not do so yet: once it has, what follows is
/// passed on as it comes (held instead, its last lines would stand far from where FreeSurfer's log has them).
const OFTEN: &str = "mris_register";

/// The clean rooms a script can run.
fn body(name: &[u8]) -> Option<Body> {
    if let Some(body) = STAND_INS.get().and_then(|find| find(name)) {
        return Some(body);
    }
    let crates = [
        crate::PROGRAMS,
        larmorx_fs_cortex::PROGRAMS,
        larmorx_fs_measures::PROGRAMS,
        larmorx_fs_surfaces::PROGRAMS,
        larmorx_fs_topology::PROGRAMS,
        larmorx_fs_volumes::PROGRAMS,
    ];
    let mut all = crates.into_iter().flatten();
    all.find(|(n, _)| n.as_bytes() == name).map(|(_, b)| *b)
}

/// Whether a program has a clean room that a script can run.
pub(crate) fn known(name: &[u8]) -> bool {
    body(name).is_some()
}

/// How a step ended: its exit status (128 and a signal's number for a crash) and the defects it met.
pub(crate) struct Ended {
    pub status: i32,
    pub notices: Vec<Notice>,
}

impl Ended {
    /// The signal that ended the program.
    pub fn signal(&self) -> Option<i32> {
        matches!(self.status, CRASHED | ABORTED).then(|| self.status - 128)
    }
}

/// Which of its streams a step wrote on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stream {
    Out,
    Err,
}

/// A name that a step is given whole, and what it is called in its texts: FreeSurfer's script has gone to a folder and gives it from
/// there, larmorx's stays where it is.
pub(crate) type Name = (Vec<u8>, Vec<u8>);

/// A text with the whole names called as the script calls them.
pub(crate) fn called(text: &[u8], names: &[Name]) -> Vec<u8> {
    let mut out = text.to_vec();
    for (whole, short) in names {
        let mut rest = std::mem::take(&mut out);
        while let Some(at) = rest.windows(whole.len()).position(|w| w == &whole[..]) {
            out.extend_from_slice(&rest[..at]);
            out.extend_from_slice(short);
            rest.drain(..at + whole.len());
        }
        out.append(&mut rest);
    }
    out
}

/// What a step's standard output holds back.
#[derive(Clone)]
struct Pipe {
    held: Arc<Mutex<Vec<u8>>>,
    to: mpsc::Sender<(Stream, Vec<u8>)>,
    names: Arc<[Name]>,
}

impl Pipe {
    /// Adds to it, and lets go of what `free` says of its length then.
    fn pass(&self, b: &[u8], free: impl FnOnce(usize) -> usize) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if self.names.is_empty() {
            held.extend_from_slice(b);
        } else {
            held.append(&mut called(b, &self.names));
        }
        let free = free(held.len());
        if free > 0 {
            // (the receiver outlives the step)
            let _ = self.to.send((Stream::Out, held.drain(..free).collect()));
        }
    }
}

/// Standard output into a pipe.
struct Held {
    pipe: Pipe,
    /// Nothing is held: the program is one of [`LINE_BY_LINE`], or [`OFTEN`] after the first time.
    free: bool,
    often: bool,
}

impl Write for Held {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let all = self.free;
        self.pipe.pass(b, |n| match n {
            n if all => n,
            n if n > BLOCK => n / BLOCK * BLOCK,
            _ => 0,
        });
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.pipe.pass(b"", |n| n);
        self.free |= self.often;
        Ok(())
    }
}

/// The end of the line in which a program that draws numbers without a seed names itself: by its process's name, which is not the program's here.
const UNSEEDED: &[u8] = b" supposed to be reproducible but seed not set\n";
/// The most letters of a process's name.
const PROCESS_NAME: usize = 15;

/// Standard error into the same pipe. FreeSurfer's library writes standard output out before its own errors.
struct Told {
    pipe: Pipe,
    program: Vec<u8>,
}

impl Write for Told {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if b.starts_with(b"error: ") {
            self.pipe.pass(b"", |n| n);
        }
        let text = if b.ends_with(UNSEEDED) {
            [&self.program[..], UNSEEDED].concat()
        } else {
            called(b, &self.pipe.names)
        };
        let _ = self.pipe.to.send((Stream::Err, text));
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs a program with its arguments (its name first), both its streams given to `text` as they come; `None` for a program that has no
/// clean room here.
pub(crate) fn launch(
    argv: &[Vec<u8>],
    env: &Environment,
    mode: UpstreamDefects,
    text: impl FnMut(Stream, &[u8]),
) -> Option<Ended> {
    launch_called(argv, env, mode, &[], text)
}

/// [`launch`] with names that the texts give in another form.
pub(crate) fn launch_called(
    argv: &[Vec<u8>],
    env: &Environment,
    mode: UpstreamDefects,
    names: &[Name],
    mut text: impl FnMut(Stream, &[u8]),
) -> Option<Ended> {
    let body = body(argv.first()?)?;
    let (to, pieces) = mpsc::channel();
    let here = Here::now();
    std::thread::scope(|scope| {
        let step = scope.spawn(move || {
            let pipe = Pipe {
                held: Arc::default(),
                to,
                names: names.into(),
            };
            let mut program = file_name_only(&argv[0]);
            program.truncate(PROCESS_NAME);
            let told = Told {
                pipe: pipe.clone(),
                program,
            };
            let free = LINE_BY_LINE.iter().any(|n| n.as_bytes() == argv[0]);
            let often = OFTEN.as_bytes() == &argv[0][..];
            let out = Held { pipe, free, often };
            let mut p = Process::new(env.clone(), mode, Box::new(out), Box::new(told));
            p.progname = argv[0].clone();
            p.set_io_threads(thread_count(p.env.get("OMP_NUM_THREADS")));
            let status = here
                .enter(|| body(&mut p, argv))
                .unwrap_or_else(Stop::status);
            let notices = p.take_notices().into_vec();
            let ended = Ended { status, notices };
            if ended.signal().is_none() {
                p.flush();
            }
            ended
        });
        for (from, piece) in pieces {
            text(from, &piece);
        }
        Some(match step.join() {
            Ok(ended) => ended,
            Err(panic) => std::panic::resume_unwind(panic),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::called;

    #[test]
    fn names_as_the_script_gives_them() {
        let names = [
            (b"/a/b/c".to_vec(), b"c".to_vec()),
            (b"/a/.".to_vec(), b".".to_vec()),
        ];
        let text = called(b"to /a/b/c and /a/b/c, from /a/./x of /a/b", &names);
        assert_eq!(text, b"to c and c, from ./x of /a/b");
    }
}
