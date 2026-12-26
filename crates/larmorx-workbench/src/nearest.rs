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
//! frame. Inside the triangle the shares are the areas between the foot and two corners each; outside
//! they follow from the nearest place of an edge. A triangle whose frame has no right angle to a
//! hundredth, because it is all but a line, is its three edges. This arithmetic, with the order in which
//! edges are asked, was worked out from the official program's answers alone (2026-12-24: 44,000
//! triangles, thin and flat ones among them, at points around them, on their edges and at their corners;
//! `validation/investigations/workbench-cleanroom/triangle.py`): it gives Workbench's shares bit for bit.
//!
//! The answer is the triangle at the least distance, of equal ones the one with the lowest number: it
//! depends neither on the order of the points nor on the threads. Where equally near triangles give
//! different answers, or one counts that reaches out of its own corners, Workbench's order of asking decides:
//! [`Cells`] has it, made only when it is needed.

use larmorx_core::wide::{self, Kernel};
use std::sync::OnceLock;

use rayon::prelude::*;

use crate::cells::{Cells, Look};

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
    /// The second corner and the third one in space (not a number: the triangle is its edges).
    others: [[[f32; LANES]; 3]; 2],
    /// A bit for each triangle whose own distances err by more than the others': they are worked out one by one.
    loose: u8,
}

/// A triangle in its own plane: its first corner, the direction to its second one, and the one at right
/// angles to it on the side of the third.
#[derive(Clone, Copy, Debug)]
struct Frame {
    corner: V3,
    along: V3,
    across: V3,
    /// The three corners in the frame.
    places: [V2; 3],
    /// The two directions are at right angles, to a hundredth.
    right: bool,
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
    /// As its edges.
    Edges,
    /// As Workbench has it: as its edges too, but where its frame passes for a right one as a half-line
    /// (its first two corners at one place, WB-11) or a half-plane (WB-25).
    AsFound,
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
    /// Those of them that count as half-lines or half-planes: they are in no leaf.
    open: Vec<u32>,
    /// How far the distances of thin triangles may be off, whose two directions are not quite at right angles.
    slack: f32,
    /// Some triangle has a corner that is no place.
    spoilt: bool,
    /// Workbench's order of asking.
    cells: OnceLock<Cells>,
}

/// Which equally near triangles are told apart by the order they are asked in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ties {
    /// None: the distance alone counts.
    Distance,
    /// Those whose nearest places have other corners, or other shares of them.
    Places,
    /// Those whose nearest places are of other parts: a face, an edge, a corner.
    Parts,
}

/// A surface's triangles as straight ways meet them.
pub struct Faces {
    /// Each one's normal, of length 1; 0 without an area.
    pub normals: Vec<V3>,
    /// Those that each axis lies in, but for a little.
    edge_on: [Vec<u32>; 3],
}

impl Faces {
    pub fn new(points: &[V3], triangles: &[[i32; 3]]) -> Faces {
        let normals: Vec<V3> = triangles
            .par_iter()
            .map(|t| normal(&t.map(|v| points[v as usize])))
            .collect();
        let edge_on = std::array::from_fn(|k| {
            let seen = normals.iter().map(|n| n[k].abs() <= 1e-4);
            (0..).zip(seen).filter(|s| s.1).map(|s| s.0).collect()
        });
        Faces { normals, edge_on }
    }
}

/// A triangle's normal: from its second corner's two sides in single precision, else in double precision.
pub fn normal([a, b, c]: &[V3; 3]) -> V3 {
    let (u, v) = (sub(*c, *b).map(f64::from), sub(*a, *b).map(f64::from));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    // (no number from a corner that is none; 0 without an area)
    n.map(|v| {
        if length == 0.0 {
            0.0
        } else {
            (v / length) as f32
        }
    })
}

/// A straight way that may meet triangles.
///
/// Whether it passes a triangle inside the outline is seen along the axis it mostly goes along. From there a
/// triangle that this axis lies in is a line, and nothing but rounding says whether it is met; so the
/// arithmetic is Workbench's to the last bit, worked out from its answers for pairs of triangles, one of them
/// edge-on (2026-12-25, `validation/investigations/workbench-cleanroom/signs.py`).
struct Way {
    from: V3,
    along: V3,
    length: f32,
    /// The axis it mostly goes along, and the two others in the order in which the outline is asked.
    main: usize,
    others: [usize; 2],
}

impl Way {
    fn new(from: V3, to: V3) -> Way {
        let (along, length) = unit(sub(to, from));
        let size = along.map(f32::abs);
        let (mut main, mut others) = (0, [1, 2]);
        if size[1] >= size[0] {
            (main, others[0]) = (1, 0);
        }
        if size[2] >= size[main] {
            (main, others[1]) = (2, main);
        }
        Way {
            from,
            along,
            length,
            main,
            others,
        }
    }

