// SPDX-License-Identifier: Apache-2.0
//! The volume of every label corrected for the partial volumes at its border: `MRIsegBorder` with six
//! neighbours and `MRIvoxelsInLabelWithPartialVolumeEffects` (`specs/freesurfer-volume.md` §56, §37),
//! for all labels in one pass.
//!
//! FreeSurfer goes through the volume for each label, and at each voxel on its border through the 15 x 15
//! x 15 voxels around it. A border voxel is shared between its own label and one neighbour label, and
//! what it gives to each does not depend on which one is asked for: so each is worked out once
//! ([`Shares`]). What it needs are the counts and mean intensities of a few labels in its window. For
//! intensities that are small integers (every volume of bytes) a window's sums are exact in any order:
//! the volume is cut into cubes, and in each the sums of one label slide along the rows and the slices,
//! an addition and a subtraction for 15 voxels, whole rows at a time. Of other intensities the windows
//! are summed one by one in FreeSurfer's order. The volumes are then added up in FreeSurfer's order, as
//! each addition rounds.

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::sse::{add32, div32, mul32, sub32};
use rayon::prelude::*;

use super::statistics::all_same;
use crate::bits::Bits;
use crate::segmentation::{COLUMNS, Code, NONE, Segmentation, Work, parallel, turned};
use crate::voxels::Reading;

/// The voxels with a neighbour, one step away along an axis, of another label.
pub struct Border {
    pub voxels: Bits,
    /// How many such neighbours there are.
    pub neighbours: u64,
}

/// Finds the [`Border`].
pub struct FindBorder {
    pub threads: usize,
}

impl Work for FindBorder {
    type Out = Border;

    fn run<C: Code>(self, seg: &Segmentation) -> Border {
        let size @ [w, h, d] = seg.size;
        let mut voxels = Bits::none(size.map(|n| n as i32));
        let words = voxels.words_of_row();
        let slice = |z: usize, words_of_slice: &mut [u64]| -> u64 {
            let read = |y: usize, z: usize, to: &mut [C]| seg.read(w * (y + h * z), to);
            let mut rows = vec![C::default(); 5 * w];
            let (row, others) = rows.split_at_mut(w);
            let mut unlike = vec![0u8; w];
            let mut found = 0;
            for (y, words) in words_of_slice.chunks_mut(words).enumerate() {
                read(y, z, row);
                let beside = [
                    (y > 0, y.wrapping_sub(1), z),
                    (y + 1 < h, y + 1, z),
                    (z > 0, y, z.wrapping_sub(1)),
                    (z + 1 < d, y, z + 1),
                ];
                for ((there, y, z), to) in beside.into_iter().zip(others.chunks_mut(w)) {
                    if there {
                        read(y, z, to);
                    } else {
                        to.copy_from_slice(row);
                    }
                }
                wide::run(Compare {
                    row,
                    others,
                    unlike: &mut unlike,
                });
                for (word, unlike) in words.iter_mut().zip(unlike.chunks(64)) {
                    for (k, &n) in unlike.iter().enumerate() {
                        *word |= u64::from(n != 0) << k;
                        found += u64::from(n);
                    }
                }
            }
            found
        };
        let neighbours = parallel(self.threads, || {
            let slices = voxels.words_mut().par_chunks_mut((words * h).max(1));
            slices.enumerate().map(|(z, s)| slice(z, s)).sum()
        });
        Border { voxels, neighbours }
    }
}

/// How many of a row's voxels' six neighbours have another code.
struct Compare<'a, C> {
    row: &'a [C],
    /// The rows beside it, one after the other.
    others: &'a [C],
    unlike: &'a mut [u8],
}

impl<C: Code> Kernel for Compare<'_, C> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let w = self.row.len();
        self.unlike.fill(0);
        for other in self.others.chunks_exact(w) {
            for ((n, a), b) in self.unlike.iter_mut().zip(self.row).zip(other) {
                *n += u8::from(a != b);
            }
        }
        let (before, after) = (&self.row[..w - 1], &self.row[1..]);
        for ((n, a), b) in self.unlike[1..].iter_mut().zip(after).zip(before) {
            *n += u8::from(a != b);
        }
        for ((n, a), b) in self.unlike[..w - 1].iter_mut().zip(before).zip(after) {
            *n += u8::from(a != b);
        }
    }
}

