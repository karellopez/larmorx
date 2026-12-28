// SPDX-License-Identifier: Apache-2.0
//! `csvprint` (`specs/freesurfer-small-scripts.md` §14): columns of a table whose first row names them. FreeSurfer's is a Python script; what Python
//! itself says of a wrong file or number is its last line ([`crate::python`]).

use larmorx_core::defects::FS_1830;
use larmorx_core::python::number::parse_int;
use larmorx_fs_core::{Process, Stop};

use crate::frame::untraced;
use crate::python::{end, listed, repr, text_of, too_few};

/// The columns that rows are chosen by, in the order in which they are looked for.
const CHOSEN: [&str; 3] = ["RID", "VISCODE", "Label"];

struct Options {
    table: String,
    tabs: bool,
    fields: Vec<String>,
    /// The values wanted in each column of [`CHOSEN`]; none: any.
    wanted: [Vec<String>; 3],
}

/// A line on standard output and status 1.
fn refuse(p: &mut Process, text: &str) -> Stop {
    p.put_out(format!("{text}\n").as_bytes());
    Stop::Exit(1)
}

fn parse(p: &mut Process, args: &[String]) -> Result<Options, Stop> {
    let mut o = Options {
        table: String::new(),
        tabs: false,
        fields: Vec::new(),
        wanted: Default::default(),
    };
    let (mut at, mut told) = (0, false);
    while let Some(flag) = args.get(at) {
        at += 1;
        if told {
            p.put_out(format!("flag = {flag}\n").as_bytes());
        }
        let into = match &flag[..] {
            "--tsv" => {
                o.tabs = true;
                continue;
            }
            "--debug" => {
                told = true;
                untraced(p, "csvprint");
                continue;
            }
            "--csv" => None,
            "--f" | "--field" => Some(&mut o.fields),
            "--rid" | "--RID" | "--s" => Some(&mut o.wanted[0]),
            "--v" | "--viscode" => Some(&mut o.wanted[1]),
            "--l" | "--label" => Some(&mut o.wanted[2]),
            _ => return Err(refuse(p, &format!("ERROR: flag {flag} not recognized"))),
        };
        if at == args.len() {
            let text = format!("ERROR: flag {flag} requires 1 arguments");
            return Err(refuse(p, &text));
        }
        let Some(into) = into else {
            o.table.clone_from(&args[at]);
            at += 1;
            continue;
        };
        // (up to the next word of three letters or more that begins with two dashes)
        let ends = |word: &String| word.starts_with("--") && word.chars().count() > 2;
        let words = args[at..].iter().take_while(|w| !ends(w));
        for word in words {
            at += 1;
            if flag != "--s" {
                into.push(word.clone());
                continue;
            }
            let Some(n) = parse_int(word) else {
                let text = format!(
                    "ValueError: invalid literal for int() with base 10: {}",
                    repr(word)
                );
                return Err(end(p, &text));
            };
            into.push(n.to_string());
        }
    }
    Ok(o)
}

/// The rows of a table as Python's `csv` module reads them: a value may stand between `"`, one of them written twice.
fn rows(text: &str, between: char) -> Vec<Vec<String>> {
    /// Where the reader stands.
    #[derive(PartialEq)]
    enum At {
        /// Before a row's first value.
        Row,
        Start,
        Value,
        Quoted,
        /// After a `"` that may end the value.
        Quote,
    }
    let mut rows = Vec::new();
    let (mut row, mut value, mut at) = (Vec::new(), String::new(), At::Row);
    for c in text.chars() {
        at = match (at, c) {
            (At::Quoted, '"') => At::Quote,
            (At::Quoted, c) => {
                value.push(c);
                At::Quoted
            }
            (At::Quote, '"') => {
                value.push('"');
                At::Quoted
            }
            (At::Row, '\n') => {
                rows.push(Vec::new());
                At::Row
            }
            (_, '\n') => {
                row.push(std::mem::take(&mut value));
                rows.push(std::mem::take(&mut row));
                At::Row
            }
            (_, c) if c == between => {
                row.push(std::mem::take(&mut value));
                At::Start
            }
            (At::Row | At::Start, '"') => At::Quoted,
            (_, c) => {
                value.push(c);
                At::Value
            }
        };
    }
    if at != At::Row {
        row.push(value);
        rows.push(row);
    }
    rows
}

