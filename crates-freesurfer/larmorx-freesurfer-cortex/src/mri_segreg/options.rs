// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_segreg`'s command line (`mri_segreg/mri_segreg.cpp` 1010-1830: `parse_commandline`,
//! `print_usage`, `print_help`, `check_options`, `dump_options`): the options in the order the program
//! compares them; the files some of them read at once (the registration, the masks, a label, a
//! contrast to aim at, the shift map's registration); the settings' checks and their report.

use std::io::Write;

use larmorx_core::defects::{FS_1925, FS_1926, FS_1927, FS_1937, FS_2053};
use larmorx_core::drand48::Drand48;
use larmorx_freesurfer_core::cmdargs::cmd_nth_is_arg;
use larmorx_freesurfer_core::cscan::{Bytes, Call};
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::matrix_ops::{matrix_identity, matrix_print};
use larmorx_freesurfer_core::pdf::{FIXED_SEED, pdf_tod_seed};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::version::{argv2cmdline, get_version, ver_user};
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::label::{Label, label_read};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_io::registerio::{Register, regio_read_register};
use larmorx_freesurfer_mri::lta::Lta;
use larmorx_freesurfer_mri::mri::mri_interp_code;
use larmorx_freesurfer_mri::mri::{Mri, SAMPLE_NEAREST, SAMPLE_SINC, SAMPLE_TRILINEAR};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::surfsmooth::fwhm_per_std;
use larmorx_freesurfer_volume::ltawrite::lta_read;
use larmorx_freesurfer_volume::rotmat::mri_angles2rot_mat;
use larmorx_freesurfer_volumes::mri_segstats::main::RegLta;

use super::cost::vertex_cost;
use super::main::{NAME, crashed_file, stop};
use crate::program::Run;

/// `print_usage`'s text.
const USAGE: &str = include_str!("usage.txt");
const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// How a surface is moved to its white-matter or grey-matter side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Proj {
    /// A part of the thickness (`--gm-proj-frac`, `--wm-proj-frac`).
    Frac,
    /// Millimetres (`--gm-proj-abs`, `--wm-proj-abs`).
    Abs,
}

