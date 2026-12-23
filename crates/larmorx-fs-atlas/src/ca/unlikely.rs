// SPDX-License-Identifier: Apache-2.0
//! Labels unlikely at their place given up (`specs/mri_ca_label.md` §4.6).
//!
//! A voxel whose label is its place's likeliest and the independent labelling's never changes here
//! and starts nothing, now or later: a label only ever changes to the likeliest. So before a round
//! the voxels whose visits can matter are known (one or two in a hundred), and only their order is
//! asked of the round's permutation ([`super::order::visits`]).
//!
//! A visit's trial changes the posterior of the changed voxels and of their face neighbours alone.
//! The window's mean grows exactly when the sum of those changes is above 0. What an unlikely voxel
//! adds to that sum when it changes with the others of its label around it does not depend on the
//! window, but for its sides that look out of it: so it is kept ([`Change`]), made again only after a
//! label beside it has changed, and a trial is a sum over the window's unlikely voxels.

use rayon::prelude::*;

use super::field::{Beside, Field};
use super::order::{Stream, visits};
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
    pub least: f32,
    /// One bit a voxel: its label is unlikely there.
    odd: Vec<u64>,
    /// `odd` as it was at the start, with the count of its bits before each word: the place of an
    /// unlikely voxel in `changes`.
    placed: Vec<(u64, u32)>,
    changes: Vec<Change>,
}

/// What an unlikely voxel adds to a window's sum of posteriors when it and every other unlikely
/// voxel of its label take their likeliest labels.
#[derive(Clone, Copy, Debug)]
struct Change {
    /// With all its face neighbours in the window; NaN when it has to be made again.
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

impl<'a> Unlikely<'a> {
    pub fn new(
        field: &'a Field<'a>,
        labels: &'a mut [u16],
        independent: &'a [u16],
        least: f32,
    ) -> Unlikely<'a> {
        let mut s = Unlikely {
            field,
            labels,
            independent,
            least,
            odd: Vec::new(),
            placed: Vec::new(),
            changes: Vec::new(),
        };
        s.odd = (0..s.labels.len().div_ceil(64))
            .into_par_iter()
            .with_min_len(256)
            .map(|k| {
                let mut bits = 0;
                for (b, &l) in s.labels[64 * k..].iter().take(64).enumerate() {
                    bits |= u64::from(s.is_unlikely(64 * k + b, l)) << b;
                }
                bits
            })
            .collect();
        let mut n = 0;
        s.placed = s
            .odd
            .iter()
            .map(|&bits| {
                let before = n;
                n += bits.count_ones();
                (bits, before)
            })
            .collect();
        s.changes = s
            .placed
            .par_iter()
            .enumerate()
            .with_min_len(256)
            .flat_map_iter(|(k, &(bits, _))| {
                (0..64)
                    .filter(move |b| bits >> b & 1 != 0)
                    .map(move |b| 64 * k + b)
            })
            .map(|o| s.change(o))
            .collect();
        s
    }

    /// The place of unlikely voxel `o` in `changes`.
    fn place(&self, o: usize) -> usize {
        let (bits, before) = self.placed[o / 64];
        before as usize + (bits & ((1 << (o % 64)) - 1)).count_ones() as usize
    }

