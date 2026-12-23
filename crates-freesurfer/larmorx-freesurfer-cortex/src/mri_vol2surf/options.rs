// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_vol2surf`'s command line (`parse_commandline`, `check_options`, `dump_options`, `print_usage`,
//! `print_help`, `print_version`, `argnerr`).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::FS_1986;
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_nth_is_arg};
use larmorx_freesurfer_core::cstd::atoi;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::pdf::pdf_tod_seed;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse::mul64;
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::identify::{MRI_VOLUME_TYPE_UNKNOWN, mri_identify, string_to_type};
use larmorx_freesurfer_io::registerio::float2int_code;
use larmorx_freesurfer_mri::lta::Lta;
use larmorx_freesurfer_mri::mri::{SAMPLE_NEAREST, mri_interp_code};
use larmorx_freesurfer_volume::ltawrite::lta_read;
use larmorx_freesurfer_volume::rotmat::mri_angles2rot_mat;

use super::alone;
use super::main::NAME;
use crate::cmdline::{scan_d, scan_f, scan_lf};
use crate::program::{Run, missing_value};

const USAGE: &str = include_str!("usage.txt");
const HELP: &str = include_str!("help.txt");

/// A file's format as the options give it.
#[derive(Clone, Debug)]
pub struct Format {
    /// The word given (`--src_type`, ...).
    pub name: Option<String>,
    pub code: i32,
}

impl Default for Format {
    fn default() -> Self {
        Format {
            name: None,
            code: MRI_VOLUME_TYPE_UNKNOWN,
        }
    }
}

impl Format {
    fn of(g: &mut Globals, name: &str) -> Format {
        Format {
            name: Some(name.to_owned()),
            code: string_to_type(g, name),
        }
    }

    /// Whether the output is a paint file (`w`, `paint`).
    pub fn is_paint(&self) -> bool {
        self.name
            .as_ref()
            .is_some_and(|n| n.eq_ignore_ascii_case("w") || n.eq_ignore_ascii_case("paint"))
    }
}

/// The call's settings (FreeSurfer's file-wide variables).
pub struct Options {
    pub default_type: i32,
    pub src: Option<String>,
    pub src_type: Format,
    pub reg: Option<String>,
    /// `--regheader`'s subject.
    pub header_subject: Option<String>,
    pub warp: Option<String>,
    pub old_reg: bool,
    pub subject_use: Option<String>,
    pub ref_vol: String,
    pub hit_vol: Option<String>,
    pub hit_type: Format,
    pub hemi: Option<String>,
    pub surf: String,
    pub trg_subject: Option<String>,
    pub ico_order: i32,
    pub surf_reg: String,
    pub thickness: String,
    pub proj_frac: f32,
    /// `--projopt`'s stem.
    pub fractions: Option<String>,
    pub proj_dist: bool,
    pub proj: [f32; 3],
    pub proj_max: bool,
    pub use_hash: bool,
    pub out: Option<String>,
    pub out_type: Format,
    pub src_hits: Option<String>,
    pub trg_hits: Option<String>,
    pub interp_name: String,
    pub interp: i32,
    pub map_method: String,
    pub debug: bool,
    pub reshape: bool,
    pub reshape_factor: i32,
    pub reshape_target: i32,
    pub reshape3d: bool,
    pub nvox: Option<String>,
    pub float2int_name: String,
    pub float2int: i32,
    pub fix_tkreg: bool,
    pub frame: i32,
    pub fwhm: f32,
    pub surf_fwhm: f32,
    pub synth: bool,
    pub synth_index: bool,
    pub seed: i64,
    pub seed_file: Option<String>,
    pub scale: f64,
    pub cortex: bool,
    pub mask: Option<String>,
    /// `--rot`: the angles in radians and the matrix.
    pub rot: Option<([f64; 3], Matrix)>,
    /// `--trans`: the millimetres and the matrix.
    pub trans: Option<([f64; 3], Matrix)>,
    pub vsm: Option<String>,
    pub vsm_lta: Option<Lta>,
    pub pedir: i32,
    pub use_new: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            default_type: MRI_VOLUME_TYPE_UNKNOWN,
            src: None,
            src_type: Format::default(),
            reg: None,
            header_subject: None,
            warp: None,
            old_reg: false,
            subject_use: None,
            ref_vol: "orig.mgz".into(),
            hit_vol: None,
            hit_type: Format::default(),
            hemi: None,
            surf: "white".into(),
            trg_subject: None,
            ico_order: -1,
            surf_reg: "sphere.reg".into(),
            thickness: "thickness".into(),
            proj_frac: 0.0,
            fractions: None,
            proj_dist: false,
            proj: [0.0, 0.0, 1.0],
            proj_max: false,
            use_hash: true,
            out: None,
            out_type: Format::default(),
            src_hits: None,
            trg_hits: None,
            interp_name: "nearest".into(),
            interp: SAMPLE_NEAREST,
            map_method: "nnfr".into(),
            debug: false,
            reshape: false,
            reshape_factor: 0,
            reshape_target: 20,
            reshape3d: false,
            nvox: None,
            float2int_name: "round".into(),
            float2int: -1,
            fix_tkreg: false,
            frame: -1,
            fwhm: 0.0,
            surf_fwhm: 0.0,
            synth: false,
            synth_index: false,
            seed: -1,
            seed_file: None,
            scale: 0.0,
            cortex: false,
            mask: None,
            rot: None,
            trans: None,
            vsm: None,
            vsm_lta: None,
            pedir: 2,
            use_new: false,
        }
    }
}

