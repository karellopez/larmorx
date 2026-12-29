// SPDX-License-Identifier: Apache-2.0
//! The median filter (spec §3.1): each voxel the middle one of the values in a cube around it, the faces' voxels repeated outside.
//!
//! FreeSurfer sorts every voxel's list. Here a small window is narrowed down for sixteen voxels side by side (the least and the greatest
//! of a few more than half the values are never the middle one: they are thrown out, the next value taken in, until one is left), and a
//! large one moves along a row over some slices' values in order of size, a bit for each: a step changes one face of the cube, and the
//! middle one is found again a few bits away.

use std::ops::Range;

use larmorx_core::glibc_qsort::qsort;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::threads::{each, pieces};

use super::grid::{Number, get};

/// The largest window that is narrowed down.
const SMALL: usize = 49;
/// Voxels side by side.
const N: usize = 16;
/// The slices, and their rows, that are worked on together.
const SLICES: usize = 8;
const ROWS: usize = 48;

/// Some rows of some slices of a frame, with those around them; the frame's faces repeated.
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

/// Filters every frame of a volume where it is, by a window `width` voxels wide (odd). `on`: behind a frame's last slice lie the next
/// frame's, instead of the last one repeated (FS-2231).
///
/// Some slices at a time are worked out and then put in place; of those before them the ones that the next windows reach are kept as
/// they were.
pub(super) fn filter(values: &mut [Number], n: [usize; 3], width: usize, on: bool, threads: usize) {
    let [w, h, d] = n;
    let size = w * h;
    if values.is_empty() || size * d == 0 {
        return;
    }
    let half = width / 2;
    let window = Window {
        half,
        deep: if d == 1 { 0 } else { half },
    };
    let together = SLICES * threads.max(1);
    let mut made = vec![[0u8; 4]; size * together.min(d)];
    for f in 0..values.len() / (size * d) {
        let (frame, after) = values[f * size * d..].split_at_mut(size * d);
        let after = if on { &*after } else { &[] };
        // (the slices from `from` to the first one that is not done, as they were)
        let mut kept: Vec<Number> = Vec::new();
        for first in (0..d).step_by(together) {
            let last = (first + together).min(d);
            let from = first - kept.len() / size;
            let slice = |z: usize| -> &[Number] {
                // (`z`: counted from as many slices before the frame as the window reaches)
                let behind = z.checked_sub(window.deep + d);
                if let Some(slice) = behind.and_then(|k| after.get(k * size..(k + 1) * size)) {
                    return slice;
                }
                match z.saturating_sub(window.deep).min(d - 1) {
                    z if z < first => &kept[(z - from) * size..][..size],
                    z => &frame[z * size..][..size],
                }
            };
            let made = &mut made[..(last - first) * size];
            some_slices(&slice, n, window, first, made, threads);
            let mut were = std::mem::take(&mut kept);
            were.extend_from_slice(&frame[first * size..last * size]);
            let reach = (window.deep * size).min(were.len());
            kept = were.split_off(were.len() - reach);
            frame[first * size..last * size].copy_from_slice(made);
        }
    }
}

