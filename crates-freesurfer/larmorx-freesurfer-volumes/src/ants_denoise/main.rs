// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `AntsDenoiseImageFs`'s `main` (`AntsDenoiseImageFs.cpp` 27-97): the entry point [`run`]
//! (registered as `AntsDenoiseImageFs` in the crate's `PROGRAMS`) and [`main`].
//!
//! `AntsDenoiseImageFs -i <in> -o <out> [--rician]`, read by FreeSurfer's `ArgumentParser` (its
//! messages and statuses; `-h` the help of `AntsDenoiseImageFs.help.xml`). The input is read
//! (`MRIread`; FS-1333 when it cannot be), then each frame in turn is made an ITK image
//! (`toITKImage`: the voxel sizes as spacing; a size of 0: ITK's exception, FS-1330), denoised by
//! the adaptive non-local means filter with FreeSurfer's settings (patch radius 1, search radius
//! 2, local mean and variance radius 1, ε 1e-5, mean threshold 0.95, variance threshold 0.5,
//! smoothing variance 2; Gaussian noise, Rician with `--rician`) and stored back into the volume
//! with `MRIsetVoxVal` (the input's type: a `uchar` volume's values rounded); the volume is
//! written (`MRIwrite`) and the program ends with status 0, nothing printed.
//!
//! **Threads.** FreeSurfer runs the filter on one thread; the port runs it on larmorx's thread
//! count with the one-thread output (`larmorx_image::adaptive_denoising`).
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-ants-denoise.md`):
//! - **FS-1333**: an input that cannot be read: FreeSurfer crashes (status 139) after the
//!   reader's message (`reproduce`); by default status 1 after it.
//! - **FS-1334**: an output that cannot be written ends with status 0 (`reproduce`); by default
//!   with the writer's status, noted.
//! - **FS-1330**: ITK's exception on a voxel size of 0 (see `super::super::ants_n4::main`).
//! - ANTS-43 of the denoiser (`larmorx_image::adaptive_denoising`; `--rician` only): corrected by
//!   default, as in larmorx's ANTs port. ANTS-44 (a mask) cannot arise: FreeSurfer gives no mask.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1333, FS_1334};
use larmorx_freesurfer_core::argparse::{ArgType, ArgumentParser, Value, output_help_xml};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::romp;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::MGZ_INTENT_UNKNOWN;
use larmorx_image::VolumeRef;
use larmorx_image::adaptive_denoising::{AdaptiveNlmParameters, adaptive_non_local_means};

use crate::ants_n4::itk::{load_itk_image, to_itk_image};
use crate::ants_n4::main::itk_throw;
use crate::mri_mask::main::Cout;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "AntsDenoiseImageFs";

/// `AntsDenoiseImageFs.help.xml`, the help `ArgumentParser` prints.
pub const HELP_XML: &[u8] = include_bytes!("AntsDenoiseImageFs.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// The status of a process ended by `SIGABRT` (an uncaught exception).
const ABORT: i32 = 134;

/// `AntsDenoiseImageFs`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error
/// (`larmorx: ...`).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.stderr.read_write = system::stderr_read_write();
    let mut cout = Cout::new(&g);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut r = crate::ants_n4::main::Run {
            out: &mut cout,
            err: &mut terr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
            threads: settings.threads,
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    let keep = if matches!(i32::from(status), ABORT | SEGFAULT) && g.notices.reproduce() {
        cout.kept_by_crash()
    } else {
        cout.buf.len()
    };
    let _ = out.write_all(&cout.buf[..keep]);
    let _ = out.flush();
    g.notices.print(err);
    status
}

/// `main(argc, argv)` on the arguments after the program's name.
pub fn main(
    g: &mut Globals,
    r: &mut crate::ants_n4::main::Run,
    args: &[String],
) -> Result<(), Fatal> {
    let mut av = Vec::with_capacity(args.len() + 1);
    av.push(NAME.to_owned());
    av.extend(args.iter().cloned());
    let mut parser = ArgumentParser::new(g, r.err)?;
    parser.add_help(g, r.err, HELP_XML)?;
    parser.add_argument2(g, r.err, "-i", "--input", 1, ArgType::String, true)?;
    parser.add_argument2(g, r.err, "-o", "--output", 1, ArgType::String, true)?;
    parser.add_argument(g, r.err, "--rician", 0, ArgType::Unknown, false)?;
    parser.parse(g, r.env, r.out, r.err, &av, output_help_xml)?;

    let inputname = match parser.retrieve(g, r.err, "input", "std::string")? {
        Value::Str(s) => s,
        _ => String::new(),
    };
    let outputname = match parser.retrieve(g, r.err, "output", "std::string")? {
        Value::Str(s) => s,
        _ => String::new(),
    };
    let dir: Option<&Path> = r.dir;
    let Some(mut mri) = mri_read_volume(g, r.out, r.err, r.env, dir, &inputname)? else {
        g.notices.add(
            &FS_1333,
            if g.notices.reproduce() {
                format!("{NAME}: the input could not be read: FreeSurfer crashes")
            } else {
                format!("{NAME}: the input could not be read: an error (FreeSurfer crashes)")
            },
        );
        return Err(Fatal::Exit(if g.notices.reproduce() {
            SEGFAULT
        } else {
            1
        }));
    };
    let rician = parser.exists(g, r.err, "rician")?;
    let threads = romp::run_threads(r.threads);
    for frame in 0..mri.nframes {
        let image = match to_itk_image(g, r.err, &mri, frame)? {
            Ok(i) => i,
            Err(e) => return Err(itk_throw(g, r, NAME, &e)),
        };
        let mut p = AdaptiveNlmParameters::denoise_image(3, rician);
        p.upstream_defects = g.notices.mode();
        p.glibc_math = g.notices.reproduce();
        let result = adaptive_non_local_means(
            VolumeRef::new(&image.data, &image.grid.size, &image.grid.spacing),
            None,
            &p,
            threads,
        )
        .map_err(|_| Fatal::Exit(1))?;
        g.notices.extend(result.notices);
        drop(image);
        load_itk_image(g, r.err, &mut mri, &result.denoised, frame)?;
    }
    let st = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        &mut mri,
        &outputname,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    if st != 0 {
        g.notices.add(
            &FS_1334,
            if g.notices.reproduce() {
                format!("{NAME}: the output could not be written (status {st}): status 0, as in FreeSurfer")
            } else {
                format!("{NAME}: the output could not be written: status {st} (FreeSurfer ends with 0)")
            },
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(st));
        }
    }
    Ok(())
}
