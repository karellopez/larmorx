// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Whether a point is inside a surface (`include/MRISOBBTree.h`'s `MRISOBBTree`, with
//! `include/utilsmath.h`'s bounding box, normal and eigenvector helpers; queue item 3.5-19).
//!
//! [`ObbTree::build`] is `ConstructTree`: the faces halved again and again (12 levels at most) by a
//! plane across the middle of their oriented box, whose axes are the eigenvectors of the faces'
//! covariance. [`ObbTree::point_inclusion`] is `PointInclusionTest`: a segment from the point
//! through the centre of the surface's first face, as far again beyond it; the first face it
//! crosses says on which side of the surface the point is.
//!
//! FreeSurfer collects every crossing of the segment, over all the boxes it meets, then takes the
//! nearest. Here the boxes are visited nearest first and those that begin beyond the nearest
//! crossing found are left out: the same boxes and faces decide, with the same arithmetic
//! ([`ObbTree::all_crossings`] is FreeSurfer's own list, for a crossing at the point itself and for
//! the tests).

use larmorx_core::vnl_eigen::symmetric_eigensystem;
use larmorx_freesurfer_core::matrix_ops::fzero;

use crate::geomtools::dot;
use crate::par;

/// `maxlevel`.
const MAX_LEVEL: u32 = 12;
/// The room, in voxels, a box is given before it is left out: far above any rounding of a
/// crossing's place (a face's plane is off by some 1e-6 where the face is almost without area).
const ROOM: f64 = 1e-4;
/// The faces of a leaf that share a box ([`ObbTree::first_crossing`]'s first test).
const GROUP: usize = 8;

type V3 = [f64; 3];

/// A node's box: a corner and three axes, the longest first.
#[derive(Clone, Copy, Debug)]
struct Obb {
    corner: V3,
    axes: [V3; 3],
}

/// The tree while it is built.
enum Part {
    /// The faces of a leaf.
    Leaf(Obb, Vec<u32>),
    /// The left and the right part.
    Inner(Obb, Box<Part>, Box<Part>),
    /// A part another thread builds: its number.
    Later(usize),
}

/// A node of the finished tree: the ends of its box along each axis (as projections on the axis),
/// the room along it, and either its two children or its faces.
struct Node {
    axes: [V3; 3],
    lo: V3,
    hi: V3,
    room: V3,
    /// `leaf`: the first face and the end of the faces; else the left and right child.
    a: u32,
    b: u32,
    /// The first of a leaf's boxes in `groups`.
    group: u32,
    leaf: bool,
}

/// A leaf's face: its corners and its normal.
struct LeafFace {
    p: [V3; 3],
    normal: V3,
}

/// `MRISOBBTree`, built.
pub struct ObbTree {
    nodes: Vec<Node>,
    leaf_faces: Vec<LeafFace>,
    /// The box, with its room, of each [`GROUP`] faces of a leaf.
    groups: Vec<[V3; 2]>,
    /// `AABB`: the box of all vertices.
    lo: V3,
    hi: V3,
    /// Every face's corners, in the surface's order.
    faces: Vec<[[f32; 3]; 3]>,
}

/// A node whose faces have no area: FreeSurfer's program ends. The vertices of the node's last face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoArea(pub [i32; 3]);

fn wide(p: &[f32; 3]) -> V3 {
    p.map(f64::from)
}

