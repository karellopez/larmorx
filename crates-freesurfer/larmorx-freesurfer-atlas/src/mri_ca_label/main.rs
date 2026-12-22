// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_label`'s program (`mri_ca_label/mri_ca_label.cpp` 55-252, `main` 253-1476, `get_option`
//! 1484-2128, `usage_exit` 2133-2138, `preprocess` 2299-2372 of FreeSurfer 8.2.0; queue items
//! 3.6-07 and 3.6-10, track A from relay 79): the entry point [`run`] (registered as
//! `mri_ca_label` in the crate's `PROGRAMS`), [`main`] and the options ([`get_option`]).
//!
//! `mri_ca_label [options] <input> ... <transform> <atlas.gca> <output>` (recon-all:
//! `-relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z
//! RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz`). The version options; the machine, the folder and
//! the command line printed; the options while the next argument starts with `-` (compared without
//! case, then by their first letter); fewer than four arguments left: the help, status 1. The
//! atlas read and edited (`-align`: its means smoothed twice); the inputs, one frame each; the
//! atlas's covariances regularized; the transform inverted; each voxel labelled (`GCAlabel`); with
//! `-align` the atlas renormalized twice by structure alignment, its means regularized and the
//! voxels labelled again; `-relabel_unlikely`'s windows; the cortex and white matter relabelled,
//! the hippocampus and amygdala edited; the Gibbs passes; the windows again, smaller each time;
//! the small disconnected pieces given away; the labels written with the atlas's colour table;
//! the resources used, the time; status 0.
//!
//! Not ported yet (each ends with the program's name, what, and "is not ported yet"; the list in
//! `docs/findings/freesurfer-mri-ca-label.md`): the options that need functions of the later
//! items (`-e`, `-expand`, `-bigventricles`, `-wm`, `-fwm`, `-tl`, `-wmsa`, `-wmsa_probs`, `-fcd`,
//! `-write_probs`, `-write_likelihood`, `-normpd`, `-f`, the insertion and stand-alone options,
//! `-vent-fix`), the reports of `-debug_voxel` outside the hippocampus and amygdala, an atlas with
//! gradient inputs, `BUILD_GCA_HISTO`, `USE_PARTIAL_VOLUME_STUFF`.
//!
//! Defects (`larmorx_core::defects`): FS-271 (an option without its values), FS-1424 (the smoothed
//! means), FS-1425 (`-align` with an atlas without neighbour statistics).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_271, FS_1425};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::diag::{DIAG_VERBOSE, DIAG_WRITE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADPARM, ERROR_NOFILE, ERROR_UNSUPPORTED, Fatal, NO_ERROR,
};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{
    file_name_remove_extension, nint, print_rusage, resolve, scan_d, stricmp, write_rusage,
};
use larmorx_freesurfer_core::version::{argv2cmdline, get_all_info, handle_version_option};
use larmorx_freesurfer_gca::covar::{
    gca_fix_singular_covariance_matrices, gca_regularize_covariance,
};
use larmorx_freesurfer_gca::edit::{
    gca_remove_hemi, gca_remove_label, gca_renormalize_intensities, gca_renormalize_to_example,
};
use larmorx_freesurfer_gca::flash::{
    gca_create_flash_gca_from_flash_gca, gca_create_flash_gca_from_parameter_gca,
    gca_renormalize_to_flash,
};
use larmorx_freesurfer_gca::gca::{GCA_FLASH, GCA_PARAM, Gca};
use larmorx_freesurfer_gca::gca_write::gca_write;
use larmorx_freesurfer_gca::gcalabel::{Ggca, Io, Labeler, Labels, Values, VoxelMap};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_gca::gibbs::{Place, Snapshots, write_snapshot};
use larmorx_freesurfer_gca::histo_norm::gca_map_renormalize_with_histograms;
use larmorx_freesurfer_gca::histoscale::{
    gca_apply_renormalization, gca_histo_scale_image_intensities,
};
use larmorx_freesurfer_gca::likely::gca_build_most_likely_volume;
use larmorx_freesurfer_gca::map_renorm::{
    gca_map_renormalize, gca_map_renormalize_by_class, prior_to_source_rows,
};
use larmorx_freesurfer_gca::mean_filter::gca_mean_filter_conditional_densities;
use larmorx_freesurfer_gca::normchan::gca_regularize_conditional_densities;
use larmorx_freesurfer_gca::p2s::PriorToSource;
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::renorm_align::{
    Alignment, gca_compute_renormalization_with_alignment, gca_seq_renormalize_with_alignment,
};
use larmorx_freesurfer_gca::samples::prior_to_template_matrix;
use larmorx_freesurfer_gca::transform::{
    Transform, transform_alloc, transform_invert, transform_read,
};
use larmorx_freesurfer_io::colortab::ctab_read_default;
use larmorx_freesurfer_io::mriio::{mri_add_command_line, mri_read_volume, mri_write};
use larmorx_freesurfer_mri::lta::{LINEAR_VOX_TO_VOX, MORPH_3D_TYPE};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_INT, Mri, mri_alloc, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_volume::arith::{Pair, mri_copy_frame};
use larmorx_freesurfer_volume::cma::{
    Brain_Stem, Left_Cerebellum_Cortex, Left_Cerebellum_White_Matter, MAX_CMA_LABELS,
    Right_Cerebellum_Cortex, Right_Cerebellum_White_Matter,
};
use larmorx_freesurfer_volume::conform::mri_conform;
use larmorx_freesurfer_volume::labels::mri_erase_border_planes;
use larmorx_freesurfer_volume::ltaread::transform_file_name_type;
use larmorx_freesurfer_volume::mrihisto::mri_histo_equalize;
use larmorx_freesurfer_volume::mriset::mri_threshold_mask;
use larmorx_freesurfer_volumes::mri_mask::main::Cout;

use super::edit::{edit_amygdala, edit_hippocampus};
use super::unlikely::{Posteriors, gca_relabel_unlikely};
use crate::mri_ca_register::main::{Run, read_label_intensities, read_renormalization};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_ca_label";

/// `mri_ca_label.help.xml`, the text `usage_exit` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mri_ca_label.help.xml");

/// A crash's status (SIGSEGV).
const SEGFAULT: i32 = 139;
/// `MAX_READS`.
const MAX_READS: usize = 100;
/// `GCA_DEFAULT_NOISE_PARAMETER`.
const GCA_DEFAULT_NOISE_PARAMETER: f64 = 1.0;
/// gca.h's `GCA_XGRAD | GCA_YGRAD | GCA_ZGRAD`.
const GCA_GRAD: i32 = 0x000e;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}

/// `FZERO(f)`.
fn fz(f: f64) -> bool {
    f.abs() < f64::from(f32::EPSILON)
}

