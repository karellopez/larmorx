// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/freesurfer-mri-em-register.md` §2.2, §2.3; the rows of the options spec's
//! §1): an option's name in upper case is compared with the names as a whole, then its first letter
//! alone decides; each prints its message as it is read.

use larmorx_core::defects::{FS_1375, FS_1381};
use larmorx_fs_core::Process;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::mri::lta::Lta;
use larmorx_fs_core::process::codes;

use crate::cli::{From, scan_int};
use crate::mgh::Place;
use crate::names::label_name;

/// A transform's 4 x 4 matrix, row by row.
pub type Rows = [[f32; 4]; 4];

/// The settings the command line gives; the defaults are the spec's §2.3's.
#[derive(Clone, Debug)]
pub struct Settings {
    /// `-uns`, `-skull`: the unknown samples' neighbourhood.
    pub unknown_spacing: i32,
    /// `-mask`'s file.
    pub mask: Option<Vec<u8>>,
    /// `-clamp`: a sample's log probability is at least its negative (6; 2000 for several inputs).
    pub clamp: Option<f64>,
    /// `-prior`: the thinned samples' prior threshold.
    pub prior: f64,
    /// `-spacing`, `-scales`.
    pub spacing: i32,
    pub scales: i32,
    /// `-max_angle` (radians), `-max_scale`, `-trans`, `-steps`, `-nscales`.
    pub max_angle: f64,
    pub max_scale: f64,
    pub trans: f64,
    pub angle_steps: i32,
    pub scale_steps: Option<i32>,
    /// `-tol` (`None`: 0.001 in the search, 1e-5 in the alignment).
    pub tol: Option<f64>,
    /// `-rigid`.
    pub rigid: bool,
    /// `-noiscale`, `-iscale`.
    pub no_intensity_scale: bool,
    pub intensity_scale: f64,
    /// `-t`, `-l`: the starting transform, and the (first) file's array, which the output keeps.
    pub start: Option<Rows>,
    pub array: Option<Lta>,
    /// `-novar`.
    pub novar: bool,
    /// The labels taken out of the atlas (`-lh`, `-rh`, `-nocerebellum`).
    pub no_right: bool,
    pub no_left: bool,
    pub no_cerebellum: bool,
    /// `-lscale`: the labels' scales.
    pub label_scales: Vec<(i32, f64)>,
    /// `-b`: the input's blur.
    pub blur: f64,
    /// `-threads`.
    pub threads: Option<i32>,
    /// `-n`, `-dt`, `-m`: printed by the alignments.
    pub iterations: i32,
    pub dt: f64,
    pub momentum: f64,
    /// `-intensity`, `-dist`, `-area`, `-nlarea`.
    pub weights: Weights,
    /// `-vent_spacing`, `-bigvent`: how far (mm) white matter's samples stay from the ventricles.
    pub vent_spacing: i32,
    /// `-var`, `-robust`, `-exvivo`: another criterion of the search (`-robust` before `-var`).
    pub by_variance: bool,
    pub robust: bool,
    pub exvivo: bool,
    /// `-baby`, `-renorm`, `-example` (the T1, the segmentation), `-insert`.
    pub baby: bool,
    pub renorm: Option<Vec<u8>>,
    pub example: Option<[Vec<u8>; 2]>,
    pub insertions: Vec<Insertion>,
    /// `-t2mask`, `-amask`: the T2, the segmentation, the threshold.
    pub t2: Option<(Vec<u8>, Option<Vec<u8>>, f64)>,
    /// `-samples`, `-fsamples`, `-nsamples`, `-write_mean`.
    pub samples: Option<Vec<u8>>,
    pub placed_samples: Option<Vec<u8>>,
    pub norm_samples: Option<Vec<u8>>,
    pub mean_file: Option<Vec<u8>>,
    /// `-norm`, `-f` (its control points), `-p` (the share of the samples that become such).
    pub norm: Option<Vec<u8>>,
    pub control_points: Option<Vec<u8>>,
    pub share: f64,
    /// `-d` (voxels), `-r` (degrees): the input moved and turned first.
    pub moves: [f64; 3],
    pub turns: [f64; 3],
    /// `-flash`, `-nomap`, `-flash_parms`; `-tr`, `-te`, `-alpha` (radians).
    pub flash: bool,
    pub nomap: bool,
    pub tissue_file: Option<Vec<u8>>,
    pub tr: Option<f64>,
    pub te: Option<f64>,
    pub alpha: Option<f64>,
    /// `-w`: snapshots at every so many steps.
    pub snapshots: i32,
    /// `-debug_voxel`, `-debug_label`.
    pub shown: super::flash::Shown,
    /// `-contrast`.
    pub contrast: bool,
    /// The names after the options (inputs, atlas, output).
    pub names: Vec<Vec<u8>>,
}

