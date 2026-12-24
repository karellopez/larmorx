// SPDX-License-Identifier: Apache-2.0
//! The field between the control points (`specs/mri_ca_normalize.md` §5, §10; `specs/freesurfer-filter.md` §9,
//! §10, §24): every voxel the mean of the ones before it on the way out from the points, then smoothed on every
//! second voxel, then once more on each.
//!
//! FreeSurfer's steps are volumes of 16-bit numbers, each of them rounded, and every rounding is kept here. What
//! is not made is what no one asks for. The way out from the points goes by rows of bits, a layer at a time, and
//! a layer's voxels take the sum and the count of their neighbours together, sixteen voxels at once: a voxel
//! holds `32 value + 1`, or 0 before its turn. Where the layers follow one another along a row, a layer has one
//! voxel of it: there the sixteen are taken along the columns, from the same slices turned over. The second smoothing is made for the box of the head's voxels
//! alone, and since its input repeats each of its voxels twice on every axis, a row is made once for the two
//! that are the same.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

/// Voxels a loop takes at once.
const LANES: usize = 16;

/// Control points on a grid, and the field's value at each.
pub struct Control {
    dims: [usize; 3],
    /// Words of 64 voxels in a row.
    words: usize,
    /// Numbers in a row: one before its first voxel, whole lanes, one after them.
    stride: usize,
    /// A bit for each voxel that has a value.
    has: Vec<u64>,
    /// Each voxel's `32 value + 1` (0: none), the row's ends repeated beside it.
    held: Vec<i32>,
    /// The same, each slice with its columns as rows.
    turned: Vec<i32>,
    /// Numbers in a row of those.
    turned_stride: usize,
}

/// A box of voxels, its end not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub from: [usize; 3],
    pub size: [usize; 3],
}

impl Region {
    pub fn len(&self) -> usize {
        self.size.iter().product()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The field in a box, x fastest.
pub struct Smooth {
    pub at: Region,
    pub v: Vec<i16>,
}

/// What stands for the last plane of an odd extent, which halving and doubling leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Past {
    /// The plane before it.
    Repeated,
    Zero,
}

impl Control {
    pub fn new(dims: [usize; 3]) -> Control {
        let [w, h, d] = dims;
        let (words, stride) = (w.div_ceil(64), w.next_multiple_of(LANES) + 2);
        let turned_stride = h.next_multiple_of(LANES) + 2;
        Control {
            dims,
            words,
            stride,
            has: vec![0; words * h * d],
            held: larmorx_core::pages::zeros(stride * h * d),
            turned: larmorx_core::pages::zeros(turned_stride * w * d),
            turned_stride,
        }
    }

    /// As new.
    pub fn clear(&mut self) {
        self.has.fill(0);
        for v in [&mut self.held, &mut self.turned] {
            v.par_chunks_mut(1 << 16).for_each(|c| c.fill(0));
        }
    }

    pub fn is_marked(&self, o: usize) -> bool {
        let (r, x) = (o / self.dims[0], o % self.dims[0]);
        self.has[r * self.words + x / 64] >> (x % 64) & 1 != 0
    }

    pub fn mark(&mut self, o: usize, value: i16) {
        let (r, x) = (o / self.dims[0], o % self.dims[0]);
        self.has[r * self.words + x / 64] |= 1 << (x % 64);
        self.held[r * self.stride + x + 1] = i32::from(value) * 32 + 1;
    }

    pub fn unmark(&mut self, o: usize) {
        let (r, x) = (o / self.dims[0], o % self.dims[0]);
        self.has[r * self.words + x / 64] &= !(1 << (x % 64));
        self.held[r * self.stride + x + 1] = 0;
    }

    /// The marked voxels and their values.
    pub fn marked(&self) -> Vec<(usize, i16)> {
        let mut out = Vec::new();
        for (k, &word) in self.has.iter().enumerate() {
            let mut left = word;
            while left != 0 {
                let x = k % self.words * 64 + left.trailing_zeros() as usize;
                let r = k / self.words;
                let v = self.held[r * self.stride + x + 1] >> 5;
                out.push((r * self.dims[0] + x, v as i16));
                left &= left - 1;
            }
        }
        out
    }

