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
//! **Where they are.** One 64-bit word tells the unlikely voxels of a cube of 4 x 4 x 4: a window of
//! 9 x 9 x 9 is 27 words at most. What is kept of a cube's voxels lies together.
//!
//! **Threads.** Before a round every visit's answer is made on all threads for the labels as they
//! stand. In the round, in order, a visit takes its answer unless a voxel has changed near enough
//! to its window since, and then it is made again.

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
    cubes: Vec<Cube>,
    /// The cubes along x, y and z.
    count: [usize; 3],
    changes: Changes,
}

/// A cube of 4 x 4 x 4 voxels: bit `x + 4 y + 16 z` is the voxel (x, y, z) of it.
#[derive(Clone, Copy, Default)]
struct Cube {
    /// The voxels that were unlikely at the start, and those that still are.
    placed: u64,
    odd: u64,
    /// The place of the first of `placed` in [`Changes`]; the others follow it.
    first: u32,
    /// The visit of this round, from 1, that last changed a voxel in the cube.
    touched: u32,
}

/// What every unlikely voxel adds to a window's sum, cube by cube.
#[derive(Default)]
struct Changes {
    label: Vec<u16>,
    inside: Vec<f64>,
    out: Vec<[f64; 6]>,
}

/// What an unlikely voxel adds to a window's sum of posteriors when it and every other unlikely
/// voxel of its label take their likeliest labels.
#[derive(Clone, Copy, Debug)]
struct Change {
    /// With all its face neighbours in the window (NaN is kept for one that has to be made again).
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
        least: f32,
    ) -> Unlikely<'a> {
        let [w, h, d] = field.dims;
        let count = [w, h, d].map(|n| n.div_ceil(4));
        let mut s = Unlikely {
            field,
            labels,
            independent,
            least,
            cubes: Vec::new(),
            count,
            changes: Changes::default(),
        };
        s.cubes = (0..count[2])
            .into_par_iter()
            .flat_map_iter(|cz| {
                let mut sheet = vec![Cube::default(); count[0] * count[1]];
                for z in 4 * cz..(4 * cz + 4).min(d) {
                    for y in 0..h {
                        let row = w * (y + h * z);
                        for x in 0..w {
                            if s.is_unlikely(row + x, s.labels[row + x]) {
                                sheet[x / 4 + count[0] * (y / 4)].placed |=
                                    1 << (x % 4 + 4 * (y % 4) + 16 * (z % 4));
                            }
                        }
                    }
                }
                sheet
            })
            .collect();
        let mut n = 0;
        for c in &mut s.cubes {
            c.first = n;
            c.odd = c.placed;
            n += c.placed.count_ones();
        }
        let odd: Vec<usize> = s
            .cubes
            .par_iter()
            .enumerate()
            .with_min_len(256)
            .flat_map_iter(|(k, c)| voxels_of(c.placed, k, count, w, h))
            .collect();
        let made: Vec<Change> = odd
            .par_iter()
            .with_min_len(64)
            .map(|&o| s.change(o))
            .collect();
        s.changes = Changes {
            label: odd.iter().map(|&o| s.labels[o]).collect(),
            inside: made.iter().map(|c| c.inside).collect(),
            out: made.iter().map(|c| c.out).collect(),
        };
        s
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

    /// The place of unlikely voxel `o` in `changes`.
    fn place(&self, o: usize) -> usize {
        let (k, b) = self.cube_of(o);
        let c = &self.cubes[k];
        c.first as usize + (c.placed & ((1 << b) - 1)).count_ones() as usize
    }

    fn is_odd(&self, o: usize) -> bool {
        let (k, b) = self.cube_of(o);
        self.cubes[k].odd >> b & 1 != 0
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

    /// Whether a visit of voxel `o` can do anything.
    fn matters(&self, o: usize) -> bool {
        let l = self.labels[o];
        !(self.independent[o] == l && self.likeliest(o) == i32::from(l)) && !is_white_hypo(l)
    }

    /// The voxels whose visits can matter now: those of any later round are among them.
    pub fn that_matter(&self) -> Vec<u32> {
        (0..self.labels.len() as u32)
            .into_par_iter()
            .with_min_len(4096)
            .filter(|&o| self.matters(o as usize))
            .collect()
    }

    /// One call with half window `half`: up to five rounds. Returns how many voxels each round
    /// changed, as the program counts them.
    pub fn call(&mut self, half: usize, orders: &mut Orders) -> Vec<u64> {
        let mut counts = Vec::new();
        // the voxels to visit: all at first, then those near a voxel whose visit changed something
        let mut near: Option<Vec<u32>> = None;
        while counts.len() < 5 {
            let mut marks = crate::diag::Marks::new("LARMORX_CALABEL_TIMES");
            let mut order = orders.next(&|| self.that_matter());
            if let Some(near) = &near {
                order.retain(|o| near.binary_search(o).is_ok());
            }
            order.retain(|&o| self.matters(o as usize));
            marks.mark(&format!("    an order, {} voxels", order.len()));
            let (changed, kept) = self.round(&order, half);
            marks.mark("    the visits");
            counts.push(changed);
            if changed == 0 {
                break;
            }
            near = Some(self.near(&kept, half));
        }
        counts
    }

    /// A round's visits in their order: how many voxels changed (as often as the windows hold them)
    /// and the voxels whose visits changed some.
    fn round(&mut self, order: &[u32], half: usize) -> (u64, Vec<u32>) {
        for c in &mut self.cubes {
            c.touched = 0;
        }
        // the answers as the labels stand, in the volume's order (its neighbours are at hand)
        let mut by_place: Vec<(u32, u32)> = (0..).zip(order).map(|(k, &o)| (o, k)).collect();
        by_place.par_sort_unstable();
        let found: Vec<bool> = by_place
            .par_iter()
            .with_min_len(64)
            .map(|&(o, _)| self.gains(o as usize, half))
            .collect();
        let mut answers = vec![false; order.len()];
        for (&(_, k), &a) in by_place.iter().zip(&found) {
            answers[k as usize] = a;
        }
        let (mut changed, mut kept, mut set) = (0, Vec::new(), Vec::new());
        for ((visit, &o), &answer) in (1..).zip(order).zip(&answers) {
            let o = o as usize;
            let win = self.window(o, half);
            let gains = if self.touched(&win) {
                self.matters(o) && self.gains(o, half)
            } else {
                answer
            };
            if gains {
                changed += self.change_all(self.labels[o], &win, &mut set, visit);
                kept.push(o as u32);
            }
        }
        (changed, kept)
    }

    /// Whether a voxel has changed this round in or right beside the window (or not far from it).
    fn touched(&self, win: &Window) -> bool {
        let low = win.low.map(|v| v.saturating_sub(1) / 4);
        let high = [0, 1, 2].map(|a| ((win.high[a] + 1) / 4).min(self.count[a] - 1));
        (low[2]..=high[2]).any(|z| {
            (low[1]..=high[1]).any(|y| {
                let row = self.count[0] * (y + self.count[1] * z);
                self.cubes[row + low[0]..=row + high[0]]
                    .iter()
                    .any(|c| c.touched != 0)
            })
        })
    }

    /// The voxels within `half` of one of `centres` whose visits can matter.
    fn near(&self, centres: &[u32], half: usize) -> Vec<u32> {
        let mut out: Vec<u32> = centres
            .par_iter()
            .with_min_len(64)
            .flat_map_iter(|&c| {
                let w = self.window(c as usize, half);
                let mut out = Vec::new();
                for z in w.low[2]..=w.high[2] {
                    for y in w.low[1]..=w.high[1] {
                        let row = self.field.dims[0] * (y + self.field.dims[1] * z);
                        for x in w.low[0]..=w.high[0] {
                            if self.matters(row + x) {
                                out.push((row + x) as u32);
                            }
                        }
                    }
                }
                out
            })
            .collect();
        out.par_sort_unstable();
        out.dedup();
        out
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

    /// Whether the window around `o` gains when its unlikely voxels with `o`'s label change.
    fn gains(&self, o: usize, half: usize) -> bool {
        let win = self.window(o, half);
        if win.whole && win.half <= 4 {
            return self.kept_gain(self.labels[o], &win) > 0.0;
        }
        let mut set = Vec::new();
        self.members(self.labels[o], &win, &mut set);
        !set.is_empty() && self.gain(self.labels[o], &set, &win) > 0.0
    }

    /// The unlikely voxels of the window with label `label` take their likeliest labels: how often the
    /// window holds them.
    fn change_all(&mut self, label: u16, win: &Window, set: &mut Vec<u32>, visit: u32) -> u64 {
        self.members(label, win, set);
        let mut n = 0.0;
        for &c in set.iter() {
            let c = c as usize;
            n += win.times(self.at(c), self.field.dims);
            self.labels[c] = self.likeliest(c).max(0) as u16;
            let (k, b) = self.cube_of(c);
            self.cubes[k].odd &= !(1 << b);
            self.cubes[k].touched = visit;
        }
        // what the unlikely voxels beside them add is another number now
        for &c in set.iter() {
            for q in self.field.beside_of(c as usize).0 {
                if self.is_odd(q) {
                    let k = self.place(q);
                    self.changes.inside[k] = f64::NAN;
                }
            }
        }
        for &c in set.iter() {
            for q in self.field.beside_of(c as usize).0 {
                if self.is_odd(q) {
                    let k = self.place(q);
                    if self.changes.inside[k].is_nan() {
                        let c = self.change(q);
                        self.changes.inside[k] = c.inside;
                        self.changes.out[k] = c.out;
                    }
                }
            }
        }
        n as u64
    }

    /// The unlikely voxels of the window with label `label`.
    fn members(&self, label: u16, win: &Window, set: &mut Vec<u32>) {
        let [w, h, _] = self.field.dims;
        set.clear();
        for cz in win.low[2] / 4..=win.high[2] / 4 {
            for cy in win.low[1] / 4..=win.high[1] / 4 {
                for cx in win.low[0] / 4..=win.high[0] / 4 {
                    let k = cx + self.count[0] * (cy + self.count[1] * cz);
                    set.extend(
                        voxels_of(self.cubes[k].odd, k, self.count, w, h)
                            .filter(|&o| self.labels[o] == label && win.holds(self.at(o)))
                            .map(|o| o as u32),
                    );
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
                for x in &xs[..nx] {
                    let c = &self.cubes[row + x.cube];
                    let mut bits = c.odd & x.inside & y.inside & z.inside;
                    if bits == 0 {
                        continue;
                    }
                    // the voxels at the window's ends, whose sides look out of it
                    let ends = x.low | x.high | y.low | y.high | z.low | z.high;
                    while bits != 0 {
                        let b = bits.trailing_zeros();
                        bits &= bits - 1;
                        let k =
                            c.first as usize + (c.placed & ((1 << b) - 1)).count_ones() as usize;
                        if self.changes.label[k] != label {
                            continue;
                        }
                        sum += self.changes.inside[k];
                        if ends >> b & 1 != 0 {
                            let out = &self.changes.out[k];
                            for (side, end) in [x.high, x.low, y.high, y.low, z.high, z.low]
                                .iter()
                                .enumerate()
                            {
                                if end >> b & 1 != 0 {
                                    sum += out[side];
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

/// The voxels of cube `k` that `bits` names, in a volume of `w` columns and `h` rows.
fn voxels_of(
    mut bits: u64,
    k: usize,
    count: [usize; 3],
    w: usize,
    h: usize,
) -> impl Iterator<Item = usize> {
    let cube = [
        k % count[0],
        (k / count[0]) % count[1],
        k / (count[0] * count[1]),
    ];
    std::iter::from_fn(move || {
        if bits == 0 {
            return None;
        }
        let b = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let x = 4 * cube[0] + b % 4;
        let y = 4 * cube[1] + b / 4 % 4;
        let z = 4 * cube[2] + b / 16;
        Some(x + w * (y + h * z))
    })
}
