// SPDX-License-Identifier: Apache-2.0
//! `-atlas` (`specs/mri_fill.md` §4.5): the lateral ventricles joined to the two sides, where an atlas seen through
//! the subject's morph and a dark image say they are.

use larmorx_core::defects::{FS_2070, FS_2071, FS_2072, FS_2073};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::talairach::TalPoint;
use larmorx_fs_core::{Process, Stop};

use super::{CRASHED, Job, PROGRAM, extents, failed, nearest};
use crate::bits::Bits;
use crate::voxels::in_pieces;

/// The first number of an old 3-D morph's file.
const OLD_MORPH: [u8; 4] = [0xab, 0xcd, 0xef, 0x42];
/// Where its nodes begin: the magic number, a version, three counts, a spacing, 256 unused bytes.
const NODES: usize = 4 + 4 + 12 + 4 + 256;
/// At least so probable (percent), a voxel is the ventricle's.
const PROBABLE: u8 = 90;
/// A ventricle grows over voxels darker than this, until it holds so many.
const DARK: u8 = 50;
const ENOUGH: usize = 20_000;
/// How much of its box is taken off first.
const SHRUNK: i32 = 10;
/// How far over the middle its filling may not reach, in mm.
const MIDDLE: f64 = 10.0;
const NAMES: [&str; 2] = ["right", "left"];
/// FreeSurfer's buffers for a name.
const BUFFER: usize = 1024;
/// The frames of a ventricle's atlas.
const FRAMES: [(&str, &str); 5] = [
    ("priors", "priors"),
    ("means", "mean"),
    ("sigmas", "std"),
    ("means", "mean"),
    ("sigmas", "std"),
];

/// Where the head's voxels lie in the atlas: a grid of nodes.
struct Morph {
    size: [i32; 3],
    spacing: f32,
    nodes: Vec<[f32; 3]>,
}

/// The ventricles of the atlas `names` says (its name, the subject), joined to a fill.
pub(super) fn join(
    p: &mut Process,
    job: &mut Job,
    names: &[Option<Vec<u8>>; 2],
    filled: &mut Mri,
    seeds: [[i32; 3]; 2],
    world: [f64; 3],
) -> Result<(), Stop> {
    let mut folders = Vec::new();
    for name in ["FREESURFER_HOME", "SUBJECTS_DIR"] {
        let Some(value) = p.env.get(name) else {
            let what = format!("could not read {name} from environment");
            return Err(failed(p, codes::BAD_PARM, what.as_bytes()));
        };
        folders.push(value.to_vec());
    }
    let [atlas, subject] = names;
    let shown = |n: &Option<Vec<u8>>| n.clone().unwrap_or(b"(null)".to_vec());
    let (atlas, subject) = (shown(atlas), shown(subject));
    let subject = [&folders[1][..], b"/", &subject, b"/mri/"].concat();
    let name = [&subject[..], b"transforms/", &atlas, b".m3d"].concat();
    let image = [&subject[..], b"T1"].concat();
    let average = [&folders[0][..], b"/average/", &atlas].concat();
    let long = [&name, &image, &average]
        .iter()
        .any(|n| n.len() + 24 >= BUFFER);
    if long {
        p.note(
            &FS_2072,
            "the whole name (FreeSurfer: an abort, or the name cut)",
        );
    }
    let morph = Morph::read(p, &name)?;
    p.put_err(&[b"filling ventricles using atlas ", &atlas[..], b"...\n"].concat());
    let size = extents(filled);
    let mut left_out = [false; 2];
    // the left first
    for side in [1, 0] {
        let file = [
            &average[..],
            b"_",
            NAMES[side].as_bytes(),
            b"_ventricle.mgz",
        ]
        .concat();
        let (image, frames) = read(p, job, &image, &file, size)?;
        let t1 = image.voxels.as_deref().unwrap_or_default();
        let percent = Place {
            morph: &morph,
            size: size.map(|n| n as usize),
            atlas: frames.voxels.as_deref().unwrap_or_default(),
            extent: extents(&frames).map(|n| n as usize),
            thick: frames.geom.zsize,
        }
        .probable(t1, job.threads);
        drop(frames);
        let mut on = Bits::of(size, &percent, |v| v >= PROBABLE);
        drop(percent);
        let over = [MIDDLE, -MIDDLE][side];
        let at = [world[0] + over, world[1], world[2]];
        let at = job.point(p, TalPoint::TalairachToVoxel, filled, at)?;
        let column = nearest(p, at)[0];
        let limits = [[0, column], [column, size[0] - 1]][side];
        let value = job.o.values[side];
        let named = NAMES[usize::from(value == job.o.values[1])];
        let write = |p: &mut Process, on: &Bits, name: &str| -> Result<(), Stop> {
            let mut m = crate::voxels::like(p, filled, types::UCHAR, 1)?;
            let voxels = m.voxels.as_deref_mut().ok_or(CRASHED)?;
            on.places().for_each(|k| voxels[k] = value as u8);
            p.mri_write(&mut m, name.as_bytes(), -1).map(drop)
        };
        let n = grow(p, &mut on, t1, limits, |p, on| {
            write(p, on, &format!("{named}_ventricle_p_fill.mgz"))
        })?;
        let [own, more] = n;
        let line = format!(
            "{:5} ventricular voxels, {own:5} from atlas {more:5} from fill.\n",
            own + more
        );
        p.put_err(line.as_bytes());
        if side == 0 {
            write(p, &on, "right_ventricle.mgz")?;
        }
        let voxels = filled.voxels.as_deref_mut().ok_or(CRASHED)?;
        for k in on.near(2).places() {
            voxels[k] = voxels[k].max(value as u8);
        }
        left_out[side] = job.o.only[1 - side];
    }
    holes(p, job.o.values, filled, seeds, left_out)
}