/// `print_usage()`: the usage and the version.
fn usage(r: &mut Run) {
    let _ = r.out.write_all(USAGE.as_bytes());
    let _ = writeln!(r.out, "{}", get_version());
    let _ = r.out.flush();
    let _ = writeln!(r.out);
}

/// `usage_exit()`: the usage, status 1.
pub fn usage_exit(r: &mut Run) -> Fatal {
    usage(r);
    Fatal::Exit(1)
}

/// A line on standard output, then status 1.
pub fn fail(r: &mut Run, text: &str) -> Fatal {
    let _ = writeln!(r.out, "{text}");
    Fatal::Exit(1)
}

/// `argnerr(option, n)`: `ERROR: <option> flag needs <n> argument(s)` on standard error, status 255.
fn needs(r: &mut Run, option: &str, n: usize) -> Fatal {
    let s = if n == 1 { "" } else { "s" };
    let _ = writeln!(r.err, "ERROR: {option} flag needs {n} argument{s}");
    Fatal::Exit(255)
}

/// `sscanf(s, "%ld", &v)`.
fn scan_ld(s: &str) -> Option<i64> {
    let t = s.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let digits = t.trim_start_matches(['+', '-']);
    let sign = t.len() - digits.len();
    let n = digits.bytes().take_while(u8::is_ascii_digit).count();
    if sign > 1 || n == 0 {
        return None;
    }
    let v: i128 = digits[..n].parse().unwrap_or(i128::MAX);
    let v = if t.starts_with('-') { -v } else { v };
    Some(v.clamp(i64::MIN.into(), i64::MAX.into()) as i64)
}

/// `parse_commandline(argc, argv)`: every option in turn. An option that is a program of its own
/// ends the run here (`alone`). A number that cannot be read leaves its setting as it was.
pub fn parse(
    g: &mut Globals,
    r: &mut Run,
    env: &mut Environment,
    args: &[String],
) -> Result<Options, Fatal> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some(option) = rest.first().map(String::as_str) {
        if o.debug {
            let _ = writeln!(r.out, "{} {option}", rest.len());
        }
        let v = &rest[1..];
        let used = match caseless(g, r, env, &mut o, option, v)? {
            Some(n) => n,
            None => exact(g, r, env, &mut o, option, v)?,
        };
        rest = v.get(used..).unwrap_or(&[]);
    }
    Ok(o)
}

