// SPDX-License-Identifier: Apache-2.0
//! Quick forms of the C library's number texts for the label files' long tables: a plain decimal
//! number read (the bits `%f` and `%d` give it), a `float` printed with a fixed number of decimals
//! (`printf`'s `%.<p>f`, exact, ties to even) and an integer. Whatever is not plain (exponents, NaN,
//! infinities, hexadecimal, 20 digits or more) is left to the full readers and writers
//! ([`crate::maths::mfiles`], [`crate::clib::printf`]).

use larmorx_core::cscan::is_c_space;

/// The powers of ten a `double` holds exactly and a plain number needs.
const TEN: [f64; 20] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19,
];

/// A plain `%d` item at `b[i]`: its value (a `long`'s low 32 bits) and the place after it, when it
/// has 18 digits at most and white space or the end of `b` follows.
#[inline]
pub(crate) fn plain_int(b: &[u8], mut i: usize) -> Option<(i32, usize)> {
    let neg = match b.get(i)? {
        b'-' => {
            i += 1;
            true
        }
        b'+' => {
            i += 1;
            false
        }
        _ => false,
    };
    let first = i;
    let mut v = 0i64;
    while let Some(c) = b.get(i).map(|c| c.wrapping_sub(b'0')).filter(|&c| c < 10) {
        if i - first == 18 {
            return None;
        }
        v = v * 10 + i64::from(c);
        i += 1;
    }
    if i == first || b.get(i).is_some_and(|&c| !is_c_space(c)) {
        return None;
    }
    Some((if neg { -v } else { v } as i32, i))
}

/// A plain `%f` item at `b[i]` (digits with a point or without one, 19 digits at most): the nearest
/// `float` and the place after it, when white space or the end of `b` follows.
#[inline]
pub(crate) fn plain_f32(b: &[u8], mut i: usize) -> Option<(f32, usize)> {
    let start = i;
    let neg = match b.get(i)? {
        b'-' => {
            i += 1;
            true
        }
        b'+' => {
            i += 1;
            false
        }
        _ => false,
    };
    let (mut m, mut digits, mut decimals) = (0u64, 0usize, 0usize);
    let mut point = false;
    loop {
        match b.get(i) {
            Some(c @ b'0'..=b'9') => {
                m = m.wrapping_mul(10).wrapping_add(u64::from(c - b'0'));
                digits += 1;
                decimals += usize::from(point);
            }
            Some(b'.') if !point => point = true,
            Some(&c) if !is_c_space(c) => return None,
            _ => break,
        }
        i += 1;
    }
    if digits == 0 || digits > 19 {
        return None;
    }
    // one correctly rounded division of two exact doubles; its narrowing is the nearest float unless it
    // falls on the middle between two floats, where the text decides
    let d = m as f64 / TEN[decimals];
    let v = if m < 1 << 53 && d.to_bits() & 0x1fff_ffff != 0x1000_0000 {
        d as f32
    } else {
        std::str::from_utf8(&b[start + usize::from(neg || b[start] == b'+')..i])
            .ok()?
            .parse::<f32>()
            .ok()?
    };
    Some((if neg { -v } else { v }, i))
}

