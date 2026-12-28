// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's programs that turn the finished surfaces into what people publish, clean rooms: the cortical ribbon, the labels,
//! the tables of areas and thicknesses.
//!
//! Each program is a module written from its spec (`specs/<program>.md`) and from black-box runs of the official program, on the
//! surfaces of [`larmorx_fs_surf`] and the services of [`larmorx_fs_core`]. [`PROGRAMS`] lists them, [`run`] runs one with
//! FreeSurfer's arguments: a program is a function of a [`Process`] (its streams, environment and defects' mode) and its arguments,
//! and ends with an exit status.
//!
//! | Program | Spec | Module |
//! |---|---|---|
//! | `mri_brainvol_stats` | `specs/mri_brainvol_stats.md` | [`mri_brainvol_stats`] |
//! | `mri_label2label` | `specs/mri_label2label.md` | [`mri_label2label`] |
//! | `mri_surf2volseg` | `specs/mri_surf2volseg.md` | [`mri_surf2volseg`] |
//! | `mris_convert` | `specs/mris_convert.md` | [`mris_convert`] |
//! | `mris_curvature_stats` | `specs/mris_curvature_stats.md` | [`mris_curvature_stats`] |
//! | `mris_jacobian` | `specs/mris_jacobian.md` | [`mris_jacobian`] |
//! | `mris_label2annot` | `specs/mris_label2annot.md` | [`mris_label2annot`] |
//! | `mris_volmask` | `specs/mris_volmask.md` | [`mris_volmask`] |
//! | `mrisp_paint` | `specs/mrisp_paint.md` | [`mrisp_paint`] |
#![forbid(unsafe_code)]

mod about;
mod annotation;
mod bits;
mod held;
mod loading;
pub mod mri_brainvol_stats;
pub mod mri_label2label;
pub mod mri_surf2volseg;
pub mod mris_convert;
pub mod mris_curvature_stats;
pub mod mris_jacobian;
pub mod mris_label2annot;
pub mod mris_volmask;
pub mod mrisp_paint;
mod nearest;
mod numbers;
mod on_surface;

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};

/// A program's body: its arguments, the program's name first, to its exit status (or the call that ended it).
pub type Body = fn(&mut Process, &[Vec<u8>]) -> Result<i32, Stop>;

/// The programs, by FreeSurfer's names.
pub const PROGRAMS: &[(&str, Body)] = &[
    ("mri_brainvol_stats", mri_brainvol_stats::program),
    ("mri_label2label", mri_label2label::program),
    ("mri_surf2volseg", mri_surf2volseg::program),
    ("mris_convert", mris_convert::program),
    ("mris_curvature_stats", mris_curvature_stats::program),
    ("mris_jacobian", mris_jacobian::program),
    ("mris_label2annot", mris_label2annot::program),
    ("mris_volmask", mris_volmask::program),
    ("mrisp_paint", mrisp_paint::program),
];

/// Runs the program `name` with FreeSurfer's arguments: its exit status, `None` for a program this crate does not have. The
/// notices of the defects met are written on standard error at the end.
pub fn run(
    name: &str,
    args: &[Vec<u8>],
    env: Environment,
    mode: UpstreamDefects,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
) -> Option<i32> {
    let (_, body) = PROGRAMS.iter().find(|(n, _)| *n == name)?;
    let mut argv = vec![name.as_bytes().to_vec()];
    argv.extend_from_slice(args);
    let mut process = Process::new(env, mode, out, err);
    process.progname = argv[0].clone();
    process.set_io_threads(thread_count(process.env.get("OMP_NUM_THREADS")));
    // (what the system keeps of a status: one byte)
    let status = body(&mut process, &argv).unwrap_or_else(Stop::status) & 0xff;
    let notices = process.take_notices();
    notices.print(process.err());
    process.flush();
    Some(status)
}