/// The settings the options give (the file-scope variables of `mri_ca_label.cpp`).
#[derive(Clone, Debug)]
pub struct Options {
    pub no_gibbs: bool,
    /// `-threads`' count (`omp_set_num_threads`).
    pub threads: Option<i32>,
    pub pre_gibbs_file: Option<String>,
    pub remove_lh: bool,
    pub remove_rh: bool,
    pub remove_cerebellum: bool,
    pub nowmsa: bool,
    pub vent_topo_dist: f64,
    pub vent_topo_volume_thresh1: f64,
    pub vent_topo_volume_thresh2: f64,
    pub prior_factor: f64,
    pub read_intensity_fname: Vec<String>,
    pub subjects_dir: Option<String>,
    pub rusage_file: Option<String>,
    pub renorm_with_histos: bool,
    pub save_gca_fname: Option<String>,
    pub reclassify_unlikely: bool,
    pub unlikely_wsize: i32,
    pub unlikely_prior_thresh: f64,
    pub conform: bool,
    pub tr: f64,
    pub te: f64,
    pub alpha: f64,
    pub example: Option<(String, String)>,
    pub novar: bool,
    pub gsmooth_sigma: f32,
    /// `-lscale`'s scales (`rescale`), 0 before any.
    pub label_scales: Option<Vec<f32>>,
    pub regularize: f32,
    pub regularize_mean: f32,
    pub avgs: i32,
    pub renormalize_align: bool,
    pub renormalize_new: bool,
    pub renormalize_iter: i32,
    pub renormalize_wsize: i32,
    pub hippocampus: bool,
    pub mri_fname: Option<String>,
    pub heq_fname: Option<String>,
    pub renormalization_fname: Option<String>,
    pub write_renorm_fname: Option<String>,
    pub read_renorm_fname: Option<String>,
    pub map_to_flash: bool,
    pub tissue_parms_fname: Option<String>,
    pub histo_norm: bool,
    pub read_fname: Option<String>,
    pub reg_fname: Option<String>,
    pub mask_volume_fname: Option<String>,
    pub max_iter: i32,
    pub snapshots: Snapshots,
    pub ggca: Ggca,
    /// The options given that are not ported yet (the first is named when the work starts).
    pub waiting: Vec<&'static str>,
}

