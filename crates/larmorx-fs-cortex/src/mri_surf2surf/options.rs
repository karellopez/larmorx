// SPDX-License-Identifier: Apache-2.0
//! `mri_surf2surf`'s command line (spec §1): the options, what they set, what they do at once, the checks after them.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1911, FS_1913, FS_1924, FS_2371};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::volume::ltaread::{FileSystem, RegisterRead};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::formats::AnyFormat;

use super::alone;
use crate::speech::{CRASHED, fail, refuse, say, told};

const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");
const VERSION: &[u8] = b"8.2.0\n";

/// A name, or none given.
pub(crate) type Name = Option<Vec<u8>>;

/// What of a surface's vertices the values are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Position,
    Talairach,
    Normal,
    Area,
    Rip,
    Annotation,
}

/// The surface's vertices moved along their normals.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moved {
    pub by: f64,
    /// A part of the thickness, else millimetres.
    pub fraction: bool,
}

/// `--patch`: the patch, the target's surface, the rings its edge grows by.
#[derive(Clone, Debug)]
pub(crate) struct Patch {
    pub file: Vec<u8>,
    pub surface: Vec<u8>,
    pub rings: i32,
}

/// The two ends of the way: the source's settings and the target's.
#[derive(Clone, Debug, Default)]
pub(crate) struct End {
    pub subject: Name,
    pub order: i32,
    pub hemisphere: Name,
    pub sphere: Vec<u8>,
    /// The sphere's name was given.
    pub named: bool,
    pub fwhm: f64,
    pub passes: i32,
    pub label: Name,
}

impl End {
    fn new(order: i32) -> End {
        End {
            order,
            sphere: SPHERE.to_vec(),
            ..End::default()
        }
    }
}

const SPHERE: &[u8] = b"sphere.reg";

pub(crate) struct Options {
    /// The command line, without the options that ask for the version.
    pub said: Vec<u8>,
    pub source: End,
    pub target: End,
    /// The source's sphere is the one registered across the hemispheres.
    pub both_hemispheres: bool,
    pub values: Name,
    pub values_format: Name,
    pub field: Option<(Field, Vec<u8>)>,
    pub moved: Option<Moved>,
    pub registration: Option<Matrix>,
    /// The geometry the output's surface takes with a registration.
    pub geometry: Option<Box<VolGeom>>,
    pub other_registration: Option<Matrix>,
    pub distances: Name,
    pub distances_mask: Name,
    pub patch: Option<Patch>,
    pub factor: Option<f64>,
    pub noise: bool,
    pub seed: i32,
    pub ones: bool,
    pub normalize: bool,
    pub gaussian: bool,
    pub invert: bool,
    pub cortex: bool,
    pub prune: bool,
    pub threshold: f64,
    pub both_ways: bool,
    pub jacobian: bool,
    pub table: bool,
    pub new_way: bool,
    pub source_hits: Name,
    pub source_distance: Name,
    pub target_hits: Name,
    pub target_distance: Name,
    pub map: Name,
    pub out: Name,
    pub out_format: Name,
    pub frame: i32,
    /// The output is a surface, with this volume's geometry when one is named.
    pub surface_out: bool,
    pub surface_volume: Name,
    pub reshape: bool,
    pub slices_near: i32,
    pub blocks: bool,
    pub split: bool,
    pub source_dump: Name,
    pub target_dump: Name,
    pub vertex: Option<i32>,
    pub turn_faces: bool,
}

impl Options {
    fn new() -> Options {
        Options {
            said: Vec::new(),
            source: End::new(-1),
            target: End::new(0),
            both_hemispheres: false,
            values: None,
            values_format: None,
            field: None,
            moved: None,
            registration: None,
            geometry: None,
            other_registration: None,
            distances: None,
            distances_mask: None,
            patch: None,
            factor: None,
            noise: false,
            seed: -1,
            ones: false,
            normalize: false,
            gaussian: false,
            invert: false,
            cortex: false,
            prune: false,
            threshold: f64::from(f32::MIN_POSITIVE),
            both_ways: true,
            jacobian: false,
            table: true,
            new_way: false,
            source_hits: None,
            source_distance: None,
            target_hits: None,
            target_distance: None,
            map: None,
            out: None,
            out_format: None,
            frame: 0,
            surface_out: false,
            surface_volume: None,
            reshape: false,
            slices_near: 6,
            blocks: false,
            split: false,
            source_dump: None,
            target_dump: None,
            vertex: None,
            turn_faces: true,
        }
    }

