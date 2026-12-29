// SPDX-License-Identifier: Apache-2.0
//! What FreeSurfer's tcsh scripts do around the programs they run (`specs/seg2cc.md` §2): lines on standard output
//! and in a log, programs with one or both of their streams in the log too, and the few commands of the system they
//! call (`date`, `uname -a`, `mkdir -p`, `rm`, `cat`, `dirname`).
//!
//! The programs run in this process, each a [`Process`] of its own whose streams go where the shell's pipe would take
//! them, in the order the C library writes them into it ([`Pipe`]).

use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::FS_1278;
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::{Here, as_path, is_separator, path_of};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Process, Stop, system};

/// A script's run: its process, the log and the programs' environment (the process's).
pub struct Script<'a> {
    pub p: &'a mut Process,
    /// The log's name; none before the script has one.
    pub log: Option<Vec<u8>>,
    /// The names of files and folders that stand in the script's lines ([`Script::name`]).
    names: Vec<Vec<u8>>,
}

/// Which streams of a program go through `tee` into the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Through {
    /// `|&`: both, in the order they are written into the pipe.
    Both,
    /// `|`: standard output; standard error stays the script's.
    Output,
}

/// The lines of standard error before which a program's standard output is on its way: the C++ library's, and
/// `mri_convert`'s own (observed).
const AFTER_THE_BUFFER: [&[u8]; 3] = [b"error: ", b"warning: ", b"mri_convert: "];

/// The size of the C library's buffer of a stream that is no terminal.
const BUFFER: usize = 4096;

/// The two streams of a program in one pipe: standard error at once, standard output through the C library's buffer,
/// written when it is full, when the program flushes it, at the program's end, and before some lines on standard error
/// ([`AFTER_THE_BUFFER`]).
#[derive(Default)]
struct Pipe {
    /// What has come through.
    whole: Vec<u8>,
    /// Standard output that is still in its buffer.
    kept: Vec<u8>,
    /// Standard error where it does not go through the pipe.
    apart: Vec<u8>,
}

struct End {
    pipe: Arc<Mutex<Pipe>>,
    error: bool,
    both: bool,
}

impl Write for End {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let Ok(mut pipe) = self.pipe.lock() else {
            return Ok(bytes.len());
        };
        let pipe = &mut *pipe;
        if !self.error {
            pipe.kept.extend_from_slice(bytes);
            let full = pipe.kept.len() / BUFFER * BUFFER;
            pipe.whole.extend(pipe.kept.drain(..full));
        } else if self.both {
            if AFTER_THE_BUFFER.iter().any(|w| bytes.starts_with(w)) {
                pipe.whole.append(&mut pipe.kept);
            }
            pipe.whole.extend_from_slice(bytes);
        } else {
            pipe.apart.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.error
            && let Ok(mut pipe) = self.pipe.lock()
        {
            let pipe = &mut *pipe;
            pipe.whole.append(&mut pipe.kept);
        }
        Ok(())
    }
}

/// The C library's text of a file's failure.
pub fn reason(e: &std::io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::NotFound => "No such file or directory",
        ErrorKind::PermissionDenied => "Permission denied",
        ErrorKind::IsADirectory => "Is a directory",
        ErrorKind::NotADirectory => "Not a directory",
        ErrorKind::AlreadyExists => "File exists",
        _ if path_is_folder(e) => "Is a directory",
        _ => "Input/output error",
    }
}

/// Whether the system says so of a folder in a way of its own (21, `EISDIR`).
fn path_is_folder(e: &std::io::Error) -> bool {
    cfg!(unix) && e.raw_os_error() == Some(21)
}

