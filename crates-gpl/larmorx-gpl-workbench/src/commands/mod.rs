// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The commands, and what every one of them goes through: its arguments parsed, its input files
//! read in the declaration's order, the command itself, the provenance of its outputs, its output
//! files written in the order the command line names them (`CommandParser::executeOperation`).

mod create_signed_distance_volume;
mod metric_mask;
mod metric_regions;
mod resample;
mod surface_affine_regression;
mod surface_apply_affine;
mod surface_modify_sphere;
mod surface_sphere_project_unproject;

use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use crate::files::metadata::MetaData;
use crate::files::metric::MetricFile;
use crate::files::surface::SurfaceFile;
use crate::files::volume::{Storage, VolumeFile};
use crate::log::{Events, Log};
use crate::params::{self, Arguments, Kind, Level, Parsed, Value};
use crate::{Env, Error};

/// A command of `wb_command`.
pub struct Command {
    /// The switch that selects it.
    pub switch: &'static str,
    /// Its short description.
    pub short: &'static str,
    /// Its parameters and options.
    pub level: fn() -> Level,
    /// The text below them in its help.
    pub prose: &'static str,
    run: fn(&mut Call<'_, '_>) -> Result<(), Error>,
}

/// Every command, in the order `-completion` lists them.
pub const COMMANDS: &[Command] = &[
    create_signed_distance_volume::COMMAND,
    metric_regions::FILL_HOLES,
    metric_regions::REMOVE_ISLANDS,
    resample::METRIC,
    surface_affine_regression::COMMAND,
    surface_apply_affine::COMMAND,
    surface_modify_sphere::COMMAND,
    resample::SURFACE,
    surface_sphere_project_unproject::COMMAND,
    metric_mask::COMMAND,
];

/// The global options' values.
#[derive(Clone, Copy, Debug)]
pub struct Globals {
    /// Whether outputs say how they were made (`-disable-provenance` not given).
    pub provenance: bool,
    /// The NIfTI data type of volume outputs (`-nifti-output-datatype`).
    pub volume_type: i16,
    /// The range of values volume outputs are scaled to hold (`-nifti-output-range`).
    pub volume_range: Option<(f64, f64)>,
}

impl Default for Globals {
    fn default() -> Self {
        Globals {
            provenance: true,
            volume_type: 16,
            volume_range: None,
        }
    }
}

/// A file a command works with.
pub(crate) enum Data {
    Metric(MetricFile),
    Surface(SurfaceFile),
    Volume(VolumeFile),
}

impl Data {
    fn metadata(&mut self) -> &mut MetaData {
        match self {
            Data::Metric(m) => &mut m.gifti.metadata,
            Data::Surface(s) => &mut s.gifti.metadata,
            Data::Volume(v) => &mut v.metadata,
        }
    }
}

/// One run of a command: its arguments and its files.
pub(crate) struct Call<'a, 'l> {
    pub args: Parsed,
    pub env: &'a Env,
    pub log: &'a mut Log<'l>,
    /// The input files by the names of their parameters, in the order they were read.
    inputs: Vec<(String, Option<Data>)>,
    /// The output files by their place in the order of writing.
    outputs: Vec<(usize, Data)>,
}

impl Call<'_, '_> {
    fn input(&mut self, name: &str) -> &mut Option<Data> {
        self.inputs
            .iter_mut()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d)
            .expect("an input file the command declares")
    }

    /// An input metric, taken out of the call. `name` is its parameter's name, behind the
    /// switches of the options it stands under (`-option/parameter`).
    pub fn take_metric(&mut self, name: &str) -> MetricFile {
        match self.input(name).take() {
            Some(Data::Metric(m)) => m,
            _ => unreachable!("{name} is a metric file, taken once"),
        }
    }

    /// An input surface, taken out of the call.
    pub fn take_surface(&mut self, name: &str) -> SurfaceFile {
        match self.input(name).take() {
            Some(Data::Surface(s)) => s,
            _ => unreachable!("{name} is a surface file, taken once"),
        }
    }

    /// Gives an output its file.
    pub fn set_output(&mut self, name: &str, data: Data) {
        let order = self.args.output(name).order;
        self.outputs.push((order, data));
    }

    /// Gives the output of an option its file, when the option was given.
    pub fn set_option_output(&mut self, switch: &str, name: &str, data: Data) {
        if let Some(option) = self.args.option(switch) {
            let order = option.output(name).order;
            self.outputs.push((order, data));
        }
    }

    /// Reads something with its messages going to the log.
    pub fn with_events<T>(&mut self, read: impl FnOnce(&mut Events) -> T) -> T {
        let mut events = Events::new(self.env.mode);
        let value = read(&mut events);
        self.log.replay(events);
        value
    }
}

