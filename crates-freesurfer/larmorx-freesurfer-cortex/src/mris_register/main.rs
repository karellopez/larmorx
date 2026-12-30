// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_register`'s program (`mris_register/mris_register.cpp` 1-1416): the entry point [`run`]
//! (registered as `mris_register` in the crate's `PROGRAMS`), [`main`] and the options
//! ([`get_option`]).
//!
//! `mris_register [options] <surface> <average surface> <registered surface>`: the sphere of a
//! hemisphere (recon-all: `?h.sphere`), the template's map (a folding atlas, a TIFF image of nine
//! frames) and the output. The surface's own files are read beside it (`?h.sulc`,
//! `?h.smoothwm`, `?h.sphere`). Options are compared without case; the ones a letter stands for
//! after the words; anything else `unknown option <arg>`, status 1.
//!
//! On standard output the folder and the command line, the names of the curvatures used, the
//! version (twice); the surface read, moved (`-rotate`), its curvature read (`-C`); the template
//! read; the surface projected onto the sphere of 100 mm, everted back when most of its faces are
//! negative; the original (`smoothwm`) and canonical (`sphere`) positions read; then fs.deform's
//! [`register`] (several times with `-multi_scale`), the negative faces smoothed away
//! (`-remove_negative 0`: not), the surface written, with `-jacobian` the areas' ratios; the hours
//! it took, `#VMPC# mris_register VmPeak  <kB>` and `FSRUNTIME@ mris_register <hours> hours <n>
//! threads`, status 0.
//!
//! `-1`: the template another subject's sphere, whose curvatures make the map
//! ([`single_template`]); `-annot`: the medial wall left out; `-keep-label`: only the label's
//! vertices kept.
//!
//! `-addframe`, `-overlay`, `-distance`: the registration by several fields instead (fs.deform's
//! [`vector_register`]), twice with `-init`; `-reg`: the surface turned first by a transform's
//! rotation ([`turn_by_registration`]); `-vsmooth`, `-topology`, `-lap`: the integration's other
//! terms and steps.
//!
//! `-L`: labels held in place by a classifier's priors ([`super::held`]).
//!
//! Defects (`larmorx_core::defects`): FS-1581 (`-sigma`'s widths), FS-1582 (the blur's weights),
//! FS-1583 (the search without end), FS-1584 (an option without its value), FS-1585 (names of
//! 1,024 bytes or more), FS-1586 (`-nonmax`), FS-1587 (`-vnum`'s rings), FS-1588 (`-annot` without a
//! colour table), FS-1589 (`-keep-label`'s vertices), FS-1768 (more than 50 fields); the
//! registration's own FS-1760 to FS-1767 and FS-1769; `-L`'s FS-2020 to FS-2022.

use std::io::Write;

use larmorx_core::defects::{FS_1584, FS_1585, FS_1589, FS_1768};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::{atof, atoi, double_to_int_x86, fmt_f, format_double};
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, ERROR_NOMEMORY, Fatal,
};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{file_name_only, file_name_path, get_vm_peak, nint, stricmp};
use larmorx_freesurfer_core::version::{
    argv2cmdline, get_all_info, get_version, handle_version_option,
};
use larmorx_freesurfer_deform::corr::{FieldLabel, IP_USE_MULTIFRAMES};
use larmorx_freesurfer_deform::integrate::IPFLAG_NOSCALE_TOL;
use larmorx_freesurfer_deform::linemin::IPFLAG_PRESERVE_SPHERICAL_POSITIVE_AREA;
use larmorx_freesurfer_deform::parms::{
    INTEGRATE_ADAPTIVE, INTEGRATE_LINE_MINIMIZE, INTEGRATE_LM_SEARCH, INTEGRATE_MOMENTUM,
    IP_NO_RIGID_ALIGN, IP_NO_SULC, IP_USE_CURVATURE, IntegrationParms,
};
use larmorx_freesurfer_deform::register::{
    Angles, FirstPass, IP_USE_INFLATED, register, rip_medial_wall, vector_register,
};
use larmorx_freesurfer_deform::timestep::remove_overlap_with_smoothing;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_mri::lta::REGISTER_DAT;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::basemisc::{
    print_curvature_names, set_curvature_name, set_registration_sigmas,
};
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::field_code::{is_distance_field, return_field_name};
use larmorx_freesurfer_surf::ltamul::lta_multiply;
use larmorx_freesurfer_surf::metric::{NORM_MEAN, NORM_MEDIAN, NORM_NONE};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp::{MrisP, mrisp_read};
use larmorx_freesurfer_surf::mrisp_make::{
    BlurTables, mrisp_alloc, nonmax_suppress, set_frame_val, to_parameterization,
};
use larmorx_freesurfer_surf::props::NORM_MAX;
use larmorx_freesurfer_surf::surfbase::{
    set_inflated_file_name, set_original_file_name, set_sulc_file_name,
};
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, TMP_VERTICES, TMP2_VERTICES};
use larmorx_freesurfer_surf::{
    annot, curvfile, metric, mp, mrisurf, nbhd, positions, project, props, props5, props6, props10,
    readwrite, toprest, valcopy, valfile, vpos,
};
use larmorx_freesurfer_volume::ltaops::lta_change_type;
use larmorx_freesurfer_volume::ltawrite::lta_read;
use larmorx_freesurfer_volume::rotmat::lta_mat2rot_mat;

use super::held::{Held, external, read_held};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_register";

/// `mris_register.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_register.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
pub(super) const SEGFAULT: i32 = 139;
/// The exit status of an abort (`SIGABRT`: the official build's checked copies).
const ABORT: i32 = 134;
/// `STRLEN`.
const STRLEN: usize = 1024;
/// `MAX_SIGMAS`.
const MAX_SIGMAS: usize = 10;
/// `DEFAULT_RADIUS`.
const DEFAULT_RADIUS: f64 = 100.0;
/// `PROJECT_SPHERE`.
const PROJECT_SPHERE: i32 = 3;
/// `REVERSE_X`.
const REVERSE_X: i32 = 0;
/// `NUMBER_OF_VECTORIAL_FIELDS`.
const VECTORIAL_FIELDS: i32 = 14;
/// `MNOFIV`: the fields of a registration at most.
const MAX_FIELDS: usize = 50;
/// `OVERLAY_FRAME`, `DISTANCE_TRANSFORM_FRAME`: the fields of `-overlay` and `-distance`.
const OVERLAY_FRAME: i32 = 14;
const DISTANCE_TRANSFORM_FRAME: i32 = 15;

