// SPDX-License-Identifier: Apache-2.0
//! The command line (spec §2.2 to §2.4): each option is matched by its long name without case, or
//! by its first character upper-cased as a single letter; each prints its message as it is read
//! and takes a fixed count of arguments as they come.

use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::volume::ltaread::{FileSystem, Found, TransformInputs};
use larmorx_fs_core::{Process, Stop};

use crate::careg::terms::Extra;
use crate::em::cli::Insertion;
use crate::mgh::Place;
use crate::names::label_name;

/// The settings the command line gives (spec §2.3, §2.4); the defaults are recon-all's
/// registration's own (§4.5).
#[derive(Clone, Debug)]
pub struct Settings {
    /// `-dt`: the base time step.
    pub dt: f64,
    /// `-tol`: the tolerance (`None`: 0.05, and 0.25 for `-align-after`'s first registration).
    pub tol: Option<f64>,
    /// `-MAX_GRAD`: the gradient's length limit per node (§4.7 step 5), single precision.
    pub max_grad: f64,
    /// `-levels`.
    pub levels: i32,
    /// `-N`: the steps per level.
    pub niterations: i32,
    /// `-A`: the averages at the first level.
    pub averages: i32,
    /// `-K`: the Jacobian barrier's sharpness.
    pub exp_k: f64,
    /// `-M`: the momentum.
    pub momentum: f64,
    /// `-SMOOTH`: the smoothness weight (`None`: 2, and 40 for the first registration).
    pub l_smoothness: Option<f64>,
    /// `-LL`: the log-likelihood weight.
    pub l_log_likelihood: f64,
    /// `-LABEL`: the label term's weight.
    pub l_label: f64,
    /// `-LDIST`: the label term's search distance.
    pub label_dist: f64,
    /// `-J`: the Jacobian weight.
    pub l_jacobian: f64,
    /// `-S`: the first blurring of each level.
    pub sigma: f64,
    /// `-REGULARIZE`.
    pub regularize: f64,
    /// `-REGULARIZE_MEAN`.
    pub regularize_mean: f64,
    /// `-align-after`: the renormalisation by structure alignment after the first registration.
    pub align_after: bool,
    /// `-USEVAR` (true) or `-NOVAR` (false, the default).
    pub use_variance: bool,
    /// `-NONEG`/`-NEG`: the folding rule (1 no folds).
    pub noneg: i32,
    /// `-SMALL`: small steps before ending the integration.
    pub nsmall: i32,
    /// The integration: 0 both (default), 1 fixed, 2 optimal.
    pub integration: i32,
    /// `-MIN_AVGS`.
    pub min_averages: i32,
    /// `-RESET_AVGS`.
    pub reset_averages: i32,
    /// `-Z`: 0 disables the zero nodes' likelihood in the first pass.
    pub zero_nodes: i32,
    /// `-MASK`.
    pub mask: Option<Vec<u8>>,
    /// `-T`: the file and its voxel-to-voxel matrix (input voxels to atlas voxels).
    pub transform: Option<(Vec<u8>, [[f32; 4]; 4])>,
    /// `-THREADS`.
    pub threads: Option<usize>,
    /// `-B`: blur the input once before the registration.
    pub blur: Option<f64>,
    /// `-LH`: the right hemisphere's labels removed from the atlas (spec §4.11).
    pub lh: bool,
    /// `-RH`: the left hemisphere's labels removed from the atlas.
    pub rh: bool,
    /// `-NOCEREBELLUM`.
    pub nocerebellum: bool,
    /// `-write_gca`'s file (written only with `-align-after`).
    pub write_gca: Option<Vec<u8>>,
    /// `-scale_smoothness k`: two passes per registration.
    pub scale_smoothness: Option<i32>,
    /// `-RESET`: the original positions reset before registration 1 and before the last.
    pub reset: bool,
    /// `-VF`'s file.
    pub vector_field: Option<Vec<u8>>,
    /// `-DIAG`'s file (made and left empty).
    pub diag: Option<Vec<u8>>,
    /// `-INSERT`: structures put into the atlas.
    pub insertions: Vec<Insertion>,
    /// `-GSMOOTH`: the atlas smoothed by so many millimetres.
    pub smooth_atlas: Option<f64>,
    /// `-RENORM`, `-EXAMPLE` and `-FLASH_PARMS`: files that give the atlas its intensities.
    pub renormalize: Option<Vec<u8>>,
    pub example: Option<[Vec<u8>; 2]>,
    pub tissue_file: Option<Vec<u8>>,
    /// `-FLASH`; `-TR`, `-TE` (ms) and `-ALPHA` (degrees).
    pub flash: bool,
    pub sequence: [Option<f64>; 3],
    /// `-T2MASK` and `-AMASK`.
    pub t2_mask: Option<T2Mask>,
    /// `-histo-norm`.
    pub by_subjects: bool,
    /// `-cross-sequence`, `-cross-sequence-new`, `-RENORM_MAP`: the atlas by the input's histograms.
    pub by_label: bool,
    pub by_tissue: bool,
    /// `-L`'s morph and transform, or `-X`'s morph.
    pub from_morph: Option<(Vec<u8>, Option<Vec<u8>>)>,
    /// The weights of `-MAP`, `-DIST`, `-area` and `-LIKELIHOOD`.
    pub extra: Extra,
    /// `-RELABEL` and `-RELABEL_AVGS`.
    pub relabel: bool,
    pub relabel_averages: i32,
    /// `-TL`: an atlas of the temporal lobe, registered first.
    pub temporal_lobe: Option<Vec<u8>>,
    /// `-NOBRIGHT`.
    pub no_bright: bool,
    /// `-align`: the renormalisation by structure alignment before the registration; `-no-re-init`: without a new
    /// start after it; `-secondpassrenorm`, `-read_lta`.
    pub align_before: bool,
    /// `-bigventricles`: the ventricles registered before everything.
    pub big_ventricles: bool,
    pub same_start: bool,
    pub second_pass: bool,
    pub read_transforms: bool,
    /// `-TWM`: points in the temporal lobe's white matter.
    pub temporal_points: Option<Vec<u8>>,
    /// `-WM`: a first registration.
    pub white_first: bool,
    /// `-uncompress`, and `-rthresh`'s share of its first volume that a cell is freed below.
    pub uncompress: bool,
    pub least_ratio: f64,
    /// `-ri`'s files.
    pub intensity_files: Vec<Vec<u8>>,
    /// Whether every option is one that recon-all's calls use, or one that changes no energy.
    pub usual: bool,
    /// `-invert-and-save`'s morph and inverse.
    pub invert_and_save: Option<(Vec<u8>, Vec<u8>)>,
    /// The names after the options (inputs, atlas, output).
    pub names: Vec<Vec<u8>>,
}

