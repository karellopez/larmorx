// SPDX-License-Identifier: Apache-2.0
//! A program's two streams as the C library keeps them.
//!
//! Standard output to a file or a pipe is held back until the program flushes it, so what a program that crashes had not flushed is
//! never seen: [`Held`] keeps it until the process's `flush`, and [`Pending::lose`] drops it. Standard error is written at once;
//! the library's own errors flush standard output before (observed, both streams in one pipe). [`spoken`] says whether anything was
//! written there, because the C library's `perror` leaves another `errno` when it is the first to write on standard error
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

struct Output {
    to: Box<dyn Write + Send>,
    held: Vec<u8>,
}

/// Standard output, with what was written and not yet flushed.
#[derive(Clone)]
pub(crate) struct Pending(Arc<Mutex<Output>>);

impl Pending {
    fn with<T>(&self, f: impl FnOnce(&mut Output) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Drops what waits, as a crash does.
    pub fn lose(&self) {
        self.with(|o| o.held.clear());
    }

    fn flush(&self) -> Result<()> {
        self.with(|o| {
            let text = std::mem::take(&mut o.held);
            o.to.write_all(&text)?;
            o.to.flush()
        })
    }
}

/// What a stream into a pipe or a file holds before it is written.
pub(crate) const BLOCK: usize = 4096;

/// How standard output is held.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Holding {
    /// How much is held at most, as the C library does with a pipe; 0: nothing (a script's lines, each its shell's own);
    /// `None`: everything until the next flush.
    pub block: Option<usize>,
    /// The first line is written as soon as it ends.
    pub first_line: bool,
}

/// The two streams of a program that starts on this thread, and what its standard output holds.
pub(crate) fn streams(
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
    holding: Holding,
) -> (Held, Watched, Pending) {
    SPOKEN.set(false);
    let output = Output {
        to: out,
        held: Vec::new(),
    };
    let pending = Pending(Arc::new(Mutex::new(output)));
    let held = Held {
        out: pending.clone(),
        holding,
    };
    let watched = Watched {
        to: err,
        out: pending.clone(),
    };
    (held, watched, pending)
}

/// Standard output.
pub(crate) struct Held {
    out: Pending,
    holding: Holding,
}

impl Write for Held {
    fn write(&mut self, b: &[u8]) -> Result<usize> {
        let Holding { block, first_line } = self.holding;
        let ended = self.out.with(|o| {
            o.held.extend_from_slice(b);
            let line = o.held.iter().position(|&c| c == b'\n');
            let whole = match (line.filter(|_| first_line), block) {
                (Some(k), _) => k + 1,
                (None, Some(0)) => o.held.len(),
                (None, Some(n)) if o.held.len() > n => o.held.len() / n * n,
                _ => 0,
            };
            if whole > 0 {
                let text: Vec<u8> = o.held.drain(..whole).collect();
                o.to.write_all(&text)?;
                if block == Some(0) {
                    o.to.flush()?;
                }
            }
            Ok::<_, std::io::Error>(line.is_some())
        })?;
        self.holding.first_line &= !ended;
        Ok(b.len())
    }

    fn flush(&mut self) -> Result<()> {
        self.out.flush()
    }
}

/// Standard error.
pub(crate) struct Watched {
    to: Box<dyn Write + Send>,
    out: Pending,
}

impl Write for Watched {
    fn write(&mut self, b: &[u8]) -> Result<usize> {
        SPOKEN.set(SPOKEN.get() || !b.is_empty());
        if b.starts_with(b"error: ") {
            self.out.flush()?;
        }
        self.to.write(b)
    }

    fn flush(&mut self) -> Result<()> {
        self.to.flush()
    }
}
