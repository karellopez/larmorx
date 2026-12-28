// SPDX-License-Identifier: Apache-2.0
//! `mri_label2vol`'s command line (spec §1): the options, what they do at once, the checks after them, the settings told.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1256, FS_1257, FS_1259, FS_1260, FS_2023};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::lta::Lta;
use larmorx_fs_core::mri::{ColorTable, Mri};
use larmorx_fs_core::strings::c_str;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::formats::AnyFormat;

use super::defects;
use crate::speech::{number, refuse, say, told};

const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");
const VERSION: &[u8] = b"8.2.0\n";

/// A name, or none given.
pub(crate) type Name = Option<Vec<u8>>;

/// How far along its normal a vertex's points lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Along {
    /// `none`: FreeSurfer never says where (FS-1256).
    Nothing,
    Millimetres,
    Thickness,
}

/// `--proj`.
#[derive(Clone, Debug)]
pub(crate) struct Projection {
    pub name: Vec<u8>,
    pub along: Along,
    pub start: f64,
    pub stop: f64,
    pub step: f64,
}

pub(crate) struct Options {
    /// The command line that the outputs record.
    pub command: Vec<u8>,
    pub labels: Vec<Vec<u8>>,
    pub annotation: Name,
    pub segmentation: Name,
    /// `--aparc+aseg`: the subject's own segmentation.
    pub own_segmentation: bool,
    pub template: Name,
    pub out: Name,
    pub register: Name,
    pub from_header: Name,
    pub identity: bool,
    pub invert: bool,
    pub scanner: bool,
    pub threshold: f64,
    pub point_volume: f64,
    pub offset: i32,
    pub least_stat: Option<f64>,
    pub stat: Name,
    pub hits: Name,
    pub shares: Name,
    pub factor: i32,
    pub size: f64,
    pub subject: Name,
    pub hemisphere: Name,
    pub surface: Vec<u8>,
    pub folder: Name,
    pub projection: Option<Projection>,
    /// `--ttype`, `--ttype+head`: the colour table with the kinds of tissue.
    pub tissue: Option<ColorTable>,
    pub newer: bool,
    pub ribbon: bool,
    pub coordinates: Option<Mri>,
    pub transform: Option<Lta>,
    pub debug: bool,
}

impl Options {
    fn new() -> Options {
        Options {
            command: Vec::new(),
            labels: Vec::new(),
            annotation: None,
            segmentation: None,
            own_segmentation: false,
            template: None,
            out: None,
            register: None,
            from_header: None,
            identity: false,
            invert: false,
            scanner: false,
            threshold: 0.0,
            point_volume: 1.0,
            offset: 0,
            least_stat: None,
            stat: None,
            hits: None,
            shares: None,
            factor: -1,
            size: 0.0,
            subject: None,
            hemisphere: None,
            surface: b"white".to_vec(),
            folder: None,
            projection: None,
            tissue: None,
            newer: false,
            ribbon: false,
            coordinates: None,
            transform: None,
            debug: false,
        }
    }

    /// Whether the values come from a segmentation.
    pub fn segments(&self) -> bool {
        self.segmentation.is_some() || self.own_segmentation
    }

    /// Whether a surface is read.
    pub fn needs_surface(&self) -> bool {
        self.projection.is_some() || self.annotation.is_some() || self.ribbon
    }
}

/// The options that count in any case.
const ANY_CASE: &[&[u8]] = &[
    b"--help",
    b"--version",
    b"--debug",
    b"--native-vox2ras",
    b"--invertmtx",
    b"--new-aseg2vol",
    b"--no-new-aseg2vol",
    b"--aparc+aseg",
    b"--ttype",
    b"--ttype+head",
    b"--fill-ribbon",
];

/// The others, and how many words each needs.
const AS_WRITTEN: &[(&[u8], usize)] = &[
    (b"--label", 1),
    (b"--annot", 1),
    (b"--seg", 1),
    (b"--temp", 1),
    (b"--o", 1),
    (b"--reg", 1),
    (b"--regheader", 0),
    (b"--identity", 0),
    (b"--fillthresh", 1),
    (b"--labvoxvol", 1),
    (b"--offset", 1),
    (b"--stat-thresh", 1),
    (b"--label-stat", 1),
    (b"--hits", 1),
    (b"--pvf", 1),
    (b"--upsample", 1),
    (b"--resmm", 1),
    (b"--subject", 1),
    (b"--hemi", 1),
    (b"--surf", 1),
    (b"--sd", 1),
    (b"--proj", 4),
    (b"--tkr-template", 1),
    (b"--lta", 1),
    (b"--defects", 6),
];

