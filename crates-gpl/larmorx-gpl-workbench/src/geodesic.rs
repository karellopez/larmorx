// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Distances along a surface (`GeodesicHelper`): over its edges and, unfolded, across each edge to
//! the vertex on its other side. Of equally long ways the one the original's heap gives counts, so
//! its heap and its order of neighbours are kept.

use larmorx_core::defects::{Defect, UpstreamDefects, WB_26, WB_27};

use crate::files::surface::SurfaceFile;
use crate::heap::TicketHeap;
use crate::maths::{Vec3, add, distance_to_segment, dot, is_thin, length, normalize, scale, sub};
use crate::resampling::vertex_areas;
use crate::topology::{Edge, Neighbours, edges, listed};

/// A surface's vertices with the ways from each to the next ones.
#[derive(Debug)]
pub(crate) struct Ways {
    points: Vec<Vec3>,
    neighbours: Neighbours,
    lengths: Vec<f32>,
    /// The vertices across the edges, one vertex's after the other's, with the way to each.
    first: Vec<u32>,
    across: Vec<(i32, f32)>,
    /// The mean length of an edge.
    spacing: f32,
    /// The smallest factor by which corrected areas change a length.
    smallest: f32,
    /// What gives the other mode other ways (WB-26, WB-27).
    defects: Vec<&'static Defect>,
    /// Whether a way along a line leaves out the steps whose length is no number (WB-27).
    fix: bool,
}

impl Ways {
    /// The ways of a surface; `areas` are its vertices' areas on the surfaces it is the mean of,
    /// when lengths are to follow them.
    pub fn new(surface: &SurfaceFile, areas: Option<&[f32]>, mode: UpstreamDefects) -> Ways {
        let points = surface.coordinates().as_chunks::<3>().0.to_vec();
        let edges = edges(points.len(), surface.triangles());
        let neighbours = Neighbours::new(points.len(), &edges);
        // each end of an edge stretches its part by the roots of its areas
        let roots = areas.map(|areas| {
            let root = |v: &[f32]| v.iter().map(|v| v.sqrt()).collect::<Vec<f32>>();
            [root(areas), root(&vertex_areas(surface))]
        });
        let factor = |a: usize, b: usize| {
            roots
                .as_ref()
                .map(|[to, from]| (to[a] + to[b]) / (from[a] + from[b]))
        };
        let fix = mode.fix();
        let mut smallest = None;
        let (mut spacing, mut count) = (0.0f64, 0usize);
        let mut lengths = Vec::with_capacity(neighbours.all().len());
        for (v, &p) in points.iter().enumerate() {
            for &w in neighbours.of(v) {
                let w = w as usize;
                let mut d = length(sub(p, points[w]));
                let factor = factor(v, w);
                if let Some(factor) = factor {
                    d *= factor;
                }
                lengths.push(d);
                // (one edge without a length would leave the mean and all that rests on it without one)
                if fix && !d.is_finite() {
                    continue;
                }
                if let Some(factor) = factor
                    && smallest.is_none_or(|s| factor < s)
                {
                    smallest = Some(factor);
                }
                if v < w {
                    spacing += f64::from(d);
                    count += 1;
                }
            }
        }
        let mut smallest = smallest.unwrap_or(1.0);
        let (mut found, mut doubtful) = (Vec::with_capacity(2 * edges.len()), false);
        for edge in edges.iter().filter(|e| e.triangles >= 2) {
            let [base, far] = edge.across;
            let mut way = unfolded(&points, edge);
            if let Some(whole) = over_a_line(&points, edge) {
                doubtful |= whole.map(f32::to_bits) != way.map(f32::to_bits);
                if mode == UpstreamDefects::Fix {
                    way = whole;
                }
            }
            let Some(mut d) = way else {
                continue;
            };
            if let Some(factor) = factor(base as usize, far as usize) {
                if factor < smallest {
                    smallest = factor;
                }
                d *= factor;
            }
            found.push((far, base, d));
            found.push((base, far, d));
        }
        let (first, order) = listed(points.len(), found.len() as u32, |i, push| {
            push(found[i as usize].0 as usize);
        });
        let across = order
            .into_iter()
            .map(|i| (found[i as usize].1, found[i as usize].2))
            .collect();
        let lost = lengths.iter().any(|d| !d.is_finite());
        let defects = [(doubtful, &WB_26), (lost, &WB_27)];
        let defects = defects.into_iter().filter(|d| d.0).map(|d| d.1).collect();
        Ways {
            points,
            neighbours,
            lengths,
            first,
            across,
            spacing: (spacing / count as f64) as f32,
            smallest,
            defects,
            fix,
        }
    }