/// One structure put into the atlas by hand (`-insert`).
#[derive(Clone, Copy, Debug)]
pub struct Insertion {
    pub label: i32,
    pub intensity: i32,
    /// The voxel of the input, and how far the cube around it reaches.
    pub at: [i32; 3],
    pub half: i32,
}

impl Insertion {
    /// The line that tells of it.
    pub fn text(&self) -> String {
        let [x, y, z] = self.at;
        format!(
            "inserting label {} ({}) at ({x}, {y}, {z}) with intensity = {}",
            self.label,
            label_name(self.label),
            self.intensity
        )
    }
}

/// The alignments' weights: the intensity term's scales the gradient, the others are printed.
#[derive(Clone, Copy, Debug)]
pub struct Weights {
    pub intensity: f64,
    pub distance: f64,
    pub area: f64,
    pub nonlinear_area: f64,
}

impl Weights {
    /// The lines an alignment prints of them (those that are not 0; `whole`: with the compression's
    /// beside the distance's, as on standard output; observed).
    pub fn lines(&self, whole: bool) -> String {
        let mut v = vec![format!("l_intensity = {}", f("%2.4f", self.intensity))];
        if whole && self.distance != 0.0 {
            v.push("l_compression = 0.0000".to_owned());
        }
        for (name, w) in [
            ("dist", self.distance),
            ("area", self.area),
            ("nlarea", self.nonlinear_area),
        ] {
            if w != 0.0 {
                v.push(format!("l_{name} = {}", f("%2.4f", w)));
            }
        }
        v.join("\n")
    }
}

impl Default for Weights {
    fn default() -> Weights {
        Weights {
            intensity: 1.0,
            distance: 0.0,
            area: 0.0,
            nonlinear_area: 0.0,
        }
    }
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            unknown_spacing: 1,
            mask: None,
            clamp: None,
            prior: 0.5,
            spacing: 8,
            scales: 1,
            max_angle: 30f64.to_radians(),
            max_scale: 0.15,
            trans: 30.0,
            angle_steps: 5,
            scale_steps: None,
            tol: None,
            rigid: false,
            no_intensity_scale: false,
            intensity_scale: 1.0,
            start: None,
            array: None,
            novar: false,
            no_right: false,
            no_left: false,
            no_cerebellum: false,
            label_scales: Vec::new(),
            blur: 0.0,
            threads: None,
            iterations: 25,
            dt: 5e-6,
            momentum: 0.8,
            weights: Weights::default(),
            vent_spacing: 0,
            by_variance: false,
            robust: false,
            exvivo: false,
            baby: false,
            renorm: None,
            example: None,
            insertions: Vec::new(),
            t2: None,
            samples: None,
            placed_samples: None,
            norm_samples: None,
            mean_file: None,
            norm: None,
            control_points: None,
            share: 0.25,
            moves: [0.0; 3],
            turns: [0.0; 3],
            flash: false,
            nomap: false,
            tissue_file: None,
            tr: None,
            te: None,
            alpha: None,
            snapshots: 0,
            shown: super::flash::Shown::default(),
            contrast: false,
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
    Help,
}

