// SPDX-License-Identifier: Apache-2.0
//! The first patches' orders (`specs/mris_fix_topology.md` §4b steps 7 and 8): the edges of the given surface that were cut out of a defect
//! fall into clusters that do not cross themselves; each first patch begins with another cluster.

use larmorx_core::defects::FS_1562;
use larmorx_fs_core::Process;

use super::arcs::Arc;
use super::bench::{Bench, Crossing};
use super::draws::Draws;
use super::statistics::nearest;
use super::table::Kind;

/// Edges that go together, and those that cross one of them.
#[derive(Clone, Debug, Default)]
struct Cluster {
    edges: Vec<u32>,
    crossed: Vec<u32>,
}

impl Cluster {
    fn join(&mut self, e: u32, crossing: &[u32]) {
        self.edges.push(e);
        for &o in crossing {
            if !self.crossed.contains(&o) {
                self.crossed.push(o);
            }
        }
    }
}

/// The clusters of a defect's own edges, by their places in the table, the largest first.
pub(crate) fn clusters(p: &mut Process, b: &Bench) -> Vec<Vec<u32>> {
    let given = |inner: bool| {
        b.edges
            .iter()
            .enumerate()
            .filter(move |(_, e)| {
                e.kind == Kind::Given && inner == e.ends.iter().all(|&v| (v as usize) < b.kept)
            })
            .map(|(i, _)| i as u32)
    };
    let list: Vec<u32> = given(true).chain(given(false)).collect();
    let ends = |i: usize| b.edges[list[i] as usize].ends;
    let arcs: Vec<Arc> = (0..list.len())
        .map(|i| {
            let [v, w] = ends(i).map(|v| &b.sphere[v as usize]);
            Arc::new(v, w)
        })
        .collect();
    let n = list.len();
    let crossing: Vec<Vec<u32>> = (0..n)
        .map(|i| {
            let own = ends(i);
            (0..n)
                .filter(|&j| {
                    let o = ends(j);
                    i != j && !own.iter().any(|v| o.contains(v)) && arcs[i].crosses(&arcs[j])
                })
                .map(|j| j as u32)
                .collect()
        })
        .collect();
    let mut at_vertex: Vec<Vec<u32>> = vec![Vec::new(); b.patch];
    for i in 0..n {
        for v in ends(i) {
            at_vertex[v as usize].push(i as u32);
        }
    }
    if (0..b.patch).any(|v| at_vertex[v].len() > 25 + b.near[v].len()) {
        p.note(
            &FS_1562,
            "a vertex with more edges than FreeSurfer has room for",
        );
    }
    const NONE: usize = usize::MAX;
    let mut of = vec![NONE; n];
    let mut all: Vec<Cluster> = Vec::new();
    let mut count = 0;
    for i in 0..n {
        // the clusters around it that it may join
        let mut open: Vec<usize> = Vec::new();
        for v in ends(i) {
            for &j in &at_vertex[v as usize] {
                let c = of[j as usize];
                if c == NONE || open.contains(&c) {
                    continue;
                }
                let own = &crossing[i];
                let clash = all[c].crossed.contains(&(i as u32))
                    || own.iter().any(|&e| of[e as usize] == c);
                if !clash {
                    open.push(c);
                }
            }
        }
        let to = match open.len() {
            0 => {
                let free = (0..count.min(all.len())).find(|&c| all[c].edges.is_empty());
                let c = free.unwrap_or(count);
                if c >= all.len() {
                    all.resize(c + 1, Cluster::default());
                }
                count += 1;
                c
            }
            1 => open[0],
            _ => {
                let to = if all[open[1]].edges.len() < all[open[0]].edges.len() {
                    open[1]
                } else {
                    open[0]
                };
                // (the edge itself first, then the clusters it joins: observed)
                of[i] = to;
                all[to].join(i as u32, &crossing[i]);
                for &c in open.iter().filter(|&&c| c != to) {
                    let clash = all[to].crossed.iter().any(|&e| of[e as usize] == c)
                        || all[c].crossed.iter().any(|&e| of[e as usize] == to);
                    if clash {
                        continue;
                    }
                    let other = std::mem::take(&mut all[c]);
                    for &e in &other.edges {
                        of[e as usize] = to;
                    }
                    all[to].edges.extend(other.edges);
                    for e in other.crossed {
                        if !all[to].crossed.contains(&e) {
                            all[to].crossed.push(e);
                        }
                    }
                    count -= 1;
                }
                to
            }
        };
        if open.len() < 2 {
            of[i] = to;
            all[to].join(i as u32, &crossing[i]);
        }
    }
    // the largest first; the small ones and those after the tenth dissolved
    all.sort_by_key(|c| std::cmp::Reverse(c.edges.len()));
    let stays = all
        .iter()
        .enumerate()
        .take_while(|(i, c)| !c.edges.is_empty() && *i < 10 && (*i < 3 || c.edges.len() >= 5))
        .count();
    let mut left: Vec<Vec<u32>> = all.drain(..stays).map(|c| c.edges).collect();
    of.fill(NONE);
    for (c, edges) in left.iter().enumerate() {
        for &e in edges {
            of[e as usize] = c;
        }
    }
    loop {
        let mut joined = false;
        for i in 0..n {
            if of[i] != NONE {
                continue;
            }
            let mut best = NONE;
            for v in ends(i) {
                for &j in &at_vertex[v as usize] {
                    let c = of[j as usize];
                    if c != NONE && (best == NONE || left[c].len() < left[best].len()) {
                        best = c;
                    }
                }
            }
            if best != NONE {
                of[i] = best;
                left[best].push(i as u32);
                joined = true;
            }
        }
        if !joined {
            break;
        }
    }
    for e in left.iter_mut().flatten() {
        *e = list[*e as usize];
    }
    left
}

