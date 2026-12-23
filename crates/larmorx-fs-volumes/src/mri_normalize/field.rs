// SPDX-License-Identifier: Apache-2.0
//! The bias field of a set of control points, and a volume divided by it: FreeSurfer's
//! `MRIbuildBiasImage` with the division that follows it (`specs/freesurfer-filter.md` §9, §24, §26,
//! §28), for the volumes the passes of `mri_normalize` work on.
//!
//! **The Voronoi diagram** gives every voxel the mean of its neighbours that were reached before it,
//! layer by layer from the control points. The layers are sets of bits ([`Layers`]): a layer is what
//! lies beside the one before and was not reached yet, 64 voxels at a time. A voxel not reached holds
//! 0, so the sum over its reached neighbours is the sum over all of them, and 16 voxels of a row are
//! added side by side, each in FreeSurfer's order.
//!
//! **The field is made only where it is asked for.** A voxel of 0 stays 0 whatever its field is, so
//! the last of the Gaussian's three axes runs over the tiles of rows that hold others, the two before
//! it over the box within its reach, and the diagram ends when that box is full. The last axis and the
//! division are one pass: the smoothed field is never stored.
//!
//! Every sum keeps FreeSurfer's order and single precision: the results are its own bits, for any
//! number of threads and on any processor.

use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use larmorx_core::parallel::with_threads;
use larmorx_core::wide::{self, Kernel};

use crate::bits::{Bits, share};

/// Voxels of a row that are worked on together in the diagram, and in the smoothing.
const LANES: usize = 8;
const TILE: usize = 64;
/// The places of a row of the field past its voxels, for the reads that begin at one of them.
const PAD: usize = 64;
/// The places of a row of the field: for volumes of up to 256 columns, and up to 512. (Their voxels'
/// number is a power of 2: a place cut to it needs no test.)
pub(super) const NARROW: usize = 256 + PAD;
pub(super) const WIDE: usize = 512 + PAD;
/// The layers of the diagram that go through the slices together.
const LAYERS: usize = 8;
/// The rows of the last axis that one task takes.
const ROWS: usize = 4;

/// The voxels of a volume of floats, as they lie in it.
pub(super) type Voxels = [[u8; 4]];

/// What becomes of a voxel's value under its field.
pub(super) trait Rule: Copy + Sync {
    /// Whether a control point's own value is its field.
    const OWN: bool;
    fn new_value(self, value: f32, field: f32) -> f32;
}

/// §28: the target times the value, over the field.
#[derive(Clone, Copy)]
pub(super) struct Plain(pub f32);

impl Rule for Plain {
    const OWN: bool = true;
    #[inline(always)]
    fn new_value(self, value: f32, field: f32) -> f32 {
        let new = self.0 * value / field;
        if field.abs() < f32::EPSILON {
            value
        } else {
            new
        }
    }
}

/// §26: the same of the whole numbers.
#[derive(Clone, Copy)]
pub(super) struct Gentle(pub f32);

impl Rule for Gentle {
    const OWN: bool = true;
    #[inline(always)]
    fn new_value(self, value: f32, field: f32) -> f32 {
        let (value, field) = (value as i32 as f32, field as i32 as f32);
        let new = value * self.0 / field;
        if field == 0.0 { value } else { new }
    }
}

/// §26's bias correction: the target over the field, times the value, in double precision.
#[derive(Clone, Copy)]
pub(super) struct Corrected(pub f32);

impl Rule for Corrected {
    const OWN: bool = false;
    #[inline(always)]
    fn new_value(self, value: f32, field: f32) -> f32 {
        (f64::from(self.0) / f64::from(field) * f64::from(value)) as f32
    }
}

/// The box of voxels `from` to `to` (left out).
#[derive(Clone, Copy, Debug)]
struct Span {
    from: usize,
    to: usize,
}

impl Span {
    /// With what lies within `reach` of it, up to `n`.
    fn wider(self, reach: usize, n: usize) -> Span {
        Span {
            from: self.from.saturating_sub(reach),
            to: (self.to + reach).min(n),
        }
    }
}

impl Span {
    /// The voxels of a row's word `k` that lie in it.
    fn word(self, k: usize) -> u64 {
        let [a, b] = [self.from, self.to].map(|x| x.clamp(64 * k, 64 * k + 64));
        match b - a {
            0 => 0,
            n => u64::MAX >> (64 - n) << (a - 64 * k),
        }
    }
}

