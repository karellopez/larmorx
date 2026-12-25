// SPDX-License-Identifier: Apache-2.0
//! `-create-signed-distance-volume`: how far each voxel's middle is from a surface, negative inside it
//! (`specs/wb-create-signed-distance-volume.md`).

use std::sync::atomic::{AtomicUsize, Ordering};

use larmorx_core::defects;
use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use crate::nearest::{Faces, Flat, Nearest, Spot, Ties};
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
        // (triangles taken for half-lines leave holes in the band of exact distances)
        if limits.approximate > limits.exact
            && (flat != Flat::Edges || !passes(&shape, limits, &mut values, &mut state))
        {
            let left = ways(&shape, limits, &list, &mut values, &mut state);
            leftovers(left, &mut values, &state, fill, report);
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
    faces: Faces,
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
        // (where the ray tells the sides apart, equally near triangles are as good as each other)
        let ties = match self.normals {
            Some(_) => Ties::Parts,
            None => Ties::Distance,
        };
        let spots = self.tree.below(points, limit, ties);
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
        let c = sides.crossings(p, |t| self.tree.cells().meets(p, t));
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
            faces: Faces::new(points, triangles),
            start,
            around,
            fix,
            border: AtomicUsize::new(0),
            bare: AtomicUsize::new(0),
        }
    }

    fn normal(&self, t: u32) -> [f64; 3] {
        self.faces.normals[t as usize].map(f64::from)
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
        let corners = self.triangles[s.triangle as usize];
        let at: [f64; 3] = std::array::from_fn(|r| {
            (0..3)
                .map(|k| f64::from(s.weights[k]) * f64::from(self.points[corners[k] as usize][r]))
                .sum()
        });
        let to = minus(p.map(f64::from), at);
        let side = match tree.corners(s) {
            [v, -1, _] => match self.at_vertex(p, v, tree) {
                Some(side) => side,
                None if s.distance == 0.0 => return 0.0,
                None => {
                    self.bare.fetch_add(1, Ordering::Relaxed);
                    return if self.fix { s.distance } else { 0.0 };
                }
            },
            [a, b, -1] => {
                let mut both = self
                    .of(a)
                    .iter()
                    .filter(|&&t| self.triangles[t as usize].contains(&b));
                let mut n = [0.0; 3];
                let mut found = 0;
                for &t in both.by_ref().take(2) {
                    found += 1;
                    let one = self.normal(t);
                    (0..3).for_each(|k| n[k] += one[k]);
                }
                if found < 2 {
                    self.border.fetch_add(1, Ordering::Relaxed);
                }
                dot(to, n)
            }
            _ => dot(to, self.normal(s.triangle)),
        };
        if side < 0.0 { -s.distance } else { s.distance }
    }

    /// The side at a vertex: by the triangle there whose normal is most nearly parallel to the line from its
    /// centre to the point, or by the first one that this line meets. None where no triangle has an area.
    fn at_vertex(&self, p: [f32; 3], v: i32, tree: &Nearest) -> Option<f64> {
        let product = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let mut best: Option<(f32, u32, [f32; 3])> = None;
        // (a triangle without an area has no normal, and says nothing)
        let whole = |t: &&u32| self.faces.normals[**t as usize] != [0.0; 3];
        for &t in self.of(v).iter().filter(whole) {
            let [a, b, c] = self.triangles[t as usize].map(|v| self.points[v as usize]);
            let centre: [f32; 3] = std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0);
            let line: [f32; 3] = std::array::from_fn(|k| p[k] - centre[k]);
            let length = product(line, line).sqrt();
            let along = product(line.map(|v| v / length), self.faces.normals[t as usize]).abs();
            // (the first one counts whatever it is; no number is never surpassed)
            if best.is_none_or(|b| along > b.0) {
                best = Some((along, t, centre));
            }
        }
        let (_, own, centre) = best?;
        let first = tree.first_met(p, centre, &self.faces).unwrap_or(own);
        let line = minus(p.map(f64::from), centre.map(f64::from));
        let side = dot(line, self.normal(first));
        // (here, and not on a face or an edge, 0 and no number are inside)
        Some(if side > 0.0 { side } else { -1.0 })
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
    let second = !(2.9 * values.len() as f64 > cost);
    let limit = if second {
        limits.exact
    } else {
        limits.exact.max(limits.approximate)
    };
    let middle = |i: u32| moved(&grid.matrix, shape.of(i as usize).map(|v| v as f32));
    // Where every voxel is asked, Workbench passes over one without a vertex near enough: no place of a triangle
    // is farther from its nearest corner than a third of its longest side's square, by the square. That holds
    // for triangles and not for what counts as a half-line, so there it decides (observed: `reach.py`).
    let near_enough = (second && asked.tree.opens()).then(|| {
        let mut marks = vec![UNSEEN; values.len()];
        let square = f64::from(limit).powi(2) + longest_side(surface) / 3.0;
        near(surface, grid, shape, square.sqrt(), &mut marks);
        marks
    });
    let look = |some: &[u32], limit: f32, values: &mut [f32], state: &mut [u8]| {
        let points: Vec<[f32; 3]> = some.par_iter().map(|&i| middle(i)).collect();
        for (&i, d) in some.iter().zip(asked.distances(&points, limit)) {
            let there = near_enough.as_ref().is_none_or(|n| n[i as usize] == SEEN);
            if d.abs() < limit && there {
                values[i as usize] = d;
                state[i as usize] = EXACT;
            } else {
                state[i as usize] = SEEN;
            }
        }
    };
    if second {
        let all: Vec<u32> = (0..values.len() as u32).collect();
        look(&all, limit, values, state);
        for s in state.iter_mut().filter(|s| **s == SEEN) {
            *s = UNSEEN;
        }
        return all
            .into_iter()
            .filter(|&i| state[i as usize] == EXACT)
            .collect();
    }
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

