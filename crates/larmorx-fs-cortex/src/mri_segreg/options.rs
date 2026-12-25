// SPDX-License-Identifier: Apache-2.0
//! `mri_segreg`'s command line (spec §1): the options, what they set, the files some of them read at once.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1926, FS_1927, FS_2053};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Lta, Mri};
use larmorx_fs_core::volume::ltaread::{FileSystem, RegisterRead};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::cost::{Form, Penalty};
use super::report::{create, text};
use super::tanh::LANES;

/// A name, or none: FreeSurfer prints the ones never given as `(null)`.
pub(crate) type Name = Option<Vec<u8>>;

/// A distance along the normal: millimetres or a part of the thickness, whichever was given last.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reach {
    pub part: bool,
    pub fraction: f64,
    pub distance: f64,
}

/// A search's range.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Range {
    pub from: f64,
    pub to: f64,
    pub step: f64,
}

/// A registration given on the command line.
pub(crate) struct Start {
    pub matrix: Option<Matrix>,
    pub intensity: f32,
}

/// How the volume is read, by FreeSurfer's numbers.
pub(crate) const NEAREST: i32 = 0;
pub(crate) const TRILINEAR: i32 = 1;
pub(crate) const SINC: i32 = 2;
pub(crate) const CUBIC: i32 = 5;

pub(crate) struct Options {
    pub mov: Name,
    pub start_name: Name,
    pub start: Option<Start>,
    pub from_header: bool,
    pub subject: Name,
    pub out_reg: Name,
    pub summary: Name,
    pub current: Name,
    pub target: Name,
    pub out: Name,
    pub subjects: Name,
    /// `--sd`: the folder was given on the command line.
    pub subjects_given: bool,
    /// Degrees, turned into radians when they are used.
    pub rotation: [f64; 3],
    pub shift: [f64; 3],
    pub scale: [f64; 3],
    pub shear: [f64; 3],
    /// Which of the four changes were asked for, in the order they are made.
    pub changed: [bool; 4],
    pub random_rotation: f64,
    pub random_shift: f64,
    pub noise: Option<f64>,
    pub seed: i64,
    pub seed_given: bool,
    pub frame: i32,
    pub middle: bool,
    pub abs: bool,
    pub fwhm: f64,
    pub surface: Name,
    pub sides: [bool; 2],
    pub cortex: Reach,
    pub white: Reach,
    pub cortex_label: bool,
    pub mask: bool,
    pub masks: [Option<Mri>; 2],
    pub label: Option<Label>,
    pub interp_name: Vec<u8>,
    pub interp: i32,
    /// `sinc`'s half width, shown and never used.
    pub interp_width: i32,
    pub zeros: bool,
    pub vsm: Name,
    pub vsm_axis: i32,
    pub vsm_scale: f64,
    pub vsm_reg: Option<Lta>,
    /// The cost's form, the last one given.
    pub form: Form,
    pub slope: f64,
    pub centre: f64,
    pub targets: Option<[Option<Mri>; 2]>,
    pub parameters: i32,
    pub every: i32,
    pub most: i32,
    pub tolerance: f64,
    pub line_tolerance: f64,
    pub one: Option<Range>,
    pub one_of: i32,
    pub grid: Option<Range>,
    /// `--brute_trans`' own range.
    pub grid_shift: Option<Range>,
    /// `--brute` itself was given.
    pub grid_whole: bool,
    pub grid_every: i32,
    pub search_file: Name,
    pub search_only: bool,
    pub lowest_file: Name,
    pub first_file: Name,
    pub parameters_file: Name,
    pub distance_file: Name,
    pub relative_file: Name,
    pub evaluations_file: Name,
    pub cost_stem: Name,
    pub contrast_stem: Name,
    pub first_cost_stem: Name,
    pub first_cost_only: bool,
    pub difference_stem: Name,
    pub profile: bool,
    pub least: i32,
    pub debug: bool,
    /// Something was written on standard error already.
    spoken: bool,
}

