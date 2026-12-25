// SPDX-License-Identifier: Apache-2.0
//! The options every command takes, and the words that ask for information instead of a command
//! (`specs/wb-command.md` §2).

use super::commands::COMMANDS;
use super::grammar::{folded, help as command_help};
use super::run::Run;
use super::unicode::seen;
use crate::numbers::to_f64;
use crate::report::{Failure, Level};

/// The global options in the order they are looked for: their arguments and what they mean.
const OPTIONS: [(&str, &[&str], &str); 8] = [
    (
        "-disable-provenance",
        &[],
        "the outputs do not say how they were made",
    ),
    (
        "-logging",
        &["level"],
        "which messages are printed: SEVERE, WARNING, INFO (the default), CONFIG, FINE, FINER, FINEST, ALL or OFF",
    ),
    (
        "-simd",
        &["type"],
        "checked, without effect on the commands larmorx has",
    ),
    (
        "-cifti-output-datatype",
        &["type"],
        "checked, without effect on the commands larmorx has",
    ),
    (
        "-cifti-output-range",
        &["min", "max"],
        "checked, without effect on the commands larmorx has",
    ),
    (
        "-nifti-output-datatype",
        &["type"],
        "the type volumes are written in (FLOAT32 without it)",
    ),
    (
        "-nifti-output-range",
        &["min", "max"],
        "the range volumes are scaled to hold",
    ),
    (
        "-cifti-read-memory",
        &[],
        "without effect on the commands larmorx has",
    ),
];

const LEVELS: [(&str, Option<Level>); 9] = [
    ("SEVERE", Some(Level::Severe)),
    ("WARNING", Some(Level::Warning)),
    ("INFO", Some(Level::Info)),
    ("CONFIG", Some(Level::Config)),
    ("FINE", Some(Level::Fine)),
    ("FINER", Some(Level::Finer)),
    ("FINEST", Some(Level::Finest)),
    ("ALL", Some(Level::Finest)),
    ("OFF", None),
];

const VECTORS: [&str; 7] = [
    "NAIVE",
    "SSE2",
    "AVX",
    "AVXFMA",
    "AVX512",
    "AVX512FMA",
    "AUTO",
];

/// The types a volume can be written in.
const DATATYPES: [&str; 11] = [
    "INT8", "UINT8", "INT16", "UINT16", "INT32", "UINT32", "INT64", "UINT64", "FLOAT32", "FLOAT64",
    "FLOAT128",
];

/// What the global options say.
#[derive(Clone, Debug, Default)]
pub struct Globals {
    pub no_provenance: bool,
    /// The type volumes are written in.
    pub datatype: Option<&'static str>,
    /// The range volumes are scaled to hold.
    pub range: Option<(f64, f64)>,
}

impl Globals {
    /// Takes the global options and their arguments out of `args`.
    pub fn take(args: &mut Vec<String>, run: &mut Run) -> Result<Globals, Failure> {
        let mut out = Globals::default();
        for (name, params, _) in OPTIONS {
            let mut last: Option<Vec<String>> = None;
            let mut i = 0;
            while i < args.len() {
                let (switch, codes) = seen(&args[i]);
                codes.into_iter().for_each(|c| run.report.info(c));
                if switch != name {
                    i += 1;
                    continue;
                }
                if switch != args[i] {
                    run.report.warn(format!(
                        "replaced non-ascii hyphen/dash characters in global option '{}' with ascii '-'",
                        args[i]
                    ));
                }
                if last.is_some() {
                    run.report
                        .info(format!("global option '{name}' specified multiple times"));
                }
                let there = args.len() - i - 1;
                if there < params.len() {
                    return Err(Failure(format!(
                        "missing argument #{} to global option ",
                        there + 1
                    )));
                }
                last = Some(args.drain(i..=i + params.len()).skip(1).collect());
            }
            run.say();
            if let Some(given) = last {
                out.apply(name, &given, run).map_err(Failure)?;
            }
        }
        Ok(out)
    }

    fn apply(&mut self, name: &str, given: &[String], run: &mut Run) -> Result<(), String> {
        let datatype = |t: &str| {
            let found = DATATYPES.iter().find(|d| **d == t).copied();
            found.ok_or_else(|| format!("Unrecognized nifti datatype: '{t}'"))
        };
        let range = || {
            let one = |t: &String| {
                to_f64(t).ok_or_else(|| format!("non-numeric option to {name}: '{t}'"))
            };
            Ok::<_, String>((one(&given[0])?, one(&given[1])?))
        };
        match name {
            "-disable-provenance" => self.no_provenance = true,
            "-logging" => {
                let level = LEVELS.iter().find(|l| l.0 == given[0]);
                run.least = level
                    .ok_or_else(|| format!("unrecognized logging level: '{}'", given[0]))?
                    .1;
            }
            "-simd" if !VECTORS.contains(&given[0].as_str()) => {
                return Err(format!("unrecognized SIMD type: '{}'", given[0]));
            }
            "-cifti-output-datatype" => drop(datatype(&given[0])?),
            "-nifti-output-datatype" => self.datatype = Some(datatype(&given[0])?),
            "-cifti-output-range" => drop(range()?),
            "-nifti-output-range" => self.range = Some(range()?),
            _ => {}
        }
        Ok(())
    }
}

