// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `GreatArcSet` (`utils/realm.cpp` 1700-2527): the edges around a defect projected onto the
//! plane tangent to the sphere at their centre, kept in a 16 x 16 grid of cells, so that the edges
//! that may cross a given edge are found without testing them all. The retessellation asks it
//! which existing edge a candidate edge crosses; its answer decides which candidates are tested at
//! all, so it is translated as it is, with its `float` arithmetic and its quirks (the projection's
//! two axes measured the other way round when the grid is sized; the "large defect" flag that is
//! set and at once cleared).

use std::collections::HashSet;

use larmorx_freesurfer_core::diag::{self, BUILD_ROOT};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add, div, mul, sqrt, sub};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;

use crate::stats::cvtt;

/// `GRID_WIDTH`, `GRID_HEIGHT`.
const GRID: i32 = 16;
/// `UNIVERSAL_CELL`: the cell of the arcs that leave the grid.
const UNIVERSAL_CELL: usize = (GRID * GRID) as usize;

/// `IntersectionSupport`: an arc's projected start and extent.
#[derive(Clone, Copy, Debug, Default)]
struct Support {
    w1_minus_w0: f32,
    w0: f32,
    h1_minus_h0: f32,
    h0: f32,
}

/// `GreatArcSet`: the arcs (a caller's key and the two vertices, lower first), their projections
/// once dispersed into the cells, and the cells.
#[derive(Clone, Debug)]
pub struct GreatArcSet {
    keys: Vec<i32>,
    lo: Vec<i32>,
    hi: Vec<i32>,
    size_dispersed: usize,
    passed: Vec<i32>,
    passed_clock: i32,
    support: Vec<Support>,
    pairs: HashSet<(i32, i32)>,
    axes: [f32; 9],
    min_h: f32,
    min_w: f32,
    scale_h: f32,
    scale_w: f32,
    cells: Vec<Vec<i32>>,
}

impl Default for GreatArcSet {
    /// `makeGreatArcSet(mris)`.
    fn default() -> Self {
        GreatArcSet {
            keys: Vec::new(),
            lo: Vec::new(),
            hi: Vec::new(),
            size_dispersed: 0,
            passed: Vec::new(),
            passed_clock: 1,
            support: Vec::new(),
            pairs: HashSet::new(),
            axes: [0.0; 9],
            min_h: 0.0,
            min_w: 0.0,
            scale_h: 0.0,
            scale_w: 0.0,
            cells: vec![Vec::new(); UNIVERSAL_CELL + 1],
        }
    }
}

