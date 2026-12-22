// SPDX-License-Identifier: Apache-2.0
//! `getfullpath`'s script as tcsh runs it (§3): no variable is quoted in it, so each use reads the
//! name again as shell words. The commands, in order:
//!
//! 1. `set fname = $argv[1]`;
//! 2. `` set dirname = `dirname $fname` ``;
//! 3. `if(! -e $dirname)`: the message and status 1;
//! 4. `pushd $dirname`;
//! 5. `` set dirname = `pwd` ``;
//! 6. `` set base = `basename $fname` ``;
//! 7. `echo $dirname/$base`.

use std::path::{Path, PathBuf};

use larmorx_fs_core::Environment;
use larmorx_fs_core::env::os_bytes;

use super::pattern::{files, is_pattern};
use super::{Answer, Failure, basename, dirname, enter};

type Word = Vec<u8>;

/// A name the script reads in a way that is not reproduced (§5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NotReproduced;

/// Why a command stopped: its message, or a form that is not reproduced.
enum Halt {
    Message(Vec<u8>),
    NotReproduced,
}

impl From<NotReproduced> for Halt {
    fn from(_: NotReproduced) -> Halt {
        Halt::NotReproduced
    }
}

fn halt<T>(message: impl Into<Vec<u8>>) -> Result<T, Halt> {
    Err(Halt::Message(message.into()))
}

/// tcsh's own variables that change how the rest of the script runs, when a name sets them.
const READ_BY_TCSH: &[&[u8]] = &[
    b"anyerror",
    b"backslash_quote",
    b"cdpath",
    b"compat_expr",
    b"csubstnonl",
    b"cwd",
    b"dextract",
    b"dirstack",
    b"dspmbyte",
    b"dunique",
    b"echo",
    b"echo_style",
    b"globdot",
    b"globstar",
    b"histchars",
    b"home",
    b"noglob",
    b"nonomatch",
    b"parseoctal",
    b"path",
    b"printexitvalue",
    b"pushdsilent",
    b"pushdtohome",
    b"symlinks",
    b"time",
    b"verbose",
];

/// What the script prints for `name`, its first of `args` arguments, started in `folder`.
pub(super) fn answer(
    name: &[u8],
    args: usize,
    env: &Environment,
    folder: &Path,
) -> Result<Answer, NotReproduced> {
    if name.iter().any(|b| matches!(b, b'\n' | b'\r')) {
        return Err(NotReproduced);
    }
    let here = std::fs::canonicalize(folder).map_err(|_| NotReproduced)?;
    let mut shell = Shell {
        env,
        stack: vec![here],
        fname: Vec::new(),
        args,
        printed: Answer::default(),
    };
    match shell.script(name) {
        Ok(()) => {}
        Err(Halt::Message(message)) => {
            shell.complain(&message);
            shell.printed.status = 1;
        }
        Err(Halt::NotReproduced) => return Err(NotReproduced),
    }
    Ok(shell.printed)
}

struct Shell<'a> {
    env: &'a Environment,
    /// The directory stack, the current folder first.
    stack: Vec<PathBuf>,
    /// The variable `fname`: its words.
    fname: Vec<Word>,
    args: usize,
    printed: Answer,
}

/// A variable's words where it stands unquoted: each split at blanks.
fn unquoted(value: &[Word]) -> Vec<Word> {
    let blank = |b: &u8| matches!(b, b' ' | b'\t');
    let pieces = value.iter().flat_map(|w| w.split(blank));
    pieces
        .filter(|w| !w.is_empty())
        .map(<[u8]>::to_vec)
        .collect()
}

