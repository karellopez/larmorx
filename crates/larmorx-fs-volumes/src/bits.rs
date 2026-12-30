// SPDX-License-Identifier: Apache-2.0
//! Sets of a volume's voxels, a bit each: a question about a voxel's neighbours is asked of 64
//! voxels at a time.

use std::ops::Range;
use std::sync::Mutex;

use crate::voxels::Values;
use larmorx_core::parallel::with_threads;
use rayon::prelude::*;

/// A step from a voxel to another: columns, rows, slices.
pub type Step = [i32; 3];

/// A voxel set of a volume, a bit each; every row starts a word, so that a row's 64 voxels and any
/// neighbours of theirs are two words each.
#[derive(Clone, PartialEq)]
pub struct Bits {
    pub size: [i32; 3],
    /// Words of a row.
    row: usize,
    words: Vec<u64>,
}

impl Bits {
    /// No voxel.
    pub fn none(size: [i32; 3]) -> Bits {
        let row = (size[0].max(1) as usize).div_ceil(64);
        let words = vec![0; row * size[1].max(0) as usize * size[2].max(0) as usize];
        Bits { size, row, words }
    }

    /// The voxels of each of `N` sets, from the sets that each value of a byte is in (a bit per
    /// set; none for the value 0).
    pub fn groups<const N: usize>(size: [i32; 3], bytes: &[u8], sets: &[u32; 256]) -> [Bits; N] {
        let mut out: [Bits; N] = std::array::from_fn(|_| Bits::none(size));
        let (width, row) = (size[0].max(1) as usize, out[0].row);
        for (r, line) in bytes.chunks(width).enumerate() {
            for (k, part) in line.chunks(64).enumerate() {
                if part.iter().fold(0, |any, v| any | v) == 0 {
                    continue;
                }
                let mut at = 0;
                while let Some(skip) = part[at..].iter().position(|&v| v != 0) {
                    // a run of voxels of one value
                    let from = at + skip;
                    let value = part[from];
                    let run = part[from..].iter().position(|&v| v != value);
                    at = run.map_or(part.len(), |n| from + n);
                    let mut left = sets[usize::from(value)];
                    let bits = u64::MAX >> (64 - (at - from)) << from;
                    while left != 0 {
                        out[left.trailing_zeros() as usize].words[r * row + k] |= bits;
                        left &= left - 1;
                    }
                }
            }
        }
        out
    }

    /// The volume's other voxels.
    pub fn others(mut self) -> Bits {
        let last = u64::MAX >> ((64 - self.size[0] % 64) % 64);
        for (k, w) in self.words.iter_mut().enumerate() {
            let all = if (k + 1) % self.row == 0 {
                last
            } else {
                u64::MAX
            };
            *w = !*w & all;
        }
        self
    }

    /// The voxels with one of the set within `reach` columns, rows and slices.
    pub fn near(&self, reach: usize) -> Bits {
        let [w, h, d] = self.size.map(|n| n.max(0) as usize);
        let row = self.row;
        let last = u64::MAX >> ((64 - w % 64) % 64);
        // along the rows and the columns of a slice, then along the slices
        let mut plane = vec![0u64; row * h];
        let mut out = Bits::none(self.size);
        let (mut line, mut before) = (vec![0u64; row], vec![0u64; row]);
        for z in 0..d {
            let mut any = false;
            for y in 0..h {
                let from = row * (y + h * z);
                line.copy_from_slice(&self.words[from..from + row]);
                if line.iter().all(|&w| w == 0) {
                    continue;
                }
                any = true;
                for _ in 0..reach {
                    before.copy_from_slice(&line);
                    for k in 0..row {
                        let down = if k > 0 { before[k - 1] >> 63 } else { 0 };
                        let up = before.get(k + 1).map_or(0, |w| w << 63);
                        line[k] |= before[k] << 1 | before[k] >> 1 | down | up;
                    }
                    line[row - 1] &= last;
                }
                for to in y.saturating_sub(reach)..(y + reach + 1).min(h) {
                    let words = plane[row * to..][..row].iter_mut();
                    words.zip(&line).for_each(|(w, v)| *w |= v);
                }
            }
            if !any {
                continue;
            }
            for to in z.saturating_sub(reach)..(z + reach + 1).min(d) {
                let words = out.words[row * h * to..][..row * h].iter_mut();
                words.zip(&plane).for_each(|(w, v)| *w |= v);
            }
            plane.fill(0);
        }
        out
    }

