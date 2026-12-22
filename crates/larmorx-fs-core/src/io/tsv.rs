// SPDX-License-Identifier: Apache-2.0
//! Tab-separated tables (`TSV`, §7): `read` (the first line's names, then rows of numbers read
//! as `fscanf("%lf")` reads them), `print` and `write` through a C format of one double.
//! FS-170 (an empty file: no name), FS-171 (a bare newline as the first line: one empty name),
//! FS-172 (an entry that is not a number: an error by default, FreeSurfer's previous number with
//! `reproduce` where its reading moves on), FS-173 (a format that does not print one number:
//! refused in both modes).
//!
//! The numbers follow `specs/freesurfer-maths.md` §18.1's reading of the C library's `%f`, here
//! rounded to a double: `ERANGE` on overflow and on an inexact result whose magnitude, rounded
//! to 53 bits with an unbounded exponent, is below 2^-1022; `errno` at the end of the input as
//! that section says (0 when a conversion's skip of white space meets it first); a failed read
//! (a folder) ends the input with its `errno`.

use std::cmp::Ordering;

use larmorx_core::cscan::{self, is_c_space};
use larmorx_core::defects::{FS_170, FS_171, FS_172, FS_173};

use super::cstream::CFile;
use super::errno::ERANGE;
use crate::clib::printf::sprintf_f64;
use crate::process::Process;

/// A table: column names, rows of doubles, the `debug` flag.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tsv {
    pub headers: Vec<Vec<u8>>,
    pub data: Vec<Vec<f64>>,
    pub debug: bool,
}

/// The longest first line `read` takes (bytes, with the newline), `fgets` of 5,000.
const LINE: usize = 5000;

/// The longest format `print` takes (FS-173 beyond it).
const FORMAT_MAX: usize = 998;

// ---- the exact comparisons behind ERANGE's underflow --------------------------------------------

/// A non-negative integer, 32-bit limbs from the least significant.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Big(Vec<u32>);

impl Big {
    fn from_u64(v: u64) -> Big {
        let mut b = Big(vec![v as u32, (v >> 32) as u32]);
        b.trim();
        b
    }

    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    /// `self * m + a`.
    fn mul_add(&mut self, m: u32, a: u32) {
        let mut carry = u64::from(a);
        for x in &mut self.0 {
            let v = u64::from(*x) * u64::from(m) + carry;
            *x = v as u32;
            carry = v >> 32;
        }
        if carry > 0 {
            self.0.push(carry as u32);
        }
    }

    fn mul_pow5(&mut self, mut k: u64) {
        // 5^13 fits in 32 bits
        while k >= 13 {
            self.mul_add(1_220_703_125, 0);
            k -= 13;
        }
        self.mul_add(5u32.pow(k as u32), 0);
        self.trim();
    }

    fn shl(&mut self, bits: u64) {
        if self.is_zero() {
            return;
        }
        let words = (bits / 32) as usize;
        let b = (bits % 32) as u32;
        if b > 0 {
            let mut carry = 0u32;
            for x in &mut self.0 {
                let v = (u64::from(*x) << b) | u64::from(carry);
                *x = v as u32;
                carry = (v >> 32) as u32;
            }
            if carry > 0 {
                self.0.push(carry);
            }
        }
        let mut v = vec![0u32; words];
        v.append(&mut self.0);
        self.0 = v;
    }

    fn cmp(&self, o: &Big) -> Ordering {
        self.0
            .len()
            .cmp(&o.0.len())
            .then_with(|| self.0.iter().rev().cmp(o.0.iter().rev()))
    }
}

/// A number's text as an exact value: `mant x 10^exp` (decimal) or `mant x 2^exp` (hexadecimal).
struct Exact {
    mant: Big,
    exp: i64,
    hex: bool,
}

/// The exact value of a decimal or hexadecimal number's text (no infinity, no NaN).
fn exact_of(text: &[u8]) -> Exact {
    let mut i = 0;
    if i < text.len() && (text[i] == b'+' || text[i] == b'-') {
        i += 1;
    }
    let hex = text.len() >= i + 2 && text[i] == b'0' && (text[i + 1] | 0x20) == b'x';
    if hex {
        i += 2;
    }
    let mut mant = Big(Vec::new());
    let mut frac: i64 = 0;
    let mut point = false;
    while i < text.len() {
        let c = text[i];
        let d = if hex {
            (c as char).to_digit(16)
        } else {
            (c as char).to_digit(10)
        };
        if let Some(d) = d {
            mant.mul_add(if hex { 16 } else { 10 }, d);
            mant.trim();
            if point {
                frac += 1;
            }
        } else if c == b'.' && !point {
            point = true;
        } else {
            break;
        }
        i += 1;
    }
    let mut e: i64 = 0;
    if i < text.len() && matches!(text[i] | 0x20, b'e' | b'p') {
        i += 1;
        let mut neg = false;
        if i < text.len() && (text[i] == b'+' || text[i] == b'-') {
            neg = text[i] == b'-';
            i += 1;
        }
        while i < text.len() && text[i].is_ascii_digit() {
            e = (e * 10 + i64::from(text[i] - b'0')).min(1 << 40);
            i += 1;
        }
        if neg {
            e = -e;
        }
    }
    let exp = if hex { e - 4 * frac } else { e - frac };
    Exact { mant, exp, hex }
}

