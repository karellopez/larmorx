// SPDX-License-Identifier: Apache-2.0
//! `mri_diff`'s comparison of the voxels (§5, items 5 and 6), and `--merge-edits`.
//!
//! FreeSurfer goes through a volume with the column outermost, which crosses the memory once a voxel. Here the values are
//! compared in the memory's order on threads: of several largest differences the one FreeSurfer meets first is told by its
//! place. A sum of whole numbers has one answer in any order; one of rounded numbers is taken in FreeSurfer's.

use larmorx_core::defects::{FS_2088, FS_2098, FS_2100};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::{add64, div64, mul64, narrow, sqrt64, sub64, widen};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::{Measure, Run, status};
use crate::ends::CRASHED;
use crate::formats::AnyFormat;
use crate::mri_seg_diff::whole;
use crate::segmentation::parallel;
use crate::text::doubles;
use crate::voxels::{PIECE, Reading, Values, in_pieces, like, store};

/// The columns gathered at once for a sum in FreeSurfer's order.
const BLOCK: usize = 4;
/// Whole numbers up to this are summed as such, and up to this sum a `f64` holds every sum on the way.
const WHOLE: f64 = 1e15;
const EXACT: i128 = 1 << 53;
/// What `--diff_label_suspicious` writes where two volumes differ.
const SUSPICIOUS: f32 = 999.0;

/// Every frame of a volume.
struct Frames<'a> {
    frames: Vec<Reading<'a>>,
}

impl<'a> Frames<'a> {
    /// The volume's values: of a complex one its real or its imaginary part.
    fn of(p: &mut Process, m: &'a Mri, imaginary: bool) -> Result<Self, Stop> {
        let mut frames = Vec::new();
        for f in 0..m.nframes {
            let one = match m
                .voxels
                .as_deref()
                .filter(|_| m.kind == types::FLOAT_COMPLEX)
            {
                Some(bytes) => {
                    let n = m.vox_per_vol as usize;
                    let pairs = &bytes.as_chunks::<8>().0[f as usize * n..][..n];
                    let at = if imaginary { 4 } else { 0 };
                    let part =
                        |b: &[u8; 8]| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
                    Reading::of_floats(pairs.iter().map(part).collect())
                }
                None => Reading::of(p, m, f)?,
            };
            frames.push(one);
        }
        Ok(Self { frames })
    }
}

/// A place in a volume: column, row, slice and frame.
type Place = [usize; 4];

/// The largest measure and where it stands.
#[derive(Clone, Copy, Debug)]
struct Largest {
    value: f64,
    at: Place,
}

/// What a part of the values has shown.
#[derive(Clone, Debug, Default)]
struct Found {
    count: usize,
    /// The largest measure as FreeSurfer compares them, and the largest without its sign.
    theirs: Option<Largest>,
    ours: Option<Largest>,
    /// The values that are 0 in neither volume.
    filled: usize,
    /// Differences to be listed.
    listed: Vec<(Place, f64, [f32; 2])>,
    /// The sums of the squares and of the measures, as long as every number is a whole one.
    whole: Option<[i128; 2]>,
}

/// Of two largest measures the larger one, of two alike the one met first.
fn larger(a: Option<Largest>, b: Option<Largest>, size: fn(f64) -> f64) -> Option<Largest> {
    match (a, b) {
        (Some(x), Some(y)) => {
            let (u, v) = (size(x.value), size(y.value));
            Some(if v > u || (v == u && y.at < x.at) {
                y
            } else {
                x
            })
        }
        (x, None) => x,
        (None, y) => y,
    }
}

impl Found {
    fn meets(&mut self, value: f64, at: Place) {
        let this = Some(Largest { value, at });
        self.theirs = larger(self.theirs, this, |v| v);
        self.ours = larger(self.ours, this, f64::abs);
    }