/// The settings (the program's globals), with the files read while the command line is.
pub struct Options {
    pub debug: bool,
    pub movvol: Option<String>,
    pub regfile: Option<String>,
    pub outreg: Option<String>,
    pub sumfile: Option<String>,
    pub curreg: Option<String>,
    pub interpmethod: String,
    pub interp: i32,
    pub sinchw: i32,
    /// `R0`.
    pub r0: Option<Matrix>,
    pub sd: Option<String>,
    /// `--sd` was given.
    pub sd_option: bool,
    pub subject: Option<String>,
    pub intensity: f32,
    pub outfile: Option<String>,
    pub frame: i32,
    pub mid_frame: bool,
    pub seed: i32,
    pub noise: Option<f64>,
    pub noise_std: f64,
    pub profile: bool,
    pub n1dmin: i32,
    pub nmax: i32,
    pub tol: f64,
    pub tol1d: f64,
    pub lh_mask: Option<Mri>,
    pub rh_mask: Option<Mri>,
    pub use_mask: bool,
    pub label: Option<Label>,
    /// `PenaltySign`, `PenaltySlope`, `PenaltyCenter`.
    pub penalty: (i32, f64, f64),
    pub preopt_1d: bool,
    pub brute: bool,
    /// `PreOptMin`, `PreOptMax`, `PreOptDelta`; the same for the translations, `None` when they have none.
    pub preopt: (f64, f64, f64),
    pub preopt_trans: Option<(f64, f64, f64)>,
    /// `--brute` was given (else `--brute_trans` alone).
    pub brute_angles: bool,
    pub preopt_dim: i32,
    pub preopt_file: Option<String>,
    pub preopt_only: bool,
    pub surfcost: Option<String>,
    pub surfcon: Option<String>,
    pub surfcost0: Option<String>,
    pub surfcostdiff: Option<String>,
    pub init_surf_cost_only: bool,
    pub targ_con: [Option<Mri>; 2],
    pub use_lh: bool,
    pub use_rh: bool,
    pub rot: Option<Matrix>,
    pub trans: Option<Matrix>,
    pub scale: Option<Matrix>,
    pub shear: Option<Matrix>,
    pub angles: [f64; 3],
    pub xyztrans: [f64; 3],
    pub trans_rand: f64,
    pub rot_rand: f64,
    pub mincost: Option<String>,
    pub initcost: Option<String>,
    pub rms: Option<String>,
    pub param: Option<String>,
    pub relcost: Option<String>,
    pub cost_eval: Option<String>,
    /// `fwhm` and its standard deviation (`DoSmooth`).
    pub smooth: Option<(f64, f64)>,
    pub nsub: i32,
    pub nsub_brute: i32,
    pub gm: Proj,
    pub wm: Proj,
    pub gm_frac: f64,
    pub wm_frac: f64,
    pub gm_abs: f64,
    pub wm_abs: f64,
    pub regheader: bool,
    pub abs: bool,
    pub use_cortex_label: bool,
    pub vsm: Option<String>,
    pub pedir: i32,
    pub vsm_scale: Option<f64>,
    pub vsm_lta: Option<Lta>,
    pub surf: Option<String>,
    pub dof: i32,
    pub exclude_zeros: bool,
    pub targvol: Option<String>,
    /// FreeSurfer crashes at its first evaluation (`reproduce`).
    pub crash: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            debug: false,
            movvol: None,
            regfile: None,
            outreg: None,
            sumfile: None,
            curreg: None,
            interpmethod: "trilinear".to_owned(),
            interp: SAMPLE_TRILINEAR,
            sinchw: 0,
            r0: None,
            sd: None,
            sd_option: false,
            subject: None,
            intensity: 1.0,
            outfile: None,
            frame: 0,
            mid_frame: false,
            seed: -1,
            noise: None,
            noise_std: 0.0,
            profile: false,
            n1dmin: 3,
            nmax: 36,
            tol: 1e-8,
            tol1d: 1e-8,
            lh_mask: None,
            rh_mask: None,
            use_mask: false,
            label: None,
            penalty: (-1, 0.5, 0.0),
            preopt_1d: false,
            brute: false,
            preopt: (0.0, 0.0, 0.0),
            preopt_trans: None,
            brute_angles: false,
            preopt_dim: 2,
            preopt_file: None,
            preopt_only: false,
            surfcost: None,
            surfcon: None,
            surfcost0: None,
            surfcostdiff: None,
            init_surf_cost_only: false,
            targ_con: [None, None],
            use_lh: true,
            use_rh: true,
            rot: None,
            trans: None,
            scale: None,
            shear: None,
            angles: [0.0; 3],
            xyztrans: [0.0; 3],
            trans_rand: 0.0,
            rot_rand: 0.0,
            mincost: None,
            initcost: None,
            rms: None,
            param: None,
            relcost: None,
            cost_eval: None,
            smooth: None,
            nsub: 1,
            nsub_brute: 100,
            gm: Proj::Frac,
            wm: Proj::Abs,
            gm_frac: 0.5,
            wm_frac: 0.5,
            gm_abs: 2.0,
            wm_abs: 2.0,
            regheader: false,
            abs: false,
            use_cortex_label: true,
            vsm: None,
            pedir: 2,
            vsm_scale: None,
            vsm_lta: None,
            surf: Some("white".to_owned()),
            dof: 6,
            exclude_zeros: true,
            targvol: None,
            crash: false,
        }
    }
}

/// A text that may be missing, as `%s` prints it.
pub fn text(o: &Option<String>) -> &str {
    o.as_deref().unwrap_or("(null)")
}

/// `usage_exit()`.
pub fn usage_exit(r: &mut Run) -> Fatal {
    let _ = r.out.write_all(USAGE.as_bytes());
    Fatal::Exit(1)
}

/// `sscanf(text, "%d", &x)`: `x` unchanged when the text starts with no number.
fn scan_d(g: &mut Globals, text: &str, x: &mut i32) {
    if let Some(n) = Call::new().i32(&mut Bytes::new(text.as_bytes()), &mut g.errno) {
        *x = n;
    }
}

/// `sscanf(text, "%lf", &x)`.
fn scan_lf(g: &mut Globals, text: &str, x: &mut f64) {
    if let Some(n) = Call::new().f64(&mut Bytes::new(text.as_bytes()), &mut g.errno) {
        *x = n;
    }
}

