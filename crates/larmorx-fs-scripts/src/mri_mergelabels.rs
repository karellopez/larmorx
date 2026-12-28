// SPDX-License-Identifier: Apache-2.0
//! `mri_mergelabels` (`specs/mri_mergelabels.md`): label files one after the other in one.

use std::io::Write;

use larmorx_core::defects::{FS_1277, FS_1278, FS_1972, FS_1973, FS_1974, FS_1975};
use larmorx_fs_core::files::{last_separator, path_of};
use larmorx_fs_core::{Process, Stop};

use crate::frame::{installed, line, make_folder, refuse, there, untraced, value};
use crate::shell::{echo, why};

const USAGE: &[u8] = include_bytes!("mri_mergelabels.txt");
const VERSION: &[u8] = b"mri_mergelabels 8.2.0";

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if p.mode().reproduce() && !on_the_path(p, "getpwdcmd") {
        p.note(&FS_1972, "the message of every run");
        p.put_err(b"getpwdcmd: Command not found.\n");
    }
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    installed(p, true)?;
    let mut inputs: Vec<Vec<u8>> = Vec::new();
    let mut output = None;
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"-i" => {
                let name = value(p, flag, &mut rest)?;
                is_there(p, &name)?;
                inputs.push(name);
            }
            b"-d" => {
                let folder = value(p, flag, &mut rest)?;
                is_there(p, &folder)?;
                inputs.extend(labels(p, &folder));
            }
            b"-o" => output = Some(value(p, flag, &mut rest)?),
            b"-verbose" | b"-echo" | b"-debug" => untraced(p, "mri_mergelabels"),
            b"-version" => {
                line(p, &[VERSION]);
                return Ok(0);
            }
            _ => return Err(refuse(p, &[b"ERROR: ", flag, b" not recognized"])),
        }
    }
    if inputs.len() < 2 {
        return Err(refuse(p, &[b"ERROR: not enough inputs specified"]));
    }
    let Some(output) = output else {
        return Err(refuse(p, &[b"ERROR: no output specified"]));
    };
    merged(p, &inputs, &output)?;
    line(p, &[b"Done"]);
    Ok(0)
}

/// Whether a folder of the `PATH` has a program of this name (FreeSurfer's own `fsfast/bin` has the one asked for: with a whole set-up of
/// FreeSurfer, as in recon-all, nothing is said).
fn on_the_path(p: &Process, name: &str) -> bool {
    let path = p.env.get("PATH").map(path_of);
    path.is_some_and(|path| std::env::split_paths(&path).any(|folder| folder.join(name).is_file()))
}

fn is_there(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    if there(name) {
        return Ok(());
    }
    Err(refuse(p, &[b"ERROR: ", name, b" does not exist"]))
}

/// A folder's labels, in the names' order.
fn labels(p: &mut Process, folder: &[u8]) -> Vec<Vec<u8>> {
    let within = std::fs::read_dir(path_of(folder)).into_iter().flatten();
    let mut names: Vec<Vec<u8>> = within
        .flatten()
        .map(|e| larmorx_fs_core::env::os_bytes(&e.file_name()))
        .filter(|n| n.ends_with(b".label") && !n.starts_with(b"."))
        .collect();
    names.sort_unstable();
    if names.is_empty() {
        p.put_err(b"ls: No match.\n");
    }
    let whole = |n: Vec<u8>| [folder, b"/", &n[..]].concat();
    names.into_iter().map(whole).collect()
}

/// A label's file: its first line's words, its second line, the rest.
struct Parts {
    first: Vec<u8>,
    second: Vec<u8>,
    rest: Vec<u8>,
}

/// A file in its parts; of one with a single line that line is the second too, as the script's `head` and `tail` give it.
fn parts(text: &[u8]) -> Parts {
    let mut lines = text.splitn(3, |&c| c == b'\n');
    let first = lines.next().unwrap_or_default();
    let second = lines
        .next()
        .filter(|l| !l.is_empty() || text.iter().filter(|&&c| c == b'\n').count() > 1);
    let words = |line: &[u8]| {
        let words = line.split(|&c| matches!(c, b' ' | b'\t'));
        words
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(&b' ')
    };
    Parts {
        first: words(first),
        second: words(second.unwrap_or(first)),
        rest: lines.next().unwrap_or_default().to_vec(),
    }
}

