// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `recon-all` (`scripts/recon-all`, 10,128 lines of tcsh, queue items 3.7-01 to 3.7-06): FreeSurfer's
//! whole stream for one subject, from a T1-weighted image to the labelled surfaces and volumes. The
//! settings (`defaults.rs`, `vars.rs`), the arguments (`parse.rs`, `flags.rs`, `special.rs`), the checks
//! (`check_params.rs`), the records of a run (`start.rs`, `finish.rs`, `system.rs`), the steps
//! (`steps.rs`, on `engine.rs`: `first_steps.rs`, `networks.rs`, `talairach.rs`, `intensity.rs`,
//! `skull_strip.rs`, `aseg.rs`, `white_matter.rs`, then on the surfaces `hemispheres.rs`, `placement.rs`,
//! `registration.rs`, `surface_measures.rs`, and the last ones `statistics.rs`, `last_steps.rs`).
//!
//! Done: everything before the first step and after the last (3.7-01), every step (3.7-02 to 3.7-05), the
//! longitudinal stream's start (`longitudinal.rs`: `-long`, `-base`) and `-restart` (3.7-06). A run that asks for a
//! program there is no way to run stops before it writes anything and names it.
//!
//! Threads: recon-all's own (`-openmp <n>`, `-parallel`: 4, else 1, as FreeSurfer), whatever larmorx's
//! `--n-threads` says; the results do not depend on them.
//!
//! Defects (`larmorx_core::defects`): FS-1809 to FS-1821 (the arguments and the records), FS-1822 to
//! FS-1836 (the steps), FS-1838 and FS-1839 (`-long`, `-base`), FS-1274, FS-1277, FS-1278 (every script's).

mod aseg;
mod check_params;
mod defaults;
mod engine;
mod finish;
mod first_steps;
pub mod flags;
pub(crate) mod getxopts;
mod hemispheres;
mod intensity;
mod last_steps;
mod longitudinal;
mod networks;
pub mod parse;
mod placement;
mod registration;
mod skull_strip;
mod special;
mod start;
mod statistics;
mod steps;
mod surface_measures;
mod system;
mod talairach;
pub mod vars;
mod white_matter;

use std::io::Write;

use larmorx_core::defects::{FS_1343, FS_2300};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::version::{get_build_stamp, get_version};
use larmorx_freesurfer_volumes::script::{Flow, Sh};

use crate::common::{asks_for, raw, run_script};
use vars::Vars;

/// The script's name.
pub const NAME: &str = "recon-all";
/// FreeSurfer 8.2.0's `etc/recon-config.yaml`, for an installation without one.
pub const CONFIG: &str = include_str!("recon-config.yaml");
/// FreeSurfer 8.2.0's `etc/global-expert-options.v8.txt`, for an installation without one.
pub const V8_OPTIONS: &str = include_str!("global-expert-options.v8.txt");
const USAGE: &str = include_str!("recon-all.usage.txt");
const HELP: &str = include_str!("recon-all.help.txt");
/// larmorx's own lines after FreeSurfer's help.
const OWN_HELP: &str = "larmorx: recon-all runs larmorx's own programs; from FreeSurfer's installation (FREESURFER_HOME) it needs the atlases and the average subject.\n\
    larmorx: A program larmorx has no port of (FreeSurfer 8's networks, mri_gcut, mri_deface, samseg, ...) runs from your own\n\
    larmorx: FreeSurfer when it is on the PATH, and a line says so; without it recon-all names it and stops before it writes anything.\n\
    larmorx: Threads: -openmp <n> and -parallel, as FreeSurfer; the results do not depend on them.\n";

/// A run of recon-all.
pub struct Recon<'s, 'a> {
    /// The shell the script would run in.
    pub sh: &'s mut Sh<'a>,
    /// The script's variables.
    pub v: Vars,
    /// The arguments as given.
    input: Vec<String>,
    /// The arguments the flags are read from, and the next one's place.
    args: Vec<String>,
    at: usize,
    /// The parameters' file and the arguments that are no parameter, kept in the subject's folder.
    config_text: String,
    unknown_text: String,
    /// `$FREESURFER_HOME` as the run started.
    first_home: String,
    /// When the run started, seconds.
    started: i64,
    /// `-restart` with its file there: the steps before its place are left out.
    again: bool,
}

