// SPDX-License-Identifier: Apache-2.0
//! A run: the subject, the texts it writes, and how a step is told and run (`specs/recon-all.md` §4, §6, §7).

use std::fs::{File, OpenOptions};
use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::engine::{Engine, How, Said};
use crate::options::Options;
use crate::programs::{Call, Ended, Programs, Stream};
use crate::system::{self, Clocked, date, real, why};
use crate::words::{Line, split, text, words};

/// Where a line goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct To(u8);

impl To {
    pub const OUT: To = To(1);
    pub const LOG: To = To(2);
    pub const COMMANDS: To = To(4);
    pub const STATUS: To = To(8);
    /// Standard error.
    pub const ERR: To = To(16);
    /// Standard output and the log.
    pub const BOTH: To = To(3);
    /// These and the list of commands.
    pub const ALL: To = To(7);

    fn has(self, other: To) -> bool {
        self.0 & other.0 != 0
    }

    pub const fn and(self, other: To) -> To {
        To(self.0 | other.0)
    }
}

/// The texts of a run, open.
#[derive(Default)]
pub(crate) struct Texts {
    pub log_name: Vec<u8>,
    pub status_name: Vec<u8>,
    pub commands_name: Vec<u8>,
    pub log: Option<File>,
    pub status: Option<File>,
    pub commands: Option<File>,
    /// The log's text goes to standard output (`-onlyversions`).
    pub told: bool,
}

/// The rule above most steps' names.
pub(crate) const LONG: usize = 44;
/// How a line begins that tells a defect.
pub(crate) const NOTICE: &[u8] = b"larmorx: upstream defect ";

/// Commands that run one after the other beside other such lists (`-parallel`).
type Job = Vec<Line>;

/// What the hemispheres of a step do side by side.
#[derive(Default)]
pub(crate) struct Together(Vec<Job>);

/// A run of recon-all.
pub(crate) struct Stage<'a> {
    pub p: &'a mut Process,
    pub programs: &'a dyn Programs,
    pub o: Options,
    pub subject: Vec<u8>,
    /// The subjects' folder, the subject's, FreeSurfer's.
    pub subjects: Vec<u8>,
    pub own: Vec<u8>,
    pub home: Vec<u8>,
    pub texts: Texts,
    /// The environment of the programs.
    pub env: Environment,
    /// The folder that the script is in.
    pub folder: Vec<u8>,
    /// The files of expert options, in the order in which they are asked.
    pub experts: Vec<Vec<u8>>,
    pub threads: Vec<u8>,
    /// The command that ran last, for the record of an error.
    pub last: Vec<u8>,
    pub begun: i64,
    /// The notices of the programs' defects, each once, and what the small scripts said on standard error.
    pub running: Vec<Vec<u8>>,
    /// The texts of `recon-config.yaml` and `unknown-args.txt`.
    pub parameters: [Option<Vec<u8>>; 2],
    pub later: std::cell::RefCell<Vec<u8>>,
    /// The file of `-restart`, and whether the run goes on from it.
    pub restart: Option<Vec<u8>>,
    pub restarted: bool,
    /// What runs side by side.
    pub engine: Engine,
    /// The options of a person's own that programs got.
    pub theirs: std::cell::RefCell<Vec<Line>>,
}

