// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The point of a surface nearest to a given point (`SignedDistanceHelper` over `OctTree`): the
//! triangles' bounding boxes sorted into an octree, visited from the nearest box outwards.
//!
//! Two triangles are often equally near (a point nearest to an edge or a vertex), and the first one
//! visited wins, so the octree's splits, the order of its children and the heap are the original's.

use larmorx_core::defects::UpstreamDefects;

use crate::heap::MinHeap;
use crate::maths::{Vec3, add, cross, dot, length, normalize, scale, sub};

/// A leaf is looked at for splitting whenever its count of triangles reaches a multiple of this.
const SPLIT_AT: usize = 50;

/// One box of the octree: its low, middle and high bounds by axis, and its eight children (x
/// slowest) or its triangles.
#[derive(Clone, Debug)]
struct Oct {
    bounds: [[f32; 3]; 3],
    content: Content,
}

#[derive(Clone, Debug)]
enum Content {
    Leaf(Vec<u32>),
    Children(u32),
}

impl Oct {
    fn new(low: Vec3, high: Vec3) -> Oct {
        Oct {
            bounds: std::array::from_fn(|i| [low[i], (low[i] + high[i]) * 0.5, high[i]]),
            content: Content::Leaf(Vec::new()),
        }
    }

    fn child(&self, which: usize) -> Oct {
        let half = [which >> 2 & 1, which >> 1 & 1, which & 1];
        Oct::new(
            std::array::from_fn(|i| self.bounds[i][half[i]]),
            std::array::from_fn(|i| self.bounds[i][half[i] + 1]),
        )
    }

    fn distance(&self, p: Vec3) -> f32 {
        length(std::array::from_fn(|i| {
            let [low, _, high] = self.bounds[i];
            if p[i] < low {
                low - p[i]
            } else if p[i] > high {
                high - p[i]
            } else {
                0.0
            }
        }))
    }

    fn overlaps(&self, (low, high): (Vec3, Vec3)) -> bool {
        (0..3).all(|i| !(high[i] < self.bounds[i][0] || low[i] > self.bounds[i][2]))
    }

    /// How many of its children a box's corners say it reaches.
    fn spread(&self, (low, high): (Vec3, Vec3)) -> usize {
        let halves = |i: usize| (low[i] < self.bounds[i][1]) != (high[i] < self.bounds[i][1]);
        (0..3).fold(8, |n, i| if halves(i) { n } else { n >> 1 })
    }
}

/// Where the nearest point lies on its triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place {
    Vertex(i32),
    Edge(i32, i32),
    Face,
}

/// The nearest point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Nearest {
    pub place: Place,
    pub triangle: u32,
    pub point: Vec3,
}

/// The nearest point as a mixture of its triangle's vertices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Barycentric {
    /// The triangle's vertices.
    pub vertices: [i32; 3],
    /// Their weights.
    pub weights: [f32; 3],
}

/// What one search needs and the next can use again.
#[derive(Clone, Debug, Default)]
pub struct Scratch {
    heap: MinHeap<u32>,
    /// The number of the last search that looked at each triangle.
    seen: Vec<u32>,
    search: u32,
}

/// A surface's triangles, ready for searches.
#[derive(Debug)]
pub struct Closest<'a> {
    coordinates: &'a [f32],
    triangles: &'a [i32],
    octs: Vec<Oct>,
}

