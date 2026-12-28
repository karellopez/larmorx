// SPDX-License-Identifier: Apache-2.0
//! The median filter (spec §3.1): each voxel the middle one of the values in a cube around it, the faces' voxels repeated outside.
//!
//! FreeSurfer sorts every voxel's list. Here a small window is narrowed down for sixteen voxels side by side (the least and the greatest
//! of a few more than half the values are never the middle one: they are thrown out, the next value taken in, until one is left), and a
//! large one moves along a row over the frame's values in order of size, a bit for each: a step changes one face of the cube, and the
//! middle one is found again a few bits away.

use larmorx_core::glibc_qsort::qsort;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::threads::{each, pieces};

/// The largest window that is narrowed down.
const SMALL: usize = 125;
/// Voxels side by side.
const N: usize = 16;

/// A frame with its faces repeated around it.
struct Padded {
    v: Vec<f32>,
    row: usize,
    slice: usize,
}

/// The window: its half width along the rows and columns, and from slice to slice.
#[derive(Clone, Copy)]
struct Window {
    half: usize,
    deep: usize,
}

impl Window {
    fn count(self) -> usize {
        (2 * self.half + 1).pow(2) * (2 * self.deep + 1)
    }
}

/// `width`: the window's, odd. `after`: the slices that lie behind the frame's last one, instead of that one repeated.
pub(super) fn filter(
    frame: &[f32],
    after: &[f32],
    n: [usize; 3],
    width: usize,
    out: &mut [f32],
    threads: usize,
) {
    let [w, h, d] = n;
    if frame.is_empty() {
        return;
    }
    let half = width / 2;
    let window = Window {
        half,
        deep: if d == 1 { 0 } else { half },
    };
    let padded = Padded::new(frame, after, n, window);
    let sum = padded.v.iter().fold(0f32, |s, v| s + v * 0.0);
    // (zeros of both signs are the same to a sort and not to a file)
    let signs = padded.v.iter().fold((false, false), |(p, m), v| {
        let zero = *v == 0.0;
        (
            p | (zero && v.is_sign_positive()),
            m | (zero && v.is_sign_negative()),
        )
    });
    let rows = pieces(out, w);
    if sum != 0.0 || sum.is_nan() || signs == (true, true) {
        each(threads, rows, |(at, row)| {
            for (x, o) in row.iter_mut().enumerate() {
                *o = padded.sorted([x, at / w % h, at / w / h], window);
            }
        });
    } else if window.count() <= SMALL {
        each(threads, rows, |(at, row)| {
            wide::run(Narrowed {
                from: &padded,
                window,
                at: padded.at([0, at / w % h, at / w / h], window),
                out: row,
            });
        });
    } else {
        let order = Order::of(&padded.v);
        each(threads, pieces(out, w * h), |(at, slice)| {
            let mut moving = Moving::new(&order, window.count() / 2);
            for (y, row) in slice.chunks_mut(w).enumerate() {
                moving.along(&padded, window, padded.at([0, y, at / (w * h)], window), row);
            }
        });
    }
}

impl Padded {
    fn new(frame: &[f32], after: &[f32], [w, h, d]: [usize; 3], window: Window) -> Padded {
        let (half, deep) = (window.half, window.deep);
        let (row, rows) = (w + 2 * half, h + 2 * half);
        let mut v = Vec::with_capacity(row * rows * (d + 2 * deep));
        for z in 0..d + 2 * deep {
            let behind = z.checked_sub(deep + d).filter(|k| (k + 1) * w * h <= after.len());
            let slice = match behind {
                Some(k) => &after[k * w * h..][..w * h],
                None => &frame[z.saturating_sub(deep).min(d - 1) * w * h..][..w * h],
            };
            for y in 0..rows {
                let own = &slice[y.saturating_sub(half).min(h - 1) * w..][..w];
                v.extend(std::iter::repeat_n(own[0], half));
                v.extend_from_slice(own);
                v.extend(std::iter::repeat_n(own[w - 1], half));
            }
        }
        Padded {
            v,
            row,
            slice: row * rows,
        }
    }

    /// Where a voxel's window begins.
    fn at(&self, [x, y, z]: [usize; 3], _: Window) -> usize {
        z * self.slice + y * self.row + x
    }