/// Takes the global options out of a line that is not finished: the names of those not given yet; or,
/// when one still waits for its argument, what a shell may offer for that.
pub fn due(args: &mut Vec<String>) -> Result<Vec<&'static str>, String> {
    let mut left = Vec::new();
    for (name, params, _) in OPTIONS {
        let mut found = false;
        while let Some(i) = args.iter().position(|a| a == name) {
            found = true;
            if args.len() - i - 1 < params.len() {
                return Err(match params[0] {
                    "level" => format!("wordlist {}", LEVELS.map(|l| l.0).join("\\ ")),
                    "type" if name == "-simd" => format!("wordlist {}", VECTORS.join("\\ ")),
                    "type" => format!("wordlist {}", DATATYPES.join("\\ ")),
                    _ => String::new(),
                });
            }
            args.drain(i..=i + params.len());
        }
        if !found {
            left.push(name);
        }
    }
    Ok(left)
}

/// A word and the text it asks for.
pub type Text = (&'static str, fn() -> String);

/// What asks for a text instead of a command.
pub const INFORMATION: [Text; 11] = [
    ("-help", help),
    ("-arguments-help", arguments_help),
    ("-global-options", global_help),
    ("-parallel-help", parallel_help),
    ("-cifti-help", cifti_help),
    ("-gifti-help", gifti_help),
    ("-volume-help", volume_help),
    ("-version", version),
    ("-list-commands", list),
    ("-list-deprecated-commands", deprecated),
    ("-all-commands-help", all),
];

/// A help text: paragraphs in lines of a readable length.
fn text(paragraphs: &str) -> String {
    folded(paragraphs, "   ") + "\n"
}

pub fn help() -> String {
    let mut out = text(
        "wb_command -<command> <arguments>: Connectome Workbench's commands that fMRIPrep runs, written anew in larmorx (version 2.2.1's behaviour).\n\nA command without arguments prints its help.",
    );
    out.push('\n');
    for (switch, what) in [
        ("-help", "this text"),
        ("-arguments-help", "how arguments are written"),
        ("-global-options", "options every command takes"),
        ("-parallel-help", "threads"),
        ("-cifti-help", "CIFTI files"),
        ("-gifti-help", "GIFTI files: surfaces and metrics"),
        ("-volume-help", "volumes"),
        ("-version", "the version"),
        ("-list-commands", "the commands"),
        ("-all-commands-help", "the commands' helps"),
    ] {
        out.push_str(&format!("   {switch:<20} {what}\n"));
    }
    out
}

fn arguments_help() -> String {
    text(
        "A command has parameters in a fixed order, <like-this>, inputs before outputs, and options, [-like-this], with parameters of their own that follow them at once. An option may stand before, between or behind the parameters.\n\nA file whose name begins with a dash is given as ./-name. A number may be negative.",
    )
}

fn global_help() -> String {
    let mut out = String::from("Options every command takes, anywhere on the line:\n");
    for (name, params, what) in OPTIONS {
        let params: String = params.iter().map(|p| format!(" <{p}>")).collect();
        out.push_str(&format!(
            "\n   {name}{params}\n{}\n",
            folded(what, "      ")
        ));
    }
    out
}

fn parallel_help() -> String {
    text(
        "Commands run on every processor there is, or on as many threads as OMP_NUM_THREADS or larmorx's own option --n-threads (before the family: larmorx --n-threads 4 workbench wb_command ...) says. The result does not depend on it.",
    )
}

fn cifti_help() -> String {
    text(
        "CIFTI files hold values of surfaces and volumes together. The commands larmorx has do not read or write them.",
    )
}

fn gifti_help() -> String {
    text(
        "A surface (*.surf.gii) has vertices, in millimetres, and the triangles between them. A metric (*.func.gii, *.shape.gii) has a value for each vertex, in one column for each map. Both say which part of the brain they are of (AnatomicalStructurePrimary).",
    )
}

fn volume_help() -> String {
    text(
        "Volumes are NIfTI files (*.nii.gz, *.nii), versions 1 and 2. Outputs are compressed when their name ends in .gz.",
    )
}

fn version() -> String {
    format!(
        "larmorx {}, the clean room of Connectome Workbench's wb_command\nVersion: 2.2.1 (the behaviour it follows)\n",
        env!("CARGO_PKG_VERSION")
    )
}

fn list() -> String {
    COMMANDS
        .iter()
        .map(|(c, _)| format!("{:<45} {}\n", c.switch, c.title))
        .collect()
}

fn deprecated() -> String {
    String::from("no command larmorx has is deprecated\n")
}

fn all() -> String {
    let texts: Vec<String> = COMMANDS.iter().map(|(c, _)| command_help(c)).collect();
    texts.join("\n")
}
