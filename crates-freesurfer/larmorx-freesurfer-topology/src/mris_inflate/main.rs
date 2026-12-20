// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_inflate`'s program (`mris_inflate/mris_inflate.cpp` 1-716): the entry point [`run`]
//! (registered as `mris_inflate` in the crate's `PROGRAMS`), [`main`] and the options
//! ([`get_option`]).
//!
//! `mris_inflate [options] <input surface> <output surface>`. The command line kept for the
//! surface, then the version options; the options while the next argument starts with `-`,
//! compared without case: `--help`, `--usage` (the help, status 1), `--version` (the version on
//! standard error, status 1), `name`, `rusage`, `explode`, `sulc`, `angle`, `sphere`, `area`,
//! `dist`, `curv`, `lh`, `rh`, `threads`, `save-sulc`, `mm`, `scale_brain` or `scale`,
//! `no-save-sulc`, `spring`, `nspring`, `tspring`, `spring_norm`, `tol`, `hvariable`, `lm`, `dt`,
//! `avgs`, `nbrs`, `error_ratio`, `dt_inc`, `dt_dec`, `seed`; then by the first letter: `T`, `S`,
//! `M`, `F`, `B`, `V`, `E`, `W`, `A`, `N`; anything else (`H`, `?`, `U` too) the help, status 1.
//! Fewer than two arguments left: the help, status 1.
//!
//! The surface read (`MRISread`; none: `<prog>: could not read surface file <name>`,
//! `ERROR_NOFILE`); below 0.8 mm voxels the iterations scaled up; the Talairach transform with
//! `-T`; `avg radius = ..., total surface area = ...`; the neighbourhood (`nbrs`, 2) with its
//! distances, the positions and normals kept as the white surface's, the metric properties
//! stored, the positions averaged `navgs` times (0), the brain's area rescaled; the inflation
//! (fs.deform's [`inflate_brain`]; with `-explode` the surface first becomes a patch whose mean
//! curvature, averaged 10 times, is kept in `d`), or with a sphere weight and no `-explode` the
//! inflation to a sphere (fs.deform's [`inflate_to_sphere`]); `writing inflated surface to <out>`,
//! the surface centred and
//! (unless `-scale 0`) rescaled, written; the sulcal depth made zero-mean (unless `-mm`) and,
//! unless `-no-save-sulc`, written as `<folder of out>/<lh|rh>.<sulc>`; the resource usage on
//! standard output (and into the `-rusage` file), `inflation took <minutes> minutes`, status 0.
//!
//! Every path is ported (relay 71 of track D: `-sphere`, `-explode`, `-lm`, `-curv`).
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mris-inflate.md`):
//! FS-1305 (an option's value missing: a crash), FS-134 (an output name of 1,024 bytes or more:
//! its folder copied past a 1,024-byte buffer), FS-1303 (the distance error's list of zero
//! distances), FS-1306 (the curvature's SSE dropped), FS-1307 (`-explode` stops at its first
//! step), FS-1308 (the tear removes every other link), FS-1309 (`qcurv.dat` not checked),
//! FS-1310 (`-name` of 1,024 bytes or more aborts).

use std::io::Write;

use larmorx_core::defects::{FS_134, FS_1305, FS_1310};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::{atof, atoi, fmt_f, strtol10};
use larmorx_freesurfer_core::diag::{DIAG_WRITE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{
    file_name_only, file_name_path, nint, print_rusage, stricmp, write_rusage,
};
use larmorx_freesurfer_core::version::{get_all_info, get_version, handle_version_option};
use larmorx_freesurfer_deform::inflate::{inflate_brain, inflate_to_sphere};
use larmorx_freesurfer_deform::parms::{
    EPSILON, INTEGRATE_LINE_MINIMIZE, INTEGRATE_MOMENTUM, IPFLAG_HVARIABLE, IntegrationParms,
    NO_PROJECTION,
};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::WHITE_VERTICES;
use larmorx_freesurfer_surf::{
    curvfile, metric, mp, mp_slow, mrisurf, nbhd, positions, props5, props6, props10, props11,
    readwrite, valcopy,
};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_inflate";

/// `mris_inflate.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_inflate.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// glibc's buffer of a standard output that is a pipe or a file: what a crash loses.
const STDOUT_BUFFER: usize = 4096;
/// The exit status of an abort (`SIGABRT`: the official build's checked copies).
const ABORT: i32 = 134;

