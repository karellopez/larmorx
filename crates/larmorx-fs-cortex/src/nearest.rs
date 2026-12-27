// SPDX-License-Identifier: Apache-2.0
//! The vertex nearest to a point, among one surface's: what every mapping between two subjects' registered spheres asks, some hundred
//! thousand times.
//!
//! The vertices are put in the order of the cells of a grid, some two vertices wide, so that a row of cells is one piece of memory. A
//! search looks at the few cells around its point and is over when no other cell can hold a nearer vertex.
//!
//! The nearest vertex is a fact, but for two vertices equally far; then the answer is FreeSurfer's: the one its table of cells of
//! 16 mm meets first (`specs/freesurfer-surfio.md` §148), or the first in the list where it compares them all (§148.3).

use std::borrow::Cow;

use larmorx_fs_surf::Columns;
use larmorx_fs_surf::threads::{each, pieces};

/// The size of FreeSurfer's cells in these programs, in millimetres.
const TABLE: f64 = 16.0;
/// How far its table is searched (a cell) before it compares every vertex.
const REACH: f64 = TABLE;
/// The farthest a vertex can be from a point and still be found when all are compared.
const FARTHEST: f32 = 1e4;
/// The searches of a job.
const PIECE: usize = 1024;

/// How FreeSurfer looks for a vertex: which one of several equally near it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Search {
    /// By its table, then, where it has no vertex, by comparing all.
    Table,
    /// By comparing all.
    All,
}

/// The nearest vertex so far.
#[derive(Clone, Copy)]
struct Best {
    /// Its distance squared.
    far: f64,
    vertex: u32,
    /// Another vertex is as near.
    shared: bool,
}

impl Best {
    #[inline(always)]
    fn or(&mut self, far: f64, vertex: u32) {
        if far < self.far {
            *self = Best {
                far,
                vertex,
                shared: false,
            };
        } else if far == self.far {
            self.shared |= vertex != self.vertex;
        }
    }
}

/// A surface's vertices in the order of a grid's cells.
#[derive(Clone)]
pub struct Cells<'a> {
    at: Cow<'a, Columns>,
    /// The grid: its corner, its cells' size, how many along each axis.
    low: [f64; 3],
    size: f64,
    many: [usize; 3],
    /// Where each cell's vertices begin, in the lists below.
    begin: Vec<u32>,
    vertex: Vec<u32>,
    place: Vec<[f32; 3]>,
}

/// `go` of the numbers below `many` from `begin` upwards, then downwards, in either direction until it is false.
#[inline(always)]
fn outwards(many: usize, begin: usize, mut go: impl FnMut(usize) -> bool) {
    let _ = (begin..many).all(&mut go);
    let _ = (0..begin).rev().all(go);
}

