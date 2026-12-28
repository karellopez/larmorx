// SPDX-License-Identifier: Apache-2.0
//! A vector per vertex averaged over the first ring, pass after pass (§18, §104.1): what the surface programs do most, up to
//! 16,384 passes a step.
//!
//! **How it is made fast.** The vertices are numbered along a curve in space, in blocks of [`BLOCK`], and inside a block by the
//! number of their neighbours ([`Arrangement`]): neighbours lie together in memory, and every inner loop has a length the
//! compiler knows, so the processor never guesses the end of a list wrongly. On several threads each block is a tile for a few passes: it
//! takes a copy of its vertices and of the rings around them, does the passes by itself, each over one ring less, and gives back its own
//! vertices; many passes go ring by ring ([`levels`]), where nothing is computed twice. The sums run over each vertex's neighbours in
//! FreeSurfer's order, so the numbers are FreeSurfer's, for every numbering and every count of threads.

use larmorx_core::wide::{self, Kernel};

mod levels;

use levels::Levels;

use crate::mesh::{Mesh, Order};
use crate::real::{Exact, Real};
use crate::shape::{Four, Shape};
use crate::threads::each;

/// The vertices of a block.
pub const BLOCK: usize = 4096;
/// The passes a tile does by itself.
const DEEP: usize = 8;
/// The averages from which on several threads put the values in another order for them ([`levels`]), and the vertices up to which they are not
/// worth it.
const LONG: usize = 12;
const SMALL: usize = 8192;

/// Consecutive vertices with the same number of neighbours: the first, how many, the neighbours of each, where their lists
/// begin.
#[derive(Clone, Copy, Debug)]
struct Run {
    first: u32,
    count: u32,
    near: u32,
    at: u32,
}

/// A block's vertices and the rings around them, with places of their own.
#[derive(Debug)]
struct Tile {
    /// The vertices: the block's own, then ring after ring.
    all: Vec<u32>,
    /// The runs of the own vertices, of the first ring, ...
    runs: Vec<Vec<Run>>,
    near: Vec<u16>,
    /// The vertices up to each ring: the own ones, with the first ring, ...
    ends: Vec<usize>,
}

/// A mesh's vertices arranged for passes over their neighbours.
#[derive(Debug)]
pub struct Arrangement {
    /// The vertex at each place.
    pub order: Order,
    runs: Vec<Run>,
    near: Vec<u32>,
    tiles: std::sync::OnceLock<Vec<Tile>>,
    levels: std::sync::OnceLock<Option<Levels>>,
}

/// The place of a neighbour, of either width.
trait Place: Copy + Send + Sync {
    fn index(self) -> usize;
}

impl Place for u16 {
    #[inline(always)]
    fn index(self) -> usize {
        self.into()
    }
}

impl Place for u32 {
    #[inline(always)]
    fn index(self) -> usize {
        self as usize
    }
}

/// How a vertex's sum becomes its new value.
trait Mean: Copy + Send + Sync {
    /// The sum of a vertex and `near` neighbours made their mean, by the number the pass was given for it.
    fn mean(sum: Four, near: usize) -> Four;
}

/// Times the reciprocal of the count (§104.1).
#[derive(Clone, Copy)]
struct Reciprocal;

/// Divided by the count (§18).
#[derive(Clone, Copy)]
struct Divided;

impl Mean for Reciprocal {
    #[inline(always)]
    fn mean(sum: Four, near: usize) -> Four {
        let by = 1.0 / (near + 1) as f32;
        sum.map(|c| c * by)
    }
}

impl Mean for Divided {
    #[inline(always)]
    fn mean(sum: Four, near: usize) -> Four {
        let by = (near + 1) as f32;
        sum.map(|c| c / by)
    }
}

