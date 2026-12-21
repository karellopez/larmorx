// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_sphere`'s program (`mris_sphere/mris_sphere.cpp` 1-879): the entry point [`run`]
//! (registered as `mris_sphere` in the crate's `PROGRAMS`), [`main`] and the options
//! ([`get_option`]).
//!
//! `mris_sphere [options] <input surface> <output surface>`. The command line kept for the
//! surface, then the version options; the options while the next argument starts with `-`,
//! compared without case: `--help`, `--usage` (the help, status 1), `--version` (the version on
//! standard error, status 1), `dist`, `lm`, `avgs`, `rotate`, `openmp` or `threads`, `rusage`,
//! `talairach`, `remove_negative`, `notal`, `dt`, `curv`, `area`, `iarea`, `itol`, `in`, `idt`,
//! `iavgs`, `inlarea`, `ispring`, `adaptive`, `nbrs`, `spring`, `tspring`, `itspring`, `convex`,
//! `expand`, `spring_norm`, `sphere`, `name`, `angle`, `tol`, `error_ratio`, `dt_inc`, `NLAREA`,
//! `PAREA`, `RADIUS`, `RA`, `debug`, `NLDIST`, `vnum` or `distances`, `dt_dec`, `seed`,
//! `left-right-reverse`, `remove-vol-geom`, `no-vol-geom`; then by the first letter: `T`, `O`,
//! `P`, `Q`, `L`, `B`, `S`, `V`, `D`, `R`, `M`, `W`, `I`, `A`, `N`; `?`, `H`, `U` the help, status 1;
//! anything else `unknown option <arg>`, status 1. Not exactly two arguments left: the help,
//! status 1.
//!
//! `version: <version>` and `available threads: <n>` on standard output; the surface read
//! (`MRISread`; none: `<prog>: could not read surface file <name>`, `ERROR_NOFILE`); the vertices
//! disturbed (`-D`); unless `-q`, the original surface (`smoothwm`, or `-O`'s) read as the
//! original positions (a failure: status 1); `-avgs` smooths them; `-rotate`, `-talairach` (each
//! writes the surface as `rot` or `tal`), `-left-right-reverse`; a surface larger than 75 mm is
//! scaled down to it; `-RA` takes the radius whose sphere has the surface's area. With `-I` or
//! `-q` (and not `-L`) the surface centred and inflated to a sphere (fs.deform's
//! [`inflate_to_sphere`], twice with `-expand`), scaled to the target radius, its neighbourhood
//! reset to `nbrs`. Then projected onto a sphere of the target radius (100 mm), its neighbourhood
//! set to `nbrs` (2; 1 with `-q`), an everted surface (more than 80 % of its faces negative)
//! everted back; with `-q` (and not `-L`) the tessellation's statistics on standard error and the
//! quick spherical unfolding (fs.deform's [`quick_sphere`]), without it the unfolding (fs.deform's
//! [`unfold`]); unless `-q` or `-remove_negative 0`, the negative faces smoothed away (fs.deform's
//! [`remove_overlap_with_smoothing`], at most 1,000 steps). Unless `-L`, `writing spherical brain
//! to <out>` and the surface written (without its volume geometry with `-remove-vol-geom`); the
//! hours it took, `FSRUNTIME@ mris_sphere <hours> hours <threads> threads`, `#VMPC# mris_sphere
//! VmPeak  <kB>` and `mris_sphere done`, status 0.
//!
//! `-T <lta> <volume>` (relay 73): `xform...` on standard error, the transform and the volume read
//! (either missing: `<name>: could not load ...`, FS-1537), the surface moved through them (fs.gca's
//! `MRIStransform`) and written as `xfm`. `-expand <l>` (relay 73): before the inflation the
//! expansion by half the target radius (fs.deform's [`expand_surface`], FS-1536), then the
//! inflation with the expansion weight and a second one without it (10 % more steps).
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mris-sphere.md`):
//! FS-1531 (an option's value missing: a crash), FS-1532 (`-vnum`'s sizes beyond an `int`),
//! FS-1533 (`-name` of 1,024 bytes or more aborts), FS-1534 (`-adaptive`'s error with the distances
//! freed: a crash), FS-1536 (`-expand`'s step count and spring weight not numbers: a crash or an
//! endless round), FS-1537 (`-T`'s failure message), FS-1538 (`-vnum` of 200 rings or more, in
//! fs.deform), FS-1539 and FS-1540 (an output name of 1,024 bytes or more without `-name`).

use std::io::Write;

use larmorx_core::defects::{FS_1531, FS_1532, FS_1533, FS_1537, FS_1539, FS_1540};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::{
    atof, atoi, double_to_int_x86, fmt_f, format_double, strtol10,
};
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::{div, div64, mul64, sqrt64};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{file_name_only, get_vm_peak, nint, stricmp};
use larmorx_freesurfer_core::version::{get_all_info, get_version, handle_version_option};
use larmorx_freesurfer_deform::expand::expand_surface;
use larmorx_freesurfer_deform::inflate::inflate_to_sphere;
use larmorx_freesurfer_deform::integrate::{quick_sphere, unfold};
use larmorx_freesurfer_deform::parms::{
    INTEGRATE_ADAPTIVE, INTEGRATE_LINE_MINIMIZE, INTEGRATE_LM_SEARCH, INTEGRATE_MOMENTUM,
    IntegrationParms,
};
use larmorx_freesurfer_deform::timestep::remove_overlap_with_smoothing;
use larmorx_freesurfer_gca::surftransform::{Volumes, mris_transform};
use larmorx_freesurfer_gca::transform::{GcaLtaIo, Transform, Xform};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, ORIGINAL_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{
    metric, mp, mrisurf, nbhd, positions, project, props, props11, readwrite, toprest, vpos,
};
use larmorx_freesurfer_volume::ltawrite::lta_read;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_sphere";

/// `mris_sphere.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_sphere.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// The exit status of an abort (`SIGABRT`: the official build's checked copies).
const ABORT: i32 = 134;
/// glibc's buffer of a standard output that is a pipe or a file: what a crash loses.
const STDOUT_BUFFER: usize = 4096;
/// `STRLEN`.
const STRLEN: usize = 1024;
/// `DEFAULT_RADIUS` (`include/mrisurf.h`, a `float`).
const DEFAULT_RADIUS: f32 = 100.0;
/// `SCALE_UP`: the inflation's sphere is twice the default radius.
const SCALE_UP: f32 = 2.0;
/// `PROJECT_ELLIPSOID`.
const PROJECT_ELLIPSOID: i32 = 1;