/// What a voxel on the border gives: `part` of it to its own label and the rest to a neighbour's.
#[derive(Clone, Copy, Debug)]
struct Share {
    /// The neighbour's code with [`OWN`] and [`OTHER`] where they get something.
    to: u32,
    part: f32,
}

const OWN: u32 = 1 << 31;
const OTHER: u32 = 1 << 30;
const CODE: u32 = OTHER - 1;
/// A voxel that gives nothing, or that no wanted label needs.
const NOTHING: Share = Share { to: 0, part: 0.0 };

/// The half width of the windows, and their width.
const REACH: usize = 7;
const WINDOW: usize = 2 * REACH + 1;
/// A cube of voxels worked through together, and with the windows around it.
const CUBE: usize = 32;
const PADDED: usize = CUBE + 2 * REACH;

/// The corrected volume of every wanted label.
pub struct Volumes<'a> {
    pub border: &'a Border,
    pub intensity: &'a Reading<'a>,
    /// Every intensity, where all are whole numbers from 0 to 255 or to larger ones.
    pub whole: Whole,
    pub wanted: &'a [bool],
    /// The volume of a voxel.
    pub voxel: f32,
    /// Whether the neighbours come from `MRIsegBorder`'s lists of six.
    pub lists: bool,
    /// The labels that take part: from 0 to below this one.
    pub limit: i32,
    /// Set when a voxel's own label is not one of them: FreeSurfer has no mean for it.
    pub below: &'a AtomicBool,
    pub threads: usize,
}

/// What is known of the intensities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whole {
    /// Whole numbers from 0 to 255: a window's sum and count fit in 32 bits.
    Bytes,
    /// Whole numbers whose sums in a window are exact in `float`.
    Small,
    No,
}

/// The largest whole number whose sum over a window is exact in `float`.
const LARGEST: f32 = ((1 << 24) / (WINDOW * WINDOW * WINDOW)) as f32;

impl Whole {
    pub fn of(values: &Reading<'_>, count: usize, threads: usize) -> Whole {
        if values.bytes().is_some() {
            return Whole::Bytes;
        }
        const PIECE: usize = 1 << 16;
        let whole = parallel(threads, || {
            (0..count.div_ceil(PIECE)).into_par_iter().all(|k| {
                let start = k * PIECE;
                let mut part = vec![0f32; PIECE.min(count - start)];
                values.read(start, &mut part);
                let each = part.iter();
                each.fold(true, |all, v| {
                    all & (v.abs() <= LARGEST) & (v.trunc() == *v)
                })
            })
        });
        if whole { Whole::Small } else { Whole::No }
    }
}

impl Work for Volumes<'_> {
    type Out = Vec<f32>;

    fn run<C: Code>(self, seg: &Segmentation) -> Vec<f32> {
        let size = seg.size;
        let shares = Shares {
            seg,
            border: &self.border.voxels,
            of: &self,
        };
        let cubes: Vec<[usize; 3]> = (0..size[2])
            .step_by(CUBE)
            .flat_map(|z| (0..size[1]).step_by(CUBE).map(move |y| [y, z]))
            .flat_map(|[y, z]| (0..size[0]).step_by(CUBE).map(move |x| [x, y, z]))
            .collect();
        // the shares of the voxels of the border, in the order of their bits
        let ranks = Ranks::of(&self.border.voxels);
        let mut all = vec![NOTHING; ranks.count];
        let found: Vec<Vec<(u32, Share)>> = parallel(self.threads, || {
            let each = cubes.into_par_iter();
            each.map_init(Room::<C>::new, |room, at| match self.whole {
                Whole::Bytes => shares.of_cube::<C, u32>(room, at, &ranks),
                Whole::Small => shares.of_cube::<C, i64>(room, at, &ranks),
                Whole::No => shares.of_cube_in_order(room, at, &ranks),
            })
            .collect()
        });
        for (at, share) in found.into_iter().flatten() {
            all[at as usize] = share;
        }
        self.add_up::<C>(seg, &ranks, &all)
    }
}

/// How many voxels of a set come before each word of its bits.
struct Ranks {
    before: Vec<u32>,
    count: usize,
}

impl Ranks {
    fn of(set: &Bits) -> Ranks {
        let mut count = 0;
        let before = set.words().iter().map(|w| {
            let before = count;
            count += w.count_ones();
            before
        });
        let before = before.collect();
        Ranks {
            before,
            count: count as usize,
        }
    }
}