fn sub(a: &V3, b: &V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

/// `Math::Norm`.
fn norm(x: &V3) -> f64 {
    dot(x, x).sqrt()
}

/// `Math::ComputeNormal(v1, v2, v3)`: the unit normal of `(v3 - v2) x (v1 - v2)`.
fn compute_normal(p: &[V3; 3]) -> V3 {
    let a = sub(&p[2], &p[1]);
    let b = sub(&p[0], &p[1]);
    let mut n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let length = norm(&n);
    if length != 0.0 {
        n = n.map(|x| x / length);
    }
    n
}

/// `GetSortedEigenVectors`: the eigenvectors of the largest, the middle and the smallest value.
fn sorted_eigenvectors(a: &[f64; 9]) -> [V3; 3] {
    let e = symmetric_eigensystem(a, 3);
    let (mut max, mut min) = (0usize, 0usize);
    let mut maxval = f64::from(f32::MIN_POSITIVE);
    let mut minval = f64::from(f32::MAX);
    for (i, &v) in e.values.iter().enumerate() {
        if v > maxval {
            maxval = v;
            max = i;
        }
        if v < minval {
            minval = v;
            min = i;
        }
    }
    // (three equal numbers cannot come from faces with an area: the middle one stays in range)
    let mid = (3 - max - min).min(2);
    [max, mid, min].map(|c| std::array::from_fn(|r| e.vectors[r * 3 + c]))
}

/// What one thread needs to build nodes.
struct Builder<'a> {
    pos: &'a [[f32; 3]],
    faces: &'a [[i32; 3]],
    /// `InsertedPoints`: the last node each vertex was counted for.
    inserted: Vec<u32>,
    count: u32,
    points: Vec<V3>,
}

