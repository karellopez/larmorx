// SPDX-License-Identifier: Apache-2.0
//! What FreeSurfer's scripts ask of their shell and of the system's small programs, answered without either
//! (`specs/seg2cc.md` §2).

use std::time::{Duration, Instant, SystemTime};

use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::{as_path, is_separator, last_separator, path_of};
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::usage::{ResourceUsage, resource_usage};
use larmorx_fs_core::{Process, system};

/// The words of a line as the shell's `echo` prints them, the line's end included: a first word `-n` goes with the line's end, a
/// backslash and what follows it is a character.
pub(crate) fn echo(words: &[&[u8]]) -> Vec<u8> {
    let (words, end) = match words.split_first() {
        Some((&b"-n", rest)) => (rest, &b""[..]),
        _ => (words, &b"\n"[..]),
    };
    let text = words.join(&b' ');
    let mut out = Vec::with_capacity(text.len() + 1);
    let mut rest = &text[..];
    while let Some((&c, after)) = rest.split_first() {
        rest = after;
        if c != b'\\' {
            out.push(c);
            continue;
        }
        let known = match rest.first() {
            Some(b'a') => 7,
            Some(b'b') => 8,
            Some(b'c') => return out,
            Some(b'e') => 27,
            Some(b'f') => 12,
            Some(b'n') => b'\n',
            Some(b'r') => b'\r',
            Some(b't') => b'\t',
            Some(b'v') => 11,
            Some(b'\\') => b'\\',
            Some(b'0') => {
                let digits = rest[1..].iter().take(3);
                let digits: Vec<u8> = digits
                    .take_while(|c| (b'0'..b'8').contains(c))
                    .copied()
                    .collect();
                rest = &rest[digits.len()..];
                let value = |n: u8, d: &u8| n.wrapping_mul(8).wrapping_add(d - b'0');
                digits.iter().fold(0, value)
            }
            _ => {
                out.push(b'\\');
                continue;
            }
        };
        out.push(known);
        rest = &rest[1..];
    }
    out.extend_from_slice(end);
    out
}

/// A number as the shell's `if` reads one, or what it says of anything else.
pub(crate) fn number(word: &[u8]) -> Result<i64, &'static str> {
    /// A dash and one of these asks something of a file.
    const ASKS: &[u8] = b"bcdefgklmoprstuwxzACDFGIKLMNPSUXZ";
    let digits = word.strip_prefix(b"-").unwrap_or(word);
    if digits.len() < word.len() && !digits.first().is_some_and(u8::is_ascii_digit) {
        let asks = |c: &u8| ASKS.contains(c);
        return match digits.first() {
            None => Ok(0),
            Some(_) if digits.iter().all(asks) => Err("if: Missing file name."),
            Some(c) if asks(c) => Err("if: Malformed file inquiry."),
            Some(_) => Err("if: Badly formed number."),
        };
    }
    if !digits.first().is_some_and(u8::is_ascii_digit) {
        return Err("if: Expression Syntax.");
    }
    if !digits.iter().all(u8::is_ascii_digit) {
        return Err("if: Badly formed number.");
    }
    let add = |n: i64, d: &u8| n.wrapping_mul(10).wrapping_add(i64::from(d - b'0'));
    let n = digits.iter().fold(0, add);
    Ok(if digits.len() < word.len() {
        n.wrapping_neg()
    } else {
        n
    })
}

/// The system's words for an error of a file.
pub(crate) fn why(e: &std::io::Error) -> String {
    strerror(errno_of(e))
}

/// `date`: `Fri Dec 25 03:29:26 CET 2026`.
pub(crate) fn date(p: &mut Process, now: i64) -> Vec<u8> {
    let text = p.local_c_string(now).unwrap_or_default();
    let zone = p.localtime(now).map(|t| t.zone).unwrap_or_default();
    // (the year is the last word)
    let at = text.iter().rposition(|&c| c == b' ').unwrap_or(text.len());
    [&text[..at], b" ", &zone, &text[at..]].concat()
}

