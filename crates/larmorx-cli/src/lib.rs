// SPDX-License-Identifier: Apache-2.0
//! The `larmorx` multicall command line (alias `lx`), PLAN.md §4 item 3.
//!
//! Usage is `larmorx [--n-threads N] [--implementation auto|replica|clean-room]
//! [--upstream-defects fix|reproduce] <family> <tool> [original arguments]`, where each tool
//! accepts the argument syntax of the program it replaces. larmorx's own options ([`Globals`],
//! the Python API's `n_threads`, `implementation` and `upstream_defects`; the user's decision of
//! 2026-11-11) stand between `larmorx` and the family, so they never clash with an original's
//! options; each one given wins over the environment variable it replaces, which keeps working
//! (`OMP_NUM_THREADS` and ITK's thread variables, `LARMORX_IMPLEMENTATION`,
//! `LARMORX_UPSTREAM_DEFECTS`). They reach the tools explicitly
//! ([`larmorx_core::cli::Overrides`], the families' settings tables, a replica program's child
//! environment): the process environment is never changed. Parsing lives here, once, and is
//! shared by the standalone binaries and the Python console scripts (through `larmorx._core`).
//!
//! Tools with a bit-exact replica run it by default: built in (AFNI's programs, in this
//! process), or as the program of its own package when that is found (`larmorx-nc`,
//! `larmorx-gpl`), else the clean-room original ([`replica`], `docs/licensing.md`); a tool with a
//! replica only (Workbench's wb_command, 2026-12-23) says how to install it.
#![forbid(unsafe_code)]

pub mod freesurfer;
pub mod recon;
pub mod replica;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub use larmorx_ants::cli::{FileLoader, TransformLoader};
use larmorx_core::cli::Overrides;
use larmorx_core::defects::UpstreamDefects;
use larmorx_core::math::Rounding;
use larmorx_core::personal::PersonalDetails;

use replica::Implementation;

/// larmorx's own options: `larmorx [--n-threads N] [--implementation NAME] [--upstream-defects
/// MODE] <family> ...`, between the program's name and the family, with the Python API's names
/// and values (the user's decision of 2026-11-11). `None` where an option was not given: the
/// environment variable it replaces decides, as before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Globals {
    /// `--n-threads N`: every tool's thread count, 0 every logical CPU (the default); replaces
    /// `OMP_NUM_THREADS` (the ANTs programs: `NSLOTS`, `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS`).
    pub n_threads: Option<usize>,
    /// `--implementation auto|replica|clean-room` (`original`, the old spelling of
    /// `clean-room`, accepted); replaces `LARMORX_IMPLEMENTATION`.
    pub implementation: Option<Implementation>,
    /// `--upstream-defects fix|reproduce` (D13); replaces `LARMORX_UPSTREAM_DEFECTS`.
    pub upstream_defects: Option<UpstreamDefects>,
    /// `--rounding auto|exact|original` ([`larmorx_core::math::Rounding`]); replaces
    /// `LARMORX_ROUNDING`. FreeSurfer's exact replicas, which larmorx-freesurfer runs, take
    /// `exact` and `original`; a run of anything else refuses them.
    pub rounding: Option<Rounding>,
    /// `--personal-details keep|remove` ([`larmorx_core::personal`]); replaces
    /// `LARMORX_PERSONAL_DETAILS`. The ANTs programs take `remove`; a run of anything else
    /// refuses it.
    pub personal_details: Option<PersonalDetails>,
}

/// larmorx's own options, in the order `--help` lists them ([`larmorx_core::cli::OPTIONS`]).
pub const GLOBAL_OPTIONS: [&str; 5] = larmorx_core::cli::OPTIONS;

impl Globals {
    /// `--rounding exact` or `original`, which only FreeSurfer's exact replicas take.
    fn exact_replicas_rounding(&self) -> Option<Rounding> {
        self.rounding.filter(|r| *r != Rounding::Auto)
    }

    /// What the tools' command lines receive: the thread count and D13's mode.
    pub fn overrides(&self) -> Overrides {
        Overrides {
            n_threads: self.n_threads,
            upstream_defects: self.upstream_defects,
            rounding: self.rounding,
            personal_details: self.personal_details,
        }
    }

    /// The changes these options make to the environment of a program run as a child process
    /// (a replica's program, sdcflows' BIDS app): a value to set, or `None` to remove the
    /// variable. `--n-threads 0` removes `OMP_NUM_THREADS` (every logical CPU).
    pub fn environment(&self) -> Vec<(&'static str, Option<String>)> {
        let mut env = self.overrides().environment();
        if let Some(i) = self.implementation {
            env.push((replica::IMPLEMENTATION_ENV, Some(i.name().to_owned())));
        }
        env
    }
}

/// Reads larmorx's own options at the start of `args` (the arguments after the program's
/// name): the options and how many arguments they took, or the message of a usage error (a
/// wrong or missing value, an option given twice). Each takes its value as the next argument
/// or after `=`. The parser is [`larmorx_core::cli::parse`], which the replica programs of the
/// other licence families share.
pub fn parse_globals(args: &[String]) -> Result<(Globals, usize), String> {
    let (given, k) = larmorx_core::cli::parse::<Implementation>(args)?;
    Ok((
        Globals {
            n_threads: given.n_threads,
            implementation: given.implementation,
            upstream_defects: given.upstream_defects,
            rounding: given.rounding,
            personal_details: given.personal_details,
        },
        k,
    ))
}

/// The usage line of the command line with larmorx's own options.
fn usage_line(prog: &str) -> String {
    format!(
        "Usage: {prog} [--n-threads N] [--implementation auto|replica|clean-room] \
         [--upstream-defects fix|reproduce] <family> <tool> [original arguments]"
    )
}

/// A usage error of larmorx's own options: `error: <message>`, the usage line, a pointer to
/// `--help`; exit [`EXIT_USAGE`].
fn usage_error(prog: &str, message: &str, err: &mut dyn Write) -> u8 {
    let written = writeln!(
        err,
        "error: {message}\n\n{}\nRun '{prog} --help' for usage.",
        usage_line(prog)
    );
    if written.is_ok() {
        EXIT_USAGE
    } else {
        EXIT_IO_ERROR
    }
}

/// A Python program of the command line (sdcflows' BIDS app, nipype's interface runner), as the
/// Python package's console script runs it before this parser sees the command
/// (`python/larmorx/cli/__init__.py`): its arguments, and the changes larmorx's own options make
/// to its environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PythonProgram {
    pub family: String,
    pub tool: String,
    /// The program's own arguments (after the tool's name).
    pub args: Vec<String>,
    /// [`Globals::environment`].
    pub environment: Vec<(&'static str, Option<String>)>,
}

/// `args` (program name first) when they name a Python program ([`PYTHON_PROGRAMS`]) after
/// larmorx's own options; `None` otherwise, and when the options are wrong (the command line
/// then reports the error).
pub fn python_program(args: &[String]) -> Option<PythonProgram> {
    let rest = args.get(1..)?;
    let (globals, k) = parse_globals(rest).ok()?;
    let (family, tool) = (rest.get(k)?, rest.get(k + 1)?);
    python_program_name(family, tool)?;
    Some(PythonProgram {
        family: family.clone(),
        tool: tool.clone(),
        args: rest[k + 2..].to_vec(),
        environment: globals.environment(),
    })
}

