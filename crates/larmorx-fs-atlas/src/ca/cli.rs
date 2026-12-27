// SPDX-License-Identifier: Apache-2.0
//! `mri_ca_label`'s command line (`specs/mri_ca_label.md` §2): the options, their messages, and what
//! a run takes from them.

use larmorx_core::defects::FS_271;
use larmorx_fs_core::Process;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::volume::Mri;

use crate::em::cli::f;
use crate::mgh::Place;
use crate::names::label_name;

use super::program::file_name;
use super::sequence::By;

/// `-cblum-from-seg`'s labels.
const CEREBELLUM: [i32; 4] = [7, 8, 46, 47];

/// `<before><name><after>`.
fn named(p: &mut Process, before: &str, name: &[u8], after: &str) {
    p.put_out(before.as_bytes());
    p.put_out(name);
    p.put_out(after.as_bytes());
}

/// The most files of label intensities (`-ri`).
const INTENSITY_FILES: usize = 100;

/// What the options ask for.
#[derive(Clone, Debug)]
pub struct Settings {
    pub names: Vec<Vec<u8>>,
    pub threads: Option<i32>,
    pub gibbs: bool,
    pub before_gibbs: Option<Vec<u8>>,
    pub hippocampus: bool,
    pub prior: f64,
    pub passes: i32,
    /// `-relabel_unlikely`: the window's size and the prior.
    pub unlikely: Option<(i32, f64)>,
    pub align: bool,
    pub smoothings: i32,
    pub regularize: f64,
    pub regularize_mean: f64,
    pub one_variance: bool,
    pub ventricles: super::pieces::Ventricles,
    pub label_scales: Vec<(i32, f64)>,
    pub intensities: Vec<Vec<u8>>,
    pub previous: Option<Vec<u8>>,
    pub mask: Option<Vec<u8>>,
    pub snapshots: Option<(i32, Vec<u8>)>,
    pub write_renormalized: Option<Vec<u8>>,
    pub read_renormalized: Option<Vec<u8>>,
    pub save_atlas: Option<Vec<u8>>,
    /// The labels taken out of the atlas.
    pub no_right: bool,
    pub no_left: bool,
    pub no_cerebellum: bool,
    pub no_hypo: bool,
    /// `-insert-from-seg` and `-cblum-from-seg`: the volume, the labels, and whether its CSF counts as
    /// nothing.
    pub insert: Option<(Box<Mri>, Vec<i32>, bool)>,
    /// `-tr`, `-te` and `-alpha` (degrees): what the output says of the sequence.
    pub sequence: [Option<f64>; 3],
    /// `-l`, which the program refuses once it has read its files.
    pub linear_labels: bool,
    pub white_by_putamen: i32,
    pub subjects_dir: Option<Vec<u8>>,
    pub usage_file: Option<Vec<u8>>,
    /// `-example` (the T1, the segmentation), `-renormalize`, `-flash_parms`, `-flash`: the atlas's
    /// intensities.
    pub example: Option<[Vec<u8>; 2]>,
    pub renormalize: Option<Vec<u8>>,
    pub tissue_file: Option<Vec<u8>>,
    pub flash: bool,
    /// `-h`; `-heq` (the template); `-mri` (the image to write).
    pub scale_input: bool,
    pub equalize: Option<Vec<u8>>,
    pub likeliest: Option<Vec<u8>>,
    /// `-conform`.
    pub conform: bool,
    /// `-vent-fix` (steps, the most voxels, neighbours), `-e`, `-bigventricles`.
    pub fix_ventricles: Option<[i32; 3]>,
    pub edges: bool,
    /// `-fcd`.
    pub dysplasias: bool,
    pub big_ventricles: bool,
    /// `-expand`; `-wm`, `-fwm` (the voxels stay).
    pub expand: bool,
    pub white: Option<(Vec<u8>, bool)>,
    /// `-write_probs`, `-write_likelihood`, `-wmsa_probs`: the names without `.mgz`.
    pub shares: Option<Vec<u8>>,
    pub likelihood: Option<Vec<u8>>,
    pub hypo_priors: Option<Vec<u8>>,
    /// `-f`; `-gsmooth` (mm).
    pub weigh: bool,
    pub gaussian: Option<f64>,
    /// `-renormalize_iter`, `-cross-sequence`, `-cross-sequence-new`.
    pub by_histograms: Option<By>,
    /// `-tl`: the temporal lobe's atlas.
    pub temporal_lobe: Option<Vec<u8>>,
    /// `-wmsa`.
    pub hypointensities: bool,
    /// `-surf`: the folder and the name of the surfaces that `-wmsa` looks into.
    pub surfaces: Option<[Vec<u8>; 2]>,
    /// `-histo-norm`.
    pub by_subjects: bool,
    /// The first option given whose method is not made yet.
    pub later: Option<String>,
    /// `-normpd`.
    pub second: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            names: Vec::new(),
            threads: None,
            gibbs: true,
            before_gibbs: None,
            hippocampus: true,
            prior: 1.0,
            passes: 200,
            unlikely: None,
            align: false,
            smoothings: 0,
            regularize: 0.0,
            regularize_mean: 0.0,
            one_variance: false,
            ventricles: super::pieces::Ventricles {
                distance: 3.0,
                near: 50.0,
                large: 100.0,
            },
            label_scales: Vec::new(),
            intensities: Vec::new(),
            previous: None,
            mask: None,
            snapshots: None,
            write_renormalized: None,
            read_renormalized: None,
            save_atlas: None,
            no_right: false,
            no_left: false,
            no_cerebellum: false,
            no_hypo: false,
            insert: None,
            sequence: [None; 3],
            linear_labels: false,
            white_by_putamen: 0,
            subjects_dir: None,
            usage_file: None,
            example: None,
            renormalize: None,
            tissue_file: None,
            flash: false,
            scale_input: false,
            equalize: None,
            likeliest: None,
            conform: false,
            fix_ventricles: None,
            edges: false,
            dysplasias: false,
            big_ventricles: false,
            expand: false,
            white: None,
            shares: None,
            likelihood: None,
            hypo_priors: None,
            weigh: false,
            gaussian: None,
            by_histograms: None,
            temporal_lobe: None,
            hypointensities: false,
            surfaces: None,
            by_subjects: false,
            later: None,
            second: false,
        }
    }
}

