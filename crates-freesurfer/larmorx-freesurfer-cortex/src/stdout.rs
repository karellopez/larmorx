// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A program's standard output as glibc's buffered `stdout` keeps it (larmorx's own code): held
//! until the run ends, with how much of it had been written out before a crash. A pipe's or a
//! file's `stdout` is written out when its 4,096-byte buffer fills, when the program flushes it
//! (`fflush`, and every message through `std::cerr`, which is tied to `std::cout` and with it to
//! `stdout`), and when the program ends by itself; a signal loses the rest.

use std::io::{self, Write};

/// glibc's buffer of a standard output that is a pipe or a file.
const BUFFER: usize = 4096;

/// The run's standard output; [`Write::flush`] marks what FreeSurfer has flushed.
#[derive(Default)]
pub struct Stdout {
    text: Vec<u8>,
    flushed: usize,
}

impl Stdout {
    /// What reaches the reader when the run ends by itself.
    pub fn whole(&self) -> &[u8] {
        &self.text
    }

    /// What reaches the reader when a signal ends the run.
    pub fn before_a_crash(&self) -> &[u8] {
        let rest = self.text.len() - self.flushed;
        &self.text[..self.flushed + rest / BUFFER * BUFFER]
    }
}

impl Write for Stdout {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.text.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushed = self.text.len();
        Ok(())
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
}
