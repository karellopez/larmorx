// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_surf2surf`'s command line (`mri_surf2surf/mri_surf2surf.cpp` 1206-1783, 2150-2333:
//! `parse_commandline`, `print_usage`, `print_help`, `dump_options`, `check_options`): the options in the
//! order the program compares them, two of which do their own work and end it (`--proj-norm`,
//! `--proj-surf`); the settings' checks and their report.

use std::io::Write;

use larmorx_core::defects::{FS_1911, FS_1913, FS_1915};
use larmorx_freesurfer_core::cmdargs::cmd_nth_is_arg;
use larmorx_freesurfer_core::cscan::{Bytes, Call};
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::fsenv::fsenv_set_subjects_dir;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{matrix_identity, matrix_inverse};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::file_name_extension;
use larmorx_freesurfer_core::version::{argv2cmdline, get_version, ver_user};
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::identify::{MRI_VOLUME_TYPE_UNKNOWN, mri_identify, string_to_type};
use larmorx_freesurfer_io::mriio::{mri_read_header, mri_read_volume};
use larmorx_freesurfer_io::registerio::{Register, regio_read_register};
use larmorx_freesurfer_mri::lta::REGISTER_DAT;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, mri_alloc_header, mri_copy_vol_geom_to_mri};
use larmorx_freesurfer_mri::vol_geom::{VolGeom, xfm_crs2xyz};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::set_xyz;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_volume::ltaops::lta_change_type;
use larmorx_freesurfer_volume::ltawrite::lta_read;
use larmorx_freesurfer_volumes::mri_label2vol::surface::proj_norm_dist;
use larmorx_freesurfer_volumes::mri_segstats::main::RegLta;

use super::main::{NAME, read_surface, stop};
use crate::program::Run;

/// `print_usage`'s text (`@VERSION@`: `getVersion()`).
const USAGE: &str = include_str!("usage.txt");
/// What `print_help` adds to it.
const HELP: &str = include_str!("help.txt");

/// What the source's values are (`UseSurfSrc`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfSrc {
    /// A file (`--sval`).
    #[default]
    File,
    Xyz,
    TalXyz,
    Area,
    Nxyz,
    Rip,
    Annot,
}

/// The settings (the program's globals); a text the command line never gives is `None` (`NULL`).
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub srcsurfreg: Option<String>,
    pub srchemi: Option<String>,
    pub trgsurfreg: Option<String>,
    pub trghemi: Option<String>,
    pub srcsubject: Option<String>,
    pub srcval: Option<String>,
    pub srctypestring: String,
    pub srctype: i32,
    pub src_hit_file: Option<String>,
    pub src_dist_file: Option<String>,
    pub src_ico_order: i32,
    pub use_surf_src: SurfSrc,
    pub surf_src_name: Option<String>,
    pub use_surf_targ: bool,
    pub apply_reg: bool,
    pub annot_file: Option<String>,
    pub trgsubject: Option<String>,
    pub trgval: Option<String>,
    pub trgtypestring: String,
    pub trgtype: i32,
    pub trg_hit_file: Option<String>,
    pub trg_dist_file: Option<String>,
    pub trg_ico_order: i32,
    pub xfm: Option<Matrix>,
    pub xfm_subtract: Option<Matrix>,
    pub reg_targ: Option<VolGeom>,
    pub reshape: bool,
    pub reshape3d: bool,
    pub reshape_factor_target: i32,
    /// `mapmethod` is `nnf` (else `nnfr`).
    pub forward_only: bool,
    pub use_hash: bool,
    pub framesave: i32,
    pub n_smooth: i32,
    pub fwhm: f64,
    pub fwhm_input: f64,
    pub n_smooth_input: i32,
    pub label_file: Option<String>,
    pub label_file_input: Option<String>,
    pub label_invert: bool,
    pub debug: bool,
    pub src_dump: Option<String>,
    pub trg_dump: Option<String>,
    pub cavtx: i32,
    pub jac: bool,
    pub synth: bool,
    pub ones: bool,
    pub seed: i32,
    /// `ProjType` (1 `--projabs`, 2 `--projfrac`) and `ProjDepth`.
    pub proj: Option<(i32, f64)>,
    pub norm_var: bool,
    pub use_cortex_label: bool,
    pub no_rev_face_order: bool,
    pub rms_dat: Option<String>,
    pub rms_mask: Option<String>,
    pub split_frames: bool,
    pub conv: bool,
    pub dual_hemi: bool,
    pub new_method: bool,
    pub patch_file: Option<String>,
    pub surf_targ_name: Option<String>,
    pub n_patch_dil: i32,
    pub trg_surf_vol: Option<String>,
    pub prune: bool,
    pub prune_thr: f32,
    /// `--mul`, or 1 over `--div`.
    pub multiply: Option<f64>,
    pub vtx_map: Option<String>,
}

