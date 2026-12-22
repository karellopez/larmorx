// SPDX-License-Identifier: Apache-2.0
//! `mri_pretess` (`specs/mri_pretess.md`): white matter's voxels joined by faces. Where two voxels of
//! the label touch at an edge or a corner only, the brighter way between them is filled.
//!
//! FreeSurfer visits every voxel for each of the fourteen configurations, again and again. Here
//! the label is a bit per voxel: a configuration is looked for in 64 voxels at a time, and only
//! the few voxels where it is met are looked at one by one, in FreeSurfer's order, each change
//! seen by what follows it.

use larmorx_core::defects::{FS_07, FS_53, FS_1281, FS_1282, FS_1285};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};

use crate::input::Reader;
use crate::text::doubles;
use crate::voxels::{Values, frame};

const PROGRAM: &str = "mri_pretess";
const HELP: &[u8] = include_bytes!("mri_pretess.help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);
/// The smallest value of white matter, what the voxels filled get, and the two values of edits.
const WHITE: f32 = 5.0;
const FILLED: u8 = 215;
const EDITED: [u8; 2] = [255, 1];

#[derive(Debug, Default)]
struct Options {
    no_corners: bool,
    keep: bool,
    test: bool,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    p.diag_init();
    let mut words = left;
    if versions > 0 {
        if words.len() == 1 {
            return Ok(0);
        }
        // FreeSurfer goes on with as many arguments as before: the last places keep the last one,
        // and the command line kept in the output holds them
        if p.mode().reproduce() {
            let last = argv.last().cloned().unwrap_or_default();
            words.extend(std::iter::repeat_n(last, versions));
            p.note(&FS_07, "the last argument again for each version option");
        } else {
            p.note(&FS_07, "the arguments left after the version options");
        }
    }
    let command: Vec<&[u8]> = words.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&command, PROGRAM.as_bytes());
    let args = words.get(1..).unwrap_or_default();
    let (o, names) = parse(p, args)?;
    let [filled, label, norm, out, ..] = names else {
        p.put_out(HELP);
        return Ok(255);
    };
    run(p, &o, [filled, label, norm, out], command)
}