    fn with(mut self, other: Found) -> Found {
        self.count += other.count;
        self.filled += other.filled;
        self.listed.extend(other.listed);
        self.theirs = larger(self.theirs, other.theirs, |v| v);
        self.ours = larger(self.ours, other.ours, f64::abs);
        self.whole = match (self.whole, other.whole) {
            (Some(a), Some(b)) => Some([a[0] + b[0], a[1] + b[1]]),
            _ => None,
        };
        self
    }
}

/// The sums, in FreeSurfer's order.
#[derive(Clone, Copy, Debug, Default)]
struct Sums {
    squares: f64,
    /// Of the measures, or of the voxels' roots.
    measures: f64,
}

fn measured(measure: Measure, a: f32, b: f32) -> (f64, f64) {
    let (a, b) = (widen(a), widen(b));
    let d = sub64(a, b);
    let m = match measure {
        Measure::Difference { signed: false } => d.abs(),
        Measure::Difference { signed: true } => d,
        Measure::Magnitudes => sub64(a.abs(), b.abs()).abs(),
        Measure::Percent => div64(mul64(100.0, d), div64(add64(a, b), 2.0)),
    };
    (d, m)
}

/// The two volumes' values, compared.
struct Pair<'a> {
    sides: [Frames<'a>; 2],
    size: [usize; 3],
    measure: Measure,
    thresh: f64,
    list: bool,
    roots: bool,
}

