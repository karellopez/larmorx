// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_normalize`'s program (`mri_ca_normalize/mri_ca_normalize.cpp` 150-954 of FreeSurfer
//! 8.2.0; track D's relay 62, queue item 3.3-14): the entry point [`run`] (registered as
//! `mri_ca_normalize` in the crate's `PROGRAMS`), [`main`] and the options ([`get_option`]).
//!
//! `mri_ca_normalize [options] <input> ... <atlas.gca> <transform> <output> ...` (recon-all: `-c
//! ctrl_pts.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta
//! norm.mgz`). The version options; the options while the next argument starts with `-`
//! (upper-cased in place, then compared; the rest by their first letter); fewer than four
//! arguments left: the usage, `ERROR_BADPARM`. The atlas read and edited (`-novar`, `-lh`, `-rh`,
//! `-nocerebellum`, `-renorm`), each input read (made positive; with `-mask` its voxels outside
//! the closed mask cleared; `-t2mask`, `-amask`), the atlas mapped to the inputs (FLASH and
//! parameter atlases) and the inputs' intensities scaled to it; then for 1 to `-n` (3) regions per
//! structure the control points of the white matter structures and a normalization by them; the
//! outputs, the control-point volume (`-c`); status 0.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mri-ca-normalize.md`):
//! FS-1464 (`-debug_voxel` without a control-point volume), FS-1465 and FS-1474 (an option missing
//! its values), FS-1468 (`-seg` with `-long`), FS-1470 (the T2 volume's message), FS-1471
//! (`-renorm`'s lines), FS-1473 (an odd number of arguments: an output name missing); those of
//! [`super::control`], [`super::seg`] and `larmorx_freesurfer_gca::normchan`.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1464, FS_1465, FS_1468, FS_1470, FS_1471, FS_1473, FS_1474};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::diag::{DIAG_WRITE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{nint, str_upper};
use larmorx_freesurfer_core::version::{get_all_info, handle_version_option};
use larmorx_freesurfer_filter::t2mask::mri_mask_with_t2_and_aparc_aseg;
use larmorx_freesurfer_gca::edit::{
    gca_remove_hemi, gca_remove_label, gca_renormalize_intensities, gca_renormalize_to_example,
};
use larmorx_freesurfer_gca::flash::{
    gca_create_flash_gca_from_flash_gca, gca_create_flash_gca_from_parameter_gca,
    gca_renormalize_to_flash,
};
use larmorx_freesurfer_gca::gca::{GCA_FLASH, GCA_PARAM, Gca, gca_prior_to_node};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_gca::gcam_init::gca_unify_variance;
use larmorx_freesurfer_gca::histoscale::gca_histo_scale_image_intensities;
use larmorx_freesurfer_gca::normchan::{
    gca_compute_sample_coords, gca_normalize_samples_all_channels,
    gca_regularize_conditional_densities,
};
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::samples::{
    GcaSample, gca_find_all_samples, prior_to_template_matrix, template_to_prior_matrix,
};
use larmorx_freesurfer_gca::samplesio::gca_transform_and_write_samples;
use larmorx_freesurfer_gca::transform::{Transform, transform_read};
use larmorx_freesurfer_io::mriio::{mri_add_command_line, mri_read_volume, mri_write};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc_sequence, mri_copy_header, mri_free,
};
use larmorx_freesurfer_volume::arith::{
    Pair, mri_clone, mri_copy_frame, mri_replace_values, mri_val_range, mri_val_range_frame,
};
use larmorx_freesurfer_volume::cma::{
    Brain_Stem, Left_Cerebellum_Cortex, Left_Cerebellum_White_Matter, Left_Cerebral_White_Matter,
    Right_Cerebellum_Cortex, Right_Cerebellum_White_Matter, Right_Cerebral_White_Matter,
};
use larmorx_freesurfer_volume::io_frames::mri_write_frame;
use larmorx_freesurfer_volume::labels::{mri_erase_border_planes, mri_make_positive};
use larmorx_freesurfer_volume::mriset::{mri_close, mri_dilate, mri_mask};
use larmorx_freesurfer_volume::resize::mri_change_type;
use larmorx_freesurfer_volumes::mri_mask::main::Cout;

use super::control::{
    Ctx, DEFAULT_DESIRED_WHITE_MATTER_VALUE, MAX_WM_BIAS_PCT, MIN_WM_BIAS_PCT,
    copy_ctrl_points_from_volume, copy_ctrl_points_to_volume, discard_unlikely_control_points,
    fill_in_sample_means, find_control_points,
};
use super::seg::{long_ctrl_volume, normalize_from_segmentation_volume};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_ca_normalize";

/// `mri_ca_normalize.help.xml`, the text `usage_exit` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mri_ca_normalize.help.xml");

/// A crash's status (SIGSEGV).
pub const SEGFAULT: i32 = 139;
/// `MM_FROM_EXTERIOR`: how far into the brain mask the T2 masking erases bright voxels.
const MM_FROM_EXTERIOR: i32 = 5;
/// `WM_EDITED_OFF_VAL`.
const WM_EDITED_OFF_VAL: f32 = 1.0;
/// `GCA_NO_CEREBELLUM`.
const GCA_NO_CEREBELLUM: i32 = 0x0080;
/// `GCA_DEFAULT_NOISE_PARAMETER`.
const GCA_DEFAULT_NOISE_PARAMETER: f64 = 1.0;
/// `DEFAULT_CTL_POINT_PCT`.
const DEFAULT_CTL_POINT_PCT: f64 = 0.25;

/// `normalization_structures`.
pub const NORMALIZATION_STRUCTURES: [i32; 5] = [
    Left_Cerebral_White_Matter,
    Right_Cerebral_White_Matter,
    Left_Cerebellum_White_Matter,
    Right_Cerebellum_White_Matter,
    Brain_Stem,
];

/// C's `printf` of one number with `fmt`.
pub fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}

/// `RADIANS(deg)`, `DEGREES(rad)` (`include/macros.h`).
fn radians(deg: f64) -> f64 {
    sse::div64(
        sse::mul64(sse::mul64(2.0, std::f64::consts::PI), deg),
        360.0,
    )
}
fn degrees(rad: f64) -> f64 {
    sse::div64(
        sse::mul64(360.0, rad),
        sse::mul64(2.0, std::f64::consts::PI),
    )
}

