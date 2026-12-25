// SPDX-License-Identifier: Apache-2.0
//! The command line of the two programs: options with one dash or two in any case, their arguments, and the
//! ends of the program where an argument is missing.

use larmorx_core::defects::Defect;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::{Process, Stop};

use super::matrices::{say, short};

/// The words of a command line, one at a time.
pub struct Words<'a> {
    left: std::slice::Iter<'a, Vec<u8>>,
    /// The option whose arguments are read, as it was given.
    option: &'a [u8],
    program: &'static str,
    /// A missing argument, which FreeSurfer's program does not live through.
    defect: &'static Defect,
}

impl<'a> Words<'a> {
    pub fn new(args: &'a [Vec<u8>], program: &'static str, defect: &'static Defect) -> Self {
        Words {
            left: args.iter(),
            option: b"",
            program,
            defect,
        }
    }

    /// The next option: none before the first word without a dash.
    pub fn option(&mut self) -> Option<&'a [u8]> {
        let next = self.left.as_slice().first()?;
        if !next.starts_with(b"-") {
            return None;
        }
        self.left.next();
        self.option = next;
        Some(next)
    }

    pub fn next(&mut self) -> Option<&'a Vec<u8>> {
        self.left.next()
    }

    /// An argument that FreeSurfer keeps as it is.
    pub fn name(&mut self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        if let Some(word) = self.left.next() {
            return Ok(word.clone());
        }
        if p.mode().reproduce() {
            p.note(self.defect, "FreeSurfer's abort");
            p.put_err(b"terminate called after throwing an instance of 'std::logic_error'\n  what():  basic_string::_M_construct null not valid\n");
            return Err(Stop::Exit(134));
        }
        Err(self.missing(p))
    }

    /// An argument that FreeSurfer reads itself.
    fn read(&mut self, p: &mut Process) -> Result<&'a [u8], Stop> {
        match self.left.next() {
            Some(word) => Ok(word),
            None => Err(self.missing(p)),
        }
    }

    fn missing(&self, p: &mut Process) -> Stop {
        if p.mode().reproduce() {
            p.note(self.defect, "FreeSurfer's crash");
            return Stop::Exit(139);
        }
        p.note(self.defect, "an error");
        let text = [
            self.program.as_bytes(),
            b": option ",
            self.option,
            b" needs an argument (FreeSurfer crashes here)\n",
        ];
        p.put_err(&text.concat());
        Stop::Exit(1)
    }

    /// A name that FreeSurfer copies letter by letter.
    pub fn copied(&mut self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        Ok(self.read(p)?.to_vec())
    }

    pub fn integer(&mut self, p: &mut Process) -> Result<i32, Stop> {
        Ok(atoi(self.read(p)?))
    }

    pub fn real(&mut self, p: &mut Process) -> Result<f64, Stop> {
        Ok(atof(self.read(p)?))
    }

    /// The words up to the next option, added to a list.
    pub fn list(&mut self, p: &mut Process, to: &mut Vec<Vec<u8>>) -> Result<(), Stop> {
        if self.left.as_slice().is_empty() {
            return Err(self.missing(p));
        }
        while let Some(word) = self
            .left
            .as_slice()
            .first()
            .filter(|w| !w.starts_with(b"-"))
        {
            to.push(word.clone());
            self.left.next();
        }
        Ok(())
    }
}

/// `<before><name><after>` and a newline.
pub fn told(p: &mut Process, before: &str, name: &[u8], after: &str) {
    p.put_out(&[before.as_bytes(), name, after.as_bytes(), b"\n"].concat());
}

/// An option without its dashes, in upper case.
pub fn plain(word: &[u8]) -> Vec<u8> {
    word[dashes(word)..].to_ascii_uppercase()
}

fn dashes(word: &[u8]) -> usize {
    word.iter().take(2).take_while(|&&b| b == b'-').count()
}

/// An option as it was given, but in upper case.
pub fn upper(word: &[u8]) -> Vec<u8> {
    word.to_ascii_uppercase()
}

/// The line of `--subsample`.
pub fn subsampling(p: &mut Process, n: i32) {
    let what = if n >= 0 {
        format!("--subsample: Will subsample if size is larger than {n} on all axes!")
    } else {
        "--subsample -1: Will not subsample on any scale!".to_string()
    };
    say(p, &what);
}

/// The time since `start` as both programs tell it.
pub fn minutes(start: std::time::Instant) -> String {
    let seconds = start.elapsed().as_secs_f64().round() as u64;
    format!("{} minutes and {} seconds.", seconds / 60, seconds % 60)
}

/// Some numbers as C++ prints them, with something between them.
pub fn shorts(v: &[f64], between: &str) -> String {
    v.iter()
        .map(|&v| short(v))
        .collect::<Vec<_>>()
        .join(between)
}