    /// Every voxel given a value: a layer at a time, the mean of its neighbours in the layers before.
    pub fn fill(&mut self) {
        let [w, h, d] = self.dims;
        if w * h * d == 0 {
            return;
        }
        let (words, stride) = (self.words, self.stride);
        let ends = |row: &mut [i32]| (row[0], row[w + 1]) = (row[1], row[w]);
        self.held
            .par_chunks_mut(stride)
            .with_min_len(1024)
            .for_each(ends);
        let turned_stride = self.turned_stride;
        let turned_ends = |row: &mut [i32]| (row[0], row[h + 1]) = (row[1], row[h]);
        for (o, v) in self.marked() {
            let [x, y, z] = [o % w, o / w % h, o / w / h];
            let row = &mut self.turned[(z * w + x) * turned_stride..][..turned_stride];
            row[y + 1] = i32::from(v) * 32 + 1;
            turned_ends(row);
        }
        let mut last_word = u64::MAX;
        if w % 64 != 0 {
            last_word = (1 << (w % 64)) - 1;
        }
        // the rows that changed in the layer before
        let mut changed: Vec<bool> = self
            .has
            .par_chunks(words)
            .with_min_len(1024)
            .map(|row| row.iter().any(|&v| v != 0))
            .collect();
        let mut news: Vec<News> = vec![News::new(w, h); d];
        loop {
            let (has, held, turned, before) = (&self.has, &self.held, &self.turned, &changed);
            news.par_iter_mut().enumerate().for_each(|(z, new)| {
                new.along.clear();
                new.across.clear();
                let near = z.saturating_sub(1)..(z + 2).min(d);
                if !before[near.start * h..near.end * h].contains(&true) {
                    return;
                }
                wide::run(Layer {
                    dims: [w, h, d],
                    words,
                    stride,
                    last_word,
                    has,
                    held,
                    turned,
                    turned_stride,
                    before,
                    z,
                    new,
                });
            });
            if news
                .iter()
                .all(|n| n.along.is_empty() && n.across.is_empty())
            {
                return;
            }
            self.has
                .par_chunks_mut(words * h)
                .zip(self.held.par_chunks_mut(stride * h))
                .zip(self.turned.par_chunks_mut(turned_stride * w))
                .zip(changed.par_chunks_mut(h))
                .zip(&news)
                .for_each(|((((has, held), turned), changed), new)| {
                    changed.fill(false);
                    for one in &new.along {
                        let (y, x) = (one.y as usize, one.x as usize);
                        changed[y] = true;
                        has[y * words + x / 64] |= u64::from(one.mask) << (x % 64);
                        let row = &mut held[y * stride..][..stride];
                        for (i, to) in row[x + 1..][..LANES].iter_mut().enumerate() {
                            let on = -i32::from(one.mask >> i & 1);
                            *to = *to & !on | one.held[i] & on;
                        }
                        ends(row);
                        each(one.mask, |i| {
                            let row = &mut turned[(x + i) * turned_stride..][..turned_stride];
                            row[y + 1] = one.held[i];
                            if y == 0 || y + 1 == h {
                                turned_ends(row);
                            }
                        });
                    }
                    for one in &new.across {
                        let (x, y) = (one.y as usize, one.x as usize);
                        let row = &mut turned[x * turned_stride..][..turned_stride];
                        for (i, to) in row[y + 1..][..LANES].iter_mut().enumerate() {
                            let on = -i32::from(one.mask >> i & 1);
                            *to = *to & !on | one.held[i] & on;
                        }
                        turned_ends(row);
                        each(one.mask, |i| {
                            let y = y + i;
                            changed[y] = true;
                            has[y * words + x / 64] |= 1 << (x % 64);
                            let row = &mut held[y * stride..][..stride];
                            row[x + 1] = one.held[i];
                            if x == 0 || x + 1 == w {
                                ends(row);
                            }
                        });
                    }
                });
        }
    }

    /// The mean of every two by two by two voxels.
    fn halved(&self) -> Whole {
        let [w, h, d] = self.dims;
        let half = [w / 2, h / 2, d / 2];
        let mut out = Whole::new(half);
        out.v
            .par_chunks_mut((half[0] * half[1]).max(1))
            .enumerate()
            .for_each(|(z, out)| {
                let row = |y: usize, z: usize| &self.held[(z * h + y) * self.stride + 1..][..w];
                for (y, out) in out.chunks_mut(half[0].max(1)).enumerate() {
                    let r =
                        [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(b, a)| row(2 * y + a, 2 * z + b));
                    for (x, out) in out.iter_mut().enumerate() {
                        let mut sum = 0;
                        for r in r {
                            sum += (r[2 * x] >> 5) + (r[2 * x + 1] >> 5);
                        }
                        let up = if sum >= 0 { sum + 4 } else { sum - 4 };
                        *out = (up / 8) as f32;
                    }
                }
            });
        out
    }

