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

use larmorx_core::wide::{self, Kernel};

use crate::bits::{Bits, share};

/// Voxels of a row that are worked on together in the diagram, and in the smoothing.
const LANES: usize = 16;
const TILE: usize = 64;
/// What a read of [`LANES`] voxels beside the last one may touch.
const PAD: usize = 64;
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

/// The field's memory and what stays the same from pass to pass.
pub(super) struct Field {
    size: [usize; 3],
    threads: usize,
    /// The voxels whose value may be other than 0.
    support: Bits,
    /// Their box: columns, rows, slices.
    spans: [Span; 3],
    kernel: Vec<f32>,
    /// The diagram, then the first two axes of its smoothing.
    values: Vec<f32>,
    /// Whether the diagram has reached a voxel.
    reached: Vec<u8>,
}

impl Field {
    /// For a volume whose voxels outside `support` are 0; none for one too small for this path.
    pub(super) fn new(support: Bits, kernel: Vec<f32>, threads: usize) -> Option<Field> {
        let size = support.size.map(|n| n.max(0) as usize);
        if size[0] < LANES || size[1] < 3 || size[2] < 3 || kernel.len().is_multiple_of(2) {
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
            values: Vec::new(),
            reached: Vec::new(),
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

    /// The Voronoi diagram of the control points, in [`Field::values`].
    fn diagram(&mut self, volume: &Voxels, control: &Bits) {
        let [w, h, d] = self.size;
        let n = w * h * d;
        self.values.clear();
        self.values.resize(n + PAD, 0.0);
        self.reached.clear();
        self.reached.resize(n + PAD, 0);
        let slabs = if self.threads <= 1 {
            1
        } else {
            4 * self.threads
        };
        let deep = d.div_ceil(slabs);
        let row = control.words_of_row();
        // the box to fill
        let reach = self.kernel.len() / 2;
        let spans: [Span; 3] = std::array::from_fn(|k| self.spans[k].wider(reach, self.size[k]));
        let mask: Vec<u64> = (0..row)
            .map(|k| {
                let [a, b] = [spans[0].from, spans[0].to].map(|x| x.clamp(64 * k, 64 * k + 64));
                if a == b {
                    0
                } else {
                    u64::MAX >> (64 - (b - a)) << (a - 64 * k)
                }
            })
            .collect();
        let mut left: usize = spans.iter().map(|s| s.to - s.from).product();
        let last = u64::MAX >> ((64 - w % 64) % 64);
        let mut slabs: Vec<Slab> = (0..d)
            .step_by(deep)
            .map(|from| Slab {
                from,
                next: vec![0; row * h * deep.min(d - from)],
                out: Vec::new(),
                edge: Vec::new(),
                count: 0,
                words: vec![0; row * h],
            })
            .collect();
        for (k, &bits) in control.words().iter().enumerate().filter(|(_, b)| **b != 0) {
            let from = k / row * w + k % row * 64;
            let mut bits = bits;
            while bits != 0 {
                let i = from + bits.trailing_zeros() as usize;
                self.values[i] = f32::from_le_bytes(volume[i]);
                self.reached[i] = 1;
                bits &= bits - 1;
            }
        }
        let mut layers = Layers {
            size: self.size,
            row,
            last,
            mask,
            spans: [spans[1], spans[2]],
            all: control.words().to_vec(),
            shell: control.words().to_vec(),
            busy: control.words().chunks(row * h).map(any).collect(),
        };
        left -= layers.within(0, &layers.all);
        while left > 0 {
            let (values, reached) = (&self.values, &self.reached);
            let of = &layers;
            let tasks: Vec<&mut Slab> = slabs.iter_mut().collect();
            share(self.threads, tasks, |s| s.look(of, values, reached));
            let found: usize = slabs.iter().map(|s| s.count).sum();
            if found == usize::MIN && slabs.iter().all(|s| !any(&s.next)) {
                break;
            }
            left -= found;
            let words = row * h * deep;
            let tasks = slabs
                .iter_mut()
                .zip(self.values.chunks_mut(w * h * deep))
                .zip(self.reached.chunks_mut(w * h * deep))
                .zip(layers.all.chunks_mut(words))
                .zip(layers.shell.chunks_mut(words))
                .zip(layers.busy.chunks_mut(deep));
            let tasks: Vec<_> = tasks.collect();
            share(
                self.threads,
                tasks,
                |(((((s, values), reached), all), shell), busy)| {
                    s.keep([w, h, d], row, values, reached);
                    all.iter_mut().zip(&s.next).for_each(|(a, n)| *a |= n);
                    shell.copy_from_slice(&s.next);
                    for (b, s) in busy.iter_mut().zip(shell.chunks(row * h)) {
                        *b = any(s);
                    }
                },
            );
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
        let box_of = &mut self.values[w * h * slices.from..w * h * slices.to];
        let tasks: Vec<&mut [f32]> = box_of.chunks_mut(w * h).collect();
        share(self.threads, tasks, |slice| wide::run(Slice(&work, slice)));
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
        let tasks: Vec<_> = tasks.into_iter().enumerate().collect();
        share(self.threads, tasks, |(k, rows_of)| {
            wide::run(Columns {
                field: self,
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

/// The diagram's layers as sets of voxels.
struct Layers {
    size: [usize; 3],
    /// Words of a row.
    row: usize,
    /// The voxels of a row's last word.
    last: u64,
    /// The voxels of a row that lie in the box to fill, and its rows and slices.
    mask: Vec<u64>,
    spans: [Span; 2],
    /// The voxels reached.
    all: Vec<u64>,
    /// Those of the last layer.
    shell: Vec<u64>,
    /// The slices with voxels of the last layer.
    busy: Vec<bool>,
}

impl Layers {
    /// How many voxels of `words`, whole slices from `z` on, lie in the box to fill.
    fn within(&self, z: usize, words: &[u64]) -> usize {
        let slice = self.row * self.size[1];
        let [rows, slices] = self.spans;
        let mut n = 0;
        for (k, s) in words.chunks(slice).enumerate() {
            if !(slices.from..slices.to).contains(&(z + k)) {
                continue;
            }
            for r in s[self.row * rows.from..self.row * rows.to].chunks(self.row) {
                let bits = r.iter().zip(&self.mask).map(|(r, m)| (r & m).count_ones());
                n += bits.sum::<u32>() as usize;
            }
        }
        n
    }
}

/// Slices of the diagram that one task works on.
struct Slab {
    from: usize,
    /// The voxels of the layer being made.
    next: Vec<u64>,
    /// Their values, [`LANES`] at a time from the first voxel of each group.
    out: Vec<[f32; LANES]>,
    /// The voxels on the volume's sides.
    edge: Vec<(usize, f32)>,
    /// How many of them lie in the box to fill.
    count: usize,
    words: Vec<u64>,
}

/// The layer that follows the last one, in one slice; whether it has a voxel.
struct Beside<'a> {
    /// The last layer in the slice before, this one and the one after.
    near: [&'a [u64]; 3],
    all: &'a [u64],
    row: usize,
    last: u64,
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
            last,
            words,
            to,
        } = self;
        let n = all.len();
        let (a, b, c) = (&a[..n], &b[..n], &c[..n]);
        for k in 0..n {
            words[k] = a[k] | b[k] | c[k];
        }
        // from row to row
        to.copy_from_slice(words);
        for k in 0..n - row {
            to[k] |= words[k + row];
        }
        for k in row..n {
            to[k] |= words[k - row];
        }
        let mut found = 0;
        for (to, all) in to.chunks_mut(row).zip(all.chunks(row)) {
            let mut before = 0;
            for k in 0..row {
                let this = to[k];
                let after = if k + 1 < row { to[k + 1] } else { 0 };
                let mut new = this | this << 1 | this >> 1 | before >> 63 | after << 63;
                if k + 1 == row {
                    new &= last;
                }
                new &= !all[k];
                before = this;
                to[k] = new;
                found |= new;
            }
        }
        found != 0
    }
}

/// The values of a layer's voxels in one row that is not on a side.
struct Means<'a> {
    values: &'a [f32],
    reached: &'a [u8],
    /// The row's first voxel.
    base: usize,
    /// From a row to the next, from a slice to the next.
    steps: [usize; 2],
    bits: &'a [u64],
    out: &'a mut Vec<[f32; LANES]>,
}

impl Kernel for Means<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [row, slice] = self.steps;
        for (k, &bits) in self.bits.iter().enumerate() {
            let mut bits = bits;
            while bits != 0 {
                let b = bits.trailing_zeros() as usize;
                bits &= !((((1u128 << LANES) - 1) << b) as u64);
                // the first neighbour of the first voxel
                let first = self.base + 64 * k + b - 1 - row - slice;
                let mut sum = [0f32; LANES];
                let mut count = [0u8; 2 * LANES];
                for dz in 0..3 {
                    for dy in 0..3 {
                        let at = first + dz * slice + dy * row;
                        let v: &[f32; LANES + 2] = self.values[at..at + LANES + 2]
                            .try_into()
                            .expect("a row's part");
                        for dx in 0..3 {
                            for i in 0..LANES {
                                sum[i] += v[i + dx];
                            }
                        }
                        let r: &[u8; 2 * LANES] = self.reached[at..at + 2 * LANES]
                            .try_into()
                            .expect("a row's part");
                        for i in 0..2 * LANES {
                            count[i] += r[i];
                        }
                    }
                }
                let mut mean = [0f32; LANES];
                for i in 0..LANES {
                    let n = count[i] + count[i + 1] + count[i + 2];
                    mean[i] = sum[i] / f32::from(n);
                }
                self.out.push(mean);
            }
        }
    }
}

impl Slab {
    /// The next layer in these slices, and its values.
    fn look(&mut self, of: &Layers, values: &[f32], reached: &[u8]) {
        let ([w, h, d], row) = (of.size, of.row);
        let slice = row * h;
        (self.out.clear(), self.edge.clear());
        let none: &[u64] = &[];
        let zeros = vec![0u64; slice];
        for (k, next) in self.next.chunks_mut(slice).enumerate() {
            let z = self.from + k;
            let around = [z.wrapping_sub(1), z, z + 1];
            let near = around.map(|z| match of.busy.get(z) {
                Some(true) => &of.shell[slice * z..slice * (z + 1)],
                _ => none,
            });
            let found = near.iter().any(|s| !s.is_empty())
                && wide::run(Beside {
                    near: near.map(|s| if s.is_empty() { &zeros[..] } else { s }),
                    all: &of.all[slice * z..slice * (z + 1)],
                    row,
                    last: of.last,
                    words: &mut self.words,
                    to: next,
                });
            if !found {
                next.fill(0);
                continue;
            }
            for y in 0..h {
                let bits = &mut next[row * y..row * (y + 1)];
                if !any(bits) {
                    continue;
                }
                let base = w * (h * z + y);
                let side = z == 0 || z + 1 == d || y == 0 || y + 1 == h;
                let mut on_side = |x: usize| {
                    let mean = mean_on_side(of.size, values, reached, [x, y, z]);
                    self.edge.push((base + x, mean));
                };
                if side {
                    for (k, &bits) in bits.iter().enumerate() {
                        let mut bits = bits;
                        while bits != 0 {
                            on_side(64 * k + bits.trailing_zeros() as usize);
                            bits &= bits - 1;
                        }
                    }
                    continue;
                }
                let (first, end) = (bits[0] & 1, 1u64 << ((w - 1) % 64));
                let last = bits[row - 1] & end;
                if first != 0 {
                    on_side(0);
                }
                if last != 0 {
                    on_side(w - 1);
                }
                bits[0] &= !1;
                bits[row - 1] &= !end;
                wide::run(Means {
                    values,
                    reached,
                    base,
                    steps: [w, w * h],
                    bits,
                    out: &mut self.out,
                });
                bits[0] |= first;
                bits[row - 1] |= last;
            }
        }
        self.count = of.within(self.from, &self.next);
    }

    /// The layer's values put into the diagram (`values` and `reached` begin with this slab).
    fn keep(&mut self, [w, h, d]: [usize; 3], row: usize, values: &mut [f32], reached: &mut [u8]) {
        let start = self.from * w * h;
        for &(i, v) in &self.edge {
            (values[i - start], reached[i - start]) = (v, 1);
        }
        wide::run(Kept {
            w,
            h,
            d,
            from: self.from,
            row,
            next: &self.next,
            out: &self.out,
            values,
            reached,
        });
    }
}

/// [`Slab::keep`] of the voxels that are not on a side.
struct Kept<'a> {
    w: usize,
    h: usize,
    d: usize,
    /// The slab's first slice.
    from: usize,
    row: usize,
    next: &'a [u64],
    out: &'a [[f32; LANES]],
    values: &'a mut [f32],
    reached: &'a mut [u8],
}

impl Kernel for Kept<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let (w, h, row) = (self.w, self.h, self.row);
        let mut out = self.out.iter();
        let end = 1u64 << ((w - 1) % 64);
        for (r, bits) in self.next.chunks(row).enumerate() {
            // (what lies on a side of the volume has no group)
            let (y, z) = (r % h, self.from + r / h);
            if y == 0 || y + 1 == h || z == 0 || z + 1 == self.d {
                continue;
            }
            for (k, &bits) in bits.iter().enumerate() {
                let mut bits = bits;
                if k == 0 {
                    bits &= !1;
                }
                if k + 1 == row {
                    bits &= !end;
                }
                while bits != 0 {
                    let b = bits.trailing_zeros() as usize;
                    let on = (bits >> b) as u32 & ((1 << LANES) - 1);
                    bits &= !((((1u128 << LANES) - 1) << b) as u64);
                    let at = w * r + 64 * k + b;
                    let Some(mean) = out.next() else { return };
                    let v: &mut [f32; LANES] = (&mut self.values[at..at + LANES])
                        .try_into()
                        .expect("a row's part");
                    let m: &mut [u8; LANES] = (&mut self.reached[at..at + LANES])
                        .try_into()
                        .expect("a row's part");
                    if on == (1 << LANES) - 1 {
                        *v = *mean;
                        *m = [1; LANES];
                        continue;
                    }
                    for i in 0..LANES {
                        let is = on >> i & 1 != 0;
                        v[i] = if is { mean[i] } else { v[i] };
                        m[i] |= u8::from(is);
                    }
                }
            }
        }
    }
}

/// The mean of the reached neighbours of a voxel on the volume's sides, whose places are kept inside
/// it.
fn mean_on_side(
    [w, h, d]: [usize; 3],
    values: &[f32],
    reached: &[u8],
    [x, y, z]: [usize; 3],
) -> f32 {
    let around = |c: usize, n: usize| [c.saturating_sub(1), c, (c + 1).min(n - 1)];
    let (mut sum, mut count) = (0f32, 0u32);
    for z in around(z, d) {
        for y in around(y, h) {
            for x in around(x, w) {
                let i = (z * h + y) * w + x;
                sum += values[i];
                count += u32::from(reached[i]);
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

struct Slice<'a, 'b>(&'a Slices<'b>, &'a mut [f32]);

impl Kernel for Slice<'_, '_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Slice(of, slice) = self;
        let (w, h, kernel) = (of.w, of.h, of.kernel);
        let reach = kernel.len() / 2;
        let read = of.rows.wider(reach, h);
        let tiles = (of.columns.to - of.columns.from).div_ceil(TILE);
        let deep = read.to - read.from;
        // the sums along the columns, a tile of all the rows after the other
        let mut along = vec![[0f32; TILE]; tiles * deep];
        let mut line = vec![0f32; w + 2 * reach + TILE];
        for y in read.from..read.to {
            let row = &slice[w * y..][..w];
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
                slice[w * y + x..][..n].copy_from_slice(&new[..n]);
            }
        }
    }
}

/// The last axis and the division, for a few rows of every slice.
struct Columns<'a, R: Rule> {
    field: &'a Field,
    control: &'a Bits,
    /// The first row.
    first: usize,
    /// The rows in every slice of the support's box.
    rows: Vec<&'a mut Voxels>,
    rule: R,
}

impl<R: Rule> Kernel for Columns<'_, R> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let field = self.field;
        let [w, h, d] = field.size;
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
                    let from = &field.values[(z * h + y) * w + x..];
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
