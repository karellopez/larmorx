// SPDX-License-Identifier: Apache-2.0
//! The command line of `mri_fill` (`specs/mri_fill.md` §1).

use std::io::Write;

use larmorx_core::defects::FS_1292;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::mri::ctab::ColorTable;
use larmorx_fs_core::mri::{Lta, Mri};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::{CRASHED, PROGRAM, alone};
use crate::input::Reader;
use crate::text::doubles;
use crate::transform::{self, Kind};

/// C's `ENOENT`.
const NO_SUCH_FILE: i32 = 2;
/// C's `EFAULT`.
const BAD_ADDRESS: i32 = 14;

/// Where a hemisphere's fill starts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Seed {
    /// Beside the corpus callosum.
    #[default]
    Searched,
    /// In Talairach millimetres.
    Talairach([f64; 3]),
    Voxel([i32; 3]),
}

/// Where a cutting plane is searched from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PlaneSeed {
    pub talairach: Option<[f64; 3]>,
    pub voxel: Option<[f64; 3]>,
}

/// A log of the cutting planes: a file that lines are added to.
#[derive(Debug)]
pub(super) struct Log(std::fs::File);

impl Log {
    pub fn put(&mut self, text: &[u8]) {
        // (as FreeSurfer, which does not look at what the system says)
        drop(self.0.write_all(text));
    }
}

/// `-auto-man`: the volumes' differences and where they are written.
#[derive(Debug)]
pub(super) struct Edits {
    pub list: Vec<[f64; 5]>,
    pub name: Vec<u8>,
}

/// The settings.
#[derive(Debug)]
pub(super) struct Options {
    /// The fill values: right, left.
    pub values: [i32; 2],
    pub seeds: [Seed; 2],
    /// Whether the seed is a voxel with all its neighbours on.
    pub find: [bool; 2],
    pub segmentation: Option<Option<Vec<u8>>>,
    /// Whether only this side is there: right, left.
    pub only: [bool; 2],
    pub fill_only: bool,
    pub fix: Option<Option<Vec<u8>>>,
    /// Whether the callosum's plane says where the pons can be.
    pub mask_pons: bool,
    pub atlas: Option<[Option<Vec<u8>>; 2]>,
    pub transform: Option<Lta>,
    pub pons: PlaneSeed,
    pub callosum: PlaneSeed,
    pub table: Option<ColorTable>,
    pub edits: Option<Edits>,
    pub no_edits: bool,
    /// The most zeros around a hole.
    pub threshold: i32,
    pub log: Option<Log>,
    pub places: Option<Log>,
    /// The cutting planes' value.
    pub plane_value: i32,
    pub statistics: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            values: [127, 255],
            seeds: [Seed::Searched; 2],
            find: [false; 2],
            segmentation: None,
            only: [false; 2],
            fill_only: false,
            fix: None,
            mask_pons: true,
            atlas: None,
            transform: None,
            pons: PlaneSeed::default(),
            callosum: PlaneSeed::default(),
            table: None,
            edits: None,
            no_edits: false,
            threshold: 1,
            log: None,
            places: None,
            plane_value: 0,
            statistics: false,
        }
    }
}

/// The words after an option.
struct After<'a> {
    option: &'a [u8],
    words: &'a [Vec<u8>],
}

