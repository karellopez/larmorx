// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_fwhm`'s command line (`mri_fwhm.cpp` 750-1050): the options ([`parse`]; their names in any
//! case, `--sum2` alone as written), the checks ([`check`]), the usage and help, the report of the
//! run ([`dump`]: `--debug` and `--sum`).
//!
//! A number that does not read leaves its setting as it was (`sscanf`). `--fwhm` also sets the
//! deviation (`fwhm / sqrt(log(256))`), `--gstd` the width. `--g2 <w> <fwhm>` sets the mixture of two
//! Gaussians on the three axes, `--g2c`, `--g2r`, `--g2s` on one. `--soap <in> <mask> <n> <out>` runs
//! the soap bubble at once and ends the program (FS-2230: a volume that does not read).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::FS_2230;
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_single_dash};
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::romp::MAX_FS_THREADS;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::version::{get_version, ver_cur_time_stamp, ver_user};
use larmorx_freesurfer_filter::blur::Along;
use larmorx_freesurfer_filter::conv::Smni;
use larmorx_freesurfer_filter::norm::mri_soap_bubble;
use larmorx_freesurfer_io::identify::{MRI_ANALYZE_FILE, MRI_VOLUME_TYPE_UNKNOWN};
use larmorx_freesurfer_io::matfile::matlab_read;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, Mri};
use larmorx_freesurfer_volume::arith::Pair;

use super::main::NAME;
use crate::cmdline::{scan_d, scan_f, scan_lf};
use crate::program::Run;

/// `print_usage`'s text after its first line, and `print_help`'s after the usage.
const USAGE: &str = include_str!("usage.txt");
const HELP: &str = include_str!("help.txt");

/// `sqrt(log(256.0))`: a Gaussian's full width at half maximum over its standard deviation.
pub fn width_of_std() -> f64 {
    larmorx_core::math::log(256.0).sqrt()
}

/// The settings (the file-scope variables of `mri_fwhm.cpp`).
#[derive(Default)]
pub struct Options {
    pub debug: bool,
    pub checkoptsonly: bool,
    pub inpath: Option<String>,
    pub outpath: Option<String>,
    pub sumfile: Option<String>,
    pub datfile: Option<String>,
    pub invals_type: i32,
    pub maskpath: Option<String>,
    pub maskinv: bool,
    pub maskthresh: f64,
    pub outmaskpath: Option<String>,
    pub ar1path: Option<String>,
    pub infwhm: f64,
    pub ingstd: f64,
    /// `--fwhmc`, `--fwhmr`, `--fwhms` and their deviations.
    pub infwhm3: [f64; 3],
    pub ingstd3: [f64; 3],
    pub infwhmf: f64,
    pub ingstdf: f64,
    pub tofwhmfile: Option<String>,
    pub tofwhm: f64,
    pub togstd: f64,
    pub tofwhmtol: f64,
    pub tofwhmnitersmax: i32,
    pub synth: bool,
    pub nframes: i32,
    pub synth_seed: i32,
    pub seed_given: bool,
    pub xfile: Option<String>,
    pub x: Option<Matrix>,
    pub detrend_order: i32,
    pub save_detrended: bool,
    pub save_unmasked: bool,
    pub automask: bool,
    pub automaskthresh: f64,
    pub nerode: i32,
    pub smooth_only: bool,
    pub nframesmin: i32,
    pub sqr: bool,
    pub median: Option<i32>,
    pub sum2file: Option<String>,
    pub arn: Option<(i32, String)>,
    pub ar2: bool,
    pub tr: Option<f64>,
    /// `--mb-rad`, `--mb-tan`: the offset and the slope.
    pub mb: [Option<(f64, f64)>; 2],
    pub inorm: bool,
    pub ar1redfile: Option<String>,
    pub fwhmvolfile: Option<String>,
    pub fwhmvolmnfile: Option<String>,
    pub fwhmdatfile: Option<String>,
    pub mix: Smni,
}

