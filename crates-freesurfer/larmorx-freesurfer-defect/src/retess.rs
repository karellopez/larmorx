// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A patch's retessellation (`utils/mrisurf_defect.cpp`): the edges it adds in its order where
//! they cross nothing already there (`retessellateDefect_wkr` 7038-7393; the crossing tests
//! `intersectDefectEdges` 14191-14608 with its shared context 3253-3312 and the `GreatArcSet`
//! callback 14094-14188, `intersectDefectConvexHullEdges` 14610-14653), then its faces
//! (`detectDefectFaces` 6472-6558), its Euler number (`computePatchEulerNumber` 6562-6589) and the
//! faces turned outward (`orientDefectFaces` 6591-6650).
//!
//! The retessellation mode of every recorded call is `USE_ALL_VERTICES`; the other mode
//! (`-retessellation_mode`, `USE_SOME_VERTICES`) adds its edges through
//! [`crate::somevertices::possibly_add_edges_and_faces`] and takes the faces it made back at the
//! end.

use larmorx_core::cfmt;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add, mul, sub};
use larmorx_freesurfer_deform::addface::add_face;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::edges::edges_intersect;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::can_attach_face_to_vertices;
use larmorx_freesurfer_surf::props4::contains_another_vertex_on_sphere;
use larmorx_freesurfer_surf::props8::is_face;
use larmorx_freesurfer_surf::topology::vertex_neighbor;

use crate::dvs::Dvs;
use crate::greatarc::GreatArcSet;
use crate::patch::{DefectPatch, ET_OVERLAP_LIST_INCOMPLETE, EdgeTable, USE_SOME_VERTICES};
use crate::tessellate::{
    USED_IN_NEW_TESSELLATION, USED_IN_ORIGINAL_TESSELLATION, USED_IN_TESSELLATION,
};
use crate::types::{DISCARD_VERTEX, Defect, Edge};

/// `NOT_USED`.
pub const NOT_USED: i16 = 0;
/// `USED_IN_BOTH_TESSELLATION`.
pub const USED_IN_BOTH_TESSELLATION: i16 = 4;
/// `USED_IN_NEW_TEMPORARY_TESSELLATION`.
pub const USED_IN_NEW_TEMPORARY_TESSELLATION: i16 = 5;
/// `USED_IN_BOTH_TEMPORARY_TESSELLATION`.
pub const USED_IN_BOTH_TEMPORARY_TESSELLATION: i16 = 6;
/// `INSIDE_VERTEX`.
pub const INSIDE_VERTEX: i16 = 1;
/// `TRIANGLE_VERTEX` (= `BORDER_VERTEX`).
pub const TRIANGLE_VERTEX: i16 = 3;
/// `BORDER_VERTEX`.
pub const BORDER_VERTEX: i16 = TRIANGLE_VERTEX;
/// `DISCARDED_VERTEX`.
pub const DISCARDED_VERTEX: i16 = 4;
/// `USED_VERTEX`.
pub const USED_VERTEX: i16 = 5;
/// `USE_OVERLAP`.
pub const USE_OVERLAP: i32 = 1;

/// The crossing tests' run-long state: the environment switches read at the first test
/// (`FREESURFER_intersectDefectEdges_old`, `_new`, `_stats`) and whether the `GreatArcSet`'s
/// large-defect remark was printed.
#[derive(Clone, Debug)]
pub struct IntersectStatics {
    pub env: Option<(bool, bool, bool)>,
    pub curiosity_shown: bool,
    /// The statistics' counters (`FREESURFER_intersectDefectEdges_stats`, or both ways): the tests
    /// counted and the next one shown (`stats_count`, `stats_limit`), the one-by-one way's edges
    /// tried, and the arc set's: sets made, revised and reused, vertices and arcs added, arcs in
    /// the set at its last making (`stats_numberOfGreatArcs`), their sum over the tests
    /// (`stats_possible`) and the arcs tried until the first crossing.
    pub stats: [i64; 2],
    pub old_tried: i64,
    pub made: i64,
    pub revised: i64,
    pub reused: i64,
    pub added_vertexs: i64,
    pub added_arcs: i64,
    pub number_of_great_arcs: i64,
    pub possible: i64,
    pub tried: i64,
}

impl Default for IntersectStatics {
    fn default() -> Self {
        IntersectStatics {
            env: None,
            curiosity_shown: false,
            stats: [0, 1],
            old_tried: 0,
            made: 0,
            revised: 0,
            reused: 0,
            added_vertexs: 0,
            added_arcs: 0,
            number_of_great_arcs: 0,
            possible: 0,
            tried: 0,
        }
    }
}