/// The settings the options give (the file-scope variables of `mri_ca_normalize.cpp`).
pub struct Options {
    pub extra_norm_range: f64,
    pub dilate_mask: i32,
    pub noedit: i32,
    pub remove_cerebellum: bool,
    pub remove_lh: bool,
    pub remove_rh: bool,
    pub file_only: bool,
    pub normalized_transformed_sample_fname: Option<String>,
    pub t2_mask_fname: Option<String>,
    pub t2_thresh: f64,
    pub aparc_aseg_fname: Option<String>,
    pub mask_fname: Option<String>,
    pub sample_fname: Option<String>,
    pub ctl_point_fname: Option<String>,
    pub novar: bool,
    pub bias_sigma: f64,
    pub min_prior: f32,
    /// `-diag`'s file, opened for writing and closed at the end (nothing is written to it).
    pub diag_fp: Option<std::fs::File>,
    pub mri_aseg: Option<Mri>,
    pub aseg_thresh: f32,
    pub seg_fname: Option<String>,
    pub long_seg_fname: Option<String>,
    pub renormalization_fname: Option<String>,
    pub tr: f64,
    pub te: f64,
    pub alpha: f64,
    pub tissue_parms_fname: Option<String>,
    pub example_t1: Option<String>,
    pub example_segmentation: Option<String>,
    pub ctl_point_pct: f64,
    pub nregions: i32,
    pub ctrl_point_fname: Option<String>,
    pub read_ctrl_point_fname: Option<String>,
    /// `-debug_node`'s `Ggca_x`, `Ggca_y`, `Ggca_z` (diagnostics only).
    pub ggca: [i32; 3],
}

impl Options {
    fn new() -> Options {
        Options {
            extra_norm_range: 0.0,
            dilate_mask: 0,
            noedit: 0,
            remove_cerebellum: false,
            remove_lh: false,
            remove_rh: false,
            file_only: false,
            normalized_transformed_sample_fname: None,
            t2_mask_fname: None,
            t2_thresh: 0.0,
            aparc_aseg_fname: None,
            mask_fname: None,
            sample_fname: None,
            ctl_point_fname: None,
            novar: false,
            bias_sigma: 4.0,
            min_prior: 0.6,
            diag_fp: None,
            mri_aseg: None,
            aseg_thresh: 0.0,
            seg_fname: None,
            long_seg_fname: None,
            renormalization_fname: None,
            tr: 0.0,
            te: 0.0,
            alpha: 0.0,
            tissue_parms_fname: None,
            example_t1: None,
            example_segmentation: None,
            ctl_point_pct: DEFAULT_CTL_POINT_PCT,
            nregions: 3,
            ctrl_point_fname: None,
            read_ctrl_point_fname: None,
            ggca: [-1, -1, -1],
        }
    }
}

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut Cout,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b Path>,
}

/// `mri_ca_normalize`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.stderr.read_write = system::stderr_read_write();
    let status = run_with(
        &mut g,
        args,
        &settings.env,
        settings.dir.as_deref(),
        settings.threads,
        out,
        err,
    );
    g.notices.print(err);
    status
}

/// [`run`] with the caller's state (`g`: its mode; its notices kept for the caller), the
/// environment, the folder relative names start in and the thread count (0: every logical CPU).
pub fn run_with(
    g: &mut Globals,
    args: &[String],
    env: &Environment,
    dir: Option<&Path>,
    threads: usize,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    g.threads = larmorx_freesurfer_core::romp::run_threads(threads);
    let mut cout = Cout::new(g);
    let status = {
        let mut terr = log::TrackedErr::new(g, &mut *err);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env,
            dir,
        };
        match main(g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    let keep = if matches!(status, 134 | 136 | 139) && g.notices.reproduce() {
        cout.kept_by_crash()
    } else {
        cout.buf.len()
    };
    let _ = out.write_all(&cout.buf[..keep]);
    let _ = out.flush();
    status
}

/// `usage_exit(code)`: the help (`outputHelpXml`), then `exit(code)`.
fn usage_exit(g: &mut Globals, r: &mut Run, code: i32) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(code)
}

/// An option's `i`-th value (`argv[1 + i]`): the argument, or past the arguments FreeSurfer's
/// `NULL` (the first place past them) or the environment's strings (the places after).
enum Arg {
    Given(String),
    Null,
    Environment,
}

/// What [`value`] gives the option.
enum Value {
    Str(Option<String>),
    /// The run ends (a crash with `reproduce`, the clear error by default).
    End(Fatal),
}

/// The option `arg`'s `i`-th value as a string (FS-1465, FS-1474: past the arguments FreeSurfer
/// reads its `NULL`, printed `(null)`, or the environment's strings: `reproduce` an empty string
/// there; by default a clear error, status 1).
fn value(g: &mut Globals, r: &mut Run, rest: &[String], i: usize, n: usize) -> Value {
    let a = if i < rest.len() {
        Arg::Given(rest[i].clone())
    } else if i == rest.len() {
        Arg::Null
    } else {
        Arg::Environment
    };
    let opt = &rest[0];
    match a {
        Arg::Given(s) => Value::Str(Some(s)),
        Arg::Null | Arg::Environment => {
            let env = matches!(a, Arg::Environment);
            if env {
                g.notices.add(
                    &FS_1474,
                    format!("{NAME}: option '{opt}' without its values: FreeSurfer reads the environment's strings past its arguments"),
                );
            } else {
                g.notices.add(
                    &FS_1465,
                    format!("{NAME}: option '{opt}' without its value(s): FreeSurfer reads the end of its arguments (NULL)"),
                );
            }
            if !g.notices.reproduce() {
                let _ = r.out.flush();
                let _ = writeln!(r.err, "{NAME}: option {opt} needs {n} value(s)");
                return Value::End(Fatal::Exit(1));
            }
            Value::Str(if env { Some(String::new()) } else { None })
        }
    }
}