impl Volumes<'_> {
    /// Every label's volume, its voxels added in FreeSurfer's order.
    fn add_up<C: Code>(&self, seg: &Segmentation, ranks: &Ranks, shares: &[Share]) -> Vec<f32> {
        let mut volumes = vec![0f32; self.wanted.len()];
        let Some(mut part) = seg.bounds(self.wanted, self.threads) else {
            return volumes;
        };
        // (a voxel beside a wanted label's gives to it)
        for (axis, &n) in part.iter_mut().zip(&seg.size) {
            *axis = [axis[0].saturating_sub(1), (axis[1] + 1).min(n)];
        }
        let [columns, rows, slices] = part.map(|[from, to]| to - from);
        let set = &self.border.voxels;
        let mut codes = vec![C::default(); COLUMNS * rows * slices];
        // the place of each voxel's share, NONE off the border
        let mut places = vec![NONE; COLUMNS * rows * slices];
        let mut marked = vec![false; COLUMNS * rows];
        for x in (0..columns).step_by(COLUMNS) {
            let few = (part[0][0] + x, COLUMNS.min(columns - x));
            turned(seg.size, part, few, &mut codes, |k, row| seg.read(k, row));
            for z in 0..slices {
                for y in 0..rows {
                    let at = [few.0, part[1][0] + y, part[2][0] + z].map(|n| n as i32);
                    let (mut left, mut rank) = set.few(at, few.1, &ranks.before);
                    while left != 0 {
                        let c = left.trailing_zeros() as usize;
                        places[(c * rows + y) * slices + z] = rank;
                        marked[c * rows + y] = true;
                        rank += 1;
                        left &= left - 1;
                    }
                }
            }
            let runs = codes[..few.1 * rows * slices].chunks(slices);
            for ((codes, places), marked) in runs.zip(places.chunks_mut(slices)).zip(&mut marked) {
                let marked = std::mem::replace(marked, false);
                if !marked && !self.wanted[codes[0].index()] && all_same(codes) {
                    continue;
                }
                for (c, place) in codes.iter().zip(places) {
                    let own = c.index();
                    if *place == NONE {
                        if self.wanted[own] {
                            volumes[own] += self.voxel;
                        }
                        continue;
                    }
                    let share = shares[std::mem::replace(place, NONE) as usize];
                    let mut give = |to: usize, part: f32| {
                        if self.wanted[to] {
                            volumes[to] = add32(mul32(self.voxel, part), volumes[to]);
                        }
                    };
                    if share.to & OWN != 0 {
                        give(own, share.part);
                    }
                    if share.to & OTHER != 0 {
                        give((share.to & CODE) as usize, sub32(1.0, share.part));
                    }
                }
            }
        }
        volumes
    }
}

/// A window's sum and count of a label's voxels in one number: the sum times 4096, and the count.
trait Packed: Copy + Default + Send + 'static {
    fn of(value: f32) -> Self;
    fn plus(self, other: Self) -> Self;
    fn minus(self, other: Self) -> Self;
    /// The sum and the count.
    fn parts(self) -> (f32, u32);
}

impl Packed for u32 {
    #[inline(always)]
    fn of(value: f32) -> u32 {
        // (a byte: 255 times 3375 voxels is below 2^20)
        ((value as i32) << 12) as u32 + 1
    }
    #[inline(always)]
    fn plus(self, other: u32) -> u32 {
        self.wrapping_add(other)
    }
    #[inline(always)]
    fn minus(self, other: u32) -> u32 {
        self.wrapping_sub(other)
    }
    fn parts(self) -> (f32, u32) {
        ((self >> 12) as f32, self & 4095)
    }
}

impl Packed for i64 {
    #[inline(always)]
    fn of(value: f32) -> i64 {
        (i64::from(value as i32) << 12) + 1
    }
    #[inline(always)]
    fn plus(self, other: i64) -> i64 {
        self + other
    }
    #[inline(always)]
    fn minus(self, other: i64) -> i64 {
        self - other
    }
    fn parts(self) -> (f32, u32) {
        ((self >> 12) as f32, (self & 4095) as u32)
    }
}