/// The settings the options give (the file-scope variables of `mris_register.cpp`, `parms` among
/// them).
#[derive(Debug)]
pub struct Options {
    pub parms: IntegrationParms,
    pub sigmas: Vec<f32>,
    pub starting_reg_fname: Option<String>,
    pub multi_scale: i32,
    pub which_norm: i32,
    pub annot_name: Option<String>,
    pub keep_label: Option<String>,
    pub single_surf: bool,
    /// The program's own `surface_names` and `curvature_names` (the template of `-1`; the
    /// library's are the surface's).
    pub surface_names: [String; 3],
    pub curvature_names: [Option<String>; 3],
    pub max_passes: i32,
    pub min_degrees: f32,
    pub max_degrees: f32,
    pub nangles: i32,
    pub nbrs: i32,
    pub scale: f32,
    pub reverse_flag: bool,
    pub dalpha: f32,
    pub dbeta: f32,
    pub dgamma: f32,
    pub curvature_fname: String,
    pub orig_name: String,
    pub canon_name: String,
    pub jacobian_fname: Option<String>,
    pub inflated_name: Option<String>,
    pub l_ocorr: f64,
    pub use_defaults: bool,
    pub remove_negative: i32,
    /// `regfile`: the transform whose rotation turns the surface first.
    pub regfile: Option<String>,
    /// `multiframes`: the registration by several fields (`parms.fields`); `atlas_size`: the
    /// next overlay's place in the atlas; `overlays`: their names; `use_initial_registration`.
    pub multiframes: bool,
    pub atlas_size: i32,
    pub overlays: Vec<String>,
    pub use_initial_registration: bool,
    /// `-L`'s labels, each held in place by a classifier ([`super::held`]).
    pub held: Vec<Held>,
}

impl Default for Options {
    /// The file-scope values and `main`'s settings of `parms` before the options.
    fn default() -> Options {
        let parms = IntegrationParms {
            projection: PROJECT_SPHERE,
            flags: IP_USE_CURVATURE,
            tol: 0.5,
            min_averages: 0,
            l_area: 0.0,
            l_parea: 0.1,
            l_dist: 5.0,
            l_corr: 1.0,
            l_nlarea: 1.0,
            l_pcorr: 0.0,
            niterations: 25,
            n_averages: 1024,
            first_pass_averages: 1024 * 16,
            write_iterations: 100,
            dt_increase: 1.0,
            dt_decrease: 1.0,
            l_external: 10000.0,
            error_ratio: 1.1,
            integration_type: INTEGRATE_LINE_MINIMIZE,
            dt: 0.9,
            momentum: 0.95,
            desired_rms_height: -1.0,
            nbhd_size: -10,
            max_nbrs: 10,
            ..IntegrationParms::default()
        };
        Options {
            parms,
            sigmas: Vec::new(),
            starting_reg_fname: None,
            multi_scale: 0,
            which_norm: NORM_MEAN,
            annot_name: None,
            keep_label: None,
            single_surf: false,
            surface_names: ["inflated", "smoothwm", "smoothwm"].map(str::to_owned),
            curvature_names: [Some("inflated.H".to_owned()), Some("sulc".to_owned()), None],
            max_passes: 4,
            min_degrees: 0.5,
            max_degrees: 64.0,
            nangles: 8,
            nbrs: 1,
            scale: 1.0,
            reverse_flag: false,
            dalpha: 0.0,
            dbeta: 0.0,
            dgamma: 0.0,
            curvature_fname: String::new(),
            orig_name: "smoothwm".to_owned(),
            canon_name: "sphere".to_owned(),
            jacobian_fname: None,
            inflated_name: None,
            l_ocorr: 1.0,
            use_defaults: true,
            remove_negative: 1,
            regfile: None,
            multiframes: false,
            atlas_size: 3,
            overlays: Vec::new(),
            use_initial_registration: false,
            held: Vec::new(),
        }
    }
}

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
}

