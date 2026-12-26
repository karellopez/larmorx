// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_smooth`'s program (`mris_smooth/mris_smooth.cpp` 1-517): the entry point [`run`]
//! (registered as `mris_smooth` in the crate's `PROGRAMS`), [`main`] and the options
//! ([`get_option`]).
//!
//! `mris_smooth [options] <input surface> <output surface>`. The command line kept for the
//! surface (`getAllInfo`), then the version options (their count taken from `argc`); the options
//! while the next argument starts with `-`, compared without case: `--help` and `--usage` (the
//! help on standard output, status 1), `--version` (the version on standard error, status 1),
//! `nbrs <n>`, `normalize`, `nw`, `gt <pct>`, `seed <n>`, `area`; then by the first letter: `M
//! <momentum>`, `G <norm> <steps>`, `D <n>`, `V <vno>`, `W <n>` (also `DIAG_WRITE`), `?`, `H`, `U`
//! (the help, status 1), `R`, `B <name>`, `C <name>`, `N <n>`, `P <n>`, `A <n>`; anything else
//! `unknown option <ARG>` on standard error, status 1. Fewer than two arguments left: the help,
//! status 1.
//!
//! The surface read (`MRISfastRead`; none: `<prog>: could not read surface file <name>`,
//! `ERROR_NOFILE`), the command line added, the triangle links removed; `smoothing surface
//! tessellation for <n> iterations...`; the metric properties computed and stored, the
//! neighbourhood set to `nbrs` hops (2) with its distances, the second fundamental form. With `-gt`
//! the Gaussian curvature's threshold and that many passes of soap-bubble smoothing of the
//! unmarked vertices, the surface written, status 0. With `-g` the Gaussian curvature smoothing;
//! otherwise the vertex positions averaged `niterations` times (10). Then `smoothing complete -
//! recomputing first and second fundamental forms...`, the metric properties (and with `-r` the
//! brain's area rescaled), the second fundamental form, the mean curvature averaged `navgs` times
//! (10) and with `-normalize` normalized; unless `-nw`, `<hemi>.<curv>` and `<hemi>.<area>` written
//! (`writing smoothed curvature to <dir>/<name>`, `writing smoothed area to <dir>/<name>`); the
//! surface written, status 0.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mris-smooth.md`):
//! FS-1136 (a curvature past the histogram's `int` bins: never marked), FS-1137 (`-g` with a count
//! of steps that never halves to exactly 2: a loop without end), FS-1138 (an option's value
//! missing: a crash), FS-1139 (a curvature or area name of 1,024 bytes or more, or a snapshot name
//! past 1,024 bytes: an abort), FS-134 (an output name of 1,024 bytes or more: its folder copied
//! past a 1,024-byte buffer).

use std::io::Write;

use larmorx_core::defects::{FS_134, FS_1137, FS_1138, FS_1139, FS_1884};
use larmorx_freesurfer_core::cstd::{atof, atoi, fmt_f, strtol10};
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::{file_name_path, nint, stricmp};
use larmorx_freesurfer_core::version::{get_all_info, get_version, handle_version_option};
use larmorx_freesurfer_deform::terms::marked_spring_term;
use larmorx_freesurfer_deform::timestep::momentum_time_step;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::metric::{self, NORM_MEAN};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::TMP_VERTICES;
use larmorx_freesurfer_surf::{
    curvfile, discrete, mp, mrisurf, nbhd, positions, props5, props6, props7, props10, readwrite,
    soap, toprest, valmarks,
};

use super::curvature::{
    count_big_curvatures, find_curvature_threshold, histo_threshold_gaussian_curvature_to_marked,
    threshold_gaussian_curvature_to_marked,
};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_smooth";

