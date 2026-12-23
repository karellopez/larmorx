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

use crate::bits::{Bits, Step, plus};
use crate::input::Reader;
use crate::text::doubles;
use crate::voxels::{Reading, frame};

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
    let intensities = Intensities {
        frame: Reading::of(p, &norm, 0)?,
        size: extents(&norm),
    };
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

/// The voxels' intensities.
struct Intensities<'a> {
    frame: Reading<'a>,
    size: [i32; 3],
}

impl Intensities<'_> {
    fn at(&self, [x, y, z]: [i32; 3]) -> f32 {
        self.frame
            .at((x + self.size[0] * (y + self.size[1] * z)) as usize)
    }
}

// ---------------------------------------------------------------- the removals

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
