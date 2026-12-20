// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remove_intersection`'s program (`mris_fix_topology/mris_remove_intersection.cpp` 1-271):
//! the entry point [`run`] (registered as `mris_remove_intersection` in the crate's `PROGRAMS`),
//! [`main`] and the options ([`get_option`]).
//!
//! `mris_remove_intersection [options] <surface in-file> <corrected surface out-file>`. The
//! command line kept for the surface (`getAllInfo`), the version options (`handleVersionOption`;
//! only those: status 0), `Gdiag` set to `DIAG_SHOW`, the clock started, `DiagInit`; then the
//! options while the next argument starts with `-`, compared without case: `--help` and `--usage`
//! (the help on standard output, status 1), `--version` (the version on standard error, status 1),
//! `fill-holes`, `no-fill-holes`, the stand-alone `map`, `notches` and `remove-hah` (each ends the
//! program); then by the first letter: `V <vno>` (`Gdiag_no`), `?`, `H`, `U` (the help, status 1);
//! anything else `unknown option <ARG>` on standard error, status 1. Fewer than two arguments left:
//! the help, status 1.
//!
//! The surface read (`MRISread`; none: `<prog>: could not read surface file <name>`,
//! `ERROR_NOFILE`), the command line added; the intersecting faces' vertices marked
//! (`mrisMarkIntersections`, with `-fill-holes` the holes of the marks filled) and `Found <n>
//! intersections` (the marked vertices); `MRISremoveIntersections`; `writing corrected surface to
//! <out>`, the surface written (its answer not read: FS-1509), `intersection removal took <h>
//! hours` (`%2.2f`) on standard error, status 0.
//!
//! `-map <surface> <map> [<mm>]`: the surface read (none: status 1), with a third value moved
//! `<mm>` (`sscanf %lf`, 0 when it reads none: `Projecting surface <mm %g> mm`) along each vertex's
//! normal; the intersections marked as above, `Found <n> intersections`, the marks as a volume of
//! one voxel per vertex (`MRIcopyMRIS`, field `marked`) written to `<map>`; the writer's answer is
//! the status. `-notches`: [`super::notches`]. `-remove-hah <surface> <angle> <ndil> <nsmooth>
//! <out surface> <out mask>`: the surface read (none: status 1), the vertices of edges whose hinge
//! angle passes `<angle>` marked (`MRISmarkEdge`, holes filled; a negative answer: status 1) and
//! written as a volume to `<out mask>` (its answer not read: FS-1512), `MRISremoveHighAngleHinges`
//! (holes filled), the surface written to `<out surface>` (an answer other than 0: that status;
//! FS-1515 for STL), then the `fsvglrun freeview ...` line between empty lines, status 0.
//!
//! FreeSurfer has no threads of its own here; the surface read's loops run on the settings'
//! threads (fs.surf), with one answer for any count.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mris-remove-intersection.md`): FS-1509 (the output surface not
//! written: status 0), FS-1510 (an option's values missing: FreeSurfer reads past its arguments),
//! FS-1511 (a number that does not parse: a value never set), FS-1512 (a stand-alone option's
//! output not written: status 0), FS-1513 (`-notches`' label beyond the surface: the label
//! dropped), FS-1514 (`-notches`' pial surface with fewer vertices: read past them), FS-1515
//! (`-remove-hah` to an STL surface: status 1 without the last lines).

use std::io::Write;

use larmorx_core::defects::{FS_1509, FS_1510, FS_1511, FS_1512, FS_1515};
use larmorx_freesurfer_core::cstd::{atoi, fmt_f, format_double};
use larmorx_freesurfer_core::diag::{DIAG_SHOW, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_core::version::{get_all_info, get_version, handle_version_option};
use larmorx_freesurfer_deform::hinges::remove_high_angle_hinges;
use larmorx_freesurfer_deform::intersect::remove_intersections;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::names::{MRIS_STL_FILE, mris_file_name_type};
use larmorx_freesurfer_surf::props10::{mris_mark_edge, mris_mark_intersections};
use larmorx_freesurfer_surf::surfmri::copy_mris;
use larmorx_freesurfer_surf::{mrisurf, readwrite};

use crate::mri_label2label::options::scan_lf;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_remove_intersection";

/// `mris_remove_intersection.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_remove_intersection.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
pub(crate) const SEGFAULT: i32 = 139;
/// glibc's buffer of a standard output that is a pipe or a file: what a crash loses.
const STDOUT_BUFFER: usize = 4096;

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut Vec<u8>,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
    /// A crash (`reproduce`: an argument FreeSurfer reads past its list) that loses the standard
    /// output not yet written out.
    pub lost: bool,
}