/// A run of vertices of `N` neighbours.
#[inline(always)]
fn run_of<const N: usize, P: Place, M: Mean>(
    near: &[P],
    own: &[Four],
    from: &[Four],
    to: &mut [Four],
) {
    for ((near, own), to) in near.as_chunks::<N>().0.iter().zip(own).zip(to) {
        let mut s = *own;
        for &w in near {
            let q = &from[w.index()];
            s = std::array::from_fn(|k| s[k] + q[k]);
        }
        *to = M::mean(s, N);
    }
}

/// One pass over some runs: from `from` into `to`, whose first vertex is `base`.
#[inline(always)]
fn pass<P: Place, M: Mean>(runs: &[Run], near: &[P], from: &[Four], base: usize, to: &mut [Four]) {
    for r in runs {
        let (first, count, n) = (r.first as usize, r.count as usize, r.near as usize);
        let near = &near[r.at as usize..][..n * count];
        let own = &from[first..][..count];
        let to = &mut to[first - base..][..count];
        match n {
            0 => to.copy_from_slice(own),
            3 => run_of::<3, P, M>(near, own, from, to),
            4 => run_of::<4, P, M>(near, own, from, to),
            5 => run_of::<5, P, M>(near, own, from, to),
            6 => run_of::<6, P, M>(near, own, from, to),
            7 => run_of::<7, P, M>(near, own, from, to),
            8 => run_of::<8, P, M>(near, own, from, to),
            9 => run_of::<9, P, M>(near, own, from, to),
            _ => {
                for ((near, own), to) in near.chunks_exact(n).zip(own).zip(to) {
                    let mut s = *own;
                    for &w in near {
                        let q = &from[w.index()];
                        s = std::array::from_fn(|k| s[k] + q[k]);
                    }
                    *to = M::mean(s, n);
                }
            }
        }
    }
}

/// Passes over the whole surface on one thread.
struct Whole<'a, M> {
    a: &'a Arrangement,
    values: &'a mut Vec<Four>,
    work: &'a mut Vec<Four>,
    passes: usize,
    mean: std::marker::PhantomData<M>,
}

impl<M: Mean> Kernel for Whole<'_, M> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for _ in 0..self.passes {
            pass::<u32, M>(&self.a.runs, &self.a.near, self.values, 0, self.work);
            std::mem::swap(self.values, self.work);
        }
    }
}

/// A tile's passes: the values taken from the whole surface's, the block's own given back.
struct InTile<'a, M> {
    tile: &'a Tile,
    from: &'a [Four],
    to: &'a mut [Four],
    passes: usize,
    mean: std::marker::PhantomData<M>,
}

impl<M: Mean> Kernel for InTile<'_, M> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let mut a: Vec<Four> = self
            .tile
            .all
            .iter()
            .map(|&v| self.from[v as usize])
            .collect();
        let mut b = a.clone();
        for done in 0..self.passes {
            for runs in &self.tile.runs[..self.passes - done] {
                pass::<u16, M>(runs, &self.tile.near, &a, 0, &mut b);
            }
            std::mem::swap(&mut a, &mut b);
        }
        self.to.copy_from_slice(&a[..self.to.len()]);
    }
}

/// The place of a position along Morton's curve through a cube of 1,024 steps a side.
fn along_curve(p: [f32; 3], low: [f32; 3], side: f32) -> u32 {
    let spread = |c: u32| (0..10).fold(0, |r, i| r | (c >> i & 1) << (3 * i));
    let step = |k: usize| (((p[k] - low[k]) / side * 1023.0) as u32).min(1023);
    spread(step(0)) | spread(step(1)) << 1 | spread(step(2)) << 2
}

/// The runs of the vertices `list` names from place `first` on.
fn runs_of(list: &[u32], first: usize, at: &mut u32, near: impl Fn(u32) -> usize) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut i = 0;
    for part in list.chunk_by(|a, b| near(*a) == near(*b)) {
        let n = near(part[0]);
        runs.push(Run {
            first: (first + i) as u32,
            count: part.len() as u32,
            near: n as u32,
            at: *at,
        });
        *at += (n * part.len()) as u32;
        i += part.len();
    }
    runs
}

