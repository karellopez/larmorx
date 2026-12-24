// SPDX-License-Identifier: Apache-2.0
//! The joint histogram of a registration (`specs/mri_coreg.md` §6): the reference's samples and what the
//! moving volume holds where they fall.
//!
//! What decides the bits is the order of the sums: each bin adds its samples in the order of a column
//! chunk (columns, rows, slices), and the 32 chunks' histograms are added in their order. Everything
//! before a sum is free, so
//!
//! - what does not change from one registration to the next is computed once for a separation: how far
//!   each sample is moved, and the reference's bin there ([`Points`]);
//! - the moving volume holds, at each voxel, the eight bytes that a sample between it and its
//!   neighbours takes ([`Moving`]): one look into memory a sample;
//! - eight samples beside each other are computed side by side, after a look at their middle: most groups
//!   lie outside the moving volume or where it is 0, and add nothing or eight ones to one bin (at once,
//!   where that is the same number as one by one);
//! - a chunk keeps the parts of its histogram that it touched ([`Part`]).

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::matrix::Matrix;
use rayon::prelude::*;

use super::dither::Stream;

/// The samples computed side by side.
const LANES: usize = 8;
/// The bins of either volume.
pub const BINS: usize = 256;
/// The chunks of columns, each with its own histogram.
pub const CHUNKS: usize = 32;
/// The bins one mark stands for.
pub const BLOCK: usize = 8;
/// The samples of some columns, row after row, each row filled up to whole [`LANES`].
#[derive(Default)]
struct Chunk {
    columns: Vec<usize>,
    /// How far each sample is moved along the columns, the rows and the slices.
    moved: [Vec<f32>; 3],
    /// The reference's bin at each sample.
    bin: Vec<u8>,
    /// Of each [`LANES`] samples: their bin, when they have one alone.
    alone: Vec<Option<u8>>,
}

/// The samples of the reference at one separation.
pub struct Points {
    chunks: Vec<Chunk>,
    sep: usize,
    /// The rows of a column, and the samples of a row.
    rows: usize,
    slices: usize,
}

/// The reference's bytes, columns fastest.
pub struct Reference {
    pub bytes: Vec<u8>,
    pub size: [usize; 3],
}

impl Reference {
    /// The bytes interpolated at a place inside the volume.
    #[inline]
    fn at(&self, at: [f64; 3]) -> f64 {
        let low = at.map(|v| v as usize);
        let up: [usize; 3] = std::array::from_fn(|k| low[k] + usize::from(at[k] > low[k] as f64));
        let d: [f64; 3] = std::array::from_fn(|k| at[k] - low[k] as f64);
        let [w, h, _] = self.size;
        let byte = |c: usize, r: usize, z: usize| f64::from(self.bytes[(z * h + r) * w + c]);
        let mut sum = 0.0;
        for (c, wc) in [(low[0], 1.0 - d[0]), (up[0], d[0])] {
            for (r, wr) in [(low[1], 1.0 - d[1]), (up[1], d[1])] {
                for (z, ws) in [(low[2], 1.0 - d[2]), (up[2], d[2])] {
                    sum += wc * wr * ws * byte(c, r, z);
                }
            }
        }
        sum
    }
}

impl Points {
    /// The samples every `sep` voxels, moved by `sep` times the numbers of the coordinates' field.
    pub fn new(of: &Reference, sep: usize, field: Option<&Stream>, threads: usize) -> Points {
        let [w, h, d] = of.size;
        let steps = w.div_ceil(sep).div_ceil(CHUNKS);
        let slices = d.div_ceil(sep);
        let room = slices.next_multiple_of(LANES);
        let one = |k: usize| {
            let to = ((k + 1) * steps * sep).min(w);
            let mut chunk = Chunk {
                columns: (k * steps * sep..to).step_by(sep).collect(),
                ..Chunk::default()
            };
            let mut row = vec![0f32; 3 * d];
            let mut draws = field.map(|f| f.at((k * steps * sep * h * d * 3) as u64));
            for &c in &chunk.columns {
                for r in (0..h).step_by(sep) {
                    if let Some(draws) = &mut draws {
                        draws.go_to(((c * h + r) * d * 3) as u64);
                        draws.fill(&mut row);
                    }
                    for s in (0..room).map(|k| k * sep) {
                        let Some(more) = row.get(3 * s..3 * s + 3) else {
                            chunk.moved.iter_mut().for_each(|to| to.push(0.0));
                            chunk.bin.push(0);
                            continue;
                        };
                        // (in single precision, then added in double)
                        let mut at = [c, r, s].map(|v| v as f64);
                        for (k, v) in at.iter_mut().enumerate() {
                            let last = (of.size[k] - 1) as f64;
                            let mut more = sep as f32 * more[k];
                            if *v + f64::from(more) > last {
                                // (a whole number)
                                more = (last - *v) as f32;
                            }
                            *v += f64::from(more);
                            chunk.moved[k].push(more);
                        }
                        chunk.bin.push((of.at(at) + 0.5) as u8);
                    }
                }
            }
            let groups = chunk.bin.chunks(LANES).enumerate();
            chunk.alone = groups
                .map(|(k, g)| {
                    let n = LANES.min(slices - k * LANES % room);
                    g[..n].iter().all(|b| *b == g[0]).then_some(g[0])
                })
                .collect();
            chunk
        };
        Points {
            chunks: on_threads(threads, CHUNKS, one),
            sep,
            rows: h.div_ceil(sep),
            slices,
        }
    }
}

