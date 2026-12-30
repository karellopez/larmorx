// SPDX-License-Identifier: Apache-2.0
//! `mri_segstats`' command line (`specs/mri_segstats.md` §1).

use larmorx_core::cscan::{sscanf_f32, sscanf_f64, sscanf_i32, strtol10};
use larmorx_core::defects::{FS_1103, FS_1104, FS_1105, FS_1107, FS_1108, FS_1109, FS_1110};
use larmorx_fs_core::clib::{atoi, strerror};
use larmorx_fs_core::cmdargs::is_single_dash;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::strings::count_items_in_string;
use larmorx_fs_core::{Process, Stop};

use super::{CRASHED, HELP, alone, noted};
use crate::input::contents;

/// FreeSurfer's lists hold this many entries.
const ROOM: usize = 1000;

/// A list as FreeSurfer keeps it: places that hold a value from before, and how many are in use.
#[derive(Debug, Default)]
pub struct Places<T> {
    all: Vec<T>,
    used: usize,
}

impl<T: Copy + Default> Places<T> {
    /// The entries in use.
    pub fn get(&self) -> &[T] {
        &self.all[..self.used]
    }

    /// The next place's value, 0 where nothing was put yet.
    fn next(&mut self) -> &mut T {
        if self.all.len() == self.used {
            self.all.push(T::default());
        }
        self.used += 1;
        &mut self.all[self.used - 1]
    }

    fn use_only(&mut self, n: usize) {
        self.all.resize(self.all.len().max(n), T::default());
        self.used = n;
    }
}

/// What the segmentation is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Volume(Vec<u8>),
    /// 1 everywhere, on the input's grid.
    Input,
}

#[derive(Debug, Default)]
pub struct Options {
    pub debug: bool,
    pub do_not_count: bool,
    pub empty: bool,
    pub old_table: bool,
    pub no_cache: bool,
    pub summary: Option<Vec<u8>>,
    pub table: Option<Vec<u8>>,
    /// `--sumwf`: the waveforms are sums.
    pub sums: bool,
    pub means: Option<Vec<u8>>,
    pub waves: Option<Vec<u8>>,
    pub colours_out: Option<Vec<u8>>,
    pub seg: Option<Vec<u8>>,
    pub from_input: bool,
    /// `--annot`, `--slabel`: a parcellation or a label of a hemisphere of the subject.
    pub annotation: Option<Vec<u8>>,
    pub label: Option<Vec<u8>>,
    pub hemisphere: Vec<u8>,
    /// What is added to a parcellation's numbers.
    pub base: Option<i32>,
    /// The least value of a label's points.
    pub least: Option<f64>,
    pub input: Option<Vec<u8>>,
    pub partial: Option<Vec<u8>>,
    pub mask: Option<Vec<u8>>,
    pub brain_mask: Option<Vec<u8>>,
    pub colours: Option<Vec<u8>>,
    /// The file of the parcellation's own colours, for as long as the program runs.
    pub temporary: Option<super::on_surface::Temporary>,
    pub atlas: Option<Vec<u8>>,
    pub frame: i32,
    pub subject: Option<Vec<u8>>,
    pub talairach: Option<Vec<u8>>,
    pub intensity: Option<Vec<u8>>,
    pub units: Option<Vec<u8>>,
    pub mask_sign: Option<Vec<u8>>,
    pub mask_threshold: Option<f32>,
    pub mask_invert: bool,
    pub mask_frame: i32,
    pub mask_erode: i32,
    pub robust: bool,
    pub percent: Option<f32>,
    pub erode: i32,
    pub surface: Option<Vec<u8>>,
    pub no_border: bool,
    pub snr: bool,
    pub absolute: bool,
    pub square: bool,
    pub root: bool,
    pub accumulate: bool,
    pub remove_mean: bool,
    pub norm_mean: Option<f64>,
    pub etiv: bool,
    pub etiv_only: bool,
    pub old_etiv_only: bool,
    /// The segmented volume: the number of `--stiv`.
    pub stiv: Option<f64>,
    pub brain_volume: bool,
    pub grey: bool,
    pub above_tentorium: bool,
    pub total_grey: bool,
    pub cortex: bool,
    pub white: bool,
    pub euler: bool,
    pub factor: Option<f64>,
    pub registration: Option<Matrix>,
    pub by_header: bool,
    pub ids: Places<i32>,
    pub excluded: Places<i32>,
    pub cortex_and_white_excluded: bool,
    pub voxel: Option<[i32; 3]>,
    pub replace: Places<(i32, i32)>,
}

