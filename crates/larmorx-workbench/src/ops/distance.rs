// SPDX-License-Identifier: Apache-2.0
//! `-create-signed-distance-volume`: how far each voxel's middle is from a surface, negative inside it
//! (`specs/wb-create-signed-distance-volume.md`).

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicUsize, Ordering};

use larmorx_core::defects;
use rayon::prelude::*;

use crate::nearest::{Flat, Nearest, Spot};
use crate::report::{Failure, Report};
use crate::sample::moved;
use crate::side::Sides;
use crate::surface::Surface;
use crate::volume::Grid;

/// How the inside is told from the outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Winding {
    /// A ray crosses the surface an odd number of times.
    EvenOdd,
    /// The surface winds around the point the way its normals look out.
    Negative,
    /// It winds around it either way.
    NonZero,
    /// By the nearest place's normal.
    Normals,
}

impl Winding {
    /// A way by its name.
    pub fn named(name: &str) -> Result<Winding, Failure> {
        match name {
            "EVEN_ODD" => Ok(Winding::EvenOdd),
            "NEGATIVE" => Ok(Winding::Negative),
            "NONZERO" => Ok(Winding::NonZero),
            "NORMALS" => Ok(Winding::Normals),
            _ => Err(Failure::new("unrecognized winding method")),
        }
    }
}

/// How far distances are worked out.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Exactly up to here, in millimetres.
    pub exact: f32,
    /// Then from voxel to voxel up to here.
    pub approximate: f32,
    /// How many voxels a step may go along each axis.
    pub neighbourhood: i32,
    pub winding: Winding,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            exact: 5.0,
            approximate: 20.0,
            neighbourhood: 2,
            winding: Winding::EvenOdd,
        }
    }
}

/// Signed distances of a volume's voxels.
pub struct Distances {
    pub values: Vec<f32>,
    /// Which voxels got one.
    pub known: Vec<bool>,
}

/// A voxel that was not looked at.
const UNSEEN: u8 = 0;
/// One that was, without a distance below the limit.
const SEEN: u8 = 1;
/// One with an exact distance.
const EXACT: u8 = 2;
/// One that a way ended at.
const FINAL: u8 = 3;
/// The same, one that was not looked at.
const FAR: u8 = 4;

/// Works them out; `fill`: the value of the other voxels.
pub fn signed_distances(
    surface: &Surface,
    grid: &Grid,
    limits: &Limits,
    fill: f32,
    report: &mut Report,
) -> Result<Distances, Failure> {
    if limits.exact <= 0.0 {
        return Err(Failure::new("exact limit must be positive"));
    }
    if limits.neighbourhood < 1 {
        return Err(Failure::new("approximate neighborhood must be at least 1"));
    }
    let voxels = grid
        .dims
        .iter()
        .try_fold(1usize, |n, &d| n.checked_mul(d))
        .filter(|&n| n <= isize::MAX as usize / 8 && n <= u32::MAX as usize);
    let made = |flat: Flat, report: &mut Report| {
        let voxels = voxels?;
        let mut values: Vec<f32> = Vec::new();
        let mut state: Vec<u8> = Vec::new();
        values.try_reserve_exact(voxels).ok()?;
        state.try_reserve_exact(voxels).ok()?;
        values.resize(voxels, 0.0);
        state.resize(voxels, UNSEEN);
        let asked = Asked::new(surface, limits.winding, flat, report.fix());
        let shape = Shape::new(grid);
        let list = exact(
            surface,
            grid,
            &shape,
            limits,
            &asked,
            &mut values,
            &mut state,
        );
        values.par_iter_mut().zip(&state).for_each(|(v, &s)| {
            if s != EXACT {
                *v = fill;
            }
        });
        if limits.approximate > limits.exact {
            ways(&shape, limits, &list, &mut values, &mut state);
        }
        if let Some(normals) = &asked.normals {
            normals.say(report);
        }
        let known = state.par_iter().map(|&s| s >= EXACT).collect();
        Some((
            Distances { values, known },
            asked.tree.odd(),
            asked.tree.half_lines(),
        ))
    };
    let missing = || Failure::new("std::bad_alloc");
    if Nearest::new(&surface.points, &surface.triangles, Flat::Edges).crowded() {
        report.defect(
            &defects::WB_19,
            "a surface has 50 or more triangles at one place",
        );
    }
    let (out, odd, _) = made(Flat::Edges, report).ok_or_else(missing)?;
    if !odd {
        return Ok(out);
    }
    // triangles without an inside that Workbench takes for something else
    let mut quiet = Report::new(report.notices.mode());
    let (other, _, half_lines) = made(Flat::AsFound, &mut quiet).ok_or_else(missing)?;
    let differ = |(a, b): (&f32, &f32)| {
        a != b && !(a.is_nan() && b.is_nan()) && !((a - b).abs() <= 1e-6 * a.abs())
    };
    let changed = out
        .values
        .par_iter()
        .zip(&other.values)
        .filter(|&(a, b)| differ((a, b)))
        .count();
    if changed > 0 {
        let detail = format!("{changed} voxels have other distances");
        for (defect, there) in [&defects::WB_11, &defects::WB_25]
            .into_iter()
            .zip(half_lines)
        {
            if there {
                report.defect(defect, detail.as_str());
            }
        }
    }
    Ok(if report.fix() { out } else { other })
}