/// A voxel whose share is asked for.
struct Asking {
    /// Its place in the padded cube.
    at: [usize; 3],
    rank: u32,
    own: u32,
    /// Its answers: its own label's, then those of its [`Asking::others`] neighbour labels.
    first: usize,
    others: usize,
}

/// A label's mean and count in a voxel's window.
#[derive(Clone, Copy, Default)]
struct Answer {
    code: u32,
    /// Whether one of the voxel's six neighbours has the label.
    beside: bool,
    count: u32,
    mean: f32,
}

/// The questions about one label: the voxel's place, and that of the answer.
#[derive(Default)]
struct Label {
    code: u32,
    places: Vec<([usize; 3], usize)>,
}

/// What a thread works in.
struct Room<C> {
    codes: Vec<C>,
    small: Vec<u32>,
    large: Vec<i64>,
    values: Vec<f32>,
    row: Vec<f32>,
    asking: Vec<Asking>,
    answers: Vec<Answer>,
    labels: Vec<Label>,
    used: usize,
    /// Each code's place in `labels`, or in a window's sums.
    of_code: Vec<u32>,
    work: Vec<u32>,
    large_work: Vec<i64>,
}

impl<C: Code> Room<C> {
    fn new() -> Room<C> {
        Room {
            codes: Vec::new(),
            small: Vec::new(),
            large: Vec::new(),
            values: Vec::new(),
            row: Vec::new(),
            asking: Vec::new(),
            answers: Vec::new(),
            labels: Vec::new(),
            used: 0,
            of_code: Vec::new(),
            work: Vec::new(),
            large_work: Vec::new(),
        }
    }
}

/// The buffers of a kind of packed number.
trait Buffers<P> {
    fn packed(&mut self) -> &mut Vec<P>;
    fn work(&mut self) -> &mut Vec<P>;
}

impl<C> Buffers<u32> for Room<C> {
    fn packed(&mut self) -> &mut Vec<u32> {
        &mut self.small
    }
    fn work(&mut self) -> &mut Vec<u32> {
        &mut self.work
    }
}

impl<C> Buffers<i64> for Room<C> {
    fn packed(&mut self) -> &mut Vec<i64> {
        &mut self.large
    }
    fn work(&mut self) -> &mut Vec<i64> {
        &mut self.large_work
    }
}

/// Works out the shares of the border's voxels, a cube at a time.
struct Shares<'a> {
    seg: &'a Segmentation,
    border: &'a Bits,
    of: &'a Volumes<'a>,
}

