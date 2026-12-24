// SPDX-License-Identifier: Apache-2.0
//! `wb_command`'s command line (`specs/wb-command.md`): `larmorx workbench wb_command -<command> ...`.

pub mod commands;
mod globals;
pub mod grammar;
mod run;
mod unicode;

use std::io::Write;
use std::path::PathBuf;

use larmorx_core::cli::{Overrides, omp_num_threads};
use larmorx_core::defects::{self, UpstreamDefects};

use crate::nifti_out::Stored;
use crate::report::{Failure, Report};
use commands::COMMANDS;
use globals::{Globals, INFORMATION};
use grammar::{Arguments, help, hints};
use run::Run;

/// The programs of `larmorx workbench`.
pub const TOOLS: &[&str] = &["wb_command"];

/// Commands that the replica has and the clean room gets later.
const LATER: [&str; 1] = ["-volume-to-surface-mapping"];

/// The status of every failure.
pub const FAILED: u8 = 255;

/// How a run is set up, besides its arguments.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// The folder relative names start in; `None`: the process's.
    pub dir: Option<PathBuf>,
    /// 0: every logical CPU. No result depends on it.
    pub n_threads: usize,
    pub upstream_defects: UpstreamDefects,
}

/// Runs `tool` for the `larmorx` program: the settings from larmorx's own options, else the environment.
pub fn run_given(
    tool: &str,
    args: &[String],
    given: &Overrides,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<u8> {
    if tool != "wb_command" {
        return None;
    }
    let settings = Settings {
        dir: None,
        n_threads: given
            .n_threads_or(|| omp_num_threads(std::env::var("OMP_NUM_THREADS").ok().as_deref())),
        upstream_defects: match given.upstream_defects() {
            Ok(mode) => mode,
            Err(e) => {
                let _ = writeln!(err, "error: {e}");
                return Some(defects::EXIT_BAD_MODE);
            }
        },
    };
    Some(run(args, &settings, out, err))
}

/// Runs `wb_command` with these arguments (without the program's name): its exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut run = Run::new(
        Report::new(settings.upstream_defects),
        settings.dir.clone(),
        err,
    );
    let done = operation(args, settings, &mut run, out);
    run.say();
    let code = match done {
        Ok(()) => 0,
        Err(Failure(text)) => {
            let _ = write!(
                run.err,
                "\nWhile running:\n{}\n\nERROR: {text}\n\n",
                command_line(args)
            );
            FAILED
        }
    };
    run.report.notices.print(run.err);
    code
}

/// The command line as it can be typed again.
fn command_line(args: &[String]) -> String {
    let mut out = String::from("wb_command");
    for a in args {
        out.push(' ');
        if a.contains([
            ' ', '$', '(', ')', ';', '&', '<', '>', '"', '`', '*', '?', '{', '|',
        ]) {
            out.push_str(&format!("'{}'", a.replace('\'', "'\\''")));
        } else {
            out.push_str(&a.replace('\'', "\\'"));
        }
    }
    out
}

fn operation(
    args: &[String],
    settings: &Settings,
    run: &mut Run,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    if args.first().is_some_and(|a| a == "-completion") {
        let _ = writeln!(out, "{}", completion(&args[1..]));
        return Ok(());
    }
    let mut rest: Vec<String> = args.to_vec();
    let globals = Globals::take(&mut rest, run)?;
    let changed = unicode::Rewriting::new(&rest, run);
    let Some(first) = changed.args.first() else {
        let _ = out.write_all(globals::help().as_bytes());
        return Ok(());
    };
    let switch = first.switch.clone();
    if let Some((_, text)) = INFORMATION.iter().find(|(s, _)| *s == switch) {
        let _ = out.write_all(text().as_bytes());
        return Ok(());
    }
    if !switch.is_ascii() {
        return Err(Failure(format!(
            "found non-ascii character in operation switch '{switch}', but one that is not recognized as a dash/hyphen/minus"
        )));
    }
    let alone = changed.args.len() == 1;
    let Some((command, action)) = COMMANDS.iter().find(|(c, _)| c.switch == switch) else {
        if LATER.contains(&switch.as_str()) {
            return Err(Failure(format!(
                "larmorx's clean room of wb_command does not have {switch} yet. The replica has it: pip install larmorx-gpl, or install larmorx[all]"
            )));
        }
        if !alone {
            return Err(Failure(format!("Command \"{switch}\" not found.")));
        }
        let alike: String = COMMANDS
            .iter()
            .filter(|(c, _)| c.switch.starts_with(&switch))
            .map(|(c, _)| format!("{}  {}\n", c.switch, c.title))
            .collect();
        if alike.is_empty() {
            return Err(Failure(format!(
                "the switch '{switch}' does not match any processing commands"
            )));
        }
        let _ = out.write_all(alike.as_bytes());
        return Ok(());
    };
    if alone {
        let _ = out.write_all(help(command).as_bytes());
        return Ok(());
    }
    let mut arguments = Arguments::new(&changed.args[1..]);
    let given = arguments.command(command);
    changed.say(&arguments.switches, run);
    run.given = given.map_err(Failure)?;
    if !globals.no_provenance {
        run.provenance = Some(command_line(args));
    }
    run.n_threads = settings.n_threads;
    run.stored = Stored {
        datatype: globals.datatype,
        range: globals.range,
    };
    run.read_ahead(command)?;
    action(run)
}

/// The line a shell's completion is given for the arguments so far.
fn completion(args: &[String]) -> String {
    let mut rest = args.to_vec();
    let extended = rest.first().is_none_or(|a| a != "-noextglob");
    if !extended {
        rest.remove(0);
    }
    let left = match globals::due(&mut rest) {
        Ok(left) => left,
        Err(hint) => return hint,
    };
    let mut words = left.join("\\ ");
    let mut more = Vec::new();
    match rest.first() {
        None => {
            for s in INFORMATION
                .iter()
                .map(|i| i.0)
                .chain(COMMANDS.iter().map(|(c, _)| c.switch))
            {
                words.push_str("\\ ");
                words.push_str(s);
            }
        }
        Some(switch) => {
            if let Some((command, _)) = COMMANDS.iter().find(|(c, _)| c.switch == switch) {
                more = hints(command, &rest[1..], extended);
            }
        }
    }
    let mut out = Vec::new();
    if !words.is_empty() {
        out.push(format!("wordlist {words}"));
    }
    out.extend(more);
    out.join(" ")
}