/// The field's memory and what stays the same from pass to pass.
pub(super) struct Field<const S: usize> {
    size: [usize; 3],
    threads: usize,
    /// The voxels whose value may be other than 0.
    support: Bits,
    /// Their box: columns, rows, slices.
    spans: [Span; 3],
    kernel: Vec<f32>,
    slices: Vec<RwLock<Slice<S>>>,
}

/// One slice of the field.
#[derive(Default)]
struct Slice<const S: usize> {
    /// The diagram, then the first two axes of its smoothing: its rows.
    values: Vec<[f32; S]>,
    /// Whether the diagram has reached a voxel, as a number and as a set.
    reached: Vec<[u8; S]>,
    all: Vec<u64>,
    /// The voxels of the last two layers, a layer of an even number first, and whether it has any.
    shells: [Vec<u64>; 2],
    busy: [bool; 2],
}

impl<const S: usize> Field<S> {
    /// For a volume whose voxels outside `support` are 0; none for one too small for this path.
    pub(super) fn new(support: Bits, kernel: Vec<f32>, threads: usize) -> Option<Field<S>> {
        let size = support.size.map(|n| n.max(0) as usize);
        let fits = (3..=S - PAD).contains(&size[0]) && size[1] >= 3 && size[2] >= 3;
        if !fits || kernel.len().is_multiple_of(2) {
            return None;
        }
        let [rows, slices] = support.rows()?;
        let mut columns = [i32::MAX, 0];
        for z in slices[0]..=slices[1] {
            for y in rows[0]..=rows[1] {
                if let Some([a, b]) = support.columns(y, z) {
                    columns = [columns[0].min(a), columns[1].max(b)];
                }
            }
        }
        let spans = [columns, rows, slices].map(|[a, b]| Span {
            from: a as usize,
            to: b as usize + 1,
        });
        Some(Field {
            size,
            threads,
            support,
            spans,
            kernel,
            slices: (0..size[2]).map(|_| RwLock::default()).collect(),
        })
    }

    pub(super) fn support(&self) -> &Bits {
        &self.support
    }

    /// The volume divided by the field of its control points: `rule` of every voxel and its field.
    pub(super) fn apply(&mut self, volume: &mut Voxels, control: &Bits, rule: impl Rule) {
        self.diagram(volume, control);
        self.smooth_slices();
        self.smooth_and_divide(volume, control, rule);
    }

    /// The Voronoi diagram of the control points, in the slices' values.
    fn diagram(&mut self, volume: &Voxels, control: &Bits) {
        let [w, h, _] = self.size;
        let row = control.words_of_row();
        let slices = self.slices.iter_mut().enumerate().collect();
        share(
            self.threads,
            slices,
            |(z, s): (usize, &mut RwLock<Slice<S>>)| {
                let s = s.get_mut().unwrap_or_else(PoisonError::into_inner);
                s.start(
                    &volume[w * h * z..][..w * h],
                    &control.words()[row * h * z..][..row * h],
                    w,
                );
            },
        );
        // the box to fill
        let reach = self.kernel.len() / 2;
        let spans: [Span; 3] = std::array::from_fn(|k| self.spans[k].wider(reach, self.size[k]));
        let of = Layers {
            size: self.size,
            row,
            words: {
                let last = u64::MAX >> ((64 - w % 64) % 64);
                let all = |of: &dyn Fn(usize) -> u64| (0..row * h).map(|k| of(k % row)).collect();
                [
                    all(&|k| if k + 1 == row { last } else { u64::MAX }),
                    all(&|k| if k > 0 { 1 } else { 0 }),
                    all(&|k| if k + 1 < row { 1 << 63 } else { 0 }),
                ]
            },
            mask: (0..row).map(|k| spans[0].word(k)).collect(),
            spans: [spans[1], spans[2]],
            slices: &self.slices,
        };
        let all: usize = spans.iter().map(|s| s.to - s.from).product();
        let words = control.words().chunks(row * h).enumerate();
        let given: usize = words.map(|(z, words)| of.within(z, words)).sum();
        let left = AtomicUsize::new(all - given);
        // blocks of layers, each through all the slices; the next one follows a few slices behind
        let most = self
            .size
            .iter()
            .max()
            .copied()
            .unwrap_or(0)
            .div_ceil(LAYERS);
        let done: Vec<AtomicUsize> = (0..most).map(|_| AtomicUsize::new(0)).collect();
        let workers = self.threads.clamp(1, most.max(1));
        let work = |first: usize| {
            for block in (first..most).step_by(workers) {
                if left.load(Relaxed) == 0 {
                    // (whoever waits for this block has nothing to do either)
                    done[block].store(usize::MAX, Release);
                    continue;
                }
                let before = block.checked_sub(1).map(|b| &done[b]);
                of.sweep(block * LAYERS, before, &done[block], &left);
            }
        };
        let work = &work;
        if workers == 1 {
            return work(0);
        }
        let shared = with_threads(workers, || {
            rayon::scope(|s| (0..workers).for_each(|k| s.spawn(move |_| work(k))));
        });
        if shared.is_err() {
            // (no threads to be had: the blocks one after the other)
            (0..most).for_each(|block| {
                let before = block.checked_sub(1).map(|b| &done[b]);
                of.sweep(block * LAYERS, before, &done[block], &left);
            });
        }
    }