impl IntersectStatics {
    /// The next test shown: `stats_limit` doubled below 20,000, else 20,000 more.
    fn bump(&mut self) {
        let l = &mut self.stats[1];
        if *l < 20000 {
            *l *= 2;
        } else {
            *l += 20000;
        }
    }
}

/// `(float)a / (float)b` as the official build divides (`divss`: 0 / 0 is the negative default
/// NaN), widened for `%g`.
fn fdiv(a: i64, b: i64) -> f64 {
    let (x, y) = (a as f32, b as f32);
    if x == 0.0 && y == 0.0 {
        // the default NaN, negative (`-nan`), widened as `cvtss2sd` widens it
        return f64::from_bits(0xfff8_0000_0000_0000);
    }
    f64::from(x / y)
}

fn defect_cpp() -> String {
    format!(
        "{}/utils/mrisurf_defect.cpp",
        larmorx_freesurfer_core::diag::BUILD_ROOT
    )
}

/// `IntersectDefectEdgesContext`: the arcs entered so far (vertex, neighbour place), the arc
/// set, whether an added edge made it stale, and per vertex the neighbour places entered.
#[derive(Clone, Debug, Default)]
pub struct IdeContext {
    entries: Vec<(i32, i32)>,
    gas: Option<GreatArcSet>,
    obsoleted: bool,
    highest_seen: Vec<i32>,
}

impl IdeContext {
    /// `initIntersectDefectEdgesContext(ctx, mris)`.
    pub fn new(mris: &Mris) -> IdeContext {
        IdeContext {
            highest_seen: vec![0; usize::try_from(mris.nvertices).unwrap_or(0)],
            ..IdeContext::default()
        }
    }

    /// `obsoleteIntersectDefectEdgesContext(ctx)`.
    pub fn obsolete(&mut self) {
        self.obsoleted = true;
    }
}

/// The defect's vertices then its convex hull, by their numbers in the corrected surface.
fn defect_and_hull(defect: &Defect, vertex_trans: &[i32]) -> impl Iterator<Item = i32> {
    defect
        .vertices
        .iter()
        .chain(defect.chull.iter())
        .map(|&v| vertex_trans[v as usize])
        .collect::<Vec<_>>()
        .into_iter()
}

/// The `n`th neighbour of `vno`.
fn nbr(mris: &Mris, vno: i32, n: usize) -> i32 {
    mris.topology(vno as usize).v.as_deref().unwrap_or(&[])[n]
}

/// `isHit(mris, vno, defect, e, n)`: whether the edge from `vno` to its `n`th neighbour crosses
/// `e` (`edgesIntersect`); never for an edge that shares a vertex with `e`, a neighbour place no
/// longer in use, or (with the defect's optimal mapping) a neighbour whose `fixedval` is 0.
fn is_hit(mris: &Mris, vno: i32, defect: &Defect, e: &Edge, n: i32) -> bool {
    if vno == e.vno1 || vno == e.vno2 || vno < 0 {
        return false;
    }
    if n >= i32::from(mris.topology(vno as usize).vnum) {
        return false;
    }
    let v2 = nbr(mris, vno, n as usize);
    if v2 == e.vno1 || v2 == e.vno2 {
        return false;
    }
    if defect.optimal_mapping != 0 && mris.vertex(v2 as usize).fixedval == 0 {
        return false;
    }
    let edge2 = Edge {
        vno1: vno,
        vno2: v2,
        ..Edge::default()
    };
    edges_intersect(mris, e, &edge2) != 0
}

/// `intersectDefectEdges`' test of one edge after another: for each defect and convex-hull vertex
/// (on the corrected surface; one with no place there, or an end of `e`, skipped) and each of its
/// neighbours in turn (an end of `e` skipped; with the defect's optimal mapping one whose
/// `fixedval` is 0 too), the first edge `e` crosses (`edgesIntersect`); the edges tried counted in
/// `tried` (`stats_tried`).
fn old_way_counted(
    mris: &Mris,
    defect: &Defect,
    e: &Edge,
    vertex_trans: &[i32],
    tried: &mut i64,
) -> Option<(i32, i32)> {
    for vno in defect_and_hull(defect, vertex_trans) {
        if vno == e.vno1 || vno == e.vno2 || vno < 0 {
            continue;
        }
        let vnum = usize::try_from(mris.topology(vno as usize).vnum).unwrap_or(0);
        for n in 0..vnum {
            let v2 = nbr(mris, vno, n);
            if v2 == e.vno1 || v2 == e.vno2 {
                continue;
            }
            if defect.optimal_mapping != 0 && mris.vertex(v2 as usize).fixedval == 0 {
                continue;
            }
            *tried += 1;
            let edge2 = Edge {
                vno1: vno,
                vno2: v2,
                ..Edge::default()
            };
            if edges_intersect(mris, e, &edge2) != 0 {
                return Some((vno, v2));
            }
        }
    }
    None
}

