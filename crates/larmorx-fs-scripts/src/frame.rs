// SPDX-License-Identifier: Apache-2.0
//! A script's log, its first and its last lines, and its steps: the frame that several scripts share
//! (`specs/rca-surfreg.md` §4, §5, §7; `specs/label-cortex.md` §2).

use std::fs::{File, OpenOptions};
use std::io::Write;

use larmorx_core::defects::{FS_1274, FS_1277, FS_1278, FS_2023};
use larmorx_fs_core::files::{file_exists, is_separator, path_of};
use larmorx_fs_core::{Environment, Process, Stop, system};

use crate::shell::{Clocked, Folders, date, echo, listed, parts_of, uname, why};
use crate::steps::{Ended, launch};

/// What the scripts give as their version: the mark that the version system would have replaced.
pub(crate) const VERSION: &[u8] = b"$Id$";
/// The build that larmorx follows, for a log where FreeSurfer's folder does not say it.
const BUILD: &[u8] = b"freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45\n";

/// Several parts as one word.
pub(crate) fn word(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// A line of these words as the script prints it.
fn printed(p: &mut Process, words: &[&[u8]]) -> Vec<u8> {
    let as_written = [&words.join(&b' ')[..], b"\n"].concat();
    // (on Windows, where FreeSurfer has no shell, a backslash parts folders)
    if cfg!(windows) {
        return as_written;
    }
    let shell = echo(words);
    if shell == as_written {
        return shell;
    }
    let reproduce = p.mode().reproduce();
    let told = ["the lines as written", "the lines as the shell prints them"];
    p.note(&FS_1278, told[usize::from(reproduce)]);
    if reproduce { shell } else { as_written }
}

/// A line on standard output.
pub(crate) fn line(p: &mut Process, words: &[&[u8]]) {
    let text = printed(p, words);
    p.put_out(&text);
}

/// A line on standard output and exit status 1.
pub(crate) fn refuse(p: &mut Process, parts: &[&[u8]]) -> Stop {
    line(p, &[&word(parts)]);
    Stop::Exit(1)
}

/// The shell's end at a variable that is not set.
pub(crate) fn undefined(p: &mut Process, name: &str) -> Stop {
    p.put_err(format!("{name}: Undefined variable.\n").as_bytes());
    Stop::Exit(1)
}

/// FreeSurfer's folder, which every script asks for at its start (some for a file of it too, `sources`); larmorx where it reads one of its
/// files (FS-2023).
pub(crate) fn installed(p: &mut Process, sources: bool) -> Result<Option<Vec<u8>>, Stop> {
    let home = p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec);
    if p.mode().fix() {
        return Ok(home);
    }
    let Some(folder) = &home else {
        p.note(&FS_2023, "FreeSurfer's end");
        return Err(undefined(p, "FREESURFER_HOME"));
    };
    let file = word(&[folder, b"/sources.csh"]);
    if sources && !there(&file) {
        p.note(&FS_2023, "FreeSurfer's end");
        p.put_err(&[&file[..], b": No such file or directory.\n"].concat());
        return Err(Stop::Exit(1));
    }
    Ok(home)
}

/// The words of a command line.
pub(crate) fn words(texts: &[&str]) -> Vec<Vec<u8>> {
    texts.iter().map(|t| t.as_bytes().to_vec()).collect()
}

/// An option's value: the next argument.
pub(crate) fn value(
    p: &mut Process,
    flag: &[u8],
    rest: &mut std::slice::Iter<Vec<u8>>,
) -> Result<Vec<u8>, Stop> {
    match rest.next() {
        Some(v) => Ok(v.clone()),
        None => Err(refuse(
            p,
            &[b"ERROR: flag ", flag, b" requires one argument"],
        )),
    }
}

/// The end at an option that the script does not know: it, and all the arguments.
pub(crate) fn unrecognized(p: &mut Process, flag: &[u8], args: &[Vec<u8>]) -> Stop {
    line(p, &[&word(&[b"ERROR: Flag ", flag, b" unrecognized."])]);
    let words: Vec<&[u8]> = args.iter().map(Vec::as_slice).collect();
    line(p, &words);
    Stop::Exit(1)
}

/// `--debug`: the shell would show each command it runs.
pub(crate) fn untraced(p: &mut Process, script: &str) {
    let text =
        format!("larmorx: {script} --debug: the shell's trace of its commands is not given\n");
    p.put_err(text.as_bytes());
}