/// `one` of 0 to `n - 1`, on threads, in their order.
fn on_threads<T: Send>(threads: usize, n: usize, one: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let all = || (0..n).into_par_iter().with_max_len(1).map(&one).collect();
    if threads > 1
        && let Ok(all) = larmorx_core::parallel::with_threads(threads, all)
    {
        return all;
    }
    (0..n).map(one).collect()
}

/// The moving volume: at each voxel its byte and those of its seven upper neighbours, in the order of
/// the interpolation's terms (the slice's neighbour first, the column's last).
pub struct Moving {
    eight: Vec<u64>,
    size: [usize; 3],
    /// The box outside which every sample is 0: along each axis a place at or before its first value and
    /// one after its last.
    seen: [[f64; 2]; 3],
}

impl Moving {
    /// Of a volume's bytes, columns fastest.
    pub fn new(bytes: &[u8], size: [usize; 3], threads: usize) -> Moving {
        let [w, h, d] = size;
        let mut eight = vec![0u64; bytes.len()];
        let row = |y: usize, z: usize| {
            // (a neighbour outside the volume has no weight: its value is never seen)
            let inside = y < h && z < d;
            let from = if inside { (z * h + y) * w } else { 0 };
            &bytes[from..from + if inside { w } else { 0 }]
        };
        let one = |(z, slice): (usize, &mut [u64])| {
            for (y, out) in slice.chunks_mut(w).enumerate() {
                for (k, r) in [row(y, z), row(y, z + 1), row(y + 1, z), row(y + 1, z + 1)]
                    .into_iter()
                    .enumerate()
                {
                    for (o, &v) in out.iter_mut().zip(r) {
                        *o |= u64::from(v) << (8 * k);
                    }
                    for (o, &v) in out.iter_mut().zip(r.get(1..).unwrap_or_default()) {
                        *o |= u64::from(v) << (32 + 8 * k);
                    }
                }
            }
        };
        let done = threads > 1
            && larmorx_core::parallel::with_threads(threads, || {
                eight.par_chunks_mut(w * h).enumerate().for_each(one);
            })
            .is_ok();
        if !done {
            eight.chunks_mut(w * h).enumerate().for_each(one);
        }
        let mut seen = [[f64::MAX, f64::MIN]; 3];
        for (k, row) in eight.chunks(w).enumerate() {
            let Some(from) = row.iter().position(|&v| v != 0) else {
                continue;
            };
            let to = row.iter().rposition(|&v| v != 0).unwrap_or(from);
            for (seen, [from, to]) in seen.iter_mut().zip([[from, to], [k % h; 2], [k / h; 2]]) {
                *seen = [seen[0].min(from as f64), seen[1].max((to + 1) as f64)];
            }
        }
        Moving { eight, size, seen }
    }
}

/// The touched parts of a chunk's histogram: the blocks' numbers, in their order, and their bins; and the
/// samples inside the moving volume.
#[derive(Default)]
pub struct Part {
    pub blocks: Vec<(u32, [f64; BLOCK])>,
    pub hits: usize,
}

/// One chunk's histogram while it is made: a row of [`BINS`] for each of the moving volume's bins and
/// one more, which nobody reads.
pub struct Histogram {
    bins: Vec<f64>,
    touched: Vec<u8>,
}

/// More than `(BINS + 1) BINS`: a power of two, by which the places are cut (they never lie beyond).
const ROOM: usize = 2 * BINS * BINS;

impl Histogram {
    pub fn new() -> Histogram {
        Histogram {
            bins: vec![0.0; ROOM],
            touched: vec![0; ROOM / BLOCK],
        }
    }

