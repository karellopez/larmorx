// SPDX-License-Identifier: Apache-2.0
//! `mri_robust_register`'s command line (`specs/mri_robust_register.md` §1).

use larmorx_core::defects::FS_1070;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use crate::robust::matrices::{say, short};
use crate::robust::models::Shape;
use crate::robust::powell::Measure;
use crate::robust::registration::Cost;

const HELP: &[u8] = include_bytes!("help.txt");

/// How the images are compared, by the words of `--cost`.
const COSTS: &[(&str, Way)] = &[
    ("LS", Way::Powell(Measure::LeastSquares)),
    ("ROB", Way::Robust),
    ("ROBENT", Way::Entropy),
    ("MI", Way::Powell(Measure::Mutual)),
    ("NMI", Way::Powell(Measure::Normalized)),
    ("ECC", Way::Powell(Measure::Entropies)),
    ("NCC", Way::Powell(Measure::Correlation)),
    ("SCR", Way::Powell(Measure::Ratio)),
    ("TB", Way::Powell(Measure::Biweight)),
    ("LNCC", Way::Powell(Measure::Local)),
    ("SAD", Way::Powell(Measure::Absolute)),
    ("SB", Way::Powell(Measure::Segments)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Robust,
    /// The robust cost of the images' local entropies.
    Entropy,
    Powell(Measure),
}

impl Way {
    pub(super) fn cost(self) -> Cost {
        match self {
            Way::Powell(m) => Cost::Powell(m),
            _ => Cost::Robust,
        }
    }
}

type Name = Option<Vec<u8>>;

/// What the command line asks for.
#[derive(Clone, Debug)]
pub(super) struct Options {
    pub moving: Name,
    pub target: Name,
    pub lta: Name,
    pub voxels: bool,
    pub affine: bool,
    pub isoscale: bool,
    pub sizes: bool,
    pub intensity: bool,
    pub intensity_only: bool,
    pub translation: bool,
    pub first: Name,
    pub axes: bool,
    pub centres: bool,
    pub least_squares: bool,
    pub way: Way,
    /// The boxes of the entropy images.
    pub radius: i32,
    pub ball: bool,
    pub correction: bool,
    pub entropies: [Name; 2],
    pub sobel: bool,
    pub iterations: i32,
    pub highest: i32,
    pub tolerance: f64,
    pub whole_only: bool,
    pub largest: i32,
    pub smallest: i32,
    pub saturation: f64,
    pub limit: f64,
    pub subsample: i32,
    pub search: bool,
    pub powell: f64,
    pub double: bool,
    pub debug: bool,
    pub verbose: i32,
    pub weights: Name,
    pub mapped: Name,
    pub moved: Name,
    pub halves: [Name; 2],
    pub half_weights: Name,
    pub half_transforms: [Name; 2],
    pub masks: [Name; 2],
    pub floats: bool,
    pub kept: bool,
    pub symmetric: bool,
    pub white: [bool; 2],
    pub bytes: bool,
    pub ratio_out: Name,
    pub ratio_in: Name,
    /// `--test`: its number and image.
    pub test: Option<(i32, Vec<u8>)>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            moving: None,
            target: None,
            lta: None,
            voxels: false,
            affine: false,
            isoscale: false,
            sizes: false,
            intensity: false,
            intensity_only: false,
            translation: false,
            first: None,
            axes: false,
            centres: true,
            least_squares: false,
            way: Way::Robust,
            radius: 5,
            ball: false,
            correction: false,
            entropies: [None, None],
            sobel: false,
            iterations: 5,
            highest: -1,
            tolerance: 0.01,
            whole_only: false,
            largest: -1,
            smallest: -1,
            saturation: -1.0,
            limit: 0.16,
            subsample: -1,
            search: false,
            powell: 1e-5,
            double: false,
            debug: false,
            verbose: 1,
            weights: None,
            mapped: None,
            moved: None,
            halves: [None, None],
            half_weights: None,
            half_transforms: [None, None],
            masks: [None, None],
            floats: false,
            kept: false,
            symmetric: true,
            white: [false, false],
            bytes: false,
            ratio_out: None,
            ratio_in: None,
            test: None,
        }
    }
}

impl Options {
    pub(super) fn shape(&self) -> Shape {
        if self.intensity_only {
            Shape::Nothing
        } else if self.isoscale {
            Shape::Isoscale
        } else if self.translation {
            Shape::Translation
        } else if self.affine {
            Shape::Affine
        } else {
            Shape::Rigid
        }
    }
}

/// The words after an option, one at a time.
struct Words<'a> {
    left: std::slice::Iter<'a, Vec<u8>>,
    /// The option as it was given.
    option: &'a [u8],
}