    /// The first two axes of the Gaussian, in the box the last one reads.
    fn smooth_slices(&mut self) {
        let [w, h, d] = self.size;
        let reach = self.kernel.len() / 2;
        let slices = self.spans[2].wider(reach, d);
        let work = Slices {
            w,
            h,
            columns: self.spans[0],
            rows: self.spans[1],
            kernel: &self.kernel,
        };
        let tasks = self.slices[slices.from..slices.to].iter_mut().collect();
        share(self.threads, tasks, |slice: &mut RwLock<Slice<S>>| {
            let slice = slice.get_mut().unwrap_or_else(PoisonError::into_inner);
            wide::run(InSlice(&work, &mut slice.values));
        });
    }

    /// The last axis, and the division.
    fn smooth_and_divide(&self, volume: &mut Voxels, control: &Bits, rule: impl Rule) {
        let [w, h, _] = self.size;
        let [_, rows, slices] = self.spans;
        // (the slices' rows, a few of them a task)
        let parts = (rows.to - rows.from).div_ceil(ROWS);
        let mut tasks: Vec<Vec<&mut Voxels>> = (0..parts).map(|_| Vec::new()).collect();
        for slice in volume[w * h * slices.from..w * h * slices.to].chunks_mut(w * h) {
            let rows = &mut slice[w * rows.from..w * rows.to];
            for (task, part) in tasks.iter_mut().zip(rows.chunks_mut(ROWS * w)) {
                task.push(part);
            }
        }
        let read: Vec<_> = self.slices.iter().map(reading).collect();
        let values: Vec<&[[f32; S]]> = read.iter().map(|s| &s.values[..]).collect();
        let tasks: Vec<_> = tasks.into_iter().enumerate().collect();
        share(self.threads, tasks, |(k, rows_of)| {
            wide::run(Columns {
                field: self,
                slices: &values,
                control,
                first: rows.from + k * ROWS,
                rows: rows_of,
                rule,
            });
        });
    }
}

fn any(words: &[u64]) -> bool {
    words.iter().fold(0, |a, w| a | w) != 0
}

fn reading<const S: usize>(slice: &RwLock<Slice<S>>) -> RwLockReadGuard<'_, Slice<S>> {
    slice.read().unwrap_or_else(PoisonError::into_inner)
}

fn writing<const S: usize>(slice: &RwLock<Slice<S>>) -> RwLockWriteGuard<'_, Slice<S>> {
    slice.write().unwrap_or_else(PoisonError::into_inner)
}

impl<const S: usize> Slice<S> {
    /// The control points of a slice of the volume, and nothing else reached.
    fn start(&mut self, volume: &Voxels, control: &[u64], w: usize) {
        let h = volume.len() / w;
        self.values.clear();
        self.values.resize(h, [0.0; S]);
        self.reached.clear();
        self.reached.resize(h, [0; S]);
        let row = w.div_ceil(64);
        for (k, &bits) in control.iter().enumerate().filter(|(_, b)| **b != 0) {
            let mut bits = bits;
            while bits != 0 {
                let (y, x) = (k / row, k % row * 64 + bits.trailing_zeros() as usize);
                self.values[y][x] = f32::from_le_bytes(volume[w * y + x]);
                self.reached[y][x] = 1;
                bits &= bits - 1;
            }
        }
        let [even, odd] = &mut self.shells;
        for set in [&mut self.all, even, odd] {
            set.clear();
            set.extend_from_slice(control);
        }
        self.busy = [any(control), false];
    }
}