impl<'a> Builder<'a> {
    fn new(pos: &'a [[f32; 3]], faces: &'a [[i32; 3]]) -> Builder<'a> {
        Builder {
            pos,
            faces,
            inserted: vec![0; pos.len()],
            count: 0,
            points: Vec::new(),
        }
    }

    fn corners(&self, f: u32) -> [V3; 3] {
        self.faces[f as usize].map(|v| wide(&self.pos[v as usize]))
    }

    /// `ComputeOBB`: the faces' area-weighted mean and covariance, its eigenvectors as axes, and the
    /// vertices' extent along each.
    fn compute_obb(&mut self, ids: &[u32]) -> Result<Obb, NoArea> {
        self.count += 1;
        self.points.clear();
        let mut mean = [0.0f64; 3];
        let mut total = 0.0f64;
        // (xx, yy, zz, xy, xz, yz)
        let mut m = [0.0f64; 6];
        const PAIRS: [(usize, usize); 6] = [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)];
        for &f in ids {
            let [p, q, r] = self.corners(f);
            let (d0, d1) = (sub(&q, &p), sub(&r, &p));
            let c: V3 = std::array::from_fn(|k| (p[k] + q[k] + r[k]) / 3.0);
            let xp = [
                d0[1] * d1[2] - d0[2] * d1[1],
                d0[2] * d1[0] - d0[0] * d1[2],
                d0[0] * d1[1] - d0[1] * d1[0],
            ];
            let mass = 0.5 * norm(&xp);
            total += mass;
            for k in 0..3 {
                mean[k] += mass * c[k];
            }
            for (s, (i, j)) in m.iter_mut().zip(PAIRS) {
                *s += mass * (9.0 * c[i] * c[j] + p[i] * p[j] + q[i] * q[j] + r[i] * r[j]) / 12.0;
            }
            for v in self.faces[f as usize] {
                let v = v as usize;
                if self.inserted[v] != self.count {
                    self.inserted[v] = self.count;
                    self.points.push(wide(&self.pos[v]));
                }
            }
        }
        if fzero(total) {
            return Err(NoArea(
                ids.last().map_or([0; 3], |&f| self.faces[f as usize]),
            ));
        }
        let mean = mean.map(|x| x / total);
        let full = [m[0], m[3], m[4], m[3], m[1], m[5], m[4], m[5], m[2]];
        let cov: [f64; 9] = std::array::from_fn(|n| full[n] / total - mean[n / 3] * mean[n % 3]);
        let axes = sorted_eigenvectors(&cov);
        // DistanceToLine(x, mean, mean + axis) for each vertex
        let along = axes.map(|e| {
            let a: V3 = std::array::from_fn(|i| mean[i] + e[i]);
            let p21 = sub(&a, &mean);
            let denom = dot(&p21, &p21);
            (p21, denom)
        });
        let mut tmin = [f64::from(f32::MAX); 3];
        let mut tmax = [-f64::from(f32::MAX); 3];
        for x in &self.points {
            let y = sub(x, &mean);
            for i in 0..3 {
                let t = dot(&along[i].0, &y) / along[i].1;
                if t < tmin[i] {
                    tmin[i] = t;
                }
                if t > tmax[i] {
                    tmax[i] = t;
                }
            }
        }
        Ok(Obb {
            corner: std::array::from_fn(|i| {
                mean[i] + tmin[0] * axes[0][i] + tmin[1] * axes[1][i] + tmin[2] * axes[2][i]
            }),
            axes: std::array::from_fn(|k| axes[k].map(|e| (tmax[k] - tmin[k]) * e)),
        })
    }

    /// The faces of a node shared between its halves: by the first plane across the box (its
    /// longest axis first) that leaves less than 60 % more on one side, else by the best of the
    /// three when it leaves less than 95 %; `None`: a leaf.
    fn split(&self, ids: &[u32], obb: &Obb) -> Option<(Vec<u32>, Vec<u32>)> {
        let p: V3 = std::array::from_fn(|i| {
            obb.corner[i] + obb.axes[0][i] / 2.0 + obb.axes[1][i] / 2.0 + obb.axes[2][i] / 2.0
        });
        let halves = |plane: usize| {
            let mut n = obb.axes[plane];
            let den = norm(&n);
            if den != 0.0 {
                n = n.map(|x| x / den);
            }
            let side = |x: &V3| n[0] * (x[0] - p[0]) + n[1] * (x[1] - p[1]) + n[2] * (x[2] - p[2]);
            let mut l = Vec::with_capacity(ids.len() / 2);
            let mut r = Vec::with_capacity(ids.len() / 2);
            for &f in ids {
                let x = self.corners(f);
                let below = x.iter().filter(|x| side(x) < 0.0).count();
                let left = match below {
                    0 => false,
                    3 => true,
                    _ => {
                        let c: V3 =
                            std::array::from_fn(|i| (0.0 + x[0][i] + x[1][i] + x[2][i]) / 3.0);
                        side(&c) < 0.0
                    }
                };
                if left { l.push(f) } else { r.push(f) }
            }
            let ratio = ((r.len() as f64 - l.len() as f64) / ids.len() as f64).abs();
            (l, r, ratio)
        };
        let (mut best, mut best_plane) = (1.0, 0);
        for plane in 0..3 {
            let (l, r, ratio) = halves(plane);
            if ratio < 0.6 {
                return Some((l, r));
            }
            if ratio < best {
                (best, best_plane) = (ratio, plane);
            }
        }
        (best < 0.95).then(|| {
            let (l, r, _) = halves(best_plane);
            (l, r)
        })
    }

    /// `BuildTreeRecursively`.
    fn build(&mut self, ids: Vec<u32>, level: u32) -> Result<Part, NoArea> {
        let obb = self.compute_obb(&ids)?;
        if level < MAX_LEVEL
            && let Some((l, r)) = self.split(&ids, &obb)
        {
            drop(ids);
            let l = self.build(l, level + 1)?;
            let r = self.build(r, level + 1)?;
            return Ok(Part::Inner(obb, Box::new(l), Box::new(r)));
        }
        Ok(Part::Leaf(obb, ids))
    }

    /// The first levels, down to `depth`, with the parts below them left for other threads.
    fn build_top(
        &mut self,
        ids: Vec<u32>,
        level: u32,
        depth: u32,
        later: &mut Vec<(Vec<u32>, u32)>,
    ) -> Result<Part, NoArea> {
        if level == depth {
            later.push((ids, level));
            return Ok(Part::Later(later.len() - 1));
        }
        let obb = self.compute_obb(&ids)?;
        if level < MAX_LEVEL
            && let Some((l, r)) = self.split(&ids, &obb)
        {
            drop(ids);
            let l = self.build_top(l, level + 1, depth, later)?;
            let r = self.build_top(r, level + 1, depth, later)?;
            return Ok(Part::Inner(obb, Box::new(l), Box::new(r)));
        }
        Ok(Part::Leaf(obb, ids))
    }
}