impl Pair<'_> {
    fn frames(&self) -> usize {
        self.sides[0].frames.len()
    }

    /// Whether no value differs, by the bytes alone.
    fn same_bytes(&self, a: &Mri, b: &Mri, threads: usize) -> bool {
        let (Some(x), Some(y)) = (Values::of(a), Values::of(b)) else {
            return false;
        };
        if x.kind != y.kind {
            return false;
        }
        let (Some(u), Some(v)) = (a.voxels.as_deref(), b.voxels.as_deref()) else {
            return false;
        };
        let same = || {
            u.par_chunks(1 << 20)
                .zip(v.par_chunks(1 << 20))
                .all(|(u, v)| u == v)
        };
        u.len() == v.len()
            && parallel(threads, same)
            && (x.kind != types::FLOAT
                || self.sides[0]
                    .frames
                    .iter()
                    .all(|f| f.all_of(threads, f32::is_finite)))
    }

    /// The columns from `first` on of both volumes: for each column its values, the row outermost and the frame innermost.
    fn gather(&self, first: usize, to: &mut [Vec<f32>; 2]) {
        let [w, h, d] = self.size;
        let (n, frames) = (BLOCK.min(w - first), self.frames());
        for (side, to) in self.sides.iter().zip(to) {
            to.resize(n * h * d * frames, 0.0);
            let mut run = [0f32; BLOCK];
            for (f, reading) in side.frames.iter().enumerate() {
                for z in 0..d {
                    for y in 0..h {
                        reading.read(first + w * (y + h * z), &mut run[..n]);
                        for (c, &v) in run[..n].iter().enumerate() {
                            to[((c * h + y) * d + z) * frames + f] = v;
                        }
                    }
                }
            }
        }
    }

    /// A piece of a frame's values compared, from its `start`th on.
    fn piece(&self, f: usize, start: usize, [a, b]: [&[f32]; 2], summed: bool, found: &mut Found) {
        let [w, h, _] = self.size;
        for (k, (&a, &b)) in a.iter().zip(b).enumerate() {
            let (plain, m) = measured(self.measure, a, b);
            let place = || {
                let k = start + k;
                [k % w, k / w % h, k / w / h, f]
            };
            found.filled += usize::from(a != 0.0 && b != 0.0);
            // (a percentage of two zeros is no number, and never the largest)
            if m != 0.0 && !m.is_nan() {
                let (theirs, ours) = (
                    found.theirs.map(|l| l.value),
                    found.ours.map(|l| l.value.abs()),
                );
                if theirs.is_none_or(|v| m >= v) || ours.is_none_or(|v| m.abs() >= v) {
                    found.meets(m, place());
                }
            }
            if plain.abs() > self.thresh {
                found.count += 1;
                if self.list {
                    found.listed.push((place(), plain, [a, b]));
                }
            }
            if summed && let Some(sums) = &mut found.whole {
                let is = |v: f64| v.fract() == 0.0 && v.abs() < WHOLE;
                if is(plain) && is(m) {
                    sums[0] += plain as i128 * plain as i128;
                    sums[1] += m as i128;
                } else {
                    found.whole = None;
                }
            }
        }
    }

    /// The sums over a block, added to those before it.
    fn add(&self, [a, b]: &[Vec<f32>; 2], sums: &mut Sums) {
        for (a, b) in a.chunks(self.frames()).zip(b.chunks(self.frames())) {
            let mut root = 0.0;
            for (&a, &b) in a.iter().zip(b) {
                let (d, m) = measured(self.measure, a, b);
                let square = mul64(d, d);
                sums.squares = add64(sums.squares, square);
                root = add64(root, square);
                if !self.roots {
                    sums.measures = add64(sums.measures, m);
                }
            }
            if self.roots {
                sums.measures = add64(sums.measures, sqrt64(root));
            }
        }
    }

    /// Every value compared, and the sums when they are asked for.
    fn whole(&self, threads: usize, summed: bool) -> (Found, Sums) {
        let n = self.size.iter().product::<usize>();
        let pieces: Vec<(usize, usize)> = (0..self.frames())
            .flat_map(|f| (0..n).step_by(PIECE).map(move |k| (f, k)))
            .collect();
        // (each thread's values on the heap: rayon's tasks wait for one another on their stacks)
        let room = || [vec![0f32; PIECE], vec![0f32; PIECE]];
        let one = |values: &mut [Vec<f32>; 2], &(f, k): &(usize, usize)| -> Found {
            let some = PIECE.min(n - k);
            for (side, to) in self.sides.iter().zip(values.iter_mut()) {
                side.frames[f].read(k, &mut to[..some]);
            }
            let mut found = Found {
                whole: Some([0; 2]),
                ..Default::default()
            };
            self.piece(
                f,
                k,
                [&values[0][..some], &values[1][..some]],
                summed,
                &mut found,
            );
            found
        };
        let none = || Found {
            whole: Some([0; 2]),
            ..Default::default()
        };
        let mut found = parallel(threads, || {
            pieces
                .par_iter()
                .map_init(room, one)
                .reduce(none, Found::with)
        });
        found.listed.sort_unstable_by_key(|l| l.0);
        if !summed {
            return (found, Sums::default());
        }
        // (no sum of whole measures is larger on its way than that of the squares)
        let short = found.whole.filter(|s| s[0] < EXACT && !self.roots);
        if let Some([squares, measures]) = short {
            return (
                found,
                Sums {
                    squares: squares as f64,
                    measures: measures as f64,
                },
            );
        }
        (found, self.sums())
    }

    /// The sums of rounded numbers, one after the other in FreeSurfer's order.
    fn sums(&self) -> Sums {
        let (mut sums, mut held) = (Sums::default(), <[Vec<f32>; 2]>::default());
        for first in (0..self.size[0]).step_by(BLOCK) {
            self.gather(first, &mut held);
            self.add(&held, &mut sums);
        }
        sums
    }

    /// The measure of every voxel of a frame, or the root of the squares over the frames.
    fn volume(&self, f: usize, first: usize, to: &mut [f32]) {
        let mut both = [vec![0f32; to.len()], vec![0f32; to.len()]];
        if !self.roots {
            for (side, to) in self.sides.iter().zip(&mut both) {
                side.frames[f].read(first, to);
            }
            for (to, (&a, &b)) in to.iter_mut().zip(both[0].iter().zip(&both[1])) {
                *to = narrow(measured(self.measure, a, b).1);
            }
            return;
        }
        let mut sums = vec![0f64; to.len()];
        for f in 0..self.frames() {
            for (side, to) in self.sides.iter().zip(&mut both) {
                side.frames[f].read(first, to);
            }
            for (s, (&a, &b)) in sums.iter_mut().zip(both[0].iter().zip(&both[1])) {
                let (d, _) = measured(self.measure, a, b);
                *s = add64(*s, mul64(d, d));
            }
        }
        for (to, s) in to.iter_mut().zip(sums) {
            *to = narrow(sqrt64(s));
        }
    }
}

