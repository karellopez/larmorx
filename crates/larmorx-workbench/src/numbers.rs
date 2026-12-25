// SPDX-License-Identifier: Apache-2.0
//! Numbers in texts, read by the two sets of rules that Workbench's files show (observed).

use larmorx_core::cscan;

/// A whole text as a number of C's syntax without blanks inside, `nan` and `inf` included; blanks
/// around it do not count.
fn whole(text: &str, parse: impl Fn(&[u8]) -> usize) -> Option<()> {
    let t = text.trim();
    let plain = t
        .bytes()
        .all(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.' | b'e' | b'E'));
    let word = t.trim_start_matches(['+', '-']);
    let named = ["nan", "inf"].iter().any(|w| word.eq_ignore_ascii_case(w));
    ((plain || named) && !t.is_empty() && parse(t.as_bytes()) == t.len()).then_some(())
}

/// A whole text as an `f32`; `None`: it is none, or too large for one.
pub fn to_f32(text: &str) -> Option<f32> {
    whole(text, |t| cscan::strtof(t).1)?;
    let v = cscan::strtof(text.trim().as_bytes()).0;
    (v.is_finite() || !text.contains(|c: char| c.is_ascii_digit())).then_some(v)
}

/// A whole text as an `f64`; `None`: it is none, or too large for one.
pub fn to_f64(text: &str) -> Option<f64> {
    whole(text, |t| cscan::strtod(t).1)?;
    let v = cscan::strtod(text.trim().as_bytes()).0;
    (v.is_finite() || !text.contains(|c: char| c.is_ascii_digit())).then_some(v)
}

/// A whole text as a whole number of 64 bits.
pub fn to_i64(text: &str) -> Option<i64> {
    let t = text.trim();
    let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
    (!digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit())).then_some(())?;
    t.parse().ok()
}

/// A whole text as a whole number of 32 bits.
pub fn to_i32(text: &str) -> Option<i32> {
    to_i64(text)?.try_into().ok()
}

/// Numbers one after the other, separated by white space, as a stream of C++ reads them: decimal
/// numbers alone (no `nan`, `inf` or `0x`), each as far as it goes; what follows it begins the next.
pub struct Stream<'a> {
    text: &'a [u8],
}

impl<'a> Stream<'a> {
    pub fn new(text: &'a [u8]) -> Stream<'a> {
        Stream { text }
    }

    /// Passes over white space; whether something is left.
    pub fn more(&mut self) -> bool {
        self.text = self.text.trim_ascii_start();
        // (a vertical tab is white space for C++ too)
        while let Some(r) = self.text.strip_prefix(b"\x0b") {
            self.text = r.trim_ascii_start();
        }
        !self.text.is_empty()
    }

    /// The characters a number is made of, taken off the text: a sign, digits with a point, an exponent.
    /// `None`: they are no number.
    fn number(&mut self, real: bool) -> Option<&'a [u8]> {
        self.more();
        let t = self.text;
        let mut n = usize::from(matches!(t.first(), Some(b'+' | b'-')));
        let digits = |from: usize| t[from..].iter().take_while(|c| c.is_ascii_digit()).count();
        let mut mantissa = digits(n);
        n += mantissa;
        if real && t.get(n) == Some(&b'.') {
            n += 1;
            let more = digits(n);
            mantissa += more;
            n += more;
        }
        let mut good = mantissa > 0;
        if real && good && matches!(t.get(n), Some(b'e' | b'E')) {
            n += 1;
            n += usize::from(matches!(t.get(n), Some(b'+' | b'-')));
            let more = digits(n);
            good = more > 0;
            n += more;
        }
        self.text = &t[n..];
        good.then_some(&t[..n])
    }

    /// The next number; `None`: there is none, or it does not fit.
    pub fn f32(&mut self) -> Option<f32> {
        let n = self.number(true)?;
        Some(cscan::strtof(n).0).filter(|v| v.is_finite())
    }

    /// The next whole number.
    pub fn i64(&mut self) -> Option<i64> {
        let n = self.number(false)?;
        std::str::from_utf8(n).ok()?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_texts() {
        assert_eq!(to_f32(" 1.50 "), Some(1.5));
        assert_eq!(to_f32("1,5"), None);
        assert_eq!(to_f32("0x10"), None);
        assert_eq!(to_f32(""), None);
        assert_eq!(to_f32("1e40"), None);
        assert_eq!(to_f32("-inf"), Some(f32::NEG_INFINITY));
        assert!(to_f32("nan").unwrap().is_nan());
        assert_eq!(to_i32("99999999999"), None);
        assert_eq!(to_i32("+4"), Some(4));
        assert_eq!(to_i32("2.0"), None);
    }

    #[test]
    fn a_stream_of_numbers() {
        let mut s = Stream::new(b" 1e2 .5\n-7.25x 3");
        assert_eq!(
            (s.f32(), s.f32(), s.f32(), s.f32()),
            (Some(100.0), Some(0.5), Some(-7.25), None)
        );
        let mut s = Stream::new(b"0x10 1");
        assert_eq!((s.f32(), s.f32()), (Some(0.0), None));
        assert_eq!(Stream::new(b"nan").f32(), None);
        assert_eq!(Stream::new(b"1.5.5").f32(), Some(1.5));
    }
}