/// `mb2drad`'s and `mb2dtan`'s places in [`Options::mb`], in the program's order.
pub const BLURS: [Along; 2] = [Along::Radius, Along::Circle];

/// What the program knows of its run, for the report.
pub struct RunInfo {
    pub cwd: String,
    pub cmdline: String,
}

/// `print_usage()`.
fn print_usage(r: &mut Run) {
    let _ = write!(r.out, "USAGE: {NAME}\n{USAGE}{}\n\n", get_version());
    let _ = r.out.flush();
}

/// `usage_exit()`: status 1.
pub fn usage_exit(r: &mut Run) -> Fatal {
    print_usage(r);
    Fatal::Exit(1)
}

/// `--soap <in> <mask> <n> <out>`: the voxels outside the mask filled from those in it, then `exit(0)`.
fn soap(g: &mut Globals, r: &mut Run, v: &[String]) -> Result<Fatal, Fatal> {
    let read = |g: &mut Globals, r: &mut Run, name: &str| -> Result<Option<Mri>, Fatal> {
        mri_read_volume(g, r.out, r.err, r.env, r.dir, name)
    };
    let src = read(g, r, &v[0])?;
    let mask = read(g, r, &v[1])?;
    // (a count that does not read is never written: 0)
    let niter = scan_d(g, &v[2]).unwrap_or(0);
    let (Some(src), Some(mask)) = (src, mask) else {
        g.notices.add(
            &FS_2230,
            "mri_fwhm --soap with a volume it could not read: FreeSurfer goes on without it and crashes",
        );
        return Err(if g.notices.reproduce() {
            r.crash()
        } else {
            Fatal::Exit(1)
        });
    };
    let res = mri_soap_bubble(g, r.out, r.err, Pair::New(&src), &mask, niter, 0.01f32)?;
    let Some(mut res) = res.into_new() else {
        return Err(Fatal::Exit(1));
    };
    let st = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        &mut res,
        &v[3],
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    Ok(Fatal::Exit(super::main::written(g, st, &v[3])))
}

