// SPDX-License-Identifier: Apache-2.0
//! `mri_concat`'s command line (`specs/mri_concat.md` §1, §2).

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1194, FS_1195, FS_1196, FS_1197, FS_1198, FS_1247};
use larmorx_fs_core::clib::is_c_space;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::messages::exit_status;
use larmorx_fs_core::mri::ctab::ColorTable;
use larmorx_fs_core::strings::c_str;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::frames::Pair;
use super::{ABORTED, CRASHED, HELP, USAGE};
use crate::input::{Reader, contents};

/// FreeSurfer's room for inputs, and for a name.
const INPUTS: usize = 400_000;
const NAME: usize = 2_000;

/// What the sign of an input's values becomes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signs {
    pub absolute: bool,
    pub positive: bool,
    pub negative: bool,
}

#[derive(Default)]
pub struct Options {
    pub debug: bool,
    pub no_check: bool,
    pub inputs: Vec<Vec<u8>>,
    pub output: Option<Vec<u8>>,
    pub keep_type: bool,
    pub frame: Option<i32>,
    pub signs: Signs,
    /// One weight a frame.
    pub weights: Option<Matrix>,
    pub matrix: Option<Matrix>,
    pub groups: i32,
    pub asl: bool,
    pub combine: bool,
    pub prune: bool,
    pub by_mean: bool,
    pub by_first: bool,
    pub paired_mean: bool,
    pub paired_sum: bool,
    pub paired: bool,
    pub paired_norm: bool,
    pub paired_norm1: bool,
    pub paired_norm2: bool,
    pub mean: bool,
    pub median: bool,
    pub mean2: bool,
    pub sum: bool,
    pub series: bool,
    pub std: bool,
    pub var: bool,
    pub max: bool,
    pub max_index: bool,
    pub max_index_prune: bool,
    pub max_index_add: Option<i32>,
    pub bonferroni: bool,
    pub conjunction: bool,
    pub min: bool,
    pub sort: bool,
    pub vote: bool,
    pub vote_without_0: bool,
    pub first_non_zero: bool,
    pub cumulate: bool,
    pub correlation: bool,
    pub components: bool,
    pub components_mask: Option<Vec<u8>>,
    pub rms: bool,
    /// `--tar1`: the degrees of freedom taken off.
    pub autocorrelation: Option<i32>,
    pub repeat: i32,
    pub multiply: Option<f64>,
    pub add: Option<f64>,
    pub mask: Option<Vec<u8>>,
    pub colours: Option<ColorTable>,
    pub usage: Option<Vec<u8>>,
    /// The end that waits for the last option: a list's name past FreeSurfer's room (FS-1197).
    smashed: bool,
}

/// The options that take values, and how many. Those of the first list are read in any case.
const ANY_CASE: &[&[u8]] = &[b"--max-index-add", b"--ctab", b"--tar1", b"--f"];
const VALUES: &[(&[u8], usize)] = &[
    (b"--i", 1),
    (b"--o", 1),
    (b"--mtx", 1),
    (b"--w", 1),
    (b"--wn", 1),
    (b"--gmean", 1),
    (b"--in-frame", 1),
    (b"--rep", 1),
    (b"--rusage", 1),
    (b"--mask", 1),
    (b"--mul", 1),
    (b"--div", 1),
    (b"--add", 1),
    (b"--zconcat", 4),
    (b"--pca-mask", 1),
    (b"--max-index-add", 1),
    (b"--ctab", 1),
    (b"--tar1", 1),
    (b"--f", 1),
];

/// The options, or the end of the program that one of them is.
pub fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((option, after)) = rest.split_first() {
        if o.debug {
            let head = format!("{} ", rest.len());
            p.put_out(&[head.as_bytes(), option, b"\n"].concat());
        }
        let lower = option.to_ascii_lowercase();
        let known = VALUES
            .iter()
            .find(|v| v.0 == &option[..] || v.0 == &lower[..] && ANY_CASE.contains(&&lower[..]));
        let count = known.map_or(0, |v| v.1);
        if after.len() < count {
            return Err(p.cmd_arg_n_err(option, count as i32));
        }
        let (values, left) = after.split_at(count);
        rest = left;
        match known {
            Some((name, _)) => with_value(p, &mut o, name, values)?,
            None if switch(p, &mut o, &lower)? => {}
            None => o.inputs.push(option.clone()),
        }
        if o.inputs.len() > INPUTS {
            p.put_out(format!("ERROR: ninputs > {INPUTS}\n").as_bytes());
            return Err(Stop::Exit(1));
        }
    }
    if o.smashed {
        p.put_err(b"*** stack smashing detected ***: terminated\n");
        return Err(ABORTED);
    }
    Ok(o)
}