/// The voxels' shape.
struct Shape {
    dims: [i64; 3],
    /// From one voxel to the next along each axis, in millimetres.
    steps: [[f64; 3]; 3],
    lengths: [f64; 3],
    /// Between the faces across each axis.
    heights: [f64; 3],
}

fn length(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Shape {
    fn new(grid: &Grid) -> Shape {
        let steps: [[f64; 3]; 3] =
            std::array::from_fn(|c| std::array::from_fn(|r| f64::from(grid.matrix[r][c])));
        let volume = dot(steps[0], cross(steps[1], steps[2])).abs();
        Shape {
            dims: grid.dims.map(|d| d as i64),
            steps,
            lengths: steps.map(length),
            heights: std::array::from_fn(|c| {
                volume / length(cross(steps[(c + 1) % 3], steps[(c + 2) % 3]))
            }),
        }
    }

    fn at(&self, v: [i64; 3]) -> usize {
        ((v[2] * self.dims[1] + v[1]) * self.dims[0] + v[0]) as usize
    }

    fn of(&self, i: usize) -> [i64; 3] {
        let i = i as i64;
        let [x, y, _] = self.dims;
        [i % x, i / x % y, i / (x * y)]
    }

    /// The voxels that share a face with one.
    fn beside(&self, v: [i64; 3]) -> impl Iterator<Item = usize> {
        (0..6).filter_map(move |k| {
            let mut w = v;
            w[k / 2] += if k % 2 == 0 { 1 } else { -1 };
            self.holds(w).then(|| self.at(w))
        })
    }

    fn holds(&self, v: [i64; 3]) -> bool {
        (0..3).all(|k| v[k] >= 0 && v[k] < self.dims[k])
    }
}

/// The surface that is asked for distances and sides.
struct Asked<'a> {
    tree: Nearest<'a>,
    winding: Winding,
    sides: Option<Sides>,
    normals: Option<Normals<'a>>,
}

/// What the way by normals needs of the surface.
struct Normals<'a> {
    points: &'a [[f32; 3]],
    triangles: &'a [[i32; 3]],
    /// Each triangle's, of length 1, or 0 without an area.
    normals: Vec<[f64; 3]>,
    /// The triangles of each vertex in their order, one list behind the other.
    start: Vec<u32>,
    around: Vec<u32>,
    fix: bool,
    /// Voxels nearest to an edge of one triangle (WB-15), and to a vertex without an area around it
    /// (WB-14).
    border: AtomicUsize,
    bare: AtomicUsize,
}