/// The values of two volumes: what is asked of them, and whether they differ. Voxels that nothing asks for afterwards are
/// given back before a volume is written.
pub(super) fn compare(run: &mut Run, a: &mut Mri, b: &mut Mri) -> Result<(), Stop> {
    let o = run.o.clone();
    if o.imaginary && a.kind == types::FLOAT_COMPLEX {
        run.p.put_out(b"Compare imaginary units ...\n");
    }
    let (found, sums, largest) = met(run, a, b)?;
    let [c, r, s, f] = largest.at;
    let values = a.vox_per_vol as usize
        * if o.roots {
            1
        } else {
            a.nframes.max(0) as usize
        };
    let last = |more: bool, sides: [&mut Mri; 2]| {
        if !more && o.label.is_none() {
            sides.into_iter().for_each(|m| m.voxels = None);
        }
    };
    if !o.difference.is_empty() {
        let mut out = made(run, a, b, Kind::Difference)?;
        last(!o.suspicious.is_empty(), [a, b]);
        write(run, &mut out, &o.difference)?;
    }
    if !o.suspicious.is_empty() {
        let mut out = made(run, a, b, Kind::Suspicious)?;
        last(false, [a, b]);
        write(run, &mut out, &o.suspicious)?;
    }
    if !o.mean.is_empty() {
        mean(run, sums.measures, values, &o.mean)?;
    }
    let over = if run.p.mode().fix() {
        largest.value.abs()
    } else {
        largest.value
    } > o.thresh;
    if !over {
        return Ok(());
    }
    let line = doubles(
        &format!("maxdiff %12.8f at {c} {r} {s} {f}\n"),
        &[largest.value],
    );
    let mut said = [b"Volumes differ in pixel data\n", &line[..]].concat();
    let logged = [
        &line[..],
        format!("Volumes differ in pixel value\ndiffcount {}\n", found.count).as_bytes(),
    ]
    .concat();
    if found.count as i64 > i64::from(o.count_thresh) {
        return run.differ(status::VALUES, &said, &logged);
    }
    said.extend(
        format!(
            "But diff count does not exceed diff count thresh {}\n",
            o.count_thresh
        )
        .into_bytes(),
    );
    run.p.put_out(&said);
    super::report::write(run.p, &o, &logged)
}

/// The two volumes' values, side by side.
fn pair<'a>(run: &mut Run, a: &'a Mri, b: &'a Mri) -> Result<Pair<'a>, Stop> {
    let o = &run.o;
    let (imaginary, measure, thresh, list, roots) =
        (o.imaginary, o.measure(), o.thresh, o.verbose, o.roots);
    Ok(Pair {
        sides: [
            Frames::of(run.p, a, imaginary)?,
            Frames::of(run.p, b, imaginary)?,
        ],
        size: [a.geom.width, a.geom.height, a.geom.depth].map(|n| n.max(0) as usize),
        measure,
        thresh,
        list,
        roots,
    })
}