    fn is_odd(&self, o: usize) -> bool {
        self.odd[o / 64] >> (o % 64) & 1 != 0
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

    fn likeliest(&self, o: usize) -> i32 {
        match self.field.point[o] {
            NONE => -1,
            p => self.field.table.likeliest[p as usize],
        }
    }

    fn is_unlikely(&self, o: usize, l: u16) -> bool {
        if is_white_hypo(l) || self.likeliest(o) == i32::from(l) {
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
        !is_white_hypo(l) && !(self.likeliest(o) == i32::from(l) && self.independent[o] == l)
    }

    /// One call with half window `half`: up to five rounds. Returns how many voxels each round
    /// changed, as the program counts them.
    pub fn call(&mut self, half: usize, stream: &mut Stream) -> Vec<u64> {
        let n = self.labels.len();
        let mut counts = Vec::new();
        let mut asked: Vec<u32> = (0..n as u32)
            .into_par_iter()
            .with_min_len(4096)
            .filter(|&o| self.matters(o as usize))
            .collect();
        while counts.len() < 5 {
            let mut marks = crate::diag::Marks::new("LARMORX_CALABEL_TIMES");
            let order = visits(stream, n, &asked);
            marks.mark(&format!("    an order, {} voxels", asked.len()));
            let mut changed = 0;
            let mut kept = Vec::new();
            let mut set = Vec::new();
            for &o in &order {
                let o = o as usize;
                if !self.matters(o) {
                    continue;
                }
                let k = self.visit(o, half, &mut set);
                if k > 0 {
                    changed += k;
                    kept.push(o as u32);
                }
            }
            marks.mark("    the visits");
            counts.push(changed);
            if changed == 0 {
                break;
            }
            asked = self.near(&kept, half);
        }
        counts
    }

    /// The voxels within `half` of one of `centres` whose visits can matter.
    fn near(&self, centres: &[u32], half: usize) -> Vec<u32> {
        let mut out = Vec::new();
        for &c in centres {
            let w = self.window(c as usize, half);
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
        }
        out.sort_unstable();
        out.dedup();
        out
    }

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

    /// The bits of the voxels `from..from + n` (at most 57).
    fn odd_bits(&self, from: usize, n: usize) -> u64 {
        let (k, b) = (from / 64, from % 64);
        let mut bits = self.odd[k] >> b;
        if b + n > 64 {
            bits |= self.odd[k + 1] << (64 - b);
        }
        bits & ((1 << n) - 1)
    }

    /// Voxel `o` visited: the unlikely voxels of its window with its label take their likeliest
    /// labels, if the window gains. Returns how often the window holds the changed ones (0: none).
    fn visit(&mut self, o: usize, half: usize, set: &mut Vec<u32>) -> u64 {
        let label = self.labels[o];
        let win = self.window(o, half);
        let [w, h, _] = self.field.dims;
        let wide = win.high[0] - win.low[0] + 1;
        set.clear();
        for z in win.low[2]..=win.high[2] {
            for y in win.low[1]..=win.high[1] {
                let from = win.low[0] + w * (y + h * z);
                let mut bits = self.odd_bits(from, wide);
                while bits != 0 {
                    let q = from + bits.trailing_zeros() as usize;
                    if self.labels[q] == label {
                        set.push(q as u32);
                    }
                    bits &= bits - 1;
                }
            }
        }
        if set.is_empty() {
            return 0;
        }
        let gain = if win.whole {
            self.kept_gain(set, &win)
        } else {
            self.gain(label, set, &win)
        };
        if gain <= 0.0 {
            return 0;
        }
        let mut n = 0.0;
        for &c in set.iter() {
            let c = c as usize;
            n += win.times(self.at(c), self.field.dims);
            self.labels[c] = self.likeliest(c).max(0) as u16;
            self.odd[c / 64] &= !(1 << (c % 64));
        }
        // what the unlikely voxels beside them add is another number now
        for &c in set.iter() {
            for q in self.field.beside_of(c as usize).0 {
                if self.is_odd(q) {
                    let at = self.place(q);
                    self.changes[at].inside = f64::NAN;
                }
            }
        }
        n as u64
    }

    /// [`Unlikely::gain`] from what is kept, for a window the volume does not cut.
    fn kept_gain(&mut self, set: &[u32], win: &Window) -> f64 {
        let mut sum = 0.0;
        for &c in set {
            let c = c as usize;
            let k = self.place(c);
            if self.changes[k].inside.is_nan() {
                self.changes[k] = self.change(c);
            }
            let change = &self.changes[k];
            sum += change.inside;
            let at = self.at(c);
            for a in 0..3 {
                if at[a] == win.high[a] {
                    sum += change.out[2 * a];
                }
                if at[a] == win.low[a] {
                    sum += change.out[2 * a + 1];
                }
            }
        }
        sum
    }

    /// By how much the window's sum of posteriors (weight 1) changes when the voxels of `set`, all of
    /// label `label`, take their likeliest labels.
    fn gain(&self, label: u16, set: &[u32], win: &Window) -> f64 {
        let f = self.field;
        let dims = f.dims;
        let changes = |q: usize| {
            self.odd[q / 64] >> (q % 64) & 1 != 0
                && self.labels[q] == label
                && win.holds(self.at(q))
        };
        let mut sum = 0.0;
        for &c in set {
            let c = c as usize;
            let new = self.likeliest(c).max(0) as u16;
            let beside: Beside = f.beside_of(c);
            let (was, is) = (f.own(c, label), f.own(c, new));
            let mut own = is.log - was.log;
            let never = if f.point[c] == NONE { 0.0 } else { f.never(c) };
            for (s, &q) in beside.0.iter().enumerate() {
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
                if q != c && old_q == new_q && !changes(q) && win.holds(self.at(q)) {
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