impl<'a> Closest<'a> {
    /// Sorts the triangles into the octree. Its first box holds every vertex a triangle uses.
    pub fn new(coordinates: &'a [f32], triangles: &'a [i32]) -> Closest<'a> {
        let (mut low, mut high) = ([f32::MAX; 3], [-f32::MAX; 3]);
        for &v in triangles {
            let p = &coordinates[3 * v as usize..][..3];
            for i in 0..3 {
                if p[i] < low[i] {
                    low[i] = p[i];
                }
                if p[i] > high[i] {
                    high[i] = p[i];
                }
            }
        }
        let mut this = Closest {
            coordinates,
            triangles,
            octs: vec![Oct::new(low, high)],
        };
        for t in 0..(triangles.len() / 3) as u32 {
            this.insert(0, t, this.bounds(t));
        }
        this
    }

    /// Every vertex, those of no triangle as well.
    pub(crate) fn vertices(&self) -> &[Vec3] {
        self.coordinates.as_chunks().0
    }

    /// The number of triangles.
    pub(crate) fn count(&self) -> u32 {
        (self.triangles.len() / 3) as u32
    }

    #[inline(always)]
    pub(crate) fn vertex(&self, v: i32) -> Vec3 {
        let at = 3 * v as usize;
        [
            self.coordinates[at],
            self.coordinates[at + 1],
            self.coordinates[at + 2],
        ]
    }

    #[inline(always)]
    pub(crate) fn triangle(&self, t: u32) -> [i32; 3] {
        let at = 3 * t as usize;
        [
            self.triangles[at],
            self.triangles[at + 1],
            self.triangles[at + 2],
        ]
    }

    #[inline(always)]
    pub(crate) fn corners(&self, t: u32) -> [Vec3; 3] {
        self.triangle(t).map(|v| self.vertex(v))
    }

    pub(crate) fn bounds(&self, t: u32) -> (Vec3, Vec3) {
        let [first, rest @ ..] = self.corners(t);
        let (mut low, mut high) = (first, first);
        for p in rest {
            for i in 0..3 {
                if p[i] < low[i] {
                    low[i] = p[i];
                }
                if p[i] > high[i] {
                    high[i] = p[i];
                }
            }
        }
        (low, high)
    }

    fn insert(&mut self, oct: u32, triangle: u32, bounds: (Vec3, Vec3)) {
        let children = match &mut self.octs[oct as usize].content {
            Content::Children(first) => *first,
            Content::Leaf(list) => {
                list.push(triangle);
                if list.len() % SPLIT_AT == 0 {
                    self.split(oct);
                }
                return;
            }
        };
        for child in children..children + 8 {
            if self.octs[child as usize].overlaps(bounds) {
                self.insert(child, triangle, bounds);
            }
        }
    }

    /// Splits a leaf unless that leaves every triangle in every child, or costs too much memory.
    fn split(&mut self, oct: u32) {
        let this = &self.octs[oct as usize];
        let Content::Leaf(list) = &this.content else {
            return;
        };
        let (mut total, mut apart) = (0, 0);
        for &t in list {
            let reached = this.spread(self.bounds(t));
            total += reached;
            apart += usize::from(reached != 8);
        }
        if apart == 0 || total as f32 >= 3.0 * list.len() as f32 {
            return;
        }
        let children = self.octs.len() as u32;
        let made: [Oct; 8] = std::array::from_fn(|which| this.child(which));
        self.octs.extend(made);
        let content = std::mem::replace(
            &mut self.octs[oct as usize].content,
            Content::Children(children),
        );
        let Content::Leaf(list) = content else {
            return;
        };
        for t in list {
            self.insert(oct, t, self.bounds(t));
        }
    }

    /// The nearest point of the surface and its distance, the first one visited among equally near
    /// ones; with a limit, `None` when none is nearer than it.
    pub(crate) fn search(
        &self,
        p: Vec3,
        limit: Option<f32>,
        scratch: &mut Scratch,
        mode: UpstreamDefects,
    ) -> Option<(f32, Nearest)> {
        let Scratch { heap, seen, search } = scratch;
        if seen.len() != self.triangles.len() / 3 || *search == u32::MAX {
            *seen = vec![0; self.triangles.len() / 3];
            *search = 0;
        }
        *search += 1;
        heap.clear();
        heap.push(0, self.octs[0].distance(p));
        let mut bound = limit;
        let mut best = None;
        let nearer = |d: f32, bound: &Option<f32>| bound.is_none_or(|b| d < b);
        while let Some((d, oct)) = heap.pop() {
            if !nearer(d, &bound) {
                continue;
            }
            match &self.octs[oct as usize].content {
                Content::Leaf(list) => {
                    for &t in list {
                        if std::mem::replace(&mut seen[t as usize], *search) == *search {
                            continue;
                        }
                        let (d, found) = self.on_triangle(p, t, mode);
                        if nearer(d, &bound) {
                            bound = Some(d);
                            best = Some((d, found));
                        }
                    }
                }
                &Content::Children(first) => {
                    for child in first..first + 8 {
                        let d = self.octs[child as usize].distance(p);
                        if nearer(d, &bound) {
                            heap.push(child, d);
                        }
                    }
                }
            }
        }
        best
    }

    /// The nearest point of one triangle and its distance.
    fn on_triangle(&self, p: Vec3, triangle: u32, mode: UpstreamDefects) -> (f32, Nearest) {
        let (ids, corners) = (self.triangle(triangle), self.corners(triangle));
        let (d, place, point) = Frame::new(corners, mode).nearest(p, ids, corners);
        let nearest = Nearest {
            place,
            triangle,
            point,
        };
        (d, nearest)
    }

    /// A leaf whose list holds `triangle`: the one around `at`, a point of the triangle.
    pub(crate) fn leaf_holding(&self, triangle: u32, at: Vec3) -> Option<u32> {
        let mut oct = 0;
        while let &Content::Children(first) = &self.octs[oct as usize].content {
            let b = &self.octs[oct as usize].bounds;
            let half = |i: usize| u32::from(at[i] >= b[i][1]);
            oct = first + 4 * half(0) + 2 * half(1) + half(2);
        }
        self.octs[oct as usize]
            .overlaps(self.bounds(triangle))
            .then_some(oct)
    }

    /// How far a point is from a box of the octree.
    pub(crate) fn oct_distance(&self, oct: u32, p: Vec3) -> f32 {
        self.octs[oct as usize].distance(p)
    }

    /// The triangles that lie in the boxes `through` lets pass, each once, in the order a stack
    /// gives: the last child of a box first.
    pub(crate) fn visit(
        &self,
        scratch: &mut Scratch,
        through: impl Fn(&[[f32; 3]; 3]) -> bool,
        mut each: impl FnMut(u32),
    ) {
        let Scratch { seen, search, .. } = scratch;
        if seen.len() != self.triangles.len() / 3 || *search == u32::MAX {
            *seen = vec![0; self.triangles.len() / 3];
            *search = 0;
        }
        *search += 1;
        let mut stack = vec![0];
        while let Some(oct) = stack.pop() {
            match &self.octs[oct as usize].content {
                Content::Leaf(list) => {
                    for &t in list {
                        if std::mem::replace(&mut seen[t as usize], *search) != *search {
                            each(t);
                        }
                    }
                }
                &Content::Children(first) => stack.extend(
                    (first..first + 8).filter(|&child| through(&self.octs[child as usize].bounds)),
                ),
            }
        }
    }

    /// Whether a triangle has its first two vertices at one place (WB-11).
    pub fn has_first_edge_without_length(&self) -> bool {
        self.collapsed().next().is_some()
    }

    /// The triangles whose first two vertices are at one place (WB-11).
    pub(crate) fn collapsed(&self) -> impl Iterator<Item = u32> {
        (0..self.count()).filter(|&t| {
            let [a, b, _] = self.corners(t);
            length(sub(b, a)) == 0.0
        })
    }

    /// The nearest point as weights of its triangle's vertices (`barycentricWeights`).
    pub fn barycentric(
        &self,
        p: Vec3,
        scratch: &mut Scratch,
        mode: UpstreamDefects,
    ) -> Barycentric {
        let (_, nearest) = self
            .search(p, None, scratch, mode)
            .expect("a surface has a triangle");
        self.weights(&nearest)
    }

    /// A point of a triangle as weights of its vertices.
    #[inline]
    pub(crate) fn weights(&self, nearest: &Nearest) -> Barycentric {
        let ids = self.triangle(nearest.triangle);
        let mut weights = match nearest.place {
            Place::Face => {
                let [a, b, c] = ids.map(|i| sub(self.vertex(i), nearest.point));
                let w = [
                    length(cross(b, c)),
                    length(cross(a, c)),
                    length(cross(a, b)),
                ];
                let sum = w[0] + w[1] + w[2];
                w.map(|w| w / sum)
            }
            Place::Edge(one, two) => {
                let start = self.vertex(one);
                let (along, len) = normalize(sub(self.vertex(two), start));
                let second = dot(along, sub(nearest.point, start)) / len;
                ids.map(|i| {
                    if i == one {
                        1.0 - second
                    } else if i == two {
                        second
                    } else {
                        0.0
                    }
                })
            }
            Place::Vertex(one) => ids.map(|i| f32::from(u8::from(i == one))),
        };
        for w in &mut weights {
            if *w < 0.0 {
                *w = 0.0;
            }
        }
        Barycentric {
            vertices: ids,
            weights,
        }
    }
}

