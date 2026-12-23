// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A program's standard output as glibc's buffered `stdout` keeps it (larmorx's own code): held
//! until the run ends, with how much of it had been written out before a crash. A pipe's or a
//! file's `stdout` is written out when its 4,096-byte buffer fills, when the program flushes it
//! (`fflush`, and every message through `std::cerr`, which is tied to `std::cout` and with it to
//! `stdout`), and when the program ends by itself; a signal loses the rest.

use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

/// glibc's buffer of a standard output that is a pipe or a file.
const BUFFER: usize = 4096;

/// The run's standard output; [`Write::flush`] marks what FreeSurfer has flushed.
#[derive(Default)]
pub struct Stdout {
    text: Vec<u8>,
    flushed: usize,
    shared: Option<Rc<RefCell<Shared>>>,
}

/// What the run's standard error knows of its standard output, so that the two meet in the order
/// FreeSurfer writes them where one pipe holds both.
#[derive(Default)]
struct Shared {
    /// The text not passed on yet, how much was, and how much of all of it FreeSurfer had written out.
    pending: Vec<u8>,
    passed: usize,
    written: usize,
    /// How much a message through `std::cerr` flushed.
    tied: usize,
}

impl Stdout {
    /// What reaches the reader when the run ends by itself.
    pub fn whole(&self) -> &[u8] {
        &self.text
    }

    /// What reaches the reader when a signal ends the run.
    pub fn before_a_crash(&self) -> &[u8] {
        let tied = self.shared.as_ref().map_or(0, |s| s.borrow().tied);
        let flushed = self.flushed.max(tied);
        let rest = self.text.len() - flushed;
        &self.text[..flushed + rest / BUFFER * BUFFER]
    }

    /// The run's standard error over `err`, which first passes on to `out` what of this output
    /// FreeSurfer had written out by then.
    pub fn beside<'a>(&mut self, out: &'a mut dyn Write, err: &'a mut dyn Write) -> Stderr<'a> {
        let shared = Rc::new(RefCell::new(Shared::default()));
        self.shared = Some(Rc::clone(&shared));
        Stderr {
            out,
            err,
            shared,
            last: b'\n',
        }
    }

    /// The end of the run: the rest of the text (of `text`, a part of this output from its start) to
    /// the output `err` passes on to.
    pub fn finish(&self, text: &[u8], err: &mut Stderr) {
        let passed = err.shared.borrow().passed;
        let _ = err.out.write_all(text.get(passed..).unwrap_or(&[]));
        let _ = err.out.flush();
    }

    fn mark(&self, add: &[u8]) {
        if let Some(s) = &self.shared {
            let written = self.before_a_crash().len();
            let mut s = s.borrow_mut();
            s.pending.extend_from_slice(add);
            s.written = written;
        }
    }
}

impl Write for Stdout {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.text.extend_from_slice(b);
        self.mark(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushed = self.text.len();
        self.mark(&[]);
        Ok(())
    }
}

/// A run's standard error ([`Stdout::beside`]).
pub struct Stderr<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    shared: Rc<RefCell<Shared>>,
    /// The last byte written.
    pub last: u8,
}

impl Write for Stderr<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        // (`std::cerr`, which these messages go through, is tied to the standard output)
        let tied = self.last == b'\n' && (b.starts_with(b"error: ") || b.starts_with(b"warning: "));
        {
            let mut s = self.shared.borrow_mut();
            let n = if tied {
                s.pending.len()
            } else {
                s.written.saturating_sub(s.passed)
            };
            if tied {
                s.tied = s.passed + n;
            }
            if n > 0 {
                s.passed += n;
                self.out.write_all(&s.pending[..n])?;
                self.out.flush()?;
                s.pending.drain(..n);
            }
        }
        let n = self.err.write(b)?;
        if let Some(&x) = b[..n].last() {
            self.last = x;
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.err.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_keeps_the_flushed_text_and_the_full_buffers_after_it() {
        let mut o = Stdout::default();
        o.write_all(b"lost").unwrap();
        assert_eq!(o.before_a_crash(), b"");
        o.flush().unwrap();
        o.write_all(&[b'x'; BUFFER + 7]).unwrap();
        assert_eq!(o.before_a_crash().len(), 4 + BUFFER);
        assert_eq!(o.whole().len(), 4 + BUFFER + 7);
    }

    #[test]
    fn the_two_streams_meet_in_the_order_written() {
        let both = RefCell::new(Vec::new());
        struct End<'a>(&'a RefCell<Vec<u8>>);
        impl Write for End<'_> {
            fn write(&mut self, b: &[u8]) -> io::Result<usize> {
                self.0.borrow_mut().extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let (mut a, mut b) = (End(&both), End(&both));
        let mut o = Stdout::default();
        let mut e = o.beside(&mut a, &mut b);
        o.write_all(b"held ").unwrap();
        e.write_all(b"first ").unwrap();
        o.flush().unwrap();
        o.write_all(b"later ").unwrap();
        e.write_all(b"second\n").unwrap();
        e.write_all(b"error: x\n").unwrap();
        assert_eq!(o.before_a_crash(), b"held later ");
        o.write_all(b"last").unwrap();
        o.finish(o.whole(), &mut e);
        drop(e);
        let want = b"first held second\nlater error: x\nlast";
        assert_eq!(
            String::from_utf8_lossy(&both.borrow()),
            String::from_utf8_lossy(want)
        );
    }
}