    /// Whether the values are positions (as they are, or in Talairach space).
    pub fn positions(&self) -> bool {
        matches!(self.field, Some((Field::Position | Field::Talairach, _)))
    }
}

/// The options that count in any case, and how many values they need.
const ANY_CASE: &[(&[u8], usize)] = &[
    (b"--help", 0),
    (b"--version", 0),
    (b"--sval-xyz", 1),
    (b"--sval-tal-xyz", 1),
    (b"--sval-nxyz", 1),
    (b"--sval-area", 1),
    (b"--sval-rip", 1),
    (b"--sval-annot", 1),
    (b"--reg", 1),
    (b"--reg-inv", 1),
    (b"--reg-inv-lrrev", 1),
    (b"--reg-diff", 1),
    (b"--rms", 1),
    (b"--rms-mask", 1),
    (b"--synth", 0),
    (b"--ones", 0),
    (b"--norm-var", 0),
    (b"--conv", 0),
    (b"--prune", 0),
    (b"--no-prune", 0),
    (b"--prune_thr", 1),
    (b"--jac", 0),
    (b"--hash", 0),
    (b"--usehash", 0),
    (b"--nohash", 0),
    (b"--dontusehash", 0),
    (b"--old", 0),
    (b"--new", 0),
    (b"--tval-xyz", 1),
    (b"--reshape", 0),
    (b"--noreshape", 0),
    (b"--reshape3d", 0),
    (b"--split", 0),
    (b"--no-rev-face-order", 0),
    (b"--usediff", 0),
    (b"--nousediff", 0),
];

const AS_WRITTEN: &[(&[u8], usize)] = &[
    (b"--srcsubject", 1),
    (b"--trgsubject", 1),
    (b"--s", 1),
    (b"--srcicoorder", 1),
    (b"--trgicoorder", 1),
    (b"--hemi", 1),
    (b"--h", 1),
    (b"--srchemi", 1),
    (b"--trghemi", 1),
    (b"--surfreg", 1),
    (b"--srcsurfreg", 1),
    (b"--trgsurfreg", 1),
    (b"--dual-hemi", 0),
    (b"--sval", 1),
    (b"--srcsurfval", 1),
    (b"--sfmt", 1),
    (b"--srcfmt", 1),
    (b"--src_type", 1),
    (b"--projfrac", 2),
    (b"--projabs", 2),
    (b"--patch", 3),
    (b"--mul", 1),
    (b"--div", 1),
    (b"--seed", 1),
    (b"--fwhm-src", 1),
    (b"--fwhm", 1),
    (b"--fwhm-trg", 1),
    (b"--nsmooth-in", 1),
    (b"--nsmooth-out", 1),
    (b"--nsmooth", 1),
    (b"--label-src", 1),
    (b"--label-trg", 1),
    (b"--label-invert", 0),
    (b"--cortex", 0),
    (b"--no-cortex", 0),
    (b"--mapmethod", 1),
    (b"--srchits", 1),
    (b"--srcdist", 1),
    (b"--trghits", 1),
    (b"--trgdist", 1),
    (b"--vtxmap", 1),
    (b"--tval", 1),
    (b"--trgsurfval", 1),
    (b"--trgval", 1),
    (b"--o", 1),
    (b"--tfmt", 1),
    (b"--trgfmt", 1),
    (b"--trg_type", 1),
    (b"--frame", 1),
    (b"--reshape-factor", 1),
    (b"--srcdump", 1),
    (b"--trgdump", 1),
    (b"--cavtx", 1),
    (b"--sd", 1),
    (b"--proj-norm", 2),
    (b"--proj-surf", 3),
];

/// The command line's options, or the end of the program.
pub(crate) fn parse(p: &mut Process, argv: &[Vec<u8>]) -> Result<Options, Stop> {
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
    // (FS-2023: by default the folders are asked for only where they are needed)
    let given = p.mode().fix() && words.iter().any(|w| w == b"--sd");
    for (name, needed) in [
        ("SUBJECTS_DIR", !given),
        ("FREESURFER_HOME", p.mode().reproduce()),
    ] {
        if needed && p.env.get(name).is_none() {
            let text = format!("ERROR: {name} not defined in environment");
            return Err(fail(p, &[text.as_bytes()]));
        }
    }
    let mut o = Options::new();
    o.said = said;
    let mut rest = &words[..];
    while let Some((word, after)) = rest.split_first() {
        match option(p, &mut o, word, after)? {
            Some(taken) => rest = &after[taken.min(after.len())..],
            None => break,
        }
    }
    Ok(o)
}