/// §4.5.5: each side keeps what its seed reaches, and closed holes are filled.
fn holes(
    p: &mut Process,
    values: [i32; 2],
    filled: &mut Mri,
    seeds: [[i32; 3]; 2],
    left_out: [bool; 2],
) -> Result<(), Stop> {
    if left_out.contains(&true) {
        p.note(&FS_2073, "that side is not grown");
        if p.mode().reproduce() {
            return Err(CRASHED);
        }
    }
    let size = extents(filled);
    let count = filled.vox_per_vol as usize;
    let voxels = &mut filled.voxels.as_deref_mut().ok_or(CRASHED)?[..count];
    let bytes = values.map(|v| v as u8);
    let mut on = [Bits::none(size), Bits::none(size)];
    let one = bytes[0] == bytes[1];
    for side in [0, 1] {
        if !left_out[side] {
            on[if one { 0 } else { side }].set(seeds[side]);
        }
    }
    // (a voxel is one side's: the last to take it)
    if !one && seeds[0] == seeds[1] && !left_out[1] {
        on[0].clear(seeds[0]);
    }
    for side in [1, 0] {
        if left_out[side] {
            continue;
        }
        let of = Bits::of(size, voxels, |v| v == bytes[side]);
        let own = if one { 0 } else { side };
        spread(p, &of, &mut on[own], of.bounds(), 0);
        if !one {
            let taken = on[side].clone();
            on[1 - side].leave_out(&taken);
        }
    }
    let zeros = Bits::of(size, voxels, |v| v == 0);
    let bounds = zeros.clone().others().bounds();
    let mut off = around(size, bounds.unwrap_or(size.map(|n| [n, 0])));
    let before = off.count();
    off.set([0; 3]);
    spread(p, &zeros, &mut off, bounds, before);
    drop(zeros);
    let mut open = Vec::new();
    for (k, v) in voxels.iter_mut().enumerate() {
        let at = voxel(size, k);
        let side = on.iter().position(|on| on.has(at));
        let value = side.map_or(0, |side| bytes[side]);
        let outside = off.has(at);
        // (a voxel that no seed reaches goes, and is not asked again)
        if value == 0 && *v == 0 && !outside {
            open.push(at);
        }
        *v = if outside { 0 } else { value };
    }
    for at in open {
        voxels[place(size, at)] = commonest(voxels, size, at);
    }
    Ok(())
}

