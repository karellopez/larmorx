// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology`'s program (`mris_fix_topology/mris_fix_topology.cpp` 1-891): the entry point
//! [`run`] (registered as `mris_fix_topology` in the crate's `PROGRAMS`), [`main`] and the options
//! ([`get_option`]).
//!
//! `mris_fix_topology [options] <subject> <hemi>`. The command line kept for the surface
//! (`getAllInfo`), the version options (`handleVersionOption`; only those: status 0), the
//! topology parameters' defaults, `ErrorInit`, `DiagInit`; then the options while the next
//! argument starts with `-`, compared without case (each prints what it sets, mostly on standard
//! error): `--help`, `--usage` (the help on standard output, status 1), `--version` (the version
//! on standard error, status 1), `name`/`sphere`, `inflated`, `wm`, `orig`, `defect`, `out`,
//! `brain`, `surf` (names), `verbose`, `verbose_low`, `warnings`, `errors` (the verbose modes),
//! `sphere_smooth`, `rusage` (its value skipped), `int`, `movie`, `intersect`, `mappings`,
//! `correct_defect`, `mri`, `curv`, `qcurv`, `unmri`, `vol`, `patches`, `generations`, `niters`,
//! `optimize`, `ga`, `match`, `smooth`, `select`, `save <folder> <defect>`, `genetic`, `random`,
//! `variable`, `eliminate`, `keep`, `edge_table`, `diag`, `diagonly`, `sdir`, `wi`, `suffix`,
//! `add`, `noadd`, `openmp`/`threads`, `seed`, `mgz`, `nomgz`; then by the first letter: `S
//! <n>` (the soap-bubble iterations), `?`, `H`, `U` (the help, status 1), `V <vno>` (`Gdiag_no`);
//! anything else `unknown option <ARG>` on standard error and the help, status 1. Fewer than one
//! argument left: the help, status 1.
//!
//! Then the parameters (`print_parameters`, standard error), the version twice on standard output
//! (flushed); `SUBJECTS_DIR` (or `-sdir`); `<sdir>/<subject>/<surf>/<hemi>.<sphere>` read with
//! room for 10 % more vertices and faces (`MRISreadOverAlloc`); its Euler counts (`before
//! topology correction, eno=...`); projected on the sphere of radius 100, smoothed on it
//! (`-sphere_smooth`, 5 rounds by default) and saved as the canonical positions; the brain volume
//! (`<sdir>/<subject>/mri/<brain>[.mgz]`, scaled to 255 when its largest value is above 255) and
//! the white-matter volume; the original surface's properties (`MRISreadOriginalProperties`), the
//! inflated positions (saved as the temporary ones); the canonical positions back, their metric
//! properties; `using quasi-homeomorphic spherical map to tessellate cortical surface...`; then
//! `MRIScorrectTopology` (`larmorx_freesurfer_defect::correct`). With `-diagonly` the program ends
//! there (status 0) after the three defect files.
//!
//! Then each defect retessellated by the genetic search (`-ga`), the random one (`-random`) or the
//! greedy one (the default), the corrected surface finished, its long edges divided (`-add`, the
//! default without `-ga`) and written ([`main`]). `-mappings` ends with an error (FS-1579: it
//! always crashes in FreeSurfer 8.2.0).
//!
//! FreeSurfer runs part of the retessellation's likelihood on OpenMP threads (recon-all passes
//! `-threads 1`: the result changes with the count); `-threads` sets the run's threads here, with
//! one answer for any count.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mris-fix-topology.md`):
//! FS-1523 (`-sphere_smooth` negative: an endless loop), FS-1524 (more than 25,000 defects),
//! FS-1525 (an option's value missing), FS-1526 (`-sdir`, `-suffix` or `SUBJECTS_DIR` of 1,024
//! bytes or more), FS-1527 (a volume's name of 1,020 bytes or more with `.mgz` added), FS-1756 (the
//! crossing faces taken out of positions that are not written).

use std::io::Write;

use larmorx_core::defects::{FS_1523, FS_1525, FS_1526, FS_1527, FS_1756};
use larmorx_freesurfer_core::cstd::{atof, atoi, fmt_f, format_double, strtol10};
use larmorx_freesurfer_core::diag::{DIAG_SAVE_DIAGS, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::random::set_random_seed;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{get_vm_peak, stricmp};
use larmorx_freesurfer_core::version::{get_all_info, get_version, handle_version_option};
use larmorx_freesurfer_defect::correct::{
    Correction, correct_topology, finish_correction, retessellate_defects,
};
use larmorx_freesurfer_defect::divide::divide_long_edges;
use larmorx_freesurfer_defect::optimal::GaStatics;
use larmorx_freesurfer_defect::types::{
    GENETIC_SEARCH, GREEDY_SEARCH, RANDOM_SEARCH, TopologyParms,
};
use larmorx_freesurfer_deform::intersect::remove_intersections;
use larmorx_freesurfer_deform::smooth_sphere::smooth_on_sphere;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props8::mark_orientation_changes;
use larmorx_freesurfer_surf::props10::mris_mark_intersections;
use larmorx_freesurfer_surf::toprest::compute_euler_number;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, ORIGINAL_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{mp, mrisurf, positions, project, readwrite, vpos};
use larmorx_freesurfer_volume::arith::{Pair, mri_scalar_mul, mri_val_range};
use larmorx_freesurfer_volume::vgeom::get_vol_geom;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_fix_topology";

/// `mris_fix_topology.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_fix_topology.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// The status of a process ended by `SIGABRT` (glibc's checked string functions).
const ABORT: i32 = 134;
/// `STRLEN` (`include/const.h`): the program's buffers of names.
const STRLEN: usize = 1024;

/// The program's streams, environment and working directory.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
}

