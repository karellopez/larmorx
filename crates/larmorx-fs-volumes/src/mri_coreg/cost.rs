// SPDX-License-Identifier: Apache-2.0
//! The cost of a registration (`specs/mri_coreg.md` §6): the normalized mutual information of the two
//! volumes' bytes, from their smoothed joint histogram.
//!
//! What decides the bits is the order of the sums: each bin adds its samples in the order of a column
//! chunk (columns, rows, slices), the 32 chunks' histograms are added in their order, and a row's
//! filter, a bin's total and the entropies add in the order of their index. Everything before a sum is
//! free, so
//!
//! - what does not change from one registration to the next is computed once for a separation: the
//!   samples' places in the reference, and the reference's bin there ([`Points`]);
//! - the moving volume holds, at each voxel, the eight bytes that a sample between it and its
//!   neighbours takes ([`Moving`]): one look into memory a sample;
//! - eight samples are computed side by side, and eight that lie where the moving volume is 0 add their
//!   eight ones at once where that is the same number (no rounding on the way);
//! - a chunk keeps the parts of its histogram that it touched.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::matrix::Matrix;
use rayon::prelude::*;

use super::dither::Stream;

/// The samples computed side by side.
const LANES: usize = 8;
/// The bins of either volume.
const BINS: usize = 256;
/// The chunks of columns, each with its own histogram.
const CHUNKS: usize = 32;
/// The bins one mark stands for.
const BLOCK: usize = 8;
/// The filter's terms, and the bins after it.
pub const TERMS: usize = 29;
const WIDE: usize = BINS + TERMS - 1;

/// The places of the samples of some columns: (column, row, slice), each with the reference's bin.
#[derive(Default)]
struct Chunk {
    at: [Vec<f64>; 3],
    bin: Vec<u8>,
    /// Of each [`LANES`] samples: their bin, when they have one alone.
    alone: Vec<Option<u8>>,
}

/// The samples of the reference at one separation.
pub struct Points {
    chunks: Vec<Chunk>,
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
        let last = of.size.map(|n| (n - 1) as f64);
        let one = |k: usize| {
            let mut chunk = Chunk::default();
            let mut row = vec![0f32; 3 * d];
            let to = ((k + 1) * steps * sep).min(w);
            let mut draws = field.map(|f| f.at((k * steps * sep * h * d * 3) as u64));
            for c in (k * steps * sep..to).step_by(sep) {
                for r in (0..h).step_by(sep) {
                    if let Some(draws) = &mut draws {
                        draws.go_to(((c * h + r) * d * 3) as u64);
                        draws.fill(&mut row);
                    }
                    for s in (0..d).step_by(sep) {
                        let mut at = [c as f64, r as f64, s as f64];
                        if draws.is_some() {
                            for (k, v) in at.iter_mut().enumerate() {
                                *v += sep as f64 * f64::from(row[3 * s + k]);
                                if *v > last[k] {
                                    *v = last[k];
                                }
                            }
                        }
                        let bin = (of.at(at) + 0.5) as u8;
                        chunk.at.iter_mut().zip(at).for_each(|(to, v)| to.push(v));
                        chunk.bin.push(bin);
                    }
                }
            }
            let groups = chunk.bin.chunks(LANES);
            chunk.alone = groups
                .map(|g| g.iter().all(|b| *b == g[0]).then_some(g[0]))
                .collect();
            chunk
        };
        Points {
            chunks: on_threads(threads, CHUNKS, one),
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
        Moving { eight, size }
    }
}

/// The touched parts of a chunk's histogram: the block's number and its bins; and the samples inside
/// the moving volume.
struct Part {
    blocks: Vec<(u32, [f64; BLOCK])>,
    hits: usize,
}

/// One chunk's histogram while it is made: a row of [`BINS`] for each of the moving volume's bins and
/// one more, which nobody reads.
struct Histogram {
    bins: Vec<f64>,
    touched: Vec<u8>,
}

/// More than `(BINS + 1) BINS`: a power of two, by which the places are cut (they never lie beyond).
const ROOM: usize = 2 * BINS * BINS;