fn place([w, h, _]: [i32; 3], [x, y, z]: [i32; 3]) -> usize {
    (x + w * (y + h * z)) as usize
}

/// The commonest value above 5 around a voxel, the lowest of equals, in the smallest cube that has one (up to 4
/// voxels each way); else 0.
fn commonest(voxels: &[u8], size: [i32; 3], at: [i32; 3]) -> u8 {
    for reach in 1..=4 {
        let near = |axis: usize| (at[axis] - reach).max(0)..(at[axis] + reach + 1).min(size[axis]);
        let mut counts = [0u32; 256];
        for z in near(2) {
            for y in near(1) {
                for x in near(0) {
                    counts[usize::from(voxels[place(size, [x, y, z])])] += 1;
                }
            }
        }
        let most = counts[6..].iter().max().copied().unwrap_or(0);
        if most > 0 {
            let first = counts[6..].iter().position(|&c| c == most);
            return first.map_or(0, |k| k as u8 + 6);
        }
    }
    0
}

/// The voxels on a box's faces and beyond them.
fn around(size: [i32; 3], [xs, ys, zs]: [[i32; 2]; 3]) -> Bits {
    let mut out = Bits::none(size);
    let within = |[a, b]: [i32; 2], v: i32| a < v && v < b;
    for z in 0..size[2] {
        for y in 0..size[1] {
            let inner = within(ys, y) && within(zs, z);
            for x in (0..size[0]).filter(|&x| !inner || !within(xs, x)) {
                out.set([x, y, z]);
            }
        }
    }
    out
}

/// `MRIgrowLabel`: a set grown over the free voxels through their 26 neighbours, in passes over a box, each told. A
/// voxel whose neighbours were asked once has none left to give, so that a pass goes through the new ones only.
fn spread(p: &mut Process, free: &Bits, on: &mut Bits, bounds: Option<[[i32; 2]; 3]>, before: u64) {
    let size = on.size;
    let mut total = before;
    let mut left = free.clone();
    left.leave_out(on);
    // the voxels that a pass has yet to go through
    let mut new = on.clone();
    if let Some(bounds) = &bounds {
        new.keep_within(&bounds.map(|[a, b]| a..b + 1));
    }
    let row = new.words_of_row();
    loop {
        let mut n = 0u64;
        if let Some([_, ys, zs]) = bounds {
            for z in zs[0]..=zs[1] {
                for y in ys[0]..=ys[1] {
                    let at = new.row_at(y, z);
                    let near = |v: i32, axis: usize| (v - 1).max(0)..(v + 2).min(size[axis]);
                    for k in 0..row {
                        if new.words()[at + k] == 0 {
                            continue;
                        }
                        // whether any of the word's voxels has a free one beside it
                        let mut open = 0;
                        for z in near(z, 2) {
                            for y in near(y, 1) {
                                let from = left.row_at(y, z);
                                for dx in -1..=1 {
                                    open |= left.moved(from, k, dx);
                                }
                            }
                        }
                        // (what a voxel gives lies behind it, for the next pass, or ahead, in this very word too)
                        let mut ahead = u64::MAX;
                        loop {
                            let words = new.words()[at + k] & open & ahead;
                            if words == 0 {
                                break;
                            }
                            let bit = words.trailing_zeros();
                            ahead = !(u64::MAX >> (63 - bit));
                            new.words_mut()[at + k] &= !(1 << bit);
                            let x = 64 * k as i32 + bit as i32;
                            for z in near(z, 2) {
                                for y in near(y, 1) {
                                    for x in near(x, 0) {
                                        if left.has([x, y, z]) {
                                            left.clear([x, y, z]);
                                            on.set([x, y, z]);
                                            new.set([x, y, z]);
                                            n += 1;
                                        }
                                    }
                                }
                            }
                        }
                        // (the others have nothing to give)
                        new.words_mut()[at + k] &= open;
                    }
                }
            }
        }
        total += n;
        p.put_err(format!("{n} voxels filled, total = {total}.\n").as_bytes());
        if n == 0 {
            return;
        }
    }
}

