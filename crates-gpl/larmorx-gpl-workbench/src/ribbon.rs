// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! How much of each voxel lies in the column of cortex around a vertex (`RibbonMappingHelper`): the
//! polyhedron between the triangles around the vertex on the inner and on the outer surface, asked
//! at evenly spread points of each voxel near it.
//!
//! A side face between the two surfaces is a quadrilateral that two pairs of triangles can fill; a
//! point between the two fillings counts as half inside.
//!
//! `vertRayHit` comes from PNPOLY, whose notice asks to be kept (this crate's `PROVENANCE.md`):
//! Copyright (c) 1970-2003, Wm. Randolph Franklin.

use std::marker::PhantomData;
use std::ops::Range;

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use crate::files::surface::SurfaceFile;
use crate::maths::{Vec3, add, not_below, scale};
use crate::space::VolumeSpace;
use crate::topology::{Neighbours, Tiles, edges};

/// How many triangles are looked at together.
const LANES: usize = 8;
/// How many vertices a thread takes at a time.
const AT_A_TIME: usize = 256;

/// Eight triangles as a ray along z meets them.
#[derive(Clone, Copy, Debug)]
struct Eight {
    /// The plane: `x * [0] + y * [1] + [2]` is z.
    plane: [[f32; LANES]; 3],
    /// Of each edge: its lower and its higher x, its rise by x, and y at the higher x.
    low: [[f32; LANES]; 3],
    high: [[f32; LANES]; 3],
    rise: [[f32; LANES]; 3],
    at_high: [[f32; LANES]; 3],
}

impl Eight {
    /// Triangles that nothing meets.
    const NOWHERE: Eight = Eight {
        plane: [[0.0; LANES]; 3],
        low: [[f32::INFINITY; LANES]; 3],
        high: [[f32::NEG_INFINITY; LANES]; 3],
        rise: [[0.0; LANES]; 3],
        at_high: [[0.0; LANES]; 3],
    };

    fn set(&mut self, lane: usize, corners: [Vec3; 3]) {
        let Some(plane) = plane(corners) else {
            return;
        };
        for (of, v) in self.plane.iter_mut().zip(plane) {
            of[lane] = v;
        }
        for (e, (i, j)) in [(0, 2), (1, 0), (2, 1)].into_iter().enumerate() {
            let (p, q) = (corners[i], corners[j]);
            // from the lower x to the higher one, whichever triangle asks
            let (a, b) = if p[0] < q[0] { (p, q) } else { (q, p) };
            self.low[e][lane] = a[0];
            self.high[e][lane] = b[0];
            self.rise[e][lane] = (a[1] - b[1]) / (a[0] - b[0]);
            self.at_high[e][lane] = b[1];
        }
    }
}

/// The plane through three points as z over x and y, from the reduced echelon form in single
/// precision; `None` for a vertical one.
fn plane(corners: [Vec3; 3]) -> Option<Vec3> {
    let mut m = corners.map(|[x, y, z]| [x, y, 1.0, z]);
    let mut done = 0;
    for i in 0..4 {
        if done >= 3 {
            break;
        }
        let (mut largest, mut pivot) = (0.0, None);
        for (j, row) in m.iter().enumerate().skip(done) {
            if row[i].abs() > largest {
                largest = row[i].abs();
                pivot = Some(j);
            }
        }
        let Some(pivot) = pivot else {
            continue;
        };
        m.swap(pivot, done);
        let by = m[done][i];
        m[done][i] = 1.0;
        for v in &mut m[done][i + 1..] {
            *v /= by;
        }
        let from = m[done];
        for (j, row) in m.iter_mut().enumerate() {
            if j != done {
                let factor = row[i];
                row[i] = 0.0;
                for k in i + 1..4 {
                    row[k] -= factor * from[k];
                }
            }
        }
        done += 1;
    }
    let plane = m.map(|r| r[3]);
    (plane[0] + plane[1] + plane[2])
        .is_finite()
        .then_some(plane)
}

