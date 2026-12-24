// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `rca-config` (`scripts/rca-config`, 143 lines of Python, queue item 3.7-08): recon-all's parameters
//! kept in a YAML file. `rca-config <source> <updated> <unknown> <arguments ...>` reads the parameters
//! of `<source>` (`$FREESURFER_HOME/etc/recon-config.yaml`), takes from the arguments the flags they
//! name, writes the parameters with their new values to `<updated>` and every other argument, one a
//! line, to `<unknown>`.
//!
//! A parameter with an `action` (`enable`, `disable`) has flags without a value; one with `nargs` takes
//! that many (or `+`: one or more); any other takes one. The arguments are read as Python's `argparse`
//! reads them: only a flag's full name counts (`-flag=value` too), a value never starts with a dash
//! unless it is a negative number or holds a blank, everything after `--` is no flag. Its messages:
//! the usage and `rca-config: error: argument -gca: expected one argument` (status 2).
//!
//! What Python prints when a file is missing (a traceback) is given in one line, its last.

use std::io::Write;

use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Sh, reason};

use crate::yaml::{self, Parameters, Value, get};

/// The script's name.
pub const NAME: &str = "rca-config";

/// `rca-config`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    crate::common::run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    needs_home(sh)?;
    if args.len() < 2 {
        sh.say("USAGE: recon-config source-config updated-config unknown-args-file args...");
        return Err(1);
    }
    if args.len() < 3 {
        return python_error(sh, "IndexError: list index out of range");
    }
    let mut config = read_config(sh, &args[0])?;
    let unknown = apply(sh, &mut config, &args[3..])?;
    let version = sh.var("FS_RECON_VERSION");
    write_python(sh, &args[1], &updated_text(&config, version.as_deref()))?;
    let text: String = unknown.iter().map(|a| format!("{a}\n")).collect();
    write_python(sh, &args[2], &text)
}

/// The launchers' check of `FREESURFER_HOME` (by default none: FS-2023).
pub fn needs_home(sh: &mut Sh) -> Flow {
    match sh.var("FREESURFER_HOME") {
        Some(h) if sh.exists(&h) => Ok(()),
        _ if !sh.reproduce() => Ok(()),
        _ => {
            sh.say("error: freesurfer has not been properly sourced");
            Err(1)
        }
    }
}

/// The last line of a Python traceback, status 1.
pub fn python_error<T>(sh: &mut Sh, line: &str) -> Flow<T> {
    let _ = writeln!(sh.err, "{line}");
    Err(1)
}

/// Python's error for a file that does not open.
pub fn os_error(name: &str, e: &std::io::Error) -> String {
    use std::io::ErrorKind::{IsADirectory, NotFound, PermissionDenied};
    let (kind, n) = match e.kind() {
        NotFound => ("FileNotFoundError", 2),
        PermissionDenied => ("PermissionError", 13),
        IsADirectory => ("IsADirectoryError", 21),
        _ => (
            "OSError",
            larmorx_freesurfer_core::log::errno_of(e).unwrap_or(5),
        ),
    };
    format!("{kind}: [Errno {n}] {}: '{name}'", reason(e))
}

/// The parameters of a file.
pub fn read_config(sh: &mut Sh, name: &str) -> Flow<Parameters> {
    let text = match std::fs::read_to_string(sh.path(name)) {
        Ok(t) => t,
        Err(e) => return python_error(sh, &os_error(name, &e)),
    };
    match yaml::read(&text) {
        Ok(p) => Ok(p),
        Err(e) => {
            let line = format!("larmorx: {}: {name}, line {}: {}", sh.name, e.line, e.why);
            python_error(sh, &line)
        }
    }
}

fn write_python(sh: &mut Sh, name: &str, text: &str) -> Flow {
    match std::fs::write(sh.path(name), text) {
        Ok(()) => Ok(()),
        Err(e) => python_error(sh, &os_error(name, &e)),
    }
}

/// How many values a flag takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Takes {
    /// None: the parameter becomes this truth value.
    Set(bool),
    One,
    Exactly(usize),
    OneOrMore,
}

struct Option_ {
    flag: String,
    parameter: usize,
    takes: Takes,
}

