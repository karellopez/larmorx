// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_topo_fixer`'s program (`mris_topo_fixer/mris_topo_fixer.cpp`: `main`, `get_option`,
//! `initTopoFixerParameters`): the entry point [`run`] (registered as `mris_topo_fixer` in the
//! crate's `PROGRAMS`) and [`main`].
//!
//! `mris_topo_fixer [options] <subject> <hemi> [<defect>]`, with `SUBJECTS_DIR` (relays 74 to 76
//! of track D): the options (every one of `get_option`, its messages; `--help`, `-?` and `-U...`
//! end with status 1 and nothing printed; an unknown option is skipped), the version options, then
//! `<SUBJECTS_DIR>/<subject>/surf/<hemi>.<orig_name>` read with 10 % room for more vertices and
//! faces (`MRISreadOverAlloc(fname, 1.1)`), its Euler number (2: nothing to do, status 0), its
//! validity (not a valid manifold: status 255), its connected components (more than one: the
//! `qsphere` positions read, the largest component kept), the self-intersection test (unless
//! `-int`: an intersecting surface ends with status 255), the positions averaged twice (undone
//! when that makes the surface intersect itself), `<hemi>.input` written, the `qsphere` positions
//! read and centred, the defects identified (fs.defect's `topofix`), the brain and wm volumes read,
//! `<hemi>.defects` written (each defect's vertices and border its place plus 1); then (relay 76)
//! the corrected surface and its statistics (fs.defect's `topofit`), each defect corrected
//! ([`super::correct`]; only `<defect>` when given) with the validity checked after it, the final
//! surface's intersections (removed unless `-int`), its Euler number and orientation changes, the
//! output `<hemi>.<out_name>` (`.asc` with `-asc`) and the time.
//!
//! Defects: FS-1541 (an option's value missing), FS-1542 (no subject or hemisphere), FS-1543
//! (`SUBJECTS_DIR` of 1,024 bytes or more), FS-1544 and FS-1545 (the identification's), FS-1546
//! (the fitness's face across an edge). FreeSurfer runs none of the program's own steps on threads;
//! the surface library's loops (normals, metric and triangle properties, ...) run on the settings'
//! threads with one answer for any count.

use std::io::Write;

use larmorx_core::defects::{FS_1541, FS_1542, FS_1543, FS_1547, FS_1548};
use larmorx_freesurfer_core::cstd::{atof, atoi, fmt_f, strtol10};
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::{DIAG_VERBOSE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::random::set_random_seed;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_core::version::{get_all_info, handle_version_option};
use larmorx_freesurfer_defect::topofit::{self, FitnessStatics};
use larmorx_freesurfer_defect::topofix;
use larmorx_freesurfer_defect::types::DefectList;
use larmorx_freesurfer_deform::extract::{Extracted, extract_main_component};
use larmorx_freesurfer_deform::intersect;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::formats::MRIS_TRIANGULAR_SURFACE;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, ORIGINAL_VERTICES};
use larmorx_freesurfer_surf::{
    alloc, curvfile, metric, mht, mp, mrisurf, positions, props8, readwrite, toprest, vpos,
};

use super::correct::{self, Fixer, TopoParms};
use super::fastloop::LoopNotes;
use super::patchdisk::PatchDisk;
use super::topology as mt;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_topo_fixer";

/// `STRLEN`.
const STRLEN: usize = 1024;
/// The status of a crash (signal 11) as a shell reports it.
const SEGFAULT: i32 = 139;
/// The status of an abort (signal 6).
const ABORT: i32 = 134;
/// `VERBOSE_MODE_LOW`, `VERBOSE_MODE_MEDIUM`, `VERBOSE_MODE_HIGH` (`include/mrisurf.h`).
const VERBOSE_MODE_LOW: i32 = 2;
const VERBOSE_MODE_MEDIUM: i32 = 3;
const VERBOSE_MODE_HIGH: i32 = 4;

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b larmorx_freesurfer_core::run::Environment,
    pub dir: Option<&'b std::path::Path>,
    /// A crash or an abort of the official build (`reproduce`) that loses the standard output it
    /// had not written out.
    pub lost: bool,
}