impl Histogram {
    fn new() -> Histogram {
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

    /// The touched blocks taken out.
    fn take(&mut self) -> Vec<(u32, [f64; BLOCK])> {
        let mut blocks = Vec::new();
        let marks = self.touched[..BINS * BINS / BLOCK].as_chunks_mut::<8>().0;
        for (k, eight) in marks.iter_mut().enumerate() {
            if u64::from_ne_bytes(*eight) == 0 {
                continue;
            }
            for (m, mark) in eight.iter_mut().enumerate() {
                if std::mem::take(mark) != 0 {
                    let block = 8 * k + m;
                    let from = &mut self.bins[block * BLOCK..][..BLOCK];
                    let mut v = [0.0; BLOCK];
                    v.copy_from_slice(from);
                    from.fill(0.0);
                    blocks.push((block as u32, v));
                }
            }
        }
        self.bins[BINS * BINS..][..BINS].fill(0.0);
        blocks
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
    chunk: &'a Chunk,
    moving: &'a Moving,
    way: Way,
    to: &'a mut Histogram,
}

impl Kernel for Samples<'_> {
    type Out = usize;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> usize {
        let Samples {
            chunk,
            moving,
            way,
            to,
        } = self;
        let [w, h, _] = moving.size;
        let last = moving.size.map(|n| (n - 1) as f64);
        let mut hits = 0;
        let mut at = [[0f64; LANES]; 3];
        let mut k = 0;
        for (group, bins) in chunk.bin.chunks(LANES).enumerate() {
            let n = bins.len();
            for (a, from) in at.iter_mut().zip(&chunk.at) {
                match from[k..].first_chunk::<LANES>() {
                    Some(from) => *a = *from,
                    None => from[k..].iter().zip(a).for_each(|(v, a)| *a = *v),
                }
            }
            k += n;
            let mut p = [[0f64; LANES]; 3];
            for (p, m) in p.iter_mut().zip(&way.rows) {
                for l in 0..LANES {
                    p[l] = m[0] * at[0][l] + m[1] * at[1][l] + m[2] * at[2][l] + m[3];
                }
            }
            let mut inside = [0u64; LANES];
            for l in 0..LANES {
                let x = (p[0][l] >= 0.0) & (p[0][l] <= last[0]);
                let y = (p[1][l] >= 0.0) & (p[1][l] <= last[1]);
                let z = (p[2][l] >= 0.0) & (p[2][l] <= last[2]);
                inside[l] = u64::from(x & y & z);
            }
            let count: usize = inside[..n].iter().sum::<u64>() as usize;
            hits += count;
            let mut eight = [0u64; LANES];
            let mut d = [[0f64; LANES]; 3];
            let mut any = 0;
            if count > 0 {
                let mut low = [[0i32; LANES]; 3];
                for a in 0..3 {
                    for l in 0..LANES {
                        let v = if inside[l] == 1 { p[a][l] } else { 0.0 };
                        low[a][l] = v as i32;
                        d[a][l] = v - f64::from(low[a][l]);
                    }
                }
                for l in 0..LANES {
                    let [x, y, z] = [0, 1, 2].map(|a| low[a][l] as usize);
                    let v = moving.eight[(z * h + y) * w + x];
                    // (0 for a sample outside)
                    eight[l] = v & inside[l].wrapping_neg();
                    any |= eight[l];
                }
            }
            if any == 0 {
                // nothing but zeros: ones for the moving volume's first bin
                let ones = if way.outside { n } else { count };
                if let Some(bin) = chunk.alone[group] {
                    let bin = usize::from(bin);
                    let (v, all) = (to.bins[bin], to.bins[bin] + ones as f64);
                    if (v.to_bits() ^ all.to_bits()) >> 52 == 0 {
                        // (the exponent stays: every one of the sums is exact)
                        to.add(bin, ones as f64);
                    } else {
                        (0..ones).for_each(|_| to.add(bin, 1.0));
                    }
                } else {
                    for l in 0..n {
                        if way.outside || inside[l] == 1 {
                            to.add(usize::from(bins[l]), 1.0);
                        }
                    }
                }
                continue;
            }
            let mut sum = [0f64; LANES];
            for t in 0..8 {
                for l in 0..LANES {
                    let [x, y, z] = [d[0][l], d[1][l], d[2][l]];
                    let x = if t & 4 == 0 { 1.0 - x } else { x };
                    let y = if t & 2 == 0 { 1.0 - y } else { y };
                    let z = if t & 1 == 0 { 1.0 - z } else { z };
                    // (a byte as a number: the last bits of 2^52 + v)
                    let v = f64::from_bits((eight[l] >> (8 * t) & 255) | 0x4330_0000_0000_0000)
                        - 4_503_599_627_370_496.0;
                    sum[l] += x * y * z * v;
                }
            }
            let mut row = [0i32; LANES];
            let mut more = [0f64; LANES];
            for l in 0..LANES {
                row[l] = sum[l] as i32;
                more[l] = sum[l] - f64::from(row[l]);
            }
            for l in 0..n {
                if way.outside || inside[l] == 1 {
                    let bin = row[l] as usize * BINS + usize::from(bins[l]);
                    to.add(bin, 1.0 - more[l]);
                    to.add(bin + BINS, more[l]);
                }
            }
        }
        hits
    }
}

/// The filter along an axis of the histogram: a Gaussian whose terms' sum is 1.
pub type Filter = [f64; TERMS];

/// The base-2 logarithm of a mode.
pub type Log2 = fn(f64) -> f64;

/// A cost's settings that stay.
pub struct Measure<'a> {
    pub moving: &'a Moving,
    pub filters: [Filter; 2],
    pub log2: Log2,
    pub threads: usize,
}