/// Standard output as FreeSurfer's `stdout` buffers it: the bytes written, and how many of them an
/// `fflush(stdout)` (the port's `flush()`) has written out.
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

/// The settings the options give (the file-scope variables of `mris_sphere.cpp`, `parms` among
/// them).
#[derive(Debug)]
pub struct Options {
    pub parms: IntegrationParms,
    pub base_dt_scale: f32,
    pub nbrs: i32,
    pub do_inflate: bool,
    pub disturb: f64,
    pub max_passes: i32,
    pub randomly_project: bool,
    pub talairach: bool,
    pub scale: f32,
    pub quick: bool,
    pub load: bool,
    pub inflate_area: f32,
    pub inflate_dt: f32,
    pub inflate_tol: f32,
    pub inflate_nlarea: f32,
    pub inflate_spring: f32,
    pub inflate_tspring: f32,
    pub ralpha: f32,
    pub rbeta: f32,
    pub rgamma: f32,
    pub target_radius: f64,
    pub inflate_avgs: i32,
    pub inflate_iterations: i32,
    pub l_convex: f32,
    pub l_expand: f32,
    pub l_spring_norm: f32,
    pub l_sphere: f32,
    /// `orig_name` (`smoothwm`; `-O`'s value, `None` for the null after the last argument).
    pub orig_name: Option<String>,
    pub smooth_avgs: i32,
    pub xform_fname: Option<String>,
    pub vol_fname: Option<String>,
    pub remove_negative: i32,
    pub left_right_rev: bool,
    pub keep_vol_geom: bool,
    pub rusage_file: Option<String>,
}