/// The parts of a tree, built on `threads` threads.
fn build_parts(
    pos: &[[f32; 3]],
    faces: &[[i32; 3]],
    threads: usize,
) -> Result<(Part, Vec<Part>), NoArea> {
    let all = || (0..faces.len() as u32).collect::<Vec<u32>>();
    if threads <= 1 || faces.len() < par::MIN_PARALLEL {
        return Ok((Builder::new(pos, faces).build(all(), 0)?, Vec::new()));
    }
    // some eight parts a thread, the largest first to the thread with the least to do
    let depth = (threads * 8).next_power_of_two().trailing_zeros().min(8);
    let mut later = Vec::new();
    let top = Builder::new(pos, faces).build_top(all(), 0, depth, &mut later)?;
    let mut order: Vec<usize> = (0..later.len()).collect();
    order.sort_by_key(|&k| (std::cmp::Reverse(later[k].0.len()), k));
    let mut jobs: Vec<Vec<(usize, Vec<u32>, u32)>> = (0..threads).map(|_| Vec::new()).collect();
    let mut load = vec![0usize; threads];
    for k in order {
        let t = (0..threads).min_by_key(|&t| load[t]).unwrap_or(0);
        load[t] += later[k].0.len();
        let (ids, level) = std::mem::take(&mut later[k]);
        jobs[t].push((k, ids, level));
    }
    let each: Vec<(usize, usize)> = (0..threads).map(|t| (t, t + 1)).collect();
    let built = par::run_parts(&each, jobs, |_, _, jobs| {
        let mut b = Builder::new(pos, faces);
        jobs.into_iter()
            .map(|(k, ids, level)| b.build(ids, level).map(|p| (k, p)))
            .collect::<Result<Vec<_>, NoArea>>()
    });
    let mut done: Vec<Option<Part>> = later.iter().map(|_| None).collect();
    for part in built {
        for (k, p) in part? {
            done[k] = Some(p);
        }
    }
    Ok((top, done.into_iter().flatten().collect()))
}

impl ObbTree {
    /// `MRISOBBTree(mris)` and `ConstructTree()`: the tree of a surface whose vertices are `pos` (in
    /// voxels); the same tree on any number of threads. An error when a node's faces have no area
    /// (FreeSurfer's program ends there, at the first such node of its order).
    pub fn build(pos: &[[f32; 3]], faces: &[[i32; 3]], threads: usize) -> Result<ObbTree, NoArea> {
        let mut lo = [f64::from(f32::MAX); 3];
        let mut hi = [-f64::from(f32::MAX); 3];
        for p in pos {
            for i in 0..3 {
                let x = f64::from(p[i]);
                if x < lo[i] {
                    lo[i] = x;
                }
                if x > hi[i] {
                    hi[i] = x;
                }
            }
        }
        let (top, later) = match build_parts(pos, faces, threads) {
            Ok(t) => t,
            // the first node of FreeSurfer's order, whatever thread met one first
            Err(_) => build_parts(pos, faces, 1)?,
        };
        let mut tree = ObbTree {
            nodes: Vec::new(),
            leaf_faces: Vec::with_capacity(faces.len()),
            groups: Vec::with_capacity(faces.len() / GROUP + 1),
            lo,
            hi,
            faces: faces.iter().map(|f| f.map(|v| pos[v as usize])).collect(),
        };
        let mut later: Vec<Option<Part>> = later.into_iter().map(Some).collect();
        tree.add(top, &mut later);
        Ok(tree)
    }