impl<'a> Words<'a> {
    /// An argument that FreeSurfer keeps as it is: one that is missing (FS-1070).
    fn name(&mut self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        if let Some(word) = self.left.next() {
            return Ok(word.clone());
        }
        if p.mode().reproduce() {
            p.note(&FS_1070, "FreeSurfer's abort");
            p.put_err(b"terminate called after throwing an instance of 'std::logic_error'\n  what():  basic_string::_M_construct null not valid\n");
            return Err(Stop::Exit(134));
        }
        Err(self.missing(p))
    }

    /// ... and one that it reads a number from.
    fn number(&mut self, p: &mut Process) -> Result<&'a [u8], Stop> {
        match self.left.next() {
            Some(word) => Ok(word),
            None => Err(self.missing(p)),
        }
    }

    fn missing(&self, p: &mut Process) -> Stop {
        p.note(&FS_1070, "an error");
        let option = [
            b"mri_robust_register: option ",
            self.option,
            b" needs an argument (FreeSurfer crashes here)\n",
        ];
        p.put_err(&option.concat());
        Stop::Exit(1)
    }

    fn integer(&mut self, p: &mut Process) -> Result<i32, Stop> {
        Ok(atoi(self.number(p)?))
    }

    fn real(&mut self, p: &mut Process) -> Result<f64, Stop> {
        Ok(atof(self.number(p)?))
    }
}

/// `<before><name><after>` and a newline.
fn told(p: &mut Process, before: &str, name: &[u8], after: &str) {
    p.put_out(&[before.as_bytes(), name, after.as_bytes(), b"\n"].concat());
}

/// `<option>` without its dashes, in upper case.
pub(crate) fn plain(word: &[u8]) -> Vec<u8> {
    let word = word.strip_prefix(b"-").unwrap_or(word);
    word.strip_prefix(b"-").unwrap_or(word).to_ascii_uppercase()
}

pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut words = Words {
        left: args.iter(),
        option: b"",
    };
    while let Some(word) = words
        .left
        .as_slice()
        .first()
        .filter(|w| w.starts_with(b"-"))
    {
        words.left.next();
        words.option = word;
        if !one(p, &mut o, word, &mut words)? {
            break;
        }
    }
    Ok(o)
}