    /// How far away it meets a triangle, and whether that place is outside of the triangle's own box, so that
    /// it is met by rounding alone.
    fn meets(&self, corners: &[V3; 3], normal: V3) -> Option<(f32, bool)> {
        let slope = dot(normal, self.along);
        if slope == 0.0 {
            return None;
        }
        let far = dot(normal, sub(corners[0], self.from)) / slope;
        if !(far >= 0.0) {
            return None;
        }
        let at: V3 = std::array::from_fn(|k| self.from[k] + self.along[k] * far);
        let [i, j] = self.others;
        let mut inside = false;
        for k in 0..3 {
            let (a, b) = (&corners[k], &corners[(k + 1) % 3]);
            if (a[i] < at[i]) != (b[i] < at[i]) {
                let (a, b) = if a[i] < b[i] { (a, b) } else { (b, a) };
                inside ^= (a[j] - b[j]) / (a[i] - b[i]) * (at[i] - b[i]) + b[j] > at[j];
            }
        }
        let (low, high) = around(*corners);
        let beside = (0..3).any(|k| {
            let wide = 1e-6 * (low[k].abs() + high[k].abs());
            at[k] < low[k] - wide || at[k] > high[k] + wide
        });
        inside.then_some((far, beside))
    }
}

/// The place on a surface nearest to a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub triangle: u32,
    /// The shares of the triangle's three vertices.
    pub weights: [f32; 3],
    /// Where in the triangle it is, a bit for each of its corners: all three for its inside, two for an edge, one
    /// for a corner. (A place on an edge can be so near a corner that its share of the other one is 0.)
    pub part: u8,
    /// How far the place is from the point.
    pub distance: f32,
}

type V3 = [f32; 3];
type V2 = [f32; 2];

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

/// A vector's direction and length; one of length 0 is its own direction.
fn unit(a: V3) -> (V3, f32) {
    let l = dot(a, a).sqrt();
    (if l == 0.0 { a } else { a.map(|v| v / l) }, l)
}