/// One number in a C format.
pub fn f(fmt: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(fmt.as_bytes(), v)).into_owned()
}

/// The names of more than a letter, with how many values each takes.
const NAMES: &[(&str, usize)] = &[
    ("DIST", 1),
    ("DISTANCE", 1),
    ("NOMAP", 0),
    ("BIGVENT", 0),
    ("VAR", 0),
    ("LSCALE", 2),
    ("CLAMP", 1),
    ("ROBUST", 0),
    ("FLASH", 0),
    ("MAX_ANGLE", 1),
    ("MAX_SCALE", 1),
    ("LH", 0),
    ("RH", 0),
    ("EXVIVO", 0),
    ("BABY", 0),
    ("INSERT", 6),
    ("T2MASK", 2),
    ("AMASK", 3),
    ("THREADS", 1),
    ("MASK", 1),
    ("SKULL", 0),
    ("RUSAGE", 1),
    ("NOCEREBELLUM", 0),
    ("RIGID", 0),
    ("UNS", 1),
    ("VENT_SPACING", 1),
    ("DIAG", 1),
    ("DEBUG_VOXEL", 3),
    ("DEBUG_LABEL", 1),
    ("TR", 1),
    ("TE", 1),
    ("ALPHA", 1),
    ("EXAMPLE", 2),
    ("SAMPLES", 1),
    ("FSAMPLES", 1),
    ("ISAMPLES", 1),
    ("NSAMPLES", 1),
    ("CONTRAST", 0),
    ("RENORM", 1),
    ("RENORMALIZE", 1),
    ("FLASH_PARMS", 1),
    ("TRANSONLY", 0),
    ("WRITE_MEAN", 1),
    ("PRIOR", 1),
    ("SPACING", 1),
    ("SCALES", 1),
    ("NSCALES", 1),
    ("NOVAR", 0),
    ("DT", 1),
    ("TOL", 1),
    ("CENTER", 0),
    ("NOSCALE", 0),
    ("NOISCALE", 0),
    ("ISCALE", 1),
    ("NUM", 1),
    ("AREA", 1),
    ("NLAREA", 1),
    ("LEVELS", 1),
    ("INTENSITY", 1),
    ("CORR", 1),
    ("REDUCE", 1),
    ("NORM", 1),
    ("TRANS", 1),
    ("STEPS", 1),
];
/// The single letters, with how many values each takes.
const LETTERS: &[(&str, usize)] = &[
    ("D", 3),
    ("R", 3),
    ("T", 1),
    ("B", 1),
    ("S", 1),
    ("V", 1),
    ("N", 1),
    ("W", 1),
    ("P", 1),
    ("M", 1),
    ("L", 2),
    ("F", 1),
];
/// Options whose value is a name FreeSurfer only keeps: a missing one is printed as `(null)` there
/// (FS-1375).
const KEPT: &[&str] = &[
    "MASK",
    "DIAG",
    "SAMPLES",
    "FSAMPLES",
    "ISAMPLES",
    "NSAMPLES",
    "RENORM",
    "RENORMALIZE",
    "FLASH_PARMS",
    "WRITE_MEAN",
    "NORM",
    "F",
    "EXAMPLE",
    "RUSAGE",
];

