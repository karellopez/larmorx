// SPDX-License-Identifier: Apache-2.0
//! Standard output that a crash loses.
//!
//! FreeSurfer's lines wait in the C library's buffer when they go to a file or a pipe: a program that crashes takes with it what it had not
//! flushed. [`held`] runs a piece of a program with its lines kept back, and gives them out only when the piece ends in another way.

use larmorx_fs_core::{Process, Stop};
pub(crate) use larmorx_fs_volumes::apart::Apart;

/// Whether a program ended as a crash does: the statuses of a broken memory access and of an abort.
fn crashed<T>(end: &Result<T, Stop>) -> bool {
    matches!(end, Err(Stop::Exit(139 | 134)))
}

/// `work` in a run of its own with `p`'s environment and mode, whose standard output is lost when it crashes.
pub(crate) fn held<T>(
    p: &mut Process,
    work: impl FnOnce(&mut Process) -> Result<T, Stop>,
) -> Result<T, Stop> {
    let mut apart = Apart::new(p);
    let end = work(&mut apart.process);
    apart.join(p, crashed(&end));
    end
}