/// `mris_remove_intersection`'s entry point: its original arguments (without the program's name),
/// the settings, the two streams; the exit status. The notices of the run follow on standard
/// error. Standard output is written when the run ends; a crash (`reproduce`) loses what FreeSurfer
/// had not written out (all but its full 4,096-byte buffers).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    // the process's name as the kernel gives it (recon-all runs the program by name), which
    // `-notches`' colour table prints when its random numbers have no seed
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
        (status, r.lost)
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

/// `print_usage()`: the help (`outputHelpXml`) on standard output.
fn print_usage(g: &mut Globals, r: &mut Run) {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
}

/// An argument of `get_option` as FreeSurfer reads it: `argv[k]` of the list `rest` (`argv[1]`
/// on); `argv[argc]` is `NULL`; past it FreeSurfer reads the process's environment strings.
pub(crate) enum Arg<'s> {
    Given(&'s str),
    Null,
    PastEnd,
}

/// `argv[k]` for `get_option`'s `argv` (`rest[0]` is `argv[1]`).
pub(crate) fn argv(rest: &[String], k: usize) -> Arg<'_> {
    match rest.get(k - 1) {
        Some(s) => Arg::Given(s),
        None if k - 1 == rest.len() => Arg::Null,
        None => Arg::PastEnd,
    }
}

/// FS-1510 by default: an option given fewer values than it reads; `{NAME}: option <opt> needs
/// <what>` on standard error, status 1 (`reproduce`: the caller goes on as FreeSurfer does).
pub(crate) fn too_few(g: &mut Globals, r: &mut Run, opt: &str, what: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1510,
        format!("{NAME}: option '{opt}' given fewer values than it reads: FreeSurfer reads past its arguments"),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs {what}");
    Err(Fatal::Exit(1))
}

/// `reproduce`: FreeSurfer uses a `NULL` argument where it needs a string and crashes (FS-1510):
/// status 139, standard output not flushed lost.
pub(crate) fn crash(r: &mut Run) -> Fatal {
    r.lost = true;
    Fatal::Exit(SEGFAULT)
}

/// `reproduce`: an argument past the list's end, which FreeSurfer reads from the process's
/// environment strings: taken as missing (`NULL`), noted (FS-1510).
pub(crate) fn past_end(g: &mut Globals, opt: &str) {
    g.notices.add(
        &FS_1510,
        format!(
            "{NAME}: option '{opt}' reads an argument past the list's end, which FreeSurfer takes from the process's environment strings: taken as missing"
        ),
    );
}

/// A string argument FreeSurfer passes on (`NULL` allowed): `None` for `NULL` and past the end
/// (the latter noted, [`past_end`]).
pub(crate) fn opt_str<'s>(
    g: &mut Globals,
    rest: &'s [String],
    k: usize,
    opt: &str,
) -> Option<&'s str> {
    match argv(rest, k) {
        Arg::Given(s) => Some(s),
        Arg::Null => None,
        Arg::PastEnd => {
            past_end(g, opt);
            None
        }
    }
}

/// A string argument FreeSurfer dereferences: `NULL` (or past the end, taken as `NULL`) crashes
/// it (`reproduce`).
pub(crate) fn need_str<'s>(
    g: &mut Globals,
    r: &mut Run,
    rest: &'s [String],
    k: usize,
    opt: &str,
) -> Result<&'s str, Fatal> {
    match opt_str(g, rest, k, opt) {
        Some(s) => Ok(s),
        None => Err(crash(r)),
    }
}

/// `sscanf(argv[k], "%lf", &x)` into a value never set (FS-1511): the value read; none: by default
/// `<NAME>: option <opt>: <value> is not a number` and status 1, `reproduce` 0 (FreeSurfer's value
/// is what its stack held).
pub(crate) fn scan_unset_lf(
    g: &mut Globals,
    r: &mut Run,
    s: &str,
    opt: &str,
) -> Result<f64, Fatal> {
    if let Some(v) = scan_lf(g, s) {
        return Ok(v);
    }
    unset(g, r, s, opt)?;
    Ok(0.0)
}

/// `sscanf(argv[k], "%d", &n)` into a value never set (FS-1511), as [`scan_unset_lf`].
pub(crate) fn scan_unset_d(g: &mut Globals, r: &mut Run, s: &str, opt: &str) -> Result<i32, Fatal> {
    if let Some(v) = crate::mri_label2label::options::scan_d(g, s) {
        return Ok(v);
    }
    unset(g, r, s, opt)?;
    Ok(0)
}