/// `intersectDefectEdges(mris, defect, e, NULL, vertex_trans, NULL, NULL)` (no context: the
/// greedy retessellation): the environment read at the first test as with a context, then always
/// the edges one by one ([`old_way_counted`]), with the statistics' lines when asked; whether `e` crosses
/// one.
pub fn intersect_defect_edges_old(
    g: &mut Globals,
    io: &mut Io,
    st: &mut IntersectStatics,
    mris: &Mris,
    defect: &Defect,
    e: &Edge,
    vertex_trans: &[i32],
) -> Result<bool, Fatal> {
    Ok(intersect(g, io, st, mris, defect, e, None, vertex_trans)?.is_some())
}

/// `intersectDefectEdges(mris, defect, e, ctx, vertex_trans, &v1, &v2)`: the edge of a defect or
/// convex-hull vertex that `e` crosses, if any. The first test reads the environment: with
/// `FREESURFER_intersectDefectEdges_old` alone the edges are tested one by one (each vertex's in
/// order, the first crossing returned); otherwise the context's `GreatArcSet` (made at the first
/// test, given the arcs of new neighbour places after each added edge) proposes the edges that
/// may cross and the first that does is returned. With both (`_old` and `_new`) the one-by-one
/// answer is checked against the arc set's (FS-1577 when they disagree); with
/// `FREESURFER_intersectDefectEdges_stats` (or both ways) every test is counted and at the 1st,
/// 2nd, 4th, ... (then every 20,000th) the counts are printed on standard error, each line
/// starting with FreeSurfer's source file and line.
#[allow(clippy::too_many_arguments)]
pub fn intersect_defect_edges(
    g: &mut Globals,
    io: &mut Io,
    st: &mut IntersectStatics,
    mris: &Mris,
    defect: &Defect,
    e: &Edge,
    ctx: &mut IdeContext,
    vertex_trans: &[i32],
) -> Result<Option<(i32, i32)>, Fatal> {
    intersect(g, io, st, mris, defect, e, Some(ctx), vertex_trans)
}

/// FS-1577: the two ways disagree (both asked): FreeSurfer's message, then its deliberate crash
/// (`*(int*)(-1) = 0`, status 139) with `reproduce`; by default the one-by-one way's answer.
fn disagree(g: &mut Globals, io: &mut Io, line: &str) -> Result<(), Fatal> {
    let _ = writeln!(io.err, "{line}");
    g.notices.add(
        &larmorx_core::defects::FS_1577,
        "intersectDefectEdges: the two ways disagree; FreeSurfer crashes on purpose",
    );
    if g.notices.reproduce() {
        return Err(Fatal::Exit(139));
    }
    Ok(())
}