/// The flags the parameters name, or the script's message for a wrong parameter.
fn options(sh: &mut Sh, config: &Parameters) -> Flow<Vec<Option_>> {
    let mut all: Vec<Option_> = Vec::new();
    for (k, (name, keys)) in config.iter().enumerate() {
        let wrong = |what: &str| format!("error: config parameter \"{name}\": {what}");
        let flags = match get(keys, "flags") {
            None | Some(Value::None | Value::Bool(false) | Value::Int(0)) => Vec::new(),
            Some(v) => v.items(),
        };
        if flags.is_empty() {
            sh.say(&wrong("must specify valid flags"));
            return Err(1);
        }
        let takes = match (get(keys, "action"), get(keys, "nargs")) {
            (Some(Value::Text(a)), _) if a == "enable" => Takes::Set(true),
            (Some(Value::Text(a)), _) if a == "disable" => Takes::Set(false),
            (Some(a), _) if *a != Value::None => {
                sh.say(&wrong(&format!("unknown action \"{}\"", a.show())));
                return Err(1);
            }
            (_, Some(Value::Int(0))) => {
                sh.say(&wrong("if nargs is 0, use action specifier instead"));
                return Err(1);
            }
            (_, Some(Value::Int(n))) => Takes::Exactly(usize::try_from(*n).unwrap_or(0)),
            (_, Some(Value::Text(t))) if t == "+" => Takes::OneOrMore,
            _ => Takes::One,
        };
        if get(keys, "value").is_none() {
            sh.say(&wrong("missing default value"));
            return Err(1);
        }
        for f in flags {
            let flag = f.show();
            if all.iter().any(|o| o.flag == flag) {
                return python_error(
                    sh,
                    &format!(
                        "argparse.ArgumentError: argument {flag}: conflicting option string: \
                         {flag}"
                    ),
                );
            }
            all.push(Option_ {
                flag,
                parameter: k,
                takes,
            });
        }
    }
    Ok(all)
}

/// A negative number as argparse takes it (`-1`, `-.5`).
fn negative_number(a: &str) -> bool {
    let Some(d) = a.strip_prefix('-') else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(d)
        || d.split_once('.')
            .is_some_and(|(i, f)| digits(f) && (i.is_empty() || digits(i)))
}

/// Puts the arguments' flags into the parameters; the arguments that are no flag of theirs.
pub fn apply(sh: &mut Sh, config: &mut Parameters, args: &[String]) -> Flow<Vec<String>> {
    let options = options(sh, config)?;
    let find = |a: &str| options.iter().position(|o| o.flag == a);
    // what argparse takes each argument for: a flag with its `=value`, or a plain word
    let mut kinds: Vec<Option<(Option<usize>, Option<String>)>> = Vec::new();
    let mut plain = false;
    for a in args {
        kinds.push(if plain || !a.starts_with('-') || a.len() == 1 {
            None
        } else if a == "--" {
            plain = true;
            None
        } else if let Some(o) = find(a) {
            Some((Some(o), None))
        } else if let Some((f, v)) = a.split_once('=')
            && let Some(o) = find(f)
        {
            Some((Some(o), Some(v.to_owned())))
        } else if negative_number(a) || a.contains(' ') {
            None
        } else {
            Some((None, None))
        });
    }
    let mut unknown = Vec::new();
    let mut k = 0;
    while k < args.len() {
        let Some((Some(o), given)) = kinds[k].clone() else {
            unknown.push(args[k].clone());
            k += 1;
            continue;
        };
        let opt = &options[o];
        let mut values = Vec::new();
        k += 1;
        if let Some(v) = given {
            match opt.takes {
                Takes::Set(_) => {
                    let why = format!("ignored explicit argument {}", python_repr(&v));
                    return usage_error(sh, config, &options, opt, &why);
                }
                Takes::Exactly(n) if n != 1 => {
                    let why = format!("expected {n} arguments");
                    return usage_error(sh, config, &options, opt, &why);
                }
                _ => values.push(v),
            }
        } else {
            let most = match opt.takes {
                Takes::Set(_) => 0,
                Takes::One => 1,
                Takes::Exactly(n) => n,
                Takes::OneOrMore => usize::MAX,
            };
            while values.len() < most && k < args.len() && kinds[k].is_none() && args[k] != "--" {
                values.push(args[k].clone());
                k += 1;
            }
            let why = match opt.takes {
                Takes::One if values.is_empty() => Some("expected one argument".to_owned()),
                Takes::OneOrMore if values.is_empty() => {
                    Some("expected at least one argument".to_owned())
                }
                Takes::Exactly(n) if values.len() != n => Some(format!(
                    "expected {n} argument{}",
                    if n == 1 { "" } else { "s" }
                )),
                _ => None,
            };
            if let Some(why) = why {
                return usage_error(sh, config, &options, opt, &why);
            }
        }
        let new = match opt.takes {
            Takes::Set(b) => Value::Bool(b),
            Takes::One => Value::Text(values.swap_remove(0)),
            _ => Value::List(values.into_iter().map(Value::Text).collect()),
        };
        let keys = &mut config[opt.parameter].1;
        if let Some(slot) = keys.iter_mut().find(|(k, _)| k == "value") {
            slot.1 = new;
        }
    }
    Ok(unknown)
}