impl Options {
    pub fn source(&self) -> Option<Source> {
        match &self.seg {
            Some(name) => Some(Source::Volume(name.clone())),
            None => self.from_input.then_some(Source::Input),
        }
    }

    /// One label more that is not reported.
    pub fn exclude(&mut self, id: i32) {
        *self.excluded.next() = id;
    }

    pub fn of_surface(&self) -> bool {
        self.annotation.is_some() || self.label.is_some()
    }

    pub fn averages(&self) -> bool {
        self.table.is_some() || self.means.is_some() || self.waves.is_some()
    }

    /// Whether the brain's volumes are asked for.
    pub fn brain(&self) -> bool {
        self.white || self.cortex || self.above_tentorium || self.brain_volume || self.grey
    }
}

/// The options that FreeSurfer compares without case; the others must be written as they are.
const ANY_CASE: &[&[u8]] = &[
    b"--help",
    b"--usage",
    b"-h",
    b"-u",
    b"--version",
    b"--debug",
    b"--newprint",
    b"--no-newprint",
    b"--dontrun",
    b"--nonempty",
    b"--non-empty",
    b"--empty",
    b"--no-cached",
    b"--robust",
    b"--maskinvert",
    b"--gtm-default-seg-merge",
    b"--gtm-default-seg-merge-choroid",
    b"--replace",
    b"--seed",
];

/// The options that take values, and how many.
const VALUES: &[(&[u8], usize)] = &[
    (b"--sum", 1),
    (b"--o", 1),
    (b"--avgwf", 1),
    (b"--sumwf", 1),
    (b"--sfavg", 1),
    (b"--avgwfvol", 1),
    (b"--ctab-out", 1),
    (b"--seg", 1),
    (b"--in", 1),
    (b"--i", 1),
    (b"--pv", 1),
    (b"--mask", 1),
    (b"--brainmask", 1),
    (b"--ctab", 1),
    (b"--ctab-gca", 1),
    (b"--frame", 1),
    (b"--subject", 1),
    (b"--sd", 1),
    (b"--talxfm", 1),
    (b"--in-intensity-name", 1),
    (b"--in-intensity-units", 1),
    (b"--masksign", 1),
    (b"--maskthresh", 1),
    (b"--maskframe", 1),
    (b"--maskerode", 1),
    (b"--robust", 1),
    (b"--seg-erode", 1),
    (b"--segbase", 1),
    (b"--surf", 1),
    (b"--label-thresh", 1),
    (b"--synth", 1),
    (b"--avgwf-norm-mean", 1),
    (b"--stiv", 1),
    (b"--seed", 1),
    (b"--mul", 1),
    (b"--div", 1),
    (b"--reg", 1),
    (b"--replace", 2),
    (b"--replace-file", 1),
    (b"--sum-in", 1),
    (b"--slabel", 3),
    (b"--qa-stats", 2),
];