/// The body of [`intersect_defect_edges`] and [`intersect_defect_edges_old`] (`ctx` `None`).
#[allow(clippy::too_many_arguments)]
fn intersect(
    g: &mut Globals,
    io: &mut Io,
    st: &mut IntersectStatics,
    mris: &Mris,
    defect: &Defect,
    e: &Edge,
    ctx: Option<&mut IdeContext>,
    vertex_trans: &[i32],
) -> Result<Option<(i32, i32)>, Fatal> {
    let (old, new, stats) = *st.env.get_or_insert_with(|| {
        (
            io.env.get("FREESURFER_intersectDefectEdges_old").is_some(),
            io.env.get("FREESURFER_intersectDefectEdges_new").is_some(),
            io.env
                .get("FREESURFER_intersectDefectEdges_stats")
                .is_some(),
        )
    });
    let mut do_old = old;
    let mut do_new = new || !old;
    if ctx.is_none() {
        do_new = false;
        do_old = true;
    }
    let mut show = stats || (do_old && do_new);
    if show {
        st.stats[0] += 1;
        if st.stats[0] < st.stats[1] {
            show = false;
        } else {
            st.bump();
        }
    }
    let file = defect_cpp();
    let mut result = None;
    let mut first_hit = (-1, -1);
    if do_old {
        result = old_way_counted(mris, defect, e, vertex_trans, &mut st.old_tried);
        if let Some((a, b)) = result {
            first_hit = (a.min(b), a.max(b));
            if st.stats[0] == 48 {
                let _ = writeln!(
                    io.err,
                    "{file}:14303 stats_count:{} old found edge vno:{} .. vno:{}",
                    st.stats[0], first_hit.0, first_hit.1
                );
            }
        }
        if show {
            st.bump();
            let _ = writeln!(
                io.err,
                "{file}:14317 avg_tried:{}, stats_count:{}",
                cfmt::g(fdiv(st.old_tried, st.stats[0]), 6),
                st.stats[0]
            );
        }
    }
    let Some(ctx) = ctx.filter(|_| do_new) else {
        return Ok(result);
    };
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    if ctx.highest_seen.len() < nv {
        st.added_vertexs += (nv - ctx.highest_seen.len()) as i64;
        ctx.highest_seen.resize(nv, 0);
    }
    if ctx.gas.is_some() && !ctx.obsoleted {
        st.reused += 1;
    } else {
        if !ctx.obsoleted {
            st.made += 1;
            ctx.gas = Some(GreatArcSet::default());
        } else {
            st.revised += 1;
            ctx.obsoleted = false;
        }
        if ctx.gas.is_none() {
            // FS-1576: FreeSurfer revises a set it never made (`-edge_table`: an edge added in
            // this pass, tested by the convex hull's edges, made the context stale before the
            // first test of an edge whose overlap list is incomplete): a null pointer
            g.notices.add(
                &larmorx_core::defects::FS_1576,
                "intersectDefectEdges: the arc set revised before it was ever made (a null pointer); larmorx makes it",
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(139));
            }
            ctx.gas = Some(GreatArcSet::default());
        }
        let gas = ctx.gas.as_mut().expect("the arc set");
        st.number_of_great_arcs = 0;
        for vno in defect_and_hull(defect, vertex_trans) {
            if vno < 0 {
                continue;
            }
            let vnum = i32::from(mris.topology(vno as usize).vnum);
            st.number_of_great_arcs += i64::from(vnum);
            let seen = ctx.highest_seen[vno as usize];
            for n in seen.max(0)..vnum {
                let index = ctx.entries.len() as i32;
                ctx.entries.push((vno, n));
                gas.insert(index, vno, nbr(mris, vno, n as usize));
            }
            if seen < vnum {
                if seen != 0 {
                    st.added_arcs += i64::from(vnum - seen);
                }
                ctx.highest_seen[vno as usize] = vnum;
            }
        }
    }
    let ev = mris.vertex(e.vno1 as usize);
    let p0 = [ev.cx, ev.cy, ev.cz];
    let ev2 = mris.vertex(e.vno2 as usize);
    let p1 = [ev2.cx, ev2.cy, ev2.cz];
    let entries = &ctx.entries;
    // FS-1574: the callback reads the entry's neighbour (`vt->v[n]`) after its test, for every
    // entry; a vertex `removeVertex` emptied (`-variable 1`) has no list (a null pointer)
    let mut emptied: Option<(i32, i32)> = None;
    // the calls until the first crossing (`tried`) and, with both ways, an arc of the first
    // crossing the one-by-one way found that is now found not to cross
    let mut tried = 0i64;
    let mut first_miss = false;
    let mut hit = |key: i32| {
        let (vno, n) = entries[key as usize];
        tried += 1;
        let h = is_hit(mris, vno, defect, e, n);
        match mris.topology(vno as usize).v.as_deref() {
            None => {
                if emptied.is_none() {
                    emptied = Some((vno, n));
                }
            }
            Some(list) => {
                if let Some(&w) = list.get(n as usize)
                    && (vno.min(w), vno.max(w)) == first_hit
                    && !h
                {
                    first_miss = true;
                }
            }
        }
        h
    };
    let gas = ctx.gas.as_mut().expect("the arc set");
    let found = gas.possibly_intersecting(
        g,
        io,
        &mut st.curiosity_shown,
        mris,
        (e.vno1, e.vno2),
        p0,
        p1,
        &mut hit,
    )?;
    if let Some((vno, n)) = emptied {
        g.notices.add(
            &larmorx_core::defects::FS_1574,
            format!(
                "intersectDefectEdges: the arc of vertex {vno}'s place {n}, a vertex with no neighbour list (removed), read through a null pointer"
            ),
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(139));
        }
    }
    if first_miss {
        disagree(
            g,
            io,
            "callback passed the is_old_firstHit, now it is not hitting",
        )?;
    }
    st.possible += st.number_of_great_arcs;
    st.tried += tried;
    match found {
        Some(key) => {
            if do_old && result.is_none() {
                disagree(
                    g,
                    io,
                    &format!(
                        "{file}:14564 old stats_count:{} didn't find, new did",
                        st.stats[0]
                    ),
                )?;
            } else {
                let (vno, n) = ctx.entries[key as usize];
                result = Some((vno, nbr(mris, vno, n as usize)));
            }
        }
        None => {
            if do_old && result.is_some() {
                disagree(
                    g,
                    io,
                    &format!(
                        "{file}:14574 stats_count:{} old found vno0:{} vno1:{}, new did not during ",
                        st.stats[0], first_hit.0, first_hit.1
                    ),
                )?;
            }
        }
    }
    if show {
        st.bump();
        let revised = st.revised;
        let _ = writeln!(
            io.err,
            "{file}:14594 made:{} revised:{} reused:{} addedVertexs:{}, addedArcs:{} movedArcs:{} movedArcs/revision:{}  unmovedArcs/revision:{}  avg_possible:{}  avg_tried:{}  stats_count:{}",
            st.made,
            st.revised,
            st.reused,
            cfmt::g(f64::from(st.added_vertexs as f32), 6),
            cfmt::g(f64::from(st.added_arcs as f32), 6),
            cfmt::g(0.0, 6),
            cfmt::g(fdiv(0, revised), 6),
            cfmt::g(fdiv(0, revised), 6),
            cfmt::g(fdiv(st.possible, st.stats[0]), 6),
            cfmt::g(fdiv(st.tried, st.stats[0]), 6),
            st.stats[0]
        );
    }
    Ok(result)
}

