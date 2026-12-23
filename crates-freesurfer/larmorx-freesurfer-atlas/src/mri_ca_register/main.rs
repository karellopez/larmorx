// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_register`'s program (`mri_ca_register/mri_ca_register.cpp` 64-176, `main` 177-1645,
//! `get_option` 1647-2344, `print_help` 2346-2350, `write_vector_field` 2352-2382 of FreeSurfer
//! 8.2.0; track A's relay 68): the entry point [`run`] (registered as `mri_ca_register` in the
//! crate's `PROGRAMS`), [`main`] and the options ([`get_option`]).
//!
//! `mri_ca_register [options] <input> ... <atlas.gca> <output.m3z>` (recon-all: `-nobigventricles
//! -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz RB_all_2020-01-02.gca
//! transforms/talairach.m3z`). The version options; the options while the next argument starts
//! with `-` (compared without case, as written; then by their first letter); fewer than three
//! arguments left: the help, status 1. Each input read (with `-mask`, its voxels where the mask is
//! below 5 cleared) into one volume of frames; the atlas read and edited, its neighbour statistics
//! freed; the linear transform inverted; the variances unified; the morph made on the atlas's prior
//! grid and initialised (`GCAMinit`); the coefficients relaxed for the first registration
//! (`-align-after`), the registration (`GCAMregister`); with `-align-after` the atlas renormalized
//! by structure alignment and two more registrations (folds forbidden, then allowed); the labels
//! reset to the most likely ones and a last registration without the label term; the morph written
//! (`GCAMwrite`); the call counts and times; status 0.
//!
//! Paths not ported yet end with FreeSurfer's context and "is not ported yet" (the list in
//! `docs/findings/freesurfer-mri-ca-register.md`, "The program (relay 68)"). The renormalization
//! by structure alignment with the morph (`-align-after`, recon-all's) is fs.gca's
//! `renorm_align` (relay 69); the linear one (`-align`, `-secondpassrenorm`) its
//! `renorm_linear` (relay 77); `-dist`, `-area`, `-map` and `-likelihood` its `gcam_option_terms`
//! (relay 84): every option is ported. Left: the files `DIAG_VERBOSE` adds (FreeSurfer's diagnostic
//! flags are never set on an official run here).
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mri-ca-register.md`): FS-271 (an option without its values),
//! FS-1409 (the T2 volume's message names the mask), FS-1410 (`-vf` into a file that cannot be
//! opened), FS-1411 (`-TR`, `-TE`, `-alpha` do not reach the FLASH model), FS-1419 and FS-1421
//! (an atlas with gradient inputs), FS-1420 (`-align -W -bigventricles`: the log), FS-1423 (a
//! previous morph whose name's type is not a morph's).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{
    FS_271, FS_1347, FS_1348, FS_1358, FS_1359, FS_1360, FS_1361, FS_1362, FS_1409, FS_1410,
    FS_1411, FS_1419, FS_1420, FS_1421, FS_1423, FS_1471, FS_1477, FS_1483,
};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::{atof, atoi, fmt_f, note_glibc07};
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::{DIAG_WRITE, diag_init, verbose_on};
use larmorx_freesurfer_core::globals::{Globals, gcam_call};
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::histo::{
    histo_find_end_of_peak, histo_find_last_peak, histo_find_start_of_peak, histo_smooth,
};
use larmorx_freesurfer_core::log::{
    self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, ERROR_NOMEMORY, ERROR_UNSUPPORTED, Fatal,
    NO_ERROR,
};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{
    file_name_only, file_name_remove_extension, get_vm_peak, nint, resolve, scan_d, stricmp,
};
use larmorx_freesurfer_core::version::handle_version_option;
use larmorx_freesurfer_filter::conv::mri_gaussian1d;
use larmorx_freesurfer_filter::segment::mri_segment;
use larmorx_freesurfer_filter::t2mask::mri_mask_with_t2_and_aparc_aseg;
use larmorx_freesurfer_gca::blur_ushort::blur_input;
use larmorx_freesurfer_gca::covar::gca_regularize_covariance;
use larmorx_freesurfer_gca::edit::{
    gca_insert_labels, gca_remove_hemi, gca_remove_label, gca_renormalize_intensities,
    gca_renormalize_to_example,
};
use larmorx_freesurfer_gca::flash::{
    gca_create_flash_gca_from_flash_gca, gca_create_flash_gca_from_parameter_gca,
    gca_renormalize_to_flash,
};
use larmorx_freesurfer_gca::gca::{
    GCA_FLASH, GCA_PARAM, Gca, gca_prior_to_node, gca_source_voxel_to_prior,
};
use larmorx_freesurfer_gca::gca_write::gca_write;
use larmorx_freesurfer_gca::gcam::{
    CURRENT_POSITIONS, GCAM_AREA_INVALID, GCAM_INVALID, GCAM_POSITION_INVALID, GCAM_STATUS, Gcam,
    ORIGINAL_POSITIONS, cma_label_to_name, gcam_alloc, gcam_compute_metric_properties,
    gcam_compute_original_properties, gcam_copy_node_positions, gcam_invert, gcam_read,
    gcam_store_metric_properties, gcam_write_mri,
};
use larmorx_freesurfer_gca::gcam_energy::{GCAM_IGNORE_LIKELIHOOD, GCAM_USE_LIKELIHOOD};
use larmorx_freesurfer_gca::gcam_init::{
    GcLocator, gc_of, gca_unify_variance, gcam_compute_labels, gcam_compute_max_prior_labels,
    gcam_ignore_zero, gcam_init, gcam_init_previous, gcam_set_label_status, gcam_set_status,
};
use larmorx_freesurfer_gca::gcam_parms::{
    GCAM_INTEGRATE_BOTH, GCAM_INTEGRATE_FIXED, GCAM_INTEGRATE_OPTIMAL, GcamParms, TwmVolume,
};
use larmorx_freesurfer_gca::gcam_register::gcam_register;
use larmorx_freesurfer_gca::gcam_reinit::gcam_reinit_with_lta;
use larmorx_freesurfer_gca::gcam_snapshot::{
    DiagWrite, gcam_build_most_likely_volume, write_target,
};
use larmorx_freesurfer_gca::gcam_unfold::gcam_remove_negative_nodes;
use larmorx_freesurfer_gca::gcam_ventricles::gcam_register_ventricles;
use larmorx_freesurfer_gca::gcam_write::gcam_write;
use larmorx_freesurfer_gca::histo_norm::gca_map_renormalize_with_histograms;
use larmorx_freesurfer_gca::histoscale::{
    gca_apply_renormalization, gca_free_gibbs, gca_histo_scale_image_intensities,
};
use larmorx_freesurfer_gca::map_renorm::{
    gca_map_renormalize, gca_map_renormalize_by_class, prior_to_source_rows,
};
use larmorx_freesurfer_gca::morph::gcam_sample_inverse_morph;
use larmorx_freesurfer_gca::normchan::gca_regularize_conditional_densities;
use larmorx_freesurfer_gca::p2s::PriorToSource;
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::renorm_align::{
    Alignment, Renormalization, gca_compute_renormalization_with_alignment,
    gca_map_renormalize_with_alignment, gca_seq_renormalize_with_alignment,
};
use larmorx_freesurfer_gca::samples::{gca_find_gc, template_to_prior_matrix};
use larmorx_freesurfer_gca::transform::{
    GcaLtaIo, Transform, transform_alloc, transform_invert, transform_read, transform_sample,
    transform_sample_inverse_float,
};
use larmorx_freesurfer_io::ctrpoints::{ControlInfo, mri_read_control_points};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::lta::{LINEAR_RAS_TO_RAS, LINEAR_VOX_TO_VOX, Lta, MORPH_3D_TYPE};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::vol_geom::world_to_voxel;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, mri_clear, mri_clone, mri_copy_frame};
use larmorx_freesurfer_volume::cma::{
    Brain_Stem, Left_Cerebellum_Cortex, Left_Cerebellum_White_Matter, Left_Cerebral_White_Matter,
    MAX_CMA_LABEL, MAX_CMA_LABELS, Right_Cerebellum_Cortex, Right_Cerebellum_White_Matter,
    Right_Cerebral_White_Matter, is_lh_class, is_rh_class, is_unknown,
};
use larmorx_freesurfer_volume::coords::surface_ras_to_voxel;
use larmorx_freesurfer_volume::labels::mri_erase_border_planes;
use larmorx_freesurfer_volume::ltawrite::{lta_read, lta_write};
use larmorx_freesurfer_volume::mrihisto::mri_histogram;
use larmorx_freesurfer_volume::mriset::{mri_dilate, mri_mask};
use larmorx_freesurfer_volume::sample::{SAMPLE_TRILINEAR, sample_volume};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_ca_register";

/// `mri_ca_register.help.xml`, the text `print_help` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mri_ca_register.help.xml");

/// A crash's status (SIGSEGV).
const SEGFAULT: i32 = 139;
/// `MIN_WM_VAL` (`WM_MIN_VAL`): the mask's values below it clear the input.
const MIN_WM_VAL: i32 = 5;
/// `MM_FROM_EXTERIOR`: how far into the brain mask the T2 masking erases bright voxels.
const MM_FROM_EXTERIOR: i32 = 5;
/// `MAX_INSERTIONS` (gca.h).
const MAX_INSERTIONS: usize = 20;
/// `MAX_READS`.
const MAX_READS: usize = 100;
/// `GCA_DEFAULT_NOISE_PARAMETER`.
const GCA_DEFAULT_NOISE_PARAMETER: f64 = 1.0;
/// `DEFAULT_CTL_POINT_PCT`.
const DEFAULT_CTL_POINT_PCT: f64 = 0.25;
/// `MIN_PRIOR` (gca.h).
const MIN_PRIOR: f32 = 0.5;
/// `EXP_K` (gcamorph.h).
const EXP_K: f64 = 20.0;
/// gca.h's `GCA_XGRAD`, `GCA_YGRAD`, `GCA_ZGRAD`.
const GCA_XGRAD: i32 = 0x0002;
const GCA_YGRAD: i32 = 0x0004;
const GCA_ZGRAD: i32 = 0x0008;
const GCA_GRAD: i32 = GCA_XGRAD | GCA_YGRAD | GCA_ZGRAD;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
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

/// `FZERO(f)`.
fn fz(f: f64) -> bool {
    f.abs() < f64::from(f32::EPSILON)
}

/// The settings the options give (the file-scope variables of `mri_ca_register.cpp`).
pub struct Options {
    pub nozero: bool,
    pub remove_cerebellum: bool,
    pub remove_lh: bool,
    pub remove_rh: bool,
    pub remove_bright: bool,
    pub map_to_flash: bool,
    pub gsmooth_sigma: f32,
    /// `insert_labels`, `insert_intensities`, `insert_coords`, `insert_whalf` per insertion.
    pub insertions: Vec<[i32; 6]>,
    pub avgs: i32,
    pub read_lta: bool,
    pub t2_mask_fname: Option<String>,
    pub t2_thresh: f64,
    pub aparc_aseg_fname: Option<String>,
    pub mask_fname: Option<String>,
    pub norm_fname: Option<String>,
    pub renormalize: bool,
    pub renormalize_new: bool,
    pub renormalize_align: bool,
    pub renormalize_align_after: bool,
    pub renorm_with_histos: bool,
    pub long_reg_fname: Option<String>,
    pub write_gca_fname: Option<String>,
    pub regularize: f32,
    pub regularize_mean: f32,
    pub example_t1: Option<String>,
    pub example_segmentation: Option<String>,
    pub register_wm_flag: bool,
    pub tr: f64,
    pub alpha: f64,
    pub te: f64,
    pub tl_fname: Option<String>,
    pub read_intensity_fname: Vec<String>,
    pub sample_fname: Option<String>,
    pub transformed_sample_fname: Option<String>,
    pub normalized_transformed_sample_fname: Option<String>,
    pub ctl_point_fname: Option<String>,
    pub novar: bool,
    pub reinit: bool,
    pub use_contrast: bool,
    pub min_prior: f32,
    pub reset: bool,
    /// `-diag`'s file (opened for writing, written to by nothing, closed at the end).
    pub diag_fp: Option<std::fs::File>,
    pub translation_only: bool,
    pub twm_fname: Option<String>,
    pub renormalization_fname: Option<String>,
    pub tissue_parms_fname: Option<String>,
    pub center: bool,
    pub nreductions: i32,
    pub xform_name: Option<String>,
    pub noscale: bool,
    pub gca_mean_fname: Option<String>,
    /// `-T`'s transform (`transform_loaded`).
    pub transform: Option<Transform>,
    pub vf_fname: Option<String>,
    pub blur_sigma: f64,
    pub handle_expanded_ventricles: bool,
    pub do_secondpass_renorm: bool,
    pub ctl_point_pct: f64,
    pub rusage_file: Option<String>,
    /// `-threads`' count (`n_omp_threads` given to `omp_set_num_threads`).
    pub threads: Option<i32>,
}

impl Options {
    /// The initial values.
    pub fn new() -> Options {
        Options {
            nozero: false,
            remove_cerebellum: false,
            remove_lh: false,
            remove_rh: false,
            remove_bright: false,
            map_to_flash: false,
            gsmooth_sigma: -1.0,
            insertions: Vec::new(),
            avgs: 0,
            read_lta: false,
            t2_mask_fname: None,
            t2_thresh: 0.0,
            aparc_aseg_fname: None,
            mask_fname: None,
            norm_fname: None,
            renormalize: false,
            renormalize_new: false,
            renormalize_align: false,
            renormalize_align_after: false,
            renorm_with_histos: false,
            long_reg_fname: None,
            write_gca_fname: None,
            regularize: 0.0,
            regularize_mean: 0.0,
            example_t1: None,
            example_segmentation: None,
            register_wm_flag: false,
            tr: -1.0,
            alpha: -1.0,
            te: -1.0,
            tl_fname: None,
            read_intensity_fname: Vec::new(),
            sample_fname: None,
            transformed_sample_fname: None,
            normalized_transformed_sample_fname: None,
            ctl_point_fname: None,
            novar: true,
            reinit: false,
            use_contrast: false,
            min_prior: MIN_PRIOR,
            reset: false,
            diag_fp: None,
            translation_only: false,
            twm_fname: None,
            renormalization_fname: None,
            tissue_parms_fname: None,
            center: true,
            nreductions: 1,
            xform_name: None,
            noscale: false,
            gca_mean_fname: None,
            transform: None,
            vf_fname: None,
            blur_sigma: 0.0,
            handle_expanded_ventricles: false,
            do_secondpass_renorm: false,
            ctl_point_pct: DEFAULT_CTL_POINT_PCT,
            rusage_file: None,
            threads: None,
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Options::new()
    }
}

/// `main`'s initial `parms` (`mri_ca_register.cpp` 196-223).
pub fn default_parms() -> GcamParms {
    GcamParms {
        l_log_likelihood: f64::from(0.2f32),
        niterations: 500,
        levels: 6,
        scale_smoothness: 1,
        uncompress: 0,
        npasses: 1,
        diag_write_snapshots: 1,
        diag_sample_type: SAMPLE_TRILINEAR,
        relabel_avgs: -1,
        reset_avgs: 0,
        dt: 0.05,
        momentum: 0.9,
        tol: 0.05,
        l_jacobian: 1.0,
        l_label: 1.0,
        l_map: 0.0,
        label_dist: 10.0,
        l_smoothness: 2.0,
        start_t: 0,
        max_grad: 0.3,
        sigma: f64::from(2.0f32),
        exp_k: 20.0,
        min_avgs: 0,
        navgs: 256,
        noneg: 1,
        ratio_thresh: 0.1,
        nsmall: 1,
        integration_type: GCAM_INTEGRATE_BOTH,
        ..GcamParms::default()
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

/// `mri_ca_register`'s entry point: its original arguments (without the program's name), the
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
    larmorx_freesurfer_gca::register_io();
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

/// `print_help()` (`outputHelpXml`).
fn print_help(g: &mut Globals, r: &mut Run) {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
}

/// `-renorm`'s file (`main` 485-520 and again 1333-1368; relay 71, as `mri_ca_normalize`'s reader,
/// its defects shared): its lines (`fgetl` of 199 bytes) counted (`reading <n>
/// labels from <file>...`; `mri_ca_label` without the dots), then each read by `sscanf("%e  %e")` as a label (the first number
/// made an `int`) and an intensity. A file that cannot be opened: `could not read <file>`,
/// `ERROR_NOFILE` (a folder opens and holds no line). FS-1471: a line that does not give both
/// numbers leaves FreeSurfer's variables as the line before set them (the first line: never set);
/// `reproduce` keeps the previous values (0 before the first), by default a clear error, status 1.
pub fn read_renormalization(
    g: &mut Globals,
    r: &mut Run,
    fname: &str,
    dots: &str,
) -> Result<(Vec<i32>, Vec<f32>), Fatal> {
    use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
    let name = g.progname.clone();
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
                &format!("{name}: could not read {fname}"),
            )?;
            unreachable!("ErrorExit ends the program")
        }
    };
    let mut cur = std::io::Cursor::new(&bytes[..]);
    let mut lines = Vec::new();
    while let Some(l) = larmorx_freesurfer_core::utils::fgetl(&mut cur, 199) {
        lines.push(l);
    }
    let _ = writeln!(r.out, "reading {} labels from {fname}{dots}", lines.len());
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
                    &FS_1477,
                    format!("{name}: the first line of {fname} does not hold a label and an intensity: FreeSurfer uses values never set"),
                );
            } else {
                g.notices.add(
                    &FS_1471,
                    format!("{name}: line {} of {fname} does not hold a label and an intensity: FreeSurfer keeps the values before it", i + 1),
                );
            }
            if !g.notices.reproduce() {
                let _ = r.out.flush();
                let _ = writeln!(
                    r.err,
                    "{name}: {fname}: line {} does not hold a label and an intensity",
                    i + 1
                );
                return Err(Fatal::Exit(1));
            }
        }
        labels.push(larmorx_freesurfer_gca::gca::to_int(g, f64::from(f1), &name));
        intensities.push(f2);
    }
    Ok((labels, intensities))
}

