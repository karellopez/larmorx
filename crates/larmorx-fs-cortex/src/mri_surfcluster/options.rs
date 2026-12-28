// SPDX-License-Identifier: Apache-2.0
//! `mri_surfcluster`'s command line (spec §1): the options, what they do at once, the checks after them, the settings it tells.

use larmorx_core::cscan::{sscanf_f32, sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_2384, FS_2385, FS_2390, FS_2393};
use larmorx_core::math::Libm;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::format::type_to_string;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::temp::directory_is_writable;
use larmorx_fs_core::{Process, Stop};

use super::simulations::{self, Simulations};
use crate::files;
use crate::speech::{fail, number, refuse, say, told};

const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");
const VERSION: &[u8] = b"8.2.0\n";

/// A name, or none given.
pub(super) type Name = Option<Vec<u8>>;

/// The averages' subject that FreeSurfer advises against.
const AVERAGE: &[u8] = b"average7";

/// A probability of a half, as -log10: below it a random field's formula has no meaning.
const HALF: f64 = std::f64::consts::LOG10_2;

pub(super) struct Options {
    /// The command line, without the options that ask for the version.
    pub said: Vec<u8>,
    pub values: Name,
    pub format: Name,
    pub subject: Name,
    pub hemisphere: Name,
    pub surface: Vec<u8>,
    pub surface_file: Name,
    pub frame: i32,
    pub least: Option<f64>,
    pub most: f64,
    pub sign: i32,
    pub adjust: bool,
    pub fdr: f64,
    pub smallest: f32,
    pub at_most: i32,
    pub label: Name,
    pub cortex: bool,
    pub mask: Name,
    pub inverse: bool,
    pub mask_threshold: f64,
    pub mask_sign: i32,
    pub simulated: Option<Simulations>,
    pub simulated_out: Name,
    pub distribution: Name,
    pub distribution_only: bool,
    pub fwhm: f64,
    pub smoothness: Option<Vec<f32>>,
    pub bonferroni: i32,
    pub most_chance: Option<f64>,
    pub table: Name,
    pub points: Name,
    pub largest_area: Name,
    pub first_chance: Name,
    pub out: Name,
    pub out_format: Name,
    pub numbers: Name,
    pub numbers_format: Name,
    pub significance: Name,
    pub vertex_significance: Name,
    pub vertex_most: Name,
    pub labels: Name,
    pub annotation_out: Name,
    pub annotation: Name,
    pub centroid: bool,
    pub as_chance: bool,
    pub chance_times: i32,
    pub transform: Vec<u8>,
    pub corrected: bool,
    pub halves: bool,
    pub nth: i32,
    pub made: Name,
    pub debug: bool,
    average: bool,
}

impl Options {
    fn new() -> Options {
        Options {
            said: Vec::new(),
            values: None,
            format: None,
            subject: None,
            hemisphere: None,
            surface: b"white".to_vec(),
            surface_file: None,
            frame: 0,
            least: None,
            most: -1.0,
            sign: 0,
            adjust: true,
            fdr: -1.0,
            smallest: 0.0,
            at_most: -1,
            label: None,
            cortex: false,
            mask: None,
            inverse: false,
            mask_threshold: 0.5,
            mask_sign: 0,
            simulated: None,
            simulated_out: None,
            distribution: None,
            distribution_only: false,
            fwhm: -1.0,
            smoothness: None,
            bonferroni: 0,
            most_chance: None,
            table: None,
            points: None,
            largest_area: None,
            first_chance: None,
            out: None,
            out_format: None,
            numbers: None,
            numbers_format: None,
            significance: None,
            vertex_significance: None,
            vertex_most: None,
            labels: None,
            annotation_out: None,
            annotation: None,
            centroid: false,
            as_chance: false,
            chance_times: 0,
            transform: b"talairach.xfm".to_vec(),
            corrected: true,
            halves: false,
            nth: -1,
            made: None,
            debug: false,
            average: false,
        }
    }

    /// Whether a file's format says that it is a `.w` file.
    pub fn paint(format: &Name) -> bool {
        matches!(format.as_deref(), Some(b"paint" | b"w"))
    }