impl<'a> Script<'a> {
    /// A script at its start, without a log.
    pub fn new(p: &'a mut Process) -> Script<'a> {
        Script {
            p,
            log: None,
            names: Vec::new(),
        }
    }

    /// Takes a text for the name of a file or a folder, and gives it back: in every line from here on its separators,
    /// which on Windows are backslashes, stay as they are, where it stands alone or before what lies in that folder.
    pub fn name(&mut self, name: impl Into<Vec<u8>>) -> Vec<u8> {
        let name = name.into();
        if !self.names.contains(&name) {
            self.names.push(name.clone());
        }
        name
    }

    /// `echo <text>`: the text and a new line. The shell reads the words `-n` and `\...` in it (FS-1278): `reproduce`.
    /// A separator in a name is none of them.
    fn echo(&mut self, text: &[u8]) -> Vec<u8> {
        let plain = [text, b"\n"].concat();
        if !text.contains(&b'\\') && !text.starts_with(b"-n") {
            return plain;
        }
        let read = echoed(text, &self.names);
        if read != plain {
            self.p
                .note(&FS_1278, "the script's lines, as they are written");
            if self.p.mode().reproduce() {
                return read;
            }
        }
        plain
    }

    /// `echo <text> | tee -a <log>`.
    pub fn say(&mut self, text: impl AsRef<[u8]>) -> bool {
        let line = self.echo(text.as_ref());
        self.tee(&line)
    }

    /// Bytes on standard output and at the log's end: whether the log took them.
    pub fn tee(&mut self, bytes: &[u8]) -> bool {
        self.p.put_out(bytes);
        let Some(log) = &self.log else { return true };
        let opened = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path_of(log))
            .and_then(|mut f| f.write_all(bytes));
        if let Err(e) = opened {
            let text = [b"tee: ", &log[..], b": ", reason(&e).as_bytes(), b"\n"].concat();
            self.p.flush();
            self.p.put_err(&text);
            return false;
        }
        true
    }

    /// `echo <text>` alone.
    pub fn line(&mut self, text: impl AsRef<[u8]>) {
        let line = self.echo(text.as_ref());
        self.p.put_out(&line);
    }

    /// The words of a command, said and then run through `tee` into the log: the pipeline's status.
    pub fn run(&mut self, words: &[&[u8]], through: Through) -> i32 {
        self.say(words.join(&b' '));
        self.quietly(words, through)
    }

    /// [`Script::run`] without the command's line.
    pub fn quietly(&mut self, words: &[&[u8]], through: Through) -> i32 {
        let known = crate::PROGRAMS
            .iter()
            .find(|(name, _)| name.as_bytes() == words[0]);
        let (status, whole, apart) = match known {
            Some((_, body)) => self.own(*body, words, through),
            None => self.other(words, through),
        };
        if !apart.is_empty() {
            self.p.flush();
            self.p.put_err(&apart);
        }
        let written = self.tee(&whole);
        if status == 0 && !written { 1 } else { status }
    }

    /// One of larmorx's programs, in this process.
    fn own(
        &mut self,
        body: crate::Body,
        words: &[&[u8]],
        through: Through,
    ) -> (i32, Vec<u8>, Vec<u8>) {
        let pipe = Arc::new(Mutex::new(Pipe::default()));
        let end = |error| {
            Box::new(End {
                pipe: pipe.clone(),
                error,
                both: through == Through::Both,
            })
        };
        let argv: Vec<Vec<u8>> = words.iter().map(|w| w.to_vec()).collect();
        let mut q = Process::new(self.p.env.clone(), self.p.mode(), end(false), end(true));
        q.progname = argv[0].clone();
        q.clock = self.p.clock;
        q.set_io_threads(thread_count(q.env.get("OMP_NUM_THREADS")));
        let ended = body(&mut q, &argv);
        let crashed = matches!(ended, Err(Stop::Exit(134 | 139)));
        let status = ended.unwrap_or_else(Stop::status);
        if !crashed {
            q.flush();
        }
        for n in q.take_notices().into_vec() {
            self.p.note(n.defect, n.detail);
        }
        drop(q);
        let mut pipe = pipe
            .lock()
            .map(|mut p| std::mem::take(&mut *p))
            .unwrap_or_default();
        if crashed {
            // (the shell's line about it; what was in the buffer is lost)
            let text: &[u8] = if status == 139 {
                b"Segmentation fault \n"
            } else {
                b"Abort \n"
            };
            pipe.apart.extend_from_slice(text);
        }
        (status, pipe.whole, pipe.apart)
    }

