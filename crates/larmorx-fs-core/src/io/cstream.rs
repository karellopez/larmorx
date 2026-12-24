// SPDX-License-Identifier: Apache-2.0
//! A C stream (`FILE *`) as ISO C 7.21 and §1 describe it: `fread` of a member the file cannot
//! complete returns 0 for it but keeps the bytes it got in the caller's memory; the end-of-file
//! flag is set by a read that finds no more bytes (a read that ends exactly at the end does not
//! set it); a write goes through a buffer of 4,096 bytes (the block of the file systems the originals
//! were measured on): what fits is kept, a full buffer goes out when more bytes come, then whole
//! blocks straight from the caller, so a full disk shows at the write that needs it and the count of
//! bytes taken before it is C's (§90); a directory opens for reading (on every platform here) and its reads fail with
//! `EISDIR`, setting the error flag; a write to a stream opened for reading (or a read of one
//! opened for writing) fails with `EBADF`, setting the error flag.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};

use super::errno::{EBADF, EINVAL, EISDIR};
use super::errno_of;
use super::pargz::Convert;
use crate::files::path_of;

/// The size of a stream's read buffer.
const BUFFER: usize = 8192;
/// The size of a stream's write buffer: a block of the file system.
const BLOCK: usize = 4096;

/// What the stream reads from or writes to.
enum Kind {
    /// A file: the read buffer (`buf[start..end]` not yet read) and the bytes written but not
    /// yet passed to the file.
    File {
        file: File,
        buf: Vec<u8>,
        start: usize,
        end: usize,
        wbuf: Vec<u8>,
        /// Whether the write buffer exists (a stream makes it at the first write that needs it).
        wstarted: bool,
        readable: bool,
        writable: bool,
    },
    /// A whole file read into memory at its opening ([`CFile::open_whole`]): `bytes[at..]` not yet read.
    Memory { bytes: Vec<u8>, at: usize },
    /// A directory opened for reading: every read fails with `EISDIR`.
    Dir,
}

/// A C stream ([`CFile::open`]).
pub struct CFile {
    kind: Kind,
    eof: bool,
    error: bool,
    pos: u64,
}

/// The file's access a `fopen` mode string asks for.
struct Mode {
    read: bool,
    write: bool,
    truncate: bool,
    append: bool,
}

fn parse_mode(mode: &[u8]) -> Option<Mode> {
    let plus = mode.contains(&b'+');
    let (read, write, truncate, append) = match mode.first() {
        Some(b'r') => (true, plus, false, false),
        Some(b'w') => (plus, true, true, false),
        Some(b'a') => (plus, true, false, true),
        _ => return None,
    };
    Some(Mode {
        read,
        write,
        truncate,
        append,
    })
}

/// `bytes` passed to the file: the count that went out and the failure's `errno`.
fn write_out(file: &mut File, bytes: &[u8]) -> (usize, Option<i32>) {
    let mut n = 0;
    while n < bytes.len() {
        match file.write(&bytes[n..]) {
            Ok(0) => return (n, Some(super::errno::EIO)),
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return (n, Some(errno_of(&e))),
        }
    }
    (n, None)
}

/// A write through the stream's buffer: what fits is kept; with more bytes the buffer goes out,
/// then the whole blocks of the rest, and the last part is kept. A failure gives the bytes taken
/// before it and its `errno`.
fn put_buffered(
    file: &mut File,
    wbuf: &mut Vec<u8>,
    started: &mut bool,
    bytes: &[u8],
) -> Result<(), (usize, i32)> {
    let room = if *started { BLOCK - wbuf.len() } else { 0 };
    let kept = room.min(bytes.len());
    wbuf.extend_from_slice(&bytes[..kept]);
    let rest = &bytes[kept..];
    if rest.is_empty() {
        return Ok(());
    }
    if !*started {
        wbuf.reserve_exact(BLOCK);
        *started = true;
    }
    let (n, e) = write_out(file, wbuf);
    wbuf.drain(..n);
    if let Some(e) = e {
        return Err((kept, e));
    }
    let whole = rest.len() - rest.len() % BLOCK;
    let (n, e) = write_out(file, &rest[..whole]);
    if let Some(e) = e {
        return Err((kept + n, e));
    }
    wbuf.extend_from_slice(&rest[whole..]);
    Ok(())
}

