// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's programs as steps of a script: functions of this process, each with streams of its own.
//!
//! A step's standard output is held back as the C library holds what goes into a pipe (in blocks of 4,096 bytes, or when the program
//! flushes it) and its standard error is not, so the lines come in the order a script's log has them.

use std::io::Write;
use std::sync::mpsc;

use larmorx_core::defects::{Notice, UpstreamDefects};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::shared::Shared;
use crate::streams::{BLOCK, Holding, streams};
use crate::{ABORTED, Body, CRASHED};

/// The defects a step met.
pub(crate) type Notices = Vec<Notice>;

/// The clean rooms a script can run.
fn body(name: &str) -> Option<Body> {
    let find = |list: &[(&str, Body)]| list.iter().find(|(n, _)| *n == name).map(|(_, b)| *b);
    find(crate::PROGRAMS)
        .or_else(|| find(PARTS))
        .or_else(|| find(larmorx_fs_volumes::PROGRAMS))
}

/// The programs of which this crate has what the scripts ask for.
const PARTS: &[(&str, Body)] = &[("mri_fwhm", crate::parts::smooth_only)];

pub(crate) fn known(name: &str) -> bool {
    body(name).is_some()
}

/// Which of its streams a step wrote on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stream {
    Out,
    Err,
}

struct Passed {
    from: Stream,
    to: mpsc::Sender<(Stream, Vec<u8>)>,
}

impl Write for Passed {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        // (the receiver outlives the step)
        let _ = self.to.send((self.from, b.to_vec()));
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs a program with its arguments (its name first), each piece of its text given to `text` as it comes: its exit status and the
/// notices of the defects it met. `shared`: what the script's steps read of the same subject.
pub(crate) fn launch(
    argv: &[Vec<u8>],
    env: &Environment,
    mode: UpstreamDefects,
    shared: Option<&Shared>,
    mut text: impl FnMut(Stream, &[u8]),
) -> (i32, Notices) {
    let name = argv
        .first()
        .map(|n| String::from_utf8_lossy(n).into_owned());
    let Some(body) = body(&name.unwrap_or_default()) else {
        return (127, Vec::new());
    };
    let (send, receive) = mpsc::channel();
    let stream = |from| Passed {
        from,
        to: send.clone(),
    };
    let (out, err) = (stream(Stream::Out), stream(Stream::Err));
    drop(send);
    std::thread::scope(|scope| {
        let step = scope.spawn(move || {
            let holding = Holding {
                block: Some(BLOCK),
                // (mri_convert writes its command line out before it reads anything: observed)
                first_line: argv[0] == b"mri_convert",
            };
            let (out, err, pending) = streams(Box::new(out), Box::new(err), holding);
            let mut p = Process::new(env.clone(), mode, Box::new(out), Box::new(err));
            p.progname = argv[0].clone();
            p.set_io_threads(thread_count(p.env.get("OMP_NUM_THREADS")));
            let done = match shared {
                Some(_) if argv[0] == b"mri_surf2surf" => {
                    crate::mri_surf2surf::with(&mut p, argv, shared)
                }
                _ => body(&mut p, argv),
            };
            let status = done.unwrap_or_else(Stop::status);
            if matches!(status, CRASHED | ABORTED) {
                pending.lose();
            }
            let notices = p.take_notices().into_vec();
            p.flush();
            (status, notices)
        });
        for (from, piece) in receive {
            text(from, &piece);
        }
        match step.join() {
            Ok(done) => done,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}