/// `intersectDefectConvexHullEdges(mris, defect, e, ...)`: as the one-by-one test of
/// [`intersect_defect_edges`] over the convex hull's vertices past its first `nborder` (FreeSurfer's
/// loop bounds) only.
pub fn intersect_defect_convex_hull_edges(
    mris: &Mris,
    defect: &Defect,
    e: &Edge,
    vertex_trans: &[i32],
) -> Option<(i32, i32)> {
    for i in defect.nborder()..defect.nchull() {
        let vno = vertex_trans[defect.chull[i] as usize];
        if vno == e.vno1 || vno == e.vno2 || vno < 0 {
            continue;
        }
        let vnum = usize::try_from(mris.topology(vno as usize).vnum).unwrap_or(0);
        for n in 0..vnum {
            let v2 = nbr(mris, vno, n);
            if v2 == e.vno1 || v2 == e.vno2 {
                continue;
            }
            if defect.optimal_mapping != 0 && mris.vertex(v2 as usize).fixedval == 0 {
                continue;
            }
            let edge2 = Edge {
                vno1: vno,
                vno2: v2,
                ..Edge::default()
            };
            if edges_intersect(mris, e, &edge2) != 0 {
                return Some((vno, v2));
            }
        }
    }
    None
}

/// `INTERSECTION_TABLE`: whether an edge was refused (2: refused because of the edge `vno1`,
/// `vno2`; 1: settled) in this retessellation.
#[derive(Clone, Copy, Debug, Default)]
struct It {
    intersected: i32,
    vno1: i32,
    vno2: i32,
}