fn dot2(a: V2, b: V2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn unit2(a: V2) -> (V2, f32) {
    let l = dot2(a, a).sqrt();
    (if l == 0.0 { a } else { a.map(|v| v / l) }, l)
}

/// All three corners: a place inside.
const INSIDE: u8 = 7;

/// A place of a triangle, its shares and its part.
type Place = (V3, V3, u8);

/// How far a triangle's nearest places may be off, by the angle between its two directions.
fn slack(f: &Frame) -> f32 {
    if !f.right {
        // (it is its edges)
        return 0.0;
    }
    let size = |v: V2| dot2(v, v).sqrt();
    dot(f.along, f.across).abs() * size(f.places[1]).max(size(f.places[2]))
}

/// The edges in the order they are asked: of two that are equally near the first one counts.
const EDGES: [(usize, usize); 3] = [(2, 0), (0, 1), (1, 2)];

/// The share of the edge's first corner `a` at a place on it.
fn share(at: V3, a: V3, b: V3) -> f32 {
    let (along, side) = unit(sub(b, a));
    dot(sub(b, at), along) / side
}

/// Both corners' shares.
fn shares(i: usize, j: usize, first: f32) -> V3 {
    let mut out = [0.0; 3];
    out[i] = first;
    out[j] = 1.0 - first;
    out
}

impl Frame {
    fn of([a, b, c]: [V3; 3]) -> Frame {
        let (second, third) = (sub(b, a), sub(c, a));
        let (along, _) = unit(second);
        let x = dot(third, along);
        let (across, height) = unit(std::array::from_fn(|k| third[k] - along[k] * x));
        let place = |v: V3| [dot(v, along), dot(v, across)];
        // (false too where a number is none: such a triangle keeps its frame, and has no answer)
        let crooked = dot(along, across).abs() > 0.01;
        Frame {
            corner: a,
            along,
            across,
            places: [[0.0; 2], place(second), place(third)],
            right: height != 0.0 && !crooked,
        }
    }

    /// A place in the frame as one in space.
    fn point(&self, at: V2) -> V3 {
        std::array::from_fn(|k| self.corner[k] + (self.along[k] * at[0] + self.across[k] * at[1]))
    }

    /// The place of the triangle nearest to `p`, and the three shares there; `c`: its corners.
    fn nearest(&self, p: V3, c: &[V3; 3]) -> Place {
        let to = sub(p, self.corner);
        let x = [dot(to, self.along), dot(to, self.across)];
        if self.well_inside(x) {
            return self.inside(x, c);
        }
        // (the corner that waits for the edges that follow)
        let mut waits: Option<(f32, Place)> = None;
        for (i, j) in EDGES {
            let (a, b, k) = (self.places[i], self.places[j], self.places[3 - i - j]);
            let (n, side) = unit2([a[0] - b[0], a[1] - b[1]]);
            let from = [x[0] - b[0], x[1] - b[1]];
            let across = [k[0] - b[0], k[1] - b[1]];
            let t = dot2(across, n);
            let inwards = if side == 0.0 {
                across
            } else {
                [across[0] - n[0] * t, across[1] - n[1] * t]
            };
            let outside = dot2(from, inwards) < 0.0;
            if !outside {
                continue;
            }
            if side == 0.0 {
                return (c[j], shares(i, j, 0.0), 1 << j);
            }
            let t = dot2(from, n);
            let (place, there) = if t <= 0.0 {
                (b, (c[j], shares(i, j, 0.0), 1 << j))
            } else if t >= side {
                (a, (c[i], shares(i, j, 1.0), 1 << i))
            } else {
                let at = self.point([b[0] + n[0] * t, b[1] + n[1] * t]);
                return (at, shares(i, j, share(at, c[i], c[j])), 1 << i | 1 << j);
            };
            let far = [x[0] - place[0], x[1] - place[1]];
            let far = dot2(far, far);
            match waits {
                None => waits = Some((far, there)),
                Some(first) if far < first.0 => return there,
                Some(first) => return first.1,
            }
        }
        if let Some((_, there)) = waits {
            return there;
        }
        self.inside(x, c)
    }

    /// Whether a place is so far inside every edge that rounding cannot put it outside.
    fn well_inside(&self, [x, y]: V2) -> bool {
        let [_, [bx, by], [cx, cy]] = self.places;
        let limit = 1e-4 * (bx * bx + cx * cx + cy * cy);
        bx * y - by * x > limit
            && x * cy - y * cx > limit
            && (cx - bx) * (y - by) - (cy - by) * (x - bx) > limit
    }

    /// The shares at a place inside: the areas between it and two corners each, over their sum.
    fn inside(&self, x: V2, c: &[V3; 3]) -> Place {
        let q = self.point(x);
        let to = c.map(|c| sub(c, q));
        let area = |i: usize, j: usize| {
            let n = cross(to[i], to[j]);
            dot(n, n).sqrt()
        };
        let areas = [area(1, 2), area(0, 2), area(0, 1)];
        let all = areas[0] + areas[1] + areas[2];
        (q, areas.map(|a| a / all), INSIDE)
    }
}

/// The place of a triangle's edges nearest to `p`, and the three shares there.
fn nearest_edge(p: V3, c: &[V3; 3]) -> Place {
    let mut best = (f32::INFINITY, (c[0], [f32::NAN; 3], INSIDE));
    for (i, j) in EDGES {
        let (n, side) = unit(sub(c[i], c[j]));
        let t = dot(sub(p, c[j]), n);
        let (at, first, part) = if !(side > 0.0) || t <= 0.0 {
            (c[j], 0.0, 1 << j)
        } else if t >= side {
            (c[i], 1.0, 1 << i)
        } else {
            let at = std::array::from_fn(|k| c[j][k] + n[k] * t);
            (at, share(at, c[i], c[j]), 1 << i | 1 << j)
        };
        let r = sub(p, at);
        let far = dot(r, r);
        if far < best.0 {
            best = (far, (at, shares(i, j, first), part));
        }
    }
    best.1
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

/// Puts triangles, by their middles, into the order of the tree: blocks of `block` triangles, each a whole
/// part of the tree, by halving the box around them across its longest side; then each block alike.
fn arrange(some: &mut [(V3, u32)], block: usize) {
    if some.len() <= LANES {
        return;
    }
    if some.len() <= block {
        return arrange(some, block / LANES);
    }
    let (low, high) = around(some.iter().map(|m| m.0));
    let side = sub(high, low);
    let k = if side[0] >= side[1] && side[0] >= side[2] {
        0
    } else if side[1] >= side[2] {
        1
    } else {
        2
    };
    let half = some.len().div_ceil(block) / 2 * block;
    some.select_nth_unstable_by(half, |a, b| a.0[k].total_cmp(&b.0[k]).then(a.1.cmp(&b.1)));
    let (first, second) = some.split_at_mut(half);
    if first.len() > 1 << 13 {
        rayon::join(|| arrange(first, block), || arrange(second, block));
    } else {
        arrange(first, block);
        arrange(second, block);
    }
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
    /// The place in triangle `i` nearest to `p`, when `p`'s foot is well inside it.
    fn inside(&self, i: usize, p: V3) -> Option<Spot> {
        let at = |l: &[[f32; LANES]; 3]| [l[0][i], l[1][i], l[2][i]];
        let frame = Frame {
            corner: at(&self.corner),
            along: at(&self.along),
            across: at(&self.across),
            places: [
                [0.0; 2],
                [self.second[i], 0.0],
                [self.third[0][i], self.third[1][i]],
            ],
            right: true,
        };
        let to = sub(p, frame.corner);
        let x = [dot(to, frame.along), dot(to, frame.across)];
        let c = [frame.corner, at(&self.others[0]), at(&self.others[1])];
        if c[1][0].is_nan() || !frame.well_inside(x) {
            return None;
        }
        let (q, weights, _) = frame.inside(x, &c);
        let r = sub(p, q);
        Some(Spot {
            triangle: self.triangle[i],
            weights,
            part: INSIDE,
            distance: dot(r, r).sqrt(),
        })
    }

    fn put(&mut self, i: usize, triangle: u32, f: &Frame) {
        for k in 0..3 {
            self.corner[k][i] = f.corner[k];
            self.along[k][i] = f.along[k];
            self.across[k][i] = f.across[k];
        }
        self.second[i] = f.places[1][0];
        self.third[0][i] = f.places[2][0];
        self.third[1][i] = f.places[2][1];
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
    others: [[[f32::NAN; LANES]; 3]; 2],
    loose: 0,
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
        // (a triangle with a corner that is no place is never the nearest one)
        let placed = |t: u32| corners(t).as_flattened().iter().all(|v| v.is_finite());
        let thin: Vec<u32> = (0..triangles.len() as u32)
            .into_par_iter()
            .with_min_len(1 << 14)
            .filter(|&t| longest(corners(t)).1 && placed(t))
            .collect();
        // (their frame passes for one of a triangle with an inside)
        let passes = |&t: &u32| flat == Flat::AsFound && Frame::of(corners(t)).right;
        let open: Vec<u32> = thin.iter().copied().filter(passes).collect();
        let mut order: Vec<(V3, u32)> = middles.into_iter().zip(0..).collect();
        order.retain(|&(_, t)| open.binary_search(&t).is_err() && placed(t));
        let mut block = LANES;
        while block * LANES < order.len() {
            block *= LANES;
        }
        arrange(&mut order, block);
        let largest = points
            .as_flattened()
            .iter()
            .fold(0.0f32, |m, v| if v.abs() > m { v.abs() } else { m });
        let (leaves, boxes): (Vec<Leaf>, Vec<Box3>) = order
            .par_chunks(LANES)
            .with_min_len(1 << 10)
            .map(|some| {
                let mut leaf = NO_TRIANGLES;
                for (i, &(_, t)) in some.iter().enumerate() {
                    let c = corners(t);
                    let mut frame = Frame::of(c);
                    leaf.loose |= u8::from(slack(&frame) > 2.5e-7 * largest) << i;
                    if !frame.right || thin.binary_search(&t).is_ok() {
                        // (its longest edge)
                        let (a, b) = longest(c).0;
                        frame = Frame::of([c[a], c[b], c[b]]);
                        frame.across = [0.0; 3];
                        frame.places[2] = [0.0; 2];
                    }
                    leaf.put(i, t, &frame);
                    if frame.across != [0.0; 3] {
                        for (lanes, c) in leaf.others.iter_mut().zip(&c[1..]) {
                            (0..3).for_each(|k| lanes[k][i] = c[k]);
                        }
                    }
                }
                (leaf, around(some.iter().flat_map(|&(_, t)| corners(t))))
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
            slack: order
                .par_iter()
                .with_min_len(1 << 14)
                .map(|&(_, t)| slack(&Frame::of(corners(t))))
                .reduce(|| 0.0, |a, b| if b > a { b } else { a }),
            flat: thin,
            open,
            spoilt: points.par_iter().any(|p| p.iter().any(|v| !v.is_finite()))
                && !(0..triangles.len() as u32).all(placed),
            cells: OnceLock::new(),
        }
    }

    /// The cells that Workbench's order of asking rests on.
    pub fn cells(&self) -> &Cells {
        // (made on one thread: others may wait for them)
        self.cells
            .get_or_init(|| Cells::divided(self.points, self.triangles))
    }

    /// Whether there are triangles that count as half-lines (WB-11) and as half-planes (WB-25).
    pub fn half_lines(&self) -> [bool; 2] {
        let line = |t: &u32| self.half_line(*t);
        [self.open.iter().any(line), !self.open.iter().all(line)]
    }

    /// Whether any triangle counts as a half-line or a half-plane here.
    pub fn opens(&self) -> bool {
        !self.open.is_empty()
    }

    /// Whether a triangle counts as a half-line here (WB-11).
    pub fn half_line(&self, t: u32) -> bool {
        let [a, b, _] = self.triangles[t as usize];
        self.points[a as usize] == self.points[b as usize] && self.open.binary_search(&t).is_ok()
    }

    /// Triangles without an inside.
    pub fn flat(&self) -> &[u32] {
        &self.flat
    }

    /// Whether Workbench would take one of them for something else than its edges.
    pub fn odd(&self) -> bool {
        let corners = |t: &u32| self.triangles[*t as usize].map(|v| self.points[v as usize]);
        self.flat.iter().any(|t| Frame::of(corners(t)).right)
    }

    /// How many of the places lie on half-lines (WB-11) and on half-planes (WB-25).
    pub fn beyond(&self, spots: &[Spot]) -> [usize; 2] {
        let mut out = [0; 2];
        for s in spots
            .iter()
            .filter(|s| self.open.binary_search(&s.triangle).is_ok())
        {
            let [a, b, _] = self.triangles[s.triangle as usize];
            out[usize::from(self.points[a as usize] != self.points[b as usize])] += 1;
        }
        out
    }

    /// Whether Workbench's own search never ends on this surface, whose cells would be divided without end
    /// (WB-19): it needs 50 triangles or more around one place.
    pub fn crowded(&self) -> bool {
        const PLACES: usize = 1 << 20;
        if self.triangles.len() < 50 {
            return false;
        }
        // (places are told apart by a number from their coordinates' bits: two that share one are looked at
        // for nothing, no more)
        let number = |p: &V3| {
            let bits = p.map(|v| u64::from((v + 0.0).to_bits()));
            let mixed = bits.into_iter().fold(0u64, |n, b| {
                (n ^ b).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
            });
            (mixed >> 40) as usize % PLACES
        };
        let numbers: Vec<u32> = self
            .points
            .par_iter()
            .with_min_len(1 << 14)
            .map(|p| number(p) as u32)
            .collect();
        let mut around = vec![0u8; PLACES];
        let mut most = 0;
        for &v in self.triangles.as_flattened() {
            let n = &mut around[numbers[v as usize] as usize];
            *n = n.saturating_add(1);
            most = most.max(*n);
        }
        most >= 50 && self.cells().endless
    }

    /// The place nearest to `p` in triangle `t`.
    pub fn within(&self, p: V3, t: u32) -> Spot {
        let c = self.triangles[t as usize].map(|v| self.points[v as usize]);
        let frame = Frame::of(c);
        let edges = !frame.right
            || (self.flat.binary_search(&t).is_ok() && self.open.binary_search(&t).is_err());
        let (at, weights, part) = if edges {
            nearest_edge(p, &c)
        } else {
            frame.nearest(p, &c)
        };
        let r = sub(p, at);
        Spot {
            triangle: t,
            // (the last bits can take a share below 0: it is none)
            weights: weights.map(|w| if w < 0.0 { 0.0 } else { w }),
            part,
            distance: dot(r, r).sqrt(),
        }
    }

    /// The first triangle that the way from `p` to `to` meets before its end, as single precision has it: where
    /// the end lies in a triangle, or in several, it may be that one, of equally far ones the first. `faces`:
    /// the surface's triangles as such ways see them.
    pub fn first_met(&self, p: V3, to: V3, faces: &Faces) -> Option<u32> {
        let way = Way::new(p, to);
        let mut best = (way.length, None);
        let look = |t: u32, best: &mut (f32, Option<u32>)| {
            let corners = self.triangles[t as usize].map(|v| self.points[v as usize]);
            let Some((far, beside)) = way.meets(&corners, faces.normals[t as usize]) else {
                return;
            };
            let first = far < best.0 || (far == best.0 && best.1.is_some_and(|b| t < b));
            if first && (!beside || self.cells().along(p, way.along, way.length, t)) {
                *best = (far, Some(t));
            }
        };
        // (what is seen edge-on may count as met far from where it is)
        faces.edge_on[way.main]
            .iter()
            .for_each(|&t| look(t, &mut best));
        let from = p.map(f64::from);
        let along = way.along.map(f64::from);
        let mut stack = vec![(self.levels.len(), 0usize)];
        while let Some((level, at)) = stack.pop() {
            if level == 0 {
                if let Some(leaf) = self.leaves.get(at) {
                    let there = leaf.triangle.iter().filter(|&&t| t != u32::MAX);
                    there.for_each(|&t| look(t, &mut best));
                }
                continue;
            }
            let Some(node) = self.levels[level - 1].get(at) else {
                continue;
            };
            for i in 0..LANES {
                // where the way is inside the box, a little wider
                let (mut first, mut last) = (0.0f64, f64::from(best.0));
                for k in 0..3 {
                    let (l, h) = (f64::from(node.low[k][i]), f64::from(node.high[k][i]));
                    let wide = 1e-6 * (l.abs() + h.abs() + from[k].abs());
                    let (a, b) = (l - wide - from[k], h + wide - from[k]);
                    if along[k] == 0.0 {
                        if a > 0.0 || b < 0.0 || a.is_nan() {
                            first = f64::INFINITY;
                            last = 0.0;
                        }
                    } else {
                        let (x, y) = (a / along[k], b / along[k]);
                        first = first.max(x.min(y));
                        last = last.min(x.max(y));
                    }
                }
                if first <= last {
                    stack.push((level - 1, at * LANES + i));
                }
            }
        }
        best.1
    }

    /// The place of the surface nearest to each of `points`.
    pub fn all(&self, points: &[V3]) -> Vec<Spot> {
        let mut out = self.asked(points, None, Ties::Places);
        // (the first triangle asked counts whatever its distance: when that is no number, no other is nearer)
        let mut look = |spoilt: bool| {
            out.par_iter_mut()
                .zip(points)
                .filter(|(_, p)| spoilt || p.iter().any(|v| !v.is_finite()))
                .for_each(|(s, &p)| {
                    let first = self.cells().first(p).map(|t| self.within(p, t));
                    if let Some(first) = first.filter(|f| f.distance.is_nan()) {
                        *s = first;
                    } else if p.iter().any(|v| !v.is_finite()) {
                        *s = self.in_order(&mut Look::Divided(self.cells()), p, None);
                    }
                });
        };
        if self.spoilt || points.par_iter().any(|p| p.iter().any(|v| !v.is_finite())) {
            look(self.spoilt);
        }
        out
    }

    /// The same where only distances below `limit` count (others may be given all the same, larger ones): no
    /// first triangle without a place then stands in the way of the others.
    pub fn below(&self, points: &[V3], limit: f32, ties: Ties) -> Vec<Spot> {
        self.asked(points, Some(limit), ties)
    }

    fn asked(&self, points: &[V3], limit: Option<f32>, ties: Ties) -> Vec<Spot> {
        let order = sorted(points);
        let largest = |p: &[V3]| p.as_flattened().iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let rounding = 1e-6 * largest(points).max(largest(self.points)).min(1e18) + self.slack;
        let found: Vec<Vec<Spot>> = order
            .par_chunks(SOME)
            .map(|some| {
                wide::run(Search {
                    tree: self,
                    points,
                    some,
                    rounding,
                    ties,
                })
            })
            .collect();
        let mut out = vec![NOWHERE; points.len()];
        let mut later = Vec::new();
        for (&i, s) in order.iter().zip(found.into_iter().flatten()) {
            if s.triangle == LATER {
                later.push(i as usize);
            } else {
                out[i as usize] = s;
            }
        }
        // the points where the order of asking decides
        if later.is_empty() {
            return out;
        }
        if later.len() <= SEVERAL {
            let mut cells = Cells::new(self.points, self.triangles);
            for i in later {
                out[i] = self.in_order(&mut Look::AsNeeded(&mut cells), points[i], limit);
            }
        } else {
            let some: Vec<Spot> = later
                .par_iter()
                .map(|&i| self.in_order(&mut Look::Divided(self.cells()), points[i], limit))
                .collect();
            later.into_iter().zip(some).for_each(|(i, s)| out[i] = s);
        }
        out
    }

    /// The nearest triangle as Workbench's order of asking has it.
    fn in_order(&self, cells: &mut Look, p: V3, limit: Option<f32>) -> Spot {
        let ask = |t: u32| {
            let s = self.within(p, t);
            (s.distance, s)
        };
        cells.nearest(p, limit, ask).map_or(NOWHERE, |b| b.1)
    }

    /// The nearest of some triangles, by their distances as Workbench's arithmetic has them; each by its
    /// leaf and lane. `rounding`: distances that much larger than the least one may be equal to it. Where the
    /// order of asking decides: [`ASK_LATER`].
    fn nearest_of(
        &self,
        p: V3,
        some: impl Iterator<Item = (u32, u8)>,
        rounding: f32,
        ties: Ties,
        found: &mut Vec<Spot>,
    ) -> Spot {
        found.clear();
        found.extend(some.take(MANY + 1).map(|(leaf, i)| {
            let leaf = &self.leaves[leaf as usize];
            let found = leaf.inside(usize::from(i), p);
            found.unwrap_or_else(|| self.within(p, leaf.triangle[usize::from(i)]))
        }));
        if found.len() > MANY || self.open.len() > MANY {
            return ASK_LATER;
        }
        let best = nearer(found.iter().copied());
        // (from an open triangle's cell on, it depends on the order whether it is asked at all)
        let mut open = self.open.iter().map(|&t| self.within(p, t).distance);
        if open.any(|d| !(d > best.distance + rounding)) {
            return ASK_LATER;
        }
        // (all that are as near as each other but for rounding count, whatever their own distances say: those of
        // thin triangles err by more)
        if ties != Ties::Distance && found.len() > 1 {
            let differ = |s: &Spot| match ties {
                Ties::Parts => self.corners(&best) != self.corners(s),
                _ => self.differ(&best, s),
            };
            if found.iter().any(differ) {
                return ASK_LATER;
            }
        }
        best
    }

    /// Whether a place is in a triangle's inside.
    pub fn on_face(&self, s: &Spot) -> bool {
        s.part == INSIDE
    }

    /// The vertices of the part that a place is in, in their order.
    pub fn corners(&self, s: &Spot) -> [i32; 3] {
        let corners = self.triangles[s.triangle as usize];
        let mut out = [0, 1, 2].map(|k| if s.part >> k & 1 == 1 { corners[k] } else { -1 });
        out.sort_unstable_by(|a, b| b.cmp(a));
        out
    }

    /// Whether two triangles' nearest places have other corners, or other shares of them.
    fn differ(&self, a: &Spot, b: &Spot) -> bool {
        if a.triangle == b.triangle {
            return false;
        }
        let shares = |s: &Spot| {
            let corners = self.triangles[s.triangle as usize];
            [0, 1, 2].map(|k| (corners[k], s.weights[k]))
        };
        let (a, b) = (shares(a), shares(b));
        let of = |v: i32, s: &[(i32, f32); 3]| s.iter().find(|c| c.0 == v).map_or(0.0, |c| c.1);
        let other = |a: &[(i32, f32); 3], b: &[(i32, f32); 3]| {
            a.iter().any(|&(v, w)| {
                let there = of(v, b);
                (w != 0.0) != (there != 0.0) || !((w - there).abs() <= 1e-4)
            })
        };
        other(&a, &b) || other(&b, &a)
    }
}

/// For so many points cells are divided as they are needed; for more, all of them at once.
const SEVERAL: usize = 4000;

/// So many triangles near one place, or open ones on a surface, are asked in Workbench's order at once.
const MANY: usize = 64;

/// The least distance's, of equal ones the one of the triangle with the lowest number.
fn nearer(some: impl Iterator<Item = Spot>) -> Spot {
    let mut best = NOWHERE;
    for s in some {
        let first = best.weights[0].is_nan() && best.distance.is_nan();
        if (first && !s.distance.is_nan())
            || s.distance < best.distance
            || (s.distance == best.distance && s.triangle < best.triangle)
        {
            best = s;
        }
    }
    best
}

/// The answer when no distance is a number.
const NOWHERE: Spot = Spot {
    triangle: 0,
    weights: [f32::NAN; 3],
    part: INSIDE,
    distance: f32::NAN,
};

/// The number of no triangle: the point's answer is a matter of the order of asking.
const LATER: u32 = u32::MAX;

const ASK_LATER: Spot = Spot {
    triangle: LATER,
    ..NOWHERE
};

/// The two corners farthest from each other, and whether the triangle has no inside.
fn longest(c: [V3; 3]) -> ((usize, usize), bool) {
    let side = |i: usize, j: usize| {
        let d = sub(c[j], c[i]);
        dot(d, d)
    };
    let sides = [(side(0, 1), 0, 1), (side(1, 2), 1, 2), (side(0, 2), 0, 2)];
    let most = sides
        .into_iter()
        .fold(sides[0], |a, b| if b.0 > a.0 { b } else { a });
    let ends = (most.1, most.2);
    // twice the area is the height times the longest side; what single precision makes 0, or loses in
    // its rounding, is worked out in double precision
    let n = cross(sub(c[1], c[0]), sub(c[2], c[0]));
    if dot(n, n) > 1e-8 * most.0 * most.0 {
        return (ends, false);
    }
    let c = c.map(|p| p.map(f64::from));
    let d = |i: usize, j: usize| -> [f64; 3] { std::array::from_fn(|k| c[j][k] - c[i][k]) };
    let (u, v) = (d(0, 1), d(0, 2));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let w = d(ends.0, ends.1);
    let square = |a: [f64; 3]| a.iter().map(|v| v * v).sum::<f64>();
    (ends, square(n).sqrt() <= FLAT * square(w))
}

/// The search for some points, given by their numbers in the order of the curve.
struct Search<'a> {
    tree: &'a Nearest<'a>,
    points: &'a [V3],
    some: &'a [u32],
    /// How far two distances may be apart and count as one until they are worked out alone.
    rounding: f32,
    ties: Ties,
}

/// Neighbouring points that look for the boxes near them together.
const TOGETHER: usize = 8;

/// So many boxes near some points are still looked through one after the other.
const FEW: usize = 64;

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
        let mut close = Close::default();
        let mut found = Vec::with_capacity(32);
        for group in self.some.chunks(TOGETHER) {
            let first = tree.leaves.get(best.leaf as usize);
            let together = first.is_some_and(|leaf| {
                best.begin();
                best.look(self.points[group[0] as usize], tree, leaf, best.leaf);
                close.gather(
                    tree,
                    group.iter().map(|&i| self.points[i as usize]),
                    best.bound.sqrt(),
                )
            });
            for &i in group {
                let p = self.points[i as usize];
                let hint = best.leaf;
                best.begin();
                if let Some(leaf) = tree.leaves.get(hint as usize) {
                    best.look(p, tree, leaf, hint);
                    if together {
                        for (boxes, nodes) in close.boxes.iter().zip(close.nodes.chunks(LANES)) {
                            let far = distances(p, boxes);
                            for (&d, &node) in far.iter().zip(nodes) {
                                if d <= best.bound {
                                    best.open(p, tree, node, hint);
                                }
                            }
                        }
                    } else {
                        best.descend(p, tree, hint, &mut stack);
                    }
                }
                let near = best.near.iter().filter(|n| n.0 <= best.bound);
                out.push(tree.nearest_of(
                    p,
                    near.map(|n| (n.1, n.2)),
                    0.5 * self.rounding,
                    self.ties,
                    &mut found,
                ));
            }
        }
        out
    }
}

