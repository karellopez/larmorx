// SPDX-License-Identifier: Apache-2.0
//! The writer of large gzip files for [`super::gz`]: the data in pieces of 256 KiB, each compressed on its
//! own (with the 32 KiB before it as its history) by zlib-rs's `deflate`, on as many threads as asked
//! for, and joined as one gzip member that every reader takes as any other.
//!
//! The file holds the data zlib's would hold, in other compressed bytes: zlib 1.2.11's level 6 finds about
//! the same matches three to six times more slowly. The bytes depend on nothing but the data: the pieces are
//! the same for every thread count and every size of the writes, and zlib-rs finds the same matches on every
//! processor. With `reproduce`, and for small files, the writer is zlib's own ([`larmorx_core::zlib`]).
//!
//! A volume's voxels are taken straight from the volume ([`Quick::volume`]): each piece is made (its numbers'
//! bytes turned round), summed and compressed on one thread, and whoever makes the next one due writes it.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::sync::{Condvar, Mutex};

use flate2::{Compress, Compression, Crc, FlushCompress, Status};

use super::errno_of;
use super::pargz::{OnPanic, on_threads};

/// The data compressed in one piece.
const PIECE: usize = 256 << 10;
/// The history a piece's first matches reach back into.
const WINDOW: usize = 32 * 1024;
/// The member's header: no name, no time, Unix: zlib's own.
const HEAD: [u8; 10] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
/// zlib-rs's levels: for a piece of ordinary voxels, and for one of long runs (labels, masks, air), where the
/// lower one's files are half as large again and the higher one costs little. The files are then as large as
/// zlib's level 6 makes them: within 2 % for images, 7 % for labels.
const LEVEL: u32 = 2;
const RUNS_LEVEL: u32 = 5;

/// What makes a volume's bytes from the place given on. When a multiple of 4 bytes was written before them, so are
/// the places and the counts asked for.
pub(crate) type Fill<'a> = &'a (dyn Fn(u64, &mut [u8]) + Sync);

/// A gzip member being written.
pub(super) struct Quick {
    threads: usize,
    /// The window before the piece, then the piece's data so far.
    data: Vec<u8>,
    /// How much of `data` is the window.
    before: usize,
    crc: Crc,
    started: bool,
    tool: Tool,
    out: Vec<u8>,
}

/// The data to be written: what was held after its window, then the volume.
struct Source<'a> {
    held: &'a [u8],
    fill: Fill<'a>,
}

impl Source<'_> {
    /// The data from the place `at` on.
    fn take(&self, at: usize, to: &mut [u8]) {
        let held = self.held.get(at..).unwrap_or_default();
        let n = held.len().min(to.len());
        let (first, rest) = to.split_at_mut(n);
        first.copy_from_slice(&held[..n]);
        if !rest.is_empty() {
            (self.fill)((at + n - self.held.len()) as u64, rest);
        }
    }
}

/// The volume's pieces on their way to the file.
struct Pieces {
    /// The next piece to be compressed and the next to be written.
    next: usize,
    due: usize,
    made: BTreeMap<usize, (Vec<u8>, usize, Crc)>,
    spare: Vec<Vec<u8>>,
    crc: Crc,
    /// Someone is writing the piece due.
    writing: bool,
    error: Option<i32>,
}

/// The level for a piece: whether fewer than one in eight of its bytes differ from the one 4 before them.
fn level_of(data: &[u8]) -> u32 {
    let mut left = data.len() / 8;
    let before = data.chunks(4096);
    for (a, b) in before.zip(data.get(4..).unwrap_or_default().chunks(4096)) {
        let other = a.iter().zip(b).map(|(a, b)| u16::from(a != b)).sum::<u16>();
        match left.checked_sub(usize::from(other)) {
            Some(n) => left = n,
            None => return LEVEL,
        }
    }
    RUNS_LEVEL
}

/// A compressor used for one piece after the other: each as if it were the first.
struct Tool {
    deflate: Compress,
    used: bool,
}

impl Tool {
    fn new() -> Tool {
        Tool {
            deflate: Compress::new(Compression::new(LEVEL), false),
            used: false,
        }
    }