impl Options {
    fn new(p: &Process) -> Options {
        let zero = [0.0; 3];
        Options {
            mov: None,
            start_name: None,
            start: None,
            from_header: false,
            subject: None,
            out_reg: None,
            summary: None,
            current: None,
            target: None,
            out: None,
            subjects: p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec),
            subjects_given: false,
            rotation: zero,
            shift: zero,
            scale: [1.0; 3],
            shear: zero,
            changed: [false; 4],
            random_rotation: 0.0,
            random_shift: 0.0,
            noise: None,
            seed: 0,
            seed_given: false,
            frame: 0,
            middle: false,
            abs: false,
            fwhm: 0.0,
            surface: Some(b"white".to_vec()),
            sides: [true; 2],
            cortex: Reach {
                part: true,
                fraction: 0.5,
                distance: 2.0,
            },
            white: Reach {
                part: false,
                fraction: 0.5,
                distance: 2.0,
            },
            cortex_label: true,
            mask: false,
            masks: [None, None],
            label: None,
            interp_name: b"trilinear".to_vec(),
            interp: TRILINEAR,
            interp_width: 0,
            zeros: false,
            vsm: None,
            vsm_axis: 2,
            vsm_scale: 1.0,
            vsm_reg: None,
            form: Form::Sign(-1),
            slope: 0.5,
            centre: 0.0,
            targets: None,
            parameters: 6,
            every: 1,
            most: 36,
            tolerance: 1e-8,
            line_tolerance: 1e-8,
            one: None,
            one_of: 2,
            grid: None,
            grid_shift: None,
            grid_whole: false,
            grid_every: 100,
            search_file: None,
            search_only: false,
            lowest_file: None,
            first_file: None,
            parameters_file: None,
            distance_file: None,
            relative_file: None,
            evaluations_file: None,
            cost_stem: None,
            contrast_stem: None,
            first_cost_stem: None,
            first_cost_only: false,
            difference_stem: None,
            profile: false,
            least: 3,
            debug: false,
            spoken: false,
        }
    }

    /// What a contrast costs.
    pub fn penalty(&self) -> Penalty {
        Penalty {
            form: self.form,
            slope: self.slope,
            centre: self.centre,
            zeros: self.zeros,
        }
    }
}

/// The options that take values, and how many (as FreeSurfer asks for them before it reads any).
const VALUES: &[(&[u8], usize)] = &[
    (b"--mov", 1),
    (b"--init-reg", 1),
    (b"--reg", 1),
    (b"--regheader", 1),
    (b"--s", 1),
    (b"--out-reg", 1),
    (b"--sum", 1),
    (b"--cur-reg", 1),
    (b"--target-volume", 1),
    (b"--o", 1),
    (b"--sd", 1),
    (b"--rot", 3),
    (b"--trans", 3),
    (b"--scale", 3),
    (b"--shear", 3),
    (b"--rot-rand", 1),
    (b"--trans-rand", 1),
    (b"--noise", 1),
    (b"--seed", 1),
    (b"--frame", 1),
    (b"--fwhm", 1),
    (b"--gm-proj-frac", 1),
    (b"--gm-proj-abs", 1),
    (b"--wm-proj-frac", 1),
    (b"--wm-proj-abs", 1),
    (b"--lh-mask", 1),
    (b"--rh-mask", 1),
    (b"--vsm", 1),
    (b"--vsm-pedir", 1),
    (b"--vsm-scale", 1),
    (b"--vsm-reg", 1),
    (b"--wm-gt-gm", 1),
    (b"--gm-gt-wm", 1),
    (b"--slope", 1),
    (b"--c0", 1),
    (b"--offset", 1),
    (b"--targ-con", 2),
    (b"--dof", 1),
    (b"--nsub", 1),
    (b"--subsamp", 1),
    (b"--skip", 1),
    (b"--nmax", 1),
    (b"--tol", 1),
    (b"--tol1d", 1),
    (b"--1dpreopt", 3),
    (b"--preopt-dim", 1),
    (b"--brute", 3),
    (b"--brute_trans", 3),
    (b"--subsamp-brute", 1),
    (b"--preopt-file", 1),
    (b"--mincost", 1),
    (b"--initcost", 1),
    (b"--param", 1),
    (b"--rms", 1),
    (b"--relcost", 1),
    (b"--cost-eval", 1),
    (b"--surf-cost", 1),
    (b"--surf-con", 1),
    (b"--init-surf-cost", 1),
    (b"--surf-cost-diff", 1),
    (b"--cf", 1),
    (b"--tx-mmd", 3),
    (b"--ty-mmd", 3),
    (b"--tz-mmd", 3),
    (b"--ax-mmd", 3),
    (b"--ay-mmd", 3),
    (b"--az-mmd", 3),
    (b"--n1dmin", 1),
    (b"--cost", 1),
];

