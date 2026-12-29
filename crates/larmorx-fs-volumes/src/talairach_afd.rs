// SPDX-License-Identifier: Apache-2.0
//! `talairach_afd` (`specs/freesurfer-classic-small.md` §1): whether a Talairach transform is an outlier of a training set
//! whose numbers stand in `$FREESURFER_HOME/fsafd` (read there, never shipped).

use std::f64::consts::PI;

use larmorx_core::defects::{FS_859, FS_1672, FS_1673, FS_1674, FS_1680};
use larmorx_core::math::{expf, expf_glibc};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::files::{file_exists, is_separator};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add32, div32, div64, mul32, mul64, narrow, sqrt32, widen};
use larmorx_fs_core::strings::file_name_only;
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};

use crate::ends::{CRASHED, crash};
use crate::input::contents;
use crate::text::doubles;
use crate::transform::{self, Kind, inverse};

const HELP: &[u8] = include_bytes!("talairach_afd.help.txt");
/// The numbers of a transform without its translation.
const N: usize = 9;
/// The room FreeSurfer has for a name.
const NAME: usize = 1000;

/// The command line's settings.
struct Options {
    subject: Vec<u8>,
    transform: Vec<u8>,
    folder: Vec<u8>,
    threshold: f32,
    listing: bool,
}

/// The training set.
struct Training {
    mean: Matrix,
    covariance: Matrix,
    probabilities: Vec<f32>,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, b"talairach_afd");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    let o = options(p, args)?;
    if o.subject.is_empty() && o.transform.is_empty() {
        p.put_out(b"ERROR: a subject name or .xfm filename must be provided!\n");
        return Err(help(p, 1));
    }
    let home = p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec);
    let mut own = None;
    if o.folder.is_empty() {
        for name in SET {
            let found = crate::of_freesurfer::file(p, &format!("fsafd/{name}"));
            own = own.or(found.map(|f| f[..f.len() - name.len() - 1].to_vec()));
        }
    }
    let folder = match (&o.folder[..], own) {
        ([], None) => {
            p.put_out(b"ERROR: FREESURFER_HOME not defined!\n");
            p.put_out(b"INFO: optionally use the -afd <afd directory> flag\n");
            return Ok(1);
        }
        ([], Some(own)) => own,
        (given, _) => given.to_vec(),
    };
    let name = if o.transform.is_empty() {
        [&o.subject[..], b"/mri/transforms/talairach.xfm"].concat()
    } else {
        o.transform.clone()
    };
    let set = training(p, &folder)?;
    let histogram = histogram(p, &set.probabilities)?;
    let t = coefficients(p, &name, !o.subject.is_empty())?;
    let likelihood = likelihood(p, &t, &set)?;
    let mut value = 0.0f32;
    let bin = p.histo_val_to_bin(&histogram, widen(likelihood));
    for b in 1..=bin {
        let both = add32(histogram.count(b), histogram.count(b - 1));
        value = add32(value, div32(both, 2.0));
    }
    let shown = if o.subject.is_empty() {
        o.transform.clone()
    } else {
        let end = o
            .subject
            .iter()
            .rposition(|&c| !is_separator(c))
            .map_or(0, |k| k + 1);
        file_name_only(&o.subject[..end])
    };
    let failed = value < o.threshold;
    let (head, sign, mut line) = if failed {
        (
            "***FAILED***",
            "<",
            b"ERROR: talairach_afd: Talairach Transform: ".to_vec(),
        )
    } else {
        ("OK", ">=", b"talairach_afd: Talairach Transform: ".to_vec())
    };
    line.extend_from_slice(&shown);
    let format = format!(" {head} (p=%.4f, pval=%.4f {sign} threshold=%.4f)\n");
    line.extend_from_slice(&doubles(
        &format,
        &[likelihood, value, o.threshold].map(widen),
    ));
    p.put_out(&line);
    if o.listing {
        listing(
            p,
            home.filter(|_| o.folder.is_empty()),
            &folder,
            &set,
            &t,
            likelihood,
        );
    }
    Ok(i32::from(failed))
}

fn help(p: &mut Process, status: i32) -> Stop {
    p.put_out(HELP);
    Stop::Exit(status)
}