/// Python's `repr` of a text.
pub fn python_repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut o = String::from(q);
    for c in s.chars() {
        match c {
            '\t' => o.push_str("\\t"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            c if c < ' ' || ('\x7f'..'\u{a0}').contains(&c) => {
                o.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => {
                if c == q || c == '\\' {
                    o.push('\\');
                }
                o.push(c);
            }
        }
    }
    o.push(q);
    o
}

/// argparse's usage and message on standard error, status 2.
fn usage_error<T>(
    sh: &mut Sh,
    config: &Parameters,
    options: &[Option_],
    opt: &Option_,
    why: &str,
) -> Flow<T> {
    let width = sh
        .var("COLUMNS")
        .and_then(|c| c.parse::<usize>().ok())
        .filter(|&c| c > 0)
        .unwrap_or(80)
        .saturating_sub(2);
    let parts: Vec<String> = options
        .iter()
        .map(|o| {
            let m = config[o.parameter].0.to_uppercase();
            match o.takes {
                Takes::Set(_) => format!("[{}]", o.flag),
                Takes::One => format!("[{} {m}]", o.flag),
                Takes::Exactly(n) => format!("[{}{}]", o.flag, format!(" {m}").repeat(n)),
                Takes::OneOrMore => format!("[{} {m} [{m} ...]]", o.flag),
            }
        })
        .collect();
    let start = format!("usage: {NAME}");
    let one = format!("{start} {}", parts.join(" "));
    let text = if one.len() <= width {
        one
    } else {
        // a line holds what fits before the width, the next ones indented under the first flag
        let indent = " ".repeat(start.len() + 1);
        let mut lines = Vec::new();
        let mut line = start;
        let mut first = true;
        for p in &parts {
            if !first && line.len() + 1 + p.len() > width {
                lines.push(std::mem::replace(&mut line, format!("{indent}{p}")));
            } else {
                line = format!("{line} {p}");
            }
            first = false;
        }
        lines.push(line);
        lines.join("\n")
    };
    let _ = writeln!(
        sh.err,
        "{text}\n{NAME}: error: argument {}: {why}",
        opt.flag
    );
    Err(2)
}

/// The updated file.
pub fn updated_text(config: &Parameters, version: Option<&str>) -> String {
    let mut t = String::from("# auto-generated config file\n");
    if let Some(v) = version {
        t.push_str(&format!("# recon-all version: {v}\n"));
    }
    let list = |v: &Value| match v {
        Value::List(items) => {
            let shown: Vec<String> = items.iter().map(Value::show).collect();
            format!("[{}]", shown.join(", "))
        }
        other => other.show(),
    };
    for (name, keys) in config {
        t.push_str(&format!("\n{name}:\n"));
        let shown = |k: &str| get(keys, k).map_or_else(|| "None".to_owned(), list);
        t.push_str(&format!("    value: {}\n", shown("value")));
        t.push_str(&format!("    flags: {}\n", shown("flags")));
        for k in ["action", "nargs"] {
            if get(keys, k).is_some() {
                t.push_str(&format!("    {k}: {}\n", shown(k)));
                break;
            }
        }
        t.push_str(&format!("    descr: {}\n", shown("descr")));
    }
    t
}