/// `mris_smooth.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_smooth.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// `STRLEN`: the program's name buffers (`char[STRLEN]`).
const STRLEN: usize = 1024;
/// `KTHRESH`: the Gaussian threshold the program sets when `-gt` is not given (never read after).
const KTHRESH: f64 = 1.5;
/// `DT`: the `-g` path's time step.
const DT: f32 = 0.5;
/// `LEFT_HEMISPHERE` (`include/mrisurf.h`).
const LEFT_HEMISPHERE: i32 = 0;

/// The settings the options give (the file-scope variables of `mris_smooth.cpp`).
#[derive(Debug)]
pub struct Options {
    pub which_norm: i32,
    pub normalize_flag: bool,
    pub curvature_fname: String,
    pub area_fname: String,
    pub nbrs: i32,
    pub dilates: i32,
    pub npasses: i32,
    /// `normalize_area` (`-area`): set and never read.
    pub normalize_area: bool,
    pub navgs: i32,
    pub niterations: i32,
    pub rescale: bool,
    pub write_iterations: i32,
    pub l_spring: f64,
    pub momentum: f32,
    pub no_write: bool,
    pub gaussian_norm: f64,
    pub gaussian_avgs: i32,
    pub gaussian_thresh: f64,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            which_norm: NORM_MEAN,
            normalize_flag: false,
            curvature_fname: "curv".to_owned(),
            area_fname: "area".to_owned(),
            nbrs: 2,
            dilates: 5,
            npasses: 1,
            normalize_area: false,
            navgs: 10,
            niterations: 10,
            rescale: false,
            write_iterations: 0,
            l_spring: 1.0,
            momentum: 0.0,
            no_write: false,
            gaussian_norm: 0.0,
            gaussian_avgs: 0,
            gaussian_thresh: 0.0,
        }
    }
}

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
    /// A crash of the program's own (`reproduce`: a missing value, an abort) that loses the
    /// standard output not yet written out; a failed assertion of the library flushes it first.
    pub lost: bool,
}