/// The two surfaces, the volume, and how to look at them.
pub(crate) struct Ribbon<'a> {
    inner: &'a [Vec3],
    outer: &'a [Vec3],
    triangles: &'a [[i32; 3]],
    tiles: Tiles,
    neighbours: Neighbours,
    space: &'a VolumeSpace,
    /// The vertices of both surfaces in voxels.
    places: [Vec<Vec3>; 2],
    /// From one point asked to the next, along each axis of the volume.
    steps: [Vec3; 3],
    divisions: usize,
    /// Polyhedra that end halfway to the neighbours and do not overlap.
    thin: bool,
    roi: Option<&'a [f32]>,
    /// The axis of the volume that is vertical: along it a ray meets the same triangles.
    vertical: Option<usize>,
    /// Whether numbers that no 32-bit integer holds are kept to the largest one there is.
    fix: bool,
}

/// A point inside a vertex's polyhedron: 2, or 1 where it is half inside.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Point {
    pub at: Vec3,
    pub weight: u8,
}

/// What is kept of the points inside a polyhedron.
trait Kept: Send + Sized {
    /// A point: how far it is inside.
    fn point(at: Vec3, inside: u8, into: &mut Vec<Self>);
    /// A voxel: the sum of its points, and what it would be all inside.
    fn voxel(voxel: usize, inside: i32, whole: f32, into: &mut Vec<Self>);
}

impl Kept for Point {
    #[inline(always)]
    fn point(at: Vec3, inside: u8, into: &mut Vec<Point>) {
        into.push(Point { at, weight: inside });
    }
    #[inline(always)]
    fn voxel(_: usize, _: i32, _: f32, _: &mut Vec<Point>) {}
}

impl Kept for (u32, f32) {
    #[inline(always)]
    fn point(_: Vec3, _: u8, _: &mut Vec<(u32, f32)>) {}
    #[inline(always)]
    fn voxel(voxel: usize, inside: i32, whole: f32, into: &mut Vec<(u32, f32)>) {
        if inside > 0 {
            into.push((voxel as u32, inside as f32 / whole));
        }
    }
}

/// Each vertex's own part of a list.
#[derive(Clone, Debug)]
pub(crate) struct ByVertex<T> {
    first: Vec<usize>,
    pub list: Vec<T>,
}

impl<T> ByVertex<T> {
    /// Joins the parts that stretches of vertices were given: how many items each vertex has, and
    /// the items.
    pub fn joined(parts: Vec<(Vec<u32>, Vec<T>)>) -> ByVertex<T> {
        let mut first = vec![0];
        let mut list = Vec::with_capacity(parts.iter().map(|p| p.1.len()).sum());
        for (counts, some) in parts {
            for n in counts {
                first.push(first[first.len() - 1] + n as usize);
            }
            list.extend(some);
        }
        ByVertex { first, list }
    }

    /// The items of a vertex.
    #[inline(always)]
    pub fn of(&self, v: usize) -> &[T] {
        &self.list[self.first[v]..self.first[v + 1]]
    }

    /// The items of a vertex, to change them.
    pub fn of_mut(&mut self, v: usize) -> &mut [T] {
        &mut self.list[self.first[v]..self.first[v + 1]]
    }

    /// Where the items of a vertex begin.
    pub fn start(&self, v: usize) -> usize {
        self.first[v]
    }

    /// The number of vertices.
    pub fn vertices(&self) -> usize {
        self.first.len() - 1
    }
}

/// What a thread keeps from one vertex to the next.
#[derive(Default)]
struct Scratch {
    eights: Vec<Eight>,
    /// How many triangles belong to side faces, four each; they come first.
    sides: usize,
    count: usize,
    /// The triangles over or under a place, with the height of each there.
    hits: Vec<(u32, f32)>,
    /// By column of points: its part of `hits`.
    columns: Vec<(u32, u32)>,
}

impl Scratch {
    fn add(&mut self, corners: [Vec3; 3]) {
        let lane = self.count % LANES;
        if lane == 0 {
            self.eights.push(Eight::NOWHERE);
        }
        self.count += 1;
        if let Some(eight) = self.eights.last_mut() {
            eight.set(lane, corners);
        }
    }

