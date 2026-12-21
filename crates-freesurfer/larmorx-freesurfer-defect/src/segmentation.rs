// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The clusters of the original tessellation's crossing edges, from which the genetic search
//! builds its first patches (`utils/mrisurf_defect.cpp` 4088-4706: `SEGMENTATIONalloc`,
//! `findSegment`, `compatibility`, `addEdgeToSegment`, `mergeSegmentToSegment`, `segmentEdge`,
//! `segmentIntersectingEdges`) and the first patches' edge orders (4765-4848, `generateOrdering`).
//!
//! FreeSurfer keeps each vertex's edge list in the vertex's `vp` pointer for the clustering only;
//! here it is a map from the vertex to its list. Its fixed-size arrays (an edge list sized to the
//! vertex's neighbours plus 25, 40 clusters around an edge) are lists that grow (FS-1562).

use larmorx_core::defects::FS_1562;
use larmorx_freesurfer_core::diag::DIAG_VERBOSE;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::random::random_number;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::edges::edges_intersect;
use larmorx_freesurfer_surf::mris::Mris;
use std::collections::HashMap;

use crate::patch::{DefectPatch, EdgeTable, MUTATION_PCT_INIT, mutate_defect_patch};
use crate::tessellate::Es;
use crate::types::{Defect, Edge};

/// `MAX_SEGMENTS`: the clusters a segmentation starts with.
pub const MAX_SEGMENTS: usize = 10;
/// `MAX_SEGMENT_EDGES`: the edges a cluster starts with room for.
pub const MAX_SEGMENT_EDGES: i32 = 100;
/// `MAX_CLUSTERS`: FreeSurfer's room for the clusters around an edge.
pub const MAX_CLUSTERS: usize = 40;

/// `SEGMENT`: a cluster's edges (places in the segmentation's edge list) and the edges crossing
/// them; `max_edges` and `max_xedges` FreeSurfer's room (it grows the lists by 10 when full).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    pub edges: Vec<i32>,
    pub max_edges: i32,
    pub xedges: Vec<i32>,
    pub max_xedges: i32,
}

impl Segment {
    fn with_room(max_edges: i32) -> Segment {
        Segment {
            edges: Vec::new(),
            max_edges,
            xedges: Vec::new(),
            max_xedges: max_edges,
        }
    }

    /// `nedges`.
    pub fn nedges(&self) -> i32 {
        self.edges.len() as i32
    }
}

/// `SEGMENTATION`: its clusters (`max_segments` of them, `nsegments` in use) over the original
/// tessellation's edges (the caller's list, reordered).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segmentation {
    pub segments: Vec<Segment>,
    pub nsegments: i32,
}

impl Segmentation {
    /// `max_segments`.
    pub fn max_segments(&self) -> usize {
        self.segments.len()
    }
}

/// `findSegment(segmentation)`: when every cluster is in use, 10 more (with no room); the first
/// cluster below `nsegments` without edges, else `nsegments`.
fn find_segment(seg: &mut Segmentation) -> usize {
    if seg.nsegments as usize == seg.segments.len() {
        let n = seg.segments.len() + 10;
        seg.segments.resize(n, Segment::default());
    }
    let ns = seg.nsegments.max(0) as usize;
    (0..ns)
        .find(|&n| seg.segments[n].edges.is_empty())
        .unwrap_or(ns)
}

/// `compatibility(segmentation, segment_n, edge_n)`: 0 for no cluster, for an edge crossing the
/// cluster or for a cluster holding an edge the edge crosses; else 1.
fn compatibility(seg: &Segmentation, es: &[Es], segment_n: i32, edge_n: i32) -> bool {
    if segment_n < 0 {
        return false;
    }
    let s = &seg.segments[segment_n as usize];
    if s.xedges.contains(&edge_n) {
        return false;
    }
    let e = &es[edge_n as usize];
    !e.xedges.iter().any(|x| s.edges.contains(x))
}

/// `addEdgeToSegment(segmentation, segment_n, edge_n)`: the edge appended to the cluster (room
/// grown by 10 when full), its cluster set, the edges it crosses added to the cluster's crossing
/// edges once each (room grown to their sum plus 10 when it reaches it).
fn add_edge_to_segment(seg: &mut Segmentation, es: &mut [Es], segment_n: usize, edge_n: i32) {
    let s = &mut seg.segments[segment_n];
    if s.nedges() == s.max_edges {
        s.max_edges += 10;
    }
    s.edges.push(edge_n);
    let e = &mut es[edge_n as usize];
    e.segment = segment_n as i32;
    let nedges = s.xedges.len() as i32 + e.xedges.len() as i32;
    if nedges >= s.max_xedges {
        s.max_xedges = nedges + 10;
    }
    for &val in &e.xedges {
        if !s.xedges.contains(&val) {
            s.xedges.push(val);
        }
    }
}

