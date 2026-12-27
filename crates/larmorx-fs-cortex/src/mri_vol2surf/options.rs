// SPDX-License-Identifier: Apache-2.0
//! `mri_vol2surf`'s command line (spec §1): the options, what they set, what they refuse at once.

use larmorx_core::cscan::{sscanf_f32, sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1981, FS_1985, FS_1986, FS_2355, FS_2356};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::format::ftype;
use larmorx_fs_core::mri::Lta;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::{Process, Stop};

use super::alone;
use crate::speech::{CRASHED, told};

const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");
const VERSION: &[u8] = b"8.2.0\n";

/// A name, or none given.
pub(crate) type Name = Option<Vec<u8>>;

/// How the volume is read at a point, by FreeSurfer's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Interpolation {
    Nearest = 0,
    Trilinear = 1,
    Sinc = 2,
    Cubic = 5,
}

impl Interpolation {
    /// By a name's first letters.
    pub fn of(name: &[u8]) -> Option<Interpolation> {
        let begins = |full: &[u8]| name.len() >= 3 && name[..3].eq_ignore_ascii_case(&full[..3]);
        match name {
            _ if begins(b"nearest") => Some(Interpolation::Nearest),
            _ if begins(b"trilinear") || begins(b"tli") => Some(Interpolation::Trilinear),
            _ if begins(b"sinc") => Some(Interpolation::Sinc),
            _ if begins(b"cubic") => Some(Interpolation::Cubic),
            _ => None,
        }
    }
}

/// Points along the normal: the first, the last and the step between them, as parts of the thickness or in millimetres.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Along {
    pub from: f32,
    pub to: f32,
    pub step: f32,
    /// Millimetres.
    pub distance: bool,
    /// The largest value instead of the mean.
    pub largest: bool,
}

pub(crate) struct Options {
    pub debug: bool,
    pub volume: Name,
    pub volume_format: Name,
    pub register: Name,
    pub from_header: Name,
    pub reference: Vec<u8>,
    pub old_register: bool,
    pub warp: Name,
    pub turn: Option<[f64; 3]>,
    pub shift: Option<[f64; 3]>,
    pub subject: Name,
    pub hemisphere: Name,
    pub surface: Vec<u8>,
    pub thickness: Vec<u8>,
    pub along: Along,
    /// The value shown for the point or, for several, FreeSurfer's 0.5.
    pub shown: f32,
    /// `--projopt`.
    pub fractions: Name,
    pub interpolation: Vec<u8>,
    pub float2int: Option<Vec<u8>>,
    pub fix: bool,
    pub new_way: bool,
    pub shift_map: Name,
    pub shift_axis: i32,
    /// `--vsm-reg`, read where it is given.
    pub shift_reg: Option<Lta>,
    pub fwhm: f32,
    pub surface_fwhm: f64,
    pub target: Name,
    pub order: i32,
    pub sphere: Vec<u8>,
    pub both_ways: bool,
    pub table: bool,
    pub cortex: bool,
    pub mask: Name,
    pub frame: i32,
    pub frame_given: bool,
    pub scale: Option<f64>,
    pub out: Name,
    pub out_format: Name,
    pub default_format: Name,
    pub reshape: bool,
    pub blocks: bool,
    pub slices: i32,
    pub slices_near: i32,
    pub hits: Name,
    pub hits_format: Name,
    pub count: Name,
    pub source_hits: Name,
    pub target_hits: Name,
    /// `--srcsynth`: noise from this seed.
    pub noise: bool,
    pub seed: i64,
    pub numbers: bool,
    pub seed_file: Name,
    pub threshold: f64,
    pub vertex: Option<i32>,
}

