// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The one use `mri_nu_correct.mni` makes of the system's calculator: `echo $inmean/$outmean | bc
//! -l`, the ratio of two lists of words (the means `mri_segstats --avgwf` writes, `%11.5f` each).
//! What GNU bc 1.07.1 (Ubuntu 22.04) prints for it, measured with small inputs
//! (`validation/probes/fs-scripts/`), not translated from bc (its source was not read):
//!
//! - **One word on each side**: a number (`[-]digits[.digits]`) or a name of lower-case letters
//!   (`nan`, `inf`: a variable, whose value is 0), each with an optional leading `-`. The ratio
//!   with 20 decimals (`-l`), cut toward zero, printed without the integer part's 0 (`.33333...`,
//!   `-.16666...`), `0` for a zero result, then a new line. A line longer than
//!   `BC_LINE_LENGTH - 1` characters (default 70; 0: never; below 3: 70) is broken after `BC_LINE_LENGTH
//!   - 2` characters with a backslash and a new line.
//! - **A zero divisor**: nothing on standard output; on standard error `Runtime error
//!   (func=(main), adr=<n>): Divide by zero`, where `<n>` is one more than the bytes bc's program
//!   holds for the two operands: a number without its integer part's leading zeros takes its
//!   length plus 2 bytes (1 when it is then `0` or `1`), a name 2, a leading `-` one more.
//! - **Other word counts**: nothing on standard output; `(standard_in) <line>: syntax error` on
//!   standard error: once when the dividend has no word (line 1), once when the divisor has none
//!   (line 2 after a dividend of one word, else line 1), else once for each side holding several
//!   words (line 1). Several words where a later one starts with `-` (bc then reads a
//!   subtraction) are not modelled (`None`).

/// What bc prints: its standard output and standard error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printed {
    pub out: String,
    pub err: String,
}

/// One operand: its sign, and its digits with the number of decimals, or a name.
#[derive(Clone, Debug)]
enum Operand {
    Number {
        neg: bool,
        digits: Vec<u8>,
        decimals: usize,
        /// The bytes bc's program holds for it.
        code: usize,
    },
    Name {
        neg: bool,
    },
}

impl Operand {
    fn code(&self) -> usize {
        match self {
            Operand::Number { code, .. } => *code,
            Operand::Name { neg } => 2 + usize::from(*neg),
        }
    }
    fn is_zero(&self) -> bool {
        match self {
            Operand::Number { digits, .. } => digits.iter().all(|&d| d == 0),
            Operand::Name { .. } => true,
        }
    }
}

/// A word as bc reads it (`None`: a form this model does not hold).
fn operand(w: &str) -> Option<Operand> {
    let (neg, body) = match w.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, w),
    };
    let first = body.chars().next()?;
    if first.is_ascii_lowercase() {
        return body
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            .then_some(Operand::Name { neg });
    }
    let (int, frac) = match body.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (body, None),
    };
    if !int.bytes().all(|b| b.is_ascii_digit())
        || !frac.is_none_or(|f| f.bytes().all(|b| b.is_ascii_digit()))
        || (int.is_empty() && frac.is_none_or(str::is_empty))
    {
        return None;
    }
    let stripped = body.trim_start_matches('0');
    let token = if stripped.is_empty() { "0" } else { stripped };
    let code = if token == "0" || token == "1" {
        1
    } else {
        token.len() + 2
    } + usize::from(neg);
    let mut digits: Vec<u8> = int.bytes().map(|b| b - b'0').collect();
    let decimals = frac.map_or(0, str::len);
    if let Some(f) = frac {
        digits.extend(f.bytes().map(|b| b - b'0'));
    }
    Some(Operand::Number {
        neg,
        digits,
        decimals,
        code,
    })
}

/// `a >= b` for digit strings without leading zeros.
fn ge(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return a.len() > b.len();
    }
    a >= b
}

fn trim(mut v: Vec<u8>) -> Vec<u8> {
    let k = v.iter().position(|&d| d != 0).unwrap_or(v.len());
    v.drain(..k);
    v
}

/// `a - b` (`a >= b`), digit strings without leading zeros.
fn sub(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut r = a.to_vec();
    let mut borrow = 0i16;
    for k in 0..r.len() {
        let i = r.len() - 1 - k;
        let bd = if k < b.len() {
            i16::from(b[b.len() - 1 - k])
        } else {
            0
        };
        let mut d = i16::from(r[i]) - bd - borrow;
        borrow = if d < 0 {
            d += 10;
            1
        } else {
            0
        };
        r[i] = d as u8;
    }
    trim(r)
}