/// `x` compared with `m x 2^f`.
fn cmp_dyadic(x: &Exact, m: u64, f: i64) -> Ordering {
    let mut l = x.mant.clone();
    let mut r = Big::from_u64(m);
    if l.is_zero() || r.is_zero() {
        return l.cmp(&r);
    }
    // the magnitudes far apart: decided without the exact numbers (log2 of `x` lies in
    // [32 (limbs - 1), 32 limbs) + its exponent's bits, that of `m x 2^f` in [f, f + 64))
    let scale = if x.hex {
        x.exp as f64
    } else {
        x.exp as f64 * std::f64::consts::LOG2_10
    };
    let limbs = l.0.len() as f64;
    if 32.0 * (limbs - 1.0) + scale - 2.0 > (f + 64) as f64 {
        return Ordering::Greater;
    }
    if 32.0 * limbs + scale + 2.0 < f as f64 {
        return Ordering::Less;
    }
    // l x 2^ls vs r x 2^rs
    let (mut ls, mut rs) = (0i64, f);
    if x.hex {
        ls = x.exp;
    } else if x.exp >= 0 {
        l.mul_pow5(x.exp as u64);
        ls = x.exp;
    } else {
        r.mul_pow5((-x.exp) as u64);
        rs = f - x.exp;
    }
    let lo = ls.min(rs);
    l.shl((ls - lo) as u64);
    r.shl((rs - lo) as u64);
    l.cmp(&r)
}

/// Whether reading `text` to `v` sets `ERANGE`: an infinite result, or an inexact one whose
/// magnitude rounded to 53 bits with an unbounded exponent is below 2^-1022.
pub(crate) fn range_error(text: &[u8], v: f64) -> bool {
    if v.is_infinite() {
        return true;
    }
    let a = v.abs();
    if a > f64::MIN_POSITIVE {
        return false;
    }
    let x = exact_of(text);
    if x.mant.is_zero() {
        return false;
    }
    // the result's own value, m x 2^-1074 (a subnormal's or 0's bits; 2^-1022's are 2^52)
    let m = a.to_bits();
    let exact = cmp_dyadic(&x, m, -1074) == Ordering::Equal;
    // tiny: below 2^-1022 - 2^-1076, the midpoint the unbounded rounding turns on
    let tiny = cmp_dyadic(&x, (1u64 << 54) - 1, -1076) == Ordering::Less;
    !exact && tiny
}

// ---- `%lf` on a C stream ------------------------------------------------------------------------

/// How one `%lf` item ended.
enum Item {
    Value(f64),
    /// A matching failure; whether it read any character.
    Matching(bool),
    /// The end of the input (or a failed read) before the item.
    Input,
}

/// One `fscanf` call's reading of a C stream (`specs/freesurfer-maths.md` §18.1).
struct Scan<'a> {
    fp: &'a mut CFile,
    /// The `errno` kept at the call's first meeting with the end of its input.
    kept: Option<i32>,
    /// The `errno` of a failed read.
    failed: Option<i32>,
    /// The item's text so far.
    text: Vec<u8>,
    met: bool,
}