impl Options {
    /// The initial values.
    pub fn new() -> Options {
        Options {
            no_gibbs: false,
            threads: None,
            pre_gibbs_file: None,
            remove_lh: false,
            remove_rh: false,
            remove_cerebellum: false,
            nowmsa: false,
            vent_topo_dist: 3.0,
            vent_topo_volume_thresh1: 50.0,
            vent_topo_volume_thresh2: 100.0,
            prior_factor: 1.0,
            read_intensity_fname: Vec::new(),
            subjects_dir: None,
            rusage_file: None,
            renorm_with_histos: false,
            save_gca_fname: None,
            reclassify_unlikely: false,
            unlikely_wsize: 9,
            unlikely_prior_thresh: 0.3,
            conform: false,
            tr: -1.0,
            te: -1.0,
            alpha: -1.0,
            example: None,
            novar: false,
            gsmooth_sigma: -1.0,
            label_scales: None,
            regularize: 0.0,
            regularize_mean: 0.0,
            avgs: 0,
            renormalize_align: false,
            renormalize_new: false,
            renormalize_iter: 0,
            renormalize_wsize: 0,
            hippocampus: true,
            mri_fname: None,
            heq_fname: None,
            renormalization_fname: None,
            write_renorm_fname: None,
            read_renorm_fname: None,
            map_to_flash: false,
            tissue_parms_fname: None,
            histo_norm: false,
            read_fname: None,
            reg_fname: None,
            mask_volume_fname: None,
            max_iter: 200,
            snapshots: Snapshots::default(),
            ggca: Ggca::default(),
            waiting: Vec::new(),
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Options::new()
    }
}

/// `mri_ca_label`'s entry point: its original arguments (without the program's name), the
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
    let mut cout = Cout::new(g);
    let status = {
        let mut terr = log::TrackedErr::new(g, &mut *err);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env,
            dir,
            threads,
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

/// `usage_exit(code)` (`outputHelpXml`).
fn usage_exit(g: &mut Globals, r: &mut Run, code: i32) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(code)
}

/// The end of a path that needs code not ported yet: the program's name, what, "is not ported yet".
fn not_ported(g: &mut Globals, r: &mut Run, what: &str) -> Fatal {
    error_exit(
        g,
        r,
        ERROR_BADPARM,
        &format!("{NAME}: {what} is not ported yet (larmorx)"),
    )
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

/// FS-271: an option whose values run past the arguments. FreeSurfer reads `argv[argc]` (a null
/// pointer) and beyond it the environment's strings: a value converted there crashes it; a value
/// kept as a string is printed as `(null)`, and the arguments having run out the program ends with
/// its help, status 1. By default a clear error, status 1. `Ok(())`: go on with [`value`]'s
/// `(null)` for the missing values (`reproduce`, strings only).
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
/// its own. The option is compared without case (`stricmp`; `RENORM` as written), then by its first
/// letter.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    use Use::{Num as N, Str as S};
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
    macro_rules! say {
        ($($t:tt)*) => {{
            let _ = writeln!(r.out, $($t)*);
        }};
    }
    let f = |i: usize| atof(value(rest, i).as_bytes());
    let i = |i: usize| atoi(value(rest, i).as_bytes());
    if ieq(g, "NOGIBBS") {
        o.no_gibbs = true;
        say!("disabling gibbs priors...");
        return Ok(0);
    }
    if ieq(g, "THREADS") {
        need!(N);
        // sscanf(argv[2], "%d", &n_omp_threads) into the global (0 before): unchanged when it
        // reads nothing; omp_set_num_threads
        let n = scan_d(val(1).as_bytes()).unwrap_or(o.threads.unwrap_or(0));
        o.threads = Some(n);
        say!("Setting threads to {n}");
        return Ok(1);
    }
    if ieq(g, "PREGIBBS") {
        need!(S);
        o.pre_gibbs_file = Some(val(1));
        say!("Saving pre-gibbs to {}", val(1));
        return Ok(1);
    }
    if ieq(g, "LH") {
        o.remove_rh = true;
        say!("removing right hemisphere labels");
        return Ok(0);
    }
    if ieq(g, "vent_topo_dist") {
        need!(N);
        o.vent_topo_dist = f(1);
        say!(
            "setting ventricle topology distance threshold to {}mm (default=3)",
            cf("%2.1f", o.vent_topo_dist)
        );
        return Ok(1);
    }
    if ieq(g, "vent_topo_volume_thresh1") {
        need!(N);
        o.vent_topo_volume_thresh1 = f(1);
        say!(
            "setting ventricle topology volume1 threshold to {}mm^3 (default=50)",
            cf("%2.1f", o.vent_topo_volume_thresh1)
        );
        return Ok(1);
    }
    if ieq(g, "vent_topo_volume_thresh2") {
        need!(N);
        o.vent_topo_volume_thresh2 = f(1);
        say!(
            "setting ventricle topology volume2 threshold to {}mm^3 (default=100)",
            cf("%2.1f", o.vent_topo_volume_thresh2)
        );
        return Ok(1);
    }
    if ieq(g, "RH") {
        o.remove_lh = true;
        say!("removing left hemisphere labels");
        return Ok(0);
    }
    if ieq(g, "PRIOR") {
        need!(N);
        o.prior_factor = f(1);
        say!("using Gibbs prior factor = {}", cf("%2.3f", o.prior_factor));
        return Ok(1);
    }
    if ieq(g, "NOCEREBELLUM") {
        o.remove_cerebellum = true;
        say!("removing cerebellum from atlas");
        return Ok(0);
    }
    if ieq(g, "nowmsa") {
        o.nowmsa = true;
        say!("disabling WMSA labels");
        return Ok(0);
    }
    for (name, what) in [
        ("insert-from-seg", "-insert-from-seg"),
        ("sa-insert-from-seg", "-sa-insert-from-seg"),
        ("cblum-from-seg", "-cblum-from-seg"),
        ("sa-cblum-from-seg", "-sa-cblum-from-seg"),
        ("insert-wm-bet-putctx", "-insert-wm-bet-putctx"),
        ("sa-insert-wm-bet-putctx", "-sa-insert-wm-bet-putctx"),
        ("sa-aqueduct", "-sa-aqueduct"),
        ("VENT-FIX", "-vent-fix"),
        ("SA-VENT-FIX", "-sa-vent-fix"),
    ] {
        if ieq(g, name) {
            return Err(not_ported(g, r, what));
        }
    }
    if ieq(g, "fcd") {
        say!("checking for focal cortical dysplasias");
        o.waiting.push("-fcd");
        return Ok(0);
    }
    if ieq(g, "read_intensities") || ieq(g, "ri") {
        need!(S);
        o.read_intensity_fname.push(val(1));
        say!("reading intensity scaling from {}", val(1));
        if o.read_intensity_fname.len() > MAX_READS {
            return Err(error_exit(
                g,
                r,
                ERROR_UNSUPPORTED,
                &format!("{NAME}: too many intensity files specified (max {MAX_READS})"),
            ));
        }
        return Ok(1);
    }
    if ieq(g, "WM") {
        need!(S);
        say!("inserting white matter segmentation from {}", val(1));
        o.waiting.push("-wm");
        return Ok(1);
    }
    if ieq(g, "SURF") {
        need!(S, S);
        say!("using surfaces ?h.{} in directory {}", val(2), val(1));
        return Ok(2);
    }
    if ieq(g, "SD") {
        need!(N);
        o.subjects_dir = Some(val(1));
        return Ok(1);
    }
    if ieq(g, "rusage") {
        need!(S);
        o.rusage_file = Some(val(1));
        return Ok(1);
    }
    if ieq(g, "-HELP") || ieq(g, "-USAGE") {
        return Err(usage_exit(g, r, 0));
    }
    if ieq(g, "histo-norm") {
        say!("using prior subject histograms for initial GCA renormalization");
        o.renorm_with_histos = true;
        return Ok(0);
    }
    if ieq(g, "SAVE_GCA") {
        need!(S);
        o.save_gca_fname = Some(val(1));
        say!("saving renormalized gca to {}", val(1));
        return Ok(1);
    }
    if ieq(g, "RELABEL_UNLIKELY") {
        need!(N, N);
        o.reclassify_unlikely = true;
        o.unlikely_wsize = i(1);
        o.unlikely_prior_thresh = f(2);
        say!(
            "relabeling unlikely voxels with window_size = {} and prior threshold {}",
            o.unlikely_wsize,
            cf("%2.2f", o.unlikely_prior_thresh)
        );
        return Ok(2);
    }
    if ieq(g, "CONFORM") {
        o.conform = true;
        say!("resampling input volume(s) to be 256^3 and 1mm^3");
        return Ok(0);
    }
    if ieq(g, "WMSA") {
        say!("relabeling wm and wmsa in postprocessing");
        o.waiting.push("-wmsa");
        return Ok(0);
    }
    if ieq(g, "NORMPD") {
        say!("normalizing PD image (2nd input) to GCA means[1]");
        o.waiting.push("-normpd");
        return Ok(0);
    }
    if ieq(g, "bigventricles") {
        say!("handling expanded ventricles...");
        o.waiting.push("-bigventricles");
        return Ok(0);
    }
    if ieq(g, "nobigventricles") {
        o.waiting.retain(|w| *w != "-bigventricles");
        say!("not handling expanded ventricles...");
        return Ok(0);
    }
    if ieq(g, "write_probs") {
        need!(S);
        o.snapshots.write_probs = Some(val(1));
        say!("writing label probabilities to {}", val(1));
        o.waiting.push("-write_probs");
        return Ok(1);
    }
    if ieq(g, "write_likelihood") {
        need!(S);
        say!("writing image likelihoods unders labeling to {}", val(1));
        o.waiting.push("-write_likelihood");
        return Ok(1);
    }
    if ieq(g, "wmsa_probs") {
        need!(S);
        say!("Writing WMSA probabilities to file {}", val(1));
        o.waiting.push("-wmsa_probs");
        return Ok(1);
    }
    if ieq(g, "TL") {
        need!(S);
        say!("using gca {} to label thin temporal lobe...", val(1));
        o.waiting.push("-tl");
        return Ok(1);
    }
    if ieq(g, "DEBUG_VOXEL") {
        need!(N, N, N);
        (o.ggca.x, o.ggca.y, o.ggca.z) = (i(1), i(2), i(3));
        say!("debugging voxel ({}, {}, {})", o.ggca.x, o.ggca.y, o.ggca.z);
        o.waiting.push("-debug_voxel");
        return Ok(3);
    }
    if ieq(g, "DEBUG_NODE") {
        need!(N, N, N);
        (g.gx, g.gy, g.gz) = (i(1), i(2), i(3));
        say!("debugging node ({}, {}, {})", g.gx, g.gy, g.gz);
        return Ok(3);
    }
    if ieq(g, "DEBUG_PRIOR") {
        need!(N, N, N);
        // gca.cpp's Gxp, Gyp, Gzp: breakpoints only
        say!("debugging prior ({}, {}, {})", i(1), i(2), i(3));
        return Ok(3);
    }
    if ieq(g, "DEBUG_LABEL") {
        need!(N);
        o.ggca.label = i(1);
        say!("debugging label {}", o.ggca.label);
        return Ok(1);
    }
    if ieq(g, "DEBUG") {
        g.gdiag = DIAG_WRITE | DIAG_VERBOSE;
        o.waiting.push("-debug");
        return Ok(0);
    }
    if ieq(g, "TR") {
        need!(N);
        o.tr = f(1);
        say!("using TR={} msec", cf("%2.1f", o.tr));
        return Ok(1);
    }
    if ieq(g, "expand") {
        say!("expanding ventricles in postprocessing...");
        o.waiting.push("-expand");
        return Ok(0);
    }
    if ieq(g, "EXAMPLE") {
        need!(S, S);
        o.example = Some((val(1), val(2)));
        say!(
            "using {} and {} as example T1 and segmentations respectively.",
            val(1),
            val(2)
        );
        return Ok(2);
    }
    if ieq(g, "TE") {
        need!(N);
        o.te = f(1);
        say!("using TE={} msec", cf("%2.1f", o.te));
        return Ok(1);
    }
    if ieq(g, "ALPHA") {
        need!(N);
        let pi2 = sse::mul64(2.0, std::f64::consts::PI);
        o.alpha = sse::div64(sse::mul64(pi2, f(1)), 360.0);
        say!(
            "using alpha={} degrees",
            cf("%2.0f", sse::div64(sse::mul64(360.0, o.alpha), pi2))
        );
        return Ok(1);
    }
    if ieq(g, "PTHRESH") {
        need!(N);
        // `pthresh` is read by nothing
        say!(
            "using p threshold {} for adaptive renormalization",
            cf("%2.2f", f64::from(f(1) as f32))
        );
        return Ok(1);
    }
    if ieq(g, "NITER") {
        need!(N);
        // `mle_niter`: GCAmaxLikelihoodBorders is switched off in the source
        say!("applying max likelihood for {} iterations...", i(1));
        return Ok(1);
    }
    if ieq(g, "NOVAR") {
        o.novar = true;
        say!("not using variance in classification");
        return Ok(0);
    }
    if ieq(g, "GSMOOTH") {
        need!(N);
        o.gsmooth_sigma = f(1) as f32;
        say!(
            "smoothing atlas with a Gaussian with sigma = {} mm",
            cf("%2.2f", f64::from(o.gsmooth_sigma))
        );
        return Ok(1);
    }
    if ieq(g, "LSCALE") {
        need!(N, N);
        let l = i(1);
        let n = MAX_CMA_LABELS as usize;
        let Some(l) = usize::try_from(l).ok().filter(|&l| l < n) else {
            return Err(error_exit(
                g,
                r,
                ERROR_BADPARM,
                &format!(
                    "{NAME}: -lscale: label {l} is outside 0 to {} (FreeSurfer writes outside its table)",
                    n - 1
                ),
            ));
        };
        let t = o.label_scales.get_or_insert_with(|| vec![0.0; n]);
        t[l] = f(2) as f32;
        say!(
            "scaling label {} by {}",
            cma_label_to_name(l as i32),
            cf("%2.2f", f64::from(t[l]))
        );
        for s in t.iter_mut() {
            if fz(f64::from(*s)) {
                *s = 1.0;
            }
        }
        return Ok(2);
    }
    if ieq(g, "REGULARIZE") {
        need!(N);
        o.regularize = f(1) as f32;
        say!(
            "regularizing covariance to be {} Cclass + {} Cpooled",
            cf("%2.2f", f64::from(sse::sub(1.0, o.regularize))),
            cf("%2.2f", f64::from(o.regularize))
        );
        return Ok(1);
    }
    if ieq(g, "REGULARIZE_MEAN") {
        need!(N);
        o.regularize_mean = f(1) as f32;
        say!(
            "regularizing means to be {} u(global) + {} u(r)",
            cf("%2.2f", f64::from(o.regularize_mean)),
            cf("%2.2f", f64::from(sse::sub(1.0, o.regularize_mean)))
        );
        return Ok(1);
    }
    if ieq(g, "align-cross-sequence") || ieq(g, "align") || ieq(g, "align-after") {
        o.regularize = 0.5;
        o.regularize_mean = 0.5;
        o.avgs = 2;
        o.renormalize_align = true;
        say!("renormalizing sequences with structure alignment, equivalent to:");
        say!(
            "\t-renormalize\n\t-renormalize_mean {}\n\t-regularize {}",
            cf("%2.3f", f64::from(o.regularize_mean)),
            cf("%2.3f", f64::from(o.regularize))
        );
        return Ok(0);
    }
    if ieq(g, "no_old_renormalize") {
        // already so
        return Ok(0);
    }
    let new = ieq(g, "cross-sequence-new") || ieq(g, "cross_sequence-new");
    if new || ieq(g, "cross-sequence") || ieq(g, "cross_sequence") {
        if new {
            o.renormalize_new = true;
        }
        o.regularize = 0.5;
        o.renormalize_iter = 1;
        o.renormalize_wsize = 9;
        o.avgs = 2;
        say!("labeling across sequences, equivalent to:");
        say!(
            "\t-renormalize {} {}\n\t-a {}\n\t-regularize {}",
            o.renormalize_iter,
            o.renormalize_wsize,
            o.avgs,
            cf("%2.3f", f64::from(o.regularize))
        );
        return Ok(0);
    }
    if ieq(g, "nohippo") {
        o.hippocampus = false;
        say!("disabling auto-editting of hippocampus");
        return Ok(0);
    }
    if ieq(g, "FWM") {
        need!(S);
        say!("inserting fixed white matter segmentation from {}", val(1));
        o.waiting.push("-fwm");
        return Ok(1);
    }
    if ieq(g, "MRI") {
        need!(S);
        o.mri_fname = Some(val(1));
        say!("building most likely MR volume and writing to {}", val(1));
        return Ok(1);
    }
    if ieq(g, "HEQ") {
        need!(S);
        o.heq_fname = Some(val(1));
        say!(
            "reading template for histogram equalization from {}",
            val(1)
        );
        return Ok(1);
    }
    if option == "RENORM" || ieq(g, "RENORMALIZE") {
        need!(S);
        o.renormalization_fname = Some(val(1));
        say!(
            "renormalizing using predicted intensity values in {}",
            val(1)
        );
        return Ok(1);
    }
    if ieq(g, "WRITE_RENORM") {
        need!(S);
        o.write_renorm_fname = Some(val(1));
        say!("writing renormalized GCA to in {}", val(1));
        return Ok(1);
    }
    if ieq(g, "READ_RENORM") {
        need!(S);
        o.read_renorm_fname = Some(val(1));
        say!("reading renormalized GCA from {}", val(1));
        return Ok(1);
    }
    if ieq(g, "FLASH") {
        o.map_to_flash = true;
        say!("using FLASH forward model to predict intensity values...");
        return Ok(0);
    }
    if ieq(g, "FLASH_PARMS") {
        need!(S);
        o.tissue_parms_fname = Some(val(1));
        say!(
            "using FLASH forward model and tissue parms in {} to predict intensity values...",
            val(1)
        );
        return Ok(1);
    }
    if ieq(g, "renormalize_iter") {
        need!(N, N);
        o.renormalize_wsize = i(1);
        o.renormalize_iter = i(2);
        say!(
            "renormalizing class means {} times after initial labeling using {} window size",
            o.renormalize_iter,
            o.renormalize_wsize
        );
        return Ok(2);
    }
    match option.bytes().next().unwrap_or(0).to_ascii_uppercase() {
        b'V' => {
            need!(N);
            g.gdiag_no = i(1);
            Ok(1)
        }
        b'L' => {
            need!(S, S);
            o.read_fname = Some(val(1));
            o.reg_fname = Some(val(2));
            Ok(2)
        }
        b'R' => {
            need!(S);
            o.read_fname = Some(val(1));
            say!("reading previously labeled volume from {}", val(1));
            Ok(1)
        }
        b'H' => {
            o.histo_norm = true;
            say!("using GCA to histogram normalize input image...");
            Ok(0)
        }
        b'A' => {
            need!(N);
            o.avgs = i(1);
            let _ = writeln!(
                r.err,
                "applying mean filter {} times to conditional densities...",
                o.avgs
            );
            Ok(1)
        }
        b'W' => {
            need!(N, S);
            o.snapshots.write_iterations = i(1);
            o.snapshots.write_fname = Some(val(2));
            say!(
                "writing out snapshots of gibbs process every {} iterations to {}",
                o.snapshots.write_iterations,
                val(2)
            );
            Ok(2)
        }
        b'M' => {
            need!(S);
            o.mask_volume_fname = Some(val(1));
            say!("using {} to mask final labeling...", val(1));
            Ok(1)
        }
        b'E' => {
            need!(N);
            if i(1) != 0 {
                o.waiting.push("-e");
            } else {
                o.waiting.retain(|w| *w != "-e");
            }
            Ok(1)
        }
        b'N' => {
            need!(N);
            o.max_iter = i(1);
            say!("setting max iterations to {}...", o.max_iter);
            Ok(1)
        }
        b'F' => {
            o.waiting.push("-f");
            Ok(0)
        }
        b'?' | b'U' => Err(usage_exit(g, r, 0)),
        _ => {
            let _ = r.out.flush();
            let _ = writeln!(r.err, "unknown option {arg}");
            Err(Fatal::Exit(1))
        }
    }
}

/// `MRIread(name)`; `<program>: could not read <what> <name>` and `ERROR_NOFILE` without one.
fn read(g: &mut Globals, r: &mut Run, what: &str, name: &str) -> Result<Mri, Fatal> {
    match mri_read_volume(g, r.out, r.err, r.env, r.dir, name)? {
        Some(m) => Ok(m),
        None => Err(error_exit(
            g,
            r,
            ERROR_NOFILE,
            &format!("{NAME}: could not read {what} {name}"),
        )),
    }
}

/// `MRIwrite(mri, name)`'s code.
fn write(g: &mut Globals, r: &mut Run, m: &mut Mri, name: &str) -> Result<i32, Fatal> {
    mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        m,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )
}

