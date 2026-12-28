// SPDX-License-Identifier: Apache-2.0
//! `mri_fwhm`'s command line (spec §1): the options, what they do at once, the checks after them.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::{Process, Stop};

use crate::speech::{number, refuse};

const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");

/// A name, or none given.
pub(super) type Name = Option<Vec<u8>>;

/// A second Gaussian mixed into the smoothing's: the first one's part, the second one's width (mm).
#[derive(Clone, Copy)]
pub(super) struct Mixed {
    pub first: f64,
    pub fwhm: f64,
}

/// The motion blurs' two numbers: the width at the centre (mm), and how it grows with the distance (hundredths).
#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    pub width: f64,
    pub slope: f64,
}

pub(super) struct Options {
    /// The command line, without the options that ask for the version.
    pub said: Vec<u8>,
    pub input: Name,
    pub out: Name,
    pub alone: bool,
    pub save_detrended: bool,
    pub save_unmasked: bool,
    pub mask: Name,
    pub mask_threshold: f64,
    pub auto_mask: Option<f64>,
    pub inverse: bool,
    pub erosions: i32,
    pub mask_out: Name,
    pub regressors: Option<(Vec<u8>, Matrix)>,
    pub order: i32,
    pub square: bool,
    /// By how much it is smoothed: the width and the standard deviation (mm).
    pub by: [f64; 2],
    /// Along each axis.
    pub axes: [f64; 3],
    pub frames_by: f64,
    pub tr: Option<f64>,
    pub mixed: [Option<Mixed>; 3],
    pub median: Option<i32>,
    pub radial: Option<Motion>,
    pub tangential: Option<Motion>,
    /// To which width.
    pub to: Option<[f64; 2]>,
    pub tolerance: f64,
    pub most_trials: i32,
    pub to_file: Name,
    pub normalised: bool,
    pub summary: Name,
    pub width_file: Name,
    pub widths_file: Name,
    pub map_means_file: Name,
    pub map: Name,
    pub likeness: Name,
    pub likeness_axes: Name,
    pub far: Option<(i32, Vec<u8>)>,
    pub two_apart: bool,
    pub made: bool,
    pub made_frames: i32,
    pub seed: i64,
    pub squares: Name,
    pub least_frames: i32,
    pub spm: bool,
    pub threads: Option<i32>,
    pub debug: bool,
    pub only_checked: bool,
}

impl Options {
    fn new() -> Options {
        Options {
            said: Vec::new(),
            input: None,
            out: None,
            alone: false,
            save_detrended: false,
            save_unmasked: false,
            mask: None,
            mask_threshold: 0.5,
            auto_mask: None,
            inverse: false,
            erosions: 0,
            mask_out: None,
            regressors: None,
            order: -1,
            square: false,
            by: [0.0; 2],
            axes: [0.0; 3],
            frames_by: 0.0,
            tr: None,
            mixed: [None; 3],
            median: None,
            radial: None,
            tangential: None,
            to: None,
            tolerance: 0.5,
            most_trials: 20,
            to_file: None,
            normalised: false,
            summary: None,
            width_file: None,
            widths_file: None,
            map_means_file: None,
            map: None,
            likeness: None,
            likeness_axes: None,
            far: None,
            two_apart: false,
            made: false,
            made_frames: -1,
            seed: -1,
            squares: None,
            least_frames: 10,
            spm: false,
            threads: None,
            debug: false,
            only_checked: false,
        }
    }
}

/// The options and how many values they need. They count in any case, but for `--sum2`.
const OPTIONS: &[(&[u8], usize)] = &[
    (b"--help", 0),
    (b"--version", 0),
    (b"--debug", 0),
    (b"--checkopts", 0),
    (b"--nocheckopts", 0),
    (b"--i", 1),
    (b"--o", 1),
    (b"--smooth-only", 0),
    (b"--so", 0),
    (b"--save-detrended", 0),
    (b"--save-unmasked", 0),
    (b"--mask", 1),
    (b"--mask-thresh", 1),
    (b"--auto-mask", 1),
    (b"--mask-inv", 0),
    (b"--nerode", 1),
    (b"--out-mask", 1),
    (b"--x", 1),
    (b"--detrend", 1),
    (b"--sqr", 0),
    (b"--fwhm", 1),
    (b"--gstd", 1),
    (b"--fwhmc", 1),
    (b"--fwhmr", 1),
    (b"--fwhms", 1),
    (b"--fwhmf", 1),
    (b"--tr", 1),
    (b"--g2", 2),
    (b"--g2c", 2),
    (b"--g2r", 2),
    (b"--g2s", 2),
    (b"--median", 1),
    (b"--mb-rad", 2),
    (b"--mb-tan", 2),
    (b"--to-fwhm", 1),
    (b"--to-gstd", 1),
    (b"--to-fwhm-tol", 1),
    (b"--to-fwhm-nmax", 1),
    (b"--to-fwhm-file", 1),
    (b"--inorm", 0),
    (b"--sum", 1),
    (b"--dat", 1),
    (b"--fwhmdat", 1),
    (b"--fwhmvolmn", 1),
    (b"--fwhmvol", 1),
    (b"--ar1", 1),
    (b"--ar1red", 1),
    (b"--arn", 2),
    (b"--ar2", 0),
    (b"--synth", 0),
    (b"--nosynth", 0),
    (b"--synth-frames", 1),
    (b"--seed", 1),
    (b"--nframesmin", 1),
    (b"--ispm", 0),
    (b"--in_nspmzeropad", 1),
    (b"--soap", 4),
    (b"--threads", 1),
    (b"--nthreads", 1),
];