/// `remove_bright_stuff(mri, gca, transform)` (`-nobright`, `main` 2384-2565; relay 71): nothing
/// for an atlas of several inputs. Each voxel (x, then y, then z) whose prior point (through the
/// transform) has no label or only the unknown one is non-brain (1), one whose value is 0 (`FZERO`
/// of `MRIsampleVolume`) is marked 128; that mask dilated `nint(5 pow(voxel volume, 1/3))` times.
/// The volume's histogram (`MRIhistogram`, bin 0 emptied) smoothed (`HISTOsmooth` 2); the voxels
/// brighter than the bin at the end of its last peak (`HISTOfindLastPeak` 5, 0.1;
/// `HISTOfindEndOfPeak` 0.01: `removing voxels brighter than <t>`) marked, then the neighbours (3 x 3
/// x 3, the index tables at the edges) of marked voxels brighter than the bin at the peak's start
/// (`HISTOfindStartOfPeak` 0.1); the marked voxels' connected segments (`MRIsegment` 1..255,
/// `<n> bright voxels found - <s> segments`); each segment with a voxel in the non-brain mask
/// erased (its voxels set to 0; `<n> bright voxels erased`).
///
/// **FS-1347:** a voxel whose prior point falls outside the atlas's prior grid has no prior
/// (`getGCAP` gives `NULL`) and FreeSurfer reads through it: a crash (signal 11) whenever the
/// transform takes a voxel outside the atlas, as for most images. By default such a voxel is
/// non-brain as a voxel without labels is (rule A), with a notice; `reproduce` the crash (status
/// 139) at the first such voxel. **FS-1348:** an image whose histogram has no peak (only zeros)
/// makes FreeSurfer read a bin before the first (memory contents); here 0, with a notice.
fn remove_bright_stuff(
    g: &mut Globals,
    r: &mut Run,
    mri: &mut Mri,
    gca: &Gca,
    transform: &mut Transform,
) -> Result<(), Fatal> {
    if gca.ninputs > 1 {
        return Ok(());
    }
    let (w, h, d) = (mri.width, mri.height, mri.depth);
    let mut mri_tmp = mri_alloc(g, r.out, r.err, w, h, d, MRI_UCHAR)?;
    let mut nonbrain = mri_alloc(g, r.out, r.err, w, h, d, MRI_UCHAR)?;
    let tal = template_to_prior_matrix(gca);
    let fz = |v: f64| v.abs() < f64::from(f32::EPSILON);
    let mut outside = 0usize;
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let (code, pp) = gca_source_voxel_to_prior(
                    g,
                    r.out,
                    r.err,
                    r.env,
                    gca,
                    &tal,
                    transform,
                    [x, y, z],
                )?;
                let gcap = if code == NO_ERROR {
                    gca.prior(pp[0], pp[1], pp[2])
                } else {
                    None
                };
                let no_labels = match gcap {
                    Some(p) => {
                        p.nlabels == 0 || (p.nlabels == 1 && is_unknown(i32::from(p.labels[0])))
                    }
                    None => {
                        if g.notices.reproduce() {
                            g.notices.add(
                                &FS_1347,
                                format!("{NAME}: -nobright: voxel ({x}, {y}, {z}) has no prior point (outside the atlas): FreeSurfer reads through a null pointer and crashes"),
                            );
                            // standard output keeps only what stdio would have written (the buffer is lost)
                            return Err(Fatal::Exit(SEGFAULT));
                        }
                        outside += 1;
                        true
                    }
                };
                if no_labels {
                    mri_set_vox_val(g, r.err, &mut nonbrain, x, y, z, 0, 1.0, 0)?;
                } else {
                    let mut val = 0.0f64;
                    sample_volume(
                        g,
                        r.err,
                        mri,
                        f64::from(x),
                        f64::from(y),
                        f64::from(z),
                        &mut val,
                    );
                    if fz(val) {
                        mri_set_vox_val(g, r.err, &mut nonbrain, x, y, z, 0, 128.0, 0)?;
                    }
                }
            }
        }
    }
    if outside > 0 {
        g.notices.add(
            &FS_1347,
            format!("{NAME}: -nobright: {outside} voxels without a prior point (outside the atlas) taken as non-brain (FreeSurfer crashes at the first)"),
        );
    }
    // dilate it by 0.5 cm
    let libm = Libm::new(g.mode());
    let vol = sse::mul(sse::mul(mri.xsize, mri.ysize), mri.zsize);
    let five_mm = nint(
        g,
        sse::mul64(5.0, libm.pow(f64::from(vol), f64::from(1.0f32 / 3.0f32))),
    );
    note_glibc07(g, &libm, "pow");
    for _ in 0..five_mm {
        mri_dilate(g, r.out, r.err, Pair::Given(&nonbrain, &mut mri_tmp))?;
        mri_copy(g, r.out, r.err, &mri_tmp, Some(&mut nonbrain))?;
    }
    mri_clear(g, r.err, &mut mri_tmp)?;
    let mut hst = mri_histogram(g, r.err, mri, 0)?;
    if !hst.counts.is_empty() {
        hst.counts[0] = 0.0;
    }
    let hs = histo_smooth(g, &hst, None, 2.0)
        .into_new()
        .expect("a new histogram");
    let peak = histo_find_last_peak(&hs, 5, 0.1);
    let bin = |g: &mut Globals, b: i32| -> f32 {
        if b >= 0 && (b as usize) < hs.bins.len() {
            hs.bins[b as usize]
        } else {
            g.notices.add(
                &FS_1348,
                format!("{NAME}: -nobright: the histogram's bin {b} does not exist (FreeSurfer reads memory contents): 0"),
            );
            0.0
        }
    };
    let end = histo_find_end_of_peak(g, &hs, peak, 0.01);
    let thresh = bin(g, end);
    let _ = writeln!(
        r.out,
        "removing voxels brighter than {}",
        fmt_f(f64::from(thresh), 2, 1)
    );
    let mut num = 0i32;
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let mut val = 0.0f64;
                sample_volume(
                    g,
                    r.err,
                    mri,
                    f64::from(x),
                    f64::from(y),
                    f64::from(z),
                    &mut val,
                );
                if val > f64::from(thresh) {
                    num += 1;
                    mri_set_vox_val(g, r.err, &mut mri_tmp, x, y, z, 0, 128.0, 0)?;
                }
            }
        }
    }
    // relax the threshold somewhat: the neighbours of marked voxels above it
    let end = histo_find_start_of_peak(g, &hs, peak, 0.1);
    let thresh = bin(g, end);
    let tmp2 = mri_copy(g, r.out, r.err, &mri_tmp, None)?
        .into_new()
        .expect("a copy of the marks");
    let clamp = |v: i32, n: i32| v.clamp(0, n - 1);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                if mri_get_vox_val(g, r.err, &tmp2, x, y, z, 0, 0)? == 0.0 {
                    continue;
                }
                for xk in -1..=1 {
                    let xi = clamp(x + xk, w);
                    for yk in -1..=1 {
                        let yi = clamp(y + yk, h);
                        for zk in -1..=1 {
                            let zi = clamp(z + zk, d);
                            let mut val = 0.0f64;
                            sample_volume(
                                g,
                                r.err,
                                mri,
                                f64::from(xi),
                                f64::from(yi),
                                f64::from(zi),
                                &mut val,
                            );
                            if val > f64::from(thresh) {
                                num += 1;
                                mri_set_vox_val(g, r.err, &mut mri_tmp, xi, yi, zi, 0, 128.0, 0)?;
                            }
                        }
                    }
                }
            }
        }
    }
    let seg = mri_segment(g, r.out, r.err, &mri_tmp, 1.0, 255.0)?;
    let _ = writeln!(
        r.out,
        "{num} bright voxels found - {} segments",
        seg.nsegments
    );
    let mut num = 0i32;
    for (i, mseg) in seg
        .segments
        .iter()
        .take(seg.nsegments.max(0) as usize)
        .enumerate()
    {
        let mut erase = false;
        for v in &mseg.voxels {
            let nb = mri_get_vox_val(
                g,
                r.err,
                &nonbrain,
                i32::from(v.x),
                i32::from(v.y),
                i32::from(v.z),
                0,
                0,
            )?;
            if nb > 0.0 {
                erase = true;
                break;
            }
        }
        if erase {
            if verbose_on(g) {
                let _ = writeln!(
                    r.out,
                    "erasing segment {i} ({} voxels) with centroid at ({}, {}, {})",
                    mseg.voxels.len(),
                    fmt_f(f64::from(mseg.cx), 2, 0),
                    fmt_f(f64::from(mseg.cy), 2, 0),
                    fmt_f(f64::from(mseg.cz), 2, 0)
                );
            }
            for v in &mseg.voxels {
                mri_set_vox_val(
                    g,
                    r.err,
                    mri,
                    i32::from(v.x),
                    i32::from(v.y),
                    i32::from(v.z),
                    0,
                    0.0,
                    0,
                )?;
                num += 1;
            }
        }
    }
    let _ = writeln!(r.out, "{num} bright voxels erased");
    Ok(())
}

/// `GCAreadLabelIntensities(fname, label_scales, label_offsets)` (`-ri`, `utils/gca.cpp`
/// 22151-22180; relay 71): every label's scale 1 and offset 0; `reading intensity scales from
/// <file>`; a file that cannot be opened ends the program (`mri_ca_register: could not open
/// intensity tracking file <file>`, `ERROR_NOFILE`); each line (`fgetl` of 1,023 bytes) read by
/// `sscanf("%d %*s %f %f %*f\n")` as a label, a word, its scale and offset (a peak after them
/// ignored), set and printed (`label <name> (<label>): %2.2f + %2.1f`).
///
/// **FS-1483** (the spec writer's): a line whose label, scale or offset cannot be read keeps the
/// previous line's values for the fields not read (on the first line values never set), and a
/// label outside 0 to 5,307 is written outside the tables. By default `mri_ca_register: could not
/// read a label, scale and offset from line <n> of <file>` (`<n>` counting the lines read) or
/// `mri_ca_register: label <label> out of range in <file>`, status 1; `reproduce` keeps the
/// previous line's values where every missing field had one, else the same clear error.
pub fn read_label_intensities(
    g: &mut Globals,
    r: &mut Run,
    fname: &str,
) -> Result<(Vec<f32>, Vec<f32>), Fatal> {
    use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
    let name = g.progname.clone();
    let n = MAX_CMA_LABELS as usize;
    let (mut scales, mut offsets) = (vec![1.0f32; n], vec![0.0f32; n]);
    let _ = writeln!(r.out, "reading intensity scales from {fname}");
    let bytes = match std::fs::read(resolve(r.dir, fname)) {
        Ok(b) => b,
        Err(e) if log::errno_of(&e) == Some(21) => {
            // a folder opens; reading it fails with EISDIR
            g.errno = 21;
            Vec::new()
        }
        Err(e) => {
            g.errno = log::errno_of(&e).unwrap_or(2);
            return Err(error_exit(
                g,
                r,
                ERROR_NOFILE,
                &format!("{name}: could not open intensity tracking file {fname}"),
            ));
        }
    };
    let mut cur = std::io::Cursor::new(&bytes[..]);
    let (mut l, mut scale, mut offset): (Option<i32>, Option<f32>, Option<f32>) =
        (None, None, None);
    let mut k = 0usize;
    while let Some(line) = larmorx_freesurfer_core::utils::fgetl(&mut cur, 1023) {
        k += 1;
        let mut b = Bytes::new(&line);
        let mut sc = Scanf::new(&mut b);
        let mut errno = g.errno;
        // "%d %*s %f %f %*f\n": a conversion after a stop reads nothing (None)
        let a = sc.d(&mut errno, true);
        sc.text(&mut errno, b" ");
        let _ = sc.s(&mut errno, usize::MAX, false);
        sc.text(&mut errno, b" ");
        let c = sc.f(&mut errno, true);
        sc.text(&mut errno, b" ");
        let e = sc.f(&mut errno, true);
        sc.text(&mut errno, b" ");
        let _ = sc.f(&mut errno, false);
        sc.text(&mut errno, b"\n");
        sc.finish(&mut errno);
        g.errno = errno;
        let missing = a.is_none() || c.is_none() || e.is_none();
        let had = (a.is_some() || l.is_some())
            && (c.is_some() || scale.is_some())
            && (e.is_some() || offset.is_some());
        l = a.or(l);
        scale = c.or(scale);
        offset = e.or(offset);
        if missing {
            g.notices.add(
                &FS_1483,
                format!("{name}: line {k} of {fname} does not hold a label, a scale and an offset: FreeSurfer keeps the values before it (or values never set)"),
            );
            if !g.notices.reproduce() || !had {
                let _ = r.out.flush();
                let _ = writeln!(
                    r.err,
                    "{name}: could not read a label, scale and offset from line {k} of {fname}"
                );
                return Err(Fatal::Exit(1));
            }
        }
        let (lv, sv, ov) = (l.unwrap_or(0), scale.unwrap_or(0.0), offset.unwrap_or(0.0));
        if !(0..MAX_CMA_LABELS).contains(&lv) {
            g.notices.add(
                &FS_1483,
                format!("{name}: label {lv} in {fname} is outside 0 to {MAX_CMA_LABEL}: FreeSurfer writes outside its tables"),
            );
            let _ = r.out.flush();
            let _ = writeln!(r.err, "{name}: label {lv} out of range in {fname}");
            return Err(Fatal::Exit(1));
        }
        scales[lv as usize] = sv;
        offsets[lv as usize] = ov;
        let _ = writeln!(
            r.out,
            "label {} ({lv}): {} + {}",
            cma_label_to_name(lv),
            fmt_f(f64::from(sv), 2, 2),
            fmt_f(f64::from(ov), 2, 1)
        );
    }
    Ok((scales, offsets))
}

