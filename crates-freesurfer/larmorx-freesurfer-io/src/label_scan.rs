// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A label point line's common form read without the general scanner (track C's relay 65, for
//! the label read's speed: `mris_defects_pointset`, `mri_label2label`): `<int> <dec> <dec> <dec>
//! <dec>` as `LabelWrite` writes it (`%d %.3f %.3f %.3f %.10f`, any white space between), the
//! same values as `sscanf(cp, "%d %f %f %f %f", ...)` gives ([`crate::label`]'s `scan_point`).
//!
//! [`scan_point_fast`] answers only lines whose every field is plain: the integer of at most nine
//! digits, each number decimal digits with at most one point (no exponent, no `inf`/`nan`, no
//! hexadecimal), each field followed by white space or the end of the line, and each number
//! exactly representable as `m / 10^k` with `m <= 2^24` and `k <= 10` once its trailing zeros
//! are dropped: then `m` and `10^k` are exact `float`s and one division rounds the quotient
//! correctly (Clinger's fast path), which is what glibc's `strtof` returns. Every other line gets
//! `None`, and the caller uses the general scanner. A plain line never changes `errno` there
//! (the test `tests/label_scan.rs` compares both readers, `errno` included).

/// The white space of the C locale's `isspace`.
fn space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `10^k` for `k <= 10`, each exact as a `float`.
const POW10: [f32; 11] = [
    1.0,
    10.0,
    100.0,
    1_000.0,
    10_000.0,
    100_000.0,
    1_000_000.0,
    10_000_000.0,
    100_000_000.0,
    1_000_000_000.0,
    10_000_000_000.0,
];

/// White space skipped from `i`.
fn skip(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && space(b[i]) {
        i += 1;
    }
    i
}

/// A field ends at the line's end or at white space.
fn ends(b: &[u8], i: usize) -> bool {
    i == b.len() || space(b[i])
}

/// `%d` of at most nine digits from `i` (white space skipped): the value and the place after it.
fn int(b: &[u8], i: usize) -> Option<(i32, usize)> {
    let mut i = skip(b, i);
    let neg = match b.get(i) {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    let start = i;
    let mut v: i32 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        if i - start == 9 {
            return None;
        }
        v = v * 10 + i32::from(b[i] - b'0');
        i += 1;
    }
    if i == start || !ends(b, i) {
        return None;
    }
    Some((if neg { -v } else { v }, i))
}

/// `%f` of a plain decimal from `i` (white space skipped): the value and the place after it.
fn dec(b: &[u8], i: usize) -> Option<(f32, usize)> {
    let mut i = skip(b, i);
    let neg = match b.get(i) {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    // the significant digits as an integer `m` (leading zeros dropped), `frac` digits after the
    // point; at most 18 significant digits
    let mut m: u64 = 0;
    let mut sig = 0usize;
    let mut digits = 0usize;
    let mut frac = 0usize;
    let mut point = false;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_digit() {
            digits += 1;
            if point {
                frac += 1;
            }
            if m != 0 || c != b'0' {
                if sig == 18 {
                    return None;
                }
                m = m * 10 + u64::from(c - b'0');
                sig += 1;
            }
        } else if c == b'.' && !point {
            point = true;
        } else {
            break;
        }
        i += 1;
    }
    if digits == 0 || !ends(b, i) {
        return None;
    }
    // trailing zeros of the fraction dropped
    while frac > 0 && m != 0 && m.is_multiple_of(10) {
        m /= 10;
        frac -= 1;
    }
    if m == 0 {
        frac = 0;
    }
    if m > 1 << 24 || frac > 10 {
        return None;
    }
    let v = m as f32 / POW10[frac];
    Some((if neg { -v } else { v }, i))
}

/// The line's values when it has the plain form (module text), else `None`.
pub fn scan_point_fast(line: &[u8]) -> Option<(i32, [f32; 4])> {
    let (vno, mut i) = int(line, 0)?;
    let mut v = [0f32; 4];
    for x in &mut v {
        let (y, j) = dec(line, i)?;
        *x = y;
        i = j;
    }
    Some((vno, v))
}