impl<'a> Asked<'a> {
    fn new(surface: &'a Surface, winding: Winding, flat: Flat, fix: bool) -> Asked<'a> {
        Asked {
            tree: Nearest::new(&surface.points, &surface.triangles, flat),
            winding,
            sides: (winding != Winding::Normals)
                .then(|| Sides::new(&surface.points, &surface.triangles)),
            normals: (winding == Winding::Normals).then(|| Normals::new(surface, fix)),
        }
    }

    /// The signed distances of points, not a number where there is none.
    fn distances(&self, points: &[[f32; 3]], limit: f32) -> Vec<f32> {
        let spots = self.tree.below(points, limit);
        spots
            .par_iter()
            .zip(points)
            .with_min_len(1 << 10)
            .map(|(s, &p)| match &self.normals {
                Some(n) => n.signed(p, s, &self.tree),
                None if self.inside(p) => -s.distance,
                None => s.distance,
            })
            .collect()
    }

    fn inside(&self, p: [f32; 3]) -> bool {
        let Some(sides) = &self.sides else {
            return false;
        };
        let c = sides.crossings(p);
        match self.winding {
            Winding::EvenOdd => c.count % 2 != 0,
            Winding::Negative => c.winding < 0,
            _ => c.winding != 0,
        }
    }
}

impl<'a> Normals<'a> {
    fn new(surface: &'a Surface, fix: bool) -> Normals<'a> {
        let (points, triangles) = (&surface.points[..], &surface.triangles[..]);
        let mut start = vec![0u32; points.len() + 1];
        for &v in triangles.as_flattened() {
            start[v as usize + 1] += 1;
        }
        for v in 0..points.len() {
            start[v + 1] += start[v];
        }
        let mut next = start.clone();
        let mut around = vec![0; 3 * triangles.len()];
        for (t, corners) in triangles.iter().enumerate() {
            for &v in corners {
                around[next[v as usize] as usize] = t as u32;
                next[v as usize] += 1;
            }
        }
        Normals {
            points,
            triangles,
            normals: triangles
                .par_iter()
                .map(|t| {
                    let [a, b, c] = t.map(|v| points[v as usize].map(f64::from));
                    let n = cross(minus(b, a), minus(c, a));
                    let l = length(n);
                    if l == 0.0 { [0.0; 3] } else { n.map(|v| v / l) }
                })
                .collect(),
            start,
            around,
            fix,
            border: AtomicUsize::new(0),
            bare: AtomicUsize::new(0),
        }
    }

    fn of(&self, v: i32) -> &[u32] {
        &self.around[self.start[v as usize] as usize..self.start[v as usize + 1] as usize]
    }

    /// The signed distance of `p`, whose nearest place is `s`.
    fn signed(&self, p: [f32; 3], s: &Spot, tree: &Nearest) -> f32 {
        // (what counts as a half-line has a normal of 0, and every point is in front of it)
        if s.distance.is_nan() || tree.half_line(s.triangle) {
            return s.distance;
        }
        let p = p.map(f64::from);
        let corners = self.triangles[s.triangle as usize];
        let at: [f64; 3] = std::array::from_fn(|r| {
            (0..3)
                .map(|k| f64::from(s.weights[k]) * f64::from(self.points[corners[k] as usize][r]))
                .sum()
        });
        let to = minus(p, at);
        let there: Vec<i32> = (0..3)
            .filter(|&k| s.weights[k] != 0.0)
            .map(|k| corners[k])
            .collect();
        let side = match there[..] {
            [v] => match self.at_vertex(p, v, tree) {
                Some(side) => side,
                None if s.distance == 0.0 => return 0.0,
                None => {
                    self.bare.fetch_add(1, Ordering::Relaxed);
                    return if self.fix { s.distance } else { 0.0 };
                }
            },
            [a, b] => {
                let mut both = self
                    .of(a)
                    .iter()
                    .filter(|&&t| self.triangles[t as usize].contains(&b));
                let mut n = [0.0; 3];
                let mut found = 0;
                for &t in both.by_ref().take(2) {
                    found += 1;
                    (0..3).for_each(|k| n[k] += self.normals[t as usize][k]);
                }
                if found < 2 {
                    self.border.fetch_add(1, Ordering::Relaxed);
                }
                dot(to, n)
            }
            _ => dot(to, self.normals[s.triangle as usize]),
        };
        if side < 0.0 { -s.distance } else { s.distance }
    }

    /// The side at a vertex: by the triangle there whose normal is most nearly parallel to the line from its
    /// centre to the point, or by the first one that this line meets. None where no triangle has an area.
    fn at_vertex(&self, p: [f64; 3], v: i32, tree: &Nearest) -> Option<f64> {
        let mut best: Option<(f64, f64, [f64; 3])> = None;
        for &t in self.of(v) {
            let c = self.triangles[t as usize].map(|v| self.points[v as usize].map(f64::from));
            let centre: [f64; 3] = std::array::from_fn(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0);
            let line = minus(p, centre);
            let along = dot(line, self.normals[t as usize]) / length(line);
            // (the first one counts whatever it is; no number is never surpassed, and is inside: observed)
            if best.is_none_or(|b| along.abs() > b.0) {
                best = Some((
                    along.abs(),
                    if along.is_nan() { -1.0 } else { along },
                    centre,
                ));
            }
        }
        let (parallel, side, centre) = best?;
        if parallel == 0.0 {
            return None;
        }
        let first = tree.first_met(p, centre, |t| self.normals[t as usize]);
        Some(first.map_or(side, |t| dot(minus(p, centre), self.normals[t as usize])))
    }

    /// Says which defects were met.
    fn say(&self, report: &mut Report) {
        let (border, bare) = (
            self.border.load(Ordering::Relaxed),
            self.bare.load(Ordering::Relaxed),
        );
        if bare > 0 {
            report.defect(
                &defects::WB_14,
                format!("{bare} voxels are nearest to a vertex whose triangles have no area"),
            );
        }
        if border > 0 {
            report.defect(
                &defects::WB_15,
                format!("{border} voxels are nearest to an edge of a single triangle"),
            );
        }
    }
}

/// Works out the exact distances: the list of the voxels looked at.
fn exact(
    surface: &Surface,
    grid: &Grid,
    shape: &Shape,
    limits: &Limits,
    asked: &Asked,
    values: &mut [f32],
    state: &mut [u8],
) -> Vec<u32> {
    let reach =
        f64::from(limits.exact) + shape.lengths.iter().fold(f64::INFINITY, |a, &b| a.min(b));
    let cost = surface.points.len() as f64 * reach * reach * reach
        / (shape.heights[0] * shape.heights[1] * shape.heights[2]);
    let middle = |i: u32| moved(&grid.matrix, shape.of(i as usize).map(|v| v as f32));
    let look = |some: &[u32], limit: f32, values: &mut [f32], state: &mut [u8]| {
        let points: Vec<[f32; 3]> = some.par_iter().map(|&i| middle(i)).collect();
        for (&i, d) in some.iter().zip(asked.distances(&points, limit)) {
            if d.abs() < limit {
                values[i as usize] = d;
                state[i as usize] = EXACT;
            } else {
                state[i as usize] = SEEN;
            }
        }
    };
    if !(2.9 * values.len() as f64 > cost) {
        let all: Vec<u32> = (0..values.len() as u32).collect();
        look(&all, limits.exact, values, state);
        for s in state.iter_mut().filter(|s| **s == SEEN) {
            *s = UNSEEN;
        }
        return all
            .into_iter()
            .filter(|&i| state[i as usize] == EXACT)
            .collect();
    }
    let limit = limits.exact.max(limits.approximate);
    near(surface, grid, shape, reach, state);
    let mut list: Vec<u32> = (0..values.len() as u32)
        .filter(|&i| state[i as usize] == SEEN)
        .collect();
    look(&list, limit, values, state);
    let mut from = 0;
    while from < list.len() {
        let to = list.len();
        let mut more = Vec::new();
        for &i in &list[from..to] {
            if state[i as usize] != EXACT || values[i as usize].abs() > limits.exact {
                continue;
            }
            let v = shape.of(i as usize);
            for w in shape.beside(v) {
                if state[w] == UNSEEN {
                    state[w] = SEEN;
                    more.push(w as u32);
                }
            }
        }
        look(&more, limit, values, state);
        list.extend(more.into_iter().filter(|&i| state[i as usize] == EXACT));
        from = to;
    }
    list
}

/// Marks every voxel whose middle is at most `reach` away from a vertex.
fn near(surface: &Surface, grid: &Grid, shape: &Shape, reach: f64, state: &mut [u8]) {
    let back = crate::matrix::inverse(&grid.matrix);
    let [nx, ny, nz] = shape.dims;
    // the planes each vertex reaches
    let places: Vec<([f64; 3], [f64; 3])> = surface
        .points
        .par_iter()
        .filter(|p| p.iter().all(|v| v.is_finite()))
        .map(|&p| (moved(&back, p).map(f64::from), p.map(f64::from)))
        .collect();
    let span = |at: f64, k: usize, n: i64| {
        let r = reach / shape.heights[k];
        let (a, b) = (
            (at - r).floor().max(0.0),
            (at + r).ceil().min((n - 1) as f64),
        );
        (a as i64, b as i64)
    };
    let mut start = vec![0u32; nz as usize + 1];
    for (at, _) in &places {
        let (a, b) = span(at[2], 2, nz);
        (a..=b).for_each(|k| start[k as usize + 1] += 1);
    }
    for k in 0..nz as usize {
        start[k + 1] += start[k];
    }
    let mut next = start.clone();
    let mut who = vec![0u32; start[nz as usize] as usize];
    for (i, (at, _)) in places.iter().enumerate() {
        let (a, b) = span(at[2], 2, nz);
        for k in a..=b {
            who[next[k as usize] as usize] = i as u32;
            next[k as usize] += 1;
        }
    }
    let origin: [f64; 3] = std::array::from_fn(|r| f64::from(grid.matrix[r][3]));
    let [sx, sy, sz] = shape.steps;
    let square = dot(sx, sx);
    state
        .par_chunks_mut((nx * ny) as usize)
        .enumerate()
        .for_each(|(k, plane)| {
            for &i in &who[start[k] as usize..start[k + 1] as usize] {
                let (at, p) = places[i as usize];
                let (a, b) = span(at[1], 1, ny);
                for j in a..=b {
                    // the row's place nearest to the vertex, and how much of the row is near enough
                    let d: [f64; 3] = std::array::from_fn(|r| {
                        origin[r] + sy[r] * j as f64 + sz[r] * k as f64 - p[r]
                    });
                    let middle = -dot(d, sx) / square;
                    let far = dot(d, d) - middle * middle * square;
                    let left = reach * reach - far;
                    if left < 0.0 {
                        continue;
                    }
                    let half = (left / square).sqrt();
                    let first = (middle - half).ceil().max(0.0) as usize;
                    let last = (middle + half).floor().min((nx - 1) as f64);
                    if last >= first as f64 {
                        let row = &mut plane[j as usize * nx as usize..][..nx as usize];
                        row[first..=last as usize].fill(SEEN);
                    }
                }
            }
        });
}

/// A step from a voxel to one near it.
struct Step {
    by: [i64; 3],
    length: f32,
    /// It puts the voxel it leads to on the way.
    short: bool,
}

/// The steps: the shortest one in each direction within the neighbourhood.
fn steps(shape: &Shape, neighbourhood: i32) -> Vec<Step> {
    let n = i64::from(neighbourhood);
    // (beyond the volume no step leads anywhere)
    let reach = |k: usize| n.min(shape.dims[k] - 1);
    let mut out = Vec::new();
    let gcd = |mut a: i64, mut b: i64| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a.abs()
    };
    let longest = shape.lengths.iter().fold(0.0f64, |a, &b| a.max(b));
    for z in -reach(2)..=reach(2) {
        for y in -reach(1)..=reach(1) {
            for x in -reach(0)..=reach(0) {
                if gcd(gcd(x, y), z) != 1 {
                    continue;
                }
                let by = [x, y, z];
                let mm: [f64; 3] =
                    std::array::from_fn(|r| (0..3).map(|c| shape.steps[c][r] * by[c] as f64).sum());
                let length = length(mm);
                out.push(Step {
                    by,
                    length: length as f32,
                    short: length <= 1.01 * longest,
                });
            }
        }
    }
    out
}

/// A value and its voxel in the order they are taken: the least value first.
#[derive(Clone, Copy, PartialEq)]
struct Next(f32, u32);

impl Eq for Next {}

impl PartialOrd for Next {
    fn partial_cmp(&self, other: &Next) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Next {
    fn cmp(&self, other: &Next) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0).then(self.1.cmp(&other.1))
    }
}

