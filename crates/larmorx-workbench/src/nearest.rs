// SPDX-License-Identifier: Apache-2.0
//! The triangle of a surface nearest to a point, by a straight distance, and the nearest point's weights
//! in it: what the resampling commands, `-surface-sphere-project-unproject` and the distances to a
//! surface rest on.
//!
//! The triangles stand in the order of a space-filling curve, eight to a leaf; eight neighbouring leaves
//! make a node with their boxes, eight nodes the next one, up to the top. So the tree is a few flat
//! arrays without a pointer, and boxes and triangles are looked at eight at a time, in the processor's
//! widest vectors. Points are asked in the order of the same curve, each beginning with the leaf that
//! held the answer to the one before it: nearly all other boxes are farther away than that, and are never
//! opened.
//!
//! **Which numbers.** A triangle has a frame of its own in single precision: its first corner, the
//! direction to its second one, and the direction across to its third. A point goes to its foot in that
//! frame; inside the triangle the shares are the areas between the foot and two corners each, outside
//! they follow from the foot on the nearest edge. Workbench's own numbers on triangles as thin as a
//! thousandth of their length show this arithmetic (measured 2026-12-24 with the official program: equal
//! to 1e-6, where exact geometry is 7e-3 away), so on these too the answers are the same.
//!
//! The answer is the triangle at the least distance, of equal ones the one with the lowest number: it
//! depends neither on the order of the points nor on the threads.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

/// Lanes of a leaf and of a node.
const LANES: usize = 8;

/// Points that one thread takes at a time.
const SOME: usize = 512;

/// A triangle whose height is no more than this share of its longest side has no inside (WB-25).
const FLAT: f64 = 1e-6;

/// Eight triangles, lane by lane: each one's [`Frame`] and number (`u32::MAX`: an empty lane, far away
/// from everything).
#[derive(Clone)]
struct Leaf {
    corner: [[f32; LANES]; 3],
    along: [[f32; LANES]; 3],
    across: [[f32; LANES]; 3],
    /// The second corner's and the third one's coordinates in the frame.
    second: [f32; LANES],
    third: [[f32; LANES]; 2],
    triangle: [u32; LANES],
}

/// A triangle in its own plane: its first corner, the direction to its second one, and the one at right
/// angles to it on the side of the third.
#[derive(Clone, Copy, Debug)]
struct Frame {
    corner: V3,
    along: V3,
    across: V3,
    second: f32,
    third: [f32; 2],
}

/// The boxes of eight nodes of the level below: their least and greatest coordinates.
#[derive(Clone)]
struct Node {
    low: [[f32; LANES]; 3],
    high: [[f32; LANES]; 3],
}

const EMPTY: Node = Node {
    low: [[f32::INFINITY; LANES]; 3],
    high: [[f32::NEG_INFINITY; LANES]; 3],
};

/// How a triangle without an inside counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flat {
    /// As its edges, which are its longest one.
    Edges,
    /// As its edges too, but as the half-line from its first two corners through the third when those two
    /// are at one place, as Workbench has it (WB-11).
    HalfLine,
}

/// A surface's triangles, ready to be asked for the nearest one.
pub struct Nearest<'a> {
    points: &'a [[f32; 3]],
    triangles: &'a [[i32; 3]],
    leaves: Vec<Leaf>,
    /// From the nodes over the leaves up to the one at the top.
    levels: Vec<Vec<Node>>,
    /// Triangles without an inside.
    flat: Vec<u32>,
    /// Triangles that count as half-lines: they are in no leaf.
    half_lines: Vec<u32>,
}

/// The place on a surface nearest to a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub triangle: u32,
    /// The shares of the triangle's three vertices.
    pub weights: [f32; 3],
    /// How far the place is from the point.
    pub distance: f32,
}

type V3 = [f32; 3];

#[inline(always)]
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline(always)]
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A vector's direction and length; no direction (0) without a length.
fn unit(a: V3) -> (V3, f32) {
    let l = dot(a, a).sqrt();
    if l > 0.0 {
        (a.map(|v| v / l), l)
    } else {
        ([0.0; 3], 0.0)
    }
}