    /// The voxels whose neighbours within `reach` columns, rows and slices are all in the set (those
    /// outside the volume are not asked).
    pub fn inner(&self, reach: usize, threads: usize) -> Bits {
        let (h, row) = (self.size[1].max(0) as usize, self.row);
        let slice = row * h;
        if reach == 0 || slice == 0 {
            return self.clone();
        }
        let last = u64::MAX >> ((64 - self.size[0] % 64) % 64);
        // along the rows, then from row to row: in one slice
        let mut flat = Bits::none(self.size);
        let slices = flat.words.chunks_mut(slice).zip(self.words.chunks(slice));
        share(
            threads,
            slices.collect(),
            |(to, from): (&mut [u64], &[u64])| {
                let mut lines = from.to_vec();
                let mut before = vec![0u64; row];
                for line in lines.chunks_mut(row) {
                    for _ in 0..reach {
                        if line.iter().all(|&w| w == 0) {
                            break;
                        }
                        before.copy_from_slice(line);
                        // (beyond the row's end every voxel is in the set)
                        before[row - 1] |= !last;
                        for k in 0..row {
                            let down = if k > 0 { before[k - 1] >> 63 } else { 1 };
                            let up = before.get(k + 1).map_or(1, |w| w & 1) << 63;
                            line[k] &= (before[k] << 1 | down) & (before[k] >> 1 | up);
                        }
                    }
                }
                common(to, &lines, row, reach);
            },
        );
        let mut out = Bits::none(self.size);
        let slices: Vec<_> = out.words.chunks_mut(slice).enumerate().collect();
        share(threads, slices, |(z, to)| {
            to.copy_from_slice(&flat.words[slice * z..][..slice]);
            let near = z.saturating_sub(reach)..(z + reach + 1).min(self.size[2] as usize);
            for from in near
                .filter(|&n| n != z)
                .map(|n| &flat.words[slice * n..][..slice])
            {
                to.iter_mut().zip(from).for_each(|(a, b)| *a &= b);
            }
        });
        out
    }

    /// The voxels whose six neighbours by a face are in the set too (those outside the volume are
    /// not asked).
    pub fn with_faces(&self) -> Bits {
        let [_, h, d] = self.size;
        let last = u64::MAX >> ((64 - self.size[0] % 64) % 64);
        let mut out = self.clone();
        for (r, to) in out.words.chunks_mut(self.row).enumerate() {
            let (y, z) = (r as i32 % h, r as i32 / h);
            for (k, to) in to.iter_mut().enumerate().filter(|(_, w)| **w != 0) {
                let (mut down, mut up) = (self.word(k, [-1, y, z]), self.word(k, [1, y, z]));
                if k == 0 {
                    down |= 1;
                }
                if k + 1 == self.row {
                    up |= !(last >> 1);
                }
                *to &= down & up;
                for (y, z) in [(y - 1, z), (y + 1, z), (y, z - 1), (y, z + 1)] {
                    if (0..h).contains(&y) && (0..d).contains(&z) {
                        *to &= self.word(k, [0, y, z]);
                    }
                }
            }
        }
        out
    }

    /// The voxels of the other set too.
    pub fn join(&mut self, other: &Bits) {
        let words = self.words.iter_mut().zip(&other.words);
        words.for_each(|(a, b)| *a |= b);
    }

    /// The voxels of the other set taken out.
    pub fn leave_out(&mut self, other: &Bits) {
        let pairs = self.words.iter_mut().zip(&other.words);
        pairs.for_each(|(a, b)| *a &= !b);
    }

    /// Whether every voxel is in the other set too.
    pub fn is_within(&self, other: &Bits) -> bool {
        self.words
            .iter()
            .zip(&other.words)
            .all(|(a, b)| a & !b == 0)
    }

    /// The voxels within a box alone: columns, rows, slices.
    pub fn keep_within(&mut self, bounds: &[Range<i32>; 3]) {
        let columns: Vec<u64> = (0..self.row as i32)
            .map(|k| {
                let within = (0..64).filter(|b| bounds[0].contains(&(64 * k + b)));
                within.fold(0, |w, b| w | 1 << b)
            })
            .collect();
        let h = self.size[1].max(1);
        for (r, line) in self.words.chunks_mut(self.row).enumerate() {
            let (y, z) = (r as i32 % h, r as i32 / h);
            let there = bounds[1].contains(&y) && bounds[2].contains(&z);
            for (w, c) in line.iter_mut().zip(&columns) {
                *w &= if there { *c } else { 0 };
            }
        }
    }

