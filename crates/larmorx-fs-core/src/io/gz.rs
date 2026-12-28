// SPDX-License-Identifier: Apache-2.0
//! zlib 1.2.11's `gzFile` as §1 states it: `gzread` serves a read of fewer than twice its 8,192
//! bytes of input buffer from a buffer of 16,384 bytes of decoded output, refilled when it is
//! empty; a file that is not gzip is read as it is (the transparent mode), what follows a gzip
//! stream that is not another is ignored; damaged compressed data (a deflate block that cannot be
//! decoded, a header or trailer that does not check) makes the read that needs the buffered piece
//! in which it is found return -1 with none of that piece's bytes, and every later read -1; a file
//! cut short delivers the bytes that decode, then no more (no error); a folder opens and its reads
//! return -1 with `EISDIR`. `gzwrite` and `gzclose` write a gzip stream of zlib's own bytes.
//!
//! The deflate data go through `larmorx_core::zlib` (zlib's own `inflate` on the raw format and
//! its `deflate`); the gzip header and trailer (RFC 1952) are read and checked here as zlib's
//! decoder checks them: the method 8, no reserved flag, the optional fields, the header's CRC
//! when it has one, the CRC-32 and the length of the data.
//!
//! A whole gzip file never gets there: [`super::inflate`] decodes it ahead of the reads, and only when
//! it meets something odd are the reads made so far made again by the rules above, the odd one after
//! them. A large volume is written by [`super::quickgz`] unless FreeSurfer's own bytes are asked for.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};

use larmorx_core::zlib::{
    self, DEF_MEM_LEVEL, Deflate, Inflate, MAX_WBITS, Z_BUF_ERROR, Z_DATA_ERROR,
    Z_DEFAULT_STRATEGY, Z_DEFLATED, Z_FILTERED, Z_FINISH, Z_FIXED, Z_HUFFMAN_ONLY, Z_NO_FLUSH,
    Z_OK, Z_RLE, Z_STREAM_END,
};

use super::errno::{EINVAL, EISDIR};
use super::errno_of;
use super::inflate::{Fast, Status};
use super::pargz::{Convert, Visitor, plain_visit};
use super::quickgz::{Fill, Quick};
use crate::files::path_of;

/// zlib's `GZBUFSIZE`: the input buffer (the output buffer is twice it).
const WANT: usize = 8192;

/// zlib's error state of a `gzFile` (`state->err`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Err {
    Ok,
    /// `Z_BUF_ERROR`: "unexpected end of file" (not an error for the reads).
    Buf,
    /// `Z_ERRNO`: a system read or write failed.
    Errno,
    /// `Z_DATA_ERROR`: damaged compressed data.
    Data,
    /// `Z_STREAM_ERROR`: a request that does not fit in an `int`.
    Stream,
}

impl Err {
    fn serious(self) -> bool {
        !matches!(self, Err::Ok | Err::Buf)
    }
}

/// What the reader does next (`state->how`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Look,
    Copy,
    Gzip,
}

/// Where a read file's bytes come from.
enum Src {
    File(File),
    /// A folder opened for reading: its reads fail with `EISDIR`.
    Dir,
    /// Bytes already read, the place in them and the file they are of.
    Memory(Vec<u8>, usize, Option<File>),
}

impl Src {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, i32> {
        match self {
            Src::File(f) => loop {
                match f.read(buf) {
                    Ok(n) => return Ok(n),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(e) => return Err(errno_of(&e)),
                }
            },
            Src::Dir => Err(EISDIR),
            Src::Memory(b, at, _) => {
                let n = buf.len().min(b.len() - *at);
                buf[..n].copy_from_slice(&b[*at..*at + n]);
                *at += n;
                Ok(n)
            }
        }
    }
}

/// The parts of a gzip member (RFC 1952) in the order they come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The fixed ten bytes (ID1, ID2, CM, FLG, MTIME, XFL, OS).
    Fixed,
    /// The extra field's length (two bytes) when FLG.FEXTRA is set.
    ExtraLen,
    /// The extra field's bytes.
    Extra,
    /// The file name (to its NUL) when FLG.FNAME is set.
    Name,
    /// The comment (to its NUL) when FLG.FCOMMENT is set.
    Comment,
    /// The header's CRC-16 when FLG.FHCRC is set.
    HeaderCrc,
    /// The deflate data.
    Data,
    /// The CRC-32 and the length (eight bytes).
    Trailer,
    /// The member read and checked.
    Done,
}

const FHCRC: u8 = 0x02;
const FEXTRA: u8 = 0x04;
const FNAME: u8 = 0x08;
const FCOMMENT: u8 = 0x10;

/// One gzip member's decoder: `decode` takes the input available and the output space as zlib's
/// `inflate(strm, Z_NO_FLUSH)` on the gzip format does, and returns its status, the input used
/// and the output made.
struct Member {
    stage: Stage,
    inflate: Option<Inflate>,
    /// The bytes of the part being read (the fixed header, a length, the CRCs).
    part: Vec<u8>,
    flags: u8,
    extra_left: usize,
    /// The CRC-32 of the header's bytes (for FHCRC).
    head_crc: u64,
    /// The CRC-32 of the data made.
    crc: u64,
    /// The bytes of data made.
    total: u64,
}

impl Member {
    fn new() -> Member {
        Member {
            stage: Stage::Fixed,
            inflate: None,
            part: Vec::new(),
            flags: 0,
            extra_left: 0,
            head_crc: 0,
            crc: 0,
            total: 0,
        }
    }

    /// `inflateReset`: a new member.
    fn reset(&mut self) {
        let inflate = self.inflate.take();
        *self = Member::new();
        self.inflate = inflate;
        if let Some(i) = &mut self.inflate {
            i.reset();
        }
    }

    /// The stage after the fixed header and each optional field.
    fn after(&self, s: Stage) -> Stage {
        let order = [
            (Stage::ExtraLen, FEXTRA),
            (Stage::Name, FNAME),
            (Stage::Comment, FCOMMENT),
            (Stage::HeaderCrc, FHCRC),
        ];
        let from = match s {
            Stage::Fixed => 0,
            Stage::Extra => 1,
            Stage::Name => 2,
            Stage::Comment => 3,
            _ => 4,
        };
        for &(st, f) in &order[from..] {
            if self.flags & f != 0 {
                return st;
            }
        }
        Stage::Data
    }