    /// A part of the tree in the arrays, its right half first: FreeSurfer's order of the leaves
    /// (its stack gives the right child before the left).
    fn add(&mut self, part: Part, later: &mut [Option<Part>]) -> u32 {
        let (obb, children, ids) = match part {
            Part::Later(k) => {
                let p = later[k].take().expect("each part built once");
                return self.add(p, later);
            }
            Part::Leaf(obb, ids) => (obb, None, ids),
            Part::Inner(obb, l, r) => (obb, Some((l, r)), Vec::new()),
        };
        let at = self.nodes.len();
        let lo: V3 = std::array::from_fn(|i| dot(&obb.corner, &obb.axes[i]));
        let len2: V3 = std::array::from_fn(|i| dot(&obb.axes[i], &obb.axes[i]));
        let reach: f64 = 1.0 + obb.corner.iter().map(|x| x.abs()).sum::<f64>() / 256.0;
        self.nodes.push(Node {
            axes: obb.axes,
            lo,
            hi: std::array::from_fn(|i| lo[i] + len2[i]),
            room: std::array::from_fn(|i| ROOM * reach * len2[i].sqrt()),
            a: 0,
            b: 0,
            group: self.groups.len() as u32,
            leaf: children.is_none(),
        });
        let (a, b) = if let Some((l, r)) = children {
            let r = self.add(*r, later);
            let l = self.add(*l, later);
            (l, r)
        } else {
            let first = self.leaf_faces.len() as u32;
            for some in ids.chunks(GROUP) {
                let mut lo = [f64::INFINITY; 3];
                let mut hi = [f64::NEG_INFINITY; 3];
                for &f in some {
                    let p = self.faces[f as usize].map(|x| wide(&x));
                    for i in 0..3 {
                        lo[i] = lo[i].min(p[0][i]).min(p[1][i]).min(p[2][i]);
                        hi[i] = hi[i].max(p[0][i]).max(p[1][i]).max(p[2][i]);
                    }
                    self.leaf_faces.push(LeafFace {
                        normal: compute_normal(&p),
                        p,
                    });
                }
                let room = ROOM * reach;
                self.groups
                    .push([lo.map(|x| x - room), hi.map(|x| x + room)]);
            }
            (first, self.leaf_faces.len() as u32)
        };
        let n = &mut self.nodes[at];
        (n.a, n.b) = (a, b);
        at as u32
    }

    /// `PrintSurfBoundingBox`'s box: the lowest and the highest vertex coordinates.
    pub fn bounding_box(&self) -> [V3; 2] {
        [self.lo, self.hi]
    }

    /// `PointInclusionTest(x, y, z)`: 1 inside the surface, -1 outside, 0 when no face can be aimed at
    /// or no crossing is found (FS-1908). `again` (larmorx's own): without a crossing, the next faces are
    /// aimed at until one is found.
    pub fn point_inclusion(&self, at: V3, again: bool) -> i32 {
        if (0..3).any(|i| at[i] < self.lo[i] || at[i] > self.hi[i]) {
            return -1;
        }
        for f in &self.faces {
            let p = f.map(|x| wide(&x));
            let c: V3 = std::array::from_fn(|i| (p[0][i] + p[1][i] + p[2][i]) / 3.0);
            let to: V3 = std::array::from_fn(|i| c[i] + (c[i] - at[i]));
            let way = sub(&to, &at);
            if dot(&compute_normal(&p), &way).abs() >= 1e-6 {
                let sense = self.first_crossing(&at, &to);
                if sense != 0 || !again {
                    return sense;
                }
            }
        }
        0
    }

    /// `DoesLineIntersectOBBTree`'s answer: the sense of the first face the segment crosses (1: from
    /// inside, -1: from outside), 0 without a crossing.
    fn first_crossing(&self, p0: &V3, p1: &V3) -> i32 {
        let way = sub(p1, p0);
        let inverse = way.map(|x| 1.0 / x);
        let mut stack = [(0u32, 0.0f64); 2 * MAX_LEVEL as usize + 2];
        let mut depth = 0;
        let (mut best, mut rank, mut sense) = (f64::INFINITY, u32::MAX, 0);
        if let Some(t) = self.nodes[0].meets(p0, p1) {
            stack[0] = (0, t);
            depth = 1;
        }
        while depth > 0 {
            depth -= 1;
            let (n, t) = stack[depth];
            if t > best {
                continue;
            }
            let node = &self.nodes[n as usize];
            if node.leaf {
                for k in 0..(node.b - node.a).div_ceil(GROUP as u32) {
                    if !in_reach(&self.groups[(node.group + k) as usize], p0, &inverse, best) {
                        continue;
                    }
                    let first = node.a + k * GROUP as u32;
                    for f in first..node.b.min(first + GROUP as u32) {
                        let Some((t, s)) = self.leaf_faces[f as usize].crossed(p0, &way) else {
                            continue;
                        };
                        if t <= 0.0 {
                            // a crossing at the point itself, which FreeSurfer passes over
                            return self.all_crossings(p0, p1);
                        }
                        if t < best || (t == best && f < rank) {
                            (best, rank, sense) = (t, f, s);
                        }
                    }
                }
                continue;
            }
            let l = self.nodes[node.a as usize]
                .meets(p0, p1)
                .map(|t| (node.a, t));
            let r = self.nodes[node.b as usize]
                .meets(p0, p1)
                .map(|t| (node.b, t));
            // the nearer one last, to be taken first
            let (far, near) = match (l, r) {
                (Some(l), Some(r)) if l.1 < r.1 => (Some(r), Some(l)),
                (l, r) => (l, r),
            };
            for c in [far, near].into_iter().flatten() {
                stack[depth] = c;
                depth += 1;
            }
        }
        sense
    }

