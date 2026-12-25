// SPDX-License-Identifier: Apache-2.0
//! A program's two streams as the C library keeps them.
//!
//! Standard output to a file or a pipe is held back until the program flushes it, so what a program that crashes had not flushed is
//! never seen: [`Held`] keeps it until the process's `flush`, and [`Pending::lose`] drops it. Standard error is written at once;
//! [`spoken`] says whether anything was, because the C library's `perror` leaves another `errno` when it is the first to write there
//! (`specs/freesurfer-io.md` §46).

use std::cell::Cell;
use std::io::{Result, Write};
use std::sync::{Arc, Mutex, PoisonError};

thread_local! {
    static SPOKEN: Cell<bool> = const { Cell::new(false) };
}

/// Whether the program running on this thread has written on standard error.
pub(crate) fn spoken() -> bool {
    SPOKEN.get()
}

/// Text written and not yet flushed.
#[derive(Clone, Default)]
pub(crate) struct Pending(Arc<Mutex<Vec<u8>>>);

impl Pending {
    fn with<T>(&self, f: impl FnOnce(&mut Vec<u8>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Drops it, as a crash does.
    pub fn lose(&self) {
        self.with(Vec::clear);
    }
}

/// Standard output.
pub(crate) struct Held {
    pub to: Box<dyn Write + Send>,
    pub pending: Pending,
}

impl Write for Held {
    fn write(&mut self, b: &[u8]) -> Result<usize> {
        self.pending.with(|p| p.extend_from_slice(b));
        Ok(b.len())
    }

    fn flush(&mut self) -> Result<()> {
        let text = self.pending.with(std::mem::take);
        self.to.write_all(&text)?;
        self.to.flush()
    }
}

/// Standard error.
pub(crate) struct Watched(Box<dyn Write + Send>);

impl Watched {
    /// The stream of a program that starts on this thread.
    pub fn new(to: Box<dyn Write + Send>) -> Watched {
        SPOKEN.set(false);
        Watched(to)
    }
}

impl Write for Watched {
    fn write(&mut self, b: &[u8]) -> Result<usize> {
        SPOKEN.set(SPOKEN.get() || !b.is_empty());
        self.0.write(b)
    }

    fn flush(&mut self) -> Result<()> {
        self.0.flush()
    }
}
