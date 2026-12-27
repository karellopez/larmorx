// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's programs as steps of a script: functions of this process, each with streams of its own.
//!
//! A step's standard output is held back as the C library holds what goes into a pipe (in blocks of 4,096 bytes, or until the program
//! flushes it) and its standard error is not, so the lines come in the order in which a script's log has them. A program that crashes
//! loses what it held.

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError, mpsc};

use larmorx_core::defects::{Notice, UpstreamDefects};
use larmorx_fs_core::files::Here;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::{ABORTED, Body, CRASHED};

/// What a pipe's stream holds before it is written.
const BLOCK: usize = 4096;

/// The clean rooms a script can run.
fn body(name: &[u8]) -> Option<Body> {
    let crates = [
        crate::PROGRAMS,
        larmorx_fs_cortex::PROGRAMS,
        larmorx_fs_measures::PROGRAMS,
        larmorx_fs_surfaces::PROGRAMS,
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

/// What a step's standard output holds back.
#[derive(Clone)]
struct Pipe {
    held: Arc<Mutex<Vec<u8>>>,
    to: mpsc::Sender<(Stream, Vec<u8>)>,
}

impl Pipe {
    /// Adds to it, and lets go of what `free` says of its length then.
    fn pass(&self, b: &[u8], free: impl FnOnce(usize) -> usize) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.extend_from_slice(b);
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
    /// The program has written its output out once: from then on FreeSurfer's programs do it line by line (observed in a script's log).
    free: bool,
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
        self.free = true;
        Ok(())
    }
}

/// Standard error into the same pipe. FreeSurfer's library writes standard output out before its own errors.
struct Told(Pipe);

impl Write for Told {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if b.starts_with(b"error: ") {
            self.0.pass(b"", |n| n);
        }
        let _ = self.0.to.send((Stream::Err, b.to_vec()));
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
            };
            let told = Told(pipe.clone());
            let out = Held { pipe, free: false };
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
