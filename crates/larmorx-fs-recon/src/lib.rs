// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `recon-all`, a clean room: a head's whole anatomical analysis as one command.
//!
//! In FreeSurfer it is a text for a shell that starts a program for every step it makes and for most lines that it prints. Here it is a function: it
//! reads the call ([`options`]), makes the checks and the subject's folders ([`start`]), writes the records ([`records`]) and goes through the
//! steps ([`volumes`], [`surfaces`], [`tables`]). What runs the programs is given to it ([`Programs`]).
//!
//! Written from `specs/recon-all.md` and from black-box runs of the official script with stand-ins in the place of the programs
//! (`validation/investigations/freesurfer-cleanroom-recon-all/`).
#![forbid(unsafe_code)]

mod longitudinal;
mod options;
mod place;
mod programs;
mod records;
mod stage;
mod start;
mod steps;
mod surfaces;
mod system;
mod tables;
mod texts;
mod volumes;
mod words;

pub use programs::{Call, Ended, Programs, Stream, Used};

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::options::{Unread, parse};
use crate::words::text;

/// The program's name.
pub const NAME: &str = "recon-all";

/// Runs recon-all with FreeSurfer's arguments: its exit status. The notices of the defects met are written on standard error at the end.
pub fn run(
    args: &[Vec<u8>],
    env: Environment,
    mode: UpstreamDefects,
    programs: &dyn Programs,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
) -> i32 {
    let mut p = Process::new(env, mode, out, err);
    p.progname = NAME.as_bytes().to_vec();
    let mut told = Vec::new();
    let status = whole(&mut p, args, programs, &mut told).unwrap_or_else(Stop::status);
    for line in told {
        p.put_err(&text![line, b"\n"]);
    }
    let notices = p.take_notices();
    notices.print(p.err());
    p.flush();
    status
}

fn whole(
    p: &mut Process,
    args: &[Vec<u8>],
    programs: &dyn Programs,
    told: &mut Vec<Vec<u8>>,
) -> Result<i32, Stop> {
    let home = p
        .env
        .non_empty("FREESURFER_HOME")
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    if args.iter().any(|a| a == b"-version" || a == b"--version") {
        p.put_out(&text![records::build(&home), b"\n"]);
        return Ok(0);
    }
    let parameters = start::parameters(p, &home, args)?;
    let o = match parse(p, args) {
        Ok(o) => o,
        Err(Unread::Stop(stop)) => return Err(stop),
        Err(Unread::Flag(flag)) => {
            p.put_out(&text![
                b"ERROR: Flag ",
                flag,
                b" unrecognized.\n",
                args.join(&b' '),
                b"\n"
            ]);
            let subject = args
                .iter()
                .position(|a| a == b"-s")
                .and_then(|k| args.get(k + 1));
            return Err(records::early_exit(p, subject.map(Vec::as_slice)));
        }
    };
    let mut s = start::start(p, programs, o, args, home, parameters)?;
    if s.o.versions_only {
        return Ok(0);
    }
    let done = s
        .volumes()
        .and_then(|()| s.surfaces())
        .and_then(|()| s.tables())
        .and_then(|()| s.last_scripts());
    if done.is_ok() {
        s.end(args);
    }
    told.append(&mut s.running);
    let later = s.later.take();
    told.extend(
        later
            .split(|&c| c == b'\n')
            .filter(|l| !l.is_empty())
            .map(<[u8]>::to_vec),
    );
    done.map(|()| 0)
}

/// A small script's two texts and its status.
pub(crate) fn script(
    env: &Environment,
    mode: UpstreamDefects,
    script: &str,
    args: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>, i32) {
    let (out, err) = (Kept::default(), Kept::default());
    let status = larmorx_fs_scripts::run(
        script,
        args,
        env.clone(),
        mode,
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    (out.take(), err.take(), status.unwrap_or(1))
}

/// A name for a file that is taken away again.
pub(crate) fn temporary(p: &Process, what: &str) -> Vec<u8> {
    let folder = ["FS_TMPDIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(|n| p.env.non_empty(n))
        .map(<[u8]>::to_vec);
    let folder =
        folder.unwrap_or_else(|| larmorx_fs_core::env::os_bytes(std::env::temp_dir().as_os_str()));
    text![folder, format!("/larmorx.{what}.{}", std::process::id())]
}

/// Text that a function writes and its caller reads.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Kept {
    fn take(&self) -> Vec<u8> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Write for Kept {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