/// The options read as they are written; FreeSurfer reads the others in any case.
const AS_WRITTEN: [&[u8]; 3] = [b"--vsm-pedir", b"--vsm-reg", b"--target-volume"];

/// The options that take nothing, but after which FreeSurfer leaves a word out (FS-1926).
const SWALLOW: [&[u8]; 3] = [b"--penalty-abs", b"--ignore-neg", b"--init-surf-cost-only"];

/// The unused searches' options, for the counts they print.
const UNUSED: [(&[u8], &str); 6] = [
    (b"--tx-mmd", "ntx"),
    (b"--ty-mmd", "nty"),
    (b"--tz-mmd", "ntz"),
    (b"--ax-mmd", "nax"),
    (b"--ay-mmd", "nay"),
    (b"--az-mmd", "naz"),
];

/// The command line's options, or the end of the program.
pub(crate) fn parse(p: &mut Process, argv: &[Vec<u8>], help: &[u8]) -> Result<Options, Stop> {
    let mut o = Options::new(p);
    let (versions, words) = p.handle_version_option(argv, super::PROGRAM.as_bytes());
    let mut words = words.get(1..).unwrap_or_default().to_vec();
    if versions > 0 && words.is_empty() {
        return Err(Stop::Exit(0));
    }
    if versions > 0 {
        // (FreeSurfer goes on with as many words as before: the last places keep the last one)
        if p.mode().reproduce() {
            let last = argv.last().cloned().unwrap_or_default();
            words.extend(std::iter::repeat_n(last, versions));
            p.note(&FS_1927, "the last word read once more after the version");
        } else {
            p.note(&FS_1927, "the words given, each read once");
        }
    }
    if words.is_empty() {
        p.put_out(help);
        return Err(Stop::Exit(1));
    }
    let mut rest = &words[..];
    while let Some((word, after)) = rest.split_first() {
        if o.debug {
            p.put_out(&[&format!("{} ", rest.len()).into_bytes()[..], word, b"\n"].concat());
        }
        let taken = option(p, &mut o, word, after, help)?;
        rest = &after[taken.min(after.len())..];
    }
    Ok(o)
}

/// `%lf` of a word into a number that stays as it was when the word begins with none.
fn number(to: &mut f64, word: &[u8]) {
    if let Some(v) = sscanf_f64(word) {
        *to = v;
    }
}

fn whole(to: &mut i32, word: &[u8]) {
    if let Some(v) = sscanf_i32(word) {
        *to = v;
    }
}

fn three(to: &mut [f64; 3], words: &[Vec<u8>]) {
    for (to, w) in to.iter_mut().zip(words) {
        number(to, w);
    }
}

/// `ERROR: <option> flag needs <n> argument(s)`, status 255.
fn missing(p: &mut Process, option: &[u8], n: usize) -> Stop {
    let text = if n == 1 {
        " flag needs 1 argument\n".to_owned()
    } else {
        format!(" flag needs {n} arguments\n")
    };
    p.put_err(&[b"ERROR: ", option, text.as_bytes()].concat());
    Stop::Exit(255)
}