    /// A program of the system's, found on the `PATH`.
    fn other(&mut self, words: &[&[u8]], through: Through) -> (i32, Vec<u8>, Vec<u8>) {
        let missing = [words[0], b": Command not found.\n"].concat();
        let apart = |text: Vec<u8>| match through {
            Through::Both => (1, text, Vec::new()),
            Through::Output => (1, Vec::new(), text),
        };
        let Some(program) = self.which(words[0]) else {
            return apart(missing);
        };
        let args: Vec<OsString> = words[1..]
            .iter()
            .map(|w| as_path(w).into_os_string())
            .collect();
        let mut command = std::process::Command::new(program);
        command
            .args(args)
            .stdin(std::process::Stdio::null())
            .env_clear();
        for (name, value) in self.p.env.iter() {
            command.env(as_path(name), as_path(value));
        }
        if let Some(folder) = Here::now().folder() {
            command.current_dir(folder);
        }
        match command.output() {
            Err(e) => apart([words[0], b": ", reason(&e).as_bytes(), b".\n"].concat()),
            Ok(done) => {
                let status = done.status.code().unwrap_or(1);
                match through {
                    Through::Both => (status, [done.stderr, done.stdout].concat(), Vec::new()),
                    Through::Output => (status, done.stdout, done.stderr),
                }
            }
        }
    }

    /// The first executable file of this name on the `PATH`.
    pub fn which(&self, name: &[u8]) -> Option<PathBuf> {
        let path = self.p.env.get("PATH")?;
        let listed = std::env::split_paths(&as_path(path)).collect::<Vec<_>>();
        listed.into_iter().find_map(|folder| {
            let plain = folder.join(as_path(name));
            let windows = plain.with_extension("exe");
            let there = |p: &Path| p.is_file() && executable(p);
            if there(&plain) {
                Some(plain)
            } else {
                (cfg!(windows) && there(&windows)).then_some(windows)
            }
        })
    }

    /// `mkdir -p <folder>`, its message on standard error.
    pub fn make_folder(&mut self, folder: &[u8]) {
        let path = path_of(folder);
        let Err(e) = std::fs::create_dir_all(&path) else {
            return;
        };
        // (the message names the part that is in the way)
        let ancestors: Vec<&Path> = path.ancestors().collect();
        let file = ancestors
            .iter()
            .rev()
            .find(|a| !a.as_os_str().is_empty() && a.exists() && !a.is_dir());
        let (name, text) = match file {
            Some(f) if **f == *path => (os_bytes(f.as_os_str()), "File exists"),
            Some(f) => (os_bytes(f.as_os_str()), "Not a directory"),
            None => (folder.to_vec(), reason(&e)),
        };
        let text = [
            b"mkdir: cannot create directory '",
            &name[..],
            b"': ",
            text.as_bytes(),
            b"\n",
        ]
        .concat();
        self.p.flush();
        self.p.put_err(&text);
    }

    /// The words of a file as `cat` in backquotes gives them, none after its message for one that cannot be read.
    pub fn words_of(&mut self, file: &[u8]) -> Vec<Vec<u8>> {
        match std::fs::read(path_of(file)) {
            Ok(text) => words(&text),
            Err(e) => {
                let text = [b"cat: ", file, b": ", reason(&e).as_bytes(), b"\n"].concat();
                self.p.flush();
                self.p.put_err(&text);
                Vec::new()
            }
        }
    }

    /// `date`'s line in the C locale: `Tue Dec 22 09:39:25 CET 2026`.
    pub fn date(&mut self) -> String {
        let now = self.p.now();
        let Some(t) = self.p.localtime(now) else {
            return String::new();
        };
        let day = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][t.wday.rem_euclid(7) as usize];
        let month = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ][t.mon.rem_euclid(12) as usize];
        format!(
            "{day} {month} {:2} {:02}:{:02}:{:02} {} {}",
            t.mday,
            t.hour,
            t.min,
            t.sec,
            String::from_utf8_lossy(&t.zone),
            i64::from(t.year) + 1900
        )
    }
}