/// `mris_fix_topology`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; a crash or an abort
/// (`reproduce`) loses what FreeSurfer had not written out.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of_original_rounding(settings);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let streams = crate::cstdout::streams(&g, out);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut e = streams.err(&mut terr);
        let mut o = streams.out();
        let mut r = Run {
            out: &mut o,
            err: &mut e,
            env: &settings.env,
            dir: settings.dir.as_deref(),
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    let code = i32::from(status);
    streams.finish((code == ABORT || code == SEGFAULT) && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// The options `get_option` sets and the program's other static variables.
struct Options {
    /// `exit_after_diag` (and `topology_fixing_exit_after_diag`, set together by `-diagonly`).
    exit_after_diag: bool,
    /// The names; `None` for a `NULL` FreeSurfer took from a missing value (`reproduce`).
    surf_dir: Option<String>,
    brain_name: Option<String>,
    wm_name: Option<String>,
    sphere_name: Option<String>,
    inflated_name: Option<String>,
    orig_name: Option<String>,
    out_name: Option<String>,
    defectbasename: Option<String>,
    suffix: String,
    add: i32,
    write_inflated: i32,
    nsmooth: i32,
    sphere_smooth: i32,
    sdir: String,
    parms: TopologyParms,
    mgz: i32,
    noint: i32,
}

impl Default for Options {
    fn default() -> Self {
        let s = |v: &str| Some(v.to_owned());
        Options {
            exit_after_diag: false,
            surf_dir: s("surf"),
            brain_name: s("brain"),
            wm_name: s("wm"),
            sphere_name: s("qsphere.nofix"),
            inflated_name: s("inflated.nofix"),
            orig_name: s("orig.nofix"),
            out_name: s("orig"),
            defectbasename: s("defect"),
            suffix: String::new(),
            add: 1,
            write_inflated: 0,
            nsmooth: 5,
            sphere_smooth: 5,
            sdir: String::new(),
            parms: TopologyParms::default(),
            mgz: 1,
            noint: 1,
        }
    }
}

/// A name as `%s` prints it (`(null)` for `NULL`).
fn shown(s: &Option<String>) -> &str {
    s.as_deref().unwrap_or("(null)")
}

/// `print_usage()`: the help (`outputHelpXml`) on standard output.
fn print_usage(g: &mut Globals, r: &mut Run) {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
}

/// An argument of `get_option`: `argv[k]` of the list `rest` (`rest[0]` is `argv[1]`).
enum Arg<'s> {
    Given(&'s str),
    /// `argv[argc]`: `NULL`.
    Null,
    /// Past `argv[argc]`: FreeSurfer reads the process's environment strings.
    PastEnd,
}

fn argv(rest: &[String], k: usize) -> Arg<'_> {
    match rest.get(k - 1) {
        Some(s) => Arg::Given(s),
        None if k - 1 == rest.len() => Arg::Null,
        None => Arg::PastEnd,
    }
}

/// FS-1525: an option given fewer values than it reads. By default `mris_fix_topology: option
/// <opt> needs <what>` on standard error, status 1; `reproduce` goes on as FreeSurfer does (a
/// value past the list's end taken as missing, noted).
fn missing(
    g: &mut Globals,
    r: &mut Run,
    opt: &str,
    what: &str,
    past_end: bool,
) -> Result<(), Fatal> {
    let how = if past_end {
        "reads an argument past the list's end, which FreeSurfer takes from the process's environment strings (taken as missing)"
    } else {
        "given fewer values than it reads: FreeSurfer reads NULL"
    };
    g.notices
        .add(&FS_1525, format!("{NAME}: option '{opt}' {how}"));
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs {what}");
    Err(Fatal::Exit(1))
}

/// A name FreeSurfer keeps (`argv[k]`, `NULL` allowed): `None` for a missing one in `reproduce`.
fn name_arg(
    g: &mut Globals,
    r: &mut Run,
    rest: &[String],
    k: usize,
) -> Result<Option<String>, Fatal> {
    match argv(rest, k) {
        Arg::Given(s) => Ok(Some(s.to_owned())),
        Arg::Null => missing(g, r, &rest[0], "a name", false).map(|()| None),
        Arg::PastEnd => missing(g, r, &rest[0], "a name", true).map(|()| None),
    }
}

/// A value FreeSurfer converts or copies (`atoi`, `atof`, `atol`, `strcpy` of `argv[k]`): a
/// missing one crashes it (`reproduce`: status 139).
fn value_arg<'s>(
    g: &mut Globals,
    r: &mut Run,
    rest: &'s [String],
    k: usize,
    what: &str,
) -> Result<&'s str, Fatal> {
    match argv(rest, k) {
        Arg::Given(s) => Ok(s),
        Arg::Null => {
            missing(g, r, &rest[0], what, false)?;
            Err(Fatal::Exit(SEGFAULT))
        }
        Arg::PastEnd => {
            missing(g, r, &rest[0], what, true)?;
            Err(Fatal::Exit(SEGFAULT))
        }
    }
}