/// The image and a ventricle's atlas, both bytes, the image on the head's grid.
fn read(
    p: &mut Process,
    job: &mut Job,
    image: &[u8],
    file: &[u8],
    size: [i32; 3],
) -> Result<(Mri, Mri), Stop> {
    let gone = |p: &mut Process, what: &str, name: &[u8]| {
        let text = [b"could not read ", what.as_bytes(), b" ", name].concat();
        failed(p, codes::NO_FILE, &text)
    };
    p.put_err(&[b"reading T1 volume from ", image, b"...\n"].concat());
    let Some(t1) = job.reader.read_named(p, image)? else {
        return Err(gone(p, "T1 volume from", image));
    };
    let mut whole = None;
    for (k, (what, short)) in FRAMES.iter().enumerate() {
        let offset = if k == 0 { " offset 0" } else { "" };
        let frame = [file, format!("#{k}").as_bytes()].concat();
        let head = format!("reading atlas {what} from ");
        p.put_err(&[head.as_bytes(), &frame, offset.as_bytes(), b"...\n"].concat());
        // (the file is read once; a frame that it lacks is asked for to hear the reader's message)
        if k == 0 {
            whole = job.reader.read_named(p, file)?;
        }
        let has = whole.as_ref().is_some_and(|m| m.nframes > k as i32);
        if !has && (k == 0 || job.reader.read_named(p, &frame)?.is_none()) {
            return Err(gone(p, &format!("{short} file"), &frame));
        }
    }
    let atlas = whole.ok_or(Stop::Exit(1))?;
    for (m, name) in [(&t1, image), (&atlas, file)] {
        if m.kind != types::UCHAR || extents(m) != size {
            p.note(&FS_2071, "an error in both modes");
            let [w, h, d] = extents(m);
            let [a, b, c] = size;
            let text = format!(
                " is {w} x {h} x {d} of type {}, the white matter {a} x {b} x {c} of bytes\n",
                m.kind
            );
            let head = format!("{PROGRAM}: -atlas: ");
            p.put_err(&[head.as_bytes(), name, text.as_bytes()].concat());
            return Err(Stop::Exit(1));
        }
    }
    Ok((t1, atlas))
}

/// Grows a ventricle into the dark voxels around it, from its middle: the voxels it had, and those it got.
fn grow(
    p: &mut Process,
    on: &mut Bits,
    image: &[u8],
    [low, high]: [i32; 2],
    write: impl Fn(&mut Process, &Bits) -> Result<(), Stop>,
) -> Result<[usize; 2], Stop> {
    let size = on.size;
    let own = on.count() as usize;
    let mut got = 0;
    let mut last = 0;
    let mut bounds = [[0; 2]; 3];
    let mut first = true;
    loop {
        let anew = last == 0;
        if anew {
            bounds = on.bounds().unwrap_or(size.map(|n| [n, 0]));
        }
        bounds[0] = [bounds[0][0].max(low), bounds[0][1].min(high)];
        if first {
            first = false;
            let inner = bounds.map(|[a, b]| [a + SHRUNK, b - SHRUNK]);
            let ring: Vec<[i32; 3]> = on
                .places()
                .map(|k| voxel(size, k))
                .filter(|at| {
                    let within = |[a, b]: [i32; 2], v: i32| a <= v && v <= b;
                    (0..3).all(|a| within(bounds[a], at[a]))
                        && (0..3).any(|a| at[a] <= inner[a][0] || at[a] >= inner[a][1])
                })
                .collect();
            ring.into_iter().for_each(|at| on.clear(at));
            bounds = inner;
            write(p, on)?;
        }
        let [[x0, x1], [y0, y1], [z0, z1]] = bounds;
        let line = format!("ventricle bounding box [{x0}, {y0}, {z0}] --> [{x1}, {y1}, {z1}]\n");
        p.put_err(line.as_bytes());
        last = 0;
        for z in z0..=z1 {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    if !on.has([x, y, z]) {
                        continue;
                    }
                    for k in 0..27 {
                        let at = [x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1];
                        if (0..3).any(|a| !(0..size[a]).contains(&at[a])) || on.has(at) {
                            continue;
                        }
                        let k = at[0] + size[0] * (at[1] + size[1] * at[2]);
                        if image[k as usize] < DARK {
                            on.set(at);
                            last += 1;
                        }
                    }
                }
            }
        }
        p.put_err(format!("{last} ventricular voxels filled\n").as_bytes());
        got += last;
        if own + got > ENOUGH || (anew && last == 0) {
            return Ok([own, got]);
        }
    }
}