/// `mri_ca_label`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    g.progname = NAME.to_owned();
    // getAllInfo's line: the command line kept in the output
    let cmdline = get_all_info(g, r.env, &argv, NAME);
    let (nargs, argv) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let uts = system::uname(r.env);
    let (sysname, node, machine) = match &uts {
        Some(u) => (u.sysname.as_str(), u.nodename.as_str(), u.machine.as_str()),
        None => ("", "", ""),
    };
    let sd = r
        .env
        .get("SUBJECTS_DIR")
        .map_or("(null)".to_owned(), |v| v.to_string_lossy().into_owned());
    let cwd = system::cwd(r.dir).unwrap_or_default();
    let _ = write!(
        r.out,
        "sysname  {sysname}\nhostname {node}\nmachine  {machine}\n\nsetenv SUBJECTS_DIR {sd}\ncd {cwd}\n{}\n\n",
        argv2cmdline(&argv)
    );
    let _ = r.out.flush();
    larmorx_freesurfer_core::random::set_random_seed(g, -1);
    diag_init(g, r.env, r.out);
    let start = Timer::new();
    let mut o = Options::new();
    let mut argc = argv.len() as isize;
    let mut at = 1usize;
    while argc > 1 && argv.get(at).is_some_and(|a| a.starts_with('-')) {
        let nargs = get_option(g, r, &mut o, &argv[at..])?;
        argc -= nargs as isize + 1;
        at += nargs + 1;
    }
    // -sd: setenv("SUBJECTS_DIR", ..)
    let env_sd;
    let env: &Environment = match &o.subjects_dir {
        Some(sd) => {
            let mut e = r.env.clone();
            e.set("SUBJECTS_DIR", sd);
            env_sd = e;
            &env_sd
        }
        None => r.env,
    };
    let r = &mut Run {
        out: &mut *r.out,
        err: &mut *r.err,
        env,
        dir: r.dir,
        threads: r.threads,
    };
    let n_omp_threads = omp_threads(&o, r);
    g.threads = n_omp_threads;
    let _ = write!(
        r.out,
        "\n== Number of threads available to for OpenMP = {n_omp_threads} == \n"
    );
    if r.env.get("BUILD_GCA_HISTO").is_some() {
        return Err(not_ported(g, r, "BUILD_GCA_HISTO"));
    }
    if argc < 5 {
        return Err(usage_exit(g, r, 1));
    }
    let ninputs = (argc - 4) as usize;
    let xform_fname = argv[at + ninputs].clone();
    let gca_fname = argv[at + ninputs + 1].clone();
    let out_fname = argv[at + ninputs + 2].clone();
    let _ = writeln!(r.out, "reading {ninputs} input volumes");
    let _ = writeln!(r.out, "reading classifier array from {gca_fname}");
    let _ = r.out.flush();
    let Some(mut gca) = gca_read(g, r.out, r.err, r.dir, &gca_fname)? else {
        return Err(error_exit(
            g,
            r,
            ERROR_NOFILE,
            &format!("{NAME}: could not read classifier array from {gca_fname}"),
        ));
    };
    if let Some(what) = o.waiting.first() {
        return Err(not_ported(g, r, what));
    }
    if r.env.get("USE_PARTIAL_VOLUME_STUFF").is_some() {
        return Err(not_ported(g, r, "USE_PARTIAL_VOLUME_STUFF"));
    }
    edit_atlas(g, r, &o, &mut gca)?;
    let mut extra = 0usize;
    for flag in [0x2, 0x4, 0x8] {
        if gca.flags & flag != 0 {
            extra += ninputs;
        }
    }
    if gca.ninputs != (ninputs + extra) as i32
        && !o.map_to_flash
        && gca.gtype != GCA_FLASH
        && gca.gtype != GCA_PARAM
    {
        return Err(error_exit(
            g,
            r,
            ERROR_BADPARM,
            &format!(
                "{NAME}: gca requires {} inputs, {ninputs} specified on command line",
                gca.ninputs
            ),
        ));
    }
    if o.avgs != 0 {
        gca_mean_filter_conditional_densities(g, &mut gca, o.avgs as f32);
    }
    let (mut mri_inputs, [trs, fas, tes]) =
        read_inputs(g, r, &o, &argv[at..at + ninputs], ninputs + extra)?;
    mri_add_command_line(g, r.err, &mut mri_inputs, cmdline.as_bytes());
    let _ = r.out.flush();
    if let Some((t1_name, seg_name)) = &o.example {
        let mut seg = read(g, r, "example segmentation from", seg_name)?;
        let t1 = read(g, r, "example T1 from", t1_name)?;
        let _ = writeln!(
            r.out,
            "scaling atlas intensities using specified examples..."
        );
        mri_erase_border_planes(g, r.err, &mut seg, 1)?;
        gca_renormalize_to_example(g, r.out, r.err, &mut gca, &seg, &t1, o.ggca.label)?;
    }
    let libm = Libm::quiet(g.mode());
    if let Some(fname) = &o.tissue_parms_fname {
        gca_renormalize_to_flash(
            g,
            r.out,
            r.err,
            r.dir,
            &libm,
            &mut gca,
            fname,
            &mri_inputs,
            o.ggca.label,
        )?;
    }
    if let Some(fname) = &o.mri_fname {
        gca_build_most_likely_volume(g, r.out, r.err, &gca, &mut mri_inputs)?;
        write(g, r, &mut mri_inputs, fname)?;
        return Err(Fatal::Exit(0));
    }
    if let Some(scales) = &o.label_scales {
        let offsets = vec![0f32; scales.len()];
        gca_apply_renormalization(g, r.out, r.err, &mut gca, scales, &offsets, 0, o.ggca.label);
    }
    let _ = r.out.flush();
    map_to_inputs(
        g,
        r,
        &o,
        &mut gca,
        &mut mri_inputs,
        ninputs,
        [&trs, &fas, &tes],
    )?;
    if gca.flags & GCA_GRAD != 0 {
        return Err(not_ported(g, r, "an atlas with gradient inputs"));
    }
    if o.novar {
        gca_regularize_covariance(g, r.out, r.err, &mut gca, 1.0)?;
    }
    if o.regularize > 0.0 {
        gca_regularize_covariance(g, r.out, r.err, &mut gca, o.regularize)?;
    }
    let mut transform = read_transform(g, r, &xform_fname, &mri_inputs)?;
    if let Some(fname) = &o.renormalization_fname {
        let (labels, intensities) = read_renormalization(g, r, fname, "")?;
        gca_renormalize_intensities(
            g,
            r.out,
            r.err,
            &mut gca,
            &labels,
            &intensities,
            o.ggca.label,
        )?;
    }
    if !o.read_intensity_fname.is_empty() {
        let n = MAX_CMA_LABELS as usize;
        let (mut scales, mut offsets) = (vec![0f32; n], vec![0f32; n]);
        for fname in &o.read_intensity_fname {
            let _ = writeln!(r.out, "reading label scales and offsets from {fname}");
            let (s, f) = read_label_intensities(g, r, fname)?;
            for l in 0..n {
                scales[l] = sse::add(scales[l], s[l]);
                offsets[l] = sse::add(offsets[l], f[l]);
            }
        }
        let nreads = o.read_intensity_fname.len() as f32;
        for v in scales.iter_mut().chain(offsets.iter_mut()) {
            *v = sse::div(*v, nreads);
        }
        gca_apply_renormalization(
            g,
            r.out,
            r.err,
            &mut gca,
            &scales,
            &offsets,
            0,
            o.ggca.label,
        );
    }
    if let Some(fname) = &o.heq_fname {
        let eq = read(g, r, "histogram equalization volume", fname)?;
        mri_histo_equalize(g, r.out, r.err, Pair::Same(&mut mri_inputs), &eq, 30, 170)?;
    }
    let _ = r.out.flush();
    gca_fix_singular_covariance_matrices(g, r.out, r.err, &mut gca)?;
    if o.renorm_with_histos {
        gca_map_renormalize_with_histograms(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &mut gca,
            &mri_inputs,
            Some("ca_label"),
        )?;
    }
    let mut labeled = label_volume(g, r, &o, &mut gca, &mri_inputs, &mut transform, &out_fname)?;
    // the colour table of the atlas, else the default one
    labeled.ct = match gca.ct.clone() {
        Some(ct) => Some(ct),
        None => ctab_read_default(g, r.env, r.out, r.err, r.dir),
    };
    let _ = writeln!(r.out, "writing labeled volume to {out_fname}");
    if write(g, r, &mut labeled, &out_fname)? != NO_ERROR {
        let code = g.gerror;
        return Err(error_exit(
            g,
            r,
            code,
            &format!("{NAME}: MRIwrite({out_fname}) failed"),
        ));
    }
    print_rusage("mri_ca_label ", r.out);
    if let Some(f) = &o.rusage_file {
        write_rusage(r.dir, "", f);
    }
    let msec = start.milliseconds();
    let seconds = nint(g, f64::from(sse::div(msec as f32, 1000.0)));
    let _ = writeln!(
        r.out,
        "mri_ca_label took {} minutes and {} seconds.\nmri_ca_label done",
        seconds / 60,
        seconds % 60
    );
    let _ = r.out.flush();
    Ok(())
}

