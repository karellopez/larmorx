// SPDX-License-Identifier: Apache-2.0
//! `mri_robust_template`'s command line (`specs/mri_robust_template.md` §1).

use larmorx_core::defects::FS_1080;
use larmorx_fs_core::{Process, Stop};

use crate::robust::matrices::{say, short};
use crate::robust::models::Shape;
use crate::robust::words::{Words, plain, subsampling, told, upper};

const HELP: &[u8] = include_bytes!("help.txt");

type Names = Vec<Vec<u8>>;

/// What the command line asks for.
#[derive(Clone, Debug)]
pub(super) struct Options {
    pub moving: Names,
    pub template: Vec<u8>,
    pub transforms: Names,
    pub masks: Names,
    pub ratios_out: Names,
    pub ratios_in: Names,
    pub first: Names,
    pub weights: Names,
    pub mapped: Names,
    pub moved: Names,
    pub average: i32,
    pub voxels: bool,
    pub affine: bool,
    pub intensity: bool,
    pub intensity_only: bool,
    pub translation: bool,
    pub whole_only: bool,
    pub least_squares: bool,
    pub iterations: i32,
    pub highest: i32,
    pub tolerance: f64,
    pub pair_iterations: i32,
    pub pair_tolerance: f64,
    pub saturation: f64,
    pub search: bool,
    pub subsample: i32,
    pub debug: bool,
    /// One template, not iterated.
    pub once: bool,
    /// Everything onto the initial target.
    pub fixed: bool,
    pub any_size: bool,
    pub double: bool,
    pub test: Option<(i32, Vec<u8>)>,
    pub conform: Option<Vec<u8>>,
    pub floats: bool,
    pub nearest: bool,
    /// The initial target from 1; 0 none; below 0 drawn.
    pub target: i32,
    pub kept: bool,
    pub seed: Option<u32>,
    pub centres: bool,
    pub size_threshold: f32,
    pub turn_threshold: f64,
    pub threads: Option<i32>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            moving: Vec::new(),
            template: Vec::new(),
            transforms: Vec::new(),
            masks: Vec::new(),
            ratios_out: Vec::new(),
            ratios_in: Vec::new(),
            first: Vec::new(),
            weights: Vec::new(),
            mapped: Vec::new(),
            moved: Vec::new(),
            average: 1,
            voxels: false,
            affine: false,
            intensity: false,
            intensity_only: false,
            translation: false,
            whole_only: false,
            least_squares: false,
            iterations: 5,
            highest: -1,
            tolerance: -1.0,
            pair_iterations: 5,
            pair_tolerance: 0.01,
            saturation: -1.0,
            search: false,
            subsample: -1,
            debug: false,
            once: false,
            fixed: false,
            any_size: false,
            double: false,
            test: None,
            conform: None,
            floats: false,
            nearest: false,
            target: -1,
            kept: false,
            seed: None,
            centres: false,
            size_threshold: 0.01,
            turn_threshold: 0.0001,
            threads: None,
        }
    }
}

impl Options {
    pub(super) fn shape(&self) -> Shape {
        if self.intensity_only {
            Shape::Nothing
        } else if self.translation {
            Shape::Translation
        } else if self.affine {
            Shape::Affine
        } else {
            Shape::Rigid
        }
    }
}

pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut words = Words::new(args, "mri_robust_template", &FS_1080);
    while let Some(word) = words.option() {
        if !one(p, &mut o, word, &mut words)? {
            break;
        }
    }
    Ok(o)
}

