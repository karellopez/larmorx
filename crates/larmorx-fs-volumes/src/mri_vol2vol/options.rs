// SPDX-License-Identifier: Apache-2.0
//! `mri_vol2vol`'s command line (`specs/mri_vol2vol.md` §1). Several options read their file at once,
//! and four are programs of their own.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Lta, Mri};
use larmorx_fs_core::sse::{div64, mul64};
use larmorx_fs_core::{Process, Stop};

use super::registration::{self, Fsl};
use super::{HELP, USAGE, alone, say, say_all};
use crate::input::Reader;

const PI: f64 = std::f64::consts::PI;

/// A program's option that runs when it is read ([`alone`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alone {
    Warp,
    Morph { older: bool },
    Point { inverted: bool },
}

/// The rotation, the shift and the shear that are put before the registration.
#[derive(Clone, Copy, Debug, Default)]
pub struct Change {
    pub numbers: [f64; 3],
    pub asked: bool,
}

pub struct Options {
    pub debug: bool,
    pub moving: Option<Vec<u8>>,
    pub target: Option<Vec<u8>>,
    pub output: Option<Vec<u8>>,
    pub displacement: Option<Vec<u8>>,
    pub inverted: bool,
    /// The registration, and the array it came from.
    pub registration: Option<Matrix>,
    pub array: Option<Lta>,
    pub register_file: Option<Vec<u8>>,
    pub fsl: Option<Fsl>,
    pub xfm: Option<(Vec<u8>, Matrix)>,
    pub by_headers: bool,
    pub subject: Option<Vec<u8>>,
    pub final_registration: Option<Vec<u8>>,
    pub save_registration: bool,
    pub talairach: bool,
    pub talairach_file: Vec<u8>,
    pub talairach_size: i32,
    pub mni152: bool,
    pub rotation: Change,
    pub shift: Change,
    pub shear: Change,
    /// `--fstarg`'s volume in the subject's folder.
    pub subject_target: Option<Vec<u8>>,
    pub keep_grid: bool,
    pub kernel: bool,
    pub delta: bool,
    pub newer: bool,
    pub template_pulse: bool,
    pub method: Vec<u8>,
    pub sinc_width: i32,
    pub precision: i32,
    pub precision_name: Option<Vec<u8>>,
    pub keep_precision: bool,
    pub fill: bool,
    pub conserve: bool,
    pub upsample: i32,
    pub downsample: Option<[i32; 3]>,
    pub shift_map: Option<Vec<u8>>,
    pub shift_array: Option<Lta>,
    pub direction: i32,
    pub crop: Option<f64>,
    pub slices: Option<[i32; 2]>,
    pub reverse_slices: bool,
    pub slice_bias: Option<f64>,
    pub multiply: Option<f64>,
    pub colours: Option<Vec<u8>>,
    pub noise: bool,
    pub seed: Option<i32>,
    pub soap: Option<(Mri, i32)>,
    pub morph: bool,
    pub inverse_morph: bool,
    pub morph_file: Vec<u8>,
    pub morph_file_as_given: bool,
    pub filter: bool,
    pub cost: Option<Vec<u8>>,
    pub cost_only: bool,
    pub tolerance: f64,
    pub diagnostic: i32,
    /// No volume has been read yet when the checks are done.
    pub clear_errno: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            debug: false,
            moving: None,
            target: None,
            output: None,
            displacement: None,
            inverted: false,
            registration: None,
            array: None,
            register_file: None,
            fsl: None,
            xfm: None,
            by_headers: false,
            subject: None,
            final_registration: None,
            save_registration: false,
            talairach: false,
            talairach_file: b"talairach.xfm".to_vec(),
            talairach_size: 2,
            mni152: false,
            rotation: Change::default(),
            shift: Change::default(),
            shear: Change::default(),
            subject_target: None,
            keep_grid: false,
            kernel: false,
            delta: false,
            newer: false,
            template_pulse: false,
            method: b"trilinear".to_vec(),
            sinc_width: 0,
            precision: larmorx_fs_core::mri::types::FLOAT,
            precision_name: None,
            keep_precision: false,
            fill: false,
            conserve: false,
            upsample: 2,
            downsample: None,
            shift_map: None,
            shift_array: None,
            direction: 2,
            crop: None,
            slices: None,
            reverse_slices: false,
            slice_bias: None,
            multiply: None,
            colours: None,
            noise: false,
            seed: None,
            soap: None,
            morph: false,
            inverse_morph: false,
            morph_file: b"talairach.m3z".to_vec(),
            morph_file_as_given: false,
            filter: false,
            cost: None,
            cost_only: false,
            tolerance: 1e-3,
            diagnostic: -1,
            clear_errno: false,
        }
    }
}

