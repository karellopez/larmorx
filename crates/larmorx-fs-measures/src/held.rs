// SPDX-License-Identifier: Apache-2.0
//! Standard output that a crash loses.
//!
//! FreeSurfer's lines wait in the C library's buffer when they go to a file or a pipe: a program that crashes takes with it what it had not
//! flushed. [`held`] runs a piece of a program with its lines kept back, and gives them out only when the piece ends in another way.

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use larmorx_fs_core::{Process, Stop};

/// A stream into memory.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Write for Kept {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Kept {
    fn take(&self) -> Vec<u8> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Whether a program ended as a crash does: the statuses of a broken memory access and of an abort.
fn crashed<T>(end: &Result<T, Stop>) -> bool {
    matches!(end, Err(Stop::Exit(139 | 134)))
}

/// `work` in a run of its own with `p`'s environment and mode, whose standard output is lost when it crashes.
pub(crate) fn held<T>(
    p: &mut Process,
    work: impl FnOnce(&mut Process) -> Result<T, Stop>,
) -> Result<T, Stop> {
    let (out, err) = (Kept::default(), Kept::default());
    let mut q = Process::new(
        p.env.clone(),
        p.mode(),
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    q.progname.clone_from(&p.progname);
    q.set_io_threads(p.io_threads());
    let end = work(&mut q);
    if !crashed(&end) {
        p.put_out(&out.take());
    }
    p.put_err(&err.take());
    for n in q.take_notices().as_slice() {
        p.note(n.defect, n.detail.clone());
    }
    end
}
