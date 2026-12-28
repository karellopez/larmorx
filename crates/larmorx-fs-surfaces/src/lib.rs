// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's surface programs, clean rooms.
//!
//! Each program is a module written from its spec (`specs/<program>.md`) and from black-box runs of the official program, on the
//! surfaces of [`larmorx_fs_surf`] and the services of [`larmorx_fs_core`]. [`PROGRAMS`] lists them, [`run`] runs one with
//! FreeSurfer's arguments: a program is a function of a [`Process`] (its streams, environment and defects' mode) and its arguments,
//! and ends with an exit status.
//!
//! | Program | Spec | Module |
//! |---|---|---|
//! | `mris_anatomical_stats` | `specs/mris_anatomical_stats.md` | [`mris_anatomical_stats`] |
//! | `mris_autodet_gwstats` | `specs/mris_autodet_gwstats.md` | [`mris_autodet_gwstats`] |
//! | `mris_curvature` | `specs/freesurfer-mris-curvature.md`, `specs/mris_curvature.md` | [`mris_curvature`] |
//! | `mris_expand` | `specs/mris_expand.md` | [`mris_expand`] |
//! | `mris_inflate` | `specs/freesurfer-mris-inflate.md`, `specs/mris_inflate.md` | [`mris_inflate`] |
//! | `mris_register` | `specs/freesurfer-mris-register.md`, `specs/mris_register.md` | [`mris_register`] |
//! | `mris_remesh` | `specs/mris_remesh.md` | [`mris_remesh`] |
//! | `mris_sphere` | `specs/freesurfer-mris-sphere.md`, `specs/mris_sphere.md` | [`mris_sphere`] |
//! | `mris_smooth` | `specs/mris_smooth.md` | [`mris_smooth`] |
//! | `mris_place_surface` | `specs/freesurfer-mris-place-surface.md`, `specs/mris_place_surface.md` | [`mris_place_surface`] |
#![forbid(unsafe_code)]

mod host;
pub mod mris_anatomical_stats;
pub mod mris_autodet_gwstats;
pub mod mris_curvature;
pub mod mris_expand;
pub mod mris_inflate;
pub mod mris_place_surface;
pub mod mris_register;
pub mod mris_remesh;
pub mod mris_smooth;
pub mod mris_sphere;
mod volumes;

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};

/// A program's body: its arguments, the program's name first, to its exit status (or the call that ended it).
pub type Body = fn(&mut Process, &[Vec<u8>]) -> Result<i32, Stop>;

/// The programs, by FreeSurfer's names.
pub const PROGRAMS: &[(&str, Body)] = &[
    ("mris_anatomical_stats", mris_anatomical_stats::program),
    ("mris_autodet_gwstats", mris_autodet_gwstats::program),
    ("mris_curvature", mris_curvature::program),
    ("mris_expand", mris_expand::program),
    ("mris_inflate", mris_inflate::program),
    ("mris_place_surface", mris_place_surface::program),
    ("mris_register", mris_register::program),
    ("mris_remesh", mris_remesh::program),
    ("mris_smooth", mris_smooth::program),
    ("mris_sphere", mris_sphere::program),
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
    process.err_unused = true;
    process.set_io_threads(thread_count(process.env.get("OMP_NUM_THREADS")));
    let status = body(&mut process, &argv).unwrap_or_else(Stop::status);
    let notices = process.take_notices();
    notices.print(process.err());
    process.flush();
    Some(status)
}