impl Frame {
    fn of([a, b, c]: [V3; 3]) -> Frame {
        let (along, second) = unit(sub(b, a));
        let to = sub(c, a);
        let x = dot(to, along);
        let (across, y) = unit([
            to[0] - along[0] * x,
            to[1] - along[1] * x,
            to[2] - along[2] * x,
        ]);
        Frame {
            corner: a,
            along,
            across,
            second,
            third: [x, y],
        }
    }

    /// A point's place in the frame, and its foot in the triangle's plane.
    fn foot(&self, p: V3) -> ([f32; 2], V3) {
        let to = sub(p, self.corner);
        let (x, y) = (dot(to, self.along), dot(to, self.across));
        (
            [x, y],
            std::array::from_fn(|k| self.corner[k] + self.along[k] * x + self.across[k] * y),
        )
    }

    /// Whether a place in the frame is inside the triangle.
    fn holds(&self, [x, y]: [f32; 2]) -> bool {
        let [cx, cy] = self.third;
        y > 0.0 && cy * x - cx * y > 0.0 && (cx - self.second) * y - cy * (x - self.second) > 0.0
    }
}

/// The share of `b` at the place of the edge from `a` to `b` nearest to `p`.
fn share(p: V3, a: V3, b: V3) -> f32 {
    let side = sub(b, a);
    let s = dot(sub(p, a), side) / dot(side, side);
    // (an edge without a length is its first end)
    if s > 0.0 { s.min(1.0) } else { 0.0 }
}

/// The place of a point along the curve: ten bits of each coordinate, one after the other (Morton).
fn along(p: [f32; 3], low: [f32; 3], scale: [f32; 3]) -> u32 {
    let spread = |v: f32| {
        // (NaN becomes 0)
        let mut x = (v as i32).clamp(0, 1023) as u32;
        x = (x | x << 16) & 0x0300_00ff;
        x = (x | x << 8) & 0x0300_f00f;
        x = (x | x << 4) & 0x030c_30c3;
        (x | x << 2) & 0x0924_9249
    };
    (0..3).fold(0, |code, k| code | spread((p[k] - low[k]) * scale[k]) << k)
}

