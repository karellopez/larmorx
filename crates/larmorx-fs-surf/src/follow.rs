// SPDX-License-Identifier: Apache-2.0
//! The faces of points that move a little at a time over a surface that stays: what [`FaceTable::find`] answers, in a small part of its time.
//!
//! What it answers can be said without its voxels: of the faces a point projects into the one with the nearest centroid, within a reach;
//! else the one with the nearest centroid of all, as long as that face is listed where its centroid lies ([`FaceTable::lists_centroid`]).
//! A point that moved a little lies in the face it was in, or in one a few edges away. Which others could hold it too is worked out once for
//! each face ([`Follow::room_of`]): nearly always none for a point well inside it, and none but the faces around its corners for one at its
//! edges. Only for the few faces with other rivals the table is asked. The nearest centroid of all comes from a tree of boxes.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use crate::face_table::{FaceTable, Place, Point, dot, is_beside};
use crate::mesh::{Corner, Lists, Mesh};
use crate::shape::Four;
use crate::threads::{each, filled, pieces};

/// No face.
const NONE: u32 = u32::MAX;
/// A point is well inside a face when no corner's weight is smaller.
const INSIDE: f64 = 0.005;
/// A point is at a face's edges when no corner's weight is further below 0.
const BESIDE: f64 = -1e-5;
/// A weight this far below 0 is below 0 whatever the last digits (and the table's own allowance, 2^-23).
const BELOW: f64 = -1e-6;
/// No face is looked for further away, mm.
const FARTHEST: f64 = 1000.0;
/// The edges a point is followed over at most.
const EDGES: usize = 12;

/// The faces at the leaves, and boxes of their centroids, each half of the one before.
struct Tree {
    /// A node's box, and its faces' first and last place; the halves of node `k` are `2k + 1` and `2k + 2`.
    boxes: Vec<[[f32; 3]; 2]>,
    ranges: Vec<[u32; 2]>,
    faces: Vec<u32>,
}

/// The faces of a leaf.
const LEAF: usize = 8;

impl Tree {
    fn new(centroids: &[[f32; 3]], mut faces: Vec<u32>) -> Tree {
        let mut t = Tree {
            boxes: Vec::new(),
            ranges: Vec::new(),
            faces: Vec::new(),
        };
        let mut depth = 0;
        while faces.len() >> depth > LEAF {
            depth += 1;
        }
        let nodes = (2usize << depth) - 1;
        t.boxes = vec![[[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]]; nodes];
        t.ranges = vec![[0; 2]; nodes];
        t.ranges[0] = [0, faces.len() as u32];
        for k in 0..nodes {
            let [a, b] = t.ranges[k].map(|i| i as usize);
            let own = &mut faces[a..b];
            let [low, high] = &mut t.boxes[k];
            for &f in own.iter() {
                let c = &centroids[f as usize];
                for i in 0..3 {
                    low[i] = low[i].min(c[i]);
                    high[i] = high[i].max(c[i]);
                }
            }
            if 2 * k + 2 < nodes {
                let long = |i: usize| high[i] - low[i];
                let axis = (1..3).fold(0, |a, i| if long(i) > long(a) { i } else { a });
                let half = own.len() / 2;
                if half > 0 {
                    own.select_nth_unstable_by(half, |f, g| {
                        let c = |f: &u32| centroids[*f as usize][axis];
                        c(f).total_cmp(&c(g))
                    });
                }
                let middle = (a + half) as u32;
                t.ranges[2 * k + 1] = [a as u32, middle];
                t.ranges[2 * k + 2] = [middle, b as u32];
            }
        }
        t.faces = faces;
        t
    }

    /// The square of the distance from a point to a node's box.
    #[inline(always)]
    fn far(&self, k: usize, p: &Point) -> f64 {
        let [low, high] = &self.boxes[k];
        (0..3).fold(0.0, |s, i| {
            let d = (f64::from(low[i]) - p[i])
                .max(p[i] - f64::from(high[i]))
                .max(0.0);
            s + d * d
        })
    }