/// FS-1526: `strcpy` of a value of 1,024 bytes or more into one of the program's 1,024-byte
/// buffers (`-sdir`, `-suffix`, `SUBJECTS_DIR`): FreeSurfer's checked copy aborts (`*** buffer
/// overflow detected ***: terminated`, status 134). By default a clear error, status 1.
fn strcpy_checked(g: &mut Globals, r: &mut Run, what: &str, s: &str) -> Result<String, Fatal> {
    if s.len() < STRLEN {
        return Ok(s.to_owned());
    }
    g.notices.add(
        &FS_1526,
        format!(
            "{NAME}: {what} of {} bytes: FreeSurfer's copy into its {STRLEN}-byte buffer aborts",
            s.len()
        ),
    );
    if g.notices.reproduce() {
        let _ = r
            .err
            .write_all(b"*** buffer overflow detected ***: terminated\n");
        return Err(Fatal::Exit(ABORT));
    }
    let _ = writeln!(
        r.err,
        "{NAME}: {what} of {} bytes: names are limited to {} bytes",
        s.len(),
        STRLEN - 1
    );
    Err(Fatal::Exit(1))
}

/// `snprintf(fname, STRLEN, ...)` of a built name: past 1,023 bytes cut, with `<function>:
/// Truncation on line <line>` on standard error (FreeSurfer's behaviour, kept).
fn cut_name(err: &mut dyn Write, s: String, function: &str, line: i32) -> String {
    let mut s = s;
    if s.len() >= STRLEN {
        let _ = writeln!(err, "{function}: Truncation on line {line}");
        let mut cut = STRLEN - 1;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
    }
    s
}