/// The box around points, and what brings its sides to the curve's steps.
fn frame(points: impl Iterator<Item = [f32; 3]>) -> ([f32; 3], [f32; 3]) {
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for p in points {
        for k in 0..3 {
            if p[k].is_finite() {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
    }
    // (one step for all three axes, so that a flat box is not cut across)
    let side = (0..3)
        .map(|k| high[k] - low[k])
        .fold(f32::MIN_POSITIVE, f32::max);
    (low, [1024.0 / side; 3])
}

/// The numbers of `points` in the order of the curve.
fn sorted(points: &[[f32; 3]]) -> Vec<u32> {
    let (low, scale) = frame(points.iter().copied());
    let mut order: Vec<u64> = points
        .par_iter()
        .with_min_len(1 << 14)
        .enumerate()
        .map(|(i, &p)| u64::from(along(p, low, scale)) << 32 | i as u64)
        .collect();
    order.par_sort_unstable();
    order.into_iter().map(|o| o as u32).collect()
}

impl Leaf {
    fn put(&mut self, i: usize, triangle: u32, f: &Frame) {
        for k in 0..3 {
            self.corner[k][i] = f.corner[k];
            self.along[k][i] = f.along[k];
            self.across[k][i] = f.across[k];
        }
        self.second[i] = f.second;
        self.third[0][i] = f.third[0];
        self.third[1][i] = f.third[1];
        self.triangle[i] = triangle;
    }
}

const NO_TRIANGLES: Leaf = Leaf {
    corner: [[f32::INFINITY; LANES]; 3],
    along: [[0.0; LANES]; 3],
    across: [[0.0; LANES]; 3],
    second: [0.0; LANES],
    third: [[0.0; LANES]; 2],
    triangle: [u32::MAX; LANES],
};

/// The least and the greatest coordinates of something.
type Box3 = (V3, V3);

fn around(points: impl IntoIterator<Item = V3>) -> Box3 {
    points.into_iter().fold(
        ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
        |(low, high), p| {
            (
                std::array::from_fn(|k| low[k].min(p[k])),
                std::array::from_fn(|k| high[k].max(p[k])),
            )
        },
    )
}

impl<'a> Nearest<'a> {
    /// The search structure of a surface.
    pub fn new(points: &'a [[f32; 3]], triangles: &'a [[i32; 3]], flat: Flat) -> Nearest<'a> {
        let corners = |t: u32| triangles[t as usize].map(|v| points[v as usize]);
        let middles: Vec<V3> = triangles
            .par_iter()
            .with_min_len(1 << 14)
            .map(|t| {
                let [a, b, c] = t.map(|v| points[v as usize]);
                std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0)
            })
            .collect();
        let thin: Vec<u32> = (0..triangles.len() as u32)
            .into_par_iter()
            .with_min_len(1 << 14)
            .filter(|&t| longest(corners(t)).is_some())
            .collect();
        let halved = |&t: &u32| flat == Flat::HalfLine && corners(t)[0] == corners(t)[1];
        let half_lines: Vec<u32> = thin.iter().copied().filter(halved).collect();
        let mut order = sorted(&middles);
        order.retain(|t| half_lines.binary_search(t).is_err());
        let (leaves, boxes): (Vec<Leaf>, Vec<Box3>) = order
            .par_chunks(LANES)
            .with_min_len(1 << 10)
            .map(|some| {
                let mut leaf = NO_TRIANGLES;
                for (i, &t) in some.iter().enumerate() {
                    let c = corners(t);
                    let ends = thin.binary_search(&t).ok().and_then(|_| longest(c));
                    let frame = match ends {
                        None => Frame::of(c),
                        // (without an inside: its longest edge)
                        Some((a, b)) => Frame {
                            across: [0.0; 3],
                            third: [0.0; 2],
                            ..Frame::of([c[a], c[b], c[b]])
                        },
                    };
                    leaf.put(i, t, &frame);
                }
                (leaf, around(some.iter().flat_map(|&t| corners(t))))
            })
            .unzip();
        let gathered = |below: &[Box3]| -> Vec<Node> {
            let gather = |some: &[Box3]| {
                let mut node = EMPTY;
                for (i, (low, high)) in some.iter().enumerate() {
                    for k in 0..3 {
                        node.low[k][i] = low[k];
                        node.high[k][i] = high[k];
                    }
                }
                node
            };
            below.chunks(LANES).map(gather).collect()
        };
        let mut levels = vec![gathered(&boxes)];
        while levels[levels.len() - 1].len() > 1 {
            let below: Vec<Box3> = levels[levels.len() - 1]
                .iter()
                .map(|n| {
                    let least = |l: [f32; LANES]| l.into_iter().fold(f32::INFINITY, f32::min);
                    let most = |h: [f32; LANES]| h.into_iter().fold(f32::NEG_INFINITY, f32::max);
                    (n.low.map(least), n.high.map(most))
                })
                .collect();
            levels.push(gathered(&below));
        }
        Nearest {
            points,
            triangles,
            leaves,
            levels,
            flat: thin,
            half_lines,
        }
    }

    /// Triangles without an inside.
    pub fn flat(&self) -> &[u32] {
        &self.flat
    }

    /// The place nearest to `p` in triangle `t`.
    pub fn within(&self, p: V3, t: u32) -> Spot {
        let c = self.triangles[t as usize].map(|v| self.points[v as usize]);
        let flat =
            self.flat.binary_search(&t).is_ok() && self.half_lines.binary_search(&t).is_err();
        let mut foot = p;
        if !flat {
            let frame = Frame::of(c);
            let (place, q) = frame.foot(p);
            foot = q;
            if frame.holds(place) || (frame.second == 0.0 && place[1] > 0.0) {
                let to = c.map(|c| sub(c, q));
                let area = |i: usize, j: usize| {
                    let n = cross(to[i], to[j]);
                    dot(n, n).sqrt()
                };
                let areas = [area(1, 2), area(0, 2), area(0, 1)];
                let all = areas[0] + areas[1] + areas[2];
                let r = sub(p, q);
                return Spot {
                    triangle: t,
                    weights: areas.map(|a| a / all),
                    distance: dot(r, r).sqrt(),
                };
            }
        }
        // on the edge nearest to the foot
        let mut best = (f32::INFINITY, [f32::NAN; 3], [0.0; 3]);
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let s = share(foot, c[i], c[j]);
            let (along, side) = unit(sub(c[j], c[i]));
            let at: V3 = std::array::from_fn(|k| c[i][k] + along[k] * (s * side));
            let r = sub(foot, at);
            let far = dot(r, r);
            if far < best.0 {
                let mut weights = [0.0; 3];
                weights[i] = 1.0 - s;
                weights[j] = s;
                best = (far, weights, at);
            }
        }
        let r = sub(p, best.2);
        Spot {
            triangle: t,
            weights: best.1,
            distance: dot(r, r).sqrt(),
        }
    }

    /// The place of the surface nearest to each of `points`.
    pub fn all(&self, points: &[V3]) -> Vec<Spot> {
        let order = sorted(points);
        let largest = |p: &[V3]| p.as_flattened().iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let rounding = 1e-6 * largest(points).max(largest(self.points)).min(1e18);
        let found: Vec<Vec<Spot>> = order
            .par_chunks(SOME)
            .map(|some| {
                wide::run(Search {
                    tree: self,
                    points,
                    some,
                    rounding,
                })
            })
            .collect();
        let mut out = vec![NOWHERE; points.len()];
        for (&i, s) in order.iter().zip(found.into_iter().flatten()) {
            out[i as usize] = s;
        }
        out
    }

    /// The nearest of some triangles, by their distances as Workbench's arithmetic has them.
    fn nearest_of(&self, p: V3, some: impl Iterator<Item = u32>) -> Spot {
        let mut best = NOWHERE;
        for t in some {
            let s = self.within(p, t);
            if s.distance < best.distance || (s.distance == best.distance && t < best.triangle) {
                best = s;
            }
        }
        best
    }
}