impl CFile {
    /// `fopen(name, mode)`: the stream, or the failure's `errno` (Linux's numbers: 2 for a missing
    /// file, 13 for a refused one, 20 for a file used as a directory, 36 for a name too long; 22
    /// for a mode that is none of `r`, `w`, `a`).
    pub fn open(name: &[u8], mode: &[u8]) -> Result<CFile, i32> {
        let m = parse_mode(mode).ok_or(EINVAL)?;
        let path = path_of(name);
        let file = if m.write {
            let mut o = OpenOptions::new();
            o.read(m.read)
                .write(true)
                .create(true)
                .truncate(m.truncate)
                .append(m.append);
            o.open(&path).map_err(|e| errno_of(&e))?
        } else {
            #[cfg(not(unix))]
            if std::fs::metadata(&path).is_ok_and(|md| md.is_dir()) {
                return Ok(CFile::with(Kind::Dir));
            }
            let f = File::open(&path).map_err(|e| errno_of(&e))?;
            if f.metadata().is_ok_and(|md| md.is_dir()) {
                return Ok(CFile::with(Kind::Dir));
            }
            f
        };
        Ok(CFile::with(Kind::File {
            file,
            buf: Vec::new(),
            start: 0,
            end: 0,
            wbuf: Vec::new(),
            wstarted: false,
            readable: m.read,
            writable: m.write,
        }))
    }

    /// `fopen(name, "rb")` with the whole file read at once: the same stream to its reader, and the bytes not yet
    /// read are there to look at ([`CFile::rest`]). Where that one read fails, the stream is an ordinary one.
    pub fn open_whole(name: &[u8]) -> Result<CFile, i32> {
        let mut f = CFile::open(name, b"rb")?;
        if let Kind::File { file, .. } = &mut f.kind {
            let size = file.metadata().map_or(0, |m| m.len()) as usize;
            let mut bytes = Vec::with_capacity(size + 1);
            if file.read_to_end(&mut bytes).is_err() {
                return CFile::open(name, b"rb");
            }
            f.kind = Kind::Memory { bytes, at: 0 };
        }
        Ok(f)
    }

    /// The bytes not yet read of a file read whole ([`CFile::open_whole`]; none of another stream).
    pub fn rest(&self) -> &[u8] {
        match &self.kind {
            Kind::Memory { bytes, at } => &bytes[*at..],
            _ => &[],
        }
    }

    /// `n` of the bytes [`CFile::rest`] shows, read (all of them when there are fewer).
    pub fn skip(&mut self, n: usize) {
        if let Kind::Memory { bytes, at } = &mut self.kind {
            let n = n.min(bytes.len() - *at);
            *at += n;
            self.pos += n as u64;
        }
    }

    fn with(kind: Kind) -> CFile {
        CFile {
            kind,
            eof: false,
            error: false,
            pos: 0,
        }
    }

    /// `feof`.
    pub fn feof(&self) -> bool {
        self.eof
    }

    /// A read the system refused: the error flag set, the end not met.
    pub(super) fn refuse(&mut self) {
        self.error = true;
        self.eof = false;
    }

    /// `ferror`.
    pub fn ferror(&self) -> bool {
        self.error
    }

    /// `ftell`: the bytes read or written so far (0 for a directory).
    pub fn ftell(&self) -> i64 {
        self.pos as i64
    }

