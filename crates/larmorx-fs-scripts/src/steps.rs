// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's programs as steps of a script: functions of this process, each with streams of its own.
//!
//! A step's standard output is held back as the C library holds what goes into a pipe (in blocks of 4,096 bytes, or until the program
//! flushes it) and its standard error is not, so the lines come in the order in which a script's log has them. A program that crashes
//! loses what it held.

use std::io::Write;
use std::sync::mpsc;

use larmorx_core::defects::{Notice, UpstreamDefects};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::{ABORTED, Body, CRASHED};

/// What a pipe's stream holds before it is written.
const BLOCK: usize = 4096;

/// The clean rooms a script can run.
fn body(name: &[u8]) -> Option<Body> {
    [larmorx_fs_surfaces::PROGRAMS]
        .into_iter()
        .flatten()
        .find(|(n, _)| n.as_bytes() == name)
        .map(|(_, body)| *body)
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

/// Standard output into a pipe.
struct Held {
    free: bool,
    held: Vec<u8>,
    to: mpsc::Sender<Vec<u8>>,
}

impl Held {
    fn send(&mut self, bytes: usize) {
        if bytes > 0 {
            // (the receiver outlives the step)
            let _ = self.to.send(self.held.drain(..bytes).collect());
        }
    }
}

impl Write for Held {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.held.extend_from_slice(b);
        if self.free {
            self.send(self.held.len());
        } else if self.held.len() > BLOCK {
            self.send(self.held.len() / BLOCK * BLOCK);
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.send(self.held.len());
        self.free = true;
        Ok(())
    }
}

/// Standard error into the same pipe.
struct Told(mpsc::Sender<Vec<u8>>);

impl Write for Told {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.send(b.to_vec());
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
    mut text: impl FnMut(&[u8]),
) -> Option<Ended> {
    let body = body(argv.first()?)?;
    let (to, pieces) = mpsc::channel();
    std::thread::scope(|scope| {
        let step = scope.spawn(move || {
            let out = Held {
                free: false,
                held: Vec::new(),
                to: to.clone(),
            };
            let mut p = Process::new(env.clone(), mode, Box::new(out), Box::new(Told(to)));
            p.progname = argv[0].clone();
            p.set_io_threads(thread_count(p.env.get("OMP_NUM_THREADS")));
            let status = body(&mut p, argv).unwrap_or_else(Stop::status);
            let notices = p.take_notices().into_vec();
            let ended = Ended { status, notices };
            if ended.signal().is_none() {
                p.flush();
            }
            ended
        });
        for piece in pieces {
            text(&piece);
        }
        Some(match step.join() {
            Ok(ended) => ended,
            Err(panic) => std::panic::resume_unwind(panic),
        })
    })
}
