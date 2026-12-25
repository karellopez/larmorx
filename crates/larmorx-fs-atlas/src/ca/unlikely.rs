// SPDX-License-Identifier: Apache-2.0
//! Labels unlikely at their place given up (`specs/mri_ca_label.md` §4.6).
//!
//! **Which visits.** A voxel whose label is its place's likeliest and the independent labelling's
//! never changes here and starts nothing, now or later: a label only ever changes to the likeliest.
//! So before a round the voxels whose visits can matter are known (one or two in a hundred), and
//! only their order is asked of the round's permutation ([`super::order::Orders`]).
//!
//! **A visit's trial.** The unlikely voxels of the window with the visited voxel's label change
//! together. That changes the posterior of those voxels and of their face neighbours alone, and the
//! window's mean grows exactly when the sum of those changes is above 0. What a voxel adds to the
//! sum does not depend on the window, but for its sides that look out of it: so it is kept
//! ([`Change`]), made again only after a label beside it has changed, and a trial is a sum over
//! the window's unlikely voxels.
//!
//! **Where they are.** The unlikely voxels of a cube of 4 x 4 x 4 with one label are one 64-bit word
//! ([`Part`]) with the sum of what they add. A window of 9 x 9 x 9 meets 27 cubes at most: a part that
//! lies in it whole is one addition, only the parts at its ends are looked at voxel by voxel.
//!
//! **Threads** make what is kept and the orders; the visits are one after the other, each a fifth
//! of a microsecond.

use rayon::prelude::*;

use super::field::Field;
use super::order::Orders;
use super::table::is_white_hypo;
use crate::model::NO_CLASS;
use crate::renorm::NONE;

/// The side of a voxel's neighbour from which it is seen: x + 1 sees it at x - 1, and so on.
const OPPOSITE: [usize; 6] = [1, 0, 3, 2, 5, 4];

/// The labelling as this step sees it.
pub struct Unlikely<'a> {
    pub field: &'a Field<'a>,
    pub labels: &'a mut [u16],
    pub independent: &'a [u16],
    /// The prior below which a label is unlikely.
    least: f32,
    /// The voxels whose visits can matter, as they were at the start; an order names them by their
    /// places here.
    matter: Vec<u32>,
    /// The label each of them has now, [`DONE`] once its visits cannot matter.
    now: Vec<u16>,
    /// Where each cube's parts begin.
    cubes: Vec<u32>,
    /// The cubes along x, y and z.
    count: [usize; 3],
    parts: Vec<Part>,
    /// What each unlikely voxel adds, part by part.
    inside: Vec<f64>,
    out: Vec<[f64; 6]>,
}

/// No label: a voxel whose visits cannot matter.
const DONE: u16 = u16::MAX;

/// The unlikely voxels of a cube of 4 x 4 x 4 voxels that have one label: bit `x + 4 y + 16 z` is the
/// voxel (x, y, z) of the cube.
#[derive(Clone, Copy)]
struct Part {
    /// Those that were unlikely at the start, and those that still are.
    placed: u64,
    odd: u64,
    /// The sum of what those that still are add ([`Change::inside`]).
    sum: f64,
    /// The place of the first of `placed` in what is kept; the others follow it.
    first: u32,
    label: u16,
}

/// What an unlikely voxel adds to a window's sum of posteriors when it and every other unlikely
/// voxel of its label take their likeliest labels.
#[derive(Clone, Copy, Debug)]
struct Change {
    /// With all its face neighbours in the window.
    inside: f64,
    /// What it adds besides when its neighbour on a side is outside the window.
    out: [f64; 6],
}

/// A window of voxels: its corners, and whether the volume cuts it.
struct Window {
    low: [usize; 3],
    high: [usize; 3],
    centre: [usize; 3],
    half: usize,
    whole: bool,
}

impl Window {
    /// How often the window, its coordinates held inside the volume, holds the voxel.
    fn times(&self, at: [usize; 3], dims: [usize; 3]) -> f64 {
        if self.whole {
            return 1.0;
        }
        let mut n = 1;
        for a in 0..3 {
            let (c, h) = (self.centre[a] as i64, self.half as i64);
            let (at, end) = (at[a] as i64, dims[a] as i64 - 1);
            let low = if at == 0 { c - h } else { at };
            let high = if at == end { c + h } else { at };
            n *= high.min(c + h) - low.max(c - h) + 1;
        }
        n as f64
    }

