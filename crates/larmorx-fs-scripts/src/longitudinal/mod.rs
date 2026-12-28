// SPDX-License-Identifier: Apache-2.0
//! The scripts that begin the longitudinal stream (`specs/freesurfer-small-scripts.md` §2 to §4): `rca-base-init` makes a base, the average head of
//! one person's time points; `rca-long-tp-init` begins a time point anew from its base, and `longmc` puts the time point's images into the
//! base's space for it.
//!
//! What they share is here: the texts that a line goes to beside standard output ([`Pen`]), names read from the folder the script is in, files
//! copied as `cp` does.

mod base;
mod longmc;
mod point;

use std::fs::{File, OpenOptions};
use std::io::Write;

use larmorx_core::defects::{FS_1279, FS_1280, FS_1837};
use larmorx_fs_core::files::{is_separator, last_separator, path_of};
use larmorx_fs_core::{Environment, Process, Stop, system};

use crate::frame::{Frame, Head, lacking, make_folder, printed, shown, undefined, value};
use crate::shell::{Clocked, date, number, real, whole, why};
use crate::steps::{Name, launch_called};

pub(crate) use base::program as rca_base_init;
pub(crate) use longmc::program as longmc;
pub(crate) use point::program as rca_long_tp_init;

/// `basename`: a name's last part.
fn last_part(p: &mut Process, name: &[u8]) -> Vec<u8> {
    let wrong = match name {
        [] => Some("missing operand".to_owned()),
        // (the program takes these for options)
        b"-s" => Some("option requires an argument -- 's'".to_owned()),
        [b'-', letter, ..] => Some(format!("invalid option -- '{}'", char::from(*letter))),
        _ => None,
    };
    if let Some(what) = wrong {
        let text = format!("basename: {what}\nTry 'basename --help' for more information.\n");
        p.put_err(text.as_bytes());
        return Vec::new();
    }
    let end = name.iter().rposition(|&c| !is_separator(c));
    let Some(end) = end else {
        return name[..name.len().min(1)].to_vec();
    };
    let name = &name[..=end];
    last_separator(name)
        .map_or(name, |k| &name[k + 1..])
        .to_vec()
}

/// `-sd <folder>`: the subjects' folder. FreeSurfer's scripts end there with the shell's error and status 0 (FS-1837).
fn subjects_folder(
    p: &mut Process,
    flag: &[u8],
    rest: &mut std::slice::Iter<Vec<u8>>,
) -> Result<(), Stop> {
    let folder = value(p, flag, rest)?;
    let reproduce = p.mode().reproduce();
    let told = ["-sd sets the subjects' folder", "FreeSurfer's end at -sd"];
    p.note(&FS_1837, told[usize::from(reproduce)]);
    if reproduce {
        p.put_err(b"setenv: Too many arguments.\n");
        return Err(Stop::Exit(0));
    }
    p.env.set(b"SUBJECTS_DIR", &folder);
    Ok(())
}

/// Whether a variable's value is another number than 0, as the shell's `if` finds; its words end the script where the value is none.
fn switched(p: &mut Process, value: &[u8]) -> Result<bool, Stop> {
    if value.is_empty() {
        return Ok(false);
    }
    number(value).map(|n| n != 0).map_err(|text| {
        p.put_err(format!("{text}\n").as_bytes());
        Stop::Exit(1)
    })
}

/// The arguments without the empty ones, as the script's first lines say them where FreeSurfer is reproduced.
fn said(p: &Process, args: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let all = p.mode().fix();
    let kept = args.iter().filter(|a| all || !a.is_empty());
    kept.cloned().collect()
}

/// The folders that a new subject has before its first step.
fn new_subject(p: &mut Process, folder: &[u8]) {
    for name in ["touch", "scripts", "mri/transforms", "surf", "tmp"] {
        make_folder(p, &[folder, b"/", name.as_bytes()].concat());
    }
}