impl Scan<'_> {
    /// The next character, or `None` at the end (`met` set) or after a failed read.
    fn look(&mut self) -> Option<u8> {
        match self.fp.peek() {
            Ok(Some(c)) => Some(c),
            Ok(None) => {
                self.met = true;
                None
            }
            Err(e) => {
                self.failed = Some(e);
                None
            }
        }
    }

    fn take(&mut self, c: u8) {
        self.fp.advance();
        self.text.push(c);
    }

    fn meet(&mut self, p: &mut Process, skip: bool) {
        let errno = p.errno;
        p.errno = *self.kept.get_or_insert(if skip { 0 } else { errno });
    }

    /// A word matched letter by letter, any case: a letter that does not match is read.
    fn word(&mut self, w: &[u8]) -> bool {
        for &x in w {
            match self.look() {
                Some(c) if c.to_ascii_lowercase() == x => self.take(c),
                Some(c) => {
                    self.take(c);
                    return false;
                }
                None => return false,
            }
        }
        true
    }

    fn digits(&mut self, hex: bool) -> usize {
        let mut n = 0;
        while let Some(c) = self.look() {
            let ok = if hex {
                c.is_ascii_hexdigit()
            } else {
                c.is_ascii_digit()
            };
            if !ok {
                break;
            }
            self.take(c);
            n += 1;
        }
        n
    }

    /// The `%lf` item after its white space: the outcome and the `errno` it sets.
    fn item(&mut self) -> (Item, Option<i32>) {
        let mut neg = false;
        if let Some(c @ (b'+' | b'-')) = self.look() {
            neg = c == b'-';
            self.take(c);
        }
        let matching = |s: &Self| Item::Matching(!s.text.is_empty());
        match self.look() {
            Some(b'i' | b'I') => {
                if !self.word(b"inf") {
                    return (matching(self), None);
                }
                if let Some(b'i' | b'I') = self.look()
                    && !self.word(b"inity")
                {
                    return (matching(self), None);
                }
                let v = if neg {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                };
                return (Item::Value(v), None);
            }
            Some(b'n' | b'N') => {
                if !self.word(b"nan") {
                    return (matching(self), None);
                }
                let v = f64::from_bits(if neg {
                    0xfff8_0000_0000_0000
                } else {
                    0x7ff8_0000_0000_0000
                });
                return (Item::Value(v), None);
            }
            _ => {}
        }
        // a leading 0 is read; an `x` after it makes the number hexadecimal
        let mut zero = false;
        let mut hex = false;
        if self.look() == Some(b'0') {
            self.take(b'0');
            zero = true;
            if let Some(x @ (b'x' | b'X')) = self.look() {
                self.take(x);
                hex = true;
            }
        }
        if hex {
            let mut n = self.digits(true);
            let mut point = false;
            if self.look() == Some(b'.') {
                self.take(b'.');
                point = true;
                n += self.digits(true);
            }
            if n == 0 {
                if !point {
                    return (matching(self), None);
                }
                return (Item::Value(if neg { -0.0 } else { 0.0 }), None);
            }
            if let Some(c @ (b'p' | b'P')) = self.look() {
                self.take(c);
                if let Some(s @ (b'+' | b'-')) = self.look() {
                    self.take(s);
                }
                self.digits(false);
            }
        } else {
            let mut n = self.digits(false) + usize::from(zero);
            if self.look() == Some(b'.') {
                self.take(b'.');
                n += self.digits(false);
            }
            if n == 0 {
                return (matching(self), None);
            }
            if let Some(c @ (b'e' | b'E')) = self.look() {
                self.take(c);
                if let Some(s @ (b'+' | b'-')) = self.look() {
                    self.take(s);
                }
                self.digits(false);
            }
        }
        let (v, _) = cscan::strtod(&self.text);
        let e = range_error(&self.text, v).then_some(ERANGE);
        (Item::Value(v), e)
    }

    /// One `fscanf(fp, "%lf", &v)` call.
    fn lf(p: &mut Process, fp: &mut CFile) -> Item {
        let mut s = Scan {
            fp,
            kept: None,
            failed: None,
            text: Vec::new(),
            met: false,
        };
        // the conversion's skip of white space
        loop {
            match s.look() {
                Some(c) if is_c_space(c) => s.fp.advance(),
                Some(_) => break,
                None => {
                    if let Some(e) = s.failed {
                        p.errno = e;
                    } else {
                        s.meet(p, true);
                    }
                    return Item::Input;
                }
            }
        }
        s.met = false;
        let (r, e) = s.item();
        if let Some(f) = s.failed {
            p.errno = f;
        } else if s.met {
            s.meet(p, false);
        }
        if let Some(e) = e {
            p.errno = e;
        }
        r
    }
}

// ---- formats ----------------------------------------------------------------------------------