/// The command line's options, or the end of the program.
pub(crate) fn parse(p: &mut Process, argv: &[Vec<u8>]) -> Result<Options, Stop> {
    let words: Vec<&[u8]> = argv.iter().map(|a| &a[..]).collect();
    let command = p.all_info(&words, super::PROGRAM.as_bytes());
    let (versions, words) = p.handle_version_option(argv, super::PROGRAM.as_bytes());
    let words = words.get(1..).unwrap_or_default().to_vec();
    if versions > 0 && words.is_empty() {
        return Err(Stop::Exit(0));
    }
    if words.is_empty() {
        usage(p);
        return Err(Stop::Exit(1));
    }
    let mut o = Options::new();
    o.command = command;
    let mut rest = &words[..];
    while let Some((word, after)) = rest.split_first() {
        if o.debug {
            say(p, &[rest.len().to_string().as_bytes(), b" ", word]);
        }
        let taken = option(p, &mut o, word, after)?;
        rest = &after[taken..];
    }
    checked(p, &mut o)?;
    settings(p, &o);
    Ok(o)
}

fn usage(p: &mut Process) {
    let name = p.progname.clone();
    p.put_out(&[b"USAGE: ", &name[..], b"\n", USAGE].concat());
}

/// `ERROR: <option> flag needs <n> argument(s)`.
fn missing(p: &mut Process, option: &[u8], n: usize) -> Stop {
    if option == b"--defects" {
        p.put_out(b"usage: --defects surf defectno.mgz voltemplate.mgz offset mergeflag <label>\n");
    }
    let s = if n == 1 { "" } else { "s" };
    let text = format!(" flag needs {n} argument{s}\n");
    p.put_err(&[b"ERROR: ", option, text.as_bytes()].concat());
    Stop::Exit(255)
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

/// One option: how many of the words after it it takes.
fn option(p: &mut Process, o: &mut Options, word: &[u8], after: &[Vec<u8>]) -> Result<usize, Stop> {
    let lower = word.to_ascii_lowercase();
    if let Some(name) = ANY_CASE.iter().copied().find(|n| *n == lower) {
        flag(p, o, name)?;
        return Ok(0);
    }
    let Some(&(name, takes)) = AS_WRITTEN.iter().find(|(n, _)| *n == word) else {
        return Err(unknown(p, word));
    };
    if after.len() < takes {
        return Err(missing(p, name, takes));
    }
    let v = &after[..takes];
    let first = || Some(v[0].clone());
    match name {
        b"--label" => o.labels.push(v[0].clone()),
        b"--annot" => o.annotation = first(),
        b"--seg" => o.segmentation = first(),
        b"--temp" => o.template = first(),
        b"--o" => o.out = first(),
        b"--reg" => o.register = first(),
        b"--regheader" => {
            if let Some(w) = after.first().filter(|w| !w.starts_with(b"--")) {
                o.from_header = Some(w.clone());
                return Ok(1);
            }
            if o.segmentation.is_none() {
                let text = b"ERROR: --regheader requires one argument unless you\nare going to use a --seg. If so specify that before --regheader";
                return Err(refuse(p, &[text]));
            }
            o.from_header.clone_from(&o.segmentation);
        }
        b"--identity" => o.identity = true,
        b"--fillthresh" => real(&mut o.threshold, &v[0]),
        b"--labvoxvol" => real(&mut o.point_volume, &v[0]),
        b"--offset" => whole(&mut o.offset, &v[0]),
        b"--stat-thresh" => {
            let mut least = o.least_stat.unwrap_or(-1.0);
            real(&mut least, &v[0]);
            o.least_stat = Some(least);
        }
        b"--label-stat" => o.stat = first(),
        b"--hits" => o.hits = first(),
        b"--pvf" => {
            o.shares = first();
            say(p, &[b"PVF ", &v[0]]);
        }
        b"--upsample" => whole(&mut o.factor, &v[0]),
        b"--resmm" => real(&mut o.size, &v[0]),
        b"--subject" => o.subject = first(),
        b"--hemi" => {
            o.hemisphere = first();
            if !matches!(&v[0][..], b"lh" | b"rh") {
                return Err(refuse(
                    p,
                    &[b"ERROR: hemi = ", &v[0], b", must be lh or rh"],
                ));
            }
        }
        b"--surf" => o.surface.clone_from(&v[0]),
        b"--sd" => o.folder = first(),
        b"--proj" => o.projection = Some(projection(p, v)?),
        b"--tkr-template" => {
            let header = p.read_header(&v[0], ftype::UNKNOWN)?;
            o.coordinates = Some(header.ok_or(Stop::Exit(1))?);
        }
        b"--lta" => {
            let lta = p.lta_read_ex(&v[0], &mut FileSystem)?;
            let lta = lta.ok_or(Stop::Exit(1))?;
            o.subject = Some(c_str(&lta.subject).to_vec());
            o.transform = Some(lta);
        }
        b"--defects" => return Err(Stop::Exit(defects::painted(p, after)?)),
        _ => {}
    }
    Ok(takes)
}

/// The options without a value.
fn flag(p: &mut Process, o: &mut Options, name: &[u8]) -> Result<(), Stop> {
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
        b"--native-vox2ras" => o.scanner = true,
        b"--invertmtx" => o.invert = true,
        b"--new-aseg2vol" => o.newer = true,
        b"--no-new-aseg2vol" => o.newer = false,
        b"--aparc+aseg" => o.own_segmentation = true,
        b"--fill-ribbon" => o.ribbon = true,
        _ => {
            let read = if name == b"--ttype" {
                p.tissue_type_schema_default(None)?
            } else {
                p.tissue_type_schema_default_head(None)?
            };
            if let Returned::New(table) = read {
                o.tissue = Some(table);
            }
        }
    }
    Ok(())
}

