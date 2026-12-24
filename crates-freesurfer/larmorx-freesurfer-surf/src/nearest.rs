// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The closest vertex of many points (relay 3 of track F, for `mri_surf2volseg`): FreeSurfer's two
//! searches, `MHTfindClosestVertexNoXYZ` in a table of large buckets and
//! `MRISfindMinDistanceVertexWithDotCheckXYZ` (`utils/mrisurf_metricProperties.cpp`, every vertex
//! in turn), answered from the vertices kept by small cells of space ([`VertexGrid`], larmorx's own
//! code): the same vertex and the same distance, bit for bit, from the few vertices around the
//! point. FreeSurfer looks at 27 buckets of 16 mm, some 10,000 vertices, for the first and at the
//! whole surface for the second.
//!
//! Why the answers are FreeSurfer's: both searches keep the vertex of least distance, each distance
//! computed by the same operations here; the cells are visited by growing shells until the next
//! shell's nearest point is farther than the best. Of equal distances the second search keeps the
//! vertex of least number, and so does the grid; the first keeps the one its buckets give first, so
//! a tie is left to the table itself, as is a point whose best distance is about one
//! where the table's search changes its reach.

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add64, mul64, sqrt64, sub64};

use crate::mht::Mht;
use crate::mhtfind::VertexPositions;
use crate::mris::Mris;
use crate::tritri::narrow;

/// A cell's size (mm), larger for a surface wider than [`CELLS`] of them.
const CELL: f64 = 2.0;
/// The most cells along an axis.
const CELLS: f64 = 256.0;
/// The distances (mm) within which the table's own search is asked: at least this, and a
/// thousandth of the table's resolution (its buckets are found in `float`).
const MARGIN: f64 = 0.01;
/// The room (mm) left for the rounding of a point's place among the cells.
const ROUNDING: f64 = 1e-6;

/// A vertex: its position, its normal, its number.
#[derive(Clone, Copy)]
struct Place {
    p: [f32; 3],
    n: [f32; 3],
    vno: i32,
}

/// A surface's vertices that are not ripped, by cells of space.
pub struct VertexGrid {
    low: [f64; 3],
    cell: f64,
    dims: [i64; 3],
    /// Where each cell's vertices start in `places` (and where the last ones end).
    start: Vec<u32>,
    places: Vec<Place>,
    /// Whether every vertex has a finite position (else the first search is the table's).
    finite: bool,
    /// The largest coordinate, without its sign.
    reach: f64,
}

/// The state of a search: the least distance, its vertex, whether another has the same.
struct Best {
    distance: f64,
    vno: i32,
    tie: bool,
}

impl VertexGrid {
    /// The current positions and normals of `mris`'s vertices without the ripped ones.
    pub fn new(mris: &Mris) -> VertexGrid {
        let n = usize::try_from(mris.nvertices).unwrap_or(0);
        let mut all = Vec::with_capacity(n);
        let mut finite = true;
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for vno in 0..n {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let p = [v.x, v.y, v.z];
            if !p.iter().all(|x| x.is_finite()) {
                // (never the closest of the second search: its distance is not finite)
                finite = false;
                continue;
            }
            for k in 0..3 {
                low[k] = low[k].min(f64::from(p[k]));
                high[k] = high[k].max(f64::from(p[k]));
            }
            all.push(Place {
                p,
                n: [v.nx, v.ny, v.nz],
                vno: vno as i32,
            });
        }
        if all.is_empty() {
            (low, high) = ([0.0; 3], [0.0; 3]);
        }
        let widest = (0..3).map(|k| high[k] - low[k]).fold(0.0, f64::max);
        let cell = CELL.max(widest / CELLS);
        let dims: [i64; 3] =
            std::array::from_fn(|k| ((high[k] - low[k]) / cell).floor() as i64 + 1);
        let mut grid = VertexGrid {
            low,
            cell,
            dims,
            start: vec![0; (dims[0] * dims[1] * dims[2]) as usize + 1],
            places: Vec::new(),
            finite,
            reach: (0..3)
                .map(|k| low[k].abs().max(high[k].abs()))
                .fold(0.0, f64::max),
        };
        // (a counting sort: the vertices of a cell in the order of their numbers)
        let cells: Vec<u32> = all
            .iter()
            .map(|v| grid.index(grid.cell_of(v.p.map(f64::from))) as u32)
            .collect();
        for &c in &cells {
            grid.start[c as usize + 1] += 1;
        }
        for c in 1..grid.start.len() {
            grid.start[c] += grid.start[c - 1];
        }
        let mut next = grid.start.clone();
        let mut order = vec![0u32; all.len()];
        for (k, &c) in cells.iter().enumerate() {
            order[next[c as usize] as usize] = k as u32;
            next[c as usize] += 1;
        }
        grid.places = order.iter().map(|&k| all[k as usize]).collect();
        grid
    }

