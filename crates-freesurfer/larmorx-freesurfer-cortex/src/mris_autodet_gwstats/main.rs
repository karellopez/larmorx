// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_autodet_gwstats`'s program (`mris_make_surfaces/mris_autodet_gwstats.cpp` 1-361): the
//! entry point [`run`] (registered as `mris_autodet_gwstats` in the crate's `PROGRAMS`), [`main`]
//! and the options ([`parse_commandline`], [`check_options`]).
//!
//! `mris_autodet_gwstats --o <file> --i <T1> --wm <wm> --surf <surf> [options]`. The version
//! options (`handleVersionOption`; only those: status 0), the command line kept, `getcwd`,
//! `ErrorInit`, `DiagInit` and `Gdiag |= DIAG_SHOW`; no argument: the usage on standard output,
//! status 1. The options (exact names; `--help`, `--version`, `--debug`, `--checkopts`,
//! `--nocheckopts`, `--threads` and `--nthreads` without case): `--help` the usage and two empty
//! lines, status 1; `--version` the version, status 1; a missing value `ERROR: <option> flag
//! needs <n> argument(s)` on standard error, status 255; an unknown option `ERROR: Option
//! <option> unknown` (and `       Did you really mean -<option> ?` for a single dash) on
//! standard error, status 255. The checks (on standard output, status 1): no `--o`; `--s`
//! filling the inputs not given from `$SUBJECTS_DIR/<subject>` (`mri/brain.finalsurfs.mgz`,
//! `mri/wm.mgz`, `surf/lh.orig`, `surf/rh.orig`); no input volume, no wm volume, no surface,
//! `--surf` beside a left or right surface. `--checkopts` ends here (status 0).
//!
//! Then the version, an empty line, `cd <cwd>`, `setenv SUBJECTS_DIR <value or (null)>`, the
//! command line and an empty line; the T1 and wm volumes and the surfaces read (each announced; a
//! read that fails: status 1); the statistics ([`crate::autodet`]); the output written
//! (`AutoDetGWStats::Write`); `#VMPC# mris_autodet_gwstats VmPeak  <kB>` and
//! `mris_autodet_gwstats done`, status 0.
//!
//! FreeSurfer's own threads (`--threads`, `OMP_NUM_THREADS`) run the surface read's and the
//! metric properties' loops; the port's run on the settings' threads (or `--threads`'), one
//! answer for any count.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mris-autodet-gwstats.md`): FS-1600 (a sample outside the class
//! histograms, [`crate::autodet`]), FS-1601 (a working folder of 2,000 bytes or more: FreeSurfer
//! prints `cd` with what its stack held), FS-1602 (`--s` paths of 2,000 bytes or more: FreeSurfer
//! aborts), FS-1603 (an output that cannot be written: FreeSurfer ends with status 0).

use std::io::Write;

use larmorx_core::defects::{FS_1601, FS_1602, FS_1603};
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_single_dash};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::atof;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::{get_vm_peak, resolve};
use larmorx_freesurfer_core::version::{argv2cmdline, get_version, handle_version_option};
use larmorx_freesurfer_io::fio::fio_basename;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::readwrite;

use crate::autodet::{AdSurfaces, AutoDetGwStats};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_autodet_gwstats";

/// `getcwd(cwd, 2000)`'s buffer (a local of `main`).
const CWD_ROOM: usize = 2000;
/// `tmpstr[2000]`, the buffer of the paths `--s` makes (glibc's checked `sprintf`).
const TMPSTR_ROOM: usize = 2000;
/// The status of a process ended by `SIGABRT`, as a shell reports it.
const ABORT: i32 = 134;
/// glibc's buffer of a standard output that is a pipe or a file: what a crash loses.
const STDOUT_BUFFER: usize = 4096;

/// The streams and the environment of a run.
pub struct Run<'a> {
    pub out: &'a mut Vec<u8>,
    pub err: &'a mut dyn Write,
    /// The environment the program sees (`--sd` sets `SUBJECTS_DIR` in it).
    pub env: Environment,
    pub dir: Option<&'a std::path::Path>,
    /// A crash (`reproduce`) that loses the standard output not yet written out.
    pub lost: bool,
    /// How much of the standard output the program had written out (`fflush`) before.
    pub flushed: usize,
}

