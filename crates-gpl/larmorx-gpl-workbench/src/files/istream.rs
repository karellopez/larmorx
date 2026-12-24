// SPDX-License-Identifier: GPL-3.0-or-later
// Part of larmorx-gpl (GNU GPL; see crates-gpl/LICENSE). Copyright 2026 Karel Lopez Vilaret.
//! Numbers as a C++ stream reads them from a text (`std::istream >> x`, libstdc++ in the C locale):
//! blanks are skipped, the longest run of characters that can belong to a number is taken, and it
//! must be a number as a whole. `inf`, `nan` and hexadecimal numbers are none.

use larmorx_core::cscan::{is_c_space, strtod, strtof};

/// A text being read. Once a number fails, every later one does, as with a stream.
#[derive(Debug)]
pub struct Scanner<'a> {
    text: &'a [u8],
    at: usize,
    failed: bool,
    /// The last number's characters.
    token: Vec<u8>,
}

impl<'a> Scanner<'a> {
    /// A stream at the beginning of `text`.
    pub fn new(text: &'a [u8]) -> Scanner<'a> {
        Scanner {
            text,
            at: 0,
            failed: false,
            token: Vec::new(),
        }
    }

    /// Whether the text is used up.
    pub fn at_end(&self) -> bool {
        self.at >= self.text.len()
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn skip_blanks(&mut self) -> bool {
        while self.peek().is_some_and(is_c_space) {
            self.at += 1;
        }
        self.failed |= self.at >= self.text.len();
        !self.failed
    }

    /// `_M_extract_float`: the characters of a number, zeros at the front once.
    fn float_token(&mut self) -> bool {
        self.token.clear();
        if self.failed || !self.skip_blanks() {
            return false;
        }
        if let Some(c @ (b'+' | b'-')) = self.peek() {
            self.token.push(c);
            self.at += 1;
        }
        let mut mantissa = false;
        while self.peek() == Some(b'0') {
            if !mantissa {
                self.token.push(b'0');
                mantissa = true;
            }
            self.at += 1;
        }
        let (mut point, mut exponent) = (false, false);
        while let Some(c) = self.peek() {
            match c {
                b'0'..=b'9' => mantissa = true,
                b'.' if !point && !exponent => point = true,
                b'e' | b'E' if !exponent && mantissa => {
                    exponent = true;
                    self.token.push(b'e');
                    self.at += 1;
                    if let Some(s @ (b'+' | b'-')) = self.peek() {
                        self.token.push(s);
                        self.at += 1;
                    }
                    continue;
                }
                _ => break,
            }
            self.token.push(c);
            self.at += 1;
        }
        true
    }

    /// The next `float`; a number too large for it is a failure.
    pub fn f32(&mut self) -> Option<f32> {
        if self.float_token() {
            let (v, used) = strtof(&self.token);
            if used == self.token.len() && used > 0 && v.is_finite() {
                return Some(v);
            }
        }
        self.failed = true;
        None
    }

    /// The next `double`; a number too large for it is a failure.
    pub fn f64(&mut self) -> Option<f64> {
        if self.float_token() {
            let (v, used) = strtod(&self.token);
            if used == self.token.len() && used > 0 && v.is_finite() {
                return Some(v);
            }
        }
        self.failed = true;
        None
    }

    /// The next `int`: a sign and digits, whatever follows them.
    pub fn i32(&mut self) -> Option<i32> {
        if !self.failed && self.skip_blanks() {
            let negative = match self.peek() {
                Some(b'-') => {
                    self.at += 1;
                    true
                }
                Some(b'+') => {
                    self.at += 1;
                    false
                }
                _ => false,
            };
            let mut v = 0i64;
            let mut any = false;
            while let Some(c @ b'0'..=b'9') = self.peek() {
                any = true;
                v = (v * 10 + i64::from(c - b'0')).min(1 << 40);
                self.at += 1;
            }
            let v = if negative { -v } else { v };
            if any && let Ok(v) = i32::try_from(v) {
                return Some(v);
            }
        }
        self.failed = true;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        let mut s = Scanner::new(b" 1.5.25 -00.5e-1\n+7 1E2x");
        assert_eq!(s.f32(), Some(1.5));
        assert_eq!(s.f32(), Some(0.25));
        assert_eq!(s.f32(), Some(-0.05));
        assert_eq!(s.f32(), Some(7.0));
        assert_eq!(s.f64(), Some(100.0));
        assert_eq!(s.f32(), None);
        for bad in ["nan", "inf", "1e", ".", "-", "1e39", "0x10 2"] {
            let mut s = Scanner::new(bad.as_bytes());
            let first = s.f32();
            assert!(
                first.is_none() || (bad == "0x10 2" && s.f32().is_none()),
                "{bad}"
            );
        }
        let mut s = Scanner::new(b"12.5 3");
        assert_eq!((s.i32(), s.i32(), s.i32()), (Some(12), None, None));
        let mut s = Scanner::new(b"-2147483648 2147483648");
        assert_eq!((s.i32(), s.i32()), (Some(i32::MIN), None));
    }
}