    /// `<SUBJECTS_DIR>/<subject>/<folder>/<hemisphere>.<name>`.
    pub fn file(&self, p: &Process, folder: &str, name: &[u8]) -> Vec<u8> {
        let none = || b"(null)".to_vec();
        let subjects = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)");
        let subject = self.subject.clone().unwrap_or_else(none);
        let side = self.hemisphere.clone().unwrap_or_else(none);
        let folder = format!("/{folder}/");
        [
            subjects,
            b"/",
            &subject,
            folder.as_bytes(),
            &side,
            b".",
            name,
        ]
        .concat()
    }
}

/// The options that count in any case, and how many values they need.
const ANY_CASE: &[(&[u8], usize)] = &[
    (b"--help", 0),
    (b"--version", 0),
    (b"--debug", 0),
    (b"--diag", 1),
    (b"--no-adjust", 0),
    (b"--fixmni", 0),
    (b"--nofixmni", 0),
    (b"--no-fixmni", 0),
    (b"--clabelinv", 0),
    (b"--mask-inv", 0),
    (b"--bonferroni", 1),
    (b"--bonferroni-max", 1),
];

const AS_WRITTEN: &[(&[u8], usize)] = &[
    (b"--in", 1),
    (b"--src", 1),
    (b"--subject", 1),
    (b"--srcsubj", 1),
    (b"--hemi", 1),
    (b"--surf", 1),
    (b"--srcsurf", 1),
    (b"--surfpath", 1),
    (b"--really-use-average7", 0),
    (b"--frame", 1),
    (b"--srcframe", 1),
    (b"--thmin", 1),
    (b"--thmax", 1),
    (b"--sign", 1),
    (b"--thsign", 1),
    (b"--fdr", 1),
    (b"--fdr-log10", 1),
    (b"--minarea", 1),
    (b"--nclusters-max", 1),
    (b"--clabel", 1),
    (b"--cortex", 0),
    (b"--mask", 1),
    (b"--mask-thresh", 1),
    (b"--mask-sign", 1),
    (b"--csd", 1),
    (b"--csd-out", 1),
    (b"--csdpdf", 1),
    (b"--csdpdf-only", 0),
    (b"--fwhm", 1),
    (b"--fwhmdat", 1),
    (b"--fwhm-map", 1),
    (b"--cwpvalthresh", 1),
    (b"--sum", 1),
    (b"--pointset", 1),
    (b"--maxareafile", 1),
    (b"--maxcwpval", 1),
    (b"--o", 1),
    (b"--ocn", 1),
    (b"--cwsig", 1),
    (b"--ocp", 1),
    (b"--vwsig", 1),
    (b"--vwsigmax", 1),
    (b"--olab", 1),
    (b"--oannot", 1),
    (b"--annot", 1),
    (b"--centroid", 0),
    (b"--sig2p-max", 0),
    (b"--xfm", 1),
    (b"--use-avg-vertex-area", 0),
    (b"--no-use-avg-vertex-area", 0),
    (b"--no-fix-vertex-area", 0),
    (b"--sd", 1),
    (b"--subjectsdir", 1),
    (b"--nth", 1),
    (b"--synth", 1),
];

/// Those after whose file a format may stand.
const WITH_FORMAT: &[&[u8]] = &[b"--in", b"--src", b"--o", b"--ocn", b"--cwsig", b"--ocp"];

/// The command line's options, or the end of the program.
pub(super) fn parse(p: &mut Process, argv: &[Vec<u8>]) -> Result<Options, Stop> {
    let (versions, words) = p.handle_version_option(argv, super::PROGRAM.as_bytes());
    let said = words.join(&b' ');
    let words = words.get(1..).unwrap_or_default().to_vec();
    if versions > 0 && words.is_empty() {
        return Err(Stop::Exit(0));
    }
    if words.is_empty() {
        usage(p);
        return Err(Stop::Exit(1));
    }
    let mut o = Options::new();
    o.said = said;
    let mut rest = &words[..];
    while let Some((word, after)) = rest.split_first() {
        if o.debug {
            say(p, &[rest.len().to_string().as_bytes(), b" ", word]);
        }
        let taken = option(p, &mut o, word, after)?;
        rest = &after[taken..];
    }
    Ok(o)
}

fn usage(p: &mut Process) {
    let name = p.progname.clone();
    p.put_out(&[b"USAGE: ", &name[..], b" \n", USAGE].concat());
}

fn unknown(p: &mut Process, word: &[u8]) -> Stop {
    p.put_err(&[b"ERROR: Option ", word, b" unknown\n"].concat());
    if word.len() > 1 && word[0] == b'-' && word[1] != b'-' {
        p.put_err(&[b"       Did you really mean -", word, b" ?\n"].concat());
    }
    Stop::Exit(255)
}