    /// The middle one as FreeSurfer's sort leaves it: values that are no numbers compare as nothing else does.
    fn sorted(&self, at: [usize; 3], window: Window) -> f32 {
        let first = self.at(at, window);
        let side = 2 * window.half + 1;
        let mut list = Vec::with_capacity(window.count());
        for z in 0..2 * window.deep + 1 {
            for y in 0..side {
                for x in 0..side {
                    list.push(self.v[first + z * self.slice + y * self.row + x]);
                }
            }
        }
        qsort(&mut list, |a: &f32, b: &f32| compare(*a, *b));
        list[list.len() / 2]
    }
}

/// The order in which FreeSurfer sorts.
fn compare(a: f32, b: f32) -> i32 {
    i32::from(a > b) - i32::from(a < b)
}

/// The middle one of an even window's list (FS-2076): the first `width`³ values of the wider window it goes through (of none: the first
/// value).
pub(super) fn even(frame: &[f32], n: [usize; 3], width: usize, out: &mut [f32], threads: usize) {
    let [w, h, d] = n;
    let half = (width / 2) as isize;
    let size = if d == 1 { width.pow(2) } else { width.pow(3) };
    if size == 0 {
        out.copy_from_slice(frame);
        return;
    }
    each(threads, pieces(out, w.max(1)), |(at, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            let near = |at: usize, by: isize, n: usize| {
                at.saturating_add_signed(by).min(n - 1)
            };
            let deep = if d == 1 { 0..=0 } else { -half..=half };
            let mut list = Vec::with_capacity(size);
            'full: for dz in deep {
                for dy in -half..=half {
                    for dx in -half..=half {
                        if list.len() == size {
                            break 'full;
                        }
                        let (y, z) = (at / w % h, at / w / h);
                        list.push(frame[(near(z, dz, d) * h + near(y, dy, h)) * w + near(x, dx, w)]);
                    }
                }
            }
            qsort(&mut list, |a: &f32, b: &f32| compare(*a, *b));
            *o = list.get(size / 2).copied().unwrap_or_default();
        }
    });
}

/// A row of a small window's medians, sixteen side by side.
struct Narrowed<'a> {
    from: &'a Padded,
    window: Window,
    at: usize,
    out: &'a mut [f32],
}

impl Kernel for Narrowed<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let side = 2 * self.window.half + 1;
        let count = self.window.count();
        let mut places = [0usize; SMALL];
        for (k, p) in places[..count].iter_mut().enumerate() {
            let (x, y, z) = (k % side, k / side % side, k / side / side);
            *p = self.at + z * self.from.slice + y * self.from.row + x;
        }
        let (v, places) = (&self.from.v[..], &places[..count]);
        let w = self.out.len();
        let mut x = 0;
        while x < w {
            // (the last ones of a row again with those before them)
            let first = x.min(w.saturating_sub(N));
            let many = N.min(w);
            let mut some = [[0f32; N]; SMALL / 2 + 3];
            let load = |k: usize| -> [f32; N] {
                let mut l = [0f32; N];
                l[..many].copy_from_slice(&v[places[k] + first..][..many]);
                l
            };
            let mut size = count / 2 + 2;
            for (k, s) in some[..size.min(count)].iter_mut().enumerate() {
                *s = load(k);
            }
            size = size.min(count);
            let mut next = size;
            while size > 1 {
                least_and_greatest(&mut some[..size]);
                // (the first and the last one are the least and the greatest)
                if next < count {
                    some[0] = load(next);
                    next += 1;
                    size -= 1;
                } else if size == 2 {
                    size = 1;
                } else {
                    some.copy_within(1..size - 1, 0);
                    size -= 2;
                }
            }
            self.out[first..first + many].copy_from_slice(&some[0][..many]);
            x += N;
        }
    }
}

/// Puts the least of each column first and the greatest last.
#[inline(always)]
fn least_and_greatest(v: &mut [[f32; N]]) {
    #[inline(always)]
    fn order(v: &mut [[f32; N]], a: usize, b: usize) {
        let (x, y) = (v[a], v[b]);
        for i in 0..N {
            v[a][i] = if y[i] < x[i] { y[i] } else { x[i] };
            v[b][i] = if y[i] < x[i] { x[i] } else { y[i] };
        }
    }
    let n = v.len();
    let half = n / 2;
    // (pairs from outside in: the smaller one of each in the first half)
    for i in 0..half {
        order(v, i, n - 1 - i);
    }
    let lower = n.div_ceil(2);
    for i in 1..lower {
        order(v, 0, i);
    }
    for i in half..n - 1 {
        order(v, i, n - 1);
    }
}