/// The atlas as `-lh`, `-rh`, `-nocerebellum`, `-nowmsa` and `-gsmooth` change it.
fn edit_atlas(g: &mut Globals, r: &mut Run, o: &Options, gca: &mut Gca) -> Result<(), Fatal> {
    if o.remove_lh {
        gca_remove_hemi(g, gca, true)?;
    }
    if o.remove_rh {
        gca_remove_hemi(g, gca, false)?;
    }
    if o.remove_cerebellum {
        for l in [
            Brain_Stem,
            Left_Cerebellum_Cortex,
            Left_Cerebellum_White_Matter,
            Right_Cerebellum_White_Matter,
            Right_Cerebellum_Cortex,
        ] {
            gca_remove_label(gca, l);
        }
    }
    if o.nowmsa {
        super::wmsa::gca_remove_wmsa(gca);
    }
    if o.gsmooth_sigma > 0.0 {
        *gca = larmorx_freesurfer_gca::gca_smooth::gca_smooth(
            g,
            r.out,
            r.err,
            gca,
            f64::from(o.gsmooth_sigma),
        )?;
    }
    Ok(())
}

/// The inputs, one frame each, in a volume of the first one's geometry and type with `nframes`
/// frames, and each one's TR, flip angle and TE (after `-tr`, `-alpha` and `-te`).
fn read_inputs(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    names: &[String],
    nframes: usize,
) -> Result<(Mri, [Vec<f64>; 3]), Fatal> {
    let mut parms = [Vec::new(), Vec::new(), Vec::new()];
    let mut inputs: Option<Mri> = None;
    for (input, name) in names.iter().enumerate() {
        let _ = writeln!(r.out, "reading input volume from {name}");
        let _ = r.out.flush();
        let mut tmp = read(g, r, "input MR volume from", name)?;
        if o.alpha > 0.0 {
            tmp.flip_angle = o.alpha;
        }
        if o.tr > 0.0 {
            tmp.tr = o.tr as f32;
        }
        if o.te > 0.0 {
            tmp.te = o.te as f32;
        }
        parms[0].push(f64::from(tmp.tr));
        parms[1].push(tmp.flip_angle);
        parms[2].push(f64::from(tmp.te));
        if o.conform {
            tmp = match mri_conform(g, r.out, r.err, r.env, &tmp)? {
                Some(m) => m,
                None => return Err(Fatal::Exit(SEGFAULT)),
            };
        }
        if input == 0 {
            let v = &tmp.vg;
            let (w, h, d) = (v.width, v.height, v.depth);
            let mut m = mri_alloc_sequence(g, r.out, r.err, w, h, d, tmp.mtype, nframes as i32)?;
            mri_copy_header(g, r.out, r.err, &tmp, Some(&mut m))?;
            inputs = Some(m);
        }
        let dst = inputs.as_mut().expect("allocated with the first input");
        mri_copy_frame(g, r.out, r.err, Pair::Given(&tmp, dst), 0, input as i32)?;
    }
    Ok((inputs.expect("at least one input"), parms))
}

