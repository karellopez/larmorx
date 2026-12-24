// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! [`Closest::search`]'s answers from a faster index: a tree of eight boxes a node over the
//! triangles, near ones together, searched from the triangle nearest to the last point.
//!
//! The answer is the original's to the last bit. The distance to each triangle is worked out as the
//! original does, so its answer is the smallest of them, *m*, whenever its search looks at a triangle
//! that has it. It looks at every triangle of a leaf of its octree whose box is nearer than the best
//! distance so far, which is never below *m*: so a leaf nearer than *m* that holds the triangle
//! settles it. Where rounding leaves that open, or two triangles share *m* and it matters which one
//! came first, the original's own search answers.
//!
//! No triangle is left out by the boxes: the point the original finds on a triangle lies within
//! [`SLACK`] of the triangle's size of the triangle itself (its two axes may be 0.01 from a right
//! angle), and the boxes are that much larger. That is not so for a triangle without an inside that
//! the original gives one (WB-11, WB-25): a surface with such a triangle is searched as the original
//! does.

use larmorx_core::defects::{Defect, UpstreamDefects, WB_11, WB_25};
use rayon::prelude::*;

use crate::closest::{Barycentric, Closest, Frame, Nearest, Place, Scratch};
use crate::maths::{Vec3, add, is_beyond, length, sub};

/// How much larger than its triangle a box is, in the triangle's size, and in the coordinates'.
const SLACK: f32 = 0.05;
const ROUNDING: f32 = 4e-6;
/// The largest coordinate the reasoning above is made for.
const LARGEST: f32 = 1e5;
/// How many children a node has.
const WIDE: usize = 8;

/// Eight boxes, by axis; a missing one is nowhere.
#[derive(Clone, Copy, Debug)]
struct Boxes {
    low: [[f32; WIDE]; 3],
    high: [[f32; WIDE]; 3],
}

impl Boxes {
    const NOWHERE: Boxes = Boxes {
        low: [[f32::INFINITY; WIDE]; 3],
        high: [[f32::NEG_INFINITY; WIDE]; 3],
    };

    fn around(&self) -> (Vec3, Vec3) {
        (
            self.low
                .map(|v| v.into_iter().fold(f32::INFINITY, f32::min)),
            self.high
                .map(|v| v.into_iter().fold(f32::NEG_INFINITY, f32::max)),
        )
    }

    fn set(&mut self, k: usize, (low, high): (Vec3, Vec3)) {
        for i in 0..3 {
            self.low[i][k] = low[i];
            self.high[i][k] = high[i];
        }
    }

    /// The squared distances of a point to the boxes.
    #[inline(always)]
    fn squared(&self, p: Vec3) -> [f32; WIDE] {
        let mut out = [0.0; WIDE];
        for ((low, high), p) in self.low.iter().zip(&self.high).zip(p) {
            for k in 0..WIDE {
                let (below, above) = (low[k] - p, p - high[k]);
                let away = if below > above { below } else { above };
                let away = if away > 0.0 { away } else { 0.0 };
                out[k] += away * away;
            }
        }
        out
    }
}

/// When two triangles are equally near: what of the answer the caller needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Needs {
    /// The distance alone.
    Distance,
    /// The point and whether it is a vertex or an edge, whichever triangle has it.
    Point,
    /// The weights of the triangle's vertices that have one: at a vertex, whichever triangle has it.
    Weights,
    /// The triangle.
    Triangle,
}

/// The mode that is not `mode`.
pub(crate) fn other_mode(mode: UpstreamDefects) -> UpstreamDefects {
    match mode {
        UpstreamDefects::Fix => UpstreamDefects::Reproduce,
        UpstreamDefects::Reproduce => UpstreamDefects::Fix,
    }
}

/// The index.
#[derive(Debug)]
pub(crate) struct Quick<'a> {
    closest: Closest<'a>,
    mode: UpstreamDefects,
    /// The nodes from the lowest level (whose children are triangles) up; empty when a surface is
    /// not one the index can answer for.
    levels: Vec<Vec<Boxes>>,
    /// The triangles, eight for each of the lowest nodes.
    slots: Vec<Slot>,
    /// The triangles of WB-11 and WB-25.
    collapsed: Vec<(u32, &'static Defect)>,
}