/// The lowest nodes that may hold the nearest triangle of some neighbouring points.
#[derive(Default)]
struct Close {
    nodes: Vec<u32>,
    /// Their boxes, eight at a time.
    boxes: Vec<Node>,
    stack: Vec<(u8, u32)>,
}

impl Close {
    /// Finds them; `reach`: the first point's distance, or more. `false`: they are too many.
    #[inline(always)]
    fn gather(
        &mut self,
        tree: &Nearest,
        points: impl Iterator<Item = V3> + Clone,
        reach: f32,
    ) -> bool {
        self.nodes.clear();
        self.boxes.clear();
        self.stack.clear();
        let (low, high) = around(points);
        let across = sub(high, low);
        // (no point is farther from the surface than the first one and the way to it)
        let reach = reach + dot(across, across).sqrt();
        let limit = reach * reach * (1.0 + 1e-5);
        if !limit.is_finite() {
            return false;
        }
        self.stack.push((tree.levels.len() as u8, 0));
        while let Some((level, at)) = self.stack.pop() {
            if level == 1 {
                self.nodes.push(at);
                if self.nodes.len() > FEW {
                    return false;
                }
                continue;
            }
            let node = &tree.levels[level as usize - 1][at as usize];
            let far = apart(low, high, node);
            let below = tree.levels[level as usize - 2].len() as u32;
            for (k, &d) in far.iter().enumerate() {
                let child = at * LANES as u32 + k as u32;
                if d <= limit && child < below {
                    self.stack.push((level - 1, child));
                }
            }
        }
        for some in self.nodes.chunks(LANES) {
            let mut boxes = EMPTY;
            for (i, &n) in some.iter().enumerate() {
                let node = &tree.levels[0][n as usize];
                for k in 0..3 {
                    boxes.low[k][i] = node.low[k]
                        .iter()
                        .fold(f32::INFINITY, |a, &b| if b < a { b } else { a });
                    boxes.high[k][i] = node.high[k]
                        .iter()
                        .fold(f32::NEG_INFINITY, |a, &b| if b > a { b } else { a });
                }
            }
            self.boxes.push(boxes);
        }
        true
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
    /// The triangles that were within the bound when they were met: distance, leaf and lane.
    near: Vec<(f32, u32, u8)>,
}

impl Best {
    #[inline(always)]
    fn begin(&mut self) {
        self.distance = f32::INFINITY;
        self.bound = f32::INFINITY;
        self.near.clear();
    }