/// `a / b` cut toward zero (`b` not zero), digit strings.
fn divide(a: &[u8], b: &[u8]) -> Vec<u8> {
    let b = trim(b.to_vec());
    let mut q = Vec::with_capacity(a.len());
    let mut rem: Vec<u8> = Vec::new();
    for &d in a {
        rem.push(d);
        rem = trim(rem);
        let mut n = 0u8;
        while ge(&rem, &b) {
            rem = sub(&rem, &b);
            n += 1;
        }
        q.push(n);
    }
    trim(q)
}

/// The ratio's text with `scale` decimals (bc's form, before its line breaks).
fn ratio(a: &Operand, b: &Operand, scale: usize) -> String {
    let (
        Operand::Number {
            neg: na,
            digits: da,
            decimals: sa,
            ..
        },
        Operand::Number {
            neg: nb,
            digits: db,
            decimals: sb,
            ..
        },
    ) = (a, b)
    else {
        // a name's value is 0: the dividend is 0 (a zero divisor is handled before)
        return "0".to_owned();
    };
    // (A / 10^sa) / (B / 10^sb) * 10^scale = A * 10^(sb + scale) / (B * 10^sa)
    let mut num = da.clone();
    num.extend(std::iter::repeat_n(0, sb + scale));
    let mut den = db.clone();
    den.extend(std::iter::repeat_n(0, *sa));
    let q = divide(&num, &den);
    if q.is_empty() {
        return "0".to_owned();
    }
    let digits: String = q.iter().map(|d| char::from(b'0' + d)).collect();
    let (int, frac) = if digits.len() > scale {
        digits.split_at(digits.len() - scale)
    } else {
        ("", digits.as_str())
    };
    let sign = if na != nb { "-" } else { "" };
    format!("{sign}{int}.{frac:0>scale$}")
}

/// bc's line breaks for a line limit (`BC_LINE_LENGTH`'s value).
fn broken(text: &str, line_length: Option<&str>) -> String {
    let size: i64 = match line_length {
        None => 70,
        Some(v) => {
            let n = atoi(v);
            if n < 3 && n != 0 { 70 } else { n }
        }
    };
    let mut out = String::new();
    let mut col: i64 = 0;
    for c in text.chars() {
        col += 1;
        if size > 0 && col == size - 1 {
            out.push_str("\\\n");
            col = 1;
        }
        out.push(c);
    }
    out.push('\n');
    out
}

/// C's `atoi`: blanks, a sign, digits (wrapping as a 32-bit integer; nothing read: 0).
fn atoi(s: &str) -> i64 {
    let t = s.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let (neg, d) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let mut n: i32 = 0;
    for b in d.bytes().take_while(u8::is_ascii_digit) {
        n = n.wrapping_mul(10).wrapping_add(i32::from(b - b'0'));
    }
    i64::from(if neg { n.wrapping_neg() } else { n })
}

