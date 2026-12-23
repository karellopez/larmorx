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
/// The columns, rows and slices of a block worked through together, and with the windows around it: rows
/// of 64, whole vectors of any width.
const BLOCK: [usize; 3] = [48, 32, 32];
const PADDED: [usize; 3] = [64, BLOCK[1] + 2 * REACH, BLOCK[2] + 2 * REACH];
/// The numbers of a row worked on together.
const LANES: usize = 16;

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
        let blocks: Vec<[usize; 3]> = (0..size[2])
            .step_by(BLOCK[2])
            .flat_map(|z| (0..size[1]).step_by(BLOCK[1]).map(move |y| [y, z]))
            .flat_map(|[y, z]| (0..size[0]).step_by(BLOCK[0]).map(move |x| [x, y, z]))
            .collect();
        // the shares of the voxels of the border, in the order of their bits
        let ranks = Ranks::of(&self.border.voxels);
        let mut all = vec![NOTHING; ranks.count];
        let found: Vec<Vec<(u32, Share)>> = parallel(self.threads, || {
            let each = blocks.into_par_iter();
            each.map_init(Room::<C>::new, |room, at| match self.whole {
                Whole::Bytes => shares.of_block::<C, u32>(room, at, &ranks),
                Whole::Small => shares.of_block::<C, i64>(room, at, &ranks),
                Whole::No => shares.of_block_in_order(room, at, &ranks),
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
    fn of_byte(value: u8) -> Self;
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
    fn of_byte(value: u8) -> u32 {
        (u32::from(value) << 12) + 1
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
    fn of_byte(value: u8) -> i64 {
        (i64::from(value) << 12) + 1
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
    /// Its place in the padded block.
    at: [usize; 3],
    rank: u32,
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
    /// The block's labels, ascending.
    labels: Vec<Label>,
    used: usize,
    /// Each code's bit among 64 of the block's labels, or its place in a window's sums.
    of_code: Vec<u64>,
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

/// The place in a padded block.
#[inline(always)]
fn place([x, y, z]: [usize; 3]) -> usize {
    x + PADDED[0] * (y + PADDED[1] * z)
}

impl Shares<'_> {
    fn takes_part(&self, code: usize) -> bool {
        (0..self.of.limit).contains(&self.seg.labels[code])
    }

    /// Reads a padded block by its rows. A window over the volume's edge counts the edge's voxels again.
    fn padded<T: Copy + Default>(
        &self,
        at: [usize; 3],
        to: &mut Vec<T>,
        mut read: impl FnMut(usize, &mut [T]),
    ) {
        let [w, h, d] = self.seg.size;
        to.resize(PADDED.iter().product(), T::default());
        // the columns there are, and where they stand in a row
        let first = at[0].saturating_sub(REACH);
        let start = first + REACH - at[0];
        let last = (at[0] + PADDED[0] - REACH).min(w);
        let end = start + last - first;
        let inside = |from: usize, i: usize, n: usize| (from + i).saturating_sub(REACH).min(n - 1);
        for (k, row) in to.chunks_exact_mut(PADDED[0]).enumerate() {
            let [y, z] = [
                inside(at[1], k % PADDED[1], h),
                inside(at[2], k / PADDED[1], d),
            ];
            read(w * (y + h * z) + first, &mut row[start..end]);
            let (left, right) = (row[start], row[end - 1]);
            row[..start].fill(left);
            row[end..].fill(right);
        }
    }

    /// The voxels of the block's border that a wanted label asks for, with the labels to look at.
    fn ask<C: Code>(&self, room: &mut Room<C>, at: [usize; 3], ranks: &Ranks) {
        let size = self.seg.size;
        room.asking.clear();
        room.answers.clear();
        room.used = 0;
        let few = BLOCK[0].min(size[0] - at[0]);
        let mut labels = None;
        for z in 0..BLOCK[2].min(size[2] - at[2]) {
            for y in 0..BLOCK[1].min(size[1] - at[1]) {
                let row = [at[0], at[1] + y, at[2] + z].map(|n| n as i32);
                let (mut left, mut rank) = self.border.few(row, few, &ranks.before);
                if left == 0 {
                    continue;
                }
                let bits = *labels.get_or_insert_with(|| {
                    let mut codes = std::mem::take(&mut room.codes);
                    self.padded(at, &mut codes, |k, row| self.seg.read(k, row));
                    room.codes = codes;
                    self.labels_of(room)
                });
                while left != 0 {
                    let place = [left.trailing_zeros() as usize + REACH, y + REACH, z + REACH];
                    left &= left - 1;
                    match bits {
                        Some(bits) => self.ask_of_64(room, place, rank, bits),
                        None => self.ask_of_any(room, place, rank),
                    }
                    rank += 1;
                }
            }
        }
    }

    /// Gives each label of the block a bit, ascending: the bits of the wanted ones and of label 0; none
    /// where there are more than 64.
    fn labels_of<C: Code>(&self, room: &mut Room<C>) -> Option<Bits64> {
        room.of_code.resize(self.of.wanted.len(), 0);
        let mut codes: Vec<u32> = Vec::with_capacity(64);
        for row in room.codes.chunks_exact(PADDED[0]) {
            if all_same(row) && room.of_code[row[0].index()] != 0 {
                continue;
            }
            for code in row {
                let seen = &mut room.of_code[code.index()];
                if *seen == 0 {
                    *seen = 1;
                    codes.push(code.index() as u32);
                }
            }
        }
        for &code in &codes {
            room.of_code[code as usize] = 0;
        }
        codes.retain(|&code| self.takes_part(code as usize));
        codes.sort_unstable();
        while room.labels.len() < codes.len() {
            room.labels.push(Label::default());
        }
        for (label, &code) in room.labels.iter_mut().zip(&codes) {
            label.code = code;
            label.places.clear();
        }
        room.used = codes.len();
        if codes.len() > 64 {
            for (k, &code) in (1..).zip(&codes) {
                room.of_code[code as usize] = k;
            }
            return None;
        }
        let mut bits = Bits64::default();
        for (k, &code) in codes.iter().enumerate() {
            room.of_code[code as usize] = 1 << k;
            bits.wanted |= u64::from(self.of.wanted[code as usize]) << k;
            bits.zero |= u64::from(self.seg.labels[code as usize] == 0) << k;
        }
        Some(bits)
    }

    /// Forgets the block's labels.
    fn forget<C: Code>(room: &mut Room<C>) {
        for label in &room.labels[..room.used] {
            room.of_code[label.code as usize] = 0;
        }
    }

    /// One voxel's questions, the labels around it found as a set of bits.
    #[inline(always)]
    fn ask_of_64<C: Code>(&self, room: &mut Room<C>, at: [usize; 3], rank: u32, bits: Bits64) {
        const ROW: usize = PADDED[0];
        const SLICE: usize = PADDED[0] * PADDED[1];
        let k = place(at);
        let own = room.codes[k];
        let around = &room.codes[k - SLICE - ROW - 1..][..2 * (SLICE + ROW + 1) + 1];
        let bit = |code: C| room.of_code[code.index()];
        let mut all = 0;
        for row in [0, ROW, 2 * ROW]
            .map(|y| [y, y + SLICE, y + 2 * SLICE])
            .as_flattened()
        {
            all |= bit(around[*row]) | bit(around[row + 1]) | bit(around[row + 2]);
        }
        let centre = SLICE + ROW + 1;
        let six = [1, ROW, SLICE].map(|step| [around[centre - step], around[centre + step]]);
        let mut beside = six.as_flattened().iter().fold(0, |b, &code| b | bit(code));
        let mine = bit(own);
        let others = all & !mine;
        // (the places for neighbours that FreeSurfer's lists leave empty hold 0, as if label 0 were beside)
        if self.of.lists
            && others & bits.zero & bits.wanted != 0
            && six.as_flattened().iter().any(|&code| code == own)
        {
            beside |= bits.zero;
        }
        if !self.of.wanted[own.index()] && others & beside & bits.wanted == 0 {
            return;
        }
        let first = room.answers.len();
        if mine == 0 {
            self.of.below.store(true, Ordering::Relaxed);
        }
        self.own_question(room, at, own.index() as u32, mine.trailing_zeros() as usize);
        let mut left = others;
        while left != 0 {
            let k = left.trailing_zeros() as usize;
            left &= left - 1;
            let label = &mut room.labels[k];
            label.places.push((at, room.answers.len()));
            room.answers.push(Answer {
                code: label.code,
                beside: beside >> k & 1 != 0,
                ..Answer::default()
            });
        }
        room.asking.push(Asking {
            at,
            rank,
            first,
            others: others.count_ones() as usize,
        });
    }

    /// The question about a voxel's own label, the block's `k`th (a label that takes no part is not one
    /// of the block's: then added to them).
    fn own_question<C: Code>(&self, room: &mut Room<C>, at: [usize; 3], code: u32, k: usize) {
        let k = if k < room.used && room.labels[k].code == code {
            k
        } else {
            let all = room.labels[..room.used].iter();
            let known = all.enumerate().find(|(_, l)| l.code == code);
            known.map(|(k, _)| k).unwrap_or_else(|| {
                if room.labels.len() == room.used {
                    room.labels.push(Label::default());
                }
                let label = &mut room.labels[room.used];
                label.code = code;
                label.places.clear();
                room.used += 1;
                room.used - 1
            })
        };
        room.labels[k].places.push((at, room.answers.len()));
        room.answers.push(Answer {
            code,
            ..Answer::default()
        });
    }

    /// [`Shares::ask_of_64`] for a block of any number of labels.
    fn ask_of_any<C: Code>(&self, room: &mut Room<C>, at: [usize; 3], rank: u32) {
        let k = place(at);
        let own = room.codes[k];
        let mut others: Vec<(u32, bool)> = Vec::with_capacity(26);
        let mut alike = false;
        for [dx, dy, dz] in (0..27).map(|n| [n % 3, n / 3 % 3, n / 9]) {
            let from = k + place([dx, dy, dz]) - place([1; 3]);
            let code = room.codes[from];
            let beside = [dx, dy, dz].iter().filter(|&&n| n != 1).count() == 1;
            alike |= beside && code == own;
            if code == own || room.of_code[code.index()] == 0 {
                continue;
            }
            let code = code.index() as u32;
            match others.iter_mut().find(|o| o.0 == code) {
                Some(other) => other.1 |= beside,
                None => others.push((code, beside)),
            }
        }
        for (code, beside) in &mut others {
            *beside |= self.of.lists && alike && self.seg.labels[*code as usize] == 0;
        }
        let wanted = |code: u32| self.of.wanted[code as usize];
        if !wanted(own.index() as u32) && !others.iter().any(|&(code, b)| b && wanted(code)) {
            return;
        }
        others.sort_unstable();
        let first = room.answers.len();
        let mine = room.of_code[own.index()];
        if mine == 0 {
            self.of.below.store(true, Ordering::Relaxed);
        }
        self.own_question(
            room,
            at,
            own.index() as u32,
            (mine as usize).wrapping_sub(1),
        );
        for &(code, beside) in &others {
            let k = room.of_code[code as usize] as usize - 1;
            room.labels[k].places.push((at, room.answers.len()));
            room.answers.push(Answer {
                code,
                beside,
                ..Answer::default()
            });
        }
        room.asking.push(Asking {
            at,
            rank,
            first,
            others: others.len(),
        });
    }

    /// The shares of a block's voxels, for intensities whose sums are exact.
    fn of_block<C: Code, P: Packed>(
        &self,
        room: &mut Room<C>,
        at: [usize; 3],
        ranks: &Ranks,
    ) -> Vec<(u32, Share)>
    where
        Room<C>: Buffers<P>,
    {
        self.ask(room, at, ranks);
        Self::forget(room);
        if room.asking.is_empty() {
            return Vec::new();
        }
        let mut packed = std::mem::take(Buffers::<P>::packed(room));
        let mut work = std::mem::take(Buffers::<P>::work(room));
        if let Some(bytes) = self.of.intensity.bytes() {
            self.padded(at, &mut packed, |k, row: &mut [P]| {
                for (to, &v) in row.iter_mut().zip(&bytes[k..]) {
                    *to = P::of_byte(v);
                }
            });
        } else {
            let floats = &mut room.row;
            floats.resize(PADDED[0], 0.0);
            self.padded(at, &mut packed, |k, row: &mut [P]| {
                let floats = &mut floats[..row.len()];
                self.of.intensity.read(k, floats);
                for (to, &v) in row.iter_mut().zip(&*floats) {
                    *to = P::of(v);
                }
            });
        }
        for label in room.labels[..room.used]
            .iter()
            .filter(|l| !l.places.is_empty())
        {
            wide::run(Slide {
                codes: &room.codes,
                packed: &packed,
                label,
                answers: &mut room.answers,
                work: &mut work,
            });
        }
        let out = room.asking.iter().map(|a| {
            let value = packed[place(a.at)].parts().0;
            (
                a.rank,
                share(&room.answers[a.first..=a.first + a.others], value),
            )
        });
        let out = out.collect();
        *Buffers::<P>::packed(room) = packed;
        *Buffers::<P>::work(room) = work;
        out
    }

    /// [`Shares::of_block`] for any intensities: every window summed in FreeSurfer's order, columns
    /// outermost and slices innermost.
    fn of_block_in_order<C: Code>(
        &self,
        room: &mut Room<C>,
        at: [usize; 3],
        ranks: &Ranks,
    ) -> Vec<(u32, Share)> {
        self.ask(room, at, ranks);
        Self::forget(room);
        if room.asking.is_empty() {
            return Vec::new();
        }
        let mut values = std::mem::take(&mut room.values);
        self.padded(at, &mut values, |k, row| self.of.intensity.read(k, row));
        // the block with its slices innermost: codes and values
        let turned_place = |[x, y, z]: [usize; 3]| z + PADDED[2] * (y + PADDED[1] * x);
        let mut codes = vec![C::default(); values.len()];
        let mut turned = vec![0f32; values.len()];
        for z in 0..PADDED[2] {
            for y in 0..PADDED[1] {
                let row = place([0, y, z]);
                for x in 0..PADDED[0] {
                    let to = turned_place([x, y, z]);
                    (codes[to], turned[to]) = (room.codes[row + x], values[row + x]);
                }
            }
        }
        // (the voxels of the other labels are added where nobody looks)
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
            out.push((a.rank, share(answers, turned[turned_place(a.at)])));
        }
        room.values = values;
        out
    }
}

/// Sets of the labels of a block.
#[derive(Clone, Copy, Default)]
struct Bits64 {
    wanted: u64,
    /// Label 0.
    zero: u64,
}

/// What a border voxel of intensity `value` gives to its own label and to a neighbour's: the neighbour
/// is, of the labels around it whose mean lies on the other side of its intensity than its own label's,
/// the first of the most voxels in the window.
fn share(answers: &[Answer], value: f32) -> Share {
    let own = answers[0].mean;
    let mut neighbour: Option<&Answer> = None;
    for a in &answers[1..] {
        let across = mul32(sub32(a.mean, value), sub32(own, value)) < 0.0;
        if across && neighbour.is_none_or(|n| a.count > n.count) {
            neighbour = Some(a);
        }
    }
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
        let mut first = low.map(|n| n - REACH);
        let columns = (high[0] - low[0] + WINDOW).next_multiple_of(LANES);
        first[0] = first[0].min(PADDED[0] - columns);
        let [rows, slices] = [1, 2].map(|k| high[k] - low[k] + 1);
        let (rows_in, slices_in) = (rows + WINDOW - 1, slices + WINDOW - 1);
        // each slice's rows summed by 15, the running sums of a plane, a slice's own voxels
        let plane = rows * columns;
        let room = plane * (slices_in + 1) + rows_in * columns + columns;
        if self.work.len() < room {
            self.work.resize(room, P::default());
        }
        let (summed, rest) = self.work.split_at_mut(plane * slices_in);
        let (run, rest) = rest.split_at_mut(plane);
        let (own, rest) = rest.split_at_mut(rows_in * columns);
        let sum = &mut rest[..columns];
        for (s, summed) in summed.chunks_exact_mut(plane).enumerate() {
            for (r, own) in own.chunks_exact_mut(columns).enumerate() {
                let from = place([first[0], first[1] + r, first[2] + s]);
                let codes = self.codes[from..][..columns].as_chunks::<LANES>().0;
                let packed = self.packed[from..][..columns].as_chunks::<LANES>().0;
                let own = own.as_chunks_mut::<LANES>().0;
                for ((to, c), v) in own.iter_mut().zip(codes).zip(packed) {
                    for k in 0..LANES {
                        to[k] = if c[k] == code { v[k] } else { P::default() };
                    }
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
        run.fill(P::default());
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
                let row = &run[(at[1] - low[1]) * columns..][..columns];
                let from = at[0] - REACH - first[0];
                let total = if let Some(window) = row[from..].first_chunk::<LANES>() {
                    let all = window.iter().fold(P::default(), |a, &b| a.plus(b));
                    all.minus(window[WINDOW])
                } else {
                    let window = row[from..from + WINDOW].iter();
                    window.fold(P::default(), |a, &b| a.plus(b))
                };
                let (sum, count) = total.parts();
                let to = &mut self.answers[*answer];
                (to.count, to.mean) = (count, sum / count as f32);
            }
            take(run, &summed[s * plane..][..plane]);
        }
    }
}

/// Rows of whole [`LANES`].
#[inline(always)]
fn add<P: Packed>(to: &mut [P], from: &[P]) {
    let from = from.as_chunks::<LANES>().0;
    for (a, b) in to.as_chunks_mut::<LANES>().0.iter_mut().zip(from) {
        for k in 0..LANES {
            a[k] = a[k].plus(b[k]);
        }
    }
}

#[inline(always)]
fn take<P: Packed>(to: &mut [P], from: &[P]) {
    let from = from.as_chunks::<LANES>().0;
    for (a, b) in to.as_chunks_mut::<LANES>().0.iter_mut().zip(from) {
        for k in 0..LANES {
            a[k] = a[k].minus(b[k]);
        }
    }
}
