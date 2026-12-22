// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What this crate's small programs share: their standard output kept until the end as the C
//! library's buffer would be, the crash and abort statuses.

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};

/// The statuses of a process ended by `SIGSEGV` and `SIGABRT`, as a shell reports them.
pub const SEGFAULT: i32 = 139;
pub const ABORT: i32 = 134;
/// The C library's buffer of a standard output that is a file or a pipe.
const STDOUT_BUFFER: usize = 4096;

/// A program's streams, environment and folder.
pub struct Run<'a> {
    pub out: &'a mut Vec<u8>,
    pub err: &'a mut dyn Write,
    pub env: &'a Environment,
    pub dir: Option<&'a std::path::Path>,
}

/// Runs `main` with a standard output of its own, then writes that output (with `reproduce`, a
/// crash loses what its buffer still held) and the run's notices; the exit status.
pub fn run_main(
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
    main: fn(&mut Globals, &mut Run, &[String]) -> Result<u8, Fatal>,
) -> u8 {
    let mut g = Globals::new(settings.mode);
    let mut buf = Vec::new();
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut r = Run {
            out: &mut buf,
            err: &mut terr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
        };
        match main(&mut g, &mut r, args) {
            Ok(code) => code,
            Err(f) => f.status(),
        }
    };
    let lost = [SEGFAULT, ABORT].contains(&i32::from(status)) && g.notices.reproduce();
    let keep = if lost {
        buf.len() / STDOUT_BUFFER * STDOUT_BUFFER
    } else {
        buf.len()
    };
    let _ = out.write_all(&buf[..keep]);
    let _ = out.flush();
    g.notices.print(err);
    status
}