/// `cp`: a file's bytes into another, or into a folder; its words where that cannot be. `kept`: with its age and its rights (`-f -p`).
fn copied(from: (&[u8], &[u8]), to: (&[u8], &[u8]), kept: bool) -> Result<(), Vec<u8>> {
    // (each file by its whole name and by the one that the script gives it)
    let ((from, called), (to, target_called)) = (from, to);
    let said = |what: &str, name: &[u8], more: &str, e: &std::io::Error| {
        let (what, more) = (format!("cp: {what} '"), format!("'{more}: {}\n", why(e)));
        [what.as_bytes(), name, more.as_bytes()].concat()
    };
    let (source, mut target) = (path_of(from), path_of(to));
    let found = std::fs::metadata(&source).map_err(|e| said("cannot stat", called, "", &e))?;
    if found.is_dir() {
        let text = b"cp: -r not specified; omitting directory '";
        return Err([text, called, b"'\n"].concat());
    }
    if target.is_dir() {
        let name = source.file_name().unwrap_or_default();
        target.push(name);
        if target.is_dir() {
            let name = larmorx_fs_core::env::os_bytes(name);
            let text = [
                b"cp: cannot overwrite directory '",
                target_called,
                b"/",
                &name,
            ]
            .concat();
            return Err([&text[..], b"' with non-directory\n"].concat());
        }
    }
    let mut read =
        File::open(&source).map_err(|e| said("cannot open", called, " for reading", &e))?;
    let mut write = File::create(&target)
        .map_err(|e| said("cannot create regular file", target_called, "", &e))?;
    std::io::copy(&mut read, &mut write).map_err(|e| said("error copying", called, "", &e))?;
    if kept {
        // (what a file system does not keep is no error of the script's)
        let _ = std::fs::set_permissions(&target, found.permissions());
        if let Ok(age) = found.modified() {
            let _ = write.set_modified(age);
        }
    }
    Ok(())
}

/// The subjects' folder as the environment gives it, and as the script's names begin: FreeSurfer's scripts read a relative one again from every
/// folder that they go to (FS-1280).
fn subjects(p: &mut Process) -> Result<(Vec<u8>, Vec<u8>), Stop> {
    let Some(given) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        return Err(undefined(p, "SUBJECTS_DIR"));
    };
    if whole(&given) {
        return Ok((given.clone(), given));
    }
    let told = [
        "the subjects' folder by its whole name",
        "the name as it is",
    ];
    let reproduce = p.mode().reproduce();
    p.note(&FS_1280, told[usize::from(reproduce)]);
    let used = if reproduce {
        given.clone()
    } else {
        let here = system::working_directory().unwrap_or_default();
        [&here[..], b"/", &given].concat()
    };
    Ok((given, used))
}

/// The texts of recon-all that the script adds to, as the command line names them.
#[derive(Default)]
struct Given {
    log: Option<Vec<u8>>,
    commands: Option<Vec<u8>>,
    status: Option<Vec<u8>>,
}

impl Given {
    /// Takes `-log`, `-cf`, `-sf`, `-nolog` and `-no-log`: whether `flag` was one of them.
    fn take(
        &mut self,
        p: &mut Process,
        flag: &[u8],
        rest: &mut std::slice::Iter<Vec<u8>>,
    ) -> Result<bool, Stop> {
        let into = match flag {
            b"-log" => &mut self.log,
            b"-cf" => &mut self.commands,
            b"-sf" => &mut self.status,
            b"-nolog" | b"-no-log" => {
                self.log = None;
                return Ok(true);
            }
            _ => return Ok(false),
        };
        *into = Some(value(p, flag, rest)?);
        Ok(true)
    }

    /// Notes FS-1279 where one of them is relative.
    fn told(&self, p: &mut Process) {
        let names = [&self.log, &self.commands, &self.status];
        if names.into_iter().flatten().any(|name| !whole(name)) {
            let told = [
                "the log's name from the folder the script starts in",
                "the log's name from every folder the script goes to",
            ];
            p.note(&FS_1279, told[usize::from(p.mode().reproduce())]);
        }
    }
}