    /// One header byte read into the header's CRC.
    fn head(&mut self, b: u8) {
        self.head_crc = zlib::crc32(self.head_crc, Some(&[b]));
    }

    fn decode(&mut self, input: &[u8], output: &mut [u8]) -> (i32, usize, usize) {
        let mut ip = 0;
        let mut op = 0;
        loop {
            match self.stage {
                Stage::Done => return (Z_STREAM_END, ip, op),
                Stage::Data => {
                    if op == output.len() || ip == input.len() {
                        return (Z_OK, ip, op);
                    }
                    let inf = self.inflate.get_or_insert_with(|| {
                        Inflate::init2(-MAX_WBITS).expect("raw inflate's window bits")
                    });
                    let (r, used, made) = inf.inflate(&input[ip..], &mut output[op..], Z_NO_FLUSH);
                    self.crc = zlib::crc32(self.crc, Some(&output[op..op + made]));
                    self.total += made as u64;
                    ip += used;
                    op += made;
                    match r {
                        Z_STREAM_END => {
                            self.stage = Stage::Trailer;
                            self.part.clear();
                        }
                        Z_OK | Z_BUF_ERROR => {
                            if used == 0 && made == 0 {
                                return (Z_OK, ip, op);
                            }
                        }
                        e => return (e, ip, op),
                    }
                }
                st => {
                    if ip == input.len() {
                        return (Z_OK, ip, op);
                    }
                    let b = input[ip];
                    ip += 1;
                    match st {
                        Stage::Fixed => {
                            self.head(b);
                            self.part.push(b);
                            if self.part.len() == 4 {
                                // CM and FLG
                                if self.part[2] != Z_DEFLATED as u8 {
                                    return (Z_DATA_ERROR, ip, op);
                                }
                                if self.part[3] & 0xe0 != 0 {
                                    return (Z_DATA_ERROR, ip, op);
                                }
                                self.flags = self.part[3];
                            }
                            if self.part.len() == 10 {
                                self.part.clear();
                                self.stage = self.after(Stage::Fixed);
                            }
                        }
                        Stage::ExtraLen => {
                            self.head(b);
                            self.part.push(b);
                            if self.part.len() == 2 {
                                self.extra_left =
                                    usize::from(u16::from_le_bytes([self.part[0], self.part[1]]));
                                self.part.clear();
                                self.stage = if self.extra_left > 0 {
                                    Stage::Extra
                                } else {
                                    self.after(Stage::Extra)
                                };
                            }
                        }
                        Stage::Extra => {
                            self.head(b);
                            self.extra_left -= 1;
                            if self.extra_left == 0 {
                                self.stage = self.after(Stage::Extra);
                            }
                        }
                        Stage::Name | Stage::Comment => {
                            self.head(b);
                            if b == 0 {
                                self.stage = self.after(st);
                            }
                        }
                        Stage::HeaderCrc => {
                            self.part.push(b);
                            if self.part.len() == 2 {
                                let want = u16::from_le_bytes([self.part[0], self.part[1]]);
                                if u64::from(want) != self.head_crc & 0xffff {
                                    return (Z_DATA_ERROR, ip, op);
                                }
                                self.part.clear();
                                self.stage = Stage::Data;
                            }
                        }
                        Stage::Trailer => {
                            self.part.push(b);
                            if self.part.len() == 4 {
                                let c = u32::from_le_bytes([
                                    self.part[0],
                                    self.part[1],
                                    self.part[2],
                                    self.part[3],
                                ]);
                                if u64::from(c) != self.crc & 0xffff_ffff {
                                    return (Z_DATA_ERROR, ip, op);
                                }
                            }
                            if self.part.len() == 8 {
                                let n = u32::from_le_bytes([
                                    self.part[4],
                                    self.part[5],
                                    self.part[6],
                                    self.part[7],
                                ]);
                                if u64::from(n) != self.total & 0xffff_ffff {
                                    return (Z_DATA_ERROR, ip, op);
                                }
                                self.stage = Stage::Done;
                            }
                        }
                        Stage::Data | Stage::Done => unreachable!("handled above"),
                    }
                }
            }
        }
    }
}

/// A `gzFile` opened for reading.
struct Reader {
    src: Src,
    /// `state->size`: 0 until the first read, then [`WANT`].
    size: usize,
    inbuf: Vec<u8>,
    next_in: usize,
    avail_in: usize,
    out: Vec<u8>,
    x_next: usize,
    x_have: usize,
    how: How,
    /// A gzip member has been read (what follows one that is not another is ignored).
    gzip_seen: bool,
    eof: bool,
    past: bool,
    err: Err,
    member: Member,
    /// The `errno` of the last failed system read.
    errno: Option<i32>,
    /// Nothing was read yet (from a regular file: [`Fast`] may decode it).
    fresh: bool,
    fast: Option<Box<Fast>>,
    /// The lengths asked of `fast` so far, each with how many times in a row.
    asked: Vec<(usize, u64)>,
}

/// The most bytes asked of the fast decoder at a time.
const FAST_PIECE: usize = 64 * 1024;
/// How far past a read's bytes the file must be sound for zlib to give them: its output buffer.
const AHEAD: usize = (WANT << 1) + 1;

impl Reader {
    fn new(src: Src) -> Reader {
        Reader {
            src,
            size: 0,
            inbuf: Vec::new(),
            next_in: 0,
            avail_in: 0,
            out: Vec::new(),
            x_next: 0,
            x_have: 0,
            how: How::Look,
            gzip_seen: false,
            eof: false,
            past: false,
            err: Err::Ok,
            member: Member::new(),
            errno: None,
            fresh: true,
            fast: None,
            asked: Vec::new(),
        }
    }

