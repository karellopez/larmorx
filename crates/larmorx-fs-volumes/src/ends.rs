// SPDX-License-Identifier: Apache-2.0
//! How FreeSurfer's small programs end before their work is done, where the original crashes or goes on.

use larmorx_core::defects::Defect;
use larmorx_fs_core::{Process, Stop};

/// The status of a crash (a segmentation fault).
pub const CRASHED: Stop = Stop::Exit(139);

/// A message, a line on standard error, and the end with status 1.
pub fn failed(p: &mut Process, message: &[&[u8]]) -> Stop {
    let mut line = message.concat();
    line.push(b'\n');
    p.put_err(&line);
    Stop::Exit(1)
}

/// A place where FreeSurfer's program crashes by `defect`: the crash's status with `reproduce`, the message by default.
pub fn crash(p: &mut Process, defect: &'static Defect, message: &[&[u8]]) -> Stop {
    if p.mode().reproduce() {
        p.note(defect, "FreeSurfer's crash (status 139)");
        return CRASHED;
    }
    p.note(defect, "an error");
    failed(p, message)
}

/// A program's own name in its messages: the last part of the word that called it.
pub fn progname(p: &Process) -> Vec<u8> {
    p.progname.clone()
}