/// `mris_autodet_gwstats`' entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is written when the run ends; a crash (`reproduce`) loses what FreeSurfer had
/// not written out (all but its full 4,096-byte buffers after its last `fflush`).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    g.comm = larmorx_freesurfer_core::random::comm_of(NAME);
    let mut cout: Vec<u8> = Vec::new();
    let (status, lost, flushed) = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env: settings.env.clone(),
            dir: settings.dir.as_deref(),
            lost: false,
            flushed: 0,
        };
        let status = match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        };
        (status, r.lost, r.flushed)
    };
    // a crash or an abort (`reproduce`, here or in the library) loses the unwritten output
    let lost = lost || status == 134 || status == 139;
    let keep = if lost && g.notices.reproduce() {
        flushed + (cout.len() - flushed) / STDOUT_BUFFER * STDOUT_BUFFER
    } else {
        cout.len()
    };
    let _ = out.write_all(&cout[..keep]);
    let _ = out.flush();
    g.notices.print(err);
    status
}

/// The program's settings (its file-scope variables and the statistics' overrides).
struct Options {
    debug: bool,
    checkoptsonly: bool,
    nthreads: i32,
    outfile: Option<String>,
    involpath: Option<String>,
    wmvolpath: Option<String>,
    insurfpath: Option<String>,
    lhsurfpath: Option<String>,
    rhsurfpath: Option<String>,
    subject: Option<String>,
    hemicode: i32,
    adgws: AutoDetGwStats,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            debug: false,
            checkoptsonly: false,
            nthreads: 1,
            outfile: None,
            involpath: None,
            wmvolpath: None,
            insurfpath: None,
            lhsurfpath: None,
            rhsurfpath: None,
            subject: None,
            hemicode: -1,
            adgws: AutoDetGwStats::default(),
        }
    }
}

/// `print_usage()`.
fn print_usage(out: &mut dyn Write) {
    let _ = out.write_all(
        b"\n\
PROGRAM: mris_autodet_gwstats\n\
Manages the computation of the gray/white statistics used to place the \n  \
white and pial surfaces (currently in MRIScomputeBorderValues()\n \
--o outputfile : output text file with stats\n \
--i  T1wvolume (usually brain.finalsurfs.mgz)\n \
--wm wmvolume  (usually wm.mgz)\n \
--surf  surf (usually ?h.orig)\n \
--surfs lhsurf rhsurf \n \
--lh-surf lhsurf \n \
--rh-surf rhsurf \n \
--s subject : reads in brain.finalsurfs.mgz, wm.mgz, lh.orig and rh.orig\n \
--sd SUBJECTS_DIR \n \
--min_border_white MinBW : Min border white  (can also use -seg-wlo for compatibility)\n \
--max_border_white MaxBW : Max border white\n \
--min_gray_at_white_border MinGWB\n \
--max_gray MaxG (can also use -seg-ghi for compatibility)\n \
--max_gray_at_csf_border MaxGCSFB\n \
--min_gray_at_csf_border MinGCSFB\n \
--max_csf MaxCSF\n\
\n",
    );
}

/// `sscanf(s, "%d", &v)`: the value, or `None` when it assigns none.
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

