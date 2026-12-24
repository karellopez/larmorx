// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `wb_command` itself (`CommandOperationManager`, `wb_command.cxx`): the global options, the
//! information options, the choice of the command, its error message and exit status, and the
//! completion hints of `-completion`.

use std::io::Write;

use crate::commands::{COMMANDS, Command, Globals};
use crate::error::Error;
use crate::log::{LEVELS, Log};
use crate::params::{self, Arguments, fix_hyphens, log_other_characters};
use crate::qt::number::to_f64;
use crate::{EXIT_FAILURE, Env, WORKBENCH_VERSION};

/// The SIMD kinds `-simd` takes; they concern correlations only, which no command here computes.
const SIMD: &[&str] = &[
    "NAIVE",
    "SSE2",
    "AVX",
    "AVXFMA",
    "AVX512",
    "AVX512FMA",
    "AUTO",
];

/// The commit of the release these commands reproduce, and its date.
const COMMIT: &str = "01164ffa47f2778088bd6ff472ec9cd9a57f5b42";
const COMMIT_DATE: &str = "2026-07-13 18:19:49 -0500";

/// The NIfTI data types by the names of `-nifti-output-datatype`, with their codes.
const NIFTI_TYPES: &[(&str, i16)] = &[
    ("INT8", 256),
    ("UINT8", 2),
    ("INT16", 4),
    ("UINT16", 512),
    ("INT32", 8),
    ("UINT32", 768),
    ("INT64", 1024),
    ("UINT64", 1280),
    ("FLOAT32", 16),
    ("FLOAT64", 64),
    ("FLOAT128", 1536),
];

/// What the program says of itself: `-version`'s lines and the outputs' `ProgramProvenance`.
/// larmorx says that it is larmorx; `Version` is the Workbench version whose results these are.
pub fn version_lines() -> Vec<String> {
    vec![
        format!(
            "larmorx-gpl {}, a port of Connectome Workbench's wb_command",
            env!("CARGO_PKG_VERSION").replacen("-rc.", "rc", 1)
        ),
        "Type: Command Line Application".to_owned(),
        format!("Version: {WORKBENCH_VERSION}"),
        format!("Commit: {COMMIT}"),
        format!("Commit Date: {COMMIT_DATE}"),
        format!("Operating System: {}", operating_system()),
    ]
}

fn operating_system() -> &'static str {
    if cfg!(target_os = "macos") {
        "Apple OSX"
    } else if cfg!(windows) {
        "Windows"
    } else {
        "Linux"
    }
}

/// The command line as Workbench writes it into errors and provenance: arguments the shell would
/// read otherwise stand in single quotes.
pub fn command_line(args: &[String]) -> String {
    let quoted = |s: &str| {
        if s.contains([
            ' ', '$', '(', ')', ';', '&', '<', '>', '"', '`', '*', '?', '{', '|',
        ]) {
            format!("'{}'", s.replace('\'', "'\\''"))
        } else {
            s.replace('\'', "\\'")
        }
    };
    let mut line = "wb_command".to_owned();
    for a in args {
        line.push(' ');
        line.push_str(&quoted(a));
    }
    line
}

/// Runs a command line; see [`crate::run`].
pub fn run(args: &[String], env: &Env, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if args.first().is_some_and(|a| a == "-completion") {
        let hints = completion(&args[1..]);
        return u8::from(writeln!(out, "{hints}").is_err());
    }
    let mut log = Log::new(err, env.mode);
    let line = command_line(args);
    let result = dispatch(args, &line, env, out, &mut log);
    let status = match result {
        Ok(()) => 0,
        Err(e) => {
            let _ = log.write_err(&format!("\nWhile running:\n{line}\n\nERROR: {e}\n\n"));
            EXIT_FAILURE
        }
    };
    log.print_notices();
    status
}

