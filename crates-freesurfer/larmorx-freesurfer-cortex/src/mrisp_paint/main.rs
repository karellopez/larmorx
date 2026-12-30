// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mrisp_paint`'s program (`mrisp_paint/mrisp_paint.cpp` 1-387): the entry point [`run`]
//! (registered as `mrisp_paint` in the crate's `PROGRAMS`), [`main`] and the options
//! ([`get_option`]).
//!
//! `mrisp_paint [options] <template>[#<frame>] <surface> <output>`. The version options
//! (`handleVersionOption`; only those: status 0), `ErrorInit`, `DiagInit`; the options while the
//! next argument starts with `-` (compared without case: `--help`, `--usage`, `--version`,
//! `-coords`, `-SDIR`, `-NFRAMES`, `-variance`; then by the first letter: `A`, `F`, `N`, `W`, `S`,
//! `V`, `?`, `H`, `U`; anything else `unknown option <arg>` on standard error, status 1); fewer
//! than three arguments left: the help, status 1. The surface read, the template read (the
//! frame's number after its first `#`, which wins over `-f`), then either (`-coords`) the white
//! surface from the map's first three frames written, or the frame sampled at each vertex (`-n`:
//! over the square root of the next frame's sample), averaged (`-a`) over neighbours, compared
//! with the subject's own field (`-variance`: its mean error printed, both fields normalized), its
//! square root taken (`-s`) and written as a curvature; status 0 (the writes' answers are not read:
//! FS-1620).
//!
//! No step of the sampling runs on several threads in FreeSurfer; the surface read's loops do, the
//! port's on the settings' threads, one answer for any count.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1617, FS_1618, FS_1619, FS_1620, FS_1621};
use larmorx_freesurfer_core::cstd::atoi;
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::{DIAG_WRITE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADPARM, ERROR_NOFILE, ERROR_UNSUPPORTED, Fatal, NO_ERROR,
};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_core::version::{get_version, handle_version_option};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::curvfile::{read_curvature_file, write_curvature};
use larmorx_freesurfer_surf::field_code::{is_distance_field, return_field_name};
use larmorx_freesurfer_surf::metric::NORM_MEAN;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp::{
    MrisP, coords_from_parameterization_barycentric, from_parameterization, mrisp_read,
    normalize_from_parameterization,
};
use larmorx_freesurfer_surf::nbhd::{reset_neighborhood_size, set_neighborhood_size_and_dist};
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::props::normalize_field;
use larmorx_freesurfer_surf::props5::use_mean_curvature;
use larmorx_freesurfer_surf::props6::compute_second_fundamental_form;
use larmorx_freesurfer_surf::props8;
use larmorx_freesurfer_surf::props10::mris_average_curvatures;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::valcopy::{copy_curvature_to_values, copy_values_to_curvature};
use larmorx_freesurfer_surf::valmarks::sqrt_val;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, PIAL_VERTICES, WHITE_VERTICES};
use larmorx_freesurfer_surf::vpos::read_vertex_positions;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mrisp_paint";

/// `mrisp_paint.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mrisp_paint.help.xml");

/// `STRLEN`: the room of the subjects folder and of a file's name.
const STRLEN: usize = 1024;
/// `surface_names`: the surface a computed field comes from (the fields 0 and 2; no other field
/// is computed).
const SURFACE_NAMES: [&str; 3] = ["inflated", "smoothwm", "smoothwm"];
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// The status of a process ended by `SIGABRT`.
const ABORT: i32 = 134;

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
    /// A crash (`reproduce`) that loses the standard output not yet written out.
    pub lost: bool,
}

impl Run<'_, '_> {
    /// The library's view of the streams, with the run's environment `env`.
    fn io<'s>(&'s mut self, env: &'s Environment) -> Io<'s> {
        Io {
            out: &mut *self.out,
            err: &mut *self.err,
            env,
        }
    }
}