/// The options, while words with a dash follow.
fn options(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        subject: Vec::new(),
        transform: Vec::new(),
        folder: Vec::new(),
        threshold: 0.01,
        listing: false,
    };
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let name = name.to_ascii_lowercase();
        let to = match &name[..] {
            b"-help" | b"-usage" => return Err(help(p, 1)),
            b"version" => {
                p.put_out(format!("{VERSION}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            b"subj" => &mut o.subject,
            b"xfm" => &mut o.transform,
            b"afd" => &mut o.folder,
            b"t" | b"threshold" => {
                let Some((value, after)) = rest.split_first() else {
                    return Err(crash(p, &FS_1673, &[b"ERROR: ", arg, b" needs a number"]));
                };
                (o.threshold, rest) = (narrow(atof(value)), after);
                continue;
            }
            _ => match name.first() {
                Some(b't' | b'?' | b'h' | b'u') => return Err(help(p, 0)),
                Some(b'v') => {
                    o.listing = true;
                    continue;
                }
                _ => {
                    p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                    return Err(Stop::Exit(1));
                }
            },
        };
        let Some((value, after)) = rest.split_first() else {
            return Err(help(p, 1));
        };
        to.clone_from(value);
        rest = after;
    }
    Ok(o)
}

/// FS-1674: a name that FreeSurfer has no room for.
fn long(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    if name.len() >= NAME {
        if p.mode().reproduce() {
            p.note(&FS_1674, "FreeSurfer's end (status 134)");
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Err(Stop::Exit(134));
        }
        p.note(&FS_1674, "the whole name used");
    }
    Ok(())
}

/// A training file's words without its headers, and the count its headers give (`nrows`'s line, or the first that
/// sorts after it).
fn words(
    p: &mut Process,
    folder: &[u8],
    file: &str,
    who: &str,
) -> Result<(Vec<Vec<u8>>, i32), Stop> {
    let name = [folder, b"/", file.as_bytes()].concat();
    long(p, &name)?;
    let Ok(text) = contents(&name) else {
        let what = format!("ERROR: talairach_afd::{who}(): could not open ");
        p.put_out(&[what.as_bytes(), &name, b"\n"].concat());
        return Err(Stop::Exit(1));
    };
    let (mut words, mut count) = (Vec::new(), None);
    for line in text.split(|&c| c == b'\n') {
        let mut rest = line;
        loop {
            let start = rest.iter().position(|c| !space(*c)).unwrap_or(rest.len());
            rest = &rest[start..];
            if rest.is_empty() {
                break;
            }
            let end = rest.iter().position(|c| space(*c)).unwrap_or(rest.len());
            let (word, after) = rest.split_at(end);
            if word == b"#" {
                if count.is_none() && after > &b" nrows"[..] {
                    count = Some(crate::script::words(after).get(1).map_or(0, |w| atoi(w)));
                }
                break;
            }
            words.push(word.to_vec());
            rest = after;
        }
    }
    Ok((words, count.unwrap_or_default()))
}

fn space(c: u8) -> bool {
    larmorx_core::cscan::is_c_space(c)
}

fn lacking(p: &mut Process, who: &str, what: &str) -> Stop {
    let line = format!("ERROR: talairach_afd::{who}(): {what} components could not be loaded\n");
    p.put_out(line.as_bytes());
    Stop::Exit(1)
}

/// The training set's files.
const SET: [&str; 3] = [
    "TalairachingMean.adf",
    "TalairachingCovariance.adf",
    "TalairachingProbas.adf",
];

/// The three of them.
fn training(p: &mut Process, folder: &[u8]) -> Result<Training, Stop> {
    let number = |w: &Vec<u8>| narrow(atof(w));
    let who = "ReadMeanVect";
    let (words_of_mean, _) = words(p, folder, SET[0], who)?;
    if words_of_mean.len() != N {
        return Err(lacking(p, who, "9"));
    }
    let who = "ReadCovMAt";
    let (rows, _) = words(p, folder, SET[1], who)?;
    more(p, rows.len() > N * N, 139, who, "9x9")?;
    if rows.len() != N * N {
        return Err(lacking(p, who, "9x9"));
    }
    let who = "LoadProbas";
    let (probabilities, count) = words(p, folder, SET[2], who)?;
    let wanted = usize::try_from(count).unwrap_or_default();
    more(
        p,
        probabilities.len() > room(wanted),
        134,
        who,
        &count.to_string(),
    )?;
    if probabilities.len() != wanted || wanted == 0 && count != 0 {
        return Err(lacking(p, who, &count.to_string()));
    }
    let mut mean = Matrix::zeros(1, N as i32, MATRIX_REAL);
    let mut covariance = Matrix::zeros(N as i32, N as i32, MATRIX_REAL);
    for (c, w) in (1..).zip(&words_of_mean) {
        mean.set(1, c, number(w));
    }
    for (r, row) in (1..).zip(rows.as_chunks::<N>().0) {
        for (c, w) in (1..).zip(row) {
            covariance.set(r, c, number(w));
        }
    }
    Ok(Training {
        mean,
        covariance,
        probabilities: probabilities.iter().map(number).collect(),
    })
}

/// How many numbers fit where FreeSurfer has room for `n`: the C library gives memory by 16 bytes, 24 at least.
fn room(n: usize) -> usize {
    ((8 * n + 8).div_ceil(16) * 16 - 8).max(24) / 8
}

/// FS-1680: more numbers than a table has room for.
fn more(p: &mut Process, is: bool, status: i32, who: &str, what: &str) -> Result<(), Stop> {
    if !is {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1680, format!("FreeSurfer's end (status {status})"));
        return Err(Stop::Exit(status));
    }
    p.note(&FS_1680, "an error");
    Err(lacking(p, who, what))
}

