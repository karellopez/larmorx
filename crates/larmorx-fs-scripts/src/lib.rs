// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's scripts, clean rooms: what recon-all starts beside its programs, and small programs that they and it run.
//!
//! In FreeSurfer each is a text for a shell that starts a program for every line it prints and every step it makes. Here a script is a
//! function of a [`Process`] (its streams, environment and defects' mode) and its arguments, as every other program is, and its steps are
//! the clean rooms of the programs it runs, called as functions ([`steps`]): nothing is started, and nothing is written that nobody
//! reads. Each is written from its spec (`specs/<script>.md`) and from black-box runs of the official script. [`PROGRAMS`] lists them,
//! [`run`] runs one with FreeSurfer's arguments.
//!
//! | Script | Spec | Module |
//! |---|---|---|
//! | `UpdateNeeded`, `fs-check-os`, `fs-check-version`, `fsr-checkxopts` | `specs/freesurfer-small-scripts.md` | [`checks`] |
//! | `csvprint` | `specs/freesurfer-small-scripts.md` | [`csvprint`] |
//! | `defect2seg` | `specs/defect2seg.md` | [`defect2seg`] |
//! | `extract_talairach_avi_QA.awk` | `specs/freesurfer-classic-small.md` | `talairach_qa` |
//! | `fname2stem` | `specs/freesurfer-small-scripts.md` | [`names`] |
//! | `fs_temp_dir` | `specs/freesurfer-classic-small.md` | `temporary` |
//! | `fscalc` | `specs/fscalc.md` | [`fscalc`] |
//! | `fsr-getxopts` | `specs/fsr-getxopts.md` | `experts` |
//! | `label-cortex` | `specs/label-cortex.md` | [`label_cortex`] |
//! | `longmc`, `rca-base-init`, `rca-long-tp-init` | `specs/freesurfer-small-scripts.md` | [`longitudinal`] |
//! | `make_upright` | `specs/freesurfer-small-scripts.md` | [`make_upright`] |
//! | `mergeseg` | `specs/mergeseg.md` | [`mergeseg`] |
//! | `mri_cor2label` | `specs/mri_cor2label.md` | [`mri_cor2label`] |
//! | `mri_mergelabels` | `specs/mri_mergelabels.md` | [`mri_mergelabels`] |
//! | `mri_relabel_hypointensities` | `specs/mri_relabel_hypointensities.md` | [`mri_relabel_hypointensities`] |
//! | `mri_volsynth` | `specs/mri_volsynth.md` | [`mri_volsynth`] |
//! | `pctsurfcon` | `specs/pctsurfcon.md` | [`pctsurfcon`] |
//! | `rca-config`, `rca-config2csh` | `specs/freesurfer-small-scripts.md` | [`config`] |
//! | `rca-surfreg` | `specs/rca-surfreg.md` | [`rca_surfreg`] |
//! | `seg2cc` | `specs/seg2cc.md` | [`seg2cc`] |
//! | `vertexvol` | `specs/vertexvol.md` | [`vertexvol`] |
//!
//! What they share: the shell's and the system's small programs ([`shell`]), the log, its first and its last lines ([`frame`]), the
//! options' files ([`experts`]), FreeSurfer's data files ([`outside`]).
#![forbid(unsafe_code)]

pub mod checks;
pub mod config;
pub mod csvprint;
pub mod defect2seg;
mod experts;
mod frame;
pub mod fscalc;
pub mod label_cortex;
pub mod longitudinal;
pub mod make_upright;
pub mod mergeseg;
pub mod mri_cor2label;
pub mod mri_mergelabels;
pub mod mri_relabel_hypointensities;
pub mod mri_volsynth;
pub mod names;
mod outside;
pub mod pctsurfcon;
mod python;
pub mod rca_surfreg;
pub mod seg2cc;
mod shell;
mod steps;
mod talairach_qa;
mod temporary;
pub mod vertexvol;

#[doc(hidden)]
pub use steps::{StandIns, stand_in};

use std::io::Write;

use larmorx_core::defects::{Notices, UpstreamDefects};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};