/// `--proj <kind> <start> <stop> <step>`.
fn projection(p: &mut Process, v: &[Vec<u8>]) -> Result<Projection, Stop> {
    let mut to = Projection {
        name: v[0].clone(),
        along: match &v[0][..] {
            b"none" => Along::Nothing,
            b"abs" => Along::Millimetres,
            b"frac" => Along::Thickness,
            other => {
                let text: [&[u8]; 3] = [b"ERROR: projtype = ", other, b", must be abs or frac"];
                return Err(refuse(p, &text));
            }
        },
        start: 0.0,
        stop: 0.0,
        step: 0.1,
    };
    for (to, word) in [&mut to.start, &mut to.stop, &mut to.step]
        .into_iter()
        .zip(&v[1..])
    {
        real(to, word);
    }
    let wrong = if to.start > to.stop {
        "ERROR: projection start must be <= stop"
    } else if to.step == 0.0 && to.start != to.stop {
        "ERROR: cannot spec projection delta = 0."
    } else if to.step < 0.0 {
        "ERROR: projection delta must be > 0"
    } else {
        return Ok(to);
    };
    Err(refuse(p, &[wrong.as_bytes()]))
}

/// §1.3's checks after all options.
fn checked(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    // (the subject's own segmentation goes before labels and annotations without a word)
    let own = o.own_segmentation;
    let sources = [
        !o.labels.is_empty(),
        o.annotation.is_some(),
        o.segmentation.is_some(),
    ];
    let ways = [o.from_header.is_some(), o.register.is_some(), o.identity];
    let surface = o.needs_surface();
    let first = if own && o.subject.is_none() && o.register.is_none() {
        "ERROR: you must spec --subject or --reg with --aparc+aseg"
    } else if sources == [false; 3] && !own {
        "ERROR: you must spec at least one label or annot file"
    } else if sources[0] && sources[1] {
        "ERROR: you cannot specify a label AND an annot file"
    } else if sources[0] && sources[2] {
        "ERROR: you cannot specify a label AND an aseg file"
    } else if sources[1] && sources[2] {
        "ERROR: you cannot specify an annot file AND an aseg file"
    } else if o.out.is_none() {
        "ERROR: no output specified"
    } else if surface && o.subject.is_none() {
        "ERROR: subject needed in order to load surface."
    } else if surface && o.hemisphere.is_none() {
        "ERROR: hemi needed in order to load surface."
    } else {
        ""
    };
    if !first.is_empty() {
        return Err(refuse(p, &[first.as_bytes()]));
    }
    let along = o.projection.is_some() || o.annotation.is_some();
    if o.subject.is_some() && !along && !o.own_segmentation {
        p.put_out(b"INFO: subject not needed, igorning.\n");
    }
    if o.hemisphere.is_some() && !along && !o.ribbon {
        p.put_out(b"INFO: hemi not needed, igorning.\n");
    }
    let second = if o.stat.is_some() && o.labels.is_empty() {
        "ERROR: mri_label2vol: must specify a --label with --label-stat"
    } else if ways == [false; 3] {
        "ERROR: you must specify a registration method:\n  Either: --reg, --regheader, or --identity"
    } else if ways[0] && ways[1] {
        "ERROR: cannot spec --regheader and --reg"
    } else if ways[2] && ways[1] {
        "ERROR: cannot spec --identity and --reg"
    } else if ways[2] && ways[0] {
        "ERROR: cannot spec --identity and --regheader"
    } else {
        ""
    };
    if !second.is_empty() {
        return Err(refuse(p, &[second.as_bytes()]));
    }
    if o.folder.is_none() {
        o.folder = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    }
    if o.folder.is_none() {
        let read = surface || o.own_segmentation;
        if read
            || told(
                p,
                &FS_2023,
                "FreeSurfer's error",
                "the subjects' folder not asked for",
            )
        {
            return Err(refuse(
                p,
                &[b"ERROR: SUBJECTS_DIR not defined in environment"],
            ));
        }
    }
    if o.template.is_none() && !o.ribbon {
        let text = b"ERROR: must specify template volume with --temp";
        return Err(refuse(p, &[text]));
    }
    Ok(())
}