    fn holds(&self, at: [usize; 3]) -> bool {
        (0..3).all(|a| self.low[a] <= at[a] && at[a] <= self.high[a])
    }
}

/// The voxels of a cube with some of the four places along an axis, by those places' bits.
fn along(axis: usize, places: u64) -> u64 {
    match axis {
        0 => places * 0x1111_1111_1111_1111,
        1 => {
            let row = |k: u64| (places >> k & 1) * (0xf << (4 * k));
            (row(0) | row(1) | row(2) | row(3)) * 0x0001_0001_0001_0001
        }
        _ => {
            let sheet = |k: u64| (places >> k & 1) * (0xffff << (16 * k));
            sheet(0) | sheet(1) | sheet(2) | sheet(3)
        }
    }
}

/// Of an axis, a cube that a window meets: its place, its voxels inside the window, those at the
/// window's lower end, those at its upper end.
#[derive(Clone, Copy, Default)]
struct Meets {
    cube: usize,
    inside: u64,
    low: u64,
    high: u64,
}

/// The cubes that `low..=high` meets along an axis (three at most: a window is 9 wide at most).
fn meets(axis: usize, low: usize, high: usize) -> ([Meets; 3], usize) {
    let mut out = [Meets::default(); 3];
    let mut n = 0;
    for cube in low / 4..=high / 4 {
        let from = low.saturating_sub(4 * cube);
        let to = (high - 4 * cube).min(3);
        let end = |at: usize| {
            if at / 4 == cube {
                along(axis, 1 << (at % 4))
            } else {
                0
            }
        };
        out[n] = Meets {
            cube,
            inside: along(axis, (0xf << from & 0xf) & (0xf >> (3 - to))),
            low: end(low),
            high: end(high),
        };
        n += 1;
    }
    (out, n)
}