/// How an option's word is compared.
#[derive(Clone, Copy)]
enum Word {
    /// The whole word, in any case.
    Whole,
    /// Its first letters, in any case.
    Starts(usize),
    /// The whole word as it stands.
    Exact,
}
use Word::{Exact, Starts, Whole};

/// The options in FreeSurfer's order of comparisons, and how many values each needs.
const OPTIONS: &[(&str, Word, usize)] = &[
    ("--help", Whole, 0),
    ("--version", Whole, 0),
    ("--debug", Whole, 0),
    ("--tal", Whole, 0),
    ("--inv", Whole, 0),
    ("--no-resample", Whole, 0),
    ("--no-resample-scale", Whole, 1),
    ("--regheader", Whole, 0),
    ("--kernel", Whole, 0),
    ("--nomr", Whole, 0),
    ("--mr", Whole, 0),
    ("--delta", Whole, 0),
    ("--no-save-reg", Whole, 0),
    ("--save-reg", Whole, 0),
    ("--cost-only", Whole, 0),
    ("--synth", Whole, 0),
    ("--soap", Whole, 2),
    ("--new", Whole, 0),
    ("--fill-average", Whole, 0),
    ("--fill-conserve", Whole, 0),
    ("--fill-upsample", Whole, 1),
    ("--downsample", Whole, 3),
    ("--morph", Whole, 0),
    ("--fstarg", Whole, 0),
    ("--inv-morph", Whole, 0),
    ("--m3z", Whole, 1),
    ("--noDefM3zPath", Whole, 0),
    ("--mov", Whole, 1),
    ("--vsm", Whole, 1),
    ("--vsm-reg", Whole, 1),
    ("--vsm-pedir", Exact, 1),
    ("--targ", Whole, 1),
    ("--reg", Whole, 1),
    ("--lta", Whole, 1),
    ("--lta-inv", Whole, 1),
    ("--mni152reg", Whole, 0),
    ("--reg-final", Whole, 1),
    ("--s", Whole, 1),
    ("--copy-ctab", Exact, 0),
    ("--fsl", Whole, 1),
    ("--fslreg", Whole, 1),
    ("--xfm", Whole, 1),
    ("--talxfm", Whole, 1),
    ("--out", Whole, 1),
    ("--o", Whole, 1),
    ("--disp", Whole, 1),
    ("--talres", Starts(8), 1),
    ("--crop", Starts(6), 1),
    ("--mul", Exact, 1),
    ("--slice-crop", Starts(12), 2),
    ("--slice-reverse", Whole, 0),
    ("--slice-bias", Whole, 1),
    ("--interp", Starts(8), 1),
    ("--tril", Starts(6), 0),
    ("--neare", Starts(7), 0),
    ("--cubic", Whole, 0),
    ("--precision", Whole, 1),
    ("--keep-precision", Whole, 0),
    ("--seed", Whole, 1),
    ("--sd", Starts(4), 1),
    ("--ct", Starts(4), 1),
    ("--rot", Whole, 3),
    ("--trans", Whole, 3),
    ("--shear", Whole, 3),
    ("--vg-thresh", Exact, 1),
    ("--filter", Exact, 0),
    ("--gdiagno", Exact, 1),
    ("--subject", Whole, 1),
    ("--cost", Whole, 1),
    ("--spm-warp", Whole, 5),
    ("--gcam", Whole, 7),
    ("--gcam0", Whole, 7),
    ("--map-point", Whole, 7),
    ("--map-point-inv-lta", Whole, 7),
];

