// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What recon-all's steps are made of: the title with its date, the folder, the command with its
//! expert options, printed into the log and the list of commands, run (unless `-dontrun`) with its output
//! in the log as it comes, and the end of the run when it fails; several commands side by side.

use std::io::Write;

use larmorx_core::defects::{FS_1829, FS_1835, FS_2085};
use larmorx_freesurfer_volumes::csh::split_output;
use larmorx_freesurfer_volumes::script::{Flow, Sh};

use super::{Recon, V8_OPTIONS, getxopts};
use crate::common::write_file;
use crate::runner;

/// The words of a command.
pub(super) fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

/// Whether a command runs under `fs_time`, which adds its lines to the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Timed {
    /// The script's plain `$cmd`.
    No,
    /// `$fs_time $cmd`: unless `-notime`.
    Asked,
    /// `fs_time $cmd`: with `-notime` too.
    Always,
}

/// The rule above a step's title: the script's three lengths.
const RULE: &str = "#--------------------------------------------";
const SHORT_RULE: &str = "#--------------------------------------";
const SHORTER_RULE: &str = "#-------------------------------------";
const PARCELLATION_RULE: &str = "#-----------------------------------------";

/// How a step's title looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Title {
    Usual,
    Short,
    Shorter,
    Parcellation,
    /// The short rule, then an empty line.
    Apart,
    /// An empty line, then a parcellation's rule.
    Below,
}

impl Recon<'_, '_> {
    /// A step's first lines: a rule and `#@# <what> <date>` (the second into the status file too).
    pub(super) fn title(&mut self, what: &str) {
        self.title_as(Title::Usual, what);
    }

    /// [`Recon::title`] with a rule of another length.
    pub(super) fn title_as(&mut self, how: Title, what: &str) {
        let rule = match how {
            Title::Usual => RULE,
            Title::Short | Title::Apart => SHORT_RULE,
            Title::Shorter => SHORTER_RULE,
            Title::Parcellation | Title::Below => PARCELLATION_RULE,
        };
        let above = if how == Title::Below { "\n" } else { "" };
        self.log_text("LF CF", &format!("{above}{rule}\n"));
        let before = if how == Title::Apart { "\n" } else { "" };
        let line = format!("{before}#@# {what} {}\n", self.sh.date());
        self.log_text("SF LF CF", &line);
    }

    /// `cd $subjdir/mri`.
    pub(super) fn in_mri(&mut self) -> Flow {
        let d = format!("{}/mri", self.v.text("subjdir"));
        self.cd(&d)
    }

    /// The subject's file `name`.
    pub(super) fn of_subject(&self, name: &str) -> String {
        format!("{}/{name}", self.v.text("subjdir"))
    }

    /// `$OMP_NUM_THREADS`.
    pub(super) fn threads(&self) -> String {
        self.sh.var("OMP_NUM_THREADS").unwrap_or_default()
    }

    /// `$FREESURFER_HOME`.
    pub(super) fn home(&self) -> String {
        self.sh.var("FREESURFER_HOME").unwrap_or_default()
    }

    /// `$PWD |& tee -a $LF`.
    pub(super) fn folder(&mut self) {
        let d = self.sh.pwd();
        self.log("LF", &d);
    }

    /// Whether a step's result must be made: it is missing or older than one of its sources, or
    /// `-force-update`.
    pub(super) fn needs_update(&mut self, target: &str, sources: &[&str]) -> bool {
        let sources: Vec<String> = sources.iter().map(|s| (*s).to_owned()).collect();
        self.sh.update_needed(target, &sources).0 != "0" || self.v.on("ForceUpdate")
    }

    /// The expert options of a program: FreeSurfer 8's stream's, the subjects folder's, the call's
    /// (the script's variable `xopts` too, which one later step reads again).
    pub(super) fn expert(&mut self, prog: &str) -> Vec<String> {
        let mut all = self.expert_words(prog);
        if all == ["-n"] {
            // (the script's `echo` takes it for its own option)
            let how = if self.sh.reproduce() {
                all.clear();
                "is lost, as in FreeSurfer"
            } else {
                "is given to it (FreeSurfer's script loses it)"
            };
            self.sh.notice(
                &FS_1835,
                format!("recon-all: the expert option -n of {prog} {how}"),
            );
        }
        self.v.put("xopts", all.clone());
        all
    }