impl Arrangement {
    /// The vertices of a mesh at the positions `at` along a curve, each block by its vertices' numbers of neighbours.
    pub fn new(mesh: &Mesh, at: &[Four]) -> Arrangement {
        let near = mesh.neighbours();
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in at {
            for k in 0..3 {
                if p[k].is_finite() {
                    low[k] = low[k].min(p[k]);
                    high[k] = high[k].max(p[k]);
                }
            }
        }
        let side = (0..3).map(|k| high[k] - low[k]).fold(0.0, f32::max);
        let mut list: Vec<(u32, u32)> = at
            .iter()
            .enumerate()
            .map(|(v, p)| (along_curve([p[0], p[1], p[2]], low, side), v as u32))
            .collect();
        list.sort_unstable();
        let mut list: Vec<u32> = list.into_iter().map(|(_, v)| v).collect();
        let many = |v: u32| near.of(v as usize).len();
        let (mut runs, mut place) = (Vec::new(), 0);
        for (b, block) in list.chunks_mut(BLOCK).enumerate() {
            block.sort_by_key(|&v| many(v));
            runs.extend(runs_of(block, b * BLOCK, &mut place, many));
        }
        let order = Order::new(list);
        let mut items = Vec::with_capacity(near.items().len());
        for &v in order.old_of() {
            items.extend(
                near.of(v as usize)
                    .iter()
                    .map(|&w| order.new_of()[w as usize]),
            );
        }
        Arrangement {
            order,
            runs,
            near: items,
            tiles: std::sync::OnceLock::new(),
            levels: std::sync::OnceLock::new(),
        }
    }

    /// Each place's neighbours: where its list begins in one flat list of places; the end of the last one closes it.
    pub(crate) fn lists(&self) -> (Vec<u32>, &[u32]) {
        let n = self.order.old_of().len();
        let mut start = vec![0u32; n + 1];
        for r in &self.runs {
            for i in 0..r.count {
                start[(r.first + i) as usize] = r.at + i * r.near;
            }
        }
        start[n] = self.near.len() as u32;
        (start, &self.near)
    }

    /// The vertices ring by ring, made when several threads first want many averages; none for a surface whose values all lie near one
    /// processor, or whose rings are too large. (One thread is as fast over the whole surface: the passes are bound by their additions.)
    fn levels(&self) -> Option<&Levels> {
        let n = self.order.old_of().len();
        let made = self.levels.get_or_init(|| {
            let (start, near) = (n > SMALL).then(|| self.lists())?;
            Levels::new(n, |v| {
                &near[start[v as usize] as usize..start[v as usize + 1] as usize]
            })
        });
        made.as_ref()
    }

    /// The tiles, made when several threads first want them.
    fn tiles(&self) -> &[Tile] {
        self.tiles.get_or_init(|| {
            let n = self.order.old_of().len();
            let (start, _) = self.lists();
            let list =
                |v: u32| &self.near[start[v as usize] as usize..start[v as usize + 1] as usize];
            let mut place = vec![u32::MAX; n];
            (0..n)
                .step_by(BLOCK)
                .map(|first| {
                    let own = first as u32..(first + BLOCK).min(n) as u32;
                    let mut all: Vec<u32> = own.collect();
                    for (i, &v) in all.iter().enumerate() {
                        place[v as usize] = i as u32;
                    }
                    let mut ends = vec![0, all.len()];
                    for _ in 0..DEEP {
                        let mut ring = Vec::new();
                        for &v in &all[ends[ends.len() - 2]..] {
                            for &w in list(v) {
                                if place[w as usize] == u32::MAX {
                                    place[w as usize] = 0;
                                    ring.push(w);
                                }
                            }
                        }
                        ring.sort_by_key(|&v| list(v).len());
                        for w in ring {
                            place[w as usize] = all.len() as u32;
                            all.push(w);
                        }
                        ends.push(all.len());
                    }
                    let (mut near, mut runs, mut at) = (Vec::new(), Vec::new(), 0);
                    for e in ends.windows(2).take(DEEP) {
                        let part = &all[e[0]..e[1]];
                        runs.push(runs_of(part, e[0], &mut at, |v| list(v).len()));
                        for &v in part {
                            near.extend(list(v).iter().map(|&w| place[w as usize] as u16));
                        }
                    }
                    for &v in &all {
                        place[v as usize] = u32::MAX;
                    }
                    // (a block and eight rings around it: some ten thousand vertices)
                    let small = all.len() <= usize::from(u16::MAX);
                    Tile {
                        ends: ends[1..].to_vec(),
                        all: if small { all } else { Vec::new() },
                        runs,
                        near,
                    }
                })
                .collect()
        })
    }