/// A triangle's own plane, with its first edge as the x axis, and its edges there
/// (`unsignedDistToTri`, what does not depend on the point).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    /// The axes; `None` when the triangle has no plane.
    axes: Option<[Vec3; 2]>,
    corners: [[f32; 2]; 3],
    edges: [Edge; 3],
}

/// An edge from its vertex `i` to `j`, with `k` the vertex across it ([`EDGES`]).
#[derive(Clone, Copy, Debug, Default)]
struct Edge {
    along: [f32; 2],
    /// Towards the third vertex, at right angles to the edge.
    inwards: [f32; 2],
    length: f32,
}

const EDGES: [(usize, usize, usize); 3] = [(0, 2, 1), (1, 0, 2), (2, 1, 0)];

impl Frame {
    /// The frame of a triangle.
    #[inline]
    pub fn new(v: [Vec3; 3], mode: UpstreamDefects) -> Frame {
        let (x_axis, first_edge) = normalize(sub(v[1], v[0]));
        let third = sub(v[2], v[0]);
        let (y_axis, height) = normalize(sub(third, scale(x_axis, dot(x_axis, third))));
        let flat = height == 0.0 || dot(x_axis, y_axis).abs() > 0.01;
        // WB-11: a first edge without length leaves no x axis, and the triangle's inside is then
        // the whole half-line through its third vertex
        if flat || (first_edge == 0.0 && mode == UpstreamDefects::Fix) {
            return Frame {
                axes: None,
                corners: [[0.0; 2]; 3],
                edges: [Edge::default(); 3],
            };
        }
        let c = v.map(|q| [dot(x_axis, sub(q, v[0])), dot(y_axis, sub(q, v[0]))]);
        let edges = EDGES.map(|(i, j, k)| {
            let mut along = [c[j][0] - c[i][0], c[j][1] - c[i][1]];
            let mut inwards = [c[k][0] - c[i][0], c[k][1] - c[i][1]];
            let length = (along[0] * along[0] + along[1] * along[1]).sqrt();
            if length != 0.0 {
                along[0] /= length;
                along[1] /= length;
                let along_it = inwards[0] * along[0] + inwards[1] * along[1];
                inwards[0] -= along_it * along[0];
                inwards[1] -= along_it * along[1];
            }
            Edge {
                along,
                inwards,
                length,
            }
        });
        Frame {
            axes: Some([x_axis, y_axis]),
            corners: c,
            edges,
        }
    }

