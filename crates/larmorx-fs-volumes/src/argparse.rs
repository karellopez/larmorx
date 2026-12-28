// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's parser of its newer programs' command lines (`specs/freesurfer-argparse.md`), as
//! far as this crate's programs use it: options with any number of values. (Positional arguments
//! join with the first program that has them.)

use larmorx_core::cscan;
use larmorx_fs_core::clib::{Stol, stol};
use larmorx_fs_core::files::last_separator;
use larmorx_fs_core::{Process, Stop};

/// The status of a command-line error.
const USAGE_ERROR: i32 = 2;

/// What an option's values are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Int,
    Float,
}

/// How many values follow an option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    No,
    /// One: the last given wins.
    One(Kind),
    /// So many, more than one: each time the option is given they join the ones before.
    Exactly(usize, Kind),
    /// One or more, joined the same way.
    Several(Kind),
}

impl Takes {
    fn kind(self) -> Kind {
        match self {
            Takes::No => Kind::Text,
            Takes::One(k) | Takes::Exactly(_, k) | Takes::Several(k) => k,
        }
    }

    /// The least number of values, and whether it is also the most.
    fn count(self) -> (usize, bool) {
        match self {
            Takes::No => (0, true),
            Takes::One(_) => (1, true),
            Takes::Exactly(n, _) => (n, true),
            Takes::Several(_) => (1, false),
        }
    }
}

/// An option.
#[derive(Clone, Copy, Debug)]
pub struct Flag {
    pub short: Option<&'static [u8]>,
    pub name: &'static [u8],
    pub takes: Takes,
    pub required: bool,
}

impl Flag {
    pub const fn new(short: Option<&'static [u8]>, name: &'static [u8], takes: Takes) -> Flag {
        Flag {
            short,
            name,
            takes,
            required: false,
        }
    }

    pub const fn required(self) -> Flag {
        Flag {
            required: true,
            ..self
        }
    }
}

/// The options given, by their place in the configuration, each with its values as they were
/// written (their types are checked).
#[derive(Clone, Debug, Default)]
pub struct Given(Vec<Option<Vec<Vec<u8>>>>);

impl Given {
    pub fn has(&self, k: usize) -> bool {
        self.0[k].is_some()
    }

    /// The values of the `k`th option, none when it was not given.
    pub fn texts(&self, k: usize) -> &[Vec<u8>] {
        self.0[k].as_deref().unwrap_or_default()
    }

    /// The one value of the `k`th option.
    pub fn text(&self, k: usize) -> Option<&[u8]> {
        self.texts(k).first().map(Vec::as_slice)
    }

    pub fn ints(&self, k: usize) -> Vec<i32> {
        self.texts(k).iter().filter_map(|w| stoi(w)).collect()
    }

    pub fn floats(&self, k: usize) -> Vec<f32> {
        self.texts(k).iter().filter_map(|w| stof(w)).collect()
    }
}

/// `std::stoi`: `None` where it throws.
fn stoi(word: &[u8]) -> Option<i32> {
    match stol(word) {
        Stol::Value(v) => i32::try_from(v).ok(),
        _ => None,
    }
}

/// `std::stof`: `None` where it throws, for no number, one beyond a `float`'s range and one that
/// loses digits below its smallest normal number.
fn stof(word: &[u8]) -> Option<f32> {
    let (v, used) = cscan::strtof(word);
    if used == 0 {
        return None;
    }
    let text = word[..used].trim_ascii_start().to_ascii_lowercase();
    let digits = text.strip_prefix(b"-").unwrap_or(&text);
    let digits = digits.strip_prefix(b"+").unwrap_or(digits);
    if v.is_nan() || digits.starts_with(b"inf") {
        return Some(v);
    }
    let hexadecimal = digits.starts_with(b"0x");
    let end = if hexadecimal { b'p' } else { b'e' };
    let mantissa = digits.split(|&c| c == end).next().unwrap_or_default();
    let zero = !mantissa.iter().any(|c| c.is_ascii_hexdigit() && *c != b'0');
    let exact = cscan::strtod(word).0;
    // (a number that rounds up to the smallest normal one is not below it)
    let small = exact.abs() < f64::from(f32::MIN_POSITIVE) * (1.0 - 2f64.powi(-25));
    let lost = small && (f64::from(v) != exact || exact == 0.0);
    (v.is_finite() && (zero || !lost)).then_some(v)
}

/// What the parser's own options leave to do.
pub enum Parsed {
    /// The program runs with these options.
    Run(Given),
    /// Everything asked for is printed (`--version`, `--all-info`, `--help`): status 0.
    Done,
}

/// The parser's own three options.
const OWN: [Flag; 3] = [
    Flag::new(None, b"--all-info", Takes::No),
    Flag::new(None, b"--version", Takes::No),
    Flag::new(Some(b"-h"), b"--help", Takes::No),
];