    /// The field in the box `at` of a grid of `dims`: filled, then smoothed by the weights `wide` on every
    /// second voxel and by `narrow` on each. (The control points are no more afterwards.)
    pub fn smoothed(
        &mut self,
        at: Region,
        (wide, narrow): (&[f32], &[f32]),
        (dims, past): ([usize; 3], Past),
    ) -> Smooth {
        let mut marks = crate::diag::Marks::new("LARMORX_CANORM_TIMES");
        self.fill();
        marks.mark("    filled");
        let small = self.halved();
        marks.mark("    halved");
        // the voxels of the half grid under the box and what is around it
        let mut under = Region {
            from: [0; 3],
            size: [0; 3],
        };
        for a in 0..3 {
            let (half, n) = (narrow.len() / 2, small.dims[a]);
            let from = at.from[a].saturating_sub(half) / 2;
            let to = (at.from[a] + at.size[a] + narrow.len() - half).min(dims[a]);
            under.from[a] = from.min(n);
            under.size[a] = to.div_ceil(2).min(n).saturating_sub(under.from[a]);
        }
        if at.is_empty() || small.v.is_empty() {
            return Smooth {
                at,
                v: vec![0; at.len()],
            };
        }
        let small = small.convolved(wide, under);
        marks.mark("    the wide Gaussian");
        let v = small.doubled(narrow, at, dims, past);
        marks.mark("    the narrow Gaussian");
        Smooth { at, v }
    }
}

/// Calls `f` with the place of every bit of a mask.
#[inline(always)]
fn each(mut mask: u16, mut f: impl FnMut(usize)) {
    while mask != 0 {
        f(mask.trailing_zeros() as usize);
        mask &= mask - 1;
    }
}

/// A slice's voxels of a layer.
#[derive(Clone)]
struct News {
    /// Sixteen of a row each.
    along: Vec<Block>,
    /// Sixteen of a column each (`y` is the column, `x` the first row).
    across: Vec<Block>,
    /// The voxels still to come, a column at a time: a mask for each sixteen rows.
    left: Vec<u16>,
    /// Rows' masks in a column.
    parts: usize,
}

impl News {
    fn new(w: usize, h: usize) -> News {
        let parts = h.div_ceil(LANES);
        News {
            along: Vec::new(),
            across: Vec::new(),
            left: vec![0; w * parts],
            parts,
        }
    }
}

/// The fewest voxels of a row's sixteen that are taken along it.
const FEW: u32 = 3;

/// Sixteen voxels of a row in a layer: which of them are in it, and what they hold.
#[derive(Clone)]
struct Block {
    y: u32,
    x: u32,
    mask: u16,
    held: [i32; LANES],
}

/// A slice's part of a layer.
struct Layer<'a> {
    dims: [usize; 3],
    words: usize,
    stride: usize,
    last_word: u64,
    has: &'a [u64],
    held: &'a [i32],
    turned: &'a [i32],
    turned_stride: usize,
    before: &'a [bool],
    z: usize,
    new: &'a mut News,
}

