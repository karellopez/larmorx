// SPDX-License-Identifier: Apache-2.0
//! The values of a file of parameters as Python holds and prints them, and what a plain word of YAML 1.1 stands for.

use larmorx_core::python::number::float_repr;

use crate::python::repr;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    None,
    Bool(bool),
    /// A whole number of any length, as it is printed.
    Whole(String),
    Number(f64),
    Text(String),
    /// A day, or a day and a time: as `str` and as `repr` print it.
    Time(String, String),
    List(Vec<Value>),
    Map(Vec<(Value, Value)>),
}

impl Value {
    /// Python's `str(value)`.
    pub fn text(&self) -> String {
        match self {
            Value::Text(s) => s.clone(),
            Value::Time(s, _) => s.clone(),
            other => other.repr(),
        }
    }

    /// Python's `repr(value)`.
    pub fn repr(&self) -> String {
        match self {
            Value::None => "None".into(),
            Value::Bool(true) => "True".into(),
            Value::Bool(false) => "False".into(),
            Value::Whole(n) => n.clone(),
            Value::Number(x) => float_repr(*x),
            Value::Text(s) => repr(s),
            Value::Time(_, r) => r.clone(),
            Value::List(items) => {
                let items: Vec<String> = items.iter().map(Value::repr).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Map(pairs) => {
                let pair = |(k, v): &(Value, Value)| format!("{}: {}", k.repr(), v.repr());
                let pairs: Vec<String> = pairs.iter().map(pair).collect();
                format!("{{{}}}", pairs.join(", "))
            }
        }
    }

    /// The items as `str` prints each.
    pub fn items(items: &[Value]) -> Vec<String> {
        items.iter().map(Value::text).collect()
    }

    /// What Python calls the value's type.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::None => "NoneType",
            Value::Bool(_) => "bool",
            Value::Whole(_) => "int",
            Value::Number(_) => "float",
            Value::Text(_) => "str",
            Value::Time(s, _) if s.len() == 10 => "datetime.date",
            Value::Time(..) => "datetime.datetime",
            Value::List(_) => "list",
            Value::Map(_) => "dict",
        }
    }

    /// Whether Python takes it for true.
    pub fn is_true(&self) -> bool {
        match self {
            Value::None => false,
            Value::Bool(b) => *b,
            Value::Whole(n) => n != "0",
            Value::Number(x) => *x != 0.0,
            Value::Text(s) => !s.is_empty(),
            Value::Time(..) => true,
            Value::List(items) => !items.is_empty(),
            Value::Map(pairs) => !pairs.is_empty(),
        }
    }

    /// A map's value under a word.
    pub fn get(&self, key: &str) -> Option<&Value> {
        let Value::Map(pairs) = self else {
            return None;
        };
        let named = |k: &Value| matches!(k, Value::Text(s) if s == key);
        pairs.iter().find(|(k, _)| named(k)).map(|(_, v)| v)
    }

    /// Whether two keys of a map are one: numbers by what they are worth.
    pub fn same_key(&self, other: &Value) -> bool {
        let worth = |v: &Value| match v {
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            Value::Whole(n) => n.parse().ok(),
            Value::Number(x) => Some(*x),
            _ => None,
        };
        self == other || worth(self).is_some_and(|w| worth(other) == Some(w))
    }
}

/// What a word without quotes stands for; an error in Python's words for a day that is none.
pub(super) fn plain(word: &str) -> Result<Value, String> {
    Ok(match word {
        "" | "~" | "null" | "Null" | "NULL" => Value::None,
        "yes" | "Yes" | "YES" | "true" | "True" | "TRUE" | "on" | "On" | "ON" => Value::Bool(true),
        "no" | "No" | "NO" | "false" | "False" | "FALSE" | "off" | "Off" | "OFF" => {
            Value::Bool(false)
        }
        _ => {
            if let Some(n) = whole(word) {
                Value::Whole(n)
            } else if let Some(x) = number(word) {
                Value::Number(x)
            } else if let Some(time) = time(word) {
                time?
            } else {
                Value::Text(word.into())
            }
        }
    })
}