/// The medians of some slices, the first one's number `first`; `slice` gives a slice's values.
fn some_slices<'a>(
    slice: &(impl Fn(usize) -> &'a [Number] + Sync),
    [w, h, _]: [usize; 3],
    window: Window,
    first: usize,
    out: &mut [Number],
    threads: usize,
) {
    let mut jobs = Vec::new();
    for (k, slab) in out.chunks_mut(w * h * SLICES).enumerate() {
        let mut parts: Vec<Vec<&mut [Number]>> =
            (0..h.div_ceil(ROWS)).map(|_| Vec::new()).collect();
        for slice in slab.chunks_mut(w * h) {
            for (part, rows) in parts.iter_mut().zip(slice.chunks_mut(w * ROWS)) {
                part.push(rows);
            }
        }
        let parts = parts.into_iter().enumerate();
        jobs.extend(parts.map(|(r, p)| (first + k * SLICES, r * ROWS, p)));
    }
    each(threads, jobs, |(first, row, mut out)| {
        let rows = row..row + out[0].len() / w;
        let padded = Padded::new(slice, [w, h], window, rows, first..first + out.len());
        let mut places = Vec::new();
        for (z, slice) in out.iter_mut().enumerate() {
            for (y, row) in slice.chunks_mut(w).enumerate() {
                places.push((z * padded.slice + y * padded.row, row));
            }
        }
        if padded.is_odd() {
            for (at, row) in places {
                for (x, o) in row.iter_mut().enumerate() {
                    *o = padded.sorted(at + x, window).to_le_bytes();
                }
            }
        } else if window.count() <= SMALL {
            for (at, out) in places {
                wide::run(Narrowed {
                    from: &padded,
                    window,
                    at,
                    out,
                });
            }
        } else {
            let order = Order::of(&padded.v);
            let mut moving = Moving::new(&order, window.count() / 2);
            for (at, row) in places {
                moving.along(&padded, window, at, row);
            }
        }
    });
}

impl Padded {
    /// The rows `some` of the slices `slices` and those the window reaches from them.
    fn new<'a>(
        slice: &impl Fn(usize) -> &'a [Number],
        [w, h]: [usize; 2],
        window: Window,
        some: Range<usize>,
        slices: Range<usize>,
    ) -> Padded {
        let (half, deep) = (window.half, window.deep);
        let (row, rows) = (w + 2 * half, some.len() + 2 * half);
        let mut v = Vec::with_capacity(row * rows * (slices.len() + 2 * deep));
        for z in slices.start..slices.end + 2 * deep {
            let slice = slice(z);
            for y in some.start..some.end + 2 * half {
                let own = &slice[y.saturating_sub(half).min(h - 1) * w..][..w];
                v.extend(std::iter::repeat_n(get(&own[0]), half));
                v.extend(own.iter().map(get));
                v.extend(std::iter::repeat_n(get(&own[w - 1]), half));
            }
        }
        Padded {
            v,
            row,
            slice: row * rows,
        }
    }

    /// Whether a value is infinite or no number, or zeros of both signs are there: they are the same to a sort and not to a file.
    fn is_odd(&self) -> bool {
        let (mut all, mut plus, mut minus) = (true, false, false);
        for v in &self.v {
            all &= v.is_finite();
            plus |= v.to_bits() == 0;
            minus |= v.to_bits() == 1 << 31;
        }
        !all || plus && minus
    }

    /// The middle one of the window that begins at `first` as FreeSurfer's sort leaves it: values that are no numbers compare as nothing
    /// else does.
    fn sorted(&self, first: usize, window: Window) -> f32 {
        let side = 2 * window.half + 1;
        let mut list = Vec::with_capacity(window.count());
        for z in 0..2 * window.deep + 1 {
            for y in 0..side {
                list.extend_from_slice(&self.v[first + z * self.slice + y * self.row..][..side]);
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
pub(super) fn even(values: &mut [Number], n: [usize; 3], width: usize, threads: usize) {
    let voxels: usize = n.iter().product();
    for frame in values.chunks_mut(voxels.max(1)) {
        let own = frame.to_vec();
        even_frame(&own, n, width, frame, threads);
    }
}

fn even_frame(frame: &[Number], n: [usize; 3], width: usize, out: &mut [Number], threads: usize) {
    let [w, h, d] = n;
    let half = (width / 2) as isize;
    let size = if d == 1 { width.pow(2) } else { width.pow(3) };
    if size == 0 {
        return;
    }
    each(threads, pieces(out, w.max(1)), |(at, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            let near = |at: usize, by: isize, n: usize| at.saturating_add_signed(by).min(n - 1);
            let deep = if d == 1 { 0..=0 } else { -half..=half };
            let mut list = Vec::with_capacity(size);
            'full: for dz in deep {
                for dy in -half..=half {
                    for dx in -half..=half {
                        if list.len() == size {
                            break 'full;
                        }
                        let (y, z) = (at / w % h, at / w / h);
                        let place = (near(z, dz, d) * h + near(y, dy, h)) * w + near(x, dx, w);
                        list.push(get(&frame[place]));
                    }
                }
            }
            qsort(&mut list, |a: &f32, b: &f32| compare(*a, *b));
            *o = list
                .get(size / 2)
                .copied()
                .unwrap_or_default()
                .to_le_bytes();
        }
    });
}

/// A row of a small window's medians, sixteen side by side.
struct Narrowed<'a> {
    from: &'a Padded,
    window: Window,
    at: usize,
    out: &'a mut [Number],
}