/// An option without a value: whether it is one.
fn switch(p: &mut Process, o: &mut Options, name: &[u8]) -> Result<bool, Stop> {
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
        b"--check" => o.no_check = false,
        b"--no-check" => o.no_check = true,
        // (an environment variable that nothing reads)
        b"--chunk" | b"--no-chunk" => {}
        b"--keep-datatype" => o.keep_type = true,
        b"--abs" => o.signs.absolute = true,
        b"--pos" => o.signs.positive = true,
        b"--neg" => o.signs.negative = true,
        b"--asl" => o.asl = true,
        b"--combine" => o.combine = true,
        b"--prune" => o.prune = true,
        b"--no-prune" => o.prune = false,
        b"--norm-mean" => o.by_mean = true,
        b"--norm1" => o.by_first = true,
        b"--paired-avg" => o.paired_mean = true,
        b"--paired-sum" => o.paired_sum = true,
        b"--paired-diff" => o.paired = true,
        b"--paired-diff-norm" => (o.paired, o.paired_norm) = (true, true),
        b"--paired-diff-norm1" => (o.paired, o.paired_norm1) = (true, true),
        b"--paired-diff-norm2" => (o.paired, o.paired_norm2) = (true, true),
        b"--mean" => o.mean = true,
        b"--median" => o.median = true,
        b"--mean-div-n" | b"--mean2" => o.mean2 = true,
        b"--sum" => o.sum = true,
        b"--fnorm" => o.series = true,
        b"--std" => o.std = true,
        b"--var" => o.var = true,
        b"--max" => o.max = true,
        b"--max-index" => o.max_index = true,
        b"--max-index-prune" => (o.max_index, o.max_index_prune) = (true, true),
        b"--max-bonfcor" => (o.max, o.bonferroni) = (true, true),
        b"--conjunct" => o.conjunction = true,
        b"--min" => o.min = true,
        b"--sort" => o.sort = true,
        b"--vote" => o.vote = true,
        b"--vote-ex0" => (o.vote, o.vote_without_0) = (true, true),
        b"--first-non-zero" => o.first_non_zero = true,
        b"--cumsum" => o.cumulate = true,
        b"--scm" => o.correlation = true,
        b"--pca" => o.components = true,
        b"--rms" => o.rms = true,
        _ => return Ok(false),
    }
    Ok(true)
}