    /// Whether the stream is a directory opened for reading.
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, Kind::Dir)
    }

    /// The bytes written but not yet passed to the file, passed.
    fn flush_writes(&mut self) -> Result<(), i32> {
        if let Kind::File { file, wbuf, .. } = &mut self.kind
            && !wbuf.is_empty()
        {
            let (n, e) = write_out(file, wbuf);
            // what could not go out stays: the next write tries again
            wbuf.drain(..n);
            if let Some(e) = e {
                return Err(e);
            }
        }
        Ok(())
    }

    /// The buffered bytes not yet read, refilling an empty buffer: their count (0 at the end).
    fn fill(&mut self) -> Result<usize, i32> {
        self.flush_writes()?;
        match &mut self.kind {
            Kind::File {
                file,
                buf,
                start,
                end,
                readable,
                ..
            } => {
                if !*readable {
                    return Err(EBADF);
                }
                if *start < *end {
                    return Ok(*end - *start);
                }
                if buf.is_empty() {
                    buf.resize(BUFFER, 0);
                }
                loop {
                    match file.read(buf) {
                        Ok(n) => {
                            *start = 0;
                            *end = n;
                            return Ok(n);
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                        Err(e) => return Err(errno_of(&e)),
                    }
                }
            }
            Kind::Memory { bytes, at } => Ok(bytes.len() - *at),
            Kind::Dir => Err(EISDIR),
        }
    }

    /// One read of a file whose buffer is empty into `out`; nothing when the buffer holds bytes or
    /// the stream does not read.
    fn read_past_buffer(&mut self, out: &mut [u8]) -> Option<Result<usize, i32>> {
        let Kind::File {
            file,
            start,
            end,
            wbuf,
            readable: true,
            ..
        } = &mut self.kind
        else {
            return None;
        };
        if *start < *end || !wbuf.is_empty() {
            return None;
        }
        loop {
            match file.read(out) {
                Ok(n) => return Some(Ok(n)),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Some(Err(errno_of(&e))),
            }
        }
    }

    /// Reads up to `out.len()` bytes: the bytes got, and the failure's `errno` when a read
    /// failed. The end of the file sets the end-of-file flag, a failure the error flag.
    pub fn read_bytes(&mut self, out: &mut [u8]) -> (usize, Option<i32>) {
        let mut got = 0;
        while got < out.len() {
            // a large read past the buffer's bytes goes straight into the caller's memory
            if out.len() - got >= BUFFER
                && let Some(r) = self.read_past_buffer(&mut out[got..])
            {
                match r {
                    Ok(0) => {
                        self.eof = true;
                        break;
                    }
                    Ok(n) => {
                        got += n;
                        continue;
                    }
                    Err(e) => {
                        self.error = true;
                        self.pos += got as u64;
                        return (got, Some(e));
                    }
                }
            }
            match self.fill() {
                Ok(0) => {
                    self.eof = true;
                    break;
                }
                Ok(_) => {
                    let (from, at) = match &mut self.kind {
                        Kind::File {
                            buf, start, end, ..
                        } => (&buf[..*end], start),
                        Kind::Memory { bytes, at } => (&bytes[..], at),
                        Kind::Dir => unreachable!("a folder does not fill"),
                    };
                    let n = (from.len() - *at).min(out.len() - got);
                    out[got..got + n].copy_from_slice(&from[*at..*at + n]);
                    *at += n;
                    got += n;
                }
                Err(e) => {
                    self.error = true;
                    self.pos += got as u64;
                    return (got, Some(e));
                }
            }
        }
        self.pos += got as u64;
        (got, None)
    }

    /// The stream's next bytes, turned by `convert` into `to` on several threads: `true` when they are all
    /// there; else nothing was read (and `to` holds anything).
    pub(super) fn volume(&mut self, to: &mut [u8], convert: &Convert<'_>, threads: usize) -> bool {
        let Kind::File {
            file,
            wbuf,
            readable: true,
            start,
            end,
            ..
        } = &mut self.kind
        else {
            return false;
        };
        if self.error || !wbuf.is_empty() || !file.metadata().is_ok_and(|m| m.is_file()) {
            return false;
        }
        let Ok(place) = file.stream_position() else {
            return false;
        };
        let n = (to.len() / convert.to * convert.from) as u64;
        let done = super::pargz::plain_volume(file, self.pos, to, convert, threads);
        // a read at a place moves the file's own on some systems
        let next = if done { self.pos + n } else { place };
        if file.seek(SeekFrom::Start(next)).is_err() || !done {
            return false;
        }
        (*start, *end) = (0, 0);
        self.pos = next;
        true
    }

    /// `fread(out, size, nmemb, fp)` into the first `size x nmemb` bytes of `out` (fewer when
    /// `out` is shorter): the count of complete members, and the failure's `errno`. The bytes of
    /// an incomplete member stay in `out`.
    pub fn fread(&mut self, out: &mut [u8], size: usize, nmemb: usize) -> (usize, Option<i32>) {
        let Some(total) = size.checked_mul(nmemb) else {
            return (0, Some(EINVAL));
        };
        if total == 0 {
            return (0, None);
        }
        let n = total.min(out.len());
        let (got, e) = self.read_bytes(&mut out[..n]);
        (got / size, e)
    }

    /// The next byte without reading it (`getc` then `ungetc`): `Ok(None)` at the end of the file
    /// (the end-of-file flag set), `Err` with the failure's `errno` (the error flag set).
    pub fn peek(&mut self) -> Result<Option<u8>, i32> {
        match self.fill() {
            Ok(0) => {
                self.eof = true;
                Ok(None)
            }
            Ok(_) => Ok(Some(match &self.kind {
                Kind::File { buf, start, .. } => buf[*start],
                Kind::Memory { bytes, at } => bytes[*at],
                Kind::Dir => unreachable!("a folder does not fill"),
            })),
            Err(e) => {
                self.error = true;
                Err(e)
            }
        }
    }

    /// The byte [`CFile::peek`] saw, read.
    pub fn advance(&mut self) {
        match &mut self.kind {
            Kind::File { start, end, .. } if *start < *end => {
                *start += 1;
                self.pos += 1;
            }
            Kind::Memory { bytes, at } if *at < bytes.len() => {
                *at += 1;
                self.pos += 1;
            }
            _ => {}
        }
    }

    /// `fgets(s, n, fp)`: at most `n - 1` bytes, through the first newline; `Ok(None)` when the
    /// file holds no byte at all (`NULL`), `Err` when a read failed before any byte.
    pub fn fgets(&mut self, n: usize) -> Result<Option<Vec<u8>>, i32> {
        let mut out = Vec::new();
        if n < 2 {
            return Ok(None);
        }
        while out.len() < n - 1 {
            match self.peek() {
                Ok(Some(c)) => {
                    self.advance();
                    out.push(c);
                    if c == b'\n' {
                        break;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    if out.is_empty() {
                        return Err(e);
                    }
                    break;
                }
            }
        }
        Ok(if out.is_empty() { None } else { Some(out) })
    }

    /// Writes `bytes`: the bytes written, and the failure's `errno` (`EBADF` for a stream not
    /// opened for writing; the error flag set).
    pub fn write_bytes(&mut self, bytes: &[u8]) -> (usize, Option<i32>) {
        let r = match &mut self.kind {
            Kind::File {
                file,
                start,
                end,
                wbuf,
                wstarted,
                writable,
                ..
            } => {
                if !*writable {
                    Err((0, EBADF))
                } else {
                    // the read buffer's unread bytes given back to the file first
                    let back = (*end - *start) as i64;
                    let moved = if back > 0 {
                        file.seek(SeekFrom::Current(-back)).map(|_| ())
                    } else {
                        Ok(())
                    };
                    *start = 0;
                    *end = 0;
                    match moved {
                        Err(e) => Err((0, errno_of(&e))),
                        Ok(()) => put_buffered(file, wbuf, wstarted, bytes),
                    }
                }
            }
            Kind::Memory { .. } | Kind::Dir => Err((0, EBADF)),
        };
        match r {
            Ok(()) => {
                self.pos += bytes.len() as u64;
                (bytes.len(), None)
            }
            Err((n, e)) => {
                self.error = true;
                self.pos += n as u64;
                (n, Some(e))
            }
        }
    }

    /// `fwrite(bytes, size, nmemb, fp)` of the first `size x nmemb` bytes: the count of members
    /// written, and the failure's `errno`.
    pub fn fwrite(&mut self, bytes: &[u8], size: usize, nmemb: usize) -> (usize, Option<i32>) {
        let total = size.saturating_mul(nmemb).min(bytes.len());
        if total == 0 || size == 0 {
            return (0, None);
        }
        let (n, e) = self.write_bytes(&bytes[..total]);
        (n / size, e)
    }

    /// The bytes from the position to the end of the file, read (the end-of-file flag set), and
    /// the failure's `errno` when a read failed (the bytes before it kept).
    pub fn read_rest(&mut self) -> (Vec<u8>, Option<i32>) {
        let mut out = Vec::new();
        let mut chunk = vec![0u8; BUFFER];
        loop {
            let (got, e) = self.read_bytes(&mut chunk);
            out.extend_from_slice(&chunk[..got]);
            if e.is_some() || got < chunk.len() {
                return (out, e);
            }
        }
    }

    /// Moves a file's stream to `pos` (its buffers dropped; the end-of-file flag as given): what
    /// a reader that looked ahead leaves (`ungetc`'s place).
    pub fn reposition(&mut self, pos: u64, eof: bool) -> Result<(), i32> {
        self.flush_writes()?;
        if let Kind::File {
            file, start, end, ..
        } = &mut self.kind
        {
            file.seek(SeekFrom::Start(pos)).map_err(|e| errno_of(&e))?;
            *start = 0;
            *end = 0;
            self.pos = pos;
        } else if let Kind::Memory { bytes, at } = &mut self.kind {
            *at = (pos as usize).min(bytes.len());
            self.pos = *at as u64;
        }
        self.eof = eof;
        Ok(())
    }

    /// `fflush`: the bytes written passed to the file.
    pub fn fflush(&mut self) -> Result<(), i32> {
        let r = self.flush_writes();
        if r.is_err() {
            self.error = true;
        }
        r
    }

    /// `fclose`: the bytes written passed to the file; the failure's `errno`.
    pub fn close(mut self) -> Result<(), i32> {
        self.flush_writes()
    }
}

impl Drop for CFile {
    fn drop(&mut self) {
        let _ = self.flush_writes();
    }
}