    /// With every free voxel that a walk through the voxels' faces reaches from the set.
    pub fn reach(&mut self, free: &Bits) {
        let (row, h) = (self.row, self.size[1].max(0) as usize);
        let (slice, count) = (row * h, self.words.len());
        loop {
            let mut any = false;
            for back in [false, true] {
                for n in 0..count / row.max(1) {
                    let start = if back { count - row * (n + 1) } else { row * n };
                    let y = start / row % h;
                    let mut before = 0;
                    // along the row's words up, then down
                    for step in 0..2 * row {
                        let up = step < row;
                        let k = if up { step } else { 2 * row - 1 - step };
                        if step == row {
                            before = 0;
                        }
                        let at = start + k;
                        let here = self.words[at];
                        let room = free.words[at] & !here;
                        let mut new = 0;
                        if room != 0 {
                            let mut from = here << 1 | here >> 1 | before;
                            if up {
                                let near =
                                    |there: bool, at: usize| if there { self.words[at] } else { 0 };
                                from |= near(y > 0, at.wrapping_sub(row));
                                from |= near(y + 1 < h, at + row);
                                from |= near(at >= slice, at.wrapping_sub(slice));
                                from |= near(at + slice < count, at + slice);
                            }
                            new = along(room, from & room);
                            let rest = room & !new;
                            let down = (new >> 1 | from) & rest;
                            new |= along(rest.reverse_bits(), down.reverse_bits()).reverse_bits();
                            self.words[at] |= new;
                            any |= new != 0;
                        }
                        let now = here | new;
                        before = if up { now >> 63 } else { now << 63 };
                    }
                }
            }
            if !any {
                return;
            }
        }
    }

    /// A volume of bytes made 0 at the set's voxels.
    pub fn wipe(&self, v: &mut [u8], threads: usize) {
        let width = self.size[0].max(1) as usize;
        let slice = self.size[1].max(1) as usize;
        let slices = v
            .chunks_mut(width * slice)
            .zip(self.words.chunks(self.row * slice));
        share(threads, slices.collect(), |(v, words)| {
            let rows = v.chunks_mut(width).zip(words.chunks(self.row));
            for (v, &w) in rows.flat_map(|(v, words)| v.chunks_mut(64).zip(words)) {
                if w == !0 {
                    v.fill(0);
                } else if w != 0 {
                    let one = |(b, v): (usize, &mut u8)| *v *= u8::from(w >> b & 1 == 0);
                    v.iter_mut().enumerate().for_each(one);
                }
            }
        });
    }

    /// The voxels of both sets.
    pub fn meet(&mut self, other: &Bits) {
        let words = self.words.iter_mut().zip(&other.words);
        words.for_each(|(a, b)| *a &= b);
    }

    /// The voxel, the one before it and the one after it in its row (three bits, the one before
    /// first); past the row's ends the nearest one in it.
    #[inline]
    pub fn three(&self, x: i32, y: i32, z: i32) -> u32 {
        let at = |x: i32| {
            let x = x.clamp(0, self.size[0] - 1);
            (self.words[self.row_at(y, z) + (x / 64) as usize] >> (x % 64)) as u32 & 1
        };
        let b = x % 64;
        if b == 0 || b == 63 || x + 1 == self.size[0] {
            return at(x - 1) | at(x) << 1 | at(x + 1) << 2;
        }
        (self.words[self.row_at(y, z) + (x / 64) as usize] >> (b - 1)) as u32 & 7
    }

    /// The first and last voxel of the set in a row.
    pub fn columns(&self, y: i32, z: i32) -> Option<[i32; 2]> {
        let row = &self.words[self.row_at(y, z)..][..self.row];
        let first = row.iter().position(|&w| w != 0)?;
        let last = row.iter().rposition(|&w| w != 0)?;
        let first = 64 * first as i32 + row[first].trailing_zeros() as i32;
        Some([
            first,
            64 * last as i32 + 63 - row[last].leading_zeros() as i32,
        ])
    }

