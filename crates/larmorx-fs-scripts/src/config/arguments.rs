// SPDX-License-Identifier: Apache-2.0
//! The parameters of recon-all and the arguments that change them: which argument is a flag, which words it takes, and what is said of a wrong one
//! (`specs/freesurfer-small-scripts.md` §10).

use std::fmt::Write;

use larmorx_core::python::argparse::formatter_width;

use super::value::Value;
use crate::python::repr;

const PROGRAM: &str = "rca-config";

/// What ends the script.
pub(super) enum Wrong {
    /// The script's own words, or its usage and an error.
    Said(String),
    /// Python's error.
    Python(String),
}

/// How many words a flag takes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Taking {
    /// None: the parameter becomes this.
    Switch(bool),
    One,
    Exactly(usize),
    /// `?`, `*`, `+`.
    AtMostOne,
    Any,
    Some,
    /// `...`: every argument that follows.
    Rest,
}

pub(super) struct Parameter {
    name: Value,
    entry: Value,
    flags: Vec<String>,
    taking: Taking,
    value: Value,
}

impl Parameter {
    /// The parameter `name`, checked; `before`: those before it.
    pub fn new(name: Value, entry: Value, before: &[Parameter]) -> Result<Parameter, Wrong> {
        let shown = name.text();
        let said =
            |text: String| Wrong::Said(format!("error: config parameter \"{shown}\": {text}"));
        if !matches!(entry, Value::Map(_)) {
            let text = format!("'{}' object has no attribute 'get'", entry.kind());
            return Err(Wrong::Python(format!("AttributeError: {text}")));
        }
        let given = |key| entry.get(key).filter(|v| **v != Value::None);
        let flags = match given("flags").filter(|v| v.is_true()) {
            Some(Value::List(flags)) => flags.clone(),
            Some(flag) => vec![flag.clone()],
            None => return Err(said("must specify valid flags".into())),
        };
        let mut wrong = None;
        let taking = match (given("action"), given("nargs")) {
            (Some(Value::Text(what)), _) if what == "enable" => Taking::Switch(true),
            (Some(Value::Text(what)), _) if what == "disable" => Taking::Switch(false),
            (Some(what), _) => {
                return Err(said(format!("unknown action \"{}\"", what.text())));
            }
            (None, None) => Taking::One,
            (None, Some(Value::Whole(n))) if n == "0" => {
                let text = "if nargs is 0, use action specifier instead";
                return Err(said(text.into()));
            }
            (None, Some(Value::Whole(n))) => Taking::Exactly(n.parse().unwrap_or(0)),
            (None, Some(Value::Text(n))) => match &n[..] {
                "?" => Taking::AtMostOne,
                "*" => Taking::Any,
                "+" => Taking::Some,
                "..." => Taking::Rest,
                _ => {
                    wrong = Some("ValueError: invalid nargs value".to_owned());
                    Taking::One
                }
            },
            (None, Some(_)) => {
                wrong = Some("ValueError: invalid nargs value".to_owned());
                Taking::One
            }
        };
        let Some(value) = entry.get("value").cloned() else {
            return Err(said("missing default value".into()));
        };
        let mut own: Vec<String> = Vec::new();
        for flag in &flags {
            let Value::Text(flag) = flag else {
                let text = format!("'{}' object is not subscriptable", flag.kind());
                return Err(Wrong::Python(format!("TypeError: {text}")));
            };
            if !flag.starts_with('-') {
                let text = if flag.is_empty() {
                    "IndexError: string index out of range"
                } else {
                    "ValueError: dest supplied twice for positional argument"
                };
                return Err(Wrong::Python(text.into()));
            }
            if let Some(text) = wrong {
                return Err(Wrong::Python(text));
            }
            let mut taken = before.iter().flat_map(|p| &p.flags).chain(&own);
            if taken.any(|f| f == flag) {
                let text = format!("argument {flag}: conflicting option string: {flag}");
                return Err(Wrong::Python(format!("argparse.ArgumentError: {text}")));
            }
            own.push(flag.clone());
        }
        Ok(Parameter {
            name,
            flags: own,
            taking,
            value,
            entry,
        })
    }