/// `parse_commandline(argc, argv)`.
pub fn parse(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<Options, Fatal> {
    let mut o = Options {
        invals_type: MRI_VOLUME_TYPE_UNKNOWN,
        maskthresh: 0.5,
        tofwhmtol: 0.5,
        tofwhmnitersmax: 20,
        nframes: -1,
        synth_seed: -1,
        detrend_order: -1,
        automaskthresh: 0.1,
        nframesmin: 10,
        ..Options::default()
    };
    let width = width_of_std();
    let mut i = 0;
    while i < args.len() {
        let option = args[i].as_str();
        let left = args.len() - i;
        if o.debug {
            let _ = writeln!(r.out, "{left} {option}");
        }
        let v = &args[i + 1..];
        let name = option.to_ascii_lowercase();
        let need = |r: &mut Run, n: usize| -> Result<(), Fatal> {
            if v.len() < n {
                return Err(cmd_arg_n_err(r.err, option, n as i32));
            }
            Ok(())
        };
        // the options that take one value
        let set_lf = |g: &mut Globals, x: &mut f64| -> f64 {
            if let Some(n) = scan_lf(g, &v[0]) {
                *x = n;
            }
            *x
        };
        let mut used = 0;
        match name.as_str() {
            "--help" => {
                print_usage(r);
                let _ = write!(r.out, "{HELP}");
                return Err(Fatal::Exit(1));
            }
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                return Err(Fatal::Exit(1));
            }
            "--debug" => o.debug = true,
            "--checkopts" => o.checkoptsonly = true,
            "--nocheckopts" => o.checkoptsonly = false,
            "--synth" => o.synth = true,
            "--nosynth" => o.synth = false,
            "--mask-inv" => o.maskinv = true,
            "--save-detrended" => o.save_detrended = true,
            "--save-unmasked" => o.save_unmasked = true,
            "--smooth-only" | "--so" => o.smooth_only = true,
            "--sqr" => o.sqr = true,
            "--ispm" => o.invals_type = MRI_ANALYZE_FILE,
            "--ar2" => o.ar2 = true,
            "--gdiag" => g.gdiag_no = 1,
            "--inorm" => o.inorm = true,
            "--mb-rad" | "--mb-tan" => {
                need(r, 2)?;
                let mut mb = (0.0, 0.0);
                if let Some(n) = scan_lf(g, &v[0]) {
                    mb.0 = n;
                }
                if let Some(n) = scan_lf(g, &v[1]) {
                    mb.1 = n;
                }
                o.mb[usize::from(name == "--mb-tan")] = Some(mb);
                used = 2;
            }
            "--g2" | "--g2c" | "--g2r" | "--g2s" => {
                need(r, 2)?;
                let m = &mut o.mix;
                let (w, s) = match name.as_str() {
                    "--g2r" => (&mut m.rw1, &mut m.rstd2),
                    "--g2s" => (&mut m.sw1, &mut m.sstd2),
                    _ => (&mut m.cw1, &mut m.cstd2),
                };
                if let Some(n) = scan_f(g, &v[0]) {
                    *w = n;
                }
                if *w > 1.0 {
                    let _ = writeln!(r.out, "ERROR: g2 w1 = {} > 1", cfmt::g(f64::from(*w), 6));
                    return Err(Fatal::Exit(1));
                }
                if let Some(n) = scan_f(g, &v[1]) {
                    *s = n;
                }
                *s = (f64::from(*s) / width) as f32;
                if name == "--g2" {
                    (m.rw1, m.sw1) = (m.cw1, m.cw1);
                    (m.rstd2, m.sstd2) = (m.cstd2, m.cstd2);
                }
                used = 2;
            }
            "--arn" => {
                need(r, 2)?;
                let lags = scan_d(g, &v[0]).unwrap_or(o.arn.as_ref().map_or(0, |a| a.0));
                o.arn = Some((lags, v[1].clone()));
                used = 2;
            }
            "--soap" => {
                need(r, 4)?;
                return Err(soap(g, r, v)?);
            }
            _ => {
                let text = |s: &mut Option<String>| *s = Some(v[0].clone());
                if !one_value(&name) && option != "--sum2" {
                    let _ = writeln!(r.err, "ERROR: Option {option} unknown");
                    if cmd_single_dash(option) {
                        let _ = writeln!(r.err, "       Did you really mean -{option} ?");
                    }
                    return Err(Fatal::Exit(-1));
                }
                need(r, 1)?;
                used = 1;
                match name.as_str() {
                    "--i" => text(&mut o.inpath),
                    "--mask" => text(&mut o.maskpath),
                    "--mask-thresh" => {
                        set_lf(g, &mut o.maskthresh);
                    }
                    "--auto-mask" => {
                        set_lf(g, &mut o.automaskthresh);
                        o.automask = true;
                    }
                    "--out-mask" => text(&mut o.outmaskpath),
                    "--sum" => text(&mut o.sumfile),
                    "--dat" => text(&mut o.datfile),
                    "--fwhm" => o.ingstd = set_lf(g, &mut o.infwhm) / width,
                    "--gstd" => o.infwhm = set_lf(g, &mut o.ingstd) * width,
                    "--fwhmc" => o.ingstd3[0] = set_lf(g, &mut o.infwhm3[0]) / width,
                    "--fwhmr" => o.ingstd3[1] = set_lf(g, &mut o.infwhm3[1]) / width,
                    "--fwhms" => o.ingstd3[2] = set_lf(g, &mut o.infwhm3[2]) / width,
                    "--fwhmf" => o.ingstdf = set_lf(g, &mut o.infwhmf) / width,
                    "--median" => o.median = Some(scan_d(g, &v[0]).or(o.median).unwrap_or(0)),
                    "--to-fwhm" => {
                        set_lf(g, &mut o.tofwhm);
                    }
                    "--to-gstd" => {
                        o.tofwhm = set_lf(g, &mut o.togstd) * width;
                    }
                    "--to-fwhm-tol" => {
                        set_lf(g, &mut o.tofwhmtol);
                    }
                    "--to-fwhm-nmax" => {
                        o.tofwhmnitersmax = scan_d(g, &v[0]).unwrap_or(o.tofwhmnitersmax);
                    }
                    "--to-fwhm-file" => text(&mut o.tofwhmfile),
                    "--nerode" => o.nerode = scan_d(g, &v[0]).unwrap_or(o.nerode),
                    "--nframesmin" => o.nframesmin = scan_d(g, &v[0]).unwrap_or(o.nframesmin),
                    "--synth-frames" => {
                        o.nframes = scan_d(g, &v[0]).unwrap_or(o.nframes);
                        o.synth = true;
                    }
                    "--seed" => {
                        o.synth_seed = scan_d(g, &v[0]).unwrap_or(o.synth_seed);
                        o.seed_given = true;
                        o.synth = true;
                    }
                    "--tr" => {
                        let mut t = o.tr.unwrap_or(0.0);
                        set_lf(g, &mut t);
                        o.tr = Some(t);
                    }
                    "--o" => text(&mut o.outpath),
                    "--ar1" => text(&mut o.ar1path),
                    "--ar1red" => text(&mut o.ar1redfile),
                    "--fwhmvol" => text(&mut o.fwhmvolfile),
                    "--fwhmvolmn" => text(&mut o.fwhmvolmnfile),
                    "--fwhmdat" => text(&mut o.fwhmdatfile),
                    "--sum2" => text(&mut o.sum2file),
                    "--x" => {
                        text(&mut o.xfile);
                        o.x = matlab_read(g, r.out, r.err, r.dir, &v[0])?;
                        if o.x.is_none() {
                            let _ = writeln!(r.out, "ERROR: reading {}", v[0]);
                            return Err(Fatal::Exit(1));
                        }
                    }
                    "--detrend" => {
                        o.detrend_order = scan_d(g, &v[0]).unwrap_or(o.detrend_order);
                        if o.detrend_order > 2 {
                            let _ = writeln!(r.out, "ERROR: cannot have detrending order > 2");
                            return Err(Fatal::Exit(1));
                        }
                    }
                    "--in_nspmzeropad" => {
                        g.n_zero_pad_input = scan_d(g, &v[0]).unwrap_or(g.n_zero_pad_input);
                        o.invals_type = MRI_ANALYZE_FILE;
                    }
                    _ => {
                        // --threads, --nthreads: `omp_set_num_threads(n)` (OpenMP takes 1 below 1)
                        let n = scan_d(g, &v[0]).unwrap_or(1);
                        g.threads = usize::try_from(n).unwrap_or(1).clamp(1, MAX_FS_THREADS);
                    }
                }
            }
        }
        i += 1 + used;
    }
    Ok(o)
}