    /// `passes` averages of a vector per vertex over the first ring (`MRISaverageGradients`, §104.1), in this arrangement's order; every
    /// number is one.
    pub fn average(&self, values: &mut Vec<Four>, passes: usize, threads: usize) {
        self.smooth::<Reciprocal>(values, passes, threads);
    }

    /// `passes` means over the first ring of values in this arrangement's order.
    fn smooth<M: Mean>(&self, values: &mut Vec<Four>, passes: usize, threads: usize) {
        if threads > 1
            && passes >= LONG
            && let Some(levels) = self.levels()
        {
            levels.average::<M>(values, passes, threads);
            return;
        }
        let mut work = vec![[0f32; 4]; values.len()];
        let tiled = threads > 1 && self.tiles().iter().all(|t| !t.all.is_empty());
        if !tiled {
            wide::run(Whole::<M> {
                a: self,
                values,
                work: &mut work,
                passes,
                mean: std::marker::PhantomData,
            });
            return;
        }
        let mut left = passes;
        while left > 0 {
            let passes = left.min(DEEP);
            left -= passes;
            let from = &values[..];
            let jobs = self
                .tiles()
                .iter()
                .zip(work.chunks_mut(BLOCK))
                .map(|(tile, to)| InTile::<M> {
                    tile,
                    from,
                    to,
                    passes,
                    mean: std::marker::PhantomData,
                })
                .collect();
            each(threads, jobs, wide::run);
            std::mem::swap(values, &mut work);
        }
    }
}

/// Many averages at once, as a sum of few: `W^k`, `W` one average, is a sum of Chebyshev polynomials of `W`, whose weights are the binomial
/// numbers and fall off beyond the root of `k`. `W` is a mean with weights that a change of measure makes symmetric, so its eigenvalues lie
/// between -1 and 1, where every one of these polynomials does too: leaving out the terms whose weights together are [`LEFT_OUT`] changes no
/// value by more than that part of the largest. For 1,024 averages 156 passes are left.
///
/// For an even `k` the polynomials are those of `S = 2 W² - 1`: `t(i + 1) = 2 S t(i) - t(i - 1)`, two passes each.
#[derive(Clone, Debug)]
struct Terms {
    weight: Vec<f32>,
}

/// The weight of the terms left out.
const LEFT_OUT: f64 = 1e-7;
/// The averages from which the sum is shorter than the averages themselves.
const MANY: usize = 100;

impl Terms {
    /// Of an even number of averages.
    fn new(passes: usize) -> Terms {
        // C(k, k/2 - i) / 2^k, from the middle outwards, relative to the middle one
        let half = (passes / 2) as f64;
        let mut weight = vec![1.0];
        let mut last = 1.0;
        for i in 0..passes / 2 {
            last *= (half - i as f64) / (half + i as f64 + 1.0);
            weight.push(2.0 * last);
        }
        let whole: f64 = weight.iter().sum();
        let mut kept = 0.0;
        let many = weight.iter().take_while(|&&w| {
            kept += w;
            kept - w < whole * (1.0 - LEFT_OUT)
        });
        let many = many.count();
        weight.truncate(many);
        let whole: f64 = weight.iter().sum();
        Terms {
            weight: weight.iter().map(|w| (w / whole) as f32).collect(),
        }
    }
}