impl Shares<'_> {
    fn takes_part(&self, code: usize) -> bool {
        (0..self.of.limit).contains(&self.seg.labels[code])
    }

    /// The padded cube's rows: `row` gives the place of the row in the volume, the columns read of it, and
    /// the place of the row in the cube. A window over the volume's edge counts the edge's voxels again.
    fn rows(&self, [x, y, z]: [usize; 3], mut row: impl FnMut(usize, usize)) {
        let [w, h, _] = self.seg.size;
        let inside = |from: usize, i: usize, n: usize| (from + i).saturating_sub(REACH).min(n - 1);
        for k in 0..PADDED {
            for j in 0..PADDED {
                let at = w * (inside(y, j, h) + h * inside(z, k, self.seg.size[2]));
                row(at, PADDED * (j + PADDED * k));
            }
        }
        debug_assert!(x < w);
    }

    /// Reads a padded cube of `values` by its rows.
    fn padded<T: Copy + Default>(
        &self,
        at: [usize; 3],
        to: &mut Vec<T>,
        read: impl Fn(usize, &mut [T]),
    ) {
        to.resize(PADDED * PADDED * PADDED, T::default());
        let w = self.seg.size[0];
        // the columns there are, and where they stand in a row
        let (first, last) = (at[0].saturating_sub(REACH), (at[0] + CUBE + REACH).min(w));
        let start = first + REACH - at[0];
        let end = start + last - first;
        self.rows(at, |from, row| {
            let row = &mut to[row..][..PADDED];
            read(from + first, &mut row[start..end]);
            let (left, right) = (row[start], row[end - 1]);
            row[..start].fill(left);
            row[end..].fill(right);
        });
    }

    /// The voxels of the cube's border that a wanted label asks for, with their labels to look at.
    fn ask<C: Code>(&self, room: &mut Room<C>, at @ [x0, y0, z0]: [usize; 3], ranks: &Ranks) {
        let [w, h, d] = self.seg.size;
        room.asking.clear();
        room.answers.clear();
        let (word, shift) = (x0 / 64, x0 % 64);
        let mask = (1u64 << CUBE) - 1;
        let mut read = false;
        debug_assert!(x0 < w);
        for z in z0..(z0 + CUBE).min(d) {
            for y in y0..(y0 + CUBE).min(h) {
                let k = self.border.row_at(y as i32, z as i32) + word;
                let bits = self.border.words()[k];
                let mut left = bits >> shift & mask;
                if left == 0 {
                    continue;
                }
                if !std::mem::replace(&mut read, true) {
                    let mut codes = std::mem::take(&mut room.codes);
                    self.padded(at, &mut codes, |k, row| self.seg.read(k, row));
                    room.codes = codes;
                }
                let mut rank = ranks.before[k] + (bits & ((1 << shift) - 1)).count_ones();
                while left != 0 {
                    let x = left.trailing_zeros() as usize;
                    left &= left - 1;
                    let place = [x + REACH, y - y0 + REACH, z - z0 + REACH];
                    self.ask_one(room, place, rank);
                    rank += 1;
                }
            }
        }
    }

    fn ask_one<C: Code>(&self, room: &mut Room<C>, at @ [x, y, z]: [usize; 3], rank: u32) {
        let k = x + PADDED * (y + PADDED * z);
        let own = room.codes[k];
        let first = room.answers.len();
        room.answers.push(Answer {
            code: own.index() as u32,
            ..Answer::default()
        });
        let mut wanted = self.of.wanted[own.index()];
        let mut last = own;
        let mut listed = 0;
        for (dz, dy) in (0..3).flat_map(|z| (0..3).map(move |y| (z, y))) {
            let row = k + PADDED * (dy + PADDED * dz) - PADDED * (1 + PADDED) - 1;
            for (dx, &code) in room.codes[row..row + 3].iter().enumerate() {
                let beside =
                    usize::from(dx != 1) + usize::from(dy != 1) + usize::from(dz != 1) == 1;
                // (at the volume's edge a neighbour that is not there is the voxel itself)
                if code == own || code == last && !beside {
                    continue;
                }
                last = code;
                listed += usize::from(beside);
                if !self.takes_part(code.index()) {
                    continue;
                }
                wanted |= beside && self.of.wanted[code.index()];
                let code = code.index() as u32;
                match room.answers[first + 1..]
                    .iter_mut()
                    .find(|a| a.code == code)
                {
                    Some(answer) => answer.beside |= beside,
                    None => room.answers.push(Answer {
                        code,
                        beside,
                        ..Answer::default()
                    }),
                }
            }
        }
        // (the places for neighbours that FreeSurfer leaves empty hold 0, as if label 0 were beside)
        if self.of.lists && listed < 6 {
            let zero = room.answers[first + 1..].iter_mut();
            for a in zero.filter(|a| self.seg.labels[a.code as usize] == 0) {
                a.beside = true;
                wanted |= self.of.wanted[a.code as usize];
            }
        }
        if !wanted {
            room.answers.truncate(first);
            return;
        }
        if !self.takes_part(own.index()) {
            self.of.below.store(true, Ordering::Relaxed);
        }
        room.answers[first + 1..].sort_unstable_by_key(|a| a.code);
        room.asking.push(Asking {
            at,
            rank,
            own: own.index() as u32,
            first,
            others: room.answers.len() - first - 1,
        });
    }

    /// The shares of a cube's voxels, for intensities whose sums are exact.
    fn of_cube<C: Code, P: Packed>(
        &self,
        room: &mut Room<C>,
        at: [usize; 3],
        ranks: &Ranks,
    ) -> Vec<(u32, Share)>
    where
        Room<C>: Buffers<P>,
    {
        self.ask(room, at, ranks);
        if room.asking.is_empty() {
            return Vec::new();
        }
        // the questions by label
        room.of_code.resize(self.of.wanted.len(), NONE);
        room.used = 0;
        for a in &room.asking {
            for k in a.first..=a.first + a.others {
                let code = room.answers[k].code;
                let label = &mut room.of_code[code as usize];
                if *label == NONE {
                    *label = room.used as u32;
                    if room.labels.len() == room.used {
                        room.labels.push(Label::default());
                    }
                    room.labels[room.used].code = code;
                    room.labels[room.used].places.clear();
                    room.used += 1;
                }
                room.labels[*label as usize].places.push((a.at, k));
            }
        }
        let mut packed = std::mem::take(Buffers::<P>::packed(room));
        let mut work = std::mem::take(Buffers::<P>::work(room));
        let mut floats = std::mem::take(&mut room.row);
        floats.resize(PADDED, 0.0);
        let floats = std::cell::RefCell::new(floats);
        self.padded(at, &mut packed, |k, row: &mut [P]| {
            let mut floats = floats.borrow_mut();
            let floats = &mut floats[..row.len()];
            self.of.intensity.read(k, floats);
            for (to, &v) in row.iter_mut().zip(&*floats) {
                *to = P::of(v);
            }
        });
        room.row = floats.into_inner();
        for label in &room.labels[..room.used] {
            room.of_code[label.code as usize] = NONE;
            wide::run(Slide {
                codes: &room.codes,
                packed: &packed,
                label,
                answers: &mut room.answers,
                work: &mut work,
            });
        }
        let out = room.asking.iter().map(|a| {
            let [x, y, z] = a.at;
            let value = packed[x + PADDED * (y + PADDED * z)].parts().0;
            (a.rank, share(a, &room.answers[a.first..], value))
        });
        let out = out.collect();
        *Buffers::<P>::packed(room) = packed;
        *Buffers::<P>::work(room) = work;
        out
    }

    /// [`Shares::of_cube`] for any intensities: every window summed in FreeSurfer's order, columns
    /// outermost and slices innermost.
    fn of_cube_in_order<C: Code>(
        &self,
        room: &mut Room<C>,
        at: [usize; 3],
        ranks: &Ranks,
    ) -> Vec<(u32, Share)> {
        self.ask(room, at, ranks);
        if room.asking.is_empty() {
            return Vec::new();
        }
        let mut values = std::mem::take(&mut room.values);
        self.padded(at, &mut values, |k, row| self.of.intensity.read(k, row));
        // the cube with its slices innermost: codes and values
        let turned_place = |[x, y, z]: [usize; 3]| z + PADDED * (y + PADDED * x);
        let mut codes = vec![C::default(); values.len()];
        let mut turned = vec![0f32; values.len()];
        for z in 0..PADDED {
            for y in 0..PADDED {
                let row = PADDED * (y + PADDED * z);
                for x in 0..PADDED {
                    let to = turned_place([x, y, z]);
                    (codes[to], turned[to]) = (room.codes[row + x], values[row + x]);
                }
            }
        }
        // (the voxels of the other labels are added where nobody looks)
        room.of_code.resize(self.of.wanted.len(), 0);
        room.of_code.fill(0);
        let mut out = Vec::with_capacity(room.asking.len());
        let mut sums = [(0f32, 0u32); 28];
        for a in &room.asking {
            let answers = &mut room.answers[a.first..=a.first + a.others];
            for (k, answer) in (1..).zip(&*answers) {
                room.of_code[answer.code as usize] = k;
            }
            sums[..=answers.len()].fill((0.0, 0));
            let [x, y, z] = a.at;
            for dx in x - REACH..=x + REACH {
                for dy in y - REACH..=y + REACH {
                    let run = turned_place([dx, dy, z - REACH]);
                    let run = codes[run..run + WINDOW]
                        .iter()
                        .zip(&turned[run..run + WINDOW]);
                    for (code, &v) in run {
                        let sum = &mut sums[room.of_code[code.index()] as usize];
                        *sum = (add32(v, sum.0), sum.1 + 1);
                    }
                }
            }
            for (answer, &(sum, count)) in answers.iter_mut().zip(&sums[1..]) {
                room.of_code[answer.code as usize] = 0;
                (answer.count, answer.mean) = (count, div32(sum, count as f32));
            }
            out.push((a.rank, share(a, answers, turned[turned_place(a.at)])));
        }
        room.of_code.fill(NONE);
        room.values = values;
        out
    }
}