    /// What gives the other mode other ways: WB-26, and WB-27 for those along a line.
    pub fn defects(&self) -> &[&'static Defect] {
        &self.defects
    }

    /// The neighbours of a vertex.
    pub fn neighbours(&self, v: usize) -> &[i32] {
        self.neighbours.of(v)
    }

    /// The vertices next to `v` with the way to each: over the edges, then across them.
    #[inline(always)]
    fn from(&self, v: usize, across: bool) -> impl Iterator<Item = (i32, f32)> {
        let places = self.neighbours.places(v);
        let direct = self.neighbours.all()[places.clone()]
            .iter()
            .copied()
            .zip(self.lengths[places].iter().copied());
        let more = if across {
            &self.across[self.first[v] as usize..self.first[v + 1] as usize]
        } else {
            &[]
        };
        direct.chain(more.iter().copied())
    }
}

/// The straight way across an edge between the two vertices beside it, its two triangles laid into
/// one plane; none when it would leave them.
fn unfolded(points: &[Vec3], edge: &Edge) -> Option<f32> {
    let [a, b] = edge.ends.map(|v| points[v as usize]);
    let [base, far] = edge.across.map(|v| points[v as usize]);
    let (along, whole) = normalize(sub(b, a));
    // the point of the edge nearest to the far vertex, and how far that is
    let foot = add(a, scale(along, dot(along, sub(far, a))));
    let to_edge = sub(a, base);
    let (up, near_height) = normalize(sub(to_edge, scale(along, dot(along, to_edge))));
    let far_height = length(sub(foot, far));
    let way = sub(add(foot, scale(up, far_height)), base);
    let crossing = scale(way, near_height / (near_height + far_height));
    let at = dot(sub(crossing, to_edge), along);
    // (not a comparison: what is no number goes on)
    if at <= 0.0 || at >= whole {
        return None;
    }
    Some(length(way))
}

/// [`unfolded`] where the first of the two vertices lies on the edge's own line: that triangle has no
/// height to lay the other one on the far side of, and the original counts only the part of the way
/// along the edge (WB-26). The outer `None`: the vertex lies beside the line.
fn over_a_line(points: &[Vec3], edge: &Edge) -> Option<Option<f32>> {
    let [a, b] = edge.ends.map(|v| points[v as usize]);
    let [base, far] = edge.across.map(|v| points[v as usize]);
    if !is_thin([a, b, base]) {
        return None;
    }
    let (along, whole) = normalize(sub(b, a));
    let at = dot(along, sub(base, a));
    if at <= 0.0 || at >= whole {
        return Some(None);
    }
    let foot = dot(along, sub(far, a));
    let height = length(sub(far, add(a, scale(along, foot))));
    let [x, y] = [foot - at, height].map(f64::from);
    Some(Some((x * x + y * y).sqrt() as f32))
}

/// What is known of a vertex during a search.
mod mark {
    /// Its distance is final.
    pub const DONE: u8 = 1;
    /// It is asked for.
    pub const ASKED: u8 = 2;
    /// It has a distance.
    pub const REACHED: u8 = 4;
}

/// A search's memory, for one after the other.
#[derive(Debug)]
pub(crate) struct Walker<'a> {
    ways: &'a Ways,
    marks: Vec<u8>,
    distances: Vec<f32>,
    parents: Vec<i32>,
    tickets: Vec<u32>,
    /// What an endpoint is still away at least.
    ahead: Vec<f32>,
    changed: Vec<i32>,
    heap: TicketHeap,
}