/// One option; false where the rest is not read.
fn one(p: &mut Process, o: &mut Options, word: &[u8], w: &mut Words) -> Result<bool, Stop> {
    match &plain(word)[..] {
        b"MOV" => {
            let before = o.moving.len();
            w.list(p, &mut o.moving)?;
            for name in &o.moving[before..] {
                told(p, "--mov: Using ", name, " as movable/source volume.");
            }
            say(
                p,
                &format!("    Total: {} input volumes", o.moving.len() - before),
            );
        }
        b"TEMPLATE" => {
            o.template = w.name(p)?;
            told(
                p,
                "--template: Using ",
                &o.template,
                " as template output volume.",
            );
        }
        b"LTA" => {
            w.list(p, &mut o.transforms)?;
            say(p, "--lta: Will output LTA transforms");
        }
        b"MASKS" => {
            w.list(p, &mut o.masks)?;
            say(p, "--masks: Will use masks on inputs.");
        }
        b"ISCALEOUT" => {
            o.intensity = true;
            w.list(p, &mut o.ratios_out)?;
            say(
                p,
                "--iscaleout: Will perform intensity scaling and output results",
            );
        }
        b"ISCALEIN" => {
            w.list(p, &mut o.ratios_in)?;
            say(p, "--iscalein: Will use init intensity scales");
        }
        b"IXFORMS" => {
            w.list(p, &mut o.first)?;
            say(p, "--ixforms: Will use init XFORMS.");
        }
        b"WEIGHTS" => {
            w.list(p, &mut o.weights)?;
            say(p, "--weights: Will output weights in target space");
        }
        b"WARP" | b"MAPMOV" => {
            w.list(p, &mut o.mapped)?;
            say(p, "--mapmov: Will save mapped movables/sources!");
        }
        b"MAPMOVHDR" => {
            w.list(p, &mut o.moved)?;
            say(p, "--mapmovhdr: Will save header-adjusted movables!");
        }
        b"AVERAGE" => {
            o.average = w.integer(p)?;
            say(
                p,
                &format!(
                    "--average: Using method {} for template computation.",
                    o.average
                ),
            );
        }
        b"VOX2VOX" => {
            o.voxels = true;
            say(p, "--vox2vox: Output transforms as VOX2VOX. ");
        }
        b"AFFINE" | b"A" => {
            o.affine = true;
            say(p, "--affine: Enabling affine transform!");
        }
        b"ISCALE" | b"I" => {
            o.intensity = true;
            say(p, "--iscale: Enabling intensity scaling!");
        }
        b"TRANSONLY" => {
            o.translation = true;
            say(p, "--transonly: Using only translation!");
        }
        b"ISCALEONLY" => {
            (o.intensity_only, o.intensity) = (true, true);
            (o.translation, o.affine) = (false, false);
            say(p, "--iscaleonly: Computing only global scaling!");
        }
        b"NOMULTI" => {
            o.whole_only = true;
            say(p, "--nomulti: process highest resolution only!");
        }
        b"LEASTSQUARES" | b"L" => {
            o.least_squares = true;
            say(
                p,
                "--leastsquares: Using standard least squares (non-robust)!",
            );
        }
        b"MAXIT" => {
            o.iterations = w.integer(p)?;
            let n = o.iterations;
            say(
                p,
                &format!("--maxit: Performing maximal {n} iterations on each resolution."),
            );
        }
        b"HIGHIT" => {
            o.highest = w.integer(p)?;
            let n = o.highest;
            say(
                p,
                &format!("--highit: Performing maximal {n} iterations on highest resolution"),
            );
        }
        b"EPSIT" => {
            o.tolerance = w.real(p)?;
            let x = short(o.tolerance);
            say(
                p,
                &format!("--epsit: Stop iterations when change is less than {x} . "),
            );
        }
        b"PAIRMAXIT" => {
            o.pair_iterations = w.integer(p)?;
            let n = o.pair_iterations;
            say(
                p,
                &format!(
                    "--pairmaxit: Performing maximal {n} iterations on each resolution for individual pairwise registrations."
                ),
            );
        }
        b"PAIREPSIT" => {
            o.pair_tolerance = w.real(p)?;
            let x = short(o.pair_tolerance);
            say(
                p,
                &format!(
                    "--pairepsit: Stop individual pairwise iterations when change is less than {x} . "
                ),
            );
        }
        b"SAT" => {
            o.saturation = w.real(p)?;
            let x = short(o.saturation);
            say(p, &format!("--sat: Using saturation {x} in M-estimator!"));
        }
        b"SATIT" => {
            o.search = true;
            say(p, "--satit: Will estimate SAT iteratively!");
        }
        b"SUBSAMPLE" => {
            o.subsample = w.integer(p)?;
            subsampling(p, o.subsample);
        }
        b"DEBUG" => {
            o.debug = true;
            say(p, "--debug: Will output debug info and files!");
        }
        b"NOIT" => {
            o.once = true;
            say(
                p,
                "--noit: Will output only first template (no iterations)!",
            );
        }
        b"FIXTP" => {
            o.fixed = true;
            say(p, "--fixtp: Will map everything to init TP!");
        }
        b"ALLOW-DIFF-VOX-SIZE" => {
            o.any_size = true;
            say(p, "--allow-diff-vox-size ");
        }
        b"DOUBLEPREC" => {
            o.double = true;
            say(
                p,
                "--doubleprec: Will perform algorithm with double precision (higher mem usage)!",
            );
        }
        b"TEST" => {
            say(p, "--test: TEST-MODE ");
            let number = w.integer(p)?;
            o.test = Some((number, w.name(p)?));
            return Ok(false);
        }
        b"CONFORM" => {
            o.conform = Some(w.copied(p)?);
            say(
                p,
                "--conform: Will output conform template (256^3 and 1mm voxels)!",
            );
        }
        b"FLOATTYPE" => {
            o.floats = true;
            say(
                p,
                "--floattype: Use float images internally (independent of input)!",
            );
        }
        b"FINALNEAREST" => {
            o.nearest = true;
            say(
                p,
                "--finalnearest: Use nearest neighbor interpolation for final average!",
            );
        }
        b"INITTP" => {
            o.target = w.integer(p)?;
            let what = if o.target == 0 {
                "--inittp 0: No initialization, construct first mean from original TPs".to_string()
            } else {
                format!(
                    "--inittp: Using TP {} as target for initialization",
                    o.target
                )
            };
            say(p, &what);
        }
        b"ONEMINUSW" => {
            o.kept = true;
            say(
                p,
                "--oneminusw: Will output 1-weights (zero=outlier), as in earlier versions!",
            );
        }
        b"SEED" => {
            let seed = w.integer(p)? as u32;
            o.seed = Some(seed);
            say(p, &format!("--seed: Will use random seed {seed}"));
        }
        b"CRAS" => {
            o.centres = true;
            say(p, "--cras: Will center template at avgerage CRAS!");
        }
        b"RES-THRESH" => {
            o.size_threshold = w.real(p)? as f32;
            let x = short(f64::from(o.size_threshold));
            say(p, &format!("--res-thresh: Voxsize threshold {x}"));
        }
        b"FROBNORM-THRESH" => {
            o.turn_threshold = w.real(p)?;
            let x = short(o.turn_threshold);
            say(
                p,
                &format!("--frobnorm-thresh: Matrix frobenius norm threshold {x}"),
            );
        }
        b"THREADS" => o.threads = Some(w.integer(p)?),
        b"HELP" | b"USAGE" | b"H" | b"U" => {
            p.put_out(HELP);
            return Err(Stop::Exit(0));
        }
        _ => {
            p.put_err(
                &[
                    b"\n\nERROR: Option ",
                    &upper(word)[..],
                    b" unknown !!! \n\n",
                ]
                .concat(),
            );
            return Err(help(p));
        }
    }
    Ok(true)
}

