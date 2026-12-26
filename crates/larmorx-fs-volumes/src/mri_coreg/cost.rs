// SPDX-License-Identifier: Apache-2.0
//! The cost of a registration (`specs/mri_coreg.md` §6): the normalized mutual information of the two
//! volumes' bytes, from their joint histogram ([`super::samples`]), smoothed.
//!
//! The order of the sums decides the bits: a row's filter, a bin's total and the entropies add in the
//! order of their index. So several outputs of a filter are made side by side, each with its own sum, the
//! logarithms are taken many at a time, and the three long sums run beside each other. What an evaluation
//! needs of memory is kept for the next one.

use std::sync::Mutex;

use larmorx_core::math::{log2_glibc_in_place, log2_in_place};
use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use super::samples::{BINS, BLOCK, CHUNKS, Histogram, Moving, Part, Points, Way};

/// The filter's terms, and the bins after it.
pub const TERMS: usize = 29;
const WIDE: usize = BINS + TERMS - 1;

/// The filter along an axis of the histogram: a Gaussian whose terms' sum is 1.
pub type Filter = [f64; TERMS];

/// A row or a column of the histogram after its filter.
type Line = [f64; WIDE];

/// A cost's settings that stay, and its memory.
pub struct Measure<'a> {
    moving: &'a Moving,
    filters: [Filter; 2],
    /// The C library's logarithm.
    glibc: bool,
    threads: usize,
    histograms: Mutex<Vec<Histogram>>,
    parts: Vec<Part>,
    /// The filtered rows (0 where nothing fell), then the columns, and `v log2 v` of these.
    rows: Vec<(Line, bool)>,
    columns: Vec<Line>,
    terms: Vec<Line>,
}

/// The filter's outputs made side by side: several vectors, each with its own sum on the way.
const SIDE: usize = 32;

/// Some rows of the histogram, the chunks' parts added, each filtered along its bins.
struct Rows<'a> {
    parts: &'a [Part],
    first: usize,
    filter: &'a Filter,
    to: &'a mut [(Line, bool)],
}

impl Kernel for Rows<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const PAD: usize = TERMS - 1;
        const BLOCKS: usize = BINS / BLOCK;
        // where each part's blocks of the next row begin
        let mut at = [0; CHUNKS];
        let start = (self.first * BLOCKS) as u32;
        for (at, part) in at.iter_mut().zip(self.parts) {
            *at = part.blocks.partition_point(|b| b.0 < start);
        }
        for (r, (to, full)) in (self.first..).zip(self.to) {
            // (zeros on both sides add nothing)
            let mut row = [0f64; BINS + 2 * PAD + SIDE];
            *full = false;
            for (at, part) in at.iter_mut().zip(self.parts) {
                while let Some((block, v)) = part.blocks.get(*at) {
                    let (of, block) = (*block as usize / BLOCKS, *block as usize % BLOCKS);
                    if of != r {
                        break;
                    }
                    let bins = &mut row[PAD + block * BLOCK..][..BLOCK];
                    for l in 0..BLOCK {
                        bins[l] += v[l];
                    }
                    *full = true;
                    *at += 1;
                }
            }
            if !*full {
                continue;
            }
            for (k, to) in to.chunks_mut(SIDE).enumerate() {
                let mut sum = [0f64; SIDE];
                for t in (0..TERMS).rev() {
                    let g = self.filter[t];
                    if let Some(from) = row[SIDE * k + PAD - t..].first_chunk::<SIDE>() {
                        for l in 0..SIDE {
                            sum[l] += from[l] * g;
                        }
                    }
                }
                to.copy_from_slice(&sum[..to.len()]);
            }
        }
    }
}

/// Some columns of the histogram, filtered along the other bins, each with `FLT_EPSILON` added.
struct Columns<'a> {
    rows: &'a [(Line, bool)],
    first: usize,
    filter: &'a Filter,
    to: &'a mut [Line],
}