    /// Where a read's bytes go: `to`, or nowhere (`len` of them passed over).
    fn read_or_pass(
        &mut self,
        mut to: Option<&mut [u8]>,
        len: usize,
        copied: &mut usize,
    ) -> Result<usize, ()> {
        if self.fresh {
            self.fresh = false;
            if let Src::File(f) = &self.src
                && f.metadata().is_ok_and(|m| m.is_file())
            {
                self.fast = Some(Box::new(Fast::new()));
            }
        }
        if let Some(n) = self.fast_read(to.as_deref_mut(), len) {
            *copied = n;
            return Ok(n);
        }
        match to {
            Some(to) => self.read(to, copied),
            None => {
                let mut b = vec![0u8; len];
                self.read(&mut b, copied)
            }
        }
    }

    /// A read from the fast decoder; `None` without one, or where the file is odd (the reads before this
    /// one then made again by zlib's rules).
    fn fast_read(&mut self, mut to: Option<&mut [u8]>, len: usize) -> Option<usize> {
        let (fast, src) = (self.fast.as_mut()?, &mut self.src);
        let mut read = |b: &mut [u8]| src.read(b).ok();
        let mut got = 0;
        while got < len {
            let piece = (len - got).min(FAST_PIECE);
            let status = fast.fill(piece + AHEAD, &mut read);
            if status == Status::Odd {
                self.fast = None;
                self.read_again();
                return None;
            }
            let ready = fast.ready();
            let n = piece.min(ready.len());
            if let Some(to) = to.as_deref_mut() {
                to[got..got + n].copy_from_slice(&ready[..n]);
            }
            fast.take(n);
            got += n;
            if n < piece {
                self.past = true;
                break;
            }
        }
        match self.asked.last_mut() {
            Some((l, times)) if *l == len => *times += 1,
            _ => self.asked.push((len, 1)),
        }
        Some(got)
    }

    /// The voxels that begin at `pos`, read on several threads ([`super::pargz`]): done, or nothing read.
    fn volume(&mut self, pos: u64, to: &mut [u8], convert: &Convert<'_>, threads: usize) -> bool {
        self.on_threads(|f| super::pargz::gzip_volume(f, pos, to, convert, threads))
    }

    /// The data read by `whole`, which gives what follows them; or nothing read.
    fn on_threads(&mut self, whole: impl FnOnce(&File) -> Option<Vec<u8>>) -> bool {
        // only while the reads so far are those of a whole file
        if self.fast.is_none() && !self.fresh || self.err != Err::Ok {
            return false;
        }
        let Src::File(f) = &mut self.src else {
            return false;
        };
        let Ok(place) = f.stream_position() else {
            return false;
        };
        let Some(after) = whole(f) else {
            // a read at a place moves the file's own on some systems
            let _ = f.seek(SeekFrom::Start(place));
            return false;
        };
        if let Src::File(f) = std::mem::replace(&mut self.src, Src::Memory(Vec::new(), 0, None)) {
            self.goes_on_with(after, Some(f));
        }
        true
    }

    /// As [`Reader::volume`], the numbers shown to a visitor; a plain file's too.
    fn visit(&mut self, pos: u64, n: u64, size: usize, each: &Visitor<'_>, threads: usize) -> bool {
        if self.on_threads(|f| super::pargz::gzip_visit(f, pos, n, size, each, threads)) {
            return true;
        }
        let plain = self.fresh || self.how == How::Copy && !self.gzip_seen;
        let Src::File(f) = &mut self.src else {
            return false;
        };
        let Ok(place) = f.stream_position() else {
            return false;
        };
        let done = plain && self.err == Err::Ok && plain_visit(f, pos, n, size, each, threads);
        let to = if done { pos + n } else { place };
        if f.seek(SeekFrom::Start(to)).is_err() || !done {
            return false;
        }
        if let Src::File(f) = std::mem::replace(&mut self.src, Src::Memory(Vec::new(), 0, None)) {
            *self = Reader::new(Src::File(f));
            (self.fresh, self.how) = (false, How::Copy);
            (self.size, self.inbuf, self.out) = (WANT, vec![0; WANT], vec![0; WANT << 1]);
        }
        true
    }

    /// The rest of the file's data are `after`.
    fn goes_on_with(&mut self, after: Vec<u8>, file: Option<File>) {
        *self = Reader::new(Src::Memory(after, 0, file));
        (self.fresh, self.gzip_seen, self.how) = (false, true, How::Copy);
        (self.size, self.out) = (WANT, vec![0; WANT << 1]);
    }

    /// The file from its start, the reads made so far made again.
    fn read_again(&mut self) {
        let asked = std::mem::take(&mut self.asked);
        self.rewind();
        self.fresh = false;
        let mut b = vec![0u8; asked.iter().map(|a| a.0).max().unwrap_or(0)];
        for (len, times) in asked {
            for _ in 0..times {
                let _ = self.read(&mut b[..len], &mut 0);
            }
        }
    }

    /// `gzrewind`: the file from its start again, no error kept; `false` when it cannot seek.
    fn rewind(&mut self) -> bool {
        if let Src::Memory(_, _, file) = &mut self.src
            && let Some(f) = file.take()
        {
            self.src = Src::File(f);
        }
        let Src::File(f) = &mut self.src else {
            return false;
        };
        if f.seek(SeekFrom::Start(0)).is_err() {
            return false;
        }
        (self.next_in, self.avail_in, self.x_next, self.x_have) = (0, 0, 0, 0);
        self.how = How::Look;
        (self.gzip_seen, self.eof, self.past) = (false, false, false);
        self.err = Err::Ok;
        self.member.reset();
        (self.fresh, self.fast) = (true, None);
        self.asked.clear();
        true
    }

    /// `gz_load`: reads until `buf` is full or the file ends (`eof`); a failure is `Z_ERRNO`.
    fn load(&mut self, buf: &mut [u8]) -> Result<usize, ()> {
        let mut have = 0;
        while have < buf.len() {
            match self.src.read(&mut buf[have..]) {
                Ok(0) => {
                    self.eof = true;
                    break;
                }
                Ok(n) => have += n,
                Err(e) => {
                    self.errno = Some(e);
                    self.err = Err::Errno;
                    return Err(());
                }
            }
        }
        Ok(have)
    }

