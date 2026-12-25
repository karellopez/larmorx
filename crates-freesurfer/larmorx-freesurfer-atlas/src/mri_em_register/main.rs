// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_em_register`'s program (`mri_em_register/mri_em_register.cpp` 222-1174, the options
//! 1659-2213, `mark_gcas_classes` 2485-2509): the entry point [`run`] (registered as
//! `mri_em_register` in the crate's `PROGRAMS`), [`main`] and the options ([`get_option`]).
//!
//! `mri_em_register [options] <input> ... <atlas.gca> <output.lta>` (recon-all: `-skull nu.mgz
//! RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta` in the classic stream;
//! `-uns 3 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta` in both).
//! The version options; the options while the next argument starts with `-` (upper-cased in place,
//! compared as written: some exactly, some without case; then by their first letter); fewer than
//! three arguments left: the help, status 1. The atlas read (`GCAread`), its covariances repaired,
//! renormalized; each input read (with `-mask`, its voxels where the mask is below 5 cleared), the
//! inputs made one volume; the neighbour statistics freed; the voxel-size transform; for each
//! scale the stable samples, the searches and an EM alignment whose result is discarded
//! (`register_mri`); every sample; the final EM alignment; the transform written (voxel to voxel,
//! or RAS to RAS for a name ending in `xfm`); status 0.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mri-em-register.md`):
//! FS-1371 (the first EM alignment's clamp and its discarded result), FS-1372, FS-1373 (the stable
//! samples' reads), FS-1374 (a long output name), FS-1375 (an option without its values), FS-1376 (`-skull`
//! sets only the unknown samples' spacing).

// FreeSurfer's index loops kept as written
#![allow(clippy::needless_range_loop)]

use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{
    FS_1374, FS_1375, FS_1380, FS_1381, FS_1382, FS_1383, FS_1384, FS_1386, FS_1387, FS_1441,
    FS_1444, FS_1488, FS_1759,
};
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{matrix_identity, matrix_print};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{
    file_name_only, file_name_remove_extension, get_vm_peak, nint, str_upper, stricmp,
};
use larmorx_freesurfer_core::version::handle_version_option;
use larmorx_freesurfer_filter::conv::{mri_convolve_gaussian, mri_gaussian1d};
use larmorx_freesurfer_filter::t2mask::mri_mask_with_t2_and_aparc_aseg;
use larmorx_freesurfer_gca::covar::{
    gca_fix_singular_covariance_matrices, gca_regularize_covariance,
};
use larmorx_freesurfer_gca::edit::{
    gca_insert_labels, gca_remove_hemi, gca_remove_label, gca_renormalize_class,
    gca_renormalize_intensities, gca_renormalize_to_example,
};
use larmorx_freesurfer_gca::exvivo::gca_update_distributions;
use larmorx_freesurfer_gca::flash::{
    gca_create_flash_gca_from_flash_gca, gca_create_flash_gca_from_parameter_gca,
    gca_normalize_means, gca_renormalize_to_flash,
};
use larmorx_freesurfer_gca::gca::{GCA_FLASH, GCA_PARAM, Gca, gca_copy_dc_to_mri};
/// `EFAULT` (Linux's value), `fopen` of a null pointer.
const EFAULT: i32 = 14;
/// `GCA_DEFAULT_NOISE_PARAMETER`.
const GCA_DEFAULT_NOISE_PARAMETER: f64 = 1.0;
use larmorx_freesurfer_gca::gca_write::gca_write;
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_gca::histoscale::{
    gca_apply_renormalization, gca_free_gibbs, gca_histo_scale_image_intensities, gca_mri,
};
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::samples::{
    GcaSample, LogProbability, gca_find_all_samples, gca_find_stable_samples,
    prior_to_template_matrix, template_to_prior_matrix, tissue_class,
};
use larmorx_freesurfer_gca::samplesio::{
    gca_normalize_samples, gca_rank_samples, gca_remove_outlying_samples,
    gca_transform_and_write_sample_pvals, gca_transform_and_write_samples, gca_write_samples,
};
use larmorx_freesurfer_gca::transform::{Transform, Xform, transform_invert, transform_read};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::lta::{LINEAR_RAS_TO_RAS, LINEAR_VOX_TO_VOX, Lta, lta_alloc};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, Mri, MriRegion, mri_alloc_header, mri_alloc_sequence, mri_copy_header,
    mri_free,
};
use larmorx_freesurfer_volume::arith::{
    Pair, mri_clone, mri_copy_frame, mri_scalar_mul_frame, mri_val_range,
};
use larmorx_freesurfer_volume::cma::{
    Brain_Stem, CSF_CLASS, GM_CLASS, Left_Cerebellum_Cortex, Left_Cerebellum_White_Matter,
    Left_Cerebral_White_Matter, MAX_CMA_LABELS, Right_Cerebellum_Cortex,
    Right_Cerebellum_White_Matter, Right_Cerebral_White_Matter, is_brain,
};
use larmorx_freesurfer_volume::conformed::mri_conformed;
use larmorx_freesurfer_volume::coords::center_of_mass;
use larmorx_freesurfer_volume::labels::{mri_erase_border_planes, mri_fill_box};
use larmorx_freesurfer_volume::ltaops::lta_fill_inverse;
use larmorx_freesurfer_volume::ltawrite::lta_write_ex;
use larmorx_freesurfer_volume::mrihisto::mri_histogram;
use larmorx_freesurfer_volume::mriset::mri_mask;
use larmorx_freesurfer_volume::orient::mri_voxel_xform_to_ras_xform;
use larmorx_freesurfer_volume::rotate::{
    mri_rotate_x_i, mri_rotate_y_i, mri_rotate_z_i, mri_translate,
};
use larmorx_freesurfer_volume::skull::find_approximate_skull_bounding_box;
use larmorx_freesurfer_volume::vgeom::get_vol_geom;
use larmorx_freesurfer_volume::xform::mri_ras_xform_to_voxel_xform;

use super::emalign::mri_em_align;
use super::search::{
    Criterion, LinearSettings, Searcher, TransformSettings, find_optimal_translation,
    nine_parameter_search,
};
use super::snap::{Snap, apply_transform, d3, d33};
use larmorx_freesurfer_gca::likely::gca_build_most_likely_volume;
use larmorx_freesurfer_volume::frames::mri_normalize_sequence;
use larmorx_freesurfer_volume::xform::mri_inverse_linear_transform;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_em_register";

/// `mri_em_register.help.xml`, the text `printUsage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mri_em_register.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// `MIN_WM_VAL` (`include/mri.h`): `-mask` clears the input where the mask is below it.
const MIN_WM_VAL: i32 = 5;
/// `MM_FROM_EXTERIOR` (`mri_em_register.cpp`): how far into the brain mask `-t2mask` erases.
const MM_FROM_EXTERIOR: i32 = 5;
/// `DEFAULT_MIN_SCALES`, `MAX_SPACING`, `MAX_SCALE_PCT`, `NSAMPLES`, `DEFAULT_CTL_POINT_PCT`.
const DEFAULT_MIN_SCALES: i32 = 3;
const MAX_SPACING: i32 = 8;
const MAX_SCALE_PCT: f32 = 0.15;
const NSAMPLES: i32 = 12 * 20;
const DEFAULT_CTL_POINT_PCT: f64 = 0.25;
/// `DEFAULT_MAX_STEPS`, `MIN_SEARCH_SCALE`.
const DEFAULT_MAX_STEPS: i32 = 5;
const MIN_SEARCH_SCALE: f32 = 0.1;
/// The room of `MORPH_PARMS::base_name` (`char base_name[100]`).
const BASE_NAME_ROOM: usize = 100;

/// `RADIANS(deg)` as `macros.h` computes it.
fn radians(deg: f64) -> f64 {
    sse::div64(
        sse::mul64(sse::mul64(2.0, std::f64::consts::PI), deg),
        360.0,
    )
}

/// `DEGREES(rad)` as `macros.h` computes it.
fn degrees(rad: f64) -> f64 {
    sse::div64(
        sse::mul64(360.0, rad),
        sse::mul64(2.0, std::f64::consts::PI),
    )
}

/// C's `printf` of one number with `fmt`.
pub fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}

/// `MatrixPrint(stdout, m)`.
pub fn print_matrix(g: &mut Globals, r: &mut Run, m: &Matrix) {
    let mut sink: Vec<u8> = Vec::new();
    let mut none = std::io::sink();
    matrix_print(g, Some(&mut sink), &mut none, r.err, Some(m), 5);
    let _ = r.out.write_all(&sink);
    let _ = r.out.flush();
}

/// `TransformInvert` of a voxel-to-voxel transform holding `m` (`keep`: its transform array, kept
/// from call to call as FreeSurfer's, so a matrix `MatrixInverse` refuses leaves the last inverse;
/// `None` the first time): the inverse matrix.
pub fn inverse(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    keep: &mut Option<Lta>,
    m: &Matrix,
) -> Result<Matrix, Fatal> {
    if keep.is_none() {
        *keep = Some(lta_alloc(g, out, err, 1, None)?);
    }
    let lta = keep.as_mut().expect("made above");
    lta.xforms[0].m_l = Some(m.clone());
    lta_fill_inverse(g, out, err, lta)?;
    Ok(lta.inv_xforms[0].m_l.clone().expect("an inverse matrix"))
}

/// `MORPH_PARMS`, the fields `mri_em_register` and `MRIemAlign` use (the matrix of the transform
/// array `parms.lta` as `m_l`; the inverse's array of `parms.transform` as `inv`).
pub struct Parms {
    pub l_intensity: f64,
    pub l_area: f64,
    pub l_nlarea: f64,
    pub l_nldist: f64,
    pub l_dist: f64,
    pub l_compression: f64,
    pub l_priors: f64,
    pub exp_k: f64,
    pub dt: f64,
    pub momentum: f64,
    pub niterations: i32,
    pub write_iterations: i32,
    pub base_name: String,
    pub log: Option<std::fs::File>,
    pub start_t: i32,
    pub sigma: f32,
    pub tol: f64,
    pub levels: i32,
    pub rigid: bool,
    pub max_levels: i32,
    pub nsamples: i32,
    pub clamp: f64,
    pub m_l: Matrix,
    pub inv: Option<Lta>,
    /// A copy of the program's transform array as made (`TransformAlloc` of the input or `-t`'s),
    /// for `-w`'s sample writers.
    pub lta0: Option<Lta>,
    /// FS-1444: this pass's `apply_transform` made the program's array hold the searches' matrix.
    pub aliased: bool,
}