/// What the program says of its settings.
fn settings(p: &mut Process, o: &Options) {
    let count = o.labels.len();
    if count > 100 {
        p.note(&FS_1259, format!("{count} labels: every one taken"));
    }
    let mut lines = vec![format!("Number of labels: {count}").into_bytes()];
    lines.extend(o.labels.iter().cloned());
    let none = || b"(null)".to_vec();
    let mut line = |what: &str, v: Vec<u8>| lines.push([what.as_bytes(), &v].concat());
    let flag = |on: bool| i32::from(on).to_string().into_bytes();
    let name = |v: &Name| v.clone().unwrap_or_else(none);
    line("Annot File:      ", name(&o.annotation));
    line("Template Volume: ", name(&o.template));
    line("Outut Volume: ", name(&o.out));
    line("Registration File: ", name(&o.register));
    line("Fill Threshold: ", number(o.threshold));
    line("Label Vox Vol:  ", number(o.point_volume));
    let j = o.projection.as_ref();
    line("ProjType:       ", j.map_or_else(none, |j| j.name.clone()));
    line(
        "ProjTypeId:     ",
        (j.map_or(0, |j| j.along as i32).to_string()).into_bytes(),
    );
    let [a, b, c] = j.map_or([0.0, 0.0, 0.1], |j| [j.start, j.stop, j.step]);
    line("ProjStart:      ", number(a));
    line("ProjStop:       ", number(b));
    line("ProjDelta:      ", number(c));
    line("Subject:  ", name(&o.subject));
    line("Hemi:     ", name(&o.hemisphere));
    line("UseNewASeg2Vol:  ", flag(o.newer));
    line("DoLabelStatVol  ", flag(o.stat.is_some()));
    line("LabelCodeOffset  ", o.offset.to_string().into_bytes());
    line("setenv SUBJECTS_DIR ", name(&o.folder));
    let mut text = lines.join(&b'\n');
    text.push(b'\n');
    text.extend_from_slice(VERSION);
    p.put_out(&text);
}

/// What FreeSurfer cannot do with the settings: a volume of labels that needs a template; points that are never set; depths that never
/// end.
pub(crate) fn possible(p: &mut Process, o: &Options) -> Result<(), Stop> {
    if o.segments() && o.template.is_none() {
        if told(p, &FS_1260, "FreeSurfer's crash", "an error") {
            return Ok(());
        }
        let text = b"ERROR: a segmentation needs a template volume (--temp)";
        return Err(refuse(p, &[text]));
    }
    let Some(j) = o.projection.as_ref().filter(|_| !o.segments() && !o.ribbon) else {
        return Ok(());
    };
    if j.along == Along::Nothing && !told(p, &FS_1256, "every point at (0, 0, 0)", "an error") {
        let text = b"ERROR: --proj none projects nothing: use abs or frac";
        return Err(refuse(p, &[text]));
    }
    // (from this many steps on, a step no longer changes the depth)
    let many = (j.stop - j.start) / j.step >= 2f64.powi(52);
    if j.step != 0.0 && (j.stop == f64::INFINITY || many) {
        p.note(&FS_1257, "a projection that never ends: an error");
        let [a, b, c] = [j.start, j.stop, j.step].map(number);
        let text: [&[u8]; 7] = [
            b"ERROR: --proj from ",
            &a,
            b" to ",
            &b,
            b" by ",
            &c,
            b" never reaches its end",
        ];
        return Err(refuse(p, &text));
    }
    Ok(())
}
