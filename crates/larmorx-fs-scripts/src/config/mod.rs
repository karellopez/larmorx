// SPDX-License-Identifier: Apache-2.0
//! recon-all's parameters (`specs/freesurfer-small-scripts.md` §10, §11): `rca-config` reads them from a file, changes those that the command
//! line names and writes them again; `rca-config2csh` gives them as lines of the shell.

mod arguments;
mod value;
mod yaml;

use std::fmt::Write;

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use crate::python::{end, os_error, sourced, text_of, too_few};
use arguments::Parameter;
use value::Value;

/// The parameters of a file: each one's name and what stands under it.
fn parameters(p: &mut Process, name: &[u8]) -> Result<Vec<(Value, Value)>, Stop> {
    let read = text_of(name).and_then(|text| yaml::read(&text, &String::from_utf8_lossy(name)));
    match read {
        Ok(Value::Map(found)) => Ok(found),
        Ok(other) => {
            let text = format!("'{}' object has no attribute 'items'", other.kind());
            Err(end(p, &format!("AttributeError: {text}")))
        }
        Err(text) => Err(end(p, &text)),
    }
}

/// `rca-config <source> <updated> <unknown> [<argument> ...]`.
pub(crate) fn rca_config(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    sourced(p)?;
    let args = argv.get(1..).unwrap_or_default();
    let [source, updated, rest @ ..] = args else {
        p.put_out(b"USAGE: recon-config source-config updated-config unknown-args-file args...\n");
        return Ok(1);
    };
    let Some((unknown, given)) = rest.split_first() else {
        return Err(too_few(p));
    };
    let found = parameters(p, source)?;
    let mut known: Vec<Parameter> = Vec::new();
    for (name, entry) in found {
        let checked = Parameter::new(name, entry, &known);
        match checked {
            Ok(parameter) => known.push(parameter),
            Err(arguments::Wrong::Said(text)) => {
                p.put_out(format!("{text}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            Err(arguments::Wrong::Python(text)) => return Err(end(p, &text)),
        }
    }
    let given: Vec<String> = given
        .iter()
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    let columns = p.env.get("COLUMNS").map(String::from_utf8_lossy);
    let left = match arguments::take(&mut known, &given, columns.as_deref()) {
        Ok(left) => left,
        Err(arguments::Wrong::Said(text)) => {
            p.put_err(text.as_bytes());
            return Err(Stop::Exit(2));
        }
        Err(arguments::Wrong::Python(text)) => return Err(end(p, &text)),
    };
    let mut text = String::from("# auto-generated config file\n");
    if let Some(version) = p.env.get("FS_RECON_VERSION").map(String::from_utf8_lossy) {
        let _ = writeln!(text, "# recon-all version: {version}");
    }
    // (a parameter without a description ends the script in the middle of the file)
    let whole = known.iter().all(|parameter| parameter.write(&mut text));
    write(p, updated, &text)?;
    if !whole {
        return Err(end(p, "KeyError: 'descr'"));
    }
    let left: String = left.iter().map(|word| format!("{word}\n")).collect();
    write(p, unknown, &left)?;
    Ok(0)
}

fn write(p: &mut Process, name: &[u8], text: &str) -> Result<(), Stop> {
    std::fs::write(path_of(name), text).map_err(|e| end(p, &os_error(name, &e)))
}

/// `rca-config2csh <file>`: `set <name> = <value>`, a line each.
pub(crate) fn rca_config2csh(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    sourced(p)?;
    let Some(name) = argv.get(1) else {
        return Err(too_few(p));
    };
    for (name, entry) in parameters(p, name)? {
        let within = match &entry {
            Value::Map(_) => entry.get("value").is_some(),
            Value::Text(text) => text.contains("value"),
            Value::List(items) => items.contains(&Value::Text("value".into())),
            other => {
                let text = format!("argument of type '{}' is not iterable", other.kind());
                return Err(end(p, &format!("TypeError: {text}")));
            }
        };
        if !within {
            let name = name.text();
            let text = format!("error: config parameter \"{name}\" is missing value\n");
            p.put_out(text.as_bytes());
            return Err(Stop::Exit(1));
        }
        let Some(value) = entry.get("value") else {
            // (the word stands in a text or a list)
            let text = match entry {
                Value::Text(_) => "string indices must be integers",
                _ => "list indices must be integers or slices, not str",
            };
            return Err(end(p, &format!("TypeError: {text}")));
        };
        let shown = match value {
            Value::Text(text) if text.contains('"') => format!("'{text}'"),
            Value::Text(text) => format!("\"{text}\""),
            Value::None => "()".into(),
            Value::Bool(b) => u8::from(*b).to_string(),
            Value::List(items) => format!("( {} )", Value::items(items).join(" ")),
            other => other.text(),
        };
        p.put_out(format!("set {} = {shown}\n", name.text()).as_bytes());
    }
    Ok(0)
}