    /// `gz_avail`: the input buffer topped up from the file.
    fn avail(&mut self) -> Result<(), ()> {
        if self.err.serious() {
            return Err(());
        }
        if !self.eof {
            if self.avail_in > 0 {
                self.inbuf
                    .copy_within(self.next_in..self.next_in + self.avail_in, 0);
            }
            let mut buf = std::mem::take(&mut self.inbuf);
            let r = self.load(&mut buf[self.avail_in..self.size]);
            self.inbuf = buf;
            self.avail_in += r?;
            self.next_in = 0;
        }
        Ok(())
    }

    /// `gz_look`: the buffers made on the first read; a gzip header starts a member, anything
    /// else before any member is copied as it is, after one it is ignored.
    fn look(&mut self) -> Result<(), ()> {
        if self.size == 0 {
            self.inbuf = vec![0; WANT];
            self.out = vec![0; WANT << 1];
            self.size = WANT;
        }
        if self.avail_in < 2 {
            self.avail()?;
            if self.avail_in == 0 {
                return Ok(());
            }
        }
        if self.avail_in > 1
            && self.inbuf[self.next_in] == 0x1f
            && self.inbuf[self.next_in + 1] == 0x8b
        {
            self.member.reset();
            self.how = How::Gzip;
            self.gzip_seen = true;
            return Ok(());
        }
        if self.gzip_seen {
            self.avail_in = 0;
            self.eof = true;
            self.x_have = 0;
            return Ok(());
        }
        self.x_next = 0;
        if self.avail_in > 0 {
            let (n, a) = (self.next_in, self.avail_in);
            self.out[..a].copy_from_slice(&self.inbuf[n..n + a]);
            self.x_have = a;
            self.avail_in = 0;
        }
        self.how = How::Copy;
        Ok(())
    }

    /// `gz_decomp`: decodes into `output` up to its end or the member's end; the bytes made
    /// (none when the data are damaged: `Err`). The input's end before the member's is no error.
    fn decomp(&mut self, output: &mut [u8]) -> Result<usize, ()> {
        let mut made = 0;
        let mut ret = Z_OK;
        loop {
            if self.avail_in == 0 {
                self.avail()?;
            }
            if self.avail_in == 0 {
                // "unexpected end of file"
                self.err = Err::Buf;
                break;
            }
            let (n, a) = (self.next_in, self.avail_in);
            let (r, used, m) = self
                .member
                .decode(&self.inbuf[n..n + a], &mut output[made..]);
            self.next_in += used;
            self.avail_in -= used;
            made += m;
            ret = r;
            if r != Z_OK && r != Z_STREAM_END && r != Z_BUF_ERROR {
                self.err = Err::Data;
                return Err(());
            }
            if made == output.len() || r == Z_STREAM_END {
                break;
            }
        }
        if ret == Z_STREAM_END {
            self.how = How::Look;
        }
        Ok(made)
    }

    /// `gz_fetch`: the output buffer filled (or the end found).
    fn fetch(&mut self) -> Result<(), ()> {
        loop {
            match self.how {
                How::Look => {
                    self.look()?;
                    if self.how == How::Look {
                        return Ok(());
                    }
                }
                How::Copy => {
                    let mut out = std::mem::take(&mut self.out);
                    let r = self.load(&mut out[..self.size << 1]);
                    self.out = out;
                    self.x_have = r?;
                    self.x_next = 0;
                    return Ok(());
                }
                How::Gzip => {
                    let mut out = std::mem::take(&mut self.out);
                    let r = self.decomp(&mut out[..self.size << 1]);
                    self.out = out;
                    self.x_have = r?;
                    self.x_next = 0;
                }
            }
            if !(self.x_have == 0 && (!self.eof || self.avail_in > 0)) {
                return Ok(());
            }
        }
    }

    /// `gz_read`: the bytes read into `buf`; `Err` where zlib's returns 0 for an error (the
    /// bytes copied before it stay in `buf`; `copied` counts them).
    fn read(&mut self, buf: &mut [u8], copied: &mut usize) -> Result<usize, ()> {
        let mut got = 0;
        while got < buf.len() {
            *copied = got;
            let len = buf.len() - got;
            let n;
            if self.x_have > 0 {
                n = self.x_have.min(len);
                buf[got..got + n].copy_from_slice(&self.out[self.x_next..self.x_next + n]);
                self.x_next += n;
                self.x_have -= n;
            } else if self.eof && self.avail_in == 0 {
                self.past = true;
                break;
            } else if self.how == How::Look || len < (self.size << 1) {
                self.fetch()?;
                continue;
            } else if self.how == How::Copy {
                n = self.load(&mut buf[got..])?;
            } else {
                n = self.decomp(&mut buf[got..])?;
                self.x_have = 0;
            }
            got += n;
        }
        *copied = got;
        Ok(got)
    }
}

/// A `gzFile` opened for writing.
struct Writer {
    file: File,
    level: i32,
    strategy: i32,
    deflate: Option<Deflate>,
    /// The bytes given and not yet compressed (zlib's input buffer).
    pending: Vec<u8>,
    /// The compressed bytes made and not yet written (zlib's output buffer).
    out: Vec<u8>,
    made: usize,
    err: Err,
    errno: Option<i32>,
    /// The quick writer of a large file, instead of zlib's.
    quick: Option<Box<Quick>>,
}

