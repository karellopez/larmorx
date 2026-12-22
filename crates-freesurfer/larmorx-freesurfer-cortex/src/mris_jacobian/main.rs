// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_jacobian`'s program (`mris_jacobian/mris_jacobian.cpp` 1-306): the entry point [`run`]
//! (registered as `mris_jacobian` in the crate's `PROGRAMS`), [`main`], the options
//! ([`get_option`]) and the area ratios (`compute_area_ratios`, `log_ratios`, `invert_ratios`).
//!
//! `mris_jacobian [options] <original surface> <mapped surface> <output curvature>`. The version
//! options (`handleVersionOption`; only those: status 0), `Gdiag = DIAG_SHOW`, `ErrorInit`,
//! `DiagInit`; the options while the next argument starts with `-` (compared without case:
//! `--help`, `--usage`, `--version`, `-log`, `-invert`; then by the first letter: `N`, `V`, `?`,
//! `H`, `U`; anything else `unknown option <arg>` on standard error, status 1); fewer than three
//! arguments left: the help, status 1. The original surface read (`reading surface from
//! <name>...` on standard error; none: `<prog>: could not read surface file <name>`), its metric
//! properties computed and stored, its positions saved as original, the mapped surface's
//! positions read (none: `<prog>: could not read target surface <name>`), the properties
//! computed again; each vertex's area over its original area (at least 0.00001) times the total
//! area's ratio (1 with `-noscale`) into its curvature; `-log` the `log10` of each (at least
//! 0.00001); `-invert` `-1 / r` for each below 1 (at least 0.00001); the curvature written;
//! status 0 (the write's answer is not read: FS-1611).
//!
//! FreeSurfer's own threads (`OMP_NUM_THREADS`) run the surface read's and the metric
//! properties' loops; the port's run on the settings' threads, one answer for any count.

use std::io::Write;

use larmorx_core::defects::{FS_1611, FS_1612, FS_1613};
use larmorx_core::math::log10f_glibc;
use larmorx_freesurfer_core::cstd::atoi;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::sse::{div, mul};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_core::version::{get_version, handle_version_option};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::curvfile::write_curvature;
use larmorx_freesurfer_surf::metric::store_metric_properties;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::positions::save_vertex_positions;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::views::ORIGINAL_VERTICES;
use larmorx_freesurfer_surf::vpos::read_vertex_positions;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_jacobian";

/// `mris_jacobian.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_jacobian.help.xml");

/// `SMALL`: the smallest original area and ratio.
const SMALL: f64 = 0.00001;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// glibc's buffer of a standard output that is a pipe or a file: what a crash loses.
const STDOUT_BUFFER: usize = 4096;

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut Vec<u8>,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
    /// A crash (`reproduce`) that loses the standard output not yet written out.
    pub lost: bool,
}

/// `mris_jacobian`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is written when the run ends; a crash (`reproduce`) loses what FreeSurfer had
/// not written out (all but its full 4,096-byte buffers).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    g.comm = larmorx_freesurfer_core::random::comm_of(NAME);
    let mut cout: Vec<u8> = Vec::new();
    let (status, lost) = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
            lost: false,
        };
        let status = match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        };
        (
            status,
            r.lost || i32::from(status) == SEGFAULT || status == 134,
        )
    };
    let keep = if lost && g.notices.reproduce() {
        cout.len() / STDOUT_BUFFER * STDOUT_BUFFER
    } else {
        cout.len()
    };
    let _ = out.write_all(&cout[..keep]);
    let _ = out.flush();
    g.notices.print(err);
    status
}

/// The options `get_option` sets.
#[derive(Default)]
struct Options {
    log_flag: bool,
    invert_flag: bool,
    noscale: bool,
}