/// The command line's options, or the end of the program.
pub(super) fn parse(p: &mut Process, argv: &[Vec<u8>]) -> Result<Options, Stop> {
    let (versions, words) = p.handle_version_option(argv, super::PROGRAM.as_bytes());
    let mut o = Options::new();
    o.said = words.join(&b' ');
    let words = words.get(1..).unwrap_or_default().to_vec();
    if versions > 0 {
        // (it is written out before the other options are looked at)
        p.flush();
        if words.is_empty() {
            return Err(Stop::Exit(0));
        }
    }
    if words.is_empty() {
        p.put_out(USAGE);
        return Err(Stop::Exit(1));
    }
    let mut rest = &words[..];
    while let Some((word, after)) = rest.split_first() {
        if o.debug {
            let n = rest.len().to_string();
            p.put_out(&[n.as_bytes(), b" ", word, b"\n"].concat());
        }
        let taken = option(p, &mut o, word, after)?;
        rest = &after[taken..];
    }
    Ok(o)
}

fn unknown(p: &mut Process, word: &[u8]) -> Stop {
    p.put_err(&[b"ERROR: Option ", word, b" unknown\n"].concat());
    if word.len() > 1 && word[0] == b'-' && word[1] != b'-' {
        p.put_err(&[b"       Did you really mean -", word, b" ?\n"].concat());
    }
    Stop::Exit(255)
}

fn whole(to: &mut i32, word: &[u8]) {
    *to = sscanf_i32(word).unwrap_or(*to);
}

fn real(to: &mut f64, word: &[u8]) {
    *to = sscanf_f64(word).unwrap_or(*to);
}

/// A width's or a standard deviation's option: both of them (`FWHM = std sqrt(log 256)`).
fn gaussian(to: &mut [f64; 2], word: &[u8], deviation: bool) {
    real(&mut to[usize::from(deviation)], word);
    *to = if deviation {
        [to[1] * per_deviation(), to[1]]
    } else {
        [to[0], to[0] / per_deviation()]
    };
}

/// A Gaussian's width at half its height over its standard deviation.
pub(super) fn per_deviation() -> f64 {
    larmorx_core::math::log(256.0).sqrt()
}

