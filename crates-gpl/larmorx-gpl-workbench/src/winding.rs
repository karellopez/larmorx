// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! On which side of a surface a point lies (`SignedDistanceHelper::computeSign`).
//!
//! `pointInTri` comes from PNPOLY, whose notice asks to be kept (this crate's `PROVENANCE.md`):
//! Copyright (c) 1970-2003, Wm. Randolph Franklin.

use rayon::prelude::*;

use crate::closest::{Closest, Nearest, Place, Scratch};
use crate::maths::{Vec3, add, dot, normalize, scale, sub, triangle_normal};

/// How the side is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Winding {
    /// Inside: an odd count of crossings of a ray upwards.
    EvenOdd,
    /// Inside: more crossings from the outside in than from the inside out.
    Negative,
    /// Inside: crossings that do not cancel.
    NonZero,
    /// The normals of the nearest triangles.
    Normals,
}

/// The largest height the ray's own shortcut is for: one more than it is another number.
const HIGHEST: f32 = 1e6;

/// The triangles of a surface as a ray along z meets them.
#[derive(Debug)]
pub(crate) struct Sides<'a> {
    closest: &'a Closest<'a>,
    how: Winding,
    normals: Vec<Vec3>,
    /// For the rays: the triangles by the cells of a grid in the x-y plane that they may cover.
    grid: Grid,
    /// For the normals: each vertex's triangles.
    tiles: Tiles,
}

#[derive(Debug, Default)]
struct Grid {
    low: [f32; 2],
    scale: [f32; 2],
    size: [usize; 2],
    first: Vec<u32>,
    list: Vec<u32>,
}

#[derive(Debug, Default)]
struct Tiles {
    first: Vec<u32>,
    list: Vec<u32>,
}

/// The lists `each` gives by their keys: `each(item, &mut push)` calls `push` with every key.
fn listed(
    keys: usize,
    items: u32,
    each: impl Fn(u32, &mut dyn FnMut(usize)),
) -> (Vec<u32>, Vec<u32>) {
    let mut first = vec![0u32; keys + 1];
    for i in 0..items {
        each(i, &mut |k| first[k + 1] += 1);
    }
    for k in 0..keys {
        first[k + 1] += first[k];
    }
    let mut next = first.clone();
    let mut list = vec![0; first[keys] as usize];
    for i in 0..items {
        each(i, &mut |k| {
            list[next[k] as usize] = i;
            next[k] += 1;
        });
    }
    (first, list)
}

/// How far in y a triangle may count for a point outside its own range: rounding moves the height
/// of an edge by less.
fn margin(low: f32, high: f32) -> f32 {
    (high - low + low.abs().max(high.abs())) * 1e-6
}

impl Grid {
    fn new(closest: &Closest<'_>, count: u32) -> Grid {
        let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        let range = |t: u32| {
            let (mut a, mut b) = closest.bounds(t);
            let more = margin(a[1], b[1]);
            a[1] -= more;
            b[1] += more;
            ([a[0], a[1]], [b[0], b[1]])
        };
        for t in 0..count {
            let (a, b) = range(t);
            for i in 0..2 {
                low[i] = low[i].min(a[i]);
                high[i] = high[i].max(b[i]);
            }
        }
        // about one triangle's width a cell
        let side = ((count as f32).sqrt() * 1.5).clamp(1.0, 2048.0) as usize;
        let size = [side; 2];
        let mut grid = Grid {
            low,
            scale: [0, 1].map(|i| {
                let s = side as f32 / (high[i] - low[i]);
                if s.is_finite() { s } else { 0.0 }
            }),
            size,
            ..Grid::default()
        };
        (grid.first, grid.list) = listed(size[0] * size[1], count, |t, push| {
            let (a, b) = range(t);
            for y in grid.cell(1, a[1])..=grid.cell(1, b[1]) {
                for x in grid.cell(0, a[0])..=grid.cell(0, b[0]) {
                    push(y * size[0] + x);
                }
            }
        });
        grid
    }

    /// The cell of a coordinate: it never goes down when the coordinate goes up.
    #[inline(always)]
    fn cell(&self, axis: usize, v: f32) -> usize {
        (((v - self.low[axis]) * self.scale[axis]) as usize).min(self.size[axis] - 1)
    }

    #[inline(always)]
    fn at(&self, x: f32, y: f32) -> &[u32] {
        let k = self.cell(1, y) * self.size[0] + self.cell(0, x);
        &self.list[self.first[k] as usize..self.first[k + 1] as usize]
    }
}