    fn expert_words(&mut self, prog: &str) -> Vec<String> {
        let mut all = Vec::new();
        for name in ["V8XoptsFile", "GlobXOptsFile", "XOptsFile"] {
            for file in self.v.words(name).to_vec() {
                let text = match std::fs::read_to_string(self.sh.path(&file)) {
                    Ok(t) => t,
                    Err(_) if name == "V8XoptsFile" => V8_OPTIONS.to_owned(),
                    // what `fsr-getxopts` prints becomes the options
                    Err(_) => return words(&format!("ERROR: cannot find {file}")),
                };
                all.extend(getxopts::options(&text, prog));
            }
        }
        all
    }

    /// The command of a step, into the log and the list of commands.
    pub(super) fn command(&mut self, cmd: Vec<String>) {
        let line = cmd.join(" ");
        self.v.put("cmd", cmd);
        self.log_command("LF CF", &line);
    }

    /// The same, on one line without the empty ones around it.
    pub(super) fn plain_command(&mut self, to: &str, cmd: Vec<String>) {
        self.log(to, &cmd.join(" "));
        self.v.put("cmd", cmd);
    }

    /// A step's command, printed and run.
    pub(super) fn step(&mut self, timed: Timed, cmd: Vec<String>) -> Flow {
        self.command(cmd);
        self.go(timed)
    }

    /// Runs the step's command, its output into the log; the error exit when it fails.
    /// Nothing with `-dontrun`.
    pub(super) fn go(&mut self, timed: Timed) -> Flow {
        if self.run_step(timed) == 0 {
            return Ok(());
        }
        self.error_exit()
    }

    /// The error exit after a command that the script keeps in a variable of its own: its error file names
    /// `cmd`, the command before.
    pub(super) fn other_command_failed<T>(&mut self, before: Vec<String>) -> Flow<T> {
        let failed = self.v.words("cmd").first().cloned().unwrap_or_default();
        let named = before.first().cloned().unwrap_or_default();
        let how = if self.sh.reproduce() {
            self.v.put("cmd", before);
            format!("names {named}, as in FreeSurfer")
        } else {
            format!("names it (FreeSurfer's names {named})")
        };
        self.sh.notice(
            &FS_1829,
            format!("recon-all: {failed} failed: the error file {how}"),
        );
        self.error_exit()
    }

    /// [`Recon::go`] without the error exit: the program's status (0 with `-dontrun`).
    pub(super) fn run_step(&mut self, timed: Timed) -> u8 {
        if !self.v.on("RunIt") {
            return 0;
        }
        let cmd = self.v.words("cmd").to_vec();
        let file = self.v.words("LF").first().cloned();
        let log = file.filter(|f| f != "/dev/null").map(|f| self.sh.path(&f));
        let mut log = log.and_then(|p| std::fs::OpenOptions::new().append(true).open(p).ok());
        // the program's output goes on as it comes: the shell's own stream is lent to it
        let out = std::mem::replace(&mut self.sh.out, Box::leak(Box::new(std::io::sink())));
        let mut sink = |b: &[u8]| {
            let _ = out.write_all(b);
            if let Some(f) = &mut log {
                let _ = f.write_all(b);
            }
        };
        let timed = timed == Timed::Always || (timed == Timed::Asked && self.v.on("DoTime"));
        let run = |sh: &mut Sh| runner::run(sh, &cmd[0], &cmd[1..], &mut sink);
        let (status, tail) = if timed {
            self.sh.fs_time_with(&cmd[0], cmd.len() - 1, run)
        } else {
            let mut run = run;
            (run(self.sh), String::new())
        };
        sink(tail.as_bytes());
        self.sh.out = out;
        // (under fs_time the shell sees fs_time's end, not a signal)
        if status != 0 && !timed {
            self.sh.signal_line(status);
        }
        status
    }

    /// The step's command (one that works on files) with its messages on recon-all's standard error, not
    /// in the log: the script's `$cmd | tee -a $LF`.
    pub(super) fn go_unlogged(&mut self) -> Flow {
        if !self.v.on("RunIt") {
            return Ok(());
        }
        let cmd = self.v.words("cmd").to_vec();
        if runner::file_command(self.sh, &cmd[0], &cmd[1..]) == Some(0) {
            return Ok(());
        }
        self.error_exit()
    }