/// The approximate distances, from voxel to voxel: outwards, then inwards.
///
/// The order is Workbench's to the last voxel, worked out from its answers where the exact and the
/// approximate limit are close together (2026-12-24, 160 drawn surfaces): a voxel waits with a value and goes
/// on with that one, though a long step may have offered it less in the meantime, which is what it keeps.
fn ways(shape: &Shape, limits: &Limits, list: &[u32], values: &mut [f32], state: &mut [u8]) {
    let steps = steps(shape, limits.neighbourhood);
    let mut offers = vec![f32::INFINITY; values.len()];
    let mut open = BinaryHeap::new();
    for sign in [1.0f32, -1.0] {
        if sign < 0.0 {
            offers.fill(f32::INFINITY);
        }
        // offers a voxel's value plus a step to each voxel around it
        let around = |i: usize,
                      value: f32,
                      state: &[u8],
                      offers: &mut [f32],
                      put: &mut dyn FnMut(usize, f32)| {
            let v = shape.of(i);
            for step in &steps {
                let w: [i64; 3] = std::array::from_fn(|k| v[k] + step.by[k]);
                if !shape.holds(w) {
                    continue;
                }
                let w = shape.at(w);
                if state[w] >= EXACT {
                    continue;
                }
                let sum = value + step.length;
                if sum.abs() <= limits.approximate && sum < offers[w] {
                    offers[w] = sum;
                }
                if step.short && offers[w] < f32::INFINITY {
                    put(w, offers[w]);
                }
            }
        };
        for &i in list {
            let i = i as usize;
            let value = match state[i] {
                EXACT => sign * values[i],
                SEEN => offers[i],
                _ => continue,
            };
            if value == f32::INFINITY {
                continue;
            }
            around(i, value, state, &mut offers, &mut |_, _| {});
            let far = |w: usize| matches!(state[w], UNSEEN | FAR);
            if value > 0.0 && shape.beside(shape.of(i)).any(far) {
                open.push(Reverse(Next(value, i as u32)));
            }
        }
        while let Some(Reverse(Next(value, i))) = open.pop() {
            let i = i as usize;
            match state[i] {
                FINAL | FAR => continue,
                EXACT => {}
                seen => {
                    state[i] = if seen == SEEN { FINAL } else { FAR };
                    values[i] = sign * offers[i];
                }
            }
            around(i, value, state, &mut offers, &mut |w, least| {
                open.push(Reverse(Next(least, w as u32)));
            });
        }
        // (what no way reached keeps its last offer)
        for (v, (&o, &s)) in values.iter_mut().zip(offers.iter().zip(&*state)) {
            if s < EXACT && o < f32::INFINITY {
                *v = sign * o;
            }
        }
    }
}