/// The answer when no distance is a number.
const NOWHERE: Spot = Spot {
    triangle: 0,
    weights: [f32::NAN; 3],
    distance: f32::INFINITY,
};

/// The two corners farthest from each other, when a triangle has no inside.
fn longest(c: [V3; 3]) -> Option<(usize, usize)> {
    let side = |i: usize, j: usize| {
        let d = sub(c[j], c[i]);
        dot(d, d)
    };
    let sides = [(side(0, 1), 0, 1), (side(1, 2), 1, 2), (side(0, 2), 0, 2)];
    let most = sides
        .into_iter()
        .fold(sides[0], |a, b| if b.0 > a.0 { b } else { a });
    // twice the area is the height times the longest side; what single precision makes 0, or loses in
    // its rounding, is worked out in double precision
    let n = cross(sub(c[1], c[0]), sub(c[2], c[0]));
    if dot(n, n) > 1e-8 * most.0 * most.0 {
        return None;
    }
    let c = c.map(|p| p.map(f64::from));
    let d = |i: usize, j: usize| -> [f64; 3] { std::array::from_fn(|k| c[j][k] - c[i][k]) };
    let (u, v) = (d(0, 1), d(0, 2));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let w = d(most.1, most.2);
    let square = |a: [f64; 3]| a.iter().map(|v| v * v).sum::<f64>();
    (square(n).sqrt() <= FLAT * square(w)).then_some((most.1, most.2))
}

/// The search for some points, given by their numbers in the order of the curve.
struct Search<'a> {
    tree: &'a Nearest<'a>,
    points: &'a [V3],
    some: &'a [u32],
    /// How far two distances may be apart and count as one until they are worked out alone.
    rounding: f32,
}

