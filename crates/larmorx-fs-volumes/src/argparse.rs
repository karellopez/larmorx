// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's parser of its newer programs' command lines (`specs/freesurfer-argparse.md`), as
//! far as this crate's programs use it: options of no value or one text value. (Positional
//! arguments, lists and numbers join with the first program that has them.)

use larmorx_fs_core::{Process, Stop};

/// The status of a command-line error.
const USAGE_ERROR: i32 = 2;

/// An option: its short and long names, and whether a value follows it.
pub struct Flag {
    pub short: Option<&'static [u8]>,
    pub name: &'static [u8],
    pub value: bool,
}

/// The options given, in the configuration's order: `None` when not given, the last value (empty
/// for an option without one) otherwise.
pub type Given = Vec<Option<Vec<u8>>>;

/// What the parser's own options leave to do.
pub enum Parsed {
    /// The program runs with these options.
    Run(Given),
    /// Everything asked for is printed (`--version`, `--all-info`, `--help`): status 0.
    Done,
}

const ALL_INFO: Flag = Flag {
    short: None,
    name: b"--all-info",
    value: false,
};
const VERSION: Flag = Flag {
    short: None,
    name: b"--version",
    value: false,
};
const HELP: Flag = Flag {
    short: Some(b"-h"),
    name: b"--help",
    value: false,
};

/// Reads `argv` (the program's name first) with `flags`; `help` is the text `--help` prints. An
/// error ends the program with status 2.
pub fn parse(
    process: &mut Process,
    argv: &[Vec<u8>],
    flags: &[Flag],
    help: &[u8],
) -> Result<Parsed, Stop> {
    // the parser's own three options come after the program's
    let all: Vec<&Flag> = flags.iter().chain([&ALL_INFO, &VERSION, &HELP]).collect();
    let find = |word: &[u8]| {
        all.iter()
            .position(|f| f.name == word || f.short == Some(word))
    };
    let words = argv.get(1..).unwrap_or_default();
    // first, each option that takes a value against the words after it that are no option's name
    for (k, word) in words.iter().enumerate() {
        let a_value_follows = words[k + 1..].iter().any(|w| find(w).is_none());
        if find(word).is_some_and(|f| all[f].value) && !a_value_follows {
            let message = [b"not enough inputs supplied to '", &word[..], b"'"].concat();
            process.fatal(USAGE_ERROR, &message)?;
        }
    }
    let mut given: Given = vec![None; all.len()];
    let mut open: Option<usize> = None;
    for word in words {
        if let Some(f) = find(word) {
            if let Some(o) = open {
                let name = all[o].name;
                let message = [
                    b"not enough inputs passed to option '",
                    name,
                    b"' (expected 1)",
                ];
                process.fatal(USAGE_ERROR, &message.concat())?;
            }
            if all[f].value {
                open = Some(f);
            } else {
                (given[f], open) = (Some(Vec::new()), None);
            }
        } else if let Some(f) = open.take() {
            given[f] = Some(word.clone());
        } else {
            let message = [b"unexpected argument '", &word[..], b"'"].concat();
            process.fatal(USAGE_ERROR, &message)?;
        }
    }
    let own = given.split_off(flags.len());
    let (all_info, version, asks_help) = (own[0].is_some(), own[1].is_some(), own[2].is_some());
    let program = argv.first().map_or(&b""[..], Vec::as_slice);
    let name = program.rsplit(|b| *b == b'/').next().unwrap_or_default();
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
    Ok(Parsed::Run(given))
}
