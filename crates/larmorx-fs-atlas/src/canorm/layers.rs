// SPDX-License-Identifier: Apache-2.0
//! The way out from the control points (`specs/freesurfer-filter.md` §24): layer after layer, each voxel the mean of
//! its neighbours in the layers before.
//!
//! What a layer holds is found from rows of bits, one a voxel. Where it lies along a row its voxels take the sums of
//! the 27 numbers around them together, a block at once; where the layers follow one another along the row, a layer has
//! a voxel or two of it, and those are summed one by one: their neighbours are at hand, as the next row's voxel reads
//! them too. A number is of 16 bits where 27 of them fit into one (the points' values less their middle: how many of
//! the 27 have a value is counted from the bits), else of 32, `32 value + 1` or 0, whose sums hold the count.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

/// Which voxels have a value: a bit for each, by rows.
pub struct Grid {
    pub dims: [usize; 3],
    words: usize,
    bits: Vec<u64>,
}

impl Grid {
    pub fn new(dims: [usize; 3]) -> Grid {
        let [w, h, d] = dims;
        let words = w.div_ceil(64);
        Grid {
            dims,
            words,
            bits: vec![0; words * h * d],
        }
    }

    pub fn clear(&mut self) {
        self.bits.fill(0);
    }

    fn place(&self, o: usize) -> (usize, usize) {
        let (r, x) = (o / self.dims[0], o % self.dims[0]);
        (r * self.words + x / 64, x % 64)
    }

    pub fn has(&self, o: usize) -> bool {
        let (k, bit) = self.place(o);
        self.bits[k] >> bit & 1 != 0
    }

    pub fn put(&mut self, o: usize, on: bool) {
        let (k, bit) = self.place(o);
        self.bits[k] = self.bits[k] & !(1 << bit) | u64::from(on) << bit;
    }

    fn row(&self, r: usize) -> &[u64] {
        &self.bits[r * self.words..][..self.words]
    }

    /// The voxels that have a value, in their order.
    pub fn marked(&self) -> impl Iterator<Item = usize> + '_ {
        let (w, words) = (self.dims[0], self.words.max(1));
        let each = self.bits.iter().enumerate();
        each.flat_map(move |(k, &word)| {
            let first = k / words * w + k % words * 64;
            bits_of(word).map(move |x| first + x)
        })
    }
}

/// The bits of a row from the one before `x` to the one after `x + n`, the row's ends (`w` bits) repeated beside it.
#[inline(always)]
fn window(row: &[u64], w: usize, x: usize, n: usize) -> u64 {
    let (k, at) = (x / 64, x % 64);
    let own = row[k] >> at & ((1 << n) - 1);
    let before = match (at, k) {
        (0, 0) => row[0] & 1,
        (0, _) => row[k - 1] >> 63,
        _ => row[k] >> (at - 1) & 1,
    };
    let all = own << 1 | before;
    let left = w - x;
    if left <= n {
        return all | (all >> left & 1) << (left + 1);
    }
    let after = if at + n < 64 {
        row[k] >> (at + n) & 1
    } else {
        row[k + 1] & 1
    };
    all | after << (n + 1)
}

/// The places of a word's bits.
#[inline(always)]
fn bits_of(mut left: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let x = (left != 0).then(|| left.trailing_zeros() as usize);
        left &= left.wrapping_sub(1);
        x
    })
}

/// How many of the 27 voxels around each of a block have a value: a number's five binary places, a word each.
struct Counts([u32; 5]);

impl Counts {
    /// From the nine rows' [`window`]s.
    #[inline(always)]
    fn new(near: [u64; 9]) -> Counts {
        let mut n = [0u32; 5];
        for row in near {
            let [a, b, c] = [row as u32, (row >> 1) as u32, (row >> 2) as u32];
            let (ones, twos) = (a ^ b ^ c, a & b | c & (a ^ b));
            let mut carry = n[0] & ones;
            n[0] ^= ones;
            let two = n[1] ^ twos;
            (n[1], carry) = (two ^ carry, n[1] & twos | carry & two);
            for place in &mut n[2..] {
                (*place, carry) = (*place ^ carry, *place & carry);
            }
        }
        Counts(n)
    }