impl Stage<'_> {
    // ------------------------------------------------------------------ names

    /// A file of the subject's by its whole name.
    pub fn at(&self, name: &str) -> Vec<u8> {
        text![self.own, b"/", name]
    }

    /// A name as the folder has it that the script is in.
    pub fn here(&self, name: &[u8]) -> Vec<u8> {
        if system::whole(name) {
            name.to_vec()
        } else {
            text![self.folder, b"/", name]
        }
    }

    /// Whether there is a file of this name (from the folder that the script is in).
    pub fn there(&self, name: impl AsRef<[u8]>) -> bool {
        let name = self.here(name.as_ref());
        // (a link that is still to be made is there when what it leads to is)
        let name = match self.engine.leads(&crate::files::plain(&name)) {
            Some(to) => to,
            None => name,
        };
        let coming = self.engine.there(&crate::files::plain(&name));
        coming.unwrap_or_else(|| path_of(&name).exists())
    }

    /// Whether a file must be made: it is not there, or older than one of its sources; always with `-force`.
    pub fn needed(&mut self, target: impl AsRef<[u8]>, sources: &[Vec<u8>]) -> bool {
        self.outdated(target, sources) || self.o.force
    }

    /// Whether a file is not there or older than one of its sources, when all that the script has asked for so far is done.
    pub fn outdated(&mut self, target: impl AsRef<[u8]>, sources: &[Vec<u8>]) -> bool {
        let target = self.here(target.as_ref());
        let sources: Vec<Vec<u8>> = sources.iter().map(|s| self.here(s)).collect();
        if !self.engine.open() {
            return system::outdated(&target, &sources);
        }
        let plain: Vec<Vec<u8>> = sources.iter().map(|s| crate::files::plain(s)).collect();
        let made = crate::files::plain(&target);
        for name in plain.iter().chain([&made]) {
            if let Some(id) = self.engine.undecided(name) {
                // (an end by a failure is told at the next command)
                let _ = self.await_end(id);
            }
        }
        let old = !self.there(&target)
            || sources.iter().zip(&plain).any(|(s, name)| {
                let older = self.engine.older(&made, name);
                !self.there(s)
                    || older.unwrap_or_else(|| system::outdated(&target, std::slice::from_ref(s)))
            });
        self.engine.follows(made, plain);
        old
    }

    // ------------------------------------------------------------------ texts

    /// Text as it is.
    pub fn put(&mut self, to: To, text: &[u8]) {
        if self.text_later(to, text) {
            return;
        }
        if to.has(To::ERR) {
            self.p.put_err(text);
        }
        if to.has(To::OUT) || self.texts.told && to.has(To::LOG) {
            self.p.put_out(text);
        }
        if self.mode().reproduce() {
            // (a name that is relative is read again from every folder, FS-1818)
            for (place, name) in [
                (To::LOG, self.texts.log_name.clone()),
                (To::STATUS, self.texts.status_name.clone()),
            ] {
                if to.has(place)
                    && !name.is_empty()
                    && !system::whole(&name)
                    && let Ok(mut file) = appended(&self.here(&name))
                {
                    let _ = file.write_all(text);
                }
            }
        }
        for (place, file) in [
            (To::LOG, &mut self.texts.log),
            (To::COMMANDS, &mut self.texts.commands),
            (To::STATUS, &mut self.texts.status),
        ] {
            if let Some(file) = file.as_mut().filter(|_| to.has(place)) {
                // (a disk that is full: the programs' own files say it)
                let _ = file.write_all(text);
            }
        }
    }

    /// A line.
    pub fn say(&mut self, to: To, line: impl AsRef<[u8]>) {
        self.put(to, &text![line, b"\n"]);
    }

    /// The time, as the texts have it.
    pub fn now(&mut self) -> Vec<u8> {
        let now = self.p.now();
        date(self.p, now)
    }

    /// The beginning of a step: a rule of `dashes` (none: no rule), its name and the time.
    pub fn title(&mut self, dashes: usize, name: &str) {
        self.titled(dashes, name, To::ALL.and(To::STATUS));
    }

    /// The beginning of one of the newer steps, which the status does not have.
    pub fn quiet_title(&mut self, name: &str) {
        self.titled(LONG, name, To::ALL);
    }

    fn titled(&mut self, dashes: usize, name: &str, to: To) {
        // (the time is that at which all before it is done)
        let name = name.to_owned();
        self.later(move |s| s.titled_now(dashes, &name, to));
    }

    fn titled_now(&mut self, dashes: usize, name: &str, to: To) {
        if dashes > 0 {
            self.say(To::ALL, format!("#{}", "-".repeat(dashes)));
        }
        let line = text![b"#@# ", name, b" ", self.now()];
        self.say(to, line);
    }

    /// Goes to a folder of the subject's.
    pub fn enter(&mut self, name: &str) {
        self.folder = if name.is_empty() {
            self.own.clone()
        } else {
            self.at(name)
        };
    }

    /// Goes there and tells it.
    pub fn go(&mut self, name: &str) {
        self.enter(name);
        let told = real(&self.folder);
        self.say(To::BOTH, told);
    }

    // ------------------------------------------------------------------ commands

    /// A command between empty lines, as the older steps tell it.
    pub fn show(&mut self, line: &Line) {
        self.put(To::ALL, &text![b"\n ", line.join(&b' '), b" \n\n"]);
        self.last = line.join(&b' ');
    }

    /// A command on a line of its own, as the newer steps tell it.
    pub fn tell(&mut self, line: &Line) {
        self.say(To::ALL, line.join(&b' '));
        self.last = line.join(&b' ');
    }

    /// The options that the files of expert options give a program.
    pub fn x(&self, program: &str) -> Line {
        if self.experts.is_empty() {
            return Vec::new();
        }
        let argv = [vec![program.as_bytes().to_vec()], self.experts.clone()].concat();
        let (words, said, _) = crate::script(&self.env, self.p.mode(), "fsr-getxopts", &argv);
        self.later.borrow_mut().extend(said);
        let words = split(&words);
        // (the script's `echo` takes a lone -n for its own option, FS-1835)
        if self.p.mode().reproduce() && words == [b"-n".to_vec()] {
            return Vec::new();
        }
        if !words.is_empty() {
            self.theirs.borrow_mut().push(words.clone());
        }
        words
    }

    /// Whether a command has options of a person's own.
    pub fn has_own(&self, line: &Line) -> bool {
        let theirs = self.theirs.borrow();
        theirs
            .iter()
            .any(|own| line.windows(own.len()).any(|w| w == own.as_slice()))
    }

    /// One of recon-all's small scripts: what it printed and its status.
    pub fn ask(&mut self, script: &str, args: &[Vec<u8>]) -> (Vec<u8>, i32) {
        let env = self.env.clone();
        self.ask_with(&env, script, args)
    }

    pub fn ask_with(
        &mut self,
        env: &Environment,
        script: &str,
        args: &[Vec<u8>],
    ) -> (Vec<u8>, i32) {
        let (out, said, status) = crate::script(env, self.p.mode(), script, args);
        // (its notices are told at the end of the run, as every program's)
        let (notices, said): (Vec<&[u8]>, Vec<&[u8]>) = said
            .split_inclusive(|&c| c == b'\n')
            .partition(|l| l.starts_with(NOTICE));
        self.later.borrow_mut().extend(notices.concat());
        self.put(To::ERR, &said.concat());
        (out, status)
    }

    /// Runs a command where it stands, both its streams told and logged, its time after it.
    pub fn run(&mut self, line: &Line) -> Result<Ended, Stop> {
        if self.engine.open() {
            let how = How {
                told: Some((To::BOTH, To::BOTH)),
                clock: true,
                asked: true,
            };
            return Ok(self.asked_for(line, how)?.0);
        }
        let clock = Clocked::start(self.p, line);
        let ended = self.untimed(line, To::BOTH, To::BOTH)?;
        if let Some(clock) = clock {
            let text = clock.stop(self.p, &ended);
            self.put(To::BOTH, &text);
        }
        Ok(ended)
    }

    /// Runs a command; its standard output and its standard error go there.
    pub fn untimed(&mut self, line: &Line, out: To, err: To) -> Result<Ended, Stop> {
        if self.engine.open() {
            let how = How {
                told: Some((out, err)),
                clock: false,
                asked: true,
            };
            return Ok(self.asked_for(line, how)?.0);
        }
        self.p.flush();
        let (programs, env, folder, mode) = (
            self.programs,
            self.env.clone(),
            self.folder.clone(),
            self.p.mode(),
        );
        let call = Call {
            argv: line,
            folder: &folder,
            env: &env,
            mode,
            threads: None,
        };
        let ended = programs.run(&call, &mut |from, text| {
            match from {
                Stream::Out => self.put(out, text),
                Stream::Err if err == To::OUT => self.p.put_err(text),
                Stream::Err => self.put(err, text),
            }
            self.p.flush();
        });
        self.ended(line, ended)
    }

    /// Runs a command without its clock, tells what it says and gives it back, with its status.
    pub fn listen(&mut self, line: &Line) -> Result<(Vec<u8>, i32), Stop> {
        let (said, status) = self.heard(line)?;
        self.put(To::BOTH, &said);
        Ok((said, status))
    }

    /// Runs a command without its clock and gives back what it says, untold, with its status.
    pub fn heard(&mut self, line: &Line) -> Result<(Vec<u8>, i32), Stop> {
        let (said, ended) = self.overheard(line)?;
        Ok((said, ended.status))
    }

    /// A command that the script waits for: how it ended and what it said where that is not told.
    fn asked_for(&mut self, line: &Line, how: How) -> Result<(Ended, Said), Stop> {
        let id = self.hand_over(line, how, Vec::new(), None);
        let (ended, said) = self.await_end(id)?;
        // (its notices and the words for a program that cannot be started are told in its place)
        let ended = match ended {
            Ok(ended) => ended,
            Err(_) => Ended {
                status: 1,
                ..Ended::default()
            },
        };
        Ok((ended, said))
    }

    /// What a command says on its two streams apart, untold.
    pub fn answered(&mut self, line: &Line) -> Result<(Said, Ended), Stop> {
        if self.engine.open() {
            let how = How {
                told: None,
                clock: false,
                asked: true,
            };
            let (ended, said) = self.asked_for(line, how)?;
            return Ok((said, ended));
        }
        let mut said = Vec::new();
        let (programs, env, folder, mode) = (
            self.programs,
            self.env.clone(),
            self.folder.clone(),
            self.p.mode(),
        );
        let call = Call {
            argv: line,
            folder: &folder,
            env: &env,
            mode,
            threads: None,
        };
        let ended = programs.run(&call, &mut |from, text| said.push((from, text.to_vec())));
        let ended = self.ended(line, ended)?;
        Ok((said, ended))
    }

    /// Runs a command and gives back what it says, untold, and how it ended.
    pub fn overheard(&mut self, line: &Line) -> Result<(Vec<u8>, Ended), Stop> {
        let (said, ended) = self.answered(line)?;
        let said: Vec<Vec<u8>> = said.into_iter().map(|(_, text)| text).collect();
        Ok((said.concat(), ended))
    }

    /// A surface's name as the script writes it: `.gii` at its end with `-gii`.
    pub fn gii(&self, name: &str) -> String {
        if self.o.given.gii {
            format!("{name}.gii")
        } else {
            name.to_owned()
        }
    }

    fn ended(&mut self, line: &Line, ended: std::io::Result<Ended>) -> Result<Ended, Stop> {
        match ended {
            Ok(ended) => {
                self.notices(&ended.notices);
                Ok(ended)
            }
            Err(e) => {
                let name = line.first().cloned().unwrap_or_default();
                self.say(To::BOTH, text![name, b": ", e.to_string(), b"."]);
                Ok(Ended {
                    status: 1,
                    ..Ended::default()
                })
            }
        }
    }

    /// The defects that a program met are told once, at the end of the run.
    pub fn notices(&mut self, lines: &[String]) {
        for line in lines {
            if !self.running.iter().any(|l| l == line.as_bytes()) {
                self.running.push(line.clone().into_bytes());
            }
        }
    }

    /// Runs a command unless the call is a dry one; one that fails ends the run.
    pub fn work(&mut self, line: &Line) -> Result<(), Stop> {
        if self.o.dry {
            return Ok(());
        }
        let name = String::from_utf8_lossy(&line[0]).into_owned();
        // (a termination script is the user's own program)
        if !own_work(line) && !self.programs.has(&name) && !self.o.term.contains(&line[0]) {
            return Err(self.lacking(&name));
        }
        if self.engine.open() {
            return self.handed(line, !own_work(line));
        }
        let ended = if own_work(line) {
            self.system(line)
        } else {
            self.run(line)?.status
        };
        if ended == 0 {
            Ok(())
        } else {
            Err(self.failed())
        }
    }

    /// A command that runs when what it needs is there, its texts in its place.
    fn handed(&mut self, line: &Line, clock: bool) -> Result<(), Stop> {
        self.goes_on()?;
        let how = How {
            told: Some((To::BOTH, To::BOTH)),
            clock,
            asked: false,
        };
        let id = self.hand_over(line, how, Vec::new(), None);
        self.alone(id)
    }

    /// Work on the subject's files that nothing is said about, whatever becomes of it.
    pub fn aside(&mut self, line: &Line) {
        if self.engine.open() {
            let how = How {
                told: None,
                clock: false,
                asked: true,
            };
            self.hand_over(line, how, Vec::new(), None);
        } else {
            let _ = system_work(&self.folder, line);
        }
    }

    /// A command of the system's that runs under the clock too.
    pub fn clocked(&mut self, line: &Line) -> Result<(), Stop> {
        if self.o.dry {
            return Ok(());
        }
        if self.engine.open() {
            return self.handed(line, true);
        }
        let clock = Clocked::start(self.p, line);
        let status = self.system(line);
        if let Some(clock) = clock {
            let text = clock.stop(
                self.p,
                &Ended {
                    status,
                    ..Ended::default()
                },
            );
            self.put(To::BOTH, &text);
        }
        if status == 0 {
            Ok(())
        } else {
            Err(self.failed())
        }
    }

    /// Shows a command and runs it.
    pub fn step(&mut self, line: &Line) -> Result<(), Stop> {
        self.show(line);
        self.work(line)
    }

    /// Shows a command of a step whose hemispheres run side by side with `-parallel`, and runs it at once without.
    pub fn beside(&mut self, together: &mut Together, line: &Line) -> Result<(), Stop> {
        self.show(line);
        if self.o.dry {
            return Ok(());
        }
        if !self.o.parallel {
            return self.work(line);
        }
        match together.0.last_mut() {
            Some(job) => job.push(line.clone()),
            None => together.0.push(vec![line.clone()]),
        }
        Ok(())
    }

    /// A command of the system's that is done already, for its place in the texts.
    pub fn beside_untold(&self, together: &mut Together, line: &Line) {
        if let Some(job) = together
            .0
            .last_mut()
            .filter(|_| self.o.parallel && !self.o.dry)
        {
            job.push(line.clone());
        }
    }

    /// [`Stage::beside`] with the command told once more before it runs.
    pub fn beside_told(&mut self, together: &mut Together, line: &Line) -> Result<(), Stop> {
        if self.o.parallel {
            return self.beside(together, line);
        }
        self.show(line);
        self.say(To::BOTH, line.join(&b' '));
        self.work(line)
    }

    /// The next hemisphere's commands, or the next ones that may run beside those before.
    pub fn next(&self, together: &mut Together) {
        if self.o.parallel && !self.o.dry && together.0.last().is_none_or(|j| !j.is_empty()) {
            together.0.push(Vec::new());
        }
    }

    /// [`Stage::next`] and [`Stage::beside`] for what runs side by side without `-parallel` too.
    pub fn next_always(&self, together: &mut Together) {
        together.0.push(Vec::new());
    }

    pub fn beside_always(&mut self, together: &mut Together, line: &Line) {
        self.show(line);
        if let Some(job) = together.0.last_mut().filter(|_| !self.o.dry) {
            job.push(line.clone());
        }
    }

    /// Runs what was put together; the texts of each stand one after the other when all have ended.
    pub fn all(&mut self, together: Together) -> Result<(), Stop> {
        self.all_told(together, To::BOTH)
    }

    /// [`Stage::all`] with the lines about the waiting told in `to`.
    pub fn all_told(&mut self, mut together: Together, to: To) -> Result<(), Stop> {
        together.0.retain(|j| !j.is_empty());
        let jobs = together.0;
        if jobs.is_empty() {
            return Ok(());
        }
        let lacking = jobs
            .iter()
            .flatten()
            .filter(|l| !own_work(l))
            .map(|l| String::from_utf8_lossy(&l[0]).into_owned())
            .find(|n| !self.programs.has(n));
        if let Some(name) = lacking {
            return Err(self.lacking(&name));
        }
        let first = std::process::id();
        let numbers: Vec<String> = (1..=jobs.len())
            .map(|k| (first as usize + k).to_string())
            .collect();
        let list = numbers.join(" ");
        for n in &numbers {
            self.say(
                to,
                format!("Waiting for PID {n} of ({list}) to complete..."),
            );
        }
        if self.engine.open() {
            return self.all_handed(jobs, to, &list);
        }
        self.p.flush();
        let (programs, env, folder, mode) = (self.programs, &self.env, &self.folder, self.p.mode());
        let done: Vec<(Vec<u8>, Vec<Ended>, Vec<std::io::Error>)> = std::thread::scope(|scope| {
            let run = |job: &'_ Job| {
                let job = job.clone();
                scope.spawn(move || beside(&job, programs, env, folder, mode))
            };
            let all: Vec<_> = jobs.iter().map(run).collect();
            all.into_iter()
                .map(|t| {
                    t.join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect()
        });
        let mut failed = false;
        for (text, ended, errors) in done {
            self.put(To::LOG, &text);
            failed |= !errors.is_empty() || ended.iter().any(|e| e.status != 0);
            ended.iter().for_each(|e| self.notices(&e.notices));
        }
        if failed {
            return Err(self.failed());
        }
        self.say(to, format!("PIDs ({list}) completed and logs appended."));
        Ok(())
    }

    /// [`Stage::all_told`] with what else runs side by side.
    fn all_handed(&mut self, jobs: Vec<Job>, to: To, list: &str) -> Result<(), Stop> {
        self.goes_on()?;
        self.group();
        let mut alone = None;
        for job in jobs {
            let mut before = None;
            for line in job {
                let head = text![b"\n ", line.join(&b' '), b"\n\n"];
                if own_work(&line) {
                    // (done already: only told)
                    self.put(To::LOG, &head);
                    continue;
                }
                let how = How {
                    told: Some((To::LOG, To::LOG)),
                    clock: false,
                    asked: false,
                };
                let id = self.hand_over(&line, how, head, before);
                before = Some(id);
                alone = alone.or(self.engine.is_alone(id).then_some(id));
            }
        }
        self.group_over();
        self.say(to, format!("PIDs ({list}) completed and logs appended."));
        if alone.is_some() {
            return self.settle();
        }
        Ok(())
    }

    /// The end at a step that failed: the error exit, unless one before it had failed already.
    pub fn failed(&mut self) -> Stop {
        if let Err(stop) = self.settle() {
            return stop;
        }
        crate::records::error_exit(self);
        Stop::Exit(1)
    }

    /// A step whose failure FreeSurfer's script records under another command's line (FS-1829).
    pub fn step_named(&mut self, line: &Line, other: &Line) -> Result<(), Stop> {
        self.show(line);
        if self.mode().reproduce() {
            self.last = other.join(&b' ');
        }
        self.work(line)
    }

    /// A line, and the error exit.
    pub fn refuse(&mut self, line: impl AsRef<[u8]>) -> Stop {
        self.say(To::BOTH, line);
        self.failed()
    }

    // ------------------------------------------------------------------ files

    /// The command of a step that is done, in `touch`.
    pub fn touch(&mut self, name: &str, line: &Line) {
        let name = self.at(&format!("touch/{name}.touch"));
        let line = line.clone();
        self.later(move |_| touched(&name, &line));
    }

    /// A text file of the run's own, written when all before it is done.
    pub fn noted(&mut self, name: &str, text: Vec<u8>) {
        let name = self.at(name);
        self.later(move |_| {
            let _ = std::fs::write(path_of(&name), text);
        });
    }

    /// `cp`, `rm -f`, `mv -f` and `ln`: the status, their words for what cannot be done told as the system's programs do.
    fn system(&mut self, line: &Line) -> i32 {
        let (status, said) = system_work(&self.folder, line);
        self.put(To::BOTH, &said);
        status
    }

    /// `ln -s`; `over`: in the place of what is there.
    pub fn link(&self, to: &[u8], name: &[u8], over: bool) -> Result<(), Vec<u8>> {
        System(&self.folder).link(to, name, over)
    }

    pub fn copy(&self, from: &[u8], to: &[u8]) -> Result<(), Vec<u8>> {
        System(&self.folder).copy(from, to)
    }
    /// The options of a hemisphere for the programs of the volume steps: `-lh` where the call is for one.
    /// (the script gives both where a call names one and then the other, FS-2453).
    pub fn side_option(&mut self) -> Line {
        let both = ["lh", "rh"].iter().all(|h| self.o.only.contains(h));
        if both {
            let reproduce = self.mode().reproduce();
            let told = if reproduce {
                "both hemispheres' flags"
            } else {
                "the last one's flag"
            };
            self.p.note(&larmorx_core::defects::FS_2453, told);
            if reproduce {
                return words![["-lh", "-rh"]];
            }
        }
        words![self.o.one_side().map(|h| format!("-{h}"))]
    }

    /// `-seed 1234`, unless the call asks for chance.
    pub fn seed(&self) -> Line {
        if self.o.seed {
            words!["-seed", &self.o.seed_value]
        } else {
            Vec::new()
        }
    }

    pub fn mode(&self) -> UpstreamDefects {
        self.p.mode()
    }
}