/// The settings the options give (the file-scope variables of `mri_em_register.cpp`).
pub struct Options {
    pub min_scales: i32,
    pub clamp_set: bool,
    pub gclamp: f64,
    pub remove_cerebellum: bool,
    pub bigvent: bool,
    /// `skull`: never set by an option (FS-1376), so its branches never run.
    pub skull: bool,
    pub rigid: bool,
    pub max_scale_pct: f32,
    pub gscale_samples: i32,
    pub robust: bool,
    pub unknown_nbr_spacing: i32,
    pub vent_spacing: i32,
    pub use_variance: bool,
    pub label_scales: Vec<f32>,
    pub label_offsets: Vec<f32>,
    pub t2_mask_fname: Option<String>,
    pub t2_thresh: f64,
    pub aparc_aseg_fname: Option<String>,
    pub mask_fname: Option<String>,
    pub norm_fname: Option<String>,
    pub xform_name: Option<String>,
    pub long_reg_fname: Option<String>,
    pub example_t1: Option<String>,
    pub example_segmentation: Option<String>,
    pub map_to_flash: bool,
    pub tr: f64,
    pub alpha: f64,
    pub te: f64,
    pub baby: bool,
    pub nomap: bool,
    pub sample_fname: Option<String>,
    pub transformed_sample_fname: Option<String>,
    pub normalized_transformed_sample_fname: Option<String>,
    pub ctl_point_fname: Option<String>,
    pub novar: bool,
    pub max_spacing: i32,
    pub nscales: i32,
    pub use_contrast: bool,
    pub min_prior: f32,
    pub tol: f64,
    pub tx: f64,
    pub ty: f64,
    pub tz: f64,
    pub rzrot: f64,
    pub rxrot: f64,
    pub ryrot: f64,
    pub exvivo: bool,
    pub remove_lh: bool,
    pub remove_rh: bool,
    pub diag_file: Option<String>,
    pub translation_only: bool,
    pub renormalization_fname: Option<String>,
    pub tissue_parms_fname: Option<String>,
    pub center: i32,
    pub nreductions: i32,
    pub noscale: bool,
    pub noiscale: bool,
    pub prior_iscale: f64,
    pub num_xforms: i32,
    pub transform_loaded: bool,
    pub gca_mean_fname: Option<String>,
    pub insertions: Vec<[i32; 6]>,
    pub blur_sigma: f64,
    pub ctl_point_pct: f64,
    pub nsamples: i32,
    pub max_angles: i32,
    pub max_scales: i32,
    pub max_trans_steps: i32,
    pub max_angle: f64,
    pub max_angles_d: f64,
    pub max_trans: f64,
    pub rusage_file: Option<String>,
    pub threads: Option<i32>,
    /// `Ggca_label` (`-debug_label`; diagnostics only).
    pub ggca_label: i32,
    /// `-t`'s or `-l`'s transform array (`parms.lta` read with `TransformRead`).
    pub transform: Option<Lta>,
}

impl Options {
    fn new() -> Options {
        Options {
            min_scales: DEFAULT_MIN_SCALES,
            clamp_set: false,
            gclamp: 6.0,
            remove_cerebellum: false,
            bigvent: false,
            skull: false,
            rigid: false,
            max_scale_pct: MAX_SCALE_PCT,
            gscale_samples: 0,
            robust: false,
            unknown_nbr_spacing: 1,
            vent_spacing: -1,
            use_variance: false,
            label_scales: vec![0.0; MAX_CMA_LABELS as usize],
            label_offsets: vec![0.0; MAX_CMA_LABELS as usize],
            t2_mask_fname: None,
            t2_thresh: 0.0,
            aparc_aseg_fname: None,
            mask_fname: None,
            norm_fname: None,
            xform_name: None,
            long_reg_fname: None,
            example_t1: None,
            example_segmentation: None,
            map_to_flash: false,
            tr: -1.0,
            alpha: -1.0,
            te: -1.0,
            baby: false,
            nomap: false,
            sample_fname: None,
            transformed_sample_fname: None,
            normalized_transformed_sample_fname: None,
            ctl_point_fname: None,
            novar: false,
            max_spacing: MAX_SPACING,
            nscales: 1,
            use_contrast: false,
            min_prior: 0.5,
            tol: 0.001,
            tx: 0.0,
            ty: 0.0,
            tz: 0.0,
            rzrot: 0.0,
            rxrot: 0.0,
            ryrot: 0.0,
            exvivo: false,
            remove_lh: false,
            remove_rh: false,
            diag_file: None,
            translation_only: false,
            renormalization_fname: None,
            tissue_parms_fname: None,
            center: 1,
            nreductions: 1,
            noscale: false,
            noiscale: false,
            prior_iscale: -1.0,
            num_xforms: 1,
            transform_loaded: false,
            gca_mean_fname: None,
            insertions: Vec::new(),
            blur_sigma: 0.0,
            ctl_point_pct: DEFAULT_CTL_POINT_PCT,
            nsamples: NSAMPLES,
            max_angles: DEFAULT_MAX_STEPS,
            max_scales: DEFAULT_MAX_STEPS,
            max_trans_steps: DEFAULT_MAX_STEPS,
            max_angle: radians(30.0),
            max_angles_d: f64::from(DEFAULT_MAX_STEPS),
            max_trans: 30.0,
            rusage_file: None,
            threads: None,
            ggca_label: -1,
            transform: None,
        }
    }
}

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b Path>,
    /// The run's thread count (0: every logical CPU).
    pub threads: usize,
}

/// `mri_em_register`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of(settings);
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
    let streams = cstdout::streams(g, out);
    let status = {
        let mut terr = log::TrackedErr::new(g, &mut *err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env,
            dir,
            threads,
        };
        match main(g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    streams.finish(matches!(status, 134 | 136 | 139) && g.notices.reproduce());
    status
}

/// `printUsage()` then `exit(code)`.
fn usage_exit(g: &mut Globals, r: &mut Run, code: i32) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(code)
}

/// FS-1375: an option whose `n`-th value is missing: FreeSurfer reads past its arguments and
/// crashes where it reads the value at once (`reproduce`; a name it only keeps: [`past_argv`]); by
/// default a clear error, status 1.
fn missing(g: &mut Globals, r: &mut Run, arg: &str, n: usize) -> Fatal {
    g.notices.add(
        &FS_1375,
        format!("{NAME}: option '{arg}' without its value(s): FreeSurfer reads past its arguments"),
    );
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "{NAME}: option {arg} needs {n} value(s)");
    Fatal::Exit(1)
}

/// FS-1375, a name that FreeSurfer only keeps: with `reproduce` the option's values as its `argv`
/// gives them past the last argument, `None` for the null pointer at its end (printed as
/// `(null)`; the option was the last one, so the program then prints its help), an empty text
/// further on, where FreeSurfer reads the process's environment. By default a clear error.
fn past_argv(
    g: &mut Globals,
    r: &mut Run,
    rest: &[String],
    n: usize,
) -> Result<Vec<Option<String>>, Fatal> {
    if rest.len() <= n {
        let end = missing(g, r, &rest[0], n);
        if !g.notices.reproduce() {
            return Err(end);
        }
    }
    Ok((1..=n)
        .map(|i| match i.cmp(&rest.len()) {
            std::cmp::Ordering::Less => Some(rest[i].clone()),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(String::new()),
        })
        .collect())
}

/// `printf`'s `%s`: a null pointer is `(null)`.
fn shown(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or("(null)")
}

/// The linear transform array of a transform `TransformRead` gave (`parms.lta = transform->xform`).
/// FS-1382: a morph is not an array; FreeSurfer reads the morph's memory as one; a clear error in
/// both modes.
fn linear_of(
    g: &mut Globals,
    r: &mut Run,
    t: larmorx_freesurfer_gca::transform::Transform,
    name: &str,
) -> Result<Lta, Fatal> {
    match t.xform {
        Xform::Lta(l) => Ok(l),
        Xform::Morph(_) => Err(morph_refused(g, r, name)),
    }
}

/// FS-1382's clear error: a morph given where `mri_em_register` reads a linear transform.
fn morph_refused(g: &mut Globals, r: &mut Run, name: &str) -> Fatal {
    g.notices.add(
        &FS_1382,
        format!(
            "{NAME}: {name} is a morph: FreeSurfer reads its memory as a linear transform array"
        ),
    );
    let _ = r.out.flush();
    let _ = writeln!(
        r.err,
        "{NAME}: {name} is a nonlinear morph, not a linear transform"
    );
    Fatal::Exit(1)
}