fn known(word: &[u8]) -> Option<(&'static str, usize)> {
    let is = |&&(name, how, _): &&(&'static str, Word, usize)| match how {
        Whole => word.eq_ignore_ascii_case(name.as_bytes()),
        Exact => word == name.as_bytes(),
        Starts(n) => word
            .get(..n)
            .is_some_and(|w| w.eq_ignore_ascii_case(&name.as_bytes()[..n])),
    };
    OPTIONS.iter().find(is).map(|&(name, _, n)| (name, n))
}

/// The options, or the end of the program that one of them is.
pub fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut reader = Reader::default();
    let mut rest = args;
    while let Some((word, after)) = rest.split_first() {
        if o.debug {
            let head = format!("{} ", rest.len());
            say_all(p, &[head.as_bytes(), word]);
        }
        let Some((name, count)) = known(word) else {
            let mut text = [b"ERROR: Option ", &word[..], b" unknown\n"].concat();
            if word.len() > 1 && word[0] == b'-' && word[1] != b'-' {
                text.extend([b"       Did you really mean -", &word[..], b" ?\n"].concat());
            }
            p.put_err(&text);
            return Err(Stop::Exit(255));
        };
        if after.len() < count {
            return Err(missing(p, name, word, count));
        }
        let (values, left) = after.split_at(count);
        // (a value that may follow: a word that does not start with `--`)
        let more = left.first().filter(|w| !w.starts_with(b"--"));
        let taken = option(p, &mut o, &mut reader, name, values, more)?;
        rest = &left[usize::from(taken)..];
    }
    Ok(o)
}

/// Too few values.
fn missing(p: &mut Process, name: &str, word: &[u8], count: usize) -> Stop {
    let mut asked = count;
    match name {
        "--spm-warp" => {
            say(p, "  --spm-warp mov movlta warp interp out");
            asked = 6;
        }
        "--gcam" | "--gcam0" => say(p, "  --gcam mov srclta gcam dstlta vsm interp out"),
        "--map-point" | "--map-point-inv-lta" => {
            say(p, "  --map-point a b c incoords lta outcoords outfile");
            say(p, "  coords: 1=tkras, 2=scannerras, 3=vox");
        }
        _ => {}
    }
    p.cmd_arg_n_err(word, asked as i32)
}

/// `sscanf("%d")` and `sscanf("%f")`: a word that is no number changes nothing.
fn whole(word: &[u8], to: &mut i32) {
    if let Some(v) = sscanf_i32(word) {
        *to = v;
    }
}

fn number(word: &[u8], to: &mut f64) {
    if let Some(v) = sscanf_f64(word) {
        *to = v;
    }
}

fn three(words: &[Vec<u8>], to: &mut Change) {
    to.asked = true;
    for (word, to) in words.iter().zip(&mut to.numbers) {
        number(word, to);
    }
}