    /// Looks into the leaves of a lowest node that are near enough (`done`: one that was looked at).
    #[inline(always)]
    fn open(&mut self, p: V3, tree: &Nearest, node: u32, done: u32) {
        let far = distances(p, &tree.levels[0][node as usize]);
        for (k, &d) in far.iter().enumerate() {
            let at = node * LANES as u32 + k as u32;
            if d <= self.bound
                && at != done
                && let Some(leaf) = tree.leaves.get(at as usize)
            {
                self.look(p, tree, leaf, at);
            }
        }
    }

    /// Goes down the whole tree, the nearest box first.
    #[inline(always)]
    fn descend(&mut self, p: V3, tree: &Nearest, done: u32, stack: &mut Vec<(f32, u8, u32)>) {
        stack.clear();
        stack.push((0.0, tree.levels.len() as u8, 0));
        while let Some((distance, level, at)) = stack.pop() {
            if distance > self.bound {
                continue;
            }
            if level == 1 {
                self.open(p, tree, at, done);
                continue;
            }
            let far = distances(p, &tree.levels[level as usize - 1][at as usize]);
            let below = tree.levels[level as usize - 2].len() as u32;
            // the nearest of them goes onto the stack last
            let from = stack.len();
            for (k, &d) in far.iter().enumerate() {
                let child = at * LANES as u32 + k as u32;
                if d <= self.bound && child < below {
                    let mut j = stack.len();
                    stack.push((d, level - 1, child));
                    while j > from && stack[j - 1].0 < d {
                        stack.swap(j - 1, j);
                        j -= 1;
                    }
                }
            }
        }
    }