/// `-T2MASK`'s volume and least value, with `-AMASK`'s segmentation.
#[derive(Clone, Debug)]
pub struct T2Mask {
    pub segmentation: Option<Vec<u8>>,
    pub image: Vec<u8>,
    pub least: f64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            dt: 0.05,
            max_grad: f64::from(0.3f32),
            tol: None,
            levels: 6,
            niterations: 500,
            averages: 256,
            exp_k: 20.0,
            momentum: 0.9,
            l_smoothness: None,
            // (the program's own number is a single-precision one, what `-LL` gives a double: seen in the moves)
            l_log_likelihood: f64::from(0.2f32),
            l_label: 1.0,
            label_dist: 10.0,
            l_jacobian: 1.0,
            sigma: 2.0,
            regularize: 0.0,
            regularize_mean: 0.0,
            align_after: false,
            use_variance: false,
            usual: true,
            noneg: 1,
            nsmall: 1,
            integration: 0,
            min_averages: 0,
            reset_averages: 0,
            zero_nodes: 1,
            mask: None,
            transform: None,
            threads: None,
            blur: None,
            lh: false,
            rh: false,
            nocerebellum: false,
            write_gca: None,
            scale_smoothness: None,
            reset: false,
            vector_field: None,
            diag: None,
            insertions: Vec::new(),
            smooth_atlas: None,
            renormalize: None,
            example: None,
            tissue_file: None,
            flash: false,
            sequence: [None; 3],
            t2_mask: None,
            by_subjects: false,
            by_label: false,
            by_tissue: false,
            from_morph: None,
            extra: Extra::default(),
            relabel: false,
            relabel_averages: -1,
            temporal_lobe: None,
            no_bright: false,
            align_before: false,
            big_ventricles: false,
            same_start: false,
            second_pass: false,
            read_transforms: false,
            temporal_points: None,
            white_first: false,
            uncompress: false,
            least_ratio: 0.1,
            intensity_files: Vec::new(),
            invert_and_save: None,
            names: Vec::new(),
        }
    }
}

/// How the parsing ended.
pub enum Parsed {
    /// The names were reached (or the arguments ended).
    Done(Box<Settings>),
    /// The program ends with this status (its messages printed).
    Exit(i32),
    /// The help, then status 1.
    Help(Box<Settings>),
}

/// One C-format number.
fn f(fmt: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(fmt.as_bytes(), v)).into_owned()
}