/// The diagram's layers: sets of voxels, slice by slice.
///
/// A layer needs the one before it in the slice before, its own and the next one. So the layers go
/// through the slices together, [`LAYERS`] at a time, each two slices behind the one before: what
/// they touch stays in the cache. A layer's values are written into a slice once the next slice's
/// are made, for no voxel may see its own layer.
struct Layers<'a, const S: usize> {
    size: [usize; 3],
    /// Words of a row.
    row: usize,
    /// For every word of a slice: its voxels, those with one before them in the word before, those
    /// with one after them in the next word.
    words: [Vec<u64>; 3],
    /// The voxels of a row that lie in the box to fill, and its rows and slices.
    mask: Vec<u64>,
    spans: [Span; 2],
    slices: &'a [RwLock<Slice<S>>],
}

/// A task's memory: a layer's voxels in one slice and their values.
#[derive(Default)]
struct Room {
    next: Vec<u64>,
    words: Vec<u64>,
    zeros: Vec<u64>,
    places: Vec<[u32; 2]>,
}

/// The values of a layer in one slice.
#[derive(Default)]
struct Made {
    /// [`LANES`] at a time from the first voxel of each group.
    groups: Vec<[f32; LANES]>,
    /// The voxels on the volume's sides.
    edge: Vec<([usize; 2], f32)>,
    any: bool,
}

/// Marks a block as done when its work ends, in whatever way (another one may wait for it).
struct Ends<'a>(&'a AtomicUsize);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        self.0.store(usize::MAX, Release);
    }
}

