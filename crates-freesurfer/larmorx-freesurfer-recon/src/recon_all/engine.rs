// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What recon-all's steps are made of: the title with its date, the folder, the command with its
//! expert options, printed into the log and the list of commands, run (unless `-dontrun`) with its output
//! in the log as it comes, and the end of the run when it fails.

use std::io::Write;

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

impl Recon<'_, '_> {
    /// A step's first lines: a rule and `#@# <what> <date>` (the second into the status file too).
    pub(super) fn title(&mut self, what: &str) {
        self.log("LF CF", "#--------------------------------------------");
        let line = format!("#@# {what} {}", self.sh.date());
        self.log("SF LF CF", &line);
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

    /// The expert options of a program: FreeSurfer 8's stream's, the subjects folder's, the call's.
    /// (The next step's: no ported step has them yet.)
    #[allow(dead_code)]
    pub(super) fn expert(&mut self, prog: &str) -> Vec<String> {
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

    /// Runs the step's command, its output into the log; the error exit when it fails.
    /// Nothing with `-dontrun`.
    pub(super) fn go(&mut self, timed: Timed) -> Flow {
        if !self.v.on("RunIt") {
            return Ok(());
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
        if status == 0 {
            return Ok(());
        }
        self.sh.signal_line(status);
        self.error_exit()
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