/// `mris_register`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; the program's own crashes and the official
/// build's aborts (`reproduce`: status 139 and 134) lose what FreeSurfer had not written out.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of_original_rounding(settings);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    g.comm = larmorx_freesurfer_core::random::comm_of(NAME);
    let streams = cstdout::streams(&g, out);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    let crashed = i32::from(status) == ABORT || i32::from(status) == SEGFAULT;
    streams.finish(crashed && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// `print_help()`: the help, status 1.
fn print_help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// An option's value that is missing: FreeSurfer reads the `NULL` after the last argument and
/// crashes (FS-1584); by default the option's name and the help, status 1.
fn missing_value(g: &mut Globals, r: &mut Run, opt: &str) -> Fatal {
    g.notices.add(
        &FS_1584,
        format!("{NAME}: option '{opt}' without its value: FreeSurfer reads past its arguments and crashes"),
    );
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs a value");
    print_help(g, r)
}

/// FS-1585: a name FreeSurfer copies into a buffer of 1,024 bytes whose size the official build
/// checks: from `limit` bytes the build aborts; here the name is taken whole by default.
fn checked_name(
    g: &mut Globals,
    err: &mut dyn Write,
    what: &str,
    len: usize,
    limit: usize,
) -> Result<(), Fatal> {
    if len < limit {
        return Ok(());
    }
    g.notices.add(
        &FS_1585,
        format!("{NAME}: {what} of {len} bytes is taken whole (FreeSurfer aborts from {limit})"),
    );
    if g.notices.reproduce() {
        let _ = err.write_all(b"*** buffer overflow detected ***: terminated\n");
        return Err(Fatal::Exit(ABORT));
    }
    Ok(())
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

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own.
#[allow(clippy::too_many_lines)]
pub fn get_option(
    g: &mut Globals,
    sg: &mut SurfGlobals,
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
    macro_rules! print {
        ($($t:tt)*) => {{ let _ = writeln!(r.out, $($t)*); }};
    }
    macro_rules! number {
        ($i:expr) => {
            atof(val(g, r, $i)?.as_bytes())
        };
    }
    macro_rules! scanf_f {
        ($field:expr, $msg:literal) => {{
            let v = val(g, r, 1)?;
            o.use_defaults = false;
            if let Some(x) = scan_f(g, &v) {
                $field = x;
            }
            say!($msg, f(f64::from($field), 3));
            return Ok(1);
        }};
    }
    if is(g, "-help") || is(g, "-usage") {
        return Err(print_help(g, r));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "trinarize") {
        o.parms.trinarize_thresh = number!(1) as f32;
        print!(
            "binarizing curvatures with threshold = {}",
            format_double("%f", f64::from(o.parms.trinarize_thresh)).unwrap_or_default()
        );
        return Ok(1);
    }
    if is(g, "median") {
        o.which_norm = NORM_MEDIAN;
        print!("using median normalization");
        return Ok(0);
    }
    if is(g, "vnum") || is(g, "distances") {
        o.parms.nbhd_size = double_to_int_x86(number!(1));
        o.parms.max_nbrs = double_to_int_x86(number!(2));
        say!(
            "nbr size = {}, max neighbors = {}",
            o.parms.nbhd_size,
            o.parms.max_nbrs
        );
        return Ok(2);
    }
    if is(g, "nonorm") {
        o.which_norm = NORM_NONE;
        print!("disabling normalization");
        return Ok(0);
    }
    if is(g, "vsmooth") {
        o.parms.var_smoothness = 1;
        print!("using space/time varying smoothness weighting");
        return Ok(0);
    }
    if is(g, "sigma") {
        if o.sigmas.len() >= MAX_SIGMAS {
            let m = format!("{NAME}: too many sigmas specified ({})\n", o.sigmas.len());
            log::error_exit(g, r.err, ERROR_NOMEMORY, &m)?;
        }
        let s = number!(1) as f32;
        o.sigmas.push(s);
        return Ok(1);
    }
    if is(g, "vector") {
        let _ = r.err.write_all(
            b"\nMultiframe Mode:\nUse -addframe option to add extra-fields into average atlas\n\t-addframe which_field where_in_atlas l_corr l_pcorr\n\tfield code:\n",
        );
        let env = r.env;
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env,
        };
        for n in 0..VECTORIAL_FIELDS {
            let name = return_field_name(&mut io, n)?;
            let distance = is_distance_field(&mut io, n)?;
            let _ = writeln!(
                io.err,
                "\t      field {n} is '{}' (type = {})",
                name.unwrap_or("(null)"),
                i32::from(distance)
            );
        }
        return Err(Fatal::Exit(1));
    }
    if is(g, "annot") {
        o.annot_name = rest.get(1).cloned();
        say!(
            "zeroing medial wall in {}",
            o.annot_name.as_deref().unwrap_or("(null)")
        );
        return Ok(1);
    }
    if is(g, "keep-label") {
        let v = val(g, r, 1)?;
        print!("keep_label {v}");
        o.keep_label = Some(v);
        return Ok(1);
    }
    if is(g, "init") {
        o.use_initial_registration = true;
        say!("use initial registration");
        return Ok(0);
    }
    if is(g, "addframe") {
        several_fields(o);
        let which_field = atoi(val(g, r, 1)?.as_bytes());
        let where_in_atlas = atoi(val(g, r, 2)?.as_bytes());
        let l_corr = number!(3) as f32;
        let l_pcorr = number!(4) as f32;
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        let name = return_field_name(&mut io, which_field)?;
        say!(
            "adding field {which_field} ({}) with location {where_in_atlas} in the atlas",
            name.unwrap_or("(null)")
        );
        if o.parms.fields.iter().any(|f| f.field == which_field) {
            say!("ERROR: field already exists");
            return Err(Fatal::Exit(1));
        }
        let norm = o.which_norm;
        add_field(
            g,
            r,
            o,
            (which_field, where_in_atlas),
            (l_corr, l_pcorr),
            0,
            norm,
            None,
        )?;
        return Ok(4);
    }
    if is(g, "topology") {
        o.parms.flags |= IPFLAG_PRESERVE_SPHERICAL_POSITIVE_AREA;
        say!("preserving the topology of positive area triangles");
        return Ok(0);
    }
    if is(g, "rotate") {
        o.dalpha = number!(1) as f32;
        o.dbeta = number!(2) as f32;
        o.dgamma = number!(3) as f32;
        say!(
            "rotating brain by ({}, {}, {})",
            f(f64::from(o.dalpha), 2),
            f(f64::from(o.dbeta), 2),
            f(f64::from(o.dgamma), 2)
        );
        return Ok(3);
    }
    if is(g, "reg") {
        o.regfile = rest.get(1).cloned();
        return Ok(1);
    }
    if is(g, "reverse") {
        o.reverse_flag = true;
        say!("mirror image reversing brain before morphing...");
        return Ok(0);
    }
    if is(g, "min_degrees") {
        o.min_degrees = number!(1) as f32;
        say!(
            "setting min angle for search to {} degrees",
            f(f64::from(o.min_degrees), 2)
        );
        return Ok(1);
    }
    if is(g, "max_degrees") {
        o.max_degrees = number!(1) as f32;
        say!(
            "setting max angle for search to {} degrees",
            f(f64::from(o.max_degrees), 2)
        );
        return Ok(1);
    }
    if is(g, "nangles") {
        o.nangles = atoi(val(g, r, 1)?.as_bytes());
        say!("setting # of angles/search per scale to {}", o.nangles);
        return Ok(1);
    }
    if is(g, "jacobian") {
        o.jacobian_fname = rest.get(1).cloned();
        print!(
            "writing out jacobian of mapping to {}",
            o.jacobian_fname.as_deref().unwrap_or("(null)")
        );
        return Ok(1);
    }
    if is(g, "dist") {
        scanf_f!(o.parms.l_dist, "l_dist = {}");
    }
    if is(g, "norot") {
        say!("disabling initial rigid alignment...");
        o.parms.flags |= IP_NO_RIGID_ALIGN;
        return Ok(0);
    }
    if is(g, "inflated") {
        say!("using inflated surface for initial alignment");
        o.parms.flags |= IP_USE_INFLATED;
        return Ok(0);
    }
    if is(g, "noinflated") {
        say!("using inflated surface for initial alignment");
        o.parms.flags &= !IP_USE_INFLATED;
        return Ok(0);
    }
    if is(g, "multi_scale") {
        o.multi_scale = atoi(val(g, r, 1)?.as_bytes());
        say!("using {} scales for morphing", o.multi_scale);
        return Ok(1);
    }
    if is(g, "nsurfaces") {
        o.parms.nsurfaces = atoi(val(g, r, 1)?.as_bytes());
        say!(
            "using {} surfaces/curvatures for alignment",
            o.parms.nsurfaces
        );
        return Ok(1);
    }
    if is(g, "infname") {
        let v = val(g, r, 1)?;
        print!("using {v} as inflated surface name, and using it for initial alignment");
        checked_name(g, r.err, "-infname's surface", v.len(), STRLEN - 2)?;
        o.surface_names[0] = v.clone();
        o.curvature_names[0] = Some(format!("{v}.H"));
        o.inflated_name = Some(v);
        o.parms.flags |= IP_USE_INFLATED;
        return Ok(1);
    }
    if is(g, "nosulc") {
        say!("disabling initial sulc alignment...");
        o.parms.flags |= IP_NO_SULC;
        return Ok(0);
    }
    if is(g, "sulc") {
        let v = val(g, r, 1)?;
        say!("using {v} to replace 'sulc' alignment");
        set_sulc_file_name(sg, v.as_bytes());
        o.curvature_names[1] = Some(v);
        return Ok(1);
    }
    for k in 0..3usize {
        // (these names serve the template of `-1` only)
        if is(g, &format!("surf{k}")) {
            let v = rest.get(1).cloned().unwrap_or_else(|| "(null)".to_owned());
            say!("using {v} as input surface {k}.");
            o.surface_names[k] = v;
            return Ok(1);
        }
    }
    for k in 0..3usize {
        if is(g, &format!("curv{k}")) {
            let v = val(g, r, 1)?;
            set_curvature_name(sg, r.out, k as i32, v.as_bytes());
            say!("using {v} as curvature function for surface {k}.");
            o.curvature_names[k] = Some(v);
            return Ok(1);
        }
    }
    if is(g, "threads") {
        let v = val(g, r, 1)?;
        if let Some(n) = scan_d(g, &v) {
            // `omp_set_num_threads(n)` (libgomp: at least 1)
            g.threads =
                larmorx_freesurfer_core::romp::run_threads(usize::try_from(n.max(1)).unwrap_or(1));
        }
        return Ok(1);
    }
    if is(g, "lm") {
        o.parms.integration_type = INTEGRATE_LINE_MINIMIZE;
        say!("integrating with line minimization");
        return Ok(0);
    }
    if is(g, "search") {
        o.parms.integration_type = INTEGRATE_LM_SEARCH;
        say!("integrating with binary search line minimization");
        return Ok(0);
    }
    if is(g, "dt") {
        o.parms.dt = number!(1);
        o.parms.base_dt = 0.2 * o.parms.dt;
        say!("momentum with dt = {}", f(o.parms.dt, 2));
        return Ok(1);
    }
    if is(g, "area") {
        scanf_f!(o.parms.l_area, "using l_area = {}");
    }
    if is(g, "parea") {
        scanf_f!(o.parms.l_parea, "using l_parea = {}");
    }
    if is(g, "nlarea") {
        scanf_f!(o.parms.l_nlarea, "using l_nlarea = {}");
    }
    if is(g, "spring") {
        scanf_f!(o.parms.l_spring, "using l_spring = {}");
    }
    if is(g, "corr") {
        scanf_f!(o.parms.l_corr, "using l_corr = {}");
    }
    if is(g, "remove_negative") {
        o.remove_negative = atoi(val(g, r, 1)?.as_bytes());
        say!(
            "{}removing negative triangles with iterative smoothing",
            if o.remove_negative != 0 { "" } else { "not " }
        );
        return Ok(1);
    }
    if is(g, "curv") {
        o.parms.flags |= IP_USE_CURVATURE;
        say!("using smoothwm curvature for final alignment");
        return Ok(0);
    }
    if is(g, "nocurv") {
        o.parms.flags &= !IP_USE_CURVATURE;
        say!("NOT using smoothwm curvature for final alignment");
        return Ok(0);
    }
    if is(g, "sreg") {
        o.starting_reg_fname = rest.get(1).cloned();
        say!(
            "starting registration with coordinates in  {}",
            o.starting_reg_fname.as_deref().unwrap_or("(null)")
        );
        return Ok(1);
    }
    if is(g, "adaptive") {
        o.parms.integration_type = INTEGRATE_ADAPTIVE;
        say!("using adaptive time step integration");
        return Ok(0);
    }
    if is(g, "nbrs") {
        o.nbrs = atoi(val(g, r, 1)?.as_bytes());
        say!("using neighborhood size={}", o.nbrs);
        return Ok(1);
    }
    if is(g, "tol") {
        let v = val(g, r, 1)?;
        let Some(x) = scan_f(g, &v) else {
            let m = format!("{NAME}: could not scan tol from {v}");
            log::error_exit(g, r.err, ERROR_BADPARM, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        o.parms.tol = f64::from(x);
        say!(
            "using tol = {}",
            format_double("%2.2e", f64::from(x)).unwrap_or_default()
        );
        return Ok(1);
    }
    if is(g, "error_ratio") {
        o.parms.error_ratio = number!(1);
        say!("error_ratio={}", f(o.parms.error_ratio, 3));
        return Ok(1);
    }
    if is(g, "dt_inc") {
        o.parms.dt_increase = number!(1);
        say!("dt_increase={}", f(o.parms.dt_increase, 3));
        return Ok(1);
    }
    if is(g, "lap") {
        o.parms.l_lap = number!(1) as f32;
        say!("l_laplacian = {}", f(f64::from(o.parms.l_lap), 3));
        return Ok(1);
    }
    if is(g, "dt_dec") {
        o.parms.dt_decrease = number!(1);
        say!("dt_decrease={}", f(o.parms.dt_decrease, 3));
        return Ok(1);
    }
    if is(g, "ocorr") {
        o.l_ocorr = number!(1);
        print!(
            "setting overlay correlation coefficient to {}",
            f(o.l_ocorr, 1)
        );
        say!("dt_decrease={}", f(o.parms.dt_decrease, 3));
        return Ok(1);
    }
    if is(g, "rusage") {
        // `rusage_file = argv[2]` (never read: the program writes no resource usage)
        return Ok(1);
    }
    let distance = is(g, "distance");
    if distance || is(g, "overlay") {
        if o.overlays.is_empty() {
            o.atlas_size = 0;
        }
        several_fields(o);
        // (FreeSurfer prints the name before it needs it, and reads the averages first)
        let averages = val(g, r, 2)?;
        let name = val(g, r, 1)?;
        let navgs = double_to_int_x86(atof(averages.as_bytes()));
        o.overlays.push(name.clone());
        print!("reading overlay from {name} and smoothing it {navgs} times");
        let (field, norm) = if distance {
            (DISTANCE_TRANSFORM_FRAME, NORM_MAX)
        } else {
            (OVERLAY_FRAME, o.which_norm)
        };
        let (place, weight) = (o.atlas_size, o.l_ocorr as f32);
        add_field(
            g,
            r,
            o,
            (field, place),
            (weight, 0.0),
            navgs,
            norm,
            Some(name),
        )?;
        o.atlas_size += 1;
        return Ok(2);
    }
    if is(g, "canon") {
        let v = rest.get(1).cloned();
        say!(
            "using {} for canonical properties...",
            v.as_deref().unwrap_or("(null)")
        );
        o.canon_name = v.unwrap_or_default();
        return Ok(1);
    }
    if is(g, "nonmax") {
        o.parms.nonmax = 1;
        say!("applying nonmax supporession prior to registration");
        return Ok(0);
    }
    if is(g, "overlay-dir") {
        let v = val(g, r, 1)?;
        o.parms.overlay_dir = Some(v.into_bytes());
        return Ok(1);
    }
    match option.bytes().next().map(|c| c.to_ascii_uppercase()) {
        Some(b'M') => {
            o.parms.integration_type = INTEGRATE_MOMENTUM;
            o.parms.momentum = number!(1);
            say!("momentum = {}", f(f64::from(o.parms.momentum as f32), 2));
            Ok(1)
        }
        Some(b'L') => {
            if rest.len() < 4 && !g.notices.reproduce() {
                return Err(missing_value(g, r, &rest[0]));
            }
            let label = val(g, r, 1)?;
            let (env, dir) = (r.env, r.dir);
            let mut io = Io {
                out: &mut *r.out,
                err: &mut *r.err,
                env,
            };
            let (classifier, name) = (rest.get(2), rest.get(3));
            let known = o.held.len();
            o.held.push(read_held(
                g,
                sg,
                &mut io,
                dir,
                known,
                &label,
                classifier.map(String::as_str),
                name.map(String::as_str),
            )?);
            Ok(3)
        }
        Some(b'E') => {
            o.parms.l_external = number!(1) as f32;
            print!(
                "setting l_external = {}",
                f(f64::from(o.parms.l_external), 1)
            );
            Ok(1)
        }
        Some(b'C') => {
            let v = val(g, r, 1)?;
            checked_name(g, r.err, "-C's file", v.len(), STRLEN)?;
            o.curvature_fname = v;
            Ok(1)
        }
        Some(b'A') => {
            let v = val(g, r, 1)?;
            if let Some(x) = scan_d(g, &v) {
                o.parms.n_averages = x;
            }
            say!("using n_averages = {}", o.parms.n_averages);
            Ok(1)
        }
        Some(b'1') => {
            print!("treating target as a single subject's surface...");
            o.single_surf = true;
            Ok(0)
        }
        Some(b'S') => {
            o.scale = number!(1) as f32;
            say!("scaling distances by {}", f(f64::from(o.scale), 2));
            Ok(1)
        }
        Some(b'N') => {
            let v = val(g, r, 1)?;
            if let Some(x) = scan_d(g, &v) {
                o.parms.niterations = x;
            }
            say!("using niterations = {}", o.parms.niterations);
            Ok(1)
        }
        Some(b'W') => {
            let v = val(g, r, 1)?;
            g.gdiag |= DIAG_SHOW | DIAG_WRITE;
            if let Some(x) = scan_d(g, &v) {
                o.parms.write_iterations = x;
            }
            say!("using write iterations = {}", o.parms.write_iterations);
            Ok(1)
        }
        Some(b'V') => {
            g.gdiag_no = atoi(val(g, r, 1)?.as_bytes());
            Ok(1)
        }
        Some(b'O') => {
            let v = rest.get(1).cloned();
            say!(
                "using {} for original properties...",
                v.as_deref().unwrap_or("(null)")
            );
            o.orig_name = v.unwrap_or_default();
            Ok(1)
        }
        Some(b'P') => {
            o.max_passes = atoi(val(g, r, 1)?.as_bytes());
            say!("limiting unfolding to {} passes", o.max_passes);
            Ok(1)
        }
        Some(b'?' | b'H' | b'U') => Err(print_help(g, r)),
        _ => {
            say!("unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// `initParms()` at the first of several fields: the fields' flag, no field yet.
fn several_fields(o: &mut Options) {
    if !o.multiframes {
        o.parms.flags |= IP_USE_MULTIFRAMES;
        o.parms.nfields = 0;
        o.parms.fields.clear();
        o.multiframes = true;
    }
}

/// `SetFieldLabel(&parms.fields[parms.nfields++], ...)` (and `SetFieldName`): a field with its
/// place in the atlas, its weights (0 for one below), its averages and its normalization.
/// FS-1768: past 50 fields an error, in both modes.
#[allow(clippy::too_many_arguments)]
fn add_field(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    (field, frame): (i32, i32),
    (l_corr, l_pcorr): (f32, f32),
    navgs: i32,
    which_norm: i32,
    name: Option<String>,
) -> Result<(), Fatal> {
    if o.parms.fields.len() >= MAX_FIELDS {
        g.notices.add(
            &FS_1768,
            format!("{NAME}: more than {MAX_FIELDS} fields: FreeSurfer writes past its table"),
        );
        let m = format!("{NAME}: too many fields ({MAX_FIELDS} at most)");
        log::error_exit(g, r.err, ERROR_NOMEMORY, &m)?;
    }
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    let distance = is_distance_field(&mut io, field)?;
    let above = |x: f32| if 0.0 > f64::from(x) { 0.0 } else { x };
    o.parms.fields.push(FieldLabel {
        field,
        frame,
        r#type: i32::from(distance),
        l_corr: above(l_corr),
        l_pcorr: above(l_pcorr),
        sse: 0.0,
        navgs,
        which_norm,
        name: name.map(String::into_bytes),
    });
    o.parms.nfields = o.parms.fields.len() as i32;
    Ok(())
}

/// `compute_area_ratios(mris)`: each unripped vertex's curvature its area over its original one
/// scaled by the surfaces' total areas.
fn compute_area_ratios(mris: &mut Mris) {
    let area_scale = mris.total_area / mris.orig_area;
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let v = mris.vertex_mut(vno);
        if v.ripflag == 0 {
            v.curv = v.area / (v.origarea * area_scale);
        }
    }
}

/// `-keep-label <file>`: every vertex the label does not hold ripped, their count printed.
fn keep_label(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mris: &mut Mris,
    name: &str,
) -> Result<(), Fatal> {
    let Some(label) = label_read(g, io.env, io.out, io.err, dir, None, name)? else {
        return Err(Fatal::Exit(1));
    };
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut kept = vec![false; n];
    for p in label
        .lv
        .iter()
        .take(usize::try_from(label.n_points).unwrap_or(0))
    {
        match usize::try_from(p.vno).ok().and_then(|v| kept.get_mut(v)) {
            Some(k) => *k = true,
            None => {
                g.notices.add(
                    &FS_1589,
                    format!(
                        "{NAME} -keep-label: the label's vertex {} is not one of the surface's {n}",
                        p.vno
                    ),
                );
                let _ = writeln!(
                    io.out,
                    "ERROR: MRISlabel2Mask(): label vertex {} is >= nvertices {n}",
                    p.vno
                );
                return Err(Fatal::Exit(if g.notices.reproduce() {
                    SEGFAULT
                } else {
                    1
                }));
            }
        }
    }
    let mut nripped = 0;
    for (vno, k) in kept.into_iter().enumerate() {
        if !k {
            mris.vertex_mut(vno).ripflag = 1;
            nripped += 1;
        }
    }
    let _ = writeln!(io.out, "Ripping {nripped} vertices from label {name}");
    Ok(())
}

/// `-1`'s template: another subject's sphere `<folder>/<hemi>.<name>` whose three curvatures (read
/// as `<folder>/<hemi>.<curvature name>`, or the mean curvature of the surface `<hemi>.<surface
/// name>` on a neighbourhood of 3 where there is no curvature name) make a map of nine frames: the
/// normalized curvature, a variance of 1, 0 for each. With `-nonmax` the surface to be registered
/// goes through [`nonmax_suppress`] each time (FreeSurfer's `mris`, not its template). With overlays
/// (`-overlay`, `-distance`) their files (`<folder>/../label/<hemi>.<name>`) make the map instead,
/// three frames each.
#[allow(clippy::too_many_arguments)]
fn single_template(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    tables: &mut BlurTables,
    mris: &mut Mris,
    o: &Options,
    template_fname: &str,
) -> Result<MrisP, Fatal> {
    let surf_dir = file_name_path(template_fname);
    // the file's last part, with the slash before it when there is one
    let from = pathsep::rfind_sep_str(template_fname).unwrap_or(0);
    let Some(dot) = template_fname[from..].find('.').map(|i| from + i) else {
        let m = format!("{NAME}: could no scan hemi from {template_fname}");
        log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let hemi = String::from_utf8_lossy(&template_fname.as_bytes()[dot.saturating_sub(2)..dot])
        .into_owned();
    let _ = writeln!(io.err, "reading spherical surface {template_fname}...");
    let Some(mut t) = readwrite::read(g, sg, io, dir, template_fname, true)? else {
        log::error_exit(g, io.err, ERROR_NOFILE, "")?;
        unreachable!("ErrorExit ends the program")
    };
    let t = &mut t;
    positions::save_vertex_positions(g, io, t, CANONICAL_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, t)?;
    metric::store_metric_properties(t);
    if !o.overlays.is_empty() {
        let mut map = mrisp_alloc(g, io, o.scale, 3 * o.overlays.len() as i32)?;
        for (sno, name) in o.overlays.iter().enumerate() {
            let fname = format!("{surf_dir}/../label/{hemi}.{name}");
            if valfile::read_values(g, sg, io, dir, t, &fname)? != 0 {
                let m = format!("{NAME}: could not read overlay from {fname}");
                log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            }
            valcopy::copy_values_to_curvature(t);
            props10::mris_average_curvatures(t, 0);
            metric::normalize_curvature(io, t, o.which_norm);
            let _ = writeln!(io.err, "computing parameterization for overlay {fname}...");
            let frame = 3 * sno as i32;
            to_parameterization(g, io, t, &mut map, frame)?;
            set_frame_val(g, io, &mut map, frame + 1, 1.0)?;
        }
        return Ok(map);
    }
    let mut map = mrisp_alloc(g, io, o.scale, 9)?;
    for sno in 0..3usize {
        let fname;
        if let Some(name) = &o.curvature_names[sno] {
            fname = format!("{surf_dir}/{hemi}.{name}");
            if curvfile::read_curvature_file(g, sg, io, dir, t, &fname, None, None)? != 0 {
                let m = format!("{NAME}: could not read curvature file '{fname}'\n");
                log::error_exit(g, io.err, g.gerror, &m)?;
            }
            props10::mris_average_curvatures(t, 0);
        } else {
            fname = format!("{surf_dir}/{hemi}.{}", o.surface_names[sno]);
            if vpos::read_vertex_positions(g, sg, io, dir, t, &fname)? != 0 {
                let m = format!("{NAME}: could not read surface file {fname}");
                log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            }
            nbhd::reset_neighborhood_size(g, io, t, 3)?;
            mp::compute_metric_properties(g, sg, io, t)?;
            props6::compute_second_fundamental_form(g, sg, io, dir, t)?;
            props5::use_mean_curvature(t);
            props10::mris_average_curvatures(t, 0);
            positions::restore_vertex_positions(g, io, t, CANONICAL_VERTICES)?;
        }
        metric::normalize_curvature(io, t, o.which_norm);
        if o.parms.nonmax != 0 {
            let _ = writeln!(io.out, "suppressing nonmaxima in {fname}");
            nonmax_suppress(g, io, tables, mris)?;
        }
        let _ = writeln!(io.err, "computing parameterization for surface {fname}...");
        let frame = 3 * sno as i32;
        to_parameterization(g, io, t, &mut map, frame)?;
        set_frame_val(g, io, &mut map, frame + 1, 1.0)?;
    }
    Ok(map)
}

/// `-reg <file>`: the surface turned by the rotation alone of a transform (`LTAread`,
/// `LTAchangeType`, `LTAmat2RotMat`, `MRISltaMultiply`), its volume geometry the transform's other
/// side's; status 1 when the file cannot be read or neither of its geometries is the surface's.
fn turn_by_registration(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mris: &mut Mris,
    name: &str,
) -> Result<(), Fatal> {
    let _ = writeln!(io.out, "Reading in reg file {name}");
    let mut files = GcaLtaIo { env: io.env };
    let Some(mut lta) = lta_read(g, io.out, io.err, dir, name, &mut files)? else {
        return Err(Fatal::Exit(1));
    };
    if lta.ltype != REGISTER_DAT {
        let _ = writeln!(io.out, "Changing LTA to TKR");
        lta_change_type(g, io.out, io.err, io.env, &mut lta, REGISTER_DAT)?;
    }
    let _ = writeln!(io.out, "Extracting rotational components");
    lta_mat2rot_mat(g, io.out, io.err, &mut lta)?;
    let _ = writeln!(io.out, "Applying rotation matrix to surface");
    if lta_multiply(g, io, mris, &lta)? != 0 {
        return Err(Fatal::Exit(1));
    }
    Ok(())
}

/// `mris_register`'s `main`.
#[allow(clippy::too_many_lines)]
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
    let start = Timer::new();
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let cwd = system::cwd(r.dir).unwrap_or_default();
    let _ = write!(r.out, "\ncwd {cwd}\ncmdline {}\n\n", argv2cmdline(&argv));
    let mut sg = SurfGlobals::default();
    let mut o = Options::default();
    let mut at = 1usize;
    while at < argv.len() && argv[at].starts_with('-') {
        let nargs = get_option(g, &mut sg, r, &mut o, &argv[at..])?;
        at += nargs + 1;
    }
    print_curvature_names(&sg, r.out);
    if !o.sigmas.is_empty() {
        set_registration_sigmas(&mut sg, Some(&o.sigmas), o.sigmas.len() as i32);
    }
    o.parms.which_norm = o.which_norm;
    if at + 3 > argv.len() {
        return Err(print_help(g, r));
    }
    if !o.held.is_empty() {
        o.parms.external_sse = Some(external(std::mem::take(&mut o.held)));
    }
    let _ = write!(r.out, "{0}\n  {0}\n", get_version());
    let _ = r.out.flush();
    let (surf_fname, template_fname, out_fname) = (&argv[at], &argv[at + 1], argv[at + 2].as_str());
    let name = file_name_only(out_fname);
    checked_name(g, r.err, "the output's last name part", name.len(), STRLEN)?;
    o.parms.base_name = match name.find('.') {
        Some(i) => name[i + 1..].to_owned(),
        None => "sphere".to_owned(),
    };
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    let io = &mut io;
    let sg = &mut sg;
    let mut tables = BlurTables::default();
    let _ = writeln!(io.err, "reading surface from {surf_fname}...");
    let Some(mut mris) = readwrite::read(g, sg, io, r.dir, surf_fname, true)? else {
        let m = format!("{NAME}: could not read surface file {surf_fname}");
        log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let mris = &mut mris;
    if let Some(name) = &o.regfile {
        turn_by_registration(g, io, r.dir, mris, name)?;
    }
    if o.parms.var_smoothness != 0 {
        let zeros = || Some(vec![0.0f32; usize::try_from(mris.nvertices).unwrap_or(0)]);
        o.parms.vsmoothness = zeros();
        o.parms.dist_error = zeros();
        o.parms.area_error = zeros();
        o.parms.geometry_error = zeros();
    }
    nbhd::reset_neighborhood_size(g, io, mris, 1)?;
    if let Some(name) = &o.annot_name {
        if annot::read_annotation(g, sg, io, r.dir, mris, name, -1, None)? != 0 {
            let m = format!("{NAME}: could not read annot file {name}");
            log::error_exit(g, io.err, ERROR_BADPARM, &m)?;
        }
        rip_medial_wall(g, io, mris)?;
    }
    if let Some(name) = &o.keep_label {
        keep_label(g, io, r.dir, mris, name)?;
    }
    positions::save_vertex_positions(g, io, mris, TMP2_VERTICES)?;
    mrisurf::add_command_line(g, io.err, mris, cmdline.as_bytes());
    if [o.dalpha, o.dbeta, o.dgamma]
        .iter()
        .any(|&a| !fzero(f64::from(a)))
    {
        let rad = |d: f32| ((2.0 * std::f64::consts::PI * f64::from(d)) / 360.0) as f32;
        coords::rotate(g, mris, rad(o.dalpha), rad(o.dbeta), rad(o.dgamma));
    }
    if !o.curvature_fname.is_empty() {
        let _ = writeln!(
            io.err,
            "reading source curvature from {}",
            o.curvature_fname
        );
        curvfile::read_curvature_file(g, sg, io, r.dir, mris, &o.curvature_fname, None, None)?;
        if o.parms.nonmax != 0 {
            let _ = writeln!(io.out, "suppressing nonmaxima in {}", o.curvature_fname);
            nonmax_suppress(g, io, &mut tables, mris)?;
        }
    }
    let template = if o.single_surf {
        single_template(g, sg, io, r.dir, &mut tables, mris, &o, template_fname)?
    } else {
        let _ = writeln!(
            io.err,
            "reading template parameterization from {template_fname}..."
        );
        let Some(template) = mrisp_read(g, io, r.dir, template_fname)? else {
            let m = format!("{NAME}: could not open template file {template_fname}");
            log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        let (frames, n) = (template.ip.num_frame, o.overlays.len() as i32);
        if n > 0 && frames != 3 * n {
            let m = format!(
                "template frames ({frames}) doesn't match input (3 x {n}) = {}\n",
                3 * n
            );
            log::error_exit(g, io.err, ERROR_BADPARM, &m)?;
        }
        template
    };
    if o.use_defaults {
        // (the template's degrees of freedom choose between two equal lists)
        o.parms.l_dist = 5.0;
        o.parms.l_corr = 1.0;
        o.parms.l_parea = 0.2;
    }
    if o.nbrs > 1 {
        nbhd::reset_neighborhood_size(g, io, mris, o.nbrs)?;
    }
    project::project_onto_sphere_src_dst(g, io, mris, true, DEFAULT_RADIUS)?;
    mris.status = MrisStatus::PARAMETERIZED_SPHERE;
    mp::compute_metric_properties(g, sg, io, mris)?;
    if props::count_negative_faces(mris) > nint(g, 0.8 * f64::from(mris.nfaces)) {
        let _ = writeln!(
            io.out,
            "!!!!!!!!!  everted surface detected - correcting !!!!!!!!!!!!!!"
        );
        toprest::evert_surface(g, io, mris)?;
    }
    if !fzero(f64::from(o.parms.l_dist)) {
        metric::scale_distances(mris, o.scale);
    }
    metric::store_mean_curvature(mris);
    set_original_file_name(sg, o.orig_name.as_bytes());
    if let Some(name) = &o.inflated_name {
        set_inflated_file_name(g, sg, io.err, name.as_bytes())?;
    }
    let err = vpos::read_original_properties(g, sg, io, r.dir, mris, Some(&o.orig_name))?;
    if err != 0 {
        let _ = writeln!(io.out, "ERROR {err} from MRISreadOriginalProperties().");
        return Err(Fatal::Exit(1));
    }
    if vpos::read_canonical_coordinates(g, sg, io, r.dir, mris, &o.canon_name)? != 0 {
        let m = format!("{NAME}: could not read canon surface {}", o.canon_name);
        log::error_exit(g, io.err, ERROR_BADFILE, &m)?;
    }
    if o.reverse_flag {
        coords::reverse(g, io, mris, REVERSE_X, 1)?;
        positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
        positions::restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
        coords::reverse(g, io, mris, REVERSE_X, 0)?;
        positions::save_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
        positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
        mp::compute_metric_properties(g, sg, io, mris)?;
    }
    if let Some(name) = &o.starting_reg_fname
        && vpos::read_vertex_positions(g, sg, io, r.dir, mris, name)? != 0
    {
        return Err(Fatal::Exit(g.gerror));
    }
    let angles = Angles {
        max_passes: o.max_passes,
        min_degrees: o.min_degrees,
        max_degrees: o.max_degrees,
        nangles: o.nangles,
    };
    let p = &mut o.parms;
    if o.multiframes {
        let mut first = FirstPass(true);
        if o.use_initial_registration {
            vector_register(g, sg, io, r.dir, mris, &template, p, angles, &mut first)?;
        }
        (p.l_corr, p.l_pcorr) = (0.0, 0.0);
        vector_register(g, sg, io, r.dir, mris, &template, p, angles, &mut first)?;
    }
    let mut once = |g: &mut Globals,
                    sg: &mut SurfGlobals,
                    io: &mut Io,
                    mris: &mut Mris,
                    p: &mut IntegrationParms| {
        register(g, sg, io, r.dir, &mut tables, mris, &template, p, angles)
    };
    if o.multi_scale > 0 && !o.multiframes {
        let l_dist = f64::from(p.l_dist);
        let libm = g.libm_original();
        let pow5 = |e: f64| libm.pow(5.0, e);
        let say = |io: &mut Io, stars: [&str; 2], i: i32, p: &IntegrationParms| {
            let _ = writeln!(
                io.out,
                "{} round {i}, l_dist = {} {}",
                stars[0],
                f(f64::from(p.l_dist), 3),
                stars[1]
            );
        };
        p.l_dist = (l_dist * pow5(f64::from(o.multi_scale) - 1.0)) as f32;
        p.flags |= IPFLAG_NOSCALE_TOL;
        p.flags &= !IP_USE_CURVATURE;
        for i in 0..o.multi_scale {
            say(io, ["***************", "**************"], i, p);
            once(g, sg, io, mris, p)?;
            p.flags |= IP_NO_RIGID_ALIGN;
            p.flags &= !IP_USE_INFLATED;
            p.l_dist /= 5.0;
        }
        if p.nbhd_size < 0 {
            p.nbhd_size = -p.nbhd_size;
            let _ = writeln!(
                io.out,
                "**** starting 2nd epoch, with long-range distances *****"
            );
            p.l_dist = (l_dist * pow5(f64::from(o.multi_scale) - 2.0)) as f32;
            for i in 1..o.multi_scale {
                say(io, ["***********", "*************"], i, p);
                once(g, sg, io, mris, p)?;
                p.l_dist /= 5.0;
            }
        }
        let _ = writeln!(
            io.out,
            "****** final curvature registration ***************"
        );
        if p.nbhd_size > 0 {
            p.nbhd_size = -p.nbhd_size;
        }
        p.l_dist *= 5.0;
        p.flags |= IP_USE_CURVATURE | IP_NO_SULC;
    }
    if !o.multiframes {
        once(g, sg, io, mris, p)?;
    }
    if o.remove_negative != 0 {
        p.niterations = 1000;
        remove_overlap_with_smoothing(g, sg, io, r.dir, mris, p)?;
    }
    let _ = writeln!(io.err, "writing registered surface to {out_fname}...");
    readwrite::write(g, io, r.dir, mris, out_fname)?;
    if let Some(name) = &o.jacobian_fname {
        mp::compute_metric_properties(g, sg, io, mris)?;
        compute_area_ratios(mris);
        curvfile::write_curvature(g, io, r.dir, mris, name, None)?;
    }
    let msec = start.milliseconds();
    let _ = writeln!(
        io.out,
        "registration took {} hours",
        f(f64::from(msec as f32 / (1000.0 * 60.0 * 60.0)), 2)
    );
    let _ = writeln!(io.out, "#VMPC# {NAME} VmPeak  {}", get_vm_peak(g));
    let _ = writeln!(
        io.out,
        "FSRUNTIME@ {NAME} {} hours {} threads",
        format_double("%7.4f", msec as f64 / (1000.0 * 60.0 * 60.0)).unwrap_or_default(),
        g.threads
    );
    Ok(())
}
