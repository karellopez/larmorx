// SPDX-License-Identifier: Apache-2.0
//! Text as C's `printf` writes it, for the programs' reports.

use larmorx_core::x87::F80;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::sse::widen;

/// `printf(format, values...)` of a format whose every conversion takes a floating-point number (`%%`
/// writes one `%`).
pub fn doubles(format: &str, values: &[f64]) -> Vec<u8> {
    let mut out = Vec::with_capacity(format.len() + 8 * values.len());
    let mut rest = format.as_bytes();
    let mut values = values.iter();
    while let Some(start) = rest.iter().position(|&c| c == b'%') {
        let (text, conversion) = rest.split_at(start);
        out.extend_from_slice(text);
        if conversion.get(1) == Some(&b'%') {
            out.push(b'%');
            rest = &conversion[2..];
            continue;
        }
        let letter = conversion.iter().position(u8::is_ascii_alphabetic);
        let (Some(end), Some(&v)) = (letter, values.next()) else {
            rest = conversion;
            break;
        };
        out.extend_from_slice(&sprintf_f64(&conversion[..=end], v));
        rest = &conversion[end + 1..];
    }
    out.extend_from_slice(rest);
    out
}

/// [`doubles`] of single-precision numbers, which C widens.
pub fn floats(format: &str, values: &[f32]) -> Vec<u8> {
    let wide: Vec<f64> = values.iter().map(|&v| widen(v)).collect();
    doubles(format, &wide)
}

/// The first four rows of a matrix, each `format` of its first four numbers.
pub fn four_rows(format: &str, m: &Matrix) -> Vec<u8> {
    let row = |r| floats(format, &[1, 2, 3, 4].map(|c| m.at(r, c)));
    (1..=4).flat_map(row).collect()
}

/// `printf("%Lf", v)`: six decimals of the number's exact value, a tie to the even digit.
pub fn long_double(v: F80) -> String {
    let bits = v.to_bits();
    let sign = if bits >> 79 & 1 == 1 { "-" } else { "" };
    if v.is_nan() {
        return format!("{sign}nan");
    }
    if v.is_infinite() {
        return format!("{sign}inf");
    }
    // the number is `m 2^e`
    let m = u128::from(bits as u64);
    let e = ((bits >> 64) as i32 & 0x7fff).max(1) - 16383 - 63;
    if e < 0 {
        let (k, scaled) = (e.unsigned_abs(), m * 1_000_000);
        let millionths = if k > 100 {
            0 // less than half a millionth: `scaled` has at most 84 bits
        } else {
            let (q, rest, half) = (scaled >> k, scaled & ((1 << k) - 1), 1 << (k - 1));
            q + u128::from(rest > half || (rest == half && q & 1 == 1))
        };
        let (whole, part) = (millionths / 1_000_000, millionths % 1_000_000);
        return format!("{sign}{whole}.{part:06}");
    }
    // an integer beyond 2^63: its digits in base 10^9, the last ones first
    const BASE: u128 = 1_000_000_000;
    let mut digits = vec![
        (m % BASE) as u64,
        (m / BASE % BASE) as u64,
        (m / BASE / BASE) as u64,
    ];
    for k in (0..e).step_by(32) {
        let mut carry = 0;
        for d in &mut digits {
            carry += u128::from(*d) << (e - k).min(32);
            *d = (carry % BASE) as u64;
            carry /= BASE;
        }
        while carry > 0 {
            digits.push((carry % BASE) as u64);
            carry /= BASE;
        }
    }
    let text: String = digits.iter().rev().map(|d| format!("{d:09}")).collect();
    let whole = text.trim_start_matches('0');
    format!(
        "{sign}{}.000000",
        if whole.is_empty() { "0" } else { whole }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_takes_its_values_in_turn() {
        let t = |b: Vec<u8>| String::from_utf8(b).unwrap();
        assert_eq!(
            t(floats("a %2.1f, b: %g!\n", &[1.25, 0.1])),
            "a 1.2, b: 0.1!\n"
        );
        assert_eq!(t(floats("no number", &[])), "no number");
    }

    #[test]
    fn long_doubles_have_six_decimals() {
        let t = |v: f64| long_double(F80::from_f64(v));
        for v in [
            0.0,
            -0.0,
            1.0,
            -2.5,
            0.0000005,
            1.5e-6,
            2.5e-6,
            1e-300,
            6368.0,
            1e15 + 0.3,
            1e25,
            -1e300,
        ] {
            assert_eq!(t(v), format!("{v:.6}"), "{v}");
        }
        assert_eq!(
            (t(f64::NAN), t(f64::NEG_INFINITY)),
            ("nan".into(), "-inf".into())
        );
        // a tie, and a number that only 80 bits hold
        assert_eq!(t(0.0009765625), "0.000977");
        assert_eq!(
            long_double(F80::from_u64(u64::MAX)),
            "18446744073709551615.000000"
        );
        let tenth = F80::ONE / F80::from_f64(10.0);
        assert_eq!(long_double(tenth + F80::from_f64(1e9)), "1000000000.100000");
    }
}
