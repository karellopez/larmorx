// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `csvprint` (`scripts/csvprint`, 223 lines of Python): the columns asked for of a table (`.csv`,
//! `.tsv`) whose first row names them; recon-all takes the intracranial volume from `mri_synthseg`'s
//! table with it. The table is read as Python's `csv` module reads it.
//!
//! Defects (`larmorx_core::defects`): FS-1830.

use std::io::Write;

use larmorx_core::defects::FS_1830;
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Sh};

use crate::common::{raw, run_script};
use crate::rca_config::{os_error, python_error, python_repr};

/// The script's name.
pub const NAME: &str = "csvprint";

const HELP: &str = "USAGE: csvprint
  --csv csvfile (can be a tsv file)
  --f field1 <field2...>
  --rid rid1 <rid2...> : match RID for ADNI
  --s subjid1 <subjid2...> : create RID from FS subject name (leading 0s)
  --v viscode <viscode> : match VISCODE for ADNI
  --l Label : match Label for GSP
";

/// `csvprint`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_script(NAME, args, settings, out, err, main)
}

/// The arguments.
struct Asked {
    file: String,
    fields: Vec<String>,
    /// The values a row must have to be printed, with the column they are looked for in.
    only: [(&'static str, Vec<String>); 3],
    separator: char,
}

fn is_flag(a: &str) -> bool {
    a.len() >= 3 && a.starts_with("--")
}

/// Python's `int(text)`, printed.
fn whole_number(text: &str) -> Option<String> {
    let t = text.trim();
    let (sign, digits) = match t.as_bytes().first()? {
        b'-' => ("-", &t[1..]),
        b'+' => ("", &t[1..]),
        _ => ("", t),
    };
    let good = digits
        .split('_')
        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if !good {
        return None;
    }
    let digits = digits.replace('_', "");
    let digits = digits.trim_start_matches('0');
    Some(if digits.is_empty() {
        "0".to_owned()
    } else {
        format!("{sign}{digits}")
    })
}

fn arguments(sh: &mut Sh, args: &[String]) -> Flow<Asked> {
    let mut asked = Asked {
        file: String::new(),
        fields: Vec::new(),
        only: [
            ("RID", Vec::new()),
            ("VISCODE", Vec::new()),
            ("Label", Vec::new()),
        ],
        separator: ',',
    };
    let mut debug = false;
    let mut k = 0;
    while let Some(flag) = args.get(k) {
        k += 1;
        if debug {
            sh.say(&format!("flag = {flag}"));
        }
        let to = match flag.as_str() {
            "--csv" => {
                let Some(f) = args.get(k) else {
                    return needs_one(sh, flag);
                };
                asked.file.clone_from(f);
                k += 1;
                continue;
            }
            "--tsv" => {
                asked.separator = '\t';
                continue;
            }
            "--debug" => {
                debug = true;
                continue;
            }
            "--field" | "--f" => &mut asked.fields,
            "--rid" | "--RID" | "--s" => &mut asked.only[0].1,
            "--v" | "--viscode" => &mut asked.only[1].1,
            "--l" | "--label" => &mut asked.only[2].1,
            _ => {
                raw(sh, &format!("ERROR: flag {flag} not recognized\n"));
                return Err(1);
            }
        };
        if k >= args.len() {
            return needs_one(sh, flag);
        }
        while let Some(a) = args.get(k).filter(|a| !is_flag(a)) {
            k += 1;
            if flag != "--s" {
                to.push(a.clone());
                continue;
            }
            match whole_number(a) {
                Some(n) => to.push(n),
                None => {
                    let what = python_repr(a);
                    return python_error(
                        sh,
                        &format!("ValueError: invalid literal for int() with base 10: {what}"),
                    );
                }
            }
        }
    }
    if asked.file.is_empty() {
        raw(sh, "ERROR: csv file needed\n");
        return Err(1);
    }
    if asked.fields.is_empty() {
        raw(sh, "ERROR: field needed\n");
        return Err(1);
    }
    let name = &asked.file[pathsep::rfind_sep_str(&asked.file).map_or(0, |k| k + 1)..];
    match name.trim_start_matches('.').rsplit_once('.') {
        Some((_, "csv")) => asked.separator = ',',
        Some((_, "tsv")) => asked.separator = '\t',
        _ => {}
    }
    Ok(asked)
}

fn needs_one<T>(sh: &mut Sh, flag: &str) -> Flow<T> {
    raw(sh, &format!("ERROR: flag {flag} requires 1 arguments\n"));
    Err(1)
}

/// The rows of a table as Python's `csv.reader` gives them: values between separators, or quoted (a quote
/// twice for one; separators and new lines inside), an empty line a row without values.
fn rows(text: &str, separator: char) -> Vec<Vec<String>> {
    #[derive(PartialEq, Eq)]
    enum At {
        Start,
        Value,
        Quoted,
        /// After a quote inside a quoted value.
        Quote,
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut all = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut value = String::new();
    let mut at = At::Start;
    let mut begun = false;
    for c in text.chars() {
        match (&at, c) {
            (At::Quoted, '"') => at = At::Quote,
            (At::Quoted, c) => value.push(c),
            (_, '\n') => {
                if begun {
                    row.push(std::mem::take(&mut value));
                }
                all.push(std::mem::take(&mut row));
                at = At::Start;
                begun = false;
                continue;
            }
            (_, c) if c == separator => {
                row.push(std::mem::take(&mut value));
                at = At::Start;
            }
            (At::Start, '"') => at = At::Quoted,
            (At::Quote, '"') => {
                value.push('"');
                at = At::Quoted;
            }
            (_, c) => {
                value.push(c);
                at = At::Value;
            }
        }
        begun = true;
    }
    if begun {
        row.push(value);
        all.push(row);
    }
    all
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    if args.is_empty() {
        raw(sh, HELP);
        return Ok(());
    }
    let asked = arguments(sh, args)?;
    if sh.path(&asked.file).is_dir() {
        // (what reading a folder says differs between systems)
        let name = python_repr(&asked.file);
        return python_error(
            sh,
            &format!("IsADirectoryError: [Errno 21] Is a directory: {name}"),
        );
    }
    let text = match std::fs::read(sh.path(&asked.file)) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return python_error(sh, &os_error(&asked.file, &e)),
    };
    let table = rows(&text, asked.separator);
    let Some((names, table)) = table.split_first() else {
        return Ok(());
    };
    let shown = || {
        let names: Vec<String> = names.iter().map(|n| python_repr(n)).collect();
        format!("[{}]", names.join(", "))
    };
    let place = |name: &str| names.iter().position(|n| n == name);
    let mut only: Vec<(usize, &[String])> = Vec::new();
    for (name, values) in asked.only.iter().filter(|o| !o.1.is_empty()) {
        let Some(k) = place(name) else {
            let line = format!("ERROR: cannot find field {name} in {}\n", shown());
            raw(sh, &line);
            return Err(1);
        };
        only.push((k, values));
    }
    let mut columns = Vec::new();
    for f in &asked.fields {
        let Some(k) = place(f) else {
            let line = format!("\nERROR: cannot find field {f} in {}\n\n", shown());
            raw(sh, &line);
            return Err(1);
        };
        columns.push(k);
    }
    'rows: for row in table {
        for (k, values) in &only {
            match row.get(*k) {
                None if sh.reproduce() => return too_short(sh),
                None => {
                    missing(sh);
                    continue 'rows;
                }
                Some(v) if values.contains(v) => {}
                _ => continue 'rows,
            }
        }
        let mut line = String::new();
        for &k in &columns {
            match row.get(k) {
                None if row.len() == k && sh.reproduce() => return too_short(sh),
                None => {
                    if row.len() == k {
                        missing(sh);
                    }
                    continue 'rows;
                }
                Some(v) if v.is_empty() => continue 'rows,
                Some(v) => {
                    line.push_str(v);
                    line.push(' ');
                }
            }
        }
        line.push('\n');
        raw(sh, &line);
    }
    Ok(())
}

fn missing(sh: &mut Sh) {
    sh.notice(
        &FS_1830,
        "csvprint: a row too short for a field: missing data (FreeSurfer's script ends with an IndexError)",
    );
}

fn too_short<T>(sh: &mut Sh) -> Flow<T> {
    sh.notice(
        &FS_1830,
        "csvprint: a row too short for a field: ends as in FreeSurfer",
    );
    python_error(sh, "IndexError: list index out of range")
}
