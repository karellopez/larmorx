// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The YAML `rca-config` and `rca-config2csh` read: a list of parameters, each a name with its own
//! `key: value` lines (`etc/recon-config.yaml` and the file `rca-config` writes):
//!
//! ```yaml
//! # a comment
//! DoRemesh:
//!     value: True
//!     flags: -no-remesh
//!     action: disable
//! ```
//!
//! Values are read as YAML 1.1 reads them (PyYAML's loader): `true`/`yes`/`on` and their opposites
//! are truth values, whole numbers (decimal, `0x`, `0b`, a leading 0 for octal, `_` between
//! digits) and decimals numbers, nothing, `~` and `null` nothing, `[a, b]` lists, anything else
//! text, `'...'` and `"..."` (with their escapes) always text. A form outside this subset (anchors, block texts, nested
//! lists, dates) is an error of the port ([`Error`]), never read wrongly.

/// A value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    List(Vec<Value>),
}

impl Value {
    /// The value as Python's `str` prints it.
    pub fn show(&self) -> String {
        match self {
            Value::None => "None".to_owned(),
            Value::Bool(true) => "True".to_owned(),
            Value::Bool(false) => "False".to_owned(),
            Value::Int(n) => n.to_string(),
            Value::Float(x) => float_repr(*x),
            Value::Text(s) => s.clone(),
            Value::List(v) => {
                let items: Vec<String> = v
                    .iter()
                    .map(|x| match x {
                        Value::Text(s) => format!("'{s}'"),
                        other => other.show(),
                    })
                    .collect();
                format!("[{}]", items.join(", "))
            }
        }
    }

    /// The items of a list, or the value alone.
    pub fn items(&self) -> Vec<Value> {
        match self {
            Value::List(v) => v.clone(),
            other => vec![other.clone()],
        }
    }
}

/// Python's `repr` of a float: the shortest digits that give it back, with an exponent below
/// 1e-4 and from 1e16.
fn float_repr(x: f64) -> String {
    if x.is_nan() {
        return "nan".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    if x != 0.0 && !(1e-4..1e16).contains(&x.abs()) {
        let s = format!("{x:e}");
        let (m, e) = s.split_once('e').expect("an exponent");
        let (sign, digits) = match e.strip_prefix('-') {
            Some(d) => ('-', d),
            None => ('+', e),
        };
        return format!("{m}e{sign}{digits:0>2}");
    }
    format!("{x:?}")
}

/// A line the reader does not take, its number from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub why: &'static str,
}

/// A parameter: its name and its keys with their values, in the file's order (a repeated key
/// keeps its place and takes the later value, as a Python dictionary does).
pub type Parameters = Vec<(String, Vec<(String, Value)>)>;

/// The value of `key` in a parameter.
pub fn get<'a>(keys: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    keys.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// The text of a line without its comment (a `#` at the start or after a blank, outside quotes).
fn without_comment(line: &str) -> &str {
    let mut before = ' ';
    let mut i = 0;
    while let Some(c) = line[i..].chars().next() {
        match c {
            '#' if before == ' ' || before == '\t' => return line[..i].trim_end(),
            // a quote opens a text only where a value starts
            '"' | '\'' if matches!(before, ' ' | '[' | ',') => {
                let Ok((_, rest)) = quoted(&line[i..]) else {
                    break;
                };
                i = line.len() - rest.len();
                before = c;
                continue;
            }
            _ => {}
        }
        before = c;
        i += c.len_utf8();
    }
    line.trim_end()
}

/// The quoted text `s` begins with (`'it''s'`, `"a \"b\" \u00e9"`), and what follows it.
fn quoted(s: &str) -> Result<(String, &str), &'static str> {
    const OPEN: &str = "a quoted text that does not end on its line";
    let mut text = String::new();
    let mut c = s.chars();
    let q = c.next().ok_or(OPEN)?;
    loop {
        match c.next().ok_or(OPEN)? {
            x if x == q => {
                if q == '"' || !c.as_str().starts_with(q) {
                    return Ok((text, c.as_str()));
                }
                c.next();
                text.push(q);
            }
            '\\' if q == '"' => {
                let x = c.next().ok_or(OPEN)?;
                text.push(match x {
                    '0' => '\0',
                    'a' => '\x07',
                    'b' => '\x08',
                    't' | '\t' => '\t',
                    'n' => '\n',
                    'v' => '\x0b',
                    'f' => '\x0c',
                    'r' => '\r',
                    'e' => '\x1b',
                    ' ' | '"' | '\\' | '/' => x,
                    'N' => '\u{85}',
                    '_' => '\u{a0}',
                    'L' => '\u{2028}',
                    'P' => '\u{2029}',
                    'x' | 'u' | 'U' => {
                        let digits = match x {
                            'x' => 2,
                            'u' => 4,
                            _ => 8,
                        };
                        let (code, rest) = c
                            .as_str()
                            .split_at_checked(digits)
                            .ok_or("an escape without its digits")?;
                        c = rest.chars();
                        u32::from_str_radix(code, 16)
                            .ok()
                            .and_then(char::from_u32)
                            .ok_or("an escape that is no character")?
                    }
                    _ => return Err("an escape YAML does not have"),
                });
            }
            x => text.push(x),
        }
    }
}