    #[inline(always)]
    fn add(&mut self, bin: usize, v: f64) {
        self.bins[bin % ROOM] += v;
        self.touched[bin % ROOM / BLOCK] = 1;
    }

    /// So many ones added to a bin.
    #[inline(always)]
    fn add_ones(&mut self, bin: usize, ones: usize) {
        let (v, all) = (self.bins[bin], self.bins[bin] + ones as f64);
        if (v.to_bits() ^ all.to_bits()) >> 52 == 0 {
            // (the exponent stays: each of the sums on the way is exact)
            self.add(bin, ones as f64);
        } else {
            (0..ones).for_each(|_| self.add(bin, 1.0));
        }
    }

    /// The samples of one of the reference's chunks: the parts they touch go to `part`, and the
    /// histogram is empty again.
    pub fn count(
        &mut self,
        points: &Points,
        chunk: usize,
        moving: &Moving,
        way: Way,
        part: &mut Part,
    ) {
        part.hits = wide::run(Samples {
            points,
            chunk: &points.chunks[chunk],
            moving,
            way,
            to: self,
        });
        part.blocks.clear();
        let marks = self.touched[..BINS * BINS / BLOCK].as_chunks_mut::<8>().0;
        for (k, eight) in marks.iter_mut().enumerate() {
            if u64::from_ne_bytes(*eight) == 0 {
                continue;
            }
            for (m, mark) in eight.iter_mut().enumerate() {
                if std::mem::take(mark) != 0 {
                    let block = 8 * k + m;
                    if let Some(bins) = self.bins[block * BLOCK..].first_chunk_mut::<BLOCK>() {
                        part.blocks.push((block as u32, std::mem::take(bins)));
                    }
                }
            }
        }
        // (the row that nobody reads)
        self.bins[BINS * BINS..][..BINS].fill(0.0);
        self.touched[BINS * BINS / BLOCK..].fill(0);
    }
}

/// How the samples are mapped: `V2V`'s first three rows, and what the search asks of them.
#[derive(Clone, Copy)]
pub struct Way {
    pub rows: [[f64; 4]; 3],
    /// Samples outside the moving volume count as 0.
    pub outside: bool,
}

impl Way {
    /// `flat`: the third coordinate is not looked at.
    pub fn new(m: &Matrix, outside: bool, flat: bool) -> Way {
        let mut rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| f64::from(m.at(r, c))));
        if flat {
            rows[2] = [0.0; 4];
        }
        Way { rows, outside }
    }
}

struct Samples<'a> {
    points: &'a Points,
    chunk: &'a Chunk,
    moving: &'a Moving,
    way: Way,
    to: &'a mut Histogram,
}

/// `2^52`: a whole number below it, added to it, stands in the sum's last bits.
const WHOLE: f64 = 4_503_599_627_370_496.0;

/// Eight numbers, each with its own arithmetic: one operation at a time, which the compiler makes one
/// instruction.
#[derive(Clone, Copy)]
struct Eight([f64; LANES]);

impl Eight {
    #[inline(always)]
    fn all(v: f64) -> Eight {
        Eight([v; LANES])
    }

    #[inline(always)]
    fn with(self, b: Eight, f: impl Fn(f64, f64) -> f64) -> Eight {
        let mut out = [0.0; LANES];
        for l in 0..LANES {
            out[l] = f(self.0[l], b.0[l]);
        }
        Eight(out)
    }

    #[inline(always)]
    fn floor(self) -> Eight {
        self.with(self, |a, _| a.floor())
    }

    /// The bits of whole numbers from 0 to `2^32 - 1`.
    #[inline(always)]
    fn bits(self) -> [u64; LANES] {
        let v = self + Eight::all(WHOLE);
        let mut out = [0; LANES];
        for l in 0..LANES {
            out[l] = v.0[l].to_bits() & 0xffff_ffff;
        }
        out
    }

    /// The `k`th byte of each word as a number.
    #[inline(always)]
    fn bytes(words: &[u64; LANES], k: usize) -> Eight {
        let mut out = [0.0; LANES];
        for l in 0..LANES {
            out[l] = f64::from_bits((words[l] >> (8 * k) & 255) | WHOLE.to_bits());
        }
        Eight(out) - Eight::all(WHOLE)
    }
}

impl std::ops::Add for Eight {
    type Output = Eight;
    #[inline(always)]
    fn add(self, b: Eight) -> Eight {
        self.with(b, |a, b| a + b)
    }
}

