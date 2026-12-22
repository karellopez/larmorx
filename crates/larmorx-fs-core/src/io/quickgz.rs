// SPDX-License-Identifier: Apache-2.0
//! The writer of large gzip files for [`super::gz`]: the data in pieces of 1 MiB, each compressed on its
//! own (with the 32 KiB before it as its history) by zlib-rs's `deflate`, on as many threads as asked
//! for, and joined as one gzip member that every reader takes as any other.
//!
//! The file holds the data zlib's would hold, in other compressed bytes: zlib 1.2.11's level 6 finds about
//! the same matches three to six times more slowly. The bytes depend on nothing but the data: the pieces are
//! the same for every thread count and every size of the writes, and zlib-rs finds the same matches on every
//! processor. With `reproduce`, and for small files, the writer is zlib's own ([`larmorx_core::zlib`]).

use std::fs::File;
use std::io::Write;

use flate2::{Compress, Compression, Crc, FlushCompress, Status};

use super::errno_of;

/// The data compressed in one piece.
const PIECE: usize = 1 << 20;
/// The history a piece's first matches reach back into.
const WINDOW: usize = 32 * 1024;
/// zlib-rs's level: the files are as large as zlib's level 6 makes them within 2 %.
const LEVEL: u32 = 2;

/// A gzip member being written.
pub(super) struct Quick {
    threads: usize,
    /// The window before the pieces, then the pieces not compressed yet.
    data: Vec<u8>,
    /// How much of `data` is the window.
    before: usize,
    crc: Crc,
    started: bool,
}

/// A piece compressed: a whole number of bytes, the stream's last block in the `last` one.
fn piece(history: &[u8], data: &[u8], last: bool) -> Vec<u8> {
    let mut c = Compress::new(Compression::new(LEVEL), false);
    if !history.is_empty() {
        // the history is at most the window: it always fits
        c.set_dictionary(history).expect("a raw stream's history");
    }
    let flush = if last {
        FlushCompress::Finish
    } else {
        FlushCompress::Sync
    };
    let mut out = vec![0; data.len() / 2 + 4096];
    loop {
        let (used, made) = (c.total_in() as usize, c.total_out() as usize);
        if made == out.len() {
            out.resize(made + made / 2, 0);
        }
        let r = c.compress(&data[used..], &mut out[made..], flush);
        let made = c.total_out() as usize;
        let done = match r {
            Ok(Status::StreamEnd) => true,
            // a flush is whole once it leaves room
            Ok(_) => !last && c.total_in() as usize == data.len() && made < out.len(),
            Err(_) => unreachable!("a raw stream's deflate has no error"),
        };
        if done {
            out.truncate(made);
            return out;
        }
    }
}

impl Quick {
    pub(super) fn new(threads: usize) -> Quick {
        Quick {
            threads: threads.max(1),
            data: Vec::new(),
            before: 0,
            crc: Crc::new(),
            started: false,
        }
    }

    /// More data; the failure's `errno`.
    pub(super) fn write(&mut self, mut b: &[u8], file: &mut File) -> Result<(), i32> {
        while !b.is_empty() {
            let room = self.threads * PIECE - (self.data.len() - self.before);
            if room == 0 {
                self.compress(false, file)?;
                continue;
            }
            if self.data.capacity() == 0 {
                self.data.reserve_exact(WINDOW + self.threads * PIECE);
            }
            let (now, rest) = b.split_at(room.min(b.len()));
            self.data.extend_from_slice(now);
            b = rest;
        }
        Ok(())
    }

    /// The rest of the data and the member's end.
    pub(super) fn finish(&mut self, file: &mut File) -> Result<(), i32> {
        self.compress(true, file)?;
        let mut end = self.crc.sum().to_le_bytes().to_vec();
        end.extend_from_slice(&self.crc.amount().to_le_bytes());
        file.write_all(&end).map_err(|e| errno_of(&e))
    }

    /// The data held compressed and written.
    fn compress(&mut self, last: bool, file: &mut File) -> Result<(), i32> {
        let new = &self.data[self.before..];
        self.crc.update(new);
        let n = new.len().div_ceil(PIECE).max(1);
        let made = |k: usize| {
            let from = self.before + k * PIECE;
            let to = (from + PIECE).min(self.data.len());
            piece(
                &self.data[from.saturating_sub(WINDOW)..from],
                &self.data[from..to],
                last && k + 1 == n,
            )
        };
        let mut out: Vec<Vec<u8>> = Vec::with_capacity(n);
        if n == 1 {
            out.push(made(0));
        } else {
            let made = &made;
            std::thread::scope(|s| {
                let others: Vec<_> = (1..n).map(|k| s.spawn(move || made(k))).collect();
                out.push(made(0));
                for t in others {
                    out.push(t.join().expect("a piece's thread"));
                }
            });
        }
        if !self.started {
            // no name, no time, Unix: zlib's own header
            self.started = true;
            out.insert(0, vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3]);
        }
        for b in out {
            file.write_all(&b).map_err(|e| errno_of(&e))?;
        }
        let keep = self.data.len().min(WINDOW);
        let from = self.data.len() - keep;
        self.data.copy_within(from.., 0);
        self.data.truncate(keep);
        self.before = keep;
        Ok(())
    }
}