/// `mergeSegmentToSegment(segmentation, segment_1, segment_2)`: nothing when one cluster holds an
/// edge the other's edges cross; else the second's edges appended to the first's (their cluster
/// set), its crossing edges added once each, the second emptied and `nsegments` one less.
fn merge_segment_to_segment(seg: &mut Segmentation, es: &mut [Es], s1: usize, s2: usize) {
    {
        let (a, b) = (&seg.segments[s1], &seg.segments[s2]);
        if b.xedges.iter().any(|x| a.edges.contains(x))
            || a.xedges.iter().any(|x| b.edges.contains(x))
        {
            return;
        }
    }
    let b = std::mem::take(&mut seg.segments[s2]);
    let (bmax, bxmax) = (b.max_edges, b.max_xedges);
    let a = &mut seg.segments[s1];
    let nedges = a.nedges() + b.nedges();
    if nedges >= a.max_edges {
        a.max_edges = nedges + 10;
    }
    for &val in &b.edges {
        a.edges.push(val);
        es[val as usize].segment = s1 as i32;
    }
    let nx = a.xedges.len() as i32 + b.xedges.len() as i32;
    if nx >= a.max_xedges {
        a.max_xedges = nx + 10;
    }
    for &val in &b.xedges {
        if !a.xedges.contains(&val) {
            a.xedges.push(val);
        }
    }
    // the second keeps its room, its lists emptied
    seg.segments[s2].max_edges = bmax;
    seg.segments[s2].max_xedges = bxmax;
    seg.nsegments -= 1;
}

/// The edges at each vertex (FreeSurfer's `EP` in the vertex's `vp`), in the order added.
type EdgeLists = HashMap<i32, Vec<i32>>;

/// `segmentEdge(mris, segmentation, edge_n)`: the clusters of the other edges at the edge's two
/// vertices with which it is compatible (each once, the first vertex's first); none: a new cluster
/// ([`find_segment`]); one: added to it; more: added to the smaller of the first two (FreeSurfer
/// compares only those two, as often as there are clusters after the first), then every other
/// cluster merged into that one where they allow it.
fn segment_edge(
    g: &mut Globals,
    seg: &mut Segmentation,
    es: &mut [Es],
    ep: &EdgeLists,
    edge_n: i32,
) {
    let mut clusters: Vec<i32> = Vec::new();
    for vno in [es[edge_n as usize].vno1, es[edge_n as usize].vno2] {
        for &other in ep.get(&vno).map(Vec::as_slice).unwrap_or(&[]) {
            if other == edge_n {
                continue;
            }
            let segment_n = es[other as usize].segment;
            if clusters.contains(&segment_n) {
                continue;
            }
            if compatibility(seg, es, segment_n, edge_n) {
                clusters.push(segment_n);
            }
        }
    }
    if clusters.len() > MAX_CLUSTERS {
        g.notices.add(
            &FS_1562,
            format!(
                "mris_fix_topology: {} clusters around an edge of the original tessellation (room for {MAX_CLUSTERS})",
                clusters.len()
            ),
        );
    }
    match clusters.len() {
        0 => {
            let n = find_segment(seg);
            add_edge_to_segment(seg, es, n, edge_n);
            seg.nsegments += 1;
        }
        1 => add_edge_to_segment(seg, es, clusters[0] as usize, edge_n),
        nc => {
            for _ in 1..nc {
                if seg.segments[clusters[1] as usize].nedges()
                    < seg.segments[clusters[0] as usize].nedges()
                {
                    clusters.swap(0, 1);
                }
            }
            add_edge_to_segment(seg, es, clusters[0] as usize, edge_n);
            for n in 1..nc {
                merge_segment_to_segment(seg, es, clusters[0] as usize, clusters[n] as usize);
            }
        }
    }
}