    /// Begins a stream, with as much memory of the one before as a new compressor has: none. Its reset alone leaves
    /// the old bytes in its window; the first look-ups reach a few of them, and other matches are found. (A new
    /// compressor for each piece leaves holes of memory: 2.5 MiB for each thread.)
    fn begin(&mut self, out: &mut [u8]) {
        if self.used {
            self.deflate.reset();
            // zeros in all of the window, as at first
            let zeros = [0; 2 * WINDOW];
            let r = self.deflate.compress(&zeros, out, FlushCompress::None);
            r.expect("a raw stream's deflate has no error");
            self.deflate.reset();
        }
        self.used = true;
    }

    /// A piece compressed into the first bytes of `out`, how many: whole ones, the stream's last block in the
    /// `last` one.
    fn piece(&mut self, history: &[u8], data: &[u8], last: bool, out: &mut Vec<u8>) -> usize {
        // room for any piece, once: stored blocks and a flush are at most this much longer than the data
        out.resize(PIECE + PIECE / 256 + 64, 0);
        self.begin(out);
        let c = &mut self.deflate;
        let level = Compression::new(level_of(data));
        c.set_level(level)
            .expect("nothing is waiting in a stream that begins");
        if !history.is_empty() {
            // the history is at most the window: it always fits
            c.set_dictionary(history).expect("a raw stream's history");
        }
        let flush = if last {
            FlushCompress::Finish
        } else {
            FlushCompress::Sync
        };
        loop {
            let (used, made) = (c.total_in() as usize, c.total_out() as usize);
            if made == out.len() {
                out.resize(made + PIECE / 4, 0);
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
                return made;
            }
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
            tool: Tool::new(),
            out: Vec::new(),
        }
    }

    /// More data; the failure's `errno`.
    pub(super) fn write(&mut self, mut b: &[u8], file: &mut File) -> Result<(), i32> {
        while !b.is_empty() {
            let room = self.before + PIECE - self.data.len();
            if room == 0 {
                self.compress(false, file)?;
                continue;
            }
            if self.data.capacity() == 0 {
                self.data.reserve_exact(WINDOW + PIECE);
            }
            let (now, rest) = b.split_at(room.min(b.len()));
            self.data.extend_from_slice(now);
            b = rest;
        }
        Ok(())
    }

    /// `len` bytes of a volume, which `fill` makes: as if they were written; the failure's `errno`.
    pub(super) fn volume(&mut self, len: u64, fill: Fill<'_>, file: &mut File) -> Result<(), i32> {
        let mut file = &*file;
        // what is held stands in the first piece, before the voxels
        let (history, held) = self.data.split_at(self.before);
        let source = Source { held, fill };
        let all = held.len() + len as usize;
        // the last piece waits for what follows, a whole one too: whether it ends the file is not known
        let count = all.saturating_sub(1) / PIECE;
        if count == 0 {
            let have = self.data.len();
            self.data.resize(have + len as usize, 0);
            fill(0, &mut self.data[have..]);
            return Ok(());
        }
        let shared = Mutex::new(Pieces {
            next: 0,
            due: 0,
            made: BTreeMap::new(),
            spare: Vec::new(),
            crc: std::mem::replace(&mut self.crc, Crc::new()),
            writing: false,
            error: None,
        });
        if !self.started {
            self.started = true;
            file.write_all(&HEAD).map_err(|e| errno_of(&e))?;
        }
        let news = Condvar::new();
        let threads = self.threads.min(count);
        on_threads(threads, &|| {
            pieces(history, &source, count, threads, file, &shared, &news);
        });
        let w = shared.into_inner().expect("no worker panicked");
        if let Some(e) = w.error {
            return Err(e);
        }
        self.crc = w.crc;
        // the rest, after its window
        let at = count * PIECE - WINDOW;
        let mut rest = vec![0; all - at];
        rest.reserve_exact(WINDOW + PIECE - rest.len());
        source.take(at, &mut rest);
        self.data = rest;
        self.before = WINDOW;
        Ok(())
    }