/// What a border voxel of intensity `value` gives to its own label and to a neighbour's: the neighbour
/// is, of the labels around it whose mean lies on the other side of its intensity than its own label's,
/// the first of the most voxels in the window.
fn share(asking: &Asking, answers: &[Answer], value: f32) -> Share {
    let own = answers[0].mean;
    let mut neighbour: Option<&Answer> = None;
    for a in &answers[1..=asking.others] {
        let across = mul32(sub32(a.mean, value), sub32(own, value)) < 0.0;
        if across && neighbour.is_none_or(|n| a.count > n.count) {
            neighbour = Some(a);
        }
    }
    debug_assert_eq!(asking.own, answers[0].code);
    let Some(n) = neighbour else {
        return Share { to: OWN, part: 1.0 };
    };
    let part = div32(sub32(value, n.mean), sub32(own, n.mean));
    let part = if part > 1.0 { 1.0 } else { part };
    if part < 0.0 {
        return NOTHING;
    }
    let to = OWN | n.code | if n.beside { OTHER } else { 0 };
    Share { to, part }
}

/// The sums of one label's voxels over the windows of the voxels that ask for them.
struct Slide<'a, C, P> {
    codes: &'a [C],
    packed: &'a [P],
    label: &'a Label,
    answers: &'a mut [Answer],
    work: &'a mut Vec<P>,
}