/// `print_usage`.
pub fn print_usage(r: &mut Run) {
    let _ = r
        .out
        .write_all(USAGE.replace("@VERSION@", get_version()).as_bytes());
}

fn print_help(r: &mut Run) -> Fatal {
    print_usage(r);
    let _ = r.out.write_all(HELP.as_bytes());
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
    let _ = writeln!(r.out, "ERROR: {option} flag needs {n} argument{s}");
    Fatal::Exit(255)
}

/// `regio_read_register`: the registration's matrix; status 1 when it does not read.
fn read_register(g: &mut Globals, r: &mut Run, name: &str) -> Result<Register, Fatal> {
    let mut reg = Register::default();
    let env = r.env.clone();
    let mut io = RegLta { env: &env };
    if regio_read_register(g, r.out, r.err, r.dir, name, &mut reg, &mut io)? != 0 {
        return Err(Fatal::Exit(1));
    }
    Ok(reg)
}

fn invert(g: &mut Globals, r: &mut Run, m: Option<&Matrix>) -> Result<Option<Matrix>, Fatal> {
    Ok(matrix_inverse(g, r.out, r.err, m, None)?.into_new())
}

/// `MRIleftRightRevMatrix(mri)` with its first row set as `--reg-inv-lrrev` sets it: a left-right flip of the
/// volume's columns, as a matrix between its scanner coordinates.
fn left_right_matrix(g: &mut Globals, r: &mut Run, vg: &VolGeom) -> Result<Option<Matrix>, Fatal> {
    let mut v = matrix_identity(g, r.out, r.err, 4, None)?.unwrap_new();
    v.set_relt(1, 1, -1.0);
    v.set_relt(1, 4, (vg.width - 1) as f32);
    let k = xfm_crs2xyz(g, r.out, r.err, vg, 0, false)?;
    let inv = invert(g, r, Some(&k))?;
    let kv = matrix_multiply(g, r.out, r.err, Some(&k), Some(&v), None)?.into_new();
    let mut m = matrix_multiply(g, r.out, r.err, kv.as_ref(), inv.as_ref(), None)?.into_new();
    if let Some(m) = m.as_mut() {
        m.set_relt(1, 1, -1.0);
        m.set_relt(1, 4, 1.0);
    }
    Ok(m)
}

/// `--proj-norm <surface> <mm> <output>`: every vertex moved along its normal, the surface written; ends
/// the program with the writer's answer.
fn proj_norm(g: &mut Globals, r: &mut Run, sg: &mut SurfGlobals, a: &[String]) -> Fatal {
    let go = |g: &mut Globals, r: &mut Run, sg: &mut SurfGlobals| -> Result<i32, Fatal> {
        let Some(mut surf) = read_surface(g, r, sg, &a[0])? else {
            return Ok(1);
        };
        let mut dist = 0.0;
        scan_lf(g, &a[1], &mut dist);
        for vno in 0..surf.nvertices {
            let [x, y, z] = proj_norm_dist(&surf, vno as usize, dist as f32);
            set_xyz(g, &mut r.io(), &mut surf, vno, x, y, z, file!(), 0)?;
        }
        write_surface(g, r, &mut surf, &a[2])
    };
    match go(g, r, sg) {
        Ok(status) => Fatal::Exit(status),
        Err(f) => f,
    }
}