    /// The cell of a point, the nearest one of the grid for a point outside it.
    fn cell_of(&self, p: [f64; 3]) -> [i64; 3] {
        std::array::from_fn(|k| {
            (((p[k] - self.low[k]) / self.cell).floor() as i64).clamp(0, self.dims[k] - 1)
        })
    }

    fn index(&self, c: [i64; 3]) -> usize {
        ((c[0] * self.dims[1] + c[1]) * self.dims[2] + c[2]) as usize
    }

    /// Every vertex that may be at most `best`'s distance from `p`, shown to `see`, which updates
    /// `best`: the point's cell, then shells of cells around it.
    fn search(&self, p: [f64; 3], best: &mut Best, mut see: impl FnMut(&Place, &mut Best)) {
        let c = self.cell_of(p);
        let farthest = (0..3)
            .map(|k| c[k].max(self.dims[k] - 1 - c[k]))
            .max()
            .unwrap_or(0);
        for r in 0..=farthest {
            // (cells `r` away: at least `r - 1` whole cells lie between)
            let gap = (r - 1) as f64 * self.cell - ROUNDING;
            if gap > best.distance {
                break;
            }
            let along = |k: usize| (c[k] - r).max(0)..=(c[k] + r).min(self.dims[k] - 1);
            // (the same bound along one axis)
            let off = |n: i64| ((n.abs() - 1) as f64 * self.cell - ROUNDING).max(0.0);
            for x in along(0) {
                for y in along(1) {
                    let (dx, dy) = (off(x - c[0]), off(y - c[1]));
                    if dx * dx + dy * dy > best.distance * best.distance {
                        continue;
                    }
                    let wall = (x - c[0]).abs() == r || (y - c[1]).abs() == r;
                    let mut row = |z: i64| {
                        let i = self.index([x, y, z]);
                        let (a, b) = (self.start[i] as usize, self.start[i + 1] as usize);
                        for v in &self.places[a..b] {
                            see(v, best);
                        }
                    };
                    if wall {
                        along(2).for_each(&mut row);
                    } else {
                        for z in [c[2] - r, c[2] + r] {
                            if (0..self.dims[2]).contains(&z) {
                                row(z);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The distance of a point to the box of the vertices, at least (0 inside it).
    fn beyond(&self, p: [f64; 3]) -> f64 {
        let square: f64 = (0..3)
            .map(|k| {
                let high = self.low[k] + self.dims[k] as f64 * self.cell;
                let d = (self.low[k] - p[k]).max(p[k] - high).max(0.0);
                d * d
            })
            .sum();
        (square.sqrt() - ROUNDING).max(0.0)
    }

    /// `MHTfindClosestVertexNoXYZ(table, mris, x, y, z, &min_dist)` for a table of the same
    /// surface's current positions made with the resolution `res`, whose vertices were ripped after
    /// or before (`at`: its positions): `(vertex, distance)`, `(-1, 1000)` when none lies within
    /// `res`.
    #[allow(clippy::too_many_arguments)]
    pub fn closest_in_table(
        &self,
        g: &mut Globals,
        err: &mut dyn Write,
        mris: &Mris,
        (table, at): (&Mht, &VertexPositions),
        res: f64,
        p: [f32; 3],
    ) -> Result<(i32, f32), Fatal> {
        let probe = p.map(f64::from);
        let margin = MARGIN.max(1e-3 * res);
        // (far inside the table's 2,000 buckets along each axis)
        let inside = |x: f64| x.abs() < 900.0 * res;
        if self.finite && inside(self.reach) && probe.iter().all(|&x| inside(x)) {
            if self.places.is_empty() || self.beyond(probe) > res + margin {
                return Ok((-1, 1000.0));
            }
            // the search's own square, the least one kept
            let mut square = f64::INFINITY;
            let mut best = Best {
                distance: res + margin,
                vno: -1,
                tie: false,
            };
            self.search(probe, &mut best, |v, best| {
                let d: [f64; 3] = std::array::from_fn(|k| sub64(f64::from(v.p[k]), probe[k]));
                let sq = add64(
                    add64(mul64(d[0], d[0]), mul64(d[1], d[1])),
                    mul64(d[2], d[2]),
                );
                if sq < square {
                    square = sq;
                    best.vno = v.vno;
                    best.tie = false;
                    best.distance = sqrt64(sq).min(res + margin);
                } else if sq == square {
                    best.tie = true;
                }
            });
            let distance = sqrt64(square);
            let near = |x: f64| (distance - x).abs() <= margin;
            if best.vno < 0 || distance > res + margin {
                return Ok((-1, 1000.0));
            }
            if !best.tie && !near(0.5 * res) && !near(res) {
                return Ok((best.vno, narrow(distance)));
            }
        }
        table.find_closest_vertex_no_xyz_at(g, err, mris, at, p)
    }

    /// `MRISfindMinDistanceVertexWithDotCheckXYZ(mris, x, y, z, mri, dot_dir, &vno)`: the closest
    /// vertex whose way to the point runs with its normal (`dot_dir` 1) or against it (-1), the
    /// first of equal distances: `(vertex, distance)`, `(-1, 1e10)` when there is none.
    pub fn closest_with_dot_check(&self, p: [f64; 3], dot_dir: f64) -> (i32, f64) {
        let mut best = Best {
            distance: 1e10,
            vno: -1,
            tie: false,
        };
        self.search(p, &mut best, |v, best| {
            let d: [f64; 3] = std::array::from_fn(|k| sub64(p[k], f64::from(v.p[k])));
            let n = v.n.map(f64::from);
            let dot = add64(
                add64(mul64(n[0], d[0]), mul64(n[1], d[1])),
                mul64(n[2], d[2]),
            );
            if mul64(dot, dot_dir) < 0.0 {
                return;
            }
            let dist = sqrt64(add64(
                add64(mul64(d[0], d[0]), mul64(d[1], d[1])),
                mul64(d[2], d[2]),
            ));
            if dist < best.distance || (dist == best.distance && v.vno < best.vno) {
                best.distance = dist;
                best.vno = v.vno;
            }
        });
        (best.vno, best.distance)
    }

    /// [`VertexGrid::closest_in_table`]'s vertex (-1: none) among those `seen` tells, for a table
    /// whose search leaves some of its vertices out (those ripped since it was made; relay 81 of
    /// track D, `mris_place_surface --mm-refine`): `None` where the table itself must be asked.
    pub fn closest_seen(&self, res: f64, p: [f32; 3], seen: impl Fn(i32) -> bool) -> Option<i32> {
        let probe = p.map(f64::from);
        let margin = MARGIN.max(1e-3 * res);
        let inside = |x: f64| x.abs() < 900.0 * res;
        if !(self.finite && inside(self.reach) && probe.iter().all(|&x| inside(x))) {
            return None;
        }
        if self.places.is_empty() || self.beyond(probe) > res + margin {
            return Some(-1);
        }
        let mut square = f64::INFINITY;
        let mut best = Best {
            distance: res + margin,
            vno: -1,
            tie: false,
        };
        self.search(probe, &mut best, |v, best| {
            let d: [f64; 3] = std::array::from_fn(|k| f64::from(v.p[k]) - probe[k]);
            let sq = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if sq > square || !seen(v.vno) {
                return;
            }
            best.tie = sq == square;
            if !best.tie {
                square = sq;
                best.vno = v.vno;
                best.distance = sqrt64(sq).min(res + margin);
            }
        });
        let distance = sqrt64(square);
        if best.vno < 0 || distance > res + margin {
            return Some(-1);
        }
        let near = |x: f64| (distance - x).abs() <= margin;
        (!best.tie && !near(0.5 * res) && !near(res)).then_some(best.vno)
    }
}