fn unset(g: &mut Globals, r: &mut Run, s: &str, opt: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1511,
        format!(
            "{NAME}: option '{opt}': '{s}' is not a number: FreeSurfer leaves the value unset (what its stack held; 0 here)"
        ),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(r.err, "{NAME}: option {opt}: {s} is not a number");
    Err(Fatal::Exit(1))
}

/// FS-1512: a stand-alone option's output that was not written; FreeSurfer ends with status 0.
/// Noted; the caller ends with status 1 by default.
pub(crate) fn not_written(g: &mut Globals, opt: &str, name: &str) {
    g.notices.add(
        &FS_1512,
        format!("{NAME}: option '{opt}': the output {name} was not written: FreeSurfer ends with status 0"),
    );
}

/// `MRISread(name)` for a stand-alone option: `None` ends the program with status 1
/// (`exit(1)`).
fn read_or_exit(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    name: &str,
) -> Result<Mris, Fatal> {
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    match readwrite::read(g, sg, &mut io, r.dir, name, true)? {
        Some(m) => Ok(m),
        None => Err(Fatal::Exit(1)),
    }
}

/// The marks of `surf` as a volume of one voxel per vertex (`MRIcopyMRIS(NULL, surf, 0,
/// "marked")`) written to `name` (`MRIwrite`): the writer's answer.
fn write_marks(g: &mut Globals, r: &mut Run, surf: &Mris, name: &str) -> Result<i32, Fatal> {
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    let Ret::New(mut m) = copy_mris(g, &mut io, None, surf, 0, "marked")? else {
        unreachable!("the field marked is copied into a new volume");
    };
    mri_write(g, io.out, io.err, r.env, r.dir, &mut m, name, None, -1)
}

/// `-map <surface> <map> [<mm>]` (`get_option`'s `map` branch): the program's end.
fn map(g: &mut Globals, r: &mut Run, rest: &[String], fill_holes: i32) -> Result<(), Fatal> {
    let opt = &rest[0];
    if rest.len() < 3 {
        too_few(g, r, opt, "a surface and a map")?;
    }
    let mut sg = SurfGlobals::default();
    let inname = need_str(g, r, rest, 2, opt)?;
    let mut surf = read_or_exit(g, &mut sg, r, inname)?;
    // argc > 4: argv[4] read
    if rest.len() + 1 > 4 {
        let mm = scan_lf(g, &rest[3]).unwrap_or(0.0);
        let _ = writeln!(
            r.out,
            "Projecting surface {} mm",
            format_double("%g", mm).unwrap_or_default()
        );
        for n in 0..usize::try_from(surf.nvertices).unwrap_or(0) {
            let v = surf.vertex_mut(n);
            v.x = (f64::from(v.x) + mm * f64::from(v.nx)) as f32;
            v.y = (f64::from(v.y) + mm * f64::from(v.ny)) as f32;
            v.z = (f64::from(v.z) + mm * f64::from(v.nz)) as f32;
        }
    }
    {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        mris_mark_intersections(g, &mut io, &mut surf, fill_holes)?;
    }
    let found = count_marked(&surf);
    let _ = writeln!(r.out, "Found {found} intersections");
    let Some(mapname) = opt_str(g, rest, 3, opt) else {
        // MRIwrite(mri, NULL)
        return Err(crash(r));
    };
    let err = write_marks(g, r, &surf, mapname)?;
    Err(Fatal::Exit(err))
}