fn with_value(
    p: &mut Process,
    o: &mut Options,
    name: &[u8],
    values: &[Vec<u8>],
) -> Result<(), Stop> {
    let value = &values[0];
    let number = |p: &mut Process, more: &[u8], head: &str, tail: &str| -> Result<f64, Stop> {
        let starts = value.first();
        if !starts.is_some_and(|c| c.is_ascii_digit() || more.contains(c)) {
            p.put_out(format!("ERROR: value passed to the {head} must be a number\n").as_bytes());
            p.put_out(format!("       If you want to {tail}\n").as_bytes());
            return Err(Stop::Exit(1));
        }
        Ok(sscanf_f64(value).unwrap_or(0.0))
    };
    match name {
        b"--i" => o.inputs.push(value.clone()),
        b"--f" => list(p, o, value)?,
        b"--o" => o.output = Some(value.clone()),
        b"--mtx" => o.matrix = Some(matrix(p, value)?),
        b"--w" => o.weights = Some(matrix(p, value)?),
        b"--wn" => {
            let mut weights = matrix(p, value)?;
            p.put_out(b"Normalizing frame weights to sum to 1\n");
            normalize(&mut weights);
            o.weights = Some(weights);
        }
        b"--gmean" => o.groups = sscanf_i32(value).unwrap_or(o.groups),
        b"--in-frame" => o.frame = sscanf_i32(value).or(o.frame),
        b"--rep" => o.repeat = sscanf_i32(value).unwrap_or(o.repeat),
        b"--rusage" => o.usage = Some(value.clone()),
        b"--mask" => o.mask = Some(value.clone()),
        b"--pca-mask" => o.components_mask = Some(value.clone()),
        b"--mul" | b"--div" => {
            let v = number(
                p,
                b"-+.",
                "--mul or or --div option",
                "multiply two images, use fscalc",
            )?;
            let v = sscanf_f64(value).map_or(o.multiply.unwrap_or(0.0), |_| v);
            o.multiply = Some(if name == b"--mul" { v } else { 1.0 / v });
        }
        b"--add" => {
            number(
                p,
                b"-+",
                "--add flag",
                "add two images, use --sum or fscalc",
            )?;
            o.add = Some(sscanf_f64(value).unwrap_or(o.add.unwrap_or(0.0)));
        }
        b"--max-index-add" => {
            let tail = "add two images, use --sum or fscalc";
            number(p, b"-+", "--max-index-add flag", tail)?;
            o.max_index_add = sscanf_i32(value).or(o.max_index_add).or(Some(0));
        }
        b"--tar1" => o.autocorrelation = sscanf_i32(value).or(o.autocorrelation).or(Some(1)),
        b"--ctab" => o.colours = Some(p.ctab_read_ascii(value).ok_or(Stop::Exit(1))?),
        _ => return Err(slabs(p, values)),
    }
    Ok(())
}

/// A text matrix, read at once.
fn matrix(p: &mut Process, name: &[u8]) -> Result<Matrix, Stop> {
    if let Some(m) = p.matrix_read_txt(name)? {
        return Ok(m);
    }
    p.put_out(&[b"ERROR: reading ", name, b"\n"].concat());
    Err(Stop::Exit(1))
}

/// `--wn`: each weight over their sum.
fn normalize(weights: &mut Matrix) {
    use larmorx_fs_core::sse::{add64, div64, narrow, widen};
    let sum = (1..=weights.rows).fold(0.0, |s, r| add64(s, widen(weights.at(r, 1))));
    for r in 1..=weights.rows {
        let v = narrow(div64(widen(weights.at(r, 1)), sum));
        weights.set(r, 1, v);
    }
}

/// §2: the inputs that a file lists.
fn list(p: &mut Process, o: &mut Options, argument: &[u8]) -> Result<(), Stop> {
    let argument = c_str(argument);
    let mut words = argument.split(|&c| is_c_space(c)).filter(|w| !w.is_empty());
    let reproduce = p.mode().reproduce();
    let mut name = argument.to_vec();
    match words.next() {
        None => p.note(&FS_1196, "an empty name, in both modes"),
        Some(first) if first != argument => {
            let theirs = "the name's first word";
            p.note(&FS_1195, if reproduce { theirs } else { "the whole name" });
            if reproduce {
                name = first.to_vec();
            }
        }
        Some(_) => {}
    }
    if words_empty(argument) {
        name.clear();
    }
    let text = match contents(&name) {
        Ok(text) => text,
        Err(errno) => {
            p.errno = errno;
            p.put_out(&[b"ERROR: opening ", &name[..], b"\n"].concat());
            return Err(Stop::Exit(1));
        }
    };
    if name.len() >= NAME + 9 {
        p.note(
            &FS_1197,
            if reproduce {
                "FreeSurfer's abort"
            } else {
                "the whole name"
            },
        );
        o.smashed |= reproduce;
    }
    let words = text.split(|&c| is_c_space(c)).filter(|w| !w.is_empty());
    let words: Vec<&[u8]> = words.map(c_str).collect();
    if o.inputs.len() + words.len() > INPUTS {
        p.note(
            &FS_1198,
            if reproduce {
                "FreeSurfer's crash"
            } else {
                "an error"
            },
        );
        if reproduce {
            return Err(CRASHED);
        }
        p.put_out(format!("ERROR: ninputs > {INPUTS}\n").as_bytes());
        return Err(Stop::Exit(1));
    }
    let long = words.iter().any(|w| w.len() >= NAME);
    if long {
        let theirs = "a long name runs on into the next";
        p.note(
            &FS_1194,
            if reproduce {
                theirs
            } else {
                "each word an input"
            },
        );
    }
    if !(long && reproduce) {
        o.inputs.extend(words.into_iter().map(<[u8]>::to_vec));
        return Ok(());
    }
    // the words in slots of 2,000 bytes, each from its slot on to the first byte 0
    let mut slots =
        vec![0u8; NAME * words.len() + words.iter().map(|w| w.len()).max().unwrap_or(0) + 1];
    for (k, w) in words.iter().enumerate() {
        let to = &mut slots[k * NAME..][..w.len() + 1];
        to[..w.len()].copy_from_slice(w);
        to[w.len()] = 0;
    }
    o.inputs
        .extend((0..words.len()).map(|k| c_str(&slots[k * NAME..]).to_vec()));
    Ok(())
}