impl<'a> Sides<'a> {
    /// What the side of a point needs, for one way of finding it.
    pub fn new(closest: &'a Closest<'a>, vertices: usize, how: Winding) -> Sides<'a> {
        let count = closest.count();
        let normals = (0..count)
            .into_par_iter()
            .map(|t| {
                let [a, b, c] = closest.corners(t);
                triangle_normal(a, b, c).unwrap_or_default()
            })
            .collect();
        let mut sides = Sides {
            closest,
            how,
            normals,
            grid: Grid::default(),
            tiles: Tiles::default(),
        };
        if how == Winding::Normals {
            (sides.tiles.first, sides.tiles.list) = listed(vertices, count, |t, push| {
                for v in closest.triangle(t) {
                    push(v as usize);
                }
            });
        } else {
            sides.grid = Grid::new(closest, count);
        }
        sides
    }

    /// 1 outside, -1 inside; 0 where the normals say nothing (WB-14).
    #[inline(always)]
    pub fn sign(&self, p: Vec3, nearest: &Nearest, scratch: &mut Scratch) -> i32 {
        let inside = match self.how {
            Winding::EvenOdd => self.crossings(p, scratch) & 1 == 1,
            Winding::Negative => self.crossings(p, scratch) < 0,
            Winding::NonZero => self.crossings(p, scratch) != 0,
            Winding::Normals => return self.by_normals(p, nearest, scratch),
        };
        if inside { -1 } else { 1 }
    }

    /// The crossings of a ray upwards: into the surface less out of it.
    ///
    /// The original goes through its octree. A triangle that the ray crosses, whose highest vertex is
    /// not below the point and whose range in y holds it, is in a box the ray meets; where rounding
    /// says "crossed" outside of these, the octree decides.
    #[inline(always)]
    fn crossings(&self, p: Vec3, scratch: &mut Scratch) -> i32 {
        if !(p[2].abs() <= HIGHEST) {
            return self.crossings_by_octree(p, scratch);
        }
        let mut count = 0;
        for &t in self.grid.at(p[0], p[1]) {
            let v = self.closest.corners(t);
            let x = v.map(|v| v[0] < p[0]);
            if x[0] == x[1] && x[1] == x[2] {
                continue;
            }
            let normal = self.normals[t as usize];
            if !crossed(normal, &v, p) {
                continue;
            }
            let (low, high) = self.closest.bounds(t);
            if p[2] > high[2] || p[1] < low[1] || p[1] > high[1] {
                return self.crossings_by_octree(p, scratch);
            }
            count += if normal[2] < 0.0 { 1 } else { -1 };
        }
        count
    }

    #[cold]
    #[inline(never)]
    fn crossings_by_octree(&self, p: Vec3, scratch: &mut Scratch) -> i32 {
        let mut count = 0;
        let above = add(p, [0.0, 0.0, 1.0]);
        self.closest.visit(
            scratch,
            |b| meets(b, p, above, f32::INFINITY),
            |t| {
                let normal = self.normals[t as usize];
                if crossed(normal, &self.closest.corners(t), p) {
                    count += if normal[2] < 0.0 { 1 } else { -1 };
                }
            },
        );
        count
    }

    fn by_normals(&self, p: Vec3, nearest: &Nearest, scratch: &mut Scratch) -> i32 {
        let normal = match nearest.place {
            Place::Vertex(v) => return self.at_vertex(p, v, scratch),
            Place::Edge(a, b) => {
                // the first two triangles the edge has
                self.tiles_of(a)
                    .iter()
                    .filter(|&&t| self.closest.triangle(t).contains(&b))
                    .take(2)
                    .fold([0.0; 3], |sum, &t| add(sum, self.normals[t as usize]))
            }
            Place::Face => self.normals[nearest.triangle as usize],
        };
        if dot(normal, sub(p, nearest.point)) < 0.0 {
            -1
        } else {
            1
        }
    }

    fn tiles_of(&self, v: i32) -> &[u32] {
        let v = v as usize;
        &self.tiles.list[self.tiles.first[v] as usize..self.tiles.first[v + 1] as usize]
    }

    /// Nearest to a vertex: the side of the triangle there that faces the point the most, unless
    /// another triangle stands between its middle and the point.
    fn at_vertex(&self, p: Vec3, v: i32, scratch: &mut Scratch) -> i32 {
        let side = |positive: bool| if positive { 1 } else { -1 };
        let mut sign = 0;
        let mut best = 0.0f32;
        let mut middle = [0.0; 3];
        let mut first = true;
        for &t in self.tiles_of(v) {
            let [a, b, c] = self.closest.corners(t);
            let Some(normal) = triangle_normal(a, b, c) else {
                continue;
            };
            let centre = add(add(a, b), c).map(|v| v / 3.0);
            let along = dot(normal, normalize(sub(p, centre)).0);
            if first || along.abs() > best.abs() {
                sign = side(along > 0.0);
                first = false;
                best = along;
                middle = centre;
            }
        }
        let segment = sub(p, middle);
        let (direction, mut nearest) = normalize(segment);
        // the plane to look at the triangles in: without the axis the segment runs along the most
        let (mut one, mut two) = (0, 1);
        if segment[1].abs() < segment[0].abs() {
            (one, two) = (1, 0);
        }
        if segment[2].abs() < segment[two].abs() {
            two = 2;
        }
        self.closest.visit(
            scratch,
            |b| meets(b, p, middle, 1.0),
            |t| {
                let corners = self.closest.corners(t);
                let normal = self.normals[t as usize];
                let factor = dot(normal, direction);
                if factor == 0.0 {
                    return;
                }
                let d = dot(normal, sub(p, corners[0])) / factor;
                if d > 0.0
                    && d < nearest
                    && in_triangle(&corners, sub(p, scale(direction, d)), one, two)
                {
                    nearest = d;
                    sign = side(dot(normal, segment) > 0.0);
                }
            },
        );
        sign
    }
}