/// `mrisp_paint`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; a crash (`reproduce`) loses what FreeSurfer had
/// not written out (all but its full 4,096-byte buffers).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of(settings);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    g.comm = larmorx_freesurfer_core::random::comm_of(NAME);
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
        (
            status,
            r.lost || i32::from(status) == SEGFAULT || i32::from(status) == ABORT,
        )
    };
    streams.finish(lost && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// The options `get_option` sets.
struct Options {
    /// `coords`: the positions `-coords` names, -1 without it.
    coords: i32,
    normalize: bool,
    navgs: i32,
    sqrt_flag: bool,
    frame_number: i32,
    /// `subjects_dir`: `-SDIR`'s, empty without it.
    subjects_dir: String,
    /// `-variance`'s subject, hemisphere and field.
    variance: Option<(String, String, i32)>,
}

/// `print_usage()`: the help (`outputHelpXml`) on standard output.
fn print_usage(g: &mut Globals, r: &mut Run) {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
}

/// `argv[k]` of `get_option` (`rest[0]` is `argv[1]`): `None` for `argv[argc]` (`NULL`) and past
/// it (FreeSurfer reads the process's environment strings there; FS-1617).
fn arg(rest: &[String], k: usize) -> Option<&str> {
    rest.get(k - 1).map(String::as_str)
}

/// The option's first value (`argv[2]`), or FS-1617's end: FreeSurfer reads it through a `NULL`
/// (status 139, `reproduce`); by default `mrisp_paint: option <opt> needs <what>` on standard
/// error, status 1.
fn value<'s>(
    g: &mut Globals,
    r: &mut Run,
    rest: &'s [String],
    what: &str,
) -> Result<&'s str, Fatal> {
    if let Some(v) = arg(rest, 2) {
        return Ok(v);
    }
    g.notices.add(
        &FS_1617,
        format!("{NAME}: option '{}' without its value: FreeSurfer reads a NULL argument and crashes (status 139)", rest[0]),
    );
    if g.notices.reproduce() {
        r.lost = true;
        return Err(Fatal::Exit(SEGFAULT));
    }
    let _ = writeln!(r.err, "{NAME}: option {} needs {what}", rest[0]);
    Err(Fatal::Exit(1))
}

/// `strcpy(subjects_dir, s)` into 1,024 bytes: FS-1621, FreeSurfer's checked copy aborts on a
/// longer one; by default the whole name is kept.
fn subjects_dir(g: &mut Globals, r: &mut Run, s: &str) -> Result<String, Fatal> {
    if s.len() >= STRLEN {
        g.notices.add(
            &FS_1621,
            format!("{NAME}: a subjects folder of {} bytes, {STRLEN} or more, is kept whole (FreeSurfer aborts)", s.len()),
        );
        if g.notices.reproduce() {
            let _ = r
                .err
                .write_all(b"*** buffer overflow detected ***: terminated\n");
            return Err(Fatal::Exit(ABORT));
        }
    }
    Ok(s.to_owned())
}