/// `-twm <file>` (`main` 546-619; relay 74): the temporal lobe white matter control points
/// (`MRIreadControlPoints`: a control point file or a label) marked in a byte volume of the
/// input's geometry (`parms.mri_twm`, the label term's), each point's voxel (tkregister RAS:
/// `MRIsurfaceRASToVoxel`; scanner RAS: `MRIworldToVoxel`; any other `useRealRAS` ends the
/// program, `MRI3dUseFileControlPoints has bad useRealRAS flag <n>`) rounded; inside the volume
/// it is set to 1 and the input's first frame there to the mean of the atlas's white matter class
/// (the point's hemisphere by its prior's left and right priors, `GCAisLeftHemisphere`; the class
/// at its node, `GCAfindSourceGC`; 100 when the node has none), through the `-T` transform as read
/// (not yet inverted). Points outside: `!!!!! <n> control points rejected for being out of bounds
/// !!!!!!` as an error (FS-1359); then `<k> temporal lobe white matter control points read from
/// file <file>` (`k` the voxels set, each once). FS-1360: no `-T`; FS-1361: a point outside the
/// atlas's prior grid; FS-1362: a file that does not read.
fn twm_control_points(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    mri_inputs: &mut Mri,
    transform: Option<&mut Transform>,
    fname: &str,
) -> Result<Mri, Fatal> {
    let mut twm = mri_alloc(
        g,
        r.out,
        r.err,
        mri_inputs.vg.width,
        mri_inputs.vg.height,
        mri_inputs.vg.depth,
        MRI_UCHAR,
    )?;
    mri_copy_header(g, r.out, r.err, mri_inputs, Some(&mut twm))?;
    let mut info = ControlInfo::default();
    let points = mri_read_control_points(g, r.env, r.out, r.err, r.dir, fname, &mut info)?;
    let (points, nctrl) = match points {
        Some(p) => {
            let n = info.count.max(0);
            (p, n)
        }
        None => {
            // FS-1362: the point count main never set (memory contents; FreeSurfer's runs: none)
            g.notices.add(
                &FS_1362,
                format!("-twm {fname}: the control points do not read; FreeSurfer's point count is memory it never wrote (its runs: no point); larmorx reads none"),
            );
            (Vec::new(), 0)
        }
    };
    // FS-1360: without -T FreeSurfer has no transform yet here (it crashes at the first point
    // inside the volume); by default the identity the program uses later without -T
    let no_transform = transform.is_none();
    let mut identity = if no_transform {
        transform_alloc(g, r.out, r.err, LINEAR_VOX_TO_VOX, None)?
    } else {
        None
    };
    let mut transform = match transform {
        Some(t) => Some(t),
        None => identity.as_mut(),
    };
    let tal = template_to_prior_matrix(gca);
    let (w, h, d) = (twm.vg.width, twm.vg.height, twm.vg.depth);
    let (mut count, mut bad) = (0i32, 0i32);
    for i in 0..nctrl as usize {
        let Some(p) = points.get(i).copied() else {
            break;
        };
        let v = match info.use_real_ras {
            0 => surface_ras_to_voxel(g, r.out, r.err, &mut twm.vg, p.x, p.y, p.z)?.1,
            1 => {
                let (a, b, c) = world_to_voxel(g, r.out, r.err, &mut twm.vg, p.x, p.y, p.z)?;
                [a, b, c]
            }
            u => {
                return Err(error_exit(
                    g,
                    r,
                    ERROR_BADPARM,
                    &format!("MRI3dUseFileControlPoints has bad useRealRAS flag {u}\n"),
                ));
            }
        };
        let (x, y, z) = (nint(g, v[0]), nint(g, v[1]), nint(g, v[2]));
        if !(x >= 0 && x < w && y >= 0 && y < h && z >= 0 && z < d) {
            bad += 1;
            continue;
        }
        if mri_get_vox_val(g, r.err, &twm, x, y, z, 0, 0)? == 0.0 {
            count += 1;
        }
        mri_set_vox_val(g, r.err, &mut twm, x, y, z, 0, 1.0, 0)?;
        if no_transform {
            g.notices.add(
                &FS_1360,
                "-twm without -T: FreeSurfer looks the control points up through a transform it has not made yet and crashes; larmorx uses the identity, as the program does later without -T".to_string(),
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
        }
        let Some(t) = transform.as_deref_mut() else {
            return Err(Fatal::Exit(1));
        };
        // GCAisLeftHemisphere: getGCAP's prior point
        let (pc, pp) = gca_source_voxel_to_prior(g, r.out, r.err, r.env, gca, &tal, t, [x, y, z])?;
        if pc != NO_ERROR {
            g.notices.add(
                &FS_1361,
                format!("-twm: the control point at voxel ({x}, {y}, {z}) falls outside the atlas's prior grid: FreeSurfer reads its hemisphere through a null prior and crashes; larmorx reads the nearest prior point"),
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
        }
        let (mut lh_prior, mut rh_prior) = (0.0f32, 0.0f32);
        if let Some(gcap) = gca.prior(pp[0], pp[1], pp[2]) {
            let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
            for n in 0..nl {
                if is_lh_class(i32::from(gcap.labels[n])) {
                    lh_prior = sse::add(lh_prior, gcap.priors[n]);
                } else if is_rh_class(i32::from(gcap.labels[n])) {
                    rh_prior = sse::add(rh_prior, gcap.priors[n]);
                }
            }
        }
        let label = if lh_prior > rh_prior {
            Left_Cerebral_White_Matter
        } else {
            Right_Cerebral_White_Matter
        };
        // GCAfindSourceGC: GCAsourceVoxelToNode (its code always NO_ERROR), the class at the node
        let (_, np) = gca_source_voxel_to_prior(g, r.out, r.err, r.env, gca, &tal, t, [x, y, z])?;
        let nn = gca_prior_to_node(g, gca, np);
        let val = match gca_find_gc(gca, nn[0], nn[1], nn[2], label) {
            Some(gc) => gc.means[0],
            None => 100.0,
        };
        mri_set_vox_val(g, r.err, mri_inputs, x, y, z, 0, val, 0)?;
    }
    if bad > 0 {
        // FS-1359: FreeSurfer's message gives no number for its `%d` (a register's contents,
        // different in each run); larmorx the points rejected
        g.notices.add(
            &FS_1359,
            format!("-twm: {bad} control points out of bounds: FreeSurfer's message prints a number it was never given (different in each run); larmorx prints how many"),
        );
        log::error_printf(
            g,
            r.err,
            ERROR_BADFILE,
            &format!("!!!!! {bad} control points rejected for being out of bounds !!!!!!\n"),
        );
    }
    let _ = writeln!(
        r.out,
        "{count} temporal lobe white matter control points read from file {fname}"
    );
    Ok(twm)
}

/// `-X <morph>` / `-L <morph> <registration>` (`main` 732-772; relay 71): the morph read
/// (`GCAMread`; `could not read transform from <file>`, `ERROR_NOFILE`); with `-L` and a
/// registration other than `identity.nofile` (`could not read longitudinal registration file
/// <file>`, `ERROR_NOFILE`) its inverse applied to the morph's positions
/// (`GCAMapplyInverseTransform`; a morph as the registration since relay 72: [`apply_inverse_morph`]);
/// then `<base>.invalid.mgz` and `<base>.status.mgz` written (`writing <file>`: the nodes' validity
/// and status, `GCAMwriteMRI`).
#[allow(clippy::too_many_arguments)]
fn previous_morph(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    mri_inputs: &Mri,
    gca: &Gca,
    base_name: &str,
    xform_name: &str,
) -> Result<Gcam, Fatal> {
    let Some(mut gcam) = gcam_read(g, r.out, r.err, r.env, r.dir, xform_name)? else {
        return Err(error_exit(
            g,
            r,
            ERROR_NOFILE,
            &format!("{NAME}: could not read transform from {xform_name}"),
        ));
    };
    if let Some(long) = &o.long_reg_fname
        && long != "identity.nofile"
    {
        let Some(mut tl) = transform_read(g, r.out, r.err, r.env, r.dir, long)? else {
            return Err(error_exit(
                g,
                r,
                ERROR_NOFILE,
                &format!("{NAME}: could not read longitudinal registration file {long}"),
            ));
        };
        transform_invert(g, r.out, r.err, r.env, r.dir, &mut tl, Some(mri_inputs))?;
        if tl.ttype == MORPH_3D_TYPE {
            apply_inverse_morph(g, r, &mut gcam, &mut tl, gca)?;
        } else {
            // GCAMapplyInverseTransform of a linear registration: each node's position through the
            // inverse (`TransformSampleInverseFloat` at the position as `float`s; never out of bounds)
            for x in 0..gcam.width.max(0) {
                for y in 0..gcam.height.max(0) {
                    for z in 0..gcam.depth.max(0) {
                        let n = gcam.node(x, y, z);
                        let (px, py, pz) = (n.x as f32, n.y as f32, n.z as f32);
                        let (_, p) = transform_sample_inverse_float(
                            g, r.out, r.err, r.env, &mut tl, px, py, pz,
                        )?;
                        let n = gcam.node_mut(x, y, z);
                        n.x = f64::from(p[0]);
                        n.y = f64::from(p[1]);
                        n.z = f64::from(p[2]);
                    }
                }
            }
        }
    }
    for (suffix, which) in [("invalid", GCAM_INVALID), ("status", GCAM_STATUS)] {
        let fname = format!("{base_name}.{suffix}.mgz");
        let mut m = gcam_write_mri(g, r.out, r.err, &gcam, which)?;
        let _ = writeln!(r.out, "writing {fname}");
        mri_write(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut m,
            &fname,
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
    }
    Ok(gcam)
}

/// `GCAMapplyInverseTransform(gcam, transform)` of a morph registration (`utils/gcamorph.cpp`
/// 9802-9846; relay 72): each node's position through the registration's inverse
/// (`TransformSampleInverseFloat`: the morph's inverse sampled at the position as `float`s); a node
/// whose position falls outside the inverse is marked `GCAM_POSITION_INVALID` with its current and
/// original positions 0. Then the original properties, the metric properties, the nodes of a
/// non-positive area (or original area) marked `GCAM_AREA_INVALID` (`GCAMmarkNegativeNodesInvalid`),
/// the metric properties again, and the folds removed (`GCAMremoveNegativeNodes` with every
/// parameter 0 and an empty byte volume of the morph's image size).
fn apply_inverse_morph(
    g: &mut Globals,
    r: &mut Run,
    gcam: &mut Gcam,
    tl: &mut Transform,
    gca: &Gca,
) -> Result<(), Fatal> {
    for x in 0..gcam.width.max(0) {
        for y in 0..gcam.height.max(0) {
            for z in 0..gcam.depth.max(0) {
                let n = gcam.node(x, y, z);
                let (px, py, pz) = (n.x as f32, n.y as f32, n.z as f32);
                let (oob, p) =
                    transform_sample_inverse_float(g, r.out, r.err, r.env, tl, px, py, pz)?;
                let n = gcam.node_mut(x, y, z);
                if oob != 0 {
                    n.invalid = GCAM_POSITION_INVALID;
                    (n.x, n.y, n.z) = (0.0, 0.0, 0.0);
                    (n.origx, n.origy, n.origz) = (0.0, 0.0, 0.0);
                    continue;
                }
                n.x = f64::from(p[0]);
                n.y = f64::from(p[1]);
                n.z = f64::from(p[2]);
            }
        }
    }
    gcam_compute_original_properties(g, r.out, r.err, r.env, gcam)?;
    gcam_compute_metric_properties(g, r.out, r.err, r.env, gcam)?;
    // GCAMmarkNegativeNodesInvalid
    for z in 0..gcam.depth.max(0) {
        for y in 0..gcam.height.max(0) {
            for x in 0..gcam.width.max(0) {
                let n = gcam.node_mut(x, y, z);
                if (n.area <= 0.0 || n.area1 <= 0.0 || n.area2 <= 0.0 || n.orig_area <= 0.0)
                    && n.invalid == 0
                {
                    n.invalid = GCAM_AREA_INVALID;
                }
            }
        }
    }
    gcam_compute_metric_properties(g, r.out, r.err, r.env, gcam)?;
    let mri_tmp = mri_alloc(
        g,
        r.out,
        r.err,
        gcam.image.width,
        gcam.image.height,
        gcam.image.depth,
        MRI_UCHAR,
    )?;
    let mut parms = GcamParms::default();
    gcam_remove_negative_nodes(g, r.out, r.err, r.env, gcam, gca, &mri_tmp, &mut parms)?;
    Ok(())
}

/// FS-1423: a previous morph (`-X`, `-L`) read from a file whose name's type is not a morph's
/// (`TransformFileNameType`: a warp field named `.mgh` is `REGISTER_DAT`; `GCAMread` reads it by
/// its contents). FreeSurfer's renormalizations then take the morph for that type: `-renorm_map`
/// and `-align` invert it as a linear transform (a crash), `-cross-sequence-new` refuses it at its
/// first voxel. Whether `reproduce` keeps FreeSurfer's type (true: the caller reproduces its end);
/// by default the morph is used as the morph it is.
fn morph_named_otherwise(g: &mut Globals, xf: &str, ty: i32, what: &str) -> bool {
    if ty == MORPH_3D_TYPE {
        return false;
    }
    if g.notices.reproduce() {
        g.notices.add(
            &FS_1423,
            format!("{NAME}: {what} with the previous morph {xf}: FreeSurfer takes it for a transform of type {ty} by its name (a crash or a refusal)"),
        );
        true
    } else {
        g.notices.add(
            &FS_1423,
            format!("{NAME}: {what} with the previous morph {xf}: used as the morph it is (FreeSurfer takes it for a transform of type {ty} by its name: a crash or a refusal)"),
        );
        false
    }
}

/// A copy of `src` with `nframes` frames (its own first, the rest 0): `MRIallocSequence` of its
/// extent and type, `MRIcopyHeader`, `MRIcopyFrame` of each of its frames.
fn with_frames(g: &mut Globals, r: &mut Run, src: &Mri, nframes: usize) -> Result<Mri, Fatal> {
    let v = &src.vg;
    let mut m = mri_alloc_sequence(
        g,
        r.out,
        r.err,
        v.width,
        v.height,
        v.depth,
        src.mtype,
        nframes as i32,
    )?;
    mri_copy_header(g, r.out, r.err, src, Some(&mut m))?;
    for f in 0..src.nframes {
        mri_copy_frame(g, r.out, r.err, Pair::Given(src, &mut m), f, f)?;
    }
    Ok(m)
}

/// An atlas whose inputs include image gradients (its flags `GCA_XGRAD`, `GCA_YGRAD`, `GCA_ZGRAD`;
/// `main` 650-700, after `-novar`): the input smoothed (`MRIgaussian1d(1, 30)`,
/// `MRIconvolveGaussian`), made `float` when it is not (`MRISeqchangeType`, no scaling), then for
/// each flag in the order x, y, z and each input `i` the Sobel derivative of the smoothed input
/// (`MRIxSobel(smooth, NULL, i)`, `MRIySobel`, `MRIzSobel`) copied into frame `ninputs * (1 + the
/// flags before) + i` of the input (`MRIcopyFrame`). FS-1419: FreeSurfer's input has only its own
/// frames, so every copy fails (`MRIcopyFrame: dst frame #<n> out of range (nframes=<n>)`) and
/// the registration reads past the input's frames (memory contents): `reproduce` prints the
/// messages and reads zeros there (the input given the frames after the copies); by default the
/// input gets the frames first, as `mri_ca_train` builds them, and the gradients are stored.
/// FS-1421: the filters read the smoothed input's first frame and write frame `i` of a one-frame
/// result (FS-555): by default each input's own gradient (its frame alone, filtered into frame 0).
///
/// `mri_ca_label` (`framed`) does the same with an input that has the frames already: only FS-1421.
pub(crate) fn gradient_inputs(
    g: &mut Globals,
    r: &mut Run,
    mut mri_inputs: Mri,
    gca: &Gca,
    ninputs: usize,
    framed: bool,
) -> Result<Mri, Fatal> {
    use larmorx_freesurfer_filter::sobel::{mri_x_sobel, mri_y_sobel, mri_z_sobel};
    let kernel = mri_gaussian1d(g, r.out, r.err, 1.0, 30)?;
    let smooth = blur_input(
        g,
        r.out,
        r.err,
        &mri_inputs,
        &kernel,
        "the gradient inputs' smoothing",
    )?;
    if mri_inputs.mtype != MRI_FLOAT {
        match larmorx_freesurfer_volume::resize::mri_seq_change_type(
            g,
            r.out,
            r.err,
            r.env,
            &mut mri_inputs,
            MRI_FLOAT,
            0.0,
            0.0,
            1,
        )? {
            Some(m) => mri_inputs = m,
            None => return Err(not_ported(g, r, "an input that cannot be made float")),
        }
    }
    let axes: Vec<usize> = [GCA_XGRAD, GCA_YGRAD, GCA_ZGRAD]
        .iter()
        .enumerate()
        .filter(|(_, f)| gca.flags & **f != 0)
        .map(|(a, _)| a)
        .collect();
    let nframes = ninputs * (1 + axes.len());
    let fix = !g.notices.reproduce();
    let name = g.progname.clone();
    if fix && !framed {
        g.notices.add(
            &FS_1419,
            format!("{NAME}: an atlas with {} gradient inputs: FreeSurfer's input has no frames for them (the copies fail) and its registration reads past the input's frames; larmorx gives the input the frames and stores the gradients", nframes - ninputs),
        );
        mri_inputs = with_frames(g, r, &mri_inputs, nframes)?;
    }
    let mut start = ninputs;
    for a in axes {
        for i in 0..ninputs {
            let own;
            let (src, frame) = if fix && i > 0 {
                g.notices.add(
                    &FS_1421,
                    format!("{name}: input {i}'s gradient: FreeSurfer filters the first input and writes past a one-frame result; larmorx filters input {i}"),
                );
                own = mri_copy_frame(g, r.out, r.err, Pair::New(&smooth), i as i32, 0)?
                    .into_new()
                    .expect("a new volume");
                (&own, 0)
            } else {
                (&smooth, i as i32)
            };
            let grad = match a {
                0 => mri_x_sobel(g, r.out, r.err, src, None, frame)?,
                1 => mri_y_sobel(g, r.out, r.err, src, None, frame)?,
                _ => mri_z_sobel(g, r.out, r.err, src, None, frame)?,
            };
            let Ret::New(grad) = grad else {
                // FreeSurfer copies from a null volume (a crash)
                return Err(Fatal::Exit(SEGFAULT));
            };
            mri_copy_frame(
                g,
                r.out,
                r.err,
                Pair::Given(&grad, &mut mri_inputs),
                0,
                (start + i) as i32,
            )?;
        }
        start += ninputs;
    }
    if !fix && !framed {
        g.notices.add(
            &FS_1419,
            format!("{NAME}: an atlas with {} gradient inputs: FreeSurfer's registration reads past the input's frames (memory contents); larmorx reads zeros there", nframes - ninputs),
        );
        mri_inputs = with_frames(g, r, &mri_inputs, nframes)?;
    }
    Ok(mri_inputs)
}

/// The end of a path that needs code not ported yet: the program's name, what, "is not ported
/// yet" (`ERROR_BADPARM`, as fs.gca's paths not ported yet end).
fn not_ported(g: &mut Globals, r: &mut Run, what: &str) -> Fatal {
    let _ = r.out.flush();
    match log::error_exit(
        g,
        r.err,
        ERROR_BADPARM,
        &format!("{NAME}: {what} is not ported yet (larmorx)"),
    ) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// `ErrorExit(code, message)` as a [`Fatal`].
fn error_exit(g: &mut Globals, r: &mut Run, code: i32, message: &str) -> Fatal {
    let _ = r.out.flush();
    match log::error_exit(g, r.err, code, message) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// How FreeSurfer uses one value of an option.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    /// Kept as a string (and printed with `%s`).
    Str,
    /// Converted (`atof`, `atoi`, `sscanf`) or opened at once.
    Num,
}

/// FS-271 (FS-1408 until 2026-12-14, retired as the same case): an option whose values run past
/// the arguments. FreeSurfer reads `argv[argc]` (a null pointer) and beyond it the environment's
/// strings: a value converted or opened there crashes it;
/// a value kept as a string is printed as `(null)`, and the arguments having run out the program
/// ends with its help, status 1. By default a clear error, status 1, worded as the clean room's
/// (`mri_ca_register: option <argument> needs more arguments`). `Ok(())`: go on with
/// [`value`]'s `(null)` for the missing values (`reproduce`, strings only).
fn missing(
    g: &mut Globals,
    r: &mut Run,
    arg: &str,
    uses: &[Use],
    have: usize,
) -> Result<(), Fatal> {
    g.notices.add(
        &FS_271,
        format!(
            "{NAME}: option '{arg}' without its value(s): FreeSurfer reads past its arguments (a null pointer, then the environment's strings)"
        ),
    );
    if g.notices.reproduce() {
        if uses[have] == Use::Num {
            let _ = r.out.flush();
            return Err(Fatal::Exit(SEGFAULT));
        }
        return Ok(());
    }
    let _ = r.out.flush();
    let _ = writeln!(r.err, "{NAME}: option {arg} needs more arguments");
    Err(Fatal::Exit(1))
}

/// `argv[1 + i]` of an option (`i` from 1), `(null)` past the arguments (FS-271's `reproduce`).
fn value(rest: &[String], i: usize) -> String {
    rest.get(i).cloned().unwrap_or_else(|| "(null)".to_owned())
}

/// The thread count FreeSurfer's OpenMP would report (`omp_get_max_threads()`): `-threads`
/// (`omp_set_num_threads`: below 1 taken as 1), else the run's.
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

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own. The option is compared without case as written (`stricmp`), then by its first letter.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    parms: &mut GcamParms,
    rest: &[String],
) -> Result<usize, Fatal> {
    let arg = rest[0].clone();
    let option = arg[1..].to_owned();
    let ieq = |g: &mut Globals, n: &str| stricmp(g, &option, n) == 0;
    let have = rest.len() - 1;
    let val = |i: usize| value(rest, i);
    macro_rules! need {
        ($($u:expr),+) => {{
            let uses = [$($u),+];
            if have < uses.len() {
                missing(g, r, &arg, &uses, have)?;
            }
        }};
    }
    use Use::{Num as N, Str as S};
    let f = |i: usize| atof(value(rest, i).as_bytes());
    let i = |i: usize| atoi(value(rest, i).as_bytes());
    if ieq(g, "DIST") || ieq(g, "DISTANCE") {
        need!(N);
        parms.l_distance = f(1);
        let _ = writeln!(r.out, "l_dist = {}", cf("%2.2f", parms.l_distance));
        return Ok(1);
    }
    if ieq(g, "GSMOOTH") {
        need!(N);
        o.gsmooth_sigma = f(1) as f32;
        let _ = writeln!(
            r.out,
            "smoothing atlas with a Gaussian with sigma = {} mm",
            cf("%2.2f", f64::from(o.gsmooth_sigma))
        );
        return Ok(1);
    }
    if ieq(g, "REGULARIZE") {
        need!(N);
        o.regularize = f(1) as f32;
        let _ = writeln!(
            r.out,
            "regularizing variance to be sigma+{}C(noise)",
            cf("%2.1f", f64::from(o.regularize))
        );
        return Ok(1);
    }
    if ieq(g, "TWM") {
        need!(S);
        o.twm_fname = Some(val(1));
        let _ = writeln!(
            r.out,
            "specifying temporal white matter using control points in {}",
            val(1)
        );
        return Ok(1);
    }
    if ieq(g, "MAX_GRAD") {
        need!(N);
        parms.max_grad = f(1) as f32;
        let _ = writeln!(
            r.out,
            "limiting max grad to be {} (scaling gradients that exceed this norm)",
            cf("%2.2f", f64::from(parms.max_grad))
        );
        return Ok(1);
    }
    if ieq(g, "LH") {
        o.remove_rh = true;
        let _ = writeln!(r.out, "removing right hemisphere labels");
        return Ok(0);
    }
    if ieq(g, "FROM_ATLAS") {
        parms.diag_morph_from_atlas = 1;
        parms.diag_volume = larmorx_freesurfer_gca::gcam::GCAM_MEANS;
        let _ = writeln!(r.out, "morphing diagnostics from atlas");
        return Ok(0);
    }
    if ieq(g, "write_grad") {
        g.gcam_write_grad = 1;
        g.gdiag |= DIAG_WRITE;
        let _ = writeln!(r.out, "writing gradients each iteration");
        return Ok(0);
    }
    if ieq(g, "RH") {
        o.remove_lh = true;
        let _ = writeln!(r.out, "removing left hemisphere labels");
        return Ok(0);
    }
    if ieq(g, "NOCEREBELLUM") {
        o.remove_cerebellum = true;
        let _ = writeln!(r.out, "removing cerebellum from atlas");
        return Ok(0);
    }
    if ieq(g, "write_gca") {
        need!(S);
        o.write_gca_fname = Some(val(1));
        let _ = writeln!(r.out, "writing gca to file name {}", val(1));
        return Ok(1);
    }
    if ieq(g, "MIN_AVGS") {
        need!(N);
        parms.min_avgs = i(1);
        let _ = writeln!(r.out, "setting min # of averages to {}", parms.min_avgs);
        return Ok(1);
    }
    if ieq(g, "REGULARIZE_MEAN") {
        need!(N);
        o.regularize_mean = f(1) as f32;
        let _ = writeln!(
            r.out,
            "regularizing means to be {} u(global) + {} u(r)",
            cf("%2.2f", f64::from(o.regularize_mean)),
            cf("%2.2f", f64::from(sse::sub(1.0, o.regularize_mean)))
        );
        return Ok(1);
    }
    if ieq(g, "scale_smoothness") {
        need!(N);
        parms.scale_smoothness = i(1);
        parms.npasses = 2;
        let _ = writeln!(
            r.out,
            "{}scaling smooothness coefficient (default=1), and setting npasses={}",
            if parms.scale_smoothness != 0 {
                ""
            } else {
                "not "
            },
            parms.npasses
        );
        return Ok(1);
    }
    if ieq(g, "NOBRIGHT") {
        o.remove_bright = true;
        let _ = writeln!(r.out, "removing bright non-brain structures...");
        return Ok(0);
    }
    if ieq(g, "bigventricles") {
        o.handle_expanded_ventricles = true;
        let _ = writeln!(r.out, "handling expanded ventricles...");
        return Ok(0);
    }
    if ieq(g, "nobigventricles") {
        o.handle_expanded_ventricles = false;
        let _ = writeln!(r.out, "not handling expanded ventricles...");
        return Ok(0);
    }
    if ieq(g, "uncompress") {
        parms.uncompress = 1;
        let _ = writeln!(r.out, "parms.uncompress=1...");
        return Ok(0);
    }
    if ieq(g, "secondpassrenorm") {
        o.do_secondpass_renorm = true;
        let _ = writeln!(r.out, "performing 2nd-pass renormalization...");
        return Ok(0);
    }
    if ieq(g, "RENORM_MAP") || ieq(g, "RENORMALIZE_MAP") {
        o.renormalize = true;
        let _ = writeln!(r.out, "renormalizing GCA to MAP estimate of means");
        return Ok(0);
    }
    if ieq(g, "read_lta") {
        o.read_lta = true;
        let _ = writeln!(r.out, "reading LTA from <base-name>.lta");
        return Ok(0);
    }
    if ieq(g, "SMOOTH") || ieq(g, "SMOOTHNESS") {
        need!(N);
        parms.l_smoothness = f(1);
        let _ = writeln!(r.out, "l_smoothness = {}", cf("%2.2f", parms.l_smoothness));
        return Ok(1);
    }
    if ieq(g, "SAMPLES") {
        need!(S);
        o.sample_fname = Some(val(1));
        let _ = writeln!(r.out, "writing control points to {}...", val(1));
        return Ok(1);
    }
    if ieq(g, "SMALL") || ieq(g, "NSMALL") {
        need!(N);
        parms.nsmall = i(1);
        let _ = writeln!(
            r.out,
            "allowing {} small steps before terminating integration",
            parms.nsmall
        );
        return Ok(1);
    }
    if ieq(g, "FIXED") {
        parms.integration_type = GCAM_INTEGRATE_FIXED;
        let _ = writeln!(r.out, "using fixed time-step integration");
        return Ok(0);
    }
    if ieq(g, "OPTIMAL") {
        parms.integration_type = GCAM_INTEGRATE_OPTIMAL;
        let _ = writeln!(r.out, "using optimal time-step integration");
        return Ok(0);
    }
    if ieq(g, "NONEG") {
        need!(N);
        parms.noneg = i(1);
        let _ = writeln!(
            r.out,
            "{} allowing temporary folds during numerical minimization",
            if parms.noneg > 0 { "not" } else { "" }
        );
        return Ok(1);
    }
    if ieq(g, "NEG") {
        need!(N);
        let v = i(1);
        parms.noneg = match v {
            0 => 1,
            1 => 0,
            v => v,
        };
        let _ = writeln!(
            r.out,
            "{} allowing temporary folds during numerical minimization ({})",
            if parms.noneg == 1 { "not" } else { "" },
            parms.noneg
        );
        return Ok(1);
    }
    if ieq(g, "ISIZE") || ieq(g, "IMAGE_SIZE") {
        need!(N);
        g.image_size = i(1);
        let _ = writeln!(r.out, "setting diagnostic image size to {}", g.image_size);
        return Ok(1);
    }
    if ieq(g, "WM") {
        o.register_wm_flag = true;
        let _ = writeln!(r.out, "registering white matter in initial pass...");
        return Ok(0);
    }
    if ieq(g, "TL") {
        need!(S);
        o.tl_fname = Some(val(1));
        let _ = writeln!(r.out, "reading temporal lobe atlas from {}...", val(1));
        return Ok(1);
    }
    if ieq(g, "RELABEL") {
        need!(N);
        parms.relabel = i(1);
        let _ = writeln!(
            r.out,
            "{}relabeling nodes with MAP estimates",
            if parms.relabel != 0 { "" } else { "not " }
        );
        return Ok(1);
    }
    if ieq(g, "RELABEL_AVGS") {
        need!(N);
        parms.relabel_avgs = i(1);
        let _ = writeln!(
            r.out,
            "relabeling nodes with MAP estimates at avgs={}",
            parms.relabel_avgs
        );
        return Ok(1);
    }
    if ieq(g, "RESET_AVGS") {
        need!(N);
        parms.reset_avgs = i(1);
        let _ = writeln!(
            r.out,
            "resetting metric properties at avgs={}",
            parms.reset_avgs
        );
        return Ok(1);
    }
    if ieq(g, "RESET") {
        o.reset = true;
        let _ = writeln!(r.out, "resetting metric properties...");
        return Ok(0);
    }
    if ieq(g, "VF") {
        need!(S);
        o.vf_fname = Some(val(1));
        let _ = writeln!(r.out, "writing vector field to {}...", val(1));
        return Ok(1);
    }
    if ieq(g, "INSERT") {
        if o.insertions.len() >= MAX_INSERTIONS {
            return Err(error_exit(
                g,
                r,
                ERROR_NOMEMORY,
                &format!(
                    "{NAME}: too many insertions ({}) specified\n",
                    o.insertions.len()
                ),
            ));
        }
        need!(N, N, N, N, N, N);
        let ins = [i(1), i(2), i(3), i(4), i(5), i(6)];
        let _ = writeln!(
            r.out,
            "inserting label {} ({}) at ({}, {}, {}) with intensity = {}, in {} voxel nbhd",
            ins[0],
            cma_label_to_name(ins[0]),
            ins[2],
            ins[3],
            ins[4],
            ins[1],
            ins[5]
        );
        o.insertions.push(ins);
        return Ok(6);
    }
    if ieq(g, "MASK") {
        need!(S);
        o.mask_fname = Some(val(1));
        let _ = writeln!(r.out, "using MR volume {} to mask input volume...", val(1));
        return Ok(1);
    }
    if ieq(g, "THREADS") {
        need!(N);
        // sscanf(argv[2], "%d", &n_omp_threads) into the global (0 before main sets it): unchanged
        // when it reads nothing; omp_set_num_threads
        o.threads = Some(scan_d(val(1).as_bytes()).unwrap_or(o.threads.unwrap_or(0)));
        return Ok(1);
    }
    if ieq(g, "RUSAGE") {
        need!(S);
        o.rusage_file = Some(val(1));
        return Ok(1);
    }
    if ieq(g, "T2MASK") {
        need!(S, N);
        o.t2_mask_fname = Some(val(1));
        o.t2_thresh = f(2);
        let _ = writeln!(
            r.out,
            "using T2 volume {} thresholded at {} to mask input volume...",
            val(1),
            cf("%f", o.t2_thresh)
        );
        return Ok(2);
    }
    if ieq(g, "AMASK") {
        need!(S, S, N);
        o.aparc_aseg_fname = Some(val(1));
        o.t2_mask_fname = Some(val(2));
        o.t2_thresh = f(3);
        let _ = writeln!(
            r.out,
            "using aparc+aseg vol {} and T2 volume {} thresholded at {} to mask input volume...",
            val(1),
            val(2),
            cf("%f", o.t2_thresh)
        );
        return Ok(3);
    }
    if ieq(g, "DIAG") {
        need!(N);
        match std::fs::File::create(resolve(r.dir, &val(1))) {
            Ok(fp) => o.diag_fp = Some(fp),
            Err(e) => {
                g.errno = log::errno_of(&e).unwrap_or(2);
                return Err(error_exit(
                    g,
                    r,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not open diag file {} for writing", val(1)),
                ));
            }
        }
        let _ = writeln!(r.out, "opening diag file {} for writing", val(1));
        return Ok(1);
    }
    if ieq(g, "TR") {
        need!(N);
        o.tr = f(1);
        let _ = writeln!(r.out, "using TR={} msec", cf("%2.1f", o.tr));
        return Ok(1);
    }
    if ieq(g, "EXAMPLE") {
        need!(S, S);
        o.example_t1 = Some(val(1));
        o.example_segmentation = Some(val(2));
        let _ = writeln!(
            r.out,
            "using {} and {} as example T1 and segmentations respectively.",
            val(1),
            val(2)
        );
        return Ok(2);
    }
    if ieq(g, "TE") {
        need!(N);
        o.te = f(1);
        let _ = writeln!(r.out, "using TE={} msec", cf("%2.1f", o.te));
        return Ok(1);
    }
    if ieq(g, "ALPHA") {
        need!(N);
        o.alpha = radians(f(1));
        let _ = writeln!(
            r.out,
            "using alpha={} degrees",
            cf("%2.0f", degrees(o.alpha))
        );
        return Ok(1);
    }
    if ieq(g, "FSAMPLES") || ieq(g, "ISAMPLES") {
        need!(S);
        o.transformed_sample_fname = Some(val(1));
        let _ = writeln!(r.out, "writing transformed control points to {}...", val(1));
        return Ok(1);
    }
    if ieq(g, "NSAMPLES") {
        need!(S);
        o.normalized_transformed_sample_fname = Some(val(1));
        let _ = writeln!(
            r.out,
            "writing  transformed normalization control points to {}...",
            val(1)
        );
        return Ok(1);
    }
    if ieq(g, "CONTRAST") {
        o.use_contrast = true;
        let _ = writeln!(r.out, "using contrast to find labels...");
        return Ok(0);
    }
    if ieq(g, "RENORM") || ieq(g, "RENORMALIZE") {
        need!(S);
        o.renormalization_fname = Some(val(1));
        let _ = writeln!(
            r.out,
            "renormalizing using predicted intensity values in {}...",
            val(1)
        );
        return Ok(1);
    }
    if ieq(g, "FLASH") {
        o.map_to_flash = true;
        let _ = writeln!(
            r.out,
            "using FLASH forward model to predict intensity values..."
        );
        return Ok(0);
    }
    if ieq(g, "FLASH_PARMS") {
        need!(S);
        o.tissue_parms_fname = Some(val(1));
        let _ = writeln!(
            r.out,
            "using FLASH forward model and tissue parms in {} to predict intensity values...",
            val(1)
        );
        return Ok(1);
    }
    if ieq(g, "TRANSONLY") {
        o.translation_only = true;
        let _ = writeln!(r.out, "only computing translation parameters...");
        return Ok(0);
    }
    if ieq(g, "WRITE_MEAN") {
        need!(S);
        o.gca_mean_fname = Some(val(1));
        let _ = writeln!(r.out, "writing gca means to {}...", val(1));
        return Ok(1);
    }
    if ieq(g, "PRIOR") {
        need!(N);
        o.min_prior = f(1) as f32;
        let _ = writeln!(
            r.out,
            "using prior threshold {}",
            cf("%2.2f", f64::from(o.min_prior))
        );
        return Ok(1);
    }
    if ieq(g, "NOVAR") {
        o.novar = true;
        let _ = writeln!(r.out, "not using variance estimates");
        return Ok(0);
    }
    if ieq(g, "USEVAR") {
        o.novar = false;
        let _ = writeln!(r.out, "using variance estimates");
        return Ok(0);
    }
    if ieq(g, "DT") {
        need!(N);
        parms.dt = f(1);
        let _ = writeln!(r.out, "dt = {}", cf("%2.2e", parms.dt));
        return Ok(1);
    }
    if ieq(g, "TOL") {
        need!(N);
        parms.tol = f(1);
        let _ = writeln!(r.out, "tol = {}", cf("%2.2e", parms.tol));
        return Ok(1);
    }
    if ieq(g, "CENTER") {
        o.center = true;
        let _ = writeln!(r.out, "using GCA centroid as origin of transform");
        return Ok(0);
    }
    if ieq(g, "NOSCALE") {
        o.noscale = true;
        let _ = writeln!(r.out, "disabling scaling...");
        return Ok(0);
    }
    if ieq(g, "LEVELS") {
        need!(N);
        parms.levels = i(1);
        let _ = writeln!(r.out, "levels = {}", parms.levels);
        return Ok(1);
    }
    if ieq(g, "LIKELIHOOD") {
        need!(N);
        parms.l_likelihood = f(1);
        let _ = writeln!(r.out, "l_likelihood = {}", cf("%2.2f", parms.l_likelihood));
        return Ok(1);
    }
    if ieq(g, "LOGLIKELIHOOD") || ieq(g, "LL") {
        need!(N);
        parms.l_log_likelihood = f(1);
        let _ = writeln!(
            r.out,
            "l_log_likelihood = {}",
            cf("%2.2f", parms.l_log_likelihood)
        );
        return Ok(1);
    }
    if ieq(g, "LABEL") {
        need!(N);
        parms.l_label = f(1);
        let _ = writeln!(r.out, "l_label = {}", cf("%2.2f", parms.l_label));
        return Ok(1);
    }
    if ieq(g, "MAP") {
        need!(N);
        parms.l_map = f(1);
        let _ = writeln!(r.out, "l_map = {}", cf("%2.2f", parms.l_map));
        return Ok(1);
    }
    if ieq(g, "LDIST") || ieq(g, "LABEL_DIST") {
        need!(N);
        parms.label_dist = f(1);
        let _ = writeln!(r.out, "label_dist = {}", cf("%2.2f", parms.label_dist));
        return Ok(1);
    }
    if ieq(g, "REDUCE") {
        need!(N);
        o.nreductions = i(1);
        let _ = writeln!(
            r.out,
            "reducing input images {} times before aligning...",
            o.nreductions
        );
        return Ok(1);
    }
    if ieq(g, "DEBUG_NODE") {
        need!(N, N, N);
        g.gx = i(1);
        g.gy = i(2);
        g.gz = i(3);
        let _ = writeln!(r.out, "debugging node ({}, {}, {})", g.gx, g.gy, g.gz);
        return Ok(3);
    }
    if ieq(g, "SNAPSHOTS") {
        need!(N, N, N);
        g.gsx = i(1);
        g.gsy = i(2);
        g.gsz = i(3);
        let _ = writeln!(
            r.out,
            "writing snapshots of planes through ({}, {}, {})",
            g.gsx, g.gsy, g.gsz
        );
        return Ok(3);
    }
    if ieq(g, "read_intensities") || ieq(g, "ri") {
        need!(S);
        let _ = writeln!(r.out, "reading intensity scaling from {}...", val(1));
        o.read_intensity_fname.push(val(1));
        if o.read_intensity_fname.len() > MAX_READS {
            // the 101st name is stored one past the table (nothing reads it: the program ends)
            return Err(error_exit(
                g,
                r,
                ERROR_UNSUPPORTED,
                &format!("{NAME}: too many intensity files specified (max {MAX_READS})"),
            ));
        }
        return Ok(1);
    }
    if ieq(g, "DEBUG_VOXEL") {
        need!(N, N, N);
        g.gvx = i(1);
        g.gvy = i(2);
        g.gvz = i(3);
        let _ = writeln!(r.out, "debugging voxel ({}, {}, {})", g.gvx, g.gvy, g.gvz);
        return Ok(3);
    }
    if ieq(g, "norm") {
        need!(S);
        o.norm_fname = Some(val(1));
        let _ = writeln!(r.out, "intensity normalizing and writing to {}...", val(1));
        return Ok(1);
    }
    if ieq(g, "avgs") {
        need!(N);
        o.avgs = i(1);
        let _ = r.out.flush();
        let _ = writeln!(
            r.err,
            "applying mean filter {} times to conditional densities...",
            o.avgs
        );
        return Ok(1);
    }
    if ieq(g, "cross-sequence") || ieq(g, "cross_sequence") {
        o.regularize = 0.5;
        o.avgs = 2;
        o.renormalize = true;
        let _ = writeln!(r.out, "registering sequences, equivalent to:");
        let _ = writeln!(
            r.out,
            "\t-renormalize\n\t-avgs {}\n\t-regularize {}",
            o.avgs,
            cf("%2.3f", f64::from(o.regularize))
        );
        return Ok(0);
    }
    if ieq(g, "align-cross-sequence") || ieq(g, "align") || ieq(g, "align-after") {
        o.regularize = 0.5;
        o.reinit = true;
        o.regularize_mean = 0.5;
        parms.ratio_thresh = 0.000001;
        o.renormalize_align = true;
        let _ = writeln!(
            r.out,
            "renormalizing sequences with structure alignment, equivalent to:"
        );
        let _ = writeln!(
            r.out,
            "\t-renormalize\n\t-regularize_mean {}\n\t-regularize {}",
            cf("%2.3f", f64::from(o.regularize_mean)),
            cf("%2.3f", f64::from(o.regularize))
        );
        if ieq(g, "align-after") {
            o.renormalize_align = false;
            o.renormalize_align_after = true;
        }
        return Ok(0);
    }
    if ieq(g, "no-re-init") || ieq(g, "no-reinit") || ieq(g, "no_re_init") {
        // do not reinitialize the morph with the multiple linear registration
        o.reinit = false;
        return Ok(0);
    }
    if ieq(g, "cross-sequence-new") || ieq(g, "cross_sequence_new") {
        o.regularize = 0.5;
        o.avgs = 2;
        o.renormalize_new = true;
        let _ = writeln!(r.out, "registering sequences, equivalent to:");
        let _ = writeln!(
            r.out,
            "\t-renormalize\n\t-avgs {}\n\t-regularize {}",
            o.avgs,
            cf("%2.3f", f64::from(o.regularize))
        );
        return Ok(0);
    }
    if ieq(g, "area") {
        need!(N);
        parms.l_area = f(1);
        let _ = writeln!(r.out, "using l_area={}", cf("%2.3f", parms.l_area));
        return Ok(1);
    }
    if ieq(g, "rthresh") {
        need!(N);
        parms.ratio_thresh = f(1);
        let _ = writeln!(
            r.out,
            "using compression ratio threshold = {}...",
            cf("%2.3f", parms.ratio_thresh)
        );
        return Ok(1);
    }
    if ieq(g, "invert-and-save") {
        need!(N, S);
        return Err(invert_and_save(g, r, &val(1), &val(2)));
    }
    if ieq(g, "histo-norm") {
        let _ = writeln!(
            r.out,
            "using prior subject histograms for initial GCA renormalization"
        );
        o.renorm_with_histos = true;
        return Ok(0);
    }
    let first = option.bytes().next().unwrap_or(0).to_ascii_uppercase();
    match first {
        b'L' => {
            // longitudinal analysis
            need!(S, S);
            o.xform_name = Some(val(1));
            o.long_reg_fname = Some(val(2));
            let _ = writeln!(
                r.out,
                "reading previously computed atlas xform {} and applying inverse registration {}",
                val(1),
                val(2)
            );
            Ok(2)
        }
        b'J' => {
            need!(N);
            parms.l_jacobian = f(1);
            let _ = writeln!(r.out, "using l_jacobian={}", cf("%2.3f", parms.l_jacobian));
            Ok(1)
        }
        b'A' => {
            need!(N);
            parms.navgs = i(1);
            let _ = writeln!(r.out, "smoothing gradient with {} averages...", parms.navgs);
            Ok(1)
        }
        b'Z' => {
            need!(N);
            o.nozero = i(1) == 0;
            let _ = writeln!(
                r.out,
                "{}disabling zero nodes",
                if o.nozero { "" } else { "NOT " }
            );
            Ok(1)
        }
        b'F' => {
            need!(S);
            o.ctl_point_fname = Some(val(1));
            let _ = writeln!(
                r.out,
                "reading manually defined control points from {}",
                val(1)
            );
            Ok(1)
        }
        b'X' => {
            need!(S);
            o.xform_name = Some(val(1));
            let _ = writeln!(r.out, "reading previous transform from {}...", val(1));
            Ok(1)
        }
        b'K' => {
            need!(N);
            parms.exp_k = f(1);
            let _ = writeln!(
                r.out,
                "setting exp_k to {} (default={})",
                cf("%2.2f", parms.exp_k),
                cf("%2.2f", EXP_K)
            );
            Ok(1)
        }
        b'T' => {
            need!(N);
            let name = val(1);
            let t = transform_read(g, r.out, r.err, r.env, r.dir, &name)?;
            let Some(t) = t else {
                return Err(error_exit(
                    g,
                    r,
                    ERROR_BADFILE,
                    &format!("{NAME}: could not read transform file {name}"),
                ));
            };
            if t.ttype == LINEAR_RAS_TO_RAS {
                return Err(error_exit(
                    g,
                    r,
                    ERROR_BADPARM,
                    &format!("{NAME}: transform {name} is RAS to RAS, cannot be used\n"),
                ));
            }
            let _ = writeln!(r.out, "using previously computed transform {name}");
            o.transform = Some(t);
            Ok(1)
        }
        b'B' => {
            need!(N);
            o.blur_sigma = f(1);
            let _ = writeln!(
                r.out,
                "blurring input image with sigma={}",
                cf("%2.3f", o.blur_sigma)
            );
            Ok(1)
        }
        b'V' => {
            need!(N);
            g.gdiag_no = i(1);
            Ok(1)
        }
        b'S' => {
            need!(N);
            parms.sigma = f(1);
            let _ = writeln!(
                r.out,
                "using sigma={} as upper bound on blurring.",
                cf("%2.3f", parms.sigma)
            );
            Ok(1)
        }
        b'?' | b'H' | b'U' => {
            print_help(g, r);
            Err(Fatal::Exit(1))
        }
        b'N' => {
            need!(N);
            parms.niterations = i(1);
            let _ = writeln!(r.out, "niterations = {}", parms.niterations);
            Ok(1)
        }
        b'W' => {
            need!(N);
            parms.write_iterations = i(1);
            let _ = writeln!(r.out, "write iterations = {}", parms.write_iterations);
            g.gdiag |= DIAG_WRITE;
            Ok(1)
        }
        b'P' => {
            need!(N);
            o.ctl_point_pct = f(1);
            let _ = writeln!(
                r.out,
                "using top {}% wm points as control points....",
                cf("%2.1f", 100.0 * o.ctl_point_pct)
            );
            Ok(1)
        }
        b'M' => {
            need!(N);
            parms.momentum = f(1) as f32;
            let _ = writeln!(
                r.out,
                "momentum = {}",
                cf("%2.2f", f64::from(parms.momentum))
            );
            Ok(1)
        }
        _ => {
            let _ = writeln!(r.out, "unknown option {arg}");
            Err(Fatal::Exit(1))
        }
    }
}

/// `MRIread(name)`.
fn read(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Mri>, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)
}

/// `mri_ca_register`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let mut parms = default_parms();
    g.progname = NAME.to_owned();
    larmorx_freesurfer_core::random::set_random_seed(g, -1);
    diag_init(g, r.env, r.out);
    let (nargs, argv) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let mut o = Options::new();
    let mut argc = argv.len() as isize;
    let mut at = 1usize;
    while argc > 1 && argv.get(at).is_some_and(|a| a.starts_with('-')) {
        let nargs = get_option(g, r, &mut o, &mut parms, &argv[at..])?;
        argc -= nargs as isize + 1;
        at += nargs + 1;
    }
    if argc < 4 {
        print_help(g, r);
        return Err(Fatal::Exit(1));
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
    parms.base_name = file_name_remove_extension(&file_name_only(&out_fname));
    // the snapshots' folder and image views (-W, relay 75)
    parms.diag = Some(DiagWrite {
        dir: r.dir.map(Path::to_path_buf),
        views: crate::views::mri_write_image_views,
    });
    let _ = writeln!(r.out, "logging results to {}.log", parms.base_name);
    let start = Timer::new();
    // the inputs, one frame each
    let mut trs = vec![0f64; ninputs];
    let mut fas = vec![0f64; ninputs];
    let mut tes = vec![0f64; ninputs];
    // the inputs' parameters after -TR, -TE and -alpha (FS-1411)
    let mut given = [
        vec![0f64; ninputs],
        vec![0f64; ninputs],
        vec![0f64; ninputs],
    ];
    let mut mri_inputs: Option<Mri> = None;
    for input in 0..ninputs {
        let in_fname = argv[at + input].clone();
        let _ = writeln!(r.out, "reading input volume '{in_fname}'...");
        let _ = r.out.flush();
        let Some(mut tmp) = read(g, r, &in_fname)? else {
            return Err(error_exit(
                g,
                r,
                ERROR_NOFILE,
                &format!("{NAME}: could not open input volume {in_fname}.\n"),
            ));
        };
        trs[input] = f64::from(tmp.tr);
        fas[input] = tmp.flip_angle;
        tes[input] = f64::from(tmp.te);
        if let Some(mask_fname) = o.mask_fname.clone() {
            let Some(mask) = read(g, r, &mask_fname)? else {
                return Err(error_exit(
                    g,
                    r,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not open mask volume {mask_fname}.\n"),
                ));
            };
            // where the mask is below MIN_WM_VAL the input is cleared
            for val in 0..MIN_WM_VAL {
                mri_mask(
                    g,
                    r.out,
                    r.err,
                    r.env,
                    Pair::Same(&mut tmp),
                    &mask,
                    val,
                    0.0,
                )?;
            }
        }
        if let Some(t2_name) = o.t2_mask_fname.clone() {
            let Some(t2) = read(g, r, &t2_name)? else {
                // FS-1409: the message names the -mask volume
                g.notices.add(
                    &FS_1409,
                    format!("{NAME}: the T2 volume {t2_name} cannot be read: FreeSurfer's message names the -mask volume"),
                );
                let named = if g.notices.reproduce() {
                    o.mask_fname.clone().unwrap_or_else(|| "(null)".to_owned())
                } else {
                    t2_name.clone()
                };
                return Err(error_exit(
                    g,
                    r,
                    ERROR_NOFILE,
                    &format!("{NAME}: could not open T2 mask volume {named}.\n"),
                ));
            };
            let mut aparc = match o.aparc_aseg_fname.clone() {
                Some(a) => match read(g, r, &a)? {
                    Some(m) => Some(m),
                    None => {
                        return Err(error_exit(
                            g,
                            r,
                            ERROR_NOFILE,
                            &format!("{NAME}: could not open aparc+aseg volume {a}.\n"),
                        ));
                    }
                },
                None => None,
            };
            mri_mask_with_t2_and_aparc_aseg(
                g,
                r.out,
                r.err,
                r.env,
                Pair::Same(&mut tmp),
                &t2,
                aparc.as_mut(),
                o.t2_thresh as f32,
                MM_FROM_EXTERIOR,
            )?;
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
        given[0][input] = f64::from(tmp.tr);
        given[1][input] = tmp.flip_angle;
        given[2][input] = f64::from(tmp.te);
        if input == 0 {
            let v = &tmp.vg;
            let mut m = mri_alloc_sequence(
                g,
                r.out,
                r.err,
                v.width,
                v.height,
                v.depth,
                tmp.mtype,
                ninputs as i32,
            )?;
            // the first one's header is copied
            mri_copy_header(g, r.out, r.err, &tmp, Some(&mut m))?;
            mri_inputs = Some(m);
        }
        let dst = mri_inputs.as_mut().expect("allocated with the first input");
        mri_copy_frame(g, r.out, r.err, Pair::Given(&tmp, dst), 0, input as i32)?;
    }
    let mut mri_inputs = mri_inputs.expect("at least one input");
    let _ = writeln!(r.out, "reading GCA '{gca_fname}'...");
    let _ = r.out.flush();
    let Some(mut gca) = gca_read(g, r.out, r.err, r.dir, &gca_fname)? else {
        return Err(error_exit(
            g,
            r,
            ERROR_NOFILE,
            &format!("{NAME}: could not open GCA {gca_fname}.\n"),
        ));
    };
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
    if o.gsmooth_sigma > 0.0 {
        // GCAsmooth (relay 72): the smoothed atlas replaces the one read
        gca = larmorx_freesurfer_gca::gca_smooth::gca_smooth(
            g,
            r.out,
            r.err,
            &gca,
            f64::from(o.gsmooth_sigma),
        )?;
    }
    // the atlas mapped to the inputs
    let flash = o.map_to_flash || gca.gtype == GCA_PARAM || gca.gtype == GCA_FLASH;
    if flash && [&trs, &fas, &tes] != [&given[0], &given[1], &given[2]] {
        // FS-1411: FreeSurfer keeps each input's parameters before -TR, -TE and -alpha change them
        g.notices.add(
            &FS_1411,
            format!("{NAME}: -TR, -TE or -alpha given: FreeSurfer's FLASH model of the atlas uses the files' parameters instead"),
        );
        if !g.notices.reproduce() {
            [trs, fas, tes] = given;
        }
    }
    if o.map_to_flash || gca.gtype == GCA_PARAM {
        let _ = writeln!(
            r.out,
            "mapping GCA into {}-dimensional FLASH space...",
            mri_inputs.nframes
        );
        let flm = Libm::quiet(g.mode());
        gca = gca_create_flash_gca_from_parameter_gca(
            g,
            r.out,
            r.err,
            &flm,
            &gca,
            &trs,
            &fas,
            &tes,
            GCA_DEFAULT_NOISE_PARAMETER,
            -1,
        )?;
        if ninputs as i32 != gca.ninputs {
            return Err(error_exit(
                g,
                r,
                ERROR_BADPARM,
                &format!(
                    "{NAME}: must specify {} inputs, not {ninputs} for this atlas\n",
                    gca.ninputs
                ),
            ));
        }
        gca_histo_scale_image_intensities(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &gca,
            &mut mri_inputs,
            true,
        )?;
        if o.novar {
            gca_unify_variance(&mut gca);
        }
    } else if gca.gtype == GCA_FLASH {
        let mut need_map = gca.ninputs != ninputs as i32;
        if !need_map {
            for n in 0..(mri_inputs.nframes.max(0) as usize).min(ninputs) {
                if !fz(gca.trs.get(n).copied().unwrap_or(0.0) - trs[n]) {
                    need_map = true;
                }
                if !fz(gca.fas.get(n).copied().unwrap_or(0.0) - fas[n]) {
                    need_map = true;
                }
                if !fz(gca.tes.get(n).copied().unwrap_or(0.0) - tes[n]) {
                    need_map = true;
                }
            }
        }
        if need_map {
            let _ = writeln!(
                r.out,
                "mapping {}-dimensional flash atlas into {ninputs}-dimensional input space",
                gca.ninputs
            );
            let flm = Libm::quiet(g.mode());
            gca = gca_create_flash_gca_from_flash_gca(
                g, r.out, r.err, &flm, &gca, &trs, &fas, &tes, -1,
            )?;
        }
        gca_histo_scale_image_intensities(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &gca,
            &mut mri_inputs,
            true,
        )?;
    }
    let mut extra = 0usize;
    for flag in [GCA_XGRAD, GCA_YGRAD, GCA_ZGRAD] {
        if gca.flags & flag != 0 {
            extra += ninputs;
        }
    }
    if (ninputs + extra) as i32 != gca.ninputs {
        return Err(error_exit(
            g,
            r,
            ERROR_BADPARM,
            &format!(
                "{NAME}: must specify {} inputs, not {ninputs} for this atlas\n",
                gca.ninputs
            ),
        ));
    }
    let _ = write!(r.out, "freeing gibbs priors...");
    gca_free_gibbs(&mut gca);
    let _ = writeln!(r.out, "done.");
    if let Some(fname) = o.renormalization_fname.clone() {
        let (labels, intensities) = read_renormalization(g, r, &fname, "...")?;
        gca_renormalize_intensities(g, r.out, r.err, &mut gca, &labels, &intensities, -1)?;
    }
    if let Some(t1_name) = o.example_t1.clone() {
        let seg_name = o.example_segmentation.clone().unwrap_or_default();
        let Some(mut seg) = read(g, r, &seg_name)? else {
            return Err(error_exit(
                g,
                r,
                ERROR_NOFILE,
                &format!("{NAME}: could not read example segmentation from {seg_name}"),
            ));
        };
        let Some(t1) = read(g, r, &t1_name)? else {
            return Err(error_exit(
                g,
                r,
                ERROR_NOFILE,
                &format!("{NAME}: could not read example T1 from {t1_name}"),
            ));
        };
        let _ = writeln!(
            r.out,
            "scaling atlas intensities using specified examples..."
        );
        mri_erase_border_planes(g, r.err, &mut seg, 1)?;
        gca_renormalize_to_example(g, r.out, r.err, &mut gca, &seg, &t1, -1)?;
    }
    if let Some(fname) = o.twm_fname.clone() {
        let twm = twm_control_points(g, r, &gca, &mut mri_inputs, o.transform.as_mut(), &fname)?;
        parms.twm = Some(TwmVolume {
            mri: std::sync::Arc::new(twm),
            dir: r.dir.map(Path::to_path_buf),
            env: r.env.clone(),
        });
    }
    if let Some(fname) = o.tissue_parms_fname.clone() {
        // the FLASH forward model
        let flm = Libm::quiet(g.mode());
        gca_renormalize_to_flash(
            g,
            r.out,
            r.err,
            r.dir,
            &flm,
            &mut gca,
            &fname,
            &mri_inputs,
            -1,
        )?;
    }
    // -T: the transform (voxel to voxel) inverted; else the identity
    let mut transform = match o.transform.take() {
        Some(mut t) => {
            transform_invert(g, r.out, r.err, r.env, r.dir, &mut t, Some(&mri_inputs))?;
            t
        }
        None => match transform_alloc(g, r.out, r.err, LINEAR_VOX_TO_VOX, None)? {
            Some(t) => t,
            None => return Err(Fatal::Exit(1)),
        },
    };
    if o.novar {
        gca_unify_variance(&mut gca);
    }
    if gca.flags & GCA_GRAD != 0 {
        mri_inputs = gradient_inputs(g, r, mri_inputs, &gca, ninputs, false)?;
    }
    if o.remove_bright {
        remove_bright_stuff(g, r, &mut mri_inputs, &gca, &mut transform)?;
    }
    if !fz(o.blur_sigma) {
        let kernel = mri_gaussian1d(g, r.out, r.err, o.blur_sigma as f32, 100)?;
        // FS-1486: an unsigned 16-bit input blurred by default
        mri_inputs = blur_input(g, r.out, r.err, &mri_inputs, &kernel, "-B")?;
    }
    if o.regularize > 0.0 {
        gca_regularize_covariance(g, r.out, r.err, &mut gca, o.regularize)?;
    }
    // -X / -L: a previously computed morph (else one on the atlas's prior grid)
    let mut gcam = match o.xform_name.clone() {
        Some(xf) => previous_morph(g, r, &o, &mri_inputs, &gca, &parms.base_name, &xf)?,
        None => gcam_alloc(g, r.err, gca.prior_width, gca.prior_height, gca.prior_depth)?,
    };
    if g.gvx > 0 && o.xform_name.is_some() {
        // -debug_voxel with a previous morph: the voxel through the morph's inverse
        gcam_invert(g, r.out, r.err, r.env, r.dir, &mut gcam, Some(&mri_inputs))?;
        let (_, p) = gcam_sample_inverse_morph(
            g,
            r.out,
            r.err,
            &gcam,
            g.gvx as f32,
            g.gvy as f32,
            g.gvz as f32,
        );
        g.gsx = nint(g, f64::from(p[0]));
        g.gsy = nint(g, f64::from(p[1]));
        g.gsz = nint(g, f64::from(p[2]));
        let _ = writeln!(
            r.out,
            "mapping by transform ({}, {}, {}) --> ({}, {}, {}) for rgb writing",
            g.gvx, g.gvy, g.gvz, g.gsx, g.gsy, g.gsz
        );
    } else if g.gvx > 0 {
        // -debug_voxel (and -rh's centre): the voxel mapped by the linear transform
        transform_invert(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut transform,
            Some(&mri_inputs),
        )?;
        let (_, p) = transform_sample(
            g,
            r.out,
            r.err,
            r.env,
            &mut transform,
            g.gvx as f32,
            g.gvy as f32,
            g.gvz as f32,
        )?;
        g.gsx = nint(g, f64::from(p[0]));
        g.gsy = nint(g, f64::from(p[1]));
        g.gsz = nint(g, f64::from(p[2]));
        let _ = writeln!(
            r.out,
            "mapping by transform ({}, {}, {}) --> ({}, {}, {}) for rgb writing",
            g.gvx, g.gvy, g.gvz, g.gsx, g.gsy, g.gsz
        );
    }
    if !o.insertions.is_empty() {
        let ins = o.insertions.clone();
        gca_insert_labels(
            g,
            r.out,
            r.err,
            r.env,
            &mut gca,
            &mri_inputs,
            &mut transform,
            &ins,
        )?;
    }
    if let Some(tl_fname) = o.tl_fname.clone() {
        // -TL: a temporal lobe atlas registered first
        let Some(gca_tl) = gca_read(g, r.out, r.err, r.dir, &tl_fname)? else {
            return Err(error_exit(
                g,
                r,
                ERROR_NOFILE,
                &format!("{NAME}: could not temporal lobe gca {tl_fname}"),
            ));
        };
        let loc_tl = GcLocator::new(&gca_tl);
        gcam_init(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut gcam,
            &mri_inputs,
            &gca_tl,
            &loc_tl,
            &mut transform,
            false,
        )?;
        if parms.write_iterations != 0 {
            // -W: the temporal lobe atlas's most likely volume on a clone of the input (whose
            // extent must be the atlas's), its last frame alone, as <base>_target
            let mut m = mri_clone(g, r.out, r.err, &mri_inputs, None)?
                .into_new()
                .expect("a clone");
            gcam_build_most_likely_volume(g, r.out, r.err, &gcam, &gca_tl, &mut m)?;
            let diag = parms.diag.clone().expect("set after the options");
            let base = parms.base_name.clone();
            write_target(
                g,
                r.out,
                r.err,
                r.env,
                &diag,
                m,
                Some("careg"),
                &format!("{base}_target"),
                &format!("{base}_target.mgz"),
            )?;
        }
        gcam_register(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut gcam,
            &gca_tl,
            &loc_tl,
            &mri_inputs,
            &mut parms,
            None,
        )?;
        let _ = writeln!(
            r.out,
            "temporal lobe registration complete - registering whole brain..."
        );
    }
    let loc = GcLocator::new(&gca);
    if o.xform_name.is_none() {
        gcam_init(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut gcam,
            &mri_inputs,
            &gca,
            &loc,
            &mut transform,
            parms.relabel_avgs >= parms.navgs,
        )?;
    } else {
        // the previous morph: its labels and classes from the atlas's priors (main 866-925)
        gcam_init_previous(g, r.out, r.err, r.env, &mut gcam, &mri_inputs, &gca)?;
        if parms.relabel_avgs >= parms.navgs {
            // GCAMcomputeLabels (relay 72)
            gcam_compute_labels(g, r.out, r.err, &mut gcam, Some(&gca), &mri_inputs, &loc)?;
        } else {
            gcam_compute_max_prior_labels(g, r.out, r.err, &mut gcam, Some(&gca), &loc)?;
        }
    }
    if o.nozero {
        let _ = writeln!(r.out, "disabling zero nodes");
        gcam_ignore_zero(g, r.err, &mut gcam, &gca, &mri_inputs);
    }
    if o.renorm_with_histos {
        // -histo-norm: GCAmapRenormalizeWithHistograms (relay 73; FS-1354, FS-1356), with
        // parms.base_name (`<base>.label_intensities.txt`) and main's arrays (not written by it)
        let base_name = parms.base_name.clone();
        gca_map_renormalize_with_histograms(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut gca,
            &mri_inputs,
            Some(&base_name),
        )?;
    }
    if o.tl_fname.is_none() && o.register_wm_flag {
        // -wm: the white matter registered first
        gcam_set_status(&mut gcam, GCAM_IGNORE_LIKELIHOOD);
        for l in [
            Left_Cerebral_White_Matter,
            Right_Cerebral_White_Matter,
            Left_Cerebellum_White_Matter,
            Right_Cerebellum_White_Matter,
        ] {
            gcam_set_label_status(&mut gcam, l, GCAM_USE_LIKELIHOOD);
        }
        let _ = writeln!(r.out, "initial white matter registration...");
        gcam_register(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut gcam,
            &gca,
            &loc,
            &mri_inputs,
            &mut parms,
            None,
        )?;
        gcam_set_status(&mut gcam, GCAM_USE_LIKELIHOOD);
        let _ = writeln!(
            r.out,
            "initial white matter registration complete - full registration..."
        );
    }
    // -align: the fits (FreeSurfer's label_scales, ..., got_scales) and the log (`parms.log_fp`)
    let mut align_scales: Option<Renormalization> = None;
    let mut align_log: Option<std::fs::File> = None;
    if o.renormalize {
        if o.xform_name.is_none() {
            // -renorm_map / -cross-sequence: GCAmapRenormalize (relay 73; FS-1352, FS-1353)
            let rows =
                prior_to_source_rows(g, r.out, r.err, &gca, &transform, "GCAmapRenormalize")?;
            gca_map_renormalize(
                g,
                r.out,
                r.err,
                r.dir,
                &mut gca,
                &mri_inputs,
                &PriorToSource::Rows(rows),
            )?;
        } else {
            // a previous morph (-X / -L) as the transform (`TransformFileNameType` of its name),
            // inverted on the input's grid, then the structures' alignment renormalization
            // (GCAcomputeRenormalizationWithAlignment: the same fits and rescaling as
            // -align-after's, `<base>.label_intensities.txt`; main's copies of the scales are
            // read by no later step)
            let xf = o.xform_name.clone().unwrap_or_default();
            let ty = larmorx_freesurfer_volume::ltaread::transform_file_name_type(g, xf.as_bytes());
            if morph_named_otherwise(g, &xf, ty, "-renorm_map") {
                // FreeSurfer inverts the morph as a linear transform (`LTAfillInverse` of the
                // morph's memory): a crash
                return Err(Fatal::Exit(SEGFAULT));
            }
            gcam_invert(g, r.out, r.err, r.env, r.dir, &mut gcam, Some(&mri_inputs))?;
            let base_name = parms.base_name.clone();
            map_renormalize_with_alignment(g, r, &mut gca, &mri_inputs, &mut gcam, &base_name)?;
        }
    } else if o.renormalize_new {
        if o.xform_name.is_none() {
            // -cross-sequence-new: GCAmapRenormalizeByClass (relay 73; FS-1357)
            gca_map_renormalize_by_class(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &mut gca,
                &mri_inputs,
                &mut transform,
            )?;
        } else {
            // a previous morph (-X / -L) as the transform (`TransformFileNameType` of its name).
            // FS-1358 (rule A): FreeSurfer's main does not invert it first (its -renorm_map path
            // does), so every voxel's lookup fails ("TransformSample: gcam has not been
            // inverted!", twice per voxel and class) and nothing is renormalized; larmorx inverts
            // it on the input's grid, as -renorm_map's path; `reproduce` keeps FreeSurfer's run
            let xf = o.xform_name.clone().unwrap_or_default();
            let ty = larmorx_freesurfer_volume::ltaread::transform_file_name_type(g, xf.as_bytes());
            // `reproduce` keeps the name's type: the first voxel's lookup refuses it
            // (`GCAsourceVoxelToPrior: needs vox-to-vox transform`, status 252)
            let ty = if morph_named_otherwise(g, &xf, ty, "-cross-sequence-new") {
                ty
            } else {
                MORPH_3D_TYPE
            };
            if !g.notices.reproduce() {
                g.notices.add(
                    &FS_1358,
                    "-cross-sequence-new with a previous morph: FreeSurfer uses the morph without inverting it, so no voxel is looked up and nothing is renormalized; larmorx inverts it first".to_string(),
                );
                gcam_invert(g, r.out, r.err, r.env, r.dir, &mut gcam, Some(&mri_inputs))?;
            }
            let mut trans = Transform::new(
                ty,
                larmorx_freesurfer_gca::transform::Xform::Morph(Box::new(gcam)),
            );
            let res = gca_map_renormalize_by_class(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &mut gca,
                &mri_inputs,
                &mut trans,
            );
            gcam = match trans.xform {
                larmorx_freesurfer_gca::transform::Xform::Morph(b) => *b,
                larmorx_freesurfer_gca::transform::Xform::Lta(_) => unreachable!("the morph"),
            };
            res?;
        }
    } else if o.renormalize_align {
        renormalize_by_alignment(
            g,
            r,
            &o,
            &mut parms,
            &mut gca,
            &mut gcam,
            &mri_inputs,
            &mut transform,
            &mut align_scales,
            &mut align_log,
        )?;
    }
    if o.regularize_mean > 0.0 {
        gca_regularize_conditional_densities(g, &mut gca, o.regularize_mean);
    }
    if parms.write_iterations != 0 {
        // -W: the target, the input itself when morphing from the atlas (-FROM_ATLAS), else the
        // atlas's most likely volume (a float volume of the atlas's extent with the input's
        // header), as <base>_target views and <base>_target.mgz
        let diag = parms.diag.clone().expect("set after the options");
        let base = parms.base_name.clone();
        let (name, file) = (format!("{base}_target"), format!("{base}_target.mgz"));
        let m = if parms.diag_morph_from_atlas != 0 {
            mri_copy(g, r.out, r.err, &mri_inputs, None)?
                .into_new()
                .expect("a copy")
        } else {
            let a = &gcam.atlas;
            let mut m = mri_alloc(g, r.out, r.err, a.width, a.height, a.depth, MRI_FLOAT)?;
            mri_copy_header(g, r.out, r.err, &mri_inputs, Some(&mut m))?;
            gcam_build_most_likely_volume(g, r.out, r.err, &gcam, &gca, &mut m)?;
            m
        };
        write_target(g, r.out, r.err, r.env, &diag, m, None, &name, &file)?;
    }
    if o.reset {
        gcam_copy_node_positions(g, r.err, &mut gcam, CURRENT_POSITIONS, ORIGINAL_POSITIONS);
        gcam_store_metric_properties(g, r.out, r.err, r.env, &mut gcam)?;
    }
    if o.renormalize_align_after {
        // the first morph should be smooth
        parms.tol *= 5.0;
        parms.l_smoothness *= 20.0;
    }
    if !o.read_intensity_fname.is_empty() {
        // -ri: each file's label scales and offsets, their mean over the files (`float`s summed
        // in the files' order, then divided by the count) applied to the atlas's first frame
        let n = MAX_CMA_LABELS as usize;
        let (mut st, mut ot) = (vec![0.0f32; n], vec![0.0f32; n]);
        let files = o.read_intensity_fname.clone();
        for fname in &files {
            let _ = writeln!(r.out, "reading label scales and offsets from {fname}");
            let (sc, of) = read_label_intensities(g, r, fname)?;
            for l in 0..n {
                st[l] = sse::add(st[l], sc[l]);
                ot[l] = sse::add(ot[l], of[l]);
            }
        }
        let nreads = files.len() as f32;
        for l in 0..n {
            st[l] = sse::div(st[l], nreads);
            ot[l] = sse::div(ot[l], nreads);
        }
        gca_apply_renormalization(g, r.out, r.err, &mut gca, &st, &ot, 0, -1);
    }
    if let Some(fname) = o.renormalization_fname.clone() {
        // read and applied a second time (FreeSurfer's main does both)
        let (labels, intensities) = read_renormalization(g, r, &fname, "...")?;
        gca_renormalize_intensities(g, r.out, r.err, &mut gca, &labels, &intensities, -1)?;
    }
    // -align with -W or -write_grad and -bigventricles: the renormalization's log is written and
    // closed by the ventricles' first registration, and FreeSurfer's registration after them
    // writes through the closed log (FS-1420)
    let mut log_closed = false;
    if o.handle_expanded_ventricles {
        log_closed = align_log.is_some();
        // the morph inverted (`TransformInvert`: GCAMinit's index volumes kept when they exist),
        // the ventricles registered three times with these parameters, then the parameters back
        // (`start_t` kept) and the current positions made the original ones
        gcam_invert(g, r.out, r.err, r.env, r.dir, &mut gcam, Some(&mri_inputs))?;
        let old_parms = parms.clone();
        parms.l_log_likelihood = 0.05;
        parms.tol = 0.01;
        parms.l_label = 0.0;
        // FreeSurfer: "defaults to 10 when renormalizing by alignment"
        parms.l_smoothness = 1.0;
        parms.uncompress = 0;
        parms.ratio_thresh = 0.25;
        parms.navgs = 16 * 1024;
        parms.integration_type = GCAM_INTEGRATE_OPTIMAL;
        parms.noneg = 0;
        let _ = writeln!(r.out, "registering ventricular system...");
        for _ in 0..3 {
            gcam_register_ventricles(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &mut gcam,
                &gca,
                &loc,
                &mri_inputs,
                &mut parms,
                align_log.take().map(|f| Box::new(f) as Box<dyn Write>),
            )?;
        }
        let start_t = parms.start_t;
        parms = old_parms;
        parms.start_t = start_t;
        let _ = writeln!(
            r.out,
            "!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!! resetting metric properties !!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!"
        );
        gcam_copy_node_positions(g, r.err, &mut gcam, CURRENT_POSITIONS, ORIGINAL_POSITIONS);
        gcam_store_metric_properties(g, r.out, r.err, r.env, &mut gcam)?;
    }
    gcam_compute_metric_properties(g, r.out, r.err, r.env, &mut gcam)?;
    // -align with -W: the log its renormalization wrote, used and closed by the registration
    let log: Option<Box<dyn Write>> = if log_closed {
        // FreeSurfer's registration writes through the log the ventricles' registration closed (a
        // use after free) and closes it again at its end: depending on the heap its lines are
        // lost and the program goes on (the next registration opens the log again), or it aborts
        // there (a double free, status 134) or crashes (139). `reproduce`: the lines lost and the
        // program goes on; by default the lines appended to `<base>.log`
        if g.notices.reproduce() {
            g.notices.add(
                &FS_1420,
                format!("{NAME}: -align with -W or -write_grad and -bigventricles: the registration writes its log through a log file already closed: its lines are lost (FreeSurfer then goes on, aborts or crashes, depending on memory)"),
            );
            Some(Box::new(std::io::sink()))
        } else {
            g.notices.add(
                &FS_1420,
                format!("{NAME}: -align with -W or -write_grad and -bigventricles: the registration's log lines appended to <base>.log (FreeSurfer writes them through a log file already closed, then goes on, aborts or crashes, depending on memory)"),
            );
            None
        }
    } else {
        align_log.take().map(|f| Box::new(f) as Box<dyn Write>)
    };
    gcam_register(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        &mut gcam,
        &gca,
        &loc,
        &mri_inputs,
        &mut parms,
        log,
    )?;
    // -align-after with -W: the log the renormalization appends to, then the next registration's
    if o.renormalize_align_after {
        let old_diag = g.gdiag;
        if parms.write_iterations == 0 {
            g.gdiag &= !DIAG_WRITE;
        }
        // TransformInvert of the morph: it keeps GCAMinit's index volumes, so the renormalization
        // maps through the affine's placement (FS-1482, kept in both modes: rule C after relay 72's
        // measurement)
        gcam_invert(g, r.out, r.err, r.env, r.dir, &mut gcam, Some(&mri_inputs))?;
        if g.gdiag & DIAG_WRITE != 0 {
            // -W: the log appended to (FreeSurfer's parms.log_fp, kept open for the next
            // registration, which closes it)
            let name = format!("{}.log", parms.base_name);
            align_log = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(resolve(r.dir, &name))
                .ok();
        }
        if let Some(sc) = align_scales.as_mut() {
            // after -align: a sequential call, with the scales
            let _ = writeln!(
                r.out,
                "Starting GCAseqRenormalizeWithAlignment() with scales"
            );
            let base_name = parms.base_name.clone();
            gca_seq_renormalize_with_alignment(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &mut gca,
                &mri_inputs,
                Alignment::Morph(&gcam),
                None,
                align_log.as_mut().map(|f| f as &mut dyn Write),
                Some(&base_name),
                -1,
                sc,
            )?;
        } else {
            // no -align before it: the first (and last) renormalization, without the scales
            let _ = writeln!(
                r.out,
                "Starting GCAmapRenormalizeWithAlignment() without scales"
            );
            let mytimer = Timer::new();
            let base_name = parms.base_name.clone();
            gca_map_renormalize_with_alignment(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &mut gca,
                &mri_inputs,
                &gcam,
                align_log.as_mut().map(|f| f as &mut dyn Write),
                Some(&base_name),
                -1,
            )?;
            let _ = writeln!(
                r.out,
                "GCAmapRenormalizeWithAlignment() took {} min",
                cf("%g", (mytimer.milliseconds() as f64 / 1000.0) / 60.0)
            );
            if parms.write_iterations != 0 {
                // -W: the target after the renormalization, as <base>_target views and
                // <base>_target1.mgz (the input itself with -FROM_ATLAS, as <base>_target.mgz)
                let diag = parms.diag.clone().expect("set after the options");
                let base = parms.base_name.clone();
                if parms.diag_morph_from_atlas != 0 {
                    let m = mri_copy(g, r.out, r.err, &mri_inputs, None)?
                        .into_new()
                        .expect("a copy");
                    let (name, file) = (format!("{base}_target"), format!("{base}_target.mgz"));
                    write_target(g, r.out, r.err, r.env, &diag, m, None, &name, &file)?;
                } else {
                    let a = &gcam.atlas;
                    let mut m = mri_alloc(g, r.out, r.err, a.width, a.height, a.depth, MRI_FLOAT)?;
                    mri_copy_header(g, r.out, r.err, &mri_inputs, Some(&mut m))?;
                    gcam_build_most_likely_volume(g, r.out, r.err, &gcam, &gca, &mut m)?;
                    let (name, file) = (format!("{base}_target"), format!("{base}_target1.mgz"));
                    write_target(
                        g,
                        r.out,
                        r.err,
                        r.env,
                        &diag,
                        m,
                        Some("careg"),
                        &name,
                        &file,
                    )?;
                }
            }
        }
        g.gdiag = old_diag;
        if let Some(name) = o.write_gca_fname.clone() {
            let _ = writeln!(r.out, "writing normalized gca to {name}...");
            gca_write(g, r.out, r.err, r.dir, &gca, &name);
        }
        if parms.noneg < 2 {
            // the parameters back to the previous level
            parms.tol /= 5.0;
            parms.l_smoothness /= 20.0;
            let _ = writeln!(r.out, "noneg pre");
            gcam_register(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &mut gcam,
                &gca,
                &loc,
                &mri_inputs,
                &mut parms,
                align_log.take().map(|f| Box::new(f) as Box<dyn Write>),
            )?;
            let _ = writeln!(
                r.out,
                "********************* ALLOWING NEGATIVE NODES IN DEFORMATION********************************"
            );
            parms.noneg = 0;
            parms.tol = 0.25;
            parms.orig_dt = 1e-6;
            parms.navgs = 256;
            let _ = writeln!(r.out, "noneg post");
            gcam_register(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                &mut gcam,
                &gca,
                &loc,
                &mri_inputs,
                &mut parms,
                None,
            )?;
        }
    }
    if parms.l_label > 0.0 {
        let _ = writeln!(r.out, "Starting GCAMcomputeMaxPriorLabels()");
        // start out with the most likely labels again
        gcam_compute_max_prior_labels(g, r.out, r.err, &mut gcam, Some(&gca), &loc)?;
        if o.reset {
            gcam_copy_node_positions(g, r.err, &mut gcam, CURRENT_POSITIONS, ORIGINAL_POSITIONS);
            gcam_store_metric_properties(g, r.out, r.err, r.env, &mut gcam)?;
        }
        parms.l_label = 0.0;
        let _ = writeln!(
            r.out,
            "Morphing with label term set to 0 *******************************"
        );
        gcam_register(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut gcam,
            &gca,
            &loc,
            &mri_inputs,
            &mut parms,
            align_log.take().map(|f| Box::new(f) as Box<dyn Write>),
        )?;
    }
    // the atlas's file name kept in the morph
    gcam.atlas.fname.strcpy_bytes(gca_fname.as_bytes());
    let _ = writeln!(r.out, "writing output transformation to {out_fname}...");
    if let Some(vf) = o.vf_fname.clone() {
        write_vector_field(g, r, &gcam, &gca, &vf)?;
    }
    let st = gcam_write(g, r.out, r.err, r.env, r.dir, &mut gcam, &out_fname, 0)?;
    if st != 0 {
        let code = g.gerror;
        return Err(error_exit(
            g,
            r,
            code,
            &format!("{NAME}: GCAMwrite({out_fname}) failed"),
        ));
    }
    drop(gcam);
    drop(mri_inputs);
    drop(o.diag_fp.take());
    for (which, line) in [
        (gcam_call::LL_ENERGY, "Calls to gcamLogLikelihoodEnergy"),
        (gcam_call::LABEL_ENERGY, "Calls to gcamLabelEnergy        "),
        (
            gcam_call::JACOBIAN_ENERGY,
            "Calls to gcamJacobianEnergy     ",
        ),
        (
            gcam_call::SMOOTHNESS_ENERGY,
            "Calls to gcamSmoothnessEnergy   ",
        ),
        (gcam_call::LL_TERM, "Calls to gcamLogLikelihoodTerm"),
        (gcam_call::LABEL_TERM, "Calls to gcamLabelTerm        "),
        (gcam_call::JACOBIAN_TERM, "Calls to gcamJacobianTerm     "),
        (gcam_call::SMOOTHNESS_TERM, "Calls to gcamSmoothnessTerm   "),
        (gcam_call::GRADIENT, "Calls to gcamComputeGradient   "),
        (gcam_call::METRIC, "Calls to gcamComputeMetricProperties   "),
    ] {
        let (n, secs) = g.gcam_calls.get(which);
        let _ = writeln!(r.out, "{line} {n} tmin = {}", cf("%g", secs / 60.0));
    }
    let msec = start.milliseconds();
    let seconds = nint(g, f64::from(sse::div(msec as f32, 1000.0)));
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let _ = writeln!(
        r.out,
        "{NAME} took {hours} hours, {} minutes and {} seconds.",
        minutes % 60,
        seconds % 60
    );
    let _ = writeln!(r.out, "#VMPC# {NAME} VmPeak  {}", get_vm_peak(g));
    let _ = writeln!(
        r.out,
        "FSRUNTIME@ {NAME} {} hours {n_omp_threads} threads",
        cf("%7.4f", msec as f64 / (1000.0 * 60.0 * 60.0))
    );
    let _ = r.out.flush();
    Ok(())
}

/// main's `-align` branch (`renormalize_align`): with `DIAG_WRITE` the log `<base>.log` opened
/// (`parms.log_fp`, for the fits and the next registration); `-read_lta`: the array
/// `<base>_array.lta` read (`LTAread`; none when it cannot be read). Without a previous morph
/// (`-X`/`-L`, cross-sectional) the atlas renormalized by structure alignment through the linear
/// transform (`DIAG_WRITE` cleared for it without `-W`), the array given; with `-secondpassrenorm`
/// twice (`2nd pass renormalization with updated intensity distributions`: the first without the
/// array, the second sequential, merging the fits); `-write_gca`: `writing normalized gca to
/// <name>...` and the atlas written. With a previous morph (longitudinal) the same through the
/// morph inverted on the input's grid. `DIAG_WRITE` with `DIAG_VERBOSE`: `writing gca to
/// <base>.gca...`; the array (unless read) written to `<base>_array.lta`. The fits are kept for
/// `-align-after` (`align_scales`). With `-align`'s reinitialisation (its default; `-no-reinit`
/// after it skips it), cross-sectional and with an array: the morph reinitialised with it
/// (`GCAMreinitWithLTA`). Not ported yet: `DIAG_VERBOSE`'s checks (`gcam.lta`).
#[allow(clippy::too_many_arguments)]
fn renormalize_by_alignment(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    parms: &mut GcamParms,
    gca: &mut Gca,
    gcam: &mut Gcam,
    mri_inputs: &Mri,
    transform: &mut Transform,
    scales: &mut Option<Renormalization>,
    log: &mut Option<std::fs::File>,
) -> Result<(), Fatal> {
    let base = parms.base_name.clone();
    if g.gdiag & DIAG_WRITE != 0 {
        *log = std::fs::File::create(resolve(r.dir, &format!("{base}.log"))).ok();
    }
    let mut lta: Option<Lta> = if o.read_lta {
        let fname = format!("{base}_array.lta");
        let mut io = GcaLtaIo { env: r.env };
        lta_read(g, r.out, r.err, r.dir, &fname, &mut io)?
    } else {
        None
    };
    if let Some(xf) = o.xform_name.clone() {
        // for longitudinal processing: the morph as the transform, inverted
        let ty = larmorx_freesurfer_volume::ltaread::transform_file_name_type(g, xf.as_bytes());
        if morph_named_otherwise(g, &xf, ty, "-align") {
            // FreeSurfer inverts the morph as a linear transform: a crash
            return Err(Fatal::Exit(SEGFAULT));
        }
        gcam_invert(g, r.out, r.err, r.env, r.dir, gcam, Some(mri_inputs))?;
        let how = Alignment::Morph(gcam);
        align_passes(g, r, o, gca, mri_inputs, how, &mut lta, scales, log, &base)?;
    } else {
        let old_diag = g.gdiag;
        if parms.write_iterations == 0 {
            g.gdiag &= !DIAG_WRITE;
        }
        let how = Alignment::Linear(transform);
        let res = align_passes(g, r, o, gca, mri_inputs, how, &mut lta, scales, log, &base);
        g.gdiag = old_diag;
        res?;
        if let Some(name) = o.write_gca_fname.clone() {
            let _ = writeln!(r.out, "writing normalized gca to {name}...");
            gca_write(g, r.out, r.err, r.dir, gca, &name);
        }
    }
    if g.gdiag & DIAG_WRITE != 0 && verbose_on(g) {
        let fname = format!("{base}.gca");
        let _ = writeln!(r.out, "writing gca to {fname}...");
        gca_write(g, r.out, r.err, r.dir, gca, &fname);
    }
    if let Some(l) = lta.as_ref()
        && !o.read_lta
    {
        // should put volume geometry into file, and probably change to RAS->RAS xform
        lta_write(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            l,
            &format!("{base}_array.lta"),
        )?;
    }
    if verbose_on(g) {
        return Err(not_ported(
            g,
            r,
            "-align with DIAG_VERBOSE (gcam.lta, s.mgz, a.mgz, sa.mgz)",
        ));
    }
    if o.reinit
        && o.xform_name.is_none()
        && let Some(l) = lta.as_ref()
    {
        // the morph reinitialised with the structures' transforms (the log kept open for the
        // registration)
        gcam_reinit_with_lta(
            g, r.out, r.err, r.env, r.dir, gcam, gca, l, mri_inputs, parms, log,
        )?;
    }
    Ok(())
}

/// The renormalization of `-align`'s branch: once with the array, or with `-secondpassrenorm`
/// twice (the first without the array, then `2nd pass renormalization with updated intensity
/// distributions` and the sequential one with it); the fits kept in `scales`.
#[allow(clippy::too_many_arguments)]
fn align_passes(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    gca: &mut Gca,
    mri: &Mri,
    mut how: Alignment,
    lta: &mut Option<Lta>,
    scales: &mut Option<Renormalization>,
    log: &mut Option<std::fs::File>,
    base: &str,
) -> Result<(), Fatal> {
    let first = gca_compute_renormalization_with_alignment(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        gca,
        mri,
        how.reborrow(),
        if o.do_secondpass_renorm {
            None
        } else {
            Some(lta)
        },
        log.as_mut().map(|f| f as &mut dyn Write),
        Some(base),
        -1,
    )?;
    let sc = scales.insert(first);
    if o.do_secondpass_renorm {
        // the sequential call gets the first's results; it overwrites the intensities' file
        // with the combined results
        let _ = writeln!(
            r.out,
            "2nd pass renormalization with updated intensity distributions"
        );
        gca_seq_renormalize_with_alignment(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            gca,
            mri,
            how,
            Some(lta),
            log.as_mut().map(|f| f as &mut dyn Write),
            Some(base),
            -1,
            sc,
        )?;
    }
    Ok(())
}

/// `GCAmapRenormalizeWithAlignment(gcam->gca, mri_inputs, transform, parms.log_fp,
/// parms.base_name, NULL, 0)` with the morph as the transform (inverted before: its index
/// volumes, GCAMinit's): the atlas's classes renormalized by structure alignment
/// (fs.gca's [`gca_map_renormalize_with_alignment`]; `parms.log_fp` is open only with
/// `DIAG_WRITE`, not ported yet), `<base>.label_intensities.txt` written in the run's folder.
fn map_renormalize_with_alignment(
    g: &mut Globals,
    r: &mut Run,
    gca: &mut Gca,
    mri: &Mri,
    gcam: &mut Gcam,
    base_name: &str,
) -> Result<(), Fatal> {
    gca_map_renormalize_with_alignment(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        gca,
        mri,
        gcam,
        None,
        Some(base_name),
        -1,
    )?;
    Ok(())
}

/// `-invert-and-save <morph> <inverse>` (`get_option`): the morph read (`GCAMread`; status 1
/// when it cannot be), inverted (`GCAMinvert` on its image's grid), its inverse filled
/// (`GCAMfillInverse`) and written (`GCAMwrite`); the program ends with `GCAMwrite`'s status.
fn invert_and_save(g: &mut Globals, r: &mut Run, morph: &str, inverse: &str) -> Fatal {
    let go = |g: &mut Globals, r: &mut Run| -> Result<i32, Fatal> {
        let _ = writeln!(r.out, "Loading gcam");
        let Some(mut gcam) =
            larmorx_freesurfer_gca::gcam::gcam_read(g, r.out, r.err, r.env, r.dir, morph)?
        else {
            return Ok(1);
        };
        let _ = writeln!(r.out, "Computing inverse of GCAM");
        let e = gcam_invert(g, r.out, r.err, r.env, r.dir, &mut gcam, None)?;
        if e != 0 {
            return Ok(e);
        }
        let _ = writeln!(r.out, "Filling inverse of GCAM");
        let Some(mut inv) = larmorx_freesurfer_gca::concat::gcam_fill_inverse(
            g, r.out, r.err, r.env, r.dir, &mut gcam,
        )?
        else {
            return Ok(1);
        };
        let _ = writeln!(r.out, "Saving inverse to {inverse}");
        gcam_write(g, r.out, r.err, r.env, r.dir, &mut inv, inverse, 0)
    };
    match go(g, r) {
        Ok(code) => {
            let _ = r.out.flush();
            Fatal::Exit(code)
        }
        Err(f) => f,
    }
}

/// `write_vector_field(mri, gcam, vf_fname)`: for every node (x slowest) a line `%f %f %f %f`: the
/// node's displacement (current minus original position) and the mean of its class's first input
/// (0 without a class). FS-1410: a file that cannot be opened: FreeSurfer writes through a null
/// stream and crashes (`reproduce`); by default a clear error, status 1.
fn write_vector_field(
    g: &mut Globals,
    r: &mut Run,
    gcam: &Gcam,
    gca: &Gca,
    vf_fname: &str,
) -> Result<(), Fatal> {
    let path = resolve(r.dir, vf_fname);
    let mut fp = match std::fs::File::create(&path) {
        Ok(f) => std::io::BufWriter::new(f),
        Err(e) => {
            g.notices.add(
                &FS_1410,
                format!("{NAME}: the vector field file {vf_fname} cannot be opened: FreeSurfer writes through a null stream and crashes"),
            );
            let _ = r.out.flush();
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
            g.errno = log::errno_of(&e).unwrap_or(2);
            let _ = writeln!(r.err, "{NAME}: could not open {vf_fname} for writing");
            return Err(Fatal::Exit(1));
        }
    };
    let mut line = String::new();
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                let mean = n.gc.map_or(0.0, |c| f64::from(gc_of(gca, c).means[0]));
                line.clear();
                line.push_str(&cf("%f", n.x - n.origx));
                line.push(' ');
                line.push_str(&cf("%f", n.y - n.origy));
                line.push(' ');
                line.push_str(&cf("%f", n.z - n.origz));
                line.push(' ');
                line.push_str(&cf("%f", mean));
                line.push('\n');
                let _ = fp.write_all(line.as_bytes());
            }
        }
    }
    let _ = fp.flush();
    Ok(())
}