    #[inline(always)]
    fn at(&self, i: usize) -> u32 {
        let places = self.0.iter().enumerate();
        places.fold(0, |n, (k, place)| n | (place >> i & 1) << k)
    }
}

/// A kind of number that a voxel holds, 0 where it has no value.
pub trait Number: Copy + Default + Send + Sync {
    /// What 27 of them add up to.
    type Sum: Copy + Default;

    /// So many of them, all 0.
    fn zeros(n: usize) -> Vec<Self>;

    fn add(sum: Self::Sum, v: Self) -> Self::Sum;

    /// The mean of those of the 27 that have a value, `count` of them.
    fn mean(sum: Self::Sum, count: u32) -> Self;
}

impl Number for i32 {
    type Sum = i32;

    fn zeros(n: usize) -> Vec<i32> {
        larmorx_core::pages::zeros(n)
    }

    #[inline(always)]
    fn add(sum: i32, v: i32) -> i32 {
        sum + v
    }

    #[inline(always)]
    fn mean(sum: i32, _: u32) -> i32 {
        // (at most 26 have one)
        nearest((sum >> 5) as f32 / (sum & 31) as f32) * 32 + 1
    }
}

impl Number for i16 {
    type Sum = i16;

    fn zeros(n: usize) -> Vec<i16> {
        larmorx_core::pages::zeros(n)
    }

    #[inline(always)]
    fn add(sum: i16, v: i16) -> i16 {
        sum.wrapping_add(v)
    }

    #[inline(always)]
    fn mean(sum: i16, count: u32) -> i16 {
        half_up(f32::from(sum) / count as f32) as i16
    }
}

/// The means of the 27 voxels around each of `N`, of those that have a value; `at`: where the nine rows begin, a voxel
/// before the first.
#[inline(always)]
fn means<T: Number, const N: usize>(held: &[T], at: [usize; 9], counts: &Counts) -> [T; N] {
    let mut sum = [T::Sum::default(); N];
    for r in at {
        let row = &held[r..r + N + 2];
        for i in 0..N {
            sum[i] = T::add(T::add(T::add(sum[i], row[i]), row[i + 1]), row[i + 2]);
        }
    }
    let mut out = [T::default(); N];
    for i in 0..N {
        out[i] = T::mean(sum[i], counts.at(i));
    }
    out
}

/// The same for voxel `i` alone.
#[inline(always)]
fn mean<T: Number>(held: &[T], at: [usize; 9], i: usize, counts: &Counts) -> T {
    let mut sum = T::Sum::default();
    for r in at {
        for &v in &held[r + i..r + i + 3] {
            sum = T::add(sum, v);
        }
    }
    T::mean(sum, counts.at(i))
}

/// To the nearest whole number, halves away from 0 (the fraction is exact in single precision).
#[inline(always)]
fn nearest(v: f32) -> i32 {
    // (no value here comes near the ends of the whole numbers; a mean of none is not used)
    let whole = v as i32;
    let left = v - whole as f32;
    whole + i32::from(left >= 0.5) - i32::from(left <= -0.5)
}

/// To the nearest whole number, halves up: away from 0 for the value above it that this is a part of.
#[inline(always)]
fn half_up(v: f32) -> i32 {
    let whole = v as i32;
    let left = v - whole as f32;
    whole + i32::from(left >= 0.5) - i32::from(left < -0.5)
}

/// Each voxel's number, by rows, the ends of every row repeated beside it.
pub struct Around<T> {
    dims: [usize; 3],
    /// Numbers in a row: one before its first voxel, whole blocks, one after them.
    stride: usize,
    held: Vec<T>,
}