impl Writer {
    /// `gz_comp`: compresses `input` with `flush`; what it makes goes to the file each time the
    /// output buffer is full, and at the stream's end.
    fn comp(&mut self, input: &[u8], flush: i32) -> Result<(), ()> {
        if self.deflate.is_none() {
            match Deflate::init2(
                self.level,
                Z_DEFLATED,
                MAX_WBITS + 16,
                DEF_MEM_LEVEL,
                self.strategy,
            ) {
                Ok(d) => self.deflate = Some(d),
                Err(_) => {
                    self.err = Err::Stream;
                    return Err(());
                }
            }
            self.out = vec![0; WANT];
        }
        let d = self.deflate.as_mut().expect("made above");
        let (mut ip, mut ret) = (0, Z_OK);
        loop {
            if self.made == WANT
                || (flush != Z_NO_FLUSH && (flush != Z_FINISH || ret == Z_STREAM_END))
            {
                if let Err(e) = self.file.write_all(&self.out[..self.made]) {
                    self.errno = Some(errno_of(&e));
                    self.err = Err::Errno;
                    return Err(());
                }
                self.made = 0;
            }
            let (r, used, made) = d.deflate(&input[ip..], &mut self.out[self.made..], flush);
            ip += used;
            self.made += made;
            ret = r;
            if r != Z_OK && r != Z_BUF_ERROR && r != Z_STREAM_END {
                self.err = Err::Stream;
                return Err(());
            }
            if made == 0 {
                break;
            }
        }
        if flush == Z_FINISH {
            d.reset();
        }
        Ok(())
    }

    /// `gz_write`: a small write kept in the input buffer (compressed when it is full and more
    /// bytes come), a large one compressed from the caller's memory.
    fn write(&mut self, buf: &[u8]) -> Result<(), ()> {
        if let Some(q) = &mut self.quick {
            let r = q.write(buf, &mut self.file);
            return self.quick_done(r);
        }
        if buf.len() >= WANT {
            if !self.pending.is_empty() {
                let input = std::mem::take(&mut self.pending);
                self.comp(&input, Z_NO_FLUSH)?;
            }
            return self.comp(buf, Z_NO_FLUSH);
        }
        let n = buf.len().min(WANT - self.pending.len());
        self.pending.extend_from_slice(&buf[..n]);
        if n < buf.len() {
            let mut input = std::mem::take(&mut self.pending);
            self.comp(&input, Z_NO_FLUSH)?;
            input.clear();
            input.extend_from_slice(&buf[n..]);
            self.pending = input;
        }
        Ok(())
    }
}

impl Writer {
    fn quick_done(&mut self, r: Result<(), i32>) -> Result<(), ()> {
        r.map_err(|e| {
            self.errno = Some(e);
            self.err = Err::Errno;
        })
    }

    /// The stream's end.
    fn finish(&mut self) -> Result<(), ()> {
        if let Some(q) = &mut self.quick {
            let r = q.finish(&mut self.file);
            return self.quick_done(r);
        }
        let input = std::mem::take(&mut self.pending);
        self.comp(&input, Z_FINISH)
    }
}

enum Inner {
    Read(Box<Reader>),
    Write(Box<Writer>),
}

/// A zlib `gzFile` ([`GzFile::open`]).
pub struct GzFile {
    inner: Inner,
    /// `gztell`: the uncompressed bytes delivered (reading) or taken (writing).
    pos: u64,
}

/// A `gzopen` mode's level and strategy (`wb6`, `wb9f`, ...).
fn level_strategy(mode: &[u8]) -> (i32, i32) {
    let mut level = zlib::Z_DEFAULT_COMPRESSION;
    let mut strategy = Z_DEFAULT_STRATEGY;
    for &c in mode {
        match c {
            b'0'..=b'9' => level = i32::from(c - b'0'),
            b'f' => strategy = Z_FILTERED,
            b'h' => strategy = Z_HUFFMAN_ONLY,
            b'R' => strategy = Z_RLE,
            b'F' => strategy = Z_FIXED,
            _ => {}
        }
    }
    (level, strategy)
}

impl GzFile {
    /// The file `name` read from the place `from` of its data on, when its compressed end alone gives what
    /// follows that place ([`super::tailgz`]); the reads are those of the whole file from there.
    pub(crate) fn from_the_end(name: &[u8], from: u64) -> Option<GzFile> {
        let mut file = File::open(path_of(name)).ok()?;
        let end = super::tailgz::tail(&mut file, from)?;
        let mut r = Reader::new(Src::Dir);
        r.goes_on_with(end, None);
        Some(GzFile {
            inner: Inner::Read(Box::new(r)),
            pos: from,
        })
    }

    /// `gzopen(name, mode)`: `r` reads (a folder too), `w` creates or truncates; the failure's
    /// `errno`.
    pub fn open(name: &[u8], mode: &[u8]) -> Result<GzFile, i32> {
        let path = path_of(name);
        if mode.contains(&b'r') {
            #[cfg(not(unix))]
            let dir = std::fs::metadata(&path).is_ok_and(|md| md.is_dir());
            #[cfg(unix)]
            let dir = false;
            let src = if dir {
                Src::Dir
            } else {
                let f = File::open(&path).map_err(|e| errno_of(&e))?;
                if f.metadata().is_ok_and(|md| md.is_dir()) {
                    Src::Dir
                } else {
                    Src::File(f)
                }
            };
            return Ok(GzFile {
                inner: Inner::Read(Box::new(Reader::new(src))),
                pos: 0,
            });
        }
        if !mode.contains(&b'w') && !mode.contains(&b'a') {
            return Err(EINVAL);
        }
        let mut o = OpenOptions::new();
        o.write(true).create(true);
        if mode.contains(&b'a') {
            o.append(true);
        } else {
            o.truncate(true);
        }
        let file = o.open(&path).map_err(|e| errno_of(&e))?;
        let (level, strategy) = level_strategy(mode);
        Ok(GzFile {
            inner: Inner::Write(Box::new(Writer {
                file,
                level,
                strategy,
                deflate: None,
                pending: Vec::new(),
                out: Vec::new(),
                made: 0,
                err: Err::Ok,
                errno: None,
                quick: None,
            })),
            pos: 0,
        })
    }

    /// `gztell`: the uncompressed position (the bytes delivered by the reads, those taken by
    /// the writes).
    pub fn gztell(&self) -> i64 {
        self.pos as i64
    }

    /// `gzread(file, buf, len)`: the bytes read, or -1 for an error (a damaged file, a failed
    /// system read, a file opened for writing); the bytes copied before an error stay in `buf`.
    pub fn gzread(&mut self, buf: &mut [u8]) -> i32 {
        self.gzread_copied(buf).0
    }