/// One option: how many of the words after it it takes.
fn option(
    p: &mut Process,
    o: &mut Options,
    word: &[u8],
    after: &[Vec<u8>],
    help: &[u8],
) -> Result<usize, Stop> {
    let lower = word.to_ascii_lowercase();
    let name: &[u8] = if AS_WRITTEN.contains(&&lower[..]) {
        word
    } else {
        &lower
    };
    let takes = VALUES.iter().find(|(n, _)| *n == name).map_or(0, |v| v.1);
    if after.len() < takes {
        return Err(missing(p, word, takes));
    }
    let v = &after[..takes];
    let name_of = |k: usize| Some(v[k].clone());
    match name {
        b"--help" => {
            p.put_out(&[help, b"\n", VERSION, b"\n"].concat());
            return Err(Stop::Exit(1));
        }
        b"--version" => {
            p.put_out(VERSION);
            return Err(Stop::Exit(1));
        }
        b"--debug" => o.debug = true,
        b"--mov" => o.mov = name_of(0),
        b"--init-reg" | b"--reg" => {
            o.start_name = name_of(0);
            start(p, o, &v[0])?;
        }
        b"--regheader" => {
            o.from_header = true;
            o.subject = name_of(0);
        }
        b"--s" => o.subject = name_of(0),
        b"--out-reg" => o.out_reg = name_of(0),
        b"--sum" => o.summary = name_of(0),
        b"--cur-reg" => o.current = name_of(0),
        b"--target-volume" => o.target = name_of(0),
        b"--o" => o.out = name_of(0),
        b"--sd" => {
            p.put_out(&[b"using ", &v[0][..], b" as SUBJECTS_DIR\n"].concat());
            o.subjects = name_of(0);
            o.subjects_given = true;
        }
        b"--rot" => {
            three(&mut o.rotation, v);
            o.changed[0] = true;
        }
        b"--trans" => {
            three(&mut o.shift, v);
            o.changed[1] = true;
        }
        b"--scale" => {
            three(&mut o.scale, v);
            o.changed[2] = true;
        }
        b"--shear" => {
            three(&mut o.shear, v);
            o.changed[3] = true;
        }
        b"--rot-rand" => {
            number(&mut o.random_rotation, &v[0]);
            o.changed[0] = true;
        }
        b"--trans-rand" => {
            number(&mut o.random_shift, &v[0]);
            o.changed[1] = true;
        }
        b"--noise" => {
            let mut sd = o.noise.unwrap_or(0.0);
            number(&mut sd, &v[0]);
            o.noise = Some(sd);
        }
        b"--seed" => {
            if let Some(s) = sscanf_i32(&v[0]) {
                o.seed = i64::from(s);
                o.seed_given = true;
            }
        }
        b"--frame" => whole(&mut o.frame, &v[0]),
        b"--mid-frame" => o.middle = true,
        b"--abs" => o.abs = true,
        b"--no-abs" => o.abs = false,
        b"--fwhm" => number(&mut o.fwhm, &v[0]),
        b"--surf" | b"--label" if after.is_empty() => {
            if p.mode().fix() {
                p.note(&FS_2053, "an error: its value is missing");
                return Err(missing(p, word, 1));
            }
            if name == b"--label" {
                p.note(&FS_2053, "FreeSurfer's crash");
                return Err(super::CRASHED);
            }
            p.note(&FS_2053, "a surface without a name");
            o.surface = None;
            return Ok(1);
        }
        b"--surf" => {
            o.surface = Some(after[0].clone());
            return Ok(1);
        }
        b"--label" => {
            o.label = Some(label(p, o.spoken, &after[0])?);
            return Ok(1);
        }
        b"--lh-only" => o.sides = [true, false],
        b"--rh-only" => o.sides = [false, true],
        b"--gm-proj-frac" => {
            number(&mut o.cortex.fraction, &v[0]);
            o.cortex.part = true;
        }
        b"--gm-proj-abs" => {
            number(&mut o.cortex.distance, &v[0]);
            o.cortex.part = false;
        }
        b"--wm-proj-frac" => {
            number(&mut o.white.fraction, &v[0]);
            o.white.part = true;
        }
        b"--wm-proj-abs" => {
            number(&mut o.white.distance, &v[0]);
            o.white.part = false;
        }
        b"--no-cortex-label" => o.cortex_label = false,
        b"--mask" => o.mask = true,
        b"--no-mask" => o.mask = false,
        b"--lh-mask" | b"--rh-mask" => {
            let k = usize::from(name == b"--rh-mask");
            o.masks[k] = Some(volume(p, o, &v[0])?.ok_or(Stop::Exit(1))?);
            o.mask = true;
        }
        b"--exclude-zero-voxels" => o.zeros = false,
        b"--include-zero-voxels" => o.zeros = true,
        b"--vsm" => {
            o.vsm = name_of(0);
            if let Some(axis) = after.get(1).filter(|a| !a.starts_with(b"--")) {
                whole(&mut o.vsm_axis, axis);
                return Ok(2);
            }
        }
        b"--vsm-pedir" => whole(&mut o.vsm_axis, &v[0]),
        b"--vsm-scale" => number(&mut o.vsm_scale, &v[0]),
        b"--vsm-reg" => {
            let read = p.lta_read_ex(&v[0], &mut FileSystem)?;
            o.vsm_reg = Some(read.ok_or(Stop::Exit(1))?);
        }
        b"--t1" => o.form = Form::Sign(1),
        b"--t2" | b"--bold" => o.form = Form::Sign(-1),
        b"--wm-gt-gm" => {
            o.form = Form::Sign(1);
            number(&mut o.slope, &v[0]);
        }
        b"--gm-gt-wm" => {
            o.form = Form::Sign(-1);
            number(&mut o.slope, &v[0]);
        }
        b"--slope" => number(&mut o.slope, &v[0]),
        b"--c0" | b"--offset" => number(&mut o.centre, &v[0]),
        b"--penalty-abs" => o.form = Form::Abs,
        b"--ignore-neg" => o.form = Form::IgnoreNegative,
        b"--targ-con" => {
            o.targets = Some([volume(p, o, &v[0])?, volume(p, o, &v[1])?]);
        }
        b"--dof" => whole(&mut o.parameters, &v[0]),
        b"--9" => o.parameters = 9,
        b"--nsub" | b"--subsamp" | b"--skip" => whole(&mut o.every, &v[0]),
        b"--nmax" => whole(&mut o.most, &v[0]),
        b"--tol" => number(&mut o.tolerance, &v[0]),
        b"--tol1d" => number(&mut o.line_tolerance, &v[0]),
        b"--1dpreopt" => range(o.one.get_or_insert_default(), v),
        b"--preopt-dim" => whole(&mut o.one_of, &v[0]),
        b"--brute" => {
            range(o.grid.get_or_insert_default(), v);
            o.grid_whole = true;
        }
        b"--brute_trans" => {
            range(o.grid_shift.get_or_insert_default(), v);
            o.grid.get_or_insert_default();
        }
        b"--subsamp-brute" => whole(&mut o.grid_every, &v[0]),
        b"--preopt-file" => o.search_file = name_of(0),
        b"--preopt-only" => o.search_only = true,
        b"--mincost" => o.lowest_file = name_of(0),
        b"--initcost" => o.first_file = name_of(0),
        b"--param" => o.parameters_file = name_of(0),
        b"--rms" => o.distance_file = name_of(0),
        b"--relcost" => o.relative_file = name_of(0),
        b"--cost-eval" => o.evaluations_file = name_of(0),
        b"--surf-cost" => o.cost_stem = name_of(0),
        b"--surf-con" => o.contrast_stem = name_of(0),
        b"--init-surf-cost" => o.first_cost_stem = name_of(0),
        b"--init-surf-cost-only" => o.first_cost_only = true,
        b"--surf-cost-diff" => o.difference_stem = name_of(0),
        b"--cf" => return Err(curve(p, o, &v[0])?),
        b"--profile" => o.profile = true,
        b"--n1dmin" => whole(&mut o.least, &v[0]),
        b"--cost" => {}
        _ if UNUSED.iter().any(|(n, _)| *n == name) => {
            let k = UNUSED.iter().position(|(n, _)| *n == name).unwrap_or(0);
            unused(p, k, v)?;
        }
        _ if name.starts_with(b"--interp") => return interpolation(p, o, word, after),
        _ if name.starts_with(b"--tril") => named(o, b"trilinear"),
        _ if name.starts_with(b"--neare") => named(o, b"nearest"),
        _ => {
            p.put_err(&[b"ERROR: Option ", word, b" unknown\n"].concat());
            if word.starts_with(b"-") && !word.starts_with(b"--") {
                p.put_err(&[b"       Did you really mean -", word, b" ?\n"].concat());
            }
            return Err(Stop::Exit(255));
        }
    }
    if SWALLOW.contains(&name) {
        return Ok(swallowed(p, word, after));
    }
    Ok(takes)
}