/// A FLASH or parameter atlas mapped to the inputs' TR, flip angle and TE (`-flash`), and the inputs
/// scaled to the atlas's histograms (those atlases, `-h`).
fn map_to_inputs(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    gca: &mut Gca,
    mri_inputs: &mut Mri,
    ninputs: usize,
    [trs, fas, tes]: [&[f64]; 3],
) -> Result<(), Fatal> {
    let libm = Libm::quiet(g.mode());
    if gca.gtype == GCA_FLASH {
        let nf = mri_inputs.nframes.max(0) as usize;
        let other = |a: &[f64], b: &[f64]| {
            (0..nf)
                .any(|n| !fz(a.get(n).copied().unwrap_or(0.0) - b.get(n).copied().unwrap_or(0.0)))
        };
        if gca.ninputs != mri_inputs.nframes
            || other(&gca.trs, trs)
            || other(&gca.fas, fas)
            || other(&gca.tes, tes)
        {
            let _ = writeln!(
                r.out,
                "mapping {}-dimensional flash atlas into {ninputs}-dimensional input space",
                gca.ninputs
            );
            *gca = gca_create_flash_gca_from_flash_gca(
                g,
                r.out,
                r.err,
                &libm,
                gca,
                trs,
                fas,
                tes,
                o.ggca.label,
            )?;
        }
        if o.novar {
            gca_regularize_covariance(g, r.out, r.err, gca, 1.0)?;
        }
        gca_histo_scale_image_intensities(g, r.out, r.err, r.env, r.dir, gca, mri_inputs, true)?;
    }
    if o.map_to_flash || gca.gtype == GCA_PARAM {
        if o.novar {
            gca_regularize_covariance(g, r.out, r.err, gca, 1.0)?;
        }
        *gca = gca_create_flash_gca_from_parameter_gca(
            g,
            r.out,
            r.err,
            &libm,
            gca,
            trs,
            fas,
            tes,
            GCA_DEFAULT_NOISE_PARAMETER,
            o.ggca.label,
        )?;
        gca_histo_scale_image_intensities(g, r.out, r.err, r.env, r.dir, gca, mri_inputs, true)?;
    } else if o.histo_norm {
        gca_histo_scale_image_intensities(g, r.out, r.err, r.env, r.dir, gca, mri_inputs, true)?;
    }
    Ok(())
}

