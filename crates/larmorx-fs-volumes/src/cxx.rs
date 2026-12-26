// SPDX-License-Identifier: Apache-2.0
//! Reading text as a C++ input stream does (`specs/lta_convert.md` §7): `>>` of a `float` and of a
//! word, the end of the stream and its failures.

use larmorx_core::cscan::is_c_space;

/// A file's bytes read through C++'s `>>`.
#[derive(Clone, Debug)]
pub struct Stream<'a> {
    text: &'a [u8],
    at: usize,
    /// A read met the end of the file.
    ended: bool,
    /// A read failed: every later one takes nothing.
    failed: bool,
    /// A number was beyond a `float`'s range or lost below it: C sets `errno` to `ERANGE`.
    out_of_range: bool,
}

impl<'a> Stream<'a> {
    pub fn new(text: &'a [u8]) -> Self {
        Self {
            text,
            at: 0,
            ended: false,
            failed: false,
            out_of_range: false,
        }
    }

    /// `eof()`.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// `fail()`.
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// The `errno` the numbers read leave, when they leave one.
    pub fn errno(&self) -> Option<i32> {
        const OUT_OF_RANGE: i32 = 34;
        self.out_of_range.then_some(OUT_OF_RANGE)
    }

    /// Whether nothing but white space and lines that start with `#` is left.
    pub fn only_comments_left(&self) -> bool {
        let mut lines = self.text[self.at..].split(|&c| c == b'\n');
        lines.all(|line| {
            let start = line.iter().position(|&c| !is_c_space(c));
            start.is_none_or(|s| line[s] == b'#')
        })
    }

    fn next(&mut self) -> Option<u8> {
        let c = self.text.get(self.at).copied();
        self.ended |= c.is_none();
        c
    }

    /// The start of every read: white space skipped; false when the stream cannot be read.
    fn begin(&mut self) -> bool {
        if !self.ended && !self.failed {
            while self.next().is_some_and(is_c_space) {
                self.at += 1;
            }
        }
        self.failed |= self.ended;
        !self.failed
    }

    /// The text of a number, as far as C++ takes it; none where there is nothing to read.
    fn number(&mut self) -> Option<String> {
        if !self.begin() {
            return None;
        }
        let mut number = String::new();
        let (mut digits, mut point, mut exponent) = (false, false, false);
        while let Some(c) = self.next() {
            let sign = number.is_empty() || number.ends_with('e');
            match c {
                b'0'..=b'9' => digits = true,
                b'+' | b'-' if sign => {}
                b'.' if !point && !exponent => point = true,
                b'e' | b'E' if digits && !exponent => exponent = true,
                _ => break,
            }
            number.push(char::from(c.to_ascii_lowercase()));
            self.at += 1;
        }
        Some(number)
    }

    /// `stream >> to` of a `float`: whether it read one. The variable is left alone where there is
    /// nothing to read, 0 after text that is no number, the largest `float` beyond the range.
    pub fn float(&mut self, to: &mut f32) -> bool {
        let Some(number) = self.number() else {
            return false;
        };
        let read = number.parse::<f32>();
        if let (Ok(v), Ok(exact)) = (&read, number.parse::<f64>()) {
            let mantissa = number.split('e').next().unwrap_or_default();
            let zero = !mantissa.bytes().any(|c| (b'1'..=b'9').contains(&c));
            let small = v.abs() < f32::MIN_POSITIVE && f64::from(*v) != exact;
            self.out_of_range |= v.is_infinite() || (small || *v == 0.0) && !zero;
        }
        self.failed = !read.as_ref().is_ok_and(|v| v.is_finite());
        *to = read.map_or(0.0, |v| v.clamp(-f32::MAX, f32::MAX));
        !self.failed
    }

    /// The same of a `double`.
    pub fn double(&mut self, to: &mut f64) -> bool {
        let Some(number) = self.number() else {
            return false;
        };
        let read = number.parse::<f64>();
        self.failed = !read.as_ref().is_ok_and(|v| v.is_finite());
        *to = read.map_or(0.0, |v| v.clamp(-f64::MAX, f64::MAX));
        !self.failed
    }

    /// `stream >> to` of a word, which stays as it was where there is none.
    pub fn word(&mut self, to: &mut Vec<u8>) {
        if self.begin() {
            to.clear();
            while let Some(c) = self.next().filter(|&c| !is_c_space(c)) {
                to.push(c);
                self.at += 1;
            }
        }
    }

    /// `getline(stream, to)` while the next character is `#`.
    pub fn skip_comments(&mut self, to: &mut Vec<u8>) {
        while !self.failed && !self.ended && self.next() == Some(b'#') {
            let rest = &self.text[self.at..];
            let end = rest.iter().position(|&c| c == b'\n');
            to.clear();
            to.extend_from_slice(&rest[..end.unwrap_or(rest.len())]);
            self.at += end.map_or(rest.len(), |e| e + 1);
            self.ended = end.is_none();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_a_stream_reads_them() {
        let mut s = Stream::new(b" 1.5 -.25e1,3 1e50");
        let mut v = 9.0;
        assert!(s.float(&mut v) && v == 1.5 && s.float(&mut v) && v == -2.5);
        // the comma is no number: 0, and nothing after it
        assert!(!s.float(&mut v) && v == 0.0 && !s.ended());
        v = 7.0;
        assert!(!s.float(&mut v) && v == 7.0);
        let one = |t: &str| {
            let mut v = 9.0;
            let mut s = Stream::new(t.as_bytes());
            (s.float(&mut v), v, s.ended())
        };
        assert_eq!(one("1e"), (false, 0.0, true));
        assert_eq!(one("-1e50 "), (false, -f32::MAX, false));
        assert_eq!(one(" \n"), (false, 9.0, true));
        assert_eq!(one("e1"), (false, 0.0, false));
        assert_eq!(one("1-2"), (true, 1.0, false));
    }

    #[test]
    fn words_comments_and_the_end() {
        let mut s = Stream::new(b"#a b\n#c\n one\ttwo\n");
        let mut w = b"none".to_vec();
        s.skip_comments(&mut w);
        assert_eq!(w, b"#c");
        s.word(&mut w);
        assert_eq!(w, b"one");
        s.word(&mut w);
        assert!(w == b"two" && !s.ended() && s.only_comments_left());
        s.word(&mut w);
        assert!(w == b"two" && s.ended() && s.failed());
    }
}