/// `MRISwrite`: its answer.
pub fn write_surface(
    g: &mut Globals,
    r: &mut Run,
    surf: &mut Mris,
    name: &str,
) -> Result<i32, Fatal> {
    let dir = r.dir;
    readwrite::write(g, &mut r.io(), dir, surf, name)
}

/// `--proj-surf <surface> <magnitudes> <scale> <output>`: every vertex moved along its normal by the scale
/// times its value, the surface written; ends the program with status 0.
fn proj_surf(g: &mut Globals, r: &mut Run, sg: &mut SurfGlobals, a: &[String]) -> Fatal {
    let go = |g: &mut Globals, r: &mut Run, sg: &mut SurfGlobals| -> Result<i32, Fatal> {
        let Some(mut surf) = read_surface(g, r, sg, &a[0])? else {
            return Ok(1);
        };
        let Some(mag) = mri_read_volume(g, r.out, r.err, r.env, r.dir, &a[1])? else {
            return Ok(1);
        };
        if surf.nvertices != mag.vg.width {
            let _ = writeln!(
                r.out,
                "ERROR: dimension mismatch {} {}",
                surf.nvertices, mag.vg.width
            );
            return Ok(1);
        }
        let mut scale = 0.0;
        scan_lf(g, &a[2], &mut scale);
        let _ = writeln!(r.out, "proj scale {}", fmt_f(scale, 0, 6));
        compute_metric_properties(g, sg, &mut r.io(), &mut surf)?;
        for vno in 0..surf.nvertices {
            let m = f64::from(mri_get_vox_val(g, r.err, &mag, vno, 0, 0, 0, 0)?);
            let v = surf.vertex_mut(vno as usize);
            v.x = (f64::from(v.x) + scale * m * f64::from(v.nx)) as f32;
            v.y = (f64::from(v.y) + scale * m * f64::from(v.ny)) as f32;
            v.z = (f64::from(v.z) + scale * m * f64::from(v.nz)) as f32;
        }
        let Some(name) = a.get(3) else {
            // FS-1915: MRISwrite(surf0, NULL)
            return Err(r.crash());
        };
        let status = write_surface(g, r, &mut surf, name)?;
        super::main::written(g, r, status, name)?;
        Ok(0)
    };
    match go(g, r, sg) {
        Ok(status) => Fatal::Exit(status),
        Err(f) => f,
    }
}

