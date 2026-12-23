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
use crate::segmentation::{COLUMNS, Code, NONE, Part, Segmentation, Work, parallel, turned};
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
                if all_same(row) && others.chunks(w).all(|other| other == &*row) {
                    continue;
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
        let first: Vec<usize> = (part[0][0]..part[0][1]).step_by(COLUMNS).collect();
        // some columns' voxels on each thread, then their sums on one
        for group in first.chunks(self.threads.max(1)) {
            let gifts: Vec<Vec<Gift>> = parallel(self.threads, || {
                let each = group.par_iter();
                each.map(|&x| self.gifts::<C>(seg, ranks, shares, part, x))
                    .collect()
            });
            for gift in gifts.iter().flatten() {
                let volume = &mut volumes[gift.to as usize];
                if gift.whole > 0 {
                    for _ in 0..gift.whole {
                        *volume += self.voxel;
                    }
                } else {
                    *volume = add32(mul32(self.voxel, gift.part), *volume);
                }
            }
        }
        volumes
    }

    /// What the voxels of [`COLUMNS`] columns give, in FreeSurfer's order.
    fn gifts<C: Code>(
        &self,
        seg: &Segmentation,
        ranks: &Ranks,
        shares: &[Share],
        part: Part,
        x: usize,
    ) -> Vec<Gift> {
        let [rows, slices] = [1, 2].map(|k| part[k][1] - part[k][0]);
        let few = (x, COLUMNS.min(part[0][1] - x));
        let mut codes = vec![C::default(); few.1 * rows * slices];
        turned(seg.size, part, few, &mut codes, |k, row| seg.read(k, row));
        // the place of each voxel's share, NONE off the border
        let mut places = vec![NONE; few.1 * rows * slices];
        let mut marked = vec![false; few.1 * rows];
        for z in 0..slices {
            for y in 0..rows {
                let at = [x, part[1][0] + y, part[2][0] + z].map(|n| n as i32);
                let (mut left, mut rank) = self.border.voxels.few(at, few.1, &ranks.before);
                while left != 0 {
                    let c = left.trailing_zeros() as usize;
                    places[(c * rows + y) * slices + z] = rank;
                    marked[c * rows + y] = true;
                    rank += 1;
                    left &= left - 1;
                }
            }
        }
        let mut gifts = Vec::with_capacity(1 << 16);
        let runs = codes.chunks(slices).zip(places.chunks(slices));
        for ((codes, places), marked) in runs.zip(marked) {
            if !marked {
                if self.wanted[codes[0].index()] && all_same(codes) {
                    gifts.push(Gift::whole(codes[0].index(), slices));
                } else if !all_same(codes) {
                    // (no border: one label)
                    debug_assert!(false);
                }
                continue;
            }
            let mut z = 0;
            while z < slices {
                let own = codes[z].index();
                if places[z] == NONE {
                    // (up to the next voxel of the border all are of one label)
                    let inside = places[z..].iter().position(|&place| place != NONE);
                    let n = inside.unwrap_or(slices - z);
                    if self.wanted[own] {
                        gifts.push(Gift::whole(own, n));
                    }
                    z += n;
                    continue;
                }
                let share = shares[places[z] as usize];
                let other = (share.to & CODE) as usize;
                if share.to & OWN != 0 && self.wanted[own] {
                    gifts.push(Gift::part(own, share.part));
                }
                if share.to & OTHER != 0 && self.wanted[other] {
                    gifts.push(Gift::part(other, sub32(1.0, share.part)));
                }
                z += 1;
            }
        }
        gifts
    }
}

/// What some voxels give to a label: so many whole ones, or a part of one.
#[derive(Clone, Copy)]
struct Gift {
    to: u32,
    whole: u32,
    part: f32,
}

impl Gift {
    fn whole(to: usize, n: usize) -> Gift {
        let (to, whole) = (to as u32, n as u32);
        Gift {
            to,
            whole,
            part: 0.0,
        }
    }

    fn part(to: usize, part: f32) -> Gift {
        let to = to as u32;
        Gift { to, whole: 0, part }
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

/// A place in a padded block.
type At = [u8; 3];

/// A voxel whose share is asked for.
struct Asking {
    at: At,
    /// Its answers: its own label's, then those of so many neighbour labels.
    others: u8,
    first: u32,
    rank: u32,
}

impl Asking {
    fn answers(&self) -> std::ops::RangeInclusive<usize> {
        let first = self.first as usize;
        first..=first + usize::from(self.others)
    }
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
    places: Vec<(At, u32)>,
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
    /// The block's labels: the first [`Room::used`].
    labels: Vec<Label>,
    used: usize,
    sets: Sets,
    /// Whether the block's codes are read.
    read: bool,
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
            sets: Sets::default(),
            read: false,
            of_code: Vec::new(),
            work: Vec::new(),
            large_work: Vec::new(),
        }
    }