/// The data that the command `args` (program name first) needs and does not find, which the Python
/// package's console script fetches before it runs the command (`python/larmorx/cli`): FreeSurfer's
/// atlases, the surface registration's named standards. The standalone program fetches nothing: the
/// tool says what is missing.
pub fn data_needed(args: &[String]) -> Option<freesurfer::Data> {
    let rest = args.get(1..)?;
    let (globals, k) = parse_globals(rest).ok()?;
    let (family, tool) = (rest.get(k)?, rest.get(k + 1)?);
    if family == "surface" {
        let (folder, files) = larmorx_surface_registration::cli::to_fetch(&rest[k + 2..])?;
        let files = files.into_iter();
        return Some(freesurfer::Data {
            what: "the fsLR standard sphere and its sulcal depth",
            folder,
            files: files
                .map(|f| larmorx_fs_classic::talairach::atlas::ToFetch {
                    name: f.name,
                    url: f.url,
                    bytes: f.bytes,
                    sha256: f.sha256,
                })
                .collect(),
        });
    }
    if family != "freesurfer" || globals.implementation == Some(Implementation::Replica) {
        return None;
    }
    let run = freesurfer::Run {
        args: &rest[k + 2..],
        env: freesurfer::environment(&globals.overrides()),
        dir: None,
        atlases: None,
    };
    freesurfer::data(tool, &run)
}

/// Exit code for invalid usage (unknown command or option).
pub const EXIT_USAGE: u8 = 2;

/// Exit code when the output streams cannot be written.
const EXIT_IO_ERROR: u8 = 1;

/// The tool families and their tools, as [`run_with`] dispatches them. Add a new family here
/// and to `run_tool`; every tool listed needs a golden case (`tests/golden/registry.py`,
/// `docs/validation/golden.md`), which the golden coverage test checks through this list.
pub const FAMILIES: &[(&str, &[&str])] = &[
    ("afni", AFNI_TOOLS),
    ("ants", larmorx_ants::cli::TOOLS),
    ("freesurfer", freesurfer::TOOLS),
    ("fsl", FSL_TOOLS),
    ("mri", larmorx_mri::cli::TOOLS),
    ("surface", larmorx_surface_registration::cli::TOOLS),
    ("tedana", larmorx_tedana::cli::TOOLS),
    ("sdcflows", SDCFLOWS_TOOLS),
    ("nipype", NIPYPE_TOOLS),
    ("workbench", larmorx_workbench::cli::TOOLS),
];

/// The programs that stand where a family does, `larmorx <program> <the original's arguments>`, with what
/// they do: a program that is a package of its own has no family to stand in.
pub const PROGRAMS: &[(&str, &str)] = &[(
    "dcm2niix",
    "DICOM files to NIfTI images with BIDS sidecars, by dcm2niix's own arguments",
)];

/// sdcflows' BIDS app (`larmorx.sdcflows.run_app`), a Python program.
const SDCFLOWS_TOOLS: &[&str] = &["sdcflows"];

/// nipype's interface runner, `nipypecli run` (`larmorx.nipype.run`), a Python program.
const NIPYPE_TOOLS: &[&str] = &["run"];

/// The tools that are Python programs, with what they are: the `larmorx` command of the Python
/// package runs them before this parser sees them; here they are listed, and running one says
/// that it needs the Python package.
pub const PYTHON_PROGRAMS: &[(&str, &str, &str, &str)] = &[
    (
        "sdcflows",
        "sdcflows",
        "sdcflows' BIDS app",
        "<bids_dir> <output_dir> participant ...",
    ),
    (
        "nipype",
        "run",
        "nipype's interface runner, nipypecli run",
        "<module> <Interface> ...",
    ),
];

/// What the Python program `family tool` is, and its arguments' form; `None` if it is not one.
fn python_program_name(family: &str, tool: &str) -> Option<(&'static str, &'static str)> {
    PYTHON_PROGRAMS
        .iter()
        .find(|(f, t, _, _)| *f == family && *t == tool)
        .map(|(_, _, what, form)| (*what, *form))
}

/// Exit status of a tool this binary cannot run (the shell's "command not found").
pub const EXIT_NOT_AVAILABLE: u8 = 127;

/// The FSL tools, with FSL's command lines: the replica (`larmorx-nc`) when it is installed,
/// else the clean-room original of the same program (`fsl mcflirt` is `mri hmc`; BET's and
/// FLIRT's, FAST's, topup's, applytopup's, fslmaths', fslstats', fslroi's and
/// standard_space_roi's and prelude's programs are `larmorx_fsl::cli`; a test checks the list).
const FSL_TOOLS: &[&str] = &[
    "mcflirt",
    "bet",
    "bet2",
    "betsurf",
    "flirt",
    "convert_xfm",
    "avscale",
    "img2imgcoord",
    "std2imgcoord",
    "img2stdcoord",
    "rmsdiff",
    "makerot",
    "midtrans",
    "pointflirt",
    "applyxfm4D",
    "pairreg",
    "extracttxt",
    "aff2rigid",
    "fast",
    "topup",
    "applytopup",
    "fslmaths",
    "fslstats",
    "fslroi",
    "standard_space_roi",
    "prelude",
];

/// The AFNI tools: the clean-room originals' (`larmorx_afni::cli::TOOLS`), each with its
/// built-in replica (`larmorx_afni_replica::cli::TOOLS`; a test checks the lists), then those
/// with a replica only (none since 3dvolreg's original, 2026-11-08).
const AFNI_TOOLS: &[&str] = &["3dTshift", "3dAutomask", "3dUnifize", "3dvolreg"];

/// How a command line runs, besides its arguments.
pub struct Options<'a> {
    /// Reads transform files (the Python entry point adds `.h5`).
    pub loader: &'a dyn TransformLoader,
    /// The implementation of tools that have a replica; `None` reads
    /// [`replica::IMPLEMENTATION_ENV`] (default `auto`). `--implementation` on the command line
    /// wins over it.
    pub implementation: Option<Implementation>,
    /// Where to look for replica programs after their environment variable and before `PATH`
    /// (the Python environment's scripts directory, or the directory of this binary).
    pub replica_dirs: Vec<PathBuf>,
    /// How a replica's output reaches the user.
    pub replica_output: replica::Output,
}

impl Default for Options<'_> {
    /// Transform files read with [`FileLoader`]; the implementation from the environment;
    /// replicas looked for through their environment variable and `PATH`; their output
    /// captured and written to the `out` and `err` writers.
    fn default() -> Self {
        Options {
            loader: &FileLoader,
            implementation: None,
            replica_dirs: Vec::new(),
            replica_output: replica::Output::Capture,
        }
    }
}