/// The arguments of one option: they come as they are; a missing one is `None`.
struct Args<'a> {
    argv: &'a [Vec<u8>],
    next: usize,
}

impl Args<'_> {
    fn take(&mut self) -> Option<Vec<u8>> {
        let v = self.argv.get(self.next).cloned();
        self.next += 1;
        v
    }
}

/// A name for a message: the argument or `(null)` (spec §2.2).
fn shown(a: &Option<Vec<u8>>) -> String {
    a.as_ref().map_or_else(
        || "(null)".to_owned(),
        |v| String::from_utf8_lossy(v).into_owned(),
    )
}

/// The options of recon-all's calls (`-bigventricles -smoothness` with its own flag), and those that say how many steps are
/// made. (`-T`, `-A`, `-L`, `-X` and `-N` are single letters.)
const USUAL: [&str; 15] = [
    "nobigventricles",
    "bigventricles",
    "smoothness",
    "smooth",
    "align-after",
    "mask",
    "levels",
    "min_avgs",
    "fixed",
    "threads",
    "t",
    "a",
    "l",
    "x",
    "n",
];

/// Parses the options of `argv` (`argv[0]` the program), printing their messages.
pub fn parse(p: &mut Process, argv: &[Vec<u8>], place: &Place) -> Parsed {
    let mut s = Settings::default();
    let mut i = 1;
    while i < argv.len() && argv[i].first() == Some(&b'-') {
        let arg = argv[i].clone();
        let opt = String::from_utf8_lossy(&arg[1..]).into_owned();
        let name = opt.to_ascii_lowercase();
        s.usual &= USUAL.contains(&name.as_str());
        let mut a = Args { argv, next: i + 1 };
        // FS-271: a number (or a file read at once) missing ends the program.
        macro_rules! num {
            () => {
                match a.take() {
                    Some(v) => v,
                    None => return needs_more(p, &arg),
                }
            };
        }
        // FS-271 (relay 34 of the spec): a missing name the option only keeps ends the program by
        // default as a missing number does; `reproduce` keeps FreeSurfer's `(null)`.
        macro_rules! kept {
            () => {
                match a.take() {
                    Some(v) => Some(v),
                    None if p.mode().reproduce() => {
                        p.note(
                            &larmorx_core::defects::FS_271,
                            "a missing name an option only keeps printed as (null) (FreeSurfer reads past the arguments)",
                        );
                        None
                    }
                    None => return needs_more(p, &arg),
                }
            };
        }
        let out = |p: &mut Process, line: String| {
            p.put_out(line.as_bytes());
            p.put_out(b"\n");
        };
        match name.as_str() {
            "dist" | "distance" => {
                let v = atof(&num!());
                out(p, format!("l_dist = {}", f("%2.2f", v)));
                s.extra.distance = v;
            }
            "gsmooth" => {
                let v = atof(&num!());
                out(
                    p,
                    format!(
                        "smoothing atlas with a Gaussian with sigma = {} mm",
                        f("%2.2f", v)
                    ),
                );
                s.smooth_atlas = Some(v);
            }
            "regularize" => {
                s.regularize = atof(&num!());
                out(
                    p,
                    format!(
                        "regularizing variance to be sigma+{}C(noise)",
                        f("%2.1f", s.regularize)
                    ),
                );
            }
            "twm" => {
                let v = kept!();
                out(
                    p,
                    format!(
                        "specifying temporal white matter using control points in {}",
                        shown(&v)
                    ),
                );
                s.temporal_points = Some(v.unwrap_or_else(|| b"(null)".to_vec()));
            }
            "max_grad" => {
                let v = atof(&num!());
                s.max_grad = f64::from(v as f32);
                out(
                    p,
                    format!(
                        "limiting max grad to be {} (scaling gradients that exceed this norm)",
                        f("%2.2f", v)
                    ),
                );
            }
            "lh" => {
                out(p, "removing right hemisphere labels".into());
                s.lh = true;
            }
            "rh" => {
                out(p, "removing left hemisphere labels".into());
                s.rh = true;
            }
            "from_atlas" => out(p, "morphing diagnostics from atlas".into()),
            "write_grad" => out(p, "writing gradients each iteration".into()),
            "nocerebellum" => {
                out(p, "removing cerebellum from atlas".into());
                s.nocerebellum = true;
            }
            "write_gca" => {
                let v = kept!();
                out(p, format!("writing gca to file name {}", shown(&v)));
                s.write_gca = Some(v.unwrap_or_else(|| b"(null)".to_vec()));
            }
            "min_avgs" => {
                s.min_averages = atoi(&num!());
                out(
                    p,
                    format!("setting min # of averages to {}", s.min_averages),
                );
            }
            "regularize_mean" => {
                s.regularize_mean = atof(&num!());
                out(
                    p,
                    format!(
                        "regularizing means to be {} u(global) + {} u(r)",
                        f("%2.2f", s.regularize_mean),
                        f("%2.2f", 1.0 - s.regularize_mean)
                    ),
                );
            }
            "scale_smoothness" => {
                let k = atoi(&num!());
                let not = if k != 0 { "" } else { "not " };
                out(
                    p,
                    format!(
                        "{not}scaling smooothness coefficient (default=1), and setting npasses=2"
                    ),
                );
                s.scale_smoothness = Some(k);
            }
            "nobright" => {
                out(p, "removing bright non-brain structures...".into());
                s.no_bright = true;
            }
            "bigventricles" => {
                out(p, "handling expanded ventricles...".into());
                s.big_ventricles = true;
            }
            "nobigventricles" => {
                out(p, "not handling expanded ventricles...".into());
                s.big_ventricles = false;
            }
            "uncompress" => {
                out(p, "parms.uncompress=1...".into());
                s.uncompress = true;
            }
            "secondpassrenorm" => {
                out(p, "performing 2nd-pass renormalization...".into());
                s.second_pass = true;
            }
            "renorm_map" | "renormalize_map" => {
                out(p, "renormalizing GCA to MAP estimate of means".into());
                s.by_label = true;
            }
            "read_lta" => {
                out(p, "reading LTA from <base-name>.lta".into());
                s.read_transforms = true;
            }
            "smooth" | "smoothness" => {
                let v = atof(&num!());
                s.l_smoothness = Some(v);
                out(p, format!("l_smoothness = {}", f("%2.2f", v)));
            }
            "samples" => {
                let v = kept!();
                out(p, format!("writing control points to {}...", shown(&v)));
            }
            "small" | "nsmall" => {
                s.nsmall = atoi(&num!());
                out(
                    p,
                    format!(
                        "allowing {} small steps before terminating integration",
                        s.nsmall
                    ),
                );
            }
            "fixed" => {
                s.integration = 1;
                out(p, "using fixed time-step integration".into());
            }
            "optimal" => {
                s.integration = 2;
                out(p, "using optimal time-step integration".into());
            }
            "noneg" => {
                s.noneg = atoi(&num!());
                let not = if s.noneg > 0 { "not" } else { "" };
                out(
                    p,
                    format!("{not} allowing temporary folds during numerical minimization"),
                );
            }
            "neg" => {
                let v = atoi(&num!());
                s.noneg = match v {
                    0 => 1,
                    1 => 0,
                    o => o,
                };
                let not = if s.noneg == 1 { "not" } else { "" };
                let rule = s.noneg;
                out(
                    p,
                    format!(
                        "{not} allowing temporary folds during numerical minimization ({rule})"
                    ),
                );
            }
            "isize" | "image_size" => {
                let v = atoi(&num!());
                out(p, format!("setting diagnostic image size to {v}"));
            }
            "wm" => {
                out(p, "registering white matter in initial pass...".into());
                s.white_first = true;
            }
            "tl" => {
                let v = kept!();
                out(
                    p,
                    format!("reading temporal lobe atlas from {}...", shown(&v)),
                );
                s.temporal_lobe = Some(v.unwrap_or_else(|| b"(null)".to_vec()));
            }
            "relabel" => {
                let v = atoi(&num!());
                let not = if v != 0 { "" } else { "not " };
                out(p, format!("{not}relabeling nodes with MAP estimates"));
                s.relabel = v != 0;
            }
            "relabel_avgs" => {
                let v = atoi(&num!());
                s.relabel_averages = v;
                out(
                    p,
                    format!("relabeling nodes with MAP estimates at avgs={v}"),
                );
            }
            "reset_avgs" => {
                s.reset_averages = atoi(&num!());
                out(
                    p,
                    format!("resetting metric properties at avgs={}", s.reset_averages),
                );
            }
            "reset" => {
                out(p, "resetting metric properties...".into());
                s.reset = true;
            }
            "vf" => {
                let v = kept!();
                out(p, format!("writing vector field to {}...", shown(&v)));
                s.vector_field = Some(v.unwrap_or_else(|| b"(null)".to_vec()));
            }
            "insert" => {
                // label intensity x y z whalf
                let mut v = [0i32; 6];
                for x in v.iter_mut() {
                    *x = atoi(&num!());
                }
                s.insertions.push(Insertion {
                    label: v[0],
                    intensity: v[1],
                    at: [v[2], v[3], v[4]],
                    half: v[5],
                });
                if s.insertions.len() > 20 {
                    p.error_printf(
                        larmorx_fs_core::process::codes::NO_MEMORY,
                        b"mri_ca_register: too many insertions (20) specified\n",
                    );
                    p.flush();
                    return Parsed::Exit(254);
                }
                out(
                    p,
                    format!(
                        "inserting label {} ({}) at ({}, {}, {}) with intensity = {}, in {} voxel nbhd",
                        v[0],
                        label_name(v[0]),
                        v[2],
                        v[3],
                        v[4],
                        v[1],
                        v[5]
                    ),
                );
            }
            "mask" => {
                let v = kept!();
                out(
                    p,
                    format!("using MR volume {} to mask input volume...", shown(&v)),
                );
                s.mask = v;
            }
            "threads" => {
                // C's sscanf %d: nothing read leaves the count unchanged
                if let Some(v) = scan_int(&num!()) {
                    s.threads = Some(v.max(1) as usize);
                }
            }
            "rusage" => {
                let _ = kept!();
            }
            "t2mask" => {
                let v = kept!();
                // (without a name its number is looked for past the arguments' end: 0, as what stands there is none)
                let t = if v.is_some() { atof(&num!()) } else { 0.0 };
                out(
                    p,
                    format!(
                        "using T2 volume {} thresholded at {} to mask input volume...",
                        shown(&v),
                        f("%f", t)
                    ),
                );
                s.t2_mask = Some(T2Mask {
                    segmentation: s.t2_mask.take().and_then(|m| m.segmentation),
                    image: v.unwrap_or_else(|| b"(null)".to_vec()),
                    least: t,
                });
            }
            "amask" => {
                let v = kept!();
                let w = kept!();
                let t = if w.is_some() { atof(&num!()) } else { 0.0 };
                out(
                    p,
                    format!(
                        "using aparc+aseg vol {} and T2 volume {} thresholded at {} to mask input volume...",
                        shown(&v),
                        shown(&w),
                        f("%f", t)
                    ),
                );
                let named = |v: Option<Vec<u8>>| v.unwrap_or_else(|| b"(null)".to_vec());
                s.t2_mask = Some(T2Mask {
                    segmentation: Some(named(v)),
                    image: named(w),
                    least: t,
                });
            }
            "diag" => {
                let v = num!();
                let made = std::fs::File::create(place.path(&v)).is_ok();
                if !made {
                    p.errno = 2;
                    let mut m = b"mri_ca_register: could not open diag file ".to_vec();
                    m.extend_from_slice(&v);
                    m.extend_from_slice(b" for writing");
                    p.error_printf(larmorx_fs_core::process::codes::NO_FILE, &m);
                    p.flush();
                    return Parsed::Exit(255);
                }
                out(
                    p,
                    format!(
                        "opening diag file {} for writing",
                        String::from_utf8_lossy(&v)
                    ),
                );
                s.diag = Some(v);
            }
            "tr" => {
                let v = atof(&num!());
                s.sequence[0] = Some(v);
                out(p, format!("using TR={} msec", f("%2.1f", v)));
            }
            "te" => {
                let v = atof(&num!());
                s.sequence[1] = Some(v);
                out(p, format!("using TE={} msec", f("%2.1f", v)));
            }
            "alpha" => {
                let v = atof(&num!());
                s.sequence[2] = Some(v);
                out(p, format!("using alpha={} degrees", f("%2.0f", v)));
            }
            "example" => {
                let t1 = kept!();
                let seg = kept!();
                out(
                    p,
                    format!(
                        "using {} and {} as example T1 and segmentations respectively.",
                        shown(&t1),
                        shown(&seg)
                    ),
                );
                s.example = Some([t1, seg].map(|v| v.unwrap_or_else(|| b"(null)".to_vec())));
            }
            "fsamples" | "isamples" => {
                let v = kept!();
                out(
                    p,
                    format!("writing transformed control points to {}...", shown(&v)),
                );
            }
            "nsamples" => {
                let v = kept!();
                out(
                    p,
                    format!(
                        "writing  transformed normalization control points to {}...",
                        shown(&v)
                    ),
                );
            }
            "contrast" => out(p, "using contrast to find labels...".into()),
            "renorm" | "renormalize" => {
                let v = kept!();
                out(
                    p,
                    format!(
                        "renormalizing using predicted intensity values in {}...",
                        shown(&v)
                    ),
                );
                s.renormalize = Some(v.unwrap_or_else(|| b"(null)".to_vec()));
            }
            "flash" => {
                out(
                    p,
                    "using FLASH forward model to predict intensity values...".into(),
                );
                s.flash = true;
            }
            "flash_parms" => {
                let v = kept!();
                out(
                    p,
                    format!(
                        "using FLASH forward model and tissue parms in {} to predict intensity values...",
                        shown(&v)
                    ),
                );
                s.tissue_file = Some(v.unwrap_or_else(|| b"(null)".to_vec()));
            }
            "transonly" => out(p, "only computing translation parameters...".into()),
            "write_mean" => {
                let v = kept!();
                out(p, format!("writing gca means to {}...", shown(&v)));
            }
            "prior" => {
                let v = atof(&num!());
                out(p, format!("using prior threshold {}", f("%2.2f", v)));
            }
            "novar" => {
                s.use_variance = false;
                out(p, "not using variance estimates".into());
            }
            "usevar" => {
                s.use_variance = true;
                out(p, "using variance estimates".into());
            }
            "dt" => {
                s.dt = atof(&num!());
                out(p, format!("dt = {}", f("%2.2e", s.dt)));
            }
            "tol" => {
                let v = atof(&num!());
                s.tol = Some(v);
                out(p, format!("tol = {}", f("%2.2e", v)));
            }
            "center" => out(p, "using GCA centroid as origin of transform".into()),
            "noscale" => out(p, "disabling scaling...".into()),
            "levels" => {
                let v = atoi(&num!());
                s.levels = if v < 0 {
                    3
                } else if v >= 20 {
                    20
                } else {
                    v
                };
                out(p, format!("levels = {v}"));
            }
            "likelihood" => {
                let v = atof(&num!());
                out(p, format!("l_likelihood = {}", f("%2.2f", v)));
                s.extra.likelihood = v;
            }
            "loglikelihood" | "ll" => {
                s.l_log_likelihood = atof(&num!());
                out(
                    p,
                    format!("l_log_likelihood = {}", f("%2.2f", s.l_log_likelihood)),
                );
            }
            "label" => {
                s.l_label = atof(&num!());
                out(p, format!("l_label = {}", f("%2.2f", s.l_label)));
            }
            "map" => {
                let v = atof(&num!());
                out(p, format!("l_map = {}", f("%2.2f", v)));
                s.extra.map = v;
            }
            "ldist" | "label_dist" => {
                s.label_dist = atof(&num!());
                out(p, format!("label_dist = {}", f("%2.2f", s.label_dist)));
            }
            "reduce" => {
                let v = atoi(&num!());
                out(
                    p,
                    format!("reducing input images {v} times before aligning..."),
                );
            }
            "debug_node" => {
                let v = [atoi(&num!()), atoi(&num!()), atoi(&num!())];
                out(p, format!("debugging node ({}, {}, {})", v[0], v[1], v[2]));
            }
            "snapshots" => {
                let v = [atoi(&num!()), atoi(&num!()), atoi(&num!())];
                out(
                    p,
                    format!(
                        "writing snapshots of planes through ({}, {}, {})",
                        v[0], v[1], v[2]
                    ),
                );
            }
            "read_intensities" | "ri" => {
                let v = kept!().unwrap_or_else(|| b"(null)".to_vec());
                if s.intensity_files.len() >= 100 {
                    // FS-273 (rule B, both modes)
                    p.error_printf(
                        larmorx_fs_core::process::codes::UNSUPPORTED,
                        b"mri_ca_register: too many intensity files specified (max 100)\n",
                    );
                    p.flush();
                    return Parsed::Exit(253);
                }
                out(
                    p,
                    format!(
                        "reading intensity scaling from {}...",
                        String::from_utf8_lossy(&v)
                    ),
                );
                s.intensity_files.push(v);
            }
            "debug_voxel" => {
                let v = [atoi(&num!()), atoi(&num!()), atoi(&num!())];
                out(p, format!("debugging voxel ({}, {}, {})", v[0], v[1], v[2]));
            }
            "norm" => {
                let v = kept!();
                out(
                    p,
                    format!("intensity normalizing and writing to {}...", shown(&v)),
                );
            }
            "avgs" => {
                let v = atoi(&num!());
                p.put_err(
                    format!("applying mean filter {v} times to conditional densities...\n")
                        .as_bytes(),
                );
            }
            "cross-sequence" | "cross_sequence" | "cross-sequence-new" | "cross_sequence_new" => {
                out(p, "registering sequences, equivalent to:".into());
                out(p, "\t-renormalize".into());
                out(p, "\t-avgs 2".into());
                out(p, "\t-regularize 0.500".into());
                s.regularize = 0.5;
                if name.ends_with("new") {
                    s.by_tissue = true;
                } else {
                    s.by_label = true;
                }
            }
            "align-cross-sequence" | "align" | "align-after" => {
                out(
                    p,
                    "renormalizing sequences with structure alignment, equivalent to:".into(),
                );
                out(p, "\t-renormalize".into());
                out(p, "\t-regularize_mean 0.500".into());
                out(p, "\t-regularize 0.500".into());
                s.regularize = 0.5;
                s.regularize_mean = 0.5;
                s.least_ratio = 1e-6;
                // (the last one given counts)
                s.align_after = name == "align-after";
                s.align_before = !s.align_after;
                // (asked for again, it makes its new start again: `-no-re-init` counts after it alone, relay 50)
                s.same_start = false;
            }
            "no-re-init" | "no-reinit" | "no_re_init" => s.same_start = true,
            "area" => {
                let v = atof(&num!());
                out(p, format!("using l_area={}", f("%2.3f", v)));
                s.extra.area = v;
            }
            "rthresh" => {
                let v = atof(&num!());
                out(
                    p,
                    format!("using compression ratio threshold = {}...", f("%2.3f", v)),
                );
                s.least_ratio = v;
            }
            "invert-and-save" => {
                let named = |v: Option<Vec<u8>>| v.unwrap_or_else(|| b"(null)".to_vec());
                let m = named(kept!());
                let o = named(kept!());
                s.invert_and_save = Some((m, o));
                // §2.5: handled while the options are read; options after it are not read.
                return Parsed::Done(Box::new(s));
            }
            "histo-norm" => {
                out(
                    p,
                    "using prior subject histograms for initial GCA renormalization".into(),
                );
                s.by_subjects = true;
            }
            _ => {
                // the first character alone, upper-cased (§2.2, §2.4)
                let c = arg.get(1).copied().unwrap_or(0).to_ascii_uppercase();
                match c {
                    b'?' | b'H' | b'U' => return Parsed::Help(Box::new(s)),
                    b'L' => {
                        let m = kept!();
                        let l = kept!();
                        out(
                            p,
                            format!(
                                "reading previously computed atlas xform {} and applying inverse registration {}",
                                shown(&m),
                                shown(&l)
                            ),
                        );
                        s.from_morph = m.map(|m| (m, l));
                    }
                    b'J' => {
                        s.l_jacobian = atof(&num!());
                        out(p, format!("using l_jacobian={}", f("%2.3f", s.l_jacobian)));
                    }
                    b'A' => {
                        s.averages = atoi(&num!());
                        out(
                            p,
                            format!("smoothing gradient with {} averages...", s.averages),
                        );
                    }
                    b'Z' => {
                        s.zero_nodes = atoi(&num!());
                        let not = if s.zero_nodes == 0 { "" } else { "NOT " };
                        out(p, format!("{not}disabling zero nodes"));
                    }
                    b'F' => {
                        let v = kept!();
                        out(
                            p,
                            format!("reading manually defined control points from {}", shown(&v)),
                        );
                    }
                    b'X' => {
                        let v = kept!();
                        out(
                            p,
                            format!("reading previous transform from {}...", shown(&v)),
                        );
                        s.from_morph = v.map(|v| (v, None));
                    }
                    b'K' => {
                        s.exp_k = atof(&num!());
                        out(
                            p,
                            format!(
                                "setting exp_k to {} (default={})",
                                f("%2.2f", s.exp_k),
                                f("%2.2f", 20.0)
                            ),
                        );
                    }
                    b'T' => {
                        let v = num!();
                        match read_transform(p, &v, place) {
                            Ok(m) => {
                                out(
                                    p,
                                    format!(
                                        "using previously computed transform {}",
                                        String::from_utf8_lossy(&v)
                                    ),
                                );
                                s.transform = Some((v, m));
                            }
                            Err(status) => return Parsed::Exit(status),
                        }
                    }
                    b'B' => {
                        let v = atof(&num!());
                        out(
                            p,
                            format!("blurring input image with sigma={}", f("%2.3f", v)),
                        );
                        s.blur = Some(v);
                    }
                    b'V' => {
                        // FreeSurfer's diagnostic index: never above 0 here (no effect).
                        let _ = num!();
                    }
                    b'S' => {
                        s.sigma = atof(&num!());
                        out(
                            p,
                            format!(
                                "using sigma={} as upper bound on blurring.",
                                f("%2.3f", s.sigma)
                            ),
                        );
                    }
                    b'N' => {
                        s.niterations = atoi(&num!());
                        out(p, format!("niterations = {}", s.niterations));
                    }
                    b'W' => {
                        let v = atoi(&num!());
                        out(p, format!("write iterations = {v}"));
                    }
                    b'P' => {
                        let v = atof(&num!());
                        out(
                            p,
                            format!(
                                "using top {}% wm points as control points....",
                                f("%2.1f", 100.0 * v)
                            ),
                        );
                    }
                    b'M' => {
                        s.momentum = atof(&num!());
                        out(p, format!("momentum = {}", f("%2.2f", s.momentum)));
                    }
                    _ => {
                        out(
                            p,
                            format!("unknown option {}", String::from_utf8_lossy(&arg)),
                        );
                        p.flush();
                        return Parsed::Exit(1);
                    }
                }
            }
        }
        i = a.next;
    }
    s.names = argv.get(i..).map(|v| v.to_vec()).unwrap_or_default();
    Parsed::Done(Box::new(s))
}