/// Whether the option (in small letters) takes one value (`--sum2` is known only as written).
fn one_value(name: &str) -> bool {
    const ONE: [&str; 35] = [
        "--i",
        "--mask",
        "--mask-thresh",
        "--auto-mask",
        "--out-mask",
        "--sum",
        "--dat",
        "--fwhm",
        "--gstd",
        "--fwhmc",
        "--fwhmr",
        "--fwhms",
        "--fwhmf",
        "--median",
        "--to-fwhm",
        "--to-gstd",
        "--to-fwhm-tol",
        "--to-fwhm-nmax",
        "--to-fwhm-file",
        "--nerode",
        "--nframesmin",
        "--synth-frames",
        "--seed",
        "--tr",
        "--o",
        "--ar1",
        "--ar1red",
        "--fwhmvol",
        "--fwhmvolmn",
        "--fwhmdat",
        "--x",
        "--detrend",
        "--in_nspmzeropad",
        "--threads",
        "--nthreads",
    ];
    ONE.contains(&name)
}

/// `check_options()`: what cannot go together (status 1), and the mean removed when nothing else is
/// asked for.
pub fn check(r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    let error = if o.inpath.is_none() && !o.synth {
        "need to specify --in or --synth"
    } else if o.xfile.is_some() && o.detrend_order >= 0 {
        "cannot use --X and --detrend"
    } else if o.maskpath.is_some() && o.automask {
        "cannot use --mask and --auto-mask"
    } else if o.outmaskpath.is_some() && o.maskpath.is_none() && !o.automask {
        "cannot use --outmask without --mask or --auto-mask"
    } else {
        if o.xfile.is_none() && o.detrend_order < 0 {
            o.detrend_order = 0;
        }
        return Ok(());
    };
    let _ = writeln!(r.out, "ERROR: {error}");
    Err(Fatal::Exit(1))
}