#[cfg(unix)]
fn executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_: &Path) -> bool {
    true
}

/// The physical name of the current folder (`pwd`).
pub fn folder_here() -> Vec<u8> {
    system::working_directory().unwrap_or_default()
}

/// `uname -a`'s line, as Ubuntu's coreutils print it.
pub fn uname() -> Vec<u8> {
    let version = std::fs::read_to_string("/proc/sys/kernel/version").unwrap_or_default();
    let machine = system::machine_type();
    [
        &system::system_name()[..],
        &system::host_name().unwrap_or_default(),
        &system::kernel_release().unwrap_or_default(),
        version.trim_end_matches('\n').as_bytes(),
        &machine,
        &machine,
        &machine,
        b"GNU/Linux",
    ]
    .join(&b' ')
}

/// The words of a text, between its blanks, tabs and line ends.
pub fn words(text: &[u8]) -> Vec<Vec<u8>> {
    text.split(|b| matches!(b, b' ' | b'\t' | b'\n'))
        .filter(|w| !w.is_empty())
        .map(<[u8]>::to_vec)
        .collect()
}

/// GNU `dirname` of a name (`.` for one without a folder).
pub fn dirname(name: &[u8]) -> Vec<u8> {
    let separator = |b: &u8| *b == b'/' || (cfg!(windows) && *b == b'\\');
    let trimmed = name.iter().rposition(|b| !separator(b)).map(|k| k + 1);
    let Some(end) = trimmed else {
        return if name.is_empty() { b"." } else { b"/" }.to_vec();
    };
    match name[..end].iter().rposition(separator) {
        None => b".".to_vec(),
        Some(k) => match name[..k].iter().rposition(|b| !separator(b)) {
            None => name[..1].to_vec(),
            Some(last) => name[..=last].to_vec(),
        },
    }
}

/// A word where tcsh compares numbers: its value (past 64 bits it wraps), or the shell's complaint.
pub fn number(word: &[u8]) -> Result<i64, &'static str> {
    let digits = word.strip_prefix(b"-").unwrap_or(word);
    if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) {
        let v = digits.iter().fold(0i64, |v, d| {
            v.wrapping_mul(10).wrapping_add(i64::from(d - b'0'))
        });
        return Ok(if word.len() > digits.len() {
            v.wrapping_neg()
        } else {
            v
        });
    }
    Err(if word.first().is_some_and(u8::is_ascii_digit) {
        "Badly formed number."
    } else {
        "Expression Syntax."
    })
}

/// Which bytes of a line are the separators of these names, where one stands as a word or as a word's first folders.
fn separators(text: &[u8], names: &[Vec<u8>]) -> Vec<bool> {
    let mut found = vec![false; text.len()];
    let ends = |b: Option<&u8>| b.is_none_or(|b| *b == b' ');
    for name in names.iter().filter(|n| !n.is_empty()) {
        for (at, there) in text.windows(name.len()).enumerate() {
            let after = text.get(at + name.len());
            if there == &name[..]
                && ends(text[..at].last())
                && (ends(after) || after.is_some_and(|b| is_separator(*b)))
            {
                for (f, b) in found[at..].iter_mut().zip(there) {
                    *f |= is_separator(*b);
                }
            }
        }
    }
    found
}