/// `retessellateDefect(mris, mris_corrected, dvs, dp)` in `USE_ALL_VERTICES` mode: the patch's
/// lists cleared; each kept defect vertex's `undefval` 1 when it has neighbours (else 0); kept
/// defect vertices marked inside, border vertices border. Passes while a pass changes something:
/// each candidate edge in the patch's order not refused, not in the tessellation already (except
/// as an original edge), whose ends are neither discarded nor ripped, tested for crossings (with
/// the overlap table, its pre-computed list first, then the convex hull's edges or, for an
/// incomplete list, all of [`intersect_defect_edges`]); a free edge is added (`mrisAddEdge`, both
/// ends then triangle vertices), counted, its use made temporary and its ends numbered in
/// `undefval` in the order they were first reached; a crossing refuses it. Then the uses settled
/// (a temporary edge stays only when both ends are triangle vertices) and the refusals kept (a
/// refusal by an edge with a discarded end is retried in another pass). The patch's edges are
/// the used ones in order; its vertices the kept defect vertices that some used edge reaches
/// (`ninside` of them) then the border; marks cleared; `ndiscarded` the kept vertices left out.
#[allow(clippy::too_many_arguments)]
pub fn retessellate_defect(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut IntersectStatics,
    mris_corrected: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    dp: &mut DefectPatch,
    etable: &mut EdgeTable,
    dvs: &Dvs,
) -> Result<(), Fatal> {
    dp.tp = Default::default();
    let mut counting = 0i32;
    for (n, &v) in defect.vertices.iter().enumerate() {
        if defect.status[n] == DISCARD_VERTEX {
            continue;
        }
        let vno = vertex_trans[v as usize] as usize;
        let has = mris_corrected.topology(vno).vnum != 0;
        let vx = mris_corrected.vertex_mut(vno);
        vx.undefval = 0;
        if has {
            vx.undefval = 1;
            counting = 1;
        }
    }
    let mut ndiscarded = 0i32;
    for (n, &v) in defect.vertices.iter().enumerate() {
        if defect.status[n] == DISCARD_VERTEX {
            ndiscarded += 1;
            continue;
        }
        mris_corrected
            .vertex_mut(vertex_trans[v as usize] as usize)
            .marked = INSIDE_VERTEX;
    }
    for &v in &defect.border {
        mris_corrected
            .vertex_mut(vertex_trans[v as usize] as usize)
            .marked = BORDER_VERTEX;
    }
    let nedges = dp.ordering.len();
    let mut it = vec![It::default(); nedges];
    let mut nadded = 0i32;
    let mut modified = true;
    let marked = |m: &Mris, vno: i32| m.vertex(vno as usize).marked;
    while modified {
        modified = false;
        let mut ctx = IdeContext::new(mris_corrected);
        for index in 0..nedges {
            let i = dp.ordering[index] as usize;
            if it[i].intersected != 0 {
                continue;
            }
            let e = etable.edges[i];
            if e.used != 0 && e.used != USED_IN_ORIGINAL_TESSELLATION {
                continue;
            }
            if marked(mris_corrected, e.vno1) == DISCARDED_VERTEX
                || marked(mris_corrected, e.vno2) == DISCARDED_VERTEX
            {
                continue;
            }
            if mris_corrected.vertex(e.vno1 as usize).ripflag != 0
                || mris_corrected.vertex(e.vno2 as usize).ripflag != 0
            {
                continue;
            }
            let mut use_all = true;
            if etable.use_overlap == USE_OVERLAP {
                let mut refused = None;
                for &j in &etable.overlapping_edges[i][..etable.noverlap[i] as usize] {
                    let o = etable.edges[j as usize];
                    if o.used != 0 && o.used != USED_IN_ORIGINAL_TESSELLATION {
                        refused = Some((o.vno1, o.vno2));
                        break;
                    }
                }
                if let Some((a, b)) = refused {
                    it[i] = It {
                        intersected: 2,
                        vno1: a,
                        vno2: b,
                    };
                    continue;
                }
                use_all = etable.flags[i] & ET_OVERLAP_LIST_INCOMPLETE != 0;
            }
            let crossing = if use_all {
                intersect_defect_edges(
                    g,
                    io,
                    st,
                    mris_corrected,
                    defect,
                    &e,
                    &mut ctx,
                    vertex_trans,
                )?
            } else {
                intersect_defect_convex_hull_edges(mris_corrected, defect, &e, vertex_trans)
            };
            match crossing {
                None => {
                    nadded += 1;
                    if !crate::somevertices::possibly_add_edges_and_faces(
                        g,
                        sg,
                        io,
                        mris_corrected,
                        e.vno1,
                        e.vno2,
                        dp.retessellation_mode,
                    )? {
                        continue;
                    }
                    ctx.obsolete();
                    etable.edges[i].used = if e.used != 0 {
                        USED_IN_BOTH_TEMPORARY_TESSELLATION
                    } else {
                        USED_IN_NEW_TEMPORARY_TESSELLATION
                    };
                    let (u1, u2) = (
                        mris_corrected.vertex(e.vno1 as usize).undefval,
                        mris_corrected.vertex(e.vno2 as usize).undefval,
                    );
                    if u1 == 0 || u2 == 0 {
                        counting += 1;
                        if u1 == 0 {
                            mris_corrected.vertex_mut(e.vno1 as usize).undefval = counting;
                        }
                        if u2 == 0 {
                            mris_corrected.vertex_mut(e.vno2 as usize).undefval = counting;
                        }
                    }
                }
                Some((a, b)) => {
                    it[i] = It {
                        intersected: 2,
                        vno1: a,
                        vno2: b,
                    };
                }
            }
        }
        for index in 0..nedges {
            let i = dp.ordering[index] as usize;
            let used = etable.edges[i].used;
            let (a, b) = (etable.edges[i].vno1, etable.edges[i].vno2);
            let both_triangle = marked(mris_corrected, a) == TRIANGLE_VERTEX
                && marked(mris_corrected, b) == TRIANGLE_VERTEX;
            if used == USED_IN_NEW_TEMPORARY_TESSELLATION {
                etable.edges[i].used = NOT_USED;
                if !both_triangle {
                    continue;
                }
                etable.edges[i].used = USED_IN_NEW_TESSELLATION;
            }
            if etable.edges[i].used == USED_IN_BOTH_TEMPORARY_TESSELLATION {
                etable.edges[i].used = USED_IN_ORIGINAL_TESSELLATION;
                if !both_triangle {
                    continue;
                }
                etable.edges[i].used = USED_IN_BOTH_TESSELLATION;
            }
            if it[i].intersected == 2 {
                if marked(mris_corrected, it[i].vno1) == DISCARDED_VERTEX
                    || marked(mris_corrected, it[i].vno2) == DISCARDED_VERTEX
                {
                    modified = true;
                    it[i].intersected = 0;
                } else {
                    it[i].intersected = 1;
                }
            } else {
                it[i].intersected = 1;
            }
        }
    }
    let _ = nadded;
    let mut edges = Vec::new();
    for index in 0..nedges {
        let i = dp.ordering[index];
        let u = etable.edges[i as usize].used;
        if u == USED_IN_NEW_TESSELLATION || u == USED_IN_BOTH_TESSELLATION {
            edges.push(i);
        }
    }
    for &i in &edges {
        let e = etable.edges[i as usize];
        mris_corrected.vertex_mut(e.vno1 as usize).marked = USED_VERTEX;
        mris_corrected.vertex_mut(e.vno2 as usize).marked = USED_VERTEX;
    }
    let mut vertices = Vec::new();
    for (n, &v) in defect.vertices.iter().enumerate() {
        if defect.status[n] == DISCARD_VERTEX {
            continue;
        }
        let vno = vertex_trans[v as usize];
        if marked(mris_corrected, vno) == USED_VERTEX {
            vertices.push(vno);
        }
        mris_corrected.vertex_mut(vno as usize).marked = 0;
    }
    let ninside = vertices.len() as i32;
    for &v in &defect.border {
        let vno = vertex_trans[v as usize];
        vertices.push(vno);
        mris_corrected.vertex_mut(vno as usize).marked = 0;
    }
    let tp = &mut dp.tp;
    tp.nedges = edges.len() as i32;
    tp.edges = edges;
    tp.ninside = ninside;
    tp.nvertices = vertices.len() as i32;
    tp.vertices = vertices;
    tp.ndiscarded = defect.nvertices() as i32 - ndiscarded - ninside;
    if dp.retessellation_mode == USE_SOME_VERTICES {
        crate::dvs::restore_face_vertex_state(g, io, mris_corrected, dvs)?;
    }
    Ok(())
}