/// The exit statuses of a program that FreeSurfer ends by a crash (a segmentation fault, an abort).
const CRASHED: i32 = 139;
const ABORTED: i32 = 134;

/// A program's body: its arguments, the program's name first, to its exit status (or the call that ended it).
pub type Body = fn(&mut Process, &[Vec<u8>]) -> Result<i32, Stop>;

/// The scripts, by FreeSurfer's names.
pub const PROGRAMS: &[(&str, Body)] = &[
    ("UpdateNeeded", checks::update_needed),
    ("csvprint", csvprint::program),
    ("defect2seg", defect2seg::program),
    ("extract_talairach_avi_QA.awk", talairach_qa::program),
    ("fname2stem", names::fname2stem),
    ("fs-check-os", checks::fs_check_os),
    ("fs-check-version", checks::fs_check_version),
    ("fsr-checkxopts", checks::fsr_checkxopts),
    ("fsr-getxopts", experts::program),
    ("fs_temp_dir", temporary::program),
    ("fscalc", fscalc::program),
    ("label-cortex", label_cortex::program),
    ("longmc", longitudinal::longmc),
    ("make_upright", make_upright::program),
    ("mergeseg", mergeseg::program),
    ("mri_cor2label", mri_cor2label::program),
    ("mri_mergelabels", mri_mergelabels::program),
    (
        "mri_relabel_hypointensities",
        mri_relabel_hypointensities::program,
    ),
    ("mri_volsynth", mri_volsynth::program),
    ("pctsurfcon", pctsurfcon::program),
    ("rca-base-init", longitudinal::rca_base_init),
    ("rca-config", config::rca_config),
    ("rca-config2csh", config::rca_config2csh),
    ("rca-long-tp-init", longitudinal::rca_long_tp_init),
    ("rca-surfreg", rca_surfreg::program),
    ("seg2cc", seg2cc::program),
    ("vertexvol", vertexvol::program),
];

/// The programs that are no scripts in FreeSurfer: their standard output goes out in blocks, and what one that crashes still held is lost.
const COMPILED: [&str; 3] = [
    "mri_cor2label",
    "mri_relabel_hypointensities",
    "mri_volsynth",
];

/// Runs any program that a script can start as the script starts it, both its streams together in `out` as they stand in the script's log: its
/// exit status, `None` for a program without a clean room here. How a comparison sees the order of the lines.
#[doc(hidden)]
pub fn as_step(
    argv: &[Vec<u8>],
    env: &Environment,
    mode: UpstreamDefects,
    out: &mut dyn Write,
) -> Option<i32> {
    let ended = steps::launch(argv, env, mode, |_, text| {
        let _ = out.write_all(text);
    })?;
    Some(ended.status)
}

/// Runs the script `name` with FreeSurfer's arguments: its exit status, `None` for a script this crate does not have. The
/// notices of the defects met are written on standard error at the end.
pub fn run(
    name: &str,
    args: &[Vec<u8>],
    env: Environment,
    mode: UpstreamDefects,
    mut out: Box<dyn Write + Send>,
    mut err: Box<dyn Write + Send>,
) -> Option<i32> {
    let (_, body) = PROGRAMS.iter().find(|(n, _)| *n == name)?;
    let mut argv = vec![name.as_bytes().to_vec()];
    argv.extend_from_slice(args);
    if COMPILED.contains(&name) {
        let ended = steps::launch(&argv, &env, mode, |from, text| {
            let to = match from {
                steps::Stream::Out => &mut out,
                steps::Stream::Err => &mut err,
            };
            // (a stream that is closed is no error of the program's)
            let _ = to.write_all(text).and_then(|()| to.flush());
        })?;
        let mut notices = Notices::new(mode);
        notices.extend(ended.notices);
        notices.print(&mut err);
        return Some(ended.status);
    }
    let mut process = Process::new(env, mode, out, err);
    process.progname = argv[0].clone();
    process.set_io_threads(thread_count(process.env.get("OMP_NUM_THREADS")));
    let status = body(&mut process, &argv).unwrap_or_else(Stop::status);
    let notices = process.take_notices();
    notices.print(process.err());
    process.flush();
    Some(status)
}