/// A frame's voxels in order of their values.
struct Order {
    /// Each voxel's place in the order.
    place: Vec<u32>,
    values: Vec<f32>,
}

impl Order {
    fn of(v: &[f32]) -> Order {
        let mut list: Vec<(f32, u32)> = v.iter().copied().zip(0..).collect();
        list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut place = vec![0; v.len()];
        for (k, (_, i)) in (0u32..).zip(&list) {
            place[*i as usize] = k;
        }
        Order {
            place,
            values: list.into_iter().map(|l| l.0).collect(),
        }
    }
}

/// The values of a window, a bit at each one's place in the order.
struct Moving<'a> {
    order: &'a Order,
    bits: Vec<u64>,
    /// The place looked at, and how many of the window's values lie before it.
    at: usize,
    below: usize,
    middle: usize,
}

impl<'a> Moving<'a> {
    fn new(order: &'a Order, middle: usize) -> Moving<'a> {
        Moving {
            order,
            bits: vec![0; order.values.len().div_ceil(64)],
            at: 0,
            below: 0,
            middle,
        }
    }

    fn turn(&mut self, voxel: usize) {
        let place = self.order.place[voxel] as usize;
        let (word, bit) = (place / 64, 1 << (place % 64));
        self.bits[word] ^= bit;
        if place < self.at {
            let there = self.bits[word] & bit != 0;
            self.below = self.below.wrapping_add_signed(if there { 1 } else { -1 });
        }
    }

    /// One face of the window along the rows: its values taken in, or out.
    fn face(&mut self, p: &Padded, window: Window, first: usize) {
        for z in 0..2 * window.deep + 1 {
            for y in 0..2 * window.half + 1 {
                self.turn(first + z * p.slice + y * p.row);
            }
        }
    }

    /// The value with as many of the window's before it as the middle one has.
    fn value(&mut self) -> f32 {
        // (word by word to the one that holds it, then bit by bit)
        let mut word = self.at / 64;
        self.below -= (self.bits[word] & ((1u64 << (self.at % 64)) - 1)).count_ones() as usize;
        while self.below > self.middle {
            word -= 1;
            self.below -= self.bits[word].count_ones() as usize;
        }
        loop {
            let here = self.bits[word].count_ones() as usize;
            if self.below + here > self.middle {
                break;
            }
            self.below += here;
            word += 1;
        }
        let mut bits = self.bits[word];
        for _ in self.below..self.middle {
            bits &= bits - 1;
        }
        self.at = word * 64 + bits.trailing_zeros() as usize;
        self.below = self.middle;
        self.order.values[self.at]
    }

    fn along(&mut self, p: &Padded, window: Window, first: usize, out: &mut [f32]) {
        let side = 2 * window.half + 1;
        for x in 0..side {
            self.face(p, window, first + x);
        }
        for (x, o) in out.iter_mut().enumerate() {
            if x > 0 {
                self.face(p, window, first + x - 1);
                self.face(p, window, first + x + side - 1);
            }
            *o = self.value();
        }
        for x in 0..side {
            self.face(p, window, first + out.len() - 1 + x);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers of a simple generator.
    fn made(n: usize, few: bool) -> Vec<f32> {
        let mut s = 12345u64;
        let next = || {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let v = (s >> 40) as f32 - 8e6;
            if few { (v / 4e6).round() + 10.0 } else { v }
        };
        std::iter::repeat_with(next).take(n).collect()
    }

    #[test]
    fn every_way_finds_the_middle_one() {
        for (n, few) in [([19, 7, 6], false), ([5, 9, 4], true), ([33, 20, 1], false), ([1, 1, 3], true)] {
            let v = made(n.iter().product(), few);
            for width in [1, 3, 5, 7, 9] {
                let half = width / 2;
                let window = Window { half, deep: if n[2] == 1 { 0 } else { half } };
                let padded = Padded::new(&v, &[], n, window);
                for threads in [1, 3] {
                    let mut out = vec![0f32; v.len()];
                    filter(&v, &[], n, width, &mut out, threads);
                    for (i, o) in out.iter().enumerate() {
                        let at = [i % n[0], i / n[0] % n[1], i / n[0] / n[1]];
                        assert_eq!(*o, padded.sorted(at, window), "{n:?} {width} {i}");
                    }
                }
            }
        }
    }
}