/// The parameters `get_option` sets (`TOPOFIX_PARMS`' fields of this part, with
/// `initTopoFixerParameters`' values) and the program's own settings.
#[derive(Clone, Debug)]
pub struct Options {
    pub verbose: i32,
    pub smooth: i32,
    pub match_: i32,
    pub mode: i32,
    pub minimal_mode: i32,
    pub nminattempts: i32,
    pub l_mri: f64,
    pub l_curv: f64,
    pub l_qcurv: f64,
    pub l_unmri: f64,
    pub volume_resolution: i32,
    pub nattempts_percent: f64,
    pub minimal_loop_percent: f64,
    pub no_self_intersections: i32,
    pub contrast: i32,
    pub write: i32,
    /// `-asc`.
    pub asc: bool,
    /// `noint`: the final surface's intersections removed (`-int` clears it).
    pub noint: bool,
    /// `orig_name`, `out_name` (`None`: `NULL`, a missing value).
    pub orig_name: Option<String>,
    pub out_name: Option<String>,
}

impl Default for Options {
    /// `initTopoFixerParameters` and the file's static values.
    fn default() -> Self {
        Options {
            verbose: 1,
            smooth: 0,
            match_: 1,
            mode: 0,
            minimal_mode: 0,
            nminattempts: 10,
            l_mri: 0.0,
            l_curv: 4.0,
            l_qcurv: 0.0,
            l_unmri: 1.0,
            volume_resolution: 3,
            nattempts_percent: 0.15,
            minimal_loop_percent: 0.4,
            no_self_intersections: 1,
            contrast: -2,
            write: 0,
            asc: false,
            noint: true,
            orig_name: Some("orig".to_owned()),
            out_name: Some("orig_corrected".to_owned()),
        }
    }
}

/// `mris_topo_fixer`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; the official build's crashes and aborts
/// (`reproduce`) lose it, as FreeSurfer's unflushed buffer.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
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

