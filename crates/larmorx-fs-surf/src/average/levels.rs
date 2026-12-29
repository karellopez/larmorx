// SPDX-License-Identifier: Apache-2.0
//! Many averages in a row, a few rings of the mesh at a time.
//!
//! The vertices are numbered ring by ring around one of them ([`Levels`]): every neighbour of a vertex is in its own ring, the one before
//! or the one after. So a pass over ring `l` needs of the pass before it the rings up to `l + 1` only, and [`DEEP`] passes go over the
//! surface together, each one ring behind the one before: what they read and write stays in the processor's own cache, where a pass over
//! the whole surface fetches everything from the memory all threads share.
//!
//! **On several threads** each has a range of rings. First every range is averaged as far in from its ends as each pass can go without
//! its neighbours' new values; then the triangles left between two ranges are filled, from the middle of one to the middle of the next. No
//! value is computed twice, two waits serve [`DEEP`] passes, and every value is the one of a pass after the other.

use std::ops::Range;

use larmorx_core::wide::{self, Kernel};

use super::{Mean, Reciprocal, Room, Run, Terms, next, part_of, pass, runs_of};
use crate::shape::Four;
use crate::threads::{each, pieces};

/// The passes that go over the surface together.
const DEEP: usize = 16;
/// The rings a range has at the least: with fewer the passes together would be too few.
const NARROW: usize = 10;
/// The vertices worth a job of their own when values change their places.
const PIECE: usize = 8192;

/// A mesh's vertices ring by ring.
#[derive(Debug)]
pub(super) struct Levels {
    /// The arrangement's place of each vertex here, and the place here of each of the arrangement's.
    from: Vec<u32>,
    to: Vec<u32>,
    /// The first vertex of every ring, and the end of the last.
    ends: Vec<u32>,
    /// The rings' runs of vertices with the same number of neighbours, a run's first vertex counted from the ring before; where each ring's
    /// begin.
    runs: Vec<Run>,
    first: Vec<u32>,
    /// The neighbours' places, counted from the beginning of the ring before.
    near: Vec<u16>,
}

/// The arrays of some passes over a range of rings, from its first vertex on.
trait Passes {
    /// Pass number `s` over ring `l`.
    fn ring(&mut self, a: &Levels, l: usize, s: usize);
}

/// The rings a pass goes over, by its number.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// A range, a ring less at an end for every pass where another range follows (`[before, after]`).
    Inside(usize, usize, [bool; 2]),
    /// What two ranges leave between them at the first ring of the second.
    Between(usize),
}

impl Shape {
    fn rings(self, s: usize) -> Range<usize> {
        match self {
            Shape::Inside(from, to, [before, after]) => {
                let less = |cut: bool| if cut { s + 1 } else { 0 };
                from + less(before)..to.saturating_sub(less(after))
            }
            Shape::Between(at) => at - s - 1..at + s + 1,
        }
    }
}

/// Some passes over a range, each a ring behind the one before.
struct Sweep<'a, P> {
    levels: &'a Levels,
    shape: Shape,
    passes: usize,
    arrays: P,
}

impl<P: Passes> Kernel for Sweep<'_, P> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let last = (0..self.passes).map(|s| self.shape.rings(s).end + s);
        for x in self.shape.rings(0).start..last.max().unwrap_or(0) {
            for s in 0..self.passes.min(x + 1) {
                if self.shape.rings(s).contains(&(x - s)) {
                    self.arrays.ring(self.levels, x - s, s);
                }
            }
        }
    }
}

/// The averages themselves: from the first list into the second, and back.
struct Averages<'a, M> {
    base: usize,
    lists: [&'a mut [Four]; 2],
    mean: std::marker::PhantomData<M>,
}

impl<M: Mean> Passes for Averages<'_, M> {
    #[inline(always)]
    fn ring(&mut self, a: &Levels, l: usize, s: usize) {
        let r = a.around(l, self.base);
        let [one, two] = &mut self.lists;
        let (from, to) = if s.is_multiple_of(2) {
            (one, two)
        } else {
            (two, one)
        };
        let own = r.own.start - r.all.start;
        pass::<u16, M>(a.runs(l), &a.near, &from[r.all], own, &mut to[r.own]);
    }
}

/// The sum of polynomials ([`Terms`]), two passes each: the averages of the last one into `half`; the averages of those, the next
/// polynomial and its part of the sum.
struct Sum<'a> {
    base: usize,
    /// The last two polynomials: the even ones, and the odd ones.
    lists: [&'a mut [Four]; 2],
    half: &'a mut [Four],
    sum: &'a mut [Four],
    /// A ring's averages of averages.
    twice: Vec<Four>,
    weights: &'a [f32],
    /// Whether the first of these terms is the first there is.
    first: bool,
}