impl Shell<'_> {
    fn complain(&mut self, message: &[u8]) {
        self.printed.err.extend_from_slice(message);
        self.printed.err.push(b'\n');
    }

    fn script(&mut self, name: &[u8]) -> Result<(), Halt> {
        self.set_fname(unquoted(&[name.to_vec()]))?;
        let folder = self.substitute(b"dirname")?;
        let words = unquoted(&folder);
        if self.is_missing(&words)? {
            let text = [b"ERROR: cannot find ", &folder.join(&b' ')[..]].concat();
            self.printed.out = echo(&text);
            self.printed.status = 1;
            return Ok(());
        }
        self.pushd(&words)?;
        let folder = unquoted(&[os_bytes(self.stack[0].as_os_str())]);
        let folder = self.expand(&folder, None)?;
        let base = self.substitute(b"basename")?;
        // `$dirname/$base`: the last word of the one joined to the first of the other
        let (mut words, mut base) = (unquoted(&folder), unquoted(&base).into_iter());
        let joined = [
            words.pop().unwrap_or_default(),
            b"/".to_vec(),
            base.next().unwrap_or_default(),
        ];
        words.push(joined.concat());
        words.extend(base);
        let words = self.expand(&words, Some(b"echo"))?;
        self.printed.out = echo(&words.join(&b' '));
        Ok(())
    }

    /// `set fname = <words>`: the first word is the value, the next ones other assignments (`name`,
    /// `name=value`, `name = value`, `name[n]=value`).
    fn set_fname(&mut self, words: Vec<Word>) -> Result<(), Halt> {
        let mut words = words.into_iter().peekable();
        let first = words.next();
        self.fname = self.value(first, &mut words)?;
        while let Some(word) = words.next() {
            let end = word
                .iter()
                .position(|b| !(b.is_ascii_alphanumeric() || *b == b'_'));
            let (name, mut rest) = word.split_at(end.unwrap_or(word.len()));
            if name.first().is_none_or(u8::is_ascii_digit) {
                return halt("set: Variable name must begin with a letter.");
            }
            let mut place = None;
            if let Some(inside) = rest.strip_prefix(b"[") {
                let digits = inside.iter().take_while(|b| b.is_ascii_digit()).count();
                if inside.get(digits) != Some(&b']') {
                    return halt("set: Subscript error.");
                }
                place = Some(number(&inside[..digits]));
                rest = &inside[digits + 1..];
            }
            let value = match rest.split_first() {
                Some((b'=', value)) => Some(value.to_vec()),
                Some(_) => {
                    return halt("set: Variable name must contain alphanumeric characters.");
                }
                None if words.next_if(|w| w == b"=").is_some() => words.next(),
                None => None,
            };
            if READ_BY_TCSH.contains(&name) {
                return Err(Halt::NotReproduced);
            }
            match place {
                Some(place) => self.set_word(name, place, value.unwrap_or_default())?,
                None => {
                    let value = self.value(value, &mut words)?;
                    if name == b"fname" {
                        self.fname = value;
                    }
                }
            }
        }
        Ok(())
    }

    /// A value of an assignment: a word expanded, or the words between `(` and `)`.
    fn value(
        &self,
        word: Option<Word>,
        words: &mut impl Iterator<Item = Word>,
    ) -> Result<Vec<Word>, Halt> {
        let Some(word) = word else {
            return Ok(vec![Vec::new()]);
        };
        if word != b"(" {
            return self.expand(&[word], Some(b"set"));
        }
        let mut list = Vec::new();
        for word in words {
            if word == b")" {
                return self.expand(&list, Some(b"set"));
            }
            list.push(word);
        }
        halt("set: Missing ')'.")
    }

    /// `name[place]=value`: one word of a variable.
    fn set_word(&mut self, name: &[u8], place: usize, value: Word) -> Result<(), Halt> {
        if value == b"(" {
            return halt("set: Syntax Error.");
        }
        let count = match name {
            b"fname" => self.fname.len(),
            b"argv" => self.args,
            _ => return halt([name, b": Undefined variable."].concat()),
        };
        if !(1..=count).contains(&place) {
            return halt("set: Subscript out of range.");
        }
        // (several words become one, with blanks between)
        let words = self.expand(std::slice::from_ref(&value), Some(&value))?;
        if name == b"fname" {
            self.fname[place - 1] = words.join(&b' ');
        }
        Ok(())
    }

    /// The words of `` `dirname $fname` `` or `` `basename $fname` ``. A command that fails prints
    /// its message and gives nothing: the script goes on.
    fn substitute(&mut self, program: &[u8]) -> Result<Vec<Word>, Halt> {
        let line = unquoted(&self.fname);
        let output = self
            .expand(&line, Some(program))
            .and_then(|words| coreutils(program, &words));
        let output = match output {
            Ok(output) => output,
            Err(Halt::Message(message)) => {
                self.complain(&message);
                return Ok(Vec::new());
            }
            Err(e) => return Err(e),
        };
        let words = unquoted(&output);
        if line.iter().any(|w| w.iter().any(|b| b"*?[".contains(b))) {
            self.expand(&words, Some(b"set"))
        } else {
            self.expand(&words, None)
        }
    }

    /// `if(! -e <words>)`: whether the folder is missing, or the value of the arithmetic that
    /// further words make of it.
    fn is_missing(&self, words: &[Word]) -> Result<bool, Halt> {
        let Some((first, rest)) = words.split_first() else {
            return halt("if: Missing file name.");
        };
        let mut name = first.clone();
        if is_pattern(first) {
            let mut found = files(first, &self.stack[0])?;
            name = match (found.pop(), found.is_empty()) {
                (None, _) => return halt([&first[..], b": No match."].concat()),
                (Some(one), true) => one,
                (Some(_), false) => return Err(Halt::NotReproduced),
            };
        }
        let missing =
            std::fs::metadata(self.stack[0].join(larmorx_fs_core::files::path_of(&name))).is_err();
        // (a word that is an operator too names a folder only when there is one)
        let read_as_operator = matches!(&first[..], b"!" | b"(" | b")")
            || operator(first).is_some_and(|o| !matches!(o, b"/" | b"|" | b"||" | b"&" | b"&&"));
        if missing && read_as_operator {
            return halt("if: Missing file name.");
        }
        if rest.is_empty() {
            return Ok(missing);
        }
        let mut operators = Vec::new();
        for (k, word) in rest.iter().enumerate() {
            match operator(word) {
                Some(o) => operators.push(o),
                None if k > 0 && word[0].is_ascii_digit() => return Err(Halt::NotReproduced),
                // `)` ends the condition: true, and what follows it would be a command
                None if word == b")" && rest.len() == 1 => return Ok(true),
                None if word == b")" => return Err(Halt::NotReproduced),
                None => return halt("if: Expression Syntax."),
            }
        }
        // operators without a number after them
        match operators.iter().find(|o| matches!(**o, b"/" | b"%")) {
            Some(&b"/") => return halt("Division by 0."),
            Some(_) => return halt("Mod by 0."),
            None => {}
        }
        match operators[..] {
            [b"*" | b"&&" | b"==" | b"=~" | b"<" | b"<=" | b"&"] => Ok(false),
            [b"!=" | b"!~"] => Ok(true),
            [_] => Ok(missing),
            _ if operators.iter().all(|o| matches!(*o, b"+" | b"-")) => Ok(missing),
            _ => Err(Halt::NotReproduced),
        }
    }

    fn pushd(&mut self, words: &[Word]) -> Result<(), Halt> {
        let words = self.expand(words, Some(b"pushd"))?;
        let name = match &words[..] {
            [] => return halt("pushd: No other directory."),
            [name] => name,
            _ => return halt("pushd: Too many arguments."),
        };
        if name == b"-" {
            // the folder before this one, which is none
            return halt(": No such file or directory.");
        }
        let place = name.strip_prefix(b"+").unwrap_or_default();
        let number = !place.is_empty() && place.iter().all(u8::is_ascii_digit);
        if number && place.iter().any(|b| *b != b'0') {
            return halt("pushd: Directory stack not that deep.");
        }
        match enter(name, &self.stack[0]) {
            Ok(folder) => {
                self.stack.insert(0, folder);
                Ok(())
            }
            Err(Failure::NotFound(name)) => {
                halt([&name[..], b": No such file or directory."].concat())
            }
            Err(failure) => halt(failure.message().0),
        }
    }

    /// The words expanded: braces, a leading `~` or `=N`, then (for a `command`, which its error
    /// names) the patterns.
    fn expand(&self, words: &[Word], command: Option<&[u8]>) -> Result<Vec<Word>, Halt> {
        let mut out = Vec::new();
        let (mut patterns, mut matched) = (false, false);
        for word in words {
            for word in braces(word)? {
                let word = self.start(word)?;
                if command.is_none() || !is_pattern(&word) {
                    out.push(word);
                    continue;
                }
                patterns = true;
                let found = files(&word, &self.stack[0])?;
                matched |= !found.is_empty();
                out.extend(found);
            }
        }
        match command {
            Some(name) if patterns && !matched => halt([name, b": No match."].concat()),
            _ => Ok(out),
        }
    }

    /// A word whose start names a folder: `~`, `~user`, `=N`, `=-`.
    fn start(&self, word: Word) -> Result<Word, Halt> {
        let home = word.starts_with(b"~");
        let end = word.iter().position(|b| *b == b'/' || (home && *b == b':'));
        let (first, rest) = word.split_at(end.unwrap_or(word.len()));
        let folder = match first.split_first() {
            Some((b'~', [])) => match self.env.get("HOME") {
                Some(home) => home.to_vec(),
                None => return halt("No $home variable set."),
            },
            Some((b'~', user)) => match home_of(user) {
                Some(home) => home,
                None => return halt([b"Unknown user: ", user, b"."].concat()),
            },
            Some((b'=', b"-")) => self.entry(self.stack.len() - 1)?,
            Some((b'=', n)) if !n.is_empty() && n.iter().all(u8::is_ascii_digit) => {
                self.entry(number(n))?
            }
            _ => return Ok(word),
        };
        Ok([&folder[..], rest].concat())
    }

    fn entry(&self, n: usize) -> Result<Word, Halt> {
        match self.stack.get(n) {
            Some(folder) => Ok(os_bytes(folder.as_os_str())),
            None => halt("Directory stack not that deep."),
        }
    }
}