/// So many voxels are the most that are taken at once.
const WIDEST: usize = 32;

impl<T: Number> Around<T> {
    pub fn new(grid: &Grid) -> Around<T> {
        let [w, h, d] = grid.dims;
        let stride = w.next_multiple_of(WIDEST) + 2;
        Around {
            dims: grid.dims,
            stride,
            held: T::zeros(stride * h * d),
        }
    }

    pub fn clear(&mut self) {
        let empty = |c: &mut [T]| c.fill(T::default());
        self.held.par_chunks_mut(1 << 16).for_each(empty);
    }

    fn place(&self, o: usize) -> usize {
        o / self.dims[0] * self.stride + o % self.dims[0] + 1
    }

    pub fn put(&mut self, o: usize, v: T) {
        let at = self.place(o);
        self.held[at] = v;
    }

    pub fn at(&self, o: usize) -> T {
        self.held[self.place(o)]
    }

    /// The numbers of row `r`.
    pub fn row(&self, r: usize) -> &[T] {
        &self.held[r * self.stride + 1..][..self.dims[0]]
    }

    /// Another's numbers, changed by `f`.
    pub fn take<U: Number>(&mut self, other: &Around<U>, f: impl Fn(U) -> T + Sync) {
        self.held
            .par_chunks_mut(self.stride)
            .zip(other.held.par_chunks(other.stride))
            .for_each(|(to, from)| to.iter_mut().zip(from).for_each(|(t, &v)| *t = f(v)));
    }

    /// Every voxel given a number, from those of the points `at`; `N` voxels at once.
    fn fill<const N: usize>(&mut self, grid: &mut Grid, at: &[usize]) {
        let [w, h, d] = self.dims;
        if w * h * d == 0 || at.is_empty() {
            return;
        }
        let (stride, words) = (self.stride, grid.words);
        let ends = |row: &mut [T]| (row[0], row[w + 1]) = (row[1], row[w]);
        // the rows that changed in the layer before
        let mut changed = vec![false; h * d];
        for &o in at {
            changed[o / w] = true;
            ends(&mut self.held[o / w * stride..][..stride]);
        }
        let mut news: Vec<News<T, N>> = vec![News::default(); d];
        loop {
            let (around, bits, before) = (&*self, &*grid, &changed);
            news.par_iter_mut().enumerate().for_each(|(z, new)| {
                new.blocks.clear();
                new.ones.clear();
                let near = z.saturating_sub(1)..(z + 2).min(d);
                if before[near.start * h..near.end * h].contains(&true) {
                    wide::run(Layer {
                        grid: bits,
                        around,
                        before,
                        z,
                        new,
                    });
                }
            });
            if (news.iter()).all(|n| n.blocks.is_empty() && n.ones.is_empty()) {
                return;
            }
            (grid.bits.par_chunks_mut(words * h))
                .zip(self.held.par_chunks_mut(stride * h))
                .zip(changed.par_chunks_mut(h))
                .zip(&news)
                .for_each(|(((bits, held), changed), new)| {
                    changed.fill(false);
                    for one in &new.blocks {
                        let (y, x) = (one.row as usize, one.first as usize);
                        changed[y] = true;
                        bits[y * words + x / 64] |= u64::from(one.mask) << (x % 64);
                        let row = &mut held[y * stride..][..stride];
                        for (i, to) in row[x + 1..][..N].iter_mut().enumerate() {
                            *to = if one.mask >> i & 1 != 0 {
                                one.held[i]
                            } else {
                                *to
                            };
                        }
                        ends(row);
                    }
                    for &(y, x, v) in &new.ones {
                        let (y, x) = (y as usize, x as usize);
                        changed[y] = true;
                        bits[y * words + x / 64] |= 1 << (x % 64);
                        let row = &mut held[y * stride..][..stride];
                        row[x + 1] = v;
                        if x == 0 || x + 1 == w {
                            ends(row);
                        }
                    }
                });
        }
    }
}