/// `detectDefectFaces(mris, dp)`: for each vertex of the patch, each pair of its neighbours
/// (distinct; with the optimal mapping both with `fixedval` set) that are neighbours of each
/// other, not a face yet, enclosing no other vertex on the sphere
/// (`containsAnotherVertexOnSphere`) and attachable (`mrisCanAttachFaceToVertices`), a face added
/// (`mrisAddFace`); the patch's faces are the first `nedges - ninside + 101` added (`error in the
/// retessellation` on standard error when that room is filled).
pub fn detect_defect_faces(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    defect: &Defect,
    dp: &mut DefectPatch,
) -> Result<(), Fatal> {
    let optimal = defect.optimal_mapping;
    let room = (dp.tp.nedges - dp.tp.ninside + 101).max(0) as usize;
    let mut things: Vec<i32> = Vec::new();
    for k in 0..dp.tp.vertices.len() {
        let vno = dp.tp.vertices[k];
        let mut n = 0usize;
        while n < usize::try_from(mris.topology(vno as usize).vnum).unwrap_or(0) {
            let vn1 = nbr(mris, vno, n);
            n += 1;
            if optimal != 0 && mris.vertex(vn1 as usize).fixedval == 0 {
                continue;
            }
            let mut m = 0usize;
            while m < usize::try_from(mris.topology(vno as usize).vnum).unwrap_or(0) {
                let vn2 = nbr(mris, vno, m);
                m += 1;
                if vn1 == vn2 {
                    continue;
                }
                if optimal != 0 && mris.vertex(vn2 as usize).fixedval == 0 {
                    continue;
                }
                if vertex_neighbor(mris, vn1 as usize, vn2) == 0 {
                    continue;
                }
                if is_face(mris, vno, vn1, vn2) {
                    continue;
                }
                if contains_another_vertex_on_sphere(g, mris, vno, vn1, vn2, optimal) != 0 {
                    continue;
                }
                if !can_attach_face_to_vertices(g, io, mris, vno, vn1, vn2)? {
                    continue;
                }
                add_face(g, sg, io, mris, vno, vn1, vn2)?;
                if things.len() == room {
                    continue;
                }
                things.push(mris.nfaces - 1);
            }
        }
    }
    if things.len() == room {
        let _ = writeln!(io.err, "error in the retessellation ");
    }
    dp.tp.nfaces = things.len() as i32;
    dp.tp.faces = things;
    Ok(())
}

