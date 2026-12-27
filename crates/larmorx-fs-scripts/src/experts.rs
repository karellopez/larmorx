// SPDX-License-Identifier: Apache-2.0
//! The expert options: files whose lines give a program's name and the options it gets beside the script's own
//! (`specs/fsr-getxopts.md`; the check of such a file: `specs/seg2cc.md` §6, FS-1275).

use std::io::Result;

use larmorx_core::defects::{FS_1278, FS_1805, FS_1835};
use larmorx_fs_core::Process;
use larmorx_fs_core::files::path_of;

use crate::shell::echo;

/// What the scripts say of a file with two lines for one program, before its name.
pub(crate) const DOUBLED: &[u8] =
    b"ERROR: multiple occurrences of a command in expert options file ";

/// An expert-options file: its lines without those that hold a `#`, each as its words.
pub(crate) struct Experts(Vec<Vec<Vec<u8>>>);

impl Experts {
    pub fn read(name: &[u8]) -> Result<Experts> {
        Ok(Experts::of(&std::fs::read(path_of(name))?))
    }

    /// A file without a line.
    pub fn none() -> Experts {
        Experts(Vec::new())
    }

    fn of(text: &[u8]) -> Experts {
        let text = text.strip_suffix(b"\n").unwrap_or(text);
        let lines = text.split(|&c| c == b'\n').filter(|l| !l.contains(&b'#'));
        let words = |line: &[u8]| -> Vec<Vec<u8>> {
            line.split(|&c| matches!(c, b' ' | b'\t'))
                .filter(|w| !w.is_empty())
                .map(<[u8]>::to_vec)
                .collect()
        };
        Experts(lines.map(words).collect())
    }

    /// Whether two lines name the same program. Two lines without a word are taken for one by FreeSurfer (FS-1805).
    pub fn doubled(&self, p: &mut Process) -> bool {
        let [named, blank] = self.twice();
        if named || !blank {
            return named;
        }
        let reproduce = p.mode().reproduce();
        let told = ["blank lines count for nothing", "blank lines are a program"];
        p.note(&FS_1805, told[usize::from(reproduce)]);
        reproduce
    }

    /// Whether a program stands on two lines, and whether two lines name none.
    fn twice(&self) -> [bool; 2] {
        let mut names: Vec<&[u8]> = self
            .0
            .iter()
            .map(|line| line.first().map_or(&b""[..], Vec::as_slice))
            .collect();
        names.sort_unstable();
        let mut pairs = names.windows(2).filter(|w| w[0] == w[1]);
        let blank = pairs.clone().any(|w| w[0].is_empty());
        [pairs.any(|w| !w[0].is_empty()), blank]
    }
}

/// The options these files give a program, line after line, file after file, as the script gets them from `fsr-getxopts`.
pub(crate) fn options(p: &mut Process, files: &[Experts], program: &str) -> Vec<Vec<u8>> {
    let lines = files.iter().flat_map(|f| &f.0);
    let of_it = lines.filter(|l| l.first().is_some_and(|w| w == program.as_bytes()));
    let words: Vec<Vec<u8>> = of_it.flat_map(|l| l[1..].iter().cloned()).collect();
    // (printed as one word: `-n` is lost only when it is alone)
    let line = words.join(&b' ');
    // (on Windows a backslash parts folders)
    let printed = if cfg!(windows) && line != b"-n" {
        line
    } else {
        echo(&[&line])
    };
    let read: Vec<Vec<u8>> = printed
        .split(|&c| matches!(c, b' ' | b'\t' | b'\n'))
        .filter(|w| !w.is_empty())
        .map(<[u8]>::to_vec)
        .collect();
    if read == words {
        return words;
    }
    let reproduce = p.mode().reproduce();
    if words == [b"-n"] {
        let told = ["-n is given on", "-n is lost"];
        p.note(&FS_1835, told[usize::from(reproduce)]);
    } else {
        let told = [
            "the options as written",
            "the options as the shell prints them",
        ];
        p.note(&FS_1278, told[usize::from(reproduce)]);
    }
    if reproduce { read } else { words }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_named_twice() {
        let twice = |text: &str| Experts::of(text.as_bytes()).twice();
        assert_eq!(twice("a 1\nb\n\n"), [false, false]);
        assert_eq!(twice("a\n\nb\n\n"), [false, true]);
        assert_eq!(twice("a 1\n  a 2"), [true, false]);
        assert_eq!(twice("a 1\na 2 # not this one\n"), [false, false]);
    }
}