impl<const S: usize> Layers<'_, S> {
    /// The first and the last voxel of a row, in its word `k`.
    fn ends(&self, k: usize) -> u64 {
        let last = 1 << ((self.size[0] - 1) % 64);
        u64::from(k == 0) | if k + 1 == self.row { last } else { 0 }
    }

    /// How many voxels of a slice's set lie in the box to fill.
    fn within(&self, z: usize, words: &[u64]) -> usize {
        let [rows, slices] = self.spans;
        if !(slices.from..slices.to).contains(&z) {
            return 0;
        }
        let rows = words[self.row * rows.from..self.row * rows.to].chunks(self.row);
        rows.map(|r| {
            let bits = r.iter().zip(&self.mask).map(|(r, m)| (r & m).count_ones());
            bits.sum::<u32>() as usize
        })
        .sum()
    }

    /// The [`LAYERS`] layers after `first`, through all the slices: behind the block `before`, telling
    /// in `done` how many slices have them all, and in `left` how many voxels of the box have none.
    fn sweep(
        &self,
        first: usize,
        before: Option<&AtomicUsize>,
        done: &AtomicUsize,
        left: &AtomicUsize,
    ) {
        let _ends = Ends(done);
        let d = self.size[2];
        let mut room = Room::default();
        let words = self.row * self.size[1];
        for set in [&mut room.next, &mut room.words, &mut room.zeros] {
            set.resize(words + 2, 0);
        }
        room.next.truncate(words);
        // a layer's values in the last slice it was made in
        let mut waiting: [Made; LAYERS] = std::array::from_fn(|_| Made::default());
        let mut spare = Made::default();
        for step in 0..d + 2 * LAYERS {
            if let Some(before) = before {
                let needed = (step + 2).min(d);
                while before.load(Acquire) < needed {
                    std::thread::yield_now();
                }
            }
            for (k, waiting) in waiting.iter_mut().enumerate() {
                let Some(z) = step.checked_sub(2 * k).filter(|&z| z <= d) else {
                    continue;
                };
                spare.any = false;
                if z < d && left.load(Relaxed) > 0 {
                    let found = self.make(first + k + 1, z, &mut room, &mut spare);
                    if found > 0 {
                        left.fetch_sub(found, Relaxed);
                    }
                } else if z < d {
                    writing(&self.slices[z]).busy[(first + k + 1) % 2] = false;
                }
                if waiting.any {
                    let parity = (first + k + 1) % 2;
                    self.keep(z - 1, parity, waiting);
                }
                std::mem::swap(waiting, &mut spare);
            }
            let whole = (step + 2).saturating_sub(2 * LAYERS);
            done.store(whole.min(d), Release);
        }
    }

    /// A layer in one slice: its voxels, put into the slice's sets, and their values, which wait. How
    /// many lie in the box to fill.
    fn make(&self, layer: usize, z: usize, room: &mut Room, made: &mut Made) -> usize {
        let ([w, h, d], row) = (self.size, self.row);
        (made.groups.clear(), made.edge.clear());
        let last = (layer + 1) % 2;
        let around = [z.checked_sub(1), Some(z), Some(z + 1).filter(|&z| z < d)];
        let near = around.map(|z| z.map(|z| reading(&self.slices[z])));
        let sets = near.each_ref().map(|s| match s {
            Some(s) if s.busy[last] => &s.shells[last][..],
            _ => &room.zeros[..],
        });
        let own = near[1].as_ref().expect("a slice is beside itself");
        let some = near.iter().flatten().any(|s| s.busy[last]);
        made.any = some
            && wide::run(Beside {
                near: sets,
                all: &own.all,
                row,
                of: &self.words,
                words: &mut room.words,
                to: &mut room.next,
            });
        if made.any {
            // (a side of the volume: the nearest slice again)
            let near = [0, 1, 2].map(|k| near[k].as_deref().unwrap_or(own));
            let side = z == 0 || z + 1 == d;
            // the voxels on the volume's sides
            for (y, bits) in room.next.chunks(row).enumerate() {
                let whole = side || y == 0 || y + 1 == h;
                for (k, &bits) in bits.iter().enumerate() {
                    let mut bits = if whole { bits } else { bits & self.ends(k) };
                    while bits != 0 {
                        let x = 64 * k + bits.trailing_zeros() as usize;
                        made.edge.push(([y, x], mean_on_side([w, h], near, [x, y])));
                        bits &= bits - 1;
                    }
                }
            }
            if !side {
                wide::run(Means {
                    values: near.map(|s| &s.values[..]),
                    reached: near.map(|s| &s.reached[..]),
                    row,
                    ends: [self.ends(0), self.ends(row - 1)],
                    next: &room.next,
                    places: &mut room.places,
                    out: &mut made.groups,
                });
            }
        }
        drop(near);
        let mut slice = writing(&self.slices[z]);
        let slice = &mut *slice;
        slice.busy[layer % 2] = made.any;
        if !made.any {
            return 0;
        }
        slice.shells[layer % 2].copy_from_slice(&room.next);
        slice
            .all
            .iter_mut()
            .zip(&room.next)
            .for_each(|(a, n)| *a |= n);
        self.within(z, &room.next)
    }

    /// The values of a layer (its set is the one of `parity`) put into the diagram of a slice.
    fn keep(&self, z: usize, parity: usize, made: &Made) {
        let mut slice = writing(&self.slices[z]);
        let Slice {
            values,
            reached,
            shells,
            ..
        } = &mut *slice;
        for &([y, x], v) in &made.edge {
            (values[y][x], reached[y][x]) = (v, 1);
        }
        if made.groups.is_empty() {
            return;
        }
        wide::run(Kept {
            row: self.row,
            ends: [self.ends(0), self.ends(self.row - 1)],
            next: &shells[parity],
            out: &made.groups,
            values,
            reached,
        });
    }
}

/// The layer that follows the last one, in one slice; whether it has a voxel.
struct Beside<'a> {
    /// The last layer in the slice before, this one and the one after.
    near: [&'a [u64]; 3],
    all: &'a [u64],
    row: usize,
    /// [`Layers::words`].
    of: &'a [Vec<u64>; 3],
    words: &'a mut [u64],
    to: &'a mut [u64],
}