/// The comparison, with the lines that tell of it.
fn met(run: &mut Run, a: &Mri, b: &Mri) -> Result<(Found, Sums, Largest), Stop> {
    let o = run.o.clone();
    let threads = run.p.io_threads();
    let pair = pair(run, a, b)?;
    let summed = o.squares || o.root_mean || !o.mean.is_empty();
    let quick = !summed && o.measure() != Measure::Percent && pair.same_bytes(a, b, threads);
    let (found, sums) = if quick {
        Default::default()
    } else {
        pair.whole(threads, summed)
    };
    for (k, (at, d, v)) in found.listed.iter().enumerate() {
        let [c, r, s, f] = at;
        let head = format!("diff {:6} %12.8f at {c} {r} {s} {f}  %g %g\n", k + 1);
        run.p
            .put_out(&doubles(&head, &[*d, widen(v[0]), widen(v[1])]));
    }
    let largest = decided(run, &pair, &found);
    let [c, r, s, f] = largest.at;
    if o.watch {
        run.p.put_out(&doubles(
            &format!("maxdiff %f at {c} {r} {s} {f}\n"),
            &[largest.value],
        ));
    }
    if o.squares {
        run.p
            .put_out(&doubles("%f sum of squared differences\n", &[sums.squares]));
    }
    if o.root_mean {
        let mean = div64(sums.squares, found.filled as f64);
        run.p.put_out(&doubles(
            "%f root mean squared differences\n",
            &[sqrt64(mean)],
        ));
    }
    run.p
        .put_out(format!("diffcount {}\n", found.count).as_bytes());
    Ok((found, sums, largest))
}

/// The volumes that a comparison may write.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The measure at every voxel.
    Difference,
    /// The first volume, marked where the two differ.
    Suspicious,
}

fn made(run: &mut Run, a: &Mri, b: &Mri, kind: Kind) -> Result<Mri, Stop> {
    let threads = run.p.io_threads();
    let mut pair = pair(run, a, b)?;
    pair.roots &= kind == Kind::Difference;
    let mut out = like(
        run.p,
        a,
        types::FLOAT,
        if pair.roots { 1 } else { a.nframes },
    )?;
    for f in 0..out.nframes {
        let value = |(): &mut (), k: usize, to: &mut [f32]| {
            pair.volume(f as usize, k, to);
            if kind == Kind::Suspicious {
                let mut first = vec![0f32; to.len()];
                pair.sides[0].frames[f as usize].read(k, &mut first);
                for (to, v) in to.iter_mut().zip(first) {
                    *to = if *to == 0.0 { v } else { SUSPICIOUS };
                }
            }
        };
        store(run.p, &mut out, f, (threads, PIECE), || (), value)?;
    }
    Ok(out)
}

/// The largest difference that decides; FS-2098: FreeSurfer's, by the numbers with their signs from the first voxel's
/// plain difference (without its sign) on.
fn decided(run: &mut Run, pair: &Pair, found: &Found) -> Largest {
    let nothing = Largest {
        value: 0.0,
        at: [0; 4],
    };
    let ours = found.ours.unwrap_or(nothing);
    let mut first = [[0f32; 1]; 2];
    let some = pair.size.iter().product::<usize>() > 0 && pair.frames() > 0;
    if some {
        for (side, to) in pair.sides.iter().zip(&mut first) {
            side.frames[0].read(0, to);
        }
    }
    let plain = measured(pair.measure, first[0][0], first[1][0]).0.abs();
    let start = Largest {
        value: plain,
        at: [0; 4],
    };
    let theirs = found.theirs.filter(|l| l.value > plain).unwrap_or(start);
    let thresh = pair.thresh;
    if (theirs.value, theirs.at, theirs.value > thresh)
        != (ours.value, ours.at, ours.value.abs() > thresh)
        && !(theirs.value.is_nan() && ours.value.is_nan())
        && (theirs.value > thresh || ours.value.abs() > thresh)
    {
        let fix = run.p.mode().fix();
        let how = if fix {
            "the largest difference without its sign"
        } else {
            "the largest number, from the first voxel's plain difference on"
        };
        run.p.note(&FS_2098, how);
    }
    if run.p.mode().fix() { ours } else { theirs }
}

