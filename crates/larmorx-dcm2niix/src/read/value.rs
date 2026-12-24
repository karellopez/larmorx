// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! An element's value, read from the file when it is asked for.

use larmorx_core::cscan::{strtod, strtol10};

use super::window::Window;
use crate::text::{ROOM, ROOM_LARGE, Text, element_text};

pub(crate) struct Value<'a> {
    pub window: &'a mut Window,
    /// Where it begins in the file.
    pub at: u64,
    /// The length the reader takes it for.
    pub len: u32,
    pub little: bool,
    /// Whether the defects are corrected.
    pub fix: bool,
}

/// `atoi`.
pub(crate) fn atoi(s: &[u8]) -> i32 {
    strtol10(s).0 as i32
}

/// `atof`.
pub(crate) fn atof(s: &[u8]) -> f64 {
    strtod(s).0
}

/// The numbers of `bytes` (the value, then the byte that follows it in the file), separated by
/// blanks, `/` or `\`, into `out[1..]`; a place without a number stays as it was. After a blank
/// before a separator, or two separators in a row, the original reads the next number as 0
/// (DCM-23), as this does unless `fix`. Whether that makes a difference.
pub(crate) fn numbers(bytes: &[u8], out: &mut [f32], fix: bool) -> bool {
    let mut other = out.to_vec();
    place_numbers(bytes, &mut other, !fix);
    place_numbers(bytes, out, fix);
    out.iter()
        .zip(&other)
        .any(|(a, b)| a.to_bits() != b.to_bits())
}

fn place_numbers(bytes: &[u8], out: &mut [f32], fix: bool) {
    let separates = |c: u8| matches!(c, b'/' | b'\\');
    let n = bytes.len() - 1;
    let (mut found, mut start, mut digits, mut after_blank) = (0, 0, false, false);
    if n < 1 {
        return;
    }
    for (i, &c) in bytes.iter().enumerate() {
        digits |= c.is_ascii_digit();
        if !digits || !(i == n || c == b' ' || separates(c)) {
            continue;
        }
        if found + 1 < out.len() {
            found += 1;
            let as_read = &bytes[start..i];
            if fix {
                // One separator after a blank is the last number's own; others leave a place empty.
                let begins = as_read.iter().position(|&c| !(c == b' ' || separates(c)));
                let (before, number) = as_read.split_at(begins.unwrap_or(0));
                let separators = before.iter().filter(|&&c| separates(c)).count();
                found += separators.saturating_sub(usize::from(after_blank));
                if let Some(place) = out.get_mut(found) {
                    *place = atof(number) as f32;
                }
            } else {
                out[found] = atof(as_read) as f32;
            }
            digits = false;
        }
        start = i + 1;
        after_blank = c == b' ';
    }
}