/// Finds a global option, takes it and its arguments out of the list, and returns the arguments of
/// its last occurrence (`getGlobalOption`).
fn global_option(
    arguments: &mut Arguments,
    option: &str,
    count: usize,
    mut log: Option<&mut Log<'_>>,
) -> Result<Option<Vec<String>>, usize> {
    let start = arguments.index();
    let mut found = None;
    while let Ok(raw) = arguments.next("global option") {
        let (fixed, replaced, others) = fix_hyphens(&raw);
        if let Some(log) = &mut log {
            log_other_characters(log, &others);
        }
        if fixed != option {
            continue;
        }
        if let Some(log) = &mut log {
            if replaced {
                log.warning(&format!(
                    "replaced non-ascii hyphen/dash characters in global option '{raw}' with \
                     ascii '-'"
                ));
            }
            if found.is_some() {
                log.info(&format!(
                    "global option '{option}' specified multiple times"
                ));
            }
        }
        let mut values = Vec::with_capacity(count);
        while values.len() < count {
            match arguments.next("global option argument") {
                Ok(v) => values.push(v),
                Err(_) => return Err(values.len()),
            }
        }
        arguments.remove_last(count + 1);
        found = Some(values);
    }
    arguments.set_index(start);
    Ok(found)
}

fn globals(arguments: &mut Arguments, log: &mut Log<'_>) -> Result<Globals, Error> {
    let mut take = |option: &str, count: usize, log: &mut Log<'_>| {
        global_option(arguments, option, count, Some(log))
            .map_err(|n| Error::new(format!("missing argument #{} to global option ", n + 1)))
    };
    let mut g = Globals {
        provenance: take("-disable-provenance", 0, log)?.is_none(),
        ..Globals::default()
    };
    if let Some(v) = take("-logging", 1, log)?
        && !log.set_level(&v[0])
    {
        return Err(Error::new(format!(
            "unrecognized logging level: '{}'",
            v[0]
        )));
    }
    if let Some(v) = take("-simd", 1, log)?
        && !SIMD.contains(&v[0].as_str())
    {
        return Err(Error::new(format!("unrecognized SIMD type: '{}'", v[0])));
    }
    let data_type = |v: &[String]| {
        NIFTI_TYPES
            .iter()
            .find(|(n, _)| *n == v[0])
            .map(|&(_, code)| code)
            .ok_or_else(|| Error::new(format!("Unrecognized nifti datatype: '{}'", v[0])))
    };
    let range = |v: &[String], option: &str| -> Result<(f64, f64), Error> {
        let number = |s: &String| {
            to_f64(s).ok_or_else(|| Error::new(format!("non-numeric option to {option}: '{s}'")))
        };
        Ok((number(&v[0])?, number(&v[1])?))
    };
    if let Some(v) = take("-nifti-output-datatype", 1, log)? {
        g.volume_type = data_type(&v)?;
    }
    if let Some(v) = take("-nifti-output-range", 2, log)? {
        g.volume_range = Some(range(&v, "-nifti-output-range")?);
    }
    // the CIFTI options are checked as Workbench checks them; no command here writes CIFTI
    if let Some(v) = take("-cifti-output-datatype", 1, log)? {
        data_type(&v)?;
    }
    if let Some(v) = take("-cifti-output-range", 2, log)? {
        range(&v, "-cifti-output-range")?;
    }
    take("-cifti-read-memory", 0, log)?;
    Ok(g)
}

fn dispatch(
    args: &[String],
    line: &str,
    env: &Env,
    out: &mut dyn Write,
    log: &mut Log<'_>,
) -> Result<(), Error> {
    let mut arguments = Arguments::new(args.to_vec());
    let globals = globals(&mut arguments, log)?;
    let mut print = |text: &str| {
        out.write_all(text.as_bytes())
            .map_err(|e| Error::new(format!("standard output: {e}")))
    };
    if !arguments.has_next() {
        return print(&help());
    }
    let raw = arguments.next("Command Name")?;
    let (switch, replaced, others) = fix_hyphens(&raw);
    log_other_characters(log, &others);
    if !others.is_empty() {
        return Err(Error::new(format!(
            "found non-ascii character in operation switch '{raw}', but one that is not \
             recognized as a dash/hyphen/minus"
        )));
    }
    if replaced {
        log.warning(&format!(
            "replaced non-ascii hyphen/dash characters in operation switch '{raw}' with ascii '-'"
        ));
    }
    match switch.as_str() {
        "-help" => return print(&help()),
        "-arguments-help" => return print(include_str!("text/arguments-help.txt")),
        "-global-options" => return print(include_str!("text/global-options.txt")),
        "-cifti-help" => return print(include_str!("text/cifti-help.txt")),
        "-gifti-help" => return print(include_str!("text/gifti-help.txt")),
        "-volume-help" => return print(include_str!("text/volume-help.txt")),
        "-parallel-help" => return print(include_str!("text/parallel-help.txt")),
        "-version" => return print(&(version_lines().join("\n") + "\n")),
        "-list-commands" => return print(&list(&sorted())),
        "-list-deprecated-commands" => return Ok(()),
        "-all-commands-help" => {
            for c in sorted() {
                print(&format!("{}\n{}\n\n", c.switch, command_help(c)))?;
            }
            return Ok(());
        }
        _ => {}
    }
    let Some(command) = COMMANDS.iter().find(|c| c.switch == switch) else {
        if arguments.has_next() {
            return Err(Error::new(format!("Command \"{switch}\" not found.")));
        }
        let matching: Vec<&Command> = sorted()
            .into_iter()
            .filter(|c| c.switch.starts_with(&switch))
            .collect();
        if matching.is_empty() {
            return Err(Error::new(format!(
                "the switch '{switch}' does not match any processing commands"
            )));
        }
        return print(&list(&matching));
    };
    if !arguments.has_next() {
        return print(&format!("{}\n", command_help(command)));
    }
    crate::commands::execute(command, &mut arguments, line, &globals, env, log)
}