/// A text that the script's lines go to beside standard output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum To {
    /// recon-all's status, its log, its list of commands.
    Status,
    Log,
    Commands,
    /// The script's own log.
    Own,
}

/// The texts of a line or of a program that runs, open.
struct Tees {
    files: Vec<File>,
    /// Every one of them could be opened.
    whole: bool,
}

/// A script that writes into recon-all's texts and into its own.
struct Pen<'f, 'p> {
    f: &'f mut Frame<'p>,
    given: Given,
    own: Vec<u8>,
    env: Environment,
}

impl<'f, 'p> Pen<'f, 'p> {
    fn new(f: &'f mut Frame<'p>, mut given: Given, subject: &[u8], subjects: &[u8]) -> Pen<'f, 'p> {
        let own = |name: &str| [subject, b"/scripts/", name.as_bytes()].concat();
        given.commands.get_or_insert_with(|| own("recon-all.cmd"));
        given
            .status
            .get_or_insert_with(|| own("recon-all-status.log"));
        let mut env = f.programs();
        env.set(b"SUBJECTS_DIR", subjects);
        Pen {
            f,
            given,
            own: own("rca-base-init.log"),
            env,
        }
    }

    /// A name that the script gives from the folder it is in.
    fn here(&self, name: &[u8]) -> Vec<u8> {
        self.f.folders.here_named(name)
    }

    /// Opens these texts as a row of `tee`s does: each one's words for a file that it cannot open go to those after it, before what comes from
    /// those in front of it; the last one's go to standard error.
    fn tees(&mut self, to: &[To]) -> Tees {
        let mut files = Vec::new();
        let mut said: Vec<u8> = Vec::new();
        let mut whole = true;
        for (k, text) in to.iter().enumerate() {
            let name = match text {
                To::Status => self.given.status.clone(),
                To::Log => self.given.log.clone(),
                To::Commands => self.given.commands.clone(),
                To::Own => Some(self.own.clone()),
            };
            let Some(name) = name else { continue };
            let place = if self.f.p.mode().reproduce() {
                self.here(&name)
            } else {
                name.clone()
            };
            let mut add = OpenOptions::new();
            match add.create(true).append(true).open(path_of(&place)) {
                Ok(mut file) => {
                    let _ = file.write_all(&said);
                    files.push(file);
                }
                Err(e) => {
                    let text = [b"tee: ", &name[..], b": ", why(&e).as_bytes(), b"\n"].concat();
                    whole = false;
                    if k + 1 == to.len() {
                        self.f.p.put_err(&text);
                    } else {
                        said.splice(0..0, text);
                    }
                }
            }
        }
        self.f.p.put_out(&said);
        Tees { files, whole }
    }

    fn pass(&mut self, tees: &mut Tees, text: &[u8]) {
        self.f.p.put_out(text);
        for file in &mut tees.files {
            let _ = file.write_all(text);
        }
    }

    /// Text on standard output and in these files.
    fn write(&mut self, to: &[To], text: &[u8]) {
        let mut tees = self.tees(to);
        self.pass(&mut tees, text);
    }

    /// A step that is not run: the shell opens its texts all the same, and one that it cannot open ends the script.
    fn unrun(&mut self, to: &[To]) -> Result<(), Stop> {
        let status = i32::from(!self.tees(to).whole);
        self.checked(status)
    }

    /// A line of one word made of these parts.
    fn say(&mut self, to: &[To], parts: &[&[u8]]) {
        let text = printed(self.f.p, &[&parts.concat()]);
        self.write(to, &text);
    }

    /// A command's words between two empty lines.
    fn show(&mut self, to: &[To], argv: &[Vec<u8>]) {
        let text = shown(self.f.p, argv);
        self.write(to, &text);
    }

    /// Goes to a folder.
    fn enter(&mut self, folder: &[u8]) -> Result<(), Stop> {
        self.f.folders.enter(folder).map(|_| ()).map_err(|text| {
            self.f.p.put_err(&text);
            Stop::Exit(1)
        })
    }