impl<'a> Unlikely<'a> {
    pub fn new(
        field: &'a Field<'a>,
        labels: &'a mut [u16],
        independent: &'a [u16],
        (least, reach): (f32, usize),
    ) -> Unlikely<'a> {
        let [w, h, d] = field.dims;
        let count = [w, h, d].map(|n| n.div_ceil(4));
        let mut s = Unlikely {
            field,
            labels,
            independent,
            least,
            matter: Vec::new(),
            now: Vec::new(),
            cubes: Vec::new(),
            count,
            parts: Vec::new(),
            inside: Vec::new(),
            out: Vec::new(),
        };
        let near = s.near_unknown(reach);
        s.matter = (0..s.labels.len() as u32)
            .into_par_iter()
            .with_min_len(4096)
            .filter(|&o| {
                let o = o as usize;
                s.matters(o) && (!s.is_still(o) || near[s.cube_of(o).0])
            })
            .collect();
        s.now = s.matter.iter().map(|&o| s.labels[o as usize]).collect();
        // the unlikely voxels among them (an unlikely one matters), cube by cube and label by label
        let mut odd: Vec<(u32, u16, u8)> = s
            .matter
            .par_iter()
            .with_min_len(1024)
            .filter(|&&o| {
                let o = o as usize;
                s.is_unlikely(o, s.labels[o]) && !s.is_still(o)
            })
            .map(|&o| {
                let (cube, bit) = s.cube_of(o as usize);
                (cube as u32, s.labels[o as usize], bit as u8)
            })
            .collect();
        odd.par_sort_unstable();
        s.cubes = vec![0; count[0] * count[1] * count[2] + 1];
        for (k, &(cube, label, bit)) in odd.iter().enumerate() {
            let same = k > 0 && odd[k - 1].0 == cube && odd[k - 1].1 == label;
            if !same {
                s.cubes[cube as usize + 1] += 1;
                s.parts.push(Part {
                    placed: 0,
                    odd: 0,
                    sum: 0.0,
                    first: k as u32,
                    label,
                });
            }
            if let Some(p) = s.parts.last_mut() {
                p.placed |= 1 << bit;
                p.odd = p.placed;
            }
        }
        for k in 1..s.cubes.len() {
            s.cubes[k] += s.cubes[k - 1];
        }
        let made: Vec<Change> = odd
            .par_iter()
            .with_min_len(64)
            .map(|&(cube, _, bit)| s.change(voxel_of(cube as usize, usize::from(bit), count, w, h)))
            .collect();
        s.inside = made.iter().map(|c| c.inside).collect();
        s.out = made.iter().map(|c| c.out).collect();
        for k in 0..s.parts.len() {
            s.add_up(k);
        }
        s
    }

    /// A part's sum made again.
    fn add_up(&mut self, k: usize) {
        let p = &mut self.parts[k];
        let mut sum = 0.0;
        let (mut bits, mut at) = (p.placed, p.first as usize);
        while bits != 0 {
            let bit = bits.isolate_lowest_one();
            if p.odd & bit != 0 {
                sum += self.inside[at];
            }
            at += 1;
            bits ^= bit;
        }
        p.sum = sum;
    }

    /// Voxel `o`'s cube and its place in it.
    #[inline]
    fn cube_of(&self, o: usize) -> (usize, usize) {
        let [x, y, z] = self.at(o);
        (
            x / 4 + self.count[0] * (y / 4 + self.count[1] * (z / 4)),
            x % 4 + 4 * (y % 4) + 16 * (z % 4),
        )
    }

    /// The parts of cube `k`.
    #[inline]
    fn parts_of(&self, k: usize) -> std::ops::Range<usize> {
        self.cubes[k] as usize..self.cubes[k + 1] as usize
    }

    /// The part of unlikely voxel `o` and its place in what is kept; `None` for a voxel that is not
    /// unlikely.
    fn place(&self, o: usize) -> Option<(usize, usize)> {
        let (cube, b) = self.cube_of(o);
        self.parts_of(cube)
            .find(|&k| self.parts[k].odd >> b & 1 != 0)
            .map(|k| {
                let p = &self.parts[k];
                let before = (p.placed & ((1 << b) - 1)).count_ones();
                (k, (p.first + before) as usize)
            })
    }

    fn is_odd(&self, o: usize) -> bool {
        self.place(o).is_some()
    }

    fn likeliest(&self, o: usize) -> i32 {
        match self.field.point[o] {
            NONE => -1,
            p => self.field.table.likeliest[p as usize],
        }
    }

    fn is_unlikely(&self, o: usize, l: u16) -> bool {
        if self.likeliest(o) == i32::from(l) || is_white_hypo(l) {
            return false;
        }
        match self.field.point[o] {
            NONE => true,
            p => self.field.atlas.prior_weight(p as usize, l) < self.least,
        }
    }

    /// Whether voxel `o` is an unlikely one that keeps its label when it changes: unknown, outside the atlas. Such
    /// voxels add nothing to a window; they count among those that changed with it.
    fn is_still(&self, o: usize) -> bool {
        self.field.point[o] == NONE && self.labels[o] == 0
    }

    /// The cubes within `reach` voxels of one that holds an unlikely voxel labelled unknown (as they are at the start:
    /// there are only fewer later).
    fn near_unknown(&self, reach: usize) -> Vec<bool> {
        let count = self.count;
        let holds: Vec<bool> = (0..count[0] * count[1] * count[2])
            .into_par_iter()
            .map(|cube| {
                let [w, h, d] = self.field.dims;
                (0..64).any(|b| {
                    let at = [
                        4 * (cube % count[0]) + b % 4,
                        4 * (cube / count[0] % count[1]) + b / 4 % 4,
                        4 * (cube / (count[0] * count[1])) + b / 16,
                    ];
                    let o = (at[2] * h + at[1]) * w + at[0];
                    at[0] < w
                        && at[1] < h
                        && at[2] < d
                        && self.labels[o] == 0
                        && self.field.point[o] != NONE
                        && self.is_unlikely(o, 0)
                })
            })
            .collect();
        let by = reach.div_ceil(4);
        (0..holds.len())
            .into_par_iter()
            .map(|cube| {
                let at = [
                    cube % count[0],
                    cube / count[0] % count[1],
                    cube / (count[0] * count[1]),
                ];
                let range = |a: usize| at[a].saturating_sub(by)..(at[a] + by + 1).min(count[a]);
                range(2).any(|z| {
                    range(1).any(|y| range(0).any(|x| holds[(z * count[1] + y) * count[0] + x]))
                })
            })
            .collect()
    }

    /// Whether a visit of voxel `o` can do anything.
    fn matters(&self, o: usize) -> bool {
        let l = self.labels[o];
        !(self.independent[o] == l && self.likeliest(o) == i32::from(l)) && !is_white_hypo(l)
    }

    /// One call with half window `half`: up to five rounds. Returns how many voxels each round
    /// changed, as the program counts them.
    pub fn call(&mut self, half: usize, orders: &mut Orders) -> Vec<u64> {
        let mut counts = Vec::new();
        // the voxels to visit: all at first, then those near a voxel whose visit changed something
        let mut near: Option<Vec<bool>> = None;
        let mut set = Vec::new();
        while counts.len() < 5 {
            let mut marks = crate::diag::Marks::new("LARMORX_CALABEL_TIMES");
            let order = orders.next(&self.matter);
            marks.mark("    an order");
            let (mut changed, mut kept) = (0, Vec::new());
            for k in order {
                let k = k as usize;
                if self.now[k] == DONE || near.as_ref().is_some_and(|near| !near[k]) {
                    continue;
                }
                let n = self.visit(k, half, &mut set);
                if n > 0 {
                    changed += n;
                    kept.push(self.matter[k]);
                }
            }
            marks.mark("    the visits");
            counts.push(changed);
            if changed == 0 {
                break;
            }
            near = Some(self.near(&kept, half));
        }
        counts
    }

    /// The voxel at place `k` of `matter` visited: the unlikely voxels of its window with its label
    /// take their likeliest labels, if the window gains. Returns how often the window holds the
    /// changed ones (0: none).
    fn visit(&mut self, k: usize, half: usize, set: &mut Vec<u32>) -> u64 {
        let (o, label) = (self.matter[k] as usize, self.now[k]);
        let win = self.window(o, half);
        if win.whole && half <= 4 {
            if self.kept_gain(label, &win) <= 0.0 {
                return 0;
            }
            self.members(label, &win, set);
        } else {
            self.members(label, &win, set);
            if set.is_empty() || self.gain(label, set, &win) <= 0.0 {
                return 0;
            }
        }
        let mut n = 0.0;
        if label == 0 {
            // (those that change without another label count too)
            for z in win.low[2]..=win.high[2] {
                for y in win.low[1]..=win.high[1] {
                    for x in win.low[0]..=win.high[0] {
                        let [w, h, _] = self.field.dims;
                        if self.is_still((z * h + y) * w + x) {
                            n += win.times([x, y, z], self.field.dims);
                        }
                    }
                }
            }
        }
        for &c in set.iter() {
            let c = c as usize;
            n += win.times(self.at(c), self.field.dims);
            if let Some((k, _)) = self.place(c) {
                let (_, b) = self.cube_of(c);
                self.parts[k].odd &= !(1 << b);
            }
            self.labels[c] = self.likeliest(c).max(0) as u16;
            if let Ok(k) = self.matter.binary_search(&(c as u32)) {
                self.now[k] = if self.matters(c) {
                    self.labels[c]
                } else {
                    DONE
                };
            }
        }
        // what the unlikely voxels beside them add is another number now
        for &c in set.iter() {
            for q in self.field.beside_of(c as usize).0 {
                if let Some((_, at)) = self.place(q) {
                    let change = self.change(q);
                    self.inside[at] = change.inside;
                    self.out[at] = change.out;
                }
            }
        }
        // the sums of the cubes in and beside the window
        let low = win.low.map(|v| v.saturating_sub(1) / 4);
        let high = [0, 1, 2].map(|a| ((win.high[a] + 1) / 4).min(self.count[a] - 1));
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                let row = self.count[0] * (y + self.count[1] * z);
                for k in self.cubes[row + low[0]]..self.cubes[row + high[0] + 1] {
                    self.add_up(k as usize);
                }
            }
        }
        n as u64
    }

    /// Of the voxels that matter, those within `half` of one of `centres`.
    fn near(&self, centres: &[u32], half: usize) -> Vec<bool> {
        let mut near = vec![false; self.matter.len()];
        let w = self.field.dims[0];
        for &c in centres {
            let win = self.window(c as usize, half);
            for z in win.low[2]..=win.high[2] {
                for y in win.low[1]..=win.high[1] {
                    let row = w * (y + self.field.dims[1] * z);
                    let (from, to) = ((row + win.low[0]) as u32, (row + win.high[0]) as u32);
                    let first = self.matter.partition_point(|&o| o < from);
                    for (near, &o) in near[first..].iter_mut().zip(&self.matter[first..]) {
                        if o > to {
                            break;
                        }
                        *near = true;
                    }
                }
            }
        }
        near
    }

    #[inline]
    fn at(&self, o: usize) -> [usize; 3] {
        let [w, h, _] = self.field.dims;
        [o % w, (o / w) % h, o / (w * h)]
    }

    fn window(&self, o: usize, half: usize) -> Window {
        let centre = self.at(o);
        let dims = self.field.dims;
        let low = centre.map(|c| c.saturating_sub(half));
        let high = [0, 1, 2].map(|a| (centre[a] + half).min(dims[a] - 1));
        Window {
            low,
            high,
            centre,
            half,
            whole: (0..3).all(|a| high[a] - low[a] == 2 * half),
        }
    }

    /// The unlikely voxels of the window with label `label`.
    fn members(&self, label: u16, win: &Window, set: &mut Vec<u32>) {
        let [w, h, _] = self.field.dims;
        set.clear();
        for cz in win.low[2] / 4..=win.high[2] / 4 {
            for cy in win.low[1] / 4..=win.high[1] / 4 {
                for cx in win.low[0] / 4..=win.high[0] / 4 {
                    let cube = cx + self.count[0] * (cy + self.count[1] * cz);
                    for part in self.parts_of(cube).map(|k| &self.parts[k]) {
                        if part.label != label {
                            continue;
                        }
                        let mut bits = part.odd;
                        while bits != 0 {
                            let b = bits.trailing_zeros() as usize;
                            bits &= bits - 1;
                            let o = voxel_of(cube, b, self.count, w, h);
                            if win.holds(self.at(o)) {
                                set.push(o as u32);
                            }
                        }
                    }
                }
            }
        }
    }

    /// [`Unlikely::gain`] of a window that the volume does not cut, from what is kept; 0 when it holds
    /// no unlikely voxel of the label.
    fn kept_gain(&self, label: u16, win: &Window) -> f64 {
        let (xs, nx) = meets(0, win.low[0], win.high[0]);
        let (ys, ny) = meets(1, win.low[1], win.high[1]);
        let (zs, nz) = meets(2, win.low[2], win.high[2]);
        let mut sum = 0.0;
        for z in &zs[..nz] {
            for y in &ys[..ny] {
                let row = self.count[0] * (y.cube + self.count[1] * z.cube);
                let cubes = &self.cubes[row + xs[0].cube..=row + xs[0].cube + nx];
                for (x, of) in xs.iter().zip(cubes.windows(2)) {
                    for part in &self.parts[of[0] as usize..of[1] as usize] {
                        if part.label != label {
                            continue;
                        }
                        let mut bits = part.odd & x.inside & y.inside & z.inside;
                        // the voxels at the window's ends, whose sides look out of it
                        let ends = x.low | x.high | y.low | y.high | z.low | z.high;
                        if bits == part.odd && bits & ends == 0 {
                            sum += part.sum;
                            continue;
                        }
                        while bits != 0 {
                            let b = bits.trailing_zeros();
                            bits &= bits - 1;
                            let before = (part.placed & ((1 << b) - 1)).count_ones();
                            let at = (part.first + before) as usize;
                            sum += self.inside[at];
                            if ends >> b & 1 != 0 {
                                let sides = [x.high, x.low, y.high, y.low, z.high, z.low];
                                for (end, out) in sides.into_iter().zip(self.out[at]) {
                                    if end >> b & 1 != 0 {
                                        sum += out;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        sum
    }

    /// [`Change`] of the unlikely voxel `c` (not at the volume's end).
    fn change(&self, c: usize) -> Change {
        let f = self.field;
        let label = self.labels[c];
        let new = self.likeliest(c).max(0) as u16;
        let (was, is) = (f.own(c, label), f.own(c, new));
        let never = if f.point[c] == NONE { 0.0 } else { f.never(c) };
        // this voxel's own term for the neighbour's label before and after
        let own = |s: usize, before: u16, after: u16| {
            let mut d = 0.0;
            if was.class != NO_CLASS {
                d -= f.log_side(was.class, s, before, never);
            }
            if is.class != NO_CLASS {
                d += f.log_side(is.class, s, after, never);
            }
            d
        };
        let mut change = Change {
            inside: is.log - was.log,
            out: [0.0; 6],
        };
        for (s, &q) in f.beside_of(c).0.iter().enumerate() {
            let l = self.labels[q];
            let still = own(s, l, l);
            let inside = if q == c {
                own(s, label, new)
            } else if l == label && self.is_odd(q) {
                own(s, label, self.likeliest(q).max(0) as u16)
            } else {
                // a neighbour that keeps its label sees this one's change
                let sees = f.own(q, l).class;
                still
                    + if sees == NO_CLASS {
                        0.0
                    } else {
                        let never = f.never(q);
                        f.log_side(sees, OPPOSITE[s], new, never)
                            - f.log_side(sees, OPPOSITE[s], label, never)
                    }
            };
            change.inside += inside;
            change.out[s] = still - inside;
        }
        change
    }

    /// By how much the window's sum of posteriors (weight 1) changes when the voxels of `set`, all of
    /// label `label`, take their likeliest labels: for a window that the volume cuts, which holds
    /// the voxels at its end more than once.
    fn gain(&self, label: u16, set: &[u32], win: &Window) -> f64 {
        let f = self.field;
        let dims = f.dims;
        let changes = |q: usize| self.is_odd(q) && self.labels[q] == label && win.holds(self.at(q));
        let mut sum = 0.0;
        for &c in set {
            let c = c as usize;
            let new = self.likeliest(c).max(0) as u16;
            let (was, is) = (f.own(c, label), f.own(c, new));
            let mut own = is.log - was.log;
            let never = if f.point[c] == NONE { 0.0 } else { f.never(c) };
            for (s, &q) in f.beside_of(c).0.iter().enumerate() {
                // the neighbour's label before and after; at the volume's end the voxel's own
                let (old_q, new_q) = if q == c {
                    (label, new)
                } else if changes(q) {
                    (label, self.likeliest(q).max(0) as u16)
                } else {
                    let l = self.labels[q];
                    (l, l)
                };
                if was.class != NO_CLASS {
                    own -= f.log_side(was.class, s, old_q, never);
                }
                if is.class != NO_CLASS {
                    own += f.log_side(is.class, s, new_q, never);
                }
                // a neighbour that keeps its label sees this one's change
                if q != c && !changes(q) && win.holds(self.at(q)) {
                    let sees = f.own(q, old_q).class;
                    if sees != NO_CLASS {
                        let never = f.never(q);
                        let side = OPPOSITE[s];
                        sum += win.times(self.at(q), dims)
                            * (f.log_side(sees, side, new, never)
                                - f.log_side(sees, side, label, never));
                    }
                }
            }
            sum += win.times(self.at(c), dims) * own;
        }
        sum
    }
}

/// The voxel at place `b` of cube `k`, in a volume of `w` columns and `h` rows.
fn voxel_of(k: usize, b: usize, count: [usize; 3], w: usize, h: usize) -> usize {
    let x = 4 * (k % count[0]) + b % 4;
    let y = 4 * ((k / count[0]) % count[1]) + b / 4 % 4;
    let z = 4 * (k / (count[0] * count[1])) + b / 16;
    x + w * (y + h * z)
}