/// `v` for every value.
#[inline(always)]
fn each<const N: usize>(f: impl FnMut(usize) -> f64) -> [f64; N] {
    std::array::from_fn(f)
}

/// The rows of the histogram, each filtered along its bins.
struct Rows<'a> {
    parts: &'a [Part],
    rows: std::ops::Range<usize>,
    filter: &'a Filter,
}

impl Kernel for Rows<'_> {
    type Out = Vec<Option<[f64; WIDE]>>;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        const PAD: usize = TERMS - 1;
        const EIGHT: usize = 8;
        let n = self.rows.len();
        let blocks = [self.rows.start, self.rows.end].map(|r| (r * BINS / BLOCK) as u32);
        let mut bins = vec![[0f64; BINS]; n];
        let mut touched = vec![false; n];
        for part in self.parts {
            let from = part.blocks.partition_point(|b| b.0 < blocks[0]);
            for (block, v) in part.blocks[from..].iter().take_while(|b| b.0 < blocks[1]) {
                let at = (block - blocks[0]) as usize * BLOCK;
                touched[at / BINS] = true;
                let to = &mut bins[at / BINS][at % BINS..][..BLOCK];
                to.iter_mut().zip(v).for_each(|(a, b)| *a += b);
            }
        }
        let mut out = Vec::with_capacity(n);
        for (row, touched) in bins.iter().zip(touched) {
            if !touched {
                out.push(None);
                continue;
            }
            // (zeros on both sides add nothing)
            let mut wide = [0f64; BINS + 2 * PAD + EIGHT];
            wide[PAD..PAD + BINS].copy_from_slice(row);
            let mut made = [0f64; WIDE + EIGHT];
            for (k, to) in made.as_chunks_mut::<EIGHT>().0.iter_mut().enumerate() {
                let mut sum = [0f64; EIGHT];
                for t in (0..TERMS).rev() {
                    let g = self.filter[t];
                    if let Some(from) = wide[EIGHT * k + PAD - t..].first_chunk::<EIGHT>() {
                        for l in 0..EIGHT {
                            sum[l] += from[l] * g;
                        }
                    }
                }
                *to = sum;
            }
            let mut row = [0f64; WIDE];
            row.copy_from_slice(&made[..WIDE]);
            out.push(Some(row));
        }
        out
    }
}

/// Some columns of the histogram, filtered along the other bins, each with `FLT_EPSILON` added.
struct Columns<'a> {
    rows: &'a [Option<[f64; WIDE]>],
    columns: std::ops::Range<usize>,
    filter: &'a Filter,
}

/// A column of the filtered histogram.
type Column = [f64; WIDE];

impl Kernel for Columns<'_> {
    type Out = Vec<Column>;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        const EIGHT: usize = 8;
        let mut out = vec![[0f64; WIDE]; self.columns.len()];
        for (group, to) in out.chunks_mut(EIGHT).enumerate() {
            let first = self.columns.start + group * EIGHT;
            for m in 0..WIDE {
                let mut sum = [0f64; EIGHT];
                for k in m.saturating_sub(TERMS - 1)..(m + 1).min(BINS) {
                    let g = self.filter[m - k];
                    let Some(row) = &self.rows[k] else { continue };
                    if let Some(from) = row[first..].first_chunk::<EIGHT>() {
                        for l in 0..EIGHT {
                            sum[l] += from[l] * g;
                        }
                    } else {
                        for (s, v) in sum.iter_mut().zip(&row[first..]) {
                            *s += v * g;
                        }
                    }
                }
                for (column, s) in to.iter_mut().zip(sum) {
                    column[m] = s + f64::from(f32::EPSILON);
                }
            }
        }
        out
    }
}

