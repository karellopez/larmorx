// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! How a surface's vertices are joined (`TopologyHelper`).

use crate::files::surface::SurfaceFile;

/// The triangles of each vertex, in their order (`getNodeTiles`).
#[derive(Debug, Default)]
pub(crate) struct Tiles {
    first: Vec<u32>,
    list: Vec<u32>,
}

impl Tiles {
    /// The triangles of this many vertices.
    pub fn new(vertices: usize, triangles: &[[i32; 3]]) -> Tiles {
        let (first, list) = listed(vertices, triangles.len() as u32, |t, push| {
            for v in triangles[t as usize] {
                push(v as usize);
            }
        });
        Tiles { first, list }
    }

    /// The triangles of a vertex.
    pub fn of(&self, v: i32) -> &[u32] {
        let v = v as usize;
        &self.list[self.first[v] as usize..self.first[v + 1] as usize]
    }
}

/// Two joined vertices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edge {
    /// The vertices, the lower one first.
    pub ends: [i32; 2],
    /// How many triangles have it.
    pub triangles: u32,
    /// The third vertex of the first two of them.
    pub across: [i32; 2],
}

/// The edges in the order in which the original meets them (`getEdgeInfo`): by their lower vertex,
/// then by that vertex's triangles, each from the vertex on.
pub(crate) fn edges(vertices: usize, triangles: &[[i32; 3]]) -> Vec<Edge> {
    let tiles = Tiles::new(vertices, triangles);
    let mut edges: Vec<Edge> = Vec::with_capacity(triangles.len() * 3 / 2 + 8);
    for v in 0..vertices as i32 {
        let first = edges.len();
        for &t in tiles.of(v) {
            let t = triangles[t as usize];
            let at = t.iter().position(|&w| w == v).unwrap_or(0);
            let (next, last) = (t[(at + 1) % 3], t[(at + 2) % 3]);
            for (w, across) in [(next, last), (last, next)] {
                if w < v {
                    continue;
                }
                match edges[first..].iter_mut().find(|e| e.ends[1] == w) {
                    None => edges.push(Edge {
                        ends: [v, w],
                        triangles: 1,
                        across: [across, -1],
                    }),
                    Some(e) => {
                        if e.triangles == 1 {
                            e.across[1] = across;
                        }
                        e.triangles += 1;
                    }
                }
            }
        }
    }
    edges
}

/// Each vertex's neighbours in the original's order (`getNodeNeighbors`).
#[derive(Debug)]
pub(crate) struct Neighbours {
    first: Vec<u32>,
    list: Vec<i32>,
}

impl Neighbours {
    /// The neighbours of a mesh with these edges.
    pub fn new(vertices: usize, edges: &[Edge]) -> Neighbours {
        let (first, list) = listed(vertices, edges.len() as u32, |e, push| {
            for v in edges[e as usize].ends {
                push(v as usize);
            }
        });
        let mut list: Vec<i32> = list.into_iter().map(|e| e as i32).collect();
        for v in 0..vertices {
            for e in &mut list[first[v] as usize..first[v + 1] as usize] {
                let [a, b] = edges[*e as usize].ends;
                *e = if a == v as i32 { b } else { a };
            }
        }
        Neighbours { first, list }
    }

    /// The neighbours of a vertex.
    pub fn of(&self, v: usize) -> &[i32] {
        &self.list[self.places(v)]
    }

    /// Where a vertex's neighbours stand in the list of all.
    pub fn places(&self, v: usize) -> std::ops::Range<usize> {
        self.first[v] as usize..self.first[v + 1] as usize
    }

    /// The neighbours of every vertex, one vertex after the other.
    pub fn all(&self) -> &[i32] {
        &self.list
    }
}

/// Items by their keys, in the items' order: `each(item, &mut push)` calls `push` with every key of
/// an item. The items of key `k` stand in the second list from the first list's `k` to its `k + 1`.
pub(crate) fn listed(
    keys: usize,
    items: u32,
    each: impl Fn(u32, &mut dyn FnMut(usize)),
) -> (Vec<u32>, Vec<u32>) {
    let mut first = vec![0u32; keys + 1];
    for i in 0..items {
        each(i, &mut |k| first[k + 1] += 1);
    }
    for k in 0..keys {
        first[k + 1] += first[k];
    }
    let mut next = first.clone();
    let mut list = vec![0; first[keys] as usize];
    for i in 0..items {
        each(i, &mut |k| {
            list[next[k] as usize] = i;
            next[k] += 1;
        });
    }
    (first, list)
}

/// Every vertex's neighbours, each once and in ascending order.
fn neighbours(surface: &SurfaceFile) -> Vec<Vec<i32>> {
    let mut found = vec![Vec::with_capacity(12); surface.vertices()];
    for &[a, b, c] in surface.triangles() {
        for (v, two) in [(a, [b, c]), (b, [c, a]), (c, [a, b])] {
            found[v as usize].extend(two);
        }
    }
    for list in &mut found {
        list.sort_unstable();
        list.dedup();
    }
    found
}

/// Whether two surfaces have the same vertices joined in the same way (`hasNodeCorrespondence`):
/// the same triangles, or as many triangles and the same neighbours for every vertex.
pub fn same_mesh(a: &SurfaceFile, b: &SurfaceFile) -> bool {
    a.vertices() == b.vertices()
        && a.triangles().len() == b.triangles().len()
        && (a.triangles() == b.triangles() || neighbours(a) == neighbours(b))
}