/// A sign and what comes after it.
fn signed(word: &str) -> (bool, &str) {
    match word.as_bytes().first() {
        Some(b'-') => (true, &word[1..]),
        Some(b'+') => (false, &word[1..]),
        _ => (false, word),
    }
}

/// Whether a text is one digit at least and then digits and `_`.
fn digits(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
        && text.bytes().all(|c| c.is_ascii_digit() || c == b'_')
}

/// The parts of a number of the base 60 after its first, each 0 to 59 in one or two digits.
fn sixties(parts: &[&str]) -> bool {
    let two = |p: &str| {
        matches!(p.len(), 1 | 2)
            && p.bytes().all(|c| c.is_ascii_digit())
            && p.parse().is_ok_and(|n: u8| n < 60)
    };
    !parts.is_empty() && parts.iter().all(|p| two(p))
}

/// A whole number: decimal, `0b`, `0x`, with a first 0 to the base 8, or of parts of 60 (`1:30`).
fn whole(word: &str) -> Option<String> {
    let (minus, rest) = signed(word);
    let clean: String = rest.chars().filter(|&c| c != '_').collect();
    let of = |base: u32, digits: &str| {
        let values: Option<Vec<u32>> = digits.chars().map(|c| c.to_digit(base)).collect();
        values.filter(|v| !v.is_empty()).map(|v| decimal(base, &v))
    };
    let first = rest.as_bytes().first()?;
    let text = if let Some(bits) = clean.strip_prefix("0b").filter(|_| rest.starts_with("0b")) {
        of(2, bits)?
    } else if let Some(hex) = clean.strip_prefix("0x").filter(|_| rest.starts_with("0x")) {
        of(16, hex)?
    } else if rest.contains(':') {
        let parts: Vec<&str> = rest.split(':').collect();
        if !digits(parts[0]) || *first == b'0' || !sixties(&parts[1..]) {
            return None;
        }
        let clean = parts[0].replace('_', "");
        let lead = clean.chars().filter_map(|c| c.to_digit(10));
        // (the first part's own digits, then a digit to the base 60 for each part)
        let mut number = lead.fold(Vec::new(), |n, d| times_plus(n, 10, d));
        for part in &parts[1..] {
            number = times_plus(number, 60, part.parse().ok()?);
        }
        printed(&number)
    } else if !digits(rest) {
        return None;
    } else if clean.len() > 1 && *first == b'0' {
        of(8, &clean)?
    } else {
        of(10, &clean)?
    };
    Some(if minus && text != "0" {
        format!("-{text}")
    } else {
        text
    })
}

/// A number's decimal digits, the last first: `n` times `by` plus `add`.
fn times_plus(mut n: Vec<u32>, by: u32, add: u32) -> Vec<u32> {
    let mut carry = add;
    for d in &mut n {
        let v = *d * by + carry;
        (*d, carry) = (v % 10, v / 10);
    }
    while carry > 0 {
        n.push(carry % 10);
        carry /= 10;
    }
    n
}

fn printed(n: &[u32]) -> String {
    let text: String = n
        .iter()
        .rev()
        .map(|d| char::from(b'0' + *d as u8))
        .collect();
    if text.is_empty() { "0".into() } else { text }
}

fn decimal(base: u32, digits: &[u32]) -> String {
    let n = digits
        .iter()
        .fold(Vec::new(), |n, &d| times_plus(n, base, d));
    printed(&n)
}