/// Reads `argv` (the program's name first) with `flags`; `help` is the text `--help` prints. An
/// error ends the program with status 2.
pub fn parse(
    process: &mut Process,
    argv: &[Vec<u8>],
    flags: &[Flag],
    help: &[u8],
) -> Result<Parsed, Stop> {
    let all: Vec<Flag> = flags.iter().chain(&OWN).copied().collect();
    let find = |word: &[u8]| {
        all.iter()
            .position(|f| f.name == word || f.short == Some(word))
    };
    let words = argv.get(1..).unwrap_or_default();
    // first, each option's least count against the words after it that are no option's name
    for (k, word) in words.iter().enumerate() {
        let left = words[k + 1..].iter().filter(|w| find(w).is_none()).count();
        if find(word).is_some_and(|f| all[f].takes.count().0 > left) {
            let message = [b"not enough inputs supplied to '", &word[..], b"'"].concat();
            process.fatal(USAGE_ERROR, &message)?;
        }
    }
    let mut given = Given(vec![None; all.len()]);
    // the option whose values are read, and how many it has got
    let mut open: Option<(usize, usize)> = None;
    for word in words {
        if let Some(f) = find(word) {
            close(process, open, &all)?;
            let to = given.0[f].get_or_insert_default();
            if let Takes::One(_) = all[f].takes {
                to.clear();
            }
            open = Some((f, 0));
            continue;
        }
        let place = open.as_mut().filter(|(f, got)| {
            let (least, most) = all[*f].takes.count();
            !most || *got < least
        });
        let Some((f, got)) = place else {
            let message = [b"unexpected argument '", &word[..], b"'"].concat();
            process.fatal(USAGE_ERROR, &message)?;
            continue;
        };
        let (reads, name) = match all[*f].takes.kind() {
            Kind::Text => (true, &b""[..]),
            Kind::Int => (stoi(word).is_some(), &b"int"[..]),
            Kind::Float => (stof(word).is_some(), &b"float"[..]),
        };
        if !reads {
            let message = [
                b"input '",
                &word[..],
                b"' cannot be converted to expected type (",
                name,
                b")",
            ];
            process.fatal(USAGE_ERROR, &message.concat())?;
        }
        given.0[*f].get_or_insert_default().push(word.clone());
        *got += 1;
    }
    close(process, open, &all)?;

    let own = given.0.split_off(flags.len());
    let [all_info, version, asks_help] = [0, 1, 2].map(|k| own[k].is_some());
    let program = argv.first().map_or(&b""[..], Vec::as_slice);
    let name = last_separator(program).map_or(program, |k| &program[k + 1..]);
    if version {
        let line = Process::version_line(name);
        process.put_out(&[&line[..], b"\n"].concat());
    }
    if all_info {
        let arguments: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
        let line = process.all_info(&arguments, name);
        process.put_out(&[&line[..], b"\n"].concat());
    }
    let printed = usize::from(version) + usize::from(all_info);
    if printed > 0 && words.len() == printed {
        return Ok(Parsed::Done);
    }
    if asks_help {
        process.put_out(help);
        return Ok(Parsed::Done);
    }
    if let Some(k) = (0..flags.len()).find(|&k| flags[k].required && !given.has(k)) {
        process.put_out(help);
        let message = [b"missing required input '", flags[k].name, b"'"].concat();
        process.fatal(USAGE_ERROR, &message)?;
    }
    Ok(Parsed::Run(given))
}

/// The end of an option's values: an error unless it has got as many as it takes.
fn close(process: &mut Process, open: Option<(usize, usize)>, all: &[Flag]) -> Result<(), Stop> {
    let Some((f, got)) = open else {
        return Ok(());
    };
    let (least, most) = all[f].takes.count();
    if got >= least {
        return Ok(());
    }
    let name = all[f].name;
    let message = if most {
        let expected = format!("' (expected {least})");
        [
            b"not enough inputs passed to option '",
            name,
            expected.as_bytes(),
        ]
        .concat()
    } else {
        [b"option '", name, b"' requires at least one input"].concat()
    };
    process.fatal(USAGE_ERROR, &message)
}

#[cfg(test)]
mod tests {
    use super::{stof, stoi};

    #[test]
    fn numbers_as_the_c_library_reads_them() {
        assert_eq!(stoi(b" 12x"), Some(12));
        assert_eq!(stoi(b"-3.9"), Some(-3));
        assert_eq!(stoi(b"2147483648"), None);
        assert_eq!(stoi(b"x"), None);
        assert_eq!(stof(b"0.5abc"), Some(0.5));
        assert_eq!(stof(b" -inf"), Some(f32::NEG_INFINITY));
        assert_eq!(stof(b"1e39"), None);
        assert_eq!(stof(b"0e99"), Some(0.0));
        assert_eq!(stof(b"0x1p-3"), Some(0.125));
        // below the smallest normal number: only when nothing is lost
        assert_eq!(stof(b"0x1p-149"), Some(f32::from_bits(1)));
        assert_eq!(stof(b"1e-40"), None);
        assert_eq!(stof(b"1e-400"), None);
        assert_eq!(stof(b"-"), None);
    }
}
