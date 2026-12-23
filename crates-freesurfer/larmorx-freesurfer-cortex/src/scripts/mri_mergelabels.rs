// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_mergelabels` (`scripts/mri_mergelabels`, 171 lines of tcsh, queue item 3.5-30): several label
//! files one after the other in one. `mri_mergelabels -i <label> -i <label> ... -o <label>` (`-d
//! <folder>`: every `*.label` of a folder, in the names' order): the first file's first line (its
//! words, one blank between them), the sum of the files' second lines, then the files' other lines as
//! they are; `Done`. The output's folder is made. A vertex two labels hold stays twice. `-verbose`,
//! `-echo` and `-debug` ask for tcsh's trace, which is not reproduced (a line says so).
//!
//! FreeSurfer's defects, corrected by default: FS-1972 (every run says `getpwdcmd: Command not
//! found.`), FS-1973 (a label whose last line has no new line: its last vertex and the next label's
//! first one on one line), FS-1974 (a file that is not a label merged all the same, the number of
//! vertices empty or wrong, status 0; an error), FS-1975 (the output one of the inputs: emptied before
//! it is read); FS-1277 and FS-1278 as in the other scripts.

use std::io::Write;

use larmorx_core::defects::{FS_1277, FS_1972, FS_1973, FS_1974, FS_1975};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh::{Shell, dirname, split_output};
use larmorx_freesurfer_volumes::script::{Flow, Sh, reason};

use super::{sources, value};

/// The script's name.
pub const NAME: &str = "mri_mergelabels";
const VERSION: &str = "mri_mergelabels 8.2.0";
const USAGE: &str = include_str!("help/mri_mergelabels.txt");

/// `mri_mergelabels`' entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    // FS-1972: set PWDCMD = `getpwdcmd`, a program FreeSurfer 8.2.0 does not have
    if sh.reproduce() {
        let _ = writeln!(sh.err, "getpwdcmd: Command not found.");
        sh.notice(
            &FS_1972,
            format!("{NAME}: 'getpwdcmd: Command not found.' printed, as in FreeSurfer"),
        );
    }
    if args.is_empty() {
        let _ = sh.out.write_all(USAGE.as_bytes());
        return Err(1);
    }
    sources(sh)?;
    let mut inputs: Vec<String> = Vec::new();
    let mut output = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        match flag.as_str() {
            "-o" => output = Some(value(sh, args, &mut i, &flag)?),
            "-i" | "-d" => {
                let v = value(sh, args, &mut i, &flag)?;
                if !sh.exists(&v) {
                    sh.say(&format!("ERROR: {v} does not exist"));
                    return Err(1);
                }
                if flag == "-i" {
                    inputs.push(v);
                } else {
                    inputs.extend(labels_of(sh, &v));
                }
            }
            "-verbose" | "-echo" | "-debug" => {
                let _ = writeln!(
                    sh.err,
                    "larmorx: {NAME} {flag}: tcsh's trace of each command it runs is not printed (not reproduced)"
                );
            }
            "-version" => {
                sh.say(VERSION);
                return Ok(());
            }
            _ => {
                sh.say(&format!("ERROR: {flag} not recognized"));
                return Err(1);
            }
        }
    }
    if inputs.len() < 2 {
        sh.say("ERROR: not enough inputs specified");
        return Err(1);
    }
    let Some(output) = output else {
        sh.say("ERROR: no output specified");
        return Err(1);
    };
    sh.mkdir_p(&dirname(&output));
    merge(sh, &inputs, &output)?;
    sh.say("Done");
    Ok(())
}

/// `` `ls <folder>/*.label` ``: the names in byte order (FreeSurfer's: the locale's), a name with a
/// leading `.` left out; `ls: No match.` when there are none.
fn labels_of(sh: &mut Sh, folder: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(sh.path(folder))
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".label") && !n.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    if v.is_empty() {
        let _ = writeln!(sh.err, "ls: No match.");
    }
    v.into_iter().map(|n| format!("{folder}/{n}")).collect()
}

/// A label file's lines: the first, the second, and the bytes from the third on.
struct Label {
    first: String,
    /// The second line, or the first of a file of one line (`head -2 | tail -1`).
    second: String,
    rest: Vec<u8>,
}

fn split(b: &[u8]) -> Label {
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let mut lines = b.splitn(3, |&c| c == b'\n');
    let first = text(lines.next().unwrap_or_default());
    let second = match lines.next() {
        Some(l) if !l.is_empty() || b.iter().filter(|&&c| c == b'\n').count() > 1 => text(l),
        _ => first.clone(),
    };
    Label {
        first,
        second,
        rest: lines.next().unwrap_or_default().to_vec(),
    }
}