/// The command of a step that is done, in its file of `touch`.
fn touched(name: &[u8], line: &Line) {
    if line.is_empty() {
        // (the program `touch`: a file that is there keeps its text)
        if let Ok(file) = appended(name) {
            let _ = file.set_modified(std::time::SystemTime::now());
        }
        return;
    }
    let _ = std::fs::write(path_of(name), text![line.join(&b' '), b"\n"]);
}

/// The system's small programs in a folder.
struct System<'a>(&'a [u8]);

/// One of them: its status and its words.
pub(crate) fn system_work(folder: &[u8], line: &Line) -> (i32, Vec<u8>) {
    System(folder).run(line)
}

impl System<'_> {
    fn here(&self, name: &[u8]) -> Vec<u8> {
        if system::whole(name) {
            name.to_vec()
        } else {
            text![self.0, b"/", name]
        }
    }

    /// `cp`, `rm -f`, `mv -f` and `ln`: the status, their words for what cannot be done told as the system's programs do.
    fn run(&self, line: &Line) -> (i32, Vec<u8>) {
        let name = line[0].clone();
        let (options, names): (Vec<&Vec<u8>>, Vec<&Vec<u8>>) =
            line[1..].iter().partition(|w| w.starts_with(b"-"));
        let names: Vec<Vec<u8>> = names.into_iter().cloned().collect();
        let done = match &name[..] {
            b"cp" => self.copy(&names[0], &names[1]),
            b"rm" => {
                for n in &names {
                    let _ = std::fs::remove_file(path_of(&self.here(n)));
                }
                Ok(())
            }
            b"ln" => self.link(
                &names[0],
                &names[1],
                options.iter().any(|o| o.contains(&b'f')),
            ),
            _ => self.moved(&names[0], &names[1]),
        };
        match done {
            Ok(()) => (0, Vec::new()),
            Err(text) => (1, text),
        }
    }

    fn copy(&self, from: &[u8], to: &[u8]) -> Result<(), Vec<u8>> {
        let (source, mut target) = (path_of(&self.here(from)), path_of(&self.here(to)));
        let said = |what: &str, name: &[u8], e: &std::io::Error| {
            text![b"cp: ", what, b" '", name, b"': ", why(e), b"\n"]
        };
        if target.is_dir() {
            target.push(source.file_name().unwrap_or_default());
        }
        // (a link's file is written, as `cp` does; a new file has the rights of its source, less the mask)
        let mut read = File::open(&source).map_err(|e| said("cannot stat", from, &e))?;
        let mut write =
            File::create(&target).map_err(|e| said("cannot create regular file", to, &e))?;
        std::io::copy(&mut read, &mut write).map_err(|e| said("error copying", from, &e))?;
        Ok(())
    }

    fn moved(&self, from: &[u8], to: &[u8]) -> Result<(), Vec<u8>> {
        let (source, mut target) = (path_of(&self.here(from)), path_of(&self.here(to)));
        if target.is_dir() {
            target.push(source.file_name().unwrap_or_default());
        }
        std::fs::rename(&source, &target).map_err(|e| {
            text![
                b"mv: cannot move '",
                from,
                b"' to '",
                to,
                b"': ",
                why(&e),
                b"\n"
            ]
        })
    }

    /// `ln -s`; `over`: in the place of what is there.
    fn link(&self, to: &[u8], name: &[u8], over: bool) -> Result<(), Vec<u8>> {
        let place = path_of(&self.here(name));
        if over {
            let _ = std::fs::remove_file(&place);
        }
        linked(&path_of(to), &self.here(to), &place).map_err(|e| {
            text![
                b"ln: failed to create symbolic link '",
                name,
                b"': ",
                why(&e),
                b"\n"
            ]
        })
    }
}