impl Kernel for Beside<'_> {
    type Out = bool;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> bool {
        let Beside {
            near: [a, b, c],
            all,
            row,
            of: [own, before, after],
            words,
            to,
        } = self;
        let n = all.len();
        let (a, b, c) = (&a[..n], &b[..n], &c[..n]);
        let (own, before, after) = (&own[..n], &before[..n], &after[..n]);
        // (a word more on both sides, for the ones beside the first and the last)
        let line = &mut words[..n + 2];
        // from slice to slice and from row to row
        for k in 0..n {
            to[k] = a[k] | b[k] | c[k];
        }
        line[1..=n].copy_from_slice(to);
        for (l, t) in line[1..=n - row].iter_mut().zip(&to[row..]) {
            *l |= t;
        }
        for (l, t) in line[1 + row..=n].iter_mut().zip(&to[..n - row]) {
            *l |= t;
        }
        // from voxel to voxel
        let (left, this, right) = (&line[..n], &line[1..=n], &line[2..n + 2]);
        let mut found = 0;
        for k in 0..n {
            let new = this[k]
                | this[k] << 1
                | this[k] >> 1
                | left[k] >> 63 & before[k]
                | right[k] << 63 & after[k];
            to[k] = new & !all[k] & own[k];
            found |= to[k];
        }
        found != 0
    }
}

/// The words of a slice's set with their row and their place in it, without the voxels on the
/// slice's sides (`ends`: those of a row's first word and of its last one).
#[inline(always)]
fn inner(set: &[u64], row: usize, ends: [u64; 2], mut each: impl FnMut(usize, usize, u64)) {
    let h = set.len() / row;
    for y in 1..h - 1 {
        for (k, &bits) in set[row * y..row * (y + 1)].iter().enumerate() {
            let mut bits = bits;
            if k == 0 {
                bits &= !ends[0];
            }
            if k + 1 == row {
                bits &= !ends[1];
            }
            if bits != 0 {
                each(y, k, bits);
            }
        }
    }
}

/// The places in a row of the first voxels of a word's groups, and which voxels of each are set.
#[inline(always)]
fn groups<const S: usize>(k: usize, mut bits: u64, mut each: impl FnMut(usize, u32)) {
    while bits != 0 {
        let b = bits.trailing_zeros() as usize;
        each(
            (64 * k + b) & (S - PAD - 1),
            (bits >> b) as u32 & ((1 << LANES) - 1),
        );
        bits &= !((((1u128 << LANES) - 1) << b) as u64);
    }
}

/// The values of a layer's voxels in one slice, but for those on the sides.
struct Means<'a, const S: usize> {
    /// The rows of the slice before, its own and the next one.
    values: [&'a [[f32; S]]; 3],
    reached: [&'a [[u8; S]]; 3],
    next: &'a [u64],
    row: usize,
    ends: [u64; 2],
    /// The groups' rows and first places.
    places: &'a mut Vec<[u32; 2]>,
    out: &'a mut Vec<[f32; LANES]>,
}

/// The groups whose sums run side by side: each sum is a chain of additions, and several chains at
/// once keep the processor busy.
const CHAINS: usize = 4;

impl<const S: usize> Means<'_, S> {
    /// The means of `N` groups.
    #[inline(always)]
    fn of<const N: usize>(&self, places: &[[u32; 2]; N]) -> [[f32; LANES]; N] {
        // the rows around each in the three slices, and the neighbour before its first voxel (no
        // group begins at a row's first)
        let mut values = [[&[[0f32; S]; 3]; 3]; N];
        let mut reached = [[&[[0u8; S]; 3]; 3]; N];
        let mut at = [0; N];
        for (g, &[y, x]) in places.iter().enumerate() {
            let y = y as usize;
            for z in 0..3 {
                values[g][z] = self.values[z][y - 1..y + 2].try_into().expect("three rows");
                reached[g][z] = self.reached[z][y - 1..y + 2]
                    .try_into()
                    .expect("three rows");
            }
            at[g] = (x as usize).wrapping_sub(1) & (S - PAD - 1);
        }
        let mut sum = [[0f32; LANES]; N];
        let mut count = [[0u8; 2 * LANES]; N];
        for z in 0..3 {
            for y in 0..3 {
                for dx in 0..3 {
                    for g in 0..N {
                        let from = at[g] + dx;
                        let v: &[f32; LANES] = values[g][z][y][from..from + LANES]
                            .try_into()
                            .expect("a group");
                        for i in 0..LANES {
                            sum[g][i] += v[i];
                        }
                    }
                }
                for g in 0..N {
                    let r: &[u8; 2 * LANES] = reached[g][z][y][at[g]..at[g] + 2 * LANES]
                        .try_into()
                        .expect("a group");
                    for i in 0..2 * LANES {
                        count[g][i] += r[i];
                    }
                }
            }
        }
        let mut mean = [[0f32; LANES]; N];
        for g in 0..N {
            for i in 0..LANES {
                let n = count[g][i] + count[g][i + 1] + count[g][i + 2];
                mean[g][i] = sum[g][i] / f32::from(n);
            }
        }
        mean
    }
}