    /// A side face by its corners, with both ways to fill it.
    fn add_side(&mut self, [a, b, c, d]: [Vec3; 4]) {
        for corners in [[a, b, c], [a, c, d], [a, b, d], [b, c, d]] {
            self.add(corners);
        }
    }

    /// Adds the triangles whose outline seen from above holds a place, with their heights there.
    #[inline(always)]
    fn look(&mut self, x: f32, y: f32) -> (u32, u32) {
        let first = self.hits.len() as u32;
        for (g, eight) in self.eights.iter().enumerate() {
            let mut inside = [false; LANES];
            for e in 0..3 {
                for (k, inside) in inside.iter_mut().enumerate() {
                    let across = (eight.low[e][k] < x) & (x <= eight.high[e][k]);
                    let height = eight.rise[e][k] * (x - eight.high[e][k]) + eight.at_high[e][k];
                    *inside ^= across & (height > y);
                }
            }
            if inside == [false; LANES] {
                continue;
            }
            for (k, _) in inside.into_iter().enumerate().filter(|(_, inside)| *inside) {
                let [a, b, c] = [0, 1, 2].map(|i| eight.plane[i][k]);
                self.hits.push(((g * LANES + k) as u32, x * a + y * b + c));
            }
        }
        (first, self.hits.len() as u32)
    }

    /// Whether a point of a column is inside: 2 for yes, 1 between the two fillings of a side.
    #[inline(always)]
    fn is_inside(&self, column: (u32, u32), z: f32) -> u8 {
        let mut inside = false;
        // the hits on the two fillings of the side `side`
        let (mut side, mut filling) = (u32::MAX, [false; 2]);
        for &(t, height) in &self.hits[column.0 as usize..column.1 as usize] {
            // (above the plane nothing is hit)
            let hit = z < height || z.is_nan() || height.is_nan();
            if t as usize >= self.sides {
                inside ^= hit;
                continue;
            }
            if t / 4 != side {
                if filling[0] != filling[1] {
                    return 1;
                }
                inside ^= filling[0];
                (side, filling) = (t / 4, [false; 2]);
            }
            filling[t as usize % 4 / 2] ^= hit;
        }
        if filling[0] != filling[1] {
            return 1;
        }
        2 * u8::from(inside ^ filling[0])
    }
}

/// `(int)v`, which is the smallest integer for what none can hold; corrected, the nearest one
/// (for what is no number, the smallest in both).
fn to_i32(v: f32, fix: bool, undefined: &mut bool) -> i32 {
    if (-2_147_483_648.0..2_147_483_648.0).contains(&v) {
        return v as i32;
    }
    *undefined |= v > 0.0;
    if fix && !v.is_nan() {
        v as i32
    } else {
        i32::MIN
    }
}

/// The voxels from one index to another along an axis of `n`: `low` rounded up and `high` rounded
/// down. `undefined` is set where the original's answer is no answer (WB-23).
pub(crate) fn voxels_between(
    low: f32,
    high: f32,
    n: i64,
    fix: bool,
    undefined: &mut bool,
) -> (i64, i64) {
    let first = to_i32(low.ceil(), fix, undefined).max(0);
    let end = to_i32(high.floor(), fix, undefined).wrapping_add(1);
    let end = if fix && end == i32::MIN {
        i32::MAX
    } else {
        end
    };
    (i64::from(first), i64::from(end).min(n))
}