impl Kernel for Columns<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (group, to) in self.to.chunks_mut(SIDE).enumerate() {
            let first = self.first + group * SIDE;
            // the rows' pieces under these columns, one after the other
            let mut piece = [[0f64; SIDE]; BINS];
            for (to, (row, full)) in piece.iter_mut().zip(self.rows) {
                if *full {
                    let n = SIDE.min(WIDE - first);
                    to[..n].copy_from_slice(&row[first..first + n]);
                }
            }
            for m in 0..WIDE {
                let mut sum = [0f64; SIDE];
                let from = m.saturating_sub(TERMS - 1);
                for (k, row) in piece[from..(m + 1).min(BINS)].iter().enumerate() {
                    let g = self.filter[m - from - k];
                    for l in 0..SIDE {
                        sum[l] += row[l] * g;
                    }
                }
                for (column, s) in to.iter_mut().zip(&sum) {
                    column[m] = s + f64::from(f32::EPSILON);
                }
            }
        }
    }
}

/// What [`Measure::cost`] gives: the cost, and the samples inside the moving volume.
#[derive(Clone, Copy, Debug)]
pub struct Cost {
    pub cost: f64,
    pub hits: usize,
}

/// The histograms the threads take and give back.
type Spare<'a> = &'a Mutex<Vec<Histogram>>;

fn borrowed(spare: Spare) -> Histogram {
    let kept = spare.lock().ok().and_then(|mut all| all.pop());
    kept.unwrap_or_else(Histogram::new)
}

fn returned(spare: Spare, histogram: Histogram) {
    if let Ok(mut all) = spare.lock() {
        all.push(histogram);
    }
}

/// `f` of each job, on the threads of the pool when there are several.
fn each<J: Send>(threads: usize, jobs: impl Iterator<Item = J>, f: impl Fn(J) + Sync) {
    if threads > 1 {
        let jobs: Vec<J> = jobs.collect();
        jobs.into_par_iter().with_max_len(1).for_each(&f);
    } else {
        jobs.for_each(f);
    }
}

impl<'a> Measure<'a> {
    pub fn new(moving: &'a Moving, filters: [Filter; 2], glibc: bool, threads: usize) -> Self {
        let zeros = |n: usize| vec![[0f64; WIDE]; n];
        Measure {
            moving,
            filters,
            glibc,
            threads: threads.clamp(1, CHUNKS),
            histograms: Mutex::default(),
            parts: std::iter::repeat_with(Part::default).take(CHUNKS).collect(),
            rows: vec![([0.0; WIDE], false); BINS],
            columns: zeros(WIDE),
            terms: zeros(WIDE),
        }
    }

    /// The cost of a registration.
    pub fn cost(&mut self, points: &Points, way: Way) -> Cost {
        let threads = self.threads;
        if threads > 1 {
            let work = || self.measured(points, way, threads);
            if let Ok(cost) = larmorx_core::parallel::with_threads(threads, work) {
                return cost;
            }
        }
        self.measured(points, way, 1)
    }

    fn logarithms(&self, v: &mut [f64]) {
        if self.glibc {
            log2_glibc_in_place(v);
        } else {
            log2_in_place(v);
        }
    }

    fn measured(&mut self, points: &Points, way: Way, threads: usize) -> Cost {
        let mut parts = std::mem::take(&mut self.parts);
        let (moving, spare) = (self.moving, &self.histograms);
        each(threads, parts.iter_mut().enumerate(), |(k, part)| {
            let mut histogram = borrowed(spare);
            histogram.count(points, k, moving, way, part);
            returned(spare, histogram);
        });
        let hits = parts.iter().map(|p| p.hits).sum();
        let share = |n: usize| n.div_ceil(threads).next_multiple_of(8);
        let n = share(BINS);
        each(threads, self.rows.chunks_mut(n).enumerate(), |(k, to)| {
            wide::run(Rows {
                parts: &parts,
                first: k * n,
                filter: &self.filters[0],
                to,
            });
        });
        self.parts = parts;
        let n = share(WIDE);
        let mut columns = std::mem::take(&mut self.columns);
        each(threads, columns.chunks_mut(n).enumerate(), |(k, to)| {
            wide::run(Columns {
                rows: &self.rows,
                first: k * n,
                filter: &self.filters[1],
                to,
            });
        });
        let mut total = 0.0;
        for v in columns.iter().flatten() {
            total += v;
        }
        let mut terms = std::mem::take(&mut self.terms);
        let both = columns.chunks_mut(n).zip(terms.chunks_mut(n));
        each(threads, both, |(columns, terms)| {
            for (column, terms) in columns.iter_mut().zip(terms) {
                column.iter_mut().for_each(|v| *v /= total);
                terms.copy_from_slice(column);
                self.logarithms(terms);
                terms.iter_mut().zip(column).for_each(|(t, v)| *t *= *v);
            }
        });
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
        (self.columns, self.terms) = (columns, terms);
        let entropy = |of: &Line| {
            let mut logarithms = *of;
            self.logarithms(&mut logarithms);
            of.iter()
                .zip(&logarithms)
                .fold(0.0, |sum, (v, l)| sum + v * l)
        };
        let cost = -(entropy(&of_rows) + entropy(&of_columns)) / (joint + f64::from(f32::EPSILON));
        Cost { cost, hits }
    }
}