impl Options {
    fn new() -> Options {
        Options {
            debug: false,
            volume: None,
            volume_format: None,
            register: None,
            from_header: None,
            reference: b"orig.mgz".to_vec(),
            old_register: false,
            warp: None,
            turn: None,
            shift: None,
            subject: None,
            hemisphere: None,
            surface: b"white".to_vec(),
            thickness: b"thickness".to_vec(),
            along: Along {
                from: 0.0,
                to: 0.0,
                step: 1.0,
                distance: false,
                largest: false,
            },
            shown: 0.0,
            fractions: None,
            interpolation: b"nearest".to_vec(),
            float2int: None,
            fix: false,
            new_way: false,
            shift_map: None,
            shift_axis: 2,
            shift_reg: None,
            fwhm: 0.0,
            surface_fwhm: 0.0,
            target: None,
            order: -1,
            sphere: b"sphere.reg".to_vec(),
            both_ways: true,
            table: true,
            cortex: false,
            mask: None,
            frame: 0,
            frame_given: false,
            scale: None,
            out: None,
            out_format: None,
            default_format: None,
            reshape: false,
            blocks: false,
            slices: 0,
            slices_near: 20,
            hits: None,
            hits_format: None,
            count: None,
            source_hits: None,
            target_hits: None,
            noise: false,
            seed: -1,
            numbers: false,
            seed_file: None,
            threshold: 1e-3,
            vertex: None,
        }
    }
}

/// The vertices of the icosahedra FreeSurfer has, by their order.
pub(crate) fn icosahedron(order: i32) -> Option<usize> {
    (0..=7)
        .contains(&order)
        .then(|| 10 * 4usize.pow(order as u32) + 2)
}

/// The options that count in any case, and how many values they need.
const ANY_CASE: &[(&[u8], usize)] = &[
    (b"--help", 0),
    (b"--version", 0),
    (b"--debug", 0),
    (b"--inflated", 0),
    (b"--ref", 0),
    (b"--fixtkreg", 0),
    (b"--nofixtkreg", 0),
    (b"--hash", 0),
    (b"--usehash", 0),
    (b"--nohash", 0),
    (b"--dontusehash", 0),
    (b"--reshape", 0),
    (b"--noreshape", 0),
    (b"--no-reshape", 0),
    (b"--reshape3d", 0),
    (b"--vg-thresh", 1),
    (b"--v", 0),
];

const AS_WRITTEN: &[(&[u8], usize)] = &[
    (b"--mov", 1),
    (b"--src", 1),
    (b"--srcvol", 1),
    (b"--src_type", 1),
    (b"--srcvol_type", 1),
    (b"--srcfmt", 1),
    (b"--reg", 1),
    (b"--srcreg", 1),
    (b"--regheader", 1),
    (b"--mni152reg", 0),
    (b"--rot", 3),
    (b"--trans", 3),
    (b"--srcsubject", 1),
    (b"--hemi", 1),
    (b"--surf", 1),
    (b"--projfrac", 1),
    (b"--projdist", 1),
    (b"--projfrac-avg", 3),
    (b"--projfrac-int", 3),
    (b"--projfrac-max", 3),
    (b"--projdist-avg", 3),
    (b"--projdist-int", 3),
    (b"--projdist-max", 3),
    (b"--thickness", 1),
    (b"--projopt", 1),
    (b"--interp", 1),
    (b"--float2int", 1),
    (b"--use-new", 0),
    (b"--vsm", 1),
    (b"--vsm-pedir", 1),
    (b"--vsm-reg", 1),
    (b"--fwhm", 1),
    (b"--surf-fwhm", 1),
    (b"--trgsubject", 1),
    (b"--icoorder", 1),
    (b"--surfreg", 1),
    (b"--mapmethod", 1),
    (b"--cortex", 0),
    (b"--mask", 1),
    (b"--frame", 1),
    (b"--scale", 1),
    (b"--o", 1),
    (b"--out", 1),
    (b"--out_type", 1),
    (b"--ofmt", 1),
    (b"--default_type", 1),
    (b"--rf", 1),
    (b"--rft", 1),
    (b"--srchit", 1),
    (b"--srchitvol", 1),
    (b"--srchit_type", 1),
    (b"--srchitvol_type", 1),
    (b"--srchitfmt", 1),
    (b"--nvox", 1),
    (b"--srchits", 1),
    (b"--trghits", 1),
    (b"--srcsynth", 1),
    (b"--srcsynth-index", 0),
    (b"--seedfile", 1),
    (b"--copy-ctab", 0),
    (b"--sd", 1),
    (b"--srcoldreg", 0),
    (b"--srcwarp", 1),
    (b"--v2slabel", 0),
    (b"--profile", 0),
    (b"--vol2surf", 0),
    (b"--norm-pointset", 0),
    (b"--closest-vertex", 0),
];