/// FS-1759: the angles' steps below 1 (`-steps`, `-s`) walk away from the range's end, and FreeSurfer
/// never ends: an error in both modes.
fn enough_steps(g: &mut Globals, r: &mut Run, option: &str, n: i32) -> Result<(), Fatal> {
    if n >= 1 {
        return Ok(());
    }
    g.notices.add(
        &FS_1759,
        format!(
            "mri_em_register: {option} {n}: fewer than one step (FreeSurfer's search never ends)"
        ),
    );
    let _ = writeln!(
        r.err,
        "mri_em_register: {option} needs at least one step, not {n}"
    );
    Err(Fatal::Exit(1))
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own. `rest[0]` is upper-cased in place past its dash (`StrUpper(option)`).
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    parms: &mut Parms,
    rest: &mut [String],
) -> Result<usize, Fatal> {
    let upper = format!("-{}", str_upper(&rest[0][1..]));
    rest[0] = upper.clone();
    let arg = upper;
    let option = &arg[1..];
    let eq = |n: &str| option == n;
    let ieq = |g: &mut Globals, n: &str| stricmp(g, option, n) == 0;
    let have = |n: usize| rest.len() > n;
    let val = |i: usize| rest[i].clone();
    macro_rules! need {
        ($n:expr) => {
            if !have($n) {
                return Err(missing(g, r, &arg, $n));
            }
        };
    }
    if eq("DIST") || eq("DISTANCE") {
        need!(1);
        parms.l_dist = atof(val(1).as_bytes());
        let _ = writeln!(r.out, "l_dist = {}", cfmt::f(parms.l_dist, 2));
        return Ok(1);
    }
    if eq("-HELP") || eq("-USAGE") {
        return Err(usage_exit(g, r, 1));
    }
    if eq("NOMAP") {
        o.nomap = true;
        return Ok(0);
    }
    if eq("BIGVENT") {
        o.bigvent = true;
        o.vent_spacing = 30;
        let _ = writeln!(
            r.out,
            "handling expanded ventricles with vent_spacing = {}",
            o.vent_spacing
        );
        return Ok(0);
    }
    if eq("VAR") {
        o.use_variance = true;
        let _ = writeln!(r.out, "minimizing within-label intensity variance");
        return Ok(0);
    }
    if eq("LSCALE") {
        need!(2);
        let l = atoi(val(1).as_bytes());
        let s = atof(val(2).as_bytes()) as f32;
        if !(0..MAX_CMA_LABELS).contains(&l) {
            // FreeSurfer writes past its label table here
            g.notices.add(
                &FS_1375,
                format!("{NAME}: -lscale of label {l}, outside the label table (FreeSurfer writes past it)"),
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
            let _ = writeln!(
                r.err,
                "{NAME}: -lscale: label {l} is outside 0..{}",
                MAX_CMA_LABELS - 1
            );
            return Err(Fatal::Exit(1));
        }
        o.label_scales[l as usize] = s;
        let _ = writeln!(
            r.out,
            "scaling label {} by {}",
            cma_label_to_name(l),
            cfmt::f(f64::from(s), 2)
        );
        for v in o.label_scales.iter_mut() {
            if f64::from(*v).abs() < f64::from(f32::EPSILON) {
                *v = 1.0;
            }
        }
        return Ok(2);
    }
    if eq("CLAMP") {
        need!(1);
        o.clamp_set = true;
        o.gclamp = atof(val(1).as_bytes());
        let _ = writeln!(r.out, "setting robust clamp to {}", cfmt::f(o.gclamp, 3));
        return Ok(1);
    }
    if eq("ROBUST") {
        o.robust = true;
        return Ok(0);
    }
    if ieq(g, "FLASH") {
        o.map_to_flash = true;
        let _ = writeln!(
            r.out,
            "using FLASH forward model to predict intensity values..."
        );
        return Ok(0);
    }
    if ieq(g, "MAX_ANGLE") {
        need!(1);
        o.max_angle = radians(atof(val(1).as_bytes()));
        let _ = writeln!(
            r.out,
            "using {} deg as max angle for rotational search",
            cfmt::f(degrees(o.max_angle), 2)
        );
        return Ok(1);
    }
    if ieq(g, "MAX_SCALE") {
        need!(1);
        o.max_scale_pct = atof(val(1).as_bytes()) as f32;
        let p = f64::from(o.max_scale_pct);
        let _ = writeln!(
            r.out,
            "using {}% as max scaling delta ([{} {}])",
            cfmt::f(100.0 * p, 2),
            cfmt::f(f64::from(sse::sub(1.0, o.max_scale_pct)), 3),
            cfmt::f(f64::from(sse::add(1.0, o.max_scale_pct)), 3)
        );
        return Ok(1);
    }
    if ieq(g, "LH") {
        o.remove_rh = true;
        let _ = writeln!(r.out, "removing right hemisphere labels");
        return Ok(0);
    }
    if ieq(g, "RH") {
        o.remove_lh = true;
        let _ = writeln!(r.out, "removing left hemisphere labels");
        return Ok(0);
    }
    if ieq(g, "EXVIVO") {
        o.exvivo = true;
        let _ = writeln!(
            r.out,
            "assuming input is ex vivo image with unknown conditional distributions"
        );
        return Ok(0);
    }
    if ieq(g, "BABY") {
        o.baby = true;
        let _ = writeln!(r.out, "using baby brain intensity model");
        return Ok(0);
    }
    if ieq(g, "INSERT") {
        need!(6);
        let v: Vec<i32> = (1..=6).map(|i| atoi(rest[i].as_bytes())).collect();
        if o.insertions.len() >= 20 {
            log::error_exit(
                g,
                r.err,
                larmorx_freesurfer_core::log::ERROR_NOMEMORY,
                &format!(
                    "{NAME}: too many insertions ({}) specified\n",
                    o.insertions.len()
                ),
            )?;
        }
        let _ = writeln!(
            r.out,
            "inserting label {} ({}) at ({}, {}, {}) with intensity = {}",
            v[0],
            cma_label_to_name(v[0]),
            v[2],
            v[3],
            v[4],
            v[1]
        );
        o.insertions.push([v[0], v[1], v[2], v[3], v[4], v[5]]);
        return Ok(6);
    }
    if ieq(g, "T2MASK") {
        let v = past_argv(g, r, rest, 2)?;
        let Some(thresh) = &v[1] else {
            return Err(Fatal::Exit(SEGFAULT));
        };
        o.t2_thresh = atof(thresh.as_bytes());
        o.t2_mask_fname = v[0].clone();
        let _ = writeln!(
            r.out,
            "using T2 volume {} thresholded at {} to mask input volume...",
            shown(&v[0]),
            cfmt::f(o.t2_thresh, 6)
        );
        return Ok(2);
    }
    if ieq(g, "AMASK") {
        let v = past_argv(g, r, rest, 3)?;
        let Some(thresh) = &v[2] else {
            return Err(Fatal::Exit(SEGFAULT));
        };
        o.t2_thresh = atof(thresh.as_bytes());
        o.aparc_aseg_fname = v[0].clone();
        o.t2_mask_fname = v[1].clone();
        let _ = writeln!(
            r.out,
            "using aparc+aseg vol {} and T2 volume {} thresholded at {} to mask input volume...",
            shown(&v[0]),
            shown(&v[1]),
            cfmt::f(o.t2_thresh, 6)
        );
        return Ok(3);
    }
    if ieq(g, "THREADS") {
        need!(1);
        // sscanf(argv[2], "%d", &n_omp_threads): unchanged (the count OpenMP gives) when it reads
        // nothing
        let n = match larmorx_freesurfer_volumes::mri_segstats::options::scan_d(g, &val(1)) {
            Some(v) => v,
            None => omp_threads(o, r) as i32,
        };
        o.threads = Some(n);
        let _ = writeln!(r.out, "threads {n}");
        return Ok(1);
    }
    if eq("MASK") {
        let v = past_argv(g, r, rest, 1)?;
        o.mask_fname = v[0].clone();
        let _ = writeln!(
            r.out,
            "using MR volume {} to mask input volume...",
            shown(&v[0])
        );
        return Ok(1);
    }
    if eq("SKULL") {
        o.unknown_nbr_spacing = 5;
        let _ = writeln!(
            r.out,
            "aligning to atlas containing skull, setting unknown_nbr_spacing = {}",
            o.unknown_nbr_spacing
        );
        // FS-1376: the option sets only the spacing; the file static `skull` (brain labels
        // excluded from the samples, the neck removed, the histogram's skull threshold) is never set
        return Ok(0);
    }
    if ieq(g, "rusage") {
        let v = past_argv(g, r, rest, 1)?;
        o.rusage_file = v[0].clone();
        return Ok(1);
    }
    if ieq(g, "NOCEREBELLUM") {
        o.remove_cerebellum = true;
        let _ = writeln!(r.out, "removing cerebellum from atlas");
        return Ok(0);
    }
    if eq("RIGID") {
        o.rigid = true;
        let _ = writeln!(r.out, "constraining transform to be rigid");
        return Ok(0);
    }
    if eq("UNS") {
        need!(1);
        o.unknown_nbr_spacing = atoi(val(1).as_bytes());
        let _ = writeln!(
            r.out,
            "setting unknown_nbr_spacing = {}",
            o.unknown_nbr_spacing
        );
        return Ok(1);
    }
    if eq("VENT_SPACING") {
        need!(1);
        o.vent_spacing = atoi(val(1).as_bytes());
        let _ = writeln!(
            r.out,
            "disallowing WM voxels within {} mm of ventricles in atlas (useful for big ventricles)",
            o.vent_spacing
        );
        return Ok(1);
    }
    if eq("DIAG") {
        let v = past_argv(g, r, rest, 1)?;
        let f = shown(&v[0]).to_owned();
        let made = match (&v[0], r.dir) {
            // fopen of a null pointer: EFAULT
            (None, _) => Err(EFAULT),
            (Some(f), Some(d)) => {
                std::fs::File::create(d.join(f)).map_err(|e| log::errno_of(&e).unwrap_or(0))
            }
            (Some(f), None) => std::fs::File::create(f).map_err(|e| log::errno_of(&e).unwrap_or(0)),
        };
        if let Err(e) = made {
            g.errno = e;
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not open diag file {f} for writing"),
            )?;
        }
        let _ = writeln!(r.out, "opening diag file {f} for writing");
        o.diag_file = Some(f);
        return Ok(1);
    }
    if eq("DEBUG_VOXEL") {
        need!(3);
        g.gx = atoi(val(1).as_bytes());
        g.gy = atoi(val(2).as_bytes());
        g.gz = atoi(val(3).as_bytes());
        let _ = writeln!(r.out, "debugging voxel ({}, {}, {})", g.gx, g.gy, g.gz);
        return Ok(3);
    }
    if eq("DEBUG_LABEL") {
        need!(1);
        o.ggca_label = atoi(val(1).as_bytes());
        let _ = writeln!(
            r.out,
            "debugging label {} ({})",
            cma_label_to_name(o.ggca_label),
            o.ggca_label
        );
        return Ok(1);
    }
    if eq("TR") {
        need!(1);
        o.tr = atof(val(1).as_bytes());
        let _ = writeln!(r.out, "using TR={} msec", cfmt::f(o.tr, 1));
        return Ok(1);
    }
    if eq("TE") {
        need!(1);
        o.te = atof(val(1).as_bytes());
        let _ = writeln!(r.out, "using TE={} msec", cfmt::f(o.te, 1));
        return Ok(1);
    }
    if eq("ALPHA") {
        need!(1);
        o.alpha = radians(atof(val(1).as_bytes()));
        let _ = writeln!(
            r.out,
            "using alpha={} degrees",
            cf("%2.0f", degrees(o.alpha))
        );
        return Ok(1);
    }
    if eq("EXAMPLE") {
        let v = past_argv(g, r, rest, 2)?;
        o.example_t1 = v[0].clone();
        o.example_segmentation = v[1].clone();
        let _ = writeln!(
            r.out,
            "using {} and {} as example T1 and segmentations respectively.",
            shown(&v[0]),
            shown(&v[1])
        );
        return Ok(2);
    }
    if eq("SAMPLES") {
        let v = past_argv(g, r, rest, 1)?;
        o.sample_fname = v[0].clone();
        let _ = writeln!(r.out, "writing control points to {}...", shown(&v[0]));
        return Ok(1);
    }
    if eq("FSAMPLES") || eq("ISAMPLES") {
        let v = past_argv(g, r, rest, 1)?;
        o.transformed_sample_fname = v[0].clone();
        let _ = writeln!(
            r.out,
            "writing transformed control points to {}...",
            shown(&v[0])
        );
        return Ok(1);
    }
    if eq("NSAMPLES") {
        let v = past_argv(g, r, rest, 1)?;
        o.normalized_transformed_sample_fname = v[0].clone();
        let _ = writeln!(
            r.out,
            "writing  transformed normalization control points to {}...",
            shown(&v[0])
        );
        return Ok(1);
    }
    if eq("CONTRAST") {
        o.use_contrast = true;
        let _ = writeln!(r.out, "using contrast to find labels...");
        return Ok(0);
    }
    if ieq(g, "RENORM") || ieq(g, "RENORMALIZE") {
        let v = past_argv(g, r, rest, 1)?;
        o.renormalization_fname = v[0].clone();
        let _ = writeln!(
            r.out,
            "renormalizing using predicted intensity values in {}...",
            shown(&v[0])
        );
        return Ok(1);
    }
    if eq("FLASH_PARMS") {
        let v = past_argv(g, r, rest, 1)?;
        o.tissue_parms_fname = v[0].clone();
        let _ = writeln!(
            r.out,
            "using FLASH forward model and tissue parms in {} to predict intensity values...",
            shown(&v[0])
        );
        return Ok(1);
    }
    if eq("TRANSONLY") {
        o.translation_only = true;
        let _ = writeln!(r.out, "only computing translation parameters...");
        return Ok(0);
    }
    if eq("WRITE_MEAN") {
        let v = past_argv(g, r, rest, 1)?;
        o.gca_mean_fname = v[0].clone();
        let _ = writeln!(r.out, "writing gca means to {}...", shown(&v[0]));
        return Ok(1);
    }
    if eq("PRIOR") {
        need!(1);
        o.min_prior = atof(val(1).as_bytes()) as f32;
        let _ = writeln!(
            r.out,
            "using prior threshold {}",
            cfmt::f(f64::from(o.min_prior), 2)
        );
        return Ok(1);
    }
    if eq("SPACING") {
        need!(1);
        o.max_spacing = atoi(val(1).as_bytes());
        let _ = writeln!(r.out, "using max GCA spacing {}...", o.max_spacing);
        return Ok(1);
    }
    if ieq(g, "SCALES") {
        need!(1);
        o.min_scales = atoi(val(1).as_bytes());
        o.nscales = o.min_scales;
        let _ = writeln!(
            r.out,
            "finding optimal linear transform over {} scales...",
            o.min_scales
        );
        return Ok(1);
    }
    if ieq(g, "NSCALES") {
        need!(1);
        o.gscale_samples = atoi(val(1).as_bytes());
        let _ = writeln!(
            r.out,
            "sampling scaling {} times at each scale",
            o.gscale_samples
        );
        return Ok(1);
    }
    if ieq(g, "NOVAR") {
        o.novar = true;
        let _ = writeln!(r.out, "not using variance estimates");
        return Ok(0);
    }
    if eq("DT") {
        need!(1);
        parms.dt = atof(val(1).as_bytes());
        let _ = writeln!(r.out, "dt = {}", cfmt::e(parms.dt, 2));
        return Ok(1);
    }
    if eq("TOL") {
        need!(1);
        parms.tol = atof(val(1).as_bytes());
        o.tol = parms.tol;
        let _ = writeln!(r.out, "tol = {}", cfmt::e(parms.tol, 2));
        return Ok(1);
    }
    if eq("CENTER") {
        o.center = 1;
        let _ = writeln!(r.out, "using GCA centroid as origin of transform");
        return Ok(0);
    }
    if eq("NOSCALE") {
        o.noscale = true;
        let _ = writeln!(r.out, "disabling scaling...");
        return Ok(0);
    }
    if eq("NOISCALE") {
        o.noiscale = true;
        let _ = writeln!(r.out, "disabling intensity scaling...");
        return Ok(0);
    }
    if ieq(g, "ISCALE") {
        need!(1);
        o.noiscale = true;
        o.prior_iscale = atof(val(1).as_bytes());
        let _ = writeln!(
            r.out,
            "scaling image intensities by {}",
            cfmt::f(o.prior_iscale, 3)
        );
        return Ok(1);
    }
    if eq("NUM") {
        need!(1);
        o.num_xforms = atoi(val(1).as_bytes());
        let _ = writeln!(
            r.out,
            "finding a total of {} linear transforms",
            o.num_xforms
        );
        return Ok(1);
    }
    if eq("AREA") {
        need!(1);
        parms.l_area = atof(val(1).as_bytes());
        let _ = writeln!(r.out, "l_area = {}", cfmt::f(parms.l_area, 2));
        return Ok(1);
    }
    if eq("NLAREA") {
        need!(1);
        parms.l_nlarea = atof(val(1).as_bytes());
        let _ = writeln!(r.out, "l_nlarea = {}", cfmt::f(parms.l_nlarea, 2));
        return Ok(1);
    }
    if eq("LEVELS") {
        need!(1);
        parms.levels = atoi(val(1).as_bytes());
        let _ = writeln!(r.out, "levels = {}", parms.levels);
        return Ok(1);
    }
    if eq("INTENSITY") || eq("CORR") {
        need!(1);
        parms.l_intensity = atof(val(1).as_bytes());
        let _ = writeln!(r.out, "l_intensity = {}", cfmt::f(parms.l_intensity, 2));
        return Ok(1);
    }
    if ieq(g, "reduce") {
        need!(1);
        o.nreductions = atoi(val(1).as_bytes());
        let _ = writeln!(
            r.out,
            "reducing input images {} times before aligning...",
            o.nreductions
        );
        return Ok(1);
    }
    if ieq(g, "nsamples") {
        need!(1);
        o.nsamples = atoi(val(1).as_bytes());
        let _ = writeln!(r.out, "using {} samples of GCA...", o.nsamples);
        return Ok(1);
    }
    if ieq(g, "norm") {
        let v = past_argv(g, r, rest, 1)?;
        o.norm_fname = v[0].clone();
        let _ = writeln!(
            r.out,
            "intensity normalizing and writing to {}...",
            shown(&v[0])
        );
        return Ok(1);
    }
    if ieq(g, "trans") {
        need!(1);
        o.max_trans = atof(val(1).as_bytes());
        let _ = writeln!(
            r.out,
            "setting max translation search range to be {}",
            cfmt::f(o.max_trans, 1)
        );
        return Ok(1);
    }
    if ieq(g, "steps") {
        need!(1);
        o.max_angles = atoi(val(1).as_bytes());
        let _ = writeln!(r.out, "taking {} angular steps...", o.max_angles);
        enough_steps(g, r, "-steps", o.max_angles)?;
        return Ok(1);
    }
    match option.as_bytes().first().copied().unwrap_or(0) {
        b'L' => {
            need!(2);
            o.xform_name = Some(val(1));
            o.long_reg_fname = Some(val(2));
            let _ = writeln!(
                r.out,
                "reading previously computed atlas xform {} and applying registration {}",
                val(1),
                val(2)
            );
            let Some(t) = transform_read(g, r.out, r.err, r.env, r.dir, &val(1))? else {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not read transform from {}", val(1)),
                )?;
                unreachable!("ErrorExit ends the program")
            };
            let mut lta = linear_of(g, r, t, &val(1))?;
            let Some(mut reg) = transform_read(g, r.out, r.err, r.env, r.dir, &val(2))? else {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not read registration from {}", val(2)),
                )?;
                unreachable!("ErrorExit ends the program")
            };
            o.transform_loaded = true;
            if matches!(reg.xform, Xform::Morph(_)) {
                return Err(morph_refused(g, r, &val(2)));
            }
            transform_invert(g, r.out, r.err, r.env, r.dir, &mut reg, None)?;
            let reg_inv = reg.lta().inv_xforms[0]
                .m_l
                .clone()
                .expect("an inverse matrix");
            let m = lta.xforms[0].m_l.clone().expect("a matrix");
            let prod = matrix_multiply(g, r.out, r.err, Some(&m), Some(&reg_inv), None)?
                .into_new()
                .expect("two 4 x 4 matrices");
            lta.xforms[0].m_l = Some(prod);
            o.transform = Some(lta);
            Ok(2)
        }
        b'F' => {
            let v = past_argv(g, r, rest, 1)?;
            o.ctl_point_fname = v[0].clone();
            let _ = writeln!(
                r.out,
                "reading manually defined control points from {}",
                shown(&v[0])
            );
            Ok(1)
        }
        b'D' => {
            need!(3);
            o.tx = atof(val(1).as_bytes());
            o.ty = atof(val(2).as_bytes());
            o.tz = atof(val(3).as_bytes());
            Ok(3)
        }
        b'R' => {
            need!(3);
            o.rxrot = radians(atof(val(1).as_bytes()));
            o.ryrot = radians(atof(val(2).as_bytes()));
            o.rzrot = radians(atof(val(3).as_bytes()));
            Ok(3)
        }
        b'T' => {
            need!(1);
            let Some(t) = transform_read(g, r.out, r.err, r.env, r.dir, &val(1))? else {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not read xform from {}", val(1)),
                )?;
                unreachable!("ErrorExit ends the program")
            };
            let lta = linear_of(g, r, t, &val(1))?;
            if lta.ltype != LINEAR_VOX_TO_VOX {
                // FS-1381: FreeSurfer's message prints the file name's address as the type
                g.notices.add(
                    &FS_1381,
                    format!("{NAME}: -t's message about a transform of type {} prints the address of its file name as the type", lta.ltype),
                );
                log::error_exit(
                    g,
                    r.err,
                    ERROR_BADFILE,
                    &format!("{NAME}: must be LINEAR_VOX_TO_VOX (=0), but {}", lta.ltype),
                )?;
            }
            let _ = writeln!(r.out, "using previously computed transform {}", val(1));
            o.transform_loaded = true;
            o.transform = Some(lta);
            Ok(1)
        }
        b'B' => {
            need!(1);
            o.blur_sigma = atof(val(1).as_bytes());
            let _ = writeln!(
                r.out,
                "blurring input image with sigma={}",
                cfmt::f(o.blur_sigma, 3)
            );
            Ok(1)
        }
        b'V' => {
            need!(1);
            g.gdiag_no = atoi(val(1).as_bytes());
            Ok(1)
        }
        b'S' => {
            need!(1);
            let v = atoi(val(1).as_bytes()) as f32;
            o.max_angles = v as i32;
            o.max_trans_steps = o.max_angles;
            o.max_angles_d = f64::from(o.max_trans_steps);
            o.max_scales = o.max_angles_d as i32;
            o.gscale_samples = o.max_scales;
            let _ = writeln!(
                r.out,
                "examining {} different trans/rot/scale values...",
                cf("%2.0f", o.max_angles_d)
            );
            enough_steps(g, r, &format!("-{option}"), o.max_angles)?;
            Ok(1)
        }
        b'?' | b'H' | b'U' => Err(usage_exit(g, r, 1)),
        b'N' => {
            need!(1);
            parms.niterations = atoi(val(1).as_bytes());
            let _ = writeln!(r.out, "niterations = {}", parms.niterations);
            Ok(1)
        }
        b'W' => {
            need!(1);
            parms.write_iterations = atoi(val(1).as_bytes());
            let _ = writeln!(r.out, "write iterations = {}", parms.write_iterations);
            g.gdiag |= DIAG_WRITE;
            Ok(1)
        }
        b'P' => {
            need!(1);
            o.ctl_point_pct = atof(val(1).as_bytes());
            let _ = writeln!(
                r.out,
                "using top {}% wm points as control points....",
                cfmt::f(100.0 * o.ctl_point_pct, 1)
            );
            Ok(1)
        }
        b'M' => {
            need!(1);
            parms.momentum = atof(val(1).as_bytes());
            let _ = writeln!(r.out, "momentum = {}", cfmt::f(parms.momentum, 2));
            Ok(1)
        }
        _ => {
            let _ = writeln!(r.out, "unknown option {arg}");
            Err(Fatal::Exit(1))
        }
    }
}