/// The options' `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it
/// takes after its own.
fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = &rest[0][1..];
    let is = |g: &mut Globals, n: &str| stricmp(g, option, n) == 0;
    let int = |g: &mut Globals, r: &mut Run, what: &str| -> Result<i32, Fatal> {
        Ok(atoi(value_arg(g, r, rest, 2, what)?.as_bytes()))
    };
    let real = |g: &mut Globals, r: &mut Run| -> Result<f64, Fatal> {
        Ok(atof(value_arg(g, r, rest, 2, "a number")?.as_bytes()))
    };
    let p = &mut o.parms;
    if is(g, "-help") || is(g, "-usage") {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "name") || is(g, "sphere") {
        o.sphere_name = name_arg(g, r, rest, 2)?;
        let _ = writeln!(
            r.err,
            "reading spherical homeomorphism from '{}'",
            shown(&o.sphere_name)
        );
        return Ok(1);
    }
    if is(g, "inflated") {
        o.inflated_name = name_arg(g, r, rest, 2)?;
        let _ = writeln!(
            r.err,
            "reading inflated coordinates from '{}'",
            shown(&o.inflated_name)
        );
        return Ok(1);
    }
    if is(g, "wm") {
        o.wm_name = name_arg(g, r, rest, 2)?;
        let _ = writeln!(
            r.err,
            "reading wm segmentation from '{}'",
            shown(&o.wm_name)
        );
        return Ok(1);
    }
    if is(g, "verbose") {
        p.verbose = 1;
        let _ = writeln!(r.err, "verbose mode on (default mode)");
        return Ok(0);
    }
    if is(g, "sphere_smooth") {
        o.sphere_smooth = int(g, r, "a count")?;
        let _ = writeln!(
            r.err,
            "smoothing spherical representation for {} iterations",
            o.sphere_smooth
        );
        return Ok(1);
    }
    if is(g, "rusage") {
        return Ok(1);
    }
    if is(g, "int") {
        o.noint = 0;
        return Ok(0);
    }
    if is(g, "verbose_low") {
        p.verbose = 2;
        let _ = writeln!(r.err, "verbose mode on (default+low mode)");
        return Ok(0);
    }
    if is(g, "warnings") {
        p.verbose = 3;
        let _ = writeln!(r.err, "verbose mode on (medium mode): printing warnings");
        return Ok(0);
    }
    if is(g, "errors") {
        p.verbose = 4;
        let _ = writeln!(
            r.err,
            "verbose mode on (high mode): exiting when warnings appear"
        );
        return Ok(0);
    }
    if is(g, "movie") {
        p.movie = 1;
        let _ = writeln!(r.err, "movie mode on");
        return Ok(0);
    }
    if is(g, "intersect") {
        p.check_surface_intersection = int(g, r, "a number")?;
        if p.check_surface_intersection != 0 {
            let _ = writeln!(r.err, "check if the final surface self-intersects");
        }
        return Ok(1);
    }
    if is(g, "mappings") {
        p.optimal_mapping = int(g, r, "a number")?;
        if p.optimal_mapping != 0 {
            let _ = writeln!(r.err, "generate several different mappings");
        }
        return Ok(1);
    }
    if is(g, "correct_defect") {
        p.correct_defect = int(g, r, "a defect number")?;
        let _ = writeln!(r.err, "correct defect {} only", p.correct_defect);
        return Ok(1);
    }
    if is(g, "mri") {
        p.l_mri = real(g, r)?;
        let _ = writeln!(r.err, "setting l_mri = {}", fmt_f(p.l_mri, 2, 2));
        return Ok(1);
    }
    if is(g, "curv") {
        p.l_curv = real(g, r)?;
        let _ = writeln!(r.err, "setting l_curv = {}", fmt_f(p.l_curv, 2, 2));
        return Ok(1);
    }
    if is(g, "qcurv") {
        p.l_qcurv = real(g, r)?;
        let _ = writeln!(r.err, "setting l_qcurv = {}", fmt_f(p.l_qcurv, 2, 2));
        return Ok(1);
    }
    if is(g, "unmri") {
        p.l_unmri = real(g, r)?;
        let _ = writeln!(r.err, "setting l_unmri = {}", fmt_f(p.l_unmri, 2, 2));
        if p.volume_resolution < 1 {
            p.volume_resolution = 2;
        }
        return Ok(1);
    }
    if is(g, "vol") {
        let v = int(g, r, "a resolution")?;
        p.volume_resolution = if v < 1 { 2 } else { v };
        let _ = writeln!(
            r.err,
            "setting the volume resolution to {}",
            p.volume_resolution
        );
        return Ok(1);
    }
    if is(g, "patches") {
        p.max_patches = int(g, r, "a count")?;
        let _ = writeln!(
            r.err,
            "using {} defect patches/generation...",
            p.max_patches
        );
        return Ok(1);
    }
    if is(g, "generations") {
        p.max_unchanged = int(g, r, "a count")?;
        let _ = writeln!(
            r.err,
            "terminating evolution after {} generations without change...",
            p.max_unchanged
        );
        return Ok(1);
    }
    if is(g, "niters") {
        p.niters = int(g, r, "a count")?;
        let _ = writeln!(
            r.err,
            "stopping genetic algorithm after {} iterations",
            p.niters
        );
        return Ok(1);
    }
    if is(g, "optimize") || is(g, "ga") {
        p.search_mode = GENETIC_SEARCH;
        p.keep = 0;
        p.vertex_eliminate = 1;
        p.retessellation_mode = 0;
        p.initial_selection = 1;
        p.smooth = 2;
        p.r#match = 1;
        p.volume_resolution = 2;
        p.l_mri = 1.0;
        p.l_curv = 1.0;
        p.l_qcurv = 1.0;
        p.l_unmri = 10.0;
        o.nsmooth = 0;
        o.add = 0;
        let what = if is(g, "ga") {
            "using genetic algorithm with optimized parameters"
        } else {
            "using optimized parameters"
        };
        let _ = writeln!(r.err, "{what}");
        return Ok(0);
    }
    if is(g, "match") {
        p.r#match = int(g, r, "a number")?;
        let _ = writeln!(
            r.err,
            "{}",
            if p.r#match != 0 {
                "match patch onto surface using local intensities"
            } else {
                "do not match patch onto surface using local intensities"
            }
        );
        return Ok(1);
    }
    if is(g, "smooth") {
        p.smooth = int(g, r, "a mode")?;
        if p.smooth != 0 {
            let _ = writeln!(r.err, "smooth patch with mode {}", p.smooth);
        } else {
            let _ = writeln!(r.err, "do not smooth patch");
        }
        return Ok(1);
    }
    if is(g, "select") {
        p.initial_selection = int(g, r, "a number")?;
        let _ = writeln!(
            r.err,
            "{}",
            if p.initial_selection != 0 {
                "using qsphere to infer potential solutions"
            } else {
                "random initial selection"
            }
        );
        return Ok(1);
    }
    if is(g, "save") {
        let folder = name_arg(g, r, rest, 2)?;
        let num = match argv(rest, 3) {
            Arg::Given(s) => atoi(s.as_bytes()),
            Arg::Null => {
                missing(g, r, &rest[0], "a folder and a defect number", false)?;
                return Err(Fatal::Exit(SEGFAULT));
            }
            // past the list's end: an environment string (`NAME=value`), which `atoi` reads as 0
            // unless it starts with a number (taken as missing: 0)
            Arg::PastEnd => {
                missing(g, r, &rest[0], "a folder and a defect number", true)?;
                0
            }
        };
        p.save_fname = folder;
        p.defect_number = num;
        let name = shown(&p.save_fname).to_owned();
        if p.defect_number >= 0 {
            let _ = writeln!(
                r.err,
                "save results in folder {name} for the patch {}",
                p.defect_number
            );
        } else {
            let _ = writeln!(r.err, "save results in folder {name} for all patches");
        }
        return Ok(2);
    }
    if is(g, "genetic") {
        p.search_mode = GENETIC_SEARCH;
        if p.volume_resolution <= 0 {
            p.volume_resolution = 2;
        }
        let _ = writeln!(r.err, "using genetic algorithm");
        return Ok(0);
    }
    if is(g, "random") {
        p.search_mode = RANDOM_SEARCH;
        p.niters = int(g, r, "a count")?;
        let _ = writeln!(
            r.err,
            "using random search with {} iterations to retessellate",
            p.niters
        );
        return Ok(1);
    }
    if is(g, "variable") {
        p.retessellation_mode = int(g, r, "a number")?;
        let _ = writeln!(
            r.err,
            "{}",
            if p.retessellation_mode != 0 {
                "ordering dependant final number of vertices"
            } else {
                "keeping all vertices in ordered retessellation"
            }
        );
        return Ok(1);
    }
    if is(g, "eliminate") {
        p.vertex_eliminate = int(g, r, "a number")?;
        let _ = writeln!(
            r.err,
            "{}",
            if p.vertex_eliminate != 0 {
                "eliminate the less used vertices during search"
            } else {
                "keep all vertices during search"
            }
        );
        return Ok(1);
    }
    if is(g, "keep") {
        p.keep = int(g, r, "a number")?;
        let _ = writeln!(
            r.err,
            "{}",
            if p.keep != 0 {
                "keep every vertex in the defect before search"
            } else {
                "select defective vertices in each defect before search"
            }
        );
        return Ok(1);
    }
    if is(g, "edge_table") {
        p.edge_table = int(g, r, "a number")?;
        let _ = writeln!(
            r.err,
            "{}",
            if p.edge_table != 0 {
                "use precomputed edge table"
            } else {
                "do not use precomputed edge table"
            }
        );
        return Ok(1);
    }
    if is(g, "diag") {
        let _ = writeln!(r.out, "saving diagnostic information....");
        g.gdiag |= DIAG_SAVE_DIAGS;
        return Ok(0);
    }
    if is(g, "diagonly") {
        let _ = writeln!(r.out, "saving diagnostic information and exiting....");
        g.gdiag |= DIAG_SAVE_DIAGS;
        o.exit_after_diag = true;
        return Ok(0);
    }
    if is(g, "sdir") {
        let v = value_arg(g, r, rest, 2, "a folder")?;
        o.sdir = strcpy_checked(g, r, "-sdir's folder", v)?;
        let _ = writeln!(r.err, "using {} as subjects_dir", o.sdir);
        return Ok(1);
    }
    if is(g, "wi") {
        o.write_inflated = 1;
        let _ = writeln!(
            r.err,
            "writing fixed inflated coordinates to {}",
            shown(&o.inflated_name)
        );
        return Ok(0);
    }
    if is(g, "suffix") {
        let v = value_arg(g, r, rest, 2, "a suffix")?;
        o.suffix = strcpy_checked(g, r, "-suffix's suffix", v)?;
        let _ = writeln!(r.err, "adding suffix '{}' to output names", o.suffix);
        return Ok(1);
    }
    if is(g, "add") {
        let _ = writeln!(r.err, "adding vertices after retessellation");
        o.add = 1;
        return Ok(0);
    }
    if is(g, "noadd") {
        let _ = writeln!(r.err, "not adding vertices after retessellation");
        o.add = 0;
        return Ok(0);
    }
    if is(g, "openmp") || is(g, "threads") {
        let n = int(g, r, "a thread count")?;
        let s = format!("OMP_NUM_THREADS={n}");
        // putenv(str) changes no later behaviour of the program; omp_set_num_threads(n): the
        // run's threads (OpenMP takes 1 for n <= 0)
        g.threads =
            larmorx_freesurfer_core::romp::run_threads(usize::try_from(n.max(1)).unwrap_or(1));
        let _ = writeln!(r.err, "Setting {s}");
        return Ok(1);
    }
    if is(g, "orig") {
        o.orig_name = name_arg(g, r, rest, 2)?;
        let _ = writeln!(
            r.err,
            "reading original coordinates from '{}'",
            shown(&o.orig_name)
        );
        return Ok(1);
    }
    if is(g, "defect") {
        o.defectbasename = name_arg(g, r, rest, 2)?;
        let _ = writeln!(
            r.out,
            "defect basename set to '{}'",
            shown(&o.defectbasename)
        );
        return Ok(1);
    }
    if is(g, "out") {
        o.out_name = name_arg(g, r, rest, 2)?;
        let _ = writeln!(
            r.out,
            "writing corrected surface to '{}'",
            shown(&o.out_name)
        );
        return Ok(1);
    }
    if is(g, "brain") {
        o.brain_name = name_arg(g, r, rest, 2)?;
        let _ = writeln!(r.err, "using '{}' as brain volume", shown(&o.brain_name));
        return Ok(1);
    }
    if is(g, "surf") {
        o.surf_dir = name_arg(g, r, rest, 2)?;
        let _ = writeln!(
            r.err,
            "using '{}' instead of surf subdirectory",
            shown(&o.surf_dir)
        );
        return Ok(1);
    }
    if is(g, "seed") {
        let v = value_arg(g, r, rest, 2, "a seed")?;
        set_random_seed(g, strtol10(v.as_bytes()));
        let _ = writeln!(
            r.err,
            "setting seed for random number genererator to {}",
            atoi(v.as_bytes())
        );
        return Ok(1);
    }
    if is(g, "mgz") {
        let _ = writeln!(r.out, "INFO: assuming .mgz format");
        o.mgz = 1;
        return Ok(0);
    }
    if is(g, "nomgz") {
        let _ = writeln!(r.out, "INFO: assuming no .mgz format");
        o.mgz = 0;
        return Ok(0);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'S') => {
            o.nsmooth = int(g, r, "a count")?;
            let _ = writeln!(
                r.out,
                "smoothing corrected surface for {} iterations",
                o.nsmooth
            );
            Ok(1)
        }
        Some(b'?') | Some(b'H') | Some(b'U') => {
            print_usage(g, r);
            Err(Fatal::Exit(1))
        }
        Some(b'V') => {
            g.gdiag_no = int(g, r, "a vertex number")?;
            Ok(1)
        }
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            print_usage(g, r);
            Err(Fatal::Exit(1))
        }
    }
}