/// FS-271: an option given fewer arguments than it takes (rule B); `reproduce`: FreeSurfer's crash.
fn needs_more(p: &mut Process, arg: &[u8]) -> Parsed {
    p.note(
        &larmorx_core::defects::FS_271,
        "an option given fewer arguments than it takes ends the program with a message (FreeSurfer reads past the arguments and crashes)",
    );
    if p.mode().reproduce() {
        return Parsed::Exit(crate::program::CRASH);
    }
    let mut m = b"mri_ca_register: option ".to_vec();
    m.extend_from_slice(arg);
    m.extend_from_slice(b" needs more arguments\n");
    p.flush();
    p.put_err(&m);
    Parsed::Exit(1)
}

/// The transform's file (and the volumes it names) read from a call's folder.
pub(crate) struct From<'a>(pub(crate) &'a Place);

impl TransformInputs for From<'_> {
    fn read_file(&mut self, name: &[u8]) -> Result<Vec<u8>, i32> {
        FileSystem.read_file(&os_bytes(self.0.path(name).as_os_str()))
    }

    fn volume_geometry(&mut self, p: &mut Process, name: &[u8]) -> Result<Found, Stop> {
        FileSystem.volume_geometry(p, &os_bytes(self.0.path(name).as_os_str()))
    }

    fn volume_header(
        &mut self,
        p: &mut Process,
        name: &[u8],
        kind: i32,
    ) -> Result<Option<Mri>, Stop> {
        FileSystem.volume_header(p, &os_bytes(self.0.path(name).as_os_str()), kind)
    }

    fn is_dir(&mut self, name: &[u8]) -> bool {
        FileSystem.is_dir(&os_bytes(self.0.path(name).as_os_str()))
    }

    fn opens(&mut self, name: &[u8]) -> Result<(), i32> {
        FileSystem.opens(&os_bytes(self.0.path(name).as_os_str()))
    }
}

