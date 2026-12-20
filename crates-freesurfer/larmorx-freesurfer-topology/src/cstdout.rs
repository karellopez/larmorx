// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A program's standard output as the C library buffers it, passed on as it would be written:
//! [`streams`] gives a program's two streams.
//!
//! What the program writes to standard output goes to the real stream when the C library would
//! write it: each full buffer of 4,096 bytes (a pipe's or a file's), every explicit flush
//! (`fflush(stdout)`, `std::endl`), and before each message of the C++ error stream (`std::cerr`
//! is tied to `std::cout`, which writes through the C library's buffer: `fs::error`,
//! `ErrorPrintf`, `ErrorExit`); the rest at the end, unless the program crashed (then lost, as
//! FreeSurfer loses it). A message the C library writes to standard error directly does not flush
//! standard output. So a pipe holding both streams (`|&`, a script's `tee`) gets them in
//! FreeSurfer's order.

use std::cell::RefCell;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use larmorx_freesurfer_core::globals::Globals;

/// The C library's buffer size for standard output to a pipe or a file.
const STDOUT_BUFFER: usize = 4096;

/// The state the two streams share.
pub struct Shared<'o> {
    out: &'o mut dyn Write,
    /// What the program wrote that the C library still holds.
    pending: Vec<u8>,
    /// The C++ error stream's message count at the last look.
    seen: usize,
    cxx: Arc<AtomicUsize>,
}

impl Shared<'_> {
    /// Passes on what the C library holds (a flush).
    fn flush_pending(&mut self) {
        if !self.pending.is_empty() {
            let _ = self.out.write_all(&self.pending);
            self.pending.clear();
        }
        let _ = self.out.flush();
    }

    /// A message on the C++ error stream since the last look flushed standard output.
    fn sync(&mut self) {
        let n = self.cxx.load(Ordering::Relaxed);
        if n != self.seen {
            self.seen = n;
            self.flush_pending();
        }
    }
}

/// The shared state of a program's two streams.
pub struct Streams<'o> {
    shared: RefCell<Shared<'o>>,
}

/// [`streams`]'s standard output.
pub struct Out<'s, 'o>(&'s RefCell<Shared<'o>>);
/// [`streams`]'s standard error (the program's own stream, `err`).
pub struct Err<'s, 'o, 'e> {
    shared: &'s RefCell<Shared<'o>>,
    err: &'e mut dyn Write,
}

/// The shared state of a program's streams: `out` the real standard output, `g` the program's
/// globals (its C++ error stream's message count).
pub fn streams<'o>(g: &Globals, out: &'o mut dyn Write) -> Streams<'o> {
    Streams {
        shared: RefCell::new(Shared {
            out,
            pending: Vec::new(),
            seen: g.stderr.cxx_messages(),
            cxx: g.stderr.cxx_messages.clone(),
        }),
    }
}

impl<'o> Streams<'o> {
    /// The program's standard output.
    pub fn out(&self) -> Out<'_, 'o> {
        Out(&self.shared)
    }

    /// The program's standard error, writing to `err`.
    pub fn err<'s, 'e>(&'s self, err: &'e mut dyn Write) -> Err<'s, 'o, 'e> {
        Err {
            shared: &self.shared,
            err,
        }
    }

    /// The end of the program: what the C library still holds passed on, unless it `crashed`.
    pub fn finish(self, crashed: bool) {
        let mut s = self.shared.into_inner();
        if !crashed {
            s.flush_pending();
        } else {
            let _ = s.out.flush();
        }
    }
}

impl Write for Out<'_, '_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let mut s = self.0.borrow_mut();
        s.sync();
        s.pending.extend_from_slice(b);
        if s.pending.len() >= STDOUT_BUFFER {
            let full = s.pending.len() / STDOUT_BUFFER * STDOUT_BUFFER;
            let rest = s.pending.split_off(full);
            let whole = std::mem::replace(&mut s.pending, rest);
            let _ = s.out.write_all(&whole);
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.borrow_mut().flush_pending();
        Ok(())
    }
}

impl Write for Err<'_, '_, '_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        // a C++ error message counted before it is written flushes standard output first
        self.shared.borrow_mut().sync();
        self.err.write(b)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.err.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;

    #[test]
    fn full_buffers_flushes_and_cxx_messages_pass_output_on() {
        let g = Globals::new(UpstreamDefects::Reproduce);
        let mut real = Vec::new();
        let mut errs = Vec::new();
        {
            let s = streams(&g, &mut real);
            {
                let mut o = s.out();
                o.write_all(&[b'a'; 5000]).unwrap();
                {
                    let mut e = s.err(&mut errs);
                    // a C library message: no flush
                    e.write_all(b"plain\n").unwrap();
                }
                g.stderr.mark_cxx_message();
                {
                    let mut e = s.err(&mut errs);
                    e.write_all(b"error: x\n").unwrap();
                }
                o.write_all(b"tail").unwrap();
            }
            s.finish(true);
        }
        // the full buffer, then the rest flushed by the C++ message; the tail lost in a crash
        assert_eq!(real.len(), 5000);
        assert_eq!(errs, b"plain\nerror: x\n");
    }
}
