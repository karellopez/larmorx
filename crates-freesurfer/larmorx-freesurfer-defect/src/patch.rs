// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The genetic search's patches (`utils/mrisurf_defect.h` 35-71: `EDGE_TABLE`, `DEFECT_PATCH`;
//! `utils/mrisurf_defect.cpp` 146-156 `RANDOM_PATCH`, 404-421 its constants, 11617-11850:
//! `mrisCrossoverDefectPatches`, `mrisMutateDefectPatch`, `mrisCopyDefectPatch`,
//! `defectPatchRank`; 12260-12319 the table of crossing edges).
//!
//! A patch is an order of the defect's candidate edges: the retessellation adds them in that order
//! where they cross nothing added before. The defect, its edge table and its volumes, which
//! FreeSurfer's patches point to, are passed beside the patches here.

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::random::random_number;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::edges::edges_intersect;
use larmorx_freesurfer_surf::mris::Mris;

use crate::stats::cvtt64;
use crate::types::{Edge, Tp};

/// `USE_SOME_VERTICES`.
pub const USE_SOME_VERTICES: i32 = 0;
/// `USE_ALL_VERTICES`.
pub const USE_ALL_VERTICES: i32 = 1;
/// `MAX_PATCHES`: the room of the search's two generations.
pub const MAX_PATCHES: usize = 1000;
/// `SELECTION_PCT`.
pub const SELECTION_PCT: f64 = 0.50;
/// `ELITISM_PCT`.
pub const ELITISM_PCT: f64 = 0.10;
/// `MUTATION_PCT`.
pub const MUTATION_PCT: f64 = 0.1;
/// `MUTATION_PCT_INIT` (`MUTATION_PCT * 1.0`).
pub const MUTATION_PCT_INIT: f64 = MUTATION_PCT * 1.0;
/// `REPLACEMENT_PCT`.
pub const REPLACEMENT_PCT: f64 = 0.1;
/// `MAX_EDGES`: the crossing edges kept per edge; the edges a mutation may move.
pub const MAX_EDGES: i32 = 1000;
/// `ET_OVERLAP_LIST_INCOMPLETE`.
pub const ET_OVERLAP_LIST_INCOMPLETE: u8 = 0x0001;

/// `EDGE_TABLE`: the defect's candidate edges (sorted) and, with `use_overlap`, each edge's
/// crossing edges (at most `MAX_EDGES`; `flags` says when there were more).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EdgeTable {
    pub edges: Vec<Edge>,
    pub overlapping_edges: Vec<Vec<i32>>,
    pub noverlap: Vec<i32>,
    pub flags: Vec<u8>,
    pub use_overlap: i32,
}

impl EdgeTable {
    /// `nedges`.
    pub fn nedges(&self) -> i32 {
        self.edges.len() as i32
    }
}

/// The edge table of `mrisComputeOptimalRetessellation_wkr` (lines 12258-12319): a copy of the
/// candidate edges and, with `use_overlap`, each edge's crossing edges (`edgesIntersect` on the
/// corrected surface's canonical positions, in the table's order, at most `MAX_EDGES` kept: the
/// search stops at the 1,001st and flags the list incomplete); with more than 50,000 edges `<i>
/// of <n> edges processed` on standard error every 25,000.
pub fn build_edge_table(
    io: &mut Io,
    mris_corrected: &Mris,
    et: &[Edge],
    use_overlap: i32,
) -> EdgeTable {
    let nedges = et.len();
    let mut t = EdgeTable {
        edges: et.to_vec(),
        use_overlap,
        ..EdgeTable::default()
    };
    if use_overlap == 0 {
        return t;
    }
    t.overlapping_edges = vec![Vec::new(); nedges];
    t.noverlap = vec![0; nedges];
    t.flags = vec![0; nedges];
    for i in 0..nedges {
        if nedges > 50000 && i % 25000 == 0 {
            let _ = writeln!(io.err, "{i} of {nedges} edges processed");
        }
        let mut overlap: Vec<i32> = Vec::new();
        for (j, e) in et.iter().enumerate() {
            if j == i {
                continue;
            }
            if edges_intersect(mris_corrected, &et[i], e) != 0 {
                overlap.push(j as i32);
            }
            if overlap.len() as i32 > MAX_EDGES {
                break;
            }
        }
        if !overlap.is_empty() {
            if overlap.len() as i32 > MAX_EDGES {
                t.noverlap[i] = MAX_EDGES;
                t.flags[i] |= ET_OVERLAP_LIST_INCOMPLETE;
                overlap.truncate(MAX_EDGES as usize);
            } else {
                t.noverlap[i] = overlap.len() as i32;
            }
            t.overlapping_edges[i] = overlap;
        }
    }
    t
}