fn words_empty(argument: &[u8]) -> bool {
    argument.iter().all(|&c| is_c_space(c))
}

/// §5: `--zconcat`, a program of its own.
fn slabs(p: &mut Process, values: &[Vec<u8>]) -> Stop {
    let [bottom, top, skip, out] = values else {
        return Stop::Exit(255);
    };
    let run = |p: &mut Process| -> Result<i32, Stop> {
        let mut reader = Reader::default();
        let mut bottom = reader.read_named(p, bottom)?.ok_or(Stop::Exit(1))?;
        let mut top = reader.read_named(p, top)?.ok_or(Stop::Exit(1))?;
        let skip = match sscanf_i32(skip) {
            Some(n) => n,
            None => {
                let reproduce = p.mode().reproduce();
                p.note(
                    &FS_1247,
                    if reproduce {
                        "no slice skipped"
                    } else {
                        "an error"
                    },
                );
                if !reproduce {
                    let text = [
                        b"ERROR: --zconcat: nskip ",
                        &skip[..],
                        b" is not a number\n",
                    ];
                    p.put_out(&text.concat());
                    return Ok(1);
                }
                0
            }
        };
        match p.mri_zconcat(&mut bottom, &mut top, skip, Dst::New)? {
            VolOut::New(mut m) => Ok(exit_status(p.mri_write(&mut m, out, -1)?)),
            _ => Ok(1),
        }
    };
    run(p).map_or_else(|stop| stop, Stop::Exit)
}

/// §1.3: what is wrong with the options.
pub fn check(o: &Options) -> Option<&'static str> {
    let signs = [o.signs.absolute, o.signs.positive, o.signs.negative];
    let wrong = [
        (o.inputs.is_empty(), "no inputs specified"),
        (o.output.is_none(), "no output specified"),
        (
            o.paired && o.paired_mean,
            "cannot specify both --paried-diff-xxx and --paried-avg ",
        ),
        (
            o.paired_norm1 && o.paired_norm2,
            "cannot specify both --paried-diff-norm1 and --paried-diff-norm2 ",
        ),
        (
            o.paired_norm && o.paired_norm1,
            "cannot specify both --paried-diff-norm and --paried-diff-norm1 ",
        ),
        (
            o.paired_norm && o.paired_norm2,
            "cannot specify both --paried-diff-norm and --paried-diff-norm2 ",
        ),
        (o.mean && o.std, "cannot --mean and --std"),
        (o.std && o.var, "cannot compute std and var, you bonehead."),
        (
            signs.iter().filter(|&&on| on).count() > 1,
            "do not use more than one of --abs, --pos, --neg",
        ),
    ];
    wrong.into_iter().find(|w| w.0).map(|w| w.1)
}

impl Options {
    /// What is made of each pair of frames; none without a `--paired-*`.
    pub fn pair(&self) -> Option<Pair> {
        let all = [
            (self.paired_norm2, Pair::BySecond),
            (self.paired_norm1, Pair::ByFirst),
            (self.paired_norm, Pair::ByMean),
            (self.paired, Pair::Difference),
            (self.paired_sum, Pair::Sum),
            (self.paired_mean, Pair::Mean),
        ];
        all.into_iter().find(|p| p.0).map(|p| p.1)
    }
}