/// Whether `f` (a format followed by its separator) is text, `%%` and at most one conversion
/// `%[-+ #0][width][.prec][l](f|F|e|E|g|G)` (§7).
fn one_number(f: &[u8]) -> bool {
    let mut conversions = 0;
    let mut i = 0;
    while i < f.len() {
        if f[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if f.get(i) == Some(&b'%') {
            i += 1;
            continue;
        }
        while matches!(f.get(i), Some(b'-' | b'+' | b' ' | b'#' | b'0')) {
            i += 1;
        }
        while f.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if f.get(i) == Some(&b'.') {
            i += 1;
            while f.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        if f.get(i) == Some(&b'l') {
            i += 1;
        }
        if !matches!(f.get(i), Some(b'f' | b'F' | b'e' | b'E' | b'g' | b'G')) {
            return false;
        }
        i += 1;
        conversions += 1;
    }
    conversions <= 1
}

impl Process {
    /// The table's text through `fmt`, or `None` when the format is refused (FS-173: its error
    /// printed, the defect noted).
    fn tsv_text(&mut self, t: &Tsv, fmt: &[u8]) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        for (i, h) in t.headers.iter().enumerate() {
            out.extend_from_slice(h);
            out.push(if i + 1 == t.headers.len() {
                b'\n'
            } else {
                b'\t'
            });
        }
        let numbers = !t.headers.is_empty() && t.data.iter().any(|r| !r.is_empty());
        if numbers {
            let tab = [fmt, b"\t"].concat();
            let nl = [fmt, b"\n"].concat();
            if fmt.len() > FORMAT_MAX || !one_number(&tab) {
                self.note(
                    &FS_173,
                    "TSV.print: a format that does not print one number refused (FreeSurfer prints register or memory contents, crashes or aborts)",
                );
                let mut m = b"ERROR: TSV.print(): the format ".to_vec();
                m.extend_from_slice(fmt);
                m.extend_from_slice(b" does not print one number\n");
                self.put_out(&m);
                return None;
            }
            for row in &t.data {
                for (j, &v) in row.iter().enumerate() {
                    let f = if j + 1 == row.len() { &nl } else { &tab };
                    out.extend_from_slice(&sprintf_f64(f, v));
                }
            }
        }
        Some(out)
    }

    /// `TSV::print(stdout, fmt)`: the names separated by tabs and a newline, then each row's
    /// numbers through `fmt` and a tab (a newline after the last); 1 for a refused format
    /// (FS-173), else 0.
    pub fn tsv_print(&mut self, t: &Tsv, fmt: &[u8]) -> i32 {
        match self.tsv_text(t, fmt) {
            Some(b) => {
                self.put_out(&b);
                0
            }
            None => 1,
        }
    }

    /// `TSV::write(f, fmt)`: `f` created (truncated) and the table printed into it; 1 when it
    /// cannot be created (`ERROR: TSV.read(): cannot open <f> for writing`, `errno` the
    /// failure's) or for a refused format (the file left empty), else 0.
    pub fn tsv_write(&mut self, t: &Tsv, f: &[u8], fmt: &[u8]) -> i32 {
        let mut fp = match CFile::open(f, b"w") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let mut m = b"ERROR: TSV.read(): cannot open ".to_vec();
                m.extend_from_slice(f);
                m.extend_from_slice(b" for writing\n");
                self.put_out(&m);
                return 1;
            }
        };
        let Some(b) = self.tsv_text(t, fmt) else {
            let _ = fp.close();
            return 1;
        };
        let (_, e) = fp.write_bytes(&b);
        if let Some(e) = e {
            self.errno = e;
        }
        if let Err(e) = fp.close() {
            self.errno = e;
        }
        0
    }

    /// `TSV::read(f)`: the table cleared, then its names from the first line and its rows (§7);
    /// 0, or 1 with its error printed (the file not openable, no name, a row cut short, an entry
    /// that is not a number: FS-172).
    pub fn tsv_read(&mut self, t: &mut Tsv, f: &[u8]) -> i32 {
        t.headers.clear();
        t.data.clear();
        if t.debug {
            let mut m = b"fname = ".to_vec();
            m.extend_from_slice(f);
            m.push(b'\n');
            self.put_out(&m);
        }
        let mut fp = match CFile::open(f, b"r") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let mut m = b"ERROR: TSV.read(): cannot open ".to_vec();
                m.extend_from_slice(f);
                m.extend_from_slice(b" for reading\n");
                self.put_out(&m);
                return 1;
            }
        };
        let no_data = |p: &mut Process| {
            let mut m = b"ERROR: TSV.read(): no data found in ".to_vec();
            m.extend_from_slice(f);
            m.push(b'\n');
            p.put_out(&m);
        };
        let line = match fp.fgets(LINE) {
            Ok(l) => l,
            Err(e) => {
                self.errno = e;
                None
            }
        };
        let Some(mut line) = line else {
            self.note(
                &FS_170,
                "TSV.read of a file without a first line: no name (FreeSurfer reads its names from memory contents)",
            );
            no_data(self);
            return 1;
        };
        if let Some(z) = line.iter().position(|&b| b == 0) {
            line.truncate(z);
        }
        if line == b"\n" {
            self.note(
                &FS_171,
                "TSV.read of a first line that is a bare newline: one empty name (FreeSurfer reads, and can change, the byte before its line)",
            );
        }
        for field in line.split(|&b| b == b'\t').filter(|s| !s.is_empty()) {
            let mut name = field.to_vec();
            if name.last() == Some(&b'\n') {
                name.pop();
            }
            if name.last() == Some(&b'\r') {
                name.pop();
            }
            t.headers.push(name);
            if t.debug {
                let mut m = format!("{} header ", t.headers.len()).into_bytes();
                m.extend_from_slice(t.headers.last().expect("pushed"));
                m.push(b'\n');
                self.put_out(&m);
            }
        }
        if t.headers.is_empty() {
            no_data(self);
            return 1;
        }
        let cols = t.headers.len();
        // FreeSurfer's variable: memory contents before the first number (0 here)
        let mut v = 0.0f64;
        let mut read_one = false;
        let mut r = 0usize;
        while !fp.feof() {
            r += 1;
            if t.debug {
                self.put_out(format!("{r} ").as_bytes());
            }
            let mut row = Vec::with_capacity(cols);
            for c in 0..cols {
                match Scan::lf(self, &mut fp) {
                    Item::Value(x) => {
                        v = x;
                        read_one = true;
                        row.push(v);
                    }
                    Item::Input => {
                        if c == 0 {
                            if t.debug {
                                self.put_out(b"\n");
                            }
                            break;
                        }
                        let mut m = b"ERROR: TSV.read(): ".to_vec();
                        m.extend_from_slice(f);
                        m.extend_from_slice(format!(" truncated at row={r}, col={c}\n").as_bytes());
                        self.put_out(&m);
                        return 1;
                    }
                    Item::Matching(moved) => {
                        if moved && self.mode().reproduce() {
                            self.note(
                                &FS_172,
                                if read_one {
                                    "TSV.read of an entry that is not a number: the previous number stored again (FreeSurfer's)"
                                } else {
                                    "TSV.read of an entry that is not a number before any number: 0 stored (FreeSurfer stores memory contents)"
                                },
                            );
                            row.push(v);
                        } else {
                            self.note(
                                &FS_172,
                                if moved {
                                    "TSV.read of an entry that is not a number: an error (FreeSurfer stores the previous number there and goes on)"
                                } else {
                                    "TSV.read of an entry that is not a number: an error (FreeSurfer reads it again for ever, its memory growing)"
                                },
                            );
                            let mut m = b"ERROR: TSV.read(): ".to_vec();
                            m.extend_from_slice(f);
                            m.extend_from_slice(
                                format!(" has an entry that is not a number at row={r}, col={c}\n")
                                    .as_bytes(),
                            );
                            self.put_out(&m);
                            return 1;
                        }
                    }
                }
                if t.debug {
                    let x = *row.last().expect("pushed");
                    self.put_out(&sprintf_f64(b"%g ", x));
                }
            }
            if row.len() < cols {
                break;
            }
            t.data.push(row);
            if t.debug {
                self.put_out(b"\n");
            }
        }
        if t.debug {
            self.put_out(format!("rows = {} cols = {cols}\n", t.data.len()).as_bytes());
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_errors() {
        let cases: &[(&str, bool)] = &[
            ("1e999", true),
            ("-1e999", true),
            ("1e-400", true),
            ("4.9e-324", true),
            ("2.2250738585072011e-308", true),
            ("2.2250738585072014e-308", false),
            ("0x1p-1074", false),
            ("0x1.8p-1074", true),
            ("0x1p-1022", false),
            ("1.5", false),
            ("0", false),
            ("-0", false),
            ("0x0p-5000", false),
        ];
        for &(t, want) in cases {
            let (v, _) = cscan::strtod(t.as_bytes());
            assert_eq!(range_error(t.as_bytes(), v), want, "{t}");
        }
    }

    #[test]
    fn formats() {
        for (f, ok) in [
            ("%g\t", true),
            ("%-+12.5lE\n", true),
            ("x%%\t", true),
            ("%g%%\t", true),
            ("\t", true),
            ("%d\t", false),
            ("%g %g\t", false),
            ("%Lf\t", false),
            ("%*g\t", false),
            ("%a\t", false),
            ("%\t", false),
        ] {
            assert_eq!(one_number(f.as_bytes()), ok, "{f}");
        }
    }
}