fn whole(to: &mut i32, word: &[u8]) {
    if let Some(v) = sscanf_i32(word) {
        *to = v;
    }
}

fn real(to: &mut f64, word: &[u8]) {
    if let Some(v) = sscanf_f64(word) {
        *to = v;
    }
}

/// `abs`, `pos`, `neg`: 0, 1, -1.
fn sign(p: &mut Process, what: &str, word: &[u8]) -> Result<i32, Stop> {
    match word {
        b"abs" => Ok(0),
        b"pos" => Ok(1),
        b"neg" => Ok(-1),
        _ => {
            let text = format!("ERROR: {what} = ");
            let end = b", must be abs, pos, or neg";
            Err(refuse(p, &[text.as_bytes(), word, end]))
        }
    }
}

/// A threshold: one below 0 is refused.
fn threshold(p: &mut Process, before: f64, name: &str, word: &[u8]) -> Result<f64, Stop> {
    let mut v = before;
    real(&mut v, word);
    if v < 0.0 {
        let what = if name == "maskthresh" {
            "masksign"
        } else {
            "sign"
        };
        let end = format!(", must be >= 0\n       use {what} to set sign");
        let text = format!("ERROR: {name} = ");
        return Err(refuse(p, &[text.as_bytes(), &number(v), end.as_bytes()]));
    }
    Ok(v)
}