/// What a row gives.
enum Given {
    Line(String),
    Nothing,
    /// It has no value where one is looked for.
    Short,
}

/// A row's values in the order asked for, when each is there and those of the chosen columns are wanted.
fn given(row: &[String], chosen: &[(usize, &[String])], fields: &[usize]) -> Given {
    for (column, wanted) in chosen {
        match row.get(*column) {
            None => return Given::Short,
            Some(value) if !wanted.contains(value) => return Given::Nothing,
            Some(_) => {}
        }
    }
    let mut line = String::new();
    for &column in fields {
        match row.get(column).map(String::as_str) {
            // (FreeSurfer's script asks whether a row has fewer values than the column's number)
            None if row.len() == column => return Given::Short,
            None | Some("") => return Given::Nothing,
            Some(value) => line = line + value + " ",
        }
    }
    Given::Line(line + "\n")
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args: Vec<String> = argv
        .iter()
        .skip(1)
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    if args.is_empty() {
        p.put_out(include_bytes!("csvprint.txt"));
        return Ok(0);
    }
    let o = parse(p, &args)?;
    if o.table.is_empty() {
        return Err(refuse(p, "ERROR: csv file needed"));
    }
    if o.fields.is_empty() {
        return Err(refuse(p, "ERROR: field needed"));
    }
    let text = match text_of(o.table.as_bytes()) {
        Ok(text) => text.replace("\r\n", "\n").replace('\r', "\n"),
        Err(text) => return Err(end(p, &text)),
    };
    if text.contains('\0') {
        return Err(end(p, "_csv.Error: line contains NUL"));
    }
    let tabs = o.table.ends_with(".tsv") || (o.tabs && !o.table.ends_with(".csv"));
    let mut rows = rows(&text, if tabs { '\t' } else { ',' }).into_iter();
    let Some(names) = rows.next() else {
        return Ok(0);
    };
    let column = |name: &str| names.iter().position(|n| n == name);
    let missing = |name: &str| format!("ERROR: cannot find field {name} in {}", listed(&names));
    let mut chosen = Vec::new();
    for (name, wanted) in CHOSEN.iter().zip(&o.wanted) {
        if wanted.is_empty() {
            continue;
        }
        match column(name) {
            Some(k) => chosen.push((k, &wanted[..])),
            None => return Err(refuse(p, &missing(name))),
        }
    }
    let mut fields = Vec::new();
    for name in &o.fields {
        match column(name) {
            Some(k) => fields.push(k),
            None => return Err(refuse(p, &format!("\n{}\n", missing(name)))),
        }
    }
    for row in rows {
        match given(&row, &chosen, &fields) {
            Given::Line(line) => p.put_out(line.as_bytes()),
            Given::Nothing => {}
            Given::Short => {
                let reproduce = p.mode().reproduce();
                let told = ["a short row is left out", "FreeSurfer's end at a short row"];
                p.note(&FS_1830, told[usize::from(reproduce)]);
                if reproduce {
                    return Err(too_few(p));
                }
            }
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::rows;

    #[test]
    fn tables() {
        let shown = |text: &str| {
            let rows = rows(text, ',').into_iter();
            let shown: Vec<String> = rows.map(|r| r.join("|")).collect();
            shown.join("/")
        };
        assert_eq!(shown("a,b\n1,\"2,3\"\n\n4"), "a|b/1|2,3//4");
        assert_eq!(shown("\"a \"\"b\"\"\",\"c\"d\"\n"), "a \"b\"|cd\"");
        assert_eq!(shown("a,\"two\nlines\"\n,\n"), "a|two\nlines/|");
        assert_eq!(shown("a,\"open\nb"), "a|open\nb");
        assert_eq!(shown(""), "");
    }
}