    /// [`GzFile::gzread`], with the count of bytes it copied into `buf` (before an error too).
    pub fn gzread_copied(&mut self, buf: &mut [u8]) -> (i32, usize) {
        let len = buf.len();
        self.read_bytes(Some(buf), len)
    }

    /// A volume's voxels, the file's next data, turned by `convert` into `to` on several threads: `true` when
    /// they are all there; else nothing was read (and `to` holds anything).
    pub(crate) fn volume(&mut self, to: &mut [u8], convert: &Convert<'_>, threads: usize) -> bool {
        let pos = self.pos;
        let done = match &mut self.inner {
            Inner::Read(r) => r.volume(pos, to, convert, threads),
            Inner::Write(_) => false,
        };
        if done {
            self.pos += (to.len() / convert.to * convert.from) as u64;
        }
        done
    }

    /// The file's next `n` bytes passed over, on several threads: as [`GzFile::volume`], without a volume.
    pub(crate) fn pass_over(&mut self, n: u64, threads: usize) -> bool {
        let to = self.pos.saturating_add(n);
        let none = Convert {
            from: 1,
            to: 1,
            run: &|_, _| (),
        };
        let done = match &mut self.inner {
            Inner::Read(r) => r.volume(to, &mut [], &none, threads),
            Inner::Write(_) => false,
        };
        if done {
            self.pos = to;
        }
        done
    }

    /// The file's next `n` bytes, numbers of `size` bytes each (at most 16), unpacked on several threads and handed on piece by piece instead
    /// of being kept: a piece's place among the `n` bytes, and whole numbers. The pieces come in any order and from any thread. `true` when
    /// every number was shown and the file is sound; else nothing was read, and what `each` saw may be anything: the caller then reads the
    /// file as it would have done.
    pub fn visit(&mut self, n: u64, size: usize, each: &Visitor<'_>, threads: usize) -> bool {
        assert!((1..=16).contains(&size) && n.is_multiple_of(size as u64));
        let pos = self.pos;
        let Inner::Read(r) = &mut self.inner else {
            return false;
        };
        if threads < 2 || n == 0 || !r.visit(pos, n, size, each, threads) {
            return false;
        }
        self.pos += n;
        true
    }

    /// `gzread` of `len` bytes that nobody needs: what it returns.
    pub(crate) fn pass(&mut self, len: usize) -> i32 {
        self.read_bytes(None, len).0
    }

    fn read_bytes(&mut self, buf: Option<&mut [u8]>, len: usize) -> (i32, usize) {
        let Inner::Read(r) = &mut self.inner else {
            return (-1, 0);
        };
        if r.err.serious() {
            return (-1, 0);
        }
        if len > i32::MAX as usize {
            r.err = Err::Stream;
            return (-1, 0);
        }
        if len == 0 {
            return (0, 0);
        }
        let mut copied = 0;
        let res = r.read_or_pass(buf, len, &mut copied);
        self.pos += copied as u64;
        match res {
            Ok(n) if n == 0 && r.err.serious() => (-1, copied),
            Ok(n) => (n as i32, copied),
            Err(()) => (-1, copied),
        }
    }

    /// `gzread` of a length that does not fit in an `int` (a negative one): -1, and every later
    /// read of the file too.
    pub(crate) fn refuse(&mut self) {
        if let Inner::Read(r) = &mut self.inner
            && !r.err.serious()
        {
            r.err = Err::Stream;
        }
    }

    /// A large file is about to be written, on `threads` threads, and its compressed bytes need not be
    /// zlib's ([`super::quickgz`]): nothing for a file with a level or a strategy of its own, or already
    /// begun.
    pub(crate) fn large(&mut self, threads: usize) {
        if let Inner::Write(w) = &mut self.inner
            && self.pos == 0
            && (w.level, w.strategy) == (zlib::Z_DEFAULT_COMPRESSION, Z_DEFAULT_STRATEGY)
        {
            w.quick = Some(Box::new(Quick::new(threads)));
        }
    }

    /// `len` bytes of a volume's voxels that `fill` makes, written on the threads [`GzFile::large`] gave: as if
    /// by `gzwrite`, or the failure's `errno`. Nothing (`None`) where the writer is zlib's own.
    pub(crate) fn write_volume(&mut self, len: u64, fill: Fill<'_>) -> Option<Result<(), i32>> {
        let Inner::Write(w) = &mut self.inner else {
            return None;
        };
        if w.err.serious() {
            return None;
        }
        let r = w.quick.as_mut()?.volume(len, fill, &mut w.file);
        self.pos += len;
        if let Err(e) = r {
            (w.err, w.errno) = (Err::Errno, Some(e));
        }
        Some(r)
    }

    /// `gzwrite(file, buf, len)`: the bytes taken (all of them), or 0 for an error.
    pub fn gzwrite(&mut self, buf: &[u8]) -> i32 {
        let Inner::Write(w) = &mut self.inner else {
            return 0;
        };
        if w.err.serious() {
            return 0;
        }
        if buf.is_empty() {
            return 0;
        }
        if buf.len() > i32::MAX as usize {
            w.err = Err::Stream;
            return 0;
        }
        self.pos += buf.len() as u64;
        match w.write(buf) {
            Ok(()) => buf.len() as i32,
            Err(()) => 0,
        }
    }

    /// `gzseek(file, to, SEEK_SET)` on a file being read: `false` for a place before the start or
    /// after an error. The bytes before the place are read and dropped; a place past the end is
    /// taken (the reads there find nothing).
    pub fn seek_to(&mut self, to: i64) -> bool {
        let Inner::Read(r) = &mut self.inner else {
            return false;
        };
        if r.err.serious() {
            return false;
        }
        // zlib counts from where it is, in 64 bits: the lowest number wraps to a place far past
        // the end
        let mut ahead = to.wrapping_sub(self.pos as i64);
        if ahead < 0 {
            ahead = to;
            if to < 0 || !r.rewind() {
                return false;
            }
        }
        let mut left = ahead as u64;
        while left > 0 {
            let n = left.min((WANT << 1) as u64) as usize;
            let mut copied = 0;
            let _ = r.read_or_pass(None, n, &mut copied);
            left -= copied as u64;
            if copied < n {
                break;
            }
        }
        r.past = false;
        self.pos = to as u64;
        true
    }