    /// The parameter as the updated file has it; false where it has no description, which ends the script there.
    pub fn write(&self, text: &mut String) -> bool {
        let shown = |v: &Value| match v {
            Value::List(items) => format!("[{}]", Value::items(items).join(", ")),
            other => other.text(),
        };
        let _ = writeln!(
            text,
            "\n{}:\n    value: {}",
            self.name.text(),
            shown(&self.value)
        );
        for key in ["flags", "action", "nargs"] {
            // (a parameter with an action is written without its count)
            let left_out = key == "nargs" && self.entry.get("action").is_some();
            if let Some(v) = self.entry.get(key).filter(|_| !left_out) {
                let _ = writeln!(text, "    {key}: {}", shown(v));
            }
        }
        let Some(described) = self.entry.get("descr") else {
            return false;
        };
        let _ = writeln!(text, "    descr: {}", described.text());
        true
    }
}

/// Whether a word is a negative number.
fn negative(word: &str) -> bool {
    let digits = |t: &str| t.bytes().all(|c| c.is_ascii_digit());
    word.strip_prefix('-')
        .is_some_and(|n| match n.split_once('.') {
            Some((before, after)) => digits(before) && digits(after) && !after.is_empty(),
            None => digits(n) && !n.is_empty(),
        })
}

/// What an argument is.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Word,
    /// A flag: its parameter, its name, the value that a `=` gives it.
    Flag(usize, String, Option<String>),
    /// Something else that begins with a dash.
    Unknown,
    /// `--`: what follows is words.
    Dashes,
}

/// Gives the parameters what the arguments say; the arguments that nobody takes.
pub(super) fn take(
    known: &mut [Parameter],
    given: &[String],
    columns: Option<&str>,
) -> Result<Vec<String>, Wrong> {
    if !known
        .iter()
        .all(|p| matches!(p.name, Value::Text(_) | Value::None))
    {
        let text = "TypeError: hasattr(): attribute name must be string";
        return Err(Wrong::Python(text.into()));
    }
    let named = |known: &[Parameter], flag: &str| {
        known.iter().position(|p| p.flags.iter().any(|f| f == flag))
    };
    let numbers = known.iter().flat_map(|p| &p.flags).any(|f| negative(f));
    let mut after = false;
    let kinds: Vec<Kind> = given
        .iter()
        .map(|word| {
            if after || !word.starts_with('-') {
                return Kind::Word;
            }
            if word == "--" {
                after = true;
                return Kind::Dashes;
            }
            if let Some(k) = named(known, word) {
                return Kind::Flag(k, word.clone(), None);
            }
            if let Some((flag, value)) = word.split_once('=')
                && let Some(k) = named(known, flag)
            {
                return Kind::Flag(k, flag.into(), Some(value.into()));
            }
            if word == "-" || (negative(word) && !numbers) || word.contains(' ') {
                return Kind::Word;
            }
            Kind::Unknown
        })
        .collect();
    let mut left = Vec::new();
    let mut at = 0;
    while at < given.len() {
        let Kind::Flag(k, flag, value) = &kinds[at] else {
            left.push(given[at].clone());
            at += 1;
            continue;
        };
        at += 1;
        let (mut k, mut flag, mut value) = (*k, flag.clone(), value.clone());
        while let Some(text) = value.take() {
            let wrong = |known: &[Parameter], what: String| {
                Wrong::Said(
                    usage(known, columns) + &format!("{PROGRAM}: error: argument {flag}: {what}\n"),
                )
            };
            match known[k].taking {
                Taking::Switch(on) => {
                    // (`-ab=c` is read as `-ab -c` where that is a flag)
                    let mut letters = text.chars();
                    let first = letters.next();
                    if !flag.starts_with("--") {
                        let Some(first) = first else {
                            let text = "IndexError: string index out of range";
                            return Err(Wrong::Python(text.into()));
                        };
                        let short = format!("-{first}");
                        if let Some(next) = named(known, &short) {
                            known[k].value = Value::Bool(on);
                            let rest: String = letters.collect();
                            (k, flag) = (next, short);
                            if rest.is_empty() {
                                break;
                            }
                            value = Some(rest);
                            continue;
                        }
                    }
                    let what = format!("ignored explicit argument {}", repr(&text));
                    return Err(wrong(known, what));
                }
                Taking::Exactly(n) if n != 1 => return Err(wrong(known, expected(n))),
                Taking::One | Taking::AtMostOne => known[k].value = Value::Text(text),
                _ => known[k].value = Value::List(vec![Value::Text(text)]),
            }
            flag.clear();
        }
        if flag.is_empty() {
            continue;
        }
        let words = kinds[at..].iter().take_while(|k| **k == Kind::Word).count();
        let taken = match known[k].taking {
            Taking::Switch(_) => Ok(0),
            Taking::One if words == 0 => Err("expected one argument".into()),
            Taking::One => Ok(1),
            Taking::Exactly(n) if words < n => Err(expected(n)),
            Taking::Exactly(n) => Ok(n),
            Taking::AtMostOne => Ok(words.min(1)),
            Taking::Some if words == 0 => Err("expected at least one argument".into()),
            Taking::Some | Taking::Any => Ok(words),
            Taking::Rest => Ok(kinds[at..]
                .iter()
                .take_while(|k| **k != Kind::Dashes)
                .count()),
        };
        let taken = taken.map_err(|what| {
            Wrong::Said(
                usage(known, columns) + &format!("{PROGRAM}: error: argument {flag}: {what}\n"),
            )
        })?;
        let mut words = given[at..at + taken].iter().cloned().map(Value::Text);
        known[k].value = match known[k].taking {
            Taking::Switch(on) => Value::Bool(on),
            Taking::One | Taking::AtMostOne => words.next().unwrap_or(Value::None),
            _ => Value::List(words.collect()),
        };
        at += taken;
    }
    // (a parameter without a name gets its flag's, which the script then does not find)
    match known.iter().find(|p| p.name == Value::None) {
        Some(p) => {
            let name = repr(&called(&p.name, &p.flags[0]));
            Err(Wrong::Python(format!("KeyError: {name}")))
        }
        None => Ok(left),
    }
}