/// FS-1541: an option's value missing (the option given last).
fn missing_value(g: &mut Globals, r: &mut Run, opt: &str, numeric: bool) -> Fatal {
    if numeric {
        g.notices.add(
            &FS_1541,
            format!("{NAME}: option '{opt}' without its value: FreeSurfer reads past its arguments and crashes"),
        );
        if g.notices.reproduce() {
            r.lost = true;
            return Fatal::Exit(SEGFAULT);
        }
    } else {
        g.notices.add(
            &FS_1541,
            format!("{NAME}: option '{opt}' without its value: FreeSurfer goes on with the environment's first variables as its subject and hemisphere"),
        );
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs a value");
    Fatal::Exit(1)
}

/// `get_option(argc, argv)` with `rest` = `argv[1..]` (the option first): the values it takes.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = rest[0][1..].to_owned();
    let is = |g: &mut Globals, n: &str| stricmp(g, &option, n) == 0;
    macro_rules! say {
        ($($t:tt)*) => {{ let _ = writeln!(r.err, $($t)*); }};
    }
    // `argv[2]`, a value FreeSurfer reads (a missing one: FS-1541)
    macro_rules! value {
        ($numeric:expr) => {
            match rest.get(1) {
                Some(v) => v.clone(),
                None => return Err(missing_value(g, r, &rest[0], $numeric)),
            }
        };
    }
    if is(g, "-help") {
        return Err(Fatal::Exit(1));
    }
    if is(g, "mgz") {
        let _ = writeln!(r.out, "INFO: assuming .mgz format");
        return Ok(0);
    }
    if is(g, "fast") {
        o.mode = 1;
        say!("fast mode on");
        return Ok(0);
    }
    if is(g, "verbose") {
        g.gdiag = DIAG_VERBOSE;
        return Ok(0);
    }
    if is(g, "write") {
        o.write = 1;
        return Ok(0);
    }
    if is(g, "verbose_low") {
        o.verbose = VERBOSE_MODE_LOW;
        say!("verbose mode on (default+low mode)");
        return Ok(0);
    }
    if is(g, "warnings") {
        o.verbose = VERBOSE_MODE_MEDIUM;
        say!("verbose mode on (medium mode): printing warnings");
        return Ok(0);
    }
    if is(g, "errors") {
        o.verbose = VERBOSE_MODE_HIGH;
        say!("verbose mode on (high mode): exiting when warnings appear");
        return Ok(0);
    }
    for (name, field, label) in [
        ("mri", 0, "l_mri"),
        ("curv", 1, "l_curv"),
        ("qcurv", 2, "l_qcurv"),
        ("unmri", 3, "l_unmri"),
    ] {
        if is(g, name) {
            let v = atof(value!(true).as_bytes());
            let f = match field {
                0 => &mut o.l_mri,
                1 => &mut o.l_curv,
                2 => &mut o.l_qcurv,
                _ => &mut o.l_unmri,
            };
            *f = v;
            say!("setting {label} = {}", fmt_f(v, 2, 2));
            return Ok(1);
        }
    }
    if is(g, "pct") {
        o.nattempts_percent = atof(value!(true).as_bytes());
        say!(
            "setting pct of attempts = {}",
            fmt_f(o.nattempts_percent, 2, 2)
        );
        return Ok(1);
    }
    if is(g, "inverted_contrast") {
        o.contrast = -1;
        say!("contrast inversion");
        return Ok(0);
    }
    if is(g, "detect_contrast") {
        o.contrast = -2;
        say!("automatically detecting contrast inversion");
        return Ok(0);
    }
    if is(g, "usual_contrast") {
        o.contrast = 1;
        say!("contrast in right direction");
        return Ok(0);
    }
    if is(g, "nmin") {
        o.nminattempts = atoi(value!(true).as_bytes()).max(1);
        say!("setting minimal number of attempts = {}", o.nminattempts);
        return Ok(1);
    }
    if is(g, "asc") {
        o.asc = true;
        say!("writting out surface in asci mode");
        return Ok(0);
    }
    if is(g, "int") {
        o.noint = false;
        o.no_self_intersections = 0;
        return Ok(0);
    }
    if is(g, "no_intersection") {
        o.no_self_intersections = 1;
        say!("avoiding self-intersecting patches");
        return Ok(0);
    }
    if is(g, "minimal") {
        o.minimal_mode = 1;
        o.nminattempts = 1;
        // `parms.nattempts_percent = 0.0f`
        o.nattempts_percent = 0.0;
        say!("cuting minimal loop only");
        return Ok(0);
    }
    if is(g, "loop_pct") {
        o.minimal_loop_percent = atof(value!(true).as_bytes());
        say!("setting loop_pct = {}", fmt_f(o.minimal_loop_percent, 2, 2));
        return Ok(1);
    }
    if is(g, "smooth") {
        o.smooth = atoi(value!(true).as_bytes());
        say!("smoothing defect with mode {}", o.smooth);
        return Ok(1);
    }
    if is(g, "match") {
        o.match_ = i32::from(atoi(value!(true).as_bytes()) != 0);
        say!("matching mode : {} ", o.match_);
        return Ok(1);
    }
    if is(g, "seed") {
        let v = value!(true);
        set_random_seed(g, strtol10(v.as_bytes()));
        say!(
            "setting seed for random number genererator to {}",
            atoi(v.as_bytes())
        );
        return Ok(1);
    }
    if is(g, "out_name") {
        o.out_name = Some(value!(false));
        return Ok(1);
    }
    if is(g, "orig_name") {
        o.orig_name = Some(value!(false));
        return Ok(1);
    }
    match option.bytes().next().map(|c| c.to_ascii_uppercase()) {
        Some(b'?' | b'U') => Err(Fatal::Exit(1)),
        Some(b'V') => {
            g.gdiag_no = atoi(value!(true).as_bytes());
            Ok(1)
        }
        _ => Ok(0),
    }
}