/// The options compared without case; how many arguments one took, `None` for another option.
fn caseless(
    g: &mut Globals,
    r: &mut Run,
    env: &mut Environment,
    o: &mut Options,
    option: &str,
    v: &[String],
) -> Result<Option<usize>, Fatal> {
    match option.to_ascii_lowercase().as_str() {
        "--help" => {
            usage(r);
            let _ = r.out.write_all(HELP.as_bytes());
            return Err(Fatal::Exit(1));
        }
        "--version" => {
            let _ = writeln!(r.out, "{}", get_version());
            return Err(Fatal::Exit(1));
        }
        "--debug" => o.debug = true,
        "--usehash" | "--hash" => o.use_hash = true,
        "--dontusehash" | "--nohash" => o.use_hash = false,
        "--reshape" => o.reshape = true,
        "--reshape3d" => {
            o.reshape3d = true;
            o.reshape = false;
        }
        "--noreshape" | "--no-reshape" => o.reshape = false,
        "--fixtkreg" => o.fix_tkreg = true,
        "--nofixtkreg" => o.fix_tkreg = false,
        "--v" => {
            let Some(n) = v.first() else {
                return Err(missing_value(g, r, &FS_1986, NAME, option, "a vertex"));
            };
            g.gdiag_no = atoi(n.as_bytes());
            return Ok(Some(1));
        }
        "--ref" => {
            match v.first() {
                Some(n) => o.ref_vol.clone_from(n),
                None => {
                    // (FreeSurfer prints a NULL name as `(null)`)
                    g.notices.add(
                        &FS_1986,
                        format!("{NAME}: option '{option}' without its value: FreeSurfer looks for a volume named (null)"),
                    );
                    if !g.notices.reproduce() {
                        let _ = writeln!(r.err, "{NAME}: option {option} needs a volume");
                        return Err(Fatal::Exit(1));
                    }
                    o.ref_vol = "(null)".into();
                }
            }
            return Ok(Some(1));
        }
        "--inflated" => o.surf = "inflated".into(),
        "--vg-thresh" => {
            let Some(t) = v.first() else {
                return Err(cmd_arg_n_err(r.err, option, 1));
            };
            g.vg_is_equal_threshold = scan_lf(g, t).unwrap_or(g.vg_is_equal_threshold);
            return Ok(Some(1));
        }
        _ => {
            let _ = env;
            return Ok(None);
        }
    }
    Ok(Some(0))
}

/// Three numbers into `to`, a number that cannot be read left as it was.
fn three(
    g: &mut Globals,
    r: &mut Run,
    o: &str,
    v: &[String],
    to: [f32; 3],
) -> Result<[f32; 3], Fatal> {
    if v.len() < 3 {
        return Err(needs(r, o, 3));
    }
    let mut out = to;
    for (x, s) in out.iter_mut().zip(v) {
        *x = scan_f(g, s).unwrap_or(*x);
    }
    Ok(out)
}