/// The labels `--gtm-default-seg-merge` merges, and into which.
const MERGED: &[(&[i32], i32)] = &[
    (&[4, 5, 14, 15, 72, 43, 44], 24),
    (&[251, 252, 253, 254, 255], 192),
    (&[1000, 2000, 85, 30, 62, 80], 0),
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
        let name = if ANY_CASE.contains(&&lower[..]) {
            &lower
        } else {
            option
        };
        let count = VALUES.iter().find(|v| v.0 == &name[..]).map_or(0, |v| v.1);
        if after.len() < count {
            return Err(p.cmd_arg_n_err(option, count as i32));
        }
        // the arguments up to the next option
        let list = after.iter().take_while(|a| !a.starts_with(b"--")).count();
        let taken = match &name[..] {
            b"--id" | b"--excludeid" | b"--exclude" => {
                if after.is_empty() {
                    return Err(p.cmd_arg_n_err(option, 1));
                }
                list
            }
            b"--annot" | b"--xfm2etiv" => {
                let needs = if name == b"--annot" { 3 } else { 2 };
                if after.len() < needs {
                    noted(p, &FS_1105, &format!("{needs} arguments"), "1 argument");
                    let said = if p.mode().fix() { needs } else { 1 };
                    return Err(p.cmd_arg_n_err(option, said as i32));
                }
                needs
            }
            b"--vox" => {
                if !after.is_empty() && after.len() < 3 {
                    p.note(&FS_1104, "an error");
                    if p.mode().reproduce() {
                        return Err(CRASHED);
                    }
                }
                if after.len() < 3 {
                    return Err(p.cmd_arg_n_err(option, 3));
                }
                3
            }
            b"--rescale-by-seg" => {
                if after.len() < 5 {
                    return Err(p.cmd_arg_n_err(option, 5));
                }
                4 + after[4..]
                    .iter()
                    .take_while(|a| !a.starts_with(b"--"))
                    .count()
            }
            _ => count,
        };
        let (values, left) = after.split_at(taken);
        rest = left;
        if !set(p, &mut o, name, values)? {
            p.put_err(&[b"ERROR: Option ", &option[..], b" unknown\n"].concat());
            if is_single_dash(option) {
                p.put_err(&[b"       Did you really mean -", &option[..], b" ?\n"].concat());
            }
            return Err(Stop::Exit(255));
        }
    }
    Ok(o)
}

