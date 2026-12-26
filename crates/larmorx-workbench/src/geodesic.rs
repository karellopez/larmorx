// SPDX-License-Identifier: Apache-2.0
//! Distances along a surface: the shortest way over the edges, and over an edge from one of the two
//! vertices opposite it to the other, straight over its two triangles laid into one plane
//! (`specs/wb-metric-dilate.md` §3).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use rayon::prelude::*;

use crate::queue::Queue;

/// No vertex.
pub const NONE: u32 = u32::MAX;

/// Each vertex's neighbours, one list behind the other, and what lies on both sides of the edge to each.
///
/// The order is Workbench's, which decides where no length is known and between equal ones: first the
/// neighbours with lower numbers, then the others as the vertex's triangles name them, each from the vertex on.
pub struct Edges {
    start: Vec<u32>,
    /// A neighbour, and the vertices across the edge in its first two triangles ([`NONE`]: there is none).
    to: Vec<(u32, [u32; 2])>,
}

impl Edges {
    pub fn new(vertices: usize, triangles: &[[i32; 3]]) -> Edges {
        // each vertex's triangles, in their order
        let mut start = vec![0u32; vertices + 1];
        for &v in triangles.as_flattened() {
            start[v as usize + 1] += 1;
        }
        for v in 0..vertices {
            start[v + 1] += start[v];
        }
        let mut next = start.clone();
        let mut around = vec![[0u32; 2]; 3 * triangles.len()];
        for t in triangles {
            for k in 0..3 {
                let at = &mut next[t[k] as usize];
                around[*at as usize] = [t[(k + 1) % 3] as u32, t[(k + 2) % 3] as u32];
                *at += 1;
            }
        }
        const SOME: usize = 1 << 12;
        type Part = (Vec<u32>, Vec<(u32, [u32; 2])>);
        let parts: Vec<Part> = (0..vertices.div_ceil(SOME))
            .into_par_iter()
            .map(|part| {
                let (mut ends, mut to) = (Vec::with_capacity(SOME), Vec::with_capacity(7 * SOME));
                for v in part * SOME..((part + 1) * SOME).min(vertices) {
                    let from = to.len();
                    for &[a, b] in &around[start[v] as usize..start[v + 1] as usize] {
                        for (w, across) in [(a, b), (b, a)] {
                            let mine: &mut [(u32, [u32; 2])] = &mut to[from..];
                            match mine.iter_mut().find(|e| e.0 == w) {
                                None => to.push((w, [across, NONE])),
                                Some(e) if e.1[1] == NONE => e.1[1] = across,
                                Some(_) => {}
                            }
                        }
                    }
                    to[from..].sort_by_key(|e| if (e.0 as usize) < v { e.0 } else { NONE });
                    ends.push(to.len() as u32);
                }
                (ends, to)
            })
            .collect();
        let mut out = Edges {
            start: Vec::with_capacity(vertices + 1),
            to: Vec::with_capacity(parts.iter().map(|p| p.1.len()).sum()),
        };
        out.start.push(0);
        for (ends, to) in parts {
            let base = out.to.len() as u32;
            out.start.extend(ends.into_iter().map(|e| base + e));
            out.to.extend(to);
        }
        out
    }

    fn of(&self, v: usize) -> &[(u32, [u32; 2])] {
        &self.to[self.start[v] as usize..self.start[v + 1] as usize]
    }
}

/// The steps that lead from each vertex to others, one list behind the other: those along edges first.
#[derive(Clone)]
pub struct Steps {
    start: Vec<u32>,
    /// Where each vertex's steps across an edge begin.
    across: Vec<u32>,
    steps: Vec<(u32, f32)>,
    /// The steps across an edge that Workbench has with another length (WB-26): where they stand, and that length.
    flat: Vec<(u32, f32)>,
}

/// A step across an edge.
#[derive(Clone, Copy)]
struct Across {
    from: u32,
    to: u32,
    length: f32,
    /// Workbench's, where it is another one.
    found: Option<f32>,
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
    /// of two areas at its ends).
    pub fn new(points: &[[f32; 3]], edges: &Edges, scale: Option<(&[f32], &[f32])>) -> Steps {
        let n = points.len();
        let stretched = |a: u32, b: u32, length: f32| match scale {
            None => length,
            Some((given, own)) => {
                let (a, b) = (a as usize, b as usize);
                let scale = (given[a].sqrt() + given[b].sqrt()) / (own[a].sqrt() + own[b].sqrt());
                length * scale
            }
        };
        let at = |v: u32| points[v as usize];
        let found: Vec<Across> = (0..n as u32)
            .into_par_iter()
            .with_min_len(1 << 12)
            .flat_map_iter(|a| {
                let higher = edges.of(a as usize).iter().filter(move |e| e.0 > a);
                higher.filter_map(move |&(b, [r, s])| {
                    if s == NONE || r == s {
                        return None;
                    }
                    let (length, other) = across(at(a), at(b), at(r), at(s))?;
                    Some(Across {
                        from: r,
                        to: s,
                        length: stretched(r, s, length),
                        found: other.map(|other| stretched(r, s, other)),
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
            flat: Vec::new(),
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
            for (step, &(to, _)) in out.steps[out.start[v] as usize..]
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
                out.flat.extend(s.found.map(|found| (*at, found)));
                *at += 1;
            }
        }
        out
    }

    /// Whether Workbench has some of them with another length (WB-26).
    pub fn others(&self) -> bool {
        !self.flat.is_empty()
    }

    /// The same with Workbench's own lengths.
    pub fn as_found(&self) -> Steps {
        let mut out = self.clone();
        for &(at, length) in &self.flat {
            out.steps[at as usize].1 = length;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_as_the_triangles_name_them() {
        let e = Edges::new(5, &[[3, 4, 1], [2, 1, 3], [1, 0, 2]]);
        let of = |v: usize| e.of(v).iter().map(|e| e.0).collect::<Vec<_>>();
        assert_eq!(of(1), [0, 3, 4, 2]);
        assert_eq!(of(2), [0, 1, 3]);
        assert_eq!(of(3), [1, 2, 4]);
        assert_eq!(e.of(1)[1], (3, [4, 2]));
        assert_eq!(e.of(1)[0], (0, [2, NONE]));
    }
}