/// One option: how many of the words after it it takes.
fn option(p: &mut Process, o: &mut Options, word: &[u8], after: &[Vec<u8>]) -> Result<usize, Stop> {
    let lower = word.to_ascii_lowercase();
    let known =
        |list: &[(&'static [u8], usize)], w: &[u8]| list.iter().copied().find(|(n, _)| *n == w);
    let Some((name, mut takes)) = known(ANY_CASE, &lower).or_else(|| known(AS_WRITTEN, word))
    else {
        return Err(unknown(p, word));
    };
    if after.len() < takes {
        p.put_err(&[b"ERROR: ", word, b" flag needs 1 argument\n"].concat());
        return Err(Stop::Exit(255));
    }
    let v: &[u8] = after.first().map_or(b"", |v| v);
    let first = || Some(v.to_vec());
    let mut format = None;
    if WITH_FORMAT.contains(&name)
        && let Some(f) = after.get(1).filter(|f| !f.starts_with(b"--"))
    {
        format = Some(f.clone());
        takes += 1;
    }
    match name {
        b"--help" => {
            usage(p);
            p.put_out(HELP);
            return Err(Stop::Exit(1));
        }
        b"--version" => {
            p.put_out(VERSION);
            return Err(Stop::Exit(1));
        }
        b"--debug" => o.debug = true,
        b"--diag" => p.gdiag_no = sscanf_i32(v).unwrap_or(p.gdiag_no),
        b"--in" | b"--src" => (o.values, o.format) = (first(), format),
        b"--subject" | b"--srcsubj" => {
            if v == AVERAGE && !o.average {
                p.put_out(
                    b"\nERROR: you have selected subject average7. It is recommended that\n\
                      you use the fsaverage subject in $FREESURFER_HOME/subjects.\n\
                      If you really want to use average7, re-run this program with\n\
                      --really-use-average7 as the first argument.\n\n",
                );
                return Err(Stop::Exit(1));
            }
            if v == AVERAGE {
                p.put_out(
                    b"\nINFO: you have selected subject average7 (and REALLY want to use it)\n\
                      instead of fsaverage. So I'm going to turn off fixing of vertex area\n\
                      to maintain compatibility with the pre-stable3 release.\n\n",
                );
                o.halves = true;
            }
            o.subject = first();
        }
        b"--really-use-average7" => o.average = true,
        b"--hemi" => {
            if !matches!(v, b"lh" | b"rh") {
                return Err(refuse(p, &[b"ERROR: hemi = ", v, b", must be lh or rh"]));
            }
            o.hemisphere = first();
        }
        b"--surf" | b"--srcsurf" => o.surface = v.to_vec(),
        b"--surfpath" => o.surface_file = first(),
        b"--frame" | b"--srcframe" => whole(&mut o.frame, v),
        b"--thmin" => o.least = Some(threshold(p, o.least.unwrap_or(-1.0), "thmin", v)?),
        b"--thmax" => o.most = threshold(p, o.most, "thmax", v)?,
        b"--sign" | b"--thsign" => o.sign = sign(p, "thsign", v)?,
        b"--no-adjust" => o.adjust = false,
        b"--fdr" => real(&mut o.fdr, v),
        b"--fdr-log10" => {
            let mut x = o.fdr;
            real(&mut x, v);
            o.fdr = Libm::quiet(p.mode()).pow(10.0, -x);
        }
        b"--minarea" => o.smallest = sscanf_f32(v).unwrap_or(o.smallest),
        b"--nclusters-max" => whole(&mut o.at_most, v),
        b"--clabel" => o.label = first(),
        b"--cortex" => o.cortex = true,
        b"--mask" => o.mask = first(),
        b"--clabelinv" | b"--mask-inv" => o.inverse = true,
        b"--mask-thresh" => o.mask_threshold = threshold(p, o.mask_threshold, "maskthresh", v)?,
        b"--mask-sign" => o.mask_sign = sign(p, "masksign", v)?,
        b"--csd" => {
            let more = simulations::read(p, v)?;
            match &mut o.simulated {
                Some(s) => s.merge(p, more)?,
                None => o.simulated = Some(more),
            }
        }
        b"--csd-out" => o.simulated_out = first(),
        b"--csdpdf" => o.distribution = first(),
        b"--csdpdf-only" => o.distribution_only = true,
        b"--fwhm" => real(&mut o.fwhm, v),
        b"--fwhmdat" => {
            let Ok(text) = std::fs::read(path_of(v)) else {
                return Err(refuse(p, &[b"ERROR: opening ", v]));
            };
            real(&mut o.fwhm, &text);
        }
        b"--fwhm-map" => {
            let m = files::whole(p, v)?.ok_or(Stop::Exit(1))?;
            o.smoothness = Some(files::first_frame(&m));
        }
        b"--bonferroni" => whole(&mut o.bonferroni, v),
        b"--cwpvalthresh" => o.most_chance = sscanf_f64(v).or(o.most_chance),
        b"--sum" => o.table = first(),
        b"--pointset" => o.points = first(),
        b"--maxareafile" => o.largest_area = first(),
        b"--maxcwpval" => o.first_chance = first(),
        b"--o" => (o.out, o.out_format) = (first(), Some(kind(p, v, format))),
        b"--ocn" => (o.numbers, o.numbers_format) = (first(), Some(kind(p, v, format))),
        b"--cwsig" | b"--ocp" => {
            kind(p, v, format);
            o.significance = first();
        }
        b"--vwsig" => o.vertex_significance = first(),
        b"--vwsigmax" => o.vertex_most = first(),
        b"--olab" => o.labels = first(),
        b"--oannot" => o.annotation_out = first(),
        b"--annot" => o.annotation = first(),
        b"--centroid" => o.centroid = true,
        b"--sig2p-max" => o.as_chance = true,
        b"--bonferroni-max" => whole(&mut o.chance_times, v),
        b"--xfm" => o.transform = v.to_vec(),
        b"--fixmni" => o.corrected = true,
        b"--nofixmni" | b"--no-fixmni" => o.corrected = false,
        b"--use-avg-vertex-area" => p.env.set(b"FS_CLUSTER_USE_AVG_VERTEX_AREA", b"1"),
        b"--no-use-avg-vertex-area" => p.env.set(b"FS_CLUSTER_USE_AVG_VERTEX_AREA", b"0"),
        b"--no-fix-vertex-area" => {
            p.put_out(b"Turning off fixing of vertex area\n");
            o.halves = true;
        }
        b"--sd" | b"--subjectsdir" => p.env.set(b"SUBJECTS_DIR", v),
        b"--nth" => whole(&mut o.nth, v),
        // `--synth`
        _ => o.made = first(),
    }
    Ok(takes)
}

/// The format of an output: the one given, else by its name, else a `.w` file.
fn kind(p: &mut Process, name: &[u8], format: Name) -> Vec<u8> {
    format.unwrap_or_else(|| match p.mri_identify(name) {
        ftype::UNKNOWN => b"paint".to_vec(),
        t => type_to_string(t).to_vec(),
    })
}

/// A text written whole; one that cannot be: whether FreeSurfer's way is taken (FS-2390).
pub(super) fn text_file(p: &mut Process, name: &[u8], text: &[u8], reproduced: &str) -> bool {
    std::fs::write(path_of(name), text).is_ok() || told(p, &FS_2390, reproduced, "an error")
}

/// `--csd-out`, `--csdpdf`: what is done with the simulations alone.
fn simulations_alone(p: &mut Process, o: &Options) -> Result<(), Stop> {
    if let Some(name) = &o.simulated_out {
        let Some(s) = &o.simulated else {
            return Err(refuse(p, &[b"ERROR: need --csd with --csd-out "]));
        };
        p.put_out(b"Merging CSD files\n");
        if std::fs::write(path_of(name), s.text()).is_err() {
            return Err(refuse(p, &[b"ERROR: could not open ", name]));
        }
    }
    if let Some(name) = &o.distribution {
        let Some(s) = &o.simulated else {
            p.put_out(b"ERROR: need --csd with --csdpdf");
            return Err(Stop::Exit(1));
        };
        p.put_out(b"Creating CDFs from CSD files\n");
        s.counted(p)?;
        let text = s.distribution(p)?;
        if std::fs::write(path_of(name), text).is_err() {
            say(p, &[b"ERROR: could not open ", name]);
            if !told(p, &FS_2390, "FreeSurfer goes on", "an error") {
                return Err(Stop::Exit(1));
            }
        }
        if o.distribution_only {
            return Err(Stop::Exit(0));
        }
    }
    Ok(())
}

/// What the simulations were made for: the hemisphere, subject, threshold and sign.
fn simulated(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let Some(s) = &o.simulated else {
        return Ok(());
    };
    for (what, given, made) in [
        ("hemi", &mut o.hemisphere, &s.hemisphere),
        ("srcsubjid", &mut o.subject, &s.subject),
    ] {
        match given {
            Some(g) if g != made => {
                let text = format!("ERROR: you have specified {what}=");
                let end = b" on cmdline, but\nCSD file was created with ";
                return Err(refuse(p, &[text.as_bytes(), g, end, made]));
            }
            Some(_) => {}
            None => *given = Some(made.clone()),
        }
    }
    match o.least {
        Some(t) if t != s.threshold => {
            let [t, made] = [t, s.threshold].map(|v| sprintf_f64(b"%lf", v));
            let text = b"ERROR: you have specified thmin=";
            let end = b" on cmdline, but\nCSD file was created with ";
            return Err(refuse(p, &[text, &t, end, &made]));
        }
        _ => o.least = Some(s.threshold),
    }
    if o.smallest > 0.0 {
        let text = b"ERROR: you cannot specify a minarea with --csd";
        return Err(refuse(p, &[text]));
    }
    say(p, &[b"csd->threshsign = ", &number(s.sign)]);
    o.sign = i32::from(s.sign > 0.5) - i32::from(s.sign < -0.5);
    Ok(())
}

/// The sign's name.
pub(super) fn sign_name(sign: i32) -> &'static [u8] {
    match sign {
        0 => b"abs",
        1 => b"pos",
        _ => b"neg",
    }
}

/// §1's checks after all options, and what follows from them.
pub(super) fn checked(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    simulations_alone(p, o)?;
    simulated(p, o)?;
    if o.vertex_significance.is_some() && o.simulated.is_none() {
        return Err(refuse(p, &[b"ERROR: need csd with --vwsig"]));
    }
    let text = format!(", id = {}", o.sign);
    say(p, &[b"thsign = ", sign_name(o.sign), text.as_bytes()]);
    if o.values.is_none() {
        return Err(refuse(p, &[b"ERROR: srcid must be supplied"]));
    }
    if o.surface_file.is_none() {
        for (there, what) in [
            (o.hemisphere.is_some(), "hemi"),
            (o.subject.is_some(), "srcsubjid"),
        ] {
            if !there {
                let text = format!("ERROR: {what} must be supplied");
                return Err(refuse(p, &[text.as_bytes()]));
            }
        }
    }
    if o.subject.is_none() {
        o.corrected = false;
    }
    if o.least.is_none() && o.fdr < 0.0 {
        return Err(refuse(p, &[b"ERROR: thmin or fdr must be supplied"]));
    }
    for name in [&o.table, &o.out, &o.numbers].into_iter().flatten() {
        let cut = name.iter().rposition(|&c| c == b'/');
        let folder = match cut {
            None => &b"."[..],
            Some(0) => b"/",
            Some(k) => &name[..k],
        };
        if !directory_is_writable(folder) {
            return Err(refuse(p, &[b"ERROR: cannot write to ", name]));
        }
    }
    if p.env.get("SUBJECTS_DIR").is_none() {
        let text = b"ERROR: SUBJECTS_DIR not defined in environment";
        return Err(fail(p, &[text]));
    }
    if o.format.as_deref() == Some(b"paint") && o.frame != 0 {
        let text = b"ERROR: for source format = paint, frame must be 0";
        return Err(refuse(p, &[text]));
    }
    o.frame = o.frame.max(0);
    if o.label.is_some() && o.cortex {
        let text = b"ERROR: cannot specify both --clabel and --cortex";
        return Err(refuse(p, &[text]));
    }
    if o.cortex {
        o.label = Some(o.file(p, "label", b"cortex.label"));
    }
    if o.label.is_some() && o.mask.is_some() {
        let text = b"ERROR: cannot specify both --clabel and --mask";
        return Err(refuse(p, &[text]));
    }
    if o.inverse && o.label.is_none() && o.mask.is_none() {
        let text = b"ERROR: must specify a --clabel or --mask with --mask-inv";
        return Err(refuse(p, &[text]));
    }
    corrected(p, o)
}

/// What FreeSurfer takes without a word though its answer has no meaning.
fn corrected(p: &mut Process, o: &Options) -> Result<(), Stop> {
    if let Some(s) = &o.simulated {
        s.counted(p)?;
    }
    if o.mask_sign != 0 && o.mask.is_some() {
        told(p, &FS_2385, "the mask by its size", "the mask by its sign");
    }
    if o.significance.is_some() && o.simulated.is_none() && o.fwhm <= 0.0 {
        let reproduced = "50 in every cluster";
        if !told(p, &FS_2384, reproduced, "an error") {
            let text = b"ERROR: --cwsig needs simulations (--csd) or a smoothness (--fwhm)";
            return Err(fail(p, &[text]));
        }
    }
    Ok(())
}

/// A random field above a threshold that half of all values pass (FS-2393).
pub(super) fn fit_for_field(p: &mut Process, least: f64) -> Result<(), Stop> {
    if least >= HALF || told(p, &FS_2393, "numbers without a meaning", "an error") {
        return Ok(());
    }
    let text = b"ERROR: --fwhm needs a threshold of 0.30103 or more (-log10 of a probability below a half)";
    Err(fail(p, &[text]))
}

/// What the program tells of its settings.
pub(super) fn settings(p: &mut Process, o: &Options) {
    p.put_out(b"version 8.2.0\n");
    let name = |n: &Name| n.clone().unwrap_or_else(|| b"(null)".to_vec());
    let whole = |v: i32| v.to_string().into_bytes();
    let line = |p: &mut Process, what: &str, v: &[u8]| {
        say(p, &[format!("{what:<14} = ").as_bytes(), v]);
    };
    let from = [
        name(&o.values),
        b" ".to_vec(),
        o.format.clone().unwrap_or_default(),
    ]
    .concat();
    for (what, v) in [
        ("hemi", name(&o.hemisphere)),
        ("srcid", from),
        ("srcsubjid", name(&o.subject)),
        ("srcsurf", o.surface.clone()),
        ("srcframe", whole(o.frame)),
        ("thsign", sign_name(o.sign).to_vec()),
        ("thmin", number(o.least.unwrap_or(-1.0))),
        ("thmax", number(o.most)),
        ("fdr", number(o.fdr)),
        ("minarea", number(f64::from(o.smallest))),
    ] {
        line(p, what, &v);
    }
    if o.bonferroni != 0 {
        line(p, "Bonferroni     ", &whole(o.bonferroni));
    }
    line(p, "xfmfile", &o.transform);
    if let Some(label) = &o.label {
        line(p, "clabelfile", label);
        line(p, "clabelinv", &whole(i32::from(o.inverse)));
    }
    say(p, &[b"nth         = ", &whole(o.nth)]);
    for (what, file, format) in [
        ("outid    = ", &o.out, &o.out_format),
        ("ocnid    = ", &o.numbers, &o.numbers_format),
    ] {
        if let Some(file) = file {
            let format = format.clone().unwrap_or_default();
            say(p, &[what.as_bytes(), file, b" ", &format]);
        }
    }
    if let Some(file) = &o.table {
        say(p, &[b"sumfile  = ", file]);
    }
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    line(p, "subjectsdir", &subjects);
    say(
        p,
        &[format!("FixMNI = {}", i32::from(o.corrected)).as_bytes()],
    );
    if let Some(f) = &o.made {
        say(p, &[b"synthfunc = ", f]);
    }
}