    /// The step's command (under `fs_time`), its output into the file `to` instead of the log. FreeSurfer's file is
    /// left empty with `-dontrun`, and else holds `fs_time`'s lines, written over the program's (FS-2085).
    pub(super) fn go_into(&mut self, to: &str) -> Flow {
        let reproduce = self.sh.reproduce();
        let note = |r: &mut Self, what: &str, own: &str| {
            let how = if reproduce {
                format!("{what}, as in FreeSurfer")
            } else {
                format!("{own} (FreeSurfer's: {what})")
            };
            r.sh.notice(&FS_2085, format!("recon-all: {to}: {how}"));
        };
        if !self.v.on("RunIt") {
            note(self, "emptied by -dontrun", "left as it is by -dontrun");
            return if reproduce {
                write_file(self.sh, to, "")
            } else {
                Ok(())
            };
        }
        let cmd = self.v.words("cmd").to_vec();
        let mut text = Vec::new();
        let run =
            |sh: &mut Sh| runner::run(sh, &cmd[0], &cmd[1..], &mut |b| text.extend_from_slice(b));
        let (status, tail) = if self.v.on("DoTime") {
            self.sh.fs_time_with(&cmd[0], cmd.len() - 1, run)
        } else {
            let mut run = run;
            (run(self.sh), String::new())
        };
        if !tail.is_empty() {
            note(
                self,
                "the times written over the program's lines",
                "the program's lines, then the times",
            );
        }
        if tail.is_empty() || !reproduce {
            text.extend_from_slice(tail.as_bytes());
        } else {
            // `time` opens the file anew and empties it; `fs_time`'s last line goes on behind the program's
            let k = tail.find("@#@FSLOADPOST").unwrap_or(tail.len());
            let (first, last) = tail.as_bytes().split_at(k);
            let at = text.len();
            text = first.to_vec();
            if !last.is_empty() {
                text.resize(text.len().max(at + last.len()), 0);
                text[at..at + last.len()].copy_from_slice(last);
            }
        }
        write_file(self.sh, to, &String::from_utf8_lossy(&text))?;
        if status == 0 {
            return Ok(());
        }
        self.error_exit()
    }

    /// `ln -sf to name`, its message in the log.
    pub(super) fn link(&mut self, to: &str, name: &str) {
        self.sh.rm_f(name);
        let (_, text) = runner::aside(self.sh, |sh| runner::link(sh, to, name));
        self.log_text("LF", &String::from_utf8_lossy(&text));
    }

    /// `reconbatchjobs $LF <files>`: the commands of the files `names` side by side, all at once; the files
    /// are removed, what the commands printed goes into the log one after the other when all have ended.
    /// Status 1 when one of them failed. `logged`: its own lines go into the log too.
    pub(super) fn batch(&mut self, names: &[String], logged: bool) -> u8 {
        let to = if logged { "LF" } else { "" };
        let jobs: Vec<Vec<String>> = names
            .iter()
            .map(|n| words(&String::from_utf8_lossy(&self.sh.cat(n).1)))
            .collect();
        for n in names {
            self.sh.rm_f(n);
        }
        let ends = runner::side_by_side(self.sh, &jobs);
        let list: Vec<String> = ends.iter().map(|e| e.id.to_string()).collect();
        let list = list.join(" ");
        for e in &ends {
            self.log(
                to,
                &format!("Waiting for PID {} of ({list}) to complete...", e.id),
            );
        }
        let mut status = 0;
        for (job, e) in jobs.iter().zip(&ends) {
            let mut text = format!("\n {}\n\n", job.join(" ")).into_bytes();
            text.extend_from_slice(&e.text);
            let _ = self.sh.err.write_all(&e.notes);
            if e.status != 0 {
                status = 1;
            }
            let _ = self.add("LF", &text);
        }
        self.log(to, &format!("PIDs ({list}) completed and logs appended."));
        status
    }

    /// The step's command kept in `touch/<name>`.
    pub(super) fn touched(&mut self, name: &str) -> Flow {
        let line = format!("{}\n", self.v.text("cmd"));
        let f = format!("{}/{name}", self.v.text("touchdir"));
        write_file(self.sh, &f, &line)
    }

    /// `` `prog args |& tail -n 1` ``: the words of the last line it prints.
    pub(super) fn last_line(&mut self, prog: &str, args: &[&str]) -> String {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let (_, out) = runner::output(self.sh, prog, &args);
        let t = String::from_utf8_lossy(&out).into_owned();
        split_output(t.lines().last().unwrap_or("")).join(" ")
    }
}
