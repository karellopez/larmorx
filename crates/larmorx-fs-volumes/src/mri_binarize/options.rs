// SPDX-License-Identifier: Apache-2.0
//! `mri_binarize`'s command line (`specs/mri_binarize.md` §1): the options' table and what each
//! sets.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1023, FS_1026};
use larmorx_fs_core::cmdargs::is_single_dash;
use larmorx_fs_core::mri::ctab::ColorTable;
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::{Process, Stop};

use super::{HELP, alone, usage};

/// The values a voxel gets in the range and out of it, and everything else the options set.
#[derive(Debug)]
pub struct Options {
    pub debug: bool,
    pub verbose: bool,
    pub check_only: bool,
    pub input: Option<Vec<u8>>,
    pub output: Option<Vec<u8>>,
    pub surface: Option<Vec<u8>>,
    /// How many times its vertices are averaged with their neighbours; its faces turned over.
    pub surface_passes: i32,
    pub reverse: bool,
    pub merge: Option<Vec<u8>>,
    pub copy: Option<Vec<u8>>,
    pub mask: Option<Vec<u8>>,
    pub count: Option<Vec<u8>>,
    pub mask_threshold: f64,
    /// `--min`, `--max`, and `--rmin`, `--rmax` in means.
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub min_of_mean: Option<f64>,
    pub max_of_mean: Option<f64>,
    pub percent: Option<f64>,
    pub discovery_rate: Option<f64>,
    pub discovery_sign: i32,
    pub threads: Option<i32>,
    pub absolute: bool,
    pub negate: bool,
    pub columns: bool,
    pub bytes: bool,
    pub second_count: bool,
    pub zero_edges: bool,
    pub zero_slice_edges: bool,
    pub fill_holes: bool,
    pub remove_islands: bool,
    pub fix_topology: bool,
    pub erode_edges: bool,
    /// Whether values are matched, and which.
    pub matching: bool,
    pub matches: Vec<i32>,
    pub table: Option<ColorTable>,
    pub copy_table: bool,
    pub replace: Vec<(i32, i32)>,
    pub replace_nearest: Vec<(i32, i32)>,
    pub replace_only: bool,
    pub transitive: bool,
    pub inside: i32,
    pub outside: i32,
    pub frame: i32,
    pub all_frames: bool,
    pub frame_sum: bool,
    pub frame_and: bool,
    pub dilate: i32,
    /// The erosions' count and neighbours (1 faces, 2 edges, 3 corners).
    pub erode: (i32, i32),
    pub erode_2d: i32,
    /// The pad of the box to crop to.
    pub bounding_box: Option<i32>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            debug: false,
            verbose: true,
            check_only: false,
            input: None,
            output: None,
            surface: None,
            surface_passes: 0,
            reverse: false,
            merge: None,
            copy: None,
            mask: None,
            count: None,
            mask_threshold: 0.5,
            min: None,
            max: None,
            min_of_mean: None,
            max_of_mean: None,
            percent: None,
            discovery_rate: None,
            discovery_sign: 0,
            threads: None,
            absolute: false,
            negate: false,
            columns: false,
            bytes: false,
            second_count: true,
            zero_edges: false,
            zero_slice_edges: false,
            fill_holes: false,
            remove_islands: false,
            fix_topology: false,
            erode_edges: false,
            matching: false,
            matches: Vec::new(),
            table: None,
            copy_table: false,
            replace: Vec::new(),
            replace_nearest: Vec::new(),
            replace_only: false,
            transitive: true,
            inside: 1,
            outside: 0,
            frame: 0,
            all_frames: true,
            frame_sum: false,
            frame_and: false,
            dilate: 0,
            erode: (0, 0),
            erode_2d: 0,
            bounding_box: None,
        }
    }
}

const WHITE: &[i32] = &[2, 41, 77, 251, 252, 253, 254, 255];
/// The options that add labels of FreeSurfer's structures.
const STRUCTURES: &[(&str, &[&[i32]])] = &[
    ("--ctx-wm", &[WHITE]),
    ("--wm", &[WHITE]),
    ("--all-wm", &[WHITE, &[7, 46]]),
    ("--ventricles", &[&[4, 5, 14, 43, 44, 72, 31, 63]]),
    (
        "--wm+vcsf",
        &[WHITE, &[7, 46, 4, 5, 14, 43, 44, 72, 31, 63]],
    ),
    (
        "--gm",
        &[WHITE, &[7, 46, 4, 5, 14, 43, 44, 15, 72, 31, 63, 0, 24]],
    ),
    (
        "--subcort-gm",
        &[&[
            10, 11, 12, 13, 17, 18, 26, 28, 27, 8, 49, 50, 51, 52, 53, 54, 58, 60, 59, 47,
        ]],
    ),
    ("--scm-lh", &[&[26, 11, 2, 4, 13, 12, 10, 28, 30, 34, 78]]),
    ("--scm-rh", &[&[58, 50, 41, 43, 52, 51, 49, 60, 62, 66, 79]]),
];