/// `print_parameters()`: the topology parameters on standard error.
fn print_parameters(r: &mut Run, p: &TopologyParms) {
    let e = &mut *r.err;
    let stars = "*************************************************************";
    let _ = write!(e, "\n{stars}\n");
    let _ = writeln!(e, "Topology Correction Parameters");
    match p.search_mode {
        GREEDY_SEARCH => {
            let _ = writeln!(e, "retessellation mode :          greedy search");
        }
        RANDOM_SEARCH => {
            let _ = writeln!(e, "retessellation mode :          random search");
        }
        GENETIC_SEARCH => {
            let _ = writeln!(e, "retessellation mode:           genetic search");
            let _ = writeln!(e, "number of patches/generation : {}", p.max_patches);
            let _ = writeln!(e, "number of generations :        {}", p.max_unchanged);
            if p.niters > 0 {
                let _ = writeln!(e, "stopping after {} iterations", p.niters);
            }
            let f = |x: f64, w: usize| fmt_f(f64::from(x as f32), w, 1);
            let _ = writeln!(
                e,
                "surface mri loglikelihood coefficient :         {}",
                f(p.l_mri, 1)
            );
            let _ = writeln!(
                e,
                "volume mri loglikelihood coefficient :          {}",
                f(p.l_unmri, 1)
            );
            let _ = writeln!(
                e,
                "normal dot loglikelihood coefficient :          {}",
                f(p.l_curv, 2)
            );
            let _ = writeln!(
                e,
                "quadratic curvature loglikelihood coefficient : {}",
                f(p.l_qcurv, 2)
            );
            let _ = writeln!(
                e,
                "volume resolution :                             {}",
                p.volume_resolution
            );
            let _ = writeln!(
                e,
                "eliminate vertices during search :              {}",
                p.vertex_eliminate
            );
            let _ = writeln!(
                e,
                "initial patch selection :                       {}",
                p.initial_selection
            );
        }
        _ => {}
    }
    let _ = writeln!(
        e,
        "select all defect vertices :                    {}",
        p.keep
    );
    let _ = writeln!(
        e,
        "ordering dependant retessellation:              {}",
        p.retessellation_mode
    );
    let _ = writeln!(
        e,
        "use precomputed edge table :                    {}",
        p.edge_table
    );
    let _ = writeln!(
        e,
        "smooth retessellated patch :                    {}",
        p.smooth
    );
    let _ = writeln!(
        e,
        "match retessellated patch :                     {}",
        p.r#match
    );
    let _ = writeln!(
        e,
        "verbose mode :                                  {}",
        p.verbose
    );
    let _ = write!(e, "\n{stars}\n");
}