/// The sum's vectors at a place: the last two polynomials of the values, and the sum so far.
#[derive(Default)]
struct Sums {
    now: Vec<Four>,
    before: Vec<Four>,
    sum: Vec<Four>,
    half: Vec<Four>,
    twice: Vec<Four>,
}

/// The next polynomial from two averages of the last one, and its part of the sum.
#[inline(always)]
fn next(
    first: bool,
    weight: f32,
    twice: &[Four],
    now: &[Four],
    before: &mut [Four],
    sum: &mut [Four],
) {
    let (a, b, c) = if first {
        (2.0, 1.0, 0.0)
    } else {
        (4.0, 2.0, 1.0)
    };
    for (((w, n), o), s) in twice.iter().zip(now).zip(before).zip(sum) {
        for k in 0..4 {
            let t = a * w[k] - b * n[k] - c * o[k];
            o[k] = t;
            s[k] += weight * t;
        }
    }
}

/// The sum over the whole surface on one thread.
struct WholeSum<'a> {
    a: &'a Arrangement,
    s: &'a mut Sums,
    terms: &'a Terms,
}

impl Kernel for WholeSum<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let (a, s) = (self.a, self.s);
        for (i, &w) in self.terms.weight.iter().enumerate().skip(1) {
            pass::<u32, Reciprocal>(&a.runs, &a.near, &s.now, 0, &mut s.half);
            pass::<u32, Reciprocal>(&a.runs, &a.near, &s.half, 0, &mut s.twice);
            next(i == 1, w, &s.twice, &s.now, &mut s.before, &mut s.sum);
            std::mem::swap(&mut s.now, &mut s.before);
        }
    }
}

/// Some terms of the sum in a tile: the last two polynomials taken with the rings around, the block's own given back.
struct TileSum<'a> {
    tile: &'a Tile,
    now: &'a [Four],
    before: &'a [Four],
    to: [&'a mut [Four]; 3],
    weights: &'a [f32],
    first: bool,
}

impl Kernel for TileSum<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [now_to, before_to, sum] = self.to;
        let own = sum.len();
        let take = |from: &[Four]| -> Vec<Four> {
            self.tile.all.iter().map(|&v| from[v as usize]).collect()
        };
        let (mut now, mut before) = (take(self.now), take(self.before));
        let mut half = vec![[0f32; 4]; now.len()];
        let mut twice = half.clone();
        let mut left = 2 * self.weights.len();
        for (i, &w) in self.weights.iter().enumerate() {
            for runs in &self.tile.runs[..left] {
                pass::<u16, Reciprocal>(runs, &self.tile.near, &now, 0, &mut half);
            }
            for runs in &self.tile.runs[..left - 1] {
                pass::<u16, Reciprocal>(runs, &self.tile.near, &half, 0, &mut twice);
            }
            left -= 2;
            // (the rings no later term reads need no polynomial)
            let end = self.tile.ends[left];
            let first = self.first && i == 0;
            next(
                first,
                w,
                &twice[..own],
                &now[..own],
                &mut before[..own],
                sum,
            );
            next(
                first,
                0.0,
                &twice[own..end],
                &now[own..end],
                &mut before[own..end],
                &mut half[own..end],
            );
            std::mem::swap(&mut now, &mut before);
        }
        now_to.copy_from_slice(&now[..own]);
        before_to.copy_from_slice(&before[..own]);
    }
}