/// Whether the ray upwards from `p` crosses a triangle.
#[inline(always)]
fn crossed(normal: Vec3, corners: &[Vec3; 3], p: Vec3) -> bool {
    normal[2] != 0.0
        && dot(normal, sub(corners[0], p)) / normal[2] > 0.0
        && in_triangle(corners, p, 0, 1)
}

/// Whether a point lies in a triangle as seen along the third axis (`pointInTri`).
#[inline(always)]
fn in_triangle(v: &[Vec3; 3], p: Vec3, one: usize, two: usize) -> bool {
    let mut inside = false;
    for (i, j) in [(0, 2), (1, 0), (2, 1)] {
        if (v[i][one] < p[one]) != (v[j][one] < p[one]) {
            // the edge always the same way round, for the same answer in both of its triangles
            let (a, b) = if v[i][one] < v[j][one] {
                (i, j)
            } else {
                (j, i)
            };
            let height = (v[a][two] - v[b][two]) / (v[a][one] - v[b][one]) * (p[one] - v[b][one])
                + v[b][two];
            inside ^= height > p[two];
        }
    }
    inside
}

/// Whether the line from `start` through `to` meets a box between `start` and `most` times the way
/// to `to` (`rayIntersects`, `lineSegmentIntersects`).
fn meets(bounds: &[[f32; 3]; 3], start: Vec3, to: Vec3, most: f32) -> bool {
    let direction = sub(to, start);
    let (mut low, mut high) = (1.0f32, -1.0f32);
    let mut first = true;
    for i in 0..3 {
        let [below, _, above] = bounds[i];
        if direction[i] != 0.0 {
            let (near, far) = if direction[i] > 0.0 {
                (below, above)
            } else {
                (above, below)
            };
            let near = (near - start[i]) / direction[i];
            let far = (far - start[i]) / direction[i];
            if first {
                first = false;
                (low, high) = (near, far);
            } else {
                if near > low {
                    low = near;
                }
                if far < high {
                    high = far;
                }
            }
            if high < low || high < 0.0 || low > most {
                return false;
            }
        } else if start[i] < below || start[i] > above {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::closest::tests::Random;
    use crate::quick::{Needs, Quick, QuickScratch};
    use larmorx_core::defects::UpstreamDefects;

    /// The grid's crossings against the octree's, on triangles thrown about and points beside,
    /// above and exactly under their vertices and edges.
    #[test]
    fn the_grid_counts_as_the_octree() {
        let mut r = Random(7);
        for round in 0..60 {
            let (points, triangles) = r.surface(20 + round * 7, 60 + round * 40, round % 3 == 0);
            let quick = Quick::new(&points, &triangles, UpstreamDefects::Reproduce);
            let sides = Sides::new(quick.closest(), points.len() / 3, Winding::NonZero);
            let mut scratch = Scratch::default();
            for _ in 0..3000 {
                let p = r.near(&points);
                assert_eq!(
                    sides.crossings(p, &mut scratch),
                    sides.crossings_by_octree(p, &mut scratch),
                    "{p:?}"
                );
            }
        }
    }

    /// The index's answers against the octree's search.
    #[test]
    fn the_index_answers_as_the_octree() {
        let mut r = Random(11);
        for round in 0..60 {
            let (points, triangles) = r.surface(20 + round * 7, 60 + round * 40, round % 3 == 0);
            for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
                let quick = Quick::new(&points, &triangles, mode);
                let mut s = QuickScratch::default();
                let mut exact = Scratch::default();
                for k in 0..2000 {
                    let p = r.near(&points);
                    let limit = [None, Some(0.5), Some(3.0), Some(f32::INFINITY)][k % 4];
                    let theirs = quick.closest().search(p, limit, &mut exact, mode);
                    let show = |a: &(f32, Nearest)| {
                        (
                            a.0.to_bits(),
                            a.1.triangle,
                            a.1.place,
                            a.1.point.map(f32::to_bits),
                        )
                    };
                    let mine = quick.search(p, limit, Needs::Triangle, &mut s);
                    assert_eq!(mine.as_ref().map(show), theirs.as_ref().map(show), "{p:?}");
                    let mine = quick.search(p, limit, Needs::Distance, &mut s);
                    assert_eq!(mine.map(|a| a.0.to_bits()), theirs.map(|a| a.0.to_bits()));
                    let mine = quick.search(p, limit, Needs::Point, &mut s);
                    let point = |a: &(f32, Nearest)| (a.1.place, a.1.point.map(f32::to_bits));
                    assert_eq!(
                        mine.as_ref().map(point),
                        theirs.as_ref().map(point),
                        "{p:?}"
                    );
                }
            }
        }
    }
}