    #[inline(always)]
    fn look(&mut self, p: V3, tree: &Nearest, leaf: &Leaf, at: u32) {
        let mut far = leaf_distances(p, leaf);
        if leaf.loose != 0 {
            for (i, d) in far.iter_mut().enumerate() {
                if leaf.loose >> i & 1 == 1 {
                    *d = tree.within(p, leaf.triangle[i]).distance.powi(2);
                }
            }
        }
        let least = far
            .iter()
            .fold(f32::INFINITY, |a, &b| if b < a { b } else { a });
        if least < self.distance {
            self.distance = least;
            let d = least.sqrt() + self.rounding;
            self.bound = d * d;
            self.leaf = at;
        }
        for (i, (&d, &t)) in far.iter().zip(&leaf.triangle).enumerate() {
            if d <= self.bound && t != u32::MAX {
                self.near.push((d, at, i as u8));
            }
        }
    }
}

/// The squared distances of a point to a node's boxes (infinite for empty ones).
#[inline(always)]
fn distances(p: V3, node: &Node) -> [f32; LANES] {
    let mut out = [0.0; LANES];
    for (p, (low, high)) in p.into_iter().zip(node.low.iter().zip(&node.high)) {
        for (o, (&l, &h)) in out.iter_mut().zip(low.iter().zip(high)) {
            let below = l - p;
            let above = p - h;
            let d = if below > above { below } else { above };
            let d = if d > 0.0 { d } else { 0.0 };
            *o += d * d;
        }
    }
    out
}

/// The squared distances of a box to a node's boxes (infinite for empty ones).
#[inline(always)]
fn apart(low: V3, high: V3, node: &Node) -> [f32; LANES] {
    let mut out = [0.0; LANES];
    for k in 0..3 {
        for (o, (&l, &h)) in out.iter_mut().zip(node.low[k].iter().zip(&node.high[k])) {
            let below = l - high[k];
            let above = low[k] - h;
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
                    ties: Ties::Places,
                };
                let same = |(a, b): (&Spot, &Spot)| a == b || a.triangle == LATER;
                assert!(wide::run_at(w, search).iter().zip(&found).all(same));
            }
            for (p, f) in asked.iter().zip(&found) {
                let all = nearer((0..m as u32).map(|t| tree.within(*p, t)));
                assert_eq!(all.distance, f.distance);
                let again = tree.in_order(&mut Look::Divided(tree.cells()), *p, None);
                assert!(all == *f || again == *f);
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
        let tree = Nearest::new(&points, &triangles, Flat::AsFound);
        assert_eq!(tree.all(&[[9.0, -3.0, 5.0]])[0].weights, [0.5, 0.5, 0.0]);
        assert_eq!(tree.all(&[[0.0, 3.0, 0.0]])[0].weights[2], 0.0);
    }
}