    /// Whether a read or a write failed.
    pub fn failed(&self) -> bool {
        match &self.inner {
            Inner::Read(r) => r.err.serious(),
            Inner::Write(w) => w.err.serious(),
        }
    }

    /// `gzeof`: a read asked for bytes past the end of the file.
    pub fn gzeof(&self) -> bool {
        match &self.inner {
            Inner::Read(r) => r.past,
            Inner::Write(_) => false,
        }
    }

    /// The `errno` of the last failed system read or write, taken.
    pub fn take_errno(&mut self) -> Option<i32> {
        match &mut self.inner {
            Inner::Read(r) => r.errno.take(),
            Inner::Write(w) => w.errno.take(),
        }
    }

    /// `gzclose`: a written file's stream finished; `Err` with the failure's `errno` (0 when the
    /// failure is zlib's own).
    pub fn close(self) -> Result<(), i32> {
        match self.inner {
            Inner::Read(_) => Ok(()),
            Inner::Write(mut w) => {
                if w.err.serious() || w.finish().is_err() {
                    return Err(w.errno.unwrap_or(0));
                }
                w.file.flush().map_err(|e| errno_of(&e))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct Draw(u64);

    impl Draw {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 20) as usize % n
        }
    }

    /// A read's answer and the bytes it copied, then `gzeof`, the error flag and `gztell`.
    type Step = (i32, usize, bool, bool, i64);

    /// The reads' answers and bytes, one after the other, with the file's state after each.
    fn trace(name: &[u8], slow: bool, seed: u64) -> (Vec<Step>, Vec<u8>) {
        let mut r = Draw(seed);
        let mut g = GzFile::open(name, b"rb").expect("the file");
        if slow && let Inner::Read(r) = &mut g.inner {
            r.fresh = false;
        }
        let (mut steps, mut all) = (Vec::new(), Vec::new());
        for k in 0..400 {
            let len = match r.below(6) {
                0 => 1 + r.below(8),
                1 | 2 => 4,
                3 => 1 + r.below(3_000),
                4 => 1 + r.below(40_000),
                _ => 16_383 + r.below(120_000),
            };
            if k % 97 == 96 {
                let to = r.below(400_000) as i64;
                let ok = g.seek_to(to);
                steps.push((i32::from(ok), 0, g.gzeof(), g.failed(), g.gztell()));
                if slow && let Inner::Read(r) = &mut g.inner {
                    r.fresh = false;
                }
                continue;
            }
            let mut b = vec![0x55; len];
            let (n, copied) = g.gzread_copied(&mut b);
            steps.push((n, copied, g.gzeof(), g.failed(), g.gztell()));
            all.extend_from_slice(&b[..copied]);
            // only what follows the first failure or end is left out
            if k > 250 && (n <= 0) {
                break;
            }
        }
        (steps, all)
    }

    #[test]
    fn whole_and_odd_files_read_as_zlib_reads_them() {
        let dir = std::env::temp_dir().join(format!("larmorx-gz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let path = dir.join("a.gz");
        let name = path.to_string_lossy().into_owned().into_bytes();
        let mut r = Draw(0x1234_5678_9abc_def1);
        let data: Vec<u8> = (0..700_000)
            .map(|i| match (i / 5_000) % 3 {
                0 => 0,
                1 => r.below(12) as u8,
                _ => r.below(256) as u8,
            })
            .collect();
        let mut g = GzFile::open(&name, b"wb").expect("the file");
        assert_eq!(g.gzwrite(&data), data.len() as i32);
        g.close().expect("closed");
        let whole = std::fs::read(&path).expect("the file");
        for case in 0..60u64 {
            let mut b = whole.clone();
            match case % 10 {
                0 => {}
                1 => b.truncate(b.len() - 1 - r.below(40)),
                2 => b.truncate(20 + r.below(whole.len() - 20)),
                3 => {
                    let at = 12 + r.below(whole.len() - 12);
                    b[at] ^= 1 << r.below(8);
                }
                4 => b.extend_from_slice(b"what follows"),
                5 => b.extend_from_slice(&whole),
                6 => {
                    // a name and a comment in the header, a member after it that is damaged
                    b[3] = 0x18;
                    b.splice(10..10, *b"a name\0a comment\0");
                    b.extend_from_slice(&whole[..200 + r.below(9_000)]);
                }
                7 => {
                    let at = b.len() - 1 - r.below(8);
                    b[at] ^= 0x40;
                }
                8 => b[r.below(10)] ^= 0x11,
                _ => b.push(0x1f),
            }
            std::fs::write(&path, &b).expect("the file");
            let (fast, slow) = (
                trace(&name, false, case * 77 + 5),
                trace(&name, true, case * 77 + 5),
            );
            assert_eq!(fast.0, slow.0, "case {case}");
            assert!(fast.1 == slow.1, "case {case}: the bytes");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The numbers shown on several threads are the file's, wherever they begin, and reading goes on behind them.
    #[test]
    fn a_visitor_sees_every_number_once() {
        let dir = std::env::temp_dir().join(format!("larmorx-visit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let mut r = Draw(0x1357_2468_9bdf_ace1);
        let len = 3_000_000;
        let data: Vec<u8> = (0..len)
            .map(|i| match (i / 90_000) % 3 {
                0 => (i / 7_000) as u8,
                1 => r.below(9) as u8,
                _ => (i % 253) as u8,
            })
            .collect();
        for name in ["a.gz", "a.nii"] {
            let path = dir.join(name);
            let bytes = path.to_string_lossy().into_owned().into_bytes();
            if name == "a.gz" {
                let mut g = GzFile::open(&bytes, b"wb").expect("the file");
                assert_eq!(g.gzwrite(&data), len as i32);
                g.close().expect("closed");
            } else {
                std::fs::write(&path, &data).expect("the file");
            }
            for (head, size, threads) in [(0, 1, 2), (352, 2, 3), (353, 4, 8), (5, 16, 4)] {
                let n = (len - head - 70) / size * size;
                let seen = Mutex::new((vec![0u8; n], vec![0u8; n / size]));
                let mut g = GzFile::open(&bytes, b"rb").expect("the file");
                let mut b = vec![0; head];
                assert_eq!(g.gzread(&mut b), head as i32);
                let each = |at: u64, b: &[u8]| {
                    let at = at as usize;
                    assert!(at.is_multiple_of(size) && b.len().is_multiple_of(size));
                    let mut seen = seen.lock().expect("no panic");
                    seen.0[at..at + b.len()].copy_from_slice(b);
                    seen.1[at / size..][..b.len() / size]
                        .iter_mut()
                        .for_each(|n| *n += 1);
                };
                assert!(g.visit(n as u64, size, &each, threads), "{name} {head}");
                let (all, times) = seen.into_inner().expect("no panic");
                assert!(all == data[head..head + n], "{name} {head}");
                assert!(times.iter().all(|&n| n == 1), "{name} {head}");
                let mut rest = vec![0; 200];
                let left = len - head - n;
                assert_eq!(g.gzread(&mut rest), left as i32, "{name} {head}");
                assert!(rest[..left] == data[head + n..]);
                assert_eq!(g.gztell(), len as i64);
                // one thread, or more than the file holds: as if nothing had been asked
                let mut g = GzFile::open(&bytes, b"rb").expect("the file");
                assert_eq!(g.gzread(&mut b), head as i32);
                assert!(!g.visit(n as u64, size, &each_nothing, 1));
                assert!(!g.visit(((len + 1) * size) as u64, size, &each_nothing, threads));
                let mut next = vec![0; 1_000];
                assert_eq!(g.gzread(&mut next), 1_000);
                assert!(next == data[head..head + 1_000], "{name} {head}");
            }
        }
        // a damaged file: nothing is said to be read
        let path = dir.join("a.gz");
        let mut b = std::fs::read(&path).expect("the file");
        let at = b.len() / 2;
        b[at] ^= 4;
        std::fs::write(&path, b).expect("the file");
        let bytes = path.to_string_lossy().into_owned().into_bytes();
        let mut g = GzFile::open(&bytes, b"rb").expect("the file");
        assert!(!g.visit(2_900_000, 1, &each_nothing, 4));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn each_nothing(_: u64, _: &[u8]) {}

    #[test]
    fn a_large_file_is_the_same_for_every_thread_count_and_write() {
        let dir = std::env::temp_dir().join(format!("larmorx-quickgz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let path = dir.join("a.gz");
        let name = path.to_string_lossy().into_owned().into_bytes();
        let mut r = Draw(0x9876_5432_1fed_cba9);
        // whole pieces, one byte more, none
        const PIECE: usize = 256 << 10;
        for len in [0, 1, PIECE, 4 * PIECE, 8 * PIECE + 1, 3_333_333] {
            let data: Vec<u8> = (0..len)
                .map(|i| match (i / 70_000) % 3 {
                    0 => (i / 9_000) as u8,
                    1 => r.below(7) as u8,
                    _ => (i % 251) as u8 ^ (r.below(20) == 0) as u8,
                })
                .collect();
            let mut files = Vec::new();
            for (threads, write) in [(1, 65_536), (1, 1 << 22), (3, 7_777), (8, 1 << 20)] {
                let mut g = GzFile::open(&name, b"wb").expect("the file");
                g.large(threads);
                for b in data.chunks(write) {
                    assert_eq!(g.gzwrite(b), b.len() as i32);
                }
                assert_eq!(g.gztell(), len as i64);
                g.close().expect("closed");
                files.push(std::fs::read(&path).expect("the file"));
            }
            // a volume's voxels after some bytes and before others
            for (threads, head, tail) in [
                (1, 0, 0),
                (1, 284, 77),
                (2, 1, 0),
                (3, 40_000, PIECE),
                (5, PIECE - 3, 5),
                (8, PIECE, 0),
                (8, 300_001, 100),
            ] {
                if head + tail > len {
                    continue;
                }
                let voxels = &data[head..len - tail];
                let fill = |at: u64, to: &mut [u8]| {
                    to.copy_from_slice(&voxels[at as usize..][..to.len()]);
                };
                let mut g = GzFile::open(&name, b"wb").expect("the file");
                assert!(g.write_volume(voxels.len() as u64, &fill).is_none());
                g.large(threads);
                for b in data[..head].chunks(70_000) {
                    g.gzwrite(b);
                }
                assert!(g.write_volume(voxels.len() as u64, &fill) == Some(Ok(())));
                g.gzwrite(&data[len - tail..]);
                assert_eq!(g.gztell(), len as i64);
                g.close().expect("closed");
                files.push(std::fs::read(&path).expect("the file"));
            }
            assert!(files.iter().all(|f| *f == files[0]), "{len}");
            // zlib's own reader and the fast one
            for slow in [true, false] {
                let mut g = GzFile::open(&name, b"rb").expect("the file");
                if slow && let Inner::Read(r) = &mut g.inner {
                    r.fresh = false;
                }
                let mut back = vec![1; len + 9];
                let mut got = 0;
                while got < back.len() {
                    let to = (got + 100_000).min(back.len());
                    match g.gzread(&mut back[got..to]) {
                        n if n > 0 => got += n as usize,
                        n => {
                            assert_eq!(n, 0);
                            break;
                        }
                    }
                }
                assert!(got == len && back[..len] == data[..], "{len} {slow}");
            }
        }
        // a level of its own, or a file already begun, stays zlib's
        for mode in [&b"wb6"[..], b"wb"] {
            let mut g = GzFile::open(&name, mode).expect("the file");
            g.gzwrite(if mode.len() == 2 { b"a" } else { b"" });
            g.large(2);
            g.gzwrite(b"bc");
            assert!(matches!(&g.inner, Inner::Write(w) if w.quick.is_none()));
            g.close().expect("closed");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