fn voxel([w, h, _]: [i32; 3], k: usize) -> [i32; 3] {
    let k = k as i32;
    [k % w, k / w % h, k / w / h]
}

/// How the head's voxels find theirs in an atlas.
struct Place<'a> {
    morph: &'a Morph,
    /// The head's grid; its slice thickness is the atlas's.
    size: [usize; 3],
    atlas: &'a [u8],
    extent: [usize; 3],
    thick: f32,
}

/// The two nodes beside a place on an axis, and their weights.
#[derive(Clone, Copy)]
struct Beside {
    at: [usize; 2],
    weight: [f32; 2],
}

impl Place<'_> {
    fn axis(&self, axis: usize) -> Vec<Beside> {
        let last = self.morph.size[axis] - 1;
        let beside = |k: usize| {
            let c = k as f32 * self.thick / self.morph.spacing;
            let c = if c >= (last + 1) as f32 {
                last as f32
            } else {
                c
            };
            let c = if c < 0.0 { 0.0 } else { c };
            let i = c as i32;
            let next = (i + 1).min(last);
            let up = c - i as f32;
            Beside {
                at: [i as usize, next as usize],
                weight: [1.0 - up, up],
            }
        };
        (0..self.size[axis]).map(beside).collect()
    }

    /// The ventricle's probability at each voxel, in percent.
    fn probable(&self, image: &[u8], threads: usize) -> Vec<u8> {
        let axes = [0, 1, 2].map(|a| self.axis(a));
        let [_, nh, nd] = self.morph.size.map(|n| n as usize);
        let [w, h, _] = self.size;
        let [aw, ah, ad] = self.extent;
        let all = aw * ah * ad;
        let libm = crate::robust::functions();
        // the density of a value, in percent
        let density = |v: u8, mean: u8, spread: u8| -> f32 {
            let s = if spread == 0 { 1.0 } else { f32::from(spread) };
            let n = (1.0 / (f64::from(s) * (2.0 * std::f64::consts::PI).sqrt())) as f32;
            let away = f32::from(v) - f32::from(mean);
            let x = -(away * away) / (2.0 * (s * s));
            (f64::from(n) * libm.exp(f64::from(x))) as f32 * 100.0
        };
        let mut out = vec![0u8; image.len()];
        in_pieces(threads, &mut out, |start, piece| {
            for (k, to) in (start..).zip(piece) {
                let [x, y, z] = [k % w, k / w % h, k / w / h];
                let [bx, by, bz] = [axes[0][x], axes[1][y], axes[2][z]];
                let mut at = [0f32; 3];
                for i in 0..2 {
                    for j in 0..2 {
                        let wide = bx.weight[i] * by.weight[j];
                        for l in 0..2 {
                            let weight = wide * bz.weight[l];
                            let node = (bx.at[i] * nh + by.at[j]) * nd + bz.at[l];
                            for (at, n) in at.iter_mut().zip(self.morph.nodes[node]) {
                                *at += n * weight;
                            }
                        }
                    }
                }
                let at = at.map(|v| v / self.thick);
                let inside = at[0] > -1.0 && at[1] > -1.0 && at[2] > 0.0;
                let below = at[0] < aw as f32 && at[1] < ah as f32 && at[2] < ad as f32;
                if !inside || !below {
                    continue;
                }
                let Some(sampled) = Sampled::at(at.map(f64::from), self.extent) else {
                    continue;
                };
                let frame = |f: usize| sampled.of(&self.atlas[f * all..][..all]);
                let prior = frame(0);
                if prior == 0 {
                    continue;
                }
                let v = image[k];
                let q = f32::from(prior) / 100.0;
                let a = density(v, frame(1), frame(2)) / 100.0 * q;
                let b = density(v, frame(3), frame(4)) / 100.0 * (1.0 - q);
                let share = a / (a + b);
                // (none of either: no number, which is 0)
                *to = (share * 100.0).round() as u8;
            }
        });
        out
    }
}