/// `mkdir -p`: its words for a folder that cannot be made (the scripts do not look at them).
pub(crate) fn make_folder(p: &mut Process, name: &[u8]) {
    let mut at = Vec::new();
    for part in name.split_inclusive(|&c| is_separator(c)) {
        at.extend_from_slice(part);
        let shown = match at.split_last() {
            Some((&c, before)) if is_separator(c) && !before.is_empty() => before,
            _ => &at[..],
        };
        let path = path_of(shown);
        if path.is_dir() {
            continue;
        }
        if let Err(e) = std::fs::create_dir(&path) {
            let text = [&b"mkdir: cannot create directory '"[..], shown, b"': "].concat();
            p.put_err(&[&text[..], why(&e).as_bytes(), b"\n"].concat());
            return;
        }
    }
}

/// A name for a temporary folder that nobody uses: FreeSurfer's runs are processes of their own, larmorx's may share one.
pub(crate) fn unused(name: Vec<u8>) -> Vec<u8> {
    let free = |n: &Vec<u8>| !path_of(n).exists();
    let more = (2..).map(|k| [&name[..], format!(".{k}").as_bytes()].concat());
    let found = std::iter::once(name.clone()).chain(more).find(free);
    found.unwrap_or(name)
}

/// What a script is asked for instead of its work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Help,
    Version,
}

/// Whether the arguments ask for the help or the version (FS-1274). `first`: which of them the script looks for first.
pub(crate) fn asked(p: &mut Process, args: &[Vec<u8>], first: Asked) -> Option<Asked> {
    let then = match first {
        Asked::Help => Asked::Version,
        Asked::Version => Asked::Help,
    };
    let looked = [first, then];
    let text = |what| match what {
        Asked::Help => "-help",
        Asked::Version => "-version",
    };
    let alone = |what| {
        let word = text(what).as_bytes();
        args.iter()
            .any(|a| a == word || a.strip_prefix(b"-") == Some(word))
    };
    let inside = |what| {
        let word = text(what).as_bytes();
        args.iter()
            .any(|a| a.windows(word.len()).any(|w| w == word))
    };
    let meant = looked.into_iter().find(|&w| alone(w));
    let theirs = looked.into_iter().find(|&w| inside(w));
    if meant == theirs {
        return meant;
    }
    let found = text(theirs.unwrap_or(first));
    let told = if p.mode().reproduce() {
        format!("the end at a word that holds {found}")
    } else {
        format!("a word that holds {found} is a word")
    };
    p.note(&FS_1274, told);
    if p.mode().reproduce() { theirs } else { meant }
}

/// Notes FS-1277 where the shell would read an argument again as something else.
pub(crate) fn as_given(p: &mut Process, args: &[Vec<u8>]) {
    let special = |a: &Vec<u8>| {
        a.is_empty() || matches!(a[0], b'~' | b'=') || a.iter().any(|c| b" \t\n*?[]{}".contains(c))
    };
    if args.iter().any(special) {
        p.note(&FS_1277, "every name as given");
    }
}

/// The environment of the programs that a script runs.
pub(crate) fn programs(p: &Process) -> Environment {
    let mut env = p.env.clone();
    // (the script's shell sets both)
    for (name, value) in [
        ("USER", system::effective_user()),
        ("HOST", system::host_name()),
    ] {
        if let Some(value) = value.filter(|_| !env.is_set(name)) {
            env.set(name.as_bytes(), &value);
        }
    }
    env
}

/// The end at a program that has no clean room yet.
pub(crate) fn lacking(p: &mut Process, argv: &[Vec<u8>]) -> Stop {
    let name = argv.first().cloned().unwrap_or_default();
    let text = [
        b"larmorx does not have a clean room of ",
        &name[..],
        b" yet\n",
    ];
    p.put_err(&text.concat());
    Stop::Exit(1)
}

/// Where a script's log goes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum LogName {
    /// The script's own place.
    #[default]
    Own,
    Given(Vec<u8>),
    /// Nowhere.
    No,
}

/// A running script: its streams, its log, the folder it is in.
pub(crate) struct Frame<'a> {
    pub p: &'a mut Process,
    /// The script's name, and as its last lines have it (`Rca-Surfreg`).
    name: &'static str,
    title: &'static str,
    /// The log's name; none: nothing is logged.
    log_name: Option<Vec<u8>>,
    log: Option<File>,
    /// The log's name is read again from every folder the script goes to (its name says no folder, and FreeSurfer is reproduced).
    follows: bool,
    pub folders: Folders,
    begun: i64,
    begun_text: Vec<u8>,
}