/// The input files a command line names, in the order Workbench opens them: a level's parameters,
/// then those of its options, then those of its repeatable options.
fn input_files(p: &Parsed, prefix: &str, into: &mut Vec<(String, Kind, String)>) {
    for (name, value) in &p.inputs {
        if let Value::File(kind, file) = value {
            into.push((format!("{prefix}{name}"), *kind, file.clone()));
        }
    }
    for (switch, option) in &p.options {
        input_files(option, &format!("{prefix}{switch}/"), into);
    }
    for (switch, instances) in &p.repeatable {
        for (i, (_, instance)) in instances.iter().enumerate() {
            input_files(instance, &format!("{prefix}{switch}/{i}/"), into);
        }
    }
}

fn read_file(kind: Kind, file: &str, env: &Env, events: &mut Events) -> Result<Data, Error> {
    match kind {
        Kind::Surface => SurfaceFile::read(&env.dir, file, events).map(Data::Surface),
        _ => MetricFile::read(&env.dir, file, events).map(Data::Metric),
    }
}

/// Runs a command with the arguments that follow its switch.
pub fn execute(
    command: &Command,
    arguments: &mut Arguments,
    line: &str,
    globals: &Globals,
    env: &Env,
    log: &mut Log<'_>,
) -> Result<(), Error> {
    let args = params::parse(&(command.level)(), arguments, log)?;
    let threads = resolve_threads(env.threads);
    let mut files = Vec::new();
    input_files(&args, "", &mut files);
    // the files are read side by side and speak in turn; the first error in order counts
    let read = |(_, kind, file): &(String, Kind, String)| {
        let mut events = Events::new(env.mode);
        let data = read_file(*kind, file, env, &mut events);
        (events, data)
    };
    let mut inputs = Vec::with_capacity(files.len());
    let mut parents = String::new();
    let mut take = |f: &(String, Kind, String),
                    (events, data): (Events, Result<Data, Error>),
                    log: &mut Log<'_>|
     -> Result<(), Error> {
        log.replay(events);
        let mut data = data?;
        let provenance = data.metadata().get("Provenance");
        if !provenance.is_empty() {
            parents.push_str(&format!("{}:\n{provenance}\n\n", f.2));
        }
        inputs.push((f.0.clone(), Some(data)));
        Ok(())
    };
    if threads == 1 || files.len() < 2 {
        for f in &files {
            take(f, read(f), log)?;
        }
    } else {
        let all: Vec<_> = with_threads(threads, || files.par_iter().map(read).collect())
            .map_err(|e| Error::new(e.to_string()))?;
        for (f, result) in files.iter().zip(all) {
            take(f, result, log)?;
        }
    }
    let mut call = Call {
        args,
        env,
        log,
        inputs,
        outputs: Vec::new(),
    };
    (command.run)(&mut call)?;
    let Call {
        args,
        log,
        inputs,
        mut outputs,
        ..
    } = call;
    drop(inputs);
    if globals.provenance {
        let program = crate::manager::version_lines().join("\n") + "\n";
        for (_, data) in &mut outputs {
            let m = data.metadata();
            m.set("Provenance", line);
            m.set("ProgramProvenance", program.clone());
            m.set("WorkingDirectory", working_directory(env));
            if !parents.is_empty() {
                m.set("ParentProvenance", parents.clone());
            }
        }
    }
    outputs.sort_by_key(|(order, _)| *order);
    let storage = Storage {
        datatype: globals.volume_type,
        range: globals.volume_range,
    };
    for ((_, data), output) in outputs.iter_mut().zip(args.all_outputs()) {
        let mut events = Events::new(env.mode);
        let result = match data {
            Data::Metric(m) => m.write(&env.dir, &output.file, threads, &mut events),
            Data::Surface(s) => s.write(&env.dir, &output.file, threads, &mut events),
            Data::Volume(v) => v.write(&env.dir, &output.file, storage, &mut events),
        };
        log.replay(events);
        result?;
    }
    Ok(())
}

/// The working folder as Qt gives it: with `/` on every system.
fn working_directory(env: &Env) -> String {
    let dir = env.dir.to_string_lossy();
    if cfg!(windows) {
        dir.trim_start_matches(r"\\?\").replace('\\', "/")
    } else {
        dir.into_owned()
    }
}