/// One option: how many of the words after it it takes.
fn option(p: &mut Process, o: &mut Options, word: &[u8], after: &[Vec<u8>]) -> Result<usize, Stop> {
    let lower = word.to_ascii_lowercase();
    if word == b"--sum2" {
        let Some(v) = after.first() else {
            return Err(short(p, word, 1));
        };
        o.squares = Some(v.clone());
        return Ok(1);
    }
    let Some(&(name, takes)) = OPTIONS.iter().find(|(n, _)| *n == lower) else {
        return Err(unknown(p, word));
    };
    if after.len() < takes {
        return Err(short(p, word, takes));
    }
    let v: &[u8] = after.first().map_or(b"", |v| v);
    let second: &[u8] = after.get(1).map_or(b"", |v| v);
    let first = || Some(v.to_vec());
    match name {
        b"--help" => {
            p.put_out(USAGE);
            p.put_out(HELP);
            return Err(Stop::Exit(1));
        }
        b"--version" => {
            p.put_out(b"8.2.0\n");
            return Err(Stop::Exit(1));
        }
        b"--debug" => o.debug = true,
        b"--checkopts" => o.only_checked = true,
        b"--nocheckopts" => o.only_checked = false,
        b"--i" => o.input = first(),
        b"--o" => o.out = first(),
        b"--smooth-only" | b"--so" => o.alone = true,
        b"--save-detrended" => o.save_detrended = true,
        b"--save-unmasked" => o.save_unmasked = true,
        b"--mask" => o.mask = first(),
        b"--mask-thresh" => real(&mut o.mask_threshold, v),
        b"--auto-mask" => {
            let mut t = o.auto_mask.unwrap_or(0.1);
            real(&mut t, v);
            o.auto_mask = Some(t);
        }
        b"--mask-inv" => o.inverse = true,
        b"--nerode" => whole(&mut o.erosions, v),
        b"--out-mask" => o.mask_out = first(),
        b"--x" => {
            let Some(m) = p.matlab_read(v)? else {
                return Err(refuse(p, &[b"ERROR: reading ", v]));
            };
            o.regressors = Some((v.to_vec(), m));
        }
        b"--detrend" => {
            whole(&mut o.order, v);
            if o.order > 2 {
                let text = b"ERROR: cannot have detrending order > 2";
                return Err(refuse(p, &[text]));
            }
        }
        b"--sqr" => o.square = true,
        b"--fwhm" => gaussian(&mut o.by, v, false),
        b"--gstd" => gaussian(&mut o.by, v, true),
        b"--fwhmc" => real(&mut o.axes[0], v),
        b"--fwhmr" => real(&mut o.axes[1], v),
        b"--fwhms" => real(&mut o.axes[2], v),
        b"--fwhmf" => real(&mut o.frames_by, v),
        b"--tr" => {
            let mut t = o.tr.unwrap_or(0.0);
            real(&mut t, v);
            o.tr = Some(t);
        }
        b"--g2" | b"--g2c" | b"--g2r" | b"--g2s" => {
            let axes = match name {
                b"--g2" => 0..3,
                b"--g2c" => 0..1,
                b"--g2r" => 1..2,
                _ => 2..3,
            };
            let before = o.mixed[axes.start].unwrap_or(Mixed {
                first: 1.0,
                fwhm: 0.0,
            });
            let mixed = Mixed {
                first: sscanf_f64(v).unwrap_or(before.first),
                fwhm: sscanf_f64(second).unwrap_or(before.fwhm),
            };
            if mixed.first > 1.0 {
                return Err(refuse(
                    p,
                    &[b"ERROR: g2 w1 = ", &number(mixed.first), b" > 1"],
                ));
            }
            o.mixed[axes].fill(Some(mixed));
        }
        b"--median" => {
            let mut n = o.median.unwrap_or(0);
            whole(&mut n, v);
            o.median = Some(n);
        }
        b"--mb-rad" | b"--mb-tan" => {
            let to = match name {
                b"--mb-rad" => &mut o.radial,
                _ => &mut o.tangential,
            };
            let mut m = to.unwrap_or_default();
            real(&mut m.width, v);
            real(&mut m.slope, second);
            *to = Some(m);
        }
        b"--to-fwhm" | b"--to-gstd" => {
            let mut to = o.to.unwrap_or_default();
            gaussian(&mut to, v, name == b"--to-gstd");
            o.to = Some(to);
        }
        b"--to-fwhm-tol" => real(&mut o.tolerance, v),
        b"--to-fwhm-nmax" => whole(&mut o.most_trials, v),
        b"--to-fwhm-file" => o.to_file = first(),
        b"--inorm" => o.normalised = true,
        b"--sum" => o.summary = first(),
        b"--dat" => o.width_file = first(),
        b"--fwhmdat" => o.widths_file = first(),
        b"--fwhmvolmn" => o.map_means_file = first(),
        b"--fwhmvol" => o.map = first(),
        b"--ar1" => o.likeness = first(),
        b"--ar1red" => o.likeness_axes = first(),
        b"--arn" => {
            let mut n = o.far.take().map_or(0, |f| f.0);
            whole(&mut n, v);
            o.far = Some((n, second.to_vec()));
        }
        b"--ar2" => o.two_apart = true,
        b"--synth" => o.made = true,
        b"--nosynth" => o.made = false,
        b"--synth-frames" => {
            whole(&mut o.made_frames, v);
            o.made = true;
        }
        b"--seed" => {
            o.seed = sscanf_i32(v).map_or(o.seed, i64::from);
            o.made = true;
        }
        b"--nframesmin" => whole(&mut o.least_frames, v),
        b"--ispm" => o.spm = true,
        b"--in_nspmzeropad" => {
            if let Some(n) = sscanf_i32(v) {
                p.set_zero_pad_input(n);
            }
            o.spm = true;
        }
        b"--soap" => return Err(super::soap(p, after)?),
        // `--threads`, `--nthreads`
        _ => o.threads = sscanf_i32(v).or(o.threads),
    }
    Ok(takes)
}

fn short(p: &mut Process, word: &[u8], takes: usize) -> Stop {
    let end = if takes == 1 { "" } else { "s" };
    let text = format!(" flag needs {takes} argument{end}\n");
    p.put_err(&[b"ERROR: ", word, text.as_bytes()].concat());
    Stop::Exit(255)
}

/// §1's checks after all options.
pub(super) fn checked(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    if o.input.is_none() && !o.made {
        let text = b"ERROR: need to specify --in or --synth";
        return Err(refuse(p, &[text]));
    }
    if o.regressors.is_some() && o.order >= 0 {
        return Err(refuse(p, &[b"ERROR: cannot use --X and --detrend"]));
    }
    if o.mask.is_some() && o.auto_mask.is_some() {
        return Err(refuse(p, &[b"ERROR: cannot use --mask and --auto-mask"]));
    }
    if o.mask_out.is_some() && o.mask.is_none() && o.auto_mask.is_none() {
        let text = b"ERROR: cannot use --outmask without --mask or --auto-mask";
        return Err(refuse(p, &[text]));
    }
    Ok(())
}

/// A count of rounds of `--soap`, and the numbers of its other words.
pub(super) fn rounds(word: &[u8]) -> i32 {
    sscanf_i32(word).unwrap_or(0)
}