/// `computePatchEulerNumber(mris, dp)`: `ninside - nedges + nfaces` of the patch.
pub fn compute_patch_euler_number(dp: &DefectPatch) -> i32 {
    dp.tp.ninside - dp.tp.nedges + dp.tp.nfaces
}

/// `orientDefectFaces(mris, dp)`: each face of the patch whose normal on the sphere (`(v2 - v1)
/// x (v3 - v1)` of the canonical positions, `float`) points against its centroid's direction
/// gets its second and third vertices swapped, with their places in their face lists.
pub fn orient_defect_faces(mris: &mut Mris, dp: &DefectPatch) {
    for &fno in &dp.tp.faces[..dp.tp.nfaces as usize] {
        let f = fno as usize;
        let [a, b, c] = mris.face(f).v;
        let p = |vno: i32| {
            let v = mris.vertex(vno as usize);
            [v.cx, v.cy, v.cz]
        };
        let (v1, v2, v3) = (p(a), p(b), p(c));
        let cen = [
            add(add(v1[0], v2[0]), v3[0]),
            add(add(v1[1], v2[1]), v3[1]),
            add(add(v1[2], v2[2]), v3[2]),
        ];
        let ea = [sub(v2[0], v1[0]), sub(v2[1], v1[1]), sub(v2[2], v1[2])];
        let eb = [sub(v3[0], v1[0]), sub(v3[1], v1[1]), sub(v3[2], v1[2])];
        let norm = [
            sub(mul(ea[1], eb[2]), mul(ea[2], eb[1])),
            sub(mul(ea[2], eb[0]), mul(ea[0], eb[2])),
            sub(mul(ea[0], eb[1]), mul(ea[1], eb[0])),
        ];
        let dot = add(
            add(mul(norm[0], cen[0]), mul(norm[1], cen[1])),
            mul(norm[2], cen[2]),
        );
        if dot < 0.0 {
            mris.face_mut(f).v = [a, c, b];
            for (vno, place) in [(b, 2u8), (c, 1u8)] {
                let vt = mris.topology_mut(vno as usize);
                let num = usize::from(vt.num);
                if let (Some(fl), Some(nl)) = (vt.f.as_deref(), vt.n.as_deref_mut())
                    && let Some(m) = fl[..num].iter().position(|&x| x == fno)
                {
                    nl[m] = place;
                }
            }
        }
    }
}

/// The edges' uses reset after a patch (`mrisDefectPatchFitness`'s end, lines 7500-7508): new
/// ones unused, those in both back to original.
pub fn reset_edge_uses(etable: &mut EdgeTable) {
    for e in &mut etable.edges {
        if e.used == USED_IN_NEW_TESSELLATION {
            e.used = NOT_USED;
        }
        if e.used == USED_IN_BOTH_TESSELLATION {
            e.used = USED_IN_ORIGINAL_TESSELLATION;
        }
    }
    let _ = USED_IN_TESSELLATION;
}

/// The vertex state of the patch's surface put back (`mrisRestoreVertexState`) with
/// [`reset_edge_uses`], as after each patch.
pub fn restore_after_patch(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris_corrected: &mut Mris,
    dvs: &Dvs,
    etable: &mut EdgeTable,
) -> Result<(), Fatal> {
    crate::dvs::restore_vertex_state(g, sg, io, mris_corrected, dvs)?;
    reset_edge_uses(etable);
    Ok(())
}