impl<'a> After<'a> {
    /// The option's `n` values, or the end of the program where FreeSurfer crashes for want of them
    /// (FS-1292).
    fn all(&self, p: &mut Process, n: usize) -> Result<&'a [Vec<u8>], Stop> {
        if let Some(values) = self.words.get(..n) {
            return Ok(values);
        }
        Err(self.missing(p, n))
    }

    fn missing(&self, p: &mut Process, n: usize) -> Stop {
        if p.mode().reproduce() {
            p.note(&FS_1292, "FreeSurfer's crash");
            return CRASHED;
        }
        p.note(&FS_1292, "an error");
        let text = format!(" needs {n} value(s)\n");
        p.put_err(&[b"mri_fill: option ", self.option, text.as_bytes()].concat());
        Stop::Exit(1)
    }

    /// The option's values where FreeSurfer goes on with `(null)` for those missing.
    fn or_null(&self, p: &mut Process, n: usize) -> Result<Vec<Option<Vec<u8>>>, Stop> {
        if self.words.len() < n {
            if p.mode().fix() {
                return Err(self.missing(p, n));
            }
            p.note(&FS_1292, "FreeSurfer's way without the value");
        }
        Ok((0..n).map(|k| self.words.get(k).cloned()).collect())
    }

    fn numbers(&self, p: &mut Process) -> Result<[f64; 3], Stop> {
        let v = self.all(p, 3)?;
        Ok([0, 1, 2].map(|k| atof(&v[k])))
    }

    fn wholes(&self, p: &mut Process) -> Result<[i32; 3], Stop> {
        let v = self.all(p, 3)?;
        Ok([0, 1, 2].map(|k| atoi(&v[k])))
    }
}

fn shown(name: &Option<Vec<u8>>) -> &[u8] {
    name.as_deref().unwrap_or(b"(null)")
}

/// The options, and the arguments after them.
pub(super) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((option, words)) = rest.split_first() {
        let Some(name) = option.strip_prefix(b"-") else {
            break;
        };
        let after = After { option, words };
        let taken = one(p, &mut o, &name.to_ascii_lowercase(), &after)?;
        rest = words.get(taken..).unwrap_or_default();
    }
    Ok((o, rest))
}

/// One option: how many words it took.
fn one(p: &mut Process, o: &mut Options, name: &[u8], after: &After<'_>) -> Result<usize, Stop> {
    let side = usize::from(name.starts_with(b"l"));
    let which = ["right", "left"][side];
    let short = ["rh", "lh"][side];
    let say = |p: &mut Process, text: &str| p.put_err(text.as_bytes());
    match name {
        b"-help" | b"-usage" | b"?" => return Err(help(p)),
        b"-version" => {
            say(p, "fill version 8.2.0\n");
            return Err(Stop::Exit(0));
        }
        b"rval" | b"lval" => {
            let n = atoi(&after.all(p, 1)?[0]);
            o.values[side] = n;
            say(
                p,
                &format!("using {n} as fill val for {which} hemisphere.\n"),
            );
            return Ok(1);
        }
        b"findrhv" | b"findlhv" => {
            let side = usize::from(name == b"findlhv");
            o.find[side] = true;
            let short = ["rh", "lh"][side];
            let text = format!("finding any {short} seed point that has all 27 nbrs on\n");
            p.put_err(text.as_bytes());
        }
        b"debug_voxel" => {
            let [x, y, z] = after.wholes(p)?;
            p.put_out(format!("debugging voxel ({x},  {y},  {z})\n").as_bytes());
            return Ok(3);
        }
        b"fillven" => {
            let n = atoi(&after.all(p, 1)?[0]);
            let not = if n == 0 { "not " } else { "" };
            p.put_out(format!("{not}filling ventricles\n").as_bytes());
            return Ok(1);
        }
        b"lh" | b"rh" => {
            let at = after.numbers(p)?;
            o.seeds[side] = Seed::Talairach(at);
            let line = format!("using Talairach position (%2.1f, %2.1f, %2.1f) as {short} seed\n");
            p.put_err(&doubles(&line, &at));
            return Ok(3);
        }
        b"lhv" | b"rhv" => {
            let at = after.wholes(p)?;
            o.seeds[side] = Seed::Voxel(at);
            let [x, y, z] = at;
            say(
                p,
                &format!("using Volume position ({x}, {y}, {z}) as {short} seed\n"),
            );
            return Ok(3);
        }
        b"segmentation" => {
            let file = after.or_null(p, 1)?.swap_remove(0);
            p.put_err(&[b"using segmentation ", shown(&file), b"...\n"].concat());
            o.segmentation = Some(file);
            return Ok(1);
        }
        b"lhonly" | b"rhonly" => {
            o.only[side] = true;
            say(p, &format!("assuming only {short} is present\n"));
        }
        b"fillonly" => {
            o.fill_only = true;
            p.put_out(b"only filling volume...\n");
        }
        b"topofix" => {
            o.fix = Some(after.or_null(p, 1)?.swap_remove(0));
            p.put_out(b"fixing the topology of the volume...\n");
            return Ok(1);
        }
        b"ccmask" => {
            o.mask_pons = !o.mask_pons;
            let not = if o.mask_pons { "" } else { "not " };
            say(
                p,
                &format!("{not}using corpus callosum to mask possible location of pons.\n"),
            );
        }
        b"atlas" => {
            let mut names = after.or_null(p, 2)?;
            p.put_err(&[b"using atlas ", shown(&names[0]), b" for auto filling...\n"].concat());
            let subject = names.pop().flatten();
            o.atlas = Some([names.pop().flatten(), subject]);
            return Ok(2);
        }
        b"xform" => {
            let file = after.or_null(p, 1)?.swap_remove(0);
            o.transform = Some(transform_of(p, &file)?);
            return Ok(1);
        }
        b"pv" | b"cv" => {
            let at = after.numbers(p)?;
            let (what, seed) = plane(o, name[0]);
            seed.voxel = Some(at);
            let line = format!("using voxel position (%2.0f, %2.0f, %2.0f) as {what} seed point\n");
            p.put_err(&doubles(&line, &at));
            return Ok(3);
        }
        b"ctab" => {
            let file = after.or_null(p, 1)?.swap_remove(0);
            let read = match &file {
                Some(file) => p.ctab_read_ascii(file),
                None => {
                    p.errno = BAD_ADDRESS;
                    let text = b"CTABreadASCII((null)): could not open file";
                    p.error_printf(codes::BAD_FILE, text);
                    None
                }
            };
            let Some(table) = read else {
                return Err(Stop::Exit(1));
            };
            o.table = Some(table);
            return Ok(1);
        }
        b"auto-man" => {
            if after.words.is_empty() {
                after.all(p, 3)?;
            }
            let names = after.or_null(p, 3)?;
            o.edits = Some(edits(p, &names)?);
            return Ok(3);
        }
        b"no-auto-man" => o.no_edits = true,
        b"pointset" => return Err(alone::points(p, after.words)?),
        _ => return by_letter(p, o, name, after),
    }
    Ok(0)
}