fn merged(p: &mut Process, inputs: &[Vec<u8>], output: &[u8]) -> Result<(), Stop> {
    let reproduce = p.mode().reproduce();
    let mut read = Vec::new();
    let mut counts = Vec::new();
    for name in inputs {
        let text = std::fs::read(path_of(name));
        let unread = text.as_ref().err().map(why);
        let one = parts(&text.unwrap_or_default());
        let count = std::str::from_utf8(&one.second)
            .ok()
            .and_then(|n| n.parse::<u64>().ok());
        if count.is_none() || unread.is_some() {
            p.note(
                &FS_1974,
                if reproduce {
                    "the count as the calculator gives it"
                } else {
                    "an error, status 1"
                },
            );
            if !reproduce {
                return Err(refuse(
                    p,
                    &[
                        b"ERROR: ",
                        name,
                        b" is not a label file: its second line is not a number of vertices",
                    ],
                ));
            }
        }
        counts.push(count);
        read.push((one, unread));
    }
    if let Some(at) = last_separator(output) {
        make_folder(p, &output[..at.max(1)]);
    }
    // (before anything is written: an output that is one of the inputs)
    let own = std::fs::canonicalize(path_of(output)).ok();
    let is_output = |name: &[u8]| own.is_some() && std::fs::canonicalize(path_of(name)).ok() == own;
    let emptied: Vec<bool> = inputs.iter().map(|n| is_output(n)).collect();
    let mut file = std::fs::File::create(path_of(output)).map_err(|e| {
        p.put_err(&[output, b": ", why(&e).as_bytes(), b".\n"].concat());
        Stop::Exit(1)
    })?;
    if emptied.contains(&true) {
        let told = ["read before it is written", "emptied before it is read"];
        p.note(&FS_1975, told[usize::from(reproduce)]);
    }
    if let Some(why) = &read[0].1 {
        p.put_err(&unread("head", &inputs[0], why));
    }
    let first = &read[0].0.first;
    if first.iter().any(|c| b"*?[]{}~$`".contains(c)) {
        p.note(&FS_1277, "the first line as it is");
    }
    let mut text = header(p, first);
    let total = if reproduce {
        calculated(p, inputs, &read)
    } else {
        // (each is a number)
        counts
            .iter()
            .flatten()
            .sum::<u64>()
            .to_string()
            .into_bytes()
    };
    text.extend([&total[..], b"\n"].concat());
    let last = read.len() - 1;
    for (k, (one, why)) in read.iter().enumerate() {
        if let Some(why) = why {
            p.put_err(&unread("tail", &inputs[k], why));
        }
        if emptied[k] && reproduce {
            // (the output so far, read where the label was)
            let lines = text.iter().enumerate().filter(|(_, c)| **c == b'\n');
            let begin = lines.map(|(at, _)| at + 1).nth(1);
            text.extend_from_within(begin.unwrap_or(text.len())..);
            continue;
        }
        text.extend_from_slice(&one.rest);
        if k < last && !one.rest.is_empty() && !one.rest.ends_with(b"\n") {
            let told = [
                "the next file on a line of its own",
                "the next file's first vertex on this file's last line",
            ];
            p.note(&FS_1973, told[usize::from(reproduce)]);
            if !reproduce {
                text.push(b'\n');
            }
        }
    }
    // (as `tail`'s and the shell's own writes: an error after the file was made is lost)
    let _ = file.write_all(&text);
    Ok(())
}

/// What `head` and `tail` say of a file that cannot be read.
fn unread(program: &str, name: &[u8], why: &str) -> Vec<u8> {
    let first = format!("{program}: error reading '");
    [first.as_bytes(), name, b"': ", why.as_bytes(), b"\n"].concat()
}