impl Kernel for Search<'_> {
    type Out = Vec<Spot>;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Vec<Spot> {
        let tree = self.tree;
        let mut out = Vec::with_capacity(self.some.len());
        let mut stack: Vec<(f32, u8, u32)> = Vec::with_capacity(64);
        let mut best = Best {
            distance: f32::INFINITY,
            bound: f32::INFINITY,
            rounding: self.rounding,
            leaf: 0,
            near: Vec::with_capacity(32),
        };
        let top = tree.levels.len();
        for &i in self.some {
            let p = self.points[i as usize];
            let hint = best.leaf;
            best.distance = f32::INFINITY;
            best.bound = f32::INFINITY;
            best.near.clear();
            stack.clear();
            if let Some(leaf) = tree.leaves.get(hint as usize) {
                best.look(p, leaf, hint);
                stack.push((0.0, top as u8, 0));
            }
            while let Some((distance, level, at)) = stack.pop() {
                if distance > best.bound {
                    continue;
                }
                if level == 0 {
                    if at != hint {
                        best.look(p, &tree.leaves[at as usize], at);
                    }
                    continue;
                }
                let far = distances(p, &tree.levels[level as usize - 1][at as usize]);
                // the nearest of them goes onto the stack last
                let from = stack.len();
                for (k, &d) in far.iter().enumerate() {
                    if d <= best.bound {
                        let mut j = stack.len();
                        stack.push((d, level - 1, at * LANES as u32 + k as u32));
                        while j > from && stack[j - 1].0 < d {
                            stack.swap(j - 1, j);
                            j -= 1;
                        }
                    }
                }
            }
            let near = best.near.iter().filter(|n| n.0 <= best.bound).map(|n| n.1);
            out.push(tree.nearest_of(p, near.chain(tree.half_lines.iter().copied())));
        }
        out
    }
}

/// The best answer so far for a point.
struct Best {
    /// The least squared distance.
    distance: f32,
    /// Squared distances up to here may still be the least one.
    bound: f32,
    rounding: f32,
    leaf: u32,
    /// The triangles that were within the bound when they were met.
    near: Vec<(f32, u32)>,
}

impl Best {
    #[inline(always)]
    fn look(&mut self, p: V3, leaf: &Leaf, at: u32) {
        let far = leaf_distances(p, leaf);
        let least = far
            .iter()
            .fold(f32::INFINITY, |a, &b| if b < a { b } else { a });
        if least < self.distance {
            self.distance = least;
            let d = least.sqrt() + self.rounding;
            self.bound = d * d;
            self.leaf = at;
        }
        for (&d, &t) in far.iter().zip(&leaf.triangle) {
            if d <= self.bound && t != u32::MAX {
                self.near.push((d, t));
            }
        }
    }
}

/// The squared distances of a point to a node's boxes (infinite for empty ones).
#[inline(always)]
fn distances(p: V3, node: &Node) -> [f32; LANES] {
    let mut out = [0.0; LANES];
    for k in 0..3 {
        for (o, (&l, &h)) in out.iter_mut().zip(node.low[k].iter().zip(&node.high[k])) {
            let below = l - p[k];
            let above = p[k] - h;
            let d = if below > above { below } else { above };
            let d = if d > 0.0 { d } else { 0.0 };
            *o += d * d;
        }
    }
    out
}