impl<'a> Walker<'a> {
    pub fn new(ways: &'a Ways) -> Walker<'a> {
        let n = ways.points.len();
        Walker {
            ways,
            marks: vec![0; n],
            distances: vec![0.0; n],
            parents: vec![0; n],
            tickets: vec![0; n],
            ahead: vec![0.0; n],
            changed: Vec::new(),
            heap: TicketHeap::default(),
        }
    }

    fn start(&mut self, root: usize, ahead: f32) {
        self.heap.clear();
        self.distances[root] = 0.0;
        self.parents[root] = -1;
        if self.marks[root] == 0 {
            self.changed.push(root as i32);
        }
        self.marks[root] |= mark::REACHED;
        self.tickets[root] = self.heap.push(root as u32, ahead);
    }

    /// A way to a vertex over `from`: `ahead` is what the heap's key has on top of it.
    #[inline(always)]
    fn reach(&mut self, v: usize, d: f32, from: usize, ahead: impl FnOnce() -> f32) {
        if self.marks[v] & mark::REACHED == 0 {
            if self.marks[v] == 0 {
                self.changed.push(v as i32);
            }
            self.marks[v] |= mark::REACHED;
            self.distances[v] = d;
            self.parents[v] = from as i32;
            self.ahead[v] = ahead();
            self.tickets[v] = self.heap.push(v as u32, d + self.ahead[v]);
        } else if d < self.distances[v] {
            self.distances[v] = d;
            self.parents[v] = from as i32;
            self.heap.change(self.tickets[v], d + self.ahead[v]);
        }
    }

    fn finish(&mut self) {
        for v in self.changed.drain(..) {
            self.marks[v as usize] = 0;
        }
    }

    /// Goes from `root` outwards up to `most`; `visit` gets each vertex with its distance, in the
    /// order in which these become final, and ends the search with `false`.
    #[inline(always)]
    fn search(
        &mut self,
        root: usize,
        most: Option<f32>,
        mut visit: impl FnMut(&Walker<'_>, usize, f32) -> bool,
    ) {
        self.start(root, 0.0);
        while let Some((_, v)) = self.heap.pop() {
            let v = v as usize;
            let d = self.distances[v];
            if !visit(self, v, d) {
                break;
            }
            self.marks[v] |= mark::DONE;
            let ways = self.ways;
            for (w, further) in ways.from(v, true) {
                let w = w as usize;
                if self.marks[w] & mark::DONE == 0 {
                    let d = d + further;
                    if most.is_none_or(|most| d <= most) {
                        self.reach(w, d, v, || 0.0);
                    }
                }
            }
        }
        self.finish();
    }

    /// The nearest vertex of a region at most `most` away, with its distance
    /// (`getClosestNodeInRoi`).
    pub fn nearest(&mut self, root: usize, region: &[bool], most: f32) -> Option<(usize, f32)> {
        let mut found = None;
        self.search(root, Some(most), |_, v, d| {
            if region[v] {
                found = Some((v, d));
            }
            !region[v]
        });
        found
    }

    /// The vertices at most `most` away, the nearest first (`getNodesToGeoDist`).
    pub fn within(&mut self, root: usize, most: f32, into: &mut Vec<(usize, f32)>) {
        into.clear();
        self.search(root, Some(most), |_, v, d| {
            into.push((v, d));
            true
        });
    }

    /// The distances to a vertex's neighbours (`getGeoToTheseNodes`).
    pub fn neighbour_distances(&mut self, root: usize) -> Vec<f32> {
        let ways = self.ways;
        let asked = ways.neighbours.of(root);
        let mut left = 0;
        for &v in asked {
            if self.marks[v as usize] == 0 {
                self.marks[v as usize] = mark::ASKED;
                self.changed.push(v);
                left += 1;
            }
        }
        // (the original stops before the next vertex, not at the last one asked for: the distances
        // are the same)
        let mut final_ones = vec![0.0; asked.len()];
        self.search(root, None, |walker, v, d| {
            if walker.marks[v] & mark::ASKED != 0 {
                left -= 1;
                for (&w, f) in asked.iter().zip(&mut final_ones) {
                    if w as usize == v {
                        *f = d;
                    }
                }
            }
            left > 0
        });
        final_ones
    }

    /// The vertices of the way from `root` to `end` over edges that keeps near the straight line
    /// between them, both included; empty when there is none (`getPathAlongLineSegment`).
    pub fn along_line(&mut self, root: usize, end: usize, path: &mut Vec<i32>) {
        let ways = self.ways;
        let points = &ways.points;
        let (p, q) = (points[root], points[end]);
        // being off the line costs as much as a step at half the edges' mean length from it
        let penalty = 0.5 / ways.spacing;
        let off = |v: usize| distance_to_segment(points[v], p, q);
        let ahead = |v: usize| {
            let left = length(sub(points[v], q));
            let to_line = ways.smallest * off(v);
            let least = if left < to_line {
                ways.smallest * left * (2.0 * to_line - left)
            } else {
                to_line * to_line
            };
            ways.smallest * left + penalty * least
        };
        path.clear();
        self.parents[end] = -2;
        let first = ahead(root);
        self.ahead[root] = first;
        self.start(root, first);
        while let Some((_, v)) = self.heap.pop() {
            let v = v as usize;
            self.marks[v] |= mark::DONE;
            if v == end {
                break;
            }
            let d = self.distances[v];
            for (w, further) in ways.from(v, false) {
                let w = w as usize;
                if self.marks[w] & mark::DONE == 0 && !(ways.fix && !further.is_finite()) {
                    let d = d + further + penalty * further * (off(v) + off(w));
                    self.reach(w, d, v, || ahead(w));
                }
            }
        }
        self.finish();
        if self.parents[end] == -2 {
            return;
        }
        let mut v = end as i32;
        while v != root as i32 {
            path.push(v);
            v = self.parents[v as usize];
        }
        path.push(v);
        path.reverse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::array::{DataArray, POINTSET, TRIANGLE, Values};
    use crate::files::gifti::GiftiFile;

    /// A square of 5 x 5 vertices 1 apart, each little square cut along the same diagonal.
    fn square() -> SurfaceFile {
        let points = (0..25).flat_map(|k| [(k % 5) as f32, (k / 5) as f32, 0.0]);
        let faces = (0..25i32)
            .filter(|k| k % 5 < 4 && k / 5 < 4)
            .flat_map(|k| [k, k + 1, k + 5, k + 1, k + 6, k + 5]);
        let arrays = vec![
            DataArray::new(POINTSET, Values::F32(points.collect()), &[25, 3]),
            DataArray::new(TRIANGLE, Values::I32(faces.collect()), &[32, 3]),
        ];
        let gifti = GiftiFile {
            arrays,
            ..GiftiFile::default()
        };
        SurfaceFile::from_gifti(gifti, "square").unwrap()
    }

    #[test]
    fn ways_over_and_across_edges() {
        let surface = square();
        let ways = Ways::new(&surface, None, UpstreamDefects::Reproduce);
        assert!(ways.defects().is_empty());
        let mut walker = Walker::new(&ways);
        // the diagonal that no edge follows is a way across one
        let mut near = Vec::new();
        walker.within(12, 1.5, &mut near);
        let mut found: Vec<usize> = near.iter().map(|n| n.0).collect();
        found.sort_unstable();
        assert_eq!(found, [6, 7, 8, 11, 12, 13, 16, 17, 18]);
        assert_eq!(near[0], (12, 0.0));
        assert!((near[8].1 - 2.0f32.sqrt()).abs() < 1e-6);
        let mut region = [false; 25];
        region[24] = true;
        assert_eq!(walker.nearest(12, &region, 1.0), None);
        let (v, d) = walker.nearest(12, &region, 9.0).unwrap();
        assert!(v == 24 && (d - 8.0f32.sqrt()).abs() < 1e-6);
        assert!(walker.neighbour_distances(0).iter().all(|&d| d == 1.0));
        let mut path = Vec::new();
        walker.along_line(10, 14, &mut path);
        assert_eq!(path, [10, 11, 12, 13, 14]);
    }

    /// A vertex without a place leaves the mean length of an edge without a number, and every way along a line to the
    /// order of the heap; corrected, only the ways over it are lost (WB-27).
    #[test]
    fn a_vertex_without_a_place() {
        let mut surface = square();
        surface.coordinates_mut()[0] = f32::NAN;
        let along = |mode| {
            let ways = Ways::new(&surface, None, mode);
            assert_eq!(ways.defects().len(), 1);
            assert_eq!(ways.defects()[0].id, "WB-27");
            let (mut walker, mut path) = (Walker::new(&ways), Vec::new());
            walker.along_line(10, 14, &mut path);
            path
        };
        assert_eq!(along(UpstreamDefects::Fix), [10, 11, 12, 13, 14]);
        assert_ne!(along(UpstreamDefects::Reproduce), [10, 11, 12, 13, 14]);
    }

    /// Three vertices in a row are a triangle without a height: the way across its long edge from the
    /// middle one goes to where the other triangle's vertex is.
    #[test]
    fn a_way_from_a_vertex_on_the_edge() {
        let points = [[0.0; 3], [2.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 3.0, 0.0]];
        let edge = |across| Edge {
            ends: [0, 1],
            across,
            triangles: 2,
        };
        assert_eq!(unfolded(&points, &edge([2, 3])), Some(0.0));
        assert_eq!(over_a_line(&points, &edge([2, 3])), Some(Some(3.0)));
        assert_eq!(unfolded(&points, &edge([3, 2])), Some(3.0));
        assert_eq!(over_a_line(&points, &edge([3, 2])), None);
    }
}