/// `print_usage()`: the help (`outputHelpXml`) on standard output.
fn print_usage(g: &mut Globals, r: &mut Run) {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own.
fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = rest[0][1..].to_owned();
    let is = |g: &mut Globals, n: &str| stricmp(g, &option, n) == 0;
    if is(g, "-help") || is(g, "-usage") {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "log") {
        o.log_flag = true;
        let _ = writeln!(r.err, "computing log of jacobian...");
        return Ok(0);
    }
    if is(g, "invert") {
        o.invert_flag = true;
        let _ = writeln!(r.err, "computing inverse of jacobian<1 locations...");
        return Ok(0);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'N') => {
            o.noscale = true;
            let _ = writeln!(r.out, "not scaling by total surface area");
            Ok(0)
        }
        Some(b'V') => {
            let Some(v) = rest.get(1) else {
                // FS-1612: `atoi(argv[2])` of `argv[argc]` (`NULL`)
                g.notices.add(
                    &FS_1612,
                    format!("{NAME}: option '{}' without its value: FreeSurfer reads a NULL argument and crashes (status 139)", rest[0]),
                );
                if g.notices.reproduce() {
                    r.lost = true;
                    return Err(Fatal::Exit(SEGFAULT));
                }
                let _ = writeln!(r.err, "{NAME}: option {} needs a vertex number", rest[0]);
                return Err(Fatal::Exit(1));
            };
            g.gdiag_no = atoi(v.as_bytes());
            Ok(1)
        }
        Some(b'?') | Some(b'H') | Some(b'U') => {
            print_usage(g, r);
            Err(Fatal::Exit(1))
        }
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// `std::isfinite` failed: `ErrorPrintf(ERROR_BADPARM, message)` (the program goes on).
fn not_finite(g: &mut Globals, r: &mut Run, message: &str) {
    log::error_printf(g, r.err, ERROR_BADPARM, message);
}

/// `compute_area_ratios(mris, noscale)`: each unripped vertex's original area raised to
/// `SMALL` (compared in `double`, stored as `float`), its curvature `area / (origarea * scale)`
/// in `float` (`scale = total_area / orig_area`, or 1); a ratio that is not finite reported.
fn compute_area_ratios(g: &mut Globals, r: &mut Run, mris: &mut Mris, noscale: bool) {
    let area_scale = if noscale {
        1.0f32
    } else {
        div(mris.total_area, mris.orig_area)
    };
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..n {
        let v = mris.vertex_mut(vno);
        if v.ripflag != 0 {
            continue;
        }
        if f64::from(v.origarea) < SMALL {
            v.origarea = SMALL as f32;
        }
        v.curv = div(v.area, mul(v.origarea, area_scale));
        if !v.curv.is_finite() {
            let (area, origarea) = (v.area, v.origarea);
            let f = |x: f32| larmorx_core::cfmt::pad(&larmorx_core::cfmt::f(f64::from(x), 1), 2);
            not_finite(
                g,
                r,
                &format!(
                    "vertex {vno} not finite (area {}, origarea {}, scale {}",
                    f(area),
                    f(origarea),
                    f(area_scale)
                ),
            );
        }
    }
}

/// `log_ratios(mris)`: each unripped vertex's curvature raised to `SMALL`, then `log10` of it
/// (C++'s `float` overload, glibc's `log10f`).
fn log_ratios(g: &mut Globals, r: &mut Run, mris: &mut Mris) {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..n {
        let v = mris.vertex_mut(vno);
        if v.ripflag != 0 {
            continue;
        }
        if f64::from(v.curv) < SMALL {
            v.curv = SMALL as f32;
        }
        v.curv = log10f_glibc(v.curv);
        if !v.curv.is_finite() {
            not_finite(g, r, &format!("vertex {vno} log not finite"));
        }
    }
}

/// `invert_ratios(mris)`: each unripped vertex's curvature raised to `SMALL`, then `-1 / r`
/// (`float`) where below 1.
fn invert_ratios(g: &mut Globals, r: &mut Run, mris: &mut Mris) {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..n {
        let v = mris.vertex_mut(vno);
        if v.ripflag != 0 {
            continue;
        }
        if f64::from(v.curv) < SMALL {
            v.curv = SMALL as f32;
        }
        if v.curv < 1.0 {
            v.curv = div(-1.0, v.curv);
        }
        if !v.curv.is_finite() {
            not_finite(g, r, &format!("vertex {vno} log not finite"));
        }
    }
}

/// The first vertex not ripped whose current position holds a NaN or an infinity.
fn first_non_finite(mris: &Mris) -> Option<usize> {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    (0..n).find(|&vno| {
        let v = mris.vertex(vno);
        v.ripflag == 0 && !(v.x.is_finite() && v.y.is_finite() && v.z.is_finite())
    })
}

/// `mris_jacobian`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, left) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    g.gdiag = DIAG_SHOW;
    g.progname = left[0].clone();
    diag_init(g, r.env, r.out);
    let mut o = Options::default();
    let mut rest: Vec<String> = left[1..].to_vec();
    while !rest.is_empty() && rest[0].starts_with('-') {
        let n = get_option(g, r, &mut o, &rest)?;
        let take = (1 + n).min(rest.len());
        rest.drain(..take);
    }
    if rest.len() < 3 {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    let (orig_surf, mapped_surf, out_fname) = (rest[0].clone(), rest[1].clone(), rest[2].clone());
    let _ = writeln!(r.err, "reading surface from {orig_surf}...");
    let env = r.env.clone();
    let mut sg = SurfGlobals::default();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    let Some(mut mris) = readwrite::read(g, &mut sg, &mut io, r.dir, &orig_surf, true)? else {
        let m = format!("{}: could not read surface file {orig_surf}", g.progname);
        log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    compute_metric_properties(g, &mut sg, &mut io, &mut mris)?;
    store_metric_properties(&mut mris);
    save_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
    if read_vertex_positions(g, &mut sg, &mut io, r.dir, &mut mris, &mapped_surf)? != NO_ERROR {
        let m = format!(
            "{}: could not read target surface {mapped_surf}",
            g.progname
        );
        log::error_exit(g, io.err, ERROR_BADPARM, &m)?;
        unreachable!("ErrorExit ends the program")
    }
    if let Some(vno) = first_non_finite(&mris) {
        // FS-1613: FreeSurfer's metric properties crash on a position that is not finite
        g.notices.add(
            &FS_1613,
            format!("{NAME}: the mapped surface {mapped_surf} holds a coordinate that is not finite (vertex {vno}): FreeSurfer crashes (status 139)"),
        );
        if g.notices.reproduce() {
            r.lost = true;
            return Err(Fatal::Exit(SEGFAULT));
        }
        let _ = writeln!(
            io.err,
            "{NAME}: the mapped surface {mapped_surf} holds a coordinate that is not finite (vertex {vno})"
        );
        return Err(Fatal::Exit(1));
    }
    compute_metric_properties(g, &mut sg, &mut io, &mut mris)?;
    drop(io);
    compute_area_ratios(g, r, &mut mris, o.noscale);
    if o.log_flag {
        log_ratios(g, r, &mut mris);
    }
    if o.invert_flag {
        invert_ratios(g, r, &mut mris);
    }
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    let written = write_curvature(g, &mut io, r.dir, &mut mris, &out_fname, None)?;
    std::mem::forget(mris);
    if written != NO_ERROR {
        // FS-1611: FreeSurfer ignores the writer's answer and ends with status 0
        g.notices.add(
            &FS_1611,
            format!("{NAME}: {out_fname} was not written: FreeSurfer ends with status 0"),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}