/// `--avg-diff`: the mean written; FS-2100: a count of 32 bits.
fn mean(run: &mut Run, sum: f64, count: usize, name: &[u8]) -> Result<(), Stop> {
    let short = count as i32;
    let mut n = count as f64;
    if short as usize != count {
        let fix = run.p.mode().fix();
        run.p.note(
            &FS_2100,
            if fix {
                "every value counted"
            } else {
                "the count of 32 bits"
            },
        );
        if !fix {
            n = f64::from(short);
        }
    }
    match CFile::open(name, b"w") {
        Ok(mut file) => {
            file.write_bytes(&doubles("%f\n", &[div64(sum, n)]));
            let _ = file.close();
        }
        Err(_) if run.p.mode().reproduce() => {
            run.p.note(&FS_2088, "FreeSurfer's crash (status 139)");
            return Err(CRASHED);
        }
        Err(_) => run.unwritten = true,
    }
    Ok(())
}

/// A volume written; the comparison goes on where it cannot be.
fn write(run: &mut Run, m: &mut Mri, name: &[u8]) -> Result<(), Stop> {
    if run.p.write_named(m, name)? != 0 {
        run.unwritten = true;
    }
    Ok(())
}

/// `--segdiff`: a label's voxels in both volumes, or every label's.
pub(super) fn label(run: &mut Run, a: &Mri, b: &Mri, label: i32, name: &[u8]) -> Result<(), Stop> {
    let all = label == -1;
    let what = if all {
        "all labels".to_owned()
    } else {
        format!("label {label}")
    };
    run.p
        .put_out(format!("\nComputing difference for {what} ...\n").as_bytes());
    let sides = [Frames::of(run.p, a, false)?, Frames::of(run.p, b, false)?];
    let mut out = like(run.p, a, types::INT, a.nframes)?;
    let threads = run.p.io_threads();
    let mut n = [0usize; 4];
    for (f, (x, y)) in sides[0].frames.iter().zip(&sides[1].frames).enumerate() {
        let both = |k: usize, n: usize| {
            [x, y].map(|side| {
                let mut v = vec![0f32; n];
                side.read(k, &mut v);
                v
            })
        };
        let mut kinds = vec![0u8; x.count()];
        in_pieces(threads, &mut kinds, |k, to| {
            let [a, b] = both(k, to.len());
            for (to, (a, b)) in to.iter_mut().zip(a.into_iter().zip(b)) {
                // (one label is looked for among whole numbers, a value's fraction cut off)
                *to = if all {
                    u8::from(a != b)
                } else {
                    u8::from(whole(a) == label) + 2 * u8::from(whole(b) == label)
                };
            }
        });
        kinds.iter().for_each(|&k| n[usize::from(k)] += 1);
        store(
            run.p,
            &mut out,
            f as i32,
            (threads, PIECE),
            || (),
            |(), k, to| {
                let [a, _] = both(k, to.len());
                for ((to, a), &kind) in to.iter_mut().zip(a).zip(&kinds[k..]) {
                    *to = if all && kind > 0 { a } else { f32::from(kind) };
                }
            },
        )?;
    }
    let text = if all {
        format!("\nDiff:\n{}  identical\n{}  different\n", n[0], n[1])
    } else {
        let (x, y) = (n[1] + n[3], n[2] + n[3]);
        format!(
            "\nDiff on label {label}\n{}  identical\n{}  only in first\n{}  only in second\n{y} - {x} = {} difference (second-first)\n",
            n[3],
            n[1],
            n[2],
            y as i64 - x as i64
        )
    };
    run.p.put_out(text.as_bytes());
    write(run, &mut out, name)
}

/// `--merge-edits`: the edited volume's value put where it is not the old one's; how many.
pub(super) fn merged(p: &mut Process, out: &mut Mri, old: &Mri, edited: &Mri) -> Result<i32, Stop> {
    let mut count = 0;
    let g = &out.geom;
    let (w, h, d) = (g.width, g.height, g.depth);
    for f in 0..out.nframes {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let (Some(was), Some(is)) = (
                        old.inside_vox_val(x, y, z, f),
                        edited.inside_vox_val(x, y, z, f),
                    ) else {
                        continue;
                    };
                    if was != is {
                        p.mri_set_vox_val(out, x, y, z, f, is, 0)?;
                        count += 1;
                    }
                }
            }
        }
    }
    Ok(count)
}