impl<const S: usize> Kernel for Means<'_, S> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let places = std::mem::take(self.places);
        let mut places = places;
        places.clear();
        inner(self.next, self.row, self.ends, |y, k, bits| {
            groups::<S>(k, bits, |x, _| places.push([y as u32, x as u32]));
        });
        let (many, rest) = places.as_chunks::<CHAINS>();
        for places in many {
            let means = self.of(places);
            self.out.extend_from_slice(&means);
        }
        for place in rest {
            let means = self.of(&[*place]);
            self.out.extend_from_slice(&means);
        }
        *self.places = places;
    }
}

/// [`Layers::keep`] of the voxels that are not on a side.
struct Kept<'a, const S: usize> {
    next: &'a [u64],
    row: usize,
    ends: [u64; 2],
    out: &'a [[f32; LANES]],
    values: &'a mut [[f32; S]],
    reached: &'a mut [[u8; S]],
}

impl<const S: usize> Kernel for Kept<'_, S> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let mut out = self.out.iter();
        inner(self.next, self.row, self.ends, |y, k, bits| {
            let (values, reached) = (&mut self.values[y], &mut self.reached[y]);
            groups::<S>(k, bits, |at, on| {
                let Some(mean) = out.next() else { return };
                let v: &mut [f32; LANES] = (&mut values[at..at + LANES])
                    .try_into()
                    .expect("a row's part");
                let r: &mut [u8; LANES] = (&mut reached[at..at + LANES])
                    .try_into()
                    .expect("a row's part");
                // (a voxel that is not reached holds +0: no bit)
                let is: [u32; LANES] =
                    std::array::from_fn(|i| if on & 1 << i != 0 { u32::MAX } else { 0 });
                for i in 0..LANES {
                    v[i] = f32::from_bits(v[i].to_bits() | mean[i].to_bits() & is[i]);
                    r[i] |= is[i] as u8 & 1;
                }
            });
        });
    }
}

/// The mean of the reached neighbours of a voxel on the volume's sides, whose places are kept inside
/// it: `near` the slice before, its own and the next one.
fn mean_on_side<const S: usize>(
    [w, h]: [usize; 2],
    near: [&Slice<S>; 3],
    [x, y]: [usize; 2],
) -> f32 {
    let around = |c: usize, n: usize| [c.saturating_sub(1), c, (c + 1).min(n - 1)];
    let (mut sum, mut count) = (0f32, 0u32);
    for slice in near {
        for y in around(y, h) {
            for x in around(x, w) {
                sum += slice.values[y][x];
                count += u32::from(slice.reached[y][x]);
            }
        }
    }
    sum / count as f32
}

/// `out[x] = Σ rows(i)[x] kernel[i]`, each sum in the weights' order from +0.
#[inline(always)]
fn sums<'a>(rows: impl Fn(usize) -> &'a [f32; TILE], kernel: &[f32]) -> [f32; TILE] {
    let mut out = [0f32; TILE];
    for (i, &w) in kernel.iter().enumerate() {
        let r = rows(i);
        for x in 0..TILE {
            out[x] += r[x] * w;
        }
    }
    out
}

/// The first two axes in one slice.
struct Slices<'a> {
    w: usize,
    h: usize,
    columns: Span,
    rows: Span,
    kernel: &'a [f32],
}

