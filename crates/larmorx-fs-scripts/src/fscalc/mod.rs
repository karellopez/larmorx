// SPDX-License-Identifier: Apache-2.0
//! `fscalc` (`specs/fscalc.md`): operations on a volume, one after another, with volumes and numbers.
//!
//! The first input is read into a temporary volume, each operation (`mris_calc`'s) makes that volume anew, and the last is written in the
//! format that the output's name asks for.

use larmorx_core::cscan::strtod;
use larmorx_core::defects::{FS_1278, FS_2013, FS_2014};
use larmorx_fs_core::files::{last_separator, path_of};
use larmorx_fs_core::{Environment, Process, Stop};

use crate::frame::{
    Frame, Head, LogName, Logged, as_given, idle, installed, make_folder, refuse, there, untraced,
    value, word, words,
};
use crate::shell::folder_of;
use crate::steps::launch;
use crate::temporary;

const PROGRAM: &str = "fscalc";
const VERSION: &str = "fscalc 8.2.0";
/// The usage, the version and the help's text, after which the help of `mris_calc` follows.
const HELP: &str = include_str!("help.txt");
const LINE: &[u8] = b"----------------------";

/// The operations of two values, and those of one.
const OF_TWO: [&str; 26] = [
    "mul", "div", "mod", "add", "sub", "sub0", "sqd", "atan2", "mag", "eq", "lt", "lte", "gt",
    "gte", "upl", "lrl", "and", "or", "andbw", "orbw", "masked", "pow", "bcor", "pctdiff",
    "pctdiff0", "sratio",
];
const OF_ONE: [&str; 10] = [
    "sqr", "sqrt", "abs", "log", "log10", "sign", "norm", "inv", "sig2p", "not",
];
/// The endings of names that are files' names, whether the file is there or not.
const ENDINGS: [&[u8]; 9] = [
    b".mgh", b".mgz", b".nii", b".nii.gz", b".img", b".bhdr", b".annot", b".m3z", b".gii",
];

struct Options {
    out: Option<Vec<u8>>,
    kind: Option<Vec<u8>>,
    float: bool,
    log: LogName,
    temporary: Option<Vec<u8>>,
    cleanup: bool,
    dry: bool,
    /// The inputs and the operations.
    words: Vec<Vec<u8>>,
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        out: None,
        kind: None,
        float: false,
        log: LogName::Own,
        temporary: None,
        cleanup: true,
        dry: false,
        words: Vec::new(),
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"-o" | b"--o" => o.out = Some(value(p, flag, &mut rest)?),
            b"-odt" | b"--odt" => o.kind = Some(value(p, flag, &mut rest)?),
            b"--float" | b"-float" => o.float = true,
            b"--log" => o.log = LogName::Given(value(p, flag, &mut rest)?),
            b"--nolog" | b"--no-log" => o.log = LogName::No,
            b"--tmp" | b"--tmpdir" => {
                o.temporary = Some(value(p, flag, &mut rest)?);
                o.cleanup = false;
            }
            b"--nocleanup" => o.cleanup = false,
            b"--cleanup" => o.cleanup = true,
            b"--no-run" => o.dry = true,
            b"--debug" => untraced(p, PROGRAM),
            _ => o.words.push(flag.clone()),
        }
    }
    Ok(o)
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if let Some(status) = idle(p, args, HELP, VERSION) {
        if status == 1 && !args.is_empty() {
            let (env, mode) = (p.env.clone(), p.mode());
            launch(&words(&["mris_calc", "-u"]), &env, mode, |_, text| {
                p.put_out(text);
            });
        }
        return Ok(status);
    }
    let home = installed(p, true)?;
    let mut o = parse(p, args)?;
    let Some(out) = o.out.take() else {
        return Err(refuse(p, &[b"ERROR: must spec output"]));
    };
    if o.words.len() < 2 {
        return Err(refuse(p, &[b"ERROR: must spec an input and an operation"]));
    }
    as_given(p, args);
    let mut f = Frame::new(p, PROGRAM, "Fscalc");
    make_folder(f.p, folder_of(&out));
    let temporary = match &o.temporary {
        Some(name) => name.clone(),
        None => temporary::folder(f.p, folder_of(&out))?,
    };
    make_folder(f.p, &temporary);
    match &o.log {
        LogName::Own => f.log_to([&temporary[..], b"/fscalc.log"].concat())?,
        LogName::Given(name) => f.log_to(name.clone())?,
        LogName::No => {}
    }
    let head = Head {
        home: home.as_deref(),
        ..Head::default()
    };
    f.begin(&head, args);
    let volume = [&temporary[..], b"/tmp.mgh"].concat();
    let work = Work {
        env: f.programs(),
        o,
        out,
        volume,
    };
    let done = work.run(&mut f);
    if done.is_ok() && work.o.cleanup {
        let _ = std::fs::remove_dir_all(path_of(&temporary));
    }
    done
}

struct Work {
    o: Options,
    out: Vec<u8>,
    /// The temporary volume.
    volume: Vec<u8>,
    env: Environment,
}