/// The squared distances of a point to a leaf's triangles.
#[inline(always)]
fn leaf_distances(p: V3, leaf: &Leaf) -> [f32; LANES] {
    let mut out = [0.0; LANES];
    for (i, o) in out.iter_mut().enumerate() {
        let at = |l: &[[f32; LANES]; 3]| [l[0][i], l[1][i], l[2][i]];
        let to = sub(p, at(&leaf.corner));
        let (along, across) = (at(&leaf.along), at(&leaf.across));
        let (x, y) = (dot(to, along), dot(to, across));
        // out of the plane
        let r = [
            to[0] - along[0] * x - across[0] * y,
            to[1] - along[1] * x - across[1] * y,
            to[2] - along[2] * x - across[2] * y,
        ];
        // and in it: to each edge, unless the foot is inside
        let (bx, cx, cy) = (leaf.second[i], leaf.third[0][i], leaf.third[1][i]);
        let edge = |x: f32, dx: f32, dy: f32| {
            let s = (x * dx + y * dy) / (dx * dx + dy * dy);
            // (a side without a length gives no number: its end)
            let s = if s > 0.0 { s } else { 0.0 };
            let s = if s < 1.0 { s } else { 1.0 };
            let (u, v) = (x - s * dx, y - s * dy);
            u * u + v * v
        };
        let (ab, ac, bc) = (edge(x, bx, 0.0), edge(x, cx, cy), edge(x - bx, cx - bx, cy));
        let least = if ab < ac { ab } else { ac };
        let least = if bc < least { bc } else { least };
        let inside = (y > 0.0) & (cy * x - cx * y > 0.0) & ((cx - bx) * y - cy * (x - bx) > 0.0);
        *o = dot(r, r) + if inside { 0.0 } else { least };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::parallel::with_threads;

    fn random(seed: &mut u64) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    }

    /// Asked one by one, every triangle for every point.
    #[test]
    fn the_nearest_of_all() {
        let mut seed = 0x9e37_79b9_7f4a_7c15;
        for (n, m, size) in [
            (3, 1, 1.0f32),
            (30, 60, 5.0),
            (300, 900, 40.0),
            (40, 200, 1e-3),
        ] {
            let points: Vec<V3> = (0..n)
                .map(|_| std::array::from_fn(|_| random(&mut seed) * size))
                .collect();
            let mut triangles: Vec<[i32; 3]> = (0..m)
                .map(|_| {
                    let first = ((random(&mut seed) + 1.0) * 0.5 * (n - 2) as f32) as i32;
                    [first, first + 1, first + 2]
                })
                .collect();
            triangles[0] = [2, 1, 0];
            let asked: Vec<V3> = (0..700)
                .map(|_| std::array::from_fn(|_| random(&mut seed) * size * 1.5))
                .collect();
            let tree = Nearest::new(&points, &triangles, Flat::Edges);
            let found = with_threads(1, || tree.all(&asked)).unwrap();
            assert!(found == with_threads(5, || tree.all(&asked)).unwrap());
            for w in wide::widths() {
                let some: Vec<u32> = (0..asked.len() as u32).collect();
                let search = Search {
                    tree: &tree,
                    points: &asked,
                    some: &some,
                    rounding: 1.5e-6 * size,
                };
                assert!(wide::run_at(w, search) == found);
            }
            for (p, f) in asked.iter().zip(&found) {
                assert_eq!(tree.nearest_of(*p, 0..m as u32), *f);
                assert!((f.weights.iter().sum::<f32>() - 1.0).abs() < 1e-6);
                assert!(f.weights.iter().all(|w| (0.0..=1.0).contains(w)));
            }
        }
    }

    #[test]
    fn triangles_without_an_inside() {
        let points = [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
        ];
        for t in [[0, 1, 2], [0, 2, 1], [2, 3, 0], [0, 2, 3]] {
            let triangles = [t];
            let tree = Nearest::new(&points, &triangles, Flat::Edges);
            assert_eq!(tree.flat(), [0]);
            for (p, x) in [
                ([-1.0, 1.0, 0.0], 0.0),
                ([0.5, 1.0, 0.0], 0.5),
                ([1.5, -3.0, 1.0], 1.5),
                ([9.0, 0.0, 0.0], 2.0),
            ] {
                let s = tree.all(&[p])[0];
                let at: f32 = (0..3)
                    .map(|k| s.weights[k] * points[t[k] as usize][0])
                    .sum();
                assert!((at - x).abs() < 1e-6, "{t:?} {p:?} {s:?}");
            }
        }
        // Workbench's half-line: beyond its end too, and nothing at the end itself
        let points = [[1.0, 2.0, 0.3], [1.0, 2.0, 0.3], [2.5, 0.7, 1.1]];
        let triangles = [[0, 1, 2]];
        let tree = Nearest::new(&points, &triangles, Flat::HalfLine);
        assert_eq!(tree.all(&[[9.0, -3.0, 5.0]])[0].weights, [0.5, 0.5, 0.0]);
        assert_eq!(tree.all(&[[0.0, 3.0, 0.0]])[0].weights[2], 0.0);
    }
}