/// `-remove-hah <surface> <angle> <ndil> <nsmooth> <out surface> <out mask>`: the program's end.
fn remove_hah(g: &mut Globals, r: &mut Run, rest: &[String]) -> Result<(), Fatal> {
    let opt = &rest[0];
    if rest.len() < 7 {
        too_few(
            g,
            r,
            opt,
            "a surface, an angle, the dilations, the smoothing steps, an output surface and a mask",
        )?;
    }
    let mut sg = SurfGlobals::default();
    let inname = need_str(g, r, rest, 2, opt)?;
    let mut surf = read_or_exit(g, &mut sg, r, inname)?;
    let s = need_str(g, r, rest, 3, opt)?;
    let angle = scan_unset_lf(g, r, s, opt)?;
    let s = need_str(g, r, rest, 4, opt)?;
    let ndil = scan_unset_d(g, r, s, opt)?;
    let s = need_str(g, r, rest, 5, opt)?;
    let nsmooth = scan_unset_d(g, r, s, opt)?;
    let marked = {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        mris_mark_edge(g, &mut sg, &mut io, &mut surf, None, 2, angle, 1)?
    };
    if marked < 0 {
        return Err(Fatal::Exit(1));
    }
    let outmask = need_str(g, r, rest, 7, opt)?;
    let mut failed = false;
    if write_marks(g, r, &surf, outmask)? != 0 {
        not_written(g, opt, outmask);
        failed = true;
    }
    {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        remove_high_angle_hinges(
            g, &mut sg, &mut io, &mut surf, angle, 1, ndil, nsmooth, None,
        )?;
    }
    let outsurf = need_str(g, r, rest, 6, opt)?;
    let answer = {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        readwrite::write(g, &mut io, r.dir, &mut surf, outsurf)?
    };
    if answer != 0 {
        let stl = mris_file_name_type(g, outsurf) == MRIS_STL_FILE && answer == 1;
        if stl {
            g.notices.add(
                &FS_1515,
                format!(
                    "{NAME}: option '{opt}': the STL surface {outsurf} was written, but FreeSurfer ends with status 1 there (the STL writer's answer), without its last lines"
                ),
            );
        }
        if !stl || g.notices.reproduce() {
            return Err(Fatal::Exit(answer));
        }
    }
    let _ = writeln!(r.out);
    let _ = write!(
        r.out,
        "fsvglrun freeview --hide-3d-slices -neuro-view -rotate-around-cursor "
    );
    let _ = write!(r.out, "-f {inname}:overlay={outmask} ");
    let _ = write!(r.out, "-f {outsurf}:overlay={outmask} ");
    let _ = writeln!(r.out);
    if failed && !g.notices.reproduce() {
        return Err(Fatal::Exit(1));
    }
    Err(Fatal::Exit(0))
}

/// The vertices whose `marked` is not 0.
pub(crate) fn count_marked(surf: &Mris) -> i32 {
    (0..usize::try_from(surf.nvertices).unwrap_or(0))
        .filter(|&n| surf.vertex(n).marked != 0)
        .count() as i32
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own; the stand-alone options end the program.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    fill_holes: &mut i32,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = &rest[0][1..];
    let is = |g: &mut Globals, n: &str| stricmp(g, option, n) == 0;
    if is(g, "-help") || is(g, "-usage") {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "fill-holes") {
        *fill_holes = 1;
        return Ok(0);
    }
    if is(g, "no-fill-holes") {
        *fill_holes = 0;
        return Ok(0);
    }
    if is(g, "map") {
        return map(g, r, rest, *fill_holes).map(|()| 0);
    }
    if is(g, "notches") {
        return super::notches::notches(g, r, rest).map(|()| 0);
    }
    if is(g, "remove-hah") {
        return remove_hah(g, r, rest).map(|()| 0);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'V') => {
            if rest.len() < 2 {
                too_few(g, r, &rest[0], "a vertex number")?;
                return Err(crash(r));
            }
            g.gdiag_no = atoi(rest[1].as_bytes());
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

/// `mris_remove_intersection`'s `main`.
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
    g.gdiag = DIAG_SHOW;
    let then = Timer::new();
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let mut fill_holes = 0i32;
    let mut at = 1usize;
    while at < argv.len() && argv[at].starts_with('-') {
        let nargs = get_option(g, r, &mut fill_holes, &argv[at..])?;
        at += nargs + 1;
    }
    let rest = &argv[at.min(argv.len())..];
    if rest.len() < 2 {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    let (in_fname, out_fname) = (rest[0].clone(), rest[1].clone());
    let mut sg = SurfGlobals::default();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    let Some(mut mris) = readwrite::read(g, &mut sg, &mut io, r.dir, &in_fname, true)? else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read surface file {in_fname}"),
        )?;
        unreachable!("ErrorExit ends the program");
    };
    mrisurf::add_command_line(g, io.err, &mut mris, cmdline.as_bytes());
    mris_mark_intersections(g, &mut io, &mut mris, fill_holes)?;
    let found = count_marked(&mris);
    let _ = writeln!(io.out, "Found {found} intersections");
    remove_intersections(g, &mut io, &mut mris, fill_holes)?;
    let _ = writeln!(io.out, "writing corrected surface to {out_fname}");
    let answer = readwrite::write(g, &mut io, r.dir, &mut mris, &out_fname)?;
    let failed = if mris_file_name_type(g, &out_fname) == MRIS_STL_FILE {
        answer == 0
    } else {
        answer != 0
    };
    let msec = then.milliseconds() as i32;
    let hours = msec as f32 / (1000.0f32 * 60.0f32 * 60.0f32);
    let _ = writeln!(
        io.err,
        "intersection removal took {} hours",
        fmt_f(f64::from(hours), 2, 2)
    );
    if failed {
        g.notices.add(
            &FS_1509,
            format!(
                "{NAME}: the output {out_fname} was not written: FreeSurfer ends with status 0"
            ),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}
