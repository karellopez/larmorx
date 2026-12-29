// SPDX-License-Identifier: Apache-2.0
//! `extract_talairach_avi_QA.awk` (`specs/freesurfer-classic-small.md` §5): the last answer of the registration to Talairach space in its log:
//! twelve numbers and the quality of the match, which recon-all compares with a limit.

use larmorx_core::cscan::strtod;
use larmorx_core::defects::FS_1679;
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::{Process, Stop};

/// The numbers before the quality.
const NUMBERS: usize = 12;
/// Languages that write a comma before decimals, by the first letters of their locales' names.
const COMMAS: [&str; 20] = [
    "ca", "cs", "da", "de", "el", "es", "eu", "fi", "fr", "gl", "hu", "it", "nb", "nl", "pl", "pt",
    "ro", "ru", "sv", "tr",
];

/// What the log has said so far.
#[derive(Default)]
struct Answer {
    numbers: Vec<Vec<u8>>,
    /// Where the next number goes, and how many rows of the answer were read: its title is the first.
    at: usize,
    rows: usize,
}

impl Answer {
    fn put(&mut self, word: &[u8]) {
        if self.numbers.len() <= self.at {
            self.numbers.resize(self.at + 1, Vec::new());
        }
        self.numbers[self.at] = word.to_vec();
        self.at += 1;
    }

    fn line(&mut self, line: &[u8]) {
        let holds = |text: &[u8]| line.windows(text.len()).any(|w| w == text);
        let words = line.split(|c| b" \t".contains(c));
        let words: Vec<&[u8]> = words.filter(|w| !w.is_empty()).collect();
        if words.len() == 6 && self.rows > 0 {
            for word in &words {
                self.put(word);
            }
            self.rows += 1;
            if self.rows == 3 {
                self.rows = 0;
            }
        }
        if holds(b"eta,q") {
            self.put(words.get(1).copied().unwrap_or_default());
        }
        if holds(b"second partial in parameter space") {
            (self.rows, self.at) = (self.rows + 1, 0);
        }
    }

    fn number(&self, k: usize) -> f64 {
        self.numbers.get(k).map_or(0.0, |word| strtod(word).0)
    }

    fn told(&self) -> String {
        let mut text = String::new();
        for k in 0..NUMBERS {
            text += &decimal(self.number(k), 5, 0);
        }
        let quality = decimal(self.number(NUMBERS), 10, 5);
        text + &format!("{quality}\nTalAviQA: {quality}\n")
    }
}

/// `%<width>.<places>f`.
fn decimal(v: f64, width: usize, places: usize) -> String {
    if v.is_nan() {
        let text = if v.is_sign_negative() { "-nan" } else { "nan" };
        return format!("{text:>width$}");
    }
    format!("{v:width$.places$}")
}

/// Whether a file's name is one of awk's assignments (`name=value`), which this script has no use of.
fn assignment(word: &[u8]) -> bool {
    let name = word.split(|&c| c == b'=').next().unwrap_or_default();
    name.len() < word.len()
        && name.first().is_some_and(|c| !c.is_ascii_digit())
        && name.iter().all(|&c| c == b'_' || c.is_ascii_alphanumeric())
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut files = argv.get(1..).unwrap_or_default();
    if files.first().is_some_and(|f| f == b"--") {
        files = &files[1..];
    }
    let mut named = files.iter().filter(|f| !f.is_empty() && !assignment(f));
    let mut answer = Answer::default();
    let mut read = |text: &[u8]| {
        let lines = text.strip_suffix(b"\n").unwrap_or(text);
        lines.split(|&c| c == b'\n').for_each(|l| answer.line(l));
    };
    let first = named.next();
    let all = first.into_iter().chain(named);
    let mut any = false;
    for name in all {
        any = true;
        let text = if name == b"-" {
            standard_input()
        } else {
            std::fs::read(path_of(name))
        };
        match text {
            Ok(text) => read(&text),
            Err(e) => {
                let why = strerror(errno_of(&e));
                let text = if path_of(name).is_dir() {
                    format!("awk: read error ({why})\n").into_bytes()
                } else {
                    [
                        b"awk: cannot open ",
                        &name[..],
                        b" (",
                        why.as_bytes(),
                        b")\n",
                    ]
                    .concat()
                };
                p.put_err(&text);
                return Ok(2);
            }
        }
    }
    if !any && let Ok(text) = standard_input() {
        read(&text);
    }
    let of = ["LC_ALL", "LC_NUMERIC", "LANG"];
    let language = of.iter().find_map(|name| p.env.non_empty(name));
    if language.is_some_and(|l| COMMAS.iter().any(|c| l.starts_with(c.as_bytes()))) {
        p.note(&FS_1679, "the numbers with a point");
    }
    p.put_out(answer.told().as_bytes());
    Ok(0)
}

fn standard_input() -> std::io::Result<Vec<u8>> {
    let mut text = Vec::new();
    std::io::Read::read_to_end(&mut std::io::stdin(), &mut text)?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::{Answer, assignment};

    fn of(text: &str) -> String {
        let mut a = Answer::default();
        text.lines().for_each(|l| a.line(l.as_bytes()));
        a.told()
    }

    #[test]
    fn the_last_answer_of_a_log() {
        let title = "second partial in parameter space\n";
        let rows = "1 2 3 4 5 6\n7 8 9 10 11 12.5\n-0.4 2.5 1e3 x 5 6\n";
        let told = of(&format!("{title}{rows}eta,q 0.123456 7\n"));
        let row = "    1    2    3    4    5    6    7    8    9   10   11   12";
        assert_eq!(told, format!("{row}   0.12346\nTalAviQA:    0.12346\n"));
        let none = "    0".repeat(12);
        assert_eq!(
            of("1 2 3 4 5 6\n"),
            format!("{none}   0.00000\nTalAviQA:    0.00000\n")
        );
        // (titles that follow each other: the count goes past the last row, and nothing stops it)
        let more = of(&format!("{title}1 2 3 4 5 6\n{title}{rows}eta,q 0.9 7\n"));
        assert_eq!(more, format!("{row}  -0.40000\nTalAviQA:   -0.40000\n"));
    }

    #[test]
    fn words_that_are_no_files() {
        assert!(assignment(b"x=1") && assignment(b"_a2=") && !assignment(b"2x=1"));
        assert!(!assignment(b"./x=1") && !assignment(b"=1") && !assignment(b"log"));
    }
}