/// `head`'s and `tail`'s reading of a file, or their message for one they cannot read.
fn read(sh: &mut Sh, name: &str, prog: &str) -> Vec<u8> {
    let p = sh.path(name);
    match std::fs::read(&p) {
        Ok(b) => b,
        Err(e) => {
            let line = if p.is_dir() {
                format!("{prog}: error reading '{name}': Is a directory")
            } else {
                format!("{prog}: cannot open '{name}' for reading: {}", reason(&e))
            };
            let _ = writeln!(sh.err, "{line}");
            Vec::new()
        }
    }
}

fn merge(sh: &mut Sh, inputs: &[String], output: &str) -> Flow {
    let same = |sh: &Sh, a: &str| match (
        std::fs::canonicalize(sh.path(a)),
        std::fs::canonicalize(sh.path(output)),
    ) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    };
    let overwritten: Vec<String> = inputs.iter().filter(|a| same(sh, a)).cloned().collect();
    if let Some(name) = overwritten.first() {
        let how = if sh.reproduce() {
            "emptied before it is read, as in FreeSurfer"
        } else {
            "read before it is written (FreeSurfer empties it first and loses its vertices)"
        };
        sh.notice(
            &FS_1975,
            format!("{NAME}: the output '{output}' is the input '{name}': {how}"),
        );
    }
    if sh.reproduce() {
        return as_freesurfer(sh, inputs, output);
    }
    let mut labels = Vec::new();
    let mut total: i64 = 0;
    for name in inputs {
        let l = split(&read(sh, name, "head"));
        let n = l.second.trim().parse::<u32>().ok();
        let Some(n) = n else {
            sh.notice(
                &FS_1974,
                format!("{NAME}: '{name}' is not a label file: nothing merged (FreeSurfer merges it and writes no number of vertices, or a wrong one)"),
            );
            sh.say(&format!(
                "ERROR: {name} is not a label file: its second line is not a number of vertices"
            ));
            return Err(1);
        };
        total += i64::from(n);
        labels.push(l);
    }
    let first = split_output(&labels[0].first).join(" ");
    let mut out = format!("{first}\n{total}\n").into_bytes();
    for (l, name) in labels.iter().zip(inputs) {
        if joined(&out) {
            let before = &inputs[labels.iter().position(|x| std::ptr::eq(x, l)).unwrap_or(1) - 1];
            sh.notice(
                &FS_1973,
                format!("{NAME}: the last line of '{before}' ends without a new line: '{name}' starts on its own line (FreeSurfer joins the two)"),
            );
            out.push(b'\n');
        }
        out.extend_from_slice(&l.rest);
    }
    write_all(sh, output, &out)
}

/// Whether the text ends in the middle of a line.
fn joined(out: &[u8]) -> bool {
    out.last() != Some(&b'\n')
}

/// tcsh's `> <name>`: its message and the end of the script when the file cannot be made.
fn write_all(sh: &mut Sh, name: &str, bytes: &[u8]) -> Flow {
    let p = sh.path(name);
    match std::fs::write(&p, bytes) {
        Ok(()) => Ok(()),
        Err(e) => {
            let parent_file = p.ancestors().skip(1).any(|a| a.is_file());
            let why = if p.is_dir() {
                "Is a directory".to_owned()
            } else if parent_file {
                "Not a directory".to_owned()
            } else {
                reason(&e)
            };
            sh.stop(&format!("{name}: {why}."))
        }
    }
}