/// Parses the options of `argv` (`argv[0]` the program), printing their messages.
pub fn parse(p: &mut Process, argv: &[Vec<u8>], place: &Place) -> Parsed {
    let mut s = Settings::default();
    let mut i = 1;
    while i < argv.len() && argv[i].first() == Some(&b'-') {
        let upper = String::from_utf8_lossy(&argv[i][1..]).to_ascii_uppercase();
        if upper == "-HELP" || upper == "-USAGE" {
            return Parsed::Help;
        }
        let letter: String = upper.chars().take(1).collect();
        let found = NAMES
            .iter()
            .find(|(n, _)| *n == upper)
            .or_else(|| LETTERS.iter().find(|(n, _)| *n == letter));
        let Some(&(name, count)) = found else {
            if matches!(letter.as_str(), "?" | "H" | "U") {
                return Parsed::Help;
            }
            p.put_out(format!("unknown option -{upper}\n").as_bytes());
            return Parsed::Exit(1);
        };
        let given: Vec<Option<Vec<u8>>> =
            (0..count).map(|k| argv.get(i + 1 + k).cloned()).collect();
        if given.iter().any(Option::is_none) {
            p.note(
                &FS_1375,
                "an option without its value (FreeSurfer reads past its arguments)",
            );
            let reproduce = p.mode().reproduce();
            if !(reproduce && KEPT.contains(&name)) {
                p.flush();
                if reproduce {
                    return Parsed::Exit(139);
                }
                let mut m = b"mri_em_register: option ".to_vec();
                m.extend_from_slice(&argv[i]);
                let plural = if count == 1 { "" } else { "s" };
                m.extend_from_slice(format!(" needs {count} value{plural}\n").as_bytes());
                p.put_err(&m);
                return Parsed::Exit(1);
            }
        }
        if let Some(status) = option(p, &mut s, name, &given, place) {
            p.flush();
            return Parsed::Exit(status);
        }
        i += 1 + count;
    }
    s.names = argv.get(i..).unwrap_or(&[]).to_vec();
    Parsed::Done(Box::new(s))
}