/// A number of digits only: 0 without one, the largest for one too large.
fn number(digits: &[u8]) -> usize {
    let text = std::str::from_utf8(digits).unwrap_or_default();
    if text.is_empty() {
        0
    } else {
        text.parse().unwrap_or(usize::MAX)
    }
}

/// A word that `if` reads as an operator between two values; `<` and `>` also when more follows.
fn operator(word: &[u8]) -> Option<&[u8]> {
    const OPERATORS: [&[u8]; 14] = [
        b"+", b"-", b"*", b"/", b"%", b"&&", b"||", b"==", b"!=", b"=~", b"!~", b"|", b"^", b"&",
    ];
    if let [first @ (b'<' | b'>'), rest @ ..] = word {
        let two = rest.first().is_some_and(|b| *b == b'=' || b == first);
        return Some(&word[..1 + usize::from(two)]);
    }
    OPERATORS.contains(&word).then_some(word)
}

/// `user`'s home folder, from the password file.
fn home_of(user: &[u8]) -> Option<Word> {
    let file = std::fs::read("/etc/passwd").ok()?;
    file.split(|b| *b == b'\n').find_map(|line| {
        let fields: Vec<&[u8]> = line.split(|b| *b == b':').collect();
        (fields.len() > 5 && fields[0] == user).then(|| fields[5].to_vec())
    })
}

