// SPDX-License-Identifier: Apache-2.0
//! The labels among their neighbours (`specs/mri_ca_label.md` §4.10), as events: every voxel's best
//! label is known for the neighbours it had when it was last looked at (made on all threads); a pass
//! visits, in its order, the voxels whose best label is another one and those a neighbour of which
//! has changed since. Every other visit would change nothing.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use rayon::prelude::*;

use super::field::Field;
use super::order::Orders;
use super::table::SEVERAL;
use crate::model::NO_CLASS;
use crate::renorm::NONE;

/// The passes over a labelling.
pub struct Gibbs<'a> {
    pub field: &'a Field<'a>,
    pub labels: &'a mut Vec<u16>,
    /// The neighbours' weight.
    pub weight: f64,
    /// The voxels that keep their labels.
    pub fixed: Option<Vec<bool>>,
    /// The voxels with several labels to choose from, in the volume's order.
    choice: Vec<u32>,
    /// Per voxel with a choice whether one around it has none.
    settled_near: Vec<bool>,
    /// Per voxel the best label among the neighbours it had when it was last looked at.
    best: Vec<u16>,
    marked: Vec<bool>,
    /// Of a later pass: the rank of each marked voxel.
    ranks: Option<Vec<u32>>,
}

const NEVER: u64 = u64::MAX;

impl<'a> Gibbs<'a> {
    pub fn new(
        field: &'a Field<'a>,
        labels: &'a mut Vec<u16>,
        weight: f64,
        fixed: Option<Vec<bool>>,
    ) -> Gibbs<'a> {
        let n = labels.len();
        let several = |o: usize| match field.point[o] {
            NONE => false,
            p => field.table.only[p as usize] == SEVERAL,
        };
        // (0 is the only label of a point that lists none, too: such a voxel is looked at each pass
        // and keeps what it has)
        let one = |o: usize| match field.point[o] {
            NONE => false,
            p => field.listed(p).len() == 1,
        };
        let choice: Vec<u32> = (0..n as u32)
            .into_par_iter()
            .with_min_len(4096)
            .filter(|&o| several(o as usize) && fixed.as_ref().is_none_or(|f| !f[o as usize]))
            .collect();
        let settled_near = choice
            .par_iter()
            .with_min_len(1024)
            .map(|&o| around(field.dims, o as usize).any(one))
            .collect();
        let mut g = Gibbs {
            field,
            weight,
            fixed,
            choice,
            settled_near,
            best: labels.clone(),
            marked: vec![false; n],
            ranks: None,
            labels,
        };
        let all = std::mem::take(&mut g.choice);
        g.look_at(&all);
        g.choice = all;
        g
    }

    /// The best label of voxel `o` among its neighbours: its own unless another is likelier.
    fn best_of(&self, o: usize) -> u16 {
        let f = self.field;
        let own = self.labels[o];
        let beside = f.beside_of(o);
        let v = f64::from(f.image[o]);
        let of = |label: u16, part: super::field::Own| {
            if part.class == NO_CLASS {
                part.log
            } else {
                part.log + self.weight * f.sides(self.labels, o, label, part.class, &beside)
            }
        };
        let mut best = (of(own, f.own(o, own)), own);
        for e in f.listed(f.point[o]) {
            let l = f.atlas.prior_label[e];
            if l == own || f.table.again.get(e) == Some(&true) {
                continue;
            }
            let s = of(l, f.own_listed(e, v));
            if s > best.0 {
                best = (s, l);
            }
        }
        best.1
    }

    /// The best labels of `voxels` made again.
    fn look_at(&mut self, voxels: &[u32]) {
        let new: Vec<u16> = voxels
            .par_iter()
            .with_min_len(256)
            .map(|&o| self.best_of(o as usize))
            .collect();
        for (&o, l) in voxels.iter().zip(new) {
            self.best[o as usize] = l;
        }
    }

    /// The first pass, from the least sure voxel to the surest. Returns the voxels it changed.
    pub fn first_pass(&mut self) -> Vec<u32> {
        let [w, h, d] = self.field.dims;
        for &o in &self.choice {
            self.marked[o as usize] = true;
        }
        let field = self.field;
        self.pass(|o| first_rank(field, [w, h, d], o))
    }

    /// The place in the last pass's order of a voxel it looked at.
    pub fn rank_of(&self, o: usize) -> Option<u64> {
        let looked = self.marked[o] && self.choice.binary_search(&(o as u32)).is_ok();
        looked.then(|| match &self.ranks {
            Some(ranks) => u64::from(ranks[o]),
            None => first_rank(self.field, self.field.dims, o),
        })
    }

    /// The voxels of prior points without labels that a pass looks at, to no effect (`changed`: by the pass
    /// before, none before the first).
    pub fn looked_at_in_vain(&self, changed: Option<&[u32]>) -> Vec<bool> {
        let (f, dims) = (self.field, self.field.dims);
        let listed = |o: usize| match f.point[o] {
            NONE => usize::MAX,
            p => f.listed(p).len(),
        };
        let mut moved = vec![false; if changed.is_some() { f.point.len() } else { 0 }];
        for &c in changed.unwrap_or_default() {
            moved[c as usize] = true;
        }
        (0..f.point.len())
            .into_par_iter()
            .with_min_len(4096)
            .map(|o| {
                listed(o) == 0
                    && self.fixed.as_ref().is_none_or(|f| !f[o])
                    && (changed.is_none() || around(dims, o).any(|q| moved[q] || listed(q) == 1))
            })
            .collect()
    }

    /// A later pass: `changed` are the voxels the pass before changed.
    pub fn next_pass(&mut self, changed: &[u32], orders: &mut Orders) -> Vec<u32> {
        let n = self.labels.len();
        for (&o, &near) in self.choice.iter().zip(&self.settled_near) {
            self.marked[o as usize] = near;
        }
        let mut asked: Vec<u32> = Vec::new();
        for &c in changed {
            for q in around(self.field.dims, c as usize) {
                self.marked[q] = true;
            }
        }
        for &o in &self.choice {
            if self.marked[o as usize] {
                asked.push(o);
            }
        }
        let order = orders.one(&asked);
        let mut rank = vec![0u32; n];
        for (at, &k) in (0..).zip(&order) {
            rank[asked[k as usize] as usize] = at;
        }
        let changed = self.pass(|o| u64::from(rank[o]));
        self.ranks = Some(rank);
        changed
    }

    /// A pass over the marked voxels in the order of `rank`.
    fn pass(&mut self, rank: impl Fn(usize) -> u64 + Sync) -> Vec<u32> {
        // the visits that come for sure: another label is better already
        let mut sure: Vec<(u64, u32)> = self
            .choice
            .par_iter()
            .with_min_len(1024)
            .filter(|&&o| {
                let o = o as usize;
                self.marked[o] && self.best[o] != self.labels[o]
            })
            .map(|&o| (rank(o as usize), o))
            .collect();
        sure.par_sort_unstable();
        let mut late: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::new();
        let mut stale: Vec<u32> = Vec::new();
        let mut changed = Vec::new();
        let mut k = 0;
        // the voxels waiting in `late` or whose neighbours changed before a visit in `sure`
        let mut waits: std::collections::HashSet<u32> = Default::default();
        loop {
            let next = match (sure.get(k), late.peek()) {
                (None, None) => break,
                (Some(&s), Some(&Reverse(l))) if l < s => l,
                (None, Some(&Reverse(l))) => l,
                (Some(&s), _) => s,
            };
            let (at, o) = next;
            let mut again = false;
            while late.peek() == Some(&Reverse(next)) {
                late.pop();
                again = true;
            }
            if sure.get(k) == Some(&next) {
                k += 1;
            }
            let v = o as usize;
            if again {
                waits.remove(&o);
                self.best[v] = self.best_of(v);
            }
            if self.best[v] == self.labels[v] {
                continue;
            }
            self.labels[v] = self.best[v];
            changed.push(o);
            for q in self.field.beside_of(v).0 {
                let p = self.field.point[q];
                if q == v
                    || p == NONE
                    || self.field.listed(p).len() < 2
                    || self.fixed.as_ref().is_some_and(|f| f[q])
                {
                    continue;
                }
                let r = if self.marked[q] { rank(q) } else { NEVER };
                if r != NEVER && r > at {
                    if waits.insert(q as u32) {
                        late.push(Reverse((r, q as u32)));
                    }
                } else {
                    stale.push(q as u32);
                }
            }
        }
        stale.sort_unstable();
        stale.dedup();
        self.look_at(&stale);
        changed
    }
}