/// FreeSurfer's own order: the first line and the sum written, then each file's rest appended.
fn as_freesurfer(sh: &mut Sh, inputs: &[String], output: &str) -> Flow {
    let first = split(&read(sh, &inputs[0], "head")).first;
    let first = reread(sh, &first)?;
    let mut sum = Some(Number {
        digits: 0,
        scale: 0,
    });
    for name in inputs {
        let b = read(sh, name, "head");
        let words = split_output(&split(&b).second);
        let n = Number::of(&words);
        if n.is_none() || words.len() != 1 || words[0].parse::<u32>().is_err() {
            sh.notice(
                &FS_1974,
                format!(
                    "{NAME}: '{name}' is not a label file: merged all the same, as in FreeSurfer"
                ),
            );
        }
        sum = match (sum, n) {
            (Some(a), Some(b)) => Some(a.plus(b)),
            (a, _) => {
                // bc's message: an empty second operand is noticed at the end of the line
                let line = if a.is_some() && words.is_empty() {
                    2
                } else {
                    1
                };
                let _ = writeln!(sh.err, "(standard_in) {line}: syntax error");
                None
            }
        };
    }
    let mut head = sh.echo_bytes(&[first]);
    head.extend_from_slice(sum.map_or_else(String::new, |n| n.text()).as_bytes());
    head.push(b'\n');
    write_all(sh, output, &head)?;
    let mut whole = true;
    for name in inputs {
        let l = split(&read(sh, name, "tail"));
        if !whole && !l.rest.is_empty() {
            sh.notice(
                &FS_1973,
                format!("{NAME}: '{name}' starts at the end of the last label's last line, as in FreeSurfer"),
            );
        }
        whole = !joined(&l.rest) || (whole && l.rest.is_empty());
        let mut to = std::fs::File::options();
        if let Ok(mut f) = to.append(true).open(sh.path(output)) {
            let _ = f.write_all(&l.rest);
        }
    }
    Ok(())
}

/// `` set firstline = `head -n 1 $inputlist[1]` ``: the line's words, braces, `~`, `=N` and patterns
/// (the command's own text holds a `[`) expanded.
fn reread(sh: &mut Sh, line: &str) -> Flow<String> {
    let found = split_output(line);
    let read = {
        let shell = Shell {
            env: &sh.env,
            cwd: sh.cwd.clone(),
            stack: Vec::new(),
        };
        shell.args("set", &found)
    };
    let read = match read {
        Ok(w) => w,
        Err(f) => {
            let _ = sh.err.write_all(f.stderr.as_bytes());
            return Err(1);
        }
    };
    if read != found {
        sh.notice(
            &FS_1277,
            format!("{NAME}: the first line '{line}' read again as shell words, as in FreeSurfer"),
        );
    }
    Ok(read.join(" "))
}

/// A decimal number as `bc -l` adds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Number {
    digits: i128,
    /// The digits after the point.
    scale: u32,
}

impl Number {
    /// One operand: a number, or a variable's name (0); `None`: a syntax error.
    fn of(words: &[String]) -> Option<Number> {
        let [w] = words else { return None };
        let name = w.starts_with(|c: char| c.is_ascii_lowercase())
            && w.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if name {
            return Some(Number {
                digits: 0,
                scale: 0,
            });
        }
        let (sign, body) = match w.strip_prefix('-') {
            Some(b) => (-1, b),
            None => (1, w.as_str()),
        };
        let (whole, part) = body.split_once('.').unwrap_or((body, ""));
        let all = format!("{whole}{part}");
        if all.is_empty() || all.len() > 30 || !all.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(Number {
            digits: sign * all.parse::<i128>().ok()?,
            scale: part.len() as u32,
        })
    }

    fn plus(self, o: Number) -> Number {
        let scale = self.scale.max(o.scale);
        let at = |n: Number| {
            n.digits
                .saturating_mul(10i128.saturating_pow(scale - n.scale))
        };
        Number {
            digits: at(self).saturating_add(at(o)),
            scale,
        }
    }

    /// `bc`'s way of writing it (no 0 before the point).
    fn text(self) -> String {
        let unit = 10i128.saturating_pow(self.scale);
        let (whole, part) = (self.digits.abs() / unit, self.digits.abs() % unit);
        let sign = if self.digits < 0 { "-" } else { "" };
        if self.scale == 0 {
            return format!("{sign}{whole}");
        }
        if self.digits == 0 {
            return "0".to_owned();
        }
        let whole = if whole == 0 {
            String::new()
        } else {
            whole.to_string()
        };
        format!("{sign}{whole}.{part:0w$}", w = self.scale as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::Number;

    fn sum(words: &[&str]) -> Option<String> {
        let mut s = Number {
            digits: 0,
            scale: 0,
        };
        for w in words {
            s = s.plus(Number::of(&[(*w).to_owned()])?);
        }
        Some(s.text())
    }

    #[test]
    fn sums_as_bc_writes_them() {
        assert_eq!(sum(&["2", "3"]).as_deref(), Some("5"));
        assert_eq!(sum(&["2.5", "2"]).as_deref(), Some("4.5"));
        assert_eq!(sum(&["-2.75", "2"]).as_deref(), Some("-.75"));
        assert_eq!(sum(&["abc", "2"]).as_deref(), Some("2"));
        assert_eq!(sum(&["2.0", "-2"]).as_deref(), Some("0"));
        assert_eq!(sum(&["#"]), None);
    }
}