/// An unsigned integer's digits.
#[inline]
pub(crate) fn put_u64(out: &mut Vec<u8>, mut v: u64) {
    let mut b = [0u8; 20];
    let mut i = b.len();
    loop {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    out.extend_from_slice(&b[i..]);
}

/// `%d`.
#[inline]
pub(crate) fn put_i32(out: &mut Vec<u8>, v: i32) {
    if v < 0 {
        out.push(b'-');
    }
    put_u64(out, u64::from(v.unsigned_abs()));
}

/// `%.<decimals>f` of a `float` (10 decimals at most): `false`, nothing written, for a NaN, an infinity or
/// a number of 2^63 or more.
#[inline]
pub(crate) fn put_fixed(out: &mut Vec<u8>, v: f32, decimals: usize) -> bool {
    const POW: [u64; 11] = [
        1,
        10,
        100,
        1_000,
        10_000,
        100_000,
        1_000_000,
        10_000_000,
        100_000_000,
        1_000_000_000,
        10_000_000_000,
    ];
    let bits = v.to_bits();
    let e = (bits >> 23) & 0xff;
    if e >= 127 + 63 || decimals >= POW.len() {
        return false;
    }
    let ten = POW[decimals];
    let (m, e) = match e {
        0 => (u64::from(bits & 0x7f_ffff), -149i32),
        _ => (u64::from(bits & 0x7f_ffff | 0x80_0000), e as i32 - 150),
    };
    let (whole, part) = if e >= 0 {
        (m << e, 0)
    } else {
        // m x 10^decimals is below 2^58; the bits below 2^e decide the rounding, ties to even
        let n = m * ten;
        let s = -e as u32;
        let q = if s >= 64 {
            0
        } else {
            let (q, r, half) = (n >> s, n & ((1 << s) - 1), 1u64 << (s - 1));
            q + u64::from(r > half || (r == half && q & 1 == 1))
        };
        (q / ten, q % ten)
    };
    if v.is_sign_negative() {
        out.push(b'-');
    }
    put_u64(out, whole);
    if decimals > 0 {
        out.push(b'.');
        let at = out.len();
        out.resize(at + decimals, b'0');
        let mut p = part;
        for d in out[at..].iter_mut().rev() {
            *d = b'0' + (p % 10) as u8;
            p /= 10;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clib::printf::sprintf_f64;

    fn draws() -> impl Iterator<Item = u32> {
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        std::iter::repeat_with(move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 32) as u32
        })
    }

    #[test]
    fn fixed_decimals_are_printf() {
        for (k, bits) in draws().take(60_000).enumerate() {
            let v = match k % 4 {
                0 => f32::from_bits(bits),
                1 => (bits as i32 >> 12) as f32 / 2048.0,
                2 => (bits as i32 >> 8) as f32 / 1000.0,
                _ => f32::from_bits(bits & 0x807f_ffff | ((bits >> 8 & 0x1f) + 0x70) << 23),
            };
            for (decimals, fmt) in [(3, b"%.3f".as_slice()), (10, b"%.10f"), (0, b"%.0f")] {
                let mut b = Vec::new();
                if put_fixed(&mut b, v, decimals) {
                    assert_eq!(b, sprintf_f64(fmt, f64::from(v)), "{v:e} {decimals}");
                } else {
                    assert!(!v.is_finite() || v.abs() >= 9.2e18, "{v:e}");
                }
            }
        }
        let mut b = Vec::new();
        for v in [0, -7, i32::MIN, i32::MAX] {
            put_i32(&mut b, v);
            b.push(b' ');
        }
        assert_eq!(b, b"0 -7 -2147483648 2147483647 ");
    }

    #[test]
    fn plain_numbers_are_the_nearest_floats() {
        for (k, bits) in draws().take(60_000).enumerate() {
            let v = f64::from(bits as i32) / [1e0, 1e3, 1e6, 4096.0][k % 4];
            let t = match k % 3 {
                0 => format!("{v:.3}"),
                1 => format!("{v:.8}"),
                _ => format!("{}", v as f32),
            };
            let (x, n) = plain_f32(t.as_bytes(), 0).expect("plain");
            assert_eq!(x.to_bits(), t.parse::<f32>().unwrap().to_bits(), "{t}");
            assert_eq!(n, t.len());
        }
        // the middle of two floats, and texts just above and below it
        for t in [
            "16777217",
            "16777217.0000001",
            "16777216.9999999",
            "0.500000029802322387",
        ] {
            let x = plain_f32(t.as_bytes(), 0).expect("plain").0;
            assert_eq!(x.to_bits(), t.parse::<f32>().unwrap().to_bits(), "{t}");
        }
        assert_eq!(plain_f32(b"-0 ", 0).map(|v| v.0.to_bits()), Some(1 << 31));
        assert_eq!(plain_f32(b"+.5\t", 0), Some((0.5, 3)));
        for t in [
            "1e3",
            "nan",
            "inf",
            "0x1",
            "-",
            ".",
            "1.2.3",
            "",
            "12345678901234567890",
        ] {
            assert_eq!(plain_f32(t.as_bytes(), 0), None, "{t}");
        }
        assert_eq!(plain_int(b" -12 ", 1), Some((-12, 4)));
        assert_eq!(plain_int(b"4294967301", 0), Some((5, 10)));
        for t in ["1.5", "x", "-", "", "1234567890123456789"] {
            assert_eq!(plain_int(t.as_bytes(), 0), None, "{t}");
        }
    }
}