    /// The first and last row and slice with a voxel of the set.
    pub fn rows(&self) -> Option<[[i32; 2]; 2]> {
        let h = self.size[1];
        let mut found: Option<[[i32; 2]; 2]> = None;
        let rows = self.words.chunks(self.row).enumerate();
        for (r, _) in rows.filter(|(_, w)| w.iter().any(|&w| w != 0)) {
            let at = [r as i32 % h, r as i32 / h];
            let bounds = found.get_or_insert(at.map(|n| [n, n]));
            for (b, n) in bounds.iter_mut().zip(at) {
                *b = [b[0].min(n), b[1].max(n)];
            }
        }
        found
    }

    /// The first and last column, row and slice with a voxel of the set.
    pub fn bounds(&self) -> Option<[[i32; 2]; 3]> {
        let [rows, slices] = self.rows()?;
        let mut columns = [i32::MAX, 0];
        for z in slices[0]..=slices[1] {
            for y in rows[0]..=rows[1] {
                if let Some([first, last]) = self.columns(y, z) {
                    columns = [columns[0].min(first), columns[1].max(last)];
                }
            }
        }
        Some([columns, rows, slices])
    }

    /// Words of a row.
    pub fn words_of_row(&self) -> usize {
        self.row
    }

    /// Every row's words, one row after the other: bit `k` of a row's first word is its voxel `k`.
    pub fn words(&self) -> &[u64] {
        &self.words
    }

    pub fn words_mut(&mut self) -> &mut [u64] {
        &mut self.words
    }

    /// Up to 32 voxels of a row from `[x, y, z]` on, a bit each, and how many voxels of the set come before
    /// them in the memory's order (`before`: how many before each word).
    #[inline(always)]
    pub fn few(&self, [x, y, z]: [i32; 3], n: usize, before: &[u32]) -> (u64, u32) {
        let (k, shift) = (self.row_at(y, z) + (x / 64) as usize, x % 64);
        let word = self.words[k];
        let mut bits = word >> shift;
        if shift as usize + n > 64 {
            bits |= self.words[k + 1] << (64 - shift);
        }
        let rank = before[k] + (word & ((1 << shift) - 1)).count_ones();
        (bits & ((1 << n) - 1), rank)
    }

    /// The `k`th 64 voxels of a row, each bit that of the voxel `dx` columns on; none outside the volume.
    pub fn word(&self, k: usize, [dx, y, z]: [i32; 3]) -> u64 {
        if y < 0 || z < 0 || y >= self.size[1] || z >= self.size[2] || k >= self.row {
            return 0;
        }
        self.moved(self.row_at(y, z), k, dx)
    }

    pub fn clear(&mut self, [x, y, z]: [i32; 3]) {
        let k = self.row_at(y, z) + (x / 64) as usize;
        self.words[k] &= !(1 << (x % 64));
    }

    pub fn of(size: [i32; 3], bytes: &[u8], is_in: impl Fn(u8) -> bool) -> Bits {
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

    /// The voxels of a volume's first frame whose value the question is true of.
    pub fn of_values(size: [i32; 3], values: &Values<'_>, is_in: impl Fn(f32) -> bool) -> Bits {
        let mut out = Bits::none(size);
        let [w, h, d] = size.map(|n| n.max(0) as usize);
        let mut line = vec![0f32; w];
        for (k, words) in out.words.chunks_mut(out.row).enumerate().take(h * d) {
            values.read(k * w, &mut line);
            for (word, part) in words.iter_mut().zip(line.chunks(64)) {
                let bits = part.iter().enumerate();
                *word = bits.fold(0, |b, (k, &v)| b | u64::from(is_in(v)) << k);
            }
        }
        out
    }

    pub fn count(&self) -> u64 {
        self.words.iter().map(|w| u64::from(w.count_ones())).sum()
    }

    /// The set's voxels, their places in the memory's order.
    pub fn places(&self) -> impl Iterator<Item = usize> + '_ {
        let (width, row) = (self.size[0].max(1) as usize, self.row);
        let words = self.words.iter().enumerate().filter(|(_, w)| **w != 0);
        words.flat_map(move |(k, &w)| {
            let start = k / row * width + k % row * 64;
            (0..64)
                .filter(move |b| w >> b & 1 != 0)
                .map(move |b| start + b)
        })
    }

    pub fn row_at(&self, y: i32, z: i32) -> usize {
        self.row * (y + self.size[1] * z) as usize
    }

    pub fn has(&self, [x, y, z]: [i32; 3]) -> bool {
        self.words[self.row_at(y, z) + (x / 64) as usize] >> (x % 64) & 1 != 0
    }

    pub fn set(&mut self, [x, y, z]: [i32; 3]) {
        let k = self.row_at(y, z) + (x / 64) as usize;
        self.words[k] |= 1 << (x % 64);
    }