    /// The rest of the data and the member's end.
    pub(super) fn finish(&mut self, file: &mut File) -> Result<(), i32> {
        self.compress(true, file)?;
        let mut end = self.crc.sum().to_le_bytes().to_vec();
        end.extend_from_slice(&self.crc.amount().to_le_bytes());
        file.write_all(&end).map_err(|e| errno_of(&e))
    }

    /// The piece held compressed and written.
    fn compress(&mut self, last: bool, file: &mut File) -> Result<(), i32> {
        if !self.started {
            self.started = true;
            file.write_all(&HEAD).map_err(|e| errno_of(&e))?;
        }
        let (history, data) = self.data.split_at(self.before);
        self.crc.update(data);
        let made = self.tool.piece(history, data, last, &mut self.out);
        file.write_all(&self.out[..made])
            .map_err(|e| errno_of(&e))?;
        let keep = self.data.len().min(WINDOW);
        let from = self.data.len() - keep;
        self.data.copy_within(from.., 0);
        self.data.truncate(keep);
        self.before = keep;
        Ok(())
    }
}

/// One worker of [`Quick::volume`]: the pieces `0..count` of `source`, the first after `history`.
fn pieces(
    history: &[u8],
    source: &Source<'_>,
    count: usize,
    threads: usize,
    mut file: &File,
    shared: &Mutex<Pieces>,
    news: &Condvar,
) {
    let mut b = vec![0u8; WINDOW + PIECE];
    let mut tool = Tool::new();
    let _told = OnPanic(|| {
        if let Ok(mut state) = shared.lock() {
            state.next = count;
        }
        news.notify_all();
    });
    let mut state = shared.lock().expect("no worker panicked");
    loop {
        if state.error.is_some() || state.next == count {
            return;
        }
        if state.next > state.due + threads {
            state = news.wait(state).expect("no worker panicked");
            continue;
        }
        let k = state.next;
        state.next += 1;
        let mut out = state.spare.pop().unwrap_or_default();
        drop(state);
        let window = if k == 0 {
            b[..history.len()].copy_from_slice(history);
            source.take(0, &mut b[history.len()..history.len() + PIECE]);
            history.len()
        } else {
            source.take(k * PIECE - WINDOW, &mut b);
            WINDOW
        };
        let (window, piece) = b[..window + PIECE].split_at(window);
        let mut crc = Crc::new();
        crc.update(piece);
        let made = tool.piece(window, piece, false, &mut out);
        state = shared.lock().expect("no worker panicked");
        state.made.insert(k, (out, made, crc));
        while !state.writing && state.error.is_none() {
            let due = state.due;
            let Some((out, made, crc)) = state.made.remove(&due) else {
                break;
            };
            state.writing = true;
            drop(state);
            let r = file.write_all(&out[..made]);
            state = shared.lock().expect("no worker panicked");
            state.writing = false;
            state.error = r.err().map(|e| errno_of(&e));
            state.crc.combine(&crc);
            state.spare.push(out);
            state.due += 1;
        }
        news.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compressor_used_again_is_a_new_one() {
        let mut s = 0x2222_4444_8888_1111u64;
        let mut below = |n: usize| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 20) as usize % n
        };
        let mut again = Tool::new();
        for case in 0..60 {
            let mut b = Vec::with_capacity(WINDOW + PIECE);
            while b.len() < WINDOW + 60_000 {
                let most = [1, 3, 20, 256][below(4)];
                for _ in 0..1 + below(9_000) {
                    b.push(below(most) as u8);
                }
                let from = below(b.len());
                let n = below(b.len() - from).min(300);
                b.extend_from_within(from..from + n);
            }
            let (history, data) = b.split_at([0, 5, WINDOW, WINDOW][case % 4]);
            let last = case % 7 == 0;
            let (mut one, mut other) = (Vec::new(), Vec::new());
            let n = again.piece(history, data, last, &mut one);
            let k = Tool::new().piece(history, data, last, &mut other);
            assert!(one[..n] == other[..k], "case {case}");
        }
    }
}