/// `argnerr(option, n)`: status 255.
fn argnerr(r: &mut Run, option: &str, n: usize) -> Fatal {
    let s = if n == 1 { "" } else { "s" };
    let _ = writeln!(r.err, "ERROR: {option} flag needs {n} argument{s}");
    Fatal::Exit(255)
}

/// `MRIread`: a file that does not read ends the program (status 1).
pub fn read_volume(g: &mut Globals, r: &mut Run, name: &str) -> Result<Mri, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)?.ok_or(Fatal::Exit(1))
}

/// The words FreeSurfer reads after `handleVersionOption`: each version word it took out leaves the last
/// word once more at the end, as the program does not shorten its count of them (FS-1927).
fn words_with_repeats(argv: &[String]) -> Vec<String> {
    let mut v = argv.to_vec();
    let n = v.len();
    let mut taken = 0;
    for k in 1..n {
        let w = v[k].as_str();
        if w.starts_with("--version")
            || w.starts_with("-version")
            || w == "--all-info"
            || w == "-all-info"
        {
            taken += 1;
            for j in k..(n - taken).max(k) {
                v[j] = v[j + 1].clone();
            }
        }
    }
    v
}

/// The arguments the program reads (`argv[1]` first): `left`, what `handleVersionOption` left of
/// `argv` after taking `nargs` out.
pub fn arguments(g: &mut Globals, argv: &[String], left: &[String], nargs: usize) -> Vec<String> {
    if nargs == 0 {
        return left[1..].to_vec();
    }
    g.notices.add(
        &FS_1927,
        format!("{NAME}: a version option among others: FreeSurfer reads the last word once more"),
    );
    if g.notices.reproduce() {
        words_with_repeats(argv)[1..].to_vec()
    } else {
        left[1..].to_vec()
    }
}

/// The generator's seed before the options are read. FS-1925: FreeSurfer seeds it from the clock then and
/// never again, so that `--seed` changes only what is printed; by default `--seed` is the seed.
pub fn seed(g: &mut Globals, args: &[String]) -> i32 {
    let is = |a: &str, names: &[&str]| names.iter().any(|n| a.eq_ignore_ascii_case(n));
    let drawn = args
        .iter()
        .any(|a| is(a, &["--rot-rand", "--trans-rand", "--noise"]));
    let given = args
        .iter()
        .rposition(|a| is(a, &["--seed"]))
        .filter(|&k| k + 1 < args.len());
    if drawn && given.is_some() {
        g.notices.add(
            &FS_1925,
            format!("{NAME}: --seed: FreeSurfer takes its random numbers from the clock's seed all the same"),
        );
    }
    let mut seed = if drawn && (g.notices.reproduce() || given.is_none()) {
        pdf_tod_seed(g) as i32
    } else if g.notices.reproduce() {
        // (the clock's, printed and never used: nothing to say)
        pdf_tod_seed(&mut Globals::new(g.mode())) as i32
    } else {
        FIXED_SEED as i32
    };
    let shown = seed;
    if let Some(k) = given
        && !g.notices.reproduce()
    {
        scan_d(g, &args[k + 1], &mut seed);
    }
    g.drand48 = Drand48::seeded(i64::from(seed));
    shown
}

/// `2 (drand48() - 0.5) x`.
fn draw(g: &mut Globals, x: f64) -> f64 {
    2.0 * (g.drand48.drand48() - 0.5) * x
}

/// A 4 x 4 identity with the elements (row, column, value) set.
pub fn matrix_with(g: &mut Globals, r: &mut Io, at: &[(i32, i32, f64)]) -> Result<Matrix, Fatal> {
    let mut m = matrix_identity(g, r.out, r.err, 4, None)?.unwrap_new();
    for &(row, col, v) in at {
        m.set_relt(row, col, v as f32);
    }
    Ok(m)
}

/// An option that takes no value but whose next word FreeSurfer leaves out (FS-1926): the words to pass. By
/// default a word that is itself an option is read.
fn swallows(g: &mut Globals, option: &str, rest: &[String]) -> usize {
    match rest.first() {
        Some(w) if w.starts_with("--") => {
            g.notices.add(
                &FS_1926,
                format!("{NAME}: {option} takes no value, but FreeSurfer leaves out the word after it, {w}"),
            );
            usize::from(g.notices.reproduce())
        }
        _ => 1,
    }
}