fn usage(p: &mut Process) {
    let name = p.progname.clone();
    p.put_out(&[b"USAGE: ", &name[..], b" \n", USAGE].concat());
}

/// `ERROR: <option> flag needs <n> argument(s)`.
fn missing(p: &mut Process, option: &[u8], n: usize) -> Stop {
    let s = if n == 1 { "" } else { "s" };
    let text = format!(" flag needs {n} argument{s}\n");
    let volume = b"--tval-xyz";
    let is_volume = option.eq_ignore_ascii_case(volume);
    let shown = if is_volume { volume } else { option };
    let line = [b"ERROR: ", shown, text.as_bytes()].concat();
    if option.eq_ignore_ascii_case(b"--prune_thr") {
        p.put_err(&line);
    } else {
        p.put_out(&line);
    }
    if is_volume {
        p.put_out(b"   FYI: --tval-xyz now requires a volume. See --help\n");
        return Stop::Exit(1);
    }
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
    if let Some(v) = sscanf_i32(word) {
        *to = v;
    }
}

fn real(to: &mut f64, word: &[u8]) {
    if let Some(v) = sscanf_f64(word) {
        *to = v;
    }
}

/// `--mul`, `--div`: their factor.
fn factor(p: &mut Process, name: &[u8], word: &[u8]) -> Result<Option<f64>, Stop> {
    let begins = |c: &u8| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.');
    let divide = name == b"--div";
    if !word.first().is_some_and(begins) {
        let what = if divide { "divide" } else { "multiply" };
        let text =
            format!(" flag must be a number\n       If you want to {what} two images, use fscalc");
        let text: [&[u8]; 3] = [b"ERROR: value passed to the ", name, text.as_bytes()];
        return Err(refuse(p, &text));
    }
    let v = sscanf_f64(word);
    if !divide {
        return Ok(v);
    }
    if v == Some(0.0) {
        return Err(refuse(p, &[b"ERROR: you can't divide by zero"]));
    }
    Ok(v.map(|v| 1.0 / v))
}

/// A count of averages: one below 1 is told and not taken.
fn passes(p: &mut Process, to: &mut i32, word: &[u8]) {
    let mut n = 0;
    whole(&mut n, word);
    if n < 1 {
        p.put_err(format!("ERROR: number of smooth steps ({n}) must be >= 1\n").as_bytes());
    }
    *to = n;
}