/// `-T`'s transform read at once (spec §2.4, §3.4): its first matrix, refused when it is RAS to
/// RAS; the error's exit status otherwise.
fn read_transform(p: &mut Process, name: &[u8], place: &Place) -> Result<[[f32; 4]; 4], i32> {
    use larmorx_fs_core::mri::lta::lta_type;
    use larmorx_fs_core::process::codes;
    let lta = match p.lta_read_ex(name, &mut From(place)) {
        Ok(Some(l)) => l,
        Ok(None) => {
            let mut m = b"mri_ca_register: could not read transform file ".to_vec();
            m.extend_from_slice(name);
            p.error_printf(codes::BAD_FILE, &m);
            p.flush();
            return Err(larmorx_fs_core::messages::exit_status(codes::BAD_FILE));
        }
        Err(stop) => {
            p.flush();
            return Err(stop.status());
        }
    };
    if lta.kind == lta_type::LINEAR_RAS_TO_RAS {
        let mut m = b"mri_ca_register: transform ".to_vec();
        m.extend_from_slice(name);
        m.extend_from_slice(b" is RAS to RAS, cannot be used\n");
        p.errno = 0;
        p.error_printf(codes::BAD_PARM, &m);
        p.flush();
        return Err(larmorx_fs_core::messages::exit_status(codes::BAD_PARM));
    }
    let mut out = [[0f32; 4]; 4];
    if let Some(m) = lta.xforms.first().and_then(|x| x.m_l.as_ref()) {
        for (r, row) in out.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = m.at(r as i32 + 1, c as i32 + 1);
            }
        }
    }
    Ok(out)
}

/// C's `sscanf(s, "%d", &n)`: the number read (its low 32 bits), `None` when nothing is read.
pub(crate) fn scan_int(s: &[u8]) -> Option<i32> {
    let (v, used) = larmorx_core::cscan::strtol10(s);
    (used > 0).then_some(v as i32)
}