/// `FZERO(f)`.
fn fz(f: f64) -> bool {
    f.abs() < f64::from(f32::EPSILON)
}

/// The thread count FreeSurfer's OpenMP would report (`omp_get_max_threads()`): `-threads`, else
/// the run's.
fn omp_threads(o: &Options, r: &Run) -> usize {
    let procs = std::thread::available_parallelism().map_or(1, |n| n.get());
    let n = match o.threads {
        Some(t) if t > 0 => t as usize,
        Some(_) => 1,
        None if r.threads == 0 => procs,
        None => r.threads,
    };
    larmorx_freesurfer_core::romp::max_threads(n)
}

/// `mark_gcas_classes(gcas, nsamples)`.
fn mark_gcas_classes(gcas: &mut [GcaSample]) {
    for s in gcas {
        s.tissue_class = tissue_class(s.label);
    }
}

/// `MRIread(name)`.
fn read(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Mri>, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)
}

/// `mri_em_register`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, mut argv) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let mut parms = Parms {
        l_intensity: 1.0,
        l_area: 0.0,
        l_nlarea: 0.0,
        l_nldist: 0.0,
        l_dist: 0.0,
        l_compression: 0.0,
        l_priors: 0.0,
        exp_k: 0.0,
        dt: 5e-6,
        momentum: 0.8,
        niterations: 25,
        write_iterations: 0,
        base_name: String::new(),
        log: None,
        start_t: 0,
        sigma: 0.0,
        tol: 1e-5,
        levels: -1,
        rigid: false,
        max_levels: 0,
        nsamples: 0,
        clamp: 0.0,
        m_l: Matrix::real(4, 4),
        inv: None,
        lta0: None,
        aliased: false,
    };
    larmorx_freesurfer_core::random::set_random_seed(g, -1);
    diag_init(g, r.env, r.out);
    g.progname = NAME.to_owned();
    let mut o = Options::new();
    let mut argc = argv.len() as isize;
    let mut at = 1usize;
    while argc > 1 && argv.get(at).is_some_and(|a| a.starts_with('-')) {
        let nargs = get_option(g, r, &mut o, &mut parms, &mut argv[at..])?;
        // get_option ends with fflush(stdout)
        let _ = r.out.flush();
        argc -= nargs as isize + 1;
        at += nargs + 1;
    }
    let _ = r.out.flush();
    if argc < 4 {
        return Err(usage_exit(g, r, 1));
    }
    let n_omp_threads = omp_threads(&o, r);
    // the run's threads are OpenMP's (`-threads` included)
    g.threads = n_omp_threads;
    let _ = write!(
        r.out,
        "\n== Number of threads available to {NAME} for OpenMP = {n_omp_threads} == \n"
    );
    let ninputs = (argc - 3) as usize;
    let _ = writeln!(r.out, "reading {ninputs} input volumes...");
    let gca_fname = argv[at + ninputs].clone();
    let out_fname = argv[at + ninputs + 1].clone();
    let base = file_name_remove_extension(&file_name_only(&out_fname));
    if base.len() >= BASE_NAME_ROOM {
        // FS-1374: strcpy into MORPH_PARMS's 100-byte base_name, which the official build checks
        // (_FORTIFY_SOURCE): the program aborts
        g.notices.add(
            &FS_1374,
            format!(
                "{NAME}: an output name of {} characters, 100 or more, is taken whole (FreeSurfer aborts: its 100-byte base name)",
                base.len()
            ),
        );
        if g.notices.reproduce() {
            let _ = r
                .err
                .write_all(b"*** buffer overflow detected ***: terminated\n");
            return Err(Fatal::Exit(134));
        }
    }
    parms.base_name = base;
    g.gdiag |= DIAG_WRITE;
    let _ = writeln!(r.out, "logging results to {}.log", parms.base_name);
    parms.rigid = o.rigid;
    let mut exclude_list = vec![0i32; MAX_CMA_LABELS as usize + 1];
    if o.skull {
        for (l, e) in exclude_list
            .iter_mut()
            .enumerate()
            .take(MAX_CMA_LABELS as usize)
        {
            if is_brain(l as i32) {
                *e = 1;
            }
        }
    }
    let start = Timer::new();
    let _ = writeln!(r.out, "reading '{gca_fname}'...");
    let _ = r.out.flush();
    let t_read = Timer::new();
    let gca = gca_read(g, r.out, r.err, r.dir, &gca_fname)?;
    {
        let msec = t_read.milliseconds();
        let seconds = nint(g, f64::from(sse::div(msec as f32, 1000.0)));
        let _ = writeln!(
            r.out,
            "GCAread took {} minutes and {} seconds.",
            seconds / 60,
            seconds % 60
        );
    }
    let Some(mut gca) = gca else {
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not open GCA {gca_fname}.\n"),
        )?;
        unreachable!("ErrorExit ends the program")
    };
    if gca.ninputs > 1 && !o.clamp_set {
        let _ = writeln!(r.out, "disabling robust clamp for multispectral data");
        o.gclamp = 2000.0;
    }
    if o.baby {
        // for T2 space
        gca_renormalize_class(g, r.out, &mut gca, CSF_CLASS, (240.0f64 / 190.0) as f32);
    }
    if o.exvivo {
        // for exvivo contrast
        gca_renormalize_class(g, r.out, &mut gca, GM_CLASS, (180.0f64 / 140.0) as f32);
        if g.gdiag & DIAG_WRITE != 0 && larmorx_freesurfer_core::diag::verbose_on(g) {
            let _ = writeln!(r.out, "writing test.gca");
            gca_write(g, r.out, r.err, r.dir, &gca, "test.gca");
        }
    }
    if o.remove_lh {
        // only one hemisphere: assumed left/right centred in the field of view
        g.gvx = nint(g, f64::from(gca.width) * 0.4);
        gca_remove_hemi(g, &mut gca, true)?;
    }
    if o.remove_rh {
        gca_remove_hemi(g, &mut gca, false)?;
    }
    if o.remove_cerebellum {
        for l in [
            Brain_Stem,
            Left_Cerebellum_Cortex,
            Left_Cerebellum_White_Matter,
            Right_Cerebellum_White_Matter,
            Right_Cerebellum_Cortex,
        ] {
            gca_remove_label(&mut gca, l);
        }
    }
    if o.novar {
        gca_regularize_covariance(g, r.out, r.err, &mut gca, 1.0)?;
    }
    gca_fix_singular_covariance_matrices(g, r.out, r.err, &mut gca)?;
    gca_apply_renormalization(
        g,
        r.out,
        r.err,
        &mut gca,
        &o.label_scales,
        &o.label_offsets,
        0,
        o.ggca_label,
    );
    if let Some(fname) = o.renormalization_fname.clone() {
        let (labels, intensities) = read_renormalization(g, r, &fname)?;
        gca_renormalize_intensities(
            g,
            r.out,
            r.err,
            &mut gca,
            &labels,
            &intensities,
            o.ggca_label,
        )?;
    }
    // the inputs
    let mut mri_in: Option<Mri> = None;
    let mut trs = Vec::new();
    for i in 0..ninputs {
        let in_fname = argv[at + i].clone();
        let _ = writeln!(r.out, "reading '{in_fname}'...");
        let _ = r.out.flush();
        let Some(mut mri_tmp) = read(g, r, &in_fname)? else {
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not open input volume {in_fname}.\n"),
            )?;
            unreachable!("ErrorExit ends the program")
        };
        trs.push((mri_tmp.tr, mri_tmp.flip_angle, mri_tmp.te));
        if let Some(mask_fname) = o.mask_fname.clone() {
            let Some(mask) = read(g, r, &mask_fname)? else {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not open mask volume {mask_fname}.\n"),
                )?;
                unreachable!("ErrorExit ends the program")
            };
            for val in 0..MIN_WM_VAL {
                mri_mask(
                    g,
                    r.out,
                    r.err,
                    r.env,
                    Pair::Same(&mut mri_tmp),
                    &mask,
                    val,
                    0.0,
                )?;
            }
        }
        if let Some(t2_name) = o.t2_mask_fname.clone() {
            t2_mask(g, r, &o, &mut mri_tmp, &t2_name)?;
        }
        if i == 0 {
            let mut m = mri_alloc_sequence(
                g,
                r.out,
                r.err,
                mri_tmp.vg.width,
                mri_tmp.vg.height,
                mri_tmp.vg.depth,
                mri_tmp.mtype,
                ninputs as i32,
            )?;
            mri_copy_header(g, r.out, r.err, &mri_tmp, Some(&mut m))?;
            mri_in = Some(m);
        }
        let dst = mri_in.as_mut().expect("allocated for the first input");
        mri_copy_frame(g, r.out, r.err, Pair::Given(&mri_tmp, dst), 0, i as i32)?;
    }
    let mut mri_in = mri_in.expect("at least one input");
    if o.alpha > 0.0 {
        mri_in.flip_angle = o.alpha;
    }
    if o.tr > 0.0 {
        mri_in.tr = o.tr as f32;
    }
    if o.te > 0.0 {
        mri_in.te = o.te as f32;
    }
    // -flash and FLASH or parameter atlases: the atlas mapped to the inputs' sequences
    let nf = (mri_in.nframes.max(0) as usize).min(trs.len());
    let tr_v: Vec<f64> = trs[..nf].iter().map(|t| f64::from(t.0)).collect();
    let fa_v: Vec<f64> = trs[..nf].iter().map(|t| t.1).collect();
    let te_v: Vec<f64> = trs[..nf].iter().map(|t| f64::from(t.2)).collect();
    if o.map_to_flash || gca.gtype == GCA_PARAM {
        let flm = g.libm_quiet();
        let _ = writeln!(
            r.out,
            "mapping GCA into {}-dimensional FLASH space...",
            mri_in.nframes
        );
        gca = gca_create_flash_gca_from_parameter_gca(
            g,
            r.out,
            r.err,
            &flm,
            &gca,
            &tr_v,
            &fa_v,
            &te_v,
            GCA_DEFAULT_NOISE_PARAMETER,
            o.ggca_label,
        )?;
        if gca.ninputs > 1 {
            // multispectral: normalized to remove the bias field
            gca_normalize_means(&mut gca, 100.0);
            mri_normalize_sequence(g, r.err, &mut mri_in, 100.0)?;
        } else {
            gca_histo_scale_image_intensities(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &gca,
                &mut mri_in,
                !o.skull,
            )?;
        }
        if ninputs as i32 != gca.ninputs {
            log::error_exit(
                g,
                r.err,
                ERROR_BADPARM,
                &format!(
                    "{NAME}: must specify {} inputs, not {ninputs} for this atlas\n",
                    gca.ninputs
                ),
            )?;
        }
        if o.novar {
            gca_regularize_covariance(g, r.out, r.err, &mut gca, 1.0)?;
        }
    } else if gca.gtype == GCA_FLASH {
        let fz32 = |d: f64| d.abs() < f64::from(f32::EPSILON);
        let mut need_map = gca.ninputs != mri_in.nframes;
        if !need_map {
            for n in 0..nf {
                if !fz32(gca.trs.get(n).copied().unwrap_or(0.0) - tr_v[n])
                    || !fz32(gca.fas.get(n).copied().unwrap_or(0.0) - fa_v[n])
                    || !fz32(gca.tes.get(n).copied().unwrap_or(0.0) - te_v[n])
                {
                    need_map = true;
                }
            }
        }
        if !o.nomap && need_map {
            let flm = g.libm_quiet();
            let _ = writeln!(r.out, "GCAcreateFLASHGCAfromFlashGCA...");
            gca = gca_create_flash_gca_from_flash_gca(
                g,
                r.out,
                r.err,
                &flm,
                &gca,
                &tr_v,
                &fa_v,
                &te_v,
                o.ggca_label,
            )?;
        }
        gca_histo_scale_image_intensities(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &gca,
            &mut mri_in,
            !o.skull,
        )?;
        if o.novar {
            gca_regularize_covariance(g, r.out, r.err, &mut gca, 1.0)?;
        }
    }
    if ninputs as i32 != gca.ninputs {
        log::error_exit(
            g,
            r.err,
            ERROR_BADPARM,
            &format!(
                "{NAME}: must specify {} input volumes, not {ninputs} for this atlas\n",
                gca.ninputs
            ),
        )?;
    }
    if !o.exvivo {
        let _ = write!(r.out, "freeing gibbs priors...");
        let _ = r.out.flush();
        gca_free_gibbs(&mut gca);
        let _ = writeln!(r.out, "done.");
        let _ = r.out.flush();
    }
    if let Some(t1_name) = o.example_t1.clone() {
        let seg_name = o.example_segmentation.clone().unwrap_or_default();
        let Some(mut seg) = read(g, r, &seg_name)? else {
            log::error_exit(
                g,
                r.err,
                ERROR_NOFILE,
                &format!("{NAME}: could not read example segmentation from {seg_name}"),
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
        let _ = r.out.flush();
        mri_erase_border_planes(g, r.err, &mut seg, 1)?;
        gca_renormalize_to_example(g, r.out, r.err, &mut gca, &seg, &t1, o.ggca_label)?;
    }
    if let Some(fname) = o.tissue_parms_fname.clone() {
        // use the FLASH forward model
        let flm = g.libm_quiet();
        gca_renormalize_to_flash(
            g,
            r.out,
            r.err,
            r.dir,
            &flm,
            &mut gca,
            &fname,
            &mri_in,
            o.ggca_label,
        )?;
    }
    if o.sample_fname.is_some() {
        // FS-1387: FreeSurfer writes the samples here, before it has any (a list it never made, of
        // 240), and crashes; by default only the samples of each scale are written
        g.notices.add(
            &FS_1387,
            format!(
                "{NAME}: -samples: FreeSurfer writes its samples before it has any and crashes"
            ),
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
    }
    if !(fz(o.tx) && fz(o.ty) && fz(o.tz)) {
        let _ = writeln!(
            r.out,
            "translating second volume by ({}, {}, {})",
            cf("%2.1f", o.tx),
            cf("%2.1f", o.ty),
            cf("%2.1f", o.tz)
        );
        let Ret::New(m) = mri_translate(g, r.out, r.err, Pair::New(&mri_in), o.tx, o.ty, o.tz)?
        else {
            unreachable!("MRItranslate without a destination makes one")
        };
        mri_in = m;
    }
    for (angle, axis) in [(o.rzrot, 'Z'), (o.rxrot, 'X'), (o.ryrot, 'Y')] {
        if fz(angle) {
            continue;
        }
        let _ = writeln!(
            r.out,
            "rotating second volume by {} degrees around {axis} axis",
            cf("%2.1f", f64::from(degrees(angle) as f32))
        );
        let rot = match axis {
            'Z' => mri_rotate_z_i(g, r.out, r.err, &mri_in, None, angle as f32)?,
            'X' => mri_rotate_x_i(g, r.out, r.err, &mri_in, None, angle as f32)?,
            _ => mri_rotate_y_i(g, r.out, r.err, &mri_in, None, angle as f32)?,
        };
        mri_in = rot.expect("a rotation without a destination makes one");
    }
    // the voxel-to-voxel transform: -t's or -l's, or the voxel sizes
    let mut lta = match o.transform.take() {
        Some(l) => l,
        None => {
            let mut l = lta_alloc(g, r.out, r.err, 1, Some(&mri_in))?;
            l.ltype = LINEAR_VOX_TO_VOX;
            l
        }
    };
    if parms.write_iterations != 0 {
        parms.lta0 = Some(super::snap::copy_lta(g, r, &lta)?);
    }
    if o.transform_loaded {
        parms.m_l = lta.xforms[0].m_l.clone().expect("a transform's matrix");
    } else {
        let _ = writeln!(r.out, "accounting for voxel sizes in initial transform");
        let Ret::New(mut m_voxsize) = matrix_identity(g, r.out, r.err, 4, None)? else {
            unreachable!("MatrixIdentity makes one")
        };
        m_voxsize.set_relt(1, 1, mri_in.vg.xsize);
        m_voxsize.set_relt(2, 2, mri_in.vg.ysize);
        m_voxsize.set_relt(3, 3, mri_in.vg.zsize);
        let Ret::New(id) = matrix_identity(g, r.out, r.err, 4, None)? else {
            unreachable!("MatrixIdentity makes one")
        };
        parms.m_l = super::search::matrix_of_rows(&super::search::mul44(
            &super::search::rows_of(&m_voxsize),
            &super::search::rows_of(&id),
        ));
    }
    if !fz(o.blur_sigma) {
        let kernel = mri_gaussian1d(g, r.out, r.err, o.blur_sigma as f32, 100)?;
        let Ret::New(m) = mri_convolve_gaussian(g, r.out, r.err, Pair::New(&mri_in), &kernel)?
        else {
            unreachable!("MRIconvolveGaussian without a destination makes one")
        };
        mri_in = m;
    }
    if !o.insertions.is_empty() {
        // the transform's array as GCAinsertLabels reads it: its type and matrix
        let mut l = lta_alloc(g, r.out, r.err, 1, Some(&mri_in))?;
        l.ltype = LINEAR_VOX_TO_VOX;
        l.xforms[0].m_l = Some(parms.m_l.clone());
        let mut t = Transform::new(LINEAR_VOX_TO_VOX, Xform::Lta(l));
        gca_insert_labels(
            g,
            r.out,
            r.err,
            r.env,
            &mut gca,
            &mri_in,
            &mut t,
            &o.insertions,
        )?;
    }
    if parms.write_iterations != 0 {
        // -w: the atlas's most likely volume, its views and the volume
        let Ret::New(mut mri_gca) = mri_clone(g, r.out, r.err, &mri_in, None)? else {
            unreachable!("MRIclone without a destination makes one")
        };
        gca_build_most_likely_volume(g, r.out, r.err, &gca, &mut mri_gca)?;
        super::snap::views(g, r, &mri_gca, &format!("{}_target", parms.base_name))?;
        let fname = format!("{}_target.mgz", parms.base_name);
        let _ = writeln!(r.out, "writing target volume to {fname}...");
        let _ = r.out.flush();
        mri_write(g, r, &mut mri_gca, &fname)?;
    }
    // the searches
    let libm = g.libm_quiet();
    let p2t = prior_to_template_matrix(g, r.out, r.err, &gca)?;
    let lp = LogProbability {
        p2t,
        threads: g.threads.max(1),
        libm: &libm,
    };
    let tal = template_to_prior_matrix(&gca);
    let mut searcher = Searcher {
        gca: &gca,
        lp: &lp,
        clamp: o.gclamp,
        local_inv: None,
        g_means: [0.0; 3],
        cand_means: Vec::new(),
        criterion: if o.exvivo {
            Criterion::Exvivo
        } else if o.robust {
            Criterion::GoodFitting
        } else if o.use_variance {
            Criterion::Variance
        } else {
            Criterion::LogP
        },
    };
    let mut spacing = o.max_spacing;
    for passno in 0..o.nscales.max(0) {
        if o.use_contrast {
            return Err(contrast_refused(g, r));
        }
        let mut gcas = gca_find_stable_samples(
            g,
            r.out,
            r.err,
            r.env,
            &libm,
            &gca,
            spacing,
            o.min_prior,
            Some(&exclude_list),
            o.unknown_nbr_spacing,
            o.vent_spacing,
        )?;
        let nsamples = gcas.len() as i32;
        mark_gcas_classes(&mut gcas);
        let _ = writeln!(r.out, "************************************************");
        let _ = writeln!(
            r.out,
            "spacing={spacing}, using {nsamples} sample points, tol={}...",
            cfmt::e(parms.tol, 2)
        );
        let _ = writeln!(r.out, "************************************************");
        let _ = r.out.flush();
        parms.nsamples = nsamples;
        if let Some(sf) = o.sample_fname.as_deref() {
            gca_write_samples(g, r.out, r.err, r.env, r.dir, &gca, &mri_in, &gcas, sf)?;
            let _ = writeln!(r.out, "samples written");
        }
        let m = parms.m_l.clone();
        // main's `float old_log_p, log_p`
        let old_log_p = searcher.local(g, r, &mut gcas, &mri_in, &m)? as f32;
        register_mri(
            g,
            r,
            &mut searcher,
            &o,
            &mut parms,
            &gca,
            &mut gcas,
            &mut mri_in,
            &tal,
            passno,
            spacing,
        )?;
        let m = parms.m_l.clone();
        let log_p = searcher.local(g, r, &mut gcas, &mri_in, &m)? as f32;
        let _ = writeln!(
            r.out,
            "pass {}, spacing {spacing}: log(p) = {} (old={})",
            passno + 1,
            cfmt::f(f64::from(log_p), 3),
            cfmt::f(f64::from(old_log_p), 3)
        );
        parms.tol = sse::mul64(parms.tol, 10.0);
        spacing /= 2;
    }
    let mut gcas = gca_find_all_samples(
        g,
        r.out,
        r.err,
        &libm,
        &gca,
        Some(&exclude_list),
        o.unknown_nbr_spacing,
    )?;
    mark_gcas_classes(&mut gcas);
    let nsamples = gcas.len() as i32;
    parms.nsamples = nsamples;
    parms.tol = 1e-7;
    parms.start_t += 1;
    if parms.write_iterations != 0 {
        // -w (DIAG_WRITE is always set): the aligned input, its views and the samples
        let m = parms.m_l.clone();
        let mut a = apply_transform(g, r, &gca, &mri_in, &m)?;
        let stem = format!("{}{}", parms.base_name, d3(parms.start_t));
        super::snap::views(g, r, &a, &stem)?;
        mri_write(g, r, &mut a, &format!("{stem}.mgz"))?;
        let s33 = format!("{}{}", parms.base_name, d33(parms.start_t));
        let snap = Snap {
            gca: &gca,
            p2t: &lp.p2t,
            libm: &libm,
        };
        snap.fsamples(
            g,
            r,
            &mut parms,
            &mri_in,
            &mut gcas,
            &m,
            &format!("{s33}_fsamples.mgz"),
        )?;
        snap.pvals(
            g,
            r,
            &mut parms,
            &mri_in,
            &mut gcas,
            &m,
            &format!("{s33}_pvals.mgz"),
        )?;
        snap.means(
            g,
            r,
            &mut parms,
            &mri_in,
            &mut gcas,
            &m,
            &format!("{s33}_means.mgz"),
        )?;
    }
    // the searches' state, kept while -exvivo edits the atlas
    let local_inv = searcher.local_inv.take();
    let (criterion, g_means) = (searcher.criterion, searcher.g_means);
    if o.exvivo {
        exvivo_update(g, r, &mut gca, &mri_in, &parms, &lta)?;
    }
    let mut searcher = Searcher {
        gca: &gca,
        lp: &lp,
        clamp: o.gclamp,
        local_inv,
        criterion,
        g_means,
        cand_means: Vec::new(),
    };
    parms.start_t += 1;
    let _ = writeln!(r.out, "transform before final EM align:");
    let m = parms.m_l.clone();
    print_matrix(g, r, &m);
    let _ = writeln!(r.out);
    let _ = writeln!(r.out, "**************************************************");
    let _ = writeln!(r.out, " EM alignment process ...");
    let _ = writeln!(
        r.out,
        " Computing final MAP estimate using {nsamples} samples. "
    );
    let _ = writeln!(r.out, "**************************************************");
    let _ = r.out.flush();
    parms.clamp = o.gclamp;
    let m = parms.m_l.clone();
    mri_em_align(g, r, &gca, &mri_in, &mut gcas, &lp, &tal, &mut parms, &m)?;
    let _ = writeln!(r.out, "final transform:");
    let m = parms.m_l.clone();
    print_matrix(g, r, &m);
    let _ = writeln!(r.out);
    if parms.write_iterations != 0 {
        let mut a = apply_transform(g, r, &gca, &mri_in, &m)?;
        let stem = format!("{}{}", parms.base_name, d3(parms.start_t));
        super::snap::views(g, r, &a, &stem)?;
        mri_write(g, r, &mut a, &format!("{stem}.mgz"))?;
    }
    let _ = writeln!(r.out, "writing output transformation to {out_fname}...");
    let _ = r.out.flush();
    let written;
    (parms.m_l, written) = write_transform(
        g, r, &gca, &gca_fname, &mri_in, &mut lta, &parms.m_l, &out_fname,
    )?;
    let p2t = lp.p2t.clone();
    let mut transform = Transform::new(LINEAR_VOX_TO_VOX, Xform::Lta(lta));
    if let Some(tsf) = o.transformed_sample_fname.as_deref() {
        let fname = format!("{}.pvals.mgz", parms.base_name);
        let _ = writeln!(
            r.out,
            "writing transformed samples to {tsf} and pvals to {fname}..."
        );
        let _ = r.out.flush();
        gca_transform_and_write_samples(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &gca,
            &mri_in,
            &mut gcas,
            tsf,
            &mut transform,
            &p2t,
        )?;
        let _ = writeln!(r.out, "samples written");
        let _ = r.out.flush();
        gca_transform_and_write_sample_pvals(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &libm,
            &gca,
            &mri_in,
            &mut gcas,
            &fname,
            &mut transform,
            &p2t,
        )?;
    }
    if let Some(norm_fname) = o.norm_fname.clone() {
        let m = parms.m_l.clone();
        searcher.local(g, r, &mut gcas, &mri_in, &m)?;
        normalize(
            g,
            r,
            &o,
            &gca,
            &mri_in,
            &mut gcas,
            &mut transform,
            &p2t,
            &norm_fname,
        )?;
    }
    drop(mri_in);
    let _ = writeln!(r.out, "#VMPC# {NAME} VmPeak  {}", get_vm_peak(g));
    let msec = start.milliseconds();
    let _ = writeln!(
        r.out,
        "FSRUNTIME@ {NAME} {} hours {n_omp_threads} threads",
        cf("%7.4f", msec as f64 / (1000.0 * 60.0 * 60.0))
    );
    let seconds = nint(g, f64::from(sse::div(msec as f32, 1000.0)));
    let _ = writeln!(
        r.out,
        "registration took {} minutes and {} seconds.",
        seconds / 60,
        seconds % 60
    );
    let _ = r.out.flush();
    if !written {
        g.notices.add(
            &FS_1488,
            format!("{NAME}: the output transform {out_fname} was not written: FreeSurfer ends with status 0"),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}

/// The transform written (`mri_em_register.cpp` 874-913): a header volume of the atlas's grid
/// (its geometry, the atlas's file name) as the destination; a name ending in `xfm` (without case)
/// gets the RAS-to-RAS matrix (`converting xform to RAS...`, the matrix before and after), any
/// other the voxel-to-voxel one; `LTAwriteEx`. The matrix, and whether the file was written.
#[allow(clippy::too_many_arguments)]
fn write_transform(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    gca_fname: &str,
    mri_in: &Mri,
    lta: &mut Lta,
    m_l: &Matrix,
    out_fname: &str,
) -> Result<(Matrix, bool), Fatal> {
    let mut mri_dst = mri_alloc_header(
        g,
        r.out,
        r.err,
        gca.width,
        gca.height,
        gca.depth,
        mri_in.mtype,
        mri_in.nframes,
    )?;
    gca_copy_dc_to_mri(g, r.out, r.err, gca, &mut mri_dst)?;
    mri_dst.vg.fname = larmorx_freesurfer_core::cname::CName::new(gca_fname.as_bytes());
    let mut m = m_l.clone();
    let tail = if out_fname.len() >= 3 {
        &out_fname[out_fname.len() - 3..]
    } else {
        out_fname
    };
    if stricmp(g, tail, "XFM") == 0 {
        let _ = writeln!(r.out, "converting xform to RAS...");
        let _ = writeln!(r.out, "initial:");
        let _ = r.out.flush();
        print_matrix(g, r, &m);
        let src = m.clone();
        mri_voxel_xform_to_ras_xform(
            g,
            r.out,
            r.err,
            mri_in,
            Some(&mri_dst),
            Some(&src),
            Some(&mut m),
        )?;
        let _ = writeln!(r.out, "final:");
        print_matrix(g, r, &m);
        lta.ltype = LINEAR_RAS_TO_RAS;
        let _ = r.out.flush();
    } else {
        lta.ltype = LINEAR_VOX_TO_VOX;
    }
    lta.xforms[0].m_l = Some(m.clone());
    get_vol_geom(&mri_in.vg, &mut lta.xforms[0].src);
    get_vol_geom(&mri_dst.vg, &mut lta.xforms[0].dst);
    let written = lta_write_ex(g, r.out, r.err, r.env, r.dir, lta, out_fname)? == log::NO_ERROR;
    if lta.ltype == LINEAR_RAS_TO_RAS {
        let _ = writeln!(r.out, "converting xform back to voxel...");
        let _ = r.out.flush();
        let back = mri_ras_xform_to_voxel_xform(g, r.out, r.err, mri_in, Some(&mri_dst), Some(&m))?
            .expect("a 4 x 4 product");
        lta.xforms[0].m_l = Some(back);
        lta.ltype = LINEAR_VOX_TO_VOX;
    }
    let m_l = lta.xforms[0].m_l.clone().expect("the written matrix");
    Ok((m_l, written))
}

/// `-norm`'s normalization (`mri_em_register.cpp` 937-1140), after the samples' log
/// probabilities under the final transform: every sample not of the four white matter labels
/// gets the log probability -100000 and the label -1; the outliers (2 standard deviations) made
/// unknown; the samples ranked; `sorting <n> (<l>/<r> l/r cerebellum) white matter points by
/// likelihood`; the top `-p` fraction kept, with at least that fraction (plus 0.9, rounded) of
/// each cerebellar white matter's points (`<l>/<r> (l/r) cerebellar points initially in top <p>%,
/// min (<l>,<r>)`), the others made -1; then (with control points) `-nsamples`' file, the
/// normalized volume (`GCAnormalizeSamples`) and `writing normalized volume to <f>...`; with none,
/// `too few control points (<n>) for normalization` (`ERROR_BADPARM`, the program goes on).
#[allow(clippy::too_many_arguments)]
fn normalize(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    gca: &Gca,
    mri_in: &Mri,
    gcas: &mut [GcaSample],
    transform: &mut Transform,
    p2t: &Matrix,
    norm_fname: &str,
) -> Result<(), Fatal> {
    let wm = |l: i32| {
        l == Left_Cerebral_White_Matter
            || l == Right_Cerebral_White_Matter
            || l == Left_Cerebellum_White_Matter
            || l == Right_Cerebellum_White_Matter
    };
    let (mut nleft_cbm, mut nright_cbm, mut nused) = (0i32, 0i32, 0i32);
    for s in gcas.iter_mut() {
        if !wm(s.label) {
            s.log_p = -100000.0;
            s.label = -1;
        } else {
            nused += 1;
            if s.label == Left_Cerebellum_White_Matter {
                nleft_cbm += 1;
            } else if s.label == Right_Cerebellum_White_Matter {
                nright_cbm += 1;
            }
        }
    }
    gca_remove_outlying_samples(
        g, r.out, r.err, r.env, r.dir, gca, gcas, mri_in, transform, p2t, 2.0,
    )?;
    let ordered = gca_rank_samples(gcas);
    let _ = writeln!(
        r.out,
        "sorting {nused} ({nleft_cbm}/{nright_cbm} l/r cerebellum) white matter points by likelihood"
    );
    let top = nint(g, f64::from(nused) * o.ctl_point_pct);
    let (mut nleft_used, mut nright_used) = (0i32, 0i32);
    for i in 0..top.max(0) as usize {
        let l = gcas[ordered[i]].label;
        if l == Left_Cerebellum_White_Matter {
            nleft_used += 1;
        } else if l == Right_Cerebellum_White_Matter {
            nright_used += 1;
        }
    }
    let min_left_cbm = nint(g, f64::from(nleft_cbm) * o.ctl_point_pct + 0.9);
    let min_right_cbm = nint(g, f64::from(nright_cbm) * o.ctl_point_pct + 0.9);
    let _ = writeln!(
        r.out,
        "{nleft_used}/{nright_used} (l/r) cerebellar points initially in top {}%, min ({min_left_cbm},{min_right_cbm})",
        (o.ctl_point_pct * 100.0) as i32
    );
    for i in top.max(0) as usize..gcas.len() {
        let s = &mut gcas[ordered[i]];
        if s.label == Left_Cerebellum_White_Matter && nleft_used < min_left_cbm {
            nleft_used += 1;
        } else if s.label == Right_Cerebellum_White_Matter && nright_used < min_right_cbm {
            nright_used += 1;
        } else {
            s.label = -1;
        }
    }
    if top == 0 {
        log::error_printf(
            g,
            r.err,
            ERROR_BADPARM,
            &format!("{NAME}: too few control points ({nused}) for normalization"),
        );
        return Ok(());
    }
    if let Some(nf) = o.normalized_transformed_sample_fname.as_deref() {
        gca_transform_and_write_samples(
            g, r.out, r.err, r.env, r.dir, gca, mri_in, gcas, nf, transform, p2t,
        )?;
    }
    let norm = gca_normalize_samples(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        mri_in,
        gca,
        gcas,
        transform,
        p2t,
        o.ctl_point_fname.as_deref(),
    )?;
    let Some(mut norm) = norm else {
        // FS-1389: FreeSurfer then writes no volume and crashes
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        let _ = writeln!(
            r.err,
            "{NAME}: -norm: a volume of this type cannot be normalized"
        );
        return Err(Fatal::Exit(1));
    };
    let _ = writeln!(r.out, "writing normalized volume to {norm_fname}...");
    let _ = r.out.flush();
    if mri_write(g, r, &mut norm, norm_fname)? != 0 {
        log::error_exit(
            g,
            r.err,
            ERROR_BADFILE,
            &format!("{NAME}: could not write normalized volume to {norm_fname}"),
        )?;
    }
    Ok(())
}

/// `-exvivo`'s atlas update after the searches: `GCAupdateDistributions(gca, mri_in, transform)`
/// and `GCAwrite(gca, "exvivo.gca")` (in the working folder). FS-1441: FreeSurfer maps the atlas's
/// nodes into the image through the transform's inverse, which nothing has computed (the
/// identity of a new transform, or of one read with `-t`; the last EM alignment's when one ran):
/// by default the inverse of the transform found, noted when it differs (reproduce: the stale
/// one).
fn exvivo_update(
    g: &mut Globals,
    r: &mut Run,
    gca: &mut Gca,
    mri: &Mri,
    parms: &Parms,
    lta: &Lta,
) -> Result<(), Fatal> {
    let stale = match parms.inv.as_ref() {
        Some(l) => l.inv_xforms[0].m_l.clone(),
        None => lta.inv_xforms.first().and_then(|t| t.m_l.clone()),
    };
    let stale = match stale {
        Some(m) => m,
        None => {
            let Ret::New(id) = matrix_identity(g, r.out, r.err, 4, None)? else {
                unreachable!("MatrixIdentity makes one")
            };
            id
        }
    };
    let inv = if g.notices.reproduce() {
        g.notices.add(
            &FS_1441,
            format!("{NAME} -exvivo: the atlas's new means are taken through a transform inverse never computed (FreeSurfer's)"),
        );
        stale
    } else {
        let fresh = inverse(g, r.out, r.err, &mut None, &parms.m_l)?;
        if super::search::rows_of(&fresh) != super::search::rows_of(&stale) {
            g.notices.add(
                &FS_1441,
                format!("{NAME} -exvivo: the atlas's new means are taken through the transform's own inverse (FreeSurfer uses one never computed)"),
            );
        }
        fresh
    };
    gca_update_distributions(g, r.out, r.err, gca, mri, &parms.m_l, &inv)?;
    gca_write(g, r.out, r.err, r.dir, gca, "exvivo.gca");
    Ok(())
}

/// `register_mri(mri_in, gca, &parms, passno, spacing)`: `find_optimal_transform` on a copy of
/// the transform, then an EM alignment (without `-exvivo`), whose result is then replaced by the
/// copy (FS-1371: FreeSurfer copies the search's matrix back over it); `Resulting transform:`.
#[allow(clippy::too_many_arguments)]
fn register_mri(
    g: &mut Globals,
    r: &mut Run,
    s: &mut Searcher,
    o: &Options,
    parms: &mut Parms,
    gca: &Gca,
    gcas: &mut [GcaSample],
    mri: &mut Mri,
    tal: &larmorx_freesurfer_core::affine::AffineMatrix,
    passno: i32,
    spacing: i32,
) -> Result<(), Fatal> {
    let mut m_l = parms.m_l.clone();
    parms.aliased = false;
    let _ = writeln!(r.out, "register_mri: find_optimal_transform");
    find_optimal_transform(g, r, s, o, parms, gca, gcas, mri, &mut m_l, passno, spacing)?;
    parms.m_l = m_l.clone();
    if g.gdiag & DIAG_SHOW != 0 {
        let _ = writeln!(r.out, "global search transform:");
        print_matrix(g, r, &m_l);
    }
    parms.start_t += 1;
    let _ = writeln!(r.out, "***********************************************");
    let _ = writeln!(
        r.out,
        "Computing MAP estimate using {} samples...",
        parms.nsamples
    );
    let _ = writeln!(r.out, "***********************************************");
    let _ = r.out.flush();
    if !o.exvivo {
        let lp = s.lp;
        mri_em_align(g, r, gca, mri, gcas, lp, tal, parms, &m_l)?;
        // FS-1444: after -w's apply_transform the program's array is this matrix, so FreeSurfer
        // keeps the EM alignment's result (otherwise discarded: FS-1371); by default discarded
        if parms.aliased && super::search::rows_of(&parms.m_l) != super::search::rows_of(&m_l) {
            g.notices.add(
                &FS_1444,
                format!("{NAME} -w: FreeSurfer keeps each pass's EM alignment (its snapshots change the transform)"),
            );
            if g.notices.reproduce() {
                m_l = parms.m_l.clone();
            }
        }
    }
    parms.m_l = m_l;
    let _ = writeln!(r.out, "Resulting transform:");
    let m = parms.m_l.clone();
    print_matrix(g, r, &m);
    let _ = writeln!(r.out);
    if g.gdiag & DIAG_WRITE != 0 && larmorx_freesurfer_core::diag::verbose_on(g) {
        let a = apply_transform(g, r, gca, mri, &m)?;
        super::snap::views(g, r, &a, &format!("{}_after_alignment", parms.base_name))?;
    }
    Ok(())
}

/// `find_optimal_transform(mri, gca, gcas, nsamples, m_L, passno, write_iterations, spacing)`.
#[allow(clippy::too_many_arguments)]
fn find_optimal_transform(
    g: &mut Globals,
    r: &mut Run,
    s: &mut Searcher,
    o: &Options,
    parms: &mut Parms,
    gca: &Gca,
    gcas: &mut [GcaSample],
    mri: &mut Mri,
    m_l: &mut Matrix,
    passno: i32,
    spacing: i32,
) -> Result<(), Fatal> {
    let _ = writeln!(
        r.out,
        "find_optimal_transform: nsamples {}, passno {passno}, spacing {spacing}",
        gcas.len()
    );
    let mut min_search_scale = MIN_SEARCH_SCALE;
    let scale_samples = if o.gscale_samples != 0 {
        o.gscale_samples
    } else if spacing >= 16 {
        5
    } else {
        3
    };
    if spacing >= 8 {
        min_search_scale = sse::div(min_search_scale, 4.0);
    }
    let mut max_log_p = s.local(g, r, gcas, mri, m_l)?;
    let Ret::New(mut mri_gca) = mri_clone(g, r.out, r.err, mri, None)? else {
        unreachable!("MRIclone without a destination makes one")
    };
    gca_mri(g, r.out, r.err, gca, &mut mri_gca)?;
    let (_, gca_means) = center_of_mass(g, r.err, &mri_gca, 0)?;
    let Ret::New(mut m_origin) = matrix_identity(g, r.out, r.err, 4, None)? else {
        unreachable!("MatrixIdentity makes one")
    };
    for k in 0..3 {
        m_origin.set_relt(
            k as i32 + 1,
            4,
            sse::mul64(gca_means[k], f64::from(o.center as f32)) as f32,
        );
    }
    m_origin.set_relt(4, 4, 1.0);
    let lp = s.lp;
    let snap = Snap {
        gca,
        p2t: &lp.p2t,
        libm: lp.libm,
    };
    let wi = parms.write_iterations;
    let diag_write = g.gdiag & DIAG_WRITE != 0;
    if passno == 0 {
        if o.noiscale {
            if o.prior_iscale > 0.0 {
                mri_scalar_mul_frame(g, r.out, r.err, Pair::Same(mri), o.prior_iscale as f32, 0)?;
            }
        } else {
            if diag_write && wi > 0 {
                // FS-1444: apply_transform makes the program's array hold this pass's matrix
                parms.aliased = true;
                let mut a = apply_transform(g, r, gca, mri, m_l)?;
                let fname = format!("{}_before_intensity.mgz", parms.base_name);
                let _ = writeln!(r.out, "writing snapshot to {fname}...");
                let _ = r.out.flush();
                mri_write(g, r, &mut a, &fname)?;
            }
            gca_histo_scale_image_intensities(g, r.out, r.err, r.env, r.dir, gca, mri, !o.skull)?;
        }
        if diag_write && wi > 0 {
            parms.aliased = true;
            let mut a = apply_transform(g, r, gca, mri, m_l)?;
            let fname = format!("{}000.mgz", parms.base_name);
            let _ = writeln!(r.out, "writing snapshot to {fname}...");
            let _ = r.out.flush();
            mri_write(g, r, &mut a, &fname)?;
            super::snap::views(g, r, &a, &format!("{}000", parms.base_name))?;
            let b = parms.base_name.clone();
            snap.fsamples(g, r, parms, mri, gcas, m_l, &format!("{b}000_fsamples.mgz"))?;
            snap.pvals(g, r, parms, mri, gcas, m_l, &format!("{b}000_pvals.mgz"))?;
            snap.means(g, r, parms, mri, gcas, m_l, &format!("{b}000_means.mgz"))?;
        }
    }
    if passno == 0 && !o.transform_loaded {
        if let Some(fname) = o.gca_mean_fname.as_deref() {
            let _ = writeln!(r.out, "writing gca volume to {fname}...");
            mri_write(g, r, &mut mri_gca, fname)?;
            let _ = writeln!(r.out, "done");
            let _ = r.out.flush();
        }
        let _ = writeln!(r.out, "initial log_p = {}", cfmt::f(max_log_p, 3));
        let _ = writeln!(r.out, "************************************************");
        let _ = writeln!(r.out, "First Search limited to translation only.");
        let _ = writeln!(r.out, "************************************************");
        if o.skull {
            remove_neck(g, r, mri)?;
        }
        let _ = find_optimal_translation(g, r, s, gcas, mri, m_l, -200.0, 200.0, 19.0, 7)?;
        max_log_p = s.local(g, r, gcas, mri, m_l)?;
        let _ = writeln!(
            r.out,
            "Found translation: ({}, {}, {}): log p = {}",
            cfmt::f(f64::from(m_l.relt(1, 4)), 1),
            cfmt::f(f64::from(m_l.relt(2, 4)), 1),
            cfmt::f(f64::from(m_l.relt(3, 4)), 1),
            cfmt::f(max_log_p, 3)
        );
        // the translation counts as one time step
        parms.start_t += 1;
        if wi != 0 {
            parms.aliased = true;
            let a = apply_transform(g, r, gca, mri, m_l)?;
            let stem = format!("{}{}", parms.base_name, d3(parms.start_t));
            super::snap::views(g, r, &a, &stem)?;
            let fname = format!("{stem}.mgz");
            let _ = writeln!(r.out, "writing image after centering to {fname}...");
            let _ = r.out.flush();
            let mut a = a;
            mri_write(g, r, &mut a, &fname)?;
            snap.fsamples(g, r, parms, mri, gcas, m_l, &format!("{stem}_fsamples.mgz"))?;
            snap.pvals(g, r, parms, mri, gcas, m_l, &format!("{stem}_pvals.mgz"))?;
            snap.means(g, r, parms, mri, gcas, m_l, &format!("{stem}_means.mgz"))?;
            if let Ret::New(mut inv) =
                mri_inverse_linear_transform(g, r.out, r.err, mri, None, Some(m_l))?
            {
                mri_write(g, r, &mut inv, &format!("{stem}.inv.mgz"))?;
            }
        }
    }
    drop(mri_gca);
    let lin = LinearSettings {
        rigid: o.rigid,
        exvivo: o.exvivo,
    };
    let ts = TransformSettings {
        scale_samples,
        max_angle: o.max_angle,
        max_angles: o.max_angles,
        max_scale_pct: o.max_scale_pct,
        max_trans: o.max_trans,
        min_scales: o.min_scales,
        tol: o.tol,
    };
    let base = parms.base_name.clone();
    let start_t = parms.start_t;
    let mut on_iter = |g: &mut Globals,
                       r: &mut Run,
                       gcas: &mut [GcaSample],
                       mri: &Mri,
                       m: &Matrix,
                       niter: i32|
     -> Result<(), Fatal> {
        if wi == 0 {
            return Ok(());
        }
        parms.aliased = true;
        let mut a = apply_transform(g, r, gca, mri, m)?;
        let n = start_t + niter + 1;
        let stem = format!("{base}{}", d3(n));
        super::snap::views(g, r, &a, &stem)?;
        let fname = format!("{stem}.mgz");
        let _ = writeln!(r.out, "writing {fname}");
        mri_write(g, r, &mut a, &fname)?;
        let s33 = format!("{base}{}", d33(n));
        snap.fsamples(g, r, parms, mri, gcas, m, &format!("{s33}_fsamples.mgz"))?;
        snap.means(g, r, parms, mri, gcas, m, &format!("{s33}_means.mgz"))?;
        Ok(())
    };
    let niter = nine_parameter_search(
        g,
        r,
        s,
        &lin,
        &ts,
        gcas,
        mri,
        m_l,
        &m_origin,
        spacing,
        max_log_p,
        min_search_scale,
        &mut on_iter,
    )?;
    parms.start_t += niter;
    Ok(())
}

/// `-skull`'s neck removal (`find_optimal_transform` 1406-1446): the volume's histogram (its
/// zero bin cleared) smoothed, the end of its highest peak in the lower third doubled as the
/// real-data threshold (at most half the maximum for a conformed volume), the skull's bounding box,
/// and everything below the box's top plus 1.1 times its width (at least 190 for a conformed
/// volume) set to 0.
fn remove_neck(g: &mut Globals, r: &mut Run, mri: &mut Mri) -> Result<(), Fatal> {
    use larmorx_freesurfer_core::histo::{
        histo_find_end_of_peak, histo_find_highest_peak_in_region, histo_smooth,
    };
    let (_, fmin, fmax) = mri_val_range(g, r.err, mri)?;
    let nbins = nint(g, f64::from(sse::add(sse::sub(fmax, fmin), 1.0)));
    let mut h_mri = mri_histogram(g, r.err, mri, nbins)?;
    if !h_mri.counts.is_empty() {
        h_mri.counts[0] = 0.0;
    }
    let h_smooth = histo_smooth(g, &h_mri, None, 2.0)
        .into_new()
        .expect("a new histogram");
    let mri_peak = histo_find_highest_peak_in_region(&h_smooth, 0, h_smooth.nbins / 3);
    let min_real_bin = histo_find_end_of_peak(g, &h_smooth, mri_peak, 0.25);
    let mut min_real_val = sse::mul(2.0, h_smooth.bins[min_real_bin as usize]);
    let conformed = mri_conformed(g, &mri.vg) != 0;
    if conformed && min_real_val > sse::div(fmax, 2.0) {
        min_real_val = sse::div(fmax, 2.0);
    }
    let _ = writeln!(
        r.out,
        "using real data threshold={}",
        cfmt::f(f64::from(min_real_val), 1)
    );
    let mut bx = MriRegion::default();
    find_approximate_skull_bounding_box(g, r.out, r.err, mri, min_real_val as i32, &mut bx)?;
    bx.y = sse::add64(f64::from(bx.y), sse::mul64(1.1, f64::from(bx.dx))) as i32;
    bx.dy = (mri.vg.height - 1) - bx.y;
    bx.x = 0;
    bx.z = 0;
    bx.dx = mri.vg.width;
    bx.dz = mri.vg.depth;
    if conformed && bx.y < 190 {
        bx.y = 190;
        bx.dy = (mri.vg.height - 1) - bx.y;
    }
    mri_fill_box(g, r.err, mri, &bx, 0.0)?;
    Ok(())
}

/// `MRIwrite(mri, fname)` (its status ignored, as `mri_em_register` ignores it).
pub(super) fn mri_write(
    g: &mut Globals,
    r: &mut Run,
    mri: &mut Mri,
    fname: &str,
) -> Result<i32, Fatal> {
    larmorx_freesurfer_io::mriio::mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        mri,
        fname,
        None,
        MGZ_INTENT_UNKNOWN,
    )
}

/// `-contrast`'s samples: `GCAfindContrastSamples` refuses (`GCAfindContrastSamples: no longer
/// supported`) and gives no samples, which FreeSurfer then marks and crashes on (FS-1383:
/// `reproduce` status 139; by default a clear error, status 1).
fn contrast_refused(g: &mut Globals, r: &mut Run) -> Fatal {
    let _ = r.out.flush();
    log::error_printf(
        g,
        r.err,
        larmorx_freesurfer_core::log::ERROR_UNSUPPORTED,
        "GCAfindContrastSamples: no longer supported",
    );
    g.notices.add(
        &FS_1383,
        format!("{NAME}: -contrast: FreeSurfer's contrast samples are no longer supported and it crashes on the missing samples"),
    );
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "{NAME}: -contrast is no longer supported");
    Fatal::Exit(1)
}

/// `-t2mask` / `-amask` on one input (`mri_em_register.cpp` 465-479): the T2 volume (FS-1380:
/// FreeSurfer's message when it cannot be read names `-mask`'s file, `(null)` without one; by
/// default the T2 volume's name), the aparc+aseg volume when given, `MRImask_with_T2_and_aparc_aseg`
/// with `MM_FROM_EXTERIOR` (5), both freed (`MRIfree` of no aparc+aseg prints `MRIfree: null
/// pointer`).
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
                &FS_1380,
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

/// `-renorm`'s file (`mri_em_register.cpp` 380-416): its lines (`fgetl` of 199 bytes) counted
/// (`reading <n> labels from <file>...`), then each read by `sscanf("%e  %e")` as a label (the
/// first number made an `int`) and an intensity. A file that cannot be opened: `could not read
/// <file>`, `ERROR_NOFILE` (a folder opens and holds no line). FS-1384: a line that does not give
/// both numbers leaves FreeSurfer's variables as the line before set them (the first line: not
/// set at all); `reproduce` keeps the previous values (0 before the first), by default a clear
/// error, status 1.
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
            if i == 0 {
                g.notices.add(
                    &FS_1386,
                    format!("{NAME}: the first line of {fname} does not hold a label and an intensity: FreeSurfer uses values never set"),
                );
            } else {
                g.notices.add(
                    &FS_1384,
                    format!("{NAME}: line {} of {fname} does not hold a label and an intensity: FreeSurfer keeps the values before it", i + 1),
                );
            }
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
        labels.push(larmorx_freesurfer_gca::gca::to_int(
            g,
            f64::from(f1),
            "mri_em_register",
        ));
        intensities.push(f2);
    }
    Ok((labels, intensities))
}