/// `uname -a`, as Ubuntu's prints it on Linux; elsewhere what is known.
pub(crate) fn uname() -> Vec<u8> {
    let machine = system::machine_type();
    let version = std::fs::read("/proc/sys/kernel/version").unwrap_or_default();
    let end = if cfg!(target_os = "linux") {
        &b"GNU/Linux"[..]
    } else {
        b""
    };
    let own = [
        system::system_name(),
        system::host_name().unwrap_or_default(),
        system::kernel_release().unwrap_or_default(),
        version.strip_suffix(b"\n").unwrap_or(&version).to_vec(),
        machine.clone(),
        machine.clone(),
        machine,
        end.to_vec(),
    ];
    let own: Vec<Vec<u8>> = own.into_iter().filter(|w| !w.is_empty()).collect();
    own.join(&b' ')
}

/// A file's line of `ls -l` in the C locale; `None` for a file that is not there, and where files have no owners.
#[cfg(unix)]
pub(crate) fn listed(p: &mut Process, name: &[u8]) -> Option<Vec<u8>> {
    use std::os::unix::fs::MetadataExt;

    /// Half of a year's seconds: an older date is given with its year.
    const RECENT: i64 = 31_556_952 / 2;
    let m = std::fs::symlink_metadata(path_of(name)).ok()?;
    let kind = match m.mode() & 0o170_000 {
        0o040_000 => 'd',
        0o120_000 => 'l',
        _ => '-',
    };
    let mode: String = (0..9)
        .rev()
        .map(|k| {
            let letter = ['x', 'w', 'r'][k % 3];
            if m.mode() >> k & 1 == 1 { letter } else { '-' }
        })
        .collect();
    let owner = named("/etc/passwd", m.uid());
    let group = named("/etc/group", m.gid());
    let (at, now) = (m.mtime(), p.now());
    let day = p.local_c_string(at)?;
    let time = p.localtime(at)?;
    let clock = if at <= now && at > now - RECENT {
        format!("{:02}:{:02}", time.hour, time.min)
    } else {
        format!(" {}", i64::from(time.year) + 1900)
    };
    // (`Fri Dec 25 ...`: the month and the day)
    let day = String::from_utf8_lossy(day.get(4..10)?).into_owned();
    let (links, size) = (m.nlink(), m.size());
    let first = format!("{kind}{mode} {links} {owner} {group} {size} {day} {clock} ");
    Some([first.as_bytes(), name].concat())
}

#[cfg(not(unix))]
pub(crate) fn listed(_: &mut Process, _: &[u8]) -> Option<Vec<u8>> {
    None
}

/// The name of a user or a group by its number, the number itself without one.
#[cfg(unix)]
fn named(table: &str, id: u32) -> String {
    let text = std::fs::read(table).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let found = text.lines().find_map(|line| {
        let mut parts = line.split(':');
        let name = parts.next()?;
        (parts.nth(1)?.parse() == Ok(id)).then(|| name.to_owned())
    });
    found.unwrap_or_else(|| id.to_string())
}

/// The shell's folder, and those it will come back to.
pub(crate) struct Folders {
    /// The folder the script is in last.
    stack: Vec<Vec<u8>>,
    home: Option<Vec<u8>>,
}

impl Folders {
    pub fn new(p: &Process) -> Folders {
        let here = system::working_directory().unwrap_or_default();
        let same = |name: &[u8]| {
            let real = |n: &[u8]| std::fs::canonicalize(path_of(n)).ok();
            whole(name) && real(name).is_some_and(|r| Some(r) == real(&here))
        };
        let given = p.env.get("PWD").filter(|name| same(name));
        let first = given.map_or_else(|| here.clone(), <[u8]>::to_vec);
        Folders {
            stack: vec![first],
            home: p.env.non_empty("HOME").map(<[u8]>::to_vec),
        }
    }

    /// Whether the script has left the folder it started in.
    pub fn moved(&self) -> bool {
        self.stack.len() > 1
    }

    /// A name of a file as the script finds it from where it is.
    pub fn here_named(&self, name: &[u8]) -> Vec<u8> {
        if whole(name) || !self.moved() {
            return name.to_vec();
        }
        [&self.stack[self.stack.len() - 1][..], b"/", name].concat()
    }