/// Some columns' bins divided by the total, with `v log2 v` of each.
struct Entropies<'a> {
    columns: &'a mut [Column],
    total: f64,
    log2: Log2,
}

impl Kernel for Entropies<'_> {
    type Out = Vec<Column>;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        let mut out = Vec::with_capacity(self.columns.len());
        for column in self.columns {
            for v in column.iter_mut() {
                *v /= self.total;
            }
            out.push(each(|m| column[m] * (self.log2)(column[m])));
        }
        out
    }
}

/// What [`Measure::cost`] gives: the cost, and the samples inside the moving volume.
#[derive(Clone, Copy, Debug)]
pub struct Cost {
    pub cost: f64,
    pub hits: usize,
}

impl Measure<'_> {
    /// The cost of a registration.
    pub fn cost(&self, points: &Points, way: Way) -> Cost {
        let threads = self.threads.min(CHUNKS);
        if threads > 1
            && let Ok(cost) = larmorx_core::parallel::with_threads(threads, || {
                self.measured(points, way, threads)
            })
        {
            return cost;
        }
        self.measured(points, way, 1)
    }

    fn measured(&self, points: &Points, way: Way, threads: usize) -> Cost {
        let one = |to: &mut Histogram, chunk: &Chunk| {
            let hits = wide::run(Samples {
                chunk,
                moving: self.moving,
                way,
                to,
            });
            Part {
                blocks: to.take(),
                hits,
            }
        };
        let parts: Vec<Part> = if threads > 1 {
            let chunks = points.chunks.par_iter().with_max_len(1);
            chunks.map_init(Histogram::new, one).collect()
        } else {
            let mut to = Histogram::new();
            points.chunks.iter().map(|c| one(&mut to, c)).collect()
        };
        let hits = parts.iter().map(|p| p.hits).sum();
        // the rows, then the columns, some for each thread
        let share = |n: usize| {
            let each = n.div_ceil(threads).next_multiple_of(8);
            (0..n.div_ceil(each)).map(move |k| k * each..((k + 1) * each).min(n))
        };
        let rows = |rows| {
            wide::run(Rows {
                parts: &parts,
                rows,
                filter: &self.filters[0],
            })
        };
        let rows: Vec<_> = in_parts(threads, share(BINS).collect(), rows);
        let columns = |columns| {
            wide::run(Columns {
                rows: &rows,
                columns,
                filter: &self.filters[1],
            })
        };
        let mut columns: Vec<Column> = in_parts(threads, share(WIDE).collect(), columns);
        let mut total = 0.0;
        for v in columns.iter().flatten() {
            total += v;
        }
        let count = columns.len().div_ceil(threads);
        let terms = |columns: &mut [Column]| {
            wide::run(Entropies {
                columns,
                total,
                log2: self.log2,
            })
        };
        let terms: Vec<Column> = in_parts(threads, columns.chunks_mut(count).collect(), terms);
        // (three sums of their own order, side by side)
        let (mut joint, mut of_rows, mut of_columns) = (0.0, [0f64; WIDE], [0f64; WIDE]);
        for ((column, terms), to) in columns.iter().zip(&terms).zip(&mut of_columns) {
            let mut sum = 0.0;
            for (v, t) in column.iter().zip(terms) {
                joint += t;
                sum += v;
            }
            *to = sum;
            of_rows.iter_mut().zip(column).for_each(|(a, b)| *a += b);
        }
        let entropy = |of: &[f64]| of.iter().fold(0.0, |sum, &v| sum + v * (self.log2)(v));
        let cost = -(entropy(&of_rows) + entropy(&of_columns)) / (joint + f64::from(f32::EPSILON));
        Cost { cost, hits }
    }
}

/// `f` of each part, on threads when there are several, the results after each other.
fn in_parts<I: Send, T: Send>(
    threads: usize,
    parts: Vec<I>,
    f: impl Fn(I) -> Vec<T> + Sync,
) -> Vec<T> {
    if threads > 1 {
        let all: Vec<Vec<T>> = parts.into_par_iter().with_max_len(1).map(&f).collect();
        all.into_iter().flatten().collect()
    } else {
        parts.into_iter().flat_map(f).collect()
    }
}