impl Arrangement {
    /// `passes` averages of a vector per vertex over the first ring, in this arrangement's order: the numbers of [`Arrangement::average`]
    /// but for [`LEFT_OUT`] of the largest, and many times sooner for hundreds of averages. The same for any number of threads.
    pub fn blur(&self, values: &mut Vec<Four>, passes: usize, threads: usize) {
        if passes < MANY || passes % 2 == 1 {
            self.average(values, passes, threads);
            return;
        }
        let terms = Terms::new(passes);
        if threads > 1
            && let Some(levels) = self.levels()
        {
            levels.blur(values, &terms, threads);
            return;
        }
        let n = values.len();
        let zeros = || vec![[0f32; 4]; n];
        let first = terms.weight[0];
        let mut s = Sums {
            sum: values.iter().map(|v| v.map(|c| c * first)).collect(),
            now: std::mem::take(values),
            before: zeros(),
            half: zeros(),
            twice: zeros(),
        };
        if threads <= 1 || self.tiles().iter().any(|t| t.all.is_empty()) {
            wide::run(WholeSum {
                a: self,
                s: &mut s,
                terms: &terms,
            });
            *values = s.sum;
            return;
        }
        let mut done = 1;
        while done < terms.weight.len() {
            let weights = &terms.weight[done..(done + DEEP / 2).min(terms.weight.len())];
            let jobs = (self.tiles().iter())
                .zip(s.half.chunks_mut(BLOCK).zip(s.twice.chunks_mut(BLOCK)))
                .zip(s.sum.chunks_mut(BLOCK))
                .map(|((tile, (now, before)), sum)| TileSum {
                    tile,
                    now: &s.now,
                    before: &s.before,
                    to: [now, before, sum],
                    weights,
                    first: done == 1,
                })
                .collect();
            each(threads, jobs, wide::run);
            std::mem::swap(&mut s.now, &mut s.half);
            std::mem::swap(&mut s.before, &mut s.twice);
            done += weights.len();
        }
        *values = s.sum;
    }
}

/// One vertex's mean over itself and the neighbours that are there, with x86-64's NaNs; `None` without one.
fn one(s: &Shape, from: &[Four], v: usize, divided: bool) -> Option<Four> {
    type E = Exact;
    let mut sum = from[v];
    let mut n = 0;
    let near = s.rings.within(v, 1);
    for &w in near {
        if !s.is_ripped(w as usize) {
            let q = &from[w as usize];
            sum = std::array::from_fn(|k| E::add(sum[k], q[k]));
            n += 1;
        }
    }
    let by = (n + 1) as f32;
    if divided {
        return (!near.is_empty()).then(|| sum.map(|c| E::div(c, by)));
    }
    (n > 0).then(|| {
        let by = E::div(1.0, by);
        sum.map(|c| E::mul(c, by))
    })
}

impl Shape {
    fn smooth(&self, values: &mut Vec<Four>, passes: usize, divided: bool) {
        let plain = self.ripped.is_none() && values.iter().flatten().all(|c| c.is_finite());
        if plain && passes > 0 {
            let start = values.clone();
            let a = self.mesh.arrangement(&self.at);
            let mut v = a.order.arranged(values);
            if divided {
                a.smooth::<Divided>(&mut v, passes, self.threads);
            } else {
                a.smooth::<Reciprocal>(&mut v, passes, self.threads);
            }
            *values = a.order.restored(&v);
            if values.iter().flatten().all(|c| c.is_finite()) {
                return;
            }
            *values = start;
        }
        // ripped vertices, or numbers that are none
        for _ in 0..passes {
            let next = (0..values.len())
                .map(|v| {
                    if self.is_ripped(v) {
                        return values[v];
                    }
                    one(self, values, v, divided).unwrap_or(values[v])
                })
                .collect();
            *values = next;
        }
    }

    /// `MRISaverageVertexPositions(surface, passes)` (§18): each vertex the mean of itself and its neighbours, `passes` times.
    pub fn average_positions(&mut self, passes: i32) {
        self.forget_distances();
        if passes <= 0 {
            return;
        }
        let mut at = std::mem::take(&mut self.at);
        // (the arrangement looks at the positions)
        self.at.clone_from(&at);
        self.smooth(&mut at, passes as usize, true);
        self.at = at;
        self.measure_bounds();
    }