/// The transform read and inverted on the inputs' grid (`none`: the identity voxel transform).
fn read_transform(
    g: &mut Globals,
    r: &mut Run,
    fname: &str,
    mri_inputs: &Mri,
) -> Result<Transform, Fatal> {
    if stricmp(g, fname, "none") == 0 {
        return match transform_alloc(g, r.out, r.err, LINEAR_VOX_TO_VOX, None)? {
            Some(t) => Ok(t),
            None => Err(Fatal::Exit(1)),
        };
    }
    let _ = writeln!(r.out, "reading transform from {fname}");
    let Some(mut t) = transform_read(g, r.out, r.err, r.env, r.dir, fname)? else {
        return Err(error_exit(
            g,
            r,
            ERROR_NOFILE,
            &format!("{fname}: could not open transform"),
        ));
    };
    if transform_file_name_type(g, fname.as_bytes()) == MORPH_3D_TYPE && t.is_morph() {
        let _ = r.out.write_all(b"Atlas used for the 3D morph was ");
        let _ = r.out.write_all(t.gcam().atlas.fname.c_bytes());
        let _ = r.out.write_all(b"\n");
    }
    transform_invert(g, r.out, r.err, r.env, r.dir, &mut t, Some(mri_inputs))?;
    Ok(t)
}