/// `parse_commandline(argc, argv)`.
pub fn parse(
    g: &mut Globals,
    r: &mut Run,
    env: &mut Environment,
    sg: &mut SurfGlobals,
    args: &[String],
) -> Result<Options, Fatal> {
    let mut o = Options {
        srctype: MRI_VOLUME_TYPE_UNKNOWN,
        trgtype: MRI_VOLUME_TYPE_UNKNOWN,
        src_ico_order: -1,
        use_hash: true,
        seed: -1,
        reshape_factor_target: 6,
        prune_thr: f32::MIN_POSITIVE,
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
        let mut used = 0;
        // the value of an option that needs `n`
        let need = |r: &mut Run, n: usize| -> Result<(), Fatal> {
            if rest.len() < n {
                Err(argnerr(r, option, n))
            } else {
                Ok(())
            }
        };
        let any_case = option.to_ascii_lowercase();
        let mut known = true;
        match any_case.as_str() {
            "--help" => return Err(print_help(r)),
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                let _ = r.out.flush();
                return Err(Fatal::Exit(1));
            }
            "--debug" => o.debug = true,
            "--prune" => o.prune = true,
            "--no-prune" => o.prune = false,
            "--prune_thr" => {
                if rest.is_empty() {
                    let _ = writeln!(r.err, "ERROR: {option} flag needs 1 argument");
                    return Err(Fatal::Exit(255));
                }
                if let Some(x) = Call::new().f32(&mut Bytes::new(rest[0].as_bytes()), &mut g.errno)
                {
                    o.prune_thr = x;
                }
                used = 1;
            }
            "--old" => o.new_method = false,
            "--new" => o.new_method = true,
            "--usehash" | "--hash" => o.use_hash = true,
            "--dontusehash" | "--nohash" => o.use_hash = false,
            "--noreshape" => o.reshape = false,
            "--reshape" => o.reshape = true,
            "--reshape3d" => {
                o.reshape = false;
                o.reshape3d = true;
            }
            "--usediff" | "--nousediff" => {}
            "--synth" => o.synth = true,
            "--ones" => o.ones = true,
            "--jac" => o.jac = true,
            "--norm-var" => o.norm_var = true,
            "--split" => o.split_frames = true,
            "--conv" => o.conv = true,
            "--no-rev-face-order" => o.no_rev_face_order = true,
            _ => known = false,
        }
        if known {
            at += used;
            continue;
        }
        let one = |r: &mut Run| -> Result<Option<String>, Fatal> {
            need(r, 1)?;
            Ok(Some(rest[0].clone()))
        };
        used = 1;
        known = true;
        match option {
            "--seed" => {
                need(r, 1)?;
                scan_d(g, &rest[0], &mut o.seed);
            }
            "--sd" => {
                need(r, 1)?;
                fsenv_set_subjects_dir(env, &rest[0]);
            }
            "--s" => {
                o.srcsubject = one(r)?;
                o.trgsubject.clone_from(&o.srcsubject);
            }
            "--srcsubject" => o.srcsubject = one(r)?,
            "--srcsurfval" | "--sval" => o.srcval = one(r)?,
            "--patch" => {
                need(r, 3)?;
                o.patch_file = Some(rest[0].clone());
                o.surf_targ_name = Some(rest[1].clone());
                scan_d(g, &rest[2], &mut o.n_patch_dil);
                o.use_surf_src = SurfSrc::Rip;
                o.forward_only = false;
                used = 3;
            }
            "--projabs" | "--projfrac" => {
                need(r, 2)?;
                let mut depth = o.proj.map_or(0.0, |p| p.1);
                scan_lf(g, &rest[1], &mut depth);
                o.proj = Some((if option == "--projabs" { 1 } else { 2 }, depth));
                o.surf_src_name = Some(rest[0].clone());
                o.use_surf_src = SurfSrc::Xyz;
                o.use_surf_targ = true;
                used = 2;
            }
            "--proj-norm" => {
                if rest.len() < 3 {
                    return Err(argnerr(r, option, 2));
                }
                return Err(proj_norm(g, r, sg, rest));
            }
            "--reshape-factor" => {
                need(r, 1)?;
                scan_d(g, &rest[0], &mut o.reshape_factor_target);
                o.reshape = true;
            }
            _ => known = false,
        }
        if known {
            at += used;
            continue;
        }
        known = true;
        match any_case.as_str() {
            "--sval-xyz" => {
                o.surf_src_name = one(r)?;
                o.use_surf_src = SurfSrc::Xyz;
            }
            "--sval-nxyz" => {
                o.surf_src_name = one(r)?;
                o.use_surf_src = SurfSrc::Nxyz;
            }
            "--sval-tal-xyz" => {
                o.surf_src_name = one(r)?;
                o.use_surf_src = SurfSrc::TalXyz;
            }
            "--reg" | "--reg-inv" => {
                need(r, 1)?;
                match registration(g, r, &mut o, rest)? {
                    Some(n) => used = n,
                    None => return Ok(o),
                }
                if any_case == "--reg-inv" {
                    let _ = writeln!(r.out, "Inverting matrix");
                    o.xfm = invert(g, r, o.xfm.as_ref())?;
                }
                o.apply_reg = true;
            }
            "--reg-diff" => {
                need(r, 1)?;
                o.xfm_subtract = read_register(g, r, &rest[0])?.r;
            }
            "--rms" => o.rms_dat = one(r)?,
            "--rms-mask" => o.rms_mask = one(r)?,
            "--reg-inv-lrrev" => {
                need(r, 1)?;
                let reg = read_register(g, r, &rest[0])?;
                let xfm = invert(g, r, reg.r.as_ref())?;
                let sd = env.get("SUBJECTS_DIR").cloned().unwrap_or_default();
                let subject =
                    String::from_utf8_lossy(&reg.subject.unwrap_or_default()).into_owned();
                let name = format!("{}/{subject}/mri/brain.mgz", sd.to_string_lossy());
                let _ = writeln!(r.out, "{name}");
                let lr = mri_read_header(
                    g,
                    r.out,
                    r.err,
                    r.env,
                    r.dir,
                    &name,
                    MRI_VOLUME_TYPE_UNKNOWN,
                )?;
                let Some(lr) = lr else {
                    return Err(Fatal::Exit(1));
                };
                let m = left_right_matrix(g, r, &lr.vg)?;
                o.xfm =
                    matrix_multiply(g, r.out, r.err, xfm.as_ref(), m.as_ref(), None)?.into_new();
                o.apply_reg = true;
            }
            "--sval-area" => {
                o.surf_src_name = one(r)?;
                o.use_surf_src = SurfSrc::Area;
            }
            "--sval-annot" => {
                o.annot_file = one(r)?;
                o.surf_src_name = Some("orig".to_owned());
                o.use_surf_src = SurfSrc::Annot;
                let _ = writeln!(r.out, "Setting mapmethod to nnf");
                o.forward_only = true;
            }
            "--sval-rip" => {
                o.surf_src_name = one(r)?;
                o.use_surf_src = SurfSrc::Rip;
            }
            "--tval-xyz" => {
                if !cmd_nth_is_arg(rest, 0) {
                    let _ = write!(
                        r.out,
                        "ERROR: --tval-xyz flag needs 1 argument\n   FYI: --tval-xyz now requires a volume. See --help\n"
                    );
                    return Err(Fatal::Exit(1));
                }
                o.trg_surf_vol = Some(rest[0].clone());
                o.use_surf_targ = true;
            }
            _ => known = false,
        }
        if known {
            at += used;
            continue;
        }
        match option {
            "--srcdump" => o.src_dump = one(r)?,
            "--srcfmt" | "--sfmt" | "--src_type" => {
                need(r, 1)?;
                o.srctypestring.clone_from(&rest[0]);
                o.srctype = string_to_type(g, &rest[0]);
            }
            "--srcicoorder" => {
                need(r, 1)?;
                scan_d(g, &rest[0], &mut o.src_ico_order);
            }
            "--nsmooth-in" | "--nsmooth-out" | "--nsmooth" => {
                need(r, 1)?;
                let n = if option == "--nsmooth-in" {
                    &mut o.n_smooth_input
                } else {
                    &mut o.n_smooth
                };
                scan_d(g, &rest[0], n);
                if *n < 1 {
                    let _ = r.out.flush();
                    let _ = writeln!(r.err, "ERROR: number of smooth steps ({}) must be >= 1", *n);
                }
            }
            "--fwhm-src" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.fwhm_input);
            }
            "--fwhm" | "--fwhm-trg" => {
                need(r, 1)?;
                scan_lf(g, &rest[0], &mut o.fwhm);
            }
            "--label-trg" => o.label_file = one(r)?,
            "--label-src" => o.label_file_input = one(r)?,
            "--label-invert" => {
                o.label_invert = true;
                used = 0;
            }
            "--cortex" => {
                o.use_cortex_label = true;
                used = 0;
            }
            "--no-cortex" => {
                o.use_cortex_label = false;
                used = 0;
            }
            "--trgsubject" => o.trgsubject = one(r)?,
            "--trgicoorder" => {
                need(r, 1)?;
                scan_d(g, &rest[0], &mut o.trg_ico_order);
            }
            "--trgsurfval" | "--tval" | "--trgval" | "--o" => o.trgval = one(r)?,
            "--trgdump" => o.trg_dump = one(r)?,
            "--trgfmt" | "--tfmt" | "--trg_type" => {
                need(r, 1)?;
                o.trgtypestring.clone_from(&rest[0]);
                o.trgtype = string_to_type(g, &rest[0]);
            }
            "--frame" => {
                need(r, 1)?;
                scan_d(g, &rest[0], &mut o.framesave);
            }
            "--cavtx" => {
                need(r, 1)?;
                scan_d(g, &rest[0], &mut o.cavtx);
            }
            "--hemi" | "--h" => {
                o.srchemi = one(r)?;
                o.trghemi.clone_from(&o.srchemi);
            }
            "--srchemi" => o.srchemi = one(r)?,
            "--trghemi" => o.trghemi = one(r)?,
            "--dual-hemi" => {
                o.dual_hemi = true;
                used = 0;
            }
            "--surfreg" => {
                o.srcsurfreg = one(r)?;
                o.trgsurfreg.clone_from(&o.srcsurfreg);
            }
            "--srcsurfreg" => o.srcsurfreg = one(r)?,
            "--trgsurfreg" => o.trgsurfreg = one(r)?,
            "--mapmethod" => {
                need(r, 1)?;
                o.forward_only = match rest[0].as_str() {
                    "nnfr" => false,
                    "nnf" => true,
                    _ => {
                        let _ = writeln!(r.err, "ERROR: mapmethod must be nnfr or nnf");
                        return Err(Fatal::Exit(1));
                    }
                };
            }
            "--mul" | "--div" => {
                need(r, 1)?;
                let (what, verb) = if option == "--mul" {
                    ("--mul", "multiply")
                } else {
                    ("--div", "divide")
                };
                let first = rest[0].bytes().next().unwrap_or(0);
                if !first.is_ascii_digit() && !matches!(first, b'-' | b'+' | b'.') {
                    let _ = write!(
                        r.out,
                        "ERROR: value passed to the {what} flag must be a number\n       If you want to {verb} two images, use fscalc\n"
                    );
                    return Err(Fatal::Exit(1));
                }
                let mut x = o.multiply.unwrap_or(0.0);
                scan_lf(g, &rest[0], &mut x);
                if option == "--div" {
                    if x == 0.0 {
                        return Err(stop(r, "ERROR: you can't divide by zero"));
                    }
                    x = 1.0 / x;
                }
                o.multiply = Some(x);
            }
            "--srchits" => o.src_hit_file = one(r)?,
            "--srcdist" => o.src_dist_file = one(r)?,
            "--trghits" => o.trg_hit_file = one(r)?,
            "--trgdist" => o.trg_dist_file = one(r)?,
            "--vtxmap" => o.vtx_map = one(r)?,
            "--proj-surf" => {
                need(r, 3)?;
                if rest.len() < 4 {
                    g.notices.add(
                        &FS_1915,
                        format!("{NAME}: --proj-surf without the output's name: FreeSurfer crashes when it writes it"),
                    );
                    if !g.notices.reproduce() {
                        return Err(argnerr(r, option, 4));
                    }
                }
                return Err(proj_surf(g, r, sg, rest));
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

/// `--reg` and `--reg-inv`: an LTA (its first transform as a register.dat's matrix, its source geometry
/// for the output), or a register.dat with an optional volume whose geometry the output takes. The
/// number of words used, `None` when the options end here.
///
/// FS-1911: after an LTA that cannot be read FreeSurfer stops reading its options and goes on with those it
/// has, without a registration.
fn registration(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<Option<usize>, Fatal> {
    let name = &rest[0];
    if !file_name_extension(g, name).eq_ignore_ascii_case("LTA") {
        o.xfm = read_register(g, r, name)?.r;
        if !cmd_nth_is_arg(rest, 1) {
            return Ok(Some(1));
        }
        let _ = writeln!(r.out, "Reading header for {}", rest[1]);
        let m = mri_read_header(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &rest[1],
            MRI_VOLUME_TYPE_UNKNOWN,
        )?;
        let Some(m) = m else {
            return Err(Fatal::Exit(1));
        };
        o.reg_targ = Some(m.vg.clone());
        return Ok(Some(2));
    }
    if cmd_nth_is_arg(rest, 1) {
        return Err(stop(
            r,
            "ERROR: do not include a template volume with --reg or --reg-inv when using an LTA file",
        ));
    }
    let env = r.env.clone();
    let mut io = GcaLtaIo { env: &env };
    let Some(mut lta) = lta_read(g, r.out, r.err, r.dir, name, &mut io)? else {
        g.notices.add(
            &FS_1911,
            format!("{NAME}: {name} could not be read: FreeSurfer goes on without the registration and the options after it"),
        );
        if g.notices.reproduce() {
            return Ok(None);
        }
        return Err(stop(r, &format!("ERROR: could not read {name}")));
    };
    if lta.ltype != REGISTER_DAT {
        let _ = writeln!(r.out, "Converting LTA to REGISTER_DAT");
        lta_change_type(g, r.out, r.err, &env, &mut lta, REGISTER_DAT)?;
    }
    let first = &lta.xforms[0];
    o.xfm.clone_from(&first.m_l);
    let s = &first.src;
    let mut m = mri_alloc_header(g, r.out, r.err, s.width, s.height, s.depth, MRI_UCHAR, 1)?;
    mri_copy_vol_geom_to_mri(&mut m, s);
    o.reg_targ = Some(m.vg.clone());
    Ok(Some(1))
}

/// `check_options()`.
pub fn check(
    g: &mut Globals,
    r: &mut Run,
    env: &Environment,
    o: &mut Options,
) -> Result<(), Fatal> {
    if o.srcsubject.is_none() {
        return Err(stop(r, "ERROR: no source subject specified"));
    }
    let from_file = o.use_surf_src == SurfSrc::File && o.patch_file.is_none();
    if o.srcval.is_none() && from_file {
        return Err(stop(r, "A source value path must be supplied"));
    }
    let per_vertex = |s: &str| {
        ["w", "curv", "paint"]
            .iter()
            .any(|t| s.eq_ignore_ascii_case(t))
    };
    if from_file {
        let name = o.srcval.clone().unwrap_or_default();
        if !per_vertex(&o.srctypestring) && o.srctype == MRI_VOLUME_TYPE_UNKNOWN {
            o.srctype = mri_identify(g, r.dir, env, r.out, r.err, &name)?;
            if o.srctype == MRI_VOLUME_TYPE_UNKNOWN {
                return Err(stop(
                    r,
                    &format!("ERROR: could not determine type of {name}"),
                ));
            }
        }
    } else if o.srcval.is_some() {
        return Err(stop(r, "ERROR: cannot spec both --sval-xyz and --sval"));
    }
    if o.trgsubject.is_none() {
        return Err(stop(r, "ERROR: no target subject specified"));
    }
    if o.trgval.is_none() && o.rms_dat.is_none() {
        return Err(stop(r, "A target value path must be supplied"));
    }
    if !o.use_surf_targ
        && o.use_surf_src != SurfSrc::Annot
        && o.rms_dat.is_none()
        && o.patch_file.is_none()
    {
        let name = o.trgval.clone().unwrap_or_default();
        if !per_vertex(&o.trgtypestring) && o.trgtype == MRI_VOLUME_TYPE_UNKNOWN {
            o.trgtype = mri_identify(g, r.dir, env, r.out, r.err, &name)?;
            if o.trgtype == MRI_VOLUME_TYPE_UNKNOWN {
                return Err(stop(
                    r,
                    &format!("ERROR: could not determine type of {name}"),
                ));
            }
        }
    } else if !matches!(
        o.use_surf_src,
        SurfSrc::Xyz | SurfSrc::TalXyz | SurfSrc::Annot
    ) && o.patch_file.is_none()
    {
        return Err(stop(
            r,
            "ERROR: must use --sval-xyz or --sval-tal-xyz with --tval-xyz",
        ));
    }
    for (reg, which) in [(&mut o.srcsurfreg, "Source"), (&mut o.trgsurfreg, "Target")] {
        match reg {
            None => *reg = Some("sphere.reg".to_owned()),
            Some(name) => {
                let _ = writeln!(r.out, "{which} registration surface changed to {name}");
            }
        }
    }
    if o.srchemi.is_none() {
        return Err(stop(r, "ERROR: no hemifield specified"));
    }
    if o.trghemi.is_none() {
        g.notices.add(
            &FS_1913,
            format!("{NAME}: --srchemi without --trghemi: FreeSurfer crashes"),
        );
        if !g.notices.reproduce() {
            return Err(stop(r, "ERROR: no target hemifield specified"));
        }
    }
    if o.fwhm != 0.0 && o.n_smooth != 0 {
        return Err(stop(
            r,
            "ERROR: cannot specify --fwhm-out and --nsmooth-out",
        ));
    }
    if o.fwhm_input != 0.0 && o.n_smooth_input != 0 {
        return Err(stop(r, "ERROR: cannot specify --fwhm-in and --nsmooth-in"));
    }
    if o.norm_var && !o.synth {
        let _ = writeln!(
            r.out,
            "WARNING: variance normalization turned on but not synthesizing"
        );
    }
    if o.use_cortex_label {
        let label =
            |h: &Option<String>| format!("{}.cortex.label", h.as_deref().unwrap_or("(null)"));
        o.label_file_input = Some(label(&o.srchemi));
        o.label_file = Some(label(&o.trghemi));
    }
    Ok(())
}

/// `dump_options(stdout)`.
pub fn dump(g: &mut Globals, r: &mut Run, env: &Environment, o: &Options, argv: &[String]) {
    let user = ver_user(g, r.env);
    let u = system::uname(r.env);
    let (sysname, nodename, machine) = u
        .map(|u| (u.sysname, u.nodename, u.machine))
        .unwrap_or_default();
    let cwd = system::cwd(r.dir).unwrap_or_default();
    let sd = env.get("SUBJECTS_DIR").cloned().unwrap_or_default();
    let s = |x: &Option<String>| x.clone().unwrap_or_else(|| "(null)".to_owned());
    let gf = |x: f64| format_double("%g", x).unwrap_or_default();
    let _ = write!(
        r.out,
        "\n{}\n\nsetenv SUBJECTS_DIR {}\ncd {cwd}\n{}\n\nsysname  {sysname}\nhostname {nodename}\nmachine  {machine}\n\
         user     {user}\nsrcsubject = {}\nsrcval     = {}\nsrctype    = {}\ntrgsubject = {}\ntrgval     = {}\n\
         trgtype    = {}\nsrcsurfreg = {}\ntrgsurfreg = {}\nsrchemi    = {}\ntrghemi    = {}\nframe      = {}\n\
         fwhm-in    = {}\nfwhm-out   = {}\nlabel-src  = {}\nlabel-trg  = {}\nOKToRevFaceOrder  = {}\nUseDualHemi = {}\n",
        get_version(),
        sd.to_string_lossy(),
        argv2cmdline(argv),
        s(&o.srcsubject),
        s(&o.srcval),
        o.srctypestring,
        s(&o.trgsubject),
        s(&o.trgval),
        o.trgtypestring,
        s(&o.srcsurfreg),
        s(&o.trgsurfreg),
        s(&o.srchemi),
        s(&o.trghemi),
        o.framesave,
        gf(o.fwhm_input),
        gf(o.fwhm),
        s(&o.label_file_input),
        s(&o.label_file),
        i32::from(!o.no_rev_face_order),
        i32::from(o.dual_hemi)
    );
}