/// Standard output as FreeSurfer's `stdout` buffers it: the bytes written, and how many of them an
/// `fflush(stdout)` (the port's `flush()`) has written out (relay 71 of track D).
#[derive(Default)]
struct Stdout {
    buf: Vec<u8>,
    flushed: usize,
}

impl Write for Stdout {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.flushed = self.buf.len();
        Ok(())
    }
}

impl Stdout {
    /// What a crash or an abort leaves written: what the last flush wrote out, then the full
    /// 4,096-byte buffers written since.
    fn kept(&self) -> usize {
        self.flushed + (self.buf.len() - self.flushed) / STDOUT_BUFFER * STDOUT_BUFFER
    }
}
/// `STRLEN`.
const STRLEN: usize = 1024;
/// `DEFAULT_ITERATIONS`.
const DEFAULT_ITERATIONS: i32 = 10;
/// `DEFAULT_DIST`.
const DEFAULT_DIST: f32 = 0.1;
/// `BASE_DT_SCALE`.
const BASE_DT_SCALE: f32 = 1.0;
/// `LEFT_HEMISPHERE`, `RIGHT_HEMISPHERE` (`include/mrisurf.h`).
const LEFT_HEMISPHERE: i32 = 0;
const RIGHT_HEMISPHERE: i32 = 1;

/// The settings the options give (the file-scope variables of `mris_inflate.cpp`, `parms` among
/// them).
#[derive(Debug)]
pub struct Options {
    pub parms: IntegrationParms,
    pub talairach_flag: bool,
    pub nbrs: i32,
    pub navgs: i32,
    pub base_dt_scale: f32,
    pub save_sulc: bool,
    pub compute_sulc_mm: bool,
    pub scale_brain: i32,
    pub sulc_name: String,
    pub hemi: i32,
    pub rusage_file: Option<String>,
}

impl Default for Options {
    /// `main`'s settings before the options: `parms` as `main` fills it.
    fn default() -> Options {
        let dt = 0.9;
        let parms = IntegrationParms {
            projection: NO_PROJECTION,
            desired_rms_height: 0.015,
            tol: 1e-4,
            epsilon: EPSILON,
            dt,
            base_dt: f64::from(BASE_DT_SCALE) * dt,
            n_averages: 16,
            l_angle: 0.0,
            l_dist: DEFAULT_DIST,
            l_area: 0.0,
            l_spring: 0.0,
            l_spring_norm: 1.0,
            l_curv: 0.0,
            niterations: DEFAULT_ITERATIONS,
            write_iterations: 0,
            integration_type: INTEGRATE_MOMENTUM,
            momentum: 0.9,
            dt_increase: 1.0,
            dt_decrease: 1.0,
            error_ratio: 50.0,
            scale: 0.0,
            ..IntegrationParms::default()
        };
        Options {
            parms,
            talairach_flag: false,
            nbrs: 2,
            navgs: 0,
            base_dt_scale: BASE_DT_SCALE,
            save_sulc: true,
            compute_sulc_mm: false,
            scale_brain: 1,
            sulc_name: "sulc".to_owned(),
            hemi: -1,
            rusage_file: None,
        }
    }
}

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b larmorx_freesurfer_core::run::Environment,
    pub dir: Option<&'b std::path::Path>,
    /// A crash of the program's own (`reproduce`: a missing value) that loses the standard output
    /// not yet written out.
    pub lost: bool,
}

/// `mris_inflate`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is written when the run ends; the program's own crashes and the official
/// build's aborts (`reproduce`: status 134) lose what FreeSurfer had not written out (all but what
/// its `fflush(stdout)` calls wrote and the full 4,096-byte buffers since).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let mut cout = Stdout::default();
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
        (status, r.lost || i32::from(status) == ABORT)
    };
    let keep = if lost && g.notices.reproduce() {
        cout.kept()
    } else {
        cout.buf.len()
    };
    let _ = out.write_all(&cout.buf[..keep]);
    let _ = out.flush();
    g.notices.print(err);
    status
}

