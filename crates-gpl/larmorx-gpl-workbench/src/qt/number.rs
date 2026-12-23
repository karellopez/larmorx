// SPDX-License-Identifier: GPL-3.0-or-later
// Part of larmorx-gpl (GNU GPL; see crates-gpl/LICENSE). Copyright 2026 Karel Lopez Vilaret.
//! Numbers as `QString` reads and prints them in the C locale (Qt 6.9.1).
//!
//! Reading: blanks around the number are dropped, letters count in either case, U+2212 is a minus
//! sign; nothing else may be left over. `inf` may have a sign, `nan` may not. A number too large
//! for the type, and a non-zero one too small for it, are no numbers.

use larmorx_core::cfmt;

/// `numberToCLocale`: the number's characters in lower case, or nothing when one has no place in a
/// number.
fn c_locale(s: &str, integer: bool) -> Option<String> {
    let s = s.trim_matches(char::is_whitespace);
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = if c == '\u{2212}' { '-' } else { c };
        let c = c.to_ascii_lowercase();
        let known = c.is_ascii_digit()
            || matches!(c, '+' | '-')
            || (!integer && matches!(c, '.' | 'e' | 'i' | 'n' | 'f' | 'a'));
        if !known {
            return None;
        }
        out.push(c);
    }
    (!out.is_empty()).then_some(out)
}

/// `QString::toLongLong`.
pub fn to_i64(s: &str) -> Option<i64> {
    c_locale(s, true)?.parse().ok()
}

/// `QString::toInt`.
pub fn to_i32(s: &str) -> Option<i32> {
    i32::try_from(to_i64(s)?).ok()
}

/// `QString::toDouble`.
pub fn to_f64(s: &str) -> Option<f64> {
    let s = c_locale(s, false)?;
    match s.as_str() {
        "inf" | "+inf" => return Some(f64::INFINITY),
        "-inf" => return Some(f64::NEG_INFINITY),
        "nan" => return Some(f64::NAN),
        _ => {}
    }
    if s.contains(['i', 'n', 'f', 'a']) {
        return None;
    }
    let v: f64 = s.parse().ok()?;
    let intended = s
        .split('e')
        .next()
        .is_some_and(|m| m.contains(|c: char| ('1'..='9').contains(&c)));
    (v.is_finite() && (v != 0.0 || !intended)).then_some(v)
}

/// `QString::toFloat`: through a double.
pub fn to_f32(s: &str) -> Option<f32> {
    let d = to_f64(s)?;
    let f = d as f32;
    let overflow = f.is_infinite() && d.is_finite();
    let underflow = f == 0.0 && d != 0.0;
    (!overflow && !underflow).then_some(f)
}

/// A zero without its sign, which Qt leaves out.
fn unsigned_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

/// The next number away from zero. Qt rounds a value that lies exactly between two printed ones
/// away from zero, C's formatting to the even one: this one's neighbour gives Qt's answer.
fn away_from_zero(v: f64) -> f64 {
    f64::from_bits(v.to_bits() + 1)
}

/// `QString::number(v)`: six significant digits.
pub fn number(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_owned();
    }
    let v = unsigned_zero(v);
    // exactly between: seven significant digits, the last one a 5, and nothing behind them
    if v.is_finite() {
        let exact = format!("{v:.60e}");
        let digits: Vec<u8> = exact
            .bytes()
            .take_while(|b| *b != b'e')
            .filter(u8::is_ascii_digit)
            .collect();
        if digits[6] == b'5' && digits[7..].iter().all(|b| *b == b'0') {
            return cfmt::g(away_from_zero(v), 6);
        }
    }
    cfmt::g(v, 6)
}

/// `QString::number(v, 'f', decimals)`.
pub fn number_f(v: f64, decimals: usize) -> String {
    if v.is_nan() {
        return "nan".to_owned();
    }
    let v = unsigned_zero(v);
    // exactly between only when v has at most decimals + 1 binary places
    let places = v * (1u64 << (decimals + 1)) as f64;
    if v.is_finite()
        && places.is_finite()
        && places.fract() == 0.0
        && format!("{v:.0$}", decimals + 1).ends_with('5')
    {
        return cfmt::f(away_from_zero(v), decimals);
    }
    cfmt::f(v, decimals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading() {
        assert_eq!(to_i32(" 12\t"), Some(12));
        assert_eq!(to_i32("+3"), Some(3));
        assert_eq!(to_i32("\u{2212}3"), Some(-3));
        for s in [
            "",
            " ",
            "1.0",
            "1,000",
            "1e3",
            "2147483648",
            "0x10",
            "1 2",
            "+-1",
        ] {
            assert_eq!(to_i32(s), None, "{s:?}");
        }
        assert_eq!(to_i64("-9223372036854775808"), Some(i64::MIN));
        assert_eq!(to_f64("1E3"), Some(1000.0));
        assert_eq!(to_f64(".5"), Some(0.5));
        assert_eq!(to_f64("5."), Some(5.0));
        assert_eq!(to_f64("-INF"), Some(f64::NEG_INFINITY));
        assert!(to_f64("NaN").is_some_and(f64::is_nan));
        for s in [
            "-nan", "infinity", "1e999", "1e-999", ".", "e5", "1e", "1f", "0x1",
        ] {
            assert_eq!(to_f64(s), None, "{s:?}");
        }
        assert_eq!(to_f64("0e999"), Some(0.0));
        assert_eq!(to_f32("1e39"), None);
        assert_eq!(to_f32("1e-60"), None);
        assert_eq!(to_f32("0.1"), Some(0.1));
    }

    #[test]
    fn printing() {
        assert_eq!(number(0.5), "0.5");
        assert_eq!(number(1e6), "1e+06");
        assert_eq!(number(-f64::NAN), "nan");
        assert_eq!(number(1_234_565.0), "1.23457e+06");
        assert_eq!(number(-0.5), "-0.5");
        assert_eq!(number_f(-39_635.164_062_5, 6), "-39635.164063");
        assert_eq!(number_f(0.5, 0), "1");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number_f(1.0 / 3.0, 6), "0.333333");
        assert_eq!(number_f(-0.0, 2), "0.00");
        assert_eq!(number_f(-1e-9, 2), "-0.00");
    }
}