/// The command line's options, or the end of the program: its own, or that of a program of its own (§5).
pub(crate) fn parse(p: &mut Process, argv: &[Vec<u8>]) -> Result<Options, Stop> {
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
    let mut rest = &words[..];
    while let Some((word, after)) = rest.split_first() {
        if o.debug {
            p.put_out(&[format!("{} ", rest.len()).as_bytes(), word, b"\n"].concat());
        }
        let taken = option(p, &mut o, word, after)?;
        rest = &after[taken.min(after.len())..];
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

fn single(to: &mut f32, word: &[u8]) {
    if let Some(v) = sscanf_f32(word) {
        *to = v;
    }
}

fn whole(to: &mut i32, word: &[u8]) {
    if let Some(v) = sscanf_i32(word) {
        *to = v;
    }
}

fn three(words: &[Vec<u8>]) -> [f64; 3] {
    std::array::from_fn(|k| sscanf_f64(&words[k]).unwrap_or(0.0))
}

/// Whether a word after an option belongs to it.
pub(super) fn belongs(after: &[Vec<u8>]) -> bool {
    after.first().is_some_and(|w| !w.starts_with(b"--"))
}

/// An option FreeSurfer reads without looking whether its value is there (FS-1986).
fn lacks(p: &mut Process, word: &[u8], after: &[Vec<u8>], n: usize) -> Result<(), Stop> {
    if after.len() >= n {
        return Ok(());
    }
    if told(p, &FS_1986, "FreeSurfer's crash", "an error") {
        return Err(CRASHED);
    }
    Err(missing(p, word, n))
}

/// Whether the points are distances, once another option of points came: the last one's kind (FreeSurfer: a distance once it was
/// ever asked for, and the largest value likewise).
fn kind_of_points(p: &mut Process, o: &mut Options, distance: bool, largest: bool) {
    let before = o.along;
    o.along.distance = distance;
    o.along.largest = largest;
    if (before.distance && !distance) || (before.largest && !largest) {
        let kept = told(
            p,
            &FS_2355,
            "the points' first kind",
            "the kind of the last option",
        );
        o.along.distance = distance || kept && before.distance;
        o.along.largest = largest || kept && before.largest;
    }
}

/// One option: how many of the words after it it takes.
fn option(p: &mut Process, o: &mut Options, word: &[u8], after: &[Vec<u8>]) -> Result<usize, Stop> {
    let lower = word.to_ascii_lowercase();
    let known =
        |list: &[(&'static [u8], usize)], w: &[u8]| list.iter().copied().find(|(n, _)| *n == w);
    let Some((name, takes)) = known(ANY_CASE, &lower).or_else(|| known(AS_WRITTEN, word)) else {
        return Err(unknown(p, word));
    };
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
        b"--debug" => o.debug = true,
        b"--mov" | b"--src" | b"--srcvol" => o.volume = first(),
        b"--src_type" | b"--srcvol_type" | b"--srcfmt" => o.volume_format = first(),
        b"--reg" | b"--srcreg" => o.register = first(),
        b"--regheader" => o.from_header = first(),
        b"--ref" => {
            lacks(p, word, after, 1)?;
            o.reference.clone_from(&after[0]);
            return Ok(1);
        }
        b"--mni152reg" => {
            let home = p.env.get("FREESURFER_HOME").unwrap_or(b"(null)").to_vec();
            o.register = Some([&home[..], b"/average/mni152.register.dat"].concat());
        }
        b"--rot" => o.turn = Some(three(v)),
        b"--trans" => o.shift = Some(three(v)),
        b"--srcsubject" => o.subject = first(),
        b"--hemi" => o.hemisphere = first(),
        b"--surf" => {
            if v[0] == b"inflated" {
                p.put_out(
                    b"ERROR: you have chosen the inflated surface.\nThis is most likely not what you want to do.\nIf you really want to use the inflated surface,\nre-run this program with --inflated instead of\n--surf inflated.\n",
                );
                return Err(Stop::Exit(1));
            }
            o.surface.clone_from(&v[0]);
        }
        b"--inflated" => o.surface = b"inflated".to_vec(),
        b"--projfrac" | b"--projdist" => {
            kind_of_points(p, o, name == b"--projdist", false);
            single(&mut o.shown, &v[0]);
            (o.along.from, o.along.to, o.along.step) = (o.shown, o.shown, 1.0);
        }
        b"--projfrac-avg" | b"--projfrac-int" | b"--projfrac-max" | b"--projdist-avg"
        | b"--projdist-int" | b"--projdist-max" => {
            kind_of_points(
                p,
                o,
                name.starts_with(b"--projdist"),
                name.ends_with(b"-max"),
            );
            single(&mut o.along.from, &v[0]);
            single(&mut o.along.to, &v[1]);
            single(&mut o.along.step, &v[2]);
            o.shown = 0.5;
            let (step, most) = (o.along.step, o.along.to);
            if name.ends_with(b"-max") && step > most {
                let [a, b] = [step, most].map(|v| sprintf_f64(b"%g", f64::from(v)));
                let text: [&[u8]; 5] = [
                    b"\nINFO: Delta=",
                    &a,
                    b" > Max=",
                    &b,
                    b", may be ok, maybe not\n\n",
                ];
                p.put_out(&text.concat());
            }
        }
        b"--thickness" => o.thickness.clone_from(&v[0]),
        b"--projopt" => o.fractions = first(),
        b"--interp" => {
            if Interpolation::of(&v[0]).is_none() {
                let text = [
                    b"ERROR: interpmethod = ",
                    &v[0][..],
                    b"\n  must be either nearest or trilinear \n",
                ];
                p.put_err(&text.concat());
                return Err(Stop::Exit(1));
            }
            o.interpolation.clone_from(&v[0]);
        }
        b"--float2int" => {
            if !matches!(&v[0][..], b"round" | b"floor" | b"tkreg") {
                let text = [
                    b"ERROR: float2int = ",
                    &v[0][..],
                    b"\n  must be either round, floor, or tkreg\n",
                ];
                p.put_err(&text.concat());
                return Err(Stop::Exit(1));
            }
            o.float2int = first();
        }
        b"--fixtkreg" => o.fix = true,
        b"--nofixtkreg" => o.fix = false,
        b"--use-new" => o.new_way = true,
        b"--vsm" => {
            o.shift_map = first();
            o.new_way = true;
            if belongs(&after[1..]) {
                whole(&mut o.shift_axis, &after[1]);
                return Ok(2);
            }
        }
        b"--vsm-pedir" => whole(&mut o.shift_axis, &v[0]),
        b"--vsm-reg" => {
            let read = p.lta_read_ex(&v[0], &mut FileSystem)?;
            o.shift_reg = Some(read.ok_or(Stop::Exit(1))?);
        }
        b"--fwhm" => single(&mut o.fwhm, &v[0]),
        b"--surf-fwhm" => o.surface_fwhm = sscanf_f64(&v[0]).unwrap_or(o.surface_fwhm),
        b"--trgsubject" => o.target = first(),
        b"--icoorder" => {
            whole(&mut o.order, &v[0]);
            let n = icosahedron(o.order);
            let count = n.map_or(-1, |n| n as i64);
            let order = o.order;
            if n.is_none() {
                let text = format!("ERROR: IcoOrder = {order} is out of range (0-7)\n");
                p.put_err(text.as_bytes());
            }
            p.put_out(format!("IcoOrder = {order}, nIcoVtxs = {count}\n").as_bytes());
        }
        b"--surfreg" => o.sphere.clone_from(&v[0]),
        b"--mapmethod" => {
            if !matches!(&v[0][..], b"nnfr" | b"nnf") {
                p.put_err(b"ERROR: mapmethod must be nnfr or nnf\n");
                return Err(Stop::Exit(1));
            }
            o.both_ways = v[0] == b"nnfr";
        }
        b"--hash" | b"--usehash" => o.table = true,
        b"--nohash" | b"--dontusehash" => o.table = false,
        b"--cortex" => o.cortex = true,
        b"--mask" => {
            o.mask = first();
            p.put_out(&[b"masking output with label ", &v[0][..], b"\n"].concat());
        }
        b"--frame" => {
            whole(&mut o.frame, &v[0]);
            o.frame_given |= sscanf_i32(&v[0]).is_some();
        }
        b"--scale" => {
            let to = sscanf_f64(&v[0]).or(o.scale).unwrap_or(0.0);
            if to == 0.0 {
                p.put_out(b"ERROR: scale = 0\n");
                return Err(Stop::Exit(1));
            }
            o.scale = Some(to);
        }
        b"--o" | b"--out" => o.out = first(),
        b"--out_type" | b"--ofmt" => o.out_format = first(),
        b"--default_type" => o.default_format = first(),
        b"--reshape" => o.reshape = true,
        b"--noreshape" | b"--no-reshape" => o.reshape = false,
        b"--reshape3d" => o.blocks = true,
        b"--rf" => {
            whole(&mut o.slices, &v[0]);
            o.reshape = true;
        }
        b"--rft" => {
            whole(&mut o.slices_near, &v[0]);
            o.reshape = true;
        }
        b"--srchit" | b"--srchitvol" => o.hits = first(),
        b"--srchit_type" | b"--srchitvol_type" | b"--srchitfmt" => o.hits_format = first(),
        b"--nvox" => o.count = first(),
        b"--srchits" => o.source_hits = first(),
        b"--trghits" => o.target_hits = first(),
        b"--srcsynth" => {
            let mut seed = o.seed as i32;
            whole(&mut seed, &v[0]);
            (o.noise, o.seed) = (true, i64::from(seed));
        }
        b"--srcsynth-index" => {
            o.numbers = true;
            o.interpolation = b"nearest".to_vec();
        }
        b"--seedfile" => o.seed_file = first(),
        b"--copy-ctab" => p.env.set(b"FS_COPY_HEADER_CTAB", b"1"),
        b"--sd" => p.env.set(b"SUBJECTS_DIR", &v[0]),
        b"--srcoldreg" => o.old_register = true,
        b"--srcwarp" => o.warp = first(),
        b"--vg-thresh" => o.threshold = sscanf_f64(&v[0]).unwrap_or(o.threshold),
        b"--v" => {
            lacks(p, word, after, 1)?;
            o.vertex = sscanf_i32(&after[0]).or(o.vertex);
            return Ok(1);
        }
        _ => return Err(alone::run(p, o, name, after)),
    }
    Ok(takes)
}

/// The points along the normal as the sampling takes them, each the one before and the step in `float` (FS-1985: a step that does
/// not lead on, a first point above the last).
pub(crate) fn points(p: &mut Process, a: &Along) -> Result<Vec<f32>, Stop> {
    let refuse = |p: &mut Process| {
        p.put_err(b"ERROR: the points along the normal: the first must not be above the last, the step above 0\n");
        Err(Stop::Exit(1))
    };
    if a.from > a.to || a.from.is_nan() || a.to.is_nan() {
        return match told(p, &FS_1985, "FreeSurfer's crash", "an error") {
            true => Err(CRASHED),
            false => refuse(p),
        };
    }
    let mut to = Vec::new();
    let mut at = a.from;
    while at <= a.to {
        to.push(at);
        let next = at + a.step;
        // (a step lost in the rounding leads nowhere either)
        if next.partial_cmp(&at) != Some(std::cmp::Ordering::Greater) {
            p.note(&FS_1985, "an error: the step does not lead on");
            return refuse(p);
        }
        at = next;
    }
    // (the sum passed the end by its rounding alone: the last point is the end of the range)
    if to.len() > 1
        && f64::from(at - a.to) < 1e-3 * f64::from(a.step)
        && !told(p, &FS_2356, "without the last point", "with the last point")
    {
        to.push(a.to);
    }
    Ok(to)
}

/// What `--use-new` takes the points for (FS-1981): `reproduce`, the other kind.
pub(crate) fn mistaken(p: &mut Process, o: &Options) -> bool {
    if !o.new_way || o.along.from == 0.0 && o.along.to == 0.0 {
        return false;
    }
    let kinds = ["millimetres", "parts of the thickness"];
    let is = kinds[usize::from(!o.along.distance)];
    let taken = kinds[usize::from(o.along.distance)];
    let reproduced = format!("{is} taken for {taken}");
    told(p, &FS_1981, &reproduced, &format!("{is} as given"))
}

/// The number of a format: of its name, else of the file's.
pub(crate) fn format_of(p: &mut Process, format: &Name, file: &[u8]) -> i32 {
    let by_name = format.as_ref().map(|f| p.string_to_type(f));
    match by_name {
        Some(k) if k != ftype::UNKNOWN => k,
        _ => p.mri_identify(file),
    }
}