    /// Word `k` of the row that starts at `row`, moved so that each voxel's bit is that of its
    /// neighbour `dx` columns on (0 beyond the row).
    #[inline(always)]
    pub fn moved(&self, row: usize, k: usize, dx: i32) -> u64 {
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
    pub fn passes(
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
                    for (k, &column) in columns.iter().enumerate() {
                        // the voxels of this word not yet passed
                        let mut left = column;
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

/// The free voxels of a word that a fill reaches along the row from some of them, towards the higher bits.
#[inline(always)]
pub fn along(free: u64, from: u64) -> u64 {
    // (a carry runs from the first of them to the end of its run)
    ((free.wrapping_add(from) ^ free) | from) & free
}

/// `to` the rows of a slice that are in every one of the rows within `reach` of them.
fn common(to: &mut [u64], rows: &[u64], row: usize, reach: usize) {
    let h = rows.len() / row;
    to.copy_from_slice(rows);
    for y in 0..h {
        let line = &mut to[row * y..][..row];
        for from in y.saturating_sub(reach)..(y + reach + 1).min(h) {
            if line.iter().all(|&w| w == 0) {
                break;
            }
            let from = &rows[row * from..][..row];
            line.iter_mut().zip(from).for_each(|(a, b)| *a &= b);
        }
    }
}

/// Runs `each` on every item, on `threads` threads.
pub fn share<T: Send>(threads: usize, items: Vec<T>, each: impl Fn(T) + Sync + Send) {
    if threads <= 1 {
        return items.into_iter().for_each(each);
    }
    // (taken inside the pool; left here when there are no threads to be had)
    let left = Mutex::new(items);
    let take = || std::mem::take(&mut *left.lock().unwrap_or_else(|e| e.into_inner()));
    let shared = || {
        let items = take().into_par_iter().with_max_len(1);
        items.for_each(&each);
    };
    if with_threads(threads, shared).is_err() {
        take().into_iter().for_each(each);
    }
}

/// The voxel a step away.
pub fn plus(p: [i32; 3], d: Step) -> [i32; 3] {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A set of a volume with an odd number of columns, and its voxels as bytes.
    fn a_set(size: [i32; 3], one_in: u64) -> (Bits, Vec<u8>) {
        let count = size.iter().product::<i32>() as u64;
        let noise = |k: u64| (k.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 33) % one_in;
        let bytes: Vec<u8> = (0..count).map(|k| u8::from(noise(k) == 0)).collect();
        (Bits::of(size, &bytes, |v| v == 1), bytes)
    }

    fn at([w, h, _]: [i32; 3], k: usize) -> [i32; 3] {
        let k = k as i32;
        [k % w, k / w % h, k / w / h]
    }

    #[test]
    fn near_is_a_window() {
        for (size, one_in) in [([131, 9, 8], 90), ([64, 5, 7], 40), ([3, 2, 1], 3)] {
            let (set, bytes) = a_set(size, one_in);
            for reach in [1, 2, 5] {
                let near = set.near(reach);
                let r = reach as i32;
                for k in 0..bytes.len() {
                    let v = at(size, k);
                    let mut any = false;
                    for (j, _) in bytes.iter().enumerate().filter(|(_, b)| **b == 1) {
                        any |= (0..3).all(|a| (at(size, j)[a] - v[a]).abs() <= r);
                    }
                    assert_eq!(near.has(v), any, "{size:?} {reach} {v:?}");
                }
            }
            assert_eq!(set.near(1).words.len(), set.words.len());
        }
    }

    #[test]
    fn groups_are_the_sets_of_their_values() {
        let size = [70, 6, 5];
        let (_, noise) = a_set(size, 2);
        let bytes: Vec<u8> = noise.windows(3).map(|w| w[0] + w[1] + 2 * w[2]).collect();
        let bytes = [&bytes[..], &[0, 3]].concat();
        let mut sets = [0; 256];
        (sets[1], sets[2], sets[3]) = (1, 2, 3);
        let [one, two]: [Bits; 2] = Bits::groups(size, &bytes, &sets);
        for (k, &v) in bytes.iter().enumerate() {
            assert_eq!(one.has(at(size, k)), v == 1 || v == 3);
            assert_eq!(two.has(at(size, k)), v == 2 || v == 3);
        }
        assert_eq!(one.places().count() as u64, one.count());
    }
}
