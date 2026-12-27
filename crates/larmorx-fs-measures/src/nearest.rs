// SPDX-License-Identifier: Apache-2.0
//! The vertex of a surface nearest to a point.
//!
//! FreeSurfer looks in a table of cubes (`specs/freesurfer-surfio.md` §136.1, §148): the eight cubes nearest to the point, then the
//! others around it, and gives the nearest vertex of all that is not farther than a cube's side. That is the nearest vertex, whatever the cubes: so
//! here the cubes are of the size that fits the surface (some vertices each), whichever a program asks for; the table's own order
//! decides only between vertices equally far.

use larmorx_fs_surf::Columns;

/// Vertices sorted by the cube they lie in.
pub(crate) struct Nearest<'a> {
    at: &'a Columns,
    low: [f64; 3],
    /// Cubes per mm, and along each axis.
    per: f64,
    count: [usize; 3],
    start: Vec<u32>,
    /// The vertices, those of a cube side by side, with their places.
    items: Vec<(u32, [f32; 3])>,
}

/// Vertices a cube should hold about, where the surface goes through it.
const FULL: f64 = 4.0;
/// The most cubes.
const MOST: f64 = 4e6;

impl<'a> Nearest<'a> {
    pub fn new(at: &'a Columns) -> Nearest<'a> {
        Nearest::among(at, |_| true)
    }

    /// The vertices that are `kept` alone.
    pub fn among(at: &'a Columns, kept: impl Fn(usize) -> bool) -> Nearest<'a> {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for v in at.triples().filter(finite) {
            for k in 0..3 {
                low[k] = low[k].min(v[k].into());
                high[k] = high[k].max(v[k].into());
            }
        }
        let long = [0, 1, 2].map(|k| (high[k] - low[k]).max(0.0));
        let [a, b, c] = long;
        // about the area of the box's sides for each vertex
        let area = 2.0 * (a * b + b * c + c * a);
        let mut side = (FULL * area / at.len().max(1) as f64).sqrt().max(1e-6);
        let cubes = |side: f64| long.map(|l| (l / side).floor() + 1.0);
        while cubes(side).iter().product::<f64>() > MOST {
            side *= 1.25;
        }
        let count = cubes(side).map(|n| n.max(1.0) as usize);
        let mut near = Nearest {
            at,
            low: low.map(|v| if v.is_finite() { v } else { 0.0 }),
            per: 1.0 / side,
            count,
            start: vec![0; count.iter().product::<usize>() + 1],
            items: Vec::new(),
        };
        let cube: Vec<u32> = at
            .triples()
            .enumerate()
            .map(|(k, v)| {
                if finite(&v) && kept(k) {
                    near.cube(v.map(f64::from)) as u32
                } else {
                    u32::MAX
                }
            })
            .collect();
        for &c in cube.iter().filter(|&&c| c != u32::MAX) {
            near.start[c as usize + 1] += 1;
        }
        for c in 1..near.start.len() {
            near.start[c] += near.start[c - 1];
        }
        let mut place = near.start.clone();
        near.items = vec![(0, [0.0; 3]); place[place.len() - 1] as usize];
        for (v, &c) in cube.iter().enumerate().filter(|(_, c)| **c != u32::MAX) {
            let k = &mut place[c as usize];
            near.items[*k as usize] = (v as u32, at.at(v));
            *k += 1;
        }
        near
    }

    /// The cube nearest to a point, along each axis.
    fn cell(&self, p: [f64; 3]) -> [i64; 3] {
        [0, 1, 2].map(|k| {
            let c = ((p[k] - self.low[k]) * self.per).floor();
            c.clamp(0.0, self.count[k] as f64 - 1.0) as i64
        })
    }

    fn cube(&self, p: [f64; 3]) -> usize {
        let [x, y, z] = self.cell(p).map(|c| c as usize);
        (x * self.count[1] + y) * self.count[2] + z
    }

    /// Every vertex in the cubes `r` cubes away from `c`.
    fn ring(&self, c: [i64; 3], r: i64, mut each: impl FnMut(u32, [f32; 3])) {
        let ends = |k: usize| (c[k] - r).max(0)..=(c[k] + r).min(self.count[k] as i64 - 1);
        for x in ends(0) {
            for y in ends(1) {
                let wall = (x - c[0]).abs() == r || (y - c[1]).abs() == r;
                let mut row = |from: i64, to: i64| {
                    let (from, to) = (from.max(0), to.min(self.count[2] as i64 - 1));
                    if from > to {
                        return;
                    }
                    let at = (x as usize * self.count[1] + y as usize) * self.count[2];
                    let range = self.start[at + from as usize] as usize
                        ..self.start[at + to as usize + 1] as usize;
                    self.items[range].iter().for_each(|&(v, p)| each(v, p));
                };
                if wall {
                    row(c[2] - r, c[2] + r);
                } else {
                    row(c[2] - r, c[2] - r);
                    row(c[2] + r, c[2] + r);
                }
            }
        }
    }

    /// The squared distance of the vertex nearest to `p`, when it is at most `limit`, and the vertices exactly as far.
    fn search(&self, p: [f64; 3], limit: f64, ties: &mut Vec<u32>) -> Option<f64> {
        self.search_within(p, limit * limit, ties)
    }

    /// [`Nearest::search`] below a squared distance.
    fn search_within(&self, p: [f64; 3], limit: f64, ties: &mut Vec<u32>) -> Option<f64> {
        ties.clear();
        if !p.iter().all(|v| v.is_finite()) {
            return None;
        }
        let c = self.cell(p);
        // how far outside the cubes the point is: no vertex is nearer
        let mut best = limit;
        let side = 1.0 / self.per;
        // (from the point to the nearest wall of its own cube, seen from inside)
        let inside = [0, 1, 2]
            .map(|k| {
                let from = (p[k] - self.low[k]) * self.per - c[k] as f64;
                from.min(1.0 - from)
            })
            .into_iter()
            .fold(f64::INFINITY, f64::min)
            * side;
        let last = (0..3)
            .map(|k| c[k].max(self.count[k] as i64 - 1 - c[k]))
            .max()
            .unwrap_or(0);
        for r in 0..=last {
            // the nearest that a vertex of this ring can be
            let reach = (r - 1).max(0) as f64 * side + inside.max(0.0) * f64::from(r > 0);
            if r > 0 && reach * reach > best * (1.0 + 1e-9) {
                break;
            }
            self.ring(c, r, |v, q| {
                let d = [0, 1, 2].map(|k| f64::from(q[k]) - p[k]);
                let d = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if d < best || (d == best && ties.is_empty()) {
                    best = d;
                    ties.clear();
                    ties.push(v);
                } else if d == best {
                    ties.push(v);
                }
            });
        }
        (!ties.is_empty()).then_some(best)
    }

    /// `MHTfindClosestVertexNoXYZ` (§148.2) in a table of cubes of `side` mm: the nearest vertex not farther than a side, and how far.
    pub fn in_table(&self, p: [f32; 3], side: f32, ties: &mut Vec<u32>) -> Option<(usize, f32)> {
        self.beside(p.map(f64::from), side, f64::INFINITY, ties)
    }

    /// The squared distance of a vertex.
    pub fn square_to(&self, p: [f64; 3], v: u32) -> f64 {
        let q = self.at.at(v as usize);
        let d = [0, 1, 2].map(|k| f64::from(q[k]) - p[k]);
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    }

    /// [`Nearest::in_table`] of a point in double precision; `within`: a squared distance beyond which no vertex matters.
    pub fn beside(
        &self,
        p: [f64; 3],
        side: f32,
        within: f64,
        ties: &mut Vec<u32>,
    ) -> Option<(usize, f32)> {
        let side = f64::from(side);
        let limit = within.min(side * side);
        let square = self.search_within(p, limit, ties)?;
        let far = square.sqrt();
        // FreeSurfer puts a vertex into a cube in single precision, so one beside a cube's wall may lie in the next, and it ends its search
        // when the nearest vertex of the first eight cubes is not farther than half a side: seen only where a distance is that or a whole side
        let close = |limit: f64| (far - limit).abs() < side * 1e-3;
        if close(side / 2.0) || close(side) {
            return self.cube_by_cube(p, side);
        }
        if far > side {
            return None;
        }
        let v = if ties.len() == 1 {
            ties[0]
        } else {
            *ties
                .iter()
                .min_by_key(|&&v| (self.turn(v, p, side), v))
                .unwrap_or(&ties[0])
        };
        Some((v as usize, far as f32))
    }

    /// The nearest vertex that `right` says yes to, wherever it is, the first of several equally near, and how far.
    pub fn first_right(
        &self,
        p: [f64; 3],
        mut right: impl FnMut(u32, [f64; 3]) -> bool,
    ) -> Option<(usize, f64)> {
        if !p.iter().all(|v| v.is_finite()) {
            return None;
        }
        let c = self.cell(p);
        let side = 1.0 / self.per;
        let last = (0..3)
            .map(|k| c[k].max(self.count[k] as i64 - 1 - c[k]))
            .max()
            .unwrap_or(0);
        let mut best = (f64::INFINITY, u32::MAX);
        for r in 0..=last {
            let reach = (r - 1).max(0) as f64 * side;
            if reach * reach > best.0 * (1.0 + 1e-9) {
                break;
            }
            self.ring(c, r, |v, q| {
                let way = [0, 1, 2].map(|k| p[k] - f64::from(q[k]));
                let d = way[0] * way[0] + way[1] * way[1] + way[2] * way[2];
                if (d < best.0 || (d == best.0 && v < best.1)) && right(v, way) {
                    best = (d, v);
                }
            });
        }
        (best.1 != u32::MAX).then_some((best.1 as usize, best.0.sqrt()))
    }

    /// The table's search as FreeSurfer does it.
    fn cube_by_cube(&self, p: [f64; 3], side: f64) -> Option<(usize, f32)> {
        let c = self.cell(p);
        let rings = (side * 1.01 * self.per).ceil() as i64 + 1;
        // the best of the first eight cubes, and of all twenty-seven: the squared distance, the turn, the vertex
        let mut best = [(f64::INFINITY, [0i64; 4], u32::MAX); 2];
        for r in 0..=rings {
            self.ring(c, r, |v, q| {
                let d = [0, 1, 2].map(|k| f64::from(q[k]) - p[k]);
                let d = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                let turn = self.turn(v, p, side);
                if turn[1..].iter().any(|t| t.abs() > 1) {
                    return;
                }
                for b in best.iter_mut().skip(turn[0] as usize) {
                    if d < b.0 || (d == b.0 && (turn, v) < (b.1, b.2)) {
                        *b = (d, turn, v);
                    }
                }
            });
        }
        let found = if best[0].0.sqrt() <= side / 2.0 {
            best[0]
        } else {
            best[1]
        };
        let far = found.0.sqrt();
        (found.2 != u32::MAX && far <= side).then_some((found.2 as usize, far as f32))
    }

    /// When the table's search comes to a vertex's cube: the eight cubes nearest to the point first, then the others around it.
    fn turn(&self, v: u32, p: [f64; 3], side: f64) -> [i64; 4] {
        let cube = |x: f64| x / side + 1000.0;
        let q = self.at.at(v as usize);
        let mut turn = [0; 4];
        for k in 0..3 {
            let own = cube(p[k]).trunc();
            let first = if cube(p[k]) - own <= 0.5 { -1 } else { 0 };
            let there = (q[k] / side as f32 + 1000.0).trunc() as i64 - own as i64;
            turn[k + 1] = there;
            turn[0] |= i64::from(!(first..=first + 1).contains(&there));
        }
        turn
    }

    /// The brute-force search (§148.3): distances in single precision, the first of the nearest; how far.
    pub fn of_all(&self, p: [f32; 3], ties: &mut Vec<u32>) -> Option<(usize, f32)> {
        let square = self.search(p.map(f64::from), 1e4, ties)?;
        // every vertex that could be the nearest once rounded
        let mut best = (f32::INFINITY, u32::MAX);
        let c = self.cell(p.map(f64::from));
        let reach = square.sqrt() * (1.0 + 1e-5) + 1e-4;
        let rings = (reach * self.per).ceil() as i64 + 1;
        for r in 0..=rings {
            self.ring(c, r, |v, q| {
                let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                let d = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if d < best.0 || (d == best.0 && v < best.1) {
                    best = (d, v);
                }
            });
        }
        (best.1 != u32::MAX).then_some((best.1 as usize, best.0.sqrt()))
    }
}

fn finite(v: &[f32; 3]) -> bool {
    v.iter().all(|c| c.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_a_look_at_every_vertex() {
        let mut s = 7u64;
        let mut draw = |n: u64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 20) % n
        };
        // whole numbers: many vertices equally far
        for (n, wide) in [(1, 5), (40, 6), (3000, 40), (5000, 400)] {
            let at = Columns::from_triples(
                (0..n)
                    .map(|_| [0, 1, 2].map(|_| draw(wide) as f32 - 3.0))
                    .collect::<Vec<_>>()
                    .into_iter(),
            );
            let near = Nearest::new(&at);
            let mut ties = Vec::new();
            // (a table's search in cubes of so many mm, every cube looked at)
            let by_cubes = |p: [f64; 3], side: f64| {
                let mut best = [(f64::INFINITY, [0i64; 4], 0u32); 2];
                for v in 0..n as u32 {
                    let turn = near.turn(v, p, side);
                    let q = at.at(v as usize).map(f64::from);
                    let d: f64 = (0..3).map(|k| (q[k] - p[k]) * (q[k] - p[k])).sum();
                    if turn[1..].iter().all(|t| t.abs() < 2) {
                        for b in best.iter_mut().skip(turn[0] as usize) {
                            if (d, turn, v) < *b {
                                *b = (d, turn, v);
                            }
                        }
                    }
                }
                let b = if best[0].0.sqrt() <= side / 2.0 {
                    best[0]
                } else {
                    best[1]
                };
                (b.0.sqrt() <= side).then_some(b.2 as usize)
            };
            for _ in 0..60 {
                let p = [0, 1, 2].map(|_| draw(2 * wide + 20) as f32 / 2.0 - 10.0);
                let far = |v: usize| {
                    let q = at.at(v);
                    (0..3).map(|k| f64::from(q[k] - p[k]).powi(2)).sum::<f64>()
                };
                let least = (0..n).map(far).fold(f64::INFINITY, f64::min);
                let all = near.of_all(p, &mut ties).map(|v| v.0);
                assert_eq!(all, (0..n).find(|&v| far(v) == least));
                let found = near.in_table(p, 9.0, &mut ties);
                assert_eq!(found.is_some(), least <= 81.0);
                if let Some((v, d)) = found {
                    assert_eq!((far(v), d), (least, least.sqrt() as f32));
                }
                let q = p.map(f64::from);
                for side in [2.0f32, 6.0] {
                    let found = near.in_table(p, side, &mut ties).map(|v| v.0);
                    assert_eq!(found, by_cubes(q, side.into()), "{p:?} in cubes of {side}");
                }
                // the nearest with an odd number
                let odd = near.first_right(q, |v, _| v % 2 == 1).map(|v| v.0);
                let mut want: Vec<usize> = (0..n).filter(|v| v % 2 == 1).collect();
                want.sort_by(|&a, &b| far(a).total_cmp(&far(b)).then(a.cmp(&b)));
                assert_eq!(odd, want.first().copied());
            }
        }
    }
}