impl Work {
    fn run(&self, f: &mut Frame) -> Result<i32, Stop> {
        let (first, mut rest) = self.o.words.split_first().ok_or(Stop::Exit(1))?;
        let argv = self.first(f, first, rest)?;
        self.step(f, argv)?;
        while let Some((given, after)) = rest.split_first() {
            f.tell(&[LINE]);
            let (operation, two) = operation(f.p, given)?;
            let mut argv = words(&["mris_calc", "-o"]);
            argv.extend([self.volume.clone(), self.volume.clone(), operation.clone()]);
            rest = after;
            if two {
                let Some((second, after)) = rest.split_first() else {
                    f.tell(&[b"ERROR: ", &operation, b" requires two arguments"]);
                    return Err(Stop::Exit(1));
                };
                argv.push(second.clone());
                rest = after;
            }
            self.step(f, argv)?;
        }
        f.tell(&[LINE]);
        let mut argv = words(&["mri_convert"]);
        argv.extend([self.volume.clone(), self.out.clone()]);
        if let Some(kind) = &self.o.kind {
            argv.extend([b"-odt".to_vec(), kind.clone()]);
            argv.extend(words(&["--no_scale", "1"]));
        }
        self.step(f, argv)?;
        Ok(0)
    }

    /// The command that makes the temporary volume of the first input: a file, or a number on the grid of another input.
    fn first(&self, f: &mut Frame, name: &[u8], rest: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, Stop> {
        if there(name) {
            let mut argv = words(&["mri_convert"]);
            argv.extend([name.to_vec(), self.volume.clone()]);
            if self.o.float {
                argv.extend(words(&["-odt", "float"]));
            }
            return Ok(argv);
        }
        let absent = |p: &mut Process| Err(refuse(p, &[b"ERROR: cannot find ", name]));
        let last = &name[last_separator(name).map_or(0, |k| k + 1)..];
        if ENDINGS
            .iter()
            .any(|end| last.len() > end.len() && last.ends_with(end))
        {
            return absent(f.p);
        }
        let reproduce = f.p.mode().reproduce();
        let number = is_number(name);
        if name.len() > 1 && name[0] == b'-' {
            if number {
                let told = ["a volume of that number", "taken for a file's name"];
                f.p.note(&FS_2013, told[usize::from(reproduce)]);
            }
            if reproduce || !number {
                return absent(f.p);
            }
        }
        if !number {
            let told = ["an error", "a volume of the number mri_volsynth keeps"];
            f.p.note(&FS_2014, told[usize::from(reproduce)]);
            if !reproduce {
                return absent(f.p);
            }
        }
        let Some(template) = rest.iter().find(|name| there(name)) else {
            return Err(refuse(f.p, &[b"ERROR: no inputs are files (that exist)"]));
        };
        let mut argv = words(&["mri_volsynth", "--template"]);
        argv.push(template.clone());
        argv.extend(words(&["--pdf", "const", "--val-a"]));
        argv.extend([name.to_vec(), b"--o".to_vec(), self.volume.clone()]);
        Ok(argv)
    }

    /// A step: its command, then what it says (its errors are not logged). One that fails ends the script without a word.
    fn step(&self, f: &mut Frame, argv: Vec<Vec<u8>>) -> Result<(), Stop> {
        f.tell_words(&argv.iter().map(Vec::as_slice).collect::<Vec<_>>());
        if self.o.dry {
            return Ok(());
        }
        match f.call(&argv, &self.env, None, Logged::Output, None)? {
            0 => Ok(()),
            _ => Err(Stop::Exit(1)),
        }
    }
}

/// An operation as `mris_calc` names it, and whether it takes two values.
fn operation(p: &mut Process, given: &[u8]) -> Result<(Vec<u8>, bool), Stop> {
    let mut name = given.strip_prefix(b"-").unwrap_or(given);
    if given == b"-n" {
        // (the shell's `echo` has an option of that name)
        let reproduce = p.mode().reproduce();
        let told = ["the operation n", "the operation -n"];
        p.note(&FS_1278, told[usize::from(reproduce)]);
        if reproduce {
            name = given;
        }
    }
    if name == b"sum" {
        name = b"add";
    }
    let is = |list: &[&str]| list.iter().any(|o| o.as_bytes() == name);
    if is(&OF_TWO) {
        Ok((name.to_vec(), true))
    } else if is(&OF_ONE) {
        Ok((name.to_vec(), false))
    } else {
        let text = word(&[b"ERROR: operation ", name, b" not recognized"]);
        Err(refuse(p, &[&text]))
    }
}

/// Whether a word is a number, whole.
fn is_number(word: &[u8]) -> bool {
    let scanned = strtod(word);
    !word.is_empty() && scanned.1 == word.len()
}

#[cfg(test)]
mod tests {
    use super::is_number;

    #[test]
    fn numbers() {
        for word in ["5", "-2.5", "1e3", ".5", "inf", "0x10"] {
            assert!(is_number(word.as_bytes()), "{word}");
        }
        for word in ["", "-", "x", "2abc", "1 2", "none"] {
            assert!(!is_number(word.as_bytes()), "{word}");
        }
    }
}