impl Around<i16> {
    /// Every voxel given a number, from those of the points `at`: 27 of them fit into one.
    pub fn fill_from(&mut self, grid: &mut Grid, at: &[usize]) {
        self.fill::<WIDEST>(grid, at);
    }
}

impl Around<i32> {
    /// Every voxel given a number, from those of the points `at`.
    pub fn fill_from(&mut self, grid: &mut Grid, at: &[usize]) {
        self.fill::<16>(grid, at);
    }
}

/// A slice's voxels of a layer.
#[derive(Clone)]
struct News<T, const N: usize> {
    blocks: Vec<Block<T, N>>,
    /// Row, place and number.
    ones: Vec<(u32, u32, T)>,
}

impl<T, const N: usize> Default for News<T, N> {
    fn default() -> Self {
        News {
            blocks: Vec::new(),
            ones: Vec::new(),
        }
    }
}

/// The fewest voxels of a block that are taken together.
const FEW: u32 = 5;

/// `N` voxels of a row in a layer: which of them are in it, and what they hold.
#[derive(Clone)]
struct Block<T, const N: usize> {
    row: u32,
    first: u32,
    mask: u32,
    held: [T; N],
}

/// A slice's part of a layer.
struct Layer<'a, T, const N: usize> {
    grid: &'a Grid,
    around: &'a Around<T>,
    before: &'a [bool],
    z: usize,
    new: &'a mut News<T, N>,
}

impl<T: Number, const N: usize> Kernel for Layer<'_, T, N> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let ([w, h, d], words) = (self.grid.dims, self.grid.words);
        let (held, stride) = (&self.around.held[..], self.around.stride);
        let last_word = u64::MAX >> ((64 - w % 64) % 64);
        let slices = [self.z.saturating_sub(1), self.z, (self.z + 1).min(d - 1)];
        for y in 0..h {
            let own = self.grid.row(self.z * h + y);
            // the voxels of a word that have no value yet
            let free = |k: usize| !own[k] & if k + 1 == words { last_word } else { u64::MAX };
            if (0..words).all(|k| free(k) == 0) {
                continue;
            }
            let lines = [y.saturating_sub(1), y, (y + 1).min(h - 1)];
            // (the voxels past the volume's faces are its outermost ones once more)
            let at: [usize; 9] = std::array::from_fn(|k| slices[k / 3] * h + lines[k % 3]);
            if !at.iter().any(|&r| self.before[r]) {
                continue;
            }
            let rows = at.map(|r| self.grid.row(r));
            let near = |k: usize| rows.iter().fold(0, |m, row| m | row[k]);
            for k in 0..words {
                let free = free(k);
                if free == 0 {
                    continue;
                }
                let here = near(k);
                let mut grown = here | here << 1 | here >> 1;
                if free & 1 != 0 && k > 0 {
                    grown |= near(k - 1) >> 63;
                }
                if free >> 63 != 0 && k + 1 < words {
                    grown |= near(k + 1) << 63;
                }
                let mut new = grown & free;
                while new != 0 {
                    let part = new.trailing_zeros() as usize / N;
                    let whole = (1u64 << N) - 1;
                    let mask = (new >> (part * N) & whole) as u32;
                    new &= !(whole << (part * N));
                    let x = k * 64 + part * N;
                    let begin = at.map(|r| r * stride + x);
                    let counts = Counts::new(rows.map(|row| window(row, w, x, N)));
                    if mask.count_ones() < FEW {
                        for i in bits_of(u64::from(mask)) {
                            let v = mean(held, begin, i, &counts);
                            self.new.ones.push((y as u32, (x + i) as u32, v));
                        }
                        continue;
                    }
                    self.new.blocks.push(Block {
                        row: y as u32,
                        first: x as u32,
                        mask,
                        held: means(held, begin, &counts),
                    });
                }
            }
        }
    }
}