/// `parse_commandline(argc, argv)`.
#[allow(clippy::too_many_lines)]
pub fn parse(g: &mut Globals, r: &mut Run, args: &[String], seed: i32) -> Result<Options, Fatal> {
    let mut o = Options {
        seed,
        ..Options::default()
    };
    let mut at = 0;
    while at < args.len() {
        let option = args[at].as_str();
        if o.debug {
            let _ = writeln!(r.out, "{} {option}", args.len() - at);
        }
        at += 1;
        let rest = &args[at..];
        let any_case = option.to_ascii_lowercase();
        let need = |r: &mut Run, n: usize| -> Result<(), Fatal> {
            if rest.len() < n {
                Err(argnerr(r, option, n))
            } else {
                Ok(())
            }
        };
        // one word kept
        let word = |r: &mut Run| -> Result<Option<String>, Fatal> {
            need(r, 1)?;
            Ok(Some(rest[0].clone()))
        };
        let mut used = 1;
        match any_case.as_str() {
            "--help" => {
                let _ = r.out.write_all(USAGE.as_bytes());
                let _ = write!(r.out, "\n{}\n\n", get_version());
                return Err(Fatal::Exit(1));
            }
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                let _ = r.out.flush();
                return Err(Fatal::Exit(1));
            }
            "--debug" => (o.debug, used) = (true, 0),
            "--profile" => (o.profile, used) = (true, 0),
            "--abs" => (o.abs, used) = (true, 0),
            "--no-abs" => (o.abs, used) = (false, 0),
            "--no-cortex-label" => (o.use_cortex_label, used) = (false, 0),
            "--brute_trans" => {
                need(r, 3)?;
                let mut t = o.preopt_trans.unwrap_or((0.0, 0.0, -1.0));
                scan_lf(g, &rest[0], &mut t.0);
                scan_lf(g, &rest[1], &mut t.1);
                scan_lf(g, &rest[2], &mut t.2);
                o.preopt_trans = Some(t);
                o.brute = true;
                used = 3;
            }
            "--brute" | "--1dpreopt" => {
                need(r, 3)?;
                scan_lf(g, &rest[0], &mut o.preopt.0);
                scan_lf(g, &rest[1], &mut o.preopt.1);
                scan_lf(g, &rest[2], &mut o.preopt.2);
                if any_case == "--brute" {
                    (o.brute, o.brute_angles) = (true, true);
                } else {
                    o.preopt_1d = true;
                }
                used = 3;
            }
            "--gm-proj-frac" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.gm_frac);
                o.gm = Proj::Frac;
            }
            "--wm-proj-frac" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.wm_frac);
                o.wm = Proj::Frac;
            }
            "--gm-proj-abs" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.gm_abs);
                o.gm = Proj::Abs;
            }
            "--wm-proj-abs" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.wm_abs);
                o.wm = Proj::Abs;
            }
            "--mid-frame" => (o.mid_frame, used) = (true, 0),
            "--no-mask" => (o.use_mask, used) = (false, 0),
            "--mask" => (o.use_mask, used) = (true, 0),
            "--exclude-zero-voxels" => (o.exclude_zeros, used) = (true, 0),
            "--include-zero-voxels" => (o.exclude_zeros, used) = (false, 0),
            "--lh-mask" => {
                need(r, 1)?;
                o.lh_mask = Some(read_volume(g, r, &rest[0])?);
                o.use_mask = true;
            }
            "--rh-mask" => {
                need(r, 1)?;
                o.rh_mask = Some(read_volume(g, r, &rest[0])?);
                o.use_mask = true;
            }
            "--sd" => {
                o.sd = word(r)?;
                o.sd_option = true;
                let _ = writeln!(r.out, "using {} as SUBJECTS_DIR", text(&o.sd));
            }
            "--label" => o.label = Some(read_label(g, r, option, rest)?),
            "--surf" => o.surf = surface(g, r, option, rest)?,
            "--lh-only" => (o.use_lh, o.use_rh, used) = (true, false, 0),
            "--rh-only" => (o.use_lh, o.use_rh, used) = (false, true, 0),
            "--surf-cost" => o.surfcost = word(r)?,
            "--surf-con" => o.surfcon = word(r)?,
            "--init-surf-cost" => o.surfcost0 = word(r)?,
            "--init-surf-cost-only" => {
                o.init_surf_cost_only = true;
                used = swallows(g, option, rest);
            }
            "--surf-cost-diff" => o.surfcostdiff = word(r)?,
            "--mov" => o.movvol = word(r)?,
            "--vsm" => {
                o.vsm = word(r)?;
                if cmd_nth_is_arg(rest, 1) {
                    scan_d(g, &rest[1], &mut o.pedir);
                    used = 2;
                }
            }
            "--vsm-scale" => {
                need(r, 1)?;
                let mut x = o.vsm_scale.unwrap_or(0.0);
                scan_lf(g, &rest[0], &mut x);
                o.vsm_scale = Some(x);
            }
            _ if option == "--vsm-pedir" => {
                need(r, 1)?;
                scan_d(g, &rest[0], &mut o.pedir);
            }
            _ if option == "--vsm-reg" => {
                need(r, 1)?;
                let env = r.env.clone();
                let mut io = GcaLtaIo { env: &env };
                let lta = lta_read(g, r.out, r.err, r.dir, &rest[0], &mut io)?;
                o.vsm_lta = Some(lta.ok_or(Fatal::Exit(1))?);
            }
            "--frame" => number(g, r, option, rest, &mut o.frame)?,
            "--dof" => number(g, r, option, rest, &mut o.dof)?,
            "--9" => (o.dof, used) = (9, 0),
            "--n1dmin" => number(g, r, option, rest, &mut o.n1dmin)?,
            "--preopt-file" => o.preopt_file = word(r)?,
            "--preopt-only" => (o.preopt_only, used) = (true, 0),
            "--preopt-dim" => number(g, r, option, rest, &mut o.preopt_dim)?,
            "--nsub" | "--subsamp" | "--skip" => number(g, r, option, rest, &mut o.nsub)?,
            "--subsamp-brute" => number(g, r, option, rest, &mut o.nsub_brute)?,
            "--nmax" => number(g, r, option, rest, &mut o.nmax)?,
            "--tol" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.tol);
            }
            "--tol1d" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.tol1d);
            }
            "--o" => o.outfile = word(r)?,
            "--cost-eval" => o.cost_eval = word(r)?,
            "--relcost" => o.relcost = word(r)?,
            "--init-reg" | "--reg" => {
                o.regfile = word(r)?;
                let mut reg = Register::default();
                let env = r.env.clone();
                let mut io = RegLta { env: &env };
                if regio_read_register(g, r.out, r.err, r.dir, &rest[0], &mut reg, &mut io)? != 0 {
                    return Err(Fatal::Exit(1));
                }
                o.subject = reg
                    .subject
                    .map(|s| String::from_utf8_lossy(&s).into_owned());
                o.intensity = reg.intensity;
                o.r0 = reg.r;
            }
            "--s" => o.subject = word(r)?,
            "--regheader" => {
                o.subject = word(r)?;
                o.regheader = true;
            }
            "--rot" => {
                need(r, 3)?;
                for (a, w) in o.angles.iter_mut().zip(rest) {
                    scan_lf(g, w, a);
                }
                for a in &mut o.angles {
                    *a *= DEGREE;
                }
                o.rot = Some(mri_angles2rot_mat(g, r.out, r.err, &o.angles)?);
                used = 3;
            }
            "--rot-rand" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.rot_rand);
                for a in &mut o.angles {
                    *a = draw(g, o.rot_rand) * DEGREE;
                }
                o.rot = Some(mri_angles2rot_mat(g, r.out, r.err, &o.angles)?);
            }
            "--trans" | "--trans-rand" => {
                if any_case == "--trans" {
                    need(r, 3)?;
                    for (a, w) in o.xyztrans.iter_mut().zip(rest) {
                        scan_lf(g, w, a);
                    }
                    used = 3;
                } else {
                    need(r, 1)?;
                    scan_lf(g, &rest[0], &mut o.trans_rand);
                    for a in &mut o.xyztrans {
                        *a = draw(g, o.trans_rand);
                    }
                }
                let [x, y, z] = o.xyztrans;
                o.trans = Some(matrix_with(
                    g,
                    &mut r.io(),
                    &[(1, 4, x), (2, 4, y), (3, 4, z)],
                )?);
            }
            "--scale" | "--shear" => {
                need(r, 3)?;
                let mut v = [0.0; 3];
                for (a, w) in v.iter_mut().zip(rest) {
                    scan_lf(g, w, a);
                }
                let [x, y, z] = v;
                if any_case == "--scale" {
                    o.scale = Some(matrix_with(
                        g,
                        &mut r.io(),
                        &[(1, 1, x), (2, 2, y), (3, 3, z)],
                    )?);
                } else {
                    o.shear = Some(matrix_with(
                        g,
                        &mut r.io(),
                        &[(1, 2, x), (1, 3, y), (2, 3, z)],
                    )?);
                }
                used = 3;
            }
            "--out-reg" => o.outreg = word(r)?,
            "--cur-reg" => o.curreg = word(r)?,
            "--sum" => o.sumfile = word(r)?,
            "--gm-gt-wm" | "--wm-gt-gm" => {
                need(r, 1)?;
                o.penalty.0 = if any_case == "--gm-gt-wm" { -1 } else { 1 };
                scan_lf(g, &rest[0], &mut o.penalty.1);
            }
            "--slope" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.penalty.1);
            }
            "--t1" => (o.penalty.0, used) = (1, 0),
            "--t2" | "--bold" => (o.penalty.0, used) = (-1, 0),
            "--c0" | "--offset" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.penalty.2);
            }
            "--penalty-abs" => {
                o.penalty.0 = 0;
                used = swallows(g, option, rest);
            }
            "--ignore-neg" => {
                o.penalty.0 = -2;
                used = swallows(g, option, rest);
            }
            "--fwhm" => {
                need(r, 1)?;
                let mut fwhm = o.smooth.map_or(0.0, |s| s.0);
                scan_lf(g, &rest[0], &mut fwhm);
                o.smooth = Some((fwhm, fwhm / fwhm_per_std(g)));
            }
            "--noise" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.noise_std);
                o.noise = Some(o.noise_std);
            }
            "--seed" => number(g, r, option, rest, &mut o.seed)?,
            "--tx-mmd" | "--ty-mmd" | "--tz-mmd" | "--ax-mmd" | "--ay-mmd" | "--az-mmd" => {
                need(r, 3)?;
                values(g, r, &any_case[2..4], rest)?;
                used = 3;
            }
            _ if option == "--target-volume" => o.targvol = word(r)?,
            // (`SegRegCostFile`: named, never written)
            "--cost" => need(r, 1)?,
            "--targ-con" => {
                need(r, 2)?;
                for (k, name) in rest[..2].iter().enumerate() {
                    o.targ_con[k] = mri_read_volume(g, r.out, r.err, r.env, r.dir, name)?;
                    if o.targ_con[k].is_none() {
                        g.notices.add(
                            &FS_1937,
                            format!(
                                "{NAME}: {name} could not be read: FreeSurfer goes on without it"
                            ),
                        );
                        if !g.notices.reproduce() {
                            return Err(stop(r, &format!("ERROR: could not read {name}")));
                        }
                    }
                }
                used = 2;
            }
            "--mincost" => o.mincost = word(r)?,
            "--initcost" => o.initcost = word(r)?,
            "--param" => o.param = word(r)?,
            "--rms" => o.rms = word(r)?,
            "--cf" => {
                need(r, 1)?;
                return Err(cost_function(g, r, &o, &rest[0]));
            }
            a if a.starts_with("--interp") => {
                need(r, 1)?;
                o.interpmethod.clone_from(&rest[0]);
                if o.interpmethod == "sinc" && cmd_nth_is_arg(rest, 1) {
                    scan_d(g, &rest[1], &mut o.sinchw);
                    used = 2;
                }
            }
            a if a.starts_with("--tril") => {
                o.interpmethod = "trilinear".to_owned();
                (o.interp, used) = (SAMPLE_TRILINEAR, 0);
            }
            a if a.starts_with("--neare") => {
                o.interpmethod = "nearest".to_owned();
                (o.interp, used) = (SAMPLE_NEAREST, 0);
            }
            _ => {
                let _ = writeln!(r.err, "ERROR: Option {option} unknown");
                if option.len() > 1 && option.starts_with('-') && !option.starts_with("--") {
                    let _ = writeln!(r.err, "       Did you really mean -{option} ?");
                }
                return Err(Fatal::Exit(255));
            }
        }
        at += used;
    }
    Ok(o)
}

