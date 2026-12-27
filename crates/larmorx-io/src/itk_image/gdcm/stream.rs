// SPDX-License-Identifier: Apache-2.0
//! `std::istream` as GDCM's parser uses it: blocks of bytes, seeking, and the three state bits,
//! which decide how a broken file is read.

use std::borrow::Cow;

/// What GDCM throws while it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// `gdcm::ParseException` with the element it stopped at.
    Parse {
        tag: super::vr::Tag,
        vr: super::vr::Vr,
        undefined: bool,
    },
    /// `gdcm::Exception` with its description.
    Gdcm(&'static str),
    /// Anything else (`throw "..."`, `gdcmAssertAlwaysMacro`): only `catch(...)` takes it.
    Other,
}

impl Fault {
    /// Whether `catch( gdcm::Exception & )` and `catch( std::exception & )` take it.
    pub fn is_exception(self) -> bool {
        !matches!(self, Fault::Other)
    }

    /// `throw ex` of a caught `gdcm::Exception &`: a parse exception loses its element.
    pub fn sliced(self) -> Self {
        match self {
            Fault::Parse { .. } => Fault::Gdcm("None"),
            other => other,
        }
    }
}

pub(super) type Parsed<T> = Result<T, Fault>;

/// A binary input stream over bytes in memory.
#[derive(Clone, Debug)]
pub(super) struct Stream<'a> {
    bytes: &'a [u8],
    pos: usize,
    eof: bool,
    fail: bool,
    /// A `std::stringstream`: positions beyond its end are refused, as a file's are not.
    bounded: bool,
    /// The pixels stood beyond the file's end.
    pub cut: bool,
}

impl<'a> Stream<'a> {
    pub fn file(bytes: &'a [u8]) -> Self {
        Stream {
            bytes,
            pos: 0,
            eof: false,
            fail: false,
            bounded: false,
            cut: false,
        }
    }

    pub fn string(bytes: &'a [u8]) -> Self {
        Stream {
            bounded: true,
            ..Self::file(bytes)
        }
    }

    pub fn good(&self) -> bool {
        !self.eof && !self.fail
    }

    pub fn eof(&self) -> bool {
        self.eof
    }

    /// `operator bool`.
    pub fn ok(&self) -> bool {
        !self.fail
    }

    pub fn clear(&mut self) {
        self.eof = false;
        self.fail = false;
    }

    /// `setstate( std::ios::eofbit )`.
    pub fn set_eof(&mut self) {
        self.eof = true;
    }

    /// `read(buffer, n)`: the bytes read, fewer than `n` at the end (`eof` and `fail` set).
    pub fn read(&mut self, n: usize) -> &'a [u8] {
        if !self.good() {
            self.fail = true;
            return &[];
        }
        let start = self.pos.min(self.bytes.len());
        let end = start.saturating_add(n).min(self.bytes.len());
        if end - start < n {
            self.eof = true;
            self.fail = true;
        }
        self.pos = end.max(self.pos);
        &self.bytes[start..end]
    }

    /// The next `N` bytes; zeros in the place of those the file does not hold.
    pub fn array<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0; N];
        let got = self.read(N);
        out[..got.len()].copy_from_slice(got);
        out
    }

    /// `ignore(n)`.
    pub fn ignore(&mut self, n: usize) {
        if !self.good() {
            self.fail = true;
            return;
        }
        if self.bytes.len().saturating_sub(self.pos) < n {
            self.pos = self.bytes.len();
            self.eof = true;
        } else {
            self.pos += n;
        }
    }

    /// `tellg()`: −1 on a failed stream.
    pub fn tell(&self) -> i64 {
        if self.fail { -1 } else { self.pos as i64 }
    }

    /// `seekg(position, std::ios::beg)`.
    pub fn seek(&mut self, position: i64) {
        self.eof = false;
        if self.fail {
            return;
        }
        if position < 0 || (self.bounded && position as usize > self.bytes.len()) {
            self.fail = true;
        } else {
            self.pos = position as usize;
        }
    }

    /// `seekg(offset, std::ios::cur)`.
    pub fn skip(&mut self, offset: i64) {
        let at = self.pos as i64;
        self.seek(at.saturating_add(offset));
    }

    /// The bytes from here to the end.
    pub fn rest(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    /// The bytes from here to the end themselves.
    pub fn tail(&self) -> &'a [u8] {
        &self.bytes[self.pos.min(self.bytes.len())..]
    }
}

/// A value of `length` bytes: what the stream gives, then zeros (`std::vector::resize`).
pub(super) fn padded(got: &[u8], length: usize) -> Cow<'_, [u8]> {
    if got.len() == length {
        return Cow::Borrowed(got);
    }
    // Fresh zeros: a damaged length of gigabytes then takes no memory until it is used.
    let mut v = vec![0; length];
    let n = got.len().min(length);
    v[..n].copy_from_slice(&got[..n]);
    Cow::Owned(v)
}