/// The probabilities' shares in 21 bins between 0 and 1.
fn histogram(
    p: &mut Process,
    values: &[f32],
) -> Result<larmorx_fs_core::maths::histo::Histogram, Stop> {
    let mut h = p.histo_bins(21, 0.0, 1.0)?;
    let wide: Vec<f64> = values.iter().map(|&v| widen(v)).collect();
    p.histo_count(&mut h, &wide);
    for b in 0..h.nbins {
        h.set_count(b, div32(h.count(b), values.len() as f32));
    }
    Ok(h)
}

/// The transform's nine numbers.
fn coefficients(p: &mut Process, name: &[u8], of_subject: bool) -> Result<Matrix, Stop> {
    long(p, name)?;
    let mut lta = transform::read(p, name, Kind::Named, true)?;
    let mut name = name.to_vec();
    let refuse = |p: &mut Process, what: &str, name: &[u8]| {
        let head = format!("ERROR: talairach_afd::Load_xfm(): could not {what} ");
        p.put_out(&[head.as_bytes(), name, b"\n"].concat());
        Stop::Exit(1)
    };
    // (the file is looked for after it was read)
    if !file_exists(&name) {
        let Some(folder) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
            let stop = refuse(p, "open", &name);
            if of_subject {
                p.put_out(b"SUBJECTS_DIR is not defined!\n");
            }
            return Err(stop);
        };
        let there = [&folder[..], b"/", &name].concat();
        if !file_exists(&there) {
            return Err(refuse(p, "open", &name));
        }
        name = there;
        if lta.is_none() && p.mode().fix() {
            p.note(&FS_1672, "the file under SUBJECTS_DIR read");
            lta = transform::read(p, &name, Kind::Named, true)?;
        } else if lta.is_none() {
            p.note(&FS_1672, "the file under SUBJECTS_DIR is not read");
        }
    }
    let Some(lta) = lta else {
        return Err(refuse(p, "parse", &name));
    };
    let Some(m) = lta.xforms.into_iter().next().and_then(|t| t.m_l) else {
        if p.mode().reproduce() {
            p.note(&FS_859, "FreeSurfer's crash (status 139)");
            return Err(CRASHED);
        }
        p.note(&FS_859, "an error");
        return Err(refuse(p, "parse", &name));
    };
    let mut t = Matrix::zeros(1, N as i32, MATRIX_REAL);
    for c in 0..N as i32 {
        t.set(1, c + 1, m.at(c / 3 + 1, c % 3 + 1));
    }
    Ok(t)
}

fn product(p: &mut Process, a: Option<&Matrix>, b: Option<&Matrix>) -> Result<Matrix, Stop> {
    match p.matrix_multiply(a, b, None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(codes::BAD_PARM & 255)),
    }
}

/// The transform's likelihood in the training set's distribution.
fn likelihood(p: &mut Process, t: &Matrix, set: &Training) -> Result<f32, Stop> {
    let mut row = Matrix::zeros(1, N as i32, MATRIX_REAL);
    let mut column = Matrix::zeros(N as i32, 1, MATRIX_REAL);
    for c in 1..=N as i32 {
        let d = larmorx_fs_core::sse::sub32(t.at(1, c), set.mean.at(1, c));
        row.set(1, c, d);
        column.set(c, 1, d);
    }
    let determinant = p.matrix_determinant(&set.covariance);
    let inverted = inverse(p, Some(&set.covariance))?;
    let right = product(p, inverted.as_ref(), Some(&column))?;
    let d = product(p, Some(&row), Some(&right))?.at(1, 1);
    let half = mul32(d, -0.5);
    let e = if p.mode().reproduce() {
        expf_glibc(half)
    } else {
        expf(half)
    };
    let constant = 1.0 / (2.0 * PI).powi(4) / (2.0 * PI).sqrt();
    let scale = div64(constant, widen(sqrt32(determinant)));
    Ok(narrow(mul64(scale, widen(e))))
}

/// `-V`: what the answer was made from.
fn listing(
    p: &mut Process,
    home: Option<Vec<u8>>,
    folder: &[u8],
    set: &Training,
    t: &Matrix,
    likelihood: f32,
) {
    let numbers = |m: &Matrix, r: i32| -> Vec<u8> {
        let one = |c| {
            let v = widen(m.at(r, c));
            doubles(if v >= 0.0 { " %.4f  " } else { "%.4f  " }, &[v])
        };
        (1..=N as i32).flat_map(one).collect()
    };
    let mut out = Vec::new();
    if let Some(home) = home {
        out.extend([b"\nFREESURFER_HOME = ", &home[..], b"\n"].concat());
    }
    out.extend([b"\nfsafdDir = ", folder, b"\n\nmu:\n"].concat());
    out.extend(numbers(&set.mean, 1));
    out.extend_from_slice(b"\n\nsigma:\n");
    for r in 1..=N as i32 {
        out.extend(numbers(&set.covariance, r));
        out.push(b'\n');
    }
    out.extend_from_slice(b"\nxfm:\n");
    out.extend(numbers(t, 1));
    out.extend(doubles("\n\nproba = %.4f\n\n", &[widen(likelihood)]));
    p.put_out(&out);
}