/// `print_help()`: the help (`outputHelpXml`) on standard output, then status 1.
fn print_help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// An option's value that is missing: FreeSurfer reads the `NULL` after the last argument and
/// crashes (FS-1305); by default the option's name and the help, status 1.
fn missing_value(g: &mut Globals, r: &mut Run, opt: &str) -> Fatal {
    g.notices.add(
        &FS_1305,
        format!("{NAME}: option '{opt}' without its value: FreeSurfer reads past its arguments and crashes"),
    );
    if g.notices.reproduce() {
        r.lost = true;
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs a value");
    print_help(g, r)
}

/// `sscanf(s, "%f", &x)`: the value when one converts.
fn scan_f(g: &mut Globals, s: &str) -> Option<f32> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.f(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1 {
        v
    } else {
        None
    }
}

/// `sscanf(s, "%d", &x)`: the value when one converts.
fn scan_d(g: &mut Globals, s: &str) -> Option<i32> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.d(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1 {
        v
    } else {
        None
    }
}

/// `%2.<p>f` of a value.
fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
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
    let value = |g: &mut Globals, r: &mut Run| -> Result<String, Fatal> {
        rest.get(1)
            .cloned()
            .ok_or_else(|| missing_value(g, r, &rest[0]))
    };
    let p = &mut o.parms;
    if is(g, "-help") || is(g, "-usage") {
        return Err(print_help(g, r));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "name") {
        let v = value(g, r)?;
        // `strcpy(parms.base_name, argv[2])` into its 1,024 bytes, which the official build checks
        // (FS-1310)
        if v.len() >= STRLEN {
            g.notices.add(
                &FS_1310,
                format!(
                    "{NAME}: -name of {} bytes, 1,024 or more, is taken whole (FreeSurfer aborts)",
                    v.len()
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
        p.base_name = v;
        let _ = writeln!(r.err, "base name = {}", p.base_name);
        return Ok(1);
    }
    if is(g, "rusage") {
        // `rusage_file = argv[2]`: the NULL after the last argument is kept (no crash)
        o.rusage_file = rest.get(1).cloned();
        return Ok(1);
    }
    if is(g, "explode") {
        let v = value(g, r)?;
        p.explode_flag = 1;
        p.stressthresh = atof(v.as_bytes());
        let _ = writeln!(
            r.out,
            "exploding with stress threshold {}",
            f(p.stressthresh, 3)
        );
        return Ok(1);
    }
    if is(g, "sulc") {
        o.sulc_name = value(g, r)?;
        let _ = writeln!(r.err, "sulc name = {}", o.sulc_name);
        return Ok(1);
    }
    if is(g, "angle") {
        let v = value(g, r)?;
        if let Some(x) = scan_f(g, &v) {
            p.l_angle = x;
        }
        let _ = writeln!(r.err, "l_angle = {}", f(f64::from(p.l_angle), 3));
        return Ok(1);
    }
    if is(g, "sphere") {
        p.l_sphere = atof(value(g, r)?.as_bytes()) as f32;
        p.a = 128.0;
        let _ = writeln!(r.err, "l_sphere = {}", f(f64::from(p.l_sphere), 3));
        return Ok(1);
    }
    if is(g, "area") {
        let v = value(g, r)?;
        if let Some(x) = scan_f(g, &v) {
            p.l_area = x;
        }
        let _ = writeln!(r.err, "l_area = {}", f(f64::from(p.l_area), 3));
        return Ok(1);
    }
    if is(g, "dist") {
        let v = value(g, r)?;
        if let Some(x) = scan_f(g, &v) {
            p.l_dist = x;
        }
        let _ = writeln!(r.err, "l_dist = {}", f(f64::from(p.l_dist), 3));
        return Ok(1);
    }
    if is(g, "curv") {
        p.l_curv = atof(value(g, r)?.as_bytes()) as f32;
        let _ = writeln!(r.err, "l_curv = {}", f(f64::from(p.l_curv), 3));
        return Ok(1);
    }
    if is(g, "lh") {
        o.hemi = LEFT_HEMISPHERE;
        return Ok(0);
    }
    if is(g, "rh") {
        o.hemi = RIGHT_HEMISPHERE;
        return Ok(0);
    }
    if is(g, "threads") {
        // `omp_set_num_threads(n)`: the threads of the run (an unread number leaves FreeSurfer's
        // variable unset; the run's count is kept then)
        let v = value(g, r)?;
        if let Some(n) = scan_d(g, &v) {
            g.threads =
                larmorx_freesurfer_core::romp::run_threads(usize::try_from(n.max(1)).unwrap_or(1));
        }
        return Ok(1);
    }
    if is(g, "save-sulc") {
        o.save_sulc = true;
        return Ok(0);
    }
    if is(g, "mm") {
        let _ = writeln!(
            r.out,
            "computing sulc as mm between inflated and white surfaces projected onto white normal"
        );
        o.compute_sulc_mm = true;
        return Ok(0);
    }
    if is(g, "scale_brain") || is(g, "scale") {
        o.scale_brain = atoi(value(g, r)?.as_bytes());
        let not = if o.scale_brain != 0 { "" } else { "not " };
        let _ = writeln!(r.out, "{not}scaling brain after inflation");
        return Ok(1);
    }
    if is(g, "no-save-sulc") {
        o.save_sulc = false;
        return Ok(0);
    }
    let weight = |g: &mut Globals, r: &mut Run| -> Result<f32, Fatal> {
        Ok(atof(value(g, r)?.as_bytes()) as f32)
    };
    if is(g, "spring") {
        p.l_spring = weight(g, r)?;
        let _ = writeln!(r.err, "l_spring = {}", f(f64::from(p.l_spring), 3));
        return Ok(1);
    }
    if is(g, "nspring") {
        p.l_nspring = weight(g, r)?;
        let _ = writeln!(r.err, "l_nspring = {}", f(f64::from(p.l_nspring), 3));
        return Ok(1);
    }
    if is(g, "tspring") {
        p.l_tspring = weight(g, r)?;
        let _ = writeln!(r.err, "l_tspring = {}", f(f64::from(p.l_tspring), 3));
        return Ok(1);
    }
    if is(g, "spring_norm") {
        p.l_spring_norm = weight(g, r)?;
        let _ = writeln!(
            r.err,
            "l_spring_norm = {}",
            f(f64::from(p.l_spring_norm), 3)
        );
        return Ok(1);
    }
    if is(g, "tol") {
        p.tol = atof(value(g, r)?.as_bytes());
        let tol = larmorx_freesurfer_core::cstd::format_double("%2.2e", p.tol).unwrap_or_default();
        let _ = writeln!(r.err, "tol = {tol}");
        return Ok(1);
    }
    if is(g, "hvariable") {
        p.flags |= IPFLAG_HVARIABLE;
        let _ = writeln!(r.err, "variable Hdesired to drive integration");
        return Ok(0);
    }
    if is(g, "lm") {
        p.integration_type = INTEGRATE_LINE_MINIMIZE;
        let _ = writeln!(r.err, "integrating with line minimization");
        return Ok(0);
    }
    if is(g, "dt") {
        p.integration_type = INTEGRATE_MOMENTUM;
        p.dt = atof(value(g, r)?.as_bytes());
        p.base_dt = f64::from(o.base_dt_scale) * p.dt;
        let _ = writeln!(r.err, "momentum with dt = {}", f(p.dt, 2));
        return Ok(1);
    }
    if is(g, "avgs") {
        o.navgs = atoi(value(g, r)?.as_bytes());
        let _ = writeln!(
            r.err,
            "smoothing surface for {} iterations before inflating",
            o.navgs
        );
        return Ok(1);
    }
    if is(g, "nbrs") {
        o.nbrs = atoi(value(g, r)?.as_bytes());
        let _ = writeln!(r.err, "setting neighborhood size to {}", o.nbrs);
        return Ok(1);
    }
    if is(g, "error_ratio") {
        p.error_ratio = atof(value(g, r)?.as_bytes());
        let _ = writeln!(r.err, "error_ratio={}", f(p.error_ratio, 3));
        return Ok(1);
    }
    if is(g, "dt_inc") {
        p.dt_increase = atof(value(g, r)?.as_bytes());
        let _ = writeln!(r.err, "dt_increase={}", f(p.dt_increase, 3));
        return Ok(1);
    }
    if is(g, "dt_dec") {
        p.dt_decrease = atof(value(g, r)?.as_bytes());
        let _ = writeln!(r.err, "dt_decrease={}", f(p.dt_decrease, 3));
        return Ok(1);
    }
    if is(g, "seed") {
        let v = value(g, r)?;
        larmorx_freesurfer_core::random::set_random_seed(g, strtol10(v.as_bytes()));
        let _ = writeln!(
            r.err,
            "setting seed for random number generator to {}",
            atoi(v.as_bytes())
        );
        return Ok(1);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'T') => {
            o.talairach_flag = true;
            let _ = writeln!(
                r.err,
                "applying talairach transform to brain before inflation"
            );
            Ok(0)
        }
        Some(b'S') => {
            p.l_spring = weight(g, r)?;
            let _ = writeln!(r.err, "l_spring = {}", f(f64::from(p.l_spring), 3));
            Ok(1)
        }
        Some(b'M') => {
            p.integration_type = INTEGRATE_MOMENTUM;
            p.momentum = atof(value(g, r)?.as_bytes());
            let _ = writeln!(r.err, "momentum = {}", f(p.momentum, 2));
            Ok(1)
        }
        Some(b'F') => {
            p.desired_rms_height = atof(value(g, r)?.as_bytes());
            let _ = writeln!(r.err, "desired rms height = {}", f(p.desired_rms_height, 9));
            Ok(1)
        }
        Some(b'B') => {
            o.base_dt_scale = atof(value(g, r)?.as_bytes()) as f32;
            p.base_dt = f64::from(o.base_dt_scale) * p.dt;
            Ok(1)
        }
        Some(b'V') => {
            g.gdiag_no = atoi(value(g, r)?.as_bytes());
            Ok(1)
        }
        Some(b'E') => {
            p.epsilon = atof(value(g, r)?.as_bytes());
            let eps = fmt_f(p.epsilon, 2, 4);
            let _ = writeln!(r.err, "using epsilon={eps}");
            Ok(1)
        }
        Some(b'W') => {
            let v = value(g, r)?;
            if let Some(n) = scan_d(g, &v) {
                p.write_iterations = n;
            }
            let _ = writeln!(r.err, "write iterations = {}", p.write_iterations);
            g.gdiag |= DIAG_WRITE;
            Ok(1)
        }
        Some(b'A') => {
            let v = value(g, r)?;
            if let Some(n) = scan_d(g, &v) {
                p.n_averages = n;
            }
            let _ = writeln!(r.err, "n_averages = {}", p.n_averages);
            Ok(1)
        }
        Some(b'N') => {
            let v = value(g, r)?;
            if let Some(n) = scan_d(g, &v) {
                p.niterations = n;
            }
            let _ = writeln!(r.err, "niterations = {}", p.niterations);
            Ok(1)
        }
        _ => Err(print_help(g, r)),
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

/// `mris_inflate`'s `main`.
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
    let rest = &argv[at.min(argv.len())..];
    if rest.len() < 2 {
        return Err(print_help(g, r));
    }
    let (in_fname, out_fname) = (rest[0].clone(), rest[1].clone());
    if o.parms.base_name.is_empty() {
        let fname = file_name_only(&out_fname);
        o.parms.base_name = match fname.find('.') {
            Some(i) => fname[i + 1..].to_owned(),
            None => "inflated".to_owned(),
        };
    }
    if !o.save_sulc {
        let _ = writeln!(r.out, "Not saving sulc");
    }
    let _ = writeln!(r.out, "Reading {in_fname}");
    let _ = r.out.flush();
    let mut sg = SurfGlobals::default();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    let Some(mut mris) = readwrite::read(g, &mut sg, &mut io, r.dir, &in_fname, true)? else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read surface file {in_fname}"),
        )?;
        unreachable!("ErrorExit ends the program")
    };
    if o.hemi != -1 {
        mris.hemisphere = o.hemi;
    }
    let xsize = mris.vg.xsize;
    if xsize < 0.8 && xsize > 0.0 {
        let q = larmorx_freesurfer_core::sse::div(o.parms.niterations as f32, xsize);
        o.parms.niterations = nint(g, f64::from(q));
        let _ = writeln!(
            io.out,
            "resetting # of iterations to {} for highres volume",
            o.parms.niterations
        );
    }
    mrisurf::add_command_line(g, io.err, &mut mris, cmdline.as_bytes());
    if o.talairach_flag {
        props11::talairach_transform_in_place(g, &mut io, &mut mris)?;
    }
    let radius = metric::average_radius(&mris) as f32;
    let _ = writeln!(
        io.err,
        "avg radius = {} mm, total surface area = {} mm^2",
        f(f64::from(radius), 1),
        f(f64::from(mris.total_area), 0)
    );
    nbhd::set_neighborhood_size_and_dist(g, &mut sg, &mut io, &mut mris, o.nbrs)?;
    positions::save_vertex_positions(g, &mut io, &mut mris, WHITE_VERTICES)?;
    mp_slow::compute_normals(g, &sg, &mut io, &mut mris);
    positions::save_normals(g, &mut io, &mut mris, WHITE_VERTICES)?;
    metric::store_metric_properties(&mut mris);
    metric::average_vertex_positions(g, &mut io, &mut mris, o.navgs)?;
    mp::scale_brain_area(g, &mut sg, &mut io, &mut mris)?;
    if fzero(f64::from(o.parms.l_sphere)) || o.parms.explode_flag > 0 {
        if o.parms.explode_flag != 0 {
            // the exploding form: a patch, its mean curvature averaged 10 times kept in `d` (the
            // patch snapshots write it)
            mris.patch = 1;
            mp::compute_metric_properties(g, &mut sg, &mut io, &mut mris)?;
            props6::compute_second_fundamental_form(g, &mut sg, &mut io, r.dir, &mut mris)?;
            props5::use_mean_curvature(&mut mris);
            props10::mris_average_curvatures(&mut mris, 10);
            valcopy::curv_to_d(&mut mris);
        }
        inflate_brain(g, &mut sg, &mut io, r.dir, &mut mris, &mut o.parms)?;
    } else {
        inflate_to_sphere(g, &mut sg, &mut io, r.dir, &mut mris, &mut o.parms)?;
    }
    let _ = writeln!(io.err, "writing inflated surface to {out_fname}");
    coords::center(&mut mris);
    if o.scale_brain != 0 {
        mp::scale_brain_area(g, &mut sg, &mut io, &mut mris)?;
    }
    readwrite::write(g, &mut io, r.dir, &mut mris, &out_fname)?;
    // `FileNamePath(out_fname, path)` into `char path[STRLEN]` (FS-134)
    if out_fname.len() >= STRLEN {
        g.notices.add(
            &FS_134,
            format!("FileNamePath: a name of {} bytes, 1,024 or more, is read whole (FreeSurfer writes past its buffer)", out_fname.len()),
        );
    }
    let path = file_name_path(&out_fname);
    if !o.compute_sulc_mm {
        metric::zero_mean_curvature(g, &mut io, &mut mris);
    }
    if o.save_sulc {
        let mut fname = format!("{path}/{}.{}", hemi(&mris), o.sulc_name);
        if fname.len() >= STRLEN {
            let _ = writeln!(io.err, "main: Truncation on line 245");
            let mut cut = STRLEN - 1;
            while !fname.is_char_boundary(cut) {
                cut -= 1;
            }
            fname.truncate(cut);
        }
        let _ = writeln!(io.err, "writing sulcal depths to {fname}");
        curvfile::write_curvature(g, &mut io, r.dir, &mut mris, &fname, None)?;
    } else {
        let _ = writeln!(io.out, "Not saving sulc");
    }
    print_rusage("mris_inflate ", io.out);
    if let Some(file) = &o.rusage_file {
        write_rusage(r.dir, "", file);
    }
    let msec = then.milliseconds();
    let minutes = larmorx_freesurfer_core::sse::div(msec as f32, 60.0 * 1000.0);
    let _ = writeln!(
        io.err,
        "inflation took {} minutes",
        f(f64::from(minutes), 1)
    );
    Ok(())
}