fn squared(a: [f32; 3], b: [f64; 3]) -> f64 {
    let d: [f64; 3] = std::array::from_fn(|k| f64::from(a[k]) - b[k]);
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// The distance as FreeSurfer has it where it compares every vertex: in `float`, the root rounded too (so more are equally near).
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d: [f32; 3] = std::array::from_fn(|k| a[k] - b[k]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

impl<'a> Cells<'a> {
    /// The grid of a surface's vertices; none when a coordinate is not a number.
    pub fn new(at: &'a Columns) -> Option<Cells<'a>> {
        Cells::over(Cow::Borrowed(at))
    }

    /// The same with the vertices its own.
    pub fn of(at: Columns) -> Option<Cells<'static>> {
        Cells::over(Cow::Owned(at))
    }

    fn over(at: Cow<'_, Columns>) -> Option<Cells<'_>> {
        let n = at.len();
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        for t in at.triples() {
            if !t.iter().all(|c| c.is_finite()) {
                return None;
            }
            for k in 0..3 {
                low[k] = low[k].min(t[k]);
                high[k] = high[k].max(t[k]);
            }
        }
        if n == 0 {
            return None;
        }
        let low = low.map(f64::from);
        let span: [f64; 3] = std::array::from_fn(|k| f64::from(high[k]) - low[k]);
        // a sphere of this width, its vertices evenly spread: two of them a cell's side
        let width = span.iter().copied().fold(0.0, f64::max).max(1e-3);
        let size = (2.0 * width * (3.2 / n as f64).sqrt()).max(width / 200.0);
        let many = span.map(|s| (s / size) as usize + 1);
        let mut cells = Cells {
            at: Cow::Owned(Columns::default()),
            low,
            size,
            many,
            begin: vec![0; many.iter().product::<usize>() + 1],
            vertex: vec![0; n],
            place: vec![[0.0; 3]; n],
        };
        for t in at.triples() {
            let c = cells.cell(t.map(f64::from));
            cells.begin[c + 1] += 1;
        }
        let mut sum = 0;
        for b in &mut cells.begin {
            sum += *b;
            *b = sum;
        }
        let mut next = cells.begin.clone();
        for (v, t) in at.triples().enumerate() {
            let c = cells.cell(t.map(f64::from));
            let to = next[c] as usize;
            next[c] += 1;
            cells.vertex[to] = v as u32;
            cells.place[to] = t;
        }
        cells.at = at;
        Some(cells)
    }

    /// The cell's number along each axis, the outermost for what lies outside.
    fn along(&self, p: [f64; 3]) -> [usize; 3] {
        std::array::from_fn(|k| self.index(p[k], k))
    }

    #[inline(always)]
    fn index(&self, x: f64, axis: usize) -> usize {
        (((x - self.low[axis]) / self.size) as usize).min(self.many[axis] - 1)
    }

    fn cell(&self, p: [f64; 3]) -> usize {
        let [i, j, k] = self.along(p);
        i + self.many[0] * (j + self.many[1] * k)
    }

    /// The pieces of the lists that hold every vertex within `r` of a point.
    fn within(&self, p: [f64; 3], r: f64, mut piece: impl FnMut(std::ops::Range<usize>)) {
        let a = self.along(p.map(|c| c - r));
        let b = self.along(p.map(|c| c + r));
        for k in a[2]..=b[2] {
            for j in a[1]..=b[1] {
                let row = self.many[0] * (j + self.many[1] * k);
                piece(self.begin[row + a[0]] as usize..self.begin[row + b[0] + 1] as usize);
            }
        }
    }

    /// How far a coordinate is from a slab of cells along an axis, a little less than it is (rounding).
    fn apart(&self, x: f64, axis: usize, cell: usize) -> f64 {
        let begin = self.low[axis] + cell as f64 * self.size;
        let d = f64::max(begin - x, x - (begin + self.size));
        (d - 1e-6 * self.size).max(0.0)
    }

    /// Looks for a vertex nearer than the best one so far, whose distance squared bounds where to look: from the point's own row of cells
    /// outwards as far as the ball around the point still reaches, of every row the piece inside it.
    fn nearer(&self, p: [f64; 3], best: &mut Best) {
        let [_, middle, slice] = self.along(p);
        outwards(self.many[2], slice, |k| {
            let z = self.apart(p[2], 2, k);
            if z * z > best.far {
                return false;
            }
            outwards(self.many[1], middle, |j| {
                let y = self.apart(p[1], 1, j);
                let left = best.far - (z * z + y * y);
                if left < 0.0 {
                    return false;
                }
                let r = left.sqrt() * (1.0 + 1e-12);
                let row = self.many[0] * (j + self.many[1] * k);
                let ends = [p[0] - r, p[0] + r].map(|x| row + self.index(x, 0));
                let piece = self.begin[ends[0]] as usize..self.begin[ends[1] + 1] as usize;
                for (t, &v) in self.place[piece.clone()].iter().zip(&self.vertex[piece]) {
                    best.or(squared(*t, p), v);
                }
                true
            });
            true
        });
    }

    /// The smallest distance squared from a point to a vertex, and a vertex at it. `near`: a vertex that may be near, to begin with.
    fn least(&self, p: [f64; 3], near: Option<u32>) -> Best {
        if let Some(vertex) = near {
            let mut best = Best {
                far: squared(self.at.at(vertex as usize), p),
                vertex,
                shared: false,
            };
            self.nearer(p, &mut best);
            return best;
        }
        let mut best = Best {
            far: f64::INFINITY,
            vertex: 0,
            shared: false,
        };
        let mut r = self.size / 2.0;
        loop {
            self.within(p, r, |piece| {
                for (t, &v) in self.place[piece.clone()].iter().zip(&self.vertex[piece]) {
                    best.or(squared(*t, p), v);
                }
            });
            if best.far <= r * r {
                return best;
            }
            if best.far.is_finite() {
                // (no vertex is nearer than the nearest within this one's distance)
                self.nearer(p, &mut best);
                return best;
            }
            r *= 2.0;
        }
    }

    /// The vertex nearest to `p`; none when all are farther than FreeSurfer looks (10,000 mm), or `p` is not a number.
    pub fn nearest(&self, p: [f32; 3], how: Search) -> Option<u32> {
        self.nearest_from(p, how, None)
    }

    /// The same, beginning with a vertex that may be near (the nearest one of a point beside this one): sooner found, the same answer.
    pub fn nearest_from(&self, p: [f32; 3], how: Search, near: Option<u32>) -> Option<u32> {
        if !p.iter().all(|c| c.is_finite()) {
            return None;
        }
        let q = p.map(f64::from);
        let Best {
            far: least,
            vertex,
            shared,
        } = self.least(q, near);
        if how == Search::Table && least.sqrt() <= REACH {
            return Some(if shared {
                self.first_met(q, least)
            } else {
                vertex
            });
        }
        self.first_listed(p, q, least)
    }

    /// The distance from a point to a vertex.
    pub fn distance(&self, vertex: u32, p: [f32; 3]) -> f64 {
        squared(self.at.at(vertex as usize), p.map(f64::from)).sqrt()
    }

    /// Whether FreeSurfer's table alone, without comparing all, finds this vertex from that point.
    pub fn in_reach(&self, vertex: u32, p: [f32; 3]) -> bool {
        self.distance(vertex, p) <= REACH
    }

    /// Of the vertices at the distance `least` squared the one FreeSurfer's table gives.
    fn first_met(&self, q: [f64; 3], least: f64) -> u32 {
        let mut first = ((i32::MAX, [0; 3]), u32::MAX);
        self.within(q, least.sqrt() * (1.0 + 1e-12), |piece| {
            for (t, &v) in self.place[piece.clone()].iter().zip(&self.vertex[piece]) {
                if squared(*t, q) == least {
                    first = first.min((turn(*t, q), v));
                }
            }
        });
        first.1
    }

    /// The nearest by distances in `float`, the first in the list of several.
    fn first_listed(&self, p: [f32; 3], q: [f64; 3], least: f64) -> Option<u32> {
        // (rounding changes a distance squared by less than a part in a million)
        let mut first = (f32::INFINITY, u32::MAX);
        self.within(
            q,
            least.sqrt() * (1.0 + 2e-6) + f64::MIN_POSITIVE,
            |piece| {
                for (t, &v) in self.place[piece.clone()].iter().zip(&self.vertex[piece]) {
                    let d = distance(*t, p);
                    if d < first.0 || d == first.0 && v < first.1 {
                        first = (d, v);
                    }
                }
            },
        );
        (first.0 < FARTHEST).then_some(first.1)
    }

    /// The vertex of this surface nearest to each of another's, on `threads` threads; the first that has none as an error.
    pub fn nearest_to(
        &self,
        points: &Columns,
        how: Search,
        threads: usize,
    ) -> Result<Vec<u32>, usize> {
        let mut to = vec![u32::MAX; points.len()];
        each(threads, pieces(&mut to, PIECE), |(first, piece)| {
            for (k, x) in piece.iter_mut().enumerate() {
                *x = self.nearest(points.at(first + k), how).unwrap_or(u32::MAX);
            }
        });
        match to.iter().position(|&v| v == u32::MAX) {
            Some(k) => Err(k),
            None => Ok(to),
        }
    }

    pub fn points(&self) -> &Columns {
        &self.at
    }
}

/// When FreeSurfer's table meets a vertex: its cells around the point's in their turn (§148.1 (e)).
fn turn(vertex: [f32; 3], p: [f64; 3]) -> (i32, [i32; 3]) {
    let mut by = [0; 3];
    let mut near = true;
    for k in 0..3 {
        let own = (vertex[k] / TABLE as f32 + 1000.0) as i32;
        let place = p[k] / TABLE + 1000.0;
        let cell = place as i32;
        by[k] = own.clamp(0, 1999) - cell;
        let first = if place - f64::from(cell) <= 0.5 {
            -1
        } else {
            0
        };
        near &= (first..=first + 1).contains(&by[k]);
    }
    let shell = by.iter().map(|d| d.abs()).max().unwrap_or(0).max(1);
    (if near { 0 } else { shell }, by)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points of a sphere, some of them twice, and points between them.
    fn sphere(n: usize) -> Columns {
        let golden = 2.399_963_229_728_653_f64;
        Columns::from_triples((0..n).map(|k| {
            let z = 1.0 - 2.0 * (k as f64 + 0.5) / n as f64;
            let r = (1.0 - z * z).sqrt();
            let a = golden * k as f64;
            // (a coarse rounding: equal distances are frequent)
            [r * a.cos(), r * a.sin(), z].map(|c| (c * 40.0).round() as f32 * 2.5)
        }))
    }

    #[test]
    fn the_nearest_of_all() {
        let (a, b) = (sphere(3000), sphere(777));
        let cells = Cells::new(&a).unwrap();
        for threads in [1, 3] {
            let found = cells.nearest_to(&b, Search::All, threads).unwrap();
            for (v, &f) in found.iter().enumerate() {
                let p = b.at(v);
                let near = Some((v * 31 % a.len()) as u32);
                assert_eq!(cells.nearest_from(p, Search::All, near), Some(f), "{v}");
                let all = (0..a.len()).map(|k| (distance(a.at(k), p), k as u32));
                let first = all.min_by(|x, y| x.partial_cmp(y).unwrap()).unwrap();
                assert_eq!(first.1, f, "{v}");
            }
        }
        let by_table = cells.nearest_to(&b, Search::Table, 2).unwrap();
        for (v, &f) in by_table.iter().enumerate() {
            let p = b.at(v).map(f64::from);
            let all = (0..a.len()).map(|k| squared(a.at(k), p));
            assert_eq!(squared(a.at(f as usize), p), all.fold(1e9, f64::min), "{v}");
            let near = Some((v * 17 % a.len()) as u32);
            assert_eq!(
                cells.nearest_from(b.at(v), Search::Table, near),
                Some(f),
                "{v}"
            );
        }
    }

    /// Two spheres as large as `fsaverage`'s.
    #[test]
    #[ignore = "a timing"]
    fn speed() {
        let even = |n: usize| {
            Columns::from_triples((0..n).map(|k| {
                let z = 1.0 - 2.0 * (k as f64 + 0.5) / n as f64;
                let (r, a) = ((1.0 - z * z).sqrt(), 2.399_963_229_728_653 * k as f64);
                [r * a.cos(), r * a.sin(), z].map(|c| (100.0 * c) as f32)
            }))
        };
        let (a, b) = (even(163_842), even(140_000));
        for threads in [1, 4, 8] {
            let begun = std::time::Instant::now();
            let cells = Cells::new(&a).unwrap();
            cells.nearest_to(&b, Search::Table, threads).unwrap();
            println!(
                "{threads} threads: {:.1} ms",
                1e3 * begun.elapsed().as_secs_f64()
            );
            let begun = std::time::Instant::now();
            let mut last = None;
            for v in 0..b.len() {
                last = cells.nearest_from(b.at(v), Search::Table, last);
            }
            println!(
                "   one from the last: {:.1} ms",
                1e3 * begun.elapsed().as_secs_f64()
            );
        }
    }

    #[test]
    fn far_away() {
        let a = Columns::from_triples([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]].into_iter());
        let cells = Cells::new(&a).unwrap();
        for how in [Search::Table, Search::All] {
            assert_eq!(cells.nearest([9000.0, 1.0, 0.0], how), Some(1));
            assert_eq!(cells.nearest([-90.0, 1.0, 0.0], how), Some(0));
            assert_eq!(cells.nearest([10001.5, 0.0, 0.0], how), None);
            assert_eq!(cells.nearest([f32::NAN, 0.0, 0.0], how), None);
        }
        assert!(Cells::new(&Columns::from_triples([[f32::NAN; 3]].into_iter())).is_none());
        assert!(Cells::new(&Columns::from_triples(std::iter::empty())).is_none());
    }
}