    /// `pwd`: the line of the folder that the script is in.
    fn say_folder(&mut self, to: &[To]) {
        let mut folder = real(&self.here(b"."));
        if cfg!(windows) {
            // (folders are parted here as in the script's other names)
            folder
                .iter_mut()
                .filter(|c| **c == b'\\')
                .for_each(|c| *c = b'/');
        }
        self.write(to, &[&folder[..], b"\n"].concat());
    }

    /// Runs a program, both its streams into these texts, under `fs_time` where `timed`: its status, 1 where a text could not be opened.
    fn run(&mut self, to: &[To], argv: &[Vec<u8>], timed: bool) -> Result<i32, Stop> {
        // (relative names of files are the script's: larmorx's programs run in the folder the script starts in)
        let mut names: Vec<Name> = Vec::new();
        let moved = self.f.folders.moved() && argv[0] != b"longmc";
        let mut there = |word: &Vec<u8>| {
            let file = word.contains(&b'/') || word.ends_with(b".lta") || word.ends_with(b".mgz");
            if !moved || !file || whole(word) || word.starts_with(b"-") {
                return word.clone();
            }
            let place = self.f.folders.here_named(word);
            names.push((place.clone(), word.clone()));
            place
        };
        let real: Vec<Vec<u8>> = argv.iter().map(&mut there).collect();
        self.f.p.flush();
        let mut tees = self.tees(to);
        let clock = timed.then(|| Clocked::start(self.f.p, argv)).flatten();
        let (env, mode) = (self.env.clone(), self.f.p.mode());
        let ended = launch_called(&real, &env, mode, &names, |_, text| {
            self.pass(&mut tees, text);
            self.f.p.flush();
        });
        let Some(ended) = ended else {
            return Err(lacking(self.f.p, argv));
        };
        let signal = ended.signal();
        for n in ended.notices {
            self.f.p.note(n.defect, n.detail);
        }
        if let Some(clock) = clock {
            let text = clock.stop(self.f.p, ended.status, signal);
            self.pass(&mut tees, &text);
        }
        Ok(match ended.status {
            0 => i32::from(!tees.whole),
            status => status,
        })
    }

    /// `cp <from> <to>` under `fs_time`.
    fn copy(&mut self, to: &[To], argv: &[Vec<u8>]) -> i32 {
        let [_, options @ .., from, target] = argv else {
            return 1;
        };
        let mut tees = self.tees(to);
        let clock = Clocked::start(self.f.p, argv);
        let (source, place) = (self.here(from), self.here(target));
        let done = copied((&source, from), (&place, target), !options.is_empty());
        if let Err(text) = &done {
            self.pass(&mut tees, text);
        }
        if let Some(clock) = clock {
            let text = clock.stop(self.f.p, i32::from(done.is_err()), None);
            self.pass(&mut tees, &text);
        }
        i32::from(done.is_err() || !tees.whole)
    }

    /// The end at a step that failed.
    fn checked(&mut self, status: i32) -> Result<(), Stop> {
        if status == 0 {
            Ok(())
        } else {
            Err(self.f.failed())
        }
    }

    /// The last lines, which do not go into the script's own log.
    fn end(&mut self, name: &str) {
        let now = self.f.p.now();
        let (began, ended) = (self.f.began().to_vec(), date(self.f.p, now));
        self.say(&[To::Log], &[b" "]);
        self.say(&[To::Log], &[b"Started at ", &began, b" "]);
        self.say(&[To::Log], &[b"Ended   at ", &ended]);
        self.say(&[To::Log], &[name.as_bytes(), b" Done"]);
    }
}

/// The first lines of the scripts' own logs.
fn head<'a>(home: Option<&'a [u8]>, subjects: &'a [u8], version: &'a str) -> Head<'a> {
    Head {
        home,
        subjects: Some(subjects),
        version: Some(version.as_bytes()),
        process: true,
        jobs: &JOB,
        ..Head::default()
    }
}

/// The variable of a cluster's number for the job.
const JOB: [(&str, &str); 1] = [("PBS_JOBID", "pbsjob")];