impl Default for Options {
    /// The file-scope values and `main`'s settings of `parms` before the options.
    fn default() -> Options {
        let parms = IntegrationParms {
            dt: 0.05,
            projection: PROJECT_ELLIPSOID,
            tol: 0.5,
            n_averages: 1024,
            min_averages: 0,
            l_angle: 0.0,
            l_neg: 0.0,
            l_dist: 1.0,
            l_spring: 0.0,
            l_area: 1.0,
            l_boundary: 0.0,
            l_curv: 0.0,
            niterations: 25,
            write_iterations: 1000,
            a: 0.0,
            b: 0.0,
            c: 0.0,
            dt_increase: 1.01,
            dt_decrease: 0.99,
            error_ratio: 1.03,
            integration_type: INTEGRATE_LINE_MINIMIZE,
            momentum: 0.9,
            desired_rms_height: -1.0,
            nbhd_size: 7,
            max_nbrs: 8,
            ..IntegrationParms::default()
        };
        Options {
            parms,
            base_dt_scale: 1.0,
            nbrs: 2,
            do_inflate: false,
            disturb: 0.0,
            max_passes: 1,
            randomly_project: false,
            talairach: false,
            scale: 1.0,
            quick: false,
            load: false,
            inflate_area: 0.0,
            inflate_dt: 0.9,
            inflate_tol: 1.0,
            inflate_nlarea: 0.0,
            inflate_spring: 0.0,
            inflate_tspring: 0.0,
            ralpha: 0.0,
            rbeta: 0.0,
            rgamma: 0.0,
            target_radius: f64::from(DEFAULT_RADIUS),
            inflate_avgs: 0,
            inflate_iterations: 1000,
            l_convex: 1.0,
            l_expand: 0.0,
            l_spring_norm: 1.0,
            l_sphere: 0.025,
            orig_name: Some("smoothwm".to_owned()),
            smooth_avgs: 0,
            xform_fname: None,
            vol_fname: None,
            remove_negative: 1,
            left_right_rev: false,
            keep_vol_geom: true,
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

/// `mris_sphere`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is written when the run ends; the program's own crashes and the official
/// build's aborts (`reproduce`: status 134) lose what FreeSurfer had not written out.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    // `/proc/self/comm` as FreeSurfer's program gets it (the unseeded generator's message)
    g.comm = larmorx_freesurfer_core::random::comm_of(NAME);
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
        (
            status,
            r.lost || i32::from(status) == ABORT || i32::from(status) == SEGFAULT,
        )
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

/// `print_usage()` then `exit(1)` (`--help`, `-u`, `-h`, `-?`, a wrong argument count).
fn print_help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// An option's value that is missing: FreeSurfer reads the `NULL` after the last argument and
/// crashes (FS-1531); by default the option's name and the help, status 1.
fn missing_value(g: &mut Globals, r: &mut Run, opt: &str) -> Fatal {
    g.notices.add(
        &FS_1531,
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

/// `(int) atof(s)` for `-vnum`'s sizes: x86-64's conversion in `reproduce` (`INT_MIN` beyond an
/// `int` or for NaN); by default clamped to the `int` range (NaN: 0) with a notice (FS-1532).
fn atof_int(g: &mut Globals, s: &str) -> i32 {
    let x = atof(s.as_bytes());
    let t = x.trunc();
    if x.is_nan() || t < f64::from(i32::MIN) || t > f64::from(i32::MAX) {
        g.notices.add(
            &FS_1532,
            format!("{NAME}: -vnum/-distances value {s} is beyond an int: FreeSurfer's conversion is undefined"),
        );
        if g.notices.reproduce() {
            return double_to_int_x86(x);
        }
        if x.is_nan() {
            return 0;
        }
        return if t < 0.0 { i32::MIN } else { i32::MAX };
    }
    t as i32
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = rest[0][1..].to_owned();
    let is = |g: &mut Globals, n: &str| stricmp(g, &option, n) == 0;
    // `argv[1 + i]`: a value FreeSurfer dereferences (a missing one crashes it)
    let val = |g: &mut Globals, r: &mut Run, i: usize| -> Result<String, Fatal> {
        rest.get(i)
            .cloned()
            .ok_or_else(|| missing_value(g, r, &rest[0]))
    };
    macro_rules! say {
        ($($t:tt)*) => {{ let _ = writeln!(r.err, $($t)*); }};
    }
    let p = &mut o.parms;
    if is(g, "-help") || is(g, "-usage") {
        return Err(print_help(g, r));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    macro_rules! scanf_f {
        ($field:expr, $msg:literal) => {{
            let v = val(g, r, 1)?;
            if let Some(x) = scan_f(g, &v) {
                $field = x;
            }
            say!($msg, f(f64::from($field), 3));
            return Ok(1);
        }};
    }
    if is(g, "dist") {
        scanf_f!(p.l_dist, "l_dist = {}");
    }
    if is(g, "lm") {
        p.integration_type = INTEGRATE_LM_SEARCH;
        say!("integrating using binary search line minimization");
        return Ok(0);
    }
    if is(g, "avgs") {
        o.smooth_avgs = atoi(val(g, r, 1)?.as_bytes());
        say!(
            "smoothing original positions {} times before computing metrics",
            o.smooth_avgs
        );
        return Ok(1);
    }
    if is(g, "rotate") {
        o.ralpha = atof(val(g, r, 1)?.as_bytes()) as f32;
        o.rbeta = atof(val(g, r, 2)?.as_bytes()) as f32;
        o.rgamma = atof(val(g, r, 3)?.as_bytes()) as f32;
        say!(
            "rotating brain by ({}, {}, {})",
            f(f64::from(o.ralpha), 1),
            f(f64::from(o.rbeta), 1),
            f(f64::from(o.rgamma), 1)
        );
        return Ok(3);
    }
    if is(g, "openmp") || is(g, "threads") {
        let n = atoi(val(g, r, 1)?.as_bytes());
        // `omp_set_num_threads(n)` (libgomp: at least 1)
        g.threads =
            larmorx_freesurfer_core::romp::run_threads(usize::try_from(n.max(1)).unwrap_or(1));
        say!("Setting OMP_NUM_THREADS={n}");
        return Ok(1);
    }
    if is(g, "rusage") {
        // `rusage_file = argv[2]` (never read: the program writes no resource usage)
        o.rusage_file = rest.get(1).cloned();
        return Ok(1);
    }
    if is(g, "talairach") {
        o.talairach = true;
        say!("transforming surface into Talairach space.");
        return Ok(0);
    }
    if is(g, "remove_negative") {
        o.remove_negative = atoi(val(g, r, 1)?.as_bytes());
        say!(
            "{}removing negative triangles with iterative smoothing",
            if o.remove_negative != 0 { "" } else { "not " }
        );
        return Ok(1);
    }
    if is(g, "notal") {
        o.talairach = false;
        say!("transforming surface into Talairach space.");
        return Ok(0);
    }
    if is(g, "dt") {
        p.dt = atof(val(g, r, 1)?.as_bytes());
        p.base_dt = mul64(f64::from(o.base_dt_scale), p.dt);
        say!("momentum with dt = {}", f(p.dt, 2));
        return Ok(1);
    }
    if is(g, "curv") {
        scanf_f!(p.l_curv, "using l_curv = {}");
    }
    if is(g, "area") {
        scanf_f!(p.l_area, "using l_area = {}");
    }
    if is(g, "iarea") {
        o.inflate_area = atof(val(g, r, 1)?.as_bytes()) as f32;
        say!("inflation l_area = {}", f(f64::from(o.inflate_area), 3));
        return Ok(1);
    }
    if is(g, "itol") {
        o.inflate_tol = atof(val(g, r, 1)?.as_bytes()) as f32;
        say!("inflation tol = {}", f(f64::from(o.inflate_tol), 3));
        return Ok(1);
    }
    if is(g, "in") {
        o.inflate_iterations = atoi(val(g, r, 1)?.as_bytes());
        say!("inflation iterations = {}", o.inflate_iterations);
        return Ok(1);
    }
    if is(g, "idt") {
        o.inflate_dt = atof(val(g, r, 1)?.as_bytes()) as f32;
        say!(
            "inflation dt = {}",
            format_double("%f", f64::from(o.inflate_dt)).unwrap_or_default()
        );
        return Ok(1);
    }
    if is(g, "iavgs") {
        o.inflate_avgs = atoi(val(g, r, 1)?.as_bytes());
        say!("inflation averages = {}", o.inflate_avgs);
        return Ok(1);
    }
    if is(g, "inlarea") {
        o.inflate_nlarea = atof(val(g, r, 1)?.as_bytes()) as f32;
        say!("inflation l_nlarea = {}", f(f64::from(o.inflate_nlarea), 3));
        return Ok(1);
    }
    if is(g, "ispring") {
        o.inflate_spring = atof(val(g, r, 1)?.as_bytes()) as f32;
        say!("inflation l_spring = {}", f(f64::from(o.inflate_spring), 3));
        return Ok(1);
    }
    if is(g, "adaptive") {
        p.integration_type = INTEGRATE_ADAPTIVE;
        say!("using adaptive time step integration");
        return Ok(0);
    }
    if is(g, "nbrs") {
        o.nbrs = atoi(val(g, r, 1)?.as_bytes());
        say!("using neighborhood size={}", o.nbrs);
        return Ok(1);
    }
    if is(g, "spring") {
        scanf_f!(p.l_spring, "using l_spring = {}");
    }
    if is(g, "tspring") {
        scanf_f!(p.l_tspring, "using l_tspring = {}");
    }
    if is(g, "itspring") {
        scanf_f!(o.inflate_tspring, "using inflation l_tspring = {}");
    }
    if is(g, "convex") {
        scanf_f!(o.l_convex, "using l_convex = {}");
    }
    if is(g, "expand") {
        scanf_f!(o.l_expand, "using l_expand = {}");
    }
    if is(g, "spring_norm") {
        scanf_f!(o.l_spring_norm, "using l_spring_norm = {}");
    }
    if is(g, "sphere") {
        scanf_f!(o.l_sphere, "using l_sphere = {}");
    }
    if is(g, "name") {
        let v = val(g, r, 1)?;
        // `strcpy(parms.base_name, argv[2])` into its 1,024 bytes, which the official build checks
        // (FS-1533)
        if v.len() >= STRLEN {
            g.notices.add(
                &FS_1533,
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
        say!("using base name = {}", p.base_name);
        return Ok(1);
    }
    if is(g, "angle") {
        scanf_f!(p.l_angle, "using l_angle = {}");
    }
    if is(g, "tol") {
        let v = val(g, r, 1)?;
        // `sscanf(argv[2], "%e", &f)` into a float
        let Some(x) = scan_f(g, &v) else {
            log::error_exit(
                g,
                r.err,
                ERROR_BADPARM,
                &format!("{NAME}: could not scan tol from {v}"),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        p.tol = f64::from(x);
        say!(
            "using tol = {}",
            format_double("%2.2e", f64::from(p.tol as f32)).unwrap_or_default()
        );
        return Ok(1);
    }
    if is(g, "error_ratio") {
        p.error_ratio = atof(val(g, r, 1)?.as_bytes());
        say!("error_ratio={}", f(p.error_ratio, 3));
        return Ok(1);
    }
    if is(g, "dt_inc") {
        p.dt_increase = atof(val(g, r, 1)?.as_bytes());
        say!("dt_increase={}", f(p.dt_increase, 3));
        return Ok(1);
    }
    if is(g, "NLAREA") {
        p.l_nlarea = atof(val(g, r, 1)?.as_bytes()) as f32;
        say!("nlarea = {}", f(f64::from(p.l_nlarea), 3));
        return Ok(1);
    }
    if is(g, "PAREA") {
        p.l_parea = atof(val(g, r, 1)?.as_bytes()) as f32;
        say!("parea = {}", f(f64::from(p.l_parea), 3));
        return Ok(1);
    }
    if is(g, "RADIUS") {
        o.target_radius = atof(val(g, r, 1)?.as_bytes());
        say!("target radius = {}", f(o.target_radius, 3));
        return Ok(1);
    }
    if is(g, "RA") {
        o.target_radius = -1.0;
        say!("computing area-matching target radius");
        return Ok(0);
    }
    if is(g, "debug") {
        g.gdiag = DIAG_SHOW;
        say!("enabling DIAG_SHOW for debug");
        return Ok(0);
    }
    if is(g, "NLDIST") {
        p.l_nldist = atof(val(g, r, 1)?.as_bytes()) as f32;
        say!("nldist = {}", f(f64::from(p.l_nldist), 3));
        return Ok(1);
    }
    if is(g, "vnum") || is(g, "distances") {
        let a = val(g, r, 1)?;
        p.nbhd_size = atof_int(g, &a);
        let b = val(g, r, 2)?;
        p.max_nbrs = atof_int(g, &b);
        say!("nbr size = {}, max neighbors = {}", p.nbhd_size, p.max_nbrs);
        return Ok(2);
    }
    if is(g, "dt_dec") {
        p.dt_decrease = atof(val(g, r, 1)?.as_bytes());
        say!("dt_decrease={}", f(p.dt_decrease, 3));
        return Ok(1);
    }
    if is(g, "seed") {
        let v = val(g, r, 1)?;
        larmorx_freesurfer_core::random::set_random_seed(g, strtol10(v.as_bytes()));
        say!(
            "setting seed for random number genererator to {}",
            atoi(v.as_bytes())
        );
        return Ok(1);
    }
    if is(g, "left-right-reverse") {
        o.left_right_rev = true;
        return Ok(0);
    }
    if is(g, "remove-vol-geom") || is(g, "no-vol-geom") {
        o.keep_vol_geom = false;
        return Ok(0);
    }
    match option.bytes().next().map(|c| c.to_ascii_uppercase()) {
        Some(b'T') => {
            // `xform_fname = argv[2]`, `vol_fname = argv[3]`: nulls past the arguments are kept
            o.xform_fname = rest.get(1).cloned();
            o.vol_fname = rest.get(2).cloned();
            Ok(2)
        }
        Some(b'O') => {
            o.orig_name = rest.get(1).cloned();
            say!(
                "using {} as original surface...",
                o.orig_name.as_deref().unwrap_or("(null)")
            );
            Ok(1)
        }
        Some(b'P') => {
            o.max_passes = atoi(val(g, r, 1)?.as_bytes());
            say!("limitting unfolding to {} passes", o.max_passes);
            Ok(1)
        }
        Some(b'Q') => {
            o.remove_negative = 0;
            o.quick = true;
            o.do_inflate = true;
            o.inflate_iterations = 300;
            o.max_passes = 3;
            say!("doing quick spherical unfolding.");
            o.nbrs = 1;
            p.l_spring = 0.0;
            p.l_dist = 0.0;
            p.l_parea = 0.0;
            p.l_area = 0.0;
            p.l_nlarea = 1.0;
            p.tol = 1e-1;
            p.n_averages = 32;
            Ok(0)
        }
        Some(b'L') => {
            o.load = true;
            Ok(0)
        }
        Some(b'B') => {
            o.base_dt_scale = atof(val(g, r, 1)?.as_bytes()) as f32;
            p.base_dt = mul64(f64::from(o.base_dt_scale), p.dt);
            Ok(1)
        }
        Some(b'S') => {
            o.scale = atof(val(g, r, 1)?.as_bytes()) as f32;
            say!("scaling brain by = {}", f(f64::from(o.scale), 3));
            Ok(1)
        }
        Some(b'V') => {
            g.gdiag_no = atoi(val(g, r, 1)?.as_bytes());
            Ok(1)
        }
        Some(b'D') => {
            o.disturb = atof(val(g, r, 1)?.as_bytes());
            say!(
                "disturbing vertex positions by {}",
                f(f64::from(o.disturb as f32), 3)
            );
            Ok(1)
        }
        Some(b'R') => {
            o.randomly_project = !o.randomly_project;
            say!("using random placement for projection.");
            Ok(0)
        }
        Some(b'M') => {
            p.integration_type = INTEGRATE_MOMENTUM;
            p.momentum = atof(val(g, r, 1)?.as_bytes());
            say!("momentum = {}", f(f64::from(p.momentum as f32), 2));
            Ok(1)
        }
        Some(b'W') => {
            g.gdiag |= DIAG_WRITE;
            let v = val(g, r, 1)?;
            if let Some(x) = scan_d(g, &v) {
                p.write_iterations = x;
            }
            say!("using write iterations = {}", p.write_iterations);
            Ok(1)
        }
        Some(b'I') => {
            o.do_inflate = true;
            say!("inflating brain...");
            Ok(0)
        }
        Some(b'A') => {
            let v = val(g, r, 1)?;
            if let Some(x) = scan_d(g, &v) {
                p.n_averages = x;
            }
            say!("using n_averages = {}", p.n_averages);
            Ok(1)
        }
        Some(b'?' | b'H' | b'U') => Err(print_help(g, r)),
        Some(b'N') => {
            let v = val(g, r, 1)?;
            if let Some(x) = scan_d(g, &v) {
                p.niterations = x;
            }
            say!("using niterations = {}", p.niterations);
            Ok(1)
        }
        _ => {
            say!("unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// `-T`'s failure message (FS-1537): FreeSurfer's `"%s: could not load %s"` with the file's name
/// alone prints `<name>: could not load (null)` (the next argument's register held 0 in every
/// observed run); larmorx names the program and the file by default.
fn could_not_load(g: &mut Globals, name: &str) -> String {
    g.notices.add(
        &FS_1537,
        if g.notices.reproduce() {
            "mris_sphere -T: the could-not-load message is given one value for its two %s (the second printed as (null), as observed)"
        } else {
            "mris_sphere -T: the could-not-load message names the program and the file (FreeSurfer: <file>: could not load (null))"
        },
    );
    if g.notices.reproduce() {
        format!("{name}: could not load (null)")
    } else {
        format!("{NAME}: could not load {name}")
    }
}

/// `fflush(stdout)`: what standard output holds is written out (the port's buffer is marked).
fn flush(out: &mut dyn Write) {
    let _ = out.flush();
}

/// `mris_sphere`'s `main`.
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
    o.parms.scale = f64::from(o.scale);
    // `argc != 3`: exactly two arguments left (an option's values past the end leave fewer)
    if at > argv.len() || argv.len() - at != 2 {
        return Err(print_help(g, r));
    }
    o.parms.base_dt = mul64(f64::from(o.base_dt_scale), o.parms.dt);
    let (in_fname, out_fname) = (argv[at].clone(), argv[at + 1].clone());
    let _ = writeln!(r.out, "version: {}", get_version());
    let _ = writeln!(r.out, "available threads: {}", g.threads);
    flush(r.out);
    if o.parms.base_name.is_empty() {
        let fname = file_name_only(&out_fname);
        if fname.len() >= 1024 {
            // FS-1540: FreeSurfer's copy of the name part overruns its 1,024-byte buffer
            g.notices.add(
                &FS_1540,
                format!(
                    "{NAME}: the output's last name part of {} bytes, 1,024 or more, is copied whole (FreeSurfer's copy overruns its buffer: from about 2,400 bytes, depending on the environment, it crashes)",
                    fname.len()
                ),
            );
        }
        o.parms.base_name = match fname.find('.') {
            Some(i) => fname[i + 1..].to_owned(),
            None => "sphere".to_owned(),
        };
        if o.parms.base_name.len() >= 1024 {
            // FS-1539: the base name's checked copy aborts the official build
            g.notices.add(
                &FS_1539,
                format!(
                    "{NAME}: a base name of {} bytes, 1,024 or more, from the output's name is taken whole (FreeSurfer aborts)",
                    o.parms.base_name.len()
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
    }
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
    mrisurf::add_command_line(g, io.err, &mut mris, cmdline.as_bytes());
    if !fzero(o.disturb) {
        flush(io.out);
        let _ = writeln!(io.err, "disturbing vertex positions...");
        mp::disturb_vertices(g, &mut sg, &mut io, &mut mris, o.disturb)?;
    }
    if !o.quick {
        flush(io.out);
        let _ = writeln!(io.err, "reading original vertex positions...");
        let err = vpos::read_original_properties(
            g,
            &mut sg,
            &mut io,
            r.dir,
            &mut mris,
            o.orig_name.as_deref(),
        )?;
        if err != 0 {
            return Err(Fatal::Exit(1));
        }
    }
    if o.smooth_avgs > 0 {
        flush(io.out);
        let _ = writeln!(io.err, "smoothing...");
        positions::save_vertex_positions(g, &mut io, &mut mris, TMP_VERTICES)?;
        positions::restore_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
        metric::average_vertex_positions(g, &mut io, &mut mris, o.smooth_avgs)?;
        positions::save_vertex_positions(g, &mut io, &mut mris, ORIGINAL_VERTICES)?;
        positions::restore_vertex_positions(g, &mut io, &mut mris, TMP_VERTICES)?;
        // mrisCheckVertexFaceTopology: always true in FreeSurfer 8.2.0
    }
    if !fzero(f64::from(o.ralpha)) || !fzero(f64::from(o.rbeta)) || !fzero(f64::from(o.rgamma)) {
        flush(io.out);
        let _ = writeln!(io.err, "rotating...");
        // `RADIANS(deg)`: `(2 M_PI deg) / 360` in double, passed as `float`
        let rad = |d: f32| div64(mul64(2.0 * std::f64::consts::PI, f64::from(d)), 360.0) as f32;
        coords::rotate(g, &mut mris, rad(o.ralpha), rad(o.rbeta), rad(o.rgamma));
        readwrite::write(g, &mut io, r.dir, &mut mris, "rot")?;
    }
    if o.talairach {
        flush(io.out);
        let _ = writeln!(io.err, "talairach...");
        props11::talairach_transform_in_place(g, &mut io, &mut mris)?;
        readwrite::write(g, &mut io, r.dir, &mut mris, "tal")?;
    }
    if let Some(xform_fname) = o.xform_fname.clone() {
        flush(io.out);
        let _ = writeln!(io.err, "xform...");
        flush(io.out);
        // `LTAread(xform_fname)`; FS-1537: the failure's `"%s: could not load %s"` is given only
        // the file's name, so its second `%s` prints what the next argument's register holds
        let mut lio = GcaLtaIo { env: &env };
        let lta = lta_read(g, io.out, io.err, r.dir, &xform_fname, &mut lio)?;
        let Some(lta) = lta else {
            let m = could_not_load(g, &xform_fname);
            log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        // `MRIread(vol_fname)` (an option list always gives -T its two values here: a missing
        // one ends with the help, FS-1531)
        let vol_fname = o.vol_fname.clone().unwrap_or_default();
        let mri = mri_read_volume(g, io.out, io.err, &env, r.dir, &vol_fname)?;
        let Some(mut mri) = mri else {
            let m = could_not_load(g, &vol_fname);
            log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        let mut transform = Transform::new(lta.ltype, Xform::Lta(lta));
        mris_transform(
            g,
            io.out,
            io.err,
            &env,
            &mut mris,
            Volumes::Same(&mut mri),
            &mut transform,
        )?;
        drop(mri);
        readwrite::write(g, &mut io, r.dir, &mut mris, "xfm")?;
    }
    if o.left_right_rev {
        let _ = writeln!(io.out, "Left-right reversing input");
        let mut m = Matrix::real(4, 4);
        for i in 1..=4 {
            m.set_relt(i, i, 1.0);
        }
        m.set_relt(1, 1, -1.0);
        coords::matrix_multiply(g, &mut io, &mut mris, Some(&m))?;
        let _ = writeln!(io.out, "Reversing face order");
        coords::reverse_face_order(g, &mut io, &mut mris)?;
    }
    // `abs` of a float (C++'s overload) and `MAX(a, b)` (`a >= b ? a : b`): the largest extent
    // of the bounding box
    let cmax = |a: f32, b: f32| if a >= b { a } else { b };
    let max_dim = cmax((mris.xhi - mris.xlo).abs(), (mris.yhi - mris.ylo).abs());
    let max_dim = cmax(max_dim, (mris.zhi - mris.zlo).abs());
    if f64::from(max_dim) > 0.75 * f64::from(DEFAULT_RADIUS) {
        let ratio = div64(0.75 * f64::from(DEFAULT_RADIUS), f64::from(max_dim)) as f32;
        let _ = writeln!(io.out, "scaling brain by {}...", f(f64::from(ratio), 3));
        mp::scale_brain(&mut mris, ratio);
    }
    if o.target_radius < 0.0 {
        o.target_radius = sqrt64(div64(
            f64::from(mris.total_area),
            4.0 * std::f64::consts::PI,
        ));
        let _ = writeln!(
            io.out,
            "setting target radius to be {} to match surface areas",
            f(o.target_radius, 3)
        );
    }
    if !o.load && o.do_inflate {
        flush(io.out);
        let _ = writeln!(io.err, "inflating...");
        let mut ip = IntegrationParms::default();
        coords::center(&mut mris);
        ip.base_name = o.parms.base_name.clone();
        ip.write_iterations = o.parms.write_iterations;
        ip.niterations = o.inflate_iterations;
        ip.l_spring_norm = o.l_spring_norm;
        ip.l_spring = o.inflate_spring;
        ip.l_nlarea = o.inflate_nlarea;
        ip.l_area = o.inflate_area;
        ip.n_averages = o.inflate_avgs;
        ip.l_expand = o.l_expand;
        ip.l_tspring = o.inflate_tspring;
        ip.l_sphere = o.l_sphere;
        ip.l_convex = o.l_convex;
        ip.a = SCALE_UP * DEFAULT_RADIUS;
        ip.tol = f64::from(o.inflate_tol);
        ip.integration_type = INTEGRATE_MOMENTUM;
        ip.momentum = 0.9;
        ip.dt = f64::from(o.inflate_dt);
        positions::save_vertex_positions(g, &mut io, &mut mris, CANONICAL_VERTICES)?;
        if o.l_expand > 0.0 {
            // `MRISexpandSurface(mris, target_radius/2, &inflation_parms, 0, 1)` (FS-1536)
            let distance = (o.target_radius / 2.0) as f32;
            expand_surface(
                g, &mut sg, &mut io, r.dir, &mut mris, distance, &mut ip, 0, 1,
            )?;
            o.l_expand = 0.0;
            o.parms.l_expand = 0.0;
        }
        coords::center(&mut mris);
        mris.x0 = mris.xctr;
        mris.y0 = mris.yctr;
        mris.z0 = mris.zctr;
        inflate_to_sphere(g, &mut sg, &mut io, r.dir, &mut mris, &mut ip)?;
        if ip.l_expand > 0.0 {
            // `inflation_parms.niterations += (inflate_iterations*.1)`: int plus double, back to int
            ip.l_expand = 0.0;
            ip.niterations = larmorx_freesurfer_core::cstd::double_to_int_x86(
                f64::from(ip.niterations) + f64::from(o.inflate_iterations) * 0.1,
            );
            inflate_to_sphere(g, &mut sg, &mut io, r.dir, &mut mris, &mut ip)?;
        }
        let scale = div64(o.target_radius, f64::from(DEFAULT_RADIUS * SCALE_UP)) as f32;
        mp::scale_brain(&mut mris, scale);
        o.parms.start_t = ip.start_t;
        // the statics of the process (`mrisLogIntegrationParms`' `first`, `MRIScomputeSSE`'s
        // `logSSECount` and `logSSE`, `mrisComputeDistanceTerm`'s `iter`, `mrisTearStressedRegions`'
        // call count), kept in the parameters: the inflation's carry on into the unfolding's
        o.parms.log_first_done = ip.log_first_done;
        o.parms.log_sse_count = ip.log_sse_count;
        o.parms.log_sse = ip.log_sse;
        o.parms.dist_log_iter = ip.dist_log_iter;
        o.parms.tear_calls = ip.tear_calls;
        nbhd::reset_neighborhood_size(g, &mut io, &mut mris, o.nbrs)?;
    }
    if g.gdiag & DIAG_WRITE != 0 && diag::verbose_on(g) {
        readwrite::write(g, &mut io, r.dir, &mut mris, "before")?;
    }
    log::debug(g, io.err, "should but doesn't set orig xyz here");
    let _ = writeln!(io.err, "projecting onto sphere...");
    project::project_onto_sphere_src_dst(g, &mut io, &mut mris, true, o.target_radius)?;
    if g.gdiag & DIAG_WRITE != 0 && diag::verbose_on(g) {
        readwrite::write(g, &mut io, r.dir, &mut mris, "after")?;
    }
    let _ = writeln!(
        io.err,
        "surface projected - minimizing metric distortion..."
    );
    nbhd::set_neighborhood_size(g, &mut sg, &mut io, &mut mris, o.nbrs)?;
    let count_negative = props::count_negative_faces(&mris);
    let allowed_negative = nint(g, 0.8 * f64::from(mris.nfaces));
    if count_negative > allowed_negative {
        let _ = writeln!(
            io.out,
            "!!!!!!!!!  everted surface detected (countNegativeFaces:{count_negative} > allowedNegativeFaces:{allowed_negative}) - correcting !!!!!!!!!!!!!!"
        );
        toprest::evert_surface(g, &mut io, &mut mris)?;
    }
    if o.quick {
        if !o.load {
            let mut e: Vec<u8> = Vec::new();
            props::print_tessellation_stats(g, &mut sg, &mut io, &mut mris, &mut e)?;
            let _ = io.err.write_all(&e);
            quick_sphere(
                g,
                &mut sg,
                &mut io,
                r.dir,
                &mut mris,
                &mut o.parms,
                o.max_passes,
            )?;
        }
    } else {
        unfold(
            g,
            &mut sg,
            &mut io,
            r.dir,
            &mut mris,
            &mut o.parms,
            o.max_passes,
        )?;
    }
    if o.remove_negative != 0 {
        o.parms.niterations = 1000;
        remove_overlap_with_smoothing(g, &mut sg, &mut io, r.dir, &mut mris, &mut o.parms)?;
    }
    if !o.load {
        flush(io.out);
        let _ = writeln!(io.err, "writing spherical brain to {out_fname}");
        if !o.keep_vol_geom {
            mris.vg.valid = 0;
        }
        readwrite::write(g, &mut io, r.dir, &mut mris, &out_fname)?;
    }
    flush(io.out);
    let msec = then.milliseconds();
    let _ = writeln!(
        io.err,
        "spherical transformation took {} hours",
        fmt_f(f64::from(div(msec as f32, 1000.0 * 60.0 * 60.0)), 2, 4)
    );
    let _ = writeln!(
        io.out,
        "FSRUNTIME@ {NAME} {} hours {} threads",
        format_double("%7.4f", msec as f64 / (1000.0 * 60.0 * 60.0)).unwrap_or_default(),
        g.threads
    );
    let _ = writeln!(io.out, "#VMPC# {NAME} VmPeak  {}", get_vm_peak(g));
    let _ = writeln!(io.out, "{NAME} done");
    Ok(())
}