/// A numeric value: as [`value`]; FreeSurfer's `atof`/`atoi` of its `NULL` crashes.
fn number(
    g: &mut Globals,
    r: &mut Run,
    rest: &[String],
    i: usize,
    n: usize,
) -> Result<Vec<u8>, Fatal> {
    match value(g, r, rest, i, n) {
        Value::End(f) => Err(f),
        Value::Str(Some(s)) => Ok(s.into_bytes()),
        Value::Str(None) => Err(Fatal::Exit(SEGFAULT)),
    }
}

/// A string value (`None`: FreeSurfer's `NULL`).
fn string(
    g: &mut Globals,
    r: &mut Run,
    rest: &[String],
    i: usize,
    n: usize,
) -> Result<Option<String>, Fatal> {
    match value(g, r, rest, i, n) {
        Value::End(f) => Err(f),
        Value::Str(s) => Ok(s),
    }
}

/// `%s` of a C string (`(null)` for `NULL`).
fn s(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or("(null)")
}

/// `MRIread(name)`.
fn read(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Mri>, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own. `rest[0]` is upper-cased in place past its dash (`StrUpper(option)`).
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &mut [String],
) -> Result<usize, Fatal> {
    let upper = format!("-{}", str_upper(&rest[0][1..]));
    rest[0] = upper.clone();
    let option = &upper[1..];
    let rest: &[String] = rest;
    macro_rules! num {
        ($i:expr, $n:expr) => {
            number(g, r, rest, $i, $n)?
        };
    }
    macro_rules! st {
        ($i:expr, $n:expr) => {
            string(g, r, rest, $i, $n)?
        };
    }
    match option {
        "FSAMPLES" => {
            o.sample_fname = st!(1, 1);
            let _ = writeln!(r.out, "writing control points to {}...", s(&o.sample_fname));
            return Ok(1);
        }
        "-HELP" | "-USAGE" => return Err(usage_exit(g, r, 0)),
        "T2MASK" => {
            o.t2_mask_fname = st!(1, 2);
            o.t2_thresh = atof(&num!(2, 2));
            let _ = writeln!(
                r.out,
                "using T2 volume {} thresholded at {} to mask input volume...",
                s(&o.t2_mask_fname),
                cf("%f", o.t2_thresh)
            );
            return Ok(2);
        }
        "EXTRA_NORM" => {
            o.extra_norm_range = atof(&num!(1, 1));
            let _ = writeln!(
                r.out,
                "expanding norm range to [{} --> {}]",
                cf(
                    "%2.1f",
                    (1.0 - o.extra_norm_range)
                        * MIN_WM_BIAS_PCT
                        * DEFAULT_DESIRED_WHITE_MATTER_VALUE
                ),
                cf(
                    "%2.1f",
                    (1.0 + o.extra_norm_range)
                        * MAX_WM_BIAS_PCT
                        * DEFAULT_DESIRED_WHITE_MATTER_VALUE
                )
            );
            return Ok(1);
        }
        "AMASK" => {
            o.aparc_aseg_fname = st!(1, 3);
            o.t2_mask_fname = st!(2, 3);
            o.t2_thresh = atof(&num!(3, 3));
            let _ = writeln!(
                r.out,
                "using aparc+aseg vol {} and T2 volume {} thresholded at {} to mask input volume...",
                s(&o.aparc_aseg_fname),
                s(&o.t2_mask_fname),
                cf("%f", o.t2_thresh)
            );
            return Ok(3);
        }
        "MASK" => {
            o.mask_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "using MR volume {} to mask input volume...",
                s(&o.mask_fname)
            );
            return Ok(1);
        }
        "ASEG" => {
            let name = st!(1, 2);
            let Some(name) = name else {
                // MRIread(NULL)
                return Err(Fatal::Exit(SEGFAULT));
            };
            let Some(m) = read(g, r, &name)? else {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not read aseg volume from {name}"),
                )?;
                unreachable!("ErrorExit ends the program")
            };
            o.mri_aseg = Some(m);
            o.aseg_thresh = atof(&num!(2, 2)) as f32;
            let _ = writeln!(
                r.out,
                "using top {}% of white matter aseg volume {name} to do first pass normalization...",
                cf("%2.2f", f64::from(sse::mul(o.aseg_thresh, 100.0)))
            );
            return Ok(2);
        }
        "SEG" => {
            o.seg_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "using segmentation volume {} to generate control points...",
                s(&o.seg_fname)
            );
            return Ok(1);
        }
        "LONG" => {
            o.long_seg_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "using longitudinal segmentation volume {} to generate control points...",
                s(&o.long_seg_fname)
            );
            return Ok(1);
        }
        "NOEDIT" => {
            o.noedit = atoi(&num!(1, 1));
            let _ = writeln!(
                r.out,
                "{}removing edited off voxels in the mask",
                if o.noedit != 0 { "not " } else { "" }
            );
            return Ok(1);
        }
        "LH" => {
            o.remove_rh = true;
            let _ = writeln!(r.out, "removing right hemisphere labels");
            return Ok(0);
        }
        "RH" => {
            o.remove_lh = true;
            let _ = writeln!(r.out, "removing left hemisphere labels");
            return Ok(0);
        }
        "NOCEREBELLUM" => {
            o.remove_cerebellum = true;
            let _ = writeln!(r.out, "removing cerebellum from atlas");
            return Ok(0);
        }
        "FONLY" => {
            o.ctl_point_fname = st!(1, 1);
            o.file_only = true;
            let _ = writeln!(
                r.out,
                "only using control points from file {}",
                s(&o.ctl_point_fname)
            );
            return Ok(1);
        }
        "SIGMA" => {
            o.bias_sigma = atof(&num!(1, 1));
            let _ = writeln!(
                r.out,
                "smoothing bias field with sigma = {}",
                cf("%2.1f", o.bias_sigma)
            );
            return Ok(1);
        }
        "DILATE" | "DILATE_MASK" => {
            let v = atof(&num!(1, 1));
            o.dilate_mask = larmorx_freesurfer_gca::gca::to_int(g, v, NAME);
            let _ = writeln!(r.out, "dilating brain mask {} times", o.dilate_mask);
            return Ok(1);
        }
        "DIAG" => {
            let name = st!(1, 1);
            let opened = name.as_deref().and_then(|n| {
                match std::fs::File::create(larmorx_freesurfer_core::utils::resolve(r.dir, n)) {
                    Ok(f) => Some(f),
                    Err(e) => {
                        g.errno = log::errno_of(&e).unwrap_or(2);
                        None
                    }
                }
            });
            if name.is_none() {
                // fopen(NULL, "w"): the system refuses the address
                g.errno = 14;
            }
            let Some(f) = opened else {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not open diag file {} for writing", s(&name)),
                )?;
                unreachable!("ErrorExit ends the program")
            };
            o.diag_fp = Some(f);
            let _ = writeln!(r.out, "opening diag file {} for writing", s(&name));
            return Ok(1);
        }
        "DEBUG_VOXEL" => {
            g.gx = atoi(&num!(1, 3));
            g.gy = atoi(&num!(2, 3));
            g.gz = atoi(&num!(3, 3));
            let _ = writeln!(r.out, "debugging voxel ({}, {}, {})", g.gx, g.gy, g.gz);
            return Ok(3);
        }
        "DEBUG_NODE" => {
            o.ggca[0] = atoi(&num!(1, 3));
            o.ggca[1] = atoi(&num!(2, 3));
            o.ggca[2] = atoi(&num!(3, 3));
            let _ = writeln!(
                r.out,
                "debugging node ({}, {}, {})",
                o.ggca[0], o.ggca[1], o.ggca[2]
            );
            return Ok(3);
        }
        "TR" => {
            o.tr = atof(&num!(1, 1));
            let _ = writeln!(r.out, "using TR={} msec", cf("%2.1f", o.tr));
            return Ok(1);
        }
        "EXAMPLE" => {
            o.example_t1 = st!(1, 2);
            o.example_segmentation = st!(2, 2);
            let _ = writeln!(
                r.out,
                "using {} and {} as example T1 and segmentations respectively.",
                s(&o.example_t1),
                s(&o.example_segmentation)
            );
            return Ok(2);
        }
        "TE" => {
            o.te = atof(&num!(1, 1));
            let _ = writeln!(r.out, "using TE={} msec", cf("%2.1f", o.te));
            return Ok(1);
        }
        "ALPHA" => {
            o.alpha = radians(atof(&num!(1, 1)));
            let _ = writeln!(
                r.out,
                "using alpha={} degrees",
                cf("%2.0f", degrees(o.alpha))
            );
            return Ok(1);
        }
        "NSAMPLES" => {
            o.normalized_transformed_sample_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "writing  transformed normalization control points to {}...",
                s(&o.normalized_transformed_sample_fname)
            );
            return Ok(1);
        }
        "RENORM" | "RENORMALIZE" => {
            o.renormalization_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "renormalizing using predicted intensity values in {}...",
                s(&o.renormalization_fname)
            );
            return Ok(1);
        }
        "FLASH" => {
            o.tissue_parms_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "using FLASH forward model and tissue parms in {} to predict intensity values...",
                s(&o.tissue_parms_fname)
            );
            return Ok(1);
        }
        "PRIOR" => {
            o.min_prior = atof(&num!(1, 1)) as f32;
            let _ = writeln!(
                r.out,
                "using prior threshold {}",
                cf("%2.2f", f64::from(o.min_prior))
            );
            return Ok(1);
        }
        "NOVAR" => {
            o.novar = true;
            let _ = writeln!(r.out, "not using variance estimates");
            return Ok(0);
        }
        _ => {}
    }
    match option.as_bytes().first().copied() {
        Some(b'R') => {
            o.read_ctrl_point_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "reading control point volume from {}",
                s(&o.read_ctrl_point_fname)
            );
            Ok(1)
        }
        Some(b'C') => {
            o.ctrl_point_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "writing control point volume to {}",
                s(&o.ctrl_point_fname)
            );
            Ok(1)
        }
        Some(b'W') => {
            g.gdiag |= DIAG_WRITE;
            Ok(0)
        }
        Some(b'N') => {
            o.nregions = atoi(&num!(1, 1));
            let _ = writeln!(
                r.out,
                "using {} regions/struct for normalization",
                o.nregions
            );
            Ok(1)
        }
        Some(b'F') => {
            o.ctl_point_fname = st!(1, 1);
            let _ = writeln!(
                r.out,
                "reading manually defined control points from {}",
                s(&o.ctl_point_fname)
            );
            Ok(1)
        }
        Some(b'V') => {
            g.gdiag_no = atoi(&num!(1, 1));
            Ok(1)
        }
        Some(b'?') | Some(b'H') | Some(b'U') => Err(usage_exit(g, r, 0)),
        Some(b'P') => {
            o.ctl_point_pct = atof(&num!(1, 1));
            let _ = writeln!(
                r.out,
                "using top {}% wm points as control points....",
                cf("%2.1f", 100.0 * o.ctl_point_pct)
            );
            Ok(1)
        }
        _ => {
            let _ = writeln!(r.out, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// `-renorm`'s file (`main` 277-316): its lines (`fgetl` of 199 bytes) counted (`reading <n>
/// labels from <file>...`), then each read by `sscanf("%e  %e")` as a label (the first number
/// made an `int`) and an intensity. A file that cannot be opened: `could not read <file>`,
/// `ERROR_NOFILE` (a folder opens and holds no line). FS-1471: a line that does not give both
/// numbers leaves FreeSurfer's variables as the line before set them (the first line: never set);
/// `reproduce` keeps the previous values (0 before the first), by default a clear error, status 1.
fn read_renormalization(
    g: &mut Globals,
    r: &mut Run,
    fname: &str,
) -> Result<(Vec<i32>, Vec<f32>), Fatal> {
    use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
    let bytes = match std::fs::read(larmorx_freesurfer_core::utils::resolve(r.dir, fname)) {
        Ok(b) => b,
        Err(e) if log::errno_of(&e) == Some(21) => {
            // a folder opens; reading it fails with EISDIR
            g.errno = 21;
            Vec::new()
        }
        Err(e) => {
            g.errno = log::errno_of(&e).unwrap_or(2);
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not read {fname}"),
            )?;
            unreachable!("ErrorExit ends the program")
        }
    };
    let mut cur = std::io::Cursor::new(&bytes[..]);
    let mut lines = Vec::new();
    while let Some(l) = larmorx_freesurfer_core::utils::fgetl(&mut cur, 199) {
        lines.push(l);
    }
    let _ = writeln!(r.out, "reading {} labels from {fname}...", lines.len());
    let (mut f1, mut f2) = (0f32, 0f32);
    let mut labels = Vec::with_capacity(lines.len());
    let mut intensities = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let mut b = Bytes::new(line);
        let mut sc = Scanf::new(&mut b);
        let mut errno = g.errno;
        let a = sc.f(&mut errno, true);
        sc.text(&mut errno, b"  ");
        let c = if a.is_some() {
            sc.f(&mut errno, true)
        } else {
            None
        };
        sc.finish(&mut errno);
        g.errno = errno;
        if let Some(v) = a {
            f1 = v;
        }
        if let Some(v) = c {
            f2 = v;
        }
        if a.is_none() || c.is_none() {
            g.notices.add(
                &FS_1471,
                format!("{NAME}: line {} of {fname} does not hold a label and an intensity: FreeSurfer keeps the values before it (never set before the first)", i + 1),
            );
            if !g.notices.reproduce() {
                let _ = r.out.flush();
                let _ = writeln!(
                    r.err,
                    "{NAME}: {fname}: line {} does not hold a label and an intensity",
                    i + 1
                );
                return Err(Fatal::Exit(1));
            }
        }
        labels.push(larmorx_freesurfer_gca::gca::to_int(g, f64::from(f1), NAME));
        intensities.push(f2);
    }
    Ok((labels, intensities))
}