/// Runs the CLI with `args` (program name first), writing to `out` and `err`, with the
/// default [`Options`].
///
/// Returns the process exit code.
pub fn run<I, S>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> u8
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    run_with(args, &Options::default(), out, err)
}

/// [`run`] with other [`Options`].
pub fn run_with<I, S>(
    args: I,
    options: &Options<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut args = args.into_iter();
    let prog = args
        .next()
        .map_or_else(|| "larmorx".to_owned(), |a| program_name(a.as_ref()));
    let all: Vec<String> = args.map(|a| a.as_ref().to_owned()).collect();
    let (globals, k) = match parse_globals(&all) {
        Ok(parsed) => parsed,
        Err(message) => return usage_error(&prog, &message, err),
    };
    let mut args = all.into_iter().skip(k);
    let first = args.next();
    let family = first
        .as_deref()
        .and_then(|f| FAMILIES.iter().find(|(name, _)| *name == f));
    // (A program may stand in a family's place: dcm2niix.)
    let named = family.map_or_else(
        || first.as_deref().filter(|f| *f == "dcm2niix"),
        |(name, _)| Some(*name),
    );
    let without = |has: &[&str]| named.is_some_and(|name| !has.contains(&name));
    if let Some(r) = globals.exact_replicas_rounding()
        && without(&["freesurfer"])
    {
        return usage_error(&prog, &larmorx_core::cli::rounding_refused(r), err);
    }
    if globals.personal_details == Some(PersonalDetails::Remove)
        && without(&["ants", "dcm2niix", "freesurfer"])
    {
        return usage_error(&prog, &larmorx_core::cli::personal_details_refused(), err);
    }
    let (code, written) = match (first.as_deref(), family) {
        (Some("-V" | "--version"), _) => (0, writeln!(out, "larmorx {}", larmorx_core::VERSION)),
        (Some("-h" | "--help"), _) => (0, out.write_all(usage(&prog).as_bytes())),
        (Some("fetch"), None) => {
            let rest: Vec<String> = args.collect();
            (fetch(&prog, &rest, out, err), Ok(()))
        }
        (Some("dcm2niix"), None) => {
            let rest: Vec<String> = args.collect();
            let given = globals.overrides();
            (
                larmorx_dcm2niix::cli::run_given(&rest, &given, out, err),
                Ok(()),
            )
        }
        (None, _) => (EXIT_USAGE, err.write_all(usage(&prog).as_bytes())),
        (Some(_), Some((family, tools))) => {
            let tool = args.next();
            let rest: Vec<String> = args.collect();
            match tool.as_deref() {
                Some(tool) if let Some((name, _)) = larmorx_core::cli::option(tool) => (
                    EXIT_USAGE,
                    writeln!(
                        err,
                        "error: {name} after the family: larmorx's own options go before it \
                         ({prog} {name} ... {family} <tool> ...); after the tool, an option is \
                         the tool's\n\nRun '{prog} --help' for usage."
                    ),
                ),
                Some(tool) => match run_tool(family, tool, &rest, options, &globals, out, err) {
                    Some(code) => (code, Ok(())),
                    None => (
                        EXIT_USAGE,
                        writeln!(
                            err,
                            "error: unknown {family} tool '{tool}' (available: {})\n\nRun '{prog} --help' for usage.",
                            tools.join(", ")
                        ),
                    ),
                },
                None => (
                    EXIT_USAGE,
                    writeln!(
                        err,
                        "error: missing {family} tool (available: {})",
                        tools.join(", ")
                    ),
                ),
            }
        }
        (Some(arg), None) => {
            let kind = if arg.starts_with('-') {
                "option"
            } else {
                "command"
            };
            let message =
                format!("error: unknown {kind} '{arg}'\n\nRun '{prog} --help' for usage.");
            (EXIT_USAGE, writeln!(err, "{message}"))
        }
    };
    if written.is_ok() { code } else { EXIT_IO_ERROR }
}