    /// The distance of a point to the triangle, and the nearest point.
    #[inline(always)]
    pub fn nearest(&self, p: Vec3, ids: [i32; 3], v: [Vec3; 3]) -> (f32, Place, Vec3) {
        let (place, point) = match self.axes {
            None => on_edges(p, ids, v),
            Some([x_axis, y_axis]) => {
                let from = sub(p, v[0]);
                match self.in_plane([dot(x_axis, from), dot(y_axis, from)]) {
                    InPlane::Vertex(i) => (Place::Vertex(ids[i]), v[i]),
                    InPlane::Edge(e, [x, y]) => {
                        let (i, j, _) = EDGES[e];
                        let point = add(add(scale(x_axis, x), scale(y_axis, y)), v[0]);
                        (Place::Edge(ids[i], ids[j]), point)
                    }
                    InPlane::Face([x, y]) => {
                        let point = add(add(scale(x_axis, x), scale(y_axis, y)), v[0]);
                        (Place::Face, point)
                    }
                }
            }
        };
        (length(sub(p, point)), place, point)
    }

    /// The nearest point in the triangle's plane: `p` itself when it lies inside.
    #[inline(always)]
    fn in_plane(&self, p: [f32; 2]) -> InPlane {
        let c = &self.corners;
        let mut best: Option<(f32, usize)> = None;
        for (e, (&(i, j, _), edge)) in EDGES.iter().zip(&self.edges).enumerate() {
            let from = [p[0] - c[i][0], p[1] - c[i][1]];
            let inside = from[0] * edge.inwards[0] + from[1] * edge.inwards[1];
            if inside < 0.0 {
                if edge.length == 0.0 {
                    return InPlane::Vertex(i);
                }
                // outside this edge: a point between its ends is the nearest of all, an end may be
                // farther than an end of the second edge the point lies outside of
                let at = from[0] * edge.along[0] + from[1] * edge.along[1];
                let end = if at <= 0.0 {
                    i
                } else if at >= edge.length {
                    j
                } else {
                    let point = [c[i][0] + at * edge.along[0], c[i][1] + at * edge.along[1]];
                    return InPlane::Edge(e, point);
                };
                let away = [p[0] - c[end][0], p[1] - c[end][1]];
                let d = away[0] * away[0] + away[1] * away[1];
                match best {
                    None => best = Some((d, end)),
                    Some((b, other)) => return InPlane::Vertex(if d < b { end } else { other }),
                }
            }
        }
        match best {
            Some((_, end)) => InPlane::Vertex(end),
            None => InPlane::Face(p),
        }
    }
}