impl<'a> Frame<'a> {
    /// The start of a script.
    pub fn new(p: &'a mut Process, name: &'static str, title: &'static str) -> Frame<'a> {
        let begun = p.now();
        let begun_text = date(p, begun);
        let folders = Folders::new(p);
        Frame {
            p,
            name,
            title,
            log_name: None,
            log: None,
            follows: false,
            folders,
            begun,
            begun_text,
        }
    }

    /// The log's own name: the script's, and the minute it started in.
    pub fn log_stamp(&mut self) -> Vec<u8> {
        let Some(t) = self.p.localtime(self.begun) else {
            return self.name.as_bytes().to_vec();
        };
        let (year, month) = (i64::from(t.year) + 1900, t.mon + 1);
        let (day, hour, minute) = (t.mday, t.hour, t.min);
        format!("Y{year:04}.M{month:02}.D{day:02}.H{hour:02}.M{minute:02}.log").into_bytes()
    }

    /// Begins the log anew with its first line; a log that cannot be made ends the script.
    pub fn log_to(&mut self, name: Vec<u8>) -> Result<(), Stop> {
        let path = path_of(&name);
        if std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
            let text = [b"rm: cannot remove '", &name[..], b"': Is a directory\n"].concat();
            self.p.put_err(&text);
        } else {
            let _ = std::fs::remove_file(&path);
        }
        match OpenOptions::new().create(true).append(true).open(&path) {
            Ok(file) => self.log = Some(file),
            Err(e) => {
                let text = [&name[..], b": ", why(&e).as_bytes(), b".\n"].concat();
                self.p.put_err(&text);
                return Err(Stop::Exit(1));
            }
        }
        self.follows = self.p.mode().reproduce() && !crate::shell::whole(&name);
        self.log_name = Some(name);
        self.logged(&[b"Log file for ", self.name.as_bytes()]);
        Ok(())
    }

    /// A line in the log alone.
    pub fn logged(&mut self, parts: &[&[u8]]) {
        let text = printed(self.p, &[&word(parts)]);
        self.log_text(&text);
    }

    fn log_text(&mut self, text: &[u8]) {
        if let Some(file) = &mut self.log {
            let _ = file.write_all(text);
        }
    }

    /// Text on standard output and in the log (`tee`): whether both could be written.
    pub fn tee(&mut self, text: &[u8]) -> bool {
        self.p.put_out(text);
        if !(self.follows && self.folders.moved()) {
            self.log_text(text);
            return true;
        }
        let name = self.log_name.clone().unwrap_or_default();
        let there = path_of(&self.folders.here_named(&name));
        let file = OpenOptions::new().create(true).append(true).open(there);
        match file.and_then(|mut f| f.write_all(text)) {
            Ok(()) => true,
            Err(e) => {
                let text = [b"tee: ", &name[..], b": ", why(&e).as_bytes(), b"\n"].concat();
                self.p.put_err(&text);
                false
            }
        }
    }

    /// A line of one word made of these parts, printed and logged.
    pub fn tell(&mut self, parts: &[&[u8]]) {
        self.tell_words(&[&word(parts)]);
    }

    pub fn tell_words(&mut self, words: &[&[u8]]) {
        let text = printed(self.p, words);
        self.tee(&text);
    }

    /// The log's first lines (§4): when, where, what was asked for, the build, the system, the process.
    pub fn head(&mut self, home: Option<&[u8]>, subjects: &[u8], args: &[Vec<u8>]) {
        let begun = self.begun_text.clone();
        self.tell(&[&begun]);
        self.tell(&[]);
        self.tell(&[b"setenv SUBJECTS_DIR ", subjects]);
        let here = system::working_directory().unwrap_or_default();
        self.tell(&[b"cd ", &here]);
        let name = self.name.as_bytes();
        let own = home.map_or_else(|| name.to_vec(), |h| word(&[h, b"/bin/", name]));
        let mut words: Vec<&[u8]> = vec![&own];
        words.extend(args.iter().map(Vec::as_slice));
        self.tell_words(&words);
        // (the script's own file, where FreeSurfer is installed)
        if let Some(text) = listed(self.p, &own) {
            self.tee(&[&text[..], b"\n"].concat());
        }
        self.tell(&[]);
        self.build(home);
        self.tell(&[VERSION]);
        self.tee(&[&uname()[..], b"\n"].concat());
        self.tell(&[format!("pid {}", std::process::id()).as_bytes()]);
        for (variable, title) in [("PBS_JOBID", "pbsjob"), ("SLURM_JOB_ID", "SLURM_JOB_ID")] {
            if let Some(id) = self.p.env.get(variable).map(<[u8]>::to_vec) {
                self.logged(&[title.as_bytes(), b" ", &id]);
            }
        }
    }