/// The options compared as written.
#[allow(clippy::too_many_lines)]
fn exact(
    g: &mut Globals,
    r: &mut Run,
    env: &mut Environment,
    o: &mut Options,
    option: &str,
    v: &[String],
) -> Result<usize, Fatal> {
    let one = |r: &mut Run| match v.first() {
        Some(s) => Ok(s.clone()),
        None => Err(needs(r, option, 1)),
    };
    match option {
        "--sd" => {
            let d = one(r)?;
            env.set("SUBJECTS_DIR", d);
        }
        "--default_type" => {
            let t = one(r)?;
            o.default_type = string_to_type(g, &t);
        }
        "--srcvol" | "--src" | "--mov" => o.src = Some(one(r)?),
        "--src_type" | "--srcvol_type" | "--srcfmt" => o.src_type = Format::of(g, &one(r)?),
        "--srchitvol" | "--srchit" => o.hit_vol = Some(one(r)?),
        "--srchit_type" | "--srchitvol_type" | "--srchitfmt" => {
            o.hit_type = Format::of(g, &one(r)?);
        }
        "--reg" | "--srcreg" => o.reg = Some(one(r)?),
        "--regheader" => o.header_subject = Some(one(r)?),
        "--vsm-reg" => {
            let name = one(r)?;
            let lta = {
                let mut io = GcaLtaIo { env };
                lta_read(g, r.out, r.err, r.dir, &name, &mut io)?
            };
            o.vsm_lta = Some(lta.ok_or(Fatal::Exit(1))?);
        }
        "--mni152reg" => {
            let home = env
                .get("FREESURFER_HOME")
                .map_or_else(|| "(null)".into(), |s| s.to_string_lossy().into_owned());
            o.reg = Some(format!("{home}/average/mni152.register.dat"));
            return Ok(0);
        }
        "--rot" => {
            if v.len() < 3 {
                return Err(needs(r, option, 3));
            }
            let mut a = o.rot.as_ref().map_or([0.0; 3], |x| x.0);
            for (x, s) in a.iter_mut().zip(v) {
                *x = scan_lf(g, s).unwrap_or(*x);
            }
            let a = a.map(|x| mul64(x, std::f64::consts::PI / 180.0));
            let m = mri_angles2rot_mat(g, r.out, r.err, &a)?;
            o.rot = Some((a, m));
            return Ok(3);
        }
        "--trans" => {
            if v.len() < 3 {
                return Err(needs(r, option, 3));
            }
            let mut t = o.trans.as_ref().map_or([0.0; 3], |x| x.0);
            let mut m = Matrix::real(4, 4);
            for k in 1..=4 {
                m.set_relt(k, k, 1.0);
            }
            for (k, s) in v[..3].iter().enumerate() {
                t[k] = scan_lf(g, s).unwrap_or(t[k]);
                m.set_relt(k as i32 + 1, 4, t[k] as f32);
            }
            o.trans = Some((t, m));
            return Ok(3);
        }
        "--srcoldreg" => {
            o.old_reg = true;
            return Ok(0);
        }
        "--srcwarp" => o.warp = Some(one(r)?),
        "--frame" => {
            let s = one(r)?;
            o.frame = scan_d(g, &s).unwrap_or(o.frame);
        }
        "--surf" => {
            o.surf = one(r)?;
            if o.surf == "inflated" {
                return Err(fail(
                    r,
                    "ERROR: you have chosen the inflated surface.\n\
                     This is most likely not what you want to do.\n\
                     If you really want to use the inflated surface,\n\
                     re-run this program with --inflated instead of\n\
                     --surf inflated.",
                ));
            }
        }
        "--hemi" => o.hemi = Some(one(r)?),
        "--mapmethod" => {
            o.map_method = one(r)?;
            if o.map_method != "nnfr" && o.map_method != "nnf" {
                let _ = writeln!(r.err, "ERROR: mapmethod must be nnfr or nnf");
                return Err(Fatal::Exit(1));
            }
        }
        "--trgsubject" => o.trg_subject = Some(one(r)?),
        "--srcsubject" => o.subject_use = Some(one(r)?),
        "--icoorder" => {
            let s = one(r)?;
            o.ico_order = scan_d(g, &s).unwrap_or(o.ico_order);
            const COUNTS: [i32; 8] = [12, 42, 162, 642, 2562, 10242, 40962, 163842];
            let n = usize::try_from(o.ico_order)
                .ok()
                .and_then(|k| COUNTS.get(k))
                .copied()
                .unwrap_or(-1);
            if n < 0 {
                let _ = writeln!(
                    r.err,
                    "ERROR: IcoOrder = {} is out of range (0-7)",
                    o.ico_order
                );
            }
            let _ = writeln!(r.out, "IcoOrder = {}, nIcoVtxs = {n}", o.ico_order);
        }
        "--surfreg" => o.surf_reg = one(r)?,
        "--projfrac" | "--projdist" => {
            let s = one(r)?;
            o.proj_frac = scan_f(g, &s).unwrap_or(o.proj_frac);
            o.proj = [o.proj_frac, o.proj_frac, 1.0];
            o.proj_dist |= option == "--projdist";
        }
        "--projopt" => o.fractions = Some(one(r)?),
        "--projfrac-int" | "--projfrac-avg" | "--projfrac-max" | "--projdist-int"
        | "--projdist-avg" | "--projdist-max" => {
            o.proj = three(g, r, option, v, o.proj)?;
            let max = option.ends_with("-max");
            if max && o.proj[2] > o.proj[1] {
                let _ = write!(
                    r.out,
                    "\nINFO: Delta={} > Max={}, may be ok, maybe not\n\n",
                    cfmt::g(f64::from(o.proj[2]), 6),
                    cfmt::g(f64::from(o.proj[1]), 6)
                );
            }
            o.proj_frac = 0.5;
            o.proj_max |= max;
            o.proj_dist |= option.starts_with("--projdist");
            return Ok(3);
        }
        "--cortex" => {
            o.cortex = true;
            return Ok(0);
        }
        "--mask" => {
            let m = one(r)?;
            let _ = writeln!(r.out, "masking output with label {m}");
            o.mask = Some(m);
        }
        "--scale" => {
            let s = one(r)?;
            o.scale = scan_lf(g, &s).unwrap_or(o.scale);
            if o.scale == 0.0 {
                return Err(fail(r, "ERROR: scale = 0"));
            }
        }
        "--thickness" => o.thickness = one(r)?,
        "--interp" => {
            o.interp_name = one(r)?;
            o.interp = mri_interp_code(&o.interp_name);
            if o.interp == -1 {
                let _ = write!(
                    r.err,
                    "ERROR: interpmethod = {}\n  must be either nearest or trilinear \n",
                    o.interp_name
                );
                return Err(Fatal::Exit(1));
            }
        }
        "--float2int" => {
            o.float2int_name = one(r)?;
            o.float2int = float2int_code(o.float2int_name.as_bytes());
            if o.float2int == -1 {
                let _ = write!(
                    r.err,
                    "ERROR: float2int = {}\n  must be either round, floor, or tkreg\n",
                    o.float2int_name
                );
                return Err(Fatal::Exit(1));
            }
        }
        "--o" | "--out" => o.out = Some(one(r)?),
        "--use-new" => {
            o.use_new = true;
            return Ok(0);
        }
        "--copy-ctab" => {
            env.set("FS_COPY_HEADER_CTAB", "1");
            return Ok(0);
        }
        "--vsm" => {
            o.vsm = Some(one(r)?);
            o.use_new = true;
            if cmd_nth_is_arg(v, 1) {
                o.pedir = scan_d(g, &v[1]).unwrap_or(o.pedir);
                return Ok(2);
            }
        }
        "--vsm-pedir" => {
            let s = one(r)?;
            o.pedir = scan_d(g, &s).unwrap_or(o.pedir);
        }
        "--out_type" | "--ofmt" => o.out_type = Format::of(g, &one(r)?),
        "--nvox" => o.nvox = Some(one(r)?),
        "--rf" | "--rft" => {
            let s = one(r)?;
            let to = if option == "--rf" {
                &mut o.reshape_factor
            } else {
                &mut o.reshape_target
            };
            *to = scan_d(g, &s).unwrap_or(*to);
            o.reshape = true;
        }
        "--srchits" => o.src_hits = Some(one(r)?),
        "--trghits" => o.trg_hits = Some(one(r)?),
        "--fwhm" => {
            let s = one(r)?;
            o.fwhm = scan_f(g, &s).unwrap_or(o.fwhm);
        }
        "--surf-fwhm" => {
            let s = one(r)?;
            o.surf_fwhm = scan_f(g, &s).unwrap_or(o.surf_fwhm);
        }
        "--srcsynth" => {
            let s = one(r)?;
            o.seed = scan_ld(&s).unwrap_or(o.seed);
            o.synth = true;
        }
        "--srcsynth-index" => {
            o.synth_index = true;
            o.interp_name = "nearest".into();
            o.interp = SAMPLE_NEAREST;
            return Ok(0);
        }
        "--seedfile" => o.seed_file = Some(one(r)?),
        "--v2slabel" | "--profile" | "--vol2surf" | "--norm-pointset" | "--closest-vertex" => {
            let mut own = Run {
                out: &mut *r.out,
                err: &mut *r.err,
                env,
                dir: r.dir,
                lost: false,
            };
            let end = alone::run(g, &mut own, o, option, v);
            let lost = own.lost;
            r.lost |= lost;
            return Err(match end {
                Ok(status) => Fatal::Exit(status),
                Err(f) => f,
            });
        }
        _ => {
            let _ = writeln!(r.err, "ERROR: Option {option} unknown");
            if option.len() >= 2 && option.starts_with('-') && !option.starts_with("--") {
                let _ = writeln!(r.err, "       Did you really mean -{option} ?");
            }
            return Err(Fatal::Exit(255));
        }
    }
    Ok(1)
}