/// The first line, printed by the shell's `echo` into the file.
fn header(p: &mut Process, first: &[u8]) -> Vec<u8> {
    let plain = [first, b"\n"].concat();
    let shell = echo(&[first]);
    if shell == plain {
        return plain;
    }
    let told = [
        "the first line as written",
        "the first line as the shell prints it",
    ];
    let reproduce = p.mode().reproduce();
    p.note(&FS_1278, told[usize::from(reproduce)]);
    if reproduce { shell } else { plain }
}

/// The sum of the second lines as the system's calculator (`bc`) gives it, one after the other: nothing where it cannot read them.
fn calculated(p: &mut Process, inputs: &[Vec<u8>], read: &[(Parts, Option<String>)]) -> Vec<u8> {
    let mut sum = Some(Number {
        digits: 0,
        places: 0,
    });
    for ((one, why), name) in read.iter().zip(inputs) {
        if let Some(why) = why {
            p.put_err(&unread("head", name, why));
        }
        let term = &one.second;
        // (the line ends where a number is missing: the error is found on the next)
        let at = if sum.is_none() || !term.is_empty() {
            1
        } else {
            2
        };
        sum = sum.and_then(|s| Some(s.plus(&Number::read(term)?)));
        if sum.is_none() {
            p.put_err(format!("(standard_in) {at}: syntax error\n").as_bytes());
        }
    }
    sum.map_or(Vec::new(), |s| s.text())
}

/// A decimal number.
struct Number {
    digits: i128,
    places: u32,
}

impl Number {
    /// A number, or a variable's name, whose value is 0.
    fn read(word: &[u8]) -> Option<Number> {
        let text = std::str::from_utf8(word).ok()?;
        let name = text.starts_with(|c: char| c.is_ascii_lowercase())
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if name {
            return Some(Number {
                digits: 0,
                places: 0,
            });
        }
        let (whole, part) = text.split_once('.').unwrap_or((text, ""));
        let plain = whole.strip_prefix('-').unwrap_or(whole);
        let digits = |t: &str| t.chars().all(|c| c.is_ascii_digit());
        if !digits(plain) || !digits(part) || (plain.is_empty() && part.is_empty()) {
            return None;
        }
        let digits = format!("{whole}{part}").parse().ok()?;
        let places = u32::try_from(part.len()).ok()?;
        Some(Number { digits, places })
    }

    fn plus(&self, other: &Number) -> Number {
        let places = self.places.max(other.places);
        let scaled = |n: &Number| n.digits * 10i128.pow(places - n.places);
        Number {
            digits: scaled(self) + scaled(other),
            places,
        }
    }

    /// As the calculator prints it: without a 0 before the point.
    fn text(&self) -> Vec<u8> {
        let places = self.places as usize;
        let digits = format!("{:0>width$}", self.digits.abs(), width = places);
        let (whole, part) = digits.split_at(digits.len() - places);
        let sign = if self.digits < 0 { "-" } else { "" };
        let point = if places > 0 && self.digits != 0 {
            "."
        } else {
            ""
        };
        let part = if self.digits == 0 { "" } else { part };
        let whole = if self.digits == 0 { "0" } else { whole };
        format!("{sign}{whole}{point}{part}").into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_of_the_calculator() {
        let sum = |a: &str, b: &str| {
            let (a, b) = (Number::read(a.as_bytes())?, Number::read(b.as_bytes())?);
            String::from_utf8(a.plus(&b).text()).ok()
        };
        assert_eq!(sum("2", "2.5").as_deref(), Some("4.5"));
        assert_eq!(sum("2", "word").as_deref(), Some("2"));
        assert_eq!(sum("0.25", "-.5").as_deref(), Some("-.25"));
        assert_eq!(sum("2", ""), None);
        assert_eq!(sum("2", "1 2"), None);
    }

    #[test]
    fn parts_of_labels() {
        let p = parts(b"#!ascii  label\t, x\n 2 \n1 0\n2 0");
        assert_eq!(
            (&p.first[..], &p.second[..], &p.rest[..]),
            (&b"#!ascii label , x"[..], &b"2"[..], &b"1 0\n2 0"[..])
        );
        assert_eq!(parts(b"only\n").second, b"only");
        assert_eq!(parts(b"").second, b"");
        assert_eq!(parts(b"a\n\nb\n").second, b"");
    }
}