/// One option: how many of the words after it it takes; none where FreeSurfer stops reading its options (FS-1911).
fn option(
    p: &mut Process,
    o: &mut Options,
    word: &[u8],
    after: &[Vec<u8>],
) -> Result<Option<usize>, Stop> {
    let lower = word.to_ascii_lowercase();
    let known =
        |list: &[(&'static [u8], usize)], w: &[u8]| list.iter().copied().find(|(n, _)| *n == w);
    let Some((name, takes)) = known(ANY_CASE, &lower).or_else(|| known(AS_WRITTEN, word)) else {
        return Err(unknown(p, word));
    };
    if name == b"--proj-norm" && after.len() == 2 {
        // (FreeSurfer counts two of the three)
        return Err(missing(p, word, 2));
    }
    if after.len() < takes {
        return Err(missing(p, word, takes));
    }
    let v = &after[..takes];
    let first = || Some(v[0].clone());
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
        b"--srcsubject" => o.source.subject = first(),
        b"--trgsubject" => o.target.subject = first(),
        b"--s" => (o.source.subject, o.target.subject) = (first(), first()),
        b"--srcicoorder" => whole(&mut o.source.order, &v[0]),
        b"--trgicoorder" => whole(&mut o.target.order, &v[0]),
        b"--hemi" | b"--h" => (o.source.hemisphere, o.target.hemisphere) = (first(), first()),
        b"--srchemi" => o.source.hemisphere = first(),
        b"--trghemi" => o.target.hemisphere = first(),
        b"--surfreg" => {
            for end in [&mut o.source, &mut o.target] {
                end.sphere.clone_from(&v[0]);
                end.named = true;
            }
        }
        b"--srcsurfreg" | b"--trgsurfreg" => {
            let end = match name {
                b"--srcsurfreg" => &mut o.source,
                _ => &mut o.target,
            };
            end.sphere.clone_from(&v[0]);
            end.named = true;
        }
        b"--dual-hemi" => o.both_hemispheres = true,
        b"--sval" | b"--srcsurfval" => o.values = first(),
        b"--sfmt" | b"--srcfmt" | b"--src_type" => o.values_format = first(),
        b"--sval-xyz" => o.field = Some((Field::Position, v[0].clone())),
        b"--sval-tal-xyz" => o.field = Some((Field::Talairach, v[0].clone())),
        b"--sval-nxyz" => o.field = Some((Field::Normal, v[0].clone())),
        b"--sval-area" => o.field = Some((Field::Area, v[0].clone())),
        b"--sval-rip" => o.field = Some((Field::Rip, v[0].clone())),
        b"--sval-annot" => {
            o.field = Some((Field::Annotation, v[0].clone()));
            o.both_ways = false;
            p.put_out(b"Setting mapmethod to nnf\n");
        }
        b"--projfrac" | b"--projabs" => {
            o.field = Some((Field::Position, v[0].clone()));
            let mut by = 0.0;
            real(&mut by, &v[1]);
            let fraction = name == b"--projfrac";
            o.moved = Some(Moved { by, fraction });
            o.surface_out = true;
        }
        b"--patch" => {
            let mut rings = 0;
            whole(&mut rings, &v[2]);
            o.field = Some((Field::Rip, Vec::new()));
            o.patch = Some(Patch {
                file: v[0].clone(),
                surface: v[1].clone(),
                rings,
            });
        }
        b"--reg" | b"--reg-inv" => {
            let volume = after.get(1).filter(|w| !w.starts_with(b"--"));
            let inverse = name == b"--reg-inv";
            if !registration(p, o, &v[0], volume, inverse)? {
                return Ok(None);
            }
            return Ok(Some(1 + usize::from(volume.is_some())));
        }
        b"--reg-inv-lrrev" => mirrored(p, o, &v[0])?,
        b"--reg-diff" => {
            let mut got = RegisterRead::default();
            if p.read_register(&v[0], &mut got)? != 0 {
                return Err(Stop::Exit(1));
            }
            o.other_registration = got.matrix;
        }
        b"--rms" => o.distances = first(),
        b"--rms-mask" => o.distances_mask = first(),
        b"--mul" | b"--div" => o.factor = factor(p, name, &v[0])?.or(o.factor),
        b"--synth" => o.noise = true,
        b"--seed" => whole(&mut o.seed, &v[0]),
        b"--ones" => o.ones = true,
        b"--norm-var" => o.normalize = true,
        b"--fwhm-src" => real(&mut o.source.fwhm, &v[0]),
        b"--fwhm" | b"--fwhm-trg" => real(&mut o.target.fwhm, &v[0]),
        b"--nsmooth-in" => passes(p, &mut o.source.passes, &v[0]),
        b"--nsmooth-out" | b"--nsmooth" => passes(p, &mut o.target.passes, &v[0]),
        b"--conv" => o.gaussian = true,
        b"--label-src" => o.source.label = first(),
        b"--label-trg" => o.target.label = first(),
        b"--label-invert" => o.invert = true,
        b"--cortex" => o.cortex = true,
        b"--no-cortex" => o.cortex = false,
        b"--prune" => o.prune = true,
        b"--no-prune" => o.prune = false,
        b"--prune_thr" => real(&mut o.threshold, &v[0]),
        b"--mapmethod" => {
            if !matches!(&v[0][..], b"nnfr" | b"nnf") {
                p.put_err(b"ERROR: mapmethod must be nnfr or nnf\n");
                return Err(Stop::Exit(1));
            }
            o.both_ways = v[0] == b"nnfr";
        }
        b"--jac" => o.jacobian = true,
        b"--hash" | b"--usehash" => o.table = true,
        b"--nohash" | b"--dontusehash" => o.table = false,
        b"--old" => o.new_way = false,
        b"--new" => o.new_way = true,
        b"--srchits" => o.source_hits = first(),
        b"--srcdist" => o.source_distance = first(),
        b"--trghits" => o.target_hits = first(),
        b"--trgdist" => o.target_distance = first(),
        b"--vtxmap" => o.map = first(),
        b"--tval" | b"--trgsurfval" | b"--trgval" | b"--o" => o.out = first(),
        b"--tfmt" | b"--trgfmt" | b"--trg_type" => o.out_format = first(),
        b"--frame" => whole(&mut o.frame, &v[0]),
        b"--tval-xyz" => {
            o.surface_out = true;
            o.surface_volume = first();
        }
        b"--reshape" => o.reshape = true,
        b"--noreshape" => o.reshape = false,
        b"--reshape-factor" => {
            whole(&mut o.slices_near, &v[0]);
            o.reshape = true;
        }
        b"--reshape3d" => (o.blocks, o.reshape) = (true, false),
        b"--split" => o.split = true,
        b"--srcdump" => o.source_dump = first(),
        b"--trgdump" => o.target_dump = first(),
        b"--cavtx" => o.vertex = sscanf_i32(&v[0]).or(o.vertex),
        b"--no-rev-face-order" => o.turn_faces = false,
        b"--sd" => p.env.set(b"SUBJECTS_DIR", &v[0]),
        b"--proj-norm" => return Err(alone::along_normals(p, after)),
        b"--proj-surf" => return Err(alone::by_values(p, word, after)),
        // `--usediff`, `--nousediff`
        _ => {}
    }
    Ok(Some(takes))
}

/// `--reg`, `--reg-inv`: a transform array or a `register.dat`, with the volume whose geometry the output's surface takes. False
/// where FreeSurfer gives up reading its options.
fn registration(
    p: &mut Process,
    o: &mut Options,
    name: &[u8],
    volume: Option<&Vec<u8>>,
    inverse: bool,
) -> Result<bool, Stop> {
    let mut m;
    if p.transform_file_name_type(name) == lta_type::TRANSFORM_ARRAY_TYPE {
        if volume.is_some() {
            let text = b"ERROR: do not include a template volume with --reg or --reg-inv when using an LTA file";
            return Err(refuse(p, &[text]));
        }
        let Some(mut lta) = p.lta_read_ex(name, &mut FileSystem)? else {
            let corrected = "an error: the registration cannot be read";
            if told(p, &FS_1911, "the options after it not read", corrected) {
                return Ok(false);
            }
            return Err(fail(p, &[b"ERROR: could not read ", name]));
        };
        p.put_out(b"Converting LTA to REGISTER_DAT\n");
        p.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
        let first = lta.xforms.into_iter().next().ok_or(Stop::Exit(1))?;
        // (FreeSurfer's volume of that geometry has no name)
        let mut geometry = first.src;
        geometry.fname = Vec::new();
        o.geometry = Some(Box::new(geometry));
        m = first.m_l.ok_or(Stop::Exit(1))?;
    } else {
        let mut got = RegisterRead::default();
        if p.read_register(name, &mut got)? != 0 {
            return Err(Stop::Exit(1));
        }
        m = got.matrix.ok_or(Stop::Exit(1))?;
        if let Some(volume) = volume {
            say(p, &[b"Reading header for ", volume]);
            let header = p.read_header(volume, ftype::UNKNOWN)?;
            let header = header.ok_or(Stop::Exit(1))?;
            let mut g = VolGeom::default();
            p.get_vol_geom(&header.geom, &mut g);
            o.geometry = Some(Box::new(g));
        }
    }
    if inverse {
        p.put_out(b"Inverting matrix\n");
        m = inverted(p, &m)?;
    }
    o.registration = Some(m);
    Ok(true)
}

fn inverted(p: &mut Process, m: &Matrix) -> Result<Matrix, Stop> {
    match p.matrix_inverse(Some(m), None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// `--reg-inv-lrrev`: the inverse, after the coordinates' left and right are changed (the first coordinate `1 - x`).
fn mirrored(p: &mut Process, o: &mut Options, name: &[u8]) -> Result<(), Stop> {
    let mut got = RegisterRead::default();
    if p.read_register(name, &mut got)? != 0 {
        return Err(Stop::Exit(1));
    }
    let m = inverted(p, &got.matrix.ok_or(Stop::Exit(1))?)?;
    let folder = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    let subject = got.subject.unwrap_or_default();
    let brain = [&folder[..], b"/", &subject, b"/mri/brain.mgz"].concat();
    say(p, &[&brain]);
    p.read_header(&brain, ftype::UNKNOWN)?
        .ok_or(Stop::Exit(1))?;
    let mut flip = crate::mri_segreg::shift_matrix([1.0, 0.0, 0.0]);
    flip.set(1, 1, -1.0);
    o.registration = Some(crate::mri_segreg::product(&m, &flip));
    Ok(())
}

/// Where the values come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum From {
    /// A `.w` file.
    Paint,
    Curvature,
    /// A volume of this type.
    Volume(i32),
    /// The surface itself.
    Surface,
}

/// What the output is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum To {
    Paint,
    Curvature,
    Volume(i32),
}

pub(crate) struct Kinds {
    pub from: From,
    pub to: To,
}

/// The type of a file: by the format's name, else by its own; none known: the program's end.
fn kind_of(p: &mut Process, format: &Name, file: &[u8]) -> Result<i32, Stop> {
    let named = format.as_ref().map(|f| p.string_to_type(f));
    let kind = match named {
        Some(k) if k != ftype::UNKNOWN => k,
        _ => p.mri_identify(file),
    };
    if kind == ftype::UNKNOWN {
        return Err(refuse(p, &[b"ERROR: could not determine type of ", file]));
    }
    Ok(kind)
}

/// §1's checks after all options, and what follows from them.
pub(crate) fn checked(p: &mut Process, o: &mut Options) -> Result<Kinds, Stop> {
    if o.source.subject.is_none() {
        return Err(refuse(p, &[b"ERROR: no source subject specified"]));
    }
    if o.values.is_none() && o.field.is_none() {
        return Err(refuse(p, &[b"A source value path must be supplied"]));
    }
    let mut from = From::Surface;
    match o.values_format.as_deref() {
        Some(b"paint" | b"w") => from = From::Paint,
        Some(b"curv") => from = From::Curvature,
        _ => {
            if let Some(file) = &o.values {
                from = From::Volume(kind_of(p, &o.values_format, file)?);
            }
        }
    }
    if o.values.is_some() && o.field.is_some() {
        return Err(refuse(
            p,
            &[b"ERROR: cannot spec both --sval-xyz and --sval"],
        ));
    }
    let cut_values = o.patch.is_some() && !matches!(o.field, Some((Field::Rip, _)));
    if cut_values {
        let reproduced = "the values of the registration surface that the patch cuts";
        if !told(p, &FS_2371, reproduced, "an error") {
            let text = b"ERROR: cannot spec both --patch and values of a surface";
            return Err(refuse(p, &[text]));
        }
    }
    if o.target.subject.is_none() {
        return Err(refuse(p, &[b"ERROR: no target subject specified"]));
    }
    let mut to = To::Volume(ftype::UNKNOWN);
    if o.distances.is_none() {
        let Some(file) = &o.out else {
            return Err(refuse(p, &[b"A target value path must be supplied"]));
        };
        let annotation = matches!(o.field, Some((Field::Annotation, _)));
        to = match o.out_format.as_deref() {
            Some(b"paint" | b"w") => To::Paint,
            Some(b"curv") => To::Curvature,
            _ if o.surface_out || annotation || o.patch.is_some() => to,
            _ => To::Volume(kind_of(p, &o.out_format, file)?),
        };
    }
    if (o.surface_out || o.distances.is_some()) && !o.positions() {
        let text = b"ERROR: must use --sval-xyz or --sval-tal-xyz with --tval-xyz";
        return Err(refuse(p, &[text]));
    }
    for (what, end) in [("Source", &o.source), ("Target", &o.target)] {
        if end.named {
            let text = format!("{what} registration surface changed to ");
            say(p, &[text.as_bytes(), &end.sphere]);
        }
    }
    if o.source.hemisphere.is_none() {
        return Err(refuse(p, &[b"ERROR: no hemifield specified"]));
    }
    if o.target.hemisphere.is_none() {
        if told(p, &FS_1913, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        return Err(refuse(p, &[b"ERROR: no target hemifield specified"]));
    }
    for (what, end) in [("out", &o.target), ("in", &o.source)] {
        if end.fwhm > 0.0 && end.passes > 0 {
            let text = format!("ERROR: cannot specify --fwhm-{what} and --nsmooth-{what}");
            return Err(refuse(p, &[text.as_bytes()]));
        }
    }
    if o.normalize && !o.noise {
        p.put_out(b"WARNING: variance normalization turned on but not synthesizing\n");
    }
    if o.cortex {
        for end in [&mut o.source, &mut o.target] {
            let side = end.hemisphere.as_deref().unwrap_or_default();
            end.label = Some([side, b".cortex.label"].concat());
        }
    }
    if o.distances.is_some() && o.registration.is_none() && o.out.is_none() {
        let corrected = "an error: --rms needs a registration";
        if !told(p, &FS_1924, "FreeSurfer's messages", corrected) {
            let text = b"ERROR: --rms needs a registration of the positions (--reg, --reg-inv or --reg-inv-lrrev)";
            return Err(fail(p, &[text]));
        }
    }
    Ok(Kinds { from, to })
}