/// The square of the longest side of a surface's triangles.
fn longest_side(surface: &Surface) -> f64 {
    let at = |v: i32| surface.points[v as usize].map(f64::from);
    let sides = surface.triangles.par_iter().map(|&[a, b, c]| {
        [(a, b), (b, c), (c, a)]
            .map(|(a, b)| {
                let d = minus(at(a), at(b));
                dot(d, d)
            })
            .into_iter()
            .fold(0.0, f64::max)
    });
    sides.reduce(|| 0.0, f64::max)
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

/// The steps: the shortest one in each direction within the neighbourhood, in the order they are offered.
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
    for x in -reach(0)..=reach(0) {
        for y in -reach(1)..=reach(1) {
            for z in -reach(2)..=reach(2) {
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

/// The voxels on the way, the one with the least value first. Many wait with the same value, and which of them
/// comes first decides what others are offered: the heap's moves are those of the search's cells
/// (`specs/wb-surface-sphere-project-unproject.md` §5.3), and a voxel whose value gets less moves up from where
/// it stands.
struct Way {
    /// Its value, the voxel, and whether it can move up.
    heap: Vec<(f32, u32, bool)>,
    /// Where each voxel stands that can.
    at: Vec<u32>,
}

/// Not on the way, or not where it can move up.
const NOWHERE: u32 = u32::MAX;

impl Way {
    fn new(voxels: usize) -> Way {
        Way {
            heap: Vec::new(),
            at: vec![NOWHERE; voxels],
        }
    }

    fn set(&mut self, n: usize, entry: (f32, u32, bool)) {
        self.heap[n] = entry;
        if entry.2 {
            self.at[entry.1 as usize] = n as u32;
        }
    }

    fn up(&mut self, mut n: usize) {
        let entry = self.heap[n];
        while n > 0 {
            let above = (n - 1) / 2;
            if !(entry.0 < self.heap[above].0) {
                break;
            }
            self.set(n, self.heap[above]);
            n = above;
        }
        self.set(n, entry);
    }

    /// One of the list, which waits with this value.
    fn wait(&mut self, value: f32, voxel: usize) {
        self.heap.push((value, voxel as u32, false));
        self.up(self.heap.len() - 1);
    }

    fn stands(&self, voxel: usize) -> bool {
        self.at[voxel] != NOWHERE
    }

    /// Puts a voxel on the way, or moves it up.
    fn put(&mut self, value: f32, voxel: usize) {
        if self.stands(voxel) {
            let n = self.at[voxel] as usize;
            self.heap[n].0 = value;
            self.up(n);
        } else {
            self.heap.push((value, voxel as u32, true));
            self.up(self.heap.len() - 1);
        }
    }

    fn take(&mut self) -> Option<(f32, usize)> {
        let last = self.heap.pop()?;
        let first = self.heap.first().copied().unwrap_or(last);
        if first.2 {
            self.at[first.1 as usize] = NOWHERE;
        }
        if !self.heap.is_empty() {
            let mut n = 0;
            loop {
                let (a, b) = (2 * n + 1, 2 * n + 2);
                if a >= self.heap.len() {
                    break;
                }
                let below = if b < self.heap.len() && self.heap[b].0 < self.heap[a].0 {
                    b
                } else {
                    a
                };
                if !(self.heap[below].0 < last.0) {
                    break;
                }
                self.set(n, self.heap[below]);
                n = below;
            }
            self.set(n, last);
        }
        Some((first.0, first.1 as usize))
    }
}

/// The approximate distances where the exact ones keep inside and outside apart, which is nearly always: then
/// every other voxel's distance is the least sum of an exact one and steps, whatever the order they are taken
/// in, and two passes over the volume find it, one along the rows, the columns and the planes and one back.
/// `false`: the order may matter ([`ways`]), and nothing was changed.
///
/// Why two passes: the steps of a shortest way can be put into any order, those that lead forwards first; on
/// a grid with right angles all of them lead into one octant, so no way leaves the volume.
fn passes(shape: &Shape, limits: &Limits, values: &mut [f32], state: &mut [u8]) -> bool {
    let steps = steps(shape, limits.neighbourhood);
    let longest = steps.iter().fold(0.0f32, |a, s| a.max(s.length));
    let right = (0..3).all(|k| {
        let (a, b) = (k, (k + 1) % 3);
        dot(shape.steps[a], shape.steps[b]).abs() <= 1e-6 * shape.lengths[a] * shape.lengths[b]
    });
    let widest = values
        .par_iter()
        .zip(&*state)
        .map(|(v, &s)| if s == EXACT { v.abs() } else { 0.0 })
        .reduce(|| 0.0, f32::max);
    // (Inside and outside are never a step apart; every voxel looked at has an exact distance; and all voxels
    // a step away from those are reached: else the other way's offers show.)
    if !right
        || !(widest + longest <= limits.approximate)
        || !(f64::from(limits.exact)
            >= f64::from(longest) + shape.lengths.iter().fold(0.0, |a, &b| b.max(a)))
        || !limits.approximate.is_finite()
        || state.par_iter().any(|&s| s == SEEN)
        || !state.par_iter().any(|&s| s == EXACT)
    {
        return false;
    }
    let [nx, ny, nz] = shape.dims.map(|d| d as usize);
    let mut found: Vec<f32> = values
        .par_iter()
        .zip(&*state)
        .map(|(&v, &s)| if s == EXACT { v } else { f32::INFINITY })
        .collect();
    let row = |j: usize, k: usize| (k * ny + j) * nx;
    for back in [false, true] {
        // the steps that lead to a row from rows before it (after it, on the way back)
        let ahead: Vec<&Step> = steps
            .iter()
            .filter(|s| {
                let [_, y, z] = s.by;
                (z, y) != (0, 0) && ((z, y) > (0, 0)) != back
            })
            .collect();
        let beside = shape.lengths[0] as f32;
        let apart = limits.neighbourhood as usize + 1;
        // rows of one wave need none of each other
        for wave in 0..ny + apart * (nz - 1) {
            let rows: Vec<(usize, usize)> = (0..nz)
                .filter_map(|k| {
                    let j = wave.checked_sub(apart * k).filter(|&j| j < ny)?;
                    Some(if back {
                        (ny - 1 - j, nz - 1 - k)
                    } else {
                        (j, k)
                    })
                })
                .collect();
            let all = &found;
            let state = &*state;
            let made: Vec<Vec<f32>> = rows
                .par_iter()
                .with_min_len(4)
                .map(|&(j, k)| {
                    let from: Vec<(&[f32], i64, f32)> = ahead
                        .iter()
                        .filter_map(|s| {
                            let (y, z) = (j as i64 - s.by[1], k as i64 - s.by[2]);
                            let there = (0..ny as i64).contains(&y) && (0..nz as i64).contains(&z);
                            there.then(|| {
                                let at = row(y as usize, z as usize);
                                (&all[at..at + nx], s.by[0], s.length)
                            })
                        })
                        .collect();
                    let at = row(j, k);
                    wide::run(Row {
                        old: &all[at..at + nx],
                        state: &state[at..at + nx],
                        from: &from,
                        beside,
                        back,
                    })
                })
                .collect();
            for (&(j, k), new) in rows.iter().zip(made) {
                let at = row(j, k);
                found[at..at + nx].copy_from_slice(&new);
            }
        }
    }
    let limit = limits.approximate;
    let there = |i: usize| found[i].abs() <= limit;
    // an outside that touches an inside with no surface between them (it is open): what comes first decides
    let mixed = (0..found.len()).into_par_iter().any(|i| {
        there(i)
            && [1, nx, nx * ny]
                .iter()
                .zip(shape.lengths)
                .zip([
                    i % nx + 1 < nx,
                    i / nx % ny + 1 < ny,
                    i / (nx * ny) + 1 < nz,
                ])
                .any(|((step, length), holds)| {
                    let j = i + step;
                    holds
                        && there(j)
                        && (found[i] < 0.0) != (found[j] < 0.0)
                        && found[i].abs() + found[j].abs() > 1.00001 * length as f32
                })
    });
    if mixed {
        return false;
    }
    values
        .par_iter_mut()
        .zip(&mut *state)
        .zip(&found)
        .for_each(|((v, s), &f)| {
            if *s != EXACT && f.abs() <= limit {
                *v = f;
                *s = FAR;
            }
        });
    true
}

/// One row of a pass: the least of its own values, those of rows before it and those beside it, plus the
/// steps, by size; each keeps the sign of where it comes from.
struct Row<'a> {
    old: &'a [f32],
    state: &'a [u8],
    /// The rows, how far along them a step goes, and its length.
    from: &'a [(&'a [f32], i64, f32)],
    beside: f32,
    back: bool,
}

/// The one of two values that is nearer to 0, `b` after a step.
#[inline(always)]
fn closer(a: f32, b: f32, step: f32) -> f32 {
    let far = b.abs() + step;
    if far < a.abs() { far.copysign(b) } else { a }
}

impl Kernel for Row<'_> {
    type Out = Vec<f32>;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Vec<f32> {
        let n = self.old.len();
        let mut new = self.old.to_vec();
        for &(row, by, step) in self.from {
            let (to, from) = if by >= 0 {
                (by as usize, 0)
            } else {
                (0, -by as usize)
            };
            let count = n.saturating_sub(to + from);
            for (a, &b) in new[to..][..count].iter_mut().zip(&row[from..][..count]) {
                *a = closer(*a, b, step);
            }
        }
        // (an exact distance stays)
        for ((a, &old), &s) in new.iter_mut().zip(self.old).zip(self.state) {
            *a = if s == EXACT { old } else { *a };
        }
        let mut last = f32::INFINITY;
        for i in 0..n {
            let i = if self.back { n - 1 - i } else { i };
            if self.state[i] != EXACT {
                new[i] = closer(new[i], last, self.beside);
            }
            last = new[i];
        }
        new
    }
}