/// `-variance <subject> <hemi> <field>` (`argv[2]` to `argv[4]`): the three values, the field's
/// number checked (`Incorrect Field Number`, status 255, below 0; a number that names no field
/// ends the program too) and `generating variance map for with field <n> (<subject>/surf/<hemi>.
/// <name>) ` on standard error. FS-1617 with fewer than three values: `argv[argc]` is `NULL`, what
/// follows it the environment's strings (read as the field 0); FreeSurfer crashes on a `NULL`
/// field and otherwise goes on to its help, as `reproduce` does (a hemisphere from the environment
/// left empty).
fn variance(g: &mut Globals, r: &mut Run, o: &mut Options, rest: &[String]) -> Result<(), Fatal> {
    let given = rest.len() - 1;
    if given < 3 {
        g.notices.add(
            &FS_1617,
            format!("{NAME}: option '{}' given {given} of its three values: FreeSurfer reads a NULL argument{}", rest[0], if given == 2 { " and crashes (status 139)" } else { " and the environment's strings" }),
        );
        if !g.notices.reproduce() {
            let _ = writeln!(
                r.err,
                "{NAME}: option {} needs a subject, a hemisphere and a field number",
                rest[0]
            );
            return Err(Fatal::Exit(1));
        }
        if given == 2 {
            r.lost = true;
            return Err(Fatal::Exit(SEGFAULT));
        }
    }
    let subject = arg(rest, 2).unwrap_or("(null)").to_owned();
    let past_end = if given == 0 { "" } else { "(null)" };
    let hemi = arg(rest, 3).unwrap_or(past_end).to_owned();
    let field = arg(rest, 4).map_or(0, |s| atoi(s.as_bytes()));
    if field < 0 {
        let _ = writeln!(r.err, "Incorrect Field Number");
        return Err(Fatal::Exit(255));
    }
    let env = r.env.clone();
    let name = return_field_name(&mut r.io(&env), field)?;
    let _ = writeln!(
        r.err,
        "generating variance map for with field {field} ({subject}/surf/{hemi}.{}) ",
        name.unwrap_or("(null)")
    );
    o.variance = Some((subject, hemi, field));
    Ok(())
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
    if is(g, "COORDS") {
        let v = value(g, r, rest, "white or pial")?;
        o.coords = if stricmp(g, v, "white") == 0 {
            WHITE_VERTICES
        } else if stricmp(g, v, "pial") == 0 {
            PIAL_VERTICES
        } else {
            let m = format!("Unknown coords value {v}");
            log::error_exit(g, r.err, ERROR_UNSUPPORTED, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        let _ = writeln!(
            r.out,
            "writing coords {v} ({}) into parameterizaton",
            o.coords
        );
        return Ok(1);
    }
    if is(g, "SDIR") {
        let v = value(g, r, rest, "a folder")?;
        o.subjects_dir = subjects_dir(g, r, v)?;
        let _ = writeln!(r.out, "using {} as subjects directory", o.subjects_dir);
        return Ok(1);
    }
    if is(g, "NFRAMES") {
        let n = atoi(value(g, r, rest, "a number")?.as_bytes());
        let _ = writeln!(r.out, "writing out {n} frames - NOT IMPLEMENTED YET");
        return Err(Fatal::Exit(1));
    }
    if is(g, "variance") {
        variance(g, r, o, rest)?;
        return Ok(3);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'A') => {
            o.navgs = atoi(value(g, r, rest, "a number")?.as_bytes());
            let _ = writeln!(r.err, "averaging curvature patterns {} times...", o.navgs);
            Ok(1)
        }
        Some(b'F') => {
            o.frame_number = atoi(value(g, r, rest, "a frame number")?.as_bytes());
            let _ = writeln!(r.out, "writing out frame {}", o.frame_number);
            Ok(1)
        }
        Some(b'N') => {
            o.normalize = true;
            let _ = writeln!(r.err, "normalizing curvature by variance.");
            Ok(0)
        }
        Some(b'W') => {
            g.gdiag |= DIAG_WRITE;
            Ok(0)
        }
        Some(b'S') => {
            let _ = writeln!(r.out, "taking sqrt before writing...");
            o.sqrt_flag = true;
            Ok(0)
        }
        Some(b'V') => {
            g.gdiag_no = atoi(value(g, r, rest, "a vertex number")?.as_bytes());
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

/// FS-1620: `what` was not written; FreeSurfer reads no answer and ends with status 0.
fn not_written(g: &mut Globals, what: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1620,
        format!("{NAME}: {what} was not written: FreeSurfer ends with status 0"),
    );
    if g.notices.reproduce() {
        Ok(())
    } else {
        Err(Fatal::Exit(1))
    }
}

/// `snprintf(fname, STRLEN, ...)`: the name cut at 1,023 bytes with `main: Truncation on line
/// <line>` on standard error (FreeSurfer's behaviour, kept).
fn strlen_name(io: &mut Io, name: String, line: u32) -> String {
    if name.len() < STRLEN {
        return name;
    }
    // (`std::cerr`: the standard output flushed first)
    let _ = io.out.flush();
    let _ = writeln!(io.err, "main: Truncation on line {line}");
    let mut cut = STRLEN - 1;
    while !name.is_char_boundary(cut) {
        cut -= 1;
    }
    name[..cut].to_owned()
}

/// FS-1619: a subject's file that cannot be read. `ErrorExit(ERROR_BADPARM, "%s: could not load
/// file %s\n", fname)` has no second value: FreeSurfer writes `errno`'s message and crashes
/// formatting its own (status 139, `reproduce`).
fn not_loaded(g: &mut Globals, io: &mut Io, fname: &str) -> Fatal {
    g.notices.add(
        &FS_1619,
        format!("{NAME}: the message for {fname}, which cannot be read, names a value never given: FreeSurfer crashes (status 139)"),
    );
    if g.notices.reproduce() {
        // the messages before (`std::cerr`) flush the standard output
        let _ = io.out.flush();
        if g.errno != 0 {
            log::error(g, io.err, &log::strerror(g.errno));
        }
        return Fatal::Exit(SEGFAULT);
    }
    let m = format!("{}: could not load file {fname}\n", g.progname);
    match log::error_exit(g, io.err, ERROR_BADPARM, &m) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// `main`'s `-variance` part: a copy of the surface with the subject's own field (read, or for
/// the fields 0 and 2 the mean curvature of the subject's inflated or smoothed white surface), both
/// fields normalized, the copy's the variance of the map's next frame; the root of the mean of the
/// squared differences over the variance (at least 0.01) printed.
#[allow(clippy::too_many_arguments)]
fn compare(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    o: &Options,
    (subject, hemi, field): &(String, String, i32),
    subjects_dir: &str,
    mrisp: &MrisP,
    mris: &mut Mris,
) -> Result<(), Fatal> {
    let mut var = props8::clone(g, sg, io, mris)?;
    if let Some(name) = return_field_name(io, *field)? {
        let fname = strlen_name(
            io,
            format!("{subjects_dir}/{subject}/surf/{hemi}.{name}"),
            187,
        );
        if read_curvature_file(g, sg, io, dir, &mut var, &fname, None, None)? != NO_ERROR {
            return Err(not_loaded(g, io, &fname));
        }
    } else {
        let name = SURFACE_NAMES[*field as usize];
        let fname = strlen_name(
            io,
            format!("{subjects_dir}/{subject}/surf/{hemi}.{name}"),
            199,
        );
        save_vertex_positions(g, io, &mut var, CANONICAL_VERTICES)?;
        if read_vertex_positions(g, sg, io, dir, &mut var, &fname)? != NO_ERROR {
            return Err(not_loaded(g, io, &fname));
        }
        // FS-1618: `MRISsetNeighborhoodSizeAndDist(mris_var, -1)`, "back to max", fails its
        // assertion (a size of 1 to 3)
        g.notices.add(
            &FS_1618,
            format!("{NAME}: -variance with the computed field {field}: FreeSurfer stops with a failed assertion"),
        );
        let size = if g.notices.reproduce() {
            -1
        } else {
            i32::from(var.max_nsize)
        };
        let set = set_neighborhood_size_and_dist(g, sg, io, &mut var, size);
        // (the failed assertion's message is flushed)
        let _ = io.out.flush();
        set?;
        compute_metric_properties(g, sg, io, &mut var)?;
        compute_second_fundamental_form(g, sg, io, dir, &mut var)?;
        use_mean_curvature(&mut var);
        mris_average_curvatures(&mut var, o.navgs);
        reset_neighborhood_size(g, io, &mut var, 1)?;
        restore_vertex_positions(g, io, &mut var, CANONICAL_VERTICES)?;
    }
    let distance = is_distance_field(io, *field)?;
    normalize_field(io, &mut var, distance, NORM_MEAN);
    normalize_field(io, mris, distance, NORM_MEAN);
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..n {
        let v = var.vertex_mut(vno);
        v.curvbak = v.curv;
    }
    from_parameterization(g, io, mrisp, &mut var, o.frame_number.wrapping_add(1))?;
    let mut sse_sum = 0.0f32;
    for vno in 0..n {
        let v = var.vertex_mut(vno);
        // `var = MAX(0.01, v->curv)` in `double`, stored as `float`
        let variance = if 0.01 > f64::from(v.curv) {
            0.01f64 as f32
        } else {
            v.curv
        };
        let d = sse::sub(v.curvbak, mris.vertex(vno).curv);
        v.curv = sse::div(sse::mul(d, d), variance);
        sse_sum = sse::add(sse_sum, v.curv);
    }
    let root = sse::sqrt(sse::div(sse_sum, mris.nvertices as f32));
    let _ = writeln!(io.err, "XXXXXXXXXXXXXXXXXXX\n");
    let _ = writeln!(
        io.err,
        "The SSE for this field is {}",
        cfmt::f(f64::from(root), 6)
    );
    let _ = writeln!(io.err, "\nXXXXXXXXXXXXXXXXXXX\n");
    larmorx_freesurfer_core::leave::leave(var);
    Ok(())
}

/// `mrisp_paint`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, left) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    g.progname = left[0].clone();
    diag_init(g, r.env, r.out);
    let mut o = Options {
        coords: -1,
        normalize: false,
        navgs: 0,
        sqrt_flag: false,
        frame_number: 0,
        subjects_dir: String::new(),
        variance: None,
    };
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
    let (mut template, surf_fname, out_fname) = (rest[0].clone(), &rest[1], &rest[2]);
    let env = r.env.clone();
    let dir = r.dir;
    let _ = writeln!(r.err, "reading surface from {surf_fname}...");
    let mut sg = SurfGlobals::default();
    let Some(mut mris) = readwrite::read(g, &mut sg, &mut r.io(&env), dir, surf_fname, true)?
    else {
        let m = format!("{}: could not read surface file {surf_fname}", g.progname);
        log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    if let Some(p) = template.find('#') {
        o.frame_number = atoi(&template.as_bytes()[p + 1..]);
        template.truncate(p);
    }
    let _ = writeln!(
        r.err,
        "reading template parameterization from {template}..."
    );
    let Some(mrisp) = mrisp_read(g, &mut r.io(&env), dir, &template)? else {
        let m = format!("{}: could not open template file {template}", g.progname);
        log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let mut io = r.io(&env);
    if o.coords >= 0 {
        coords_from_parameterization_barycentric(g, &mut io, &mut mris, &mrisp, o.coords)?;
        restore_vertex_positions(g, &mut io, &mut mris, WHITE_VERTICES)?;
        let _ = writeln!(io.out, "writing surface to {out_fname}");
        let written = readwrite::write(g, &mut io, dir, &mut mris, out_fname)?;
        larmorx_freesurfer_core::leave::leave(mris);
        return if written == NO_ERROR {
            Ok(())
        } else {
            not_written(g, out_fname)
        };
    }
    if o.normalize {
        normalize_from_parameterization(g, &mut io, &mrisp, &mut mris, o.frame_number)?;
    } else {
        from_parameterization(g, &mut io, &mrisp, &mut mris, o.frame_number)?;
    }
    mris_average_curvatures(&mut mris, o.navgs);
    if let Some(field) = o.variance.take() {
        let subjects = if o.subjects_dir.is_empty() {
            match env.get("SUBJECTS_DIR") {
                Some(v) => {
                    let v = v.to_string_lossy().into_owned();
                    subjects_dir(g, r, &v)?
                }
                None => {
                    let m = format!("{}: SUBJECTS_DIR not defined in environment", g.progname);
                    log::error_exit(g, r.err, ERROR_BADPARM, &m)?;
                    unreachable!("ErrorExit ends the program")
                }
            }
        } else {
            o.subjects_dir.clone()
        };
        compare(
            g,
            &mut sg,
            &mut r.io(&env),
            dir,
            &o,
            &field,
            &subjects,
            &mrisp,
            &mut mris,
        )?;
    }
    let mut io = r.io(&env);
    let _ = writeln!(io.err, "writing curvature file to {out_fname}...");
    if o.sqrt_flag {
        copy_curvature_to_values(&mut mris);
        sqrt_val(&mut mris);
        copy_values_to_curvature(&mut mris);
    }
    let written = write_curvature(g, &mut io, dir, &mut mris, out_fname, None)?;
    larmorx_freesurfer_core::leave::leave(mris);
    if written == NO_ERROR {
        Ok(())
    } else {
        not_written(g, out_fname)
    }
}