/// `mris_smooth`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; the program's own crashes (`reproduce`) lose
/// what FreeSurfer had not written out (all but its full 4,096-byte buffers); a failed assertion
/// keeps it (FreeSurfer flushes it first).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of(settings);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let streams = cstdout::streams(&g, out);
    let (status, lost) = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
            lost: false,
        };
        let status = match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        };
        (status, r.lost)
    };
    streams.finish(lost && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// `print_help()`: the help (`outputHelpXml`) on standard output, then status 1.
fn print_help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// An option's value that is missing: FreeSurfer reads the `NULL` after the last argument and
/// crashes (FS-1138); by default the option's name and the help, status 1.
fn missing_value(g: &mut Globals, r: &mut Run, opt: &str) -> Fatal {
    g.notices.add(
        &FS_1138,
        format!("{NAME}: option '{opt}' without its value: FreeSurfer reads past its arguments and crashes"),
    );
    if g.notices.reproduce() {
        r.lost = true;
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs a value");
    print_help(g, r)
}

/// `strcpy(name, value)` into a `char[STRLEN]` the official build checks: a value of 1,024 bytes
/// or more aborts it (FS-1139, rule A: taken whole by default; `reproduce` `*** buffer overflow
/// detected ***: terminated`, status 134).
fn copy_name(
    g: &mut Globals,
    err: &mut dyn Write,
    lost: &mut bool,
    value: &str,
    what: &str,
) -> Result<String, Fatal> {
    if value.len() >= STRLEN {
        g.notices.add(
            &FS_1139,
            format!(
                "{NAME}: {what} of {} bytes, 1,024 or more, is taken whole (FreeSurfer aborts)",
                value.len()
            ),
        );
        if g.notices.reproduce() {
            let _ = err.write_all(b"*** buffer overflow detected ***: terminated\n");
            *lost = true;
            return Err(Fatal::Exit(134));
        }
    }
    Ok(value.to_owned())
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = &rest[0][1..];
    let is = |g: &mut Globals, n: &str| stricmp(g, option, n) == 0;
    let value = |g: &mut Globals, r: &mut Run, k: usize| -> Result<String, Fatal> {
        rest.get(k)
            .cloned()
            .ok_or_else(|| missing_value(g, r, &rest[0]))
    };
    if is(g, "-help") || is(g, "-usage") {
        return Err(print_help(g, r));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "nbrs") {
        o.nbrs = atoi(value(g, r, 1)?.as_bytes());
        let _ = writeln!(r.err, "using neighborhood size = {}", o.nbrs);
        return Ok(1);
    }
    if is(g, "normalize") {
        o.normalize_flag = true;
        return Ok(0);
    }
    if is(g, "nw") {
        o.no_write = true;
        return Ok(0);
    }
    if is(g, "gt") {
        o.gaussian_thresh = atof(value(g, r, 1)?.as_bytes());
        let pct = 100.0 - 100.0 * o.gaussian_thresh;
        let _ = writeln!(
            r.out,
            "applying Gaussian smoothing to {}% of the surface",
            fmt_f(pct, 2, 5)
        );
        return Ok(1);
    }
    if is(g, "seed") {
        let v = value(g, r, 1)?;
        larmorx_freesurfer_core::random::set_random_seed(g, strtol10(v.as_bytes()));
        let _ = writeln!(
            r.err,
            "setting seed for random number generator to {}",
            atoi(v.as_bytes())
        );
        return Ok(1);
    }
    if is(g, "area") {
        o.normalize_area = true;
        let _ = writeln!(r.out, "normalizing area after smoothing");
        return Ok(0);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'M') => {
            o.momentum = atof(value(g, r, 1)?.as_bytes()) as f32;
            let m = fmt_f(f64::from(o.momentum), 2, 2);
            let _ = writeln!(r.out, "using momentum = {m}");
            Ok(1)
        }
        Some(b'G') => {
            o.gaussian_norm = atof(value(g, r, 1)?.as_bytes());
            o.gaussian_avgs = atoi(value(g, r, 2)?.as_bytes());
            let _ = writeln!(
                r.out,
                "using Gaussian curvature smoothing with norm {} with {} smooth steps",
                fmt_f(o.gaussian_norm, 2, 2),
                o.gaussian_avgs
            );
            Ok(2)
        }
        Some(b'D') => {
            o.dilates = atoi(value(g, r, 1)?.as_bytes());
            let _ = writeln!(
                r.out,
                "dilating smoothing neighborhood {} times before smoothing",
                o.dilates
            );
            Ok(1)
        }
        Some(b'V') => {
            g.gdiag_no = atoi(value(g, r, 1)?.as_bytes());
            let _ = writeln!(r.out, "debugging vertex {}", g.gdiag_no);
            Ok(1)
        }
        Some(b'W') => {
            g.gdiag |= DIAG_WRITE;
            o.write_iterations = atoi(value(g, r, 1)?.as_bytes());
            let _ = writeln!(
                r.out,
                "writing out snapshots every {} iterations",
                o.write_iterations
            );
            Ok(1)
        }
        Some(b'?') | Some(b'H') | Some(b'U') => {
            output_help_xml(g, r.out, r.err, Some(HELP_XML));
            Err(Fatal::Exit(1))
        }
        Some(b'R') => {
            o.rescale = true;
            let _ = writeln!(r.err, "rescaling brain area after smoothing...");
            Ok(0)
        }
        Some(b'B') => {
            let v = value(g, r, 1)?;
            o.area_fname = copy_name(g, r.err, &mut r.lost, &v, "an area name")?;
            Ok(1)
        }
        Some(b'C') => {
            let v = value(g, r, 1)?;
            o.curvature_fname = copy_name(g, r.err, &mut r.lost, &v, "a curvature name")?;
            Ok(1)
        }
        Some(b'N') => {
            o.niterations = atoi(value(g, r, 1)?.as_bytes());
            let _ = writeln!(r.err, "smoothing for {} iterations", o.niterations);
            Ok(1)
        }
        Some(b'P') => {
            o.npasses = atoi(value(g, r, 1)?.as_bytes());
            let _ = writeln!(r.err, "smoothing for {} passes", o.npasses);
            Ok(1)
        }
        Some(b'A') => {
            o.navgs = atoi(value(g, r, 1)?.as_bytes());
            let _ = writeln!(r.err, "averaging curvature for {} iterations", o.navgs);
            Ok(1)
        }
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// `"lh"` or `"rh"`, from the surface's hemisphere.
fn hemi(mris: &Mris) -> &'static str {
    if mris.hemisphere == LEFT_HEMISPHERE {
        "lh"
    } else {
        "rh"
    }
}

/// `snprintf(fname, STRLEN, "%s.%s", hemi, name)`: past 1,023 bytes cut, with `main: Truncation
/// on line <line>` on standard error.
fn hemi_name(err: &mut dyn Write, hemi: &str, name: &str, line: i32) -> String {
    let mut s = format!("{hemi}.{name}");
    if s.len() >= STRLEN {
        let _ = writeln!(err, "main: Truncation on line {line}");
        let mut cut = STRLEN - 1;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
    }
    s
}

/// `mris_smooth`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv0: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let env = r.env.clone();
    let cmdline = get_all_info(g, &env, &argv0, NAME);
    let (nargs, argv) = handle_version_option(g, &env, r.out, &argv0, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let mut o = Options::default();
    let mut at = 1usize;
    while at < argv.len() && argv[at].starts_with('-') {
        let nargs = get_option(g, r, &mut o, &argv[at..])?;
        at += nargs + 1;
    }
    let rest = &argv[at.min(argv.len())..];
    if rest.len() < 2 {
        return Err(print_help(g, r));
    }
    let (in_fname, out_fname) = (rest[0].clone(), rest[1].clone());
    // `FileNamePath(out_fname, path)` into `char path[STRLEN]` (FS-134)
    if out_fname.len() >= STRLEN {
        g.notices.add(
            &FS_134,
            format!("FileNamePath: a name of {} bytes, 1,024 or more, is read whole (FreeSurfer writes past its buffer)", out_fname.len()),
        );
    }
    let path = file_name_path(&out_fname);
    let mut sg = SurfGlobals::default();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    let Some(mut mris) = readwrite::fast_read(g, &mut sg, &mut io, r.dir, &in_fname)? else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read surface file {in_fname}"),
        )?;
        unreachable!("ErrorExit ends the program")
    };
    mrisurf::add_command_line(g, io.err, &mut mris, cmdline.as_bytes());
    toprest::remove_triangle_links(g, &mut sg, &mut io, &mut mris)?;
    let _ = writeln!(
        io.err,
        "smoothing surface tessellation for {} iterations...",
        o.niterations
    );
    mp::compute_metric_properties(g, &mut sg, &mut io, &mut mris)?;
    metric::store_metric_properties(&mut mris);
    nbhd::set_neighborhood_size_and_dist(g, &mut sg, &mut io, &mut mris, o.nbrs)?;
    props6::compute_second_fundamental_form(g, &mut sg, &mut io, r.dir, &mut mris)?;
    if o.gaussian_thresh > 0.0 {
        props5::use_gaussian_curvature(&mut mris);
        if g.gdiag & DIAG_WRITE != 0 && diag::verbose_on(g) {
            curvfile::write_curvature(g, &mut io, r.dir, &mut mris, "lh.K.mgz", None)?;
        }
        let kthresh = find_curvature_threshold(g, io.err, &mris, o.gaussian_thresh)?;
        let _ = writeln!(
            io.out,
            "setting curvature threshold to {}",
            fmt_f(kthresh, 2, 3)
        );
        for n in 0..o.npasses {
            discrete::clear_marks(&mut mris);
            props6::compute_second_fundamental_form(g, &mut sg, &mut io, r.dir, &mut mris)?;
            props5::use_gaussian_curvature(&mut mris);
            let mut count = 0;
            for vno in 0..mris.nvertices.max(0) as usize {
                let v = mris.vertex_mut(vno);
                if f64::from(v.K.abs()) >= kthresh {
                    count += 1;
                    v.marked = 1;
                }
            }
            let _ = writeln!(io.out, "smoothing {count} marked vertices");
            discrete::dilate_marked(&mut mris, o.dilates);
            if g.gdiag & DIAG_WRITE != 0 {
                let name = format!("{}.marked.{n:02}.mgz", hemi(&mris));
                curvfile::write_marked(g, &mut io, r.dir, &mut mris, &name)?;
            }
            valmarks::invert_marks(&mut mris);
            soap::soap_bubble_vertex_positions(g, &mut io, &mut mris, 1000);
        }
        let _ = writeln!(io.out, "writing smoothed surface to {out_fname}");
        let answer = readwrite::write(g, &mut io, r.dir, &mut mris, &out_fname)?;
        let ok = readwrite::written(g, &out_fname, answer);
        unwritten(g, if ok { None } else { Some(&out_fname) })?;
        return Err(Fatal::Exit(0));
    }
    o.gaussian_thresh = KTHRESH;
    if o.gaussian_norm > 0.0 {
        let lost = &mut r.lost;
        gaussian_smoothing(
            g, &mut sg, &mut io, r.dir, lost, &mut o, &mut mris, &out_fname,
        )?;
    } else {
        metric::average_vertex_positions(g, &mut io, &mut mris, o.niterations)?;
    }
    let _ = writeln!(
        io.err,
        "smoothing complete - recomputing first and second fundamental forms..."
    );
    mp::compute_metric_properties(g, &mut sg, &mut io, &mut mris)?;
    if o.rescale {
        mp::scale_brain_area(g, &mut sg, &mut io, &mut mris)?;
    }
    props6::compute_second_fundamental_form(g, &mut sg, &mut io, r.dir, &mut mris)?;
    props5::use_mean_curvature(&mut mris);
    props10::mris_average_curvatures(&mut mris, o.navgs);
    if o.normalize_flag {
        metric::normalize_curvature(&mut io, &mut mris, o.which_norm);
    }
    let h = hemi(&mris);
    let fname = hemi_name(io.err, h, &o.curvature_fname, 348);
    let mut failed = None;
    if !o.no_write {
        let _ = writeln!(io.err, "writing smoothed curvature to {path}/{fname}");
        if curvfile::write_curvature(g, &mut io, r.dir, &mut mris, &fname, None)? != 0 {
            failed = Some(format!("{path}/{fname}"));
        }
        let fname = hemi_name(io.err, h, &o.area_fname, 358);
        let _ = writeln!(io.err, "writing smoothed area to {path}/{fname}");
        curvfile::write_area(g, &mut io, r.dir, &mut mris, &fname)?;
    }
    if g.gdiag & DIAG_SHOW != 0 {
        let _ = writeln!(io.err, "writing smoothed surface to {out_fname}");
    }
    let answer = readwrite::write(g, &mut io, r.dir, &mut mris, &out_fname)?;
    if !readwrite::written(g, &out_fname, answer) {
        failed = Some(out_fname);
    }
    unwritten(g, failed.as_deref())
}

