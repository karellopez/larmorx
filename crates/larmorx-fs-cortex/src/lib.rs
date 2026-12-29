// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's programs between images and the cortex, clean rooms.
//!
//! Each program is a module written from its spec (`specs/<program>.md`) and from black-box runs of the official program, on the
//! surfaces of [`larmorx_fs_surf`] and the services of [`larmorx_fs_core`]. [`PROGRAMS`] lists them, [`run`] runs one with
//! FreeSurfer's arguments: a program is a function of a [`Process`] (its streams, environment and defects' mode) and its arguments,
//! and ends with an exit status.
//!
//! | Program | Spec | Module |
//! |---|---|---|
//! | `bbregister` | `specs/bbregister.md` | [`bbregister`] |
//! | `mri_fwhm` | `specs/mri_fwhm.md` | [`mri_fwhm`] |
//! | `fslregister`, `mni152reg` | `specs/fslregister.md` | [`fslregister`] |
//! | `mri_label2vol` | `specs/mri_label2vol.md` | [`mri_label2vol`] |
//! | `mri_segreg` | `specs/mri_segreg.md` | [`mri_segreg`] |
//! | `mri_surf2surf` | `specs/mri_surf2surf.md` | [`mri_surf2surf`] |
//! | `mri_surfcluster` | `specs/mri_surfcluster.md` | [`mri_surfcluster`] |
//! | `mri_vol2surf` | `specs/mri_vol2surf.md` | [`mri_vol2surf`] |
//! | `mris_preproc` | `specs/mris_preproc.md` | [`mris_preproc`] |
//! | `tkregister2_cmdl` | `specs/tkregister2_cmdl.md` | [`tkregister2`] |
//!
//! For other programs on surfaces: the vertex nearest to a point ([`nearest`]), values from one registered sphere to another ([`mapping`]),
//! averages with the neighbours' ([`blur`]), clusters ([`clusters`]), paint files ([`paint`]).
#![forbid(unsafe_code)]

mod annotation;
mod apart;
pub mod bbregister;
pub mod blur;
pub mod clusters;
mod files;
pub mod fslregister;
mod gifti;
pub mod mapping;
pub mod mri_fwhm;
pub mod mri_label2vol;
pub mod mri_segreg;
pub mod mri_surf2surf;
pub mod mri_surfcluster;
pub mod mri_vol2surf;
pub mod mris_preproc;
pub mod nearest;
pub mod paint;
mod patch;
mod script;
mod shared;
mod speech;
mod steps;
mod streams;
pub mod tkregister2;

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};

use streams::Holding;

/// The exit statuses of a program that FreeSurfer ends by a crash (a segmentation fault, an abort).
const CRASHED: i32 = 139;
const ABORTED: i32 = 134;

/// A program's body: its arguments, the program's name first, to its exit status (or the call that ended it).
pub type Body = fn(&mut Process, &[Vec<u8>]) -> Result<i32, Stop>;

/// The programs, by FreeSurfer's names.
pub const PROGRAMS: &[(&str, Body)] = &[
    ("bbregister", bbregister::program),
    ("mri_fwhm", mri_fwhm::program),
    ("fslregister", fslregister::program),
    ("mni152reg", fslregister::mni152reg::program),
    ("mri_label2vol", mri_label2vol::program),
    ("mri_segreg", mri_segreg::program),
    ("mri_surf2surf", mri_surf2surf::program),
    ("mri_surfcluster", mri_surfcluster::program),
    ("mri_vol2surf", mri_vol2surf::program),
    ("mris_preproc", mris_preproc::program),
    ("tkregister2_cmdl", tkregister2::program),
];

/// Those of them that are scripts in FreeSurfer: what they say is written at once.
const SCRIPTS: &[&str] = &["bbregister", "fslregister", "mni152reg", "mris_preproc"];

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
    let holding = Holding {
        block: Some(match SCRIPTS.contains(&name) {
            true => 0,
            false => streams::BLOCK,
        }),
        first_line: false,
    };
    let (out, err, pending) = streams::streams(out, err, holding);
    let mut process = Process::new(env, mode, Box::new(out), Box::new(err));
    process.progname = argv[0].clone();
    process.set_io_threads(thread_count(process.env.get("OMP_NUM_THREADS")));
    let status = body(&mut process, &argv).unwrap_or_else(Stop::status);
    if matches!(status, CRASHED | ABORTED) {
        pending.lose();
    }
    let notices = process.take_notices();
    notices.print(process.err());
    process.flush();
    Some(status)
}