/// `DEFECT_PATCH`: an order of the edge table's edges, its fitness and rank, the patch it makes
/// (`tp`) and its retessellation mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefectPatch {
    pub fitness: f64,
    pub ordering: Vec<i32>,
    pub rank: i32,
    pub tp: Tp,
    pub retessellation_mode: i32,
}

impl DefectPatch {
    /// A patch of `nedges` edges in the table's order.
    pub fn identity(nedges: usize, retessellation_mode: i32) -> DefectPatch {
        DefectPatch {
            ordering: (0..nedges as i32).collect(),
            retessellation_mode,
            ..DefectPatch::default()
        }
    }

    /// `nedges`.
    pub fn nedges(&self) -> i32 {
        self.ordering.len() as i32
    }
}

/// `RANDOM_PATCH` (`RP`): the best order and fitness found, the defect vertices' states with it,
/// and per vertex its use count and fitness over the past patches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RandomPatch {
    pub best_ordering: Vec<i32>,
    pub best_fitness: f32,
    pub status: Vec<i8>,
    pub nused: Vec<i32>,
    pub vertex_fitness: Vec<f32>,
}

/// `NUM_TO_ADD_FROM_ONE_PARENT`.
pub const NUM_TO_ADD_FROM_ONE_PARENT: i32 = 1;

/// `(int)randomNumber(0.0, hi)`: the draw truncated toward zero.
pub(crate) fn draw_index(g: &mut Globals, io: &mut Io, hi: f64) -> Result<usize, Fatal> {
    let x = random_number(g, io.env, io.out, io.err, 0.0, hi)?;
    Ok(cvtt64(x).max(0) as usize)
}

/// `mrisMutateDefectPatch(dp, etable, pmutation)`: for each place of the order, a draw
/// (`randomNumber(0, 1)`); below `pmutation` the edge there swapped with another: with crossing
/// lists, one of the edges it crosses (`(int)randomNumber(0, noverlap - 0.0001)`, found in the
/// order through its place, which the swap keeps current), or any place (`(int)randomNumber(0,
/// nedges - 0.1)`) when its list is incomplete; without them any place. (`NTRY` is 0: the search
/// for an edge of the original tessellation never runs.)
pub fn mutate_defect_patch(
    g: &mut Globals,
    io: &mut Io,
    dp: &mut DefectPatch,
    etable: &EdgeTable,
    pmutation: f64,
) -> Result<(), Fatal> {
    let nedges = dp.ordering.len();
    let mut dp_indices = vec![0i32; nedges];
    for (i, &o) in dp.ordering.iter().enumerate() {
        dp_indices[o as usize] = i as i32;
    }
    let any = f64::from(nedges as i32) - 0.1;
    for i in 0..nedges {
        let p = random_number(g, io.env, io.out, io.err, 0.0, 1.0)?;
        let eti = dp.ordering[i] as usize;
        if p >= pmutation {
            continue;
        }
        if etable.use_overlap != 0 && etable.noverlap[eti] > 0 {
            if etable.flags[eti] & ET_OVERLAP_LIST_INCOMPLETE != 0 {
                let j = draw_index(g, io, any)?;
                dp.ordering.swap(i, j);
            } else {
                let k = draw_index(g, io, f64::from(etable.noverlap[eti]) - 0.0001)?;
                let etj = etable.overlapping_edges[eti][k];
                let j = dp_indices[etj as usize] as usize;
                dp.ordering.swap(i, j);
                dp_indices[dp.ordering[i] as usize] = i as i32;
                dp_indices[dp.ordering[j] as usize] = j as i32;
            }
        } else {
            let j = draw_index(g, io, any)?;
            dp.ordering.swap(i, j);
        }
    }
    Ok(())
}