    /// `DoesLineIntersectOBBTree` as FreeSurfer writes it: every crossing, in the order its stack
    /// meets the leaves, then the nearest one farther than 0.
    pub fn all_crossings(&self, p0: &V3, p1: &V3) -> i32 {
        let way = sub(p1, p0);
        let mut list: Vec<(f64, i32)> = Vec::new();
        let mut stack = vec![0u32];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n as usize];
            if node.meets(p0, p1).is_none() {
                continue;
            }
            if node.leaf {
                list.extend(
                    self.leaf_faces[node.a as usize..node.b as usize]
                        .iter()
                        .filter_map(|f| f.crossed(p0, &way)),
                );
            } else {
                stack.extend([node.a, node.b]);
            }
        }
        while !list.is_empty() {
            let mut min = 0;
            for j in 1..list.len() {
                if list[j].0 < list[min].0 {
                    min = j;
                }
            }
            let (t, sense) = list.swap_remove(min);
            if t > 0.0 {
                return sense;
            }
        }
        0
    }
}

/// Whether the segment from `p`, `1 / inverse` long, meets a box no farther than its part `best`. (A
/// segment along a side of the box gives a NaN, which `min` and `max` leave out: it meets the box.)
#[inline]
fn in_reach(b: &[V3; 2], p: &V3, inverse: &V3, best: f64) -> bool {
    let (mut enter, mut leave) = (0.0f64, best);
    for i in 0..3 {
        let t = (b[0][i] - p[i]) * inverse[i];
        let u = (b[1][i] - p[i]) * inverse[i];
        enter = enter.max(t.min(u));
        leave = leave.min(t.max(u));
    }
    enter <= leave
}

impl Node {
    /// `DoesOBBoverlapLine`: whether the segment's extent meets the box's along its three axes; where
    /// it enters the box (a part of the segment, a little early), when it does.
    #[inline]
    fn meets(&self, p0: &V3, p1: &V3) -> Option<f64> {
        let mut enter = 0.0f64;
        for i in 0..3 {
            let a = dot(p0, &self.axes[i]);
            let b = dot(p1, &self.axes[i]);
            let (min, max) = if b < a { (b, a) } else { (a, b) };
            if self.hi[i] < min || max < self.lo[i] {
                return None;
            }
            let (from, to) = if b < a {
                (a - self.hi[i], a - b)
            } else {
                (self.lo[i] - a, b - a)
            };
            let from = from - self.room[i];
            if from > 0.0 && from > enter * to {
                // (`from` is at most `to` here: the box begins before the segment's end)
                enter = from / to;
            }
        }
        Some(enter)
    }
}