/// One option: whether it took the word after its values.
fn option(
    p: &mut Process,
    o: &mut Options,
    reader: &mut Reader,
    name: &str,
    values: &[Vec<u8>],
    more: Option<&Vec<u8>>,
) -> Result<bool, Stop> {
    let value = || values[0].clone();
    match name {
        "--help" => {
            p.put_out(USAGE);
            p.put_out(HELP);
            return Err(Stop::Exit(1));
        }
        "--version" => {
            say(p, "8.2.0");
            return Err(Stop::Exit(1));
        }
        "--debug" => o.debug = true,
        "--tal" => o.talairach = true,
        "--inv" => o.inverted = true,
        "--no-resample" => o.keep_grid = true,
        "--no-resample-scale" => {
            let variable = larmorx_fs_core::volume::info::CHANGE_VOX_SIZE;
            p.env.set(variable.as_bytes(), &values[0]);
            o.keep_grid = true;
        }
        "--regheader" => o.by_headers = true,
        "--kernel" => o.kernel = true,
        "--nomr" => o.template_pulse = false,
        "--mr" => o.template_pulse = true,
        "--delta" => o.delta = true,
        "--no-save-reg" => o.save_registration = false,
        "--save-reg" => o.save_registration = true,
        "--cost-only" => o.cost_only = true,
        "--synth" => o.noise = true,
        "--soap" => {
            let Some(control) = reader.read_named(p, &values[0])? else {
                p.error_exit(-1, b"")?;
                return Err(Stop::Exit(255));
            };
            let mut n = 0;
            whole(&values[1], &mut n);
            let head = b"performing soap bubble smoothing using ";
            let end = format!(" for {n} iterations");
            say_all(p, &[head, &values[0], end.as_bytes()]);
            o.soap = Some((control, n));
        }
        "--new" => o.newer = true,
        "--fill-average" => (o.fill, o.conserve) = (true, false),
        "--fill-conserve" => (o.fill, o.conserve) = (true, true),
        "--fill-upsample" => whole(&values[0], &mut o.upsample),
        "--downsample" => {
            let mut by = o.downsample.unwrap_or_default();
            values
                .iter()
                .zip(&mut by)
                .for_each(|(word, to)| whole(word, to));
            o.downsample = Some(by);
            (o.fill, o.conserve, o.upsample) = (true, false, 2);
            o.by_headers = true;
        }
        "--morph" => {
            o.morph = true;
            o.subject_target.get_or_insert(b"orig.mgz".to_vec());
        }
        "--fstarg" => {
            let taken = more.is_some();
            let file = more.cloned().unwrap_or(b"orig.mgz".to_vec());
            say_all(p, &[b"fstargfile ", &file]);
            o.subject_target = Some(file);
            return Ok(taken);
        }
        "--inv-morph" => (o.morph, o.inverse_morph, o.inverted) = (true, true, true),
        "--m3z" => (o.morph, o.morph_file) = (true, value()),
        "--noDefM3zPath" => {
            o.morph_file_as_given = true;
            if o.registration.is_none() {
                o.registration = Some(registration::identity(p)?);
            }
            say(p, "Using the m3z file as it is; no assumed location.");
        }
        "--mov" => o.moving = Some(value()),
        "--vsm" => {
            (o.shift_map, o.newer) = (Some(value()), true);
            if let Some(word) = more {
                whole(word, &mut o.direction);
                return Ok(true);
            }
        }
        "--vsm-reg" => {
            let read = registration::read_array(p, &values[0])?;
            o.shift_array = Some(read.ok_or(Stop::Exit(1))?);
        }
        "--vsm-pedir" => whole(&values[0], &mut o.direction),
        "--targ" => o.target = Some(value()),
        "--reg" => registration::from_file(p, o, &values[0])?,
        "--lta" => registration::from_array(p, o, &values[0], false)?,
        "--lta-inv" => registration::from_array(p, o, &values[0], true)?,
        "--mni152reg" => {
            let home = p.env.get("FSLDIR").unwrap_or(b"(null)").to_vec();
            let end = b"/data/standard/MNI152_T1_2mm.nii.gz";
            o.target = Some(super::checked_path(p, &[&home, end])?);
            o.mni152 = true;
        }
        "--reg-final" => o.final_registration = Some(value()),
        "--s" => {
            o.subject = Some(value());
            o.registration = Some(registration::identity(p)?);
        }
        "--copy-ctab" => p.env.set(b"FS_COPY_HEADER_CTAB", b"1"),
        "--fsl" | "--fslreg" => {
            o.fsl = Some(Fsl::read(p, &values[0], more.map(|m| &m[..]))?);
            return Ok(more.is_some());
        }
        "--xfm" => {
            let read = p.regio_read_mincxfm(&values[0], false);
            let matrix = read.matrix.filter(|_| read.status == 0);
            o.xfm = Some((value(), matrix.ok_or(Stop::Exit(1))?));
            o.by_headers = true;
        }
        "--talxfm" => (o.talairach_file, o.talairach) = (value(), true),
        "--out" | "--o" => o.output = Some(value()),
        "--disp" => o.displacement = Some(value()),
        "--talres" => {
            whole(&values[0], &mut o.talairach_size);
            let n = o.talairach_size;
            if n != 1 && n != 2 {
                say(p, &format!("ERROR: tal res {n} invalid. Only use 1 or 2"));
                return Err(Stop::Exit(1));
            }
        }
        "--crop" => number(&values[0], o.crop.get_or_insert(0.0)),
        "--mul" => {
            let digits = b"0123456789-+.";
            if !values[0].first().is_some_and(|c| digits.contains(c)) {
                say(p, "ERROR: value passed to the --mul flag must be a number");
                say(p, "       If you want to multiply two images, use fscalc");
                return Err(Stop::Exit(1));
            }
            number(&values[0], o.multiply.get_or_insert(0.0));
        }
        "--slice-crop" => {
            let slices = o.slices.get_or_insert([0; 2]);
            values
                .iter()
                .zip(slices)
                .for_each(|(word, to)| whole(word, to));
        }
        "--slice-reverse" => o.reverse_slices = true,
        "--slice-bias" => number(&values[0], o.slice_bias.get_or_insert(1.0)),
        "--interp" => {
            o.method = value();
            if let Some(word) = more.filter(|_| values[0] == b"sinc") {
                whole(word, &mut o.sinc_width);
                return Ok(true);
            }
        }
        "--tril" => o.method = b"trilinear".to_vec(),
        "--neare" => o.method = b"nearest".to_vec(),
        "--cubic" => o.method = b"cubic".to_vec(),
        "--precision" => {
            o.precision_name = Some(value());
            o.precision = larmorx_fs_core::mri::names::precision_code(&values[0]);
            if o.precision < 0 {
                say_all(p, &[b"ERROR: precision ", &values[0], b" unrecognized"]);
                say(
                    p,
                    "       legal values are uchar, short, int, long, and float",
                );
                return Err(Stop::Exit(1));
            }
        }
        "--keep-precision" => o.keep_precision = true,
        "--seed" => {
            whole(&values[0], o.seed.get_or_insert(-1));
            o.noise = true;
        }
        "--sd" => p.env.set(b"SUBJECTS_DIR", &values[0]),
        "--ct" => o.colours = Some(value()),
        "--rot" => {
            three(values, &mut o.rotation);
            for a in &mut o.rotation.numbers {
                *a = mul64(*a, div64(PI, 180.0));
            }
        }
        "--trans" => three(values, &mut o.shift),
        "--shear" => three(values, &mut o.shear),
        "--vg-thresh" => number(&values[0], &mut o.tolerance),
        "--filter" => o.filter = true,
        "--gdiagno" => whole(&values[0], &mut o.diagnostic),
        "--subject" => o.subject = Some(value()),
        "--cost" => o.cost = Some(value()),
        "--spm-warp" => return Err(run_alone(p, o, Alone::Warp, values)),
        "--gcam" => return Err(run_alone(p, o, Alone::Morph { older: false }, values)),
        "--gcam0" => return Err(run_alone(p, o, Alone::Morph { older: true }, values)),
        "--map-point" => return Err(run_alone(p, o, Alone::Point { inverted: false }, values)),
        _ => return Err(run_alone(p, o, Alone::Point { inverted: true }, values)),
    }
    Ok(false)
}

fn run_alone(p: &mut Process, o: &Options, what: Alone, words: &[Vec<u8>]) -> Stop {
    let done = match what {
        Alone::Warp => alone::warp(p, words),
        Alone::Morph { older } => alone::morph(p, o, words, older),
        Alone::Point { inverted } => alone::point(p, words, inverted),
    };
    done.map_or_else(|stop| stop, Stop::Exit)
}