/// An option of one whole number.
fn number(
    g: &mut Globals,
    r: &mut Run,
    option: &str,
    rest: &[String],
    x: &mut i32,
) -> Result<(), Fatal> {
    match rest.first() {
        Some(w) => {
            scan_d(g, w, x);
            Ok(())
        }
        None => Err(argnerr(r, option, 1)),
    }
}

/// `--label`: `LabelRead(NULL, name)`. FS-2053: without its value FreeSurfer crashes.
fn read_label(g: &mut Globals, r: &mut Run, option: &str, rest: &[String]) -> Result<Label, Fatal> {
    let Some(name) = rest.first() else {
        g.notices.add(
            &FS_2053,
            format!("{NAME}: {option} without its value: FreeSurfer crashes"),
        );
        return Err(if g.notices.reproduce() {
            r.crash()
        } else {
            argnerr(r, option, 1)
        });
    };
    if let Some(l) = label_read(g, r.env, r.out, r.err, r.dir, None, name)? {
        return Ok(l);
    }
    let m = format!("{}: could not read label {name}", g.progname);
    log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
    Err(Fatal::Exit(1))
}

/// `--surf`. FS-2053: without its value FreeSurfer looks for the surface `(null)`.
fn surface(
    g: &mut Globals,
    r: &mut Run,
    option: &str,
    rest: &[String],
) -> Result<Option<String>, Fatal> {
    if let Some(name) = rest.first() {
        return Ok(Some(name.clone()));
    }
    g.notices.add(
        &FS_2053,
        format!("{NAME}: {option} without its value: FreeSurfer looks for the surface (null)"),
    );
    if g.notices.reproduce() {
        return Ok(None);
    }
    Err(argnerr(r, option, 1))
}