/// The options that change a file and do nothing else.
#[derive(Clone, Debug)]
pub struct Alone {
    pub input: Vec<u8>,
    pub output: Vec<u8>,
    /// §5.12: the other segmentation, the labels, whether its CSF counts as nothing; else §5.11.
    pub from: Option<(Vec<u8>, Vec<i32>, bool)>,
    /// §5.13: the steps, the most voxels, the neighbours; the mask.
    pub ventricles: Option<([i32; 3], Vec<u8>)>,
    /// §5.14: the image.
    pub aqueduct: Option<Vec<u8>>,
    /// §5.11's neighbours.
    pub near: i32,
    /// Whether it says where it writes, and that it is done.
    pub says_where: bool,
    pub done: bool,
}

/// What reading the command line came to.
pub enum Parsed {
    /// The program ends with this status.
    Exit(i32),
    /// The help, with this status.
    Help(i32),
    /// An option that changes a file and does nothing else.
    Alone(Alone),
    Done(Box<Settings>),
}

/// The long options and how many values each takes.
const NAMES: &[(&str, usize)] = &[
    ("NOGIBBS", 0),
    ("THREADS", 1),
    ("PREGIBBS", 1),
    ("LH", 0),
    ("RH", 0),
    ("NOCEREBELLUM", 0),
    ("NOWMSA", 0),
    ("VENT_TOPO_DIST", 1),
    ("VENT_TOPO_VOLUME_THRESH1", 1),
    ("VENT_TOPO_VOLUME_THRESH2", 1),
    ("PRIOR", 1),
    ("INSERT-FROM-SEG", 1),
    ("SA-INSERT-FROM-SEG", 1),
    ("CBLUM-FROM-SEG", 1),
    ("SA-CBLUM-FROM-SEG", 3),
    ("INSERT-WM-BET-PUTCTX", 1),
    ("SA-INSERT-WM-BET-PUTCTX", 3),
    ("SA-AQUEDUCT", 3),
    ("VENT-FIX", 3),
    ("SA-VENT-FIX", 6),
    ("FCD", 0),
    ("READ_INTENSITIES", 1),
    ("RI", 1),
    ("WM", 1),
    ("FWM", 1),
    ("SURF", 2),
    ("SD", 1),
    ("RUSAGE", 1),
    ("HISTO-NORM", 0),
    ("SAVE_GCA", 1),
    ("RELABEL_UNLIKELY", 2),
    ("CONFORM", 0),
    ("WMSA", 0),
    ("NORMPD", 0),
    ("BIGVENTRICLES", 0),
    ("NOBIGVENTRICLES", 0),
    ("WRITE_PROBS", 1),
    ("WRITE_LIKELIHOOD", 1),
    ("WMSA_PROBS", 1),
    ("TL", 1),
    ("DEBUG_VOXEL", 3),
    ("DEBUG_NODE", 3),
    ("DEBUG_PRIOR", 3),
    ("DEBUG_LABEL", 1),
    ("TR", 1),
    ("TE", 1),
    ("ALPHA", 1),
    ("EXPAND", 0),
    ("EXAMPLE", 2),
    ("PTHRESH", 1),
    ("NITER", 1),
    ("NOVAR", 0),
    ("GSMOOTH", 1),
    ("LSCALE", 2),
    ("REGULARIZE", 1),
    ("REGULARIZE_MEAN", 1),
    ("ALIGN", 0),
    ("ALIGN-CROSS-SEQUENCE", 0),
    ("ALIGN-AFTER", 0),
    ("CROSS-SEQUENCE", 0),
    ("CROSS_SEQUENCE", 0),
    ("CROSS-SEQUENCE-NEW", 0),
    ("RENORMALIZE_ITER", 2),
    ("NO_OLD_RENORMALIZE", 0),
    ("NOHIPPO", 0),
    ("MRI", 1),
    ("HEQ", 1),
    ("RENORMALIZE", 1),
    ("WRITE_RENORM", 1),
    ("READ_RENORM", 1),
    ("FLASH", 0),
    ("FLASH_PARMS", 1),
];
/// The options by first letter.
const LETTERS: &[(&str, usize)] = &[
    ("V", 1),
    ("L", 2),
    ("R", 1),
    ("H", 0),
    ("A", 1),
    ("W", 2),
    ("M", 1),
    ("E", 1),
    ("N", 1),
    ("F", 0),
];