impl<'a> Ribbon<'a> {
    pub fn new(
        inner: &'a SurfaceFile,
        outer: &'a SurfaceFile,
        space: &'a VolumeSpace,
        roi: Option<&'a [f32]>,
        divisions: usize,
        thin: bool,
        fix: bool,
    ) -> Ribbon<'a> {
        let triangles = inner.triangles();
        let vertices = inner.vertices();
        let points = |s: &'a SurfaceFile| s.coordinates().as_chunks::<3>().0;
        let (inner, outer) = (points(inner), points(outer));
        let m = &space.sform.0;
        let [i, j, k, _] = space.sform.columns();
        Ribbon {
            inner,
            outer,
            triangles,
            tiles: Tiles::new(vertices, triangles),
            neighbours: Neighbours::new(vertices, &edges(vertices, triangles)),
            space,
            places: [inner, outer].map(|p| p.par_iter().map(|&p| space.to_index(p)).collect()),
            steps: [i, j, k].map(|v| v.map(|v| v / divisions as f32)),
            divisions,
            thin,
            roi,
            vertical: (0..3).find(|&a| m[0][a] == 0.0 && m[1][a] == 0.0),
            fix,
        }
    }

    /// The faces of a vertex's polyhedron.
    fn build(&self, v: usize, s: &mut Scratch) {
        s.eights.clear();
        s.count = 0;
        let tiles = self.tiles.of(v as i32);
        let corners = |t: u32| {
            let t = self.triangles[t as usize];
            // from the vertex on
            let at = t.iter().position(|&w| w == v as i32).unwrap_or(2);
            (t, [t[at], t[(at + 1) % 3], t[(at + 2) % 3]])
        };
        let on = |points: &[Vec3], ids: [i32; 3]| ids.map(|v| points[v as usize]);
        if !self.thin {
            for &t in tiles {
                let (_, ids) = corners(t);
                let ([_, a, b], [_, c, d]) = (on(self.inner, ids), on(self.outer, ids));
                s.add_side([a, b, d, c]);
            }
            s.sides = s.count;
            for &t in tiles {
                let (_, ids) = corners(t);
                let ([p, a, b], [q, c, d]) = (on(self.inner, ids), on(self.outer, ids));
                s.add([p, b, a]);
                s.add([q, c, d]);
            }
            return;
        }
        let halves = |points: &[Vec3], t: [i32; 3], ids: [i32; 3]| {
            let [p, a, b] = on(points, ids);
            let half = |a: Vec3, b: Vec3| add(a, b).map(|v| v / 2.0);
            // (the middle in the triangle's own order, the same for its three vertices)
            let [k, l, m] = on(points, t);
            let middle = add(add(k, l), m).map(|v| v / 3.0);
            [p, half(p, a), half(b, p), middle]
        };
        for &t in tiles {
            let (t, ids) = corners(t);
            let [_, a, b, m] = halves(self.inner, t, ids);
            let [_, c, d, n] = halves(self.outer, t, ids);
            s.add_side([a, m, n, c]);
            s.add_side([m, b, d, n]);
        }
        s.sides = s.count;
        for &t in tiles {
            let (t, ids) = corners(t);
            let [p, a, b, m] = halves(self.inner, t, ids);
            let [q, c, d, n] = halves(self.outer, t, ids);
            for corners in [[p, b, m], [p, m, a], [q, c, n], [q, n, d]] {
                s.add(corners);
            }
        }
    }

    /// The voxels the polyhedron may reach: from each first one to before each last.
    fn reach(&self, v: usize, undefined: &mut bool) -> [(i64, i64); 3] {
        let [inner, outer] = &self.places;
        let (mut low, mut high) = (inner[v], inner[v]);
        let mut widen = |p: Vec3| {
            for i in 0..3 {
                if p[i] < low[i] {
                    low[i] = p[i];
                }
                if p[i] > high[i] {
                    high[i] = p[i];
                }
            }
        };
        widen(outer[v]);
        for &w in self.neighbours.of(v) {
            widen(outer[w as usize]);
            widen(inner[w as usize]);
        }
        [0, 1, 2].map(|i| {
            let n = self.space.dims[i];
            voxels_between(low[i] - 0.5, high[i] + 0.5, n, self.fix, undefined)
        })
    }

    /// Looks at the points of the voxels near a vertex, in the original's order.
    #[inline(always)]
    fn visit<T: Kept>(&self, v: usize, s: &mut Scratch, undefined: &mut bool, into: &mut Vec<T>) {
        const UNSEEN: (u32, u32) = (u32::MAX, 0);
        let [is, js, ks] = self.reach(v, undefined);
        let sizes = [is, js, ks].map(|(a, b)| (b - a).max(0) as usize);
        if sizes.contains(&0) {
            return;
        }
        self.build(v, s);
        s.hits.clear();
        let n = self.divisions;
        let whole = (n * n * n * 2) as f32;
        // the two axes across the vertical one
        let across = self.vertical.map(|a| [(1, 2), (0, 2), (0, 1)][a]);
        if let Some((a, b)) = across {
            s.columns.clear();
            s.columns.resize(sizes[a] * sizes[b] * n * n, UNSEEN);
        }
        let [istep, jstep, kstep] = self.steps;
        let half = |v: Vec3| scale(v, 0.5);
        let first = add(add(half(istep), half(jstep)), half(kstep));
        for i in is.0..is.1 {
            for j in js.0..js.1 {
                for k in ks.0..ks.1 {
                    let voxel = self.space.index([i, j, k]);
                    if self.roi.is_some_and(|roi| not_below(0.0, roi[voxel])) {
                        continue;
                    }
                    let corner = [i, j, k].map(|v| v as f32 - 0.5);
                    let corner = add(self.space.place(corner), first);
                    let from = [i - is.0, j - js.0, k - ks.0].map(|v| v as usize * n);
                    let mut sum = 0;
                    for a in 0..n {
                        let p = add(corner, scale(istep, a as f32));
                        for b in 0..n {
                            let p = add(p, scale(jstep, b as f32));
                            for c in 0..n {
                                let p = add(p, scale(kstep, c as f32));
                                let column = if let Some((one, two)) = across {
                                    let at = [from[0] + a, from[1] + b, from[2] + c];
                                    let at = at[one] * sizes[two] * n + at[two];
                                    if s.columns[at] == UNSEEN {
                                        s.columns[at] = s.look(p[0], p[1]);
                                    }
                                    s.columns[at]
                                } else {
                                    s.hits.clear();
                                    s.look(p[0], p[1])
                                };
                                let inside = s.is_inside(column, p[2]);
                                if inside > 0 {
                                    sum += i32::from(inside);
                                    T::point(p, inside, into);
                                }
                            }
                        }
                    }
                    T::voxel(voxel, sum, whole, into);
                }
            }
        }
    }

    /// Each vertex's voxels with the part of each that is inside its polyhedron
    /// (`computeWeightsRibbon`), and how many vertices met WB-23.
    pub fn weights(&self) -> (ByVertex<(u32, f32)>, usize) {
        self.each_vertex()
    }

    /// The points inside each vertex's polyhedron (`computePointsRibbon`), and how many vertices
    /// met WB-23.
    pub fn points(&self) -> (ByVertex<Point>, usize) {
        self.each_vertex()
    }

    fn each_vertex<T: Kept>(&self) -> (ByVertex<T>, usize) {
        let vertices = self.inner.len();
        let parts: Vec<(Vec<u32>, Vec<T>, usize)> = (0..vertices.div_ceil(AT_A_TIME))
            .into_par_iter()
            .map_init(Scratch::default, |scratch, part| {
                let from = part * AT_A_TIME;
                wide::run(Stretch {
                    ribbon: self,
                    vertices: from..(from + AT_A_TIME).min(vertices),
                    scratch,
                    kept: PhantomData,
                })
            })
            .collect();
        let met = parts.iter().map(|p| p.2).sum();
        let joined = ByVertex::joined(parts.into_iter().map(|(a, b, _)| (a, b)).collect());
        (joined, met)
    }
}

/// A stretch of vertices, for the processor's own vectors.
struct Stretch<'a, T> {
    ribbon: &'a Ribbon<'a>,
    vertices: Range<usize>,
    scratch: &'a mut Scratch,
    kept: PhantomData<T>,
}

impl<T: Kept> Kernel for Stretch<'_, T> {
    type Out = (Vec<u32>, Vec<T>, usize);

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        let mut counts = Vec::with_capacity(self.vertices.len());
        let (mut list, mut met) = (Vec::new(), 0);
        for v in self.vertices {
            let before = list.len();
            let mut undefined = false;
            self.ribbon
                .visit(v, self.scratch, &mut undefined, &mut list);
            met += usize::from(undefined);
            counts.push((list.len() - before) as u32);
        }
        (counts, list, met)
    }
}