/// `snprintf(fname, STRLEN, ...)` of `s`: past 1,023 bytes cut, with `main: Truncation on line
/// <line>` on standard error.
fn cut(err: &mut dyn Write, mut s: String, line: i32) -> String {
    if s.len() >= STRLEN {
        let _ = writeln!(err, "main: Truncation on line {line}");
        let mut at = STRLEN - 1;
        while !s.is_char_boundary(at) {
            at -= 1;
        }
        s.truncate(at);
    }
    s
}

/// `MRISreadVertexPositions(mris, "qsphere")`, or `ErrorExit` naming the original surface (as
/// FreeSurfer's message does).
fn read_sphere(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mris: &mut Mris,
    orig_name: &str,
) -> Result<(), Fatal> {
    if vpos::read_vertex_positions(g, sg, io, dir, mris, "qsphere")? != 0 {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read original surface {orig_name}"),
        )?;
    }
    Ok(())
}

/// `mris_topo_fixer`'s `main`.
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
    let then = Timer::new();
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let mut o = Options::default();
    let mut at = 1usize;
    while at < argv.len() && argv[at].starts_with('-') {
        let nargs = get_option(g, r, &mut o, &argv[at..])?;
        at += nargs + 1;
    }
    // `sname = argv[1]`, `hemi = argv[2]`: `(null)` for a missing one; with neither, FreeSurfer's
    // hemisphere is the environment's first variable (FS-1542)
    let sname = argv.get(at).cloned();
    let hemi = argv.get(at + 1).cloned();
    if sname.is_none() {
        g.notices.add(
            &FS_1542,
            format!("{NAME}: no subject and no hemisphere: FreeSurfer takes the environment's first variable as the hemisphere"),
        );
    }
    let sname = sname.unwrap_or_else(|| "(null)".to_owned());
    let hemi = hemi.unwrap_or_else(|| "(null)".to_owned());
    let orig_name = o.orig_name.clone().unwrap_or_else(|| "(null)".to_owned());
    let Some(sdir) = env.get("SUBJECTS_DIR") else {
        log::error_exit(
            g,
            r.err,
            ERROR_BADPARM,
            &format!("{NAME}: SUBJECTS_DIR not defined in environment.\n"),
        )?;
        unreachable!("ErrorExit ends the program");
    };
    let sdir = sdir.to_string_lossy().into_owned();
    if sdir.len() >= STRLEN {
        g.notices.add(
            &FS_1543,
            format!(
                "{NAME}: SUBJECTS_DIR of {} bytes, 1,024 or more, is taken whole (FreeSurfer aborts)",
                sdir.len()
            ),
        );
        if g.notices.reproduce() {
            let _ = r
                .err
                .write_all(b"*** buffer overflow detected ***: terminated\n");
            r.lost = true;
            return Err(Fatal::Exit(ABORT));
        }
    }
    let surf_name = |err: &mut dyn Write, name: &str, line: i32| {
        cut(err, format!("{sdir}/{sname}/surf/{hemi}.{name}"), line)
    };
    let fname = surf_name(r.err, &orig_name, 198);
    let _ = writeln!(r.out, "reading input surface {fname}...");
    let mut sg = SurfGlobals::default();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    let Some(mut mris) = readwrite::read_over_alloc(g, &mut sg, &mut io, r.dir, &fname, 1.1)?
    else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read input surface {fname}"),
        )?;
        unreachable!("ErrorExit ends the program");
    };
    mrisurf::add_command_line(g, io.err, &mut mris, cmdline.as_bytes());
    mris.subject_name = sname.clone();
    let e = toprest::compute_euler_number(&mris);
    let eno = e.euler;
    let _ = writeln!(
        io.err,
        "Before topology correction, eno={eno} (nv={}, nf={}, ne={}, g={})",
        e.nvertices,
        e.nfaces,
        e.nedges,
        (2 - eno) / 2
    );
    if eno == 2 {
        let _ = write!(
            io.err,
            "The Euler Number of this surface is 2\nNothing to do\nProgram exiting\n"
        );
        return Err(Fatal::Exit(0));
    }
    if toprest::is_surface_valid(g, &mut io, &mut mris, 0, 1)? == 0 {
        let _ = writeln!(
            io.err,
            "The original surface is not a valid tessellated manifold!!!"
        );
        let _ = write!(io.err, "\nAbort !!!\n");
        alloc::free(g, io.err, &mut Some(mris));
        return Err(Fatal::Exit(255));
    }
    let _ = writeln!(io.err, "   The original surface is a valid manifold");
    let _ = writeln!(io.err, "   Counting the number of connected components");
    let mut ncpts = 0i32;
    let mut did_extract_main_component = false;
    extract_main_component(
        g,
        &mut sg,
        &mut io,
        &mut mris,
        true,
        false,
        Some(&mut ncpts),
    )?;
    if ncpts != 1 {
        let _ = writeln!(
            io.err,
            "The original surface has more than one component ({ncpts} components)!!"
        );
        let _ = writeln!(
            io.err,
            "   ->   Extracting the largest component of the initial surface"
        );
        positions::save_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
        let _ = surf_name(io.err, "qsphere", 246);
        read_sphere(g, &mut sg, &mut io, r.dir, &mut mris, &orig_name)?;
        positions::save_vertex_positions(g, &mut io, &mut mris, CANONICAL_VERTICES)?;
        positions::restore_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
        match extract_main_component(
            g,
            &mut sg,
            &mut io,
            &mut mris,
            false,
            false,
            Some(&mut ncpts),
        )? {
            Extracted::New(m) => {
                alloc::free(g, io.err, &mut Some(mris));
                mris = *m;
            }
            Extracted::Same => {}
        }
        did_extract_main_component = true;
    } else {
        let _ = writeln!(io.err, "   The original surface has one component");
    }
    if o.no_self_intersections != 0 {
        if mht::is_mris_self_intersecting(g, io.err, &mris)? != 0 {
            let _ = writeln!(io.err, "The original surface self-intersects!!!");
            let _ = write!(io.err, "\nAbort !!!\n");
            alloc::free(g, io.err, &mut Some(mris));
            return Err(Fatal::Exit(255));
        }
        let _ = writeln!(io.err, "   The original surface does not self-intersect");
    }
    let _ = writeln!(io.err);
    positions::save_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
    metric::average_vertex_positions(g, &mut io, &mut mris, 2)?;
    if o.no_self_intersections != 0 && mht::is_mris_self_intersecting(g, io.err, &mris)? != 0 {
        let _ = writeln!(
            io.err,
            "Smoothing led to self-intersection: restoring original vertices"
        );
        positions::restore_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
    }
    positions::save_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
    let fname = surf_name(io.err, "input", 290);
    // FreeSurfer does not look at the writer's answer
    let _ = readwrite::write(g, &mut io, r.dir, &mut mris, &fname)?;
    let nloops = (2 - eno) / 2;
    let _ = write!(io.err, "The surface has {nloops} loops (X={eno})\n\n");
    if did_extract_main_component {
        positions::restore_vertex_positions(g, &mut io, &mut mris, CANONICAL_VERTICES)?;
    } else {
        let _ = surf_name(io.err, "qsphere", 310);
        read_sphere(g, &mut sg, &mut io, r.dir, &mut mris, &orig_name)?;
    }
    metric::center_sphere(g, &mut io, &mut mris)?;
    positions::save_vertex_positions(g, &mut io, &mut mris, CANONICAL_VERTICES)?;
    let _ = writeln!(io.err, "identify defects...");
    let dl = topofix::identify_defects(g, &mut io, r.dir, &mut mris)?;
    positions::restore_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
    positions::save_vertex_positions(g, &mut io, &mut mris, CANONICAL_VERTICES)?;
    let fname = cut(io.err, format!("{sdir}/{sname}/mri/brain.mgz"), 339);
    let _ = writeln!(io.out, "reading brain volume from brain...");
    let Some(mri) = mri_read_volume(g, io.out, io.err, &env, r.dir, &fname)? else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read brain volume from {fname}"),
        )?;
        unreachable!("ErrorExit ends the program");
    };
    let fname = cut(io.err, format!("{sdir}/{sname}/mri/wm.mgz"), 354);
    let _ = writeln!(io.out, "reading wm segmentation from wm...");
    let Some(mri_wm) = mri_read_volume(g, io.out, io.err, &env, r.dir, &fname)? else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read wm volume from {fname}"),
        )?;
        unreachable!("ErrorExit ends the program");
    };
    mark_defects(&mut mris, &dl);
    let fname = surf_name(io.err, "defects", 381);
    // FreeSurfer does not look at the writer's answer
    let _ = curvfile::write_curvature(g, &mut io, r.dir, &mut mris, &fname, None)?;

    let mut mc = mt::duplicate_over(g, &mut sg, &mut io, &mris)?;
    mc.r#type = MRIS_TRIANGULAR_SURFACE;
    alloc::free(g, io.err, &mut Some(mris));
    positions::save_vertex_positions(g, &mut io, &mut mc, ORIGINAL_VERTICES)?;
    mp::compute_metric_properties(g, &mut sg, &mut io, &mut mc)?;
    let mut parms = TopoParms {
        verbose: o.verbose,
        smooth: o.smooth,
        match_: o.match_,
        no_self_intersections: o.no_self_intersections,
        write: o.write,
        nattempts_percent: o.nattempts_percent,
        minimal_mode: o.minimal_mode,
        nminattempts: o.nminattempts,
        minimal_loop_percent: o.minimal_loop_percent,
        l_curv: o.l_curv,
        l_unmri: o.l_unmri,
        volume_resolution: o.volume_resolution,
        contrast: o.contrast,
        ..TopoParms::default()
    };
    let stats = topofit::init_topo_fix_parameters(
        g,
        &mut sg,
        &mut io,
        r.dir,
        &mut mc,
        &dl,
        &mri,
        &mut parms.contrast,
    )?;
    // `if (argc > 3) def = atoi(argv[3])`: the third word after the options
    let def = argv.get(at + 2).map_or(-1, |a| atoi(a.as_bytes()));
    let mut fx = Fixer {
        mri: &mri,
        mri_wm: &mri_wm,
        dl: &dl,
        stats,
        statics: FitnessStatics::default(),
        disks: (0..4).map(PatchDisk::new).collect(),
        loop_notes: LoopNotes {
            reproduce: g.notices.reproduce(),
            ..LoopNotes::default()
        },
        s_nbr: 0,
        dir: r.dir,
        env: &env,
    };
    for (i, defect) in dl.defects.iter().enumerate() {
        let num = (i + 1) as i32;
        if def > 0 && def != num {
            continue;
        }
        for n in 0..usize::try_from(mc.nvertices).unwrap_or(0) {
            mc.vertex_mut(n).marked2 = 0;
        }
        for &vno in defect.vertices.iter().chain(&defect.border) {
            // `int` into the vertex's `short`
            mc.vertex_mut(vno as usize).marked2 = num as i16;
        }
        parms.defect_number = num;
        correct::correct_defect(g, &mut sg, &mut io, &mut fx, &mut mc, num, &mut parms)?;
        note_loops(g, &fx.loop_notes, num);
        let _ = writeln!(
            io.err,
            "AFTER CORRECTION, EULER IS {} ",
            mt::get_euler(&mut mc, -1)
        );
        let medium = parms.verbose >= VERBOSE_MODE_MEDIUM;
        let is_valid = toprest::is_surface_valid(g, &mut io, &mut mc, 0, i32::from(medium))?;
        if is_valid == 0 {
            if !medium {
                toprest::is_surface_valid(g, &mut io, &mut mc, 0, 1)?;
            }
            // FreeSurfer's `\\n`: a backslash and an n, no new line
            let _ = write!(
                io.err,
                "The original surface is not a valid tessellated manifold anymore!!!\\n"
            );
            let _ = write!(io.err, "\nAbort !!!\n");
            alloc::free(g, io.err, &mut Some(mc));
            log::error_exit(
                g,
                io.err,
                ERROR_BADPARM,
                &format!("Defect #{def}: The topology correction generated an invalid surface\n"),
            )?;
            unreachable!("ErrorExit ends the program");
        }
    }
    drop(fx);
    if parms.no_self_intersections != 0 {
        if mht::is_mris_self_intersecting(g, io.err, &mc)? != 0 {
            let _ = write!(io.err, "\nThe final surface self-intersects !\n");
            if o.noint {
                intersect::remove_intersections(g, &mut io, &mut mc, 0)?;
            }
        } else {
            let _ = write!(io.err, "\nThe final surface does not self-intersect !\n");
        }
    }
    let e = toprest::compute_euler_number(&mc);
    let _ = writeln!(
        io.err,
        "after topology correction, eno={} (nv={}, nf={}, ne={}, g={})",
        e.euler,
        e.nvertices,
        e.nfaces,
        e.nedges,
        (2 - e.euler) / 2
    );
    props8::mark_orientation_changes(&mut mc, &mut io);
    let out_name = o.out_name.clone().unwrap_or_else(|| "(null)".to_owned());
    let fname = if o.asc {
        surf_name(io.err, &format!("{out_name}.asc"), 464)
    } else {
        surf_name(io.err, &out_name, 470)
    };
    // FreeSurfer does not look at the writer's answer
    let _ = readwrite::write(g, &mut io, r.dir, &mut mc, &fname)?;
    let _ = write!(io.err, "\n\n");
    let msec = then.milliseconds() as i32;
    let _ = writeln!(
        io.err,
        "topology fixing took {} minutes",
        fmt_f(f64::from(msec as f32 / (60.0f32 * 1000.0f32)), 2, 1)
    );
    Ok(())
}

