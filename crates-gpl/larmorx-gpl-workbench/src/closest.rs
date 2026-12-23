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
enum Place {
    Vertex(i32),
    Edge(i32, i32),
    Face,
}

/// The nearest point.
#[derive(Clone, Copy, Debug)]
struct Nearest {
    place: Place,
    triangle: u32,
    point: Vec3,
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

    fn vertex(&self, v: i32) -> Vec3 {
        let at = 3 * v as usize;
        [
            self.coordinates[at],
            self.coordinates[at + 1],
            self.coordinates[at + 2],
        ]
    }

    fn triangle(&self, t: u32) -> [i32; 3] {
        let at = 3 * t as usize;
        [
            self.triangles[at],
            self.triangles[at + 1],
            self.triangles[at + 2],
        ]
    }

    fn corners(&self, t: u32) -> [Vec3; 3] {
        self.triangle(t).map(|v| self.vertex(v))
    }

    fn bounds(&self, t: u32) -> (Vec3, Vec3) {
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

    /// The nearest point of the surface, the first one visited among equally near ones. A surface
    /// has at least one triangle.
    fn search(&self, p: Vec3, scratch: &mut Scratch, mode: UpstreamDefects) -> Nearest {
        let Scratch { heap, seen, search } = scratch;
        if seen.len() != self.triangles.len() / 3 || *search == u32::MAX {
            *seen = vec![0; self.triangles.len() / 3];
            *search = 0;
        }
        *search += 1;
        heap.clear();
        heap.push(0, self.octs[0].distance(p));
        let mut best: Option<(f32, Nearest)> = None;
        let nearer = |d: f32, best: &Option<(f32, Nearest)>| best.is_none_or(|(b, _)| d < b);
        while let Some((d, oct)) = heap.pop() {
            if !nearer(d, &best) {
                continue;
            }
            match &self.octs[oct as usize].content {
                Content::Leaf(list) => {
                    for &t in list {
                        if std::mem::replace(&mut seen[t as usize], *search) == *search {
                            continue;
                        }
                        let (d, found) = self.on_triangle(p, t, mode);
                        if nearer(d, &best) {
                            best = Some((d, found));
                        }
                    }
                }
                &Content::Children(first) => {
                    for child in first..first + 8 {
                        let d = self.octs[child as usize].distance(p);
                        if nearer(d, &best) {
                            heap.push(child, d);
                        }
                    }
                }
            }
        }
        best.expect("a surface has a triangle").1
    }

    /// The nearest point of one triangle and its distance (`unsignedDistToTri`): in the plane of
    /// the triangle, with the first edge as the x axis.
    fn on_triangle(&self, p: Vec3, triangle: u32, mode: UpstreamDefects) -> (f32, Nearest) {
        let ids = self.triangle(triangle);
        let v = ids.map(|i| self.vertex(i));
        let (x_axis, first_edge) = normalize(sub(v[1], v[0]));
        let third = sub(v[2], v[0]);
        let (y_axis, height) = normalize(sub(third, scale(x_axis, dot(x_axis, third))));
        let flat = height == 0.0 || dot(x_axis, y_axis).abs() > 0.01;
        // WB-11: a first edge without length leaves no x axis, and the triangle's inside is then
        // the whole half-line through its third vertex
        let (place, point) = if flat || (first_edge == 0.0 && mode == UpstreamDefects::Fix) {
            on_edges(p, ids, v)
        } else {
            let plane = |q: Vec3| [dot(x_axis, sub(q, v[0])), dot(y_axis, sub(q, v[0]))];
            let (place, [x, y]) = in_plane(plane(p), ids, v.map(plane));
            let point = match place {
                Place::Vertex(i) => v[ids.iter().position(|&j| j == i).unwrap_or(0)],
                _ => add(add(scale(x_axis, x), scale(y_axis, y)), v[0]),
            };
            (place, point)
        };
        let nearest = Nearest {
            place,
            triangle,
            point,
        };
        (length(sub(p, point)), nearest)
    }

    /// Whether a triangle has its first two vertices at one place (WB-11).
    pub fn has_first_edge_without_length(&self) -> bool {
        (0..(self.triangles.len() / 3) as u32).any(|t| {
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
        let nearest = self.search(p, scratch, mode);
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

/// The nearest point of a triangle in its own plane: `p` itself when it lies inside.
fn in_plane(p: [f32; 2], ids: [i32; 3], v: [[f32; 2]; 3]) -> (Place, [f32; 2]) {
    let mut best: Option<(f32, Place, [f32; 2])> = None;
    // each edge from its vertex i to j, with k the vertex across it
    for (i, j, k) in [(0, 2, 1), (1, 0, 2), (2, 1, 0)] {
        let mut along = [v[j][0] - v[i][0], v[j][1] - v[i][1]];
        let from = [p[0] - v[i][0], p[1] - v[i][1]];
        let mut inwards = [v[k][0] - v[i][0], v[k][1] - v[i][1]];
        let len = (along[0] * along[0] + along[1] * along[1]).sqrt();
        if len == 0.0 {
            if from[0] * inwards[0] + from[1] * inwards[1] < 0.0 {
                return (Place::Vertex(ids[i]), v[i]);
            }
            continue;
        }
        along[0] /= len;
        along[1] /= len;
        let along_it = inwards[0] * along[0] + inwards[1] * along[1];
        inwards[0] -= along_it * along[0];
        inwards[1] -= along_it * along[1];
        if from[0] * inwards[0] + from[1] * inwards[1] < 0.0 {
            // outside this edge: a point between its ends is the nearest of all, an end may be
            // farther than an end of the second edge the point lies outside of
            let at = from[0] * along[0] + from[1] * along[1];
            let end = if at <= 0.0 {
                i
            } else if at >= len {
                j
            } else {
                let point = [v[i][0] + at * along[0], v[i][1] + at * along[1]];
                return (Place::Edge(ids[i], ids[j]), point);
            };
            let away = [p[0] - v[end][0], p[1] - v[end][1]];
            let d = away[0] * away[0] + away[1] * away[1];
            let found = (d, Place::Vertex(ids[end]), v[end]);
            match best {
                None => best = Some(found),
                Some((b, place, point)) => {
                    return if d < b {
                        (found.1, found.2)
                    } else {
                        (place, point)
                    };
                }
            }
        }
    }
    match best {
        Some((_, place, point)) => (place, point),
        None => (Place::Face, p),
    }
}