/// The words of a word's braces: `a{b,c}d` gives `abd` and `acd`.
fn braces(word: &[u8]) -> Result<Vec<Word>, Halt> {
    let open = word.iter().position(|b| *b == b'{');
    let Some(open) = open.filter(|_| !matches!(word, b"{" | b"{}")) else {
        return Ok(vec![word.to_vec()]);
    };
    let (mut depth, mut start) = (0, open + 1);
    let mut choices = Vec::new();
    let mut close = None;
    let mut k = open + 1;
    while k < word.len() {
        match word[k] {
            b'{' => depth += 1,
            b'}' if depth > 0 => depth -= 1,
            b'}' => {
                choices.push(&word[start..k]);
                close = Some(k);
                break;
            }
            b',' if depth == 0 => {
                choices.push(&word[start..k]);
                start = k + 1;
            }
            // a set is one piece
            b'[' => k += word[k..].iter().position(|b| *b == b']').unwrap_or(0),
            _ => {}
        }
        k += 1;
    }
    let Some(close) = close else {
        return halt("Missing '}'.");
    };
    let mut words = Vec::new();
    for choice in choices {
        words.extend(braces(
            &[&word[..open], choice, &word[close + 1..]].concat(),
        )?);
    }
    Ok(words)
}

/// GNU `dirname` or `basename` with these arguments: the words it prints, or its error.
fn coreutils(program: &[u8], words: &[Word]) -> Result<Vec<Word>, Halt> {
    let hint = [b"\nTry '", program, b" --help' for more information."].concat();
    let error = |text: &[&[u8]]| {
        halt(
            [&[program, b": "][..], text, &[&hint[..]]]
                .concat()
                .concat(),
        )
    };
    let (mut operands, mut ended, mut zero) = (Vec::new(), false, false);
    for word in words {
        if ended || !word.starts_with(b"-") || word == b"-" {
            // basename's options stop at its first operand, dirname's do not
            ended |= program == b"basename";
            operands.push(word);
        } else if word == b"--" {
            ended = true;
        } else if let Some(long) = word.strip_prefix(b"--") {
            let cut = long.iter().position(|b| *b == b'=').unwrap_or(long.len());
            let options: [&[u8]; 3] = [b"--zero", b"--help", b"--version"];
            let mut fits = options.iter().filter(|o| o.starts_with(&word[..cut + 2]));
            match (fits.next(), fits.next()) {
                (None, _) => return error(&[b"unrecognized option '", word, b"'"]),
                (Some(_), Some(_)) => {
                    let options = b"' is ambiguous; possibilities: '--zero' '--help' '--version'";
                    return error(&[b"option '", word, options]);
                }
                (Some(o), None) if cut < long.len() => {
                    return error(&[b"option '", o, b"' doesn't allow an argument"]);
                }
                (Some(&b"--zero"), None) => zero = true,
                // a text of many words: `if` stops at the second
                (Some(o), None) => return Ok(vec![o.to_vec(), b"text".to_vec()]),
            }
        } else if let Some(c) = word[1..].iter().find(|b| **b != b'z') {
            return error(&[b"invalid option -- '", &[*c], b"'"]);
        } else {
            zero = true;
        }
    }
    let mut lines = match (&operands[..], program) {
        ([], _) => return error(&[b"missing operand"]),
        (names, b"dirname") => names.iter().map(|w| dirname(w).to_vec()).collect(),
        ([name], _) => vec![basename(name).to_vec()],
        ([name, suffix], _) => {
            let base = basename(name);
            let cut = base.strip_suffix(&suffix[..]).filter(|b| !b.is_empty());
            vec![cut.unwrap_or(base).to_vec()]
        }
        ([_, _, extra, ..], _) => return error(&[b"extra operand '", extra, b"'"]),
    };
    if zero {
        // a NUL byte after each name instead of a new line: tcsh reads up to the first
        lines.truncate(1);
    }
    Ok(lines)
}

/// `echo` of one text: its backslash sequences read, then a new line (none after `\c`).
fn echo(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((c, after)) = rest.split_first() {
        rest = after;
        if *c != b'\\' {
            out.push(*c);
            continue;
        }
        let known = after
            .first()
            .and_then(|b| b"abefnrtv\\0c".iter().position(|k| k == b));
        match known {
            Some(10) => return out,
            Some(9) => {
                let digits = after[1..].iter().take(3);
                let digits: Vec<u32> = digits
                    .take_while(|b| (b'0'..=b'7').contains(*b))
                    .map(|b| u32::from(b - b'0'))
                    .collect();
                out.push(digits.iter().fold(0, |v, d| v * 8 + d) as u8);
                rest = &after[1 + digits.len()..];
            }
            Some(k) => {
                out.push(b"\x07\x08\x1b\x0c\n\r\t\x0b\\"[k]);
                rest = &after[1..];
            }
            None => out.push(b'\\'),
        }
    }
    out.push(b'\n');
    out
}