/// `-t2mask` / `-amask` on one input (`main` 407-425): the T2 volume (FS-1470: FreeSurfer's
/// message when it cannot be read names `-mask`'s file, `(null)` without one; by default the T2
/// volume's name), the aparc+aseg volume when given, `MRImask_with_T2_and_aparc_aseg` with
/// `MM_FROM_EXTERIOR` (5), both freed (`MRIfree` of no aparc+aseg prints `MRIfree: null pointer`).
fn t2_mask(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    mri_tmp: &mut Mri,
    t2_name: &str,
) -> Result<(), Fatal> {
    let Some(mri_t2) = read(g, r, t2_name)? else {
        let named = o.mask_fname.clone().unwrap_or_else(|| "(null)".to_owned());
        let shown = if named != t2_name {
            g.notices.add(
                &FS_1470,
                format!("{NAME}: the message about the T2 volume {t2_name} that cannot be read names {named}"),
            );
            if g.notices.reproduce() {
                named
            } else {
                t2_name.to_owned()
            }
        } else {
            named
        };
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not open T2 mask volume {shown}.\n"),
        )?;
        unreachable!("ErrorExit ends the program")
    };
    let mut aseg: Option<Mri> = None;
    if let Some(a) = o.aparc_aseg_fname.as_deref() {
        let Some(m) = read(g, r, a)? else {
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not open aparc+aseg volume {a}.\n"),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        aseg = Some(m);
    }
    mri_mask_with_t2_and_aparc_aseg(
        g,
        r.out,
        r.err,
        r.env,
        Pair::Same(mri_tmp),
        &mri_t2,
        aseg.as_mut(),
        o.t2_thresh as f32,
        MM_FROM_EXTERIOR,
    )?;
    mri_free(g, r.err, &mut Some(mri_t2));
    mri_free(g, r.err, &mut aseg);
    Ok(())
}

