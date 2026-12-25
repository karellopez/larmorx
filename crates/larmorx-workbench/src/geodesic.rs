// SPDX-License-Identifier: Apache-2.0
//! Distances along a surface: the shortest way over the edges, and over an edge from one of the two
//! vertices opposite it to the other, straight over its two triangles laid into one plane
//! (`specs/wb-metric-dilate.md` §3).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use rayon::prelude::*;

use crate::mesh::Neighbours;
use crate::queue::Queue;

/// No vertex.
pub const NONE: u32 = u32::MAX;

/// The steps that lead from each vertex to others, one list behind the other: those along edges first.
pub struct Steps {
    start: Vec<u32>,
    /// Where each vertex's steps across an edge begin.
    across: Vec<u32>,
    steps: Vec<(u32, f32)>,
    /// How many steps across an edge Workbench has with another length (WB-26).
    pub flat: usize,
}

/// A step across an edge.
#[derive(Clone, Copy)]
struct Across {
    from: u32,
    to: u32,
    length: f32,
    flat: bool,
}

/// The step over the edge from `p` to `q`, from `r` to `s`, the vertex opposite it in the first of its two
/// triangles and in the second: its length, and Workbench's own where that is another one. None where the
/// straight line does not cross the edge.
///
/// `s` is laid into the plane of the edge and `r`, across from `r`. In single precision this gives
/// Workbench's lengths bit for bit (`validation/investigations/workbench-cleanroom/across.py`: 150,000 pairs
/// of triangles, and 390,000 whose line passes close to an end). Where `r` lies on the edge's own line there is no such plane, and the direction across is what
/// the rounding leaves, or nothing (WB-26): the length then comes from the two heights.
fn across(p: [f32; 3], q: [f32; 3], r: [f32; 3], s: [f32; 3]) -> Option<(f32, Option<f32>)> {
    let minus = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| a[k] - b[k]) };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let size = |a: [f32; 3]| dot(a, a).sqrt();
    let unit = |a: [f32; 3]| {
        let n = size(a);
        if n == 0.0 { [0.0; 3] } else { a.map(|v| v / n) }
    };
    let (edge, to_r) = (minus(q, p), minus(r, p));
    let (length, along) = (size(edge), unit(edge));
    let (xr, xs) = (dot(to_r, along), dot(minus(s, p), along));
    let beside: [f32; 3] = std::array::from_fn(|k| to_r[k] - xr * along[k]);
    let foot: [f32; 3] = std::array::from_fn(|k| p[k] + xs * along[k]);
    let (hr, hs, out) = (size(beside), size(minus(s, foot)), unit(beside));
    let laid: [f32; 3] = std::array::from_fn(|k| foot[k] - hs * out[k]);
    let part = hr / (hr + hs);
    let crossing: [f32; 3] = std::array::from_fn(|k| to_r[k] + (laid[k] - r[k]) * part);
    let crossing = dot(crossing, along);
    // (no number, where neither has a height, counts as a crossing)
    if crossing <= 0.0 || crossing >= length {
        return None;
    }
    let found = size(minus(r, laid));
    let (x, h) = (f64::from(xr) - f64::from(xs), f64::from(hr) + f64::from(hs));
    let whole = (x * x + h * h).sqrt();
    if (f64::from(found) - whole).abs() <= 4e-6 * whole {
        Some((found, None))
    } else {
        Some((whole as f32, Some(found)))
    }
}