/// A place between eight voxels of an atlas (`MRIsampleVolume`).
struct Sampled {
    at: [usize; 8],
    weight: [f64; 8],
}

impl Sampled {
    /// None: outside by more than half a voxel.
    fn at(c: [f64; 3], extent: [usize; 3]) -> Option<Sampled> {
        let mut beside = [([0usize; 2], [0f64; 2]); 3];
        for a in 0..3 {
            let near = c[a].round_ties_even();
            if near < 0.0 || near >= extent[a] as f64 {
                return None;
            }
            let v = c[a].max(0.0);
            let low = v as usize;
            let up = v - low as f64;
            beside[a] = ([low, (low + 1).min(extent[a] - 1)], [1.0 - up, up]);
        }
        let [x, y, z] = beside;
        let of = |k: usize| [k >> 2, k >> 1 & 1, k & 1];
        Some(Sampled {
            at: std::array::from_fn(|k| {
                let [i, j, l] = of(k);
                x.0[i] + extent[0] * (y.0[j] + extent[1] * z.0[l])
            }),
            weight: std::array::from_fn(|k| {
                let [i, j, l] = of(k);
                x.1[i] * y.1[j] * z.1[l]
            }),
        })
    }

    /// The sample of a frame, cut to a whole number.
    fn of(&self, frame: &[u8]) -> u8 {
        let terms = self.at.iter().zip(&self.weight);
        terms.fold(0.0, |sum, (&at, w)| sum + w * f64::from(frame[at])) as u8
    }
}

impl Morph {
    fn read(p: &mut Process, name: &[u8]) -> Result<Morph, Stop> {
        let gone = |p: &mut Process| {
            let text = [b"could not open transform file ", name, b"\n"].concat();
            failed(p, codes::NO_FILE, &text)
        };
        let b = match std::fs::read(path_of(name)) {
            Ok(b) if b.starts_with(&OLD_MORPH) => b,
            Ok(_) => {
                let tail = b" not an old 3d morph file.\nTry a new 3d morph read routine.\n";
                p.error_printf(codes::NO_FILE, &[&b"file "[..], name, tail].concat());
                return Err(gone(p));
            }
            Err(e) => {
                p.errno = errno_of(&e);
                let text = [b"MRI3DreadSmall: could not open file ", name].concat();
                p.error_printf(codes::NO_FILE, &text);
                return Err(gone(p));
            }
        };
        let four = |k: usize| -> Option<[u8; 4]> { b.get(k..k + 4)?.try_into().ok() };
        let whole = |k: usize| four(k).map_or(0, i32::from_be_bytes);
        let size = [8, 12, 16].map(whole);
        let count = size.iter().map(|&n| n.max(0) as usize).product::<usize>();
        let spacing = four(20).map_or(0.0, f32::from_be_bytes);
        let there = b.len().saturating_sub(NODES) / 12;
        if size.iter().any(|&n| n < 1) || there < count {
            p.note(&FS_2070, "an error in both modes");
            let [w, h, d] = size;
            let text = format!(
                "MRI3DreadSmall: {}: {w} x {h} x {d} nodes, of which the file holds {}\n",
                String::from_utf8_lossy(name),
                there.min(count)
            );
            p.put_err(text.as_bytes());
            return Err(gone(p));
        }
        let floats = b[NODES..].as_chunks::<12>().0;
        let nodes = floats[..count].iter().map(|n| {
            let axis = |a: usize| f32::from_be_bytes([n[a], n[a + 1], n[a + 2], n[a + 3]]);
            [axis(0), axis(4), axis(8)]
        });
        Ok(Morph {
            size,
            spacing,
            nodes: nodes.collect(),
        })
    }
}