/// §1: the options, and the names after them.
fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let name = name.to_ascii_uppercase();
        match &name[..] {
            b"DEBUG_VOXEL" => {
                let [x, y, z, ..] = after else {
                    if p.mode().reproduce() {
                        p.note(&FS_1281, "FreeSurfer's crash");
                        return Err(CRASHED);
                    }
                    p.note(&FS_1281, "an error and the help");
                    p.put_err(b"mri_pretess: option -debug_voxel needs 3 values\n");
                    return Err(help(p));
                };
                rest = &after[3..];
                let [x, y, z] = [x, y, z].map(|w| atoi(w));
                p.put_out(format!("debugging voxel ({x}, {y}, {z})\n").as_bytes());
            }
            b"-HELP" | b"-USAGE" => return Err(help(p)),
            b"NOCORNERS" => {
                o.no_corners = true;
                p.put_out(b"no removal of corner configurations in addition to edge ones\n");
            }
            b"KEEP" => {
                o.keep = true;
                p.put_out(b"keeping edits\n");
            }
            b"TEST" => {
                o.test = true;
                p.put_out(b"testing, output will not be saved\n");
            }
            // (FreeSurfer's diagnostic files: none)
            [b'W', ..] => {}
            [b'?' | b'H' | b'U', ..] => return Err(help(p)),
            _ => {
                p.put_out(&[b"unknown option -", &name[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok((o, rest))
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

fn extents(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

/// §2 to §4: what the program does.
fn run(
    p: &mut Process,
    o: &Options,
    [filled, label, norm, out]: [&[u8]; 4],
    command: Vec<u8>,
) -> Result<i32, Stop> {
    let mut reader = Reader::default();
    let mut read = |p: &mut Process, name: &[u8]| -> Result<Mri, Stop> {
        let read = reader.read_named(p, name)?;
        if read.is_none() {
            let text = [b"mri_pretess: could not open ", name].concat();
            p.error_exit(codes::NO_FILE, &text)?;
        }
        read.ok_or(Stop::Exit(1))
    };
    let mut seg = read(p, filled)?;
    if o.test {
        p.put_out(b"Adding WM edge to input segmentation.\n");
        if !add_edge(p, &mut seg)? {
            p.put_out(b"Could not find a test voxel to set\nERROR: could not add test edge\n");
            return Ok(1);
        }
    }
    let number = atoi(label);
    let white = stricmp(label, b"wm") == 0 || (number == -1 && p.mode().reproduce());
    if stricmp(label, b"wm") != 0 && !(0..=255).contains(&number) {
        if p.mode().fix() {
            p.note(&FS_1282, "an error");
            let text = format!(
                "mri_pretess: ERROR: the label {number} is neither wm nor a number from 0 to 255 (the segmentation is read as bytes)\n"
            );
            p.put_err(text.as_bytes());
            return Ok(1);
        }
        p.note(&FS_1282, "taken as FreeSurfer takes it");
    }
    if seg.kind != types::UCHAR {
        seg = match p.mri_change_type(&seg, types::UCHAR, 0.0, 255.0, 1)? {
            Some(bytes) => bytes,
            None => return Err(CRASHED),
        };
    }
    let norm = read(p, norm)?;
    if extents(&seg) != extents(&norm) {
        let ([a, b, c], [w, h, d]) = (extents(&norm), extents(&seg));
        let text = format!(
            "intensity ({a}, {b}, {c}) and segmentation volume ({w} x {h} x {d}) don't match"
        );
        p.error_exit(codes::BAD_PARM, text.as_bytes())?;
        return Ok(1);
    }
    let count = seg.vox_per_vol as usize;
    let bytes = seg.voxels.as_deref().unwrap_or_default();
    let is_label: Box<dyn Fn(u8) -> bool> = if white {
        p.put_out(b"binarizing input wm segmentation...\n");
        if seg.nframes > 1 {
            p.note(&FS_53, "a segmentation of several frames: the first one");
            if p.mode().reproduce() {
                return Err(CRASHED);
            }
        }
        Box::new(|v| v >= WHITE as u8)
    } else {
        Box::new(move |v| i32::from(v) == number)
    };
    let mut bits = Bits::of(extents(&seg), &bytes[..count.min(bytes.len())], &is_label);

    p.put_out(b"Ambiguous edge configurations... \n");
    let intensities = Intensities::of(p, &norm)?;
    let mut calls = [0; 3];
    let mut total = 0;
    for _ in 0..100 {
        let mut set = edges(p, &mut bits, &intensities, &mut calls[0]);
        if !o.no_corners {
            set += corners(p, &mut bits, &intensities, &mut calls[1]);
        }
        set += background_corners(p, &mut bits, &intensities, &mut calls[2]);
        total += set;
        if set == 0 {
            break;
        }
    }
    let voxels = bits.count();
    let share = 100.0 * f64::from(total) / voxels as f64;
    // (0 / 0 has its sign bit set on the processor FreeSurfer runs on)
    let share = if share.is_nan() {
        -f64::NAN.abs()
    } else {
        share
    };
    let line = format!("\n\nTotal Number of Modified Voxels = {total} (out of {voxels}: %f)\n");
    p.put_err(&doubles(&line, &[share]));
    p.put_out(b"\n");

    let to = if white { FILLED } else { number as u8 };
    let voxels = seg.voxels.as_deref_mut().unwrap_or_default();
    for k in bits.places() {
        if !is_label(voxels[k]) {
            voxels[k] = to;
        }
    }
    drop(bits);
    if o.keep && !keep_edits(p, &mut seg, out)? {
        return Ok(1);
    }
    seg.cmdlines.push(command);
    if o.test {
        p.put_out(b"\nNOT saving output because called with -test.\n\n");
    } else if p.mri_write(&mut seg, out, -1)? != 0 {
        if p.mode().fix() {
            p.note(&FS_1285, "exit status 1");
            p.put_out(b"mri_pretess done\n\n");
            return Ok(1);
        }
        p.note(&FS_1285, "exit status 0");
    }
    p.put_out(b"mri_pretess done\n\n");
    Ok(0)
}

/// §2.2: `-test`'s voxel: whether one was found.
fn add_edge(p: &mut Process, m: &mut Mri) -> Result<bool, Stop> {
    let [w, h, d] = extents(m);
    let v = frame(p, m, 0, 1)?;
    let at = |x: i32, y: i32, z: i32| v[(x + w * (y + h * z)) as usize];
    for x in 1..w - 1 {
        for y in 1..h - 1 {
            for z in 1..d - 1 {
                let alone = [
                    (0, 0, 0),
                    (-1, 0, 0),
                    (1, 0, 0),
                    (0, -1, 0),
                    (0, 1, 0),
                    (0, 0, -1),
                    (0, 0, 1),
                ];
                let edges = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
                if alone
                    .iter()
                    .all(|(i, j, k)| at(x + i, y + j, z + k) < WHITE)
                    && edges.iter().any(|(i, j)| at(x + i, y + j, z) >= WHITE)
                {
                    p.mri_set_vox_val(m, x, y, z, 0, 255.0, 0)?;
                    let line = format!("  Adding test edge at {x} {y} {z}, val=255 \n");
                    p.put_out(line.as_bytes());
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// §3.5: the edits of the file about to be written copied into the output; false after the message
/// when it cannot be read.
fn keep_edits(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<bool, Stop> {
    p.put_out(b"Searching for edits to keep ...\n");
    let Some(mut before) = Reader::default().read_named(p, name)? else {
        let text = [
            b"mri_pretess: could not read file ",
            name,
            b" to preserve edits",
        ];
        p.error_printf(codes::NO_FILE, &text.concat());
        return Ok(false);
    };
    for (value, what) in EDITED.into_iter().zip(["ON", "OFF"]) {
        let kept = p.mri_copy_label(&mut before, Dst::Given(m), i32::from(value))?;
        p.put_out(format!("  kept {kept} WM {what} voxels\n").as_bytes());
    }
    p.put_out(b"\n");
    Ok(true)
}

// ---------------------------------------------------------------- the label's voxels

/// A step from a voxel to another: columns, rows, slices.
type Step = [i32; 3];

/// A voxel set of a volume, a bit each; every row starts a word, so that a row's 64 voxels and any
/// neighbours of theirs are two words each.
struct Bits {
    size: [i32; 3],
    /// Words of a row.
    row: usize,
    words: Vec<u64>,
}

impl Bits {
    fn of(size: [i32; 3], bytes: &[u8], is_in: impl Fn(u8) -> bool) -> Bits {
        let width = size[0].max(1) as usize;
        let row = width.div_ceil(64);
        let table: [bool; 256] = std::array::from_fn(|v| is_in(v as u8));
        let mut words = Vec::with_capacity(bytes.len().div_ceil(width) * row);
        for line in bytes.chunks(width) {
            words.extend(line.chunks(64).map(|part| {
                let bits = part.iter().enumerate();
                bits.fold(0, |w, (k, &v)| w | u64::from(table[usize::from(v)]) << k)
            }));
        }
        Bits { size, row, words }
    }

    fn count(&self) -> u64 {
        self.words.iter().map(|w| u64::from(w.count_ones())).sum()
    }

    /// The set's voxels, their places in the memory's order.
    fn places(&self) -> impl Iterator<Item = usize> + '_ {
        let (width, row) = (self.size[0].max(1) as usize, self.row);
        let words = self.words.iter().enumerate().filter(|(_, w)| **w != 0);
        words.flat_map(move |(k, &w)| {
            let start = k / row * width + k % row * 64;
            (0..64)
                .filter(move |b| w >> b & 1 != 0)
                .map(move |b| start + b)
        })
    }

    fn row_at(&self, y: i32, z: i32) -> usize {
        self.row * (y + self.size[1] * z) as usize
    }

    fn has(&self, [x, y, z]: [i32; 3]) -> bool {
        self.words[self.row_at(y, z) + (x / 64) as usize] >> (x % 64) & 1 != 0
    }

    fn set(&mut self, [x, y, z]: [i32; 3]) {
        let k = self.row_at(y, z) + (x / 64) as usize;
        self.words[k] |= 1 << (x % 64);
    }

    /// Word `k` of the row that starts at `row`, moved so that each voxel's bit is that of its
    /// neighbour `dx` columns on (0 beyond the row).
    #[inline(always)]
    fn moved(&self, row: usize, k: usize, dx: i32) -> u64 {
        let word = self.words[row + k];
        match dx {
            0 => word,
            1 => {
                word >> 1
                    | if k + 1 < self.row {
                        self.words[row + k + 1] << 63
                    } else {
                        0
                    }
            }
            _ => {
                word << 1
                    | if k > 0 {
                        self.words[row + k - 1] >> 63
                    } else {
                        0
                    }
            }
        }
    }

    /// §3's walk for one direction whose voxels lie within `reach` of the first: `found` gives, from
    /// a function that reads the voxels a step away, which of 64 voxels meet the configuration;
    /// `each` changes the set at one that does. Passes until one finds nothing; their counts.
    fn passes(
        &mut self,
        reach: Step,
        found: impl Fn(&dyn Fn(Step) -> u64) -> u64,
        mut each: impl FnMut(&mut Bits, [i32; 3]) -> i32,
        mut pass: impl FnMut(i32),
    ) {
        let range = |a: usize| {
            let from = i32::from(reach[a] < 0);
            from..self.size[a] - i32::from(reach[a] > 0)
        };
        let (ys, zs, width) = (range(1), range(2), self.size[0]);
        // the columns that take part
        let columns: Vec<u64> = (0..self.row as i32)
            .map(|k| {
                let xs = range(0);
                (0..64)
                    .filter(|b| xs.contains(&(64 * k + b)))
                    .fold(0, |w, b| w | 1 << b)
            })
            .collect();
        debug_assert!(width > 0);
        loop {
            let mut count = 0;
            for z in zs.clone() {
                for y in ys.clone() {
                    // the rows a step away: nine at most
                    let rows = [[0, reach[1]], [0, reach[2]]];
                    let at: [[usize; 2]; 2] = std::array::from_fn(|k| {
                        std::array::from_fn(|j| self.row_at(y + rows[0][j], z + rows[1][k]))
                    });
                    for k in 0..self.row {
                        // the voxels of this word not yet passed
                        let mut left = columns[k];
                        while left != 0 {
                            let read = |[dx, dy, dz]: Step| {
                                let row = at[usize::from(dz != 0)][usize::from(dy != 0)];
                                self.moved(row, k, dx)
                            };
                            let met = found(&read) & left;
                            if met == 0 {
                                break;
                            }
                            let bit = met.trailing_zeros();
                            count += each(self, [64 * k as i32 + bit as i32, y, z]);
                            left &= !(u64::MAX >> (63 - bit));
                        }
                    }
                }
            }
            pass(count);
            if count == 0 {
                return;
            }
        }
    }
}

/// The voxels' intensities.
struct Intensities<'a> {
    values: Option<Values<'a>>,
    frame: Vec<f32>,
    size: [i32; 3],
}

impl<'a> Intensities<'a> {
    fn of(p: &mut Process, m: &'a Mri) -> Result<Self, Stop> {
        let values = Values::of(m);
        let frame = match values {
            Some(_) => Vec::new(),
            None => frame(p, m, 0, 1)?,
        };
        Ok(Self {
            values,
            frame,
            size: extents(m),
        })
    }

    fn at(&self, [x, y, z]: [i32; 3]) -> f32 {
        let k = (x + self.size[0] * (y + self.size[1] * z)) as usize;
        match &self.values {
            Some(values) => {
                let mut v = [0.0];
                values.read(k, &mut v);
                v[0]
            }
            None => self.frame[k],
        }
    }
}

// ---------------------------------------------------------------- the removals

fn plus(p: [i32; 3], d: Step) -> [i32; 3] {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

/// A removal: its directions, each run by `direction` with a function that prints its passes; the
/// voxels set.
fn removal<const N: usize>(
    p: &mut Process,
    calls: &mut i32,
    tags: [&str; N],
    mut direction: impl FnMut(usize, &mut dyn FnMut(i32)),
) -> i32 {
    *calls += 1;
    p.put_err(format!("\nIteration Number : {calls}").as_bytes());
    let mut total = 0;
    for (k, tag) in tags.into_iter().enumerate() {
        let (mut number, mut so_far) = (0, 0);
        direction(k, &mut |count| {
            number += 1;
            so_far += count;
            total += count;
            let line = format!(
                "\npass {number:3} ({tag}): {count:3} found - {so_far:3} modified     |    TOTAL: {total:3}"
            );
            p.put_err(line.as_bytes());
        });
    }
    total
}

/// §3.1: two voxels of the label that share an edge only: the brighter of the two voxels between
/// them.
fn edges(p: &mut Process, bits: &mut Bits, norm: &Intensities, calls: &mut i32) -> i32 {
    const DIRECTIONS: [(&str, Step, Step, Step); 6] = [
        ("xy+", [1, 1, 0], [0, 1, 0], [1, 0, 0]),
        ("xy-", [-1, 1, 0], [0, 1, 0], [-1, 0, 0]),
        ("yz+", [0, 1, 1], [0, 1, 0], [0, 0, 1]),
        ("yz-", [0, 1, -1], [0, 1, 0], [0, 0, -1]),
        ("xz+", [1, 0, 1], [1, 0, 0], [0, 0, 1]),
        ("xz-", [-1, 0, 1], [-1, 0, 0], [0, 0, 1]),
    ];
    removal(p, calls, DIRECTIONS.map(|d| d.0), |k, pass| {
        let (_, d, a, b) = DIRECTIONS[k];
        bits.passes(
            d,
            |read| read([0; 3]) & read(d) & !read(a) & !read(b),
            |bits, at| {
                let [a, b] = [plus(at, a), plus(at, b)];
                bits.set(if norm.at(a) > norm.at(b) { a } else { b });
                1
            },
            pass,
        );
    })
}

/// The directions of the corners' diagonals in rows and slices.
const CORNERS: [[i32; 2]; 4] = [[1, 1], [1, -1], [-1, -1], [-1, 1]];

/// §3.2: two voxels of the label that share a corner only: the brightest of the six ways between
/// them.
fn corners(p: &mut Process, bits: &mut Bits, norm: &Intensities, calls: &mut i32) -> i32 {
    removal(p, calls, ["+++"; 4], |k, pass| {
        let [sy, sz] = CORNERS[k];
        let [x, y, z] = [[1, 0, 0], [0, sy, 0], [0, 0, sz]];
        let [xy, xz, yz] = [[1, sy, 0], [1, 0, sz], [0, sy, sz]];
        bits.passes(
            [1, sy, sz],
            |read| {
                let ends = read([0; 3]) & read([1, sy, sz]);
                if ends == 0 {
                    return 0;
                }
                let [x, y, z] = [x, y, z].map(read);
                let [xy, xz, yz] = [xy, xz, yz].map(read);
                ends & !(x & (xy | xz)) & !(y & (yz | xy)) & !(z & (xz | yz))
            },
            |bits, at| {
                let ways = [(x, xy), (x, xz), (y, yz), (y, xy), (z, xz), (z, yz)];
                let ways = ways.map(|(a, b)| [plus(at, a), plus(at, b)]);
                let [first, others @ ..] = ways.map(|way| (norm.at(way[0]) + norm.at(way[1]), way));
                let best = others
                    .into_iter()
                    .fold(first, |best, way| if way.0 > best.0 { way } else { best });
                let mut set = 0;
                for voxel in best.1 {
                    if !bits.has(voxel) {
                        bits.set(voxel);
                        set += 1;
                    }
                }
                set
            },
            pass,
        );
    })
}

/// §3.3: two voxels outside the label that share a corner only: the brighter of the two.
fn background_corners(
    p: &mut Process,
    bits: &mut Bits,
    norm: &Intensities,
    calls: &mut i32,
) -> i32 {
    removal(p, calls, ["++", "+-", "--", "-+"], |k, pass| {
        let [sy, sz] = CORNERS[k];
        let corner = [1, sy, sz];
        bits.passes(
            corner,
            |read| {
                let between = read([1, 0, 0]) & read([1, sy, 0]) & read([0, sy, 0]);
                if between == 0 {
                    return 0;
                }
                between & read([0, sy, sz]) & read([1, 0, sz]) & !read([0; 3]) & !read(corner)
            },
            |bits, at| {
                let other = plus(at, corner);
                bits.set(if norm.at(at) > norm.at(other) {
                    at
                } else {
                    other
                });
                1
            },
            pass,
        );
    })
}