/// A number with a point: `1.5`, `.5`, `1.0e+3` (an exponent needs its sign), `1:30.5`, `.inf`, `.nan`.
fn number(word: &str) -> Option<f64> {
    if matches!(word, ".nan" | ".NaN" | ".NAN") {
        return Some(f64::NAN);
    }
    let (minus, rest) = signed(word);
    let sign = if minus { -1.0 } else { 1.0 };
    if matches!(rest, ".inf" | ".Inf" | ".INF") {
        return Some(sign * f64::INFINITY);
    }
    let (before, after) = rest.split_once('.')?;
    if rest.contains(':') {
        let parts: Vec<&str> = before.split(':').collect();
        let fraction = after.bytes().all(|c| c.is_ascii_digit() || c == b'_');
        if !digits(parts[0]) || !sixties(&parts[1..]) || !fraction {
            return None;
        }
        let last = format!("{}.{after}", parts[parts.len() - 1]).replace('_', "");
        let first = parts[..parts.len() - 1].iter();
        let whole = first.fold(0.0, |n, p| {
            n * 60.0 + p.replace('_', "").parse().unwrap_or(0.0)
        });
        return Some(sign * (whole * 60.0 + last.parse::<f64>().ok()?));
    }
    let (fraction, exponent) = match after.find(['e', 'E']) {
        Some(k) => (&after[..k], Some(&after[k + 1..])),
        None => (after, None),
    };
    let power = |e: &str| {
        e.starts_with(['+', '-']) && e.len() > 1 && e[1..].bytes().all(|c| c.is_ascii_digit())
    };
    let good = if before.is_empty() {
        // (without digits before the point a sign makes it a word)
        rest.len() == word.len() && digits(fraction)
    } else {
        digits(before) && fraction.bytes().all(|c| c.is_ascii_digit() || c == b'_')
    };
    if !good || !exponent.is_none_or(power) {
        return None;
    }
    let text = rest.replace('_', "");
    text.parse::<f64>().ok().map(|x| sign * x)
}

/// A day (`2026-12-25`), or a day and a time.
fn time(word: &str) -> Option<Result<Value, String>> {
    let number = |text: &str, few: usize, most: usize| -> Option<u32> {
        let good = (few..=most).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_digit());
        good.then(|| text.parse().ok()).flatten()
    };
    let rest = word.get(..4).filter(|y| number(y, 4, 4).is_some())?;
    let year = number(rest, 4, 4)?;
    let mut parts = word[4..].strip_prefix('-')?.splitn(2, '-');
    let (month, rest) = (parts.next()?, parts.next()?);
    let end = rest.find(|c: char| !c.is_ascii_digit());
    let (day, clock) = rest.split_at(end.unwrap_or(rest.len()));
    if clock.is_empty() {
        // (a day alone has two digits everywhere)
        let (month, day) = (number(month, 2, 2)?, number(day, 2, 2)?);
        return Some(
            day_of(year, month, day)
                .map(|text| Value::Time(text, format!("datetime.date({year}, {month}, {day})"))),
        );
    }
    let (month, day) = (number(month, 1, 2)?, number(day, 1, 2)?);
    let clock = match clock.strip_prefix(['T', 't']) {
        Some(rest) => rest,
        None => clock
            .strip_prefix([' ', '\t'])?
            .trim_start_matches([' ', '\t']),
    };
    let (clock, zone) = zone_of(clock)?;
    let (clock, fraction) = match clock.split_once('.') {
        Some((c, f)) if f.bytes().all(|c| c.is_ascii_digit()) => (c, f),
        Some(_) => return None,
        None => (clock, ""),
    };
    let mut parts = clock.split(':');
    let mut part = |few| parts.next().and_then(|t| number(t, few, 2));
    let (hour, minute, second) = (part(1)?, part(2)?, part(2)?);
    if parts.next().is_some() {
        return None;
    }
    let micro: u32 = format!("{fraction:0<6}")[..6].parse().ok()?;
    let checked = day_of(year, month, day).and_then(|text| {
        for (value, most, what) in [
            (hour, 23, "hour must be in 0..23"),
            (minute, 59, "minute must be in 0..59"),
            (second, 59, "second must be in 0..59"),
        ] {
            if value > most {
                return Err(format!("ValueError: {what}"));
            }
        }
        Ok(text)
    });
    let made = checked.map(|date| {
        let small = if micro > 0 {
            format!(".{micro:06}")
        } else {
            String::new()
        };
        let mut repr = format!("datetime.datetime({year}, {month}, {day}, {hour}, {minute}");
        if second > 0 || micro > 0 {
            repr += &format!(", {second}");
        }
        if micro > 0 {
            repr += &format!(", {micro}");
        }
        let (mut end, minutes) = (String::new(), zone.unwrap_or(0));
        if zone.is_some() {
            let sign = if minutes < 0 { '-' } else { '+' };
            let far = minutes.abs();
            end = format!("{sign}{:02}:{:02}", far / 60, far % 60);
            repr += ", tzinfo=datetime.timezone";
            repr += &match minutes {
                0 => ".utc".to_owned(),
                m if m < 0 => format!("(datetime.timedelta(days=-1, seconds={}))", 86_400 + m * 60),
                m => format!("(datetime.timedelta(seconds={}))", m * 60),
            };
        }
        let text = format!("{date} {hour:02}:{minute:02}:{second:02}{small}{end}");
        Value::Time(text, repr + ")")
    });
    Some(made)
}