/// Whether a command is one of the system's small programs, which recon-all runs without its clock.
pub(crate) fn own_work(line: &Line) -> bool {
    matches!(
        line.first().map(Vec::as_slice),
        Some(b"cp" | b"rm" | b"ln" | b"mv")
    )
}

/// A list of commands that runs beside others: its text, how each command ended, up to the first that failed.
fn beside(
    job: &Job,
    programs: &dyn Programs,
    env: &Environment,
    folder: &[u8],
    mode: UpstreamDefects,
) -> (Vec<u8>, Vec<Ended>, Vec<std::io::Error>) {
    let (mut text, mut all, mut errors) = (Vec::new(), Vec::new(), Vec::new());
    for line in job {
        text.extend(text![b"\n ", line.join(&b' '), b"\n\n"]);
        if own_work(line) {
            continue;
        }
        let call = Call {
            argv: line,
            folder,
            env,
            mode,
            threads: None,
        };
        match programs.run(&call, &mut |_, t| text.extend_from_slice(t)) {
            Ok(ended) => {
                let failed = ended.status != 0;
                all.push(ended);
                if failed {
                    break;
                }
            }
            Err(e) => {
                text.extend(text![line[0], b": ", e.to_string(), b".\n"]);
                errors.push(e);
                break;
            }
        }
    }
    (text, all, errors)
}

/// Adds to a text of the run's.
pub(crate) fn appended(name: &[u8]) -> std::io::Result<File> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path_of(name))
}

/// A symbolic link; where the system has none for this account, a copy of the file (`whole`: where the link leads).
#[cfg(unix)]
pub(crate) fn linked(
    to: &std::path::Path,
    _whole: &[u8],
    place: &std::path::Path,
) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, place)
}

#[cfg(windows)]
pub(crate) fn linked(
    to: &std::path::Path,
    whole: &[u8],
    place: &std::path::Path,
) -> std::io::Result<()> {
    let real = place
        .parent()
        .map_or_else(|| to.to_path_buf(), |f| f.join(to));
    let real = if to.is_absolute() {
        to.to_path_buf()
    } else {
        real
    };
    let _ = whole;
    if real.is_dir() {
        return std::os::windows::fs::symlink_dir(to, place);
    }
    std::os::windows::fs::symlink_file(to, place)
        .or_else(|_| std::fs::copy(&real, place).map(|_| ()))
}
