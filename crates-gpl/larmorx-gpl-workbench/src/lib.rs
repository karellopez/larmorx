// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Connectome Workbench's `wb_command` surface commands, bit for bit with Workbench 2.2.1.
//!
//! [`run`] takes `wb_command`'s arguments (`["-metric-mask", "in.func.gii", ...]`): the global
//! options, the information options (`-help`, `-version`, ...) and the commands of
//! [`commands::COMMANDS`], with the original's messages, exit statuses and files.
//!
//! - [`manager`]: the global options, the information options, the choice of the command.
//! - [`params`]: a command's declared parameters and options: parsing, help text, completion hints.
//! - [`commands`]: one module per command.
//! - [`files`]: GIFTI, metric and surface files, palettes, label tables, affines, NIfTI headers.
//! - [`qt`]: what Workbench takes from Qt that reaches its results: the XML parser, the parsing
//!   and printing of numbers.
//!
//! The working folder, the thread count and D13's mode come in [`Env`]; nothing is read from the
//! process.
#![forbid(unsafe_code)]

pub mod closest;
pub mod commands;
mod dilation;
pub mod error;
pub mod fileinfo;
pub mod files;
mod geodesic;
pub mod heap;
pub mod log;
pub mod manager;
pub mod maths;
pub mod params;
pub mod qt;
mod quick;
mod resampling;
mod ribbon;
mod space;
mod spline;
pub mod topology;
mod winding;

use std::io::Write;
use std::path::PathBuf;

use larmorx_core::defects::UpstreamDefects;

pub use error::Error;

/// The version of Workbench these commands reproduce.
pub const WORKBENCH_VERSION: &str = "2.2.1";

/// The exit status of a failed command (`return -1` in the original).
pub const EXIT_FAILURE: u8 = 255;

/// How a call runs.
#[derive(Clone, Debug)]
pub struct Env {
    /// D13: the original's defects corrected (the default) or reproduced.
    pub mode: UpstreamDefects,
    /// The thread count, 0 for every logical CPU; the results do not depend on it.
    pub threads: usize,
    /// The folder relative names start in, and the `WorkingDirectory` of the outputs' metadata.
    pub dir: PathBuf,
}

/// Runs `wb_command` with `args` (without the program's name); returns its exit status.
pub fn run(args: &[String], env: &Env, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    manager::run(args, env, out, err)
}