impl Kernel for Layer<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let ([w, h, d], words) = (self.dims, self.words);
        let new_ones = self.new;
        // (the first voxel of each sixteen of a column)
        let mut columns: Vec<(u32, u32)> = Vec::new();
        let slices = [self.z.saturating_sub(1), self.z, (self.z + 1).min(d - 1)];
        for y in 0..h {
            let lines = [y.saturating_sub(1), y, (y + 1).min(h - 1)];
            // (the voxels past the volume's faces are its outermost ones once more)
            let mut rows = [0; 9];
            for (k, r) in rows.iter_mut().enumerate() {
                *r = slices[k / 3] * h + lines[k % 3];
            }
            if !rows.iter().any(|&r| self.before[r]) {
                continue;
            }
            let own = &self.has[(self.z * h + y) * words..][..words];
            let near = |k: usize| rows.iter().fold(0, |m, &r| m | self.has[r * words + k]);
            let (mut left, mut here) = (0u64, near(0));
            for k in 0..words {
                let right = if k + 1 < words { near(k + 1) } else { 0 };
                let mut grown = here | here << 1 | left >> 63 | here >> 1 | right << 63;
                (left, here) = (here, right);
                if k + 1 == words {
                    grown &= self.last_word;
                }
                let mut new = grown & !own[k];
                while new != 0 {
                    let part = new.trailing_zeros() as usize / LANES;
                    let mask = (new >> (part * LANES)) as u16;
                    new &= !(0xffff << (part * LANES));
                    let x = k * 64 + part * LANES;
                    if mask.count_ones() < FEW {
                        each(mask, |i| {
                            let at = (x + i) * new_ones.parts + y / LANES;
                            if new_ones.left[at] == 0 {
                                columns.push(((x + i) as u32, (y / LANES) as u32));
                            }
                            new_ones.left[at] |= 1 << (y % LANES);
                        });
                        continue;
                    }
                    new_ones.along.push(Block {
                        y: y as u32,
                        x: x as u32,
                        mask,
                        held: means(self.held, rows.map(|r| r * self.stride + x)),
                    });
                }
            }
        }
        for (x, part) in columns {
            let (x, y) = (x as usize, part as usize * LANES);
            let mask = std::mem::take(&mut new_ones.left[x * new_ones.parts + part as usize]);
            let near = [x.saturating_sub(1), x, (x + 1).min(w - 1)];
            let mut rows = [0; 9];
            for (k, r) in rows.iter_mut().enumerate() {
                *r = (slices[k / 3] * w + near[k % 3]) * self.turned_stride + y;
            }
            new_ones.across.push(Block {
                y: x as u32,
                x: y as u32,
                mask,
                held: means(self.turned, rows),
            });
        }
    }
}

/// The means of the 27 voxels around each of sixteen, of those that have a value; `at`: where the nine rows
/// begin, a voxel before the first.
#[inline(always)]
fn means(held: &[i32], at: [usize; 9]) -> [i32; LANES] {
    let mut sum = [0i32; LANES];
    for r in at {
        let row: &[i32; LANES + 2] = held[r..r + LANES + 2].try_into().expect("a row's lanes");
        for i in 0..LANES {
            sum[i] += row[i] + row[i + 1] + row[i + 2];
        }
    }
    let mut out = [0i32; LANES];
    for i in 0..LANES {
        // (at most 26 have one)
        let count = sum[i] & 31;
        let mean = (sum[i] >> 5) as f32 / count as f32;
        out[i] = rounded(mean) * 32 + 1;
    }
    out
}

/// To the nearest whole number, halves away from 0 (the fraction is exact in single precision).
#[inline(always)]
fn rounded(v: f32) -> i32 {
    // (no value here comes near the ends of the whole numbers; a mean of none is not used)
    let whole = v as i32;
    let left = v - whole as f32;
    whole + i32::from(left >= 0.5) - i32::from(left <= -0.5)
}

/// Whole numbers on a grid, as real ones, x fastest.
struct Whole {
    dims: [usize; 3],
    v: Vec<f32>,
}

/// A row of weighted sums: each of `out` the sum of `rows[i][x] * weights[i]` in order, rounded.
struct Sums<'a> {
    rows: &'a [&'a [f32]],
    weights: &'a [f32],
    out: &'a mut [f32],
}

impl Sums<'_> {
    #[inline(always)]
    fn block<const T: usize>(&mut self, x: usize) {
        let mut sum = [0f32; T];
        for (row, &k) in self.rows.iter().zip(self.weights) {
            let row: &[f32; T] = row[x..x + T].try_into().expect("a block");
            for (s, v) in sum.iter_mut().zip(row) {
                *s += v * k;
            }
        }
        for (o, s) in self.out[x..x + T].iter_mut().zip(sum) {
            // (kept in 16 bits)
            *o = f32::from(rounded(s) as i16);
        }
    }
}

impl Kernel for Sums<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let n = self.out.len();
        let mut x = 0;
        while x + 64 <= n {
            self.block::<64>(x);
            x += 64;
        }
        while x + 16 <= n {
            self.block::<16>(x);
            x += 16;
        }
        while x < n {
            self.block::<1>(x);
            x += 1;
        }
    }
}

impl Whole {
    fn new(dims: [usize; 3]) -> Whole {
        Whole {
            dims,
            v: vec![0.0; dims.iter().product()],
        }
    }

    fn row(&self, y: usize, z: usize) -> &[f32] {
        &self.v[(z * self.dims[1] + y) * self.dims[0]..][..self.dims[0]]
    }