    /// One label more of the block.
    fn label(&mut self, code: u32) {
        if self.labels.len() == self.used {
            self.labels.push(Label::default());
        }
        self.labels[self.used].code = code;
        self.labels[self.used].places.clear();
        self.used += 1;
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
fn place(at: At) -> usize {
    let [x, y, z] = at.map(usize::from);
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
        room.of_code.resize(self.of.wanted.len(), 0);
        room.read = false;
        if self.ask_all(room, at, ranks, Self::ask_of_64) {
            return;
        }
        // (the few blocks with more labels than a number has bits: listed first)
        Self::forget(room);
        let mut codes: Vec<u32> = room.codes.iter().map(|c| c.index() as u32).collect();
        codes.sort_unstable();
        codes.dedup();
        codes.retain(|&code| self.takes_part(code as usize));
        room.used = 0;
        for (k, code) in (1..).zip(codes) {
            room.of_code[code as usize] = k;
            room.label(code);
        }
        self.ask_all(room, at, ranks, Self::ask_of_any);
    }

    /// Goes through the block's border: false where `one` gives up at a voxel.
    fn ask_all<C: Code>(
        &self,
        room: &mut Room<C>,
        at: [usize; 3],
        ranks: &Ranks,
        one: impl Fn(&Self, &mut Room<C>, At, u32) -> bool,
    ) -> bool {
        let size = self.seg.size;
        room.asking.clear();
        room.answers.clear();
        let few = BLOCK[0].min(size[0] - at[0]);
        for z in 0..BLOCK[2].min(size[2] - at[2]) {
            for y in 0..BLOCK[1].min(size[1] - at[1]) {
                let row = [at[0], at[1] + y, at[2] + z].map(|n| n as i32);
                let (mut left, mut rank) = self.border.few(row, few, &ranks.before);
                if left != 0 && !std::mem::replace(&mut room.read, true) {
                    let mut codes = std::mem::take(&mut room.codes);
                    self.padded(at, &mut codes, |k, row| self.seg.read(k, row));
                    room.codes = codes;
                    (room.used, room.sets) = (0, Sets::default());
                }
                while left != 0 {
                    let x = left.trailing_zeros() as usize;
                    left &= left - 1;
                    if !one(self, room, [x, y, z].map(|n| (n + REACH) as u8), rank) {
                        return false;
                    }
                    rank += 1;
                }
            }
        }
        true
    }

    /// Forgets the block's labels.
    fn forget<C: Code>(room: &mut Room<C>) {
        for label in &room.labels[..room.used] {
            room.of_code[label.code as usize] = 0;
        }
    }

    /// Gives a label of the block a bit; false where there is none left.
    fn new_bit<C: Code>(&self, room: &mut Room<C>, code: usize) -> bool {
        let k = room.used;
        if k == 64 {
            return false;
        }
        room.label(code as u32);
        room.of_code[code] = 1 << k;
        if self.takes_part(code) {
            room.sets.taking_part |= 1 << k;
            room.sets.wanted |= u64::from(self.of.wanted[code]) << k;
            room.sets.zero |= u64::from(self.seg.labels[code] == 0) << k;
        }
        true
    }

    /// One voxel's questions, the labels around it found as a set of bits: false where the block has more
    /// labels than bits.
    #[inline(always)]
    fn ask_of_64<C: Code>(&self, room: &mut Room<C>, at: At, rank: u32) -> bool {
        const ROW: usize = PADDED[0];
        const SLICE: usize = PADDED[0] * PADDED[1];
        const CENTRE: usize = SLICE + ROW + 1;
        let k = place(at);
        let own = room.codes[k];
        let mut around = [C::default(); 27];
        for (n, three) in around.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let row = k - CENTRE + ROW * (n % 3) + SLICE * (n / 3);
            three.copy_from_slice(&room.codes[row..row + 3]);
        }
        let of_code = &room.of_code[..];
        let (mut all, mut unknown) = (0, false);
        for code in &around {
            let bit = of_code[code.index()];
            all |= bit;
            unknown |= bit == 0;
        }
        if unknown {
            for code in &around {
                if room.of_code[code.index()] == 0 && !self.new_bit(room, code.index()) {
                    return false;
                }
                all |= room.of_code[code.index()];
            }
        }
        let bit = |code: C| room.of_code[code.index()];
        // (left, right, before, behind, below, above)
        let six = [12, 14, 10, 16, 4, 22].map(|n| around[n]);
        let mut beside = six.iter().fold(0, |b, &code| b | bit(code));
        let mine = bit(own);
        let sets = room.sets;
        let others = all & !mine & sets.taking_part;
        // (the places for neighbours that FreeSurfer's lists leave empty hold 0, as if label 0 were beside)
        if self.of.lists
            && others & sets.zero & sets.wanted != 0
            && six.iter().any(|&code| code == own)
        {
            beside |= sets.zero;
        }
        if !self.of.wanted[own.index()] && others & beside & sets.wanted == 0 {
            return true;
        }
        if mine & sets.taking_part == 0 {
            self.of.below.store(true, Ordering::Relaxed);
        }
        let first = room.answers.len();
        let mut question = |k: usize, beside: bool| {
            let label = &mut room.labels[k];
            label.places.push((at, room.answers.len() as u32));
            room.answers.push(Answer {
                code: label.code,
                beside,
                ..Answer::default()
            });
        };
        question(mine.trailing_zeros() as usize, false);
        let mut left = others;
        while left != 0 {
            let k = left.trailing_zeros() as usize;
            left &= left - 1;
            question(k, beside >> k & 1 != 0);
        }
        room.asking.push(Asking {
            at,
            others: others.count_ones() as u8,
            first: first as u32,
            rank,
        });
        true
    }