/// `--tx-mmd <min> <max> <step>` and its like: how many values it makes, which nothing reads (FreeSurfer keeps
/// them in tables of 100).
fn values(g: &mut Globals, r: &mut Run, name: &str, rest: &[String]) -> Result<(), Fatal> {
    let mut v = [0.0; 3];
    for (a, w) in v.iter_mut().zip(rest) {
        scan_lf(g, w, a);
    }
    let [lo, hi, step] = v;
    let n = ((hi - lo) / step).round();
    // (int): beyond the type's range and for a NaN, x86-64's INT_MIN
    let n = if n.is_nan() || n.abs() >= 2_147_483_648.0 {
        i32::MIN
    } else {
        n as i32
    }
    .wrapping_add(1);
    let _ = if name == "tx" {
        writeln!(
            r.out,
            "ntx = {n}  {} {} {}",
            fmt_f(lo, 0, 6),
            fmt_f(hi, 0, 6),
            fmt_f(step, 0, 6)
        )
    } else {
        writeln!(r.out, "n{name} = {n}")
    };
    if n <= 0 {
        return Err(Fatal::Exit(1));
    }
    Ok(())
}

/// `--cf`: the cost of contrasts from -30 to 29 percent, a line each; the program ends.
fn cost_function(g: &mut Globals, r: &mut Run, o: &Options, name: &str) -> Fatal {
    let mut t = String::new();
    let libm = larmorx_core::math::Libm::quiet(g.mode());
    for k in -30..30 {
        let v = f64::from(k);
        let ctx = 10.0 * (1.0 + v / 200.0) / (1.0 - v / 200.0);
        let (c, d) = vertex_cost(&libm, ctx, 10.0, o.penalty, o.exclude_zeros);
        t += &format!("{} {}\n", fmt_f(d, 0, 6), fmt_f(c, 0, 6));
    }
    match crashed_file(g, r, name, &t) {
        Ok(()) => Fatal::Exit(0),
        Err(f) => f,
    }
}

