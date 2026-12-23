// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_brainvol_stats`' program (`mri_brainvol_stats/mri_brainvol_stats.cpp`): the entry point
//! [`run`] (registered as `mri_brainvol_stats` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mri_brainvol_stats --subject <subject> [--sd <subjects folder>]` (FreeSurfer's
//! `ArgumentParser`, without a help): the subject's brain volumes counted in its segmentation and
//! computed from its surfaces (`ComputeBrainVolumeStats2`, the "CSF" label with the ventricles),
//! reported on standard output and written to `<subjects>/<subject>/stats/brainvol.stats`.
//!
//! FreeSurfer counts on its OpenMP threads, the port on the settings'; the counts are exact in
//! either order.

use std::io::Write;

use larmorx_freesurfer_core::argparse::{ArgType, ArgumentParser, Value};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::brainvol::compute_brain_volume_stats2;
use larmorx_freesurfer_volume::cma::cache_brain_volume_stats;

use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_brainvol_stats";

/// `mri_brainvol_stats`' entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `mri_brainvol_stats`' `main`. It never sets `Progname`: FreeSurfer's library messages name it
/// `no name`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let mut parser = ArgumentParser::new(g, r.err)?;
    parser.add_argument2(g, r.err, "-s", "--subject", 1, ArgType::String, true)?;
    parser.add_argument(g, r.err, "--sd", 1, ArgType::Unknown, false)?;
    parser.parse(g, r.env, r.out, r.err, &argv, output_help_xml)?;
    let mut text = |g: &mut Globals, name: &str| -> Result<String, Fatal> {
        Ok(match parser.retrieve(g, r.err, name, "std::string")? {
            Value::Str(s) => s,
            _ => String::new(),
        })
    };
    let mut subjdir = text(g, "sd")?;
    let subject = text(g, "subject")?;
    if subjdir.is_empty() {
        match r.env.get("SUBJECTS_DIR") {
            Some(s) => subjdir = s.to_string_lossy().into_owned(),
            None => log::fatal(
                g,
                r.err,
                1,
                "must set SUBJECTS_DIR or specify path with the --sd flag",
            )?,
        }
    }
    let dir = r.dir;
    let mut lta_io = GcaLtaIo { env: r.env };
    let mut sg = SurfGlobals::default();
    let stats = compute_brain_volume_stats2(
        g,
        &mut sg,
        &mut r.io(),
        &mut lta_io,
        dir,
        &subject,
        &subjdir,
        true,
    )?;
    cache_brain_volume_stats(g, r.err, dir, &stats, &subject, &subjdir)
}