/// Where the nearest point lies in a triangle's own plane: at a vertex, on an edge, inside.
enum InPlane {
    Vertex(usize),
    Edge(usize, [f32; 2]),
    Face([f32; 2]),
}

/// The nearest point of the edges of a triangle that has no plane.
fn on_edges(p: Vec3, ids: [i32; 3], v: [Vec3; 3]) -> (Place, Vec3) {
    let mut best: Option<(f32, Place, Vec3)> = None;
    for (i, j) in [(0, 2), (1, 0), (2, 1)] {
        let (along, len) = normalize(sub(v[j], v[i]));
        let (place, point) = if len > 0.0 {
            let at = dot(along, sub(p, v[i]));
            if at <= 0.0 {
                (Place::Vertex(ids[i]), v[i])
            } else if at >= len {
                (Place::Vertex(ids[j]), v[j])
            } else {
                (Place::Edge(ids[i], ids[j]), add(v[i], scale(along, at)))
            }
        } else {
            (Place::Vertex(ids[i]), v[i])
        };
        let away = sub(p, point);
        let d = dot(away, away);
        if best.is_none_or(|(b, ..)| d < b) {
            best = Some((d, place, point));
        }
    }
    let (_, place, point) = best.expect("three edges");
    (place, point)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Numbers that look drawn, the same on every computer (SplitMix64).
    pub struct Random(pub u64);

    impl Random {
        pub fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let z = (self.0 ^ self.0 >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ z >> 31
        }

        pub fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }

        /// A number between -1 and 1.
        pub fn unit(&mut self) -> f32 {
            (self.next() >> 40) as f32 / (1u32 << 23) as f32 - 1.0
        }

        /// Vertices within 20 of a point and triangles between near ones; `plain`: at whole
        /// numbers, so that distances and edges coincide often.
        pub fn surface(
            &mut self,
            vertices: usize,
            triangles: usize,
            plain: bool,
        ) -> (Vec<f32>, Vec<i32>) {
            let mut points: Vec<f32> = (0..3 * vertices)
                .map(|_| self.unit() * 20.0 + 5.0)
                .collect();
            if plain {
                points.iter_mut().for_each(|v| *v = (*v / 4.0).round());
            }
            let mut list = Vec::new();
            while list.len() < 3 * triangles {
                let a = self.below(vertices);
                let (b, c) = (
                    (a + 1 + self.below(6)) % vertices,
                    (a + 7 + self.below(6)) % vertices,
                );
                list.extend([a, b, c].map(|v| v as i32));
            }
            (points, list)
        }

        /// A point near a surface, or in line with its vertices.
        pub fn near(&mut self, points: &[f32]) -> Vec3 {
            let n = points.len() / 3;
            std::array::from_fn(|i| {
                let v = points[3 * self.below(n) + i];
                match self.below(4) {
                    0 => v,
                    1 => v.round(),
                    2 => v + self.unit(),
                    _ => self.unit() * 30.0,
                }
            })
        }
    }
}
