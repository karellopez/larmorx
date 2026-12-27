// SPDX-License-Identifier: Apache-2.0
//! Each vertex's neighbours to three hops (`specs/freesurfer-surfio.md` §87, §88): one flat list, a vertex's first ring
//! first, then its second, then its third, with the number up to each. Neighbours farther away that somebody chose
//! ([`crate::sample`]) stand after them. The distances to them lie in lists of the same places ([`crate::distance`]).

use crate::mesh::Mesh;
use crate::threads::{each, pieces};

/// All neighbours in the list, the chosen ones after the three rings too, as a number of hops.
pub const ALL: u8 = 4;

/// The neighbours of every vertex, nearest rings first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rings {
    pub(crate) start: Vec<u32>,
    pub(crate) items: Vec<u32>,
    /// How many there are within 1, 2 and 3 hops, and all of them.
    pub(crate) count: Vec<[u16; 4]>,
    /// The hops known (`nsizeMax`) and in use (`nsizeCur`, or [`ALL`]).
    pub(crate) known: Vec<u8>,
    pub(crate) used: Vec<u8>,
}

/// Which vertices a search has found: a stamp per vertex, so that nothing is cleared between searches.
pub(crate) struct Found {
    stamp: Vec<u32>,
    now: u32,
}

impl Found {
    pub(crate) fn new(n: usize) -> Found {
        Found {
            stamp: vec![0; n],
            now: 0,
        }
    }

    /// A new search.
    #[inline(always)]
    pub(crate) fn begin(&mut self) {
        if self.now == u32::MAX {
            self.stamp.fill(0);
            self.now = 0;
        }
        self.now += 1;
    }

    /// Whether vertex `v` was not found yet; it is now.
    #[inline(always)]
    pub(crate) fn first(&mut self, v: u32) -> bool {
        let s = &mut self.stamp[v as usize];
        let new = *s != self.now;
        *s = self.now;
        new
    }
}

impl Rings {
    /// No neighbour of any of `n` vertices.
    pub(crate) fn none(n: usize) -> Rings {
        Rings {
            start: vec![0; n + 1],
            items: Vec::new(),
            count: vec![[0; 4]; n],
            known: vec![0; n],
            used: vec![0; n],
        }
    }

    /// The three rings of every vertex, one hop in use: what a surface read has.
    pub fn new(mesh: &Mesh, threads: usize) -> Rings {
        Rings::within_hops(mesh, 3, threads)
    }

    /// The neighbours of every vertex to `hops` hops (1 to 3), for a program that never asks for farther ones.
    pub fn within_hops(mesh: &Mesh, hops: u8, threads: usize) -> Rings {
        let hops = usize::from(hops.clamp(1, 3));
        let n = mesh.vertices();
        let near = mesh.neighbours();
        let mut count = vec![[0u16; 4]; n];
        // the lists of each piece of the vertices, joined at the end
        let size = n.div_ceil(threads.max(1) * 4).max(1);
        let mut parts: Vec<Vec<u32>> = vec![Vec::new(); n.div_ceil(size)];
        let jobs = pieces(&mut count, size)
            .into_iter()
            .zip(parts.iter_mut())
            .collect();
        each(threads, jobs, |((first, count), items)| {
            let mut found = Found::new(n);
            items.reserve([7, 20, 40][hops - 1] * count.len());
            for (k, c) in count.iter_mut().enumerate() {
                let v = (first + k) as u32;
                found.begin();
                found.first(v);
                let from = items.len();
                for &w in near.of(v as usize) {
                    found.first(w);
                    items.push(w);
                }
                c[0] = (items.len() - from) as u16;
                let mut ring = from..items.len();
                for c in &mut c[1..hops] {
                    for i in ring.clone() {
                        for &w in near.of(items[i] as usize) {
                            if found.first(w) {
                                items.push(w);
                            }
                        }
                    }
                    *c = (items.len() - from) as u16;
                    ring = ring.end..items.len();
                }
                let all = c[hops - 1];
                c[hops..].fill(all);
            }
        });
        let mut start = Vec::with_capacity(n + 1);
        start.push(0u32);
        for c in &count {
            start.push(start[start.len() - 1] + u32::from(c[2]));
        }
        Rings {
            start,
            items: parts.concat(),
            count,
            known: vec![hops as u8; n],
            used: vec![1; n],
        }
    }

    /// The rings of the mesh renumbered: each vertex's list as it was, in the new numbers.
    #[must_use]
    pub fn renumbered(&self, order: &crate::mesh::Order) -> Rings {
        let mut start = Vec::with_capacity(self.start.len());
        let mut items = Vec::with_capacity(self.items.len());
        start.push(0u32);
        for &old in order.old_of() {
            let old = old as usize;
            let l = &self.items[self.start[old] as usize..self.start[old + 1] as usize];
            items.extend(l.iter().map(|&w| order.new_of()[w as usize]));
            start.push(items.len() as u32);
        }
        Rings {
            start,
            items,
            count: order.arranged(&self.count),
            known: order.arranged(&self.known),
            used: order.arranged(&self.used),
        }
    }

    /// The places of vertex `v`'s neighbours within `hops` hops (1 to 3; 0: none; [`ALL`]) in the flat lists.
    #[inline(always)]
    pub fn places(&self, v: usize, hops: u8) -> std::ops::Range<usize> {
        let at = self.start[v] as usize;
        let n = match hops {
            0 => 0,
            h => self.count[v][usize::from(h.min(ALL)) - 1],
        };
        at..at + usize::from(n)
    }

    /// The places of all neighbours known for vertex `v`, the chosen ones too when they are in use.
    pub(crate) fn all_places(&self, v: usize) -> std::ops::Range<usize> {
        self.places(v, self.known[v].max(self.used[v]))
    }

    /// Vertex `v`'s neighbours within `hops` hops.
    #[inline(always)]
    pub fn within(&self, v: usize, hops: u8) -> &[u32] {
        &self.items[self.places(v, hops)]
    }

    /// The hops in use for vertex `v`; [`ALL`] when neighbours were chosen for it.
    #[inline(always)]
    pub fn used(&self, v: usize) -> u8 {
        self.used[v]
    }

    /// The hops known for vertex `v`.
    pub fn known(&self, v: usize) -> u8 {
        self.known[v]
    }

    /// The number of vertex `v`'s neighbours within 1, 2 and 3 hops.
    pub fn counts(&self, v: usize) -> [u16; 3] {
        let [a, b, c, _] = self.count[v];
        [a, b, c]
    }

    /// Every place there is.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether no vertex has a neighbour.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of squares, each cut in two: the rings are the columns around a vertex.
    #[test]
    fn rings_of_a_strip() {
        let n = 12u32;
        let f = (0..n - 1)
            .flat_map(|i| [[2 * i, 2 * i + 1, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 2]])
            .collect();
        let m = Mesh::new(2 * n as usize, f);
        let one = Rings::new(&m, 1);
        for threads in [2, 5] {
            assert_eq!(one, Rings::new(&m, threads));
        }
        let mut near: Vec<u32> = one.within(10, 3).to_vec();
        assert_eq!(near.len(), usize::from(one.counts(10)[2]));
        near.sort_unstable();
        near.dedup();
        assert_eq!(near.len(), usize::from(one.counts(10)[2]));
        assert!(!near.contains(&10));
        assert_eq!(one.within(10, 1), m.neighbours().of(10));
        assert_eq!(one.within(10, 0), []);
        // two hops along the strip, at the most
        assert!(one.within(10, 2).iter().all(|&w| w.abs_diff(10) <= 5));
    }
}