/// `-mask` on one input (`main` 378-406): the mask read, its edited-off voxels (1) cleared unless
/// `-noedit`, closed, dilated `-dilate` times; the input's voxels outside it cleared.
fn brain_mask(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    mri_tmp: &mut Mri,
    mask_fname: &str,
) -> Result<(), Fatal> {
    let Some(mut mask) = read(g, r, mask_fname)? else {
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not open mask volume {mask_fname}.\n"),
        )?;
        unreachable!("ErrorExit ends the program")
    };
    if o.noedit == 0 {
        mri_replace_values(
            g,
            r.out,
            r.err,
            Pair::Same(&mut mask),
            WM_EDITED_OFF_VAL,
            0.0,
        )?;
    }
    mri_close(g, r.out, r.err, Pair::Same(&mut mask))?;
    if o.dilate_mask != 0 {
        let mut tmp = mri_clone(g, r.out, r.err, &mask, None)?.unwrap_new();
        let _ = writeln!(r.out, "dilating mask {} times", o.dilate_mask);
        for _ in 0..o.dilate_mask {
            mri_dilate(g, r.out, r.err, Pair::Given(&mask, &mut tmp))?;
            mri_copy(g, r.out, r.err, &tmp, Some(&mut mask))?;
        }
    }
    mri_mask(g, r.out, r.err, r.env, Pair::Same(mri_tmp), &mask, 0, 0.0)?;
    Ok(())
}