/// `MIN(a, b)` of two `float`s (`a < b ? a : b`).
fn fmin(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// `MAX(a, b)` of two `float`s (`a > b ? a : b`).
fn fmax(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// A canonical position.
fn canon(mris: &Mris, vno: i32) -> [f32; 3] {
    let v = mris.vertex(vno as usize);
    [v.cx, v.cy, v.cz]
}

/// `sqrt(x*x + y*y + z*z)` of three `float`s (`sqrtf`), 1 for a length of 0, then its inverse.
fn inv_len(x: f32, y: f32, z: f32) -> f32 {
    let mut l = sqrt(add(add(mul(x, x), mul(y, y)), mul(z, z)));
    if l == 0.0 {
        l = 1.0;
    }
    div(1.0, l)
}

impl GreatArcSet {
    /// `size`.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether the set holds no arcs.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// `insertGreatArc(set, key, vno0, vno1)`: the arc between the two vertices (lower first)
    /// with `key`, unless that pair is in the set already.
    pub fn insert(&mut self, key: i32, vno0: i32, vno1: i32) {
        let (a, b) = if vno0 > vno1 {
            (vno1, vno0)
        } else {
            (vno0, vno1)
        };
        if !self.pairs.insert((a, b)) {
            return;
        }
        self.keys.push(key);
        self.lo.push(a);
        self.hi.push(b);
        self.passed.push(0);
        self.support.push(Support::default());
    }

    /// `greatArcSet_project(set, x, y, z, &w, &h, ...)`: `(pz / px, py / px)` with `px`, `py`, `pz`
    /// the position on the axes `c`, `a`, `b`; with `px` at most 0.1 `Large defect found - not a
    /// problem, but a curiousity` once per run on standard output (the flag FreeSurfer sets there
    /// is cleared at once).
    fn project(&self, io: &mut Io, shown: &mut bool, p: [f32; 3]) -> (f32, f32) {
        let [ax, ay, az, bx, by, bz, cx, cy, cz] = self.axes;
        let dotp = |u: f32, v: f32, w: f32| add(add(mul(u, p[0]), mul(v, p[1])), mul(w, p[2]));
        let px = dotp(cx, cy, cz);
        let py = dotp(ax, ay, az);
        let pz = dotp(bx, by, bz);
        if f64::from(px) <= 0.1 && !*shown {
            *shown = true;
            let _ = writeln!(
                io.out,
                "Large defect found - not a problem, but a curiousity"
            );
        }
        (div(pz, px), div(py, px))
    }

    /// `greatArcSet_getCellCoords`: the projection and its cell (`None`: the universal cell, for a
    /// position outside the grid).
    fn cell_coords(
        &self,
        io: &mut Io,
        shown: &mut bool,
        p: [f32; 3],
    ) -> (f32, f32, Option<(i32, i32)>) {
        let (w, h) = self.project(io, shown, p);
        let wi = cvtt(mul(sub(w, self.min_w), self.scale_w));
        let hi = cvtt(mul(sub(h, self.min_h), self.scale_h));
        if !(0..GRID).contains(&hi) || !(0..GRID).contains(&wi) {
            (w, h, None)
        } else {
            (w, h, Some((wi, hi)))
        }
    }

    /// `decideProjection(set)`: the axes (`c` the unit sum of the arcs' end positions; `a` a unit
    /// perpendicular chosen by FreeSurfer's comparisons, which test `|cx| >= |cz|` twice; `b = a x
    /// c` made unit) and the grid's ranges: FreeSurfer stores the projection's two values the
    /// other way round here, so the `h` range is that of `pz / px` and the `w` range that of `py /
    /// px`; each widened by a quarter on both sides (1 for no extent), 16 cells across.
    fn decide_projection(&mut self, io: &mut Io, shown: &mut bool, mris: &Mris) {
        let (mut sx, mut sy, mut sz) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..self.len() {
            let (v0, v1) = (canon(mris, self.lo[i]), canon(mris, self.hi[i]));
            sx = add(sx, add(v0[0], v1[0]));
            sy = add(sy, add(v0[1], v1[1]));
            sz = add(sz, add(v0[2], v1[2]));
        }
        let l = inv_len(sx, sy, sz);
        let (cx, cy, cz) = (mul(sx, l), mul(sy, l), mul(sz, l));
        let (mut ax, mut ay, mut az) = if cx.abs() >= cz.abs() {
            (cy, -cx, 0.0f32)
        } else if cx.abs() >= cy.abs() && cz.abs() >= cy.abs() {
            (cz, 0.0, -cx)
        } else {
            (0.0, cz, -cy)
        };
        let l = inv_len(ax, ay, az);
        (ax, ay, az) = (mul(ax, l), mul(ay, l), mul(az, l));
        let mut bx = sub(mul(ay, cz), mul(az, cy));
        let mut by = sub(mul(az, cx), mul(ax, cz));
        let mut bz = sub(mul(ax, cy), mul(ay, cx));
        let l = inv_len(bx, by, bz);
        (bx, by, bz) = (mul(bx, l), mul(by, l), mul(bz, l));
        self.axes = [ax, ay, az, bx, by, bz, cx, cy, cz];
        let (mut min_h, mut min_w) = (f32::MAX, f32::MAX);
        let (mut max_h, mut max_w) = (-f32::MAX, -f32::MAX);
        for list in [&self.lo, &self.hi] {
            for &vno in list {
                // FreeSurfer passes its `h` and `w` the other way round here
                let (h, w) = self.project(io, shown, canon(mris, vno));
                min_h = fmin(min_h, h);
                max_h = fmax(max_h, h);
                min_w = fmin(min_w, w);
                max_w = fmax(max_w, w);
            }
        }
        let verge_h = div(sub(max_h, min_h), 4.0);
        min_h = sub(min_h, verge_h);
        max_h = add(max_h, verge_h);
        let verge_w = div(sub(max_w, min_w), 4.0);
        min_w = sub(min_w, verge_w);
        max_w = add(max_w, verge_w);
        self.min_h = min_h;
        if max_h == min_h {
            max_h = add(min_h, 1.0);
        }
        self.scale_h = div(GRID as f32, sub(max_h, min_h));
        self.min_w = min_w;
        if max_w == min_w {
            max_w = add(min_w, 1.0);
        }
        self.scale_w = div(GRID as f32, sub(max_w, min_w));
    }

    /// `disperseGreatArcsIntoCells(set)`: the projection decided at the first dispersal; each
    /// arc not yet dispersed projected and put in every cell of the box of its two ends' cells
    /// (column by column), or in the universal cell when an end leaves the grid.
    fn disperse(&mut self, io: &mut Io, shown: &mut bool, mris: &Mris) {
        if self.size_dispersed == self.len() {
            return;
        }
        if self.size_dispersed == 0 {
            self.decide_projection(io, shown, mris);
        }
        for index in self.size_dispersed..self.len() {
            let (w0, h0, c0) = self.cell_coords(io, shown, canon(mris, self.lo[index]));
            let (w1, h1, c1) = self.cell_coords(io, shown, canon(mris, self.hi[index]));
            self.support[index] = Support {
                w0,
                w1_minus_w0: sub(w1, w0),
                h0,
                h1_minus_h0: sub(h1, h0),
            };
            let (Some((wi0, hi0)), Some((wi1, hi1))) = (c0, c1) else {
                self.cells[UNIVERSAL_CELL].push(index as i32);
                continue;
            };
            let (h_lo, h_hi) = (hi0.min(hi1), hi0.max(hi1));
            let (w_lo, w_hi) = (wi0.min(wi1), wi0.max(wi1));
            for wi in w_lo..=w_hi {
                for hi in h_lo..=h_hi {
                    self.cells[(wi * GRID + hi) as usize].push(index as i32);
                }
            }
        }
        self.size_dispersed = self.len();
    }

    /// `possiblyIntersectingCell`: each arc of the cell not yet seen in this query; one sharing a
    /// vertex with the query is skipped; with the fast test (inside the grid) the projected
    /// segments' crossing decides first (`|ad - bc| > 1e-8`: the two parameters within the
    /// segments; else a test in the arc's own frame), and only a possible crossing goes to
    /// `is_hit`; without it every arc goes to `is_hit`. `Ok(Some(key))` for the first hit.
    #[allow(clippy::too_many_arguments)]
    fn search_cell(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        cell: usize,
        fast: bool,
        (vno2, vno3): (i32, i32),
        (w2, h2, w3, h3): (f32, f32, f32, f32),
        is_hit: &mut dyn FnMut(i32) -> bool,
    ) -> Result<Option<i32>, Fatal> {
        for k in 0..self.cells[cell].len() {
            let index = self.cells[cell][k] as usize;
            if self.passed[index] == self.passed_clock {
                continue;
            }
            self.passed[index] = self.passed_clock;
            let shared = self.lo[index] == vno2
                || self.lo[index] == vno3
                || self.hi[index] == vno2
                || self.hi[index] == vno3;
            if shared {
                continue;
            }
            let mut possible = true;
            if fast {
                let s = self.support[index];
                let (a, b, c, d) = (s.w1_minus_w0, sub(w2, w3), s.h1_minus_h0, sub(h2, h3));
                let (e, f) = (sub(w2, s.w0), sub(h2, s.h0));
                let adbc = sub(mul(a, d), mul(b, c));
                if f64::from(adbc.abs()) > 1e-8 {
                    let debf = sub(mul(d, e), mul(b, f));
                    let afce = sub(mul(a, f), mul(c, e));
                    let half = (f64::from(adbc) * 0.5) as f32;
                    possible =
                        half.abs() >= sub(debf, half).abs() && half.abs() >= sub(afce, half).abs();
                } else {
                    possible = self.frame_test(g, io, s, (w2, h2, w3, h3))?;
                }
            }
            if possible && !is_hit(self.keys[index]) {
                continue;
            }
            if possible {
                return Ok(Some(self.keys[index]));
            }
        }
        Ok(None)
    }

    /// The second test of `possiblyIntersectingCell` (`realm.cpp` 2240-2290): the query's ends in
    /// the arc's frame (along it, across it); no crossing when both ends lie before its start or
    /// past its end, on one side, or beyond the lines from the arc's ends. `cheapAssert(p1w >= 0)`
    /// (line 2266) fails for a NaN extent.
    fn frame_test(
        &self,
        g: &mut Globals,
        io: &mut Io,
        s: Support,
        (w2, h2, w3, h3): (f32, f32, f32, f32),
    ) -> Result<bool, Fatal> {
        let (w1d, h1d) = (s.w1_minus_w0, s.h1_minus_h0);
        let (w2d, h2d) = (sub(w2, s.w0), sub(h2, s.h0));
        let (w3d, h3d) = (sub(w3, s.w0), sub(h3, s.h0));
        let (pww, pwh) = (w1d, h1d);
        let (phw, phh) = (-pwh, pww);
        let p1w = add(mul(pww, w1d), mul(pwh, h1d));
        let mut p2w = add(mul(pww, w2d), mul(pwh, h2d));
        let mut p2h = add(mul(phw, w2d), mul(phh, h2d));
        let mut p3w = add(mul(pww, w3d), mul(pwh, h3d));
        let mut p3h = add(mul(phw, w3d), mul(phh, h3d));
        if p1w.is_nan() || p1w < 0.0 {
            return Err(diag::assert_failed(
                g,
                io.out,
                io.err,
                &format!("{BUILD_ROOT}/utils/realm.cpp"),
                2266,
                "p1w >= 0",
            ));
        }
        if p2w > p3w {
            std::mem::swap(&mut p2h, &mut p3h);
            std::mem::swap(&mut p2w, &mut p3w);
        }
        if p3w < 0.0 || p1w < p2w {
            return Ok(false);
        }
        if p2h > p3h {
            p2h = -p2h;
            p3h = -p3h;
        }
        if p3h < 0.0 || 0.0 < p2h {
            return Ok(false);
        }
        if p2w < 0.0 && mul(p2h, p3w) > mul(p3h, p2w) {
            return Ok(false);
        }
        if p3w > p1w && mul(sub(0.0, p2h), sub(p3w, p1w)) > mul(sub(p3h, 0.0), sub(p1w, p2w)) {
            return Ok(false);
        }
        Ok(true)
    }

    /// `possiblyIntersectingGreatArcs(set, ..., vno0, vno1, p0, p1)`: the arcs dispersed, the
    /// query's ends projected; the cells of the box between them (every cell when an end leaves
    /// the grid), column by column, with the fast test, then the universal cell without it; the
    /// key of the first arc `is_hit` accepts. The query's marks are then cleared (a clock).
    #[allow(clippy::too_many_arguments)]
    pub fn possibly_intersecting(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        shown: &mut bool,
        mris: &Mris,
        (vno0, vno1): (i32, i32),
        p0: [f32; 3],
        p1: [f32; 3],
        is_hit: &mut dyn FnMut(i32) -> bool,
    ) -> Result<Option<i32>, Fatal> {
        self.disperse(io, shown, mris);
        let (w0, h0, c0) = self.cell_coords(io, shown, p0);
        let (w1, h1, c1) = self.cell_coords(io, shown, p1);
        let (fast, (wa, wb, ha, hb)) = match (c0, c1) {
            (Some((wi0, hi0)), Some((wi1, hi1))) => (
                true,
                (wi0.min(wi1), wi0.max(wi1), hi0.min(hi1), hi0.max(hi1)),
            ),
            _ => (false, (0, GRID - 1, 0, GRID - 1)),
        };
        let q = (w0, h0, w1, h1);
        let mut found = None;
        'cells: for wi in wa..=wb {
            for hi in ha..=hb {
                let cell = (wi * GRID + hi) as usize;
                found = self.search_cell(g, io, cell, fast, (vno0, vno1), q, is_hit)?;
                if found.is_some() {
                    break 'cells;
                }
            }
        }
        if found.is_none() {
            found = self.search_cell(g, io, UNIVERSAL_CELL, false, (vno0, vno1), q, is_hit)?;
        }
        self.passed_clock += 1;
        if self.passed_clock > 1_000_000_000 {
            self.passed.iter_mut().for_each(|p| *p = 0);
            self.passed_clock = 1;
        }
        Ok(found)
    }
}