    /// Convolved along x, y and z, each rounded, a voxel past the ends the last one: the values in `at`.
    fn convolved(&self, weights: &[f32], at: Region) -> Whole {
        let [w, h, d] = self.dims;
        let (taps, half) = (weights.len(), weights.len() / 2);
        // the place on an axis that weight `i` is for at `v`
        let near = |v: usize, i: usize, n: usize| (v + i).saturating_sub(half).min(n - 1);
        let reach = |a: usize, n: usize| {
            at.from[a].saturating_sub(half)..(at.from[a] + at.size[a] + taps - half).min(n)
        };
        let (lines, slices) = (reach(1, h), reach(2, d));
        let mut two = Whole::new([at.size[0], at.size[1], slices.len()]);
        two.v
            .par_chunks_mut(at.size[0] * at.size[1])
            .enumerate()
            .for_each(|(k, out)| {
                let mut one = Whole::new([at.size[0], lines.len(), 1]);
                let mut padded = vec![0f32; w + taps];
                for (y, out) in one.v.chunks_mut(at.size[0]).enumerate() {
                    let row = self.row(lines.start + y, slices.start + k);
                    padded[..half].fill(row[0]);
                    padded[half..half + w].copy_from_slice(row);
                    padded[half + w..].fill(row[w - 1]);
                    along(weights, |i| &padded[at.from[0] + i..], out);
                }
                for (y, out) in out.chunks_mut(at.size[0]).enumerate() {
                    let y = at.from[1] + y;
                    along(weights, |i| one.row(near(y, i, h) - lines.start, 0), out);
                }
            });
        let mut out = Whole::new(self.dims);
        out.v
            .par_chunks_mut(w * h)
            .enumerate()
            .skip(at.from[2])
            .take(at.size[2])
            .for_each(|(z, out)| {
                for y in 0..at.size[1] {
                    let out = &mut out[(at.from[1] + y) * w + at.from[0]..][..at.size[0]];
                    along(weights, |i| two.row(y, near(z, i, d) - slices.start), out);
                }
            });
        out
    }

    /// Every voxel made two by two by two on a grid of `dims`, then convolved along x, y and z, each rounded:
    /// the values in `at`.
    fn doubled(&self, weights: &[f32], at: Region, dims: [usize; 3], past: Past) -> Vec<i16> {
        let (taps, half) = (weights.len(), weights.len() / 2);
        // the pair of voxels of the doubled grid that weight `i` is for at `v`
        let near = |v: usize, i: usize, a: usize| (v + i).saturating_sub(half).min(dims[a] - 1) / 2;
        // the half grid's voxel of a pair (`None`: a 0)
        let of = |k: usize, a: usize| match past {
            Past::Repeated => Some(k.min(self.dims[a] - 1)),
            Past::Zero => (k < self.dims[a]).then_some(k),
        };
        // (the two rows, and the two slices, of a pair are the same: they are made once)
        let reach = |a: usize| {
            let last = (at.from[a] + at.size[a] + taps - half).min(dims[a]);
            at.from[a].saturating_sub(half) / 2..last.div_ceil(2)
        };
        let (lines, slices) = (reach(1), reach(2));
        let mut two = Whole::new([at.size[0], at.size[1], slices.len()]);
        two.v
            .par_chunks_mut(at.size[0] * at.size[1])
            .enumerate()
            .for_each(|(k, out)| {
                let Some(z) = of(slices.start + k, 2) else {
                    return;
                };
                let mut one = Whole::new([at.size[0], lines.len(), 1]);
                let mut padded = vec![0f32; at.size[0] + taps];
                for (y, out) in one.v.chunks_mut(at.size[0]).enumerate() {
                    let Some(y) = of(lines.start + y, 1) else {
                        continue;
                    };
                    let row = self.row(y, z);
                    for (i, v) in padded.iter_mut().enumerate() {
                        *v = of(near(at.from[0], i, 0), 0).map_or(0.0, |x| row[x]);
                    }
                    along(weights, |i| &padded[i..], out);
                }
                for (y, out) in out.chunks_mut(at.size[0]).enumerate() {
                    let y = at.from[1] + y;
                    along(weights, |i| one.row(near(y, i, 1) - lines.start, 0), out);
                }
            });
        let mut out = vec![0i16; at.len()];
        out.par_chunks_mut(at.size[0] * at.size[1])
            .enumerate()
            .for_each(|(k, out)| {
                let z = at.from[2] + k;
                let mut sums = vec![0f32; at.size[0]];
                for (y, out) in out.chunks_mut(at.size[0]).enumerate() {
                    let row = |i: usize| two.row(y, near(z, i, 2) - slices.start);
                    along(weights, row, &mut sums);
                    for (o, &v) in out.iter_mut().zip(&sums) {
                        *o = v as i16;
                    }
                }
            });
        out
    }
}