/// What `--to-fwhm` found, for the report.
#[derive(Clone, Copy, Default)]
pub struct Found {
    pub byfwhm: f64,
    pub tofwhmact: f64,
    pub niters: i32,
}

/// `dump_options(fp)`'s text; `mask`: whether the program has a mask by then.
pub fn dump(
    g: &mut Globals,
    r: &Run,
    o: &Options,
    info: &RunInfo,
    f: &Found,
    mask: bool,
) -> String {
    let lf = |x: f64| fmt_f(x, 0, 6);
    let g6 = |x: f64| cfmt::g(x, 6);
    let uts = system::uname(r.env);
    let (sysname, host, machine) =
        uts.map_or_else(Default::default, |u| (u.sysname, u.nodename, u.machine));
    let home = r
        .env
        .get("FREESURFER_HOME")
        .map_or_else(|| "(null)".to_owned(), |h| h.to_string_lossy().into_owned());
    let stamp = ver_cur_time_stamp(g, r.env);
    let user = ver_user(g, r.env);
    let mut t = format!(
        "\n{}\n{NAME}\nFREESURFER_HOME {home}\ncwd       {}\ncmdline   {}\ntimestamp {stamp}\nsysname   {sysname}\nhostname  {host}\nmachine   {machine}\nuser      {user}\n",
        get_version(),
        info.cwd,
        info.cmdline
    );
    let mut line = |s: String| {
        t.push_str(&s);
        t.push('\n');
    };
    line(format!(
        "input  {}",
        o.inpath.as_deref().unwrap_or("(null)")
    ));
    line(format!("synth {}", i32::from(o.synth)));
    if let Some(x) = &o.xfile {
        line(format!("xfile {x}"));
    }
    if o.detrend_order >= 0 {
        line(format!("detrend {}", o.detrend_order));
    }
    line(format!("infwhm {}", lf(o.infwhm)));
    line(format!("ingstd {}", lf(o.ingstd)));
    line(format!("tofwhm {}", lf(o.tofwhm)));
    if o.tofwhm > 0.0 {
        line(format!("byfwhm-tofwhm     {}", lf(f.byfwhm)));
        line(format!("tofwhm-tol        {}", lf(o.tofwhmtol)));
        line(format!("tofwhm-niters     {}", f.niters));
        line(format!("tofwhm-niters-max {}", o.tofwhmnitersmax));
    }
    if let Some(m) = &o.maskpath {
        line(format!("mask  {m}"));
    }
    if o.automask {
        line(format!("automaskthresh {}", g6(o.automaskthresh)));
    }
    if mask {
        line(format!("maskthresh {}", g6(o.maskthresh)));
        line(format!("maskinv {}", i32::from(o.maskinv)));
        line(format!("nerode  {}", o.nerode));
    }
    if let Some(m) = &o.outmaskpath {
        line(format!("outmask  {m}"));
        line(format!("SaveDetrended  {}", i32::from(o.save_detrended)));
        line(format!("SaveUnmasked   {}", i32::from(o.save_unmasked)));
    }
    if o.synth {
        line(format!("synth-frames {}", o.nframes));
        line(format!("seed  {}", o.synth_seed));
    }
    if let Some(p) = &o.outpath {
        line(format!("out  {p}"));
    }
    t
}