/// Says that this process is recon-all's own: a run may then set the process's file mask (the
/// script's `umask 002`, or `-umask`'s). The program `larmorx-freesurfer` says it; a process that runs
/// recon-all among other things (Python's, a test's) keeps its mask.
pub fn own_process() {
    system::OWN_PROCESS.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// `recon-all`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_script(NAME, args, settings, out, err, |sh, args| {
        system::umask(0o002);
        let mut r = Recon::new(sh, args);
        r.main()
    })
}

/// larmorx's own `recon-all` with `args` as a line of a Unix shell (`sbatch` takes a script or, with `--wrap`, a line;
/// this program is no script).
fn own_command(args: &[String]) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c);
    let word = |w: &str| {
        if !w.is_empty() && w.chars().all(plain) {
            w.to_owned()
        } else {
            format!("'{}'", w.replace('\'', r"'\''"))
        }
    };
    let program = std::env::current_exe().map_or_else(
        |_| "larmorx-freesurfer".to_owned(),
        |p| p.to_string_lossy().into_owned(),
    );
    let mut line = vec![word(&program), "freesurfer".to_owned(), NAME.to_owned()];
    line.extend(args.iter().map(|a| word(a)));
    line.join(" ")
}

/// A run's variables and its environment.
pub type End = (Vars, Vec<(String, String)>);