/// The options that take values: how many.
const VALUES: &[(&str, usize)] = &[
    ("--i", 1),
    ("--o", 1),
    ("--surf", 1),
    ("--merge", 1),
    ("--copy", 1),
    ("--mask", 1),
    ("--count", 1),
    ("--surf-smooth", 1),
    ("--mask-thresh", 1),
    ("--min", 1),
    ("--max", 1),
    ("--rmin", 1),
    ("--rmax", 1),
    ("--pct", 1),
    ("--fdr", 1),
    ("--threads", 1),
    ("--nthreads", 1),
    ("--match", 1),
    ("--match-ctab", 1),
    ("--ctab", 1),
    ("--replace", 2),
    ("--replaceonly", 2),
    ("--replace-nn", 2),
    ("--replaceonly-nn", 2),
    ("--binval", 1),
    ("--binvalnot", 1),
    ("--frame", 1),
    ("--dilate", 1),
    ("--erode-face", 1),
    ("--erode-edge", 1),
    ("--erode-corner", 1),
    ("--erode", 1),
    ("--erode2d", 1),
    ("--bb", 1),
    ("--crop", 1),
    ("--ohe", 3),
    ("--crop-around-ras", 9),
];

/// FreeSurfer's lists hold this many entries.
const ROOM: usize = 1000;

/// The options, or the end of the program that one of them is.
pub fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((option, after)) = rest.split_first() {
        if o.debug {
            let head = format!("{} ", rest.len());
            p.put_out(&[head.as_bytes(), option, b"\n"].concat());
        }
        let is = |name: &str| stricmp(option, name.as_bytes()) == 0;
        let count = VALUES.iter().find(|v| is(v.0)).map_or(0, |v| v.1);
        if after.len() < count {
            return Err(p.cmd_arg_n_err(option, count as i32));
        }
        let list = is("--match") || is("--match-ctab") || is("--ohe") || is("--crop-around-ras");
        let taken = if list {
            // every argument up to the next option (the names before it whatever they are)
            let names = if is("--match") { 0 } else { count };
            let more = after[names..].iter().take_while(|a| !a.starts_with(b"--"));
            names + more.count()
        } else {
            count
        };
        let values = &after[..taken];
        rest = &after[taken..];
        if let Some((name, labels)) = STRUCTURES.iter().find(|s| is(s.0)) {
            o.matching = true;
            add(p, &mut o.matches, labels.iter().copied().flatten().copied());
            if *name == "--gm" {
                (o.inside, o.outside) = (0, 1);
            }
            if name.starts_with("--scm") {
                (o.remove_islands, o.fill_holes) = (true, true);
            }
            continue;
        }
        if is("--ohe") {
            return Err(alone::one_hot(p, &after[0], &after[1], &after[2..]));
        }
        if is("--crop-around-ras") {
            return Err(alone::crop_around(p, values));
        }
        if is("--dilate-vertex") || is("--dilate-vertex-sum") {
            return Err(alone::dilate_vertex(p, option, after));
        }
        if !set(p, &mut o, option, values)? {
            p.put_err(&[b"ERROR: Option ", &option[..], b" unknown\n"].concat());
            if is_single_dash(option) {
                p.put_err(&[b"       Did you really mean -", &option[..], b" ?\n"].concat());
            }
            return Err(Stop::Exit(255));
        }
    }
    Ok(o)
}

/// Adds values to a list (FS-1023: FreeSurfer's hold 1,000).
fn add<T>(p: &mut Process, to: &mut Vec<T>, values: impl IntoIterator<Item = T>) {
    to.extend(values);
    if to.len() > ROOM {
        p.note(&FS_1023, "every value kept");
    }
}