/// tcsh's `echo` of a line: a first word `-n` dropped with the line's end, the backslash sequences read, but for the
/// separators of the names in it.
fn echoed(text: &[u8], names: &[Vec<u8>]) -> Vec<u8> {
    let (text, end) = match text.strip_prefix(b"-n") {
        Some(b"") => return Vec::new(),
        Some(rest) if rest[0] == b' ' => (&rest[1..], false),
        _ => (text, true),
    };
    let separator = separators(text, names);
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((&c, after)) = rest.split_first() {
        let at = text.len() - rest.len();
        rest = after;
        if c != b'\\' || separator[at] {
            out.push(c);
            continue;
        }
        let Some(&next) = after.first() else {
            out.push(b'\\');
            break;
        };
        if next == b'c' {
            return out;
        }
        if next == b'0' {
            let digits = after[1..].iter().take(3);
            let digits: Vec<u8> = digits
                .take_while(|d| (b'0'..=b'7').contains(*d))
                .map(|d| d - b'0')
                .collect();
            let value = digits.iter().fold(0u32, |v, &d| v * 8 + u32::from(d));
            out.push(value as u8);
            rest = &after[1 + digits.len()..];
            continue;
        }
        match b"abefnrtv\\".iter().position(|&k| k == next) {
            Some(k) => {
                out.push(b"\x07\x08\x1b\x0c\n\r\t\x0b\\"[k]);
                rest = &after[1..];
            }
            None => out.push(b'\\'),
        }
    }
    if end {
        out.push(b'\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_words_and_numbers() {
        for (name, folder) in [
            ("a/b", "a"),
            ("a", "."),
            ("/a", "/"),
            ("a//b//", "a"),
            ("//", "/"),
            ("", "."),
        ] {
            assert_eq!(dirname(name.as_bytes()), folder.as_bytes(), "{name}");
        }
        assert_eq!(number(b"-12"), Ok(-12));
        assert_eq!(number(b"012"), Ok(12));
        assert_eq!(number(b"1.5"), Err("Badly formed number."));
        assert_eq!(number(b"x"), Err("Expression Syntax."));
        assert_eq!(number(b"-"), Err("Expression Syntax."));
        assert_eq!(echoed(b"-n a b", &[]), b"a b");
        assert_eq!(echoed(b"a\\tb\\101\\0101\\cz", &[]), b"a\tb\\101A");
        assert_eq!(words(b"  a b\n\nc "), [b"a", b"b", b"c"]);
    }

    /// On Windows a name's backslashes stay, whole, with blanks or relative, and those of a word that is no name are
    /// read; elsewhere a backslash is a letter of the name, and the shell reads it.
    #[test]
    fn a_name_keeps_its_separators() {
        let names = [
            &br"D:\tmp\new\a"[..],
            br"C:\J D\new\t.mgz",
            br"new\a",
            br"\\host\nu",
        ];
        let names = names.map(<[u8]>::to_vec);
        for (line, windows, elsewhere) in [
            (
                r"tmpdir is D:\tmp\new\a",
                r"tmpdir is D:\tmp\new\a",
                "tmpdir is D:\tmp\new\x07",
            ),
            (
                r"x D:\tmp\new\a/n.mgz C:\J D\new\t.mgz new\a\\0/ \\host\nu 1\t2",
                "x D:\\tmp\\new\\a/n.mgz C:\\J D\\new\\t.mgz new\\a\\0/ \\\\host\\nu 1\t2",
                "x D:\tmp\new\x07/n.mgz C:\\J D\new\t.mgz new\x07\\0/ \\host\nu 1\t2",
            ),
            // (another word that holds a name's text)
            (r"1new\a new\ab", "1new\x07 new\x07b", "1new\x07 new\x07b"),
        ] {
            let want = if cfg!(windows) { windows } else { elsewhere };
            let read = String::from_utf8(echoed(line.as_bytes(), &names)).unwrap();
            assert_eq!(read, format!("{want}\n"));
        }
    }

    #[test]
    fn the_streams_meet_as_the_c_library_writes_them() {
        let pipe = Arc::new(Mutex::new(Pipe::default()));
        let end = |error| End {
            pipe: pipe.clone(),
            error,
            both: true,
        };
        let (mut out, mut err) = (end(false), end(true));
        out.write_all(b"one\n").unwrap();
        err.write_all(b"two\n").unwrap();
        err.write_all(b"error: three\n").unwrap();
        out.write_all(&[b'x'; BUFFER + 1]).unwrap();
        err.write_all(b"four\n").unwrap();
        out.flush().unwrap();
        let whole = std::mem::take(&mut pipe.lock().unwrap().whole);
        let want = [
            &b"two\none\nerror: three\n"[..],
            &[b'x'; BUFFER],
            b"four\nx",
        ]
        .concat();
        assert_eq!(whole, want);
    }
}