/// What steps offered to voxels that no way passed through: such a voxel is not computed, and gets the fill
/// value. Workbench leaves the last offer there, a number that means nothing (WB-40).
fn leftovers(
    left: Vec<(u32, f32)>,
    values: &mut [f32],
    state: &[u8],
    fill: f32,
    report: &mut Report,
) {
    let mut changed = 0;
    // (the later one of a voxel's two counts)
    for &(i, value) in &left {
        if state[i as usize] < EXACT {
            values[i as usize] = value;
        }
    }
    for (i, _) in left {
        let v = &mut values[i as usize];
        if state[i as usize] < EXACT && v.to_bits() != fill.to_bits() {
            changed += 1;
            if report.fix() {
                *v = fill;
            }
        }
    }
    if changed > 0 {
        report.defect(
            &defects::WB_40,
            format!("{changed} voxels beyond the approximate limit"),
        );
    }
}

/// The approximate distances, from voxel to voxel: outwards, then inwards. Gives back the offers that voxels
/// have which no way passed through.
///
/// The order is that of the specification (§3), which shows where the exact and the approximate limit are close
/// together: a voxel of the list waits with the value of its turn and goes on with that one, though it may be
/// offered less in the meantime, which is what it keeps; one that a short step put on the way moves up.
fn ways(
    shape: &Shape,
    limits: &Limits,
    list: &[u32],
    values: &mut [f32],
    state: &mut [u8],
) -> Vec<(u32, f32)> {
    let steps = steps(shape, limits.neighbourhood);
    let mut left = Vec::new();
    let mut offers = vec![f32::INFINITY; values.len()];
    let mut way = Way::new(values.len());
    for sign in [1.0f32, -1.0] {
        if sign < 0.0 {
            offers.fill(f32::INFINITY);
        }
        // offers a voxel's value plus a step to each voxel around it
        let around =
            |i: usize, value: f32, state: &[u8], offers: &mut [f32], mut way: Option<&mut Way>| {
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
                    let less = sum.abs() <= limits.approximate && sum < offers[w];
                    if less {
                        offers[w] = sum;
                    }
                    let Some(way) = &mut way else {
                        continue;
                    };
                    let first = step.short && !way.stands(w) && offers[w] < f32::INFINITY;
                    if first || (less && way.stands(w)) {
                        way.put(offers[w], w);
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
            around(i, value, state, &mut offers, None);
            let far = |w: usize| matches!(state[w], UNSEEN | FAR);
            if value > 0.0 && shape.beside(shape.of(i)).any(far) {
                way.wait(value, i);
            }
        }
        while let Some((value, i)) = way.take() {
            match state[i] {
                FINAL | FAR => continue,
                EXACT => {}
                seen => {
                    state[i] = if seen == SEEN { FINAL } else { FAR };
                    values[i] = sign * offers[i];
                }
            }
            around(i, value, state, &mut offers, Some(&mut way));
        }
        left.extend(
            (0..)
                .zip(offers.iter().zip(&*state))
                .filter(|(_, (o, s))| **s < EXACT && **o < f32::INFINITY)
                .map(|(i, (&o, _))| (i, sign * o)),
        );
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Voxels around a wavy sheet and a ball, with exact distances in a band around them.
    fn band(shape: &Shape, wide: f32, case: usize) -> (Vec<f32>, Vec<u8>, Vec<u32>) {
        let n = shape.dims.iter().product::<i64>() as usize;
        let (mut values, mut state, mut list) = (vec![0.0; n], vec![UNSEEN; n], Vec::new());
        for i in 0..n {
            let v = shape.of(i);
            let p: [f64; 3] = std::array::from_fn(|k| v[k] as f64 * shape.lengths[k]);
            let to = |c: [f64; 3], r: f64| length(minus(p, c)) - r;
            let d = if case.is_multiple_of(2) {
                to([14.0, 13.0, 12.0], 6.0 + case as f64 * 0.37)
            } else {
                to([9.0, 9.0, 10.0], 4.0).min(to([20.0, 18.0, 9.0], 5.0 + case as f64 * 0.2))
            } as f32;
            if d.abs() < wide {
                (values[i], state[i]) = (d, EXACT);
                list.push(i as u32);
            }
        }
        (values, state, list)
    }

    #[test]
    fn two_passes_give_what_the_ways_give() {
        for case in 0..12 {
            let sizes = [[1.0, 1.0, 1.0], [1.2, 0.8, 1.0], [0.9, 1.0, 2.1]][case % 3];
            let mut matrix = crate::matrix::IDENTITY;
            (0..3).for_each(|k| matrix[k][k] = sizes[k]);
            let grid = Grid {
                dims: [27 - case, 25, 12 + case],
                matrix,
            };
            let shape = Shape::new(&grid);
            let limits = Limits {
                exact: 7.0,
                approximate: [20.0, 14.0, 17.5, 30.0][case % 4],
                neighbourhood: 1 + (case % 2) as i32,
                winding: Winding::EvenOdd,
            };
            let (values, state, list) = band(&shape, 7.5, case);
            let (mut a, mut s) = (values.clone(), state.clone());
            ways(&shape, &limits, &list, &mut a, &mut s);
            let (mut b, mut t) = (values, state);
            assert!(passes(&shape, &limits, &mut b, &mut t), "case {case}");
            for i in 0..a.len() {
                let same = (a[i] - b[i]).abs() < 1e-4 && (s[i] >= EXACT) == (t[i] >= EXACT);
                assert!(
                    same,
                    "case {case}, {:?}: {} {}, {} {}",
                    shape.of(i),
                    a[i],
                    s[i],
                    b[i],
                    t[i]
                );
            }
        }
    }

    /// Below an open sheet is inside; beside its border the sign turns with no surface between.
    #[test]
    fn two_passes_leave_an_open_surface_alone() {
        let mut matrix = crate::matrix::IDENTITY;
        (0..3).for_each(|k| matrix[k][k] = 1.0);
        let shape = Shape::new(&Grid {
            dims: [26, 20, 24],
            matrix,
        });
        let limits = Limits {
            exact: 5.0,
            approximate: 20.0,
            neighbourhood: 2,
            winding: Winding::EvenOdd,
        };
        let n = 26 * 20 * 24;
        let (mut values, mut state) = (vec![0.0f32; n], vec![UNSEEN; n]);
        for i in 0..n {
            let [x, _, z] = shape.of(i).map(|v| v as f64);
            let d = (z - 11.5).hypot((x - 13.0).max(0.0)) as f32;
            if d < 6.0 {
                values[i] = if z < 11.5 && x <= 13.0 { -d } else { d };
                state[i] = EXACT;
            }
        }
        let before = (values.clone(), state.clone());
        assert!(!passes(&shape, &limits, &mut values, &mut state));
        assert!(before == (values, state));
    }
}