/// A file's parameters.
pub fn read(text: &str) -> Result<Parameters, Error> {
    let mut all: Parameters = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let err = |why| Error { line: n + 1, why };
        let line = without_comment(raw);
        if line.trim().is_empty() {
            continue;
        }
        let body = line.trim_start_matches(' ');
        if body.starts_with('\t') {
            return Err(err("a tab before a key"));
        }
        let (key, rest) = match body.find(": ") {
            Some(i) => (&body[..i], body[i + 2..].trim()),
            None => match body.strip_suffix(':') {
                Some(k) => (k, ""),
                None => return Err(err("neither a key nor a value")),
            },
        };
        if key.starts_with(['-', '?', '&', '*', '!', '|', '>', '{', '[', '"', '\'']) {
            return Err(err("a key of another kind than a plain name"));
        }
        if body.len() == line.len() {
            if !rest.is_empty() {
                return Err(err("a parameter with a value of its own"));
            }
            all.retain(|(k, _)| k != key);
            all.push((key.to_owned(), Vec::new()));
            continue;
        }
        let value = value(rest).map_err(err)?;
        let Some((_, keys)) = all.last_mut() else {
            return Err(err("a value before the first parameter"));
        };
        match keys.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value,
            None => keys.push((key.to_owned(), value)),
        }
    }
    Ok(all)
}

/// The value a text stands for.
fn value(s: &str) -> Result<Value, &'static str> {
    if let Some(inner) = s.strip_prefix('[') {
        let Some(inner) = inner.strip_suffix(']') else {
            return Err("a list that does not end on its line");
        };
        let mut left = inner.trim();
        let mut v = Vec::new();
        while !left.is_empty() {
            let (item, rest) = if left.starts_with(['"', '\'']) {
                let (text, rest) = quoted(left)?;
                (Value::Text(text), rest.trim_start())
            } else {
                let (item, rest) = left.split_at(left.find(',').unwrap_or(left.len()));
                if item.contains(['[', ']', '{', '}', '"', '\'']) {
                    return Err("a list of other things than plain values");
                }
                (scalar(item.trim())?, rest)
            };
            v.push(item);
            left = match rest.strip_prefix(',') {
                Some(more) => more.trim_start(),
                None if rest.is_empty() => rest,
                None => return Err("something after a quoted text"),
            };
        }
        return Ok(Value::List(v));
    }
    if s.starts_with(['"', '\'']) {
        let (text, rest) = quoted(s)?;
        if !rest.is_empty() {
            return Err("something after a quoted text");
        }
        return Ok(Value::Text(text));
    }
    scalar(s)
}

fn scalar(s: &str) -> Result<Value, &'static str> {
    if s.starts_with(['&', '*', '!', '|', '>', '{', '%', '@', '`']) {
        return Err("an anchor, a tag, a block text or a reserved sign");
    }
    if s.contains(": ") {
        return Err("a value that holds a key");
    }
    Ok(match s {
        "" | "~" | "null" | "Null" | "NULL" => Value::None,
        "yes" | "Yes" | "YES" | "true" | "True" | "TRUE" | "on" | "On" | "ON" => Value::Bool(true),
        "no" | "No" | "NO" | "false" | "False" | "FALSE" | "off" | "Off" | "OFF" => {
            Value::Bool(false)
        }
        _ => match (int(s), float(s)) {
            (Some(n), _) => Value::Int(n),
            (None, Some(x)) => Value::Float(x),
            _ => Value::Text(s.to_owned()),
        },
    })
}

fn int(s: &str) -> Option<i64> {
    let (sign, d) = match s.strip_prefix(['-', '+']) {
        Some(d) => (if s.starts_with('-') { -1 } else { 1 }, d),
        None => (1, s),
    };
    let first = d.bytes().next()?;
    if !first.is_ascii_digit() {
        return None;
    }
    if d.contains(':') {
        return (first != b'0').then(|| sixties(d))?.map(|n| sign * n);
    }
    let plain = d.replace('_', "");
    let n = if plain == "0" {
        0
    } else if let Some(b) = plain.strip_prefix("0b") {
        i64::from_str_radix(b, 2).ok()?
    } else if let Some(h) = plain.strip_prefix("0x") {
        i64::from_str_radix(h, 16).ok()?
    } else if let Some(o) = plain.strip_prefix('0') {
        i64::from_str_radix(o, 8).ok()?
    } else {
        plain.parse().ok()?
    };
    Some(sign * n)
}