/// Every place of an order looked at, one in ten of them exchanged with any other; where the edges' lists of those that cross them are
/// there and whole, with that of one of these where there is any (observed).
pub(crate) fn mutate(order: &mut [u32], crossing: Option<&[Crossing]>, g: &mut Draws) {
    let last = order.len() as f64 - 0.1;
    // where each edge stands
    let mut place = vec![0u32; if crossing.is_some() { order.len() } else { 0 }];
    for (i, e) in order.iter().enumerate().take(place.len()) {
        place[*e as usize] = i as u32;
    }
    for i in 0..order.len() {
        if g.next(0.0, 1.0) >= 0.1 {
            continue;
        }
        match crossing.map(|c| &c[order[i] as usize]) {
            Some(c) if c.whole && !c.edges.is_empty() => {
                let k = g.next(0.0, c.edges.len() as f64 - 0.0001) as usize;
                let j = place[c.edges[k] as usize] as usize;
                order.swap(i, j);
                place[order[i] as usize] = i as u32;
                place[order[j] as usize] = j as u32;
            }
            // (where an edge goes this way is not noted, so it is looked for later where it was: observed)
            _ => order.swap(i, g.next(0.0, last) as usize),
        }
    }
}

/// The order of the first patches' number `i`.
pub(crate) fn first_order(
    i: usize,
    edges: usize,
    clusters: &[Vec<u32>],
    crossing: Option<&[Crossing]>,
    g: &mut Draws,
) -> Vec<u32> {
    let mut order: Vec<u32> = (0..edges as u32).collect();
    if i == 0 {
        return order;
    }
    if clusters.is_empty() {
        mutate(&mut order, crossing, g);
        return order;
    }
    let n = clusters.len();
    let own = i % n;
    let mut turn: Vec<usize> = (0..n).collect();
    let mut last = 0;
    for _ in 0..11 {
        for k in 0..n {
            last = nearest(g.next(0.0, (n - 1) as f64)) as usize;
            turn.swap(k, last);
        }
    }
    let mut taken = vec![false; edges];
    let mut new = Vec::with_capacity(edges);
    for c in std::iter::once(own).chain(turn.into_iter().filter(|&c| c != own)) {
        for &e in &clusters[c] {
            taken[e as usize] = true;
            new.push(e);
        }
    }
    new.extend(order.into_iter().filter(|&e| !taken[e as usize]));
    if last != i + 1 {
        mutate(&mut new, crossing, g);
    }
    new
}