/// One option: whether it is one.
fn set(p: &mut Process, o: &mut Options, option: &[u8], values: &[Vec<u8>]) -> Result<bool, Stop> {
    let name = option.to_ascii_lowercase();
    let text = || values.first().cloned();
    let int = |k: usize, before: i32| sscanf_i32(&values[k]).unwrap_or(before);
    let number = |before: f64| sscanf_f64(&values[0]).unwrap_or(before);
    let pair = || (int(0, 0), int(1, 0));
    match &name[..] {
        b"--help" => {
            usage(p);
            p.put_out(HELP);
            return Err(Stop::Exit(1));
        }
        b"--debug" => o.debug = true,
        b"--noverbose" => o.verbose = false,
        b"--checkopts" => o.check_only = true,
        b"--nocheckopts" => o.check_only = false,
        b"--i" => o.input = text(),
        b"--o" => o.output = text(),
        b"--surf" => o.surface = text(),
        b"--merge" => o.merge = text(),
        b"--copy" => o.copy = text(),
        b"--mask" => o.mask = text(),
        b"--count" => (o.count, o.second_count) = (text(), true),
        b"--surf-smooth" => o.surface_passes = int(0, o.surface_passes),
        b"--reverse" => o.reverse = true,
        b"--mask-thresh" => o.mask_threshold = number(o.mask_threshold),
        b"--min" => o.min = Some(number(o.min.unwrap_or(0.0))),
        b"--max" => o.max = Some(number(o.max.unwrap_or(0.0))),
        b"--rmin" => o.min_of_mean = Some(number(o.min_of_mean.unwrap_or(0.0))),
        b"--rmax" => o.max_of_mean = Some(number(o.max_of_mean.unwrap_or(0.0))),
        b"--pct" => {
            o.percent = Some(number(o.percent.unwrap_or(0.0)));
            o.min = o.min.or(Some(0.0));
        }
        b"--fdr" => o.discovery_rate = Some(number(o.discovery_rate.unwrap_or(0.0))),
        b"--fdr-pos" => o.discovery_sign = 1,
        b"--fdr-neg" => o.discovery_sign = -1,
        b"--fdr-abs" => o.discovery_sign = 0,
        b"--threads" | b"--nthreads" => o.threads = Some(int(0, 1).clamp(1, 128)),
        b"--abs" => o.absolute = true,
        b"--neg" => o.negate = true,
        b"--bincol" => o.columns = true,
        b"--uchar" => o.bytes = true,
        b"--no-count" => o.second_count = false,
        b"--zero-edges" => o.zero_edges = true,
        b"--zero-slice-edges" => o.zero_slice_edges = true,
        b"--fill-holes" => o.fill_holes = true,
        b"--no-fill-holes" => o.fill_holes = false,
        b"--remove-islands" => o.remove_islands = true,
        b"--no-remove-islands" => o.remove_islands = false,
        b"--fix-vol-topo" => o.fix_topology = true,
        b"--no-fix-vol-topo" => o.fix_topology = false,
        b"--erode-edges" => o.erode_edges = true,
        b"--no-erode-edges" => o.erode_edges = false,
        b"--match" => {
            o.matching = true;
            let read = values.iter().map(|w| sscanf_i32(w).unwrap_or(0));
            add(p, &mut o.matches, read);
        }
        b"--match-ctab" => {
            let mut except = Vec::new();
            let Some(table) = p.ctab_read_ascii(&values[0]) else {
                return Err(Stop::Exit(1));
            };
            for w in &values[1..] {
                except.push(number_or_end(p, option, w)?);
            }
            let entries = table.entries.iter().enumerate();
            let valid = entries.filter(|(k, e)| e.is_some() && !except.contains(&(*k as i32)));
            o.matching = true;
            add(p, &mut o.matches, valid.map(|(k, _)| k as i32));
        }
        b"--ctab" => o.table = p.ctab_read_ascii(&values[0]),
        b"--copy-ctab" => o.copy_table = true,
        b"--replace" => add(p, &mut o.replace, [pair()]),
        b"--replaceonly" => {
            add(p, &mut o.replace, [pair()]);
            o.replace_only = true;
        }
        b"--replace-nn" => add(p, &mut o.replace_nearest, [pair()]),
        b"--replaceonly-nn" => {
            add(p, &mut o.replace_nearest, [pair()]);
            o.replace_only = true;
        }
        b"--no-transitive-replace" => o.transitive = false,
        b"--binval" => o.inside = int(0, o.inside),
        b"--binvalnot" => o.outside = int(0, o.outside),
        b"--inv" => (o.inside, o.outside) = (0, 1),
        b"--frame" => (o.frame, o.all_frames) = (int(0, o.frame), false),
        b"--frame-sum" => (o.frame_sum, o.all_frames) = (true, false),
        b"--frame-and" => {
            (o.frame_and, o.all_frames) = (true, false);
            o.min = o.min.or(Some(0.0));
        }
        b"--dilate" => o.dilate = int(0, o.dilate),
        b"--erode-face" => o.erode = (int(0, o.erode.0), 1),
        b"--erode-edge" => o.erode = (int(0, o.erode.0), 2),
        b"--erode-corner" | b"--erode" => o.erode = (int(0, o.erode.0), 3),
        b"--erode2d" => o.erode_2d = int(0, o.erode_2d),
        b"--bb" | b"--crop" => o.bounding_box = Some(int(0, o.bounding_box.unwrap_or(0))),
        _ => return Ok(false),
    }
    Ok(true)
}

/// A number, or FS-1026's end of the program: FreeSurfer takes memory contents.
pub fn number_or_end(p: &mut Process, option: &[u8], word: &[u8]) -> Result<i32, Stop> {
    match sscanf_i32(word) {
        Some(n) => Ok(n),
        None => Err(no_number(p, option, word)),
    }
}

pub fn no_number(p: &mut Process, option: &[u8], word: &[u8]) -> Stop {
    let text = [
        b"mri_binarize: ",
        option,
        b": ",
        word,
        b" is not a number (FreeSurfer takes memory contents here)\n",
    ];
    p.put_err(&text.concat());
    let status = i32::from(p.mode().fix());
    p.note(&FS_1026, format!("exit status {status}"));
    Stop::Exit(status)
}