/// Reads the options of `argv` (`argv[0]` the program), printing their messages.
pub fn parse(p: &mut Process, argv: &[Vec<u8>], place: &Place) -> Parsed {
    let mut s = Settings::default();
    let mut i = 1;
    while i < argv.len() && argv[i].first() == Some(&b'-') {
        let given = String::from_utf8_lossy(&argv[i][1..]).into_owned();
        let upper = given.to_ascii_uppercase();
        if matches!(upper.as_str(), "-HELP" | "-USAGE") {
            return Parsed::Help(0);
        }
        let letter: String = upper.chars().take(1).collect();
        let found = NAMES
            .iter()
            .find(|(n, _)| *n == upper)
            .copied()
            .or((given == "RENORM").then_some(("RENORMALIZE", 1)))
            .or_else(|| LETTERS.iter().find(|(n, _)| *n == letter).copied());
        let Some((name, count)) = found else {
            if matches!(letter.as_str(), "?" | "U") {
                return Parsed::Help(0);
            }
            p.flush();
            p.put_err(format!("unknown option {}\n", String::from_utf8_lossy(&argv[i])).as_bytes());
            return Parsed::Exit(1);
        };
        let Some(values) = argv.get(i + 1..i + 1 + count) else {
            p.note(
                &FS_271,
                "an option without its value (FreeSurfer reads past its arguments)",
            );
            p.flush();
            if p.mode().reproduce() {
                return Parsed::Exit(139);
            }
            let mut m = b"mri_ca_label: option ".to_vec();
            m.extend_from_slice(&argv[i]);
            let plural = if count == 1 { "" } else { "s" };
            m.extend_from_slice(format!(" needs {count} value{plural}\n").as_bytes());
            p.put_err(&m);
            return Parsed::Exit(1);
        };
        i += 1 + count;
        // the labels that follow a segmentation's name
        let mut labels = Vec::new();
        if name.ends_with("INSERT-FROM-SEG") {
            while i < argv.len() && argv[i].first().is_some_and(u8::is_ascii_digit) {
                labels.push(atoi(&argv[i]));
                i += 1;
            }
        }
        let list: String = labels.iter().map(|l| format!("{l} ")).collect();
        match name {
            "SA-INSERT-FROM-SEG" => {
                let Some([input, output]) = argv.get(i..i + 2) else {
                    p.flush();
                    p.put_err(
                        b"mri_ca_label: option -sa-insert-from-seg needs an input and an output\n",
                    );
                    return Parsed::Exit(1);
                };
                named(p, "Inserting from seg ", &values[0], &format!("  {list}\n"));
                return Parsed::Alone(Alone {
                    input: input.clone(),
                    output: output.clone(),
                    from: Some((values[0].clone(), labels, false)),
                    ventricles: None,
                    aqueduct: None,
                    near: 0,
                    says_where: false,
                    done: false,
                });
            }
            "SA-CBLUM-FROM-SEG" => {
                named(p, "Inserting cblum from seg ", &values[0], "  ");
                return Parsed::Alone(Alone {
                    input: values[1].clone(),
                    output: values[2].clone(),
                    from: Some((values[0].clone(), CEREBELLUM.to_vec(), true)),
                    ventricles: None,
                    aqueduct: None,
                    near: 0,
                    says_where: true,
                    done: true,
                });
            }
            "SA-VENT-FIX" => {
                return Parsed::Alone(Alone {
                    input: values[3].clone(),
                    output: values[5].clone(),
                    from: None,
                    aqueduct: None,
                    ventricles: Some(([0, 1, 2].map(|k| atoi(&values[k])), values[4].clone())),
                    near: 0,
                    says_where: false,
                    done: false,
                });
            }
            "SA-AQUEDUCT" => {
                return Parsed::Alone(Alone {
                    input: values[0].clone(),
                    output: values[2].clone(),
                    from: None,
                    ventricles: None,
                    aqueduct: Some(values[1].clone()),
                    near: 0,
                    says_where: true,
                    done: false,
                });
            }
            "SA-INSERT-WM-BET-PUTCTX" => {
                return Parsed::Alone(Alone {
                    input: values[0].clone(),
                    output: values[2].clone(),
                    from: None,
                    ventricles: None,
                    aqueduct: None,
                    near: atoi(&values[1]),
                    says_where: true,
                    done: false,
                });
            }
            _ => {}
        }
        // the segmentation of an insertion is read before its message
        let mut other = None;
        if matches!(name, "INSERT-FROM-SEG" | "CBLUM-FROM-SEG") {
            other = match p.mri_read(&file_name(&values[0], place), ftype::UNKNOWN, true) {
                Ok(Some(m)) => Some(Box::new(m)),
                Ok(None) => {
                    p.flush();
                    return Parsed::Exit(1);
                }
                Err(stop) => {
                    p.flush();
                    return Parsed::Exit(stop.status());
                }
            };
        }
        if let Some(status) = option(p, &mut s, name, values, (labels, other)) {
            p.flush();
            return Parsed::Exit(status);
        }
    }
    s.names = argv.get(i..).unwrap_or(&[]).to_vec();
    Parsed::Done(Box::new(s))
}