    /// `pushd`: what it prints, or its words for a folder that cannot be entered.
    pub fn enter(&mut self, name: &[u8]) -> Result<Vec<u8>, Vec<u8>> {
        let here = &self.stack[self.stack.len() - 1];
        let to = if whole(name) {
            name.to_vec()
        } else {
            [here, &b"/"[..], name].concat()
        };
        let to = plain(&to);
        match std::fs::metadata(path_of(&to)) {
            Ok(m) if m.is_dir() => {
                self.stack.push(to);
                Ok(self.told())
            }
            Ok(_) => Err([name, b": Not a directory.\n"].concat()),
            Err(e) => Err([name, b": ", why(&e).as_bytes(), b".\n"].concat()),
        }
    }

    /// `popd`: what it prints.
    pub fn leave(&mut self) -> Vec<u8> {
        self.stack.pop();
        self.told()
    }

    /// The folders, the present one first, each with a blank after it; the home folder is `~`.
    fn told(&self) -> Vec<u8> {
        let mut text = Vec::new();
        for folder in self.stack.iter().rev() {
            let inside = self.home.as_deref().and_then(|home| {
                let rest = folder.strip_prefix(home)?;
                (rest.is_empty() || is_separator(rest[0])).then_some(rest)
            });
            match inside {
                Some(rest) => text.extend([b"~", rest].concat()),
                None => text.extend_from_slice(folder),
            }
            text.push(b' ');
        }
        text.push(b'\n');
        text
    }
}

/// Whether a name says its whole way from the top.
pub(crate) fn whole(name: &[u8]) -> bool {
    name.first() == Some(&b'/') || as_path(name).is_absolute()
}