/// The cutting plane a letter means, and its seeds.
fn plane(o: &mut Options, letter: u8) -> (&'static str, &mut PlaneSeed) {
    match letter {
        b'p' => ("pons", &mut o.pons),
        _ => ("corpus callosum", &mut o.callosum),
    }
}

/// The options known by their first letter.
fn by_letter(
    p: &mut Process,
    o: &mut Options,
    name: &[u8],
    after: &After<'_>,
) -> Result<usize, Stop> {
    match name.first() {
        Some(b'h' | b'u') => return Err(help(p)),
        Some(&letter @ (b'p' | b'c')) => {
            let at = after.numbers(p)?;
            let (what, seed) = plane(o, letter);
            seed.talairach = Some(at);
            let line =
                format!("using Talairach position (%2.0f, %2.0f, %2.0f) as {what} seed point\n");
            p.put_err(&doubles(&line, &at));
            return Ok(3);
        }
        Some(b't') => {
            let word = &after.all(p, 1)?[0];
            let Some(n) = larmorx_core::cscan::sscanf_i32(word) else {
                let text = [b"fill: could not scan threshold from '", &word[..], b"'"].concat();
                p.put_err(&text);
                return Err(Stop::Exit(1));
            };
            o.threshold = n;
            return Ok(1);
        }
        Some(&letter @ (b'l' | b'a')) => {
            let file = after.or_null(p, 1)?.swap_remove(0);
            let mut log = log(p, &file)?;
            if letter == b'a' {
                log.put(
                    b"# This file contains the column, row, slice (CRS) and talirach XYZ (TAL)\n\
                      # of the cutting planes for the corpus callosum (CC) and pons\n\
                      # as generated by mri_fill. \n",
                );
                o.places = Some(log);
            } else {
                o.log = Some(log);
            }
            return Ok(1);
        }
        Some(b'f') => {
            o.plane_value = atoi(&after.all(p, 1)?[0]);
            return Ok(1);
        }
        Some(b'd') => o.statistics = true,
        _ => {
            p.put_err(&[b"unknown option ", after.option, b"\n"].concat());
            return Err(Stop::Exit(1));
        }
    }
    Ok(0)
}