    /// Every face whose centroid may lie within the square distance `most()` of a point; `most` may fall as faces are seen.
    fn within(&self, p: &Point, mut most: impl FnMut(Option<u32>) -> f64) {
        if self.faces.is_empty() {
            return;
        }
        let nodes = self.boxes.len();
        let mut open = [0usize; 64];
        let mut count = 1;
        while count > 0 {
            count -= 1;
            let k = open[count];
            if self.far(k, p) > most(None) {
                continue;
            }
            if 2 * k + 2 < nodes {
                let (a, b) = (2 * k + 1, 2 * k + 2);
                // (the nearer half first)
                let (near, away) = if self.far(a, p) <= self.far(b, p) {
                    (a, b)
                } else {
                    (b, a)
                };
                open[count] = away;
                open[count + 1] = near;
                count += 2;
            } else {
                let [a, b] = self.ranges[k];
                for &f in &self.faces[a as usize..b as usize] {
                    most(Some(f));
                }
            }
        }
    }
}

/// Table faces that stay where they are, asked again and again about the same points a little further.
pub struct Follow<'a> {
    table: &'a FaceTable,
    faces: &'a [[u32; 3]],
    corners: &'a Lists<Corner>,
    at: &'a [Four],
    /// The faces the table holds.
    held: Vec<bool>,
    /// The face beyond the edge across from each corner.
    beyond: Vec<[u32; 3]>,
    /// How far from its plane, mm, a point of a face may lie and be in no face that shares no corner with it: 0 where one of those may hold it
    /// too, a number below 0 where a point well inside may lie in one that shares a corner, no number where nobody has asked yet.
    room: Vec<AtomicU32>,
    /// Which faces the table may miss.
    odd: Vec<bool>,
    tree: Tree,
    radius: f64,
}