/// One option's effect and message; the exit status of an option that ends the program.
fn option(
    p: &mut Process,
    s: &mut Settings,
    name: &str,
    given: &[Option<Vec<u8>>],
    place: &Place,
) -> Option<i32> {
    let text = |k: usize| {
        given[k].as_ref().map_or_else(
            || "(null)".to_owned(),
            |v| String::from_utf8_lossy(v).into_owned(),
        )
    };
    let num = |k: usize| given[k].as_ref().map_or(0.0, |v| atof(v));
    let int = |k: usize| given[k].as_ref().map_or(0, |v| atoi(v));
    let name_of = |k: usize| given[k].clone().unwrap_or_else(|| b"(null)".to_vec());
    let line = match name {
        "DIST" | "DISTANCE" => {
            s.weights.distance = num(0);
            format!("l_dist = {}", f("%2.2f", num(0)))
        }
        "RUSAGE" => String::new(),
        "NOMAP" => {
            s.nomap = true;
            String::new()
        }
        "BIGVENT" => {
            s.vent_spacing = 30;
            "handling expanded ventricles with vent_spacing = 30".to_owned()
        }
        "VAR" => {
            s.by_variance = true;
            "minimizing within-label intensity variance".to_owned()
        }
        "ROBUST" => {
            s.robust = true;
            String::new()
        }
        "LSCALE" => {
            s.label_scales.push((int(0), num(1)));
            let label = label_name(int(0));
            format!("scaling label {label} by {}", f("%2.2f", num(1)))
        }
        "CLAMP" => {
            s.clamp = Some(num(0));
            format!("setting robust clamp to {}", f("%2.3f", num(0)))
        }
        "FLASH" => {
            s.flash = true;
            "using FLASH forward model to predict intensity values...".to_owned()
        }
        "MAX_ANGLE" => {
            s.max_angle = num(0).to_radians();
            let v = f("%2.2f", num(0));
            format!("using {v} deg as max angle for rotational search")
        }
        "MAX_SCALE" => {
            s.max_scale = num(0);
            format!(
                "using {}% as max scaling delta ([{} {}])",
                f("%2.2f", 100.0 * s.max_scale),
                f("%2.3f", 1.0 - s.max_scale),
                f("%2.3f", 1.0 + s.max_scale)
            )
        }
        "LH" => {
            s.no_right = true;
            "removing right hemisphere labels".to_owned()
        }
        "RH" => {
            s.no_left = true;
            "removing left hemisphere labels".to_owned()
        }
        "EXVIVO" => {
            s.exvivo = true;
            "assuming input is ex vivo image with unknown conditional distributions".to_owned()
        }
        "BABY" => {
            s.baby = true;
            "using baby brain intensity model".to_owned()
        }
        "INSERT" => {
            // the 21st ends the program (the options spec's §1)
            if s.insertions.len() >= 20 {
                p.errno = 0;
                p.error_printf(
                    codes::NO_MEMORY,
                    b"mri_em_register: too many insertions (20) specified\n",
                );
                p.flush();
                return Some(larmorx_fs_core::messages::exit_status(codes::NO_MEMORY));
            }
            let one = Insertion {
                label: int(0),
                intensity: int(1),
                at: [int(2), int(3), int(4)],
                half: int(5),
            };
            s.insertions.push(one);
            one.text()
        }
        "T2MASK" => {
            s.t2 = Some((name_of(0), None, num(1)));
            format!(
                "using T2 volume {} thresholded at {} to mask input volume...",
                text(0),
                f("%f", num(1))
            )
        }
        "AMASK" => {
            s.t2 = Some((name_of(1), Some(name_of(0)), num(2)));
            format!(
                "using aparc+aseg vol {} and T2 volume {} thresholded at {} to mask input volume...",
                text(0),
                text(1),
                f("%f", num(2))
            )
        }
        "THREADS" => {
            if let Some(n) = given[0].as_ref().and_then(|v| scan_int(v)) {
                s.threads = Some(n);
            }
            format!("threads {}", s.threads.unwrap_or(1))
        }
        "MASK" => {
            s.mask = Some(given[0].clone().unwrap_or_else(|| b"(null)".to_vec()));
            format!("using MR volume {} to mask input volume...", text(0))
        }
        "SKULL" => {
            s.unknown_spacing = 5;
            "aligning to atlas containing skull, setting unknown_nbr_spacing = 5".to_owned()
        }
        "NOCEREBELLUM" => {
            s.no_cerebellum = true;
            "removing cerebellum from atlas".to_owned()
        }
        "RIGID" => {
            s.rigid = true;
            "constraining transform to be rigid".to_owned()
        }
        "UNS" => {
            s.unknown_spacing = int(0);
            format!("setting unknown_nbr_spacing = {}", s.unknown_spacing)
        }
        "VENT_SPACING" => {
            s.vent_spacing = int(0);
            format!(
                "disallowing WM voxels within {} mm of ventricles in atlas (useful for big ventricles)",
                int(0)
            )
        }
        "DIAG" => {
            let file = given[0].clone().unwrap_or_else(|| b"(null)".to_vec());
            if let Err(e) = std::fs::File::create(place.path(&file)) {
                p.errno = e.raw_os_error().unwrap_or(2);
                let mut m = b"mri_em_register: could not open diag file ".to_vec();
                m.extend_from_slice(&file);
                m.extend_from_slice(b" for writing");
                p.error_printf(codes::NO_FILE, &m);
                p.flush();
                return Some(larmorx_fs_core::messages::exit_status(codes::NO_FILE));
            }
            format!("opening diag file {} for writing", text(0))
        }
        "DEBUG_VOXEL" => {
            s.shown.voxel = Some([int(0), int(1), int(2)]);
            format!("debugging voxel ({}, {}, {})", int(0), int(1), int(2))
        }
        "DEBUG_LABEL" => {
            s.shown.label = Some(int(0));
            format!("debugging label {} ({})", label_name(int(0)), int(0))
        }
        "TR" => {
            s.tr = Some(num(0));
            format!("using TR={} msec", f("%2.1f", num(0)))
        }
        "TE" => {
            s.te = Some(num(0));
            format!("using TE={} msec", f("%2.1f", num(0)))
        }
        "ALPHA" => {
            s.alpha = Some(num(0).to_radians());
            format!("using alpha={} degrees", f("%2.0f", num(0)))
        }
        "EXAMPLE" => {
            s.example = Some([name_of(0), name_of(1)]);
            format!(
                "using {} and {} as example T1 and segmentations respectively.",
                text(0),
                text(1)
            )
        }
        "SAMPLES" => {
            s.samples = Some(name_of(0));
            format!("writing control points to {}...", text(0))
        }
        "FSAMPLES" | "ISAMPLES" => {
            s.placed_samples = Some(name_of(0));
            format!("writing transformed control points to {}...", text(0))
        }
        "NSAMPLES" => {
            s.norm_samples = Some(name_of(0));
            format!(
                "writing  transformed normalization control points to {}...",
                text(0)
            )
        }
        "CONTRAST" => {
            s.contrast = true;
            "using contrast to find labels...".to_owned()
        }
        "RENORM" | "RENORMALIZE" => {
            s.renorm = Some(name_of(0));
            format!(
                "renormalizing using predicted intensity values in {}...",
                text(0)
            )
        }
        "FLASH_PARMS" => {
            s.tissue_file = Some(name_of(0));
            format!(
                "using FLASH forward model and tissue parms in {} to predict intensity values...",
                text(0)
            )
        }
        "TRANSONLY" => "only computing translation parameters...".to_owned(),
        "WRITE_MEAN" => {
            s.mean_file = Some(name_of(0));
            format!("writing gca means to {}...", text(0))
        }
        "PRIOR" => {
            s.prior = num(0);
            format!("using prior threshold {}", f("%2.2f", s.prior))
        }
        "SPACING" => {
            s.spacing = int(0);
            format!("using max GCA spacing {}...", s.spacing)
        }
        "SCALES" => {
            s.scales = int(0);
            let n = s.scales;
            format!("finding optimal linear transform over {n} scales...")
        }
        "NSCALES" => {
            s.scale_steps = Some(int(0));
            format!("sampling scaling {} times at each scale", int(0))
        }
        "NOVAR" => {
            s.novar = true;
            "not using variance estimates".to_owned()
        }
        "DT" => {
            s.dt = num(0);
            format!("dt = {}", f("%2.2e", s.dt))
        }
        "TOL" => {
            s.tol = Some(num(0));
            format!("tol = {}", f("%2.2e", num(0)))
        }
        "CENTER" => "using GCA centroid as origin of transform".to_owned(),
        "NOSCALE" => "disabling scaling...".to_owned(),
        "NOISCALE" => {
            s.no_intensity_scale = true;
            "disabling intensity scaling...".to_owned()
        }
        "ISCALE" => {
            // (the given scale in place of the histograms')
            s.no_intensity_scale = true;
            s.intensity_scale = num(0);
            format!("scaling image intensities by {}", f("%2.3f", num(0)))
        }
        "NUM" => format!("finding a total of {} linear transforms", int(0)),
        "AREA" => {
            s.weights.area = num(0);
            format!("l_area = {}", f("%2.2f", num(0)))
        }
        "NLAREA" => {
            s.weights.nonlinear_area = num(0);
            format!("l_nlarea = {}", f("%2.2f", num(0)))
        }
        "LEVELS" => format!("levels = {}", int(0)),
        "INTENSITY" | "CORR" => {
            s.weights.intensity = num(0);
            format!("l_intensity = {}", f("%2.2f", num(0)))
        }
        "REDUCE" => format!("reducing input images {} times before aligning...", int(0)),
        "NORM" => {
            s.norm = Some(name_of(0));
            format!("intensity normalizing and writing to {}...", text(0))
        }
        "TRANS" => {
            s.trans = num(0);
            let v = f("%2.1f", s.trans);
            format!("setting max translation search range to be {v}")
        }
        "STEPS" => {
            s.angle_steps = int(0);
            format!("taking {} angular steps...", s.angle_steps)
        }
        "F" => {
            s.control_points = Some(name_of(0));
            format!("reading manually defined control points from {}", text(0))
        }
        "D" | "R" => {
            let three = [num(0), num(1), num(2)];
            if name == "D" {
                s.moves = three;
            } else {
                s.turns = three;
            }
            String::new()
        }
        "B" => {
            s.blur = num(0);
            format!("blurring input image with sigma={}", f("%2.3f", num(0)))
        }
        // the diagnostic number: nothing visible
        "V" => String::new(),
        "S" => {
            s.angle_steps = int(0);
            s.scale_steps = Some(int(0));
            let v = f("%2.0f", num(0));
            format!("examining {v} different trans/rot/scale values...")
        }
        "N" => {
            s.iterations = int(0);
            format!("niterations = {}", s.iterations)
        }
        "W" => {
            s.snapshots = int(0);
            format!("write iterations = {}", int(0))
        }
        "P" => {
            s.share = num(0);
            let v = f("%2.1f", 100.0 * num(0));
            format!("using top {v}% wm points as control points....")
        }
        "M" => {
            s.momentum = num(0);
            format!("momentum = {}", f("%2.2f", s.momentum))
        }
        "T" => {
            let file = given[0].clone().unwrap_or_default();
            match read_transform(p, &file, "xform", place) {
                Ok((m, array)) => (s.start, s.array) = (Some(m), Some(array)),
                Err(status) => return Some(status),
            }
            format!("using previously computed transform {}", text(0))
        }
        // "L": the message comes before the files are read
        _ => {
            p.put_out(
                format!(
                    "reading previously computed atlas xform {} and applying registration {}\n",
                    text(0),
                    text(1)
                )
                .as_bytes(),
            );
            let mut both = Vec::new();
            for (k, what) in ["transform", "registration"].into_iter().enumerate() {
                let file = given[k].clone().unwrap_or_default();
                match read_transform(p, &file, what, place) {
                    Ok(m) => both.push(m),
                    Err(status) => return Some(status),
                }
            }
            s.start = Some(super::affine::times_inverse(&both[0].0, &both[1].0));
            s.array = Some(both.swap_remove(0).1);
            String::new()
        }
    };
    if !line.is_empty() {
        p.put_out(line.as_bytes());
        p.put_out(b"\n");
    }
    None
}