/// A parameter's name for its values, by its flag where it has none.
fn called(name: &Value, flag: &str) -> String {
    match name {
        Value::None => flag.trim_start_matches('-').replace('-', "_"),
        name => name.text(),
    }
}

fn expected(n: usize) -> String {
    let what = if n == 1 { "argument" } else { "arguments" };
    format!("expected {n} {what}")
}

/// The usage, in lines as wide as the terminal (`argparse`'s: the flags stand under the first one, or on lines of their own where the
/// program's name takes most of a line).
fn usage(known: &[Parameter], columns: Option<&str>) -> String {
    const FIRST: &str = "usage: ";
    let mut parts = Vec::new();
    for p in known {
        for flag in &p.flags {
            let name = called(&p.name, flag).to_uppercase();
            let words = match p.taking {
                Taking::Switch(_) => String::new(),
                Taking::One => format!(" {name}"),
                Taking::Exactly(n) => format!(" {}", vec![&name[..]; n].join(" ")),
                Taking::AtMostOne => format!(" [{name}]"),
                Taking::Any => format!(" [{name} [{name} ...]]"),
                Taking::Some => format!(" {name} [{name} ...]"),
                Taking::Rest => " ...".to_owned(),
            };
            parts.push(format!("[{flag}{words}]"));
        }
    }
    let wide = usize::try_from(formatter_width(columns, None))
        .unwrap_or(0)
        .max(11);
    let long = |text: &str| text.chars().count();
    let whole = format!("{FIRST}{PROGRAM} {}", parts.join(" "));
    if long(&whole) <= wide {
        return whole + "\n";
    }
    let own = FIRST.len() + PROGRAM.len();
    let beside = 4 * own <= 3 * wide;
    let inside = if beside { own + 1 } else { FIRST.len() };
    let mut lines = vec![format!("{FIRST}{PROGRAM}")];
    let mut filled = beside;
    for part in parts {
        let line = lines
            .last_mut()
            .filter(|line| filled && long(line) + 1 + long(&part) <= wide);
        match line {
            Some(line) => *line = format!("{line} {part}"),
            None => lines.push(" ".repeat(inside) + &part),
        }
        filled = true;
    }
    lines.join("\n") + "\n"
}
