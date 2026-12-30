// SPDX-License-Identifier: Apache-2.0
//! What runs the programs of recon-all's steps. The script itself starts nothing: it is given one of these. larmorx's command line gives workers,
//! processes of its own program; a test gives stand-ins.

use std::io;
use std::process::{Command, Stdio};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;
use larmorx_fs_core::files::path_of;

/// Which of its streams a program wrote on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Out,
    Err,
}

/// A program's call.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    /// The program's name and its arguments.
    pub argv: &'a [Vec<u8>],
    /// The folder it runs in.
    pub folder: &'a [u8],
    pub env: &'a Environment,
    pub mode: UpstreamDefects,
    /// How many threads it may use at once, whatever its words and its environment say; `None`: as many as those say.
    pub threads: Option<usize>,
}

/// How a program ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ended {
    /// Its exit status; for one that a signal ended 128 and the signal's number.
    pub status: i32,
    pub signal: Option<i32>,
    pub used: Used,
    /// The lines that tell which defects of FreeSurfer's it met, without their ends.
    pub notices: Vec<String>,
}

/// What a program used, as the system counts it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Used {
    /// Seconds of the processors in the program and in the system for it.
    pub user: f64,
    pub system: f64,
    /// The largest memory, KiB.
    pub memory: i64,
    /// Page faults with and without the disk, blocks read and written, switches forced and by its own will.
    pub counts: [i64; 6],
}

/// Runs programs; two calls may be made at once.
pub trait Programs: Sync {
    /// The words that start this recon-all again from a shell, before the call's own arguments; `threads`: how many it is to take where those say
    /// nothing.
    fn own(&self, mode: UpstreamDefects, threads: Option<usize>) -> Vec<Vec<u8>> {
        let _ = (mode, threads);
        vec![crate::NAME.as_bytes().to_vec()]
    }

    /// Whether there is a program of this name.
    fn has(&self, program: &str) -> bool;

    /// Runs one to its end; what it writes goes to `text` as it comes.
    fn run(&self, call: &Call, text: &mut dyn FnMut(Stream, &[u8])) -> io::Result<Ended>;
}

/// Runs a program of the computer's own (`-termscript`, `-sbatch`): the call's search path finds it.
pub fn outside(call: &Call, text: &mut dyn FnMut(Stream, &[u8])) -> io::Result<Ended> {
    let mut program = Command::new(path_of(&call.argv[0]));
    program.args(call.argv[1..].iter().map(|a| path_of(a)));
    program.envs(call.env.iter().map(|(k, v)| (path_of(k), path_of(v))));
    program.current_dir(path_of(call.folder));
    let done = program.stdin(Stdio::null()).output()?;
    text(Stream::Out, &done.stdout);
    text(Stream::Err, &done.stderr);
    Ok(Ended {
        status: done.status.code().unwrap_or(1),
        ..Ended::default()
    })
}