/// `segmentIntersectingEdges(mris, defect, vertex_trans, es, &nes)` on the corrected surface
/// `mris`: `None` without edges. The defect's inside vertices marked (a vertex without a number
/// in `mris`: `segmentIntersectingEdges: vertex < 0 : should not happen`, no new line, standard
/// error), its border unmarked; the edges between two marked vertices moved first (each group in
/// its order), the marks cleared again (the same message). Each vertex's edges listed; for each
/// edge the others it crosses (`edgesIntersect` on the canonical positions); every edge clustered
/// in order ([`segment_edge`]); the clusters in use sorted by size, largest first (adjacent swaps
/// while a smaller precedes a larger); from the fourth on, a cluster of fewer than 5 edges, and
/// every cluster from the eleventh, dissolved; with `DIAG_VERBOSE` `Edge Clustering: <n> segments
/// were found (<n> were discarded )`; each edge without a cluster added, pass after pass until
/// none is, to the smallest cluster of the edges at its two vertices (the first found among
/// equals); with `DIAG_VERBOSE` each cluster's `                 cluster <n> has <n> edges`
/// (standard error). The crossing lists are freed (emptied here) at the end.
pub fn segment_intersecting_edges(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    es: &mut [Es],
) -> Option<Segmentation> {
    let nes = es.len();
    if nes == 0 {
        return None;
    }
    let mark = |mris: &mut Mris, io: &mut Io, value: i16| {
        for &v in &defect.vertices {
            let vtn = vertex_trans[v as usize];
            if vtn < 0 || vtn >= mris.nvertices {
                let what = if value == 1 {
                    "segmentIntersectingEdges: vertex < 0 : should not happen"
                } else {
                    "segmentIntersectingEdges: vertex < 0: should not happen"
                };
                let _ = write!(io.err, "{what}");
                continue;
            }
            mris.vertex_mut(vtn as usize).marked = value;
        }
        for &v in &defect.border {
            // a border vertex always has a number in the corrected surface
            if let Ok(vtn) = usize::try_from(vertex_trans[v as usize]) {
                mris.vertex_mut(vtn).marked = 0;
            }
        }
    };
    mark(mris, io, 1);
    {
        let marked = |mris: &Mris, vno: i32| mris.vertex(vno as usize).marked != 0;
        let (mut inside, mut rest): (Vec<Es>, Vec<Es>) = (Vec::new(), Vec::new());
        for e in es.iter() {
            if marked(mris, e.vno1) && marked(mris, e.vno2) {
                inside.push(e.clone());
            } else {
                rest.push(e.clone());
            }
        }
        for (d, s) in es.iter_mut().zip(inside.into_iter().chain(rest)) {
            *d = s;
        }
    }
    mark(mris, io, 0);
    let mut ep: EdgeLists = HashMap::new();
    for (n, e) in es.iter().enumerate() {
        for vno in [e.vno1, e.vno2] {
            let list = ep.entry(vno).or_default();
            if list.len() as i32 == 25 + i32::from(mris.topology(vno as usize).vnum) {
                g.notices.add(
                    &FS_1562,
                    format!(
                        "mris_fix_topology: more original edges at vertex {vno} than its list's room"
                    ),
                );
            }
            list.push(n as i32);
        }
    }
    for n in 0..nes {
        let e1 = Edge {
            vno1: es[n].vno1,
            vno2: es[n].vno2,
            ..Edge::default()
        };
        let mut x = Vec::new();
        for (m, other) in es.iter().enumerate() {
            if n == m {
                continue;
            }
            let e2 = Edge {
                vno1: other.vno1,
                vno2: other.vno2,
                ..Edge::default()
            };
            if edges_intersect(mris, &e1, &e2) != 0 {
                x.push(m as i32);
            }
        }
        es[n].xedges = x;
    }
    let mut seg = Segmentation {
        segments: vec![Segment::with_room(MAX_SEGMENT_EDGES); MAX_SEGMENTS],
        nsegments: 0,
    };
    for n in 0..nes {
        segment_edge(g, &mut seg, es, &ep, n as i32);
    }
    let mut order: Vec<usize> = (0..seg.segments.len())
        .filter(|&n| !seg.segments[n].edges.is_empty())
        .collect();
    let mut sizes: Vec<i32> = order.iter().map(|&n| seg.segments[n].nedges()).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for n in 0..sizes.len().saturating_sub(1) {
            if sizes[n] < sizes[n + 1] {
                sizes.swap(n, n + 1);
                order.swap(n, n + 1);
                changed = true;
            }
        }
    }
    let nsegments = order.len();
    let mut new_seg = Segmentation {
        segments: Vec::with_capacity(nsegments),
        nsegments: nsegments as i32,
    };
    for (n, &o) in order.iter().enumerate() {
        let s = std::mem::take(&mut seg.segments[o]);
        for &m in &s.edges {
            es[m as usize].segment = n as i32;
        }
        new_seg.segments.push(s);
    }
    let mut seg = new_seg;
    let mut ndiscarded = 0;
    for n in 3..seg.segments.len() {
        if seg.segments[n].nedges() <= 0 {
            continue;
        }
        if n >= 10 || seg.segments[n].nedges() < 5 {
            for &m in &seg.segments[n].edges {
                es[m as usize].segment = -1;
            }
            seg.segments[n].edges.clear();
            seg.segments[n].xedges.clear();
            seg.nsegments -= 1;
            ndiscarded += 1;
        }
    }
    let verbose = g.gdiag & DIAG_VERBOSE != 0;
    if verbose {
        let _ = writeln!(
            io.err,
            "Edge Clustering: {} segments were found ({ndiscarded} were discarded )",
            seg.nsegments
        );
    }
    let mut changed = true;
    while changed {
        changed = false;
        for n in 0..nes {
            if es[n].segment >= 0 {
                continue;
            }
            let mut nbh = -1i32;
            let mut nbh_size = -1i32;
            for vno in [es[n].vno1, es[n].vno2] {
                for &m in ep.get(&vno).map(Vec::as_slice).unwrap_or(&[]) {
                    let s = es[m as usize].segment;
                    if s < 0 {
                        continue;
                    }
                    let size = seg.segments[s as usize].nedges();
                    if nbh_size == -1 || size < nbh_size {
                        nbh = s;
                        nbh_size = size;
                    }
                }
            }
            if nbh >= 0 {
                changed = true;
                es[n].segment = nbh;
                let s = &mut seg.segments[nbh as usize];
                if s.nedges() == s.max_edges {
                    s.max_edges += 10;
                }
                s.edges.push(n as i32);
            }
        }
    }
    if verbose {
        for (n, s) in seg.segments.iter().enumerate() {
            if !s.edges.is_empty() {
                let _ = writeln!(
                    io.err,
                    "                 cluster {n} has {} edges",
                    s.nedges()
                );
            }
        }
    }
    for e in es.iter_mut() {
        e.xedges = Vec::new();
    }
    Some(seg)
}