/// `EINVAL`.
const INVALID: i32 = 22;

/// The program's own `--version`.
const VERSION: &[u8] = b"8.2.0\n";

fn range(r: &mut Range, v: &[Vec<u8>]) {
    number(&mut r.from, &v[0]);
    number(&mut r.to, &v[1]);
    number(&mut r.step, &v[2]);
}

/// FS-1926: the word FreeSurfer leaves out after an option that takes nothing.
fn swallowed(p: &mut Process, word: &[u8], after: &[Vec<u8>]) -> usize {
    let Some(next) = after.first() else {
        return 0;
    };
    if p.mode().fix() && next.starts_with(b"-") {
        let what = format!("{} read, the word after {}", lossy(next), lossy(word));
        p.note(&FS_1926, what);
        return 0;
    }
    if next.starts_with(b"-") {
        let what = format!("{} left out, the word after {}", lossy(next), lossy(word));
        p.note(&FS_1926, what);
    }
    1
}

pub(crate) fn lossy(b: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(b)
}

/// The interpolation's name and number.
fn named(o: &mut Options, name: &[u8]) {
    o.interp_name = name.to_vec();
    o.interp = match name.get(..3).map(<[u8]>::to_ascii_lowercase).as_deref() {
        Some(b"nea") => NEAREST,
        Some(b"tri") => TRILINEAR,
        Some(b"sin") => SINC,
        Some(b"cub") => CUBIC,
        _ => -1,
    };
}