/// Sixteen voxels' values.
type Column = [f32; N];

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
        let v = &self.from.v[..];
        for (c, out) in self.out.chunks_mut(N).enumerate() {
            let load = |k: usize| -> Column {
                let from = &v[places[k] + c * N..];
                match from.first_chunk() {
                    Some(l) => *l,
                    None => {
                        let mut l = [0f32; N];
                        l[..from.len()].copy_from_slice(from);
                        l
                    }
                }
            };
            let mut some = [[0f32; N]; SMALL / 2 + 3];
            let mut size = (count / 2 + 2).min(count);
            for (k, s) in some[..size].iter_mut().enumerate() {
                *s = load(k);
            }
            let mut next = size;
            while size > 1 {
                least_and_greatest(&mut some[..size]);
                // (the first and the last one are the least and the greatest)
                if next < count {
                    some[0] = load(next);
                    next += 1;
                } else {
                    some[0] = some[size - 2];
                    size -= 1;
                }
                size -= 1;
            }
            for (o, v) in out.iter_mut().zip(&some[0]) {
                *o = v.to_le_bytes();
            }
        }
    }
}

/// Puts the least of each column first and the greatest last.
#[inline(always)]
fn least_and_greatest(v: &mut [Column]) {
    #[inline(always)]
    fn ordered(x: &Column, y: &Column) -> (Column, Column) {
        let (mut low, mut high) = ([0f32; N], [0f32; N]);
        for i in 0..N {
            low[i] = if y[i] < x[i] { y[i] } else { x[i] };
            high[i] = if y[i] < x[i] { x[i] } else { y[i] };
        }
        (low, high)
    }
    let n = v.len();
    let (mut least, mut greatest) = ordered(&v[0], &v[n - 1]);
    // (two by two: the smaller one against the least, the greater one against the greatest)
    let mut i = 1;
    while i + 1 < n - 1 {
        let (low, high) = ordered(&v[i], &v[i + 1]);
        (least, v[i]) = ordered(&least, &low);
        (v[i + 1], greatest) = ordered(&high, &greatest);
        i += 2;
    }
    if i < n - 1 {
        let (low, high) = ordered(&least, &v[i]);
        least = low;
        (v[i], greatest) = ordered(&high, &greatest);
    }
    v[0] = least;
    v[n - 1] = greatest;
}

/// Some values in their order of size.
struct Order<'a> {
    of: &'a [f32],
    /// Each value's place in the order, and the value at each place.
    place: Vec<u32>,
    at: Vec<u32>,
}

impl Order<'_> {
    fn of(v: &[f32]) -> Order<'_> {
        let mut list: Vec<(f32, u32)> = v.iter().copied().zip(0..).collect();
        list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut place = vec![0; v.len()];
        for (k, (_, i)) in (0u32..).zip(&list) {
            place[*i as usize] = k;
        }
        let at = list.iter().map(|l| l.1).collect();
        Order { of: v, place, at }
    }
}

/// The values of a window, a bit at each one's place in the order.
struct Moving<'a> {
    order: &'a Order<'a>,
    bits: Vec<u64>,
    /// The word looked at, and how many of the window's values lie before it.
    word: usize,
    below: usize,
    middle: usize,
}