impl LeafFace {
    /// `LineIntersectsTriangle(p1, p1 + way, ...)`: where the segment crosses the face (a part of the
    /// segment) and in which sense, when it goes through its inside.
    #[inline]
    fn crossed(&self, p1: &V3, way: &V3) -> Option<(f64, i32)> {
        let normal = &self.normal;
        let to = sub(&self.p[0], p1);
        let num = dot(normal, &to);
        let den = dot(normal, way);
        if den == 0.0 {
            return None;
        }
        let (sense, size) = if den < 0.0 { (1, -den) } else { (-1, den) };
        // (a NaN fails the comparison, as in FreeSurfer's)
        if size.partial_cmp(&1e-6) != Some(std::cmp::Ordering::Greater) {
            return None;
        }
        let t = num / den;
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
        let (mut x, mut y, mut z) = (0, 1, 2);
        if normal[0] * normal[0] < normal[1] * normal[1] {
            (x, y, z) = (1, 2, 0);
        }
        if normal[x] * normal[x] < normal[2] * normal[2] {
            (y, z) = (0, 1);
        }
        let [a, b, c] = &self.p;
        let (u0, v0) = (p1[y] + t * way[y] - a[y], p1[z] + t * way[z] - a[z]);
        let (u1, v1) = (b[y] - a[y], b[z] - a[z]);
        let (u2, v2) = (c[y] - a[y], c[z] - a[z]);
        let mut area = v2 * u1 - u2 * v1;
        let mut alpha = v2 * u0 - u2 * v0;
        let mut beta = v0 * u1 - u0 * v1;
        let mut gamma = area - alpha - beta;
        if area < 0.0 {
            area = -area;
            (alpha, beta, gamma) = (-alpha, -beta, -gamma);
        }
        let _ = area;
        (alpha > 0.0 && beta > 0.0 && gamma > 0.0).then_some((t, sense))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random(s: &mut u64) -> f32 {
        *s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*s >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A closed surface: a cube's six sides of `n` x `n` squares, two faces each, its vertices moved
    /// at random (far enough to cross itself with a large `bump`).
    fn lump(n: i32, size: f32, bump: f32, seed: u64) -> (Vec<[f32; 3]>, Vec<[i32; 3]>) {
        let mut s = seed;
        let mut index = std::collections::HashMap::new();
        let mut pos: Vec<[f32; 3]> = Vec::new();
        let mut faces = Vec::new();
        for side in 0..6 {
            let axis = side / 2;
            let mut at = |i: i32, j: i32| {
                let mut p = [0; 3];
                p[axis] = if side % 2 == 0 { 0 } else { n };
                p[(axis + 1) % 3] = i;
                p[(axis + 2) % 3] = j;
                *index.entry(p).or_insert_with(|| {
                    pos.push(
                        p.map(|x| 5.0 + size * x as f32 / n as f32 + bump * (random(&mut s) - 0.5)),
                    );
                    pos.len() as i32 - 1
                })
            };
            for i in 0..n {
                for j in 0..n {
                    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    let [t, u] = if side % 2 == 0 {
                        [[a, b, c], [a, c, d]]
                    } else {
                        [[a, c, b], [a, d, c]]
                    };
                    faces.extend([t, u]);
                }
            }
        }
        (pos, faces)
    }

    #[test]
    fn the_nearest_boxes_give_freesurfers_list_at_any_thread_count() {
        for (case, (n, size, bump)) in [
            (4, 14.0, 0.0),
            (12, 17.0, 2.0),
            (30, 20.0, 6.0),
            (27, 11.0, 0.3),
        ]
        .into_iter()
        .enumerate()
        {
            let (pos, faces) = lump(n, size, bump, case as u64 + 3);
            let one = ObbTree::build(&pos, &faces, 1).unwrap();
            let many = ObbTree::build(&pos, &faces, 5).unwrap();
            assert_eq!(one.nodes.len(), many.nodes.len());
            let mut s = 99 + case as u64;
            let mut seen = [0; 3];
            for k in 0..6000 {
                // the voxels' places, and places anywhere
                let at: V3 = std::array::from_fn(|_| {
                    let x = f64::from(random(&mut s)) * 32.0;
                    if k % 2 == 0 { x.floor() } else { x }
                });
                let got = one.point_inclusion(at, false);
                assert_eq!(got, many.point_inclusion(at, false));
                seen[(got + 1) as usize] += 1;
                let f = one.faces[0].map(|x| wide(&x));
                let to: V3 = std::array::from_fn(|i| {
                    let c = (f[0][i] + f[1][i] + f[2][i]) / 3.0;
                    c + (c - at[i])
                });
                assert_eq!(
                    one.first_crossing(&at, &to),
                    one.all_crossings(&at, &to),
                    "{at:?}"
                );
            }
            assert!(seen[0] > 100 && seen[2] > 100, "case {case}: {seen:?}");
        }
    }

    #[test]
    fn faces_without_area_are_named() {
        let pos = [[1.0, 1.0, 1.0], [2.0, 1.0, 1.0], [3.0, 1.0, 1.0]];
        assert_eq!(
            ObbTree::build(&pos, &[[0, 1, 2]], 1).err(),
            Some(NoArea([0, 1, 2]))
        );
    }
}