/// `parse_commandline(argc, argv)` on the arguments after the program's name.
fn parse_commandline(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    args: &[String],
) -> Result<(), Fatal> {
    let mut i = 0;
    while i < args.len() {
        let option = args[i].as_str();
        let nargc = args.len() - i;
        if o.debug {
            let _ = writeln!(r.out, "{nargc} {option}");
        }
        let rest = &args[i + 1..];
        let need = |r: &mut Run, n: usize| -> Result<(), Fatal> {
            if rest.len() < n {
                return Err(cmd_arg_n_err(r.err, option, n as i32));
            }
            Ok(())
        };
        let lower = option.to_ascii_lowercase();
        let mut used = 0;
        match lower.as_str() {
            "--help" => {
                print_usage(r.out);
                let _ = r.out.write_all(b"\n\n");
                return Err(Fatal::Exit(1));
            }
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                return Err(Fatal::Exit(1));
            }
            "--debug" => o.debug = true,
            "--checkopts" => o.checkoptsonly = true,
            "--nocheckopts" => o.checkoptsonly = false,
            "--threads" | "--nthreads" => {
                need(r, 1)?;
                if let Some(t) = scan_d(g, &rest[0]) {
                    o.nthreads = t;
                }
                // `omp_set_num_threads(nthreads)` (OpenMP takes 1 for n <= 0); the port's at
                // most 128, its results never depend on them
                g.threads = usize::try_from(o.nthreads)
                    .unwrap_or(1)
                    .clamp(1, larmorx_freesurfer_core::romp::MAX_FS_THREADS);
                used = 1;
            }
            _ => {
                let value = |o: &mut Options, set: fn(&mut AutoDetGwStats, f32)| {
                    set(&mut o.adgws, atof(rest[0].as_bytes()) as f32);
                };
                match option {
                    "--o" => {
                        need(r, 1)?;
                        o.outfile = Some(rest[0].clone());
                        used = 1;
                    }
                    "--i" => {
                        need(r, 1)?;
                        o.involpath = Some(rest[0].clone());
                        used = 1;
                    }
                    "--wm" => {
                        need(r, 1)?;
                        o.wmvolpath = Some(rest[0].clone());
                        used = 1;
                    }
                    "--surf" => {
                        need(r, 1)?;
                        o.insurfpath = Some(rest[0].clone());
                        let base = fio_basename(Some(&rest[0]), None).unwrap_or_default();
                        o.hemicode = -1;
                        if base.as_bytes().starts_with(b"lh") {
                            o.hemicode = 1;
                        }
                        if base.as_bytes().starts_with(b"rh") {
                            o.hemicode = 2;
                        }
                        used = 1;
                    }
                    "--surfs" => {
                        need(r, 2)?;
                        o.lhsurfpath = Some(rest[0].clone());
                        o.rhsurfpath = Some(rest[1].clone());
                        used = 2;
                    }
                    "--lh-surf" => {
                        need(r, 1)?;
                        o.lhsurfpath = Some(rest[0].clone());
                        used = 1;
                    }
                    "--rh-surf" => {
                        need(r, 1)?;
                        o.rhsurfpath = Some(rest[0].clone());
                        used = 1;
                    }
                    "--sd" => {
                        need(r, 1)?;
                        let _ = writeln!(r.out, "using {} as SUBJECTS_DIR...", rest[0]);
                        r.env.set("SUBJECTS_DIR", rest[0].as_str());
                        used = 1;
                    }
                    "--s" => {
                        need(r, 1)?;
                        o.subject = Some(rest[0].clone());
                        used = 1;
                    }
                    "--min_border_white" | "-wlo" => {
                        need(r, 1)?;
                        value(o, |a, v| {
                            a.min_border_white = v;
                            a.min_border_white_set = true;
                        });
                        used = 1;
                    }
                    "--max_border_white" => {
                        need(r, 1)?;
                        value(o, |a, v| {
                            a.max_border_white = v;
                            a.max_border_white_set = true;
                        });
                        used = 1;
                    }
                    "--min_gray_at_white_border" => {
                        need(r, 1)?;
                        value(o, |a, v| {
                            a.min_gray_at_white_border = v;
                            a.min_gray_at_white_border_set = true;
                        });
                        used = 1;
                    }
                    "--max_gray" | "-ghi" => {
                        need(r, 1)?;
                        value(o, |a, v| {
                            a.max_gray = v;
                            a.max_gray_set = true;
                        });
                        used = 1;
                    }
                    "--max_gray_at_csf_border" => {
                        need(r, 1)?;
                        value(o, |a, v| {
                            a.max_gray_at_csf_border = v;
                            a.max_gray_at_csf_border_set = true;
                        });
                        used = 1;
                    }
                    "--min_gray_at_csf_border" => {
                        need(r, 1)?;
                        value(o, |a, v| {
                            a.min_gray_at_csf_border = v;
                            a.min_gray_at_csf_border_set = true;
                        });
                        used = 1;
                    }
                    "--max_csf" => {
                        need(r, 1)?;
                        value(o, |a, v| {
                            a.max_csf = v;
                            a.max_csf_set = true;
                        });
                        used = 1;
                    }
                    _ => {
                        let _ = writeln!(r.err, "ERROR: Option {option} unknown");
                        if cmd_single_dash(option) {
                            let _ = writeln!(r.err, "       Did you really mean -{option} ?");
                        }
                        return Err(Fatal::Exit(-1));
                    }
                }
            }
        }
        i += 1 + used;
    }
    Ok(())
}