/// A whole name without `.`, `..` and doubled separators, taken off as text.
fn plain(name: &[u8]) -> Vec<u8> {
    let mut parts: Vec<&[u8]> = Vec::new();
    for part in name.split(|&c| is_separator(c)) {
        match part {
            b"" | b"." => {}
            b".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let first = if is_separator(name[0]) {
        &b"/"[..]
    } else {
        b""
    };
    [first, &parts.join(&b'/')].concat()
}

/// `dirname`: a name without its last part, `.` for one that names no folder.
pub(crate) fn folder_of(name: &[u8]) -> &[u8] {
    let trimmed = |n: usize| {
        name[..n]
            .iter()
            .rposition(|&c| !is_separator(c))
            .map_or(0, |k| k + 1)
    };
    let end = trimmed(name.len());
    if end == 0 {
        // (separators alone: the top)
        return &name[..name.len().min(1)];
    }
    match last_separator(&name[..end]) {
        None => b".",
        Some(k) => match trimmed(k) {
            0 => &name[..1],
            n => &name[..n],
        },
    }
}

/// The real name of a folder, every link followed; as it was given when it is not there.
pub(crate) fn real(folder: &[u8]) -> Vec<u8> {
    let Ok(real) = std::fs::canonicalize(path_of(folder)) else {
        return folder.to_vec();
    };
    let real = os_bytes(real.as_os_str());
    // (Windows gives a name that begins with `\\?\`)
    let drive = |r: &&[u8]| r.get(1) == Some(&b':');
    let short = real.strip_prefix(br"\\?\").filter(drive);
    slashes(short.map_or_else(|| real.clone(), <[u8]>::to_vec))
}

/// A name that the system gave, its folders parted as in a script's other names (Windows parts them by `\`).
pub(crate) fn slashes(mut name: Vec<u8>) -> Vec<u8> {
    if cfg!(windows) {
        for c in name.iter_mut().filter(|c| **c == b'\\') {
            *c = b'/';
        }
    }
    name
}

/// `getfullpath` of a name: the real name of its folder (every link followed), then its own last part.
pub(crate) fn physical(name: &[u8]) -> Vec<u8> {
    let end = name
        .iter()
        .rposition(|&c| !is_separator(c))
        .map_or(0, |k| k + 1);
    let (name, at) = (&name[..end], last_separator(&name[..end]));
    let (folder, last) = at.map_or((&b"."[..], name), |k| (&name[..k.max(1)], &name[k + 1..]));
    if path_of(folder).exists() {
        [&real(folder)[..], b"/", last].concat()
    } else {
        name.to_vec()
    }
}

/// `UpdateNeeded`: whether a file must be made (again): it, or one of those it is made from, is not there, or one of those is newer.
pub(crate) fn outdated(target: &[u8], sources: &[Vec<u8>]) -> bool {
    let age = |name: &[u8]| -> Option<SystemTime> {
        std::fs::metadata(path_of(name))
            .and_then(|m| m.modified())
            .ok()
    };
    let Some(made) = age(target) else {
        return true;
    };
    sources
        .iter()
        .any(|s| age(s).is_none_or(|changed| changed > made))
}

/// Seconds in parts of `per` (60: minutes, 3600: hours) with two decimals, as the scripts make them: the calculator's twenty decimals,
/// rounded by C's `printf` as a long double. Only where the third decimal is a last 5 does the long double decide.
pub(crate) fn parts_of(seconds: i64, per: i64) -> String {
    let (seconds, per) = (seconds.max(0) as u128, per as u128);
    let thousandths = seconds * 1000 / per;
    let mut hundredths = thousandths / 10;
    let last = thousandths % 10;
    let exact = seconds * 1000 % per == 0;
    if last > 5 || (last == 5 && (!exact || above(thousandths) == Some(true))) {
        hundredths += 1;
    } else if last == 5 && above(thousandths).is_none() {
        hundredths += hundredths % 2;
    }
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// Whether the long double nearest to a number of thousandths lies above it; `None` when it is that number.
fn above(thousandths: u128) -> Option<bool> {
    let mut scaled = thousandths;
    // (64 bits: a long double's)
    while scaled / 1000 < 1 << 63 {
        scaled *= 2;
    }
    let (whole, rest) = (scaled / 1000, scaled % 1000);
    // (a long double halfway between two is the even one)
    let up = rest > 500 || (rest == 500 && whole % 2 == 1);
    (rest > 0).then_some(up)
}

/// `fs_time` around a step: the clock and the processor's time at its start.
pub(crate) struct Clocked {
    program: Vec<u8>,
    arguments: usize,
    first: Vec<u8>,
    begun: Instant,
    used: ResourceUsage,
    loads: bool,
}

impl Clocked {
    /// Starts; `None` where the script's steps run without it: `FS_TIME_ALLOW=0`, and on other systems than Linux.
    pub fn start(p: &mut Process, argv: &[Vec<u8>]) -> Option<Clocked> {
        if p.env.get("FS_TIME_ALLOW") == Some(b"0") || !cfg!(target_os = "linux") {
            return None;
        }
        Some(Clocked {
            program: argv.first().cloned().unwrap_or_default(),
            arguments: argv.len().saturating_sub(1),
            first: stamp(p),
            begun: Instant::now(),
            used: resource_usage(),
            loads: p.env.get("FSTIME_LOAD") != Some(b"0"),
        })
    }

    /// Its lines at the end: how the program ended when it failed, then the time, the memory and the machine's load.
    pub fn stop(self, p: &mut Process, status: i32, signal: Option<i32>) -> Vec<u8> {
        self.stop_after(p, status, signal, None)
    }

    /// [`Clocked::stop`] for a program that took so long, beside another one: the processor's time is what both used since the start.
    pub fn stop_after(
        self,
        p: &mut Process,
        status: i32,
        signal: Option<i32>,
        took: Option<Duration>,
    ) -> Vec<u8> {
        let mut text = match (signal, status) {
            (Some(n), _) => format!("Command terminated by signal {n}\n"),
            (None, 0) => String::new(),
            (None, n) => format!("Command exited with non-zero status {n}\n"),
        }
        .into_bytes();
        let now = resource_usage();
        let elapsed = took.unwrap_or_else(|| self.begun.elapsed()).as_secs_f64();
        let (user, system) = (now.utime - self.used.utime, now.stime - self.used.stime);
        let share = if elapsed > 0.0 {
            ((user + system) * 100.0 / elapsed) as i64
        } else {
            0
        };
        let count = |k: usize| now.counters[k] - self.used.counters[k];
        let who = [
            &self.program[..],
            format!(" N {} ", self.arguments).as_bytes(),
        ]
        .concat();
        text.extend([b"@#@FSTIME  ", &self.first[..], b" ", &who].concat());
        let elapsed = (elapsed * 100.0).floor() / 100.0;
        // (`getrusage`'s counters: the largest memory, page faults, switches, blocks)
        let (memory, minor, major) = (now.counters[0], count(4), count(5));
        let (read, written) = (count(7), count(8));
        let (willing, taken) = (count(12), count(13));
        let used = format!(
            "e {elapsed:.2} S {system:.2} U {user:.2} P {share}% M {memory} F {major} R {minor} W 0 c {taken} w {willing} I {read} O {written} "
        );
        text.extend(used.bytes());
        if self.loads {
            let loads = loads();
            text.extend([b"L ", &loads[..], b"\n@#@FSLOADPOST "].concat());
            text.extend([&stamp(p)[..], b" ", &who, &loads].concat());
        }
        text.push(b'\n');
        text
    }
}

/// `date '+%Y:%m:%d:%H:%M:%S'`.
fn stamp(p: &mut Process) -> Vec<u8> {
    let now = p.now();
    let Some(t) = p.localtime(now) else {
        return Vec::new();
    };
    let (year, month) = (i64::from(t.year) + 1900, t.mon + 1);
    let (day, hour, minute, second) = (t.mday, t.hour, t.min, t.sec);
    format!("{year}:{month:02}:{day:02}:{hour:02}:{minute:02}:{second:02}").into_bytes()
}

/// The machine's load over 1, 5 and 15 minutes.
fn loads() -> Vec<u8> {
    let text = std::fs::read("/proc/loadavg").unwrap_or_default();
    let words = text.split(u8::is_ascii_whitespace).take(3);
    words.collect::<Vec<_>>().join(&b' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echoed_words() {
        let e = |words: &[&str]| {
            let words: Vec<&[u8]> = words.iter().map(|w| w.as_bytes()).collect();
            String::from_utf8(echo(&words)).unwrap()
        };
        assert_eq!(e(&["a", "b"]), "a b\n");
        assert_eq!(e(&["-n", "x"]), "x");
        assert_eq!(e(&["-n"]), "");
        assert_eq!(e(&["x", "-n"]), "x -n\n");
        assert_eq!(e(&[r"a\tb\cd", "e"]), "a\tb");
        assert_eq!(e(&[r"\x\", r"\\n"]), "\\x\\ \\n\n");
        assert_eq!(e(&[r"\0101\08\1"]), "A\u{0}8\\1\n");
    }

    #[test]
    fn numbers_of_the_shell() {
        assert_eq!(number(b"00"), Ok(0));
        assert_eq!(number(b"-12"), Ok(-12));
        assert_eq!(number(b"0x"), Err("if: Badly formed number."));
        assert_eq!(number(b"x"), Err("if: Expression Syntax."));
        assert_eq!(number(b"-"), Ok(0));
        assert_eq!(number(b"-08"), Ok(-8));
        assert_eq!(number(b"-er"), Err("if: Missing file name."));
        assert_eq!(number(b"-x1"), Err("if: Malformed file inquiry."));
        assert_eq!(number(b"-a"), Err("if: Badly formed number."));
        assert_eq!(number(b"+1"), Err("if: Expression Syntax."));
    }

    #[test]
    fn hours_and_minutes() {
        let hours = [
            (0, "0.00"),
            (17, "0.00"),
            (18, "0.00"),
            (19, "0.01"),
            (90, "0.03"),
            (450, "0.12"),
            (1350, "0.38"),
            (36_000, "10.00"),
        ];
        for (s, text) in hours {
            assert_eq!(parts_of(s, 3600), text, "{s} s");
        }
        assert_eq!(parts_of(1, 60), "0.02");
        assert_eq!(parts_of(1167, 60), "19.45");
    }

    #[test]
    fn folders_of_names() {
        for (name, folder) in [
            ("a", "."),
            ("a/", "."),
            ("a/b", "a"),
            ("a//b//", "a"),
            ("/a", "/"),
            ("//", "/"),
            ("", ""),
        ] {
            assert_eq!(folder_of(name.as_bytes()), folder.as_bytes(), "{name}");
        }
    }

    #[test]
    fn names_as_text() {
        assert_eq!(plain(b"/a/./b//../c/"), b"/a/c");
        assert_eq!(plain(b"/.."), b"/");
    }
}