/// `out[x]` the sum of `row(i)[x] * weights[i]`, rounded.
fn along<'a>(weights: &[f32], row: impl Fn(usize) -> &'a [f32], out: &mut [f32]) {
    let rows: Vec<&[f32]> = (0..weights.len()).map(row).collect();
    wide::run(Sums {
        rows: &rows,
        weights,
        out,
    });
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::mri::types;
    use larmorx_fs_core::mri::volume::Mri;
    use larmorx_fs_core::volume::{Dst, VolOut};
    use larmorx_fs_core::{Environment, Process};

    use super::*;

    fn new(v: VolOut, or: Mri) -> Mri {
        match v {
            VolOut::New(m) => m,
            _ => or,
        }
    }

    fn numbers(m: &Mri) -> Vec<i16> {
        let v = m.voxels.as_deref().unwrap_or(&[]);
        v.chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect()
    }

    /// The steps against the library's, which make each volume whole.
    #[test]
    fn as_the_library_steps() {
        let mut z = 88_172_645_463_325_252u64;
        let mut draw = |n: usize| {
            z ^= z << 13;
            z ^= z >> 7;
            z ^= z << 17;
            (z % n as u64) as usize
        };
        for dims in [[40, 26, 32], [18, 36, 20], [34, 34, 8]] {
            let n: usize = dims.iter().product();
            let mut p = Process::silent(Environment::from_process(), UpstreamDefects::Reproduce);
            let [w, h, d] = dims.map(|v| v as i32);
            let mut bias = p.mri_alloc(w, h, d, types::SHORT, 1, true).unwrap();
            let mut marked = p.mri_alloc(w, h, d, types::UCHAR, 1, true).unwrap();
            let mut control = Control::new(dims);
            for _ in 0..25 {
                let (o, v) = (draw(n), (draw(900) as i16) + 600);
                control.mark(o, v);
                bias.voxels.as_mut().unwrap()[2 * o..2 * o + 2].copy_from_slice(&v.to_le_bytes());
                marked.voxels.as_mut().unwrap()[o] = 1;
            }
            let v = p
                .mri_voronoi_diagram(&mut bias, &mut marked, Dst::Src, 1)
                .unwrap();
            let mut bias = new(v, bias);
            let mut mine = control;
            let kernels = [16.0, 2.0].map(|s| p.mri_gaussian_1d(s, 100).unwrap());
            let weights = kernels.each_ref().map(|k| crate::em::intensity::values(k));
            let at = Region {
                from: [3, 5, 1],
                size: [dims[0] - 5, dims[1] - 5, dims[2] - 2],
            };
            let field = mine.smoothed(at, (&weights[0], &weights[1]), (dims, Past::Repeated));
            let filled: Vec<i16> = mine.marked().iter().map(|v| v.1).collect();
            assert_eq!(filled, numbers(&bias), "{dims:?}: filled");
            let small = p.mri_downsample2(&mut bias, Dst::New).unwrap();
            let mut small = new(small, bias);
            let whole = |w: &Whole| -> Vec<i16> { w.v.iter().map(|&v| v as i16).collect() };
            assert_eq!(whole(&mine.halved()), numbers(&small), "{dims:?}: halved");
            let smooth = p
                .mri_convolve_gaussian(&mut small, Dst::New, &kernels[0], 1)
                .unwrap();
            let mut smooth = new(smooth, small);
            let half = mine.halved();
            let all = Region {
                from: [0; 3],
                size: half.dims,
            };
            assert_eq!(
                whole(&half.convolved(&weights[0], all)),
                numbers(&smooth),
                "{dims:?}: smoothed"
            );
            let large = p.mri_upsample2(&mut smooth, Dst::New).unwrap();
            let mut large = new(large, smooth);
            let last = p
                .mri_convolve_gaussian(&mut large, Dst::New, &kernels[1], 1)
                .unwrap();
            let last = numbers(&new(last, large));
            let mut wanted = Vec::new();
            for z in 0..at.size[2] {
                for y in 0..at.size[1] {
                    let o = ((at.from[2] + z) * dims[1] + at.from[1] + y) * dims[0] + at.from[0];
                    wanted.extend_from_slice(&last[o..o + at.size[0]]);
                }
            }
            assert_eq!(field.v, wanted, "{dims:?}: the field");
        }
    }
}