impl Steps {
    /// The steps of a mesh. `scale`: what each vertex counts to stretch a step (the sums of the square roots
    /// of two areas at its ends). `as_found`: with Workbench's own lengths (WB-26).
    pub fn new(
        points: &[[f32; 3]],
        triangles: &[[i32; 3]],
        edges: &Neighbours,
        scale: Option<(&[f32], &[f32])>,
        as_found: bool,
    ) -> Steps {
        let n = points.len();
        let stretched = |a: u32, b: u32, length: f32| match scale {
            None => length,
            Some((given, own)) => {
                let (a, b) = (a as usize, b as usize);
                length * (given[a].sqrt() + given[b].sqrt()) / (own[a].sqrt() + own[b].sqrt())
            }
        };
        // the two vertices opposite each edge, from its first two triangles
        let mut opposite = vec![[NONE; 2]; edges.count()];
        for t in triangles {
            for k in 0..3 {
                let (a, b, c) = (t[k] as u32, t[(k + 1) % 3] as u32, t[(k + 2) % 3] as u32);
                let two = &mut opposite[edges.place(a.min(b), a.max(b))];
                if two[0] == NONE {
                    two[0] = c;
                } else if two[1] == NONE {
                    two[1] = c;
                }
            }
        }
        let found: Vec<Across> = (0..n as u32)
            .into_par_iter()
            .with_min_len(1 << 12)
            .flat_map_iter(|a| {
                let opposite = &opposite;
                edges
                    .of(a as usize)
                    .iter()
                    .filter(move |&&b| b > a)
                    .filter_map(move |&b| {
                        let [r, s] = opposite[edges.place(a, b)];
                        if s == NONE || r == s {
                            return None;
                        }
                        let at = |v: u32| points[v as usize];
                        let (length, other) = across(at(a), at(b), at(r), at(s))?;
                        let length = other.filter(|_| as_found).unwrap_or(length);
                        Some(Across {
                            from: r,
                            to: s,
                            length: stretched(r, s, length),
                            flat: other.is_some(),
                        })
                    })
            })
            .collect();
        let mut more = vec![0u32; n + 1];
        for s in &found {
            more[s.from as usize] += 1;
            more[s.to as usize] += 1;
        }
        let mut out = Steps {
            start: Vec::with_capacity(n + 1),
            across: Vec::with_capacity(n),
            steps: Vec::new(),
            flat: found.iter().filter(|s| s.flat).count(),
        };
        let mut total = 0;
        for (v, more) in more.iter().enumerate().take(n) {
            out.start.push(total);
            total += edges.of(v).len() as u32;
            out.across.push(total);
            total += more;
        }
        out.start.push(total);
        out.steps = vec![(0, 0.0); total as usize];
        for v in 0..n {
            for (step, &to) in out.steps[out.start[v] as usize..]
                .iter_mut()
                .zip(edges.of(v))
            {
                let d: [f32; 3] = std::array::from_fn(|k| points[v][k] - points[to as usize][k]);
                let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                *step = (to, stretched(v as u32, to, length));
            }
        }
        let mut next = out.across.clone();
        for s in &found {
            for (from, to) in [(s.from, s.to), (s.to, s.from)] {
                let at = &mut next[from as usize];
                out.steps[*at as usize] = (to, s.length);
                *at += 1;
            }
        }
        out
    }

    /// All steps from a vertex: where they lead, and how long they are.
    pub fn of(&self, v: usize) -> &[(u32, f32)] {
        &self.steps[self.start[v] as usize..self.start[v + 1] as usize]
    }

    /// Those along its edges.
    pub fn edges(&self, v: usize) -> &[(u32, f32)] {
        &self.steps[self.start[v] as usize..self.across[v] as usize]
    }

    /// Whether some edge has no length: one of its ends is no place, or has an area that is none.
    pub fn broken(&self) -> bool {
        (0..self.vertices()).any(|v| self.edges(v).iter().any(|e| e.1.is_nan()))
    }

    /// The mean length of the edges whose length `counts`.
    pub fn mean_edge(&self, counts: impl Fn(f32) -> bool) -> f32 {
        let (mut sum, mut count) = (0.0f64, 0usize);
        for v in 0..self.vertices() {
            for &(to, length) in self.edges(v) {
                if to as usize > v && counts(length) {
                    sum += f64::from(length);
                    count += 1;
                }
            }
        }
        (sum / count as f64) as f32
    }

    pub fn vertices(&self) -> usize {
        self.across.len()
    }
}

/// A distance and a vertex as one number that has their order.
fn key(distance: f32, vertex: u32) -> Reverse<u64> {
    Reverse(u64::from(distance.to_bits()) << 32 | u64::from(vertex))
}

fn parts(key: u64) -> (f32, u32) {
    (f32::from_bits((key >> 32) as u32), key as u32)
}