/// One option's effect and message; the exit status of an option that ends the program.
fn option(
    p: &mut Process,
    s: &mut Settings,
    name: &str,
    values: &[Vec<u8>],
    (labels, other): (Vec<i32>, Option<Box<Mri>>),
) -> Option<i32> {
    let text = |k: usize| String::from_utf8_lossy(&values[k]).into_owned();
    let num = |k: usize| atof(&values[k]);
    let int = |k: usize| atoi(&values[k]);
    // whether this option's method is still to come
    let mut later = false;
    let line: String = match name {
        "NOGIBBS" => {
            s.gibbs = false;
            "disabling gibbs priors...".into()
        }
        "THREADS" => {
            s.threads = Some(int(0));
            format!("Setting threads to {}", int(0))
        }
        "PREGIBBS" => {
            s.before_gibbs = Some(values[0].clone());
            format!("Saving pre-gibbs to {}", text(0))
        }
        "LH" => {
            s.no_right = true;
            "removing right hemisphere labels".into()
        }
        "RH" => {
            s.no_left = true;
            "removing left hemisphere labels".into()
        }
        "NOCEREBELLUM" => {
            s.no_cerebellum = true;
            "removing cerebellum from atlas".into()
        }
        "NOWMSA" => {
            s.no_hypo = true;
            "disabling WMSA labels".into()
        }
        "VENT_TOPO_DIST" => {
            s.ventricles.distance = num(0);
            format!(
                "setting ventricle topology distance threshold to {}mm (default=3)",
                f("%2.1f", num(0))
            )
        }
        "VENT_TOPO_VOLUME_THRESH1" => {
            s.ventricles.near = num(0);
            format!(
                "setting ventricle topology volume1 threshold to {}mm^3 (default=50)",
                f("%2.1f", num(0))
            )
        }
        "VENT_TOPO_VOLUME_THRESH2" => {
            s.ventricles.large = num(0);
            format!(
                "setting ventricle topology volume2 threshold to {}mm^3 (default=100)",
                f("%2.1f", num(0))
            )
        }
        "PRIOR" => {
            s.prior = num(0);
            format!("using Gibbs prior factor = {}", f("%2.3f", num(0)))
        }
        "INSERT-FROM-SEG" => {
            let list: String = labels.iter().map(|l| format!("{l} ")).collect();
            s.insert = other.map(|o| (o, labels, false));
            format!("Inserting from seg {}  {list}\n", text(0))
        }
        "CBLUM-FROM-SEG" => {
            s.insert = other.map(|o| (o, CEREBELLUM.to_vec(), true));
            format!("Inserting cblum from seg {}  ", text(0))
        }
        "INSERT-WM-BET-PUTCTX" => {
            s.white_by_putamen = int(0);
            String::new()
        }
        "READ_INTENSITIES" | "RI" => {
            if s.intensities.len() == INTENSITY_FILES {
                p.flush();
                p.put_err(b"mri_ca_label: more than 100 -read_intensities files\n");
                return Some(1);
            }
            s.intensities.push(values[0].clone());
            format!("reading intensity scaling from {}", text(0))
        }
        "SD" => {
            s.subjects_dir = Some(values[0].clone());
            String::new()
        }
        "RUSAGE" => {
            s.usage_file = Some(values[0].clone());
            String::new()
        }
        "SAVE_GCA" => {
            s.save_atlas = Some(values[0].clone());
            format!("saving renormalized gca to {}", text(0))
        }
        "RELABEL_UNLIKELY" => {
            s.unlikely = Some((int(0), num(1)));
            format!(
                "relabeling unlikely voxels with window_size = {} and prior threshold {}",
                int(0),
                f("%2.2f", num(1))
            )
        }
        "NOBIGVENTRICLES" => "not handling expanded ventricles...".into(),
        "DEBUG_VOXEL" | "DEBUG_NODE" | "DEBUG_PRIOR" => format!(
            "debugging {} ({}, {}, {})",
            name["DEBUG_".len()..].to_ascii_lowercase(),
            int(0),
            int(1),
            int(2)
        ),
        "DEBUG_LABEL" => format!("debugging label {}", int(0)),
        "TR" => {
            s.sequence[0] = Some(num(0));
            format!("using TR={} msec", f("%2.1f", num(0)))
        }
        "TE" => {
            s.sequence[1] = Some(num(0));
            format!("using TE={} msec", f("%2.1f", num(0)))
        }
        "ALPHA" => {
            s.sequence[2] = Some(num(0));
            format!("using alpha={} degrees", f("%2.0f", num(0)))
        }
        "PTHRESH" => format!(
            "using p threshold {} for adaptive renormalization",
            f("%2.2f", num(0))
        ),
        "NITER" => format!("applying max likelihood for {} iterations...", int(0)),
        "NOVAR" => {
            s.one_variance = true;
            "not using variance in classification".into()
        }
        "LSCALE" => {
            s.label_scales.push((int(0), num(1)));
            format!(
                "scaling label {} by {}",
                label_name(int(0)),
                f("%2.2f", num(1))
            )
        }
        "REGULARIZE" => {
            s.regularize = num(0);
            format!(
                "regularizing covariance to be {} Cclass + {} Cpooled",
                f("%2.2f", 1.0 - num(0)),
                f("%2.2f", num(0))
            )
        }
        "REGULARIZE_MEAN" => {
            s.regularize_mean = num(0);
            format!(
                "regularizing means to be {} u(global) + {} u(r)",
                f("%2.2f", num(0)),
                f("%2.2f", 1.0 - num(0))
            )
        }
        "ALIGN" | "ALIGN-CROSS-SEQUENCE" | "ALIGN-AFTER" => {
            s.align = true;
            s.regularize = 0.5;
            s.regularize_mean = 0.5;
            s.smoothings = 2;
            "renormalizing sequences with structure alignment, equivalent to:\n\t-renormalize\n\t-renormalize_mean 0.500\n\t-regularize 0.500".into()
        }
        "CROSS-SEQUENCE" | "CROSS_SEQUENCE" | "CROSS-SEQUENCE-NEW" => {
            let new = name.ends_with("NEW");
            s.by_histograms = Some(if new { By::Tissue } else { By::Label });
            s.smoothings = 2;
            s.regularize = 0.5;
            "labeling across sequences, equivalent to:\n\t-renormalize 1 9\n\t-a 2\n\t-regularize 0.500".into()
        }
        "NO_OLD_RENORMALIZE" => String::new(),
        "NOHIPPO" => {
            s.hippocampus = false;
            "disabling auto-editting of hippocampus".into()
        }
        "WRITE_RENORM" => {
            s.write_renormalized = Some(values[0].clone());
            format!("writing renormalized GCA to in {}", text(0))
        }
        "READ_RENORM" => {
            s.read_renormalized = Some(values[0].clone());
            format!("reading renormalized GCA from {}", text(0))
        }
        "V" => String::new(),
        "L" => {
            s.linear_labels = true;
            String::new()
        }
        "R" => {
            s.previous = Some(values[0].clone());
            format!("reading previously labeled volume from {}", text(0))
        }
        "A" => {
            s.smoothings = int(0);
            p.flush();
            p.put_err(
                format!(
                    "applying mean filter {} times to conditional densities...\n",
                    int(0)
                )
                .as_bytes(),
            );
            String::new()
        }
        "W" => {
            s.snapshots = Some((int(0), values[1].clone()));
            format!(
                "writing out snapshots of gibbs process every {} iterations to {}",
                int(0),
                text(1)
            )
        }
        "M" => {
            s.mask = Some(values[0].clone());
            format!("using {} to mask final labeling...", text(0))
        }
        "N" => {
            s.passes = int(0);
            format!("setting max iterations to {}...", int(0))
        }
        "VENT-FIX" => {
            s.fix_ventricles = Some([int(0), int(1), int(2)]);
            String::new()
        }
        "E" => {
            s.edges = int(0) != 0;
            String::new()
        }
        "FCD" => {
            s.dysplasias = true;
            "checking for focal cortical dysplasias".into()
        }
        "WM" => {
            s.white = Some((values[0].clone(), false));
            format!("inserting white matter segmentation from {}", text(0))
        }
        "FWM" => {
            s.white = Some((values[0].clone(), true));
            format!("inserting fixed white matter segmentation from {}", text(0))
        }
        "SURF" => {
            s.surfaces = Some([values[0].clone(), values[1].clone()]);
            format!("using surfaces ?h.{} in directory {}", text(1), text(0))
        }
        "HISTO-NORM" => {
            s.by_subjects = true;
            "using prior subject histograms for initial GCA renormalization".into()
        }
        "CONFORM" => {
            s.conform = true;
            "resampling input volume(s) to be 256^3 and 1mm^3".into()
        }
        "WMSA" => {
            s.hypointensities = true;
            "relabeling wm and wmsa in postprocessing".into()
        }
        "NORMPD" => {
            s.second = true;
            "normalizing PD image (2nd input) to GCA means[1]".into()
        }
        "BIGVENTRICLES" => {
            s.big_ventricles = true;
            "handling expanded ventricles...".into()
        }
        "WRITE_PROBS" => {
            s.shares = Some(values[0].clone());
            format!("writing label probabilities to {}", text(0))
        }
        "WRITE_LIKELIHOOD" => {
            s.likelihood = Some(values[0].clone());
            format!("writing image likelihoods unders labeling to {}", text(0))
        }
        "WMSA_PROBS" => {
            s.hypo_priors = Some(values[0].clone());
            format!("Writing WMSA probabilities to file {}", text(0))
        }
        "TL" => {
            s.temporal_lobe = Some(values[0].clone());
            format!("using gca {} to label thin temporal lobe...", text(0))
        }
        "EXPAND" => {
            s.expand = true;
            "expanding ventricles in postprocessing...".into()
        }
        "EXAMPLE" => {
            s.example = Some([values[0].clone(), values[1].clone()]);
            format!(
                "using {} and {} as example T1 and segmentations respectively.",
                text(0),
                text(1)
            )
        }
        "GSMOOTH" => {
            s.gaussian = Some(num(0));
            format!(
                "smoothing atlas with a Gaussian with sigma = {} mm",
                f("%2.2f", num(0))
            )
        }
        "RENORMALIZE_ITER" => {
            s.by_histograms = (int(1) > 0).then_some(By::Label);
            format!(
                "renormalizing class means {} times after initial labeling using {} window size",
                int(1),
                int(0)
            )
        }
        "MRI" => {
            s.likeliest = Some(values[0].clone());
            format!("building most likely MR volume and writing to {}", text(0))
        }
        "HEQ" => {
            s.equalize = Some(values[0].clone());
            format!(
                "reading template for histogram equalization from {}",
                text(0)
            )
        }
        "RENORMALIZE" => {
            s.renormalize = Some(values[0].clone());
            format!(
                "renormalizing using predicted intensity values in {}",
                text(0)
            )
        }
        "F" => {
            s.weigh = true;
            String::new()
        }
        "FLASH" => {
            s.flash = true;
            "using FLASH forward model to predict intensity values...".into()
        }
        "FLASH_PARMS" => {
            s.tissue_file = Some(values[0].clone());
            format!(
                "using FLASH forward model and tissue parms in {} to predict intensity values...",
                text(0)
            )
        }
        "H" => {
            s.scale_input = true;
            "using GCA to histogram normalize input image...".into()
        }
        _ => {
            later = true;
            String::new()
        }
    };
    if later && s.later.is_none() {
        s.later = Some(name.to_ascii_lowercase());
    }
    if !line.is_empty() {
        p.put_out(line.as_bytes());
        p.put_out(b"\n");
    }
    None
}