    /// `MRISaverageGradients(surface, passes)` (§104.1) of a step per vertex: each the mean of itself and its neighbours',
    /// `passes` times.
    pub fn average_steps(&self, steps: &mut Vec<Four>, passes: i32) {
        assert_eq!(steps.len(), self.vertices(), "a step per vertex");
        if passes > 0 {
            self.smooth(steps, passes as usize, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Many averages as a sum of few are the averages, for spikes too, on any number of threads.
    #[test]
    fn sums_of_averages() {
        let n = 24;
        let place = |i: usize, j: usize| (i % n * n + j % n) as u32;
        let faces = (0..n * n)
            .flat_map(|k| {
                let (i, j) = (k / n, k % n);
                let (a, b) = (place(i, j), place(i + 1, j));
                let (c, d) = (place(i + 1, j + 1), place(i, j + 1));
                [[a, b, c], [a, c, d]]
            })
            .collect();
        let mesh = Mesh::new(n * n, faces);
        let at: Vec<Four> = (0..n * n)
            .map(|k| [(k / n) as f32, (k % n) as f32, 0.0, 0.0])
            .collect();
        let a = Arrangement::new(&mesh, &at);
        let start: Vec<Four> = (0..n * n)
            .map(|k| {
                [
                    if k == 77 { 1.0 } else { 0.0 },
                    (k * 7919 % 13) as f32 - 6.0,
                    1.0,
                    0.0,
                ]
            })
            .collect();
        for passes in [100, 256, 1024] {
            let mut exact = start.clone();
            a.average(&mut exact, passes, 1);
            let mut one = start.clone();
            a.blur(&mut one, passes, 1);
            for (p, q) in exact.iter().flatten().zip(one.iter().flatten()) {
                assert!((p - q).abs() < 3e-6, "{passes}: {p} {q}");
            }
            let mut three = start.clone();
            a.blur(&mut three, passes, 3);
            assert!(one == three);
        }
    }

    /// Ring by ring on several threads: the bits of one thread over the whole surface, for one part, for two and a lonely vertex, for a
    /// surface with few rings.
    #[test]
    fn ring_by_ring() {
        let wheel = |n: usize, m: usize, first: u32| -> Vec<[u32; 3]> {
            // (a tube of `n` rings of `m` vertices, open at its ends)
            let place = |i: usize, j: usize| first + (i * m + j % m) as u32;
            let square = |i: usize, j: usize| {
                let (a, b) = (place(i, j), place(i + 1, j));
                let (c, d) = (place(i + 1, j + 1), place(i, j + 1));
                [[a, b, c], [a, c, d]]
            };
            (0..n - 1)
                .flat_map(|i| (0..m).flat_map(move |j| square(i, j)))
                .collect()
        };
        let two = [wheel(60, 60, 0), wheel(60, 90, 60 * 60)].concat();
        let cases = [
            (100 * 90, wheel(100, 90, 0)),
            (60 * 60 + 60 * 90 + 1, two),
            (11 * 800, wheel(11, 800, 0)),
        ];
        for (n, faces) in cases {
            let mesh = Mesh::new(n, faces);
            let of = |v: usize, k: usize| ((v * 7919 + k * 104_729) % 1013) as f32 / 97.0;
            let at: Vec<Four> = (0..n)
                .map(|v| [of(v, 0), of(v, 1), of(v, 2), 0.0])
                .collect();
            let a = Arrangement::new(&mesh, &at);
            assert!(a.levels().is_some());
            for passes in [12, 17, 100, 256] {
                let start = a.order.arranged(&at);
                let mut one = start.clone();
                a.average(&mut one, passes, 1);
                let mut few = start.clone();
                a.blur(&mut few, passes, 1);
                for threads in [2, 3, 8] {
                    let mut many = start.clone();
                    a.average(&mut many, passes, threads);
                    assert!(one == many, "{passes} averages on {threads} threads");
                    let mut many = start.clone();
                    a.blur(&mut many, passes, threads);
                    assert!(few == many, "{passes} blurred on {threads} threads");
                }
            }
        }
    }
}