#[cfg(test)]
mod tests {
    use super::super::samples::Reference;
    use super::*;
    use larmorx_core::wide::{Width, limit, widths};

    /// A smooth head of bytes in a volume, columns fastest.
    fn head(size: [usize; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        for z in 0..size[2] {
            for y in 0..size[1] {
                for x in 0..size[0] {
                    let at = [x, y, z];
                    let r: f64 = (0..3)
                        .map(|k| (2.4 * at[k] as f64 / size[k] as f64 - 1.2).powi(2))
                        .sum();
                    let more = ((x * 7 + y * 3 + z) % 11) as f64;
                    out.push(if r < 1.0 {
                        (240.0 - 150.0 * r + more) as u8
                    } else {
                        0
                    });
                }
            }
        }
        out
    }

    const ROWS: [[f64; 4]; 3] = [
        [0.31987, -0.00854, -0.00289, -8.67298],
        [-0.00267, -0.18773, 0.25913, 28.06096],
        [-0.00673, -0.20235, -0.14666, 59.17636],
    ];

    /// The cost as its text says it, one operation after the other.
    fn plain(
        reference: &Reference,
        moving: &[u8],
        size: [usize; 3],
        sep: usize,
        way: Way,
        filter: &Filter,
    ) -> Cost {
        let [w, h, d] = reference.size;
        let trilinear = |bytes: &[u8], size: [usize; 3], at: [f64; 3]| {
            let low = at.map(f64::floor);
            let mut sum = 0.0;
            for t in 0..8 {
                let (mut weight, mut place) = (1.0, 0);
                let mut stride = 1;
                for k in 0..3 {
                    let up = t >> (2 - k) & 1 == 1;
                    let more = at[k] - low[k];
                    weight *= if up { more } else { 1.0 - more };
                    let v = if up { at[k].ceil() } else { low[k] };
                    place += v as usize * stride;
                    stride *= size[k];
                }
                sum += weight * f64::from(bytes[place]);
            }
            sum
        };
        let mut all = vec![[0f64; BINS]; BINS];
        let mut hits = 0;
        let steps = w.div_ceil(sep).div_ceil(CHUNKS) * sep;
        for from in (0..w).step_by(steps) {
            let mut one = vec![[0f64; BINS]; BINS];
            for c in (from..(from + steps).min(w)).step_by(sep) {
                for r in (0..h).step_by(sep) {
                    for s in (0..d).step_by(sep) {
                        let at = [c, r, s].map(|v| v as f64);
                        let to = way
                            .rows
                            .map(|m| m[0] * at[0] + m[1] * at[1] + m[2] * at[2] + m[3]);
                        let inside = (0..3).all(|k| to[k] >= 0.0 && to[k] <= (size[k] - 1) as f64);
                        hits += usize::from(inside);
                        if !inside && !way.outside {
                            continue;
                        }
                        let v = if inside {
                            trilinear(moving, size, to)
                        } else {
                            0.0
                        };
                        let j = (trilinear(&reference.bytes, reference.size, at) + 0.5) as usize;
                        let i = v as usize;
                        one[i][j] += 1.0 - (v - i as f64);
                        if i < 255 {
                            one[i + 1][j] += v - i as f64;
                        }
                    }
                }
            }
            for (a, b) in all.iter_mut().flatten().zip(one.iter().flatten()) {
                *a += b;
            }
        }
        let filtered = |v: &[f64]| -> Vec<f64> {
            let one = |n: usize| {
                let from = n.saturating_sub(TERMS - 1)..=n.min(BINS - 1);
                from.fold(0.0, |sum, k| sum + v[k] * filter[n - k])
            };
            (0..WIDE).map(one).collect()
        };
        let rows: Vec<Vec<f64>> = all.iter().map(|r| filtered(r)).collect();
        let mut h: Vec<Vec<f64>> = (0..WIDE)
            .map(|c| filtered(&rows.iter().map(|r| r[c]).collect::<Vec<_>>()))
            .collect();
        h.iter_mut()
            .flatten()
            .for_each(|v| *v += f64::from(f32::EPSILON));
        let total = h.iter().flatten().fold(0.0, |a, b| a + b);
        h.iter_mut().flatten().for_each(|v| *v /= total);
        let log2 = larmorx_core::math::log2;
        let entropy = |v: &mut dyn Iterator<Item = f64>| v.fold(0.0, |sum, v| sum + v * log2(v));
        let joint = entropy(&mut h.iter().flatten().copied());
        let columns = entropy(&mut h.iter().map(|c| c.iter().fold(0.0, |a, b| a + b)));
        let rows = entropy(&mut (0..WIDE).map(|r| h.iter().fold(0.0, |a, c| a + c[r])));
        let cost = -(rows + columns) / (joint + f64::from(f32::EPSILON));
        Cost { cost, hits }
    }

    fn filter() -> Filter {
        let g: Filter = std::array::from_fn(|k| 1.0 / (1.0 + (k as f64 - 14.0).powi(2)));
        let sum: f64 = g.iter().sum();
        g.map(|v| v / sum)
    }

    #[test]
    fn the_cost_is_that_of_one_sum_after_the_other() {
        let (size, full) = ([20, 17, 9], [37, 40, 45]);
        let bytes = head(size);
        let moving = Moving::new(&bytes, size, 2);
        let reference = Reference {
            bytes: head(full),
            size: full,
        };
        let turned = [
            [0.6, 0.02, -0.03, -1.5],
            [-0.01, -0.02, 0.5, -0.7],
            [0.03, -0.24, 0.01, 8.6],
        ];
        for sep in [1, 2, 3, 4, 7] {
            for outside in [false, true] {
                let way = Way {
                    rows: turned,
                    outside,
                };
                let right = plain(&reference, &bytes, size, sep, way, &filter());
                assert!(right.hits > 0);
                for threads in [1, 3] {
                    let points = Points::new(&reference, sep, None, threads);
                    let mut measure = Measure::new(&moving, [filter(); 2], false, threads);
                    for width in widths() {
                        limit(width);
                        // (twice: the memory of the first is used again)
                        for _ in 0..2 {
                            let got = measure.cost(&points, way);
                            let what = (sep, outside, threads, width);
                            assert_eq!(got.hits, right.hits, "{what:?}");
                            assert_eq!(got.cost.to_bits(), right.cost.to_bits(), "{what:?}");
                        }
                    }
                    limit(Width::Avx512);
                }
            }
        }
    }

    #[test]
    #[ignore = "a timing"]
    fn speed() {
        let (size, full) = ([64, 64, 34], [256; 3]);
        // (a scan has noise around the head, a masked reference its dither)
        let mut bytes = head(size);
        let noise = bytes.iter_mut().enumerate().filter(|(_, v)| **v == 0);
        noise.for_each(|(k, v)| *v = (k * 7919 % 13 / 3) as u8);
        let moving = Moving::new(&bytes, size, 1);
        let mut bytes = head(full);
        let none = bytes.iter_mut().enumerate().filter(|(_, v)| **v == 0);
        none.for_each(|(k, v)| *v = (k * 7919 % 13 % 2) as u8);
        let reference = Reference { bytes, size: full };
        let points = Points::new(&reference, 4, None, 1);
        for (threads, outside) in [(1, false), (1, true), (4, false)] {
            let way = Way {
                rows: ROWS,
                outside,
            };
            let mut measure = Measure::new(&moving, [filter(); 2], true, threads);
            let mut least = [f64::MAX; 2];
            for _ in 0..100 {
                let start = std::time::Instant::now();
                std::hint::black_box(measure.cost(&points, way));
                least[0] = least[0].min(start.elapsed().as_secs_f64() * 1e6);
                let start = std::time::Instant::now();
                let mut histogram = borrowed(&measure.histograms);
                for (k, part) in measure.parts.iter_mut().enumerate() {
                    histogram.count(&points, k, &moving, way, part);
                }
                returned(&measure.histograms, histogram);
                least[1] = least[1].min(start.elapsed().as_secs_f64() * 1e6);
            }
            eprintln!(
                "a cost {:.0} us on {threads} threads (outside: {outside}), its samples {:.0} us on one",
                least[0], least[1]
            );
        }
    }
}