/// A volume's name, `snprintf(fname, STRLEN, "%s/%s/mri/%s", ...)` cut as FreeSurfer cuts it,
/// then `.mgz` appended with `-mgz` (`strcat`: FS-1527 when the name is 1,020 bytes or more).
fn volume_name(
    g: &mut Globals,
    r: &mut Run,
    sdir: &str,
    sname: &str,
    name: &str,
    mgz: i32,
    line: i32,
) -> Result<String, Fatal> {
    let mut fname = cut_name(r.err, format!("{sdir}/{sname}/mri/{name}"), "main", line);
    if mgz != 0 {
        if fname.len() + 4 >= STRLEN {
            g.notices.add(
                &FS_1527,
                format!(
                    "{NAME}: the volume name {fname} with .mgz added passes FreeSurfer's {STRLEN}-byte buffer: its checked strcat aborts"
                ),
            );
            if g.notices.reproduce() {
                let _ = r
                    .err
                    .write_all(b"*** buffer overflow detected ***: terminated\n");
                return Err(Fatal::Exit(ABORT));
            }
        }
        fname.push_str(".mgz");
    }
    Ok(fname)
}

/// The program's state when `MRIScorrectTopology` is called: the options, the surface (its
/// canonical, original and temporary positions set, the canonical ones current), the volumes.
pub struct Prepared {
    o: Options,
    pub sg: SurfGlobals,
    pub mris: Mris,
    pub mri: Mri,
    pub mri_wm: Mri,
    /// The clock started after the version lines.
    then: Timer,
    sname: String,
    /// The hemisphere as `%s` prints it.
    hemi: String,
}

impl Prepared {
    /// The topology parameters the options set.
    pub fn parms(&self) -> &TopologyParms {
        &self.o.parms
    }

    /// `defectbasename` as `%s` prints it.
    pub fn defectbase(&self) -> &str {
        shown(&self.o.defectbasename)
    }

    /// `-diagonly`.
    pub fn exit_after_diag(&self) -> bool {
        self.o.exit_after_diag
    }
}