/// One option: whether it is one.
fn set(p: &mut Process, o: &mut Options, name: &[u8], values: &[Vec<u8>]) -> Result<bool, Stop> {
    let text = || values.first().cloned();
    let int = |before: i32| sscanf_i32(&values[0]).unwrap_or(before);
    match name {
        b"--help" | b"--usage" | b"-h" | b"-u" => {
            p.put_out(HELP);
            return Err(Stop::Exit(1));
        }
        b"--version" => {
            p.put_out(b"8.2.0\n");
            return Err(Stop::Exit(1));
        }
        b"--debug" => o.debug = true,
        b"--dontrun" => o.do_not_count = true,
        b"--nonempty" | b"--non-empty" => o.empty = false,
        b"--empty" => o.empty = true,
        b"--no-cached" => o.no_cache = true,
        b"--newprint" => o.old_table = false,
        b"--no-newprint" => o.old_table = true,
        b"--snr" => o.snr = true,
        b"--abs" => o.absolute = true,
        b"--sqr" => o.square = true,
        b"--sqrt" => o.root = true,
        b"--acc" | b"--accumulate" => o.accumulate = true,
        b"--segborder" => o.no_border = false,
        b"--no-segborder" => o.no_border = true,
        b"--etiv" => o.etiv = true,
        b"--etiv-only" => o.etiv_only = true,
        b"--old-etiv-only" => o.old_etiv_only = true,
        b"--brain-vol-from-seg" => o.brain_volume = true,
        b"--subcortgray" => o.grey = true,
        b"--supratent" => o.above_tentorium = true,
        b"--totalgray" => o.total_grey = true,
        b"--surf-ctx-vol" => o.cortex = true,
        b"--surf-wm-vol" => o.white = true,
        b"--euler" => o.euler = true,
        b"--no-global-stats" => {
            (o.white, o.cortex, o.above_tentorium) = (false, false, false);
            (o.brain_volume, o.grey, o.total_grey, o.euler) = (false, false, false, false);
        }
        b"--regheader" => o.by_header = true,
        b"--maskinvert" => o.mask_invert = true,
        b"--avgwf-remove-mean" => o.remove_mean = true,
        b"--seg-from-input" => {
            o.from_input = true;
            o.ids.use_only(1);
            o.ids.all[0] = 1;
        }
        b"--excl-ctxgmwm" => {
            o.cortex_and_white_excluded = true;
            for id in [2, 3, 41, 42] {
                *o.excluded.next() = id;
            }
        }
        b"--ctab-default" => {
            let table = crate::of_freesurfer::file(p, "FreeSurferColorLUT.txt");
            let table = table.unwrap_or_else(|| b"(null)/FreeSurferColorLUT.txt".to_vec());
            p.put_out(&[b"Using defalt ctab ", &table[..], b"\n"].concat());
            o.colours = Some(table);
        }
        b"--sum" | b"--o" => o.summary = text(),
        b"--avgwf" => o.table = text(),
        b"--sumwf" => (o.table, o.sums) = (text(), true),
        b"--sfavg" => o.means = text(),
        b"--avgwfvol" => o.waves = text(),
        b"--ctab-out" => o.colours_out = text(),
        b"--seg" => o.seg = text(),
        b"--in" | b"--i" => o.input = text(),
        b"--pv" => o.partial = text(),
        b"--mask" => o.mask = text(),
        b"--brainmask" => o.brain_mask = text(),
        b"--ctab" => o.colours = text(),
        b"--ctab-gca" => o.atlas = text(),
        b"--frame" => o.frame = int(o.frame),
        b"--subject" => o.subject = text(),
        b"--sd" => p.env.set(b"SUBJECTS_DIR", &values[0]),
        b"--talxfm" => o.talairach = text(),
        b"--in-intensity-name" => o.intensity = text(),
        b"--in-intensity-units" => o.units = text(),
        b"--masksign" => {
            let sign = values[0]
                .get(..3)
                .unwrap_or(&values[0])
                .to_ascii_lowercase();
            if !matches!(&sign[..], b"abs" | b"pos" | b"neg") {
                let head = b"ERROR: mask sign = ";
                p.put_err(&[head, &values[0][..], b", must be abs, pos, or neg\n"].concat());
                return Err(Stop::Exit(1));
            }
            o.mask_sign = text();
        }
        b"--maskthresh" => o.mask_threshold = sscanf_f32(&values[0]).or(o.mask_threshold),
        b"--maskframe" => o.mask_frame = int(o.mask_frame),
        b"--maskerode" => o.mask_erode = int(o.mask_erode),
        b"--robust" => {
            o.robust = true;
            o.percent = sscanf_f32(&values[0]).or(o.percent);
        }
        b"--seg-erode" => o.erode = int(o.erode),
        b"--segbase" => o.base = sscanf_i32(&values[0]).or(o.base),
        b"--label-thresh" => o.least = Some(sscanf_f64(&values[0]).or(o.least).unwrap_or(0.0)),
        b"--synth" => {}
        b"--surf" => o.surface = text(),
        b"--avgwf-norm-mean" => o.norm_mean = sscanf_f64(&values[0]).or(o.norm_mean),
        b"--stiv" => o.stiv = Some(segmented_volume(&values[0])),
        b"--seed" => {
            p.set_random_seed(strtol10(&values[0]).0);
            let line = "setting seed for random number genererator to";
            p.put_out(format!("{line} {}\n", atoi(&values[0])).as_bytes());
        }
        b"--mul" | b"--div" => {
            let v = number_or_end(p, name, &values[0])?;
            let factor = o.factor.unwrap_or(1.0);
            o.factor = Some(if name == b"--mul" {
                factor * v
            } else {
                factor / v
            });
        }
        b"--reg" => {
            let read = p.regio_read_registermat(&values[0])?;
            o.registration = Some(read.ok_or(Stop::Exit(1))?);
        }
        b"--id" => {
            for w in values {
                let place = o.ids.next();
                *place = sscanf_i32(w).unwrap_or(*place);
            }
            full(p, o.ids.used);
        }
        b"--excludeid" | b"--exclude" => {
            for w in values {
                *o.excluded.next() = sscanf_i32(w).unwrap_or(0);
            }
            full(p, o.excluded.used);
        }
        b"--vox" => {
            let old = o.voxel.unwrap_or_default();
            let read = |k: usize| sscanf_i32(&values[k]).unwrap_or(old[k]);
            o.voxel = Some([0, 1, 2].map(read));
        }
        b"--replace" => {
            let place = o.replace.next();
            let read = |k: usize, old: i32| sscanf_i32(&values[k]).unwrap_or(old);
            *place = (read(0, place.0), read(1, place.1));
            full(p, o.replace.used);
        }
        b"--replace-file" => replacements(p, &mut o.replace, &values[0])?,
        b"--gtm-default-seg-merge" | b"--gtm-default-seg-merge-choroid" => {
            for &(from, to) in MERGED {
                for &label in from {
                    *o.replace.next() = (label, to);
                }
            }
            if name.ends_with(b"choroid") {
                noted(
                    p,
                    &FS_1107,
                    "labels 62 and 80 merged",
                    "labels 62 and 80 not merged",
                );
                if p.mode().reproduce() {
                    o.replace.used -= 2;
                }
            }
            full(p, o.replace.used);
        }
        b"--xfm2etiv" => return Err(alone::transform_to_etiv(p, &values[0], &values[1])),
        b"--rescale-by-seg" => return Err(alone::rescale(p, values)),
        b"--sum-in" => return Err(alone::summary_read(p, &values[0])),
        b"--qa-stats" => {
            return Err(alone::quality(p, &values[0], &values[1]).map_or_else(|s| s, Stop::Exit));
        }
        b"--annot" | b"--slabel" => {
            o.subject = text();
            o.hemisphere.clone_from(&values[1]);
            if name == b"--annot" {
                o.annotation = Some(values[2].clone());
            } else {
                o.label = Some(values[2].clone());
                noted(
                    p,
                    &FS_1110,
                    "the vertices outside the label left out",
                    "the vertices outside the label reported",
                );
                if !p.mode().reproduce() {
                    o.exclude(0);
                }
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// FS-1109: FreeSurfer's lists hold 1,000.
fn full(p: &mut Process, count: usize) {
    if count > ROOM {
        p.note(&FS_1109, "every entry kept");
    }
}

/// A number, or FS-1103's end of the program: FreeSurfer takes memory contents.
pub fn number_or_end(p: &mut Process, option: &[u8], word: &[u8]) -> Result<f64, Stop> {
    sscanf_f64(word).ok_or_else(|| no_number(p, option, word))
}

pub fn no_number(p: &mut Process, option: &[u8], word: &[u8]) -> Stop {
    let text = [
        b"mri_segstats: ",
        option,
        b": ",
        word,
        b" is not a number (FreeSurfer takes memory contents here)\n",
    ];
    p.put_err(&text.concat());
    p.note(&FS_1103, "an error");
    Stop::Exit(1)
}

/// `--stiv`: the first number of a file, or the argument's.
fn segmented_volume(word: &[u8]) -> f64 {
    sscanf_f64(contents(word).as_deref().unwrap_or(word)).unwrap_or(0.0)
}

/// A line of a file as C's `fgets` of `size` bytes gives them.
pub fn pieces(text: &[u8], size: usize) -> impl Iterator<Item = &[u8]> {
    let lines = text.split_inclusive(|&c| c == b'\n');
    lines.flat_map(move |line| line.chunks(size - 1))
}

/// §1.3: the replacements of a file (FS-1108: FreeSurfer counts those before it twice).
fn replacements(p: &mut Process, to: &mut Places<(i32, i32)>, name: &[u8]) -> Result<(), Stop> {
    let text = match contents(name) {
        Ok(text) => text,
        Err(errno) => {
            p.errno = errno;
            let after = format!(" {errno}\n{}\n", strerror(errno));
            p.put_out(&[b"ERROR: could not open ", name, after.as_bytes()].concat());
            return Err(Stop::Exit(1));
        }
    };
    let before = to.used;
    for (k, line) in pieces(&text, 1000).enumerate() {
        if line.starts_with(b"#") {
            continue;
        }
        let count = count_items_in_string(line);
        if count != 2 {
            let head = format!("ERROR: line {k} in ");
            let tail = format!(" has the wrong format (has {count} elements, expecting 2)\n");
            p.put_out(&[head.as_bytes(), name, tail.as_bytes()].concat());
            return Err(Stop::Exit(1));
        }
        let place = to.next();
        if let Some(from) = sscanf_i32(line) {
            place.0 = from;
            let word = line.iter().position(|c| !c.is_ascii_whitespace());
            let after = &line[word.unwrap_or(0)..];
            let end = number_end(after);
            place.1 = sscanf_i32(&after[end..]).unwrap_or(place.1);
        }
    }
    let mut read = to.used - before;
    if before > 0 {
        noted(
            p,
            &FS_1108,
            "each counted once",
            "those before it counted twice",
        );
        if p.mode().reproduce() {
            read = to.used;
        }
    }
    if read == 0 {
        let head = b"ERROR: could not find any replacement items in ";
        p.put_out(&[&head[..], name, b"\n"].concat());
        return Err(Stop::Exit(1));
    }
    let head = format!("Read in {read} replacement items from ");
    p.put_out(&[head.as_bytes(), name, b"\n"].concat());
    to.use_only(before + read);
    full(p, to.used);
    Ok(())
}

/// Where the whole number that a text starts with ends.
fn number_end(text: &[u8]) -> usize {
    let sign = usize::from(matches!(text.first(), Some(b'+' | b'-')));
    let digits = text[sign..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count();
    sign + digits
}

/// §1.4: what is wrong with the options.
pub fn check(o: &mut Options) -> Option<&'static str> {
    let only = o.etiv_only || o.old_etiv_only;
    if o.seg.is_none() && !only && !o.from_input && !o.of_surface() {
        return Some("must specify a segmentation volume");
    }
    if o.from_input && o.input.is_none() {
        return Some("must specify an input volume with --seg-from-input");
    }
    if o.summary.is_none() && o.table.is_none() && o.waves.is_none() && !only {
        return Some("must specify an output table file");
    }
    if o.averages() && o.input.is_none() {
        return Some("cannot do frame average without input volume");
    }
    if o.etiv && o.subject.is_none() {
        return Some("need subject with --etiv");
    }
    if o.above_tentorium && !o.cortex {
        return Some("need --surf-ctx-vol  with --supratent");
    }
    if o.colours.is_some() && o.atlas.is_some() {
        return Some("cannot specify ctab and gca");
    }
    if o.cortex && o.subject.is_none() {
        return Some("need --subject with --surf-ctx-vol");
    }
    if o.total_grey && !o.cortex {
        return Some("need --surf-ctx-vol with --totalgray");
    }
    if let Some(out) = &o.colours_out {
        match &o.colours {
            None => return Some("need an input ctab to create output ctab"),
            Some(colours) if colours == out => return Some("output ctab is the same as input"),
            Some(_) => {}
        }
    }
    o.mask_sign.get_or_insert(b"abs".to_vec());
    if o.euler && o.subject.is_none() {
        return Some("need subject with --euler");
    }
    None
}