/// The 27 voxels around `o`, held inside the volume.
pub fn around(dims: [usize; 3], o: usize) -> impl Iterator<Item = usize> {
    let [w, h, d] = dims;
    let (x, y, z) = (o % w, (o / w) % h, o / (w * h));
    let near = |c: usize, n: usize| [c.saturating_sub(1), c, (c + 1).min(n - 1)];
    let (xs, ys, zs) = (near(x, w), near(y, h), near(z, d));
    zs.into_iter().flat_map(move |z| {
        ys.into_iter()
            .flat_map(move |y| xs.into_iter().map(move |x| x + w * (y + h * z)))
    })
}

/// A voxel's place in the first pass's order.
fn first_rank(field: &Field<'_>, [w, h, d]: [usize; 3], o: usize) -> u64 {
    let (x, y, z) = (o % w, (o / w) % h, o / (w * h));
    (sureness(field, o) * w * h * d + (x * h + y) * d + z) as u64
}

/// How sure the atlas is of voxel `o`'s likeliest class, 0 to 255.
fn sureness(f: &Field<'_>, o: usize) -> usize {
    let p = f.point[o] as usize;
    let n = f.table.node[p] as usize;
    let v = f64::from(f.image[o]);
    let (mut most, mut sum) = (0.0f64, 0.0f64);
    for c in f.atlas.class_start[n] as usize..f.atlas.class_start[n + 1] as usize {
        let prior = f64::from(f.atlas.prior_weight(p, f.atlas.class_label[c]));
        let share = f.forms[c].density(v) * prior;
        most = most.max(share);
        sum += share;
    }
    let sure = 255.0 * most / sum;
    if sure.is_finite() { sure as usize } else { 0 }
}