/// FS-1884: a file that could not be written ends the program with status 1 (`reproduce`:
/// FreeSurfer's 0).
fn unwritten(g: &mut Globals, name: Option<&str>) -> Result<(), Fatal> {
    if let Some(name) = name {
        g.notices.add(
            &FS_1884,
            format!("{NAME}: {name} could not be written (FreeSurfer ends with status 0)"),
        );
        if g.notices.fix() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}

/// The `-g` path (`gaussian_norm > 0`): passes of `niterations` iterations each, the iteration
/// numbers running on from pass to pass. Each iteration: the metric properties, the positions
/// saved (`TMP_VERTICES`), five rounds of 2 position averages with the metric properties, the
/// second fundamental form and the histogram threshold of the Gaussian curvature at `(nvertices -
/// 20) / nvertices` (in `float`); the positions restored, the metric properties, the normals
/// smoothed `gaussian_avgs` times, the marks cleared, the Gaussian threshold (10, 50), the second
/// fundamental form, the histogram threshold and the Gaussian threshold again; with `-w n` every
/// `n`-th iteration the surface written as `<out><iter %04d>` (`writing snapshot to <name>...`),
/// its Gaussian curvature as `<out>_K<iter>` and its marks as `<out>_marked<iter>`; then 11 steps:
/// the marked spring term (`l_spring` 1), the gradients averaged `gaussian_avgs` times, a momentum
/// time step (`dt` 0.5, the averages' count as its `n_averages`), the gradient cleared, the metric
/// properties, the normals smoothed, and `K = 1 / marked` (0 for an unmarked vertex). After a pass
/// the gradient cleared; with `gaussian_avgs` 2 the pass count rises (after the sixth pass the end;
/// else the five lines of `pass <n> (num=<vertices with both |k| above 2>)` and the averages reset
/// to the start); otherwise the averages halved, with `setting avgs to <n>`.
///
/// FS-1137 (corrected by default, rule A): a start whose halving never gives exactly 2 (3, 5, 6,
/// 7, ..., and 0, 1 or a negative count) never ends in FreeSurfer; larmorx takes a count below 2
/// as the last stage (as 2); `reproduce` ends with an error where FreeSurfer would loop forever.
#[allow(clippy::too_many_arguments)]
fn gaussian_smoothing(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    lost: &mut bool,
    o: &mut Options,
    mris: &mut Mris,
    out_fname: &str,
) -> Result<(), Fatal> {
    let start_avgs = o.gaussian_avgs;
    let (mut done, mut start_t, mut pass) = (false, 0i32, 0i32);
    let frac = |m: &Mris| f64::from(div_f32((m.nvertices - 20) as f32, m.nvertices as f32));
    while !done {
        let mut i = start_t;
        while i < o.niterations.wrapping_add(start_t) {
            mp::compute_metric_properties(g, sg, io, mris)?;
            positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
            for _ in 0..5 {
                metric::average_vertex_positions(g, io, mris, 2)?;
                mp::compute_metric_properties(g, sg, io, mris)?;
                props6::compute_second_fundamental_form(g, sg, io, dir, mris)?;
                let p = frac(mris);
                histo_threshold_gaussian_curvature_to_marked(g, sg, io, mris, p)?;
            }
            positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
            mp::compute_metric_properties(g, sg, io, mris)?;
            props5::smooth_surface_normals(mris, o.gaussian_avgs);
            discrete::clear_marks(mris);
            threshold_gaussian_curvature_to_marked(mris, 10.0, 50.0);
            props6::compute_second_fundamental_form(g, sg, io, dir, mris)?;
            let p = frac(mris);
            histo_threshold_gaussian_curvature_to_marked(g, sg, io, mris, p)?;
            threshold_gaussian_curvature_to_marked(mris, 10.0, 50.0);
            if o.write_iterations > 0 && i % o.write_iterations == 0 {
                write_snapshot(g, io, dir, lost, mris, out_fname, i)?;
            }
            let steps = 5 * nint(g, f64::from(1.0 / DT));
            for _ in 0..=steps {
                marked_spring_term(g, io.out, mris, o.l_spring);
                props7::average_gradients(g, sg, io, mris, o.gaussian_avgs);
                let avgs = o.gaussian_avgs as f32;
                momentum_time_step(g, sg, io, mris, o.momentum, DT, 1.0, avgs)?;
                valmarks::clear_gradient(mris);
                mp::compute_metric_properties(g, sg, io, mris)?;
                props5::smooth_surface_normals(mris, o.gaussian_avgs);
                for vno in 0..mris.nvertices.max(0) as usize {
                    let v = mris.vertex_mut(vno);
                    v.K = if v.marked > 0 {
                        (1.0 / f64::from(v.marked)) as f32
                    } else {
                        0.0
                    };
                }
            }
            i += 1;
        }
        valmarks::clear_gradient(mris);
        let last_stage = if o.gaussian_avgs == 2 {
            true
        } else if o.gaussian_avgs < 2 {
            g.notices.add(
                &FS_1137,
                format!("{NAME} -g: {} smoothing steps never halve to exactly 2 (from {start_avgs}): taken as the last stage (FreeSurfer never ends)", o.gaussian_avgs),
            );
            if g.notices.reproduce() {
                let msg = format!(
                    "{NAME}: -g with {start_avgs} smoothing steps: FreeSurfer's passes never end (they halve the steps to {} without reaching 2)",
                    o.gaussian_avgs
                );
                log::error_exit(g, io.err, log::ERROR_BADPARM, &msg)?;
            }
            true
        } else {
            false
        };
        if last_stage {
            let p = pass;
            pass += 1;
            if p > 4 {
                done = true;
            } else {
                let num = count_big_curvatures(mris, 2.0);
                let rule = "------------------------------------------------------";
                let _ = writeln!(io.out, "{rule}");
                let _ = writeln!(io.out, "{rule}");
                let _ = writeln!(
                    io.out,
                    "------------------ pass {pass} (num={num}) ------------------"
                );
                let _ = writeln!(io.out, "{rule}");
                let _ = writeln!(io.out, "{rule}");
                o.gaussian_avgs = start_avgs;
            }
        } else {
            o.gaussian_avgs /= 2;
            if !done {
                let _ = writeln!(
                    io.out,
                    "----------------- setting avgs to {} -----------------",
                    o.gaussian_avgs
                );
            }
        }
        start_t = i;
    }
    Ok(())
}

/// `a / b` in `float` with SSE's NaN rules.
fn div_f32(a: f32, b: f32) -> f32 {
    larmorx_freesurfer_core::sse::div(a, b)
}

/// The `-g` path's snapshot of iteration `i`: the surface as `<out><i %04d>`, then (`DIAG_WRITE`,
/// which `-w` sets) the Gaussian curvature as `<out>_K<i>` and the marks as `<out>_marked<i>`,
/// each announced on standard output.
fn write_snapshot(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    lost: &mut bool,
    mris: &mut Mris,
    out_fname: &str,
    i: i32,
) -> Result<(), Fatal> {
    // `sprintf(fname, ...)` into `char fname[STRLEN]`, which the official build checks: past
    // 1,023 bytes an abort (FS-1139; by default taken whole)
    let mut name =
        |g: &mut Globals, io: &mut Io, s: String| copy_name(g, io.err, lost, &s, "a snapshot name");
    let fname = name(g, io, format!("{out_fname}{i:04}"))?;
    let _ = writeln!(io.out, "writing snapshot to {fname}...");
    readwrite::write(g, io, dir, mris, &fname)?;
    if g.gdiag & DIAG_WRITE != 0 {
        props5::use_gaussian_curvature(mris);
        let fname = name(g, io, format!("{out_fname}_K{i:04}"))?;
        let _ = writeln!(io.out, "writing curvature to {fname}...");
        curvfile::write_curvature(g, io, dir, mris, &fname, None)?;
        let fname = name(g, io, format!("{out_fname}_marked{i:04}"))?;
        let _ = writeln!(io.out, "writing marks to {fname}...");
        curvfile::write_marked(g, io, dir, mris, &fname)?;
    }
    Ok(())
}