/// One option; false where the rest is not read.
fn one(p: &mut Process, o: &mut Options, word: &[u8], w: &mut Words) -> Result<bool, Stop> {
    let option = plain(word);
    match &option[..] {
        b"MOV" | b"M" => {
            let v = w.name(p)?;
            told(p, "--mov: Using ", &v, " as movable/source volume.");
            o.moving = Some(v);
        }
        b"DST" | b"D" => {
            let v = w.name(p)?;
            told(p, "--dst: Using ", &v, " as target volume.");
            o.target = Some(v);
        }
        b"LTA" => {
            let v = w.name(p)?;
            told(p, "--lta: Output transform as ", &v, " . ");
            o.lta = Some(v);
        }
        b"VOX2VOX" => {
            o.voxels = true;
            say(p, "--vox2vox: Output transform as VOX2VOX. ");
        }
        b"AFFINE" | b"A" => {
            o.affine = true;
            say(p, "--affine: Enabling affine transform!");
        }
        b"ISOSCALE" => {
            o.isoscale = true;
            say(p, "--isoscale: Enabling isotropic scaling!");
        }
        b"INITSCALING" => {
            o.sizes = true;
            say(
                p,
                "--initscaling: Enabling initial scale adjustment based on image dimensions!",
            );
        }
        b"ISCALE" | b"I" => {
            o.intensity = true;
            say(p, "--iscale: Enabling intensity scaling!");
        }
        b"ISCALEONLY" => {
            (o.intensity_only, o.intensity) = (true, true);
            (o.affine, o.isoscale, o.sizes) = (false, false, false);
            (o.translation, o.axes) = (false, false);
            o.centres = false;
            say(p, "--iscaleonly: No geometric transform, only iscale!");
        }
        b"TRANSONLY" => {
            o.translation = true;
            say(p, "--transonly: Using only translation!");
        }
        b"TRANSFORM" | b"IXFORM" => {
            let v = w.name(p)?;
            told(
                p,
                "--ixform: Using previously computed initial transform: ",
                &v,
                "",
            );
            o.first = Some(v);
        }
        b"INITORIENT" => {
            o.axes = true;
            say(p, "--initorient: Using moments for initial orientation!");
        }
        b"NOINIT" => {
            o.centres = false;
            say(p, "--noinit: Skipping init of transform !");
        }
        b"LEASTSQUARES" => {
            o.least_squares = true;
            say(
                p,
                "--leastsquares: Using standard least squares (non-robust)!",
            );
        }
        b"COST" => {
            let v = w.name(p)?.to_ascii_uppercase();
            let known = COSTS.iter().find(|(name, _)| name.as_bytes() == v);
            let Some((_, way)) = known else {
                told(p, "ERROR: cost function ", &v, " unknown! ");
                return Err(Stop::Exit(1));
            };
            o.way = *way;
            told(p, "--cost: Using cost function: ", &v, " !");
        }
        b"ENTRADIUS" | b"RADIUS" => {
            o.radius = w.integer(p)?;
            let (r, side) = (o.radius, o.radius.wrapping_mul(2).wrapping_add(1));
            say(
                p,
                &format!("--entradius: Using local boxes with radius {r} = {side} sides. "),
            );
        }
        b"ENTDST" => {
            let v = w.name(p)?;
            told(p, "--entdst: Output entropy dst image as ", &v, "");
            o.entropies[1] = Some(v);
        }
        b"ENTMOV" => {
            let v = w.name(p)?;
            told(p, "--entmov: Output entropy mov image as ", &v, "");
            o.entropies[0] = Some(v);
        }
        b"ENTBALL" => {
            o.ball = true;
            say(p, "--entball: Using ball instead of local boxes. ");
        }
        b"ENTCORRECTION" => {
            o.correction = true;
            say(
                p,
                "--entcorrection: Using 'correction' mode for entropy images. ",
            );
        }
        b"SOBEL" => {
            o.sobel = true;
            say(p, "--sobel: Using Sobel magnitude images.");
        }
        b"MAXIT" => {
            o.iterations = w.integer(p)?;
            let n = o.iterations;
            say(
                p,
                &format!("--maxit: Performing maximal {n} iterations on each resolution"),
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
        b"NOMULTI" => {
            o.whole_only = true;
            say(
                p,
                "--nomulti: Will work on highest resolution only (nomulti)!",
            );
        }
        b"MAXSIZE" => {
            o.largest = w.integer(p)?;
            say(
                p,
                &format!("--maxsize: Largest dimension < {} . ", o.largest),
            );
        }
        b"MINSIZE" => {
            o.smallest = w.integer(p)?;
            say(
                p,
                &format!("--minsize: Smallest dimension > {} . ", o.smallest),
            );
        }
        b"SAT" => {
            o.saturation = w.real(p)?;
            let x = short(o.saturation);
            say(p, &format!("--sat: Using saturation {x} in M-estimator!"));
        }
        b"WLIMIT" => {
            o.limit = w.real(p)?;
            say(
                p,
                &format!("--wlimit: Using wlimit in satit {}", short(o.limit)),
            );
        }
        b"SUBSAMPLE" => {
            let Some(word) = w.left.next() else {
                p.error_exit(
                    codes::BAD_PARM,
                    b"\nERROR: specify min side lenght to start subsampling, e.g. --subsample 200.\n",
                )?;
                return Ok(false);
            };
            o.subsample = atoi(word);
            subsampling(p, o.subsample);
        }
        b"SATIT" => {
            o.search = true;
            say(
                p,
                "--satit: Will iterate with different SAT to ensure outliers below wlimit!",
            );
        }
        b"SATEST" => say(p, "--satest: Trying to estimate SAT value!"),
        b"POWELLTOL" => {
            o.powell = w.real(p)?;
            let x = short(o.powell);
            say(
                p,
                &format!("--powelltol: Using tolerance {x} in Powell optimizier!"),
            );
        }
        b"DOUBLEPREC" => {
            o.double = true;
            say(
                p,
                "--doubleprec: Will perform algorithm with double precision (higher mem usage)!",
            );
        }
        b"DEBUG" => {
            o.debug = true;
            say(p, "--debug: Will output debug info and files!");
        }
        b"VERBOSE" => {
            o.verbose = w.integer(p)?;
            say(
                p,
                &format!("--verbose: Will use verbose level : {}", o.verbose),
            );
        }
        b"WEIGHTS" => {
            let v = w.name(p)?;
            told(
                p,
                "--weights: Will output weights (in target space) as ",
                &v,
                " !",
            );
            o.weights = Some(v);
        }
        b"WARP" | b"MAPMOV" => {
            let v = w.name(p)?;
            told(p, "--mapmov: Will save resampled movable as ", &v, " !");
            o.mapped = Some(v);
        }
        b"MAPMOVHDR" => {
            let v = w.name(p)?;
            told(
                p,
                "--mapmovhdr: Will save header adjusted movable as ",
                &v,
                " !",
            );
            o.moved = Some(v);
        }
        b"HALFMOV" => {
            o.halves[0] = Some(w.name(p)?);
            say(p, "--halfmov: Will output final half way MOV !");
        }
        b"HALFDST" => {
            o.halves[1] = Some(w.name(p)?);
            say(p, "--halfdst: Will output final half way DST !");
        }
        b"HALFWEIGHTS" => {
            let v = w.name(p)?;
            told(
                p,
                "--halfweights: Will output half way WEIGHTS from last step to ",
                &v,
                " !",
            );
            o.half_weights = Some(v);
        }
        b"HALFMOVLTA" => {
            let v = w.name(p)?;
            told(
                p,
                "--halfmovlta: Will output half way transform (mov) ",
                &v,
                " !",
            );
            o.half_transforms[0] = Some(v);
        }
        b"HALFDSTLTA" => {
            let v = w.name(p)?;
            told(
                p,
                "--halfdstlta: Will output half way transform (dst) ",
                &v,
                " !",
            );
            o.half_transforms[1] = Some(v);
        }
        b"MASKMOV" => {
            let v = w.name(p)?;
            told(p, "--maskmov: Will apply ", &v, " to mask mov/src !");
            o.masks[0] = Some(v);
        }
        b"MASKDST" => {
            let v = w.name(p)?;
            told(p, "--maskdst: Will apply ", &v, " to mask dst/target !");
            o.masks[1] = Some(v);
        }
        b"TEST" => {
            say(p, "--test: TEST-MODE ");
            let number = w.integer(p)?;
            o.test = Some((number, w.name(p)?));
            return Ok(false);
        }
        b"CONFORM" => say(
            p,
            "--conform: Will conform images to 256^3 and voxels to 1mm!",
        ),
        b"FLOATTYPE" => {
            o.floats = true;
            say(
                p,
                "--floattype: Use float images internally (independent of input)!",
            );
        }
        b"ONEMINUSW" => {
            o.kept = true;
            say(
                p,
                "--oneminusw: Will output 1-weights (zero=outlier), as in earlier versions!",
            );
        }
        b"NOSYM" => {
            o.symmetric = false;
            say(
                p,
                "--nosym: Will resample source to target (no half-way space)!",
            );
        }
        b"WHITEBGMOV" => {
            o.white[0] = true;
            say(p, "--whitebgmov: Will assume white background in MOV!");
        }
        b"WHITEBGDST" => {
            o.white[1] = true;
            say(p, "--whitebgdst: Will assume white background in DST!");
        }
        b"UCHAR" => {
            o.bytes = true;
            say(
                p,
                "--uchar: Will convert images to uchar (with re-scaling and histogram cropping)!",
            );
        }
        b"ISCALEOUT" => {
            let v = w.name(p)?;
            o.intensity = true;
            told(
                p,
                "--iscaleout: Will do --iscale and ouput intensity scale to ",
                &v,
                "",
            );
            o.ratio_out = Some(v);
        }
        b"ISCALEIN" => {
            o.ratio_in = Some(w.name(p)?);
            say(p, "--iscalein: Will use init intensity scale");
        }
        b"HELP" | b"H" => {
            p.put_out(HELP);
            return Err(Stop::Exit(1));
        }
        _ => {
            let dashes = word.iter().take(2).take_while(|&&b| b == b'-').count();
            let whole = [&word[..dashes], &option].concat();
            p.put_err(&[b"\n\nERROR: Option: ", &whole[..], b" unknown !! \n\n"].concat());
            return Err(Stop::Exit(1));
        }
    }
    Ok(true)
}

/// The line of `--subsample`.
pub(crate) fn subsampling(p: &mut Process, n: i32) {
    let what = if n >= 0 {
        format!("--subsample: Will subsample if size is larger than {n} on all axes!")
    } else {
        "--subsample -1: Will not subsample on any scale!".to_string()
    };
    say(p, &what);
}

/// The help, a message, and the end of the program.
fn refused(p: &mut Process, help: bool, what: &str) -> Stop {
    if help {
        p.put_out(HELP);
    }
    p.put_err(format!("\n\nERROR: {what}\n\n").as_bytes());
    Stop::Exit(1)
}

/// No argument at all: the help.
pub(super) fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

pub(super) fn check(p: &mut Process, o: &Options) -> Result<(), Stop> {
    if o.moving.is_none() || o.target.is_none() {
        return Err(refused(p, true, "Please specify --mov and --dst !  "));
    }
    if o.lta.is_none() && !o.intensity_only {
        return Err(refused(p, true, "Please specify --lta !  "));
    }
    let robust = !matches!(o.way, Way::Powell(_));
    if robust && !o.search && o.saturation <= 0.0 && !o.least_squares {
        let what = "Please specify either --satit or --sat <float> !  ";
        return Err(refused(p, true, what));
    }
    if o.mapped.is_some() && o.mapped == o.weights {
        let what = "Resampled input name (--mapmov) cannot be same as --weights output!";
        return Err(refused(p, true, what));
    }
    if o.iterations <= 0 {
        let what = "--maxit must be larger than 0 (max iterations on each resolution)";
        return Err(refused(p, false, what));
    }
    Ok(())
}