impl<C: Code, P: Packed> Kernel for Slide<'_, C, P> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let code = C::new(self.label.code);
        let places = &self.label.places;
        // the box of the voxels that ask
        let (mut low, mut high) = ([usize::MAX; 3], [0; 3]);
        for (at, _) in places {
            for k in 0..3 {
                low[k] = low[k].min(at[k]);
                high[k] = high[k].max(at[k]);
            }
        }
        let first = low.map(|n| n - REACH);
        let columns = high[0] - low[0] + WINDOW;
        let [rows, slices] = [1, 2].map(|k| high[k] - low[k] + 1);
        let (rows_in, slices_in) = (rows + WINDOW - 1, slices + WINDOW - 1);
        // each slice's rows summed by 15, the running sums of a plane, a slice's own voxels
        let plane = rows * columns;
        self.work.clear();
        let room = plane * (slices_in + 1) + rows_in * columns + columns;
        self.work.resize(room, P::default());
        let (summed, rest) = self.work.split_at_mut(plane * slices_in);
        let (run, rest) = rest.split_at_mut(plane);
        let (own, sum) = rest.split_at_mut(rows_in * columns);
        for (s, summed) in summed.chunks_exact_mut(plane).enumerate() {
            for (r, own) in own.chunks_exact_mut(columns).enumerate() {
                let from = first[0] + PADDED * (first[1] + r + PADDED * (first[2] + s));
                let codes = &self.codes[from..][..columns];
                let packed = &self.packed[from..][..columns];
                for ((to, c), &v) in own.iter_mut().zip(codes).zip(packed) {
                    *to = if *c == code { v } else { P::default() };
                }
            }
            sum.fill(P::default());
            for row in own.chunks_exact(columns).take(WINDOW - 1) {
                add(sum, row);
            }
            for (r, to) in summed.chunks_exact_mut(columns).enumerate() {
                add(sum, &own[(r + WINDOW - 1) * columns..][..columns]);
                to.copy_from_slice(sum);
                take(sum, &own[r * columns..][..columns]);
            }
        }
        for slice in summed.chunks_exact(plane).take(WINDOW - 1) {
            add(run, slice);
        }
        let mut left = &places[..];
        for s in 0..slices {
            add(run, &summed[(s + WINDOW - 1) * plane..][..plane]);
            // (the voxels ask in the order of their slices)
            while let Some(((at, answer), rest)) = left.split_first() {
                if at[2] - low[2] != s {
                    break;
                }
                left = rest;
                let from = (at[1] - low[1]) * columns + at[0] - low[0];
                let window = &run[from..from + WINDOW];
                let total = window.iter().fold(P::default(), |a, &b| a.plus(b));
                let (sum, count) = total.parts();
                let to = &mut self.answers[*answer];
                (to.count, to.mean) = (count, sum / count as f32);
            }
            take(run, &summed[s * plane..][..plane]);
        }
    }
}

#[inline(always)]
fn add<P: Packed>(to: &mut [P], from: &[P]) {
    for (a, &b) in to.iter_mut().zip(from) {
        *a = a.plus(b);
    }
}

#[inline(always)]
fn take<P: Packed>(to: &mut [P], from: &[P]) {
    for (a, &b) in to.iter_mut().zip(from) {
        *a = a.minus(b);
    }
}