/// The labelling itself: a segmentation given (`-r`) made consistent with its neighbours, or a new
/// one: `GCAlabel`, the renormalization and the second labelling, `-relabel_unlikely`,
/// `preprocess`, the Gibbs passes; then the mask (`-m`) and, for a new one, the topology rule.
fn label_volume(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    gca: &mut Gca,
    mri_inputs: &Mri,
    transform: &mut Transform,
    out_fname: &str,
) -> Result<Mri, Fatal> {
    macro_rules! io {
        () => {
            Io {
                g: &mut *g,
                out: &mut *r.out,
                err: &mut *r.err,
            }
        };
    }
    let place = Place {
        env: r.env,
        dir: r.dir,
    };
    let snap = &o.snapshots;
    let map = VoxelMap::new(&mut io!(), r.env, gca, transform, mri_inputs)?;
    let vals = Values::new(&mut io!(), mri_inputs, gca.ninputs)?;
    let mut mri;
    let mut labs;
    if let (Some(fname), None) = (&o.read_fname, &o.reg_fname) {
        mri = read(g, r, "segmentation from", fname)?;
        labs = Labels::load(&mut io!(), &mri)?;
        if labs.ext != map.ext {
            return Err(not_ported(
                g,
                r,
                "-r with a segmentation of another size than the input",
            ));
        }
        if o.regularize_mean > 0.0 {
            gca_regularize_conditional_densities(g, gca, o.regularize_mean);
        }
        let lab = Labeler::new(&mut io!(), gca, &map, &vals)?;
        lab.reclassify_using_gibbs_priors(
            &mut io!(),
            place,
            mri_inputs,
            &mut mri,
            &mut labs,
            o.max_iter,
            None,
            o.prior_factor,
            o.prior_factor,
            snap,
        )?;
    } else {
        if o.reg_fname.is_some() {
            return Err(error_exit(
                g,
                r,
                ERROR_BADPARM,
                &format!(
                    "{NAME} ERROR: the -l option is currently not supported. Debugging and testing needed.\n"
                ),
            ));
        }
        let _ = writeln!(r.out, "labeling volume...");
        let e = map.ext;
        mri = mri_alloc(g, r.out, r.err, e.w, e.h, e.d, MRI_INT)?;
        mri_copy_header(g, r.out, r.err, mri_inputs, Some(&mut mri))?;
        labs = Labels::load(&mut io!(), &mri)?;
        Labeler::new(&mut io!(), gca, &map, &vals)?.label(&mut io!(), &mut labs)?;
        let independent = labs.clone();
        if snap.write_iterations != 0 {
            let fname = format!("{}_pre.mgz", snap.name());
            write_snapshot(&mut io!(), place, &labs, &mut mri, &fname)?;
        }
        if o.renormalize_align {
            renormalize_align(g, r, o, gca, mri_inputs, transform, out_fname)?;
            let lab = Labeler::new(&mut io!(), gca, &map, &vals)?;
            lab.label(&mut io!(), &mut labs)?;
            if o.reclassify_unlikely {
                let mut post = Posteriors::new(e);
                gca_relabel_unlikely(
                    &mut io!(),
                    place,
                    &lab,
                    &mut post,
                    &mut labs,
                    Some(&independent),
                    o.unlikely_prior_thresh,
                    (o.unlikely_wsize - 1) / 2,
                    o.ggca,
                )?;
            }
            // GCAmarkImpossible and fix_putamen (its threshold is below 0: it returns at once)
            // change nothing; the marks are written with DIAG_WRITE only (-debug)
            if lab.marks_read_no_statistics(&labs) {
                g.notices.add(
                    &FS_1425,
                    format!("{NAME}: -align with an atlas without neighbour statistics: FreeSurfer reads them through a null pointer in a step whose result nothing uses"),
                );
                if g.notices.reproduce() {
                    return Err(Fatal::Exit(SEGFAULT));
                }
            }
        } else if o.renormalize_iter > 0 {
            if o.renormalize_new {
                gca_map_renormalize_by_class(
                    g, r.out, r.err, r.env, r.dir, gca, mri_inputs, transform,
                )?;
            } else {
                let p2t;
                let pts = if transform.is_morph() {
                    p2t = prior_to_template_matrix(g, r.out, r.err, gca)?;
                    PriorToSource::Morph {
                        gcam: transform.gcam(),
                        p2t: &p2t,
                    }
                } else {
                    PriorToSource::Rows(prior_to_source_rows(
                        g,
                        r.out,
                        r.err,
                        gca,
                        transform,
                        "GCAmapRenormalize",
                    )?)
                };
                gca_map_renormalize(g, r.out, r.err, r.dir, gca, mri_inputs, &pts)?;
            }
            save_gca(g, r, o, gca);
            let _ = writeln!(r.out, "relabeling volume...");
            if o.regularize_mean > 0.0 {
                gca_regularize_conditional_densities(g, gca, o.regularize_mean);
            }
            Labeler::new(&mut io!(), gca, &map, &vals)?.label(&mut io!(), &mut labs)?;
        } else if o.regularize_mean > 0.0 {
            gca_regularize_conditional_densities(g, gca, o.regularize_mean);
        }
        let lab = Labeler::new(&mut io!(), gca, &map, &vals)?;
        // preprocess()
        lab.relabel_cortical_gray_and_white(&mut io!(), &mut labs)?;
        if snap.write_iterations != 0 {
            let fname = format!("{}_cortex.mgz", snap.name());
            write_snapshot(&mut io!(), place, &labs, &mut mri, &fname)?;
        }
        if o.hippocampus {
            edit_hippocampus(&mut io!(), &lab, &mut labs, o.ggca)?;
            edit_amygdala(&mut io!(), &lab, &mut labs, o.ggca)?;
        }
        if let Some(fname) = &o.pre_gibbs_file {
            let _ = writeln!(r.out, "Saving pre-gibbs to {fname}");
            labs.store(&mut io!(), &mut mri)?;
            if write(g, r, &mut mri, fname)? != NO_ERROR {
                return Err(Fatal::Exit(1));
            }
        }
        if !o.no_gibbs {
            let _ = writeln!(r.out, "Reclassifying using Gibbs Priors");
            lab.reclassify_using_gibbs_priors(
                &mut io!(),
                place,
                mri_inputs,
                &mut mri,
                &mut labs,
                o.max_iter,
                None,
                o.prior_factor,
                o.prior_factor,
                snap,
            )?;
            if o.reclassify_unlikely {
                let mut post = Posteriors::new(e);
                for w in (1..=(o.unlikely_wsize - 1) / 2).rev() {
                    gca_relabel_unlikely(
                        &mut io!(),
                        place,
                        &lab,
                        &mut post,
                        &mut labs,
                        Some(&independent),
                        o.unlikely_prior_thresh,
                        w,
                        o.ggca,
                    )?;
                    if snap.write_iterations != 0 {
                        let fname = format!("{}_un.w{w}.mgz", snap.name());
                        write_snapshot(&mut io!(), place, &labs, &mut mri, &fname)?;
                    }
                }
            }
        }
    }
    labs.store(&mut io!(), &mut mri)?;
    if let Some(fname) = &o.mask_volume_fname {
        let _ = writeln!(r.out, "reading volume {fname} for masking...");
        let mask = read(g, r, "mask volume from", fname)?;
        mri_threshold_mask(g, r.out, r.err, Pair::Same(&mut mri), &mask, 1.0, 0.0)?;
        labs = Labels::load(&mut io!(), &mri)?;
    }
    if snap.write_iterations != 0 {
        let fname = format!("{}_post.mgz", snap.name());
        write_snapshot(&mut io!(), place, &labs, &mut mri, &fname)?;
    }
    if o.read_fname.is_none() {
        let lab = Labeler::new(&mut io!(), gca, &map, &vals)?;
        lab.constrain_label_topology(
            &mut io!(),
            mri_inputs,
            &mut mri,
            &mut labs,
            o.vent_topo_dist,
            o.vent_topo_volume_thresh1,
            o.vent_topo_volume_thresh2,
        )?;
    }
    Ok(mri)
}

/// `-save_gca`: the atlas written.
fn save_gca(g: &mut Globals, r: &mut Run, o: &Options, gca: &mut Gca) {
    if let Some(name) = &o.save_gca_fname {
        gca_write(g, r.out, r.err, r.dir, gca, name);
    }
}

/// `-align`'s renormalization: the atlas of `-read_renorm`, or the atlas renormalized twice by
/// structure alignment (the second time so that the histograms overlap; the label intensities'
/// file named after the output) and written by `-write_renorm`; then its means regularized,
/// `-save_gca`, and `-renorm`'s intensities once more.
fn renormalize_align(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    gca: &mut Gca,
    mri_inputs: &Mri,
    transform: &mut Transform,
    out_fname: &str,
) -> Result<(), Fatal> {
    let base = file_name_remove_extension(out_fname);
    let mut log = if g.gdiag & DIAG_WRITE != 0 {
        std::fs::File::create(resolve(r.dir, &format!("{base}.log"))).ok()
    } else {
        None
    };
    if let Some(name) = &o.read_renorm_fname {
        match gca_read(g, r.out, r.err, r.dir, name)? {
            Some(n) => *gca = n,
            // FreeSurfer goes on with a null atlas: a crash
            None => return Err(Fatal::Exit(SEGFAULT)),
        }
    } else {
        let mut how = if transform.is_morph() {
            Alignment::Morph(transform.gcam())
        } else {
            Alignment::Linear(transform)
        };
        let mut fits = gca_compute_renormalization_with_alignment(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            gca,
            mri_inputs,
            how.reborrow(),
            None,
            log.as_mut().map(|f| f as &mut dyn Write),
            Some(&base),
            o.ggca.label,
        )?;
        gca_seq_renormalize_with_alignment(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            gca,
            mri_inputs,
            how,
            None,
            log.as_mut().map(|f| f as &mut dyn Write),
            Some(&base),
            o.ggca.label,
            &mut fits,
        )?;
        if let Some(name) = &o.write_renorm_fname {
            gca_write(g, r.out, r.err, r.dir, gca, name);
        }
    }
    if o.regularize_mean > 0.0 {
        gca_regularize_conditional_densities(g, gca, o.regularize_mean);
    }
    save_gca(g, r, o, gca);
    if let Some(fname) = &o.renormalization_fname {
        let (labels, intensities) = read_renormalization(g, r, fname, "")?;
        gca_renormalize_intensities(g, r.out, r.err, gca, &labels, &intensities, o.ggca.label)?;
    }
    let _ = r.out.flush();
    Ok(())
}
