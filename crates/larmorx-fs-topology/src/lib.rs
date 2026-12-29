// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's programs that make a cortex's first surface a sphere without holes, clean rooms.
//!
//! Each program is a module written from its spec (`specs/<program>.md`) and from black-box runs of the official program, on the
//! surfaces of [`larmorx_fs_surf`] and the services of [`larmorx_fs_core`]. [`PROGRAMS`] lists them, [`run`] runs one with
//! FreeSurfer's arguments: a program is a function of a [`Process`] (its streams, environment and defects' mode) and its arguments,
//! and ends with an exit status.
//!
//! | Program | Spec | Module |
//! |---|---|---|
//! | `mri_tessellate` | `specs/mri_tessellate.md` | [`mri_tessellate`] |
//! | `mris_defects_pointset` | `specs/mris_defects_pointset.md` | [`mris_defects_pointset`] |
//! | `mris_euler_number` | `specs/mris_euler_number.md` | [`mris_euler_number`] |
//! | `mris_extract_main_component` | `specs/mris_extract_main_component.md` | [`mris_extract_main_component`] |
//! | `mris_fix_topology` | `specs/freesurfer-mris-fix-topology.md`, `specs/mris_fix_topology.md` | [`mris_fix_topology`] |
//! | `mris_remove_intersection` | `specs/mris_remove_intersection.md` | [`mris_remove_intersection`] |
//! | `mris_topo_fixer` | `specs/mris_topo_fixer.md` | [`mris_topo_fixer`] |
#![forbid(unsafe_code)]

mod bubble;
mod crossed;
mod folds;
mod groups;
mod listed;
pub mod mri_tessellate;
pub mod mris_defects_pointset;
pub mod mris_euler_number;
pub mod mris_extract_main_component;
pub mod mris_fix_topology;
pub mod mris_remove_intersection;
pub mod mris_topo_fixer;
mod squares;

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::process::BUILD_ROOT;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::names::{file_name_type, format};
use larmorx_fs_surf::surface::Ripped;

/// A program's body: its arguments, the program's name first, to its exit status (or the call that ended it).
pub type Body = fn(&mut Process, &[Vec<u8>]) -> Result<i32, Stop>;

/// The programs, by FreeSurfer's names.
pub const PROGRAMS: &[(&str, Body)] = &[
    ("mri_tessellate", mri_tessellate::program),
    ("mris_defects_pointset", mris_defects_pointset::program),
    ("mris_euler_number", mris_euler_number::program),
    (
        "mris_extract_main_component",
        mris_extract_main_component::program,
    ),
    ("mris_fix_topology", mris_fix_topology::program),
    (
        "mris_remove_intersection",
        mris_remove_intersection::program,
    ),
    ("mris_topo_fixer", mris_topo_fixer::program),
];

/// The end of a program that reads a surface without a face: FreeSurfer's measures of it fail.
pub(crate) fn no_distances(p: &mut Process) -> Stop {
    let file = format!("{BUILD_ROOT}/utils/mrisurf_metricProperties.cpp");
    p.assert_failed(file.as_bytes(), 4260, b"mris->dist_nsize == 0")
}

/// A surface FreeSurfer's reader does not end on: one without a face, one whose text file says that vertices are taken out.
pub(crate) fn stands_whole(p: &mut Process, s: &Surface) -> Result<(), Stop> {
    if s.ripped.as_ref().is_some_and(Ripped::cuts) {
        let file = format!("{BUILD_ROOT}/utils/mrisurf_topology.cpp");
        return Err(p.assert_failed(file.as_bytes(), 1246, b"!v->ripflag"));
    }
    if s.mesh.faces().is_empty() {
        return Err(no_distances(p));
    }
    Ok(())
}

/// Whether the surfaces' writer wrote a file of this name, by what it answered: 0, but 1 for an STL file.
pub(crate) fn was_written(p: &mut Process, name: &[u8], answer: i32) -> bool {
    let is_stl = file_name_type(p, name) == format::STL;
    answer == i32::from(is_stl)
}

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
    let status = body(&mut process, &argv).unwrap_or_else(Stop::status);
    let notices = process.take_notices();
    notices.print(process.err());
    process.flush();
    // (as the system tells it: a writer's answer may be a number below 0)
    Some(status & 255)
}