/// A number in base 60 (`1:30` is 90): digits, then after each `:` a number up to 59.
fn sixties(d: &str) -> Option<i64> {
    let mut parts = d.split(':');
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit() || b == b'_');
    let first = parts.next().filter(|t| digits(t))?;
    let mut n: i64 = first.replace('_', "").parse().ok()?;
    for p in parts {
        let below = match p.as_bytes() {
            [a] | [b'0'..=b'5', a] => a.is_ascii_digit(),
            _ => false,
        };
        n = n
            .checked_mul(60)?
            .checked_add(p.parse().ok().filter(|_| below)?)?;
    }
    Some(n)
}

fn float(s: &str) -> Option<f64> {
    let d = s.strip_prefix(['-', '+']).unwrap_or(s);
    if let Some((whole, part)) = d.split_once('.').filter(|(w, _)| w.contains(':')) {
        let n = sixties(whole).filter(|_| part.bytes().all(|b| b.is_ascii_digit() || b == b'_'))?;
        let x: f64 = format!("0{}", format!(".{part}0").replace('_', ""))
            .parse()
            .ok()?;
        let x = n as f64 + x;
        return Some(if s.starts_with('-') { -x } else { x });
    }
    match d {
        ".inf" | ".Inf" | ".INF" => {
            return Some(if s.starts_with('-') {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            });
        }
        ".nan" | ".NaN" | ".NAN" => return Some(f64::NAN),
        _ => {}
    }
    // a decimal point is needed, and an exponent has its sign
    let (m, e) = match d.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e)),
        None => (d, None),
    };
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit() || b == b'_');
    let (a, b) = m.split_once('.')?;
    if !digits(a) || !digits(b) || (a.is_empty() && b.is_empty()) {
        return None;
    }
    if let Some(e) = e {
        let t = e.strip_prefix(['-', '+'])?;
        if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    s.replace('_', "").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_as_yaml_reads_them() {
        for (s, v) in [
            ("True", Value::Bool(true)),
            ("off", Value::Bool(false)),
            ("0", Value::Int(0)),
            ("010", Value::Int(8)),
            ("0.5", Value::Float(0.5)),
            ("1:30", Value::Int(90)),
            ("-1:02:3", Value::Int(-3723)),
            ("1:30.5", Value::Float(90.5)),
            ("1:60", Value::Text("1:60".into())),
            ("01:30", Value::Text("01:30".into())),
            ("a:30", Value::Text("a:30".into())),
            ("1e-3", Value::Text("1e-3".into())),
            ("1.0e-3", Value::Float(0.001)),
            ("", Value::None),
            (
                "RB_all_2020-01-02.gca",
                Value::Text("RB_all_2020-01-02.gca".into()),
            ),
            ("\"1\"", Value::Text("1".into())),
            (
                "[a, 2]",
                Value::List(vec![Value::Text("a".into()), Value::Int(2)]),
            ),
        ] {
            assert_eq!(value(s), Ok(v), "{s}");
        }
        let text = |t: &str| Value::Text(t.into());
        for (s, v) in [
            ("'it''s'", text("it's")),
            ("'a \\n b'", text("a \\n b")),
            (
                r#""say \"no\" \\ \t\x41\u00e9\U0001f600\N""#,
                text("say \"no\" \\ \tA\u{e9}\u{1f600}\u{85}"),
            ),
            (
                "['a, b', \"c\" , 3,]",
                Value::List(vec![text("a, b"), text("c"), Value::Int(3)]),
            ),
        ] {
            assert_eq!(value(s), Ok(v), "{s}");
        }
        for s in [
            r#""a"#,
            r#""\q""#,
            "'a' b",
            r#""\x4""#,
            r#""\ud800""#,
            "['a' b]",
            "[a 'b']",
        ] {
            assert!(value(s).is_err(), "{s}");
        }
        for (line, kept) in [
            ("a: 'it''s # not' # x", "a: 'it''s # not'"),
            (r#"a: "\" # not" # x"#, r#"a: "\" # not""#),
            ("a: it's # x", "a: it's"),
            ("a: 'open # x", "a: 'open # x"),
        ] {
            assert_eq!(without_comment(line), kept);
        }
        assert_eq!(Value::Float(1e-5).show(), "1e-05");
        assert_eq!(Value::Float(2.0).show(), "2.0");
        assert!(value("&a").is_err() && value("|").is_err());
    }

    #[test]
    fn a_file() {
        let f = "# c\n\nA:\n    value: x # y\n    flags: -a\nB:\n    value: \n";
        let p = read(f).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(get(&p[0].1, "value"), Some(&Value::Text("x".into())));
        assert_eq!(get(&p[1].1, "value"), Some(&Value::None));
        assert_eq!(read("A: 1\n").unwrap_err().line, 1);
    }
}