impl Passes for Sum<'_> {
    #[inline(always)]
    fn ring(&mut self, a: &Levels, l: usize, s: usize) {
        let r = a.around(l, self.base);
        let own = r.own.start - r.all.start;
        let i = s / 2;
        let [one, two] = &mut self.lists;
        let (now, before) = if i.is_multiple_of(2) {
            (one, two)
        } else {
            (two, one)
        };
        if s.is_multiple_of(2) {
            let to = &mut self.half[r.own];
            pass::<u16, Reciprocal>(a.runs(l), &a.near, &now[r.all], own, to);
            return;
        }
        let twice = &mut self.twice[..r.own.len()];
        pass::<u16, Reciprocal>(a.runs(l), &a.near, &self.half[r.all], own, twice);
        next(
            self.first && i == 0,
            self.weights[i],
            twice,
            &now[r.own.clone()],
            &mut before[r.own.clone()],
            &mut self.sum[r.own],
        );
    }
}

/// A ring's vertices, and with the rings beside it, in a list that begins somewhere.
struct Around {
    own: Range<usize>,
    all: Range<usize>,
}

/// A list's parts between some places.
fn cut<'a>(list: &'a mut [Four], at: &[usize]) -> Vec<&'a mut [Four]> {
    let mut parts = Vec::with_capacity(at.len());
    let mut list = &mut list[at[0]..];
    for w in at.windows(2) {
        let (part, rest) = list.split_at_mut(w[1] - w[0]);
        parts.push(part);
        list = rest;
    }
    parts
}

/// How the rings are shared out: the first ring of every range and the end, the passes that go together.
struct Shares {
    bounds: Vec<usize>,
    deep: usize,
}

impl Shares {
    /// What is done one after the other for some passes: the rings that lists are cut at, and what each part is for.
    fn steps(&self) -> impl Iterator<Item = (Vec<usize>, Vec<Shape>)> {
        let (b, last) = (&self.bounds, self.bounds.len() - 2);
        let inside = (0..=last).map(|k| Shape::Inside(b[k], b[k + 1], [k > 0, k < last]));
        let middles: Vec<usize> = b.windows(2).map(|w| (w[0] + w[1]) / 2).collect();
        let between = b[1..=last].iter().map(|&at| Shape::Between(at)).collect();
        let second = (last > 0).then_some((middles, between));
        std::iter::once((b.clone(), inside.collect())).chain(second)
    }
}

/// A mesh's vertices ring by ring around one of them, and where each ring begins; a part of the surface that hangs on nothing before it
/// begins new rings.
fn rings<'a>(n: usize, start: u32, list: impl Fn(u32) -> &'a [u32]) -> (Vec<u32>, Vec<u32>) {
    let mut seen = vec![false; n];
    let (mut order, mut ends) = (Vec::with_capacity(n), vec![0]);
    let mut starts = std::iter::once(start).chain(0..n as u32);
    let mut done = 0;
    while order.len() < n {
        if done == order.len() {
            let Some(v) = starts.find(|&v| !seen[v as usize]) else {
                break;
            };
            seen[v as usize] = true;
            order.push(v);
            ends.push(order.len() as u32);
        }
        let ring = done..order.len();
        done = ring.end;
        for i in ring {
            for &w in list(order[i]) {
                if !std::mem::replace(&mut seen[w as usize], true) {
                    order.push(w);
                }
            }
        }
        if order.len() > done {
            ends.push(order.len() as u32);
        }
    }
    (order, ends)
}

/// Each place's value from another list.
fn moved(values: &[Four], from: &[u32], threads: usize, to: &mut [Four]) {
    each(threads, pieces(to, PIECE), |(first, to)| {
        for (to, &v) in to.iter_mut().zip(&from[first..]) {
            *to = values[v as usize];
        }
    });
}

