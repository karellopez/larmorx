// SPDX-License-Identifier: Apache-2.0
//! `std::istream` as ITK's readers use it: single characters, `getline` with a buffer's size,
//! and `operator>>` of numbers (libstdc++'s `num_get` in the C locale).

/// A binary input stream over bytes already read.
#[derive(Clone, Debug)]
pub(super) struct IStream<'a> {
    pub bytes: &'a [u8],
    pub pos: usize,
    pub eof: bool,
    pub fail: bool,
}

impl<'a> IStream<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        IStream {
            bytes,
            pos: 0,
            eof: false,
            fail: false,
        }
    }

    pub fn good(&self) -> bool {
        !self.eof && !self.fail
    }

    pub fn clear(&mut self) {
        self.eof = false;
        self.fail = false;
    }

    /// `get()`: the next byte, or `None` (end of file: `eof` and `fail` set).
    pub fn get(&mut self) -> Option<u8> {
        if !self.good() {
            self.fail = true;
            return None;
        }
        match self.bytes.get(self.pos) {
            Some(&b) => {
                self.pos += 1;
                Some(b)
            }
            None => {
                self.eof = true;
                self.fail = true;
                None
            }
        }
    }

    /// `putback` of the byte just read.
    pub fn unget(&mut self) {
        self.eof = false;
        self.pos -= 1;
    }

    /// `getline(buffer, size)`: up to `size − 1` characters before the line's end; `fail` when
    /// the line is longer or nothing could be read.
    pub fn getline(&mut self, size: usize) -> Vec<u8> {
        let mut out = Vec::new();
        if !self.good() {
            self.fail = true;
            return out;
        }
        loop {
            match self.bytes.get(self.pos) {
                None => {
                    self.eof = true;
                    if out.is_empty() {
                        self.fail = true;
                    }
                    return out;
                }
                Some(b'\n') => {
                    self.pos += 1;
                    return out;
                }
                Some(&b) => {
                    if out.len() + 1 >= size {
                        self.fail = true;
                        return out;
                    }
                    out.push(b);
                    self.pos += 1;
                }
            }
        }
    }

    /// `std::getline(stream, string)`.
    pub fn line(&mut self) -> Vec<u8> {
        self.getline(usize::MAX)
    }

    fn sentry(&mut self) -> bool {
        if !self.good() {
            self.fail = true;
            return false;
        }
        while let Some(b) = self.bytes.get(self.pos) {
            if !is_space(*b) {
                return true;
            }
            self.pos += 1;
        }
        self.eof = true;
        self.fail = true;
        false
    }

    /// The characters `num_get` takes for a floating-point number: a sign, digits, one point,
    /// an exponent's letter after a digit with its sign.
    fn float_characters(&mut self) -> &'a [u8] {
        let start = self.pos;
        let at = |p: usize| self.bytes.get(p).copied();
        let mut p = start;
        if matches!(at(p), Some(b'+' | b'-')) {
            p += 1;
        }
        let (mut point, mut exponent, mut digits) = (false, false, false);
        while let Some(b) = at(p) {
            match b {
                b'0'..=b'9' => digits = true,
                b'.' if !point && !exponent => point = true,
                b'e' | b'E' if !exponent && digits => {
                    exponent = true;
                    if matches!(at(p + 1), Some(b'+' | b'-')) {
                        p += 1;
                    }
                }
                _ => break,
            }
            p += 1;
        }
        if p >= self.bytes.len() {
            self.eof = true;
        }
        self.pos = p;
        &self.bytes[start..p]
    }

    /// `stream >> double`: 0 and `fail` where no number stands.
    pub fn read_f64(&mut self) -> f64 {
        if !self.sentry() {
            return 0.0;
        }
        let word = self.float_characters();
        let (v, used) = larmorx_core::cscan::strtod(word);
        if used == 0 || used != word.len() {
            self.fail = true;
            return 0.0;
        }
        if v.is_infinite() {
            self.fail = true;
            return if v > 0.0 { f64::MAX } else { -f64::MAX };
        }
        v
    }

    /// `stream >> std::ws >> double`: `None` where the stream has ended, which leaves the number
    /// as it was.
    pub fn next_f64(&mut self) -> Option<f64> {
        self.sentry().then(|| self.read_f64())
    }

    /// `stream >> char`: the next one that is no space.
    pub fn next_character(&mut self) -> Option<u8> {
        if self.sentry() { self.get() } else { None }
    }

    /// `stream >> float`.
    pub fn read_f32(&mut self) -> f32 {
        if !self.sentry() {
            return 0.0;
        }
        let word = self.float_characters();
        let (v, used) = larmorx_core::cscan::strtof(word);
        if used == 0 || used != word.len() {
            self.fail = true;
            return 0.0;
        }
        if v.is_infinite() {
            self.fail = true;
            return if v > 0.0 { f32::MAX } else { -f32::MAX };
        }
        v
    }

    /// `stream >> i64` (and, bounded, the narrower types): decimal digits after an optional
    /// sign; the bound and `fail` for a number outside `min..=max`.
    pub fn read_int(&mut self, min: i128, max: i128) -> i128 {
        if !self.sentry() {
            return 0;
        }
        let mut negative = false;
        if let Some(b @ (b'+' | b'-')) = self.bytes.get(self.pos) {
            negative = *b == b'-';
            self.pos += 1;
        }
        let start = self.pos;
        let mut v: i128 = 0;
        while let Some(b @ b'0'..=b'9') = self.bytes.get(self.pos) {
            v = (v * 10 + i128::from(b - b'0')).min(1 << 80);
            self.pos += 1;
        }
        if self.pos >= self.bytes.len() {
            self.eof = true;
        }
        if self.pos == start {
            self.fail = true;
            return 0;
        }
        if negative {
            v = -v;
        }
        if v < min || v > max {
            self.fail = true;
            return v.clamp(min, max);
        }
        v
    }

    /// `stream >> std::string`: the next word.
    pub fn word(&mut self) -> Vec<u8> {
        if !self.sentry() {
            return Vec::new();
        }
        let start = self.pos;
        while self.bytes.get(self.pos).is_some_and(|b| !is_space(*b)) {
            self.pos += 1;
        }
        if self.pos >= self.bytes.len() {
            self.eof = true;
        }
        self.bytes[start..self.pos].to_vec()
    }
}

/// C's `isspace` in the C locale.
pub(super) fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_num_get_reads_them() {
        let mut s = IStream::new(b" 1.5 -2e-3x 7");
        assert_eq!(s.read_f64(), 1.5);
        assert_eq!(s.read_f64(), -2e-3);
        assert!(s.good());
        assert_eq!(s.read_f64(), 0.0);
        assert!(s.fail);
        let mut s = IStream::new(b"300 nan");
        assert_eq!(s.read_int(-128, 127), 127);
        assert!(s.fail);
        s.clear();
        assert_eq!(s.read_f64(), 0.0);
        assert!(s.fail);
    }

    #[test]
    fn lines_with_a_limit() {
        let mut s = IStream::new(b"abcdef\ngh");
        assert_eq!(s.getline(4), b"abc");
        assert!(s.fail);
        s.clear();
        assert_eq!(s.getline(100), b"def");
        assert_eq!(s.line(), b"gh");
        assert!(s.eof && !s.fail);
        assert!(s.line().is_empty() && s.fail);
    }
}