impl<'a> Follow<'a> {
    /// For points on a ball of this radius, mm; `there`: the faces of the mesh at `at` that the table holds. Made ready on `threads` threads.
    pub fn new(
        table: &'a FaceTable,
        mesh: &'a Mesh,
        at: &'a [Four],
        there: impl Fn(usize) -> bool + Sync,
        radius: f64,
        threads: usize,
    ) -> Follow<'a> {
        let faces = mesh.faces();
        let held: Vec<bool> = filled(threads, faces.len(), there);
        let list: Vec<u32> = (0..faces.len() as u32)
            .filter(|&f| held[f as usize])
            .collect();
        let mut beyond = vec![[NONE; 3]; faces.len()];
        each(threads, pieces(&mut beyond, 4096), |(first, to)| {
            for (f, to) in (first..).zip(to).filter(|(f, _)| held[*f]) {
                let own = &faces[f];
                for k in 0..3 {
                    let (a, b) = (own[(k + 1) % 3], own[(k + 2) % 3]);
                    let others = mesh.corners().of(a as usize).iter().map(|c| c.face());
                    let mut others =
                        others.filter(|&g| g != f && held[g] && faces[g].contains(&b));
                    to[k] = others.next().map_or(NONE, |g| g as u32);
                }
            }
        });
        let odd = filled(threads, faces.len(), |f| {
            held[f] && !table.lists_centroid(f as u32)
        });
        let nobody = f32::NAN.to_bits();
        Follow {
            table,
            faces,
            corners: mesh.corners(),
            at,
            held,
            beyond,
            room: faces.iter().map(|_| AtomicU32::new(nobody)).collect(),
            odd,
            tree: Tree::new(&table.centroids, list),
            radius,
        }
    }

    /// Whether a face that [`Follow::place`] found for a point with a longer reach is what it finds with this one.
    pub fn is_within(&self, face: u32, p: [f32; 3], reach: i32) -> bool {
        self.square(face, &p.map(f64::from)).sqrt() <= self.limit(reach)
    }

    fn limit(&self, reach: i32) -> f64 {
        f64::from(reach).min(f64::from(reach) * self.table.wide())
    }

    /// The square of the distance from a point to a face's centroid.
    #[inline(always)]
    fn square(&self, f: u32, p: &Point) -> f64 {
        let c = &self.table.centroids[f as usize];
        let d = [
            f64::from(c[0]) - p[0],
            f64::from(c[1]) - p[1],
            f64::from(c[2]) - p[2],
        ];
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    }

    /// [`Follow::room`] of a face: twice what the ball bulges over it. For each other face whose centroid is near enough to win there is an
    /// edge then which the whole of that space lies beyond.
    #[cold]
    fn room_of(&self, f: u32) -> f32 {
        let plane = self.table.planes[f as usize].as_ref();
        let Some(plane) = plane.filter(|_| !self.odd[f as usize]) else {
            return 0.0;
        };
        let own = &self.faces[f as usize];
        let corners = own.map(|v| {
            let p = &self.at[v as usize];
            [p[0], p[1], p[2]].map(f64::from)
        });
        let far = corners.iter().fold(0f64, |m, c| m.max(self.square(f, c)));
        let room = far / self.radius + 1e-3;
        // the corners of the space where no weight is below `least`
        let ends = |least: f64| -> [Point; 3] {
            std::array::from_fn(|k| {
                let l = [0, 1, 2].map(|i| if i == k { 1.0 - 2.0 * least } else { least });
                std::array::from_fn(|i| (0..3).fold(0.0, |s, c| s + corners[c][i] * l[c]))
            })
        };
        let (inside, whole) = (ends(INSIDE), ends(BESIDE));
        let n = plane.normal();
        let middle = self.table.centroids[f as usize].map(f64::from);
        // (a rival's centroid is nearer to the point than this one's, which lies no further than a corner)
        let most = (2.0 * (far.sqrt() + room)).powi(2) * 1.001;
        let (mut alone, mut apart) = (true, true);
        self.tree.within(&middle, |g| {
            if let Some(g) = g
                && apart
                && g != f
                && self.square(g, &middle) <= most
                // (nothing lies in a face whose corners are on a line)
                && let Some(other) = &self.table.planes[g as usize]
                && let Some(slopes) = other.slopes()
            {
                let shared = self.faces[g as usize].iter().any(|v| own.contains(v));
                if alone || !shared {
                    let ends = if shared { &inside } else { &whole };
                    let at = ends.map(|q| other.weights(q).unwrap_or([0.0; 3]));
                    let beyond = (0..3).any(|k| {
                        let up = room * dot(slopes[k], n).abs();
                        at.iter().all(|l| l[k] + up < BELOW)
                    });
                    alone &= beyond;
                    apart &= beyond || shared;
                }
            }
            // (one such rival is enough)
            if apart { most } else { -1.0 }
        });
        match (apart, alone) {
            (true, true) => room as f32,
            (true, false) => -room as f32,
            _ => 0.0,
        }
    }

    /// Of the faces around the corners of face `f` that hold a point the one with the nearest centroid; `Err`: two are as near, or the table
    /// may miss it.
    fn around(&self, f: u32, q: &Point, limit: f64) -> Result<Option<Place>, ()> {
        let own = &self.faces[f as usize];
        let mut best = (f64::INFINITY, None);
        for (k, &v) in own.iter().enumerate() {
            for c in self.corners.of(v as usize) {
                let g = c.face();
                let d = self.square(g as u32, q);
                if d > best.0 || !self.held[g] {
                    continue;
                }
                // (seen from a corner before)
                if k > 0 && self.faces[g].iter().any(|w| own[..k].contains(w)) {
                    continue;
                }
                let plane = self.table.planes[g].as_ref();
                let weights = plane.and_then(|t| t.weights(*q));
                if let Some(weights) = weights.filter(|l| !is_beside(l)) {
                    if d == best.0 {
                        return Err(());
                    }
                    let face = g as u32;
                    best = (d, Some(Place { face, weights }));
                }
            }
        }
        match best.1 {
            Some(b) if self.odd[b.face as usize] => Err(()),
            found => Ok(found.filter(|_| best.0.sqrt() <= limit)),
        }
    }

    /// The face a point projects into with the nearest centroid, within `reach` mm and as many voxels; else, and `false` with it, the face
    /// with the nearest centroid of all, a third of each corner where the point lies beside it. `last`: the face to begin with.
    pub fn place(&self, last: u32, p: [f32; 3], reach: i32) -> Option<(Place, bool)> {
        let q = p.map(f64::from);
        let limit = self.limit(reach);
        let (mut lost, mut inside) = (true, true);
        let mut f = last;
        for _ in 0..EDGES {
            let plane = self.table.planes.get(f as usize).and_then(Option::as_ref);
            let Some((plane, weights)) = plane.and_then(|p| Some((p, p.weights(q)?))) else {
                break;
            };
            let least = usize::from(weights[0] >= weights[1]);
            let least = if weights[2] < weights[least] {
                2
            } else {
                least
            };
            if weights[least] <= BELOW {
                f = self.beyond[f as usize][least];
                continue;
            }
            lost = false;
            if !self.held[f as usize] {
                break;
            }
            let own = &self.room[f as usize];
            let mut room = f32::from_bits(own.load(Relaxed));
            if room.is_nan() {
                room = self.room_of(f);
                own.store(room.to_bits(), Relaxed);
            }
            // (at a corner the height can be 0 too)
            if room == 0.0 || plane.height(q).abs() > f64::from(room.abs()) {
                break;
            }
            if room > 0.0 && weights[least] >= INSIDE {
                if self.square(f, &q).sqrt() <= limit {
                    return Some((Place { face: f, weights }, true));
                }
            } else if let Ok(found) = self.around(f, &q, limit) {
                if let Some(found) = found {
                    return Some((found, true));
                }
                inside = false;
            }
            break;
        }
        // (far from every face: none it lies in is within the reach)
        let mut nearest = None;
        if lost {
            nearest = self.nearest(last, &q);
            if let Some((square, f)) = nearest
                && square.sqrt() > limit
                && !self.odd[f as usize]
            {
                return Some((self.beside(f, q), false));
            }
        }
        let inside = inside.then(|| self.table.find(p, reach.into(), Some(reach), true));
        if let Some(found) = inside.flatten() {
            return Some((found, true));
        }
        let all = match nearest.or_else(|| self.nearest(last, &q)) {
            Some((_, f)) if !self.odd[f as usize] => Some(self.beside(f, q)),
            _ => self.table.find(p, FARTHEST, None, false),
        };
        all.map(|place| (place, false))
    }

    /// A point's place in a face it may lie beside.
    fn beside(&self, face: u32, q: Point) -> Place {
        let plane = self.table.planes[face as usize].as_ref();
        let weights = plane.and_then(|t| t.weights(q)).filter(|l| !is_beside(l));
        Place {
            face,
            weights: weights.unwrap_or([1.0 / 3.0; 3]),
        }
    }

    /// The face with the nearest centroid of all, and the square of its distance; none where two are as near (the order of the table's voxels
    /// decides then).
    fn nearest(&self, last: u32, q: &Point) -> Option<(f64, u32)> {
        let mut best = (f64::INFINITY, NONE);
        let mut twice = false;
        if self.held.get(last as usize) == Some(&true) {
            best = (self.square(last, q), last);
        }
        self.tree.within(q, |f| {
            if let Some(f) = f.filter(|&f| f != best.1) {
                let d = self.square(f, q);
                if d < best.0 {
                    (best, twice) = ((d, f), false);
                } else if d == best.0 {
                    twice = true;
                }
            }
            best.0
        });
        (!twice && best.0.sqrt() <= FARTHEST).then_some(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball of `n` rings of `2 n` vertices and two poles.
    fn ball(n: u32, radius: f32) -> (Mesh, Vec<Four>) {
        let round = 2 * n;
        let at = |r: u32, a: u32| 2 + r * round + a % round;
        let mut places = vec![[0.0, 0.0, radius, 0.0], [0.0, 0.0, -radius, 0.0]];
        let mut faces = Vec::new();
        for r in 0..n {
            let (s, c) = ((r + 1) as f32 * std::f32::consts::PI / (n + 1) as f32).sin_cos();
            for a in 0..round {
                let (y, x) =
                    ((a as f32 + 0.5 * r as f32) * std::f32::consts::PI / n as f32).sin_cos();
                places.push([radius * s * x, radius * s * y, radius * c, 0.0]);
                if r + 1 < n {
                    faces.push([at(r, a), at(r + 1, a), at(r, a + 1)]);
                    faces.push([at(r, a + 1), at(r + 1, a), at(r + 1, a + 1)]);
                }
            }
        }
        for a in 0..round {
            faces.push([0, at(0, a), at(0, a + 1)]);
            faces.push([1, at(n - 1, a + 1), at(n - 1, a)]);
        }
        (Mesh::new(places.len(), faces), places)
    }

    /// Points that wander over a ball with folds and holes: every answer is the table's.
    #[test]
    fn beside_the_table() {
        let mut state = 5u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        for (noise, hole, wide) in [
            (0.0, 0.0, 1.0),
            (0.3, 0.0, 1.0),
            (1.2, 0.1, 0.7),
            (0.4, 0.9, 1.3),
            // (faces far wider than the voxels, and than the reach)
            (0.02, 0.0, 0.2),
            (0.1, 0.2, 0.15),
            // (folded over itself nearly everywhere)
            (4.0, 0.0, 1.0),
        ] {
            let (mesh, mut at) = ball(if wide < 0.5 { 7 } else { 24 }, 20.0);
            for p in &mut at {
                for c in &mut p[..3] {
                    *c += noise * (draw() - 0.5);
                }
                let long = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                p[..3].iter_mut().for_each(|c| *c *= 20.0 / long);
            }
            let there: Vec<bool> = mesh.faces().iter().map(|_| draw() >= hole).collect();
            let table = FaceTable::new(&mesh, &at, wide, |f| there[f], 1);
            let follow = Follow::new(&table, &mesh, &at, |f| there[f], 20.0, 2);
            let (mut quick, mut asked) = (0, 0);
            for p in &at {
                let mut q = [p[0], p[1], p[2]];
                let mut last = 0;
                for step in [0.0, 0.05, 0.3, 0.3, 2.0, 0.2, 9.0] {
                    for c in &mut q {
                        *c += step * (draw() - 0.5);
                    }
                    let long = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
                    q = q.map(|c| c * (20.0 / long));
                    for reach in [4, 8] {
                        let inside = table.find(q, reach.into(), Some(reach), true);
                        let all = || table.find(q, FARTHEST, None, false);
                        let want = inside.or_else(all).unwrap();
                        let (got, within) = follow.place(last, q, reach).unwrap();
                        let same = got == want && within == inside.is_some();
                        assert!(same, "{noise} {hole}: {q:?} from {last}: {got:?}");
                        asked += 1;
                        let room = follow.room[got.face as usize].load(Relaxed);
                        quick += u32::from(f32::from_bits(room).abs() > 0.0);
                        last = got.face;
                    }
                }
            }
            // (at the corners themselves, on the table's own places)
            for (v, p) in at.iter().enumerate() {
                let q = [p[0], p[1], p[2]];
                for c in mesh.corners().of(v).iter().filter(|c| there[c.face()]) {
                    let inside = table.find(q, 8.0, Some(8), true);
                    let want = inside.or_else(|| table.find(q, FARTHEST, None, false));
                    let got = follow.place(c.face() as u32, q, 8);
                    assert_eq!(got.map(|g| g.0), want, "{noise} {hole}: corner {v}");
                }
            }
            assert!(
                noise > 0.4 || hole > 0.0 || quick * 2 > asked,
                "{quick} of {asked}"
            );
        }
    }
}