impl Levels {
    /// The rings around a vertex, or none for a mesh with rings too large for places of 16 bits. `list`: an arrangement's neighbours of a
    /// vertex, both by its places.
    pub fn new<'a>(n: usize, list: impl Fn(u32) -> &'a [u32]) -> Option<Levels> {
        // (seen from its far end a surface has more rings, and smaller ones)
        let far = *rings(n, 0, &list).0.last()?;
        let (from, ends) = rings(n, far, &list);
        let mut l = Levels {
            to: vec![0; n],
            ends,
            runs: Vec::new(),
            first: vec![0],
            near: Vec::new(),
            from,
        };
        let count = l.count();
        for k in 0..count {
            let r = l.around(k, 0);
            l.from[r.own].sort_by_key(|&v| list(v).len());
        }
        for (i, &v) in l.from.iter().enumerate() {
            l.to[v as usize] = i as u32;
        }
        let mut at = 0;
        for k in 0..count {
            let r = l.around(k, 0);
            if r.all.len() > usize::from(u16::MAX) {
                return None;
            }
            let base = r.all.start;
            let own = &l.from[r.own.clone()];
            let runs = runs_of(own, r.own.start - base, &mut at, |v| list(v).len());
            l.runs.extend(runs);
            l.first.push(l.runs.len() as u32);
            for &v in own {
                let places = list(v).iter().map(|&w| l.to[w as usize] as usize - base);
                l.near.extend(places.map(|p| p as u16));
            }
        }
        Some(l)
    }

    fn count(&self) -> usize {
        self.ends.len() - 1
    }

    fn runs(&self, l: usize) -> &[Run] {
        &self.runs[self.first[l] as usize..self.first[l + 1] as usize]
    }

    /// Ring `l` in a list whose first vertex is `base`.
    fn around(&self, l: usize, base: usize) -> Around {
        let at = |k: usize| self.ends[k.min(self.count())] as usize - base;
        Around {
            own: at(l)..at(l + 1),
            all: self.ends[l.saturating_sub(1)] as usize - base..at(l + 2),
        }
    }

    /// The largest ring.
    fn widest(&self) -> usize {
        let sizes = self.ends.windows(2).map(|w| w[1] - w[0]);
        sizes.max().unwrap_or(0) as usize
    }

    /// Ranges of about as many vertices for up to `threads` threads, each of enough rings.
    fn shares(&self, threads: usize) -> Shares {
        let (n, count) = (self.from.len(), self.count());
        for k in (2..=threads.min(count / NARROW)).rev() {
            let bound = |i: usize| match i {
                0 => 0,
                i if i == k => count,
                _ => self.ends.partition_point(|&e| (e as usize) < i * n / k),
            };
            let bounds: Vec<usize> = (0..=k).map(bound).collect();
            let least = bounds.windows(2).map(|w| w[1].saturating_sub(w[0])).min();
            if let Some(least) = least.filter(|&l| l >= NARROW) {
                return Shares {
                    bounds,
                    deep: DEEP.min(((least - 2) / 2) & !1),
                };
            }
        }
        Shares {
            bounds: vec![0, count],
            deep: DEEP,
        }
    }

    /// `passes` averages.
    pub fn average<M: Mean>(
        &self,
        values: &mut [Four],
        passes: usize,
        threads: usize,
        room: &Room,
    ) {
        let n = values.len();
        let [mut one, mut two] = [room.list(n), room.list(n)];
        moved(values, &self.from, threads, &mut one);
        let shares = self.shares(threads);
        let mut done = 0;
        while done < passes {
            let deep = shares.deep.min(passes - done);
            for (cuts, shapes) in shares.steps() {
                let at = self.places(&cuts);
                let lists = cut(&mut one, &at).into_iter().zip(cut(&mut two, &at));
                let jobs = (lists.zip(&at).zip(shapes))
                    .map(|(((one, two), &base), shape)| Sweep {
                        levels: self,
                        shape,
                        passes: deep,
                        arrays: Averages::<M> {
                            base,
                            lists: [one, two],
                            mean: std::marker::PhantomData,
                        },
                    })
                    .collect();
                each(threads, jobs, wide::run);
            }
            if deep % 2 == 1 {
                std::mem::swap(&mut one, &mut two);
            }
            done += deep;
        }
        moved(&one, &self.to, threads, values);
        room.keep([one, two]);
    }

    /// Where some rings begin.
    fn places(&self, rings: &[usize]) -> Vec<usize> {
        rings.iter().map(|&l| self.ends[l] as usize).collect()
    }

    /// The sum of polynomials for many averages.
    pub fn blur(&self, values: &mut [Four], terms: &Terms, threads: usize, room: &Room) {
        let n = values.len();
        let [mut now, mut half, mut sum] = [room.list(n), room.list(n), room.list(n)];
        let mut before = room.zeros(n);
        moved(values, &self.from, threads, &mut now);
        part_of(terms.weight[0], &now, &mut sum);
        let shares = self.shares(threads);
        let widest = self.widest();
        let mut done = 1;
        while done < terms.weight.len() {
            let end = (done + shares.deep / 2).min(terms.weight.len());
            let weights = &terms.weight[done..end];
            for (cuts, shapes) in shares.steps() {
                let at = self.places(&cuts);
                let two = cut(&mut now, &at).into_iter().zip(cut(&mut before, &at));
                let more = cut(&mut half, &at).into_iter().zip(cut(&mut sum, &at));
                let jobs = (two.zip(more).zip(&at).zip(shapes))
                    .map(|((((one, two), (half, sum)), &base), shape)| Sweep {
                        levels: self,
                        shape,
                        passes: 2 * weights.len(),
                        arrays: Sum {
                            base,
                            lists: [one, two],
                            half,
                            sum,
                            twice: vec![[0.0; 4]; widest],
                            weights,
                            first: done == 1,
                        },
                    })
                    .collect();
                each(threads, jobs, wide::run);
            }
            if weights.len() % 2 == 1 {
                std::mem::swap(&mut now, &mut before);
            }
            done = end;
        }
        moved(&sum, &self.to, threads, values);
        room.keep([now, before, half, sum]);
    }
}