/// A time without its zone, and the zone in minutes.
fn zone_of(clock: &str) -> Option<(&str, Option<i32>)> {
    let blank = |t: &'_ str| t.trim_end_matches([' ', '\t']).len();
    if let Some(rest) = clock.strip_suffix('Z') {
        return Some((&rest[..blank(rest)], Some(0)));
    }
    let Some(at) = clock.rfind(['+', '-']) else {
        return Some((clock, None));
    };
    let zone = &clock[at + 1..];
    let (hours, minutes) = zone.split_once(':').unwrap_or((zone, "0"));
    let good = |t: &str, few| (few..=2).contains(&t.len()) && t.bytes().all(|c| c.is_ascii_digit());
    if !good(hours, 1) || !(good(minutes, 2) || !zone.contains(':')) {
        return None;
    }
    let far: i32 = hours.parse::<i32>().ok()? * 60 + minutes.parse::<i32>().ok()?;
    let far = if clock.as_bytes()[at] == b'-' {
        -far
    } else {
        far
    };
    Some((&clock[..blank(&clock[..at])], Some(far)))
}

/// A day's text, or Python's words for a day that is none.
fn day_of(year: u32, month: u32, day: u32) -> Result<String, String> {
    if year == 0 {
        return Err("ValueError: year 0 is out of range".into());
    }
    if !(1..=12).contains(&month) {
        return Err("ValueError: month must be in 1..12".into());
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let long = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=long).contains(&day) {
        return Err("ValueError: day is out of range for month".into());
    }
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words() {
        for (word, text) in [
            ("007", "7"),
            ("08", "'08'"),
            ("0x1F", "31"),
            ("-0b101", "-5"),
            ("1_000", "1000"),
            ("1:30", "90"),
            ("01:30", "'01:30'"),
            ("190:20:30", "685230"),
            ("12345678901234567890", "12345678901234567890"),
            ("0xffffffffffffffffffff", "1208925819614629174706175"),
            ("1e3", "'1e3'"),
            ("1.0e3", "'1.0e3'"),
            ("1.0e+3", "1000.0"),
            (".5", "0.5"),
            ("-.5", "'-.5'"),
            ("2.", "2.0"),
            ("1:30.5", "90.5"),
            ("+.INF", "inf"),
            ("-", "'-'"),
            ("+", "'+'"),
            ("0", "0"),
            ("-0", "0"),
            ("Yes", "True"),
            ("yES", "'yES'"),
            ("2026-12-25", "datetime.date(2026, 12, 25)"),
            ("2026-1-5", "'2026-1-5'"),
            (
                "2001-12-14 21:59:43 -5",
                "datetime.datetime(2001, 12, 14, 21, 59, 43, tzinfo=datetime.timezone(datetime.timedelta(days=-1, seconds=68400)))",
            ),
        ] {
            assert_eq!(plain(word).unwrap().repr(), text, "{word}");
        }
        let end = plain("2023-02-29").unwrap_err();
        assert_eq!(end, "ValueError: day is out of range for month");
    }

    #[test]
    fn python_prints() {
        let list = Value::List(vec![
            Value::Text("it's".into()),
            Value::List(vec![Value::Text("y".into()), Value::Number(1.5)]),
        ]);
        assert_eq!(list.text(), "[\"it's\", ['y', 1.5]]");
        assert_eq!(Value::items(&[list]), ["[\"it's\", ['y', 1.5]]"]);
    }
}