fn help(p: &mut Process) -> Stop {
    p.put_out(super::HELP);
    Stop::Exit(0)
}

/// `-L`'s and `-A`'s file, made at once.
fn log(p: &mut Process, name: &Option<Vec<u8>>) -> Result<Log, Stop> {
    let made = match name {
        Some(name) => std::fs::File::create(path_of(name)).map_err(|e| errno_of(&e)),
        None => Err(BAD_ADDRESS),
    };
    match made {
        Ok(file) => {
            let text = [
                b"logging cutting plane coordinates to ",
                shown(name),
                b"...\n",
            ]
            .concat();
            p.put_err(&text);
            Ok(Log(file))
        }
        Err(e) => {
            p.errno = e;
            let text = [b": could not open cutting plane log file ", shown(name)].concat();
            p.error_exit(codes::BAD_PARM, &[PROGRAM.as_bytes(), &text].concat())?;
            Err(Stop::Exit(1))
        }
    }
}

/// `-xform`.
fn transform_of(p: &mut Process, name: &Option<Vec<u8>>) -> Result<Lta, Stop> {
    let there = match name {
        Some(name) => std::fs::metadata(path_of(name)).map_err(|e| errno_of(&e)),
        None => Err(BAD_ADDRESS),
    };
    let file = shown(name);
    if let Err(e) = there {
        p.errno = e;
        let text = [
            b"ERROR: cound not stat xform:",
            file,
            b".  Does it exist?\n",
        ]
        .concat();
        p.error_exit(codes::BAD_PARM, &text)?;
    }
    // (`errno` as the program's start leaves it)
    p.errno = NO_SUCH_FILE;
    let Some(lta) = transform::read(p, file, Kind::Named, false)? else {
        if p.errno == 0 {
            p.errno = NO_SUCH_FILE;
        }
        let text = [b"ERROR: cound not load lta from ", file, b".\n"].concat();
        p.error_exit(codes::BAD_PARM, &text)?;
        return Err(Stop::Exit(1));
    };
    let text = [
        b"INFO: Using ",
        file,
        b" and its offset for Talairach volume ...\n",
    ]
    .concat();
    p.put_err(&text);
    Ok(lta)
}

/// `-auto-man`'s volumes, and where they differ.
fn edits(p: &mut Process, names: &[Option<Vec<u8>>]) -> Result<Edits, Stop> {
    let mut reader = Reader::default();
    let mut read = |p: &mut Process, k: usize| -> Result<Mri, Stop> {
        // (FreeSurfer crashes on a name that is not there: FS-1292)
        let name = names[k].as_ref().ok_or(CRASHED)?;
        reader.read_named(p, name)?.ok_or(Stop::Exit(1))
    };
    let (auto, by_hand) = (read(p, 0)?, read(p, 1)?);
    let all = [0, 1, 2].map(|k| shown(&names[k])).join(&b' ');
    p.put_out(&[b"Using auto-man ", &all[..], b"\n"].concat());
    let threshold = f64::from(f32::MIN_POSITIVE);
    let list = p.mri_diff2vect(Some(&auto), Some(&by_hand), threshold, None)?;
    let list = list.ok_or_else(|| alone::no_volume(p, "-auto-man"))?;
    p.put_out(format!("ndiff {}\n", list.len()).as_bytes());
    Ok(Edits {
        list,
        name: shown(&names[2]).to_vec(),
    })
}