/// `generateOrdering(dp, segmentation, i)`: nothing for the first patch; without a segmentation
/// the patch mutated ([`mutate_defect_patch`], `MUTATION_PCT_INIT`). Otherwise the edges of the
/// `(i mod nsegments + 1)`-th cluster in use first, then the other clusters in a random order (11
/// rounds of swapping each cluster's place with the one at `nint(randomNumber(0, nsegments -
/// 1))`), then the patch's remaining edges in its order; and the result mutated unless the last
/// random place drawn equals `i + 1` (FreeSurfer reuses the variable).
pub fn generate_ordering(
    g: &mut Globals,
    io: &mut Io,
    dp: &mut DefectPatch,
    etable: &EdgeTable,
    seg: Option<&Segmentation>,
    es: &[Es],
    i: i32,
) -> Result<(), Fatal> {
    if i == 0 {
        return Ok(());
    }
    let Some(seg) = seg else {
        return mutate_defect_patch(g, io, dp, etable, MUTATION_PCT_INIT);
    };
    let nseg = seg.nsegments;
    let mut seg_order: Vec<i32> = (0..nseg).collect();
    // at least one cluster when there are edges (FreeSurfer divides by the count)
    let mut r = i.checked_rem(nseg).unwrap_or(0) + 1;
    let mut n = 0usize;
    while n < seg.max_segments() {
        if !seg.segments[n].edges.is_empty() {
            r -= 1;
        }
        if r == 0 {
            break;
        }
        n += 1;
    }
    let nedges = dp.ordering.len();
    let mut counter = vec![false; nedges];
    let mut ordering: Vec<i32> = Vec::with_capacity(nedges);
    for &m in &seg.segments[n].edges {
        let val = es[m as usize].n;
        ordering.push(val);
        counter[val as usize] = true;
    }
    for _ in 0..11 {
        for n in 0..nseg as usize {
            // `fflush(stdout)` before each draw
            let _ = io.out.flush();
            let x = random_number(g, io.env, io.out, io.err, 0.0, f64::from(nseg) - 1.0)?;
            r = nint(g, x);
            seg_order.swap(n, r as usize);
        }
    }
    for &s in &seg_order {
        for &m in &seg.segments[s as usize].edges {
            let val = es[m as usize].n;
            if counter[val as usize] {
                continue;
            }
            ordering.push(val);
            counter[val as usize] = true;
        }
    }
    for &val in &dp.ordering {
        if !counter[val as usize] {
            counter[val as usize] = true;
            ordering.push(val);
        }
    }
    dp.ordering = ordering;
    if r != i + 1 {
        mutate_defect_patch(g, io, dp, etable, MUTATION_PCT_INIT)?;
    }
    Ok(())
}