struct InSlice<'a, 'b, const S: usize>(&'a Slices<'b>, &'a mut [[f32; S]]);

impl<const S: usize> Kernel for InSlice<'_, '_, S> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let InSlice(of, slice) = self;
        let (w, h, kernel) = (of.w, of.h, of.kernel);
        let reach = kernel.len() / 2;
        let read = of.rows.wider(reach, h);
        let tiles = (of.columns.to - of.columns.from).div_ceil(TILE);
        let deep = read.to - read.from;
        // the sums along the columns, a tile of all the rows after the other
        let mut along = vec![[0f32; TILE]; tiles * deep];
        let mut line = vec![0f32; w + 2 * reach + TILE];
        for y in read.from..read.to {
            let row = &slice[y][..w];
            line[..reach].fill(row[0]);
            line[reach..reach + w].copy_from_slice(row);
            line[reach + w..].fill(row[w - 1]);
            for t in 0..tiles {
                // (the first voxel's first neighbour)
                let from = &line[of.columns.from + t * TILE..];
                let from = &from[..from.len().min(kernel.len() + TILE)];
                let rows = |i: usize| from[i..i + TILE].try_into().expect("a tile");
                along[t * deep + y - read.from] = sums(rows, kernel);
            }
        }
        for t in 0..tiles {
            let from = &along[t * deep..][..deep];
            let x = of.columns.from + t * TILE;
            let n = TILE.min(w - x);
            for y in of.rows.from..of.rows.to {
                // (the rows past the volume's sides: the nearest one)
                let first = y as isize - reach as isize;
                let place = |i: usize| (first + i as isize).clamp(0, h as isize - 1) as usize;
                let rows = |i: usize| &from[place(i) - read.from];
                let new = sums(rows, kernel);
                slice[y][x..x + n].copy_from_slice(&new[..n]);
            }
        }
    }
}

/// The last axis and the division, for a few rows of every slice.
struct Columns<'a, R: Rule, const S: usize> {
    field: &'a Field<S>,
    /// The slices' values.
    slices: &'a [&'a [[f32; S]]],
    control: &'a Bits,
    /// The first row.
    first: usize,
    /// The rows in every slice of the support's box.
    rows: Vec<&'a mut Voxels>,
    rule: R,
}

impl<R: Rule, const S: usize> Kernel for Columns<'_, R, S> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let field = self.field;
        let [w, _, d] = field.size;
        let kernel = &field.kernel[..];
        let reach = kernel.len() / 2;
        let slices = field.spans[2];
        let read = slices.wider(reach, d);
        let mut old = vec![[0f32; TILE]; read.to - read.from];
        let count = self.rows.first().map_or(0, |r| r.len() / w);
        for r in 0..count {
            let y = self.first + r;
            // (the tiles' columns start at a word of the sets)
            for x in (field.spans[0].from / 64 * 64..field.spans[0].to).step_by(TILE) {
                let n = TILE.min(w - x);
                let bits = |of: &Bits, z: usize| of.words()[of.row_at(y as i32, z as i32) + x / 64];
                let Some(a) = (slices.from..slices.to).find(|&z| bits(&field.support, z) != 0)
                else {
                    continue;
                };
                let b = (a..slices.to).rfind(|&z| bits(&field.support, z) != 0);
                let some = Span {
                    from: a,
                    to: b.unwrap_or(a) + 1,
                };
                let needed = some.wider(reach, d);
                for z in needed.from..needed.to {
                    let from = &self.slices[z][y][x..];
                    old[z - read.from] = *from.first_chunk::<TILE>().expect("the padding");
                }
                for z in some.from..some.to {
                    if bits(&field.support, z) == 0 {
                        continue;
                    }
                    let first = z as isize - reach as isize;
                    let place = |i: usize| (first + i as isize).clamp(0, d as isize - 1) as usize;
                    let rows = |i: usize| &old[place(i) - read.from];
                    let smooth = sums(rows, kernel);
                    let own = if R::OWN { bits(self.control, z) } else { 0 };
                    let row = &mut self.rows[z - slices.from][w * r + x..][..n];
                    let mut value = [0f32; TILE];
                    for (v, b) in value.iter_mut().zip(row.iter()) {
                        *v = f32::from_le_bytes(*b);
                    }
                    for i in 0..TILE {
                        let of = if own >> i & 1 != 0 {
                            value[i]
                        } else {
                            smooth[i]
                        };
                        value[i] = self.rule.new_value(value[i], of);
                    }
                    for (b, v) in row.iter_mut().zip(&value) {
                        *b = v.to_le_bytes();
                    }
                }
            }
        }
    }
}
