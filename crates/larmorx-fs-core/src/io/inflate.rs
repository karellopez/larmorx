// SPDX-License-Identifier: Apache-2.0
//! The decoder of whole gzip files for [`super::gz`]'s readers: zlib-rs's `inflate` (the main package's,
//! about twice as fast as zlib 1.2.11's on volumes) on large pieces of the file, ahead of what is asked,
//! and the data's CRC-32 with the processor's own instructions.
//!
//! It only ever says "these are the bytes" or [`Status::Odd`]: for anything a whole gzip file does not
//! hold (damaged data, a file cut short, an unusual header) the reader starts again with zlib's own
//! rules ([`larmorx_core::zlib::Inflate`]), so what a damaged file gives stays zlib's, read by read.

use flate2::{Crc, Decompress, FlushDecompress};

/// The compressed bytes read at a time.
const INPUT: usize = 128 * 1024;
/// The bytes decoded at a time once a file is read on, and the first time (a header alone needs no more).
const OUTPUT: usize = 256 * 1024;
const FIRST: usize = 32 * 1024;
/// A member's header is read from this many bytes at most.
const HEADER: usize = 4096;

/// What a step ended with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Status {
    /// The bytes asked for are there.
    Ready,
    /// The file's end: every member read and checked.
    End,
    /// Something a whole gzip file does not hold: zlib's own decoder decides.
    Odd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// A member's header.
    Member,
    /// Its deflate data.
    Data,
    /// The CRC-32 and the length.
    Trailer,
    Done,
}

/// The decoder of one file.
pub(super) struct Fast {
    input: Vec<u8>,
    in_pos: usize,
    in_len: usize,
    /// The file has no more bytes.
    last: bool,
    inflate: Decompress,
    /// The decoded bytes not given out yet are `out[given..made]`.
    out: Vec<u8>,
    given: usize,
    made: usize,
    crc: Crc,
    stage: Stage,
    first: bool,
}

impl Fast {
    pub(super) fn new() -> Fast {
        Fast {
            input: vec![0; INPUT],
            in_pos: 0,
            in_len: 0,
            last: false,
            inflate: Decompress::new(false),
            out: vec![0; OUTPUT],
            given: 0,
            made: 0,
            crc: Crc::new(),
            stage: Stage::Member,
            first: true,
        }
    }

    /// The decoded bytes not given out yet.
    pub(super) fn ready(&self) -> &[u8] {
        &self.out[self.given..self.made]
    }

    /// `n` of the ready bytes were taken.
    pub(super) fn take(&mut self, n: usize) {
        self.given += n;
    }

    /// Decodes until `want` bytes are ready (at most half of [`OUTPUT`]), reading the file with `read` (its
    /// bytes, 0 at the end; `None` for a failure).
    pub(super) fn fill(
        &mut self,
        want: usize,
        read: &mut dyn FnMut(&mut [u8]) -> Option<usize>,
    ) -> Status {
        while self.made - self.given < want {
            let ok = match self.stage {
                Stage::Done => return Status::End,
                Stage::Member => self.input_of(HEADER, read) && self.member_header(),
                Stage::Data => self.input_of(1, read) && self.data(want),
                Stage::Trailer => self.input_of(10, read) && self.trailer(),
            };
            if !ok {
                return Status::Odd;
            }
        }
        Status::Ready
    }

    /// The input holds `n` bytes, or all the file has left.
    fn input_of(&mut self, n: usize, read: &mut dyn FnMut(&mut [u8]) -> Option<usize>) -> bool {
        if self.in_len - self.in_pos >= n || self.last {
            return true;
        }
        self.input.copy_within(self.in_pos..self.in_len, 0);
        self.in_len -= self.in_pos;
        self.in_pos = 0;
        while self.in_len < INPUT {
            match read(&mut self.input[self.in_len..]) {
                None => return false,
                Some(0) => {
                    self.last = true;
                    break;
                }
                Some(n) => self.in_len += n,
            }
        }
        true
    }

    /// Some of the member's data decoded.
    fn data(&mut self, want: usize) -> bool {
        if self.given > 0 && self.out.len() - self.made < OUTPUT / 2 {
            self.out.copy_within(self.given..self.made, 0);
            self.made -= self.given;
            self.given = 0;
        }
        let limit = if self.first {
            FIRST.max(want)
        } else {
            self.out.len()
        };
        self.first = false;
        let (before_in, before_out) = (self.inflate.total_in(), self.inflate.total_out());
        let r = self.inflate.decompress(
            &self.input[self.in_pos..self.in_len],
            &mut self.out[self.made..limit],
            FlushDecompress::None,
        );
        let used = (self.inflate.total_in() - before_in) as usize;
        let made = (self.inflate.total_out() - before_out) as usize;
        self.in_pos += used;
        self.crc.update(&self.out[self.made..self.made + made]);
        self.made += made;
        match r {
            Ok(flate2::Status::StreamEnd) => {
                self.stage = Stage::Trailer;
                true
            }
            // no step forward: the file ends inside its data
            Ok(_) => used + made > 0,
            Err(_) => false,
        }
    }

    fn trailer(&mut self) -> bool {
        let b = &self.input[self.in_pos..self.in_len];
        let Some(t) = b.first_chunk::<8>() else {
            return false;
        };
        let word = |i: usize| u32::from_le_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]);
        if word(0) != self.crc.sum() || word(4) != self.inflate.total_out() as u32 {
            return false;
        }
        // another member, or bytes zlib ignores
        self.stage = if b[8..].starts_with(&[0x1f, 0x8b]) {
            Stage::Member
        } else {
            Stage::Done
        };
        self.in_pos += 8;
        true
    }

    /// A member's header: a plain one (no header CRC; its name, comment and extra field short).
    fn member_header(&mut self) -> bool {
        let b = &self.input[self.in_pos..self.in_len];
        if b.len() < 18 || b[..3] != [0x1f, 0x8b, 8] || b[3] & 0xe2 != 0 {
            return false;
        }
        let mut at = 10;
        if b[3] & 4 != 0 {
            at += 2 + usize::from(u16::from_le_bytes([b[10], b[11]]));
        }
        for text in [8, 16] {
            if b[3] & text != 0 {
                let Some(n) = b.get(at..).and_then(|b| b.iter().position(|&c| c == 0)) else {
                    return false;
                };
                at += n + 1;
            }
        }
        if at >= b.len().min(HEADER) {
            return false;
        }
        self.in_pos += at;
        self.crc.reset();
        self.inflate.reset(false);
        self.stage = Stage::Data;
        true
    }
}