    /// The question about a voxel's own label, which need not take part.
    fn own_question<C: Code>(&self, room: &mut Room<C>, at: At, code: u32) {
        let k = match room.of_code[code as usize] {
            0 => {
                let mut all = room.labels[..room.used].iter();
                all.position(|l| l.code == code).unwrap_or_else(|| {
                    room.label(code);
                    room.used - 1
                })
            }
            k => k as usize - 1,
        };
        room.labels[k].places.push((at, room.answers.len() as u32));
        room.answers.push(Answer {
            code,
            ..Answer::default()
        });
    }

    /// [`Shares::ask_of_64`] for a block of any number of labels.
    fn ask_of_any<C: Code>(&self, room: &mut Room<C>, at: At, rank: u32) -> bool {
        let k = place(at);
        let own = room.codes[k];
        let mut others: Vec<(u32, bool)> = Vec::with_capacity(26);
        let mut alike = false;
        for [dx, dy, dz] in (0..27u8).map(|n| [n % 3, n / 3 % 3, n / 9]) {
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
            return true;
        }
        others.sort_unstable();
        let first = room.answers.len();
        let mine = room.of_code[own.index()];
        if mine == 0 {
            self.of.below.store(true, Ordering::Relaxed);
        }
        self.own_question(room, at, own.index() as u32);
        for &(code, beside) in &others {
            let k = room.of_code[code as usize] as usize - 1;
            room.labels[k].places.push((at, room.answers.len() as u32));
            room.answers.push(Answer {
                code,
                beside,
                ..Answer::default()
            });
        }
        room.asking.push(Asking {
            at,
            others: others.len() as u8,
            first: first as u32,
            rank,
        });
        true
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
            (a.rank, share(&room.answers[a.answers()], value))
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
                let row = PADDED[0] * (y + PADDED[1] * z);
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
            let answers = &mut room.answers[a.answers()];
            for (k, answer) in (1..).zip(&*answers) {
                room.of_code[answer.code as usize] = k;
            }
            sums[..=answers.len()].fill((0.0, 0));
            let [x, y, z] = a.at.map(usize::from);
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
            out.push((a.rank, share(answers, turned[turned_place([x, y, z])])));
        }
        room.values = values;
        out
    }
}

/// Sets of the labels of a block, by their bits.
#[derive(Clone, Copy, Default)]
struct Sets {
    taking_part: u64,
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
        let more = |n: &Answer| a.count > n.count || a.count == n.count && a.code < n.code;
        if across && neighbour.is_none_or(more) {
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
                low[k] = low[k].min(usize::from(at[k]));
                high[k] = high[k].max(usize::from(at[k]));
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
                let from = first[0] + PADDED[0] * (first[1] + r + PADDED[1] * (first[2] + s));
                let codes = &self.codes[from..][..columns];
                let packed = &self.packed[from..][..columns];
                for ((to, &c), &v) in own.iter_mut().zip(codes).zip(packed) {
                    *to = if c == code { v } else { P::default() };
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
                let [x, y, z] = at.map(usize::from);
                if z - low[2] != s {
                    break;
                }
                left = rest;
                let row = &run[(y - low[1]) * columns..][..columns];
                let from = x - REACH - first[0];
                let total = if let Some(window) = row[from..].first_chunk::<LANES>() {
                    let all = window.iter().fold(P::default(), |a, &b| a.plus(b));
                    all.minus(window[WINDOW])
                } else {
                    let window = row[from..from + WINDOW].iter();
                    window.fold(P::default(), |a, &b| a.plus(b))
                };
                let (sum, count) = total.parts();
                let to = &mut self.answers[*answer as usize];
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