    /// `build-stamp.txt`'s text.
    fn build(&mut self, home: Option<&[u8]>) {
        let name = home.map(|h| word(&[h, b"/build-stamp.txt"]));
        let text = name.as_deref().map(|n| std::fs::read(path_of(n)));
        match (text, name) {
            (Some(Ok(text)), _) => {
                self.tee(&text);
            }
            (Some(Err(e)), Some(name)) if self.p.mode().reproduce() => {
                let text = [b"cat: ", &name[..], b": ", why(&e).as_bytes(), b"\n"].concat();
                self.p.put_err(&text);
            }
            _ => {
                self.tee(BUILD);
            }
        }
    }

    /// The log's last lines (§7).
    pub fn tail(&mut self) {
        let now = self.p.now();
        let (begun, ended) = (self.begun_text.clone(), date(self.p, now));
        self.tell(&[b" "]);
        self.tell(&[b"Started at ", &begun, b" "]);
        self.tell(&[b"Ended   at ", &ended]);
        let seconds = now - self.begun;
        let title = self.title;
        let (minutes, hours) = (parts_of(seconds, 60), parts_of(seconds, 3600));
        for (unit, value) in [
            ("Sec", seconds.to_string()),
            ("Min", minutes),
            ("Hours", hours),
        ] {
            self.tell(&[format!("{title}-Run-Time-{unit} {value}").as_bytes()]);
        }
        self.tell(&[b" "]);
        self.tell(&[self.name.as_bytes(), b" Done"]);
    }

    /// A command's words between two empty lines.
    pub fn show(&mut self, argv: &[Vec<u8>]) {
        let words: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
        let line = word(&[b" ", &words.join(&b' '), b" "]);
        let mut text = vec![b'\n'];
        text.extend(printed(self.p, &[&line]));
        text.push(b'\n');
        self.tee(&text);
    }

    /// The log is taken away again.
    pub fn unlogged(&mut self) {
        self.log = None;
        if let Some(name) = self.log_name.take() {
            let _ = std::fs::remove_file(path_of(&name));
        }
    }

    /// The environment of the programs that the script runs.
    pub fn programs(&self) -> Environment {
        programs(self.p)
    }

    /// A step under `fs_time`, whose lines come after the program's.
    pub fn timed(&mut self, argv: &[Vec<u8>], env: &Environment) -> Result<(), Stop> {
        let clock = Clocked::start(self.p, argv);
        self.step(argv, env, clock)
    }

    /// A step: a program run with both its streams printed and logged. A step that fails ends the script.
    pub fn run(&mut self, argv: &[Vec<u8>], env: &Environment) -> Result<(), Stop> {
        self.step(argv, env, None)
    }

    fn step(
        &mut self,
        argv: &[Vec<u8>],
        env: &Environment,
        clock: Option<Clocked>,
    ) -> Result<(), Stop> {
        self.p.flush();
        let mode = self.p.mode();
        let ended = launch(argv, env, mode, |_, text| {
            self.tee(text);
            self.p.flush();
        });
        let Some(ended) = ended else {
            return Err(lacking(self.p, argv));
        };
        let signal = ended.signal();
        let Ended { status, notices } = ended;
        for n in notices {
            self.p.note(n.defect, n.detail);
        }
        if let Some(clock) = clock {
            let text = clock.stop(self.p, status, signal);
            self.tee(&text);
        }
        if status == 0 {
            Ok(())
        } else {
            Err(self.failed())
        }
    }

    /// The end at a step that failed.
    pub fn failed(&mut self) -> Stop {
        refuse(self.p, &[b"ERROR:"])
    }
}

/// Whether a name is there, whatever it is.
pub(crate) fn there(name: &[u8]) -> bool {
    file_exists(name) || std::fs::metadata(path_of(name)).is_ok()
}