/// `check_options()`.
pub fn check(r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    if o.sd.is_none() {
        o.sd = r
            .env
            .get("SUBJECTS_DIR")
            .map(|v| v.to_string_lossy().into_owned());
        if o.sd.is_none() {
            return Err(stop(r, "ERROR: SUBJECTS_DIR undefined."));
        }
    }
    if o.movvol.is_none() {
        return Err(stop(r, "ERROR: No mov volume supplied."));
    }
    if o.regfile.is_none() && !o.regheader {
        return Err(stop(r, "ERROR: need --reg or --regheader."));
    }
    let Some(outreg) = o.outreg.clone() else {
        return Err(stop(r, "ERROR: need --out-reg."));
    };
    o.interp = mri_interp_code(&o.interpmethod);
    if o.interp < 0 {
        return Err(stop(
            r,
            &format!(
                "ERROR: interpolation method {} unrecognized\n       legal values are nearest, trilin, and sinc",
                o.interpmethod
            ),
        ));
    }
    if !(1..=3).contains(&o.pedir.wrapping_abs()) {
        return Err(stop(
            r,
            &format!("ERROR: pedir={}, must be +/-1, +/-2, +/-3", o.pedir),
        ));
    }
    if o.sumfile.is_none() {
        o.sumfile = Some(format!("{outreg}.sum"));
    }
    Ok(())
}