/// `mrisCrossoverDefectPatches(dp1, dp2, dp_dst, etable)`: a draw (`randomNumber(0, 1)`) picks the
/// first parent (below 0.5 `dp1`); then each place of the child takes the next edge not yet taken
/// from the current parent, which changes after every `NUM_TO_ADD_FROM_ONE_PARENT` (1) further edge
/// (to `dp2` while it has edges left after `dp1`, else to `dp1`); a parent with no edge left makes
/// the place be filled again. An edge outside the table (none in a permutation) would become 0, and
/// an edge never taken would go to the first empty place.
pub fn crossover_defect_patches(
    g: &mut Globals,
    io: &mut Io,
    dp1: &DefectPatch,
    dp2: &DefectPatch,
    dst: &mut DefectPatch,
) -> Result<(), Fatal> {
    let n1 = dp1.ordering.len();
    let n2 = dp2.ordering.len();
    let nd = dst.ordering.len();
    let mut added = vec![0u8; n1];
    let p = random_number(g, io.env, io.out, io.err, 0.0, 1.0)?;
    let mut from1 = p < 0.5;
    let (mut nadded, mut isrc, mut i1, mut i2) = (0i32, 0usize, 0usize, 0usize);
    let mut i = 0usize;
    while i < nd {
        if nadded >= NUM_TO_ADD_FROM_ONE_PARENT {
            nadded = 0;
            if (from1 && i2 < n2) || i1 >= n1 {
                from1 = false;
                isrc = i2;
            } else if i1 < n1 {
                from1 = true;
                isrc = i1;
            }
        } else {
            nadded += 1;
            isrc = if from1 { i1 } else { i2 };
        }
        let src = if from1 { dp1 } else { dp2 };
        let ns = src.ordering.len();
        if isrc >= ns {
            continue;
        }
        while added[src.ordering[isrc] as usize] != 0 {
            isrc += 1;
            if isrc >= ns {
                break;
            }
        }
        if isrc >= ns {
            continue;
        }
        if from1 {
            i1 = isrc + 1;
        } else {
            i2 = isrc + 1;
        }
        dst.ordering[i] = src.ordering[isrc];
        added[src.ordering[isrc] as usize] = 1;
        i += 1;
    }
    // the edge numbers and `added` are both indexed by place here, as FreeSurfer's loop does
    #[allow(clippy::needless_range_loop)]
    for i in 0..nd {
        let o = dst.ordering[i];
        if o >= nd as i32 || o < 0 {
            dst.ordering[i] = 0;
        }
        if added[i] == 0
            && let Some(j) = dst.ordering.iter().position(|&o| o < 0)
        {
            dst.ordering[j] = i as i32;
            added[i] = 1;
        }
    }
    Ok(())
}

/// `mrisCopyDefectPatch(dp_src, dp_dst)`: the fitness, rank, mode and order.
pub fn copy_defect_patch(src: &DefectPatch, dst: &mut DefectPatch) {
    dst.fitness = src.fitness;
    dst.rank = src.rank;
    dst.retessellation_mode = src.retessellation_mode;
    dst.ordering.clone_from(&src.ordering);
}

/// `defectPatchRank(dps, index, npatches)`: how many of the patches are fitter than patch
/// `index` (`FEQUAL` fitnesses, closer than `FLT_EPSILON`: the earlier patch counts as fitter).
pub fn defect_patch_rank(dps: &[DefectPatch], index: usize, npatches: usize) -> i32 {
    let mut rank = 0;
    let fi = dps[index].fitness;
    for (i, d) in dps.iter().enumerate().take(npatches) {
        if i == index {
            continue;
        }
        if (d.fitness - fi).abs() < f64::from(f32::EPSILON) {
            if index > i {
                rank += 1;
            }
        } else if d.fitness > fi {
            rank += 1;
        }
    }
    rank
}