/// FS-1547 and FS-1548 noted when a loop search of the defects so far met them (each once, with the
/// first defect's numbers).
fn note_loops(g: &mut Globals, n: &LoopNotes, defect: i32) {
    let back = [
        (n.region, "faces taken in with their region"),
        (n.earlier, "an earlier search's numbers"),
        (n.memory, "numbers never set"),
        (n.endless, "a way that never ends (no loop)"),
    ];
    if back.iter().any(|b| b.0 != 0) {
        let what: Vec<String> = back
            .iter()
            .filter(|b| b.0 != 0)
            .map(|b| format!("{} through {}", b.0, b.1))
            .collect();
        g.notices.add(
            &FS_1547,
            format!(
                "mris_topo_fixer: defect {defect}: loops traced back: {}",
                what.join(", ")
            ),
        );
    }
    if n.open != 0 {
        g.notices.add(
            &FS_1548,
            format!(
                "mris_topo_fixer: defect {defect}: {} loops are not one ring of faces",
                n.open
            ),
        );
    }
}

/// Every vertex's `curv` and `marked2` 0, then each defect's vertices and border (list index `i`)
/// `i + 1`: the curvature written as `<hemi>.defects`.
fn mark_defects(mris: &mut Mris, dl: &DefectList) {
    for n in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let v = mris.vertex_mut(n);
        v.curv = 0.0;
        v.marked2 = 0;
    }
    for (i, defect) in dl.defects.iter().enumerate() {
        for &vno in defect.vertices.iter().chain(&defect.border) {
            let v = mris.vertex_mut(vno as usize);
            v.curv = (i + 1) as f32;
            // `int` into the vertex's `short`
            v.marked2 = (i + 1) as i16;
        }
    }
}