/// `dump_options(fp)`, all but its last, empty line.
pub fn dump(g: &mut Globals, r: &mut Run, o: &Options, argv: &[String], fp: &mut dyn Write) {
    let user = ver_user(g, r.env);
    let (sysname, nodename, machine) = system::uname(r.env)
        .map(|u| (u.sysname, u.nodename, u.machine))
        .unwrap_or_default();
    let cwd = system::cwd(r.dir).unwrap_or_default();
    let six = |x: f64| fmt_f(x, 0, 6);
    let mut t = format!(
        "{}\nsetenv SUBJECTS_DIR {}\ncd {cwd}\n{}\nsysname  {sysname}\nhostname {nodename}\nmachine  {machine}\n\
         user     {user}\nmovvol {}\nregfile {}\nsubject {}\ndof {}\n",
        get_version(),
        text(&o.sd),
        argv2cmdline(argv),
        text(&o.movvol),
        text(&o.regfile),
        text(&o.subject),
        o.dof
    );
    for (name, v) in [("outregfile", &o.outreg), ("outfile", &o.outfile)] {
        if let Some(v) = v {
            t += &format!("{name} {v}\n");
        }
    }
    let (sign, slope, center) = o.penalty;
    t += &format!(
        "UseMask {}\nUseLH {}\nUseRH {}\nnsubsamp {}\nPenaltySign  {sign}\nPenaltySlope {}\nPenaltyCenter {}\nsurfname {}\n",
        i32::from(o.use_mask),
        i32::from(o.use_lh),
        i32::from(o.use_rh),
        o.nsub,
        six(slope),
        six(center),
        text(&o.surf)
    );
    for (side, frac, abs, name) in [
        (o.gm, o.gm_frac, o.gm_abs, "GM"),
        (o.wm, o.wm_frac, o.wm_abs, "WM"),
    ] {
        t += &match side {
            Proj::Frac => format!("{name}ProjFrac {}\n", six(frac)),
            Proj::Abs => format!("{name}ProjAbs {}\n", six(abs)),
        };
    }
    t += &format!(
        "lhcostfile (null)\nrhcostfile (null)\ninterp  {} ({})\nframe  {}\nTolPowell {}\nnMaxItersPowell {}\nn1dmin  {}\n",
        o.interpmethod,
        o.interp,
        o.frame,
        six(o.tol),
        o.nmax,
        o.n1dmin
    );
    if o.interp == SAMPLE_SINC {
        t += &format!("sinc hw  {}\n", o.sinchw);
    }
    let three = |v: &[f64; 3]| v.map(six).join(" ");
    t += &format!(
        "Profile   {}\nGdiag_no  {}\nAddNoise  {} ({})\nSynthSeed {}\nTransRandMax {}\nRotRandMax {}\n\
         Translations {}\nRotations   {}\nInput reg\n",
        i32::from(o.profile),
        g.gdiag_no,
        i32::from(o.noise.is_some()),
        format_double("%g", o.noise_std).unwrap_or_default(),
        o.seed,
        six(o.trans_rand),
        six(o.rot_rand),
        three(&o.xyztrans),
        three(&o.angles)
    );
    let _ = fp.write_all(t.as_bytes());
    // (into the file: the library also writes standard output out)
    matrix_print(
        g,
        Some(&mut *fp),
        &mut std::io::sink(),
        r.err,
        o.r0.as_ref(),
        5,
    );
}