impl std::ops::Sub for Eight {
    type Output = Eight;
    #[inline(always)]
    fn sub(self, b: Eight) -> Eight {
        self.with(b, |a, b| a - b)
    }
}

impl std::ops::Mul for Eight {
    type Output = Eight;
    #[inline(always)]
    fn mul(self, b: Eight) -> Eight {
        self.with(b, |a, b| a * b)
    }
}

/// A row of the map applied to eight samples.
#[inline(always)]
fn mapped(m: &[f64; 4], [c, r, s]: [Eight; 3]) -> Eight {
    Eight::all(m[0]) * c + Eight::all(m[1]) * r + Eight::all(m[2]) * s + Eight::all(m[3])
}

/// Whether each number lies in [0, `last`]: all bits set, or none.
#[inline(always)]
fn within(v: Eight, last: f64) -> [u64; LANES] {
    let mut out = [0; LANES];
    for l in 0..LANES {
        out[l] = u64::from((v.0[l] >= 0.0) & (v.0[l] <= last)).wrapping_neg();
    }
    out
}

/// The numbers whose bits are asked for, 0 for the others.
#[inline(always)]
fn kept(v: Eight, mask: &[u64; LANES]) -> Eight {
    let mut out = [0.0; LANES];
    for l in 0..LANES {
        out[l] = f64::from_bits(v.0[l].to_bits() & mask[l]);
    }
    Eight(out)
}

/// Where eight samples beside each other can fall, whatever moved them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Area {
    /// None of them into the moving volume.
    Outside,
    /// All of them into it, where it is 0.
    Nothing,
    Any,
}

/// The rows' samples in groups of [`LANES`], each group's middle looked at first.
struct Areas {
    /// For each axis: how far a sample can fall from its group's middle, the volume's last place, and
    /// the box that is not 0.
    reach: [f64; 3],
    last: [f64; 3],
    seen: [[f64; 2]; 3],
}

impl Areas {
    fn new(m: &[[f64; 4]; 3], sep: f64, moving: &Moving) -> Areas {
        Areas {
            // (half a step for what moves a sample; the slices of a group; more than any rounding)
            reach: [0, 1, 2].map(|k| {
                let [c, r, s, _] = m[k].map(f64::abs);
                sep * (0.5 * (c + r) + 0.5 * LANES as f64 * s) * 1.000_001 + 1e-6
            }),
            last: moving.size.map(|n| (n - 1) as f64),
            seen: moving.seen,
        }
    }

    /// The areas of eight groups, from their middles.
    #[inline(always)]
    fn of(&self, middle: &[Eight; 3]) -> [Area; LANES] {
        let (mut out, mut inside, mut nothing) = ([0u64; LANES], [1u64; LANES], [0u64; LANES]);
        for (k, v) in middle.iter().enumerate() {
            let (reach, last, seen) = (self.reach[k], self.last[k], self.seen[k]);
            for l in 0..LANES {
                let v = v.0[l];
                out[l] |= u64::from((v < -reach) | (v > last + reach));
                inside[l] &= u64::from((v >= reach) & (v <= last - reach));
                nothing[l] |= u64::from((v < seen[0] - reach) | (v > seen[1] + reach));
            }
        }
        let mut areas = [Area::Any; LANES];
        for l in 0..LANES {
            if out[l] == 1 {
                areas[l] = Area::Outside;
            } else if inside[l] & nothing[l] == 1 {
                areas[l] = Area::Nothing;
            }
        }
        areas
    }
}

impl Kernel for Samples<'_> {
    type Out = usize;

    #[inline(always)]
    fn run<const BYTES: usize>(mut self) -> usize {
        let Points {
            sep, rows, slices, ..
        } = *self.points;
        let groups = slices.div_ceil(LANES);
        let sep = sep as f64;
        let [mx, my, mz] = self.way.rows;
        let areas = Areas::new(&self.way.rows, sep, self.moving);
        let mut steps = Eight::all(0.0);
        for l in 0..LANES {
            steps.0[l] = l as f64;
        }
        let half = Eight::all(0.5 * sep);
        let mut hits = 0;
        for (kc, &c) in self.chunk.columns.iter().enumerate() {
            for kr in 0..rows {
                let first = (kc * rows + kr) * groups;
                let (c, r) = (Eight::all(c as f64), Eight::all(kr as f64 * sep));
                for eight in (0..groups).step_by(LANES) {
                    // (the middle of a group: three and a half samples on, and half a step)
                    let s = (Eight::all(eight as f64) + steps) * Eight::all(LANES as f64 * sep)
                        + Eight::all(0.5 * LANES as f64 * sep);
                    let middle = [c + half, r + half, s];
                    let area = areas.of(&[
                        mapped(&mx, middle),
                        mapped(&my, middle),
                        mapped(&mz, middle),
                    ]);
                    for (l, area) in area.into_iter().enumerate().take(groups - eight) {
                        let k = eight + l;
                        let n = LANES.min(slices - k * LANES);
                        if area != Area::Any {
                            let inside = area == Area::Nothing;
                            hits += if inside { n } else { 0 };
                            if inside || self.way.outside {
                                self.nothing(first + k, n, &[u64::MAX; LANES]);
                            }
                            continue;
                        }
                        let s = (Eight::all((k * LANES) as f64) + steps) * Eight::all(sep);
                        hits += self.group(first + k, n, [c, r, s]);
                    }
                }
            }
        }
        hits
    }
}