/// The help, exit status 1.
pub(super) fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

pub(super) fn check(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let n = o.moving.len();
    let mut refuse = |what: &str| {
        p.put_err(format!("ERROR: {what}\n").as_bytes());
        Err(Stop::Exit(1))
    };
    if n == 0 {
        return refuse("Specify at least 2 inputs with --mov (or one 4D input)!");
    }
    if o.template.is_empty() {
        return refuse("Specify output image with --template !");
    }
    let equal = [
        ("warp", &o.mapped),
        ("mapmovhdr", &o.moved),
        ("lta", &o.transforms),
        ("ixforms", &o.first),
        ("weights", &o.weights),
    ];
    for (name, names) in equal {
        if !names.is_empty() && names.len() != n {
            return refuse(&format!(
                "Number of filenames for --{name} should equal number of inputs!"
            ));
        }
    }
    if !o.ratios_in.is_empty() && o.ratios_in.len() != o.first.len() {
        return refuse(
            "Number of filenames for --iscalein should agree with number of init LTAs (--ixforms)!",
        );
    }
    if !o.ratios_out.is_empty() && o.ratios_out.len() != n {
        return refuse("Number of filenames for --iscaleout should equal number of inputs!");
    }
    let ready = o.once && !o.first.is_empty();
    if !o.search && o.saturation <= 0.0 && !ready {
        return refuse("Specify either --satit or set sensitivity manually with --sat <real> !");
    }
    Ok(())
}