fn help() -> String {
    format!(
        "Version: {WORKBENCH_VERSION}\nCommit Date: {COMMIT_DATE}\nOperating System: {}\n\n{}",
        operating_system(),
        include_str!("text/help.txt")
    )
}

fn sorted() -> Vec<&'static Command> {
    let mut all: Vec<&Command> = COMMANDS.iter().collect();
    all.sort_by_key(|c| c.switch);
    all
}

fn list(commands: &[&Command]) -> String {
    let width = commands.iter().map(|c| c.switch.len()).max().unwrap_or(0) + 2;
    commands
        .iter()
        .map(|c| format!("{:width$}{}\n", c.switch, c.short))
        .collect()
}

fn command_help(c: &Command) -> String {
    params::help(c.switch, c.short, &(c.level)(), c.prose)
}

/// `-completion`: hints for a shell's completion of the arguments so far.
fn completion(args: &[String]) -> String {
    let (args, extended) = match args.first() {
        Some(a) if a == "-noextglob" => (&args[1..], false),
        _ => (args, true),
    };
    let mut arguments = Arguments::new(args.to_vec());
    let types = "wordlist INT8\\ UINT8\\ INT16\\ UINT16\\ INT32\\ UINT32\\ INT64\\ UINT64\\ \
                 FLOAT32\\ FLOAT64\\ FLOAT128";
    let levels: Vec<&str> = LEVELS.iter().map(|(n, _)| *n).collect();
    let options = [
        ("-disable-provenance", 0, String::new()),
        ("-logging", 1, format!("wordlist {}", levels.join("\\ "))),
        ("-simd", 1, format!("wordlist {}", SIMD.join("\\ "))),
        ("-cifti-output-datatype", 1, types.to_owned()),
        ("-cifti-output-range", 2, String::new()),
        ("-nifti-output-datatype", 1, types.to_owned()),
        ("-nifti-output-range", 2, String::new()),
        ("-cifti-read-memory", 0, String::new()),
    ];
    for (option, count, hint) in &options {
        if global_option(&mut arguments, option, *count, None).is_err() {
            return hint.clone();
        }
    }
    let names: Vec<&str> = options.iter().map(|(n, _, _)| *n).collect();
    let mut hints = format!("wordlist {}", names.join("\\ "));
    let Ok(raw) = arguments.next("Command Name") else {
        for s in [
            "-help",
            "-arguments-help",
            "-global-options",
            "-parallel-help",
            "-cifti-help",
            "-gifti-help",
            "-volume-help",
            "-version",
            "-list-commands",
            "-list-deprecated-commands",
            "-all-commands-help",
        ]
        .into_iter()
        .chain(COMMANDS.iter().map(|c| c.switch))
        {
            hints.push_str("\\ ");
            hints.push_str(s);
        }
        return hints;
    };
    let switch = fix_hyphens(&raw).0;
    if let Some(c) = COMMANDS.iter().find(|c| c.switch == switch) {
        let more = params::completion(&(c.level)(), &mut arguments, extended);
        if !more.is_empty() {
            hints.push(' ');
            hints.push_str(&more);
        }
    }
    hints
}