impl Value<'_> {
    /// `n` bytes at `offset`, whatever the value's length (what follows it in the file, zeros after
    /// its end).
    pub fn peek(&mut self, offset: u64, n: usize) -> &[u8] {
        let at = self.at + offset;
        self.window.crossed |= at + n as u64 > self.window.len();
        self.window.at(at, n)
    }

    pub fn byte(&mut self, offset: u64) -> u8 {
        self.peek(offset, 1)[0]
    }

    /// `toupper` of a byte.
    pub fn upper(&mut self, offset: u64) -> u8 {
        self.byte(offset).to_ascii_uppercase()
    }

    /// The value (as much of it as the file holds).
    pub fn bytes(&mut self) -> &[u8] {
        let n = self.window.held(self.at, u64::from(self.len));
        self.window.at(self.at, n)
    }

    fn cut(&mut self, room: usize) -> Option<Text> {
        let held = self.window.held(self.at, u64::from(self.len));
        let n = held.min(room + 1);
        // A length above the range of an `int` is no length.
        let len = i32::try_from(self.len).unwrap_or(0) as usize;
        element_text(self.window.at(self.at, n), len, room)
    }

    /// The value as text; an empty element leaves `text` as it is.
    pub fn text_into(&mut self, text: &mut Text) {
        if let Some(t) = self.cut(ROOM) {
            *text = t;
        }
    }

    pub fn large_text_into(&mut self, text: &mut Text) {
        if let Some(t) = self.cut(ROOM_LARGE) {
            *text = t;
        }
    }

    pub fn text(&mut self) -> Text {
        self.cut(ROOM).unwrap_or_default()
    }

    /// A whole number of two bytes, or of four where the value is longer than three.
    pub fn int(&mut self) -> i32 {
        self.int_of(self.len as i32)
    }

    pub fn int_of(&mut self, len: i32) -> i32 {
        let little = self.little;
        if len <= 3 {
            let b = self.peek(0, 2);
            let two = [b[0], b[1]];
            i32::from(if little {
                u16::from_le_bytes(two)
            } else {
                u16::from_be_bytes(two)
            })
        } else {
            let b = self.peek(0, 4);
            let four = [b[0], b[1], b[2], b[3]];
            if little {
                i32::from_le_bytes(four)
            } else {
                i32::from_be_bytes(four)
            }
        }
    }

    /// A signed whole number of two bytes.
    pub fn short(&mut self) -> i16 {
        self.int_of(2) as i16
    }

    /// A number of four bytes (0 from a shorter value).
    pub fn f32(&mut self) -> f32 {
        if (self.len as i32) < 4 {
            0.0
        } else {
            self.f32_at(0)
        }
    }

    fn f32_at(&mut self, offset: u64) -> f32 {
        let little = self.little;
        let b = self.peek(offset, 4);
        let four = [b[0], b[1], b[2], b[3]];
        f32::from_bits(if little {
            u32::from_le_bytes(four)
        } else {
            u32::from_be_bytes(four)
        })
    }

    /// A number of eight bytes (0 from a shorter value).
    pub fn f64(&mut self) -> f64 {
        if self.len < 8 { 0.0 } else { self.f64_at(0) }
    }

    pub fn f64_at(&mut self, offset: u64) -> f64 {
        let little = self.little;
        let mut b = [0; 8];
        b.copy_from_slice(self.peek(offset, 8));
        f64::from_bits(if little {
            u64::from_le_bytes(b)
        } else {
            u64::from_be_bytes(b)
        })
    }

    /// `N` numbers of eight bytes in a value cut into `N` equal parts.
    pub fn doubles<const N: usize>(&mut self) -> [f32; N] {
        let part = self.len / N as u32;
        std::array::from_fn(|i| {
            if part < 8 {
                0.0
            } else {
                self.f64_at(i as u64 * u64::from(part)) as f32
            }
        })
    }

    pub fn floats(&mut self, n: usize) -> Vec<f32> {
        (0..n).map(|i| self.f32_at(i as u64 * 4)).collect()
    }

    /// A whole number written as text.
    pub fn text_int(&mut self) -> i32 {
        atoi(self.bytes())
    }

    /// A number written as text.
    pub fn text_f64(&mut self) -> f64 {
        atof(self.bytes())
    }

    pub fn text_f32(&mut self) -> f32 {
        self.text_f64() as f32
    }

    /// Numbers written as text into `out[1..]`.
    pub fn text_numbers(&mut self, out: &mut [f32]) {
        if (self.len as i32) < 1 {
            return;
        }
        let n = self.window.held(self.at, u64::from(self.len));
        let misread = numbers(self.window.at(self.at, n + 1), out, self.fix);
        self.window.misread |= misread;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str, n: usize) -> Vec<f32> {
        let mut out = vec![-9.0; n + 1];
        numbers(format!("{s}\0").as_bytes(), &mut out, true);
        out[1..].to_vec()
    }

    #[test]
    fn numbers_as_text() {
        assert_eq!(read("1.5\\-2\\3e1", 3), [1.5, -2.0, 30.0]);
        assert_eq!(read(" 1.5 \\ -2 ", 3), [1.5, -2.0, -9.0]);
        let mut as_the_original = [-9.0; 4];
        assert!(numbers(b" 1.5 \\ -2 \0", &mut as_the_original, false));
        assert_eq!(as_the_original[1..], [1.5, 0.0, -9.0]);
        assert_eq!(read("0.5/0.25/7", 2), [0.5, 0.25]);
        assert_eq!(read("1\\\\2", 3), [1.0, -9.0, 2.0]);
        assert_eq!(read("1 \\ \\2", 3), [1.0, -9.0, 2.0]);
        assert_eq!(read("1 2  3", 3), [1.0, 2.0, 3.0]);
        assert_eq!(read("none", 2), [-9.0, -9.0]);
        assert_eq!(atoi(b" 12abc"), 12);
        assert_eq!(atoi(b"4294967297"), 1);
    }
}