/// `mris_fix_topology`'s `main(argc, argv)` with `args` = `argv[1..]`: [`prepare`]; the correction
/// (`MRIScorrectTopology`: [`correct_topology`] to the three defect files, `-diagonly` ending there
/// with status 0; [`retessellate_defects`]; [`finish_correction`]); then with `noint` (the default)
/// the intersections removed (`MRISremoveIntersections`), by default from the positions that are
/// written (FS-1756; `reproduce`: from the inflated ones, so that the file keeps them); `after topology correction, eno=<x>
/// (nv=<n>, nf=<n>, ne=<n>, g=<n>)` on standard error; the original positions; with `-add` (the
/// default without `-ga`) the edges longer than 12, 6, 3 and 1.5 mm divided in turn, each length
/// until none is left (`MRISdivideLongEdges`); the volume geometry of `wm`; with `-wi` the temporary
/// (inflated) positions written first; `writing corrected surface to <sdir>/<subject>/<surf
/// dir>/<hemi>.<out name><suffix>...` (standard error) and the surface written; the orientation
/// changes marked; on standard output `topology fixing took <m> minutes` (`%2.1f`), `FSRUNTIME@
/// mris_fix_topology <hemi> <hours> hours <threads> threads`, `#VMPC# mris_fix_topology VmPeak
/// <kB>`; status 0. The correction runs on the run's threads (`-threads`, else larmorx's
/// `--n-threads`), with one answer for any count.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let Prepared {
        mut o,
        mut sg,
        mut mris,
        mri,
        mri_wm,
        then,
        sname,
        hemi,
    } = prepare(g, r, args)?;
    let env = r.env.clone();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    let corrected = correct_topology(
        g,
        &mut sg,
        &mut io,
        r.dir,
        &mut mris,
        &mri,
        &o.parms,
        Some(shown(&o.defectbasename)),
        o.exit_after_diag,
    )?;
    let Correction::Segmented(mut st) = corrected else {
        return Err(Fatal::Exit(0));
    };
    let n_threads = g.threads.max(1);
    let mut gst = GaStatics::default();
    retessellate_defects(
        g,
        &mut sg,
        &mut io,
        r.dir,
        &mut mris,
        &mri,
        &mut st,
        &mut o.parms,
        &mut gst,
        n_threads,
        None,
    )?;
    let mut mc = finish_correction(
        g, &mut sg, &mut io, r.dir, &mut mris, *st, &o.parms, o.nsmooth, &gst,
    )?;
    drop(mris);
    // FS-1756: by default the crossing faces are taken out of the positions the file gets
    // (`ORIGINAL_VERTICES`), not out of those the surface holds here (the inflated ones)
    if o.noint != 0 && g.notices.reproduce() {
        remove_intersections(g, &mut io, &mut mc, 0)?;
    } else if o.noint != 0 {
        positions::restore_vertex_positions(g, &mut io, &mut mc, ORIGINAL_VERTICES)?;
        let crossing = mris_mark_intersections(g, &mut io, &mut mc, 0)?;
        if crossing > 0 {
            g.notices.add(
                &FS_1756,
                format!(
                    "{NAME}: {crossing} faces of the corrected surface cut others: the removal works on the surface that is written (FreeSurfer's works on other positions and its file keeps them)"
                ),
            );
        }
        remove_intersections(g, &mut io, &mut mc, 0)?;
        positions::save_vertex_positions(g, &mut io, &mut mc, ORIGINAL_VERTICES)?;
    }
    let c = compute_euler_number(&mc);
    let _ = writeln!(
        io.err,
        "after topology correction, eno={} (nv={}, nf={}, ne={}, g={})",
        c.euler,
        c.nvertices,
        c.nfaces,
        c.nedges,
        (2 - c.euler) / 2
    );
    positions::restore_vertex_positions(g, &mut io, &mut mc, ORIGINAL_VERTICES)?;
    if o.add != 0 {
        // `for (max_len = 1.5*8 ; max_len > 1 ; max_len /= 2)`: 12, 6, 3 and 1.5 mm
        let mut max_len = 1.5 * 8.0;
        while max_len > 1.0 {
            while divide_long_edges(g, &mut sg, &mut io, &mut mc, max_len)? > 0 {}
            max_len /= 2.0;
        }
    }
    get_vol_geom(&mri_wm.vg, &mut mc.vg);
    let sdir = o.sdir.clone();
    let surf_dir = shown(&o.surf_dir).to_owned();
    if o.write_inflated != 0 {
        positions::restore_vertex_positions(g, &mut io, &mut mc, TMP_VERTICES)?;
        let fname = cut_name(
            io.err,
            format!(
                "{sdir}/{sname}/{surf_dir}/{hemi}.{}{}",
                shown(&o.inflated_name),
                o.suffix
            ),
            "main",
            298,
        );
        let _ = writeln!(io.err, "writing corrected surface to {fname}...");
        readwrite::write(g, &mut io, r.dir, &mut mc, &fname)?;
    }
    positions::restore_vertex_positions(g, &mut io, &mut mc, ORIGINAL_VERTICES)?;
    let fname = cut_name(
        io.err,
        format!(
            "{sdir}/{sname}/{surf_dir}/{hemi}.{}{}",
            shown(&o.out_name),
            o.suffix
        ),
        "main",
        308,
    );
    let _ = writeln!(io.err, "writing corrected surface to {fname}...");
    readwrite::write(g, &mut io, r.dir, &mut mc, &fname)?;
    mark_orientation_changes(&mut mc, &mut io);
    let msec = then.milliseconds();
    let _ = writeln!(
        io.out,
        "topology fixing took {} minutes",
        fmt_f(f64::from(msec as f32 / (60.0 * 1000.0f32)), 2, 1)
    );
    let _ = writeln!(
        io.out,
        "FSRUNTIME@ {NAME} {hemi} {} hours {} threads",
        format_double("%7.4f", msec as f64 / (1000.0 * 60.0 * 60.0)).unwrap_or_default(),
        g.threads
    );
    let _ = writeln!(io.out, "#VMPC# {NAME} VmPeak  {}", get_vm_peak(g));
    if o.noint != 0 && g.notices.reproduce() {
        let crossing = mris_mark_intersections(g, &mut io, &mut mc, 0)?;
        if crossing > 0 {
            g.notices.add(
                &FS_1756,
                format!(
                    "{NAME}: {crossing} faces of the surface written cut others, though the removal reported none left: it worked on other positions, as FreeSurfer's"
                ),
            );
        }
    }
    Ok(())
}