/// `mri_ca_normalize`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let cmdline = get_all_info(g, r.env, &argv, NAME);
    let (nargs, mut argv) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    larmorx_freesurfer_core::random::set_random_seed(g, -1);
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let mut o = Options::new();
    let mut argc = argv.len() as isize;
    let mut at = 1usize;
    while argc > 1 && argv.get(at).is_some_and(|a| a.starts_with('-')) {
        let nargs = get_option(g, r, &mut o, &mut argv[at..])?;
        argc -= nargs as isize + 1;
        at += nargs + 1;
    }
    if argc < 5 {
        log::error_exit(
            g,
            r.err,
            ERROR_BADPARM,
            &format!(
                "usage: {NAME} [<options>] <inbrain1> <inbrain2> ... <atlas> <transform file> <output1> <output2> ...\n"
            ),
        )?;
    }
    let pos: Vec<String> = argv[at.min(argv.len())..].to_vec();
    let ninputs = ((argc - 2) / 2) as usize;
    let _ = writeln!(
        r.out,
        "reading {ninputs} input volume{}",
        if ninputs > 1 { "s" } else { "" }
    );
    // the last output's name past the arguments when they are an odd number (FS-1473)
    let mut out_names: Vec<Option<String>> = (0..ninputs)
        .map(|i| pos.get(2 + ninputs + i).cloned())
        .collect();
    if out_names.iter().any(Option::is_none) {
        g.notices.add(
            &FS_1473,
            format!(
                "{NAME}: {} arguments after the options: the last output's name is missing (FreeSurfer reads past its arguments when it writes it and crashes)",
                pos.len()
            ),
        );
        if !g.notices.reproduce() {
            let _ = r.out.flush();
            let _ = writeln!(
                r.err,
                "{NAME}: {} arguments after the options: expected the inputs, the atlas, the transform and as many outputs as inputs",
                pos.len()
            );
            return Err(Fatal::Exit(1));
        }
    }
    let gca_fname = pos[ninputs].clone();
    let xform_fname = pos[1 + ninputs].clone();
    let mut mri_ctrl: Option<Mri> = None;
    if let Some(f) = o.read_ctrl_point_fname.clone() {
        let Some(m) = read(g, r, &f)? else {
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not read precomputed control points from {f}"),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        mri_ctrl = Some(m);
    }
    let start = Timer::new();
    let _ = writeln!(r.out, "reading atlas from '{gca_fname}'...");
    let _ = r.out.flush();
    if let Some(f) = o.long_seg_fname.clone() {
        // a segmentation made a control-point volume
        let Some(seg) = read(g, r, &f)? else {
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not read segmentation volume {f}"),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        mri_ctrl = Some(long_ctrl_volume(g, r, &seg, &NORMALIZATION_STRUCTURES)?);
    }
    let mut gca: Option<Gca> = None;
    let mut transform: Option<Transform> = None;
    if o.seg_fname.is_none() {
        let Some(mut a) = gca_read(g, r.out, r.err, r.dir, &gca_fname)? else {
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not open GCA {gca_fname}.\n"),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        let _ = writeln!(r.out, "reading transform from '{xform_fname}'...");
        if a.ninputs != ninputs as i32 {
            log::error_exit(
                g,
                r.err,
                ERROR_BADPARM,
                &format!(
                    "gca has {} frames, but {ninputs} inputs specified\n",
                    a.ninputs
                ),
            )?;
        }
        let _ = r.out.flush();
        let t = transform_read(g, r.out, r.err, r.env, r.dir, &xform_fname)?;
        let Some(t) = t else {
            log::error_exit(
                g,
                r.err,
                ERROR_BADPARM,
                &format!("{NAME}: could not open xform file {xform_fname}"),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        transform = Some(t);
        if o.novar {
            gca_unify_variance(&mut a);
        }
        if o.remove_lh {
            // for exvivo contrast
            gca_remove_hemi(g, &mut a, true)?;
        }
        if o.remove_rh {
            gca_remove_hemi(g, &mut a, false)?;
        }
        if o.remove_cerebellum {
            for l in [
                Brain_Stem,
                Left_Cerebellum_Cortex,
                Left_Cerebellum_White_Matter,
                Right_Cerebellum_White_Matter,
                Right_Cerebellum_Cortex,
            ] {
                gca_remove_label(&mut a, l);
            }
            a.flags |= GCA_NO_CEREBELLUM;
        }
        if let Some(fname) = o.renormalization_fname.clone() {
            let (labels, intensities) = read_renormalization(g, r, &fname)?;
            gca_renormalize_intensities(g, r.out, r.err, &mut a, &labels, &intensities, -1)?;
        }
        gca = Some(a);
    }
    if o.long_seg_fname.is_some() {
        // longitudinal analysis: regularize the means
        match gca.as_mut() {
            Some(a) => gca_regularize_conditional_densities(g, a, 0.5),
            None => {
                g.notices.add(
                    &FS_1468,
                    format!("{NAME}: -long with -seg: FreeSurfer regularizes an atlas it has not read and crashes"),
                );
                if g.notices.reproduce() {
                    return Err(Fatal::Exit(SEGFAULT));
                }
            }
        }
    }
    // the inputs
    let mut mri_in: Option<Mri> = None;
    let mut trs = vec![0f64; ninputs];
    let mut fas = vec![0f64; ninputs];
    let mut tes = vec![0f64; ninputs];
    for input in 0..ninputs {
        let in_fname = pos[input].clone();
        let _ = writeln!(r.out, "reading input volume from {in_fname}...");
        let Some(tmp) = read(g, r, &in_fname)? else {
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not read input MR volume from {in_fname}"),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        let mut tmp = {
            let mut t = tmp;
            let src = mri_copy(g, r.out, r.err, &t, None)?.unwrap_new();
            mri_make_positive(g, r.out, r.err, &src, Some(&mut t))?;
            t
        };
        if tmp.mtype != MRI_UCHAR && mri_in.as_ref().is_some_and(|m| m.mtype == MRI_UCHAR) {
            // scale it down to fit
            if let Some(c) =
                mri_change_type(g, r.out, r.err, r.env, &tmp, MRI_UCHAR, 0.0, 255.0, 0)?
            {
                tmp = c;
            }
        }
        if o.ctrl_point_fname.is_some() && mri_ctrl.is_none() {
            // the labels and means
            let mut m = mri_alloc_sequence(
                g,
                r.out,
                r.err,
                tmp.vg.width,
                tmp.vg.height,
                tmp.vg.depth,
                MRI_FLOAT,
                o.nregions.wrapping_mul(2),
            )?;
            mri_copy_header(g, r.out, r.err, &tmp, Some(&mut m))?;
            mri_ctrl = Some(m);
        }
        if o.alpha > 0.0 {
            tmp.flip_angle = o.alpha;
        }
        if o.tr > 0.0 {
            tmp.tr = o.tr as f32;
        }
        if o.te > 0.0 {
            tmp.te = o.te as f32;
        }
        trs[input] = f64::from(tmp.tr);
        fas[input] = tmp.flip_angle;
        tes[input] = f64::from(tmp.te);
        if input == 0 {
            let mut m = mri_alloc_sequence(
                g,
                r.out,
                r.err,
                tmp.vg.width,
                tmp.vg.height,
                tmp.vg.depth,
                tmp.mtype,
                ninputs as i32,
            )?;
            mri_copy_header(g, r.out, r.err, &tmp, Some(&mut m))?;
            mri_in = Some(m);
        }
        if let Some(mf) = o.mask_fname.clone() {
            brain_mask(g, r, &o, &mut tmp, &mf)?;
        }
        if let Some(t2) = o.t2_mask_fname.clone() {
            t2_mask(g, r, &o, &mut tmp, &t2)?;
        }
        let dst = mri_in.as_mut().expect("allocated for the first input");
        mri_copy_frame(g, r.out, r.err, Pair::Given(&tmp, dst), 0, input as i32)?;
    }
    let mut mri_in = mri_in.expect("at least one input");
    mri_add_command_line(g, r.err, &mut mri_in, cmdline.as_bytes());
    if let Some(a) = gca.take() {
        let mut a = a;
        if a.gtype == GCA_PARAM {
            let _ = writeln!(
                r.out,
                "mapping T1/PD atlas into {}-dimensional FLASH space atlas",
                mri_in.nframes
            );
            let flm = Libm::quiet(g.mode());
            a = gca_create_flash_gca_from_parameter_gca(
                g,
                r.out,
                r.err,
                &flm,
                &a,
                &trs,
                &fas,
                &tes,
                GCA_DEFAULT_NOISE_PARAMETER,
                -1,
            )?;
            gca_histo_scale_image_intensities(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &a,
                &mut mri_in,
                true,
            )?;
        } else if a.gtype == GCA_FLASH {
            let fz32 = |d: f64| d.abs() < f64::from(f32::EPSILON);
            let mut need_map = a.ninputs != ninputs as i32;
            if !need_map {
                for n in 0..(mri_in.nframes.max(0) as usize).min(ninputs) {
                    if !fz32(a.trs.get(n).copied().unwrap_or(0.0) - trs[n]) {
                        need_map = true;
                    }
                    if !fz32(a.fas.get(n).copied().unwrap_or(0.0) - fas[n]) {
                        need_map = true;
                    }
                    if !fz32(a.tes.get(n).copied().unwrap_or(0.0) - tes[n]) {
                        need_map = true;
                    }
                }
            }
            if need_map {
                let _ = writeln!(
                    r.out,
                    "mapping {}-dimensional flash atlas into {ninputs}-dimensional input space",
                    a.ninputs
                );
                let flm = Libm::quiet(g.mode());
                a = gca_create_flash_gca_from_flash_gca(
                    g, r.out, r.err, &flm, &a, &trs, &fas, &tes, -1,
                )?;
            }
            if o.novar {
                gca_unify_variance(&mut a);
            }
            gca_histo_scale_image_intensities(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &a,
                &mut mri_in,
                true,
            )?;
        } else {
            gca_histo_scale_image_intensities(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &a,
                &mut mri_in,
                true,
            )?;
        }
        if let Some(t1_name) = o.example_t1.clone() {
            let seg_name = o.example_segmentation.clone();
            let seg = match seg_name.as_deref() {
                Some(n) => read(g, r, n)?,
                None => return Err(Fatal::Exit(SEGFAULT)),
            };
            let Some(mut seg) = seg else {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!(
                        "{NAME}: could not read example segmentation from {}",
                        s(&seg_name)
                    ),
                )?;
                unreachable!("ErrorExit ends the program")
            };
            let Some(t1) = read(g, r, &t1_name)? else {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not read example T1 from {t1_name}"),
                )?;
                unreachable!("ErrorExit ends the program")
            };
            let _ = writeln!(
                r.out,
                "scaling atlas intensities using specified examples..."
            );
            mri_erase_border_planes(g, r.err, &mut seg, 1)?;
            gca_renormalize_to_example(g, r.out, r.err, &mut a, &seg, &t1, -1)?;
        }
        if let Some(fname) = o.tissue_parms_fname.clone() {
            // use the FLASH forward model
            let flm = Libm::quiet(g.mode());
            gca_renormalize_to_flash(g, r.out, r.err, r.dir, &flm, &mut a, &fname, &mri_in, -1)?;
        }
        gca = Some(a);
    }
    if o.seg_fname.is_some() || o.mri_aseg.is_some() {
        // the segmentation volume drives the normalization
        let seg = match o.mri_aseg.take() {
            Some(m) => Some(m),
            None => {
                let f = o.seg_fname.clone().unwrap_or_default();
                read(g, r, &f)?
            }
        };
        let Some(seg) = seg else {
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!(
                    "{NAME}: could not read segmentation volume {}...\n",
                    s(&o.seg_fname)
                ),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        let structs = [Left_Cerebral_White_Matter, Right_Cerebral_White_Matter];
        let norm = normalize_from_segmentation_volume(g, r, &mri_in, &seg, &structs, &fas)?;
        // for the next pass
        mri_copy(g, r.out, r.err, &norm, Some(&mut mri_in))?;
    }
    if o.seg_fname.is_none() {
        let gca = gca.as_ref().expect("read without -seg");
        let t = transform.as_mut().expect("read without -seg");
        atlas_normalization(g, r, &o, gca, t, &mut mri_in, &mut mri_ctrl)?;
    }
    for input in 0..ninputs {
        let name = out_names[input].take();
        let _ = writeln!(r.out, "writing normalized volume to {}...", s(&name));
        mri_in.tr = trs[input] as f32;
        mri_in.flip_angle = fas[input];
        mri_in.te = tes[input] as f32;
        let Some(name) = name else {
            // FS-1473: MRIwriteFrame of NULL
            return Err(Fatal::Exit(SEGFAULT));
        };
        if mri_write_frame(g, r.out, r.err, r.env, r.dir, &mri_in, &name, input as i32)? != 0 {
            log::error_exit(
                g,
                r.err,
                ERROR_BADFILE,
                &format!("{NAME}: could not write normalized volume to {name}"),
            )?;
        }
    }
    if let Some(f) = o.ctrl_point_fname.clone() {
        let _ = writeln!(r.out, "writing control points to {f}");
        if let Some(m) = mri_ctrl.as_mut() {
            mri_write(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                m,
                &f,
                None,
                MGZ_INTENT_UNKNOWN,
            )?;
        }
    }
    let _ = write!(r.out, "freeing GCA...");
    let _ = writeln!(r.out, "done.");
    let msec = start.milliseconds();
    let seconds = nint(g, f64::from(sse::div(msec as f32, 1000.0)));
    let _ = writeln!(
        r.out,
        "normalization took {} minutes and {} seconds.",
        seconds / 60,
        seconds % 60
    );
    drop(o.diag_fp.take());
    let _ = r.out.flush();
    Ok(())
}

/// The atlas's control points and the normalization by them (`main` 552-656): every sample of
/// the atlas mapped into the image; for each pass `n` of 1 to `nregions` the control points
/// (`-long`: frame 0 of its volume with the atlas's means; `-r`: frame `n - 1` of the read
/// volume; else each structure's, `n` regions a side) and the normalization by them.
fn atlas_normalization(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    gca: &Gca,
    t: &mut Transform,
    mri_in: &mut Mri,
    mri_ctrl: &mut Option<Mri>,
) -> Result<(), Fatal> {
    let libm = Libm::new(g.mode());
    let mut gcas = gca_find_all_samples(g, r.out, r.err, &libm, gca, None, 1)?;
    let _ = writeln!(r.out, "using {} sample points...", gcas.len());
    let p2t = prior_to_template_matrix(g, r.out, r.err, gca)?;
    gca_compute_sample_coords(g, r.out, r.err, r.env, r.dir, mri_in, &mut gcas, t, &p2t)?;
    if let Some(sf) = o.sample_fname.as_deref() {
        gca_transform_and_write_samples(
            g, r.out, r.err, r.env, r.dir, gca, mri_in, &mut gcas, sf, t, &p2t,
        )?;
    }
    if g.gx >= 0 {
        debug_voxel(g, r, gca, t, mri_in, mri_ctrl.as_ref())?;
    }
    let ctx = Ctx {
        gca,
        p2t: &p2t,
        libm: &libm,
        min_prior: f64::from(o.min_prior),
        sample_fname: o.sample_fname.as_deref(),
    };
    for n in 1..=o.nregions {
        let mut gcas_norm: Vec<GcaSample>;
        if o.long_seg_fname.is_some() {
            let m = mri_ctrl.as_ref().expect("-long made it");
            gcas_norm = copy_ctrl_points_from_volume(g, r, gca, t, m, 0)?;
            fill_in_sample_means(g, gca, &mut gcas_norm);
        } else if o.read_ctrl_point_fname.is_some() {
            let m = mri_ctrl.as_ref().expect("-r read it");
            gcas_norm = copy_ctrl_points_from_volume(g, r, gca, t, m, n - 1)?;
        } else {
            gcas_norm = Vec::new();
            let (_, fmin, fmax) = mri_val_range(g, r.err, mri_in)?;
            let mut ranges = Vec::new();
            for f in 0..gca.ninputs.max(0) {
                ranges.push(mri_val_range_frame(g, r.err, mri_in, f)?.1);
            }
            for &label in &NORMALIZATION_STRUCTURES {
                let name = cma_label_to_name(label);
                let _ = writeln!(r.out, "finding control points in {name}....");
                let mut gs =
                    find_control_points(g, r, &ctx, &gcas, n, label, mri_in, t, (fmin, fmax))?;
                discard_unlikely_control_points(
                    g,
                    r,
                    gca,
                    &mut gs,
                    mri_in,
                    name,
                    o.extra_norm_range,
                    &ranges,
                )?;
                if o.ctrl_point_fname.is_some()
                    && let Some(m) = mri_ctrl.as_mut()
                {
                    copy_ctrl_points_to_volume(g, r, &gs, m, n - 1)?;
                }
                gcas_norm.extend(gs);
            }
        }
        if gcas_norm.is_empty() {
            let _ = writeln!(r.out, "skipping region {n} with no control points detected");
            continue;
        }
        let _ = writeln!(
            r.out,
            "using {} total control points for intensity normalization...",
            gcas_norm.len()
        );
        if let Some(nf) = o.normalized_transformed_sample_fname.as_deref() {
            gca_transform_and_write_samples(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                gca,
                mri_in,
                &mut gcas_norm,
                nf,
                t,
                &p2t,
            )?;
        }
        let nsamples = if o.file_only { 0 } else { gcas_norm.len() };
        let mut norm = gca_normalize_samples_all_channels(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            mri_in,
            gca,
            &mut gcas_norm,
            nsamples,
            t,
            o.ctl_point_fname.as_deref(),
            o.bias_sigma,
        )?;
        if g.gdiag & DIAG_WRITE != 0 {
            let f = format!("norm{n}.mgz");
            let _ = writeln!(r.out, "writing normalized volume to {f}...");
            mri_write(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &mut norm,
                &f,
                None,
                MGZ_INTENT_UNKNOWN,
            )?;
            let f = format!("norm_samples{n}.mgz");
            gca_transform_and_write_samples(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                gca,
                mri_in,
                &mut gcas_norm,
                &f,
                t,
                &p2t,
            )?;
        }
        // for the next pass
        mri_copy(g, r.out, r.err, &norm, Some(mri_in))?;
    }
    Ok(())
}

/// `-debug_voxel`'s line (`main` 563-570): the voxel's prior point and node (`source voxel (x, y,
/// z) maps to prior (<node>)`: FreeSurfer prints the node's coordinates as the prior's, kept).
/// FS-1464: FreeSurfer maps the voxel through the control-point volume, which exists only with
/// `-c`, `-r` or `-long` (else it crashes); by default the input volume (the same geometry).
fn debug_voxel(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    t: &mut Transform,
    mri_in: &Mri,
    mri_ctrl: Option<&Mri>,
) -> Result<(), Fatal> {
    if mri_ctrl.is_none() {
        g.notices.add(
            &FS_1464,
            format!("{NAME}: -debug_voxel without a control-point volume (-c, -r, -long): FreeSurfer maps the voxel through no volume and crashes"),
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
    }
    let _ = mri_ctrl.unwrap_or(mri_in);
    let tal = template_to_prior_matrix(gca);
    let v = [g.gx, g.gy, g.gz];
    let (_, _p) = larmorx_freesurfer_gca::gca::gca_source_voxel_to_prior(
        g, r.out, r.err, r.env, gca, &tal, t, v,
    )?;
    let (_, p) = larmorx_freesurfer_gca::gca::gca_source_voxel_to_prior(
        g, r.out, r.err, r.env, gca, &tal, t, v,
    )?;
    let nd = gca_prior_to_node(g, gca, p);
    let _ = writeln!(
        r.out,
        "source voxel ({}, {}, {}) maps to prior ({}, {}, {})",
        v[0], v[1], v[2], nd[0], nd[1], nd[2]
    );
    Ok(())
}