impl<'a> Moving<'a> {
    fn new(order: &'a Order<'a>, middle: usize) -> Moving<'a> {
        Moving {
            order,
            bits: vec![0; order.at.len().div_ceil(64)],
            word: 0,
            below: 0,
            middle,
        }
    }

    /// One face of the window along the rows: its values taken in, or out.
    #[inline(always)]
    fn face(&mut self, p: &Padded, window: Window, first: usize, taken: bool) {
        let mut before = 0;
        for z in 0..2 * window.deep + 1 {
            for y in 0..2 * window.half + 1 {
                let place = self.order.place[first + z * p.slice + y * p.row] as usize;
                let word = place / 64;
                self.bits[word] ^= 1 << (place % 64);
                before += usize::from(word < self.word);
            }
        }
        if taken {
            self.below += before;
        } else {
            self.below -= before;
        }
    }

    /// The value with as many of the window's before it as the middle one has.
    fn value(&mut self) -> f32 {
        // (word by word to the one that holds it, then bit by bit)
        while self.below > self.middle {
            self.word -= 1;
            self.below -= self.bits[self.word].count_ones() as usize;
        }
        loop {
            let here = self.bits[self.word].count_ones() as usize;
            if self.below + here > self.middle {
                break;
            }
            self.below += here;
            self.word += 1;
        }
        let mut bits = self.bits[self.word];
        for _ in self.below..self.middle {
            bits &= bits - 1;
        }
        let place = self.word * 64 + bits.trailing_zeros() as usize;
        self.order.of[self.order.at[place] as usize]
    }

    fn along(&mut self, p: &Padded, window: Window, first: usize, out: &mut [Number]) {
        let side = 2 * window.half + 1;
        for x in 0..side {
            self.face(p, window, first + x, true);
        }
        for (x, o) in out.iter_mut().enumerate() {
            if x > 0 {
                self.face(p, window, first + x - 1, false);
                self.face(p, window, first + x + side - 1, true);
            }
            *o = self.value().to_le_bytes();
        }
        for x in 0..side {
            self.face(p, window, first + out.len() - 1 + x, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers of a simple generator.
    fn made(n: usize, few: bool) -> Vec<Number> {
        let mut s = 12345u64;
        let next = || {
            s = s
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let v = (s >> 40) as f32 - 8e6;
            let v = if few { (v / 4e6).round() + 10.0 } else { v };
            v.to_le_bytes()
        };
        std::iter::repeat_with(next).take(n).collect()
    }

    #[test]
    fn every_way_finds_the_middle_one() {
        for (n, few) in [
            ([19, 7, 11], false),
            ([4, 101, 9], false),
            ([5, 9, 4], true),
            ([33, 20, 1], false),
            ([1, 1, 3], true),
            ([4, 3, 37], true),
        ] {
            let v = made(2 * n.iter().product::<usize>(), few);
            let widths: &[usize] = if n[2] == 37 { &[19] } else { &[1, 3, 5, 7, 9] };
            for &width in widths {
                let half = width / 2;
                let deep = if n[2] == 1 { 0 } else { half };
                let window = Window { half, deep };
                // (two frames: the second one's slices behind the first one's last, or that one again)
                let size = n[0] * n[1];
                for (on, threads) in [(false, 1), (false, 3), (true, 1), (true, 2)] {
                    let mut out = v.clone();
                    filter(&mut out, n, width, on, threads);
                    for f in 0..2 {
                        let slice = |z: usize| {
                            let own = z.saturating_sub(deep);
                            let last = if on && f == 0 { 2 * n[2] - 1 } else { n[2] - 1 };
                            // (behind the last frame's last slice: that one)
                            let own = if on && f == 0 && own > last {
                                n[2] - 1
                            } else {
                                own.min(last)
                            };
                            &v[(f * n[2] + own) * size..][..size]
                        };
                        let padded = Padded::new(&slice, [n[0], n[1]], window, 0..n[1], 0..n[2]);
                        for (i, o) in out[f * size * n[2]..][..size * n[2]]
                            .iter()
                            .enumerate()
                            .step_by(width.div_ceil(4))
                        {
                            let (y, z) = (i / n[0] % n[1], i / size);
                            let first = z * padded.slice + y * padded.row + i % n[0];
                            let own = padded.sorted(first, window);
                            assert_eq!(get(o), own, "{n:?} {width} {on} {f} {i}");
                        }
                    }
                }
            }
        }
    }
}