/// The variables of a run once its arguments are checked (the script's `check_params_return`), and
/// the environment's (`None`: the run ended before): for the comparison with the script's own.
pub fn variables(
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> (u8, Option<End>) {
    let mut at_the_end = None;
    let status = run_script(NAME, args, settings, out, err, |sh, args| {
        let mut r = Recon::new(sh, args);
        r.prepare()?;
        let text = |s: &std::ffi::OsString| s.to_string_lossy().into_owned();
        let env = r.sh.env.iter().map(|(k, v)| (text(k), text(v))).collect();
        at_the_end = Some((r.v.clone(), env));
        Ok(())
    });
    (status, at_the_end)
}

impl<'s, 'a> Recon<'s, 'a> {
    fn new(sh: &'s mut Sh<'a>, args: &[String]) -> Self {
        let first_home = sh.var("FREESURFER_HOME").unwrap_or_default();
        Recon {
            sh,
            v: Vars::default(),
            input: args.to_vec(),
            args: Vec::new(),
            at: 0,
            config_text: String::new(),
            unknown_text: String::new(),
            first_home,
            started: 0,
            again: false,
        }
    }

    fn main(&mut self) -> Flow {
        self.prepare()?;
        self.no_program()?;
        self.begin()?;
        if self.sh.reproduce() && !self.sh.which_line("bc").0 {
            self.sh.notice(
                &FS_1343,
                "recon-all: the system has no bc: ends as in FreeSurfer",
            );
            self.log("LF", "ERROR: OS is missing bc (binary calculator) utility");
            return Err(1);
        }
        self.steps()?;
        self.end()
    }

    /// The usage, the help and the version; the settings, the arguments, the checks.
    fn prepare(&mut self) -> Flow {
        if self.input.is_empty() {
            raw(self.sh, USAGE);
            return Err(1);
        }
        let input = self.input.clone();
        let version = format!("{} ({})", get_version(), get_build_stamp());
        if asks_for(self.sh, &input, "-help") {
            raw(self.sh, USAGE);
            raw(self.sh, &format!("{version}\n\n{HELP}"));
            if !self.sh.reproduce() {
                raw(self.sh, OWN_HELP);
            }
            return Err(1);
        }
        if asks_for(self.sh, &input, "-version") {
            let home = self.sh.var_or_stop("FREESURFER_HOME")?;
            let (_, text) = self.sh.cat(&format!("{home}/build-stamp.txt"));
            let _ = self.sh.out.write_all(&text);
            return Err(0);
        }
        for a in &input {
            self.sh.check_name("the argument", a);
        }
        self.sh.env.set("FS_RECON_VERSION", version);
        self.defaults()?;
        self.parse()?;
        // the programs of the steps get the call's own thread count (-openmp, -parallel; 1 without)
        let threads = self.sh.var("OMP_NUM_THREADS");
        self.sh.threads = threads
            .and_then(|t| t.parse().ok())
            .filter(|&t| t > 0)
            .unwrap_or(1);
        if self.v.on("DoSBatch") {
            return self.submit();
        }
        if self.sh.var("FS_ALLOW_FILLED_EDIT").is_none() {
            self.sh.env.set("FS_ALLOW_FILLED_EDIT", "1");
        }
        self.full_names();
        let records = match self.sh.var("SUBJECTS_DIR") {
            Some(s) => format!("{s}/{}/scripts", self.v.text("subjid")),
            None if self.sh.reproduce() => {
                return self.sh.stop("SUBJECTS_DIR: Undefined variable.");
            }
            None => String::new(),
        };
        self.v
            .one("ErrorFile", format!("{records}/recon-all.error"));
        if self.v.words("DoneFile").is_empty() {
            self.v.one("DoneFile", format!("{records}/recon-all.done"));
        }
        if self.v.on("SkipDone")
            && self.sh.exists(&self.v.text("DoneFile"))
            && !self.sh.exists(&self.v.text("ErrorFile"))
        {
            let subject = self.v.text("subjid");
            self.sh.say(&format!(
                "Skipping {subject} because --skip-done specified and done file exists and error file does not exist"
            ));
            return Err(0);
        }
        self.check_params()
    }

    /// `-sbatch`: the same call given to the cluster's queue.
    fn submit(&mut self) -> Flow {
        let Some(account) = self.sh.var("FS_SBATCH_ACCOUNT") else {
            raw(
                self.sh,
                "ERROR: no sbatch account name. set environment variable FS_SBATCH_ACCOUNT to \
                 accountname\n       or specify with -sbatch-account accountname\n",
            );
            return Err(1);
        };
        if self.v.words("SBjobname").is_empty() {
            let s = self.v.words("subjid").to_vec();
            self.v.put("SBjobname", s);
        }
        let job = self.v.text("SBjobname");
        let subjects = self.sh.var_or_stop("SUBJECTS_DIR")?;
        self.sh.mkdir_p(&format!("{subjects}/sbatch"));
        let tm = larmorx_freesurfer_core::ctime::localtime(
            &self.sh.env,
            larmorx_freesurfer_core::ctime::now(),
        );
        // (FS-2300: the script's `%Y.%m.%H.%M` leaves the day out)
        let reproduce = self.sh.reproduce();
        let day = if reproduce {
            String::new()
        } else {
            format!("{:02}.", tm.mday)
        };
        let dt = format!(
            "{}.{:02}.{day}{:02}.{:02}",
            tm.year + 1900,
            tm.mon + 1,
            tm.hour,
            tm.min
        );
        let how = if reproduce {
            "without the day, and the job runs FreeSurfer's script, as in FreeSurfer"
        } else {
            "with the day too (FreeSurfer leaves it out: a later day's job of the same minute writes over it), and the job runs larmorx's recon-all"
        };
        self.sh.notice(
            &FS_2300,
            format!("recon-all: -sbatch: the job's log is named {how}"),
        );
        let mut cmd = vec![
            "sbatch".to_owned(),
            format!("--partition={}", self.v.text("SBpartition")),
            "--nodes=1".to_owned(),
            "--time=2-0".to_owned(),
            "--ntasks-per-node=1".to_owned(),
            format!(
                "--cpus-per-task={}",
                self.sh.var("OMP_NUM_THREADS").unwrap_or_default()
            ),
            format!("--account={account}"),
            format!("--job-name={job}"),
            format!("--output={subjects}/sbatch/sbatch.{job}.{dt}"),
        ];
        let call = [self.input.as_slice(), &["-no-sbatch".to_owned()]].concat();
        if reproduce {
            cmd.push(self.own_name());
            cmd.extend(call);
        } else {
            cmd.push(format!("--wrap={}", own_command(&call)));
        }
        self.sh.echo(&cmd);
        match crate::common::external(self.sh, &cmd[0])
            .args(&cmd[1..])
            .output()
        {
            Ok(o) => {
                let _ = self.sh.out.write_all(&o.stdout);
                let _ = self.sh.err.write_all(&o.stderr);
                Err(o.status.code().unwrap_or(1) as u8)
            }
            Err(_) => self.sh.stop("sbatch: Command not found."),
        }
    }

    /// `echo "line" |& tee -a $A |& tee -a $B` (`to`: the variables' names, blanks between them): the
    /// line on standard output and at the end of each file; a variable without a name adds nothing.
    pub(crate) fn log(&mut self, to: &str, line: &str) {
        let b = self.sh.echo_bytes(&[line.to_owned()]);
        self.log_bytes(to, &b);
    }

    /// The same for a text of its own (new lines and all).
    pub(crate) fn log_text(&mut self, to: &str, text: &str) {
        self.log_bytes(to, text.as_bytes());
    }

    /// `echo "\n <command> \n" |& tee -a ...`.
    pub(crate) fn log_command(&mut self, to: &str, line: &str) {
        let b = self.sh.echo_bytes(&[line.to_owned()]);
        let line = String::from_utf8_lossy(&b).into_owned();
        let line = line.strip_suffix('\n').unwrap_or(&line);
        self.log_text(to, &format!("\n {line} \n\n"));
    }

    fn log_bytes(&mut self, to: &str, b: &[u8]) {
        let _ = self.sh.out.write_all(b);
        for name in to.split(' ') {
            if let Err((file, why)) = self.add(name, b) {
                let _ = writeln!(self.sh.err, "tee: {file}: {why}");
            }
        }
    }

    /// `... >> $NAME`.
    pub(crate) fn append(&mut self, name: &str, text: &str) -> Flow {
        match self.add(name, text.as_bytes()) {
            Ok(()) => Ok(()),
            Err((file, why)) => self.sh.stop(&format!("{file}: {why}.")),
        }
    }

    /// Adds `b` to the file the variable names.
    pub(crate) fn add(&mut self, name: &str, b: &[u8]) -> Result<(), (String, String)> {
        let Some(file) = self
            .v
            .has(name)
            .then(|| self.v.words(name).first().cloned())
            .flatten()
        else {
            return Ok(());
        };
        if file == "/dev/null" {
            return Ok(());
        }
        if file == "/dev/stdout" {
            let _ = self.sh.out.write_all(b);
            return Ok(());
        }
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(self.sh.path(&file))
            .and_then(|mut f| f.write_all(b))
            .map_err(|e| (file, larmorx_freesurfer_volumes::script::reason(&e)))
    }

    /// Runs a program in this process with its two streams in one ([`crate::runner`]).
    pub(crate) fn run_here(&mut self, prog: &str, args: &[String]) -> (u8, Vec<u8>) {
        crate::runner::output(self.sh, prog, args)
    }
}

#[cfg(test)]
mod tests {
    use super::own_command;

    /// The line of the queue's job: larmorx's own program, each word one word of a Unix shell.
    #[test]
    fn the_jobs_line() {
        let args = ["-s", "tp1", "-i", "/a b/it's.nii", "-openmp", "8", ""];
        let line = own_command(&args.map(str::to_owned));
        let end = r" freesurfer recon-all -s tp1 -i '/a b/it'\''s.nii' -openmp 8 ''";
        assert!(line.ends_with(end), "{line}");
    }
}