/// The matrix of `-t`'s or `-l`'s file (§2.4): `-t`'s (`what` = `xform`) must be voxel to voxel.
fn read_transform(
    p: &mut Process,
    name: &[u8],
    what: &str,
    place: &Place,
) -> Result<(Rows, Lta), i32> {
    use larmorx_fs_core::mri::lta::lta_type;
    let exit = larmorx_fs_core::messages::exit_status;
    let lta = match p.lta_read_ex(name, &mut From(place)) {
        Ok(Some(l)) => l,
        Ok(None) => {
            let mut m = format!("mri_em_register: could not read {what} from ").into_bytes();
            m.extend_from_slice(name);
            p.error_printf(codes::NO_FILE, &m);
            p.flush();
            return Err(exit(codes::NO_FILE));
        }
        Err(stop) => {
            p.flush();
            return Err(stop.status());
        }
    };
    if what == "xform" && lta.kind != lta_type::LINEAR_VOX_TO_VOX {
        p.note(
            &FS_1381,
            "the type of a refused transform (FreeSurfer prints part of a memory address)",
        );
        p.errno = 0;
        let kind = lta.kind;
        p.error_printf(
            codes::BAD_FILE,
            format!("mri_em_register: must be LINEAR_VOX_TO_VOX (=0), but {kind}").as_bytes(),
        );
        p.flush();
        return Err(exit(codes::BAD_FILE));
    }
    let mut out = [[0f32; 4]; 4];
    if let Some(m) = lta.xforms.first().and_then(|x| x.m_l.as_ref()) {
        for (r, row) in out.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = m.at(r as i32 + 1, c as i32 + 1);
            }
        }
    }
    Ok((out, lta))
}
