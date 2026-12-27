// SPDX-License-Identifier: Apache-2.0
//! Standard output that a crash loses.
//!
//! FreeSurfer's lines wait in the C library's buffer when they go to a file or a pipe: a program that crashes takes with it what it had not
//! flushed. [`held`] runs a piece of a program with its lines kept back, and gives them out only when the piece ends in another way.

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use larmorx_fs_core::{Process, Stop};

/// A stream into memory: its bytes, and how many of them were flushed.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<(Vec<u8>, usize)>>);

impl Write for Kept {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.1 = kept.0.len();
        Ok(())
    }
}

impl Kept {
    /// What was written, or what of it was flushed.
    fn take(&self, flushed_only: bool) -> Vec<u8> {
        let (mut all, flushed) =
            std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        if flushed_only {
            all.truncate(flushed);
        }
        all
    }
}

/// Whether a program ended as a crash does: the statuses of a broken memory access and of an abort.
fn crashed<T>(end: &Result<T, Stop>) -> bool {
    matches!(end, Err(Stop::Exit(139 | 134)))
}

/// A run beside `p`'s, on another thread perhaps: its messages wait until [`Apart::join`] puts them where they belong.
pub(crate) struct Apart {
    pub process: Process,
    out: Kept,
    err: Kept,
}

impl Apart {
    pub fn new(p: &Process) -> Apart {
        let (out, err) = (Kept::default(), Kept::default());
        let mut process = Process::new(
            p.env.clone(),
            p.mode(),
            Box::new(out.clone()),
            Box::new(err.clone()),
        );
        process.progname.clone_from(&p.progname);
        process.set_io_threads(p.io_threads());
        Apart { process, out, err }
    }

    /// What it wrote on standard output and on standard error, its notices left out.
    pub fn said(self) -> [Vec<u8>; 2] {
        [self.out.take(false), self.err.take(false)]
    }

    /// Its messages and notices given to `p`; without the lines of standard output that were not flushed when they are `lost`.
    pub fn join(mut self, p: &mut Process, lost: bool) {
        p.put_out(&self.out.take(lost));
        p.put_err(&self.err.take(false));
        for n in self.process.take_notices().as_slice() {
            p.note(n.defect, n.detail.clone());
        }
    }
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