/// `echo <dividend words>/<divisor words> | bc -l` with `BC_LINE_LENGTH` (`None`: not set);
/// `None` for a word this model does not hold.
pub fn divide_words(num: &[String], den: &[String], line_length: Option<&str>) -> Option<Printed> {
    let syntax = |line: u32, times: usize| Printed {
        out: String::new(),
        err: format!("(standard_in) {line}: syntax error\n").repeat(times),
    };
    // a later word starting with '-' is a subtraction in bc's grammar: not modelled
    let minus = |w: &String| w.starts_with('-');
    if num.iter().skip(1).any(minus)
        || den.iter().skip(1).any(minus)
        || (num.len() != 1 && den.first().is_some_and(minus))
    {
        return None;
    }
    if num.is_empty() {
        return Some(syntax(1, 1));
    }
    if den.is_empty() {
        return Some(syntax(if num.len() == 1 { 2 } else { 1 }, 1));
    }
    if num.len() > 1 || den.len() > 1 {
        return Some(syntax(
            1,
            usize::from(num.len() > 1) + usize::from(den.len() > 1),
        ));
    }
    let a = operand(&num[0])?;
    let b = operand(&den[0])?;
    if b.is_zero() {
        return Some(Printed {
            out: String::new(),
            err: format!(
                "Runtime error (func=(main), adr={}): Divide by zero\n",
                a.code() + b.code() + 1
            ),
        });
    }
    Some(Printed {
        out: broken(&ratio(&a, &b, 20), line_length),
        err: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(a: &str, b: &str) -> Printed {
        let w = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        divide_words(&w(a), &w(b), None).expect("a form bc reads")
    }

    #[test]
    fn ratios_as_bc_prints_them() {
        assert_eq!(d("87.12345", "58.00001").out, "1.50212818928824322616\n");
        assert_eq!(d("1", "3").out, ".33333333333333333333\n");
        assert_eq!(d("0", "3").out, "0\n");
        assert_eq!(d("-1", "3").out, "-.33333333333333333333\n");
        assert_eq!(d("-0.5", "3").out, "-.16666666666666666666\n");
        assert_eq!(d("0.5", "-3").out, "-.16666666666666666666\n");
        assert_eq!(d("-0.00000", "3").out, "0\n");
        assert_eq!(d("nan", "3").out, "0\n");
        assert_eq!(d("6", "3").out, "2.00000000000000000000\n");
        assert_eq!(d("5", "0.5").out, "10.00000000000000000000\n");
        assert_eq!(
            d(
                "99999999999999999999999999999999999999999999999.00000",
                "0.00001"
            )
            .out,
            "9999999999999999999999999999999999999999999999900000.000000000000000\\\n00000\n"
        );
        assert_eq!(
            divide_words(&["1".into()], &["7".into()], Some("10"))
                .unwrap()
                .out,
            ".1428571\\\n42857142\\\n85714\n"
        );
        assert_eq!(
            divide_words(&["1".into()], &["7".into()], Some("1"))
                .unwrap()
                .out,
            ".14285714285714285714\n"
        );
    }

    /// The model against the system's bc on seeded random means (`%11.5f` words, names, several
    /// words, zeros), where the system's bc is GNU bc 1.07.1 (else skipped).
    #[test]
    fn the_system_bc_agrees() {
        use std::io::Write as _;
        let v = std::process::Command::new("bc").arg("--version").output();
        let Ok(v) = v else {
            eprintln!("skipped: no bc");
            return;
        };
        if !String::from_utf8_lossy(&v.stdout).starts_with("bc 1.07.1") {
            eprintln!("skipped: not GNU bc 1.07.1");
            return;
        }
        let mut s: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let word = |next: &mut dyn FnMut() -> u64| -> String {
            match next() % 16 {
                0 => "nan".into(),
                1 => "-nan".into(),
                2 => "inf".into(),
                3 => "0.00000".into(),
                4 => "-0.00000".into(),
                k => {
                    let mant = (next() % 1_000_000_000) as f64 / 1e4;
                    let exp = (next() % 60) as i32 - 20;
                    let v = mant * 10f64.powi(exp) * if k % 2 == 0 { -1.0 } else { 1.0 };
                    format!("{v:.5}")
                }
            }
        };
        let mut lines = Vec::new();
        for _ in 0..400 {
            let n = [1, 1, 1, 1, 1, 1, 0, 2][(next() % 8) as usize];
            let d = [1, 1, 1, 1, 1, 1, 0, 2][(next() % 8) as usize];
            let a: Vec<String> = (0..n).map(|_| word(&mut next)).collect();
            let b: Vec<String> = (0..d).map(|_| word(&mut next)).collect();
            lines.push((a, b));
        }
        let mut checked = 0;
        for (a, b) in &lines {
            let mut c = std::process::Command::new("bc")
                .arg("-l")
                .env_remove("BC_LINE_LENGTH")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .expect("bc");
            let line = format!("{}/{}\n", a.join(" "), b.join(" "));
            c.stdin
                .take()
                .expect("stdin")
                .write_all(line.as_bytes())
                .expect("written");
            let o = c.wait_with_output().expect("bc's output");
            let want = Printed {
                out: String::from_utf8_lossy(&o.stdout).into_owned(),
                err: String::from_utf8_lossy(&o.stderr).into_owned(),
            };
            if let Some(got) = divide_words(a, b, None) {
                assert_eq!(got, want, "{line}");
                checked += 1;
            }
        }
        assert!(checked > 300, "{checked}");
    }

    #[test]
    fn errors_as_bc_prints_them() {
        let adr = |a: &str, b: &str| d(a, b).err;
        for (a, b, n) in [
            ("3", "0", 5),
            ("3", "0.0", 8),
            ("3", "0.00000", 12),
            ("0", "0", 3),
            ("0.00000", "0.00000", 17),
            ("12", "0", 6),
            ("1.5", "0", 7),
            ("-3", "0", 6),
            ("3", "-0.00000", 13),
            ("-0.00000", "-0.00000", 19),
            ("nan", "nan", 5),
            ("3", "-inf", 7),
            ("100.00000", "0.00000", 20),
            ("1.00000", "0.00000", 18),
            ("00012.5", "0", 8),
            ("01", "0", 3),
        ] {
            assert_eq!(
                adr(a, b),
                format!("Runtime error (func=(main), adr={n}): Divide by zero\n"),
                "{a}/{b}"
            );
        }
        let e = |l: u32| format!("(standard_in) {l}: syntax error\n");
        assert_eq!(d("1 2", "3 4").err, e(1).repeat(2));
        assert_eq!(d("1 2 3", "4").err, e(1));
        assert_eq!(d("1", "2 3").err, e(1));
        assert_eq!(d("", "3").err, e(1));
        assert_eq!(d("3", "").err, e(2));
        assert_eq!(d("1 2", "").err, e(1));
        assert_eq!(d("", "").err, e(1));
    }
}