/// Runs `tool` of `family`: its replica (built in, or as a separate program) when
/// [`replica::choose`] says so, else the original. `None` if there is no such tool. larmorx's
/// own options (`globals`) win over the variables they replace.
fn run_tool(
    family: &str,
    tool: &str,
    args: &[String],
    options: &Options<'_>,
    globals: &Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<u8> {
    let given = globals.overrides();
    if family == "freesurfer"
        && let Some(why) = freesurfer::no_replica(tool)
    {
        let choice = globals
            .implementation
            .or(options.implementation)
            .map_or_else(Implementation::from_env, Ok);
        let (code, written) = match choice {
            Ok(Implementation::Replica) => (
                replica::EXIT_NOT_FOUND,
                writeln!(
                    err,
                    "error: {family} {tool} has no replica: {why}. larmorx has its clean room: \
                     leave --implementation out, or use --implementation clean-room"
                ),
            ),
            Err(e) => (e.exit_code(), writeln!(err, "error: {e}")),
            Ok(_) => (0, Ok(())),
        };
        if code != 0 {
            return Some(if written.is_ok() { code } else { EXIT_IO_ERROR });
        }
    }
    if let Some(replica) = replica::lookup(family, tool) {
        let choice = globals
            .implementation
            .or(options.implementation)
            .map_or_else(Implementation::from_env, Ok)
            .and_then(|implementation| {
                replica::choose(implementation, replica, &options.replica_dirs)
            });
        match choice {
            Ok(replica::Choice::Original) => {}
            Ok(replica::Choice::Builtin) => {
                return replica::run_builtin_given(family, tool, args, &given, out, err);
            }
            Ok(replica::Choice::Replica(program)) => {
                return Some(replica::run_env(
                    &program,
                    replica,
                    args,
                    &globals.environment(),
                    options.replica_output,
                    out,
                    err,
                ));
            }
            Err(e) => {
                let written = writeln!(err, "error: {e}");
                return Some(if written.is_ok() {
                    e.exit_code()
                } else {
                    EXIT_IO_ERROR
                });
            }
        }
    }
    // (a clean room of FreeSurfer's: the other families' refused before)
    if let Some(r) = globals.exact_replicas_rounding() {
        let message = larmorx_core::cli::rounding_refused(r);
        return Some(usage_error("larmorx", &message, err));
    }
    if family == "freesurfer" && globals.personal_details == Some(PersonalDetails::Remove) {
        let message = larmorx_core::cli::personal_details_refused();
        return Some(usage_error("larmorx", &message, err));
    }
    match family {
        "afni" => larmorx_afni::cli::run_given(tool, args, &given, out, err),
        "ants" => larmorx_ants::cli::run_given(tool, args, options.loader, &given, out, err),
        "freesurfer" => freesurfer::run_given(tool, args, &given, out, err),
        "fsl" => match tool {
            "mcflirt" => larmorx_mri::cli::run_given("hmc", args, &given, out, err),
            _ => {
                // FSL's settings table holds the process environment, with larmorx's own
                // options in place of the variables they replace
                let mut settings = larmorx_fsl::cli::Settings::from_process();
                for (name, value) in given.environment() {
                    match value {
                        Some(v) => settings.vars.insert(name.to_owned(), v),
                        None => settings.vars.remove(name),
                    };
                }
                // FSL's standard images may be read from larmorx-nc's installed copy, as data
                // (`specs/bet.md` §5.4): its program found as the replica search finds it
                if matches!(tool, "standard_space_roi" | "bet")
                    && !settings.vars.contains_key(larmorx_fsl::data::NC_ENV)
                    && let Ok(Some(p)) = replica::find(&replica::LARMORX_NC, &options.replica_dirs)
                {
                    settings.vars.insert(
                        larmorx_fsl::data::NC_ENV.to_owned(),
                        p.to_string_lossy().into_owned(),
                    );
                }
                larmorx_fsl::cli::run_with(tool, args, &settings, out, err)
            }
        },
        "mri" => larmorx_mri::cli::run_given(tool, args, &given, out, err),
        // larmorx's own methods on cortical surfaces: no original, no replica
        "surface" => larmorx_surface_registration::cli::run_given(tool, args, &given, out, err),
        // tedana's t2smap: the clean-room original (the replica is larmorx-gpl's program)
        "tedana" => larmorx_tedana::cli::run_given(tool, args, &given, out, err),
        // Connectome Workbench's wb_command: the clean room (the replica is larmorx-gpl's program)
        "workbench" => larmorx_workbench::cli::run_given(tool, args, &given, out, err),
        "sdcflows" | "nipype" if let Some((what, form)) = python_program_name(family, tool) => {
            let written = writeln!(
                err,
                "error: '{family} {tool}' ({what}) is a Python program: install the larmorx \
                 Python package (pip install larmorx) and run it with the larmorx command it \
                 installs (larmorx {family} {tool} {form})"
            );
            Some(if written.is_ok() {
                EXIT_NOT_AVAILABLE
            } else {
                EXIT_IO_ERROR
            })
        }
        _ => None,
    }
}

/// `larmorx fetch fsl-standard [<package>]`: FSL's standard images fetched ahead into larmorx's
/// data cache (`larmorx_fsl::data`, `specs/bet.md` §5.4), from FSL's site or from `<package>` (a
/// copy of FSL's `fsl-data_standard` package, a file or a URL; else `LARMORX_FSL_DATA_PACKAGE`),
/// checksum-verified; prints the directory that holds them.
fn fetch(prog: &str, args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let settings = larmorx_fsl::cli::Settings::from_process();
    fetch_with(prog, args, &settings, out, err)
}

/// [`fetch`] with the environment given.
fn fetch_with(
    prog: &str,
    args: &[String],
    settings: &larmorx_fsl::cli::Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    use larmorx_fsl::data;
    let usage = format!(
        "Usage: {prog} fetch fsl-standard [<package>]\n\nFetches FSL's standard images (MNI152_T1_2mm, its dilated brain mask, its eye mask: FSL's data,\nunder the FSL Licence, non-commercial use) once into larmorx's data cache ({}), from\nFSL's site or from <package>, a copy of {}.tar.bz2 (a file or a URL);\nstandard_space_roi and bet's -S, -B, -A, -A2 read them there.\n",
        data::CACHE_ENV,
        data::PACKAGE.name
    );
    let (Some(what), extra) = (args.first(), args.get(1..).unwrap_or_default()) else {
        let _ = err.write_all(usage.as_bytes());
        return EXIT_USAGE;
    };
    if what != "fsl-standard" || extra.len() > 1 {
        let _ = err.write_all(usage.as_bytes());
        return EXIT_USAGE;
    }
    let Some(cache) = data::cache_dir(settings) else {
        let _ = writeln!(
            err,
            "error: no data cache: set {} (no home directory found)",
            data::CACHE_ENV
        );
        return 1;
    };
    let dir = data::package_dir(&cache, &data::PACKAGE);
    let have = data::IMAGES.iter().all(|i| {
        let f = dir.join("standard").join(format!("{}.nii.gz", i.name));
        data::sha256_file(&f).is_ok_and(|h| h == i.sha256)
    });
    if !have {
        let source = extra.first().cloned().or_else(|| {
            settings
                .get(data::PACKAGE_ENV)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        });
        let source = source.unwrap_or_else(|| data::PACKAGE.url.to_owned());
        if let Err(e) = data::fetch(settings, &data::FSL, &source, &cache, err) {
            let _ = writeln!(err, "error: {e}");
            return 1;
        }
    }
    let _ = writeln!(out, "{}", dir.display());
    0
}

/// Entry point of the standalone `larmorx` and `lx` binaries. Replica programs are also looked
/// for next to the binary, and write to its standard output and error directly.
///
/// Arguments that are not valid UTF-8 are converted lossily.
pub fn main() -> ExitCode {
    let args = std::env::args_os().map(|a| a.to_string_lossy().into_owned());
    let options = Options {
        replica_dirs: std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .into_iter()
            .collect(),
        replica_output: replica::Output::Inherit,
        ..Options::default()
    };
    ExitCode::from(run_with(
        args,
        &options,
        &mut io::stdout().lock(),
        // (not locked: a panic in one of a tool's threads must be able to say so)
        &mut io::stderr(),
    ))
}

/// The name the CLI was invoked as (`larmorx` or `lx`), without directory or `.exe` suffix.
fn program_name(argv0: &str) -> String {
    Path::new(argv0)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("larmorx")
        .to_owned()
}

fn usage(prog: &str) -> String {
    let tools: String = FAMILIES
        .iter()
        .map(|(family, tools)| format!("  {family:<6} {}\n", tools.join(", ")))
        .collect();
    // (FreeSurfer's programs are many: one line, by their package)
    let (many, few): (Vec<_>, Vec<_>) = replica::REPLICAS
        .iter()
        .partition(|r| r.package() == Some(&replica::LARMORX_FREESURFER));
    let many: Vec<&str> = many.iter().map(|r| r.tool).collect();
    let many = format!(
        "  freesurfer: {} ({}), a separate program: {}\n",
        replica::LARMORX_FREESURFER.name,
        replica::LARMORX_FREESURFER.licence,
        many.join(", ")
    );
    let programs_here: String = PROGRAMS
        .iter()
        .map(|(name, what)| format!("  {name:<8} {what}\n"))
        .collect();
    let replicas: String = few
        .iter()
        .map(|r| match r.package() {
            None => format!("  {} {}: built in ({})\n", r.family, r.tool, r.licence()),
            Some(p) => format!(
                "  {} {}: {} ({}), a separate program\n",
                r.family, r.tool, p.name, p.licence
            ),
        })
        .chain([many])
        .collect();
    let mut packages: Vec<&replica::Package> = Vec::new();
    for p in replica::REPLICAS
        .iter()
        .filter_map(replica::Replica::package)
    {
        if !packages.contains(&p) {
            packages.push(p);
        }
    }
    let programs: String = packages
        .iter()
        .map(|p| format!("  {:<23} path of the {} program\n", p.env, p.program))
        .collect();
    format!(
        "larmorx {version}: neuroimaging tools in Rust with original-compatible command lines

Usage: {prog} [options] <family> <tool> [original arguments]
       {prog} [options] <program> [original arguments]
       {prog} --version | --help

Tools:
{tools}
Programs:
{programs_here}
Options (before the family; each one given wins over the environment variable it replaces):
  --n-threads N            threads, 0 = every logical CPU (default); replaces OMP_NUM_THREADS, NSLOTS
  --implementation NAME    auto (default), replica or clean-room; replaces LARMORX_IMPLEMENTATION
  --upstream-defects MODE  fix (default) or reproduce; replaces LARMORX_UPSTREAM_DEFECTS
  --rounding MODE          auto (default), exact or original: FreeSurfer's exact replicas only
                           (larmorx-freesurfer --help); replaces LARMORX_ROUNDING
  --personal-details MODE  keep (default, as the originals) or remove: the elements of a DICOM file that
                           identify a person (names, dates, numbers of the patient) in the headers
                           of the NRRD, MetaImage and HDF5 files the ANTs programs write from it, in
                           the names, sidecars and texts of dcm2niix, and in what FreeSurfer's exact
                           replicas print. Not a full anonymisation: faces, free texts and the names
                           files and folders have stay. Replaces LARMORX_PERSONAL_DETAILS
  -h, --help               Print this help
  -V, --version            Print the version
  The ANTs programs' thread variables are NSLOTS and ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS. A tool
  whose original has its own thread option uses it when it is given, else --n-threads: tedana
  t2smap --n-threads, sdcflows sdcflows --nprocs and --omp-nthreads, fsl topup --nthr.
  sdcflows sdcflows and nipype run are Python programs: the larmorx command of the Python
  package runs them.

Data:
  {prog} fetch fsl-standard [<package>]   FSL's standard images, fetched ahead into the data cache

Bit-exact replicas (docs/licensing.md):
{replicas}
Environment:
  {env:<23} auto (default): a tool's replica if it is built in or its program is
  {pad:<23} found, else its clean-room original; replica: the replica or exit 127;
  {pad:<23} clean-room (old spelling: original): the clean-room original
{programs}",
        version = larmorx_core::VERSION,
        env = replica::IMPLEMENTATION_ENV,
        pad = "",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_capture(args: &[&str]) -> (u8, String, String) {
        // The original, whatever replicas this machine has installed.
        let options = Options {
            implementation: Some(Implementation::Original),
            ..Options::default()
        };
        run_options(args, &options)
    }

    fn run_options(args: &[&str], options: &Options<'_>) -> (u8, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run_with(args, options, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    /// A program in a family's place takes its own arguments, and larmorx's options before it.
    #[test]
    fn a_program_has_no_family() {
        let (code, out, _) = run_capture(&["larmorx", "dcm2niix", "--version"]);
        assert_eq!(code, 3, "{out}");
        assert!(out.ends_with("v1.0.20241211\n"), "{out}");
        let xml = |mode| {
            let args = ["lx", "--upstream-defects", mode, "dcm2niix", "--xml"];
            run_capture(&args).1
        };
        assert!(xml("fix").contains("<?xml version=\"1.0\""));
        assert!(xml("reproduce").contains("<?xml version=1.0 "));
        // A choice it has not is refused, never dropped in silence.
        let args = ["larmorx", "--rounding", "exact", "dcm2niix", "--version"];
        let (code, _, err) = run_capture(&args);
        assert_eq!(code, EXIT_USAGE, "{err}");
        assert!(err.contains("--rounding"), "{err}");
        // What becomes of the person's details reaches it: the names it would give.
        let names = |mode, more: &[&str]| {
            let args = ["larmorx", "--personal-details", mode, "dcm2niix"];
            run_capture(&[&args[..], more].concat())
        };
        let (_, out, _) = names("keep", &["-z", "n"]);
        assert!(!out.contains("'myFolder_MPRAGE_1.nii'"), "{out}");
        let (code, out, _) = names("remove", &["-z", "n"]);
        assert!(out.contains("'myFolder_MPRAGE_1.nii'"), "{out}");
        assert_eq!(code, 0);
        let (code, _, err) = names("remove", &["-f", "%n"]);
        assert_eq!(code, 1);
        assert!(
            err.contains("%n in the images' names (the person's name)"),
            "{err}"
        );
        let (_, help, _) = run_capture(&["larmorx", "--help"]);
        for (name, what) in PROGRAMS {
            assert!(help.contains(name) && help.contains(what));
            assert!(FAMILIES.iter().all(|(family, _)| family != name));
        }
    }

    #[test]
    fn version_flags_print_the_version() {
        for flag in ["--version", "-V"] {
            let (code, out, err) = run_capture(&["larmorx", flag]);
            assert_eq!(code, 0);
            assert_eq!(out, format!("larmorx {}\n", larmorx_core::VERSION));
            assert_eq!(err, "");
        }
    }

    #[test]
    fn help_uses_the_invoked_program_name() {
        let (code, out, _) = run_capture(&["larmorx", "--help"]);
        assert_eq!(code, 0);
        assert!(
            out.contains("Usage: larmorx [options] <family> <tool>"),
            "{out}"
        );
        assert!(
            out.contains("afni 3dTshift: built in (Apache-2.0 AND CC-BY-4.0)"),
            "{out}"
        );
        assert!(out.contains("LARMORX_IMPLEMENTATION"), "{out}");
        // larmorx-gpl's program again since 2026-11-08 (tedana's t2smap)
        assert!(out.contains("LARMORX_GPL_BIN"), "{out}");

        let (code, out, _) = run_capture(&["some/dir/lx.exe", "-h"]);
        assert_eq!(code, 0);
        assert!(out.contains("Usage: lx [options] <family> <tool>"), "{out}");
    }

    #[test]
    fn python_programs_say_they_need_the_python_package() {
        let (code, out, err) = run_capture(&["larmorx", "sdcflows", "sdcflows", "--version"]);
        assert_eq!(code, EXIT_NOT_AVAILABLE);
        assert_eq!(out, "");
        assert!(err.contains("is a Python program"), "{err}");
        assert!(err.contains("pip install larmorx"), "{err}");
        let (code, _, err) = run_capture(&["larmorx", "sdcflows", "other"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(err.contains("unknown sdcflows tool 'other'"), "{err}");
        let (_, out, _) = run_capture(&["larmorx", "--help"]);
        assert!(out.contains("sdcflows sdcflows"), "{out}");
        // nipype's interface runner, the same way
        let (code, out, err) = run_capture(&["larmorx", "nipype", "run", "--list"]);
        assert_eq!(code, EXIT_NOT_AVAILABLE);
        assert_eq!(out, "");
        assert!(
            err.contains("'nipype run' (nipype's interface runner"),
            "{err}"
        );
        assert!(
            err.contains("larmorx nipype run <module> <Interface>"),
            "{err}"
        );
        let (code, _, err) = run_capture(&["larmorx", "nipype", "crash"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.contains("unknown nipype tool 'crash' (available: run)"),
            "{err}"
        );
        let (_, out, _) = run_capture(&["larmorx", "--help"]);
        assert!(out.contains("nipype run"), "{out}");
    }

    #[test]
    fn no_arguments_print_usage_to_stderr() {
        let (code, out, err) = run_capture(&["lx"]);
        assert_eq!(code, EXIT_USAGE);
        assert_eq!(out, "");
        assert!(err.contains("Usage: lx"), "{err}");

        let (code, _, err) = run_capture(&[]);
        assert_eq!(code, EXIT_USAGE);
        assert!(err.contains("Usage: larmorx"), "{err}");
    }

    #[test]
    fn afni_tools_run() {
        let (code, out, _) = run_capture(&["lx", "afni", "3dTshift"]);
        assert_eq!(code, 0);
        assert!(out.starts_with("Usage: 3dTshift"), "{out}");
        let (code, _, err) = run_capture(&["lx", "afni", "3dTshift", "-bogus", "in.nii"]);
        assert_eq!(code, 1);
        assert!(err.contains("Unknown option: -bogus"), "{err}");
        let (code, out, _) = run_capture(&["lx", "--help"]);
        assert_eq!(code, 0);
        assert!(out.contains("afni   3dTshift"), "{out}");
        // The AFNI tools: the originals' and those with a replica only.
        let listed: Vec<&str> = larmorx_afni::cli::TOOLS
            .iter()
            .copied()
            .chain(replica::replica_only("afni"))
            .collect();
        assert_eq!(listed, AFNI_TOOLS);
        // Every AFNI tool has its built-in replica and its clean-room original.
        assert_eq!(replica::replica_only("afni").count(), 0);
        assert_eq!(larmorx_afni_replica::cli::TOOLS, AFNI_TOOLS);
        let replica = Options {
            implementation: Some(Implementation::Replica),
            ..Options::default()
        };
        let (code, _, err) = run_options(&["lx", "afni", "3dTshift", "-bogus", "in.nii"], &replica);
        assert_eq!(code, 1);
        assert!(err.contains("Unknown option: -bogus"), "{err}");
        for tool in ["3dAutomask", "3dUnifize"] {
            let (code, out, _) = run_capture(&["lx", "afni", tool]);
            assert_eq!(code, 0);
            assert!(out.starts_with(&format!("Usage: {tool}")), "{out}");
        }
    }

    #[test]
    fn fsl_tools_with_and_without_an_original() {
        let (code, out, _) = run_capture(&["lx", "--help"]);
        assert_eq!(code, 0);
        assert!(
            out.contains("fsl    mcflirt, bet, bet2, betsurf, flirt, convert_xfm, avscale, img2imgcoord, std2imgcoord, img2stdcoord, rmsdiff, makerot, midtrans, pointflirt, applyxfm4D, pairreg, extracttxt, aff2rigid, fast, topup, applytopup, fslmaths, fslstats, fslroi, standard_space_roi, prelude"),
            "{out}"
        );
        assert!(
            out.contains("fsl bet: larmorx-nc (LicenseRef-FSL), a separate program"),
            "{out}"
        );
        assert!(out.contains("LARMORX_NC_BIN"), "{out}");
        // every FSL tool has its clean-room original (prelude's since 2026-11-06)
        assert_eq!(replica::replica_only("fsl").count(), 0);
        // every FSL tool but mcflirt (`mri hmc`) is larmorx_fsl's
        assert_eq!(&FSL_TOOLS[1..], larmorx_fsl::cli::TOOLS);
        let original = Options {
            implementation: Some(Implementation::Original),
            ..Options::default()
        };
        // prelude runs its clean-room original (2026-11-06): no -o, the compulsory block and
        // the usage (exit 1)
        let (code, _, err) = run_options(&["lx", "fsl", "prelude"], &original);
        assert_eq!(code, 1);
        assert!(
            err.contains("COMPULSORY options have not been set")
                && err.contains("prelude (Version 2.0 in c# minor)"),
            "{err}"
        );
        // fast runs its clean-room original (2026-11-03): no arguments, the usage (exit 1)
        let (code, _, err) = run_options(&["lx", "fsl", "fast"], &original);
        assert_eq!(code, 1);
        assert!(err.contains("\nFAST \nCopyright(c) 2004-2012"), "{err}");
        // topup runs its clean-room original (2026-11-03): no arguments, the usage (exit 1)
        let (code, _, err) = run_options(&["lx", "fsl", "topup"], &original);
        assert_eq!(code, 1);
        assert!(
            err.starts_with("\nPart of FSL (ID: 2412.6-dirty)\ntopup\n"),
            "{err}"
        );
        // applytopup runs its clean-room original (2026-11-03): the compulsory options' block
        // and the usage (exit 1)
        let (code, _, err) = run_options(&["lx", "fsl", "applytopup"], &original);
        assert_eq!(code, 1);
        assert!(
            err.contains("COMPULSORY options have not been set")
                && err.contains("\nPart of FSL (ID: 2412.6-dirty)\napplytopup (Version 1.0)\n"),
            "{err}"
        );
        // fslmaths runs its clean-room original (2026-11-03): no arguments, the usage (exit 1)
        let (code, out, _) = run_options(&["lx", "fsl", "fslmaths"], &original);
        assert_eq!(code, 1);
        assert!(
            out.starts_with("\nUsage: fslmaths [-dt <datatype>]"),
            "{out}"
        );
        // fslstats runs its clean-room original (2026-11-03): no arguments, the usage (exit 1)
        let (code, out, _) = run_options(&["lx", "fsl", "fslstats"], &original);
        assert_eq!(code, 1);
        assert!(
            out.starts_with("Usage: fslstats [preoptions] <input> [options]\n"),
            "{out}"
        );
        // fslroi and standard_space_roi run their clean-room originals (2026-11-05): the
        // usages on standard output (exit 1)
        let (code, out, _) = run_options(&["lx", "fsl", "fslroi"], &original);
        assert_eq!(code, 1);
        assert!(out.starts_with("\nUsage: fslroi <input> <output>"), "{out}");
        let (code, out, _) = run_options(&["lx", "fsl", "standard_space_roi"], &original);
        assert_eq!(code, 1);
        assert!(
            out.starts_with("\nUsage: standard_space_roi <input> <output>"),
            "{out}"
        );
        // FLIRT's other programs and scripts run their clean-room originals (part 2).
        let (code, _, err) = run_options(&["lx", "fsl", "midtrans"], &original);
        assert_eq!(code, 1);
        assert!(
            err.starts_with("Must specify at least 2 transforms"),
            "{err}"
        );
        let (code, _, err) = run_options(&["lx", "fsl", "applyxfm4D"], &original);
        assert_eq!(code, 255);
        assert!(err.starts_with("Usage: applyxfm4D"), "{err}");
        let (code, out, _) = run_options(&["lx", "fsl", "extracttxt"], &original);
        assert_eq!(code, 2);
        assert!(out.starts_with("Usage: extracttxt"), "{out}");
        // avscale, the coordinate programs, rmsdiff and makerot run their clean-room originals
        // (part 2 of FLIRT's original).
        let (code, _, err) = run_options(&["lx", "fsl", "avscale"], &original);
        assert_eq!(code, 255);
        assert!(err.starts_with("Usage: avscale"), "{err}");
        for tool in ["img2imgcoord", "std2imgcoord", "img2stdcoord"] {
            let (code, out, _) = run_options(&["lx", "fsl", tool], &original);
            assert_eq!(code, 1);
            assert!(out.starts_with(&format!("Usage: {tool}")), "{out}");
        }
        let (code, _, err) = run_options(&["lx", "fsl", "rmsdiff"], &original);
        assert_eq!(code, 255);
        assert!(err.starts_with("Usage: rmsdiff"), "{err}");
        let (code, out, _) = run_options(&["lx", "fsl", "makerot", "-t", "30"], &original);
        assert_eq!(code, 0);
        assert!(
            out.starts_with("0.866025 0.500000 0.000000 0.000000 \n"),
            "{out}"
        );
        // flirt and convert_xfm run their clean-room originals (2026-11-02).
        let (code, out, _) = run_options(&["lx", "fsl", "flirt", "-version"], &original);
        assert_eq!(code, 0);
        assert_eq!(out, "FLIRT version 6.0\n");
        let (code, out, _) = run_options(&["lx", "fsl", "convert_xfm"], &original);
        assert_eq!(code, 1);
        assert!(out.starts_with("convert_xfm (Version 2.1)"), "{out}");
        // betsurf runs its clean-room original: too few arguments, the usage (exit 255).
        let (code, _, err) = run_capture(&["lx", "fsl", "betsurf", "in", "out"]);
        assert_eq!(code, 255);
        assert!(err.starts_with("too few arguments\n"), "{err}");
        // bet2 runs its clean-room original: its usage (exit 1, standard error).
        let (code, _, err) = run_capture(&["lx", "fsl", "bet2"]);
        assert_eq!(code, 1);
        assert!(err.contains("BET (Brain Extraction Tool) v2.1"), "{err}");
    }

    #[test]
    fn a_replica_that_cannot_start_exits_126() {
        let tmp = tempfile::tempdir().unwrap();
        let replica = replica::lookup("fsl", "mcflirt").unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = replica::run(
            &tmp.path().join("larmorx-nc"),
            replica,
            &[],
            replica::Output::Capture,
            &mut out,
            &mut err,
        );
        assert_eq!(code, replica::EXIT_CANNOT_RUN);
        let err = String::from_utf8(err).unwrap();
        assert!(
            err.contains("cannot run the replica of fsl mcflirt"),
            "{err}"
        );
    }

    #[test]
    fn tedana_t2smap_has_both_implementations() {
        let (code, out, _) = run_capture(&["lx", "--help"]);
        assert_eq!(code, 0);
        assert!(out.contains("  tedana t2smap\n"), "{out}");
        assert!(
            out.contains("tedana t2smap: larmorx-gpl (GPL-3.0-only), a separate program"),
            "{out}"
        );
        assert!(out.contains("LARMORX_GPL_BIN"), "{out}");
        // its clean-room original since 2026-11-11 (`larmorx_tedana::cli`, specs/t2smap.md)
        assert!(replica::lookup("tedana", "t2smap").is_some_and(|r| r.original));
        assert_eq!(replica::replica_only("tedana").count(), 0);
        assert!(
            FAMILIES
                .iter()
                .any(|(f, tools)| *f == "tedana" && *tools == larmorx_tedana::cli::TOOLS)
        );
        let (code, out, err) = run_capture(&["lx", "tedana", "t2smap", "-v"]);
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, "t2smap v26.0.3\n", "")
        );
        let (code, out, err) = run_capture(&["lx", "tedana", "t2smap"]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(
            err.ends_with("t2smap: error: the following arguments are required: -d, -e\n"),
            "{err}"
        );
        let (code, _, err) = run_capture(&["lx", "tedana", "tedana"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.starts_with("error: unknown tedana tool 'tedana' (available: t2smap)"),
            "{err}"
        );
        // `replica` without larmorx-gpl's program: exit 127, how to install it
        let nowhere = tempfile::tempdir().unwrap();
        if replica::find(&replica::LARMORX_GPL, &[]).is_ok_and(|p| p.is_none()) {
            let options = Options {
                implementation: Some(Implementation::Replica),
                replica_dirs: vec![nowhere.path().to_path_buf()],
                ..Options::default()
            };
            let (code, _, err) = run_options(&["lx", "tedana", "t2smap", "-v"], &options);
            assert_eq!(code, replica::EXIT_NOT_FOUND);
            assert!(err.contains("pip install larmorx-gpl"), "{err}");
            // `auto` without it: the clean-room original
            let options = Options {
                implementation: Some(Implementation::Auto),
                replica_dirs: vec![nowhere.path().to_path_buf()],
                ..Options::default()
            };
            let (code, out, _) = run_options(&["lx", "tedana", "t2smap", "-v"], &options);
            assert_eq!((code, out.as_str()), (0, "t2smap v26.0.3\n"));
        }
    }

    /// `larmorx tedana t2smap ...` runs `larmorx-gpl tedana t2smap ...` when the program is
    /// found (a stand-in shell script here), with the arguments unchanged and its exit status.
    #[cfg(unix)]
    #[test]
    fn tedana_t2smap_runs_the_larmorx_gpl_program() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let program = tmp.path().join("larmorx-gpl");
        std::fs::write(
            &program,
            "#!/bin/sh\necho \"args: $*\"\necho \"to stderr\" >&2\nexit 3\n",
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let options = Options {
            implementation: Some(Implementation::Auto),
            replica_dirs: vec![tmp.path().to_path_buf()],
            ..Options::default()
        };
        if std::env::var_os("LARMORX_GPL_BIN").is_some_and(|v| !v.is_empty()) {
            return; // this machine names its own larmorx-gpl
        }
        let (code, out, err) = run_options(
            &["lx", "tedana", "t2smap", "-d", "e1.nii", "-e", "0.014"],
            &options,
        );
        assert_eq!(code, 3);
        assert_eq!(out, "args: tedana t2smap -d e1.nii -e 0.014\n");
        assert_eq!(err, "to stderr\n");
    }

    #[test]
    fn freesurfer_talairach_avi_has_a_clean_room_only() {
        let (code, out, _) = run_capture(&["lx", "--help"]);
        assert_eq!(code, 0);
        let tools = out.lines().find(|l| l.starts_with("  freesurfer "));
        assert!(
            tools.is_some_and(|l| l.contains("mri_ca_register") && l.contains("talairach_avi")),
            "{out}"
        );
        assert!(replica::lookup("freesurfer", "talairach_avi").is_none());
        let (code, out, err) = run_capture(&["lx", "freesurfer", "talairach_avi", "--version"]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("talairach_avi 8.2.0\n"), "{out}");
        let (code, out, err) = run_capture(&[
            "lx",
            "--implementation",
            "replica",
            "freesurfer",
            "talairach_avi",
            "--version",
        ]);
        assert_eq!((code, out.as_str()), (replica::EXIT_NOT_FOUND, ""));
        assert!(
            err.starts_with("error: freesurfer talairach_avi has no replica: "),
            "{err}"
        );
        let (code, _, err) = run_capture(&["lx", "freesurfer", "no-such-program"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.starts_with("error: unknown freesurfer tool 'no-such-program' (available: "),
            "{err}"
        );
        // a program with a replica only: its clean room asked for, or no program of its package
        let (code, _, err) = run_capture(&["lx", "freesurfer", "recon-all"]);
        assert_eq!(code, replica::EXIT_NOT_FOUND);
        assert!(
            err.contains("larmorx has no clean-room original of freesurfer recon-all yet")
                && err.contains("larmorx-freesurfer"),
            "{err}"
        );
        // only a freesurfer command and the surface registration's named standard ask for data
        let args = ["lx", "fsl", "bet", "in", "out"].map(str::to_owned);
        assert!(data_needed(&args).is_none());
        let line = "lx surface register --sphere lh.sphere --map lh.sulc --out o --reference";
        let args: Vec<String> = line.split(' ').map(str::to_owned).collect();
        assert!(
            data_needed(&args).is_none(),
            "a wrong command line needs nothing"
        );
        let args = [&args[..], &["fsLR".to_owned()]].concat();
        if let Some(d) = data_needed(&args) {
            assert!(d.folder.ends_with("fsLR-164k") && !d.files.is_empty());
        }
    }

    #[test]
    fn mri_tools_run() {
        let (code, out, _) = run_capture(&["lx", "mri", "hmc"]);
        assert_eq!(code, 1);
        assert!(out.starts_with("Usage: larmorx mri hmc"), "{out}");
        let (code, _, err) = run_capture(&["lx", "mri", "bet"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(err.starts_with("error: unknown mri tool 'bet'"), "{err}");
        let (code, out, _) = run_capture(&["lx", "--help"]);
        assert_eq!(code, 0);
        assert!(out.contains("mri    hmc"), "{out}");
    }

    #[test]
    fn surface_tools_run() {
        let (code, out, _) = run_capture(&["lx", "surface", "register", "--help"]);
        assert_eq!(code, 0);
        assert!(out.starts_with("Usage: larmorx surface register"), "{out}");
        let (code, _, err) = run_capture(&["lx", "surface", "msm"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.starts_with("error: unknown surface tool 'msm'"),
            "{err}"
        );
    }

    #[test]
    fn fsl_mcflirt_is_the_original_of_mri_hmc() {
        let (code, out, err) = run_capture(&["lx", "fsl", "mcflirt"]);
        assert_eq!((code, out, err), run_capture(&["lx", "mri", "hmc"]));
        assert!(replica::lookup("fsl", "mcflirt").is_some_and(|r| r.original));
    }

    #[test]
    fn every_listed_tool_is_dispatched() {
        let (_, help, _) = run_capture(&["lx", "--help"]);
        for (family, tools) in FAMILIES {
            assert!(
                help.contains(&format!("  {family:<6} {}\n", tools.join(", "))),
                "{help}"
            );
            for tool in *tools {
                let (code, _, err) = run_capture(&["lx", family, tool]);
                // (extracttxt's own usage exits 2, as FSL's script does; so do FreeSurfer's newer
                // programs without an input they need)
                let own = err.starts_with("error: missing required input");
                assert!(
                    code != EXIT_USAGE || own || !err.starts_with("error:"),
                    "{family} {tool}: {err}"
                );
                assert!(!err.starts_with("error: unknown"), "{family} {tool}: {err}");
            }
        }
        // Every replica belongs to a listed tool, but FreeSurfer's programs that have no page
        // yet (`larmorx freesurfer <program>` runs them; `freesurfer::TOOLS` lists the others).
        for r in replica::REPLICAS
            .iter()
            .filter(|r| r.family != "freesurfer")
        {
            assert!(
                FAMILIES
                    .iter()
                    .any(|(f, tools)| *f == r.family && tools.contains(&r.tool)),
                "{} {}",
                r.family,
                r.tool
            );
        }
    }

    #[test]
    fn fetch_refuses_a_wrong_package() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("not-the-package.tar.bz2");
        std::fs::write(&bad, b"not FSL's package").unwrap();
        let (code, out, err) = run_capture(&["lx", "fetch"]);
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
        assert!(err.starts_with("Usage: lx fetch fsl-standard"), "{err}");
        // the cache the environment names: a wrong package is refused by its size, nothing kept
        let cache = dir.path().join("cache");
        let settings = larmorx_fsl::cli::Settings {
            vars: [(
                larmorx_fsl::data::CACHE_ENV.to_owned(),
                cache.to_string_lossy().into_owned(),
            )]
            .into(),
            dir: None,
            stdin: None,
            output_type_default: Default::default(),
        };
        let args = [
            "fsl-standard".to_owned(),
            bad.to_string_lossy().into_owned(),
        ];
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let code = fetch_with("lx", &args, &settings, &mut o, &mut e);
        let err = String::from_utf8(e).unwrap();
        assert_eq!(code, 1, "{err}");
        assert!(err.contains("not FSL's fsl-data_standard"), "{err}");
        assert!(
            !larmorx_fsl::data::package_dir(&cache, &larmorx_fsl::data::PACKAGE)
                .join("standard/MNI152_T1_2mm.nii.gz")
                .exists()
        );
    }

    #[test]
    fn unknown_commands_and_options_are_usage_errors() {
        let (code, out, err) = run_capture(&["lx", "spm", "realign"]);
        assert_eq!(code, EXIT_USAGE);
        assert_eq!(out, "");
        assert!(err.starts_with("error: unknown command 'spm'"), "{err}");
        assert!(err.contains("Run 'lx --help'"), "{err}");

        // (fslmaths was the example until it was ported, 2026-11-03)
        let (code, _, err) = run_capture(&["lx", "fsl", "melodic"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.starts_with("error: unknown fsl tool 'melodic'"),
            "{err}"
        );

        let (code, _, err) = run_capture(&["lx", "afni", "3dAllineate"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.starts_with("error: unknown afni tool '3dAllineate'"),
            "{err}"
        );

        let (code, _, err) = run_capture(&["lx", "ants", "KellyKapowski"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.starts_with("error: unknown ants tool 'KellyKapowski'"),
            "{err}"
        );

        let (code, _, err) = run_capture(&["larmorx", "--frobnicate"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.starts_with("error: unknown option '--frobnicate'"),
            "{err}"
        );
    }

    /// FSL-11's line has the same words in both implementations: the clean-room originals'
    /// (`larmorx_mri::hmc::image::fsl11_notice`, a re-export of the core text) and the
    /// `larmorx-nc` replicas' (`larmorx_core::defects::fsl11_notice`; their lines start
    /// `larmorx-nc:` instead): a guard should either ever get its own text again.
    #[test]
    fn fsl11_has_the_same_words_in_both_implementations() {
        for tool in ["fslmaths", "bet", "standard_space_roi", "mcflirt"] {
            assert_eq!(
                larmorx_core::defects::fsl11_notice(tool),
                larmorx_mri::hmc::image::fsl11_notice(tool),
                "{tool}"
            );
        }
    }
}