/// `main` up to the call of `MRIScorrectTopology` (lines 90-270): the options, the inputs read
/// and prepared.
pub fn prepare(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<Prepared, Fatal> {
    let argv0: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let env = r.env.clone();
    let cmdline = get_all_info(g, &env, &argv0, NAME);
    let (nargs, argv) = handle_version_option(g, &env, r.out, &argv0, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let mut o = Options::default();
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let mut at = 1usize;
    while at < argv.len() && argv[at].starts_with('-') {
        let nargs = get_option(g, r, &mut o, &argv[at..])?;
        at += nargs + 1;
    }
    let rest = &argv[at.min(argv.len())..];
    if rest.is_empty() {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    print_parameters(r, &o.parms);
    let _ = writeln!(r.out, "{}", get_version());
    let _ = writeln!(r.out, "  {}", get_version());
    let _ = r.out.flush();
    let then = Timer::new();
    let sname = rest[0].clone();
    let hemi: Option<String> = match rest.get(1) {
        Some(h) => Some(h.clone()),
        None => {
            missing(g, r, "<hemi>", "a hemisphere after the subject", false)?;
            None
        }
    };
    let hemi_s = shown(&hemi).to_owned();
    if o.sdir.is_empty() {
        let Some(cp) = env.get("SUBJECTS_DIR") else {
            log::error_exit(
                g,
                r.err,
                ERROR_BADPARM,
                &format!("{NAME}: SUBJECTS_DIR not defined in environment.\n"),
            )?;
            unreachable!("ErrorExit ends the program");
        };
        let cp = cp.to_string_lossy().into_owned();
        o.sdir = strcpy_checked(g, r, "SUBJECTS_DIR", &cp)?;
    }
    let sdir = o.sdir.clone();
    let surf_dir = shown(&o.surf_dir).to_owned();
    let fname = cut_name(
        r.err,
        format!(
            "{sdir}/{sname}/{surf_dir}/{hemi_s}.{}",
            shown(&o.sphere_name)
        ),
        "main",
        192,
    );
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
    let c = compute_euler_number(&mris);
    let _ = writeln!(
        io.err,
        "before topology correction, eno={} (nv={}, nf={}, ne={}, g={})",
        c.euler,
        c.nvertices,
        c.nfaces,
        c.nedges,
        (2 - c.euler) / 2
    );
    project::project_onto_sphere(g, &mut io, &mut mris, 100.0);
    if o.sphere_smooth < 0 {
        g.notices.add(
            &FS_1523,
            format!(
                "{NAME}: -sphere_smooth {}: FreeSurfer smooths for about four billion rounds",
                o.sphere_smooth
            ),
        );
        let _ = writeln!(
            io.err,
            "{NAME}: -sphere_smooth {}: a negative count of smoothing rounds never ends",
            o.sphere_smooth
        );
        return Err(Fatal::Exit(1));
    }
    smooth_on_sphere(&mut mris, i64::from(o.sphere_smooth));
    positions::save_vertex_positions(g, &mut io, &mut mris, CANONICAL_VERTICES)?;

    let r2 = &mut Run {
        out: &mut *io.out,
        err: &mut *io.err,
        env: &env,
        dir: r.dir,
    };
    let brain = shown(&o.brain_name).to_owned();
    let fname = volume_name(g, r2, &sdir, &sname, &brain, o.mgz, 214)?;
    let _ = writeln!(r2.out, "reading brain volume from {brain}...");
    let Some(mut mri) = mri_read_volume(g, r2.out, r2.err, &env, r.dir, &fname)? else {
        log::error_exit(
            g,
            r2.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read brain volume from {fname}"),
        )?;
        unreachable!("ErrorExit ends the program");
    };
    let (_, _fmin, fmax) = mri_val_range(g, r2.err, &mri)?;
    if fmax > 255.0 {
        let _ = writeln!(
            r2.out,
            "scaling intensities down by {}",
            fmt_f(255.0 / f64::from(fmax), 2, 3)
        );
        mri_scalar_mul(g, r2.out, r2.err, Pair::Same(&mut mri), 255.0f32 / fmax)?;
    }
    let wm = shown(&o.wm_name).to_owned();
    let fname = volume_name(g, r2, &sdir, &sname, &wm, o.mgz, 237)?;
    let _ = writeln!(r2.out, "reading wm segmentation from {wm}...");
    let Some(mri_wm) = mri_read_volume(g, r2.out, r2.err, &env, r.dir, &fname)? else {
        log::error_exit(
            g,
            r2.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read wm volume from {fname}"),
        )?;
        unreachable!("ErrorExit ends the program");
    };
    let mut io = Io {
        out: &mut *r2.out,
        err: &mut *r2.err,
        env: &env,
    };
    let _ = writeln!(
        io.out,
        "Reading original properties of {}",
        shown(&o.orig_name)
    );
    if vpos::read_original_properties(
        g,
        &mut sg,
        &mut io,
        r.dir,
        &mut mris,
        o.orig_name.as_deref(),
    )? != NO_ERROR
    {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!(
                "{NAME}: could not read original surface {}",
                shown(&o.orig_name)
            ),
        )?;
    }
    let _ = writeln!(
        io.out,
        "Reading vertex positions of {}",
        shown(&o.inflated_name)
    );
    let Some(inflated) = o.inflated_name.clone() else {
        // MRISreadVertexPositions(mris, NULL): FreeSurfer's name search crashes (reproduce)
        return Err(Fatal::Exit(SEGFAULT));
    };
    if vpos::read_vertex_positions(g, &mut sg, &mut io, r.dir, &mut mris, &inflated)? != NO_ERROR {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read inflated surface {inflated}"),
        )?;
    }
    positions::save_vertex_positions(g, &mut io, &mut mris, TMP_VERTICES)?;
    positions::restore_vertex_positions(g, &mut io, &mut mris, CANONICAL_VERTICES)?;
    mp::compute_metric_properties(g, &mut sg, &mut io, &mut mris)?;
    let _ = writeln!(
        io.err,
        "using quasi-homeomorphic spherical map to tessellate cortical surface..."
    );
    Ok(Prepared {
        o,
        sg,
        mris,
        mri,
        mri_wm,
        then,
        sname,
        hemi: hemi_s,
    })
}