/// `sprintf(tmpstr, ...)` into the program's 2,000-byte buffer: FS-1602, a path of 2,000 bytes or
/// more aborts FreeSurfer's checked copy; by default the whole path is kept, noted.
fn tmpstr(g: &mut Globals, r: &mut Run, path: String) -> Result<String, Fatal> {
    if path.len() >= TMPSTR_ROOM {
        g.notices.add(
            &FS_1602,
            format!(
                "{NAME}: a path of {} bytes made from --s, 2,000 or more, is kept whole (FreeSurfer aborts)",
                path.len()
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
    Ok(path)
}

/// `check_options()`.
fn check_options(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    if o.outfile.is_none() {
        let _ = writeln!(r.out, "ERROR: no output set");
        return Err(Fatal::Exit(1));
    }
    let sd = r
        .env
        .get("SUBJECTS_DIR")
        .map_or_else(|| "(null)".to_owned(), |v| v.to_string_lossy().into_owned());
    if let Some(subject) = o.subject.clone() {
        if o.involpath.is_none() {
            o.involpath = Some(tmpstr(
                g,
                r,
                format!("{sd}/{subject}/mri/brain.finalsurfs.mgz"),
            )?);
        }
        if o.wmvolpath.is_none() {
            o.wmvolpath = Some(tmpstr(g, r, format!("{sd}/{subject}/mri/wm.mgz"))?);
        }
        if o.lhsurfpath.is_none() {
            o.lhsurfpath = Some(tmpstr(g, r, format!("{sd}/{subject}/surf/lh.orig"))?);
        }
        if o.rhsurfpath.is_none() {
            o.rhsurfpath = Some(tmpstr(g, r, format!("{sd}/{subject}/surf/rh.orig"))?);
        }
    }
    let fail = |r: &mut Run, m: &str| {
        let _ = writeln!(r.out, "ERROR: {m}");
        Err(Fatal::Exit(1))
    };
    if o.involpath.is_none() {
        return fail(r, "no input volume set");
    }
    if o.wmvolpath.is_none() {
        return fail(r, "no wm volume set");
    }
    if o.lhsurfpath.is_none() && o.rhsurfpath.is_none() && o.insurfpath.is_none() {
        return fail(r, "no surface set");
    }
    if o.lhsurfpath.is_some() && o.insurfpath.is_some() {
        return fail(r, "cannot spec lhsurf and insurf");
    }
    if o.rhsurfpath.is_some() && o.insurfpath.is_some() {
        return fail(r, "cannot spec rhsurf and insurf");
    }
    Ok(())
}

/// The working folder `cd` prints: FS-1601, a name of 2,000 bytes or more does not fit `main`'s
/// buffer and FreeSurfer prints what its stack held there; larmorx prints the whole name by
/// default and nothing in `reproduce`, noted.
fn cwd_line(g: &mut Globals, r: &Run) -> String {
    let cwd = system::cwd(r.dir).unwrap_or_default();
    if cwd.len() < CWD_ROOM {
        return cwd;
    }
    g.notices.add(
        &FS_1601,
        format!(
            "{NAME}: a working folder of {} bytes, 2,000 or more, does not fit FreeSurfer's buffer (it prints memory contents after cd)",
            cwd.len()
        ),
    );
    if g.notices.reproduce() {
        String::new()
    } else {
        cwd
    }
}

/// `MRISread(name)`, announced; a surface that does not read ends the program with status 1.
fn read_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    what: &str,
    name: &str,
) -> Result<Mris, Fatal> {
    let _ = writeln!(r.out, "Reading in {what} {name}");
    let env = r.env.clone();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    match readwrite::read(g, sg, &mut io, r.dir, name, true)? {
        Some(m) => Ok(m),
        None => Err(Fatal::Exit(1)),
    }
}

/// `AutoDetGWStats::Write(fname)`: the statistics into `fname` (`fopen(fname, "w")`). FS-1603: a
/// file that cannot be opened is passed over by FreeSurfer, which ends with status 0; by default
/// `ERROR: could not open <file> for writing: <reason>` on standard error and status 1.
fn write_stats(
    g: &mut Globals,
    r: &mut Run,
    adgws: &AutoDetGwStats,
    fname: &str,
) -> Result<(), Fatal> {
    let opened = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(resolve(r.dir, fname));
    match opened {
        Ok(mut f) => {
            let _ = f.write_all(adgws.print().as_bytes());
            Ok(())
        }
        Err(e) => {
            g.notices.add(
                &FS_1603,
                format!(
                    "{NAME}: the output {fname} cannot be opened: FreeSurfer writes nothing and ends with status 0"
                ),
            );
            if g.notices.reproduce() {
                return Ok(());
            }
            let why = log::errno_of(&e).map_or_else(|| e.to_string(), log::strerror);
            let _ = writeln!(r.err, "ERROR: could not open {fname} for writing: {why}");
            Err(Fatal::Exit(1))
        }
    }
}

/// The volumes and surfaces at the program's end: FreeSurfer ends with `exit(0)` without freeing
/// them, and the port leaves their release to the process's end as well (a surface's many small
/// allocations take time to release).
fn leave<T>(x: T) {
    std::mem::forget(x);
}

/// `mris_autodet_gwstats`' `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let env0 = r.env.clone();
    let (nargs, left) = handle_version_option(g, &env0, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let cmdline2 = argv2cmdline(&left);
    let cwd = cwd_line(g, r);
    g.progname = left[0].clone();
    diag_init(g, &env0, r.out);
    g.gdiag |= DIAG_SHOW;
    let args = &left[1..];
    if args.is_empty() {
        print_usage(r.out);
        return Err(Fatal::Exit(1));
    }
    let mut o = Options::default();
    parse_commandline(g, r, &mut o, args)?;
    check_options(g, r, &mut o)?;
    if o.checkoptsonly {
        return Ok(());
    }

    let sd = r
        .env
        .get("SUBJECTS_DIR")
        .map_or_else(|| "(null)".to_owned(), |v| v.to_string_lossy().into_owned());
    let _ = write!(
        r.out,
        "{}\n\ncd {cwd}\nsetenv SUBJECTS_DIR {sd}\n{cmdline2}\n\n",
        get_version()
    );
    r.flushed = r.out.len();

    let involpath = o.involpath.clone().expect("checked");
    let wmvolpath = o.wmvolpath.clone().expect("checked");
    let env = r.env.clone();
    let _ = writeln!(r.out, "Reading in intensity volume {involpath}");
    let Some(mut t1) = mri_read_volume(g, r.out, r.err, &env, r.dir, &involpath)? else {
        return Err(Fatal::Exit(1));
    };
    let _ = writeln!(r.out, "Reading in wm volume {wmvolpath}");
    let Some(wm) = mri_read_volume(g, r.out, r.err, &env, r.dir, &wmvolpath)? else {
        return Err(Fatal::Exit(1));
    };

    let mut sg = SurfGlobals::default();
    let mut adgws = std::mem::take(&mut o.adgws);
    let mut lh = None;
    let mut rh = None;
    let mut one = None;
    if let Some(name) = o.lhsurfpath.clone() {
        lh = Some(read_surface(g, &mut sg, r, "lhsurf", &name)?);
        adgws.hemicode = 1;
    }
    if let Some(name) = o.rhsurfpath.clone() {
        rh = Some(read_surface(g, &mut sg, r, "rhsurf", &name)?);
        adgws.hemicode = 2;
    }
    if let Some(name) = o.insurfpath.clone() {
        one = Some(read_surface(g, &mut sg, r, "surf", &name)?);
        adgws.hemicode = o.hemicode;
    }

    {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: &env,
        };
        let surfaces = match one.as_mut() {
            Some(m) => AdSurfaces::One(m),
            None => AdSurfaces::Hemis(lh.as_mut(), rh.as_mut()),
        };
        adgws.auto_detect_stats(g, &mut sg, &mut io, &mut t1, &wm, surfaces)?;
    }
    let outfile = o.outfile.clone().expect("checked");
    write_stats(g, r, &adgws, &outfile)?;

    let peak = get_vm_peak(g);
    let _ = writeln!(r.out, "#VMPC# mris_autodet_gwstats VmPeak  {peak}");
    let _ = writeln!(r.out, "mris_autodet_gwstats done");
    leave((t1, wm, lh, rh, one));
    Ok(())
}