/// The nearest of the vertices in `good` to each vertex of `bad` and its distance, for those that are at
/// most `limit` away; [`NONE`]: none is.
///
/// One search from all good vertices at once finds them. Where two good ones are as near as each other, to the
/// rounding of a way's sum, the bad one searches for itself, in Workbench's order.
pub fn nearest(steps: &Steps, good: &[bool], bad: &[u32], limit: f32) -> Vec<(u32, f32)> {
    let mut best = vec![(NONE, f32::INFINITY); steps.vertices()];
    let mut doubt = vec![false; steps.vertices()];
    let mut open = BinaryHeap::new();
    // how far two sums may be apart and be the same
    let edge = steps.mean_edge(f32::is_finite);
    let close = |d: f32| 1e-5 * (d + edge);
    let mut shortest = f32::INFINITY;
    // (a way to the nearest one passes none of the others, but perhaps vertices that are neither)
    for v in (0..steps.vertices()).filter(|&v| !good[v]) {
        let mine = &mut best[v];
        for &(to, length) in steps.of(v) {
            shortest = shortest.min(length);
            if good[to as usize] && length <= limit {
                if mine.0 != NONE && (length - mine.1).abs() <= close(length) {
                    doubt[v] = true;
                }
                if length < mine.1 || mine.0 == NONE {
                    doubt[v] &= mine.1 - length <= close(length);
                    *mine = (to, length);
                }
            }
        }
        if mine.0 != NONE {
            open.push(key(mine.1, v as u32));
        }
    }
    while let Some(Reverse(k)) = open.pop() {
        let (distance, v) = parts(k);
        let (source, known) = best[v as usize];
        if distance > known {
            continue;
        }
        let doubtful = doubt[v as usize];
        for &(to, length) in steps.of(v as usize) {
            let (sum, i) = (distance + length, to as usize);
            if good[i] || !(sum <= limit) {
                continue;
            }
            let there = &mut best[i];
            let near = there.0 != NONE && (sum - there.1).abs() <= close(sum);
            let other = doubtful || there.0 != source;
            if sum < there.1 || there.0 == NONE {
                doubt[i] = doubtful || (near && (other || doubt[i]));
                *there = (source, sum);
                open.push(key(sum, to));
            } else if near && other {
                doubt[i] = true;
            }
        }
    }
    // (over steps that are no longer than that, a doubt may come too late to be passed on)
    let all = shortest <= close(if limit.is_finite() { limit } else { 0.0 });
    bad.par_iter()
        .map_init(
            || Around::new(steps),
            |around, &v| {
                let found = best[v as usize];
                if found.0 != NONE && (all || doubt[v as usize]) {
                    around.first(v, limit, good).unwrap_or(found)
                } else {
                    found
                }
            },
        )
        .collect()
}

/// A search from one vertex after the other, each to the same depth or another one.
pub struct Around<'a> {
    steps: &'a Steps,
    distance: Vec<f32>,
    /// Whose distances are of the search that runs.
    round: Vec<u32>,
    now: u32,
    waiting: Queue,
}

impl<'a> Around<'a> {
    pub fn new(steps: &'a Steps) -> Around<'a> {
        let n = steps.vertices();
        Around {
            steps,
            distance: vec![0.0; n],
            round: vec![0; n],
            now: 0,
            waiting: Queue::new(n),
        }
    }

    /// Every vertex at most `limit` away from `from`, with its distance, the nearest first, equally far ones in
    /// the queue's order.
    pub fn within(&mut self, from: u32, limit: f32, mut each: impl FnMut(u32, f32)) {
        self.search(from, limit, |v, distance| {
            each(v, distance);
            false
        });
    }

    /// The first good vertex that a search from `from` comes to.
    pub fn first(&mut self, from: u32, limit: f32, good: &[bool]) -> Option<(u32, f32)> {
        let mut found = None;
        self.search(from, limit, |v, distance| {
            if good[v as usize] {
                found = Some((v, distance));
            }
            found.is_some()
        });
        found
    }

    /// Goes from vertex to vertex until `each` says that it is enough.
    fn search(&mut self, from: u32, limit: f32, mut each: impl FnMut(u32, f32) -> bool) {
        self.now += 1;
        self.waiting.clear();
        self.distance[from as usize] = 0.0;
        self.round[from as usize] = self.now;
        self.waiting.put(0.0, from as usize);
        while let Some((distance, v)) = self.waiting.take() {
            if each(v as u32, distance) {
                return;
            }
            for &(to, length) in self.steps.of(v) {
                let (sum, i) = (distance + length, to as usize);
                if sum <= limit && (self.round[i] != self.now || sum < self.distance[i]) {
                    self.round[i] = self.now;
                    self.distance[i] = sum;
                    self.waiting.put(sum, i);
                }
            }
        }
    }
}