/// `--interp <method> [<width>]`: the width, shown and never used, is read after `sinc` only.
fn interpolation(
    p: &mut Process,
    o: &mut Options,
    word: &[u8],
    after: &[Vec<u8>],
) -> Result<usize, Stop> {
    let Some(method) = after.first() else {
        return Err(missing(p, word, 1));
    };
    named(o, method);
    let width = after.get(1).filter(|w| o.interp == SINC && !w.starts_with(b"--"));
    if let Some(w) = width {
        whole(&mut o.interp_width, w);
    }
    Ok(1 + usize::from(width.is_some()))
}

/// `--init-reg`: the registration, read at once, and the subject it names.
fn start(p: &mut Process, o: &mut Options, name: &[u8]) -> Result<(), Stop> {
    let mut read = RegisterRead::default();
    if p.read_register(name, &mut read)? != 0 {
        return Err(Stop::Exit(1));
    }
    o.subject = read.subject;
    o.start = Some(Start {
        matrix: read.matrix,
        intensity: read.intensity.unwrap_or(1.0),
    });
    Ok(())
}

/// `--cf`: the cost of contrasts from -30 to 29, written at once with the settings read so far; the program ends.
fn curve(p: &mut Process, o: &Options, name: &[u8]) -> Result<Stop, Stop> {
    let mut t = text();
    let d: Vec<f64> = (-30..30).map(f64::from).collect();
    for d in d.chunks(LANES) {
        let lanes = std::array::from_fn(|i| d.get(i).copied().unwrap_or(0.0));
        for (d, c) in d.iter().zip(o.penalty().costs(&lanes)) {
            t = t.numbers(b"%f ", &[*d]).numbers(b"%f\n", &[c]);
        }
    }
    create(p, name)?.write(&t.0);
    Ok(Stop::Exit(0))
}

/// A volume read at once. The reader speaks on standard error of a NIfTI file's geometry and of a file it cannot read.
fn volume(p: &mut Process, o: &mut Options, name: &[u8]) -> Result<Option<Mri>, Stop> {
    let read = p.mri_read_whole(name)?;
    let kind = name.to_ascii_lowercase();
    o.spoken |= read.is_none() || kind.windows(4).any(|w| w == b".nii" || w == b".img");
    Ok(read)
}

/// `--label`'s label, read at once.
fn label(p: &mut Process, spoken: bool, name: &[u8]) -> Result<Label, Stop> {
    let program = super::PROGRAM.as_bytes();
    // the C library's `perror`, when it is the first to write on standard error, leaves another `errno`, which the two messages
    // after it show
    let named = if name.windows(6).any(|w| w == b".label") {
        name.to_vec()
    } else {
        [name, b".label"].concat()
    };
    if !spoken && !file_exists(&named) && !file_exists(name) {
        p.put_err(b"No such file or directory\n");
        p.errno = INVALID;
        let t = [program, b": could not open label file ", &named].concat();
        p.error_printf(codes::NO_FILE, &t);
    } else if let Some(l) = p.label_read(None, name)? {
        return Ok(l);
    }
    p.error_exit(codes::NO_FILE, &[program, b": could not read label ", name].concat())?;
    Err(Stop::Exit(255))
}

/// The searches that are accepted and never made: their counts must be 1 at least.
fn unused(p: &mut Process, k: usize, v: &[Vec<u8>]) -> Result<(), Stop> {
    let mut r = Range::default();
    range(&mut r, v);
    let n = p.nint((r.to - r.from) / r.step) + 1;
    let mut text = format!("{} = {n}", UNUSED[k].1).into_bytes();
    text.extend_from_slice(b"  ");
    for (x, format) in [(r.from, &b"%f "[..]), (r.to, b"%f "), (r.step, b"%f\n")] {
        text.extend_from_slice(&sprintf_f64(format, x));
    }
    p.put_out(&text);
    if n < 1 {
        return Err(Stop::Exit(1));
    }
    Ok(())
}