/// `check_options()`: what is missing or does not go together; the formats still unknown from the
/// names; the seed (and its file).
pub fn check(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    let Some(src) = o.src.clone() else {
        let _ = writeln!(r.err, "A source volume path must be supplied");
        return Err(Fatal::Exit(1));
    };
    if o.reg.is_none() && o.header_subject.is_none() {
        return Err(fail(
            r,
            "ERROR: must specify a source registration file or --regheader",
        ));
    }
    let default = o.default_type;
    let identify = |g: &mut Globals, r: &mut Run, name: &str| -> Result<i32, Fatal> {
        if default != MRI_VOLUME_TYPE_UNKNOWN {
            return Ok(default);
        }
        mri_identify(g, r.dir, r.env, r.out, r.err, name)
    };
    if o.src_type.code == MRI_VOLUME_TYPE_UNKNOWN {
        o.src_type.code = identify(g, r, &src)?;
    }
    if o.src_type.code == MRI_VOLUME_TYPE_UNKNOWN {
        let _ = writeln!(r.err, "ERROR: could not determine type of {src}");
        return Err(Fatal::Exit(1));
    }
    if let Some(hit) = o.hit_vol.clone() {
        if o.hit_type.code == MRI_VOLUME_TYPE_UNKNOWN {
            o.hit_type.code = identify(g, r, &hit)?;
        }
        if o.hit_type.code == MRI_VOLUME_TYPE_UNKNOWN {
            return Err(fail(
                r,
                &format!("ERROR: could not determine type of {src}"),
            ));
        }
    }
    let Some(out) = o.out.clone() else {
        return Err(fail(r, "ERROR: no output file specified"));
    };
    let paint = o.out_type.is_paint();
    if paint {
        let _ = writeln!(r.out, "INFO: output format is paint");
    } else if o.out_type.code == MRI_VOLUME_TYPE_UNKNOWN {
        o.out_type.code = identify(g, r, &out)?;
        if o.out_type.code == MRI_VOLUME_TYPE_UNKNOWN {
            let _ = writeln!(r.err, "ERROR: could not determine type of {out}");
            return Err(Fatal::Exit(1));
        }
    }
    if o.hemi.is_none() {
        let _ = writeln!(r.err, "ERROR: no hemifield specified");
        return Err(Fatal::Exit(1));
    }
    if let Some(t) = &o.trg_subject {
        let ico = t == "ico";
        let message = if !ico && o.ico_order > -1 {
            "ERROR: --icoorder can only be used with --trgsubject ico"
        } else if ico && o.ico_order < 0 {
            "ERROR: need to specify --icoorder with --trgsubject ico"
        } else {
            ""
        };
        if !message.is_empty() {
            let _ = writeln!(r.err, "{message}");
            return Err(Fatal::Exit(1));
        }
    }
    if o.seed < 0 && (o.synth || o.seed_file.is_some()) {
        o.seed = pdf_tod_seed(g) as i64;
    }
    if let Some(name) = &o.seed_file
        && std::fs::write(resolve(r.dir, name), format!("{}\n", o.seed)).is_err()
    {
        return Err(fail(r, &format!("ERROR: cannot open seed file {name}")));
    }
    if o.frame < 0 && paint {
        o.frame = 0;
    }
    Ok(())
}