/// What one search needs and the next can use again.
#[derive(Debug, Default)]
pub(crate) struct QuickScratch {
    pub exact: Scratch,
    stack: Vec<(f32, u32, u32)>,
    /// The last answer's triangle by its slot, and a leaf of the octree that holds it.
    last: Option<(u32, u32)>,
}

/// Puts triangles that are near each other together, so that every `half` of them from the start is
/// one half of a box, and so on down to a node's own eight.
fn arrange(items: &mut [(Vec3, u32)], half: usize) {
    if items.len() <= WIDE {
        return;
    }
    if half >= items.len() {
        return arrange(items, half / 2);
    }
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for (p, _) in items.iter() {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    let wide = [0, 1, 2].map(|i| high[i] - low[i]);
    let axis = (0..3).fold(0, |a, i| if wide[i] > wide[a] { i } else { a });
    items.select_nth_unstable_by(half, |a, b| {
        a.0[axis].total_cmp(&b.0[axis]).then(a.1.cmp(&b.1))
    });
    let (left, right) = items.split_at_mut(half);
    if half > 4096 {
        rayon::join(|| arrange(left, half / 2), || arrange(right, half / 2));
    } else {
        arrange(left, half / 2);
        arrange(right, half / 2);
    }
}

/// A triangle with what its distances need.
#[derive(Clone, Copy, Debug)]
struct Slot {
    frame: Frame,
    corners: [Vec3; 3],
    ids: [i32; 3],
    triangle: u32,
}

impl<'a> Quick<'a> {
    /// Builds the octree and the index of a surface that has a triangle.
    pub fn new(coordinates: &'a [f32], triangles: &'a [i32], mode: UpstreamDefects) -> Quick<'a> {
        let closest = Closest::new(coordinates, triangles);
        let mut quick = Quick {
            closest,
            mode,
            levels: Vec::new(),
            slots: Vec::new(),
            collapsed: Vec::new(),
        };
        quick.collapsed = quick.closest.collapsed().collect();
        let c = &quick.closest;
        let far = coordinates.iter().any(|&v| is_beyond(v, LARGEST));
        if far || (mode == UpstreamDefects::Reproduce && !quick.collapsed.is_empty()) {
            return quick;
        }
        let largest = coordinates.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let count = triangles.len() / 3;
        let boxes: Vec<(Vec3, Vec3)> = (0..count as u32)
            .into_par_iter()
            .map(|t| {
                let (low, high) = c.bounds(t);
                let more = SLACK * length(sub(high, low)) + ROUNDING * largest;
                (low.map(|v| v - more), high.map(|v| v + more))
            })
            .collect();
        let mut order: Vec<(Vec3, u32)> = boxes
            .iter()
            .zip(0..)
            .map(|((low, high), t)| (add(*low, *high), t))
            .collect();
        arrange(&mut order, count.next_power_of_two() / 2);
        let mut levels = vec![
            order
                .chunks(WIDE)
                .map(|list| {
                    let mut node = Boxes::NOWHERE;
                    for (k, &(_, t)) in list.iter().enumerate() {
                        node.set(k, boxes[t as usize]);
                    }
                    node
                })
                .collect::<Vec<_>>(),
        ];
        while levels[levels.len() - 1].len() > 1 {
            let above = levels[levels.len() - 1]
                .chunks(WIDE)
                .map(|list| {
                    let mut node = Boxes::NOWHERE;
                    for (k, below) in list.iter().enumerate() {
                        node.set(k, below.around());
                    }
                    node
                })
                .collect();
            levels.push(above);
        }
        quick.slots = order
            .par_iter()
            .map(|&(_, triangle)| {
                let corners = c.corners(triangle);
                Slot {
                    frame: Frame::new(corners, mode),
                    corners,
                    ids: c.triangle(triangle),
                    triangle,
                }
            })
            .collect();
        quick.levels = levels;
        quick
    }

    /// The octree and its searches.
    pub fn closest(&self) -> &Closest<'a> {
        &self.closest
    }

    /// Whether a point is one the index can answer for.
    #[inline(always)]
    fn answers(&self, p: Vec3) -> bool {
        !self.levels.is_empty() && p.iter().all(|v| v.abs() <= LARGEST)
    }

    #[inline(always)]
    fn on_slot(&self, p: Vec3, slot: u32) -> (f32, Nearest) {
        let s = &self.slots[slot as usize];
        let (d, place, point) = s.frame.nearest(p, s.ids, s.corners);
        let nearest = Nearest {
            place,
            triangle: s.triangle,
            point,
        };
        (d, nearest)
    }

    /// [`Closest::search`]'s answer, as far as `needs` says.
    #[inline(always)]
    pub fn search(
        &self,
        p: Vec3,
        limit: Option<f32>,
        needs: Needs,
        scratch: &mut QuickScratch,
    ) -> Option<(f32, Nearest)> {
        if self.answers(p) {
            match self.smallest(p, limit, needs, scratch) {
                None if limit.is_some() => return None,
                Some((found, slot, false)) if self.is_reached(p, &found, slot, scratch) => {
                    return Some(found);
                }
                _ => {}
            }
        }
        self.closest.search(p, limit, &mut scratch.exact, self.mode)
    }

    /// Whether the original's search looks at the triangle of the smallest distance.
    #[inline(always)]
    fn is_reached(
        &self,
        p: Vec3,
        found: &(f32, Nearest),
        slot: u32,
        scratch: &mut QuickScratch,
    ) -> bool {
        let (
            d,
            Nearest {
                triangle, point, ..
            },
        ) = *found;
        if let Some((last, leaf)) = scratch.last
            && last == slot
            && self.closest.oct_distance(leaf, p) < d
        {
            return true;
        }
        let leaf = self.closest.leaf_holding(triangle, point);
        if let Some(leaf) = leaf {
            scratch.last = Some((slot, leaf));
        }
        leaf.is_some_and(|leaf| self.closest.oct_distance(leaf, p) < d)
    }

    /// The smallest distance below the limit with one of the triangles that have it, its slot, and
    /// whether another one has it with another answer.
    #[inline(always)]
    fn smallest(
        &self,
        p: Vec3,
        limit: Option<f32>,
        needs: Needs,
        scratch: &mut QuickScratch,
    ) -> Option<((f32, Nearest), u32, bool)> {
        // (a box at just the best distance is opened: its triangle may share it)
        let widened = |d: f32| d * d * 1.000_01 + f32::MIN_POSITIVE;
        let mut best = limit.unwrap_or(f32::INFINITY);
        let mut found: Option<(Nearest, u32)> = None;
        let mut shared = false;
        if let Some((slot, _)) = scratch.last {
            let (d, nearest) = self.on_slot(p, slot);
            if d < best {
                best = d;
                found = Some((nearest, slot));
            }
        }
        let mut within = widened(best);
        let stack = &mut scratch.stack;
        stack.clear();
        stack.push((0.0, self.levels.len() as u32 - 1, 0));
        while let Some((d, level, node)) = stack.pop() {
            if d > within {
                continue;
            }
            let boxes = self.levels[level as usize][node as usize].squared(p);
            if level > 0 {
                let first = stack.len();
                for (k, &d) in boxes.iter().enumerate() {
                    if d < within {
                        // the nearest on top
                        let mut at = stack.len();
                        stack.push((d, level - 1, node * WIDE as u32 + k as u32));
                        while at > first && stack[at - 1].0 < d {
                            stack.swap(at - 1, at);
                            at -= 1;
                        }
                    }
                }
                continue;
            }
            for (k, &d) in boxes.iter().enumerate() {
                if d >= within {
                    continue;
                }
                let slot = node * WIDE as u32 + k as u32;
                let (d, nearest) = self.on_slot(p, slot);
                if d < best {
                    best = d;
                    within = widened(d);
                    found = Some((nearest, slot));
                    shared = false;
                } else if d == best
                    && needs != Needs::Distance
                    && let Some((f, other)) = &found
                    && *other != slot
                {
                    let same = match needs {
                        Needs::Weights => {
                            matches!(f.place, Place::Vertex(_)) && f.place == nearest.place
                        }
                        // (inside two triangles at one place, their normals may be opposite)
                        Needs::Point => {
                            f.place == nearest.place
                                && f.place != Place::Face
                                && f.point.map(f32::to_bits) == nearest.point.map(f32::to_bits)
                        }
                        _ => false,
                    };
                    shared |= !same;
                }
            }
        }
        found.map(|(f, slot)| ((best, f), slot, shared))
    }

    /// The defects that give triangles of this surface without an inside one (WB-11, WB-25).
    pub fn defects(&self) -> Vec<&'static Defect> {
        [&WB_11, &WB_25]
            .into_iter()
            .filter(|d| self.collapsed.iter().any(|(_, of)| of.id == d.id))
            .collect()
    }

    /// The other mode's index, where the two may have other answers ([`Quick::defects`]).
    pub fn other(&self, coordinates: &'a [f32], triangles: &'a [i32]) -> Option<Quick<'a>> {
        (!self.collapsed.is_empty())
            .then(|| Quick::new(coordinates, triangles, other_mode(self.mode)))
    }

    /// Whether a triangle without an inside could change an answer at the distance `best` (WB-11,
    /// WB-25): the two ways to look at it differ and one of them is as near.
    #[inline(always)]
    pub fn depends_on_collapsed(&self, p: Vec3, best: f32) -> bool {
        self.collapsed.iter().any(|&(t, _)| {
            let (ids, corners) = (self.closest.triangle(t), self.closest.corners(t));
            let [a, b] = [UpstreamDefects::Fix, UpstreamDefects::Reproduce]
                .map(|mode| Frame::new(corners, mode).nearest(p, ids, corners));
            let bits = |(d, place, point): (f32, Place, Vec3)| {
                (d.to_bits(), place, point.map(f32::to_bits))
            };
            bits(a) != bits(b) && !(a.0 > best && b.0 > best)
        })
    }

    /// Whether any triangle may be nearer to a point than `reach`; `false` is certain.
    #[inline(always)]
    pub fn may_reach(&self, p: Vec3, reach: f32, scratch: &mut QuickScratch) -> bool {
        if !self.answers(p) {
            return true;
        }
        let within = reach * reach * 1.000_01 + f32::MIN_POSITIVE;
        let stack = &mut scratch.stack;
        stack.clear();
        stack.push((0.0, self.levels.len() as u32 - 1, 0));
        while let Some((_, level, node)) = stack.pop() {
            let boxes = self.levels[level as usize][node as usize].squared(p);
            for (k, &d) in boxes.iter().enumerate() {
                if d < within {
                    if level == 0 {
                        return true;
                    }
                    stack.push((d, level - 1, node * WIDE as u32 + k as u32));
                }
            }
        }
        false
    }

    /// The distance and the nearest point as weights of its triangle's vertices
    /// (`barycentricWeights`).
    pub fn barycentric(
        &self,
        p: Vec3,
        needs: Needs,
        scratch: &mut QuickScratch,
    ) -> (f32, Barycentric) {
        let (d, nearest) = self
            .search(p, None, needs, scratch)
            .expect("a surface has a triangle");
        (d, self.closest.weights(&nearest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A triangle whose last two corners are at one place and whose rounding gives it an inside
    /// (WB-25; found by random testing): the original has a point 2.8 away at 0.3 from it.
    #[test]
    fn a_triangle_that_rounding_gives_an_inside() {
        let line = [
            [-1.435_140_6, -1.504_861_4, 2.890_542_5],
            [-1.458_686_1, -2.251_526_6, -7.053_332],
            [-1.458_686_1, -2.251_526_6, -7.053_332],
        ];
        let points: Vec<f32> = line.into_iter().flatten().collect();
        let p = [1.340_999_6, -1.887_499_8, -6.198];
        let mut scratch = QuickScratch::default();
        let [fix, reproduce] = [UpstreamDefects::Fix, UpstreamDefects::Reproduce].map(|mode| {
            let quick = Quick::new(&points, &[0, 1, 2], mode);
            assert_eq!(quick.defects().len(), 1);
            assert_eq!(quick.defects()[0].id, "WB-25");
            let (d, _) = quick
                .search(p, None, Needs::Distance, &mut scratch)
                .expect("a triangle");
            assert!(quick.depends_on_collapsed(p, d));
            assert!(quick.other(&points, &[0, 1, 2]).is_some());
            d
        });
        assert_eq!(reproduce, 0.299_801_44);
        // (from the line between the two places)
        assert!((fix - 2.813_53).abs() < 1e-4, "{fix}");
    }

    /// Triangles in a row of vertices, at whole numbers, whose height comes out as 0 or is seen to be
    /// none: the two modes agree.
    #[test]
    fn triangles_without_an_inside_that_have_none() {
        for corners in [
            [[0.0; 3]; 3],
            [[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [3.0, 6.0, 9.0]],
        ] {
            let points: Vec<f32> = corners.into_iter().flatten().collect();
            assert!(
                Quick::new(&points, &[0, 1, 2], UpstreamDefects::Fix)
                    .defects()
                    .is_empty()
            );
        }
    }
}