impl Samples<'_> {
    /// Samples of a group that fall where the moving volume is 0, those that `mask` holds: ones for its
    /// first bin.
    #[inline(always)]
    fn nothing(&mut self, group: usize, n: usize, mask: &[u64; LANES]) {
        if let Some(bin) = self.chunk.alone[group] {
            let ones = mask[..n].iter().map(|m| (m & 1) as usize).sum();
            self.to.add_ones(usize::from(bin), ones);
            return;
        }
        let bins = &self.chunk.bin[group * LANES..][..LANES];
        for l in 0..n {
            if mask[l] != 0 {
                self.to.add(usize::from(bins[l]), 1.0);
            }
        }
    }

    /// The samples of a group, from their places before they are moved: how many fall inside.
    #[inline(always)]
    fn group(&mut self, group: usize, n: usize, mut at: [Eight; 3]) -> usize {
        let Samples {
            chunk, moving, way, ..
        } = self;
        let from = group * LANES;
        for (at, moved) in at.iter_mut().zip(&chunk.moved) {
            if let Some(moved) = moved[from..].first_chunk::<LANES>() {
                let mut more = Eight::all(0.0);
                for l in 0..LANES {
                    more.0[l] = f64::from(moved[l]);
                }
                *at = *at + more;
            }
        }
        let [w, h, d] = moving.size;
        let (w, h) = (Eight::all(w as f64), Eight::all(h as f64));
        let one = Eight::all(1.0);
        // the places in the moving volume: the voxel below and how far beyond it
        // (no closures over arrays here: the compiler makes functions of them, without the wide vectors)
        let [mx, my, mz] = &way.rows;
        let (x, y, z) = (mapped(mx, at), mapped(my, at), mapped(mz, at));
        let mut mask = within(x, w.0[0] - 1.0);
        let (my, mz) = (within(y, h.0[0] - 1.0), within(z, d as f64 - 1.0));
        for l in 0..LANES {
            mask[l] &= my[l] & mz[l];
        }
        let (x, y, z) = (kept(x, &mask), kept(y, &mask), kept(z, &mask));
        let (i, j, k) = (x.floor(), y.floor(), z.floor());
        let place = ((k * h + j) * w + i).bits();
        let mut eight = [0u64; LANES];
        let (mut any, mut count) = (0, 0);
        for l in 0..n {
            // (0 for a sample outside)
            let v = moving.eight[place[l] as usize] & mask[l];
            eight[l] = v;
            any |= v;
            count += (mask[l] & 1) as usize;
        }
        let asked = if way.outside { [u64::MAX; LANES] } else { mask };
        if any == 0 {
            self.nothing(group, n, &asked);
            return count;
        }
        let (x, y, z) = (x - i, y - j, z - k);
        let (a, b, c) = (one - x, one - y, one - z);
        let mut sum = Eight::all(0.0);
        let sides = [a * b, a * y, x * b, x * y];
        for (t, side) in sides.iter().enumerate() {
            sum = sum + *side * c * Eight::bytes(&eight, 2 * t);
            sum = sum + *side * z * Eight::bytes(&eight, 2 * t + 1);
        }
        let low = sum.floor();
        let row = (low * Eight::all(BINS as f64)).bits();
        let more = (sum - low).0;
        let less = (one - (sum - low)).0;
        let bins = &chunk.bin[from..][..LANES];
        for l in 0..n {
            if asked[l] != 0 {
                let bin = row[l] as usize + usize::from(bins[l]);
                self.to.add(bin, less[l]);
                self.to.add(bin + BINS, more[l]);
            }
        }
        count
    }
}
