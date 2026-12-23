// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_extract_main_component`'s program (`mri_mc/mris_extract_main_component.cpp`, `main` and
//! `usage_exit`): the entry point [`run`] (registered as `mris_extract_main_component` in the
//! crate's `PROGRAMS`) and [`main`].
//!
//! `mris_extract_main_component <input_surface> <output_surface>`: fewer than two arguments give
//! the help on standard output and status 255 (`exit(-1)`); more are ignored. The input read by
//! `MRISread` (to tkregister space); a surface that cannot be read is
//! `<argv[0]>: could not load surface <input>` (`ErrorExit(ERROR_NOFILE)`, status 255). Then
//! `MRISextractMainComponent(mris, 0, 1, NULL)` (its messages on standard error), the main
//! component written by `MRISwrite`, both surfaces freed and `\ndone\n\n` on standard error,
//! status 0. FreeSurfer ignores the writer's answer (FS-1396: by default status 1 when the output
//! cannot be written). FreeSurfer has no threads of its own here; the read's loops run on the
//! settings' threads (fs.surf), with one answer for any count.

use std::io::Write;

use larmorx_core::defects::FS_1396;
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_deform::extract::extract_main_component_owned;
use larmorx_freesurfer_io::streams::Io;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::alloc;
use larmorx_freesurfer_surf::names::{MRIS_STL_FILE, mris_file_name_type};
use larmorx_freesurfer_surf::readwrite;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_extract_main_component";

/// `mris_extract_main_component.help.xml`, the text `usage_exit` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_extract_main_component.help.xml");

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
}

/// `mris_extract_main_component`'s entry point: its original arguments (without the program's
/// name), the settings, the two streams; the exit status. The notices of the run follow on
/// standard error. Standard output is passed on as the C library would write it; a crash (`reproduce`, status 139)
/// loses it, as FreeSurfer's unflushed buffer.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let streams = cstdout::streams(&g, out);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    streams.finish(status == 139 && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// `usage_exit(code)`: the help (`outputHelpXml`) on standard output, then the end with `code`.
fn usage_exit(g: &mut Globals, r: &mut Run, code: i32) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(code)
}

/// `main(argc, argv)` with `args` = `argv[1..]`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    g.progname = NAME.to_owned();
    if args.len() < 2 {
        return Err(usage_exit(g, r, -1));
    }
    let mut sg = SurfGlobals::default();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    let Some(mris_in) = readwrite::read(g, &mut sg, &mut io, r.dir, &args[0], true)? else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not load surface {}", args[0]),
        )?;
        unreachable!("ErrorExit returns only for the code 0");
    };
    // the input is not needed after it: the main component is made in its own arrays (the same
    // surface as FreeSurfer's copy; no second surface: memory and time, relay 64)
    let mut mris_out = extract_main_component_owned(g, &mut sg, &mut io, mris_in, true, None)?;
    let answer = readwrite::write(g, &mut io, r.dir, &mut mris_out, &args[1])?;
    // the writers' answer: NO_ERROR, or for STL 1 when written
    let failed = if mris_file_name_type(g, &args[1]) == MRIS_STL_FILE {
        answer == 0
    } else {
        answer != 0
    };
    if failed {
        g.notices.add(
            &FS_1396,
            format!(
                "{NAME}: the output {} was not written: FreeSurfer ends with status 0",
                args[1]
            ),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    let mut mo = Some(mris_out);
    alloc::free(g, io.err, &mut mo);
    let _ = write!(io.err, "\ndone\n\n");
    Ok(())
}