/// `dump_options(stdout)`.
pub fn dump(r: &mut Run, o: &Options) {
    let named = |n: &Option<String>| n.clone().unwrap_or_default();
    let mut t = format!("srcvol = {}\n", named(&o.src));
    let mut line = |s: String| {
        t.push_str(&s);
        t.push('\n');
    };
    if let Some(n) = &o.src_type.name {
        line(format!("srctype = {n}"));
    }
    line(match &o.reg {
        Some(n) => format!("srcreg = {n}"),
        None => "srcreg unspecified".into(),
    });
    line(format!("srcregold = {}", i32::from(o.old_reg)));
    line(match &o.warp {
        Some(n) => format!("srcwarp = {n}"),
        None => "srcwarp unspecified".into(),
    });
    if let Some(n) = &o.hit_vol {
        line(format!("srchitvol = {n}"));
        if let Some(n) = &o.hit_type.name {
            line(format!("srchittype = {n}"));
        }
    }
    line(format!("surf = {}", o.surf));
    line(format!("hemi = {}", named(&o.hemi)));
    if let Some(n) = &o.trg_subject {
        line(format!("trgsubject = {n}"));
        line(format!("surfreg = {}", o.surf_reg));
    }
    if o.proj_frac != 0.0 {
        let v = cfmt::g(f64::from(o.proj_frac), 6);
        if o.proj_dist {
            line(format!("ProjDist = {v}"));
        } else {
            line(format!("ProjFrac = {v}"));
            line(format!("thickness = {}", o.thickness));
        }
    }
    line(format!("reshape = {}", i32::from(o.reshape)));
    line(format!("interp = {}", o.interp_name));
    line(format!("float2int = {}", o.float2int_name));
    line(format!("GetProjMax = {}", i32::from(o.proj_max)));
    let _ = r.out.write_all(t.as_bytes());
}
