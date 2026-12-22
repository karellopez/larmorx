// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's defects (`utils/mrisurf_defect.cpp`, for `mris_topo_fixer`; track D's file
//! in track C's crate): `MRISidentifyDefects` (3438-3469) with the static `mrisSegmentDefects`
//! (3315-3348), `mrisRemoveOverlappingDefects` (3352-3433), `mrisSimplyConnectedDefect`
//! (9460-9831) and `mrisSegmentConnectedComponents` (9369-9446). The ambiguous vertices, a
//! defect's region and the marks are track C's [`crate::segment`]. `ADD_EXTRA_VERTICES` is 0 in
//! FreeSurfer's build: its code is not compiled and not translated.
//!
//! Arithmetic in the C expressions' types and order (`float` throughout; the stored statistics
//! through fs.core's `sse` operations, a NaN's bits as x86-64's).

use larmorx_core::defects::{FS_1544, FS_1545};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::sse::{add, div, mul, sqrt};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::discrete;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::positions;
use larmorx_freesurfer_surf::views::CANONICAL_VERTICES;

use crate::segment::{mark_ambiguous_vertices, neighbours, segment_defect};
use crate::types::{
    Defect, DefectList, Edge, KEEP_VERTEX, MARK_AMBIGUOUS, MARK_SEGMENTED, MAX_DEFECTS,
};

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// `FZERO(f)` of a `float`.
fn fzero(f: f32) -> bool {
    f.abs() < f32::EPSILON
}

/// The `num` faces around vertex `vno`.
fn faces_of(mris: &Mris, vno: usize) -> &[i32] {
    let vt = mris.topology(vno);
    let f = vt.f.as_deref().unwrap_or(&[]);
    &f[..usize::from(vt.num).min(f.len())]
}

/// `MRISidentifyDefects(mris, parms)`: the canonical positions restored, the ambiguous vertices
/// marked ([`mark_ambiguous_vertices`], `MARK_AMBIGUOUS`), `segmenting defects...` on standard
/// error, each defect segmented and made simply connected ([`segment_defects`]), the defects inside
/// others removed ([`remove_overlapping_defects`]), the marks cleared. Returns the defect list
/// (FreeSurfer's `parms->defect_list`).
pub fn identify_defects(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mris: &mut Mris,
) -> Result<DefectList, Fatal> {
    positions::restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
    let _fdl = mark_ambiguous_vertices(g, io, dir, mris, MARK_AMBIGUOUS)?;
    let _ = writeln!(io.err, "segmenting defects...");
    let dl = segment_defects(g, io, mris, MARK_AMBIGUOUS, MARK_SEGMENTED)?;
    let dl = remove_overlapping_defects(g, io, mris, dl);
    discrete::clear_marks(mris);
    Ok(dl)
}

/// The static `mrisSegmentDefects(mris, mark_ambiguous, mark_segmented)` (not track C's
/// `MRISsegmentDefects`): every vertex's `fixedval` 0; each vertex marked `mark_ambiguous`, in
/// vertex order, starts a new defect (`defect_number` its index) segmented by [`segment_defect`]
/// and made simply connected by [`simply_connected_defect`]. A 25,001st defect passes FreeSurfer's
/// list (FS-1544). The vertices added (`ADD_EXTRA_VERTICES`, not compiled) are always 0: nothing
/// printed.
pub fn segment_defects(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    mark_ambiguous: i32,
    mark_segmented: i32,
) -> Result<DefectList, Fatal> {
    let mut dl = DefectList::default();
    for vno in 0..nverts(mris) {
        mris.vertex_mut(vno).fixedval = 0;
    }
    let mut nadded = 0i32;
    let mut warned = false;
    for vno in 0..nverts(mris) {
        if i32::from(mris.vertex(vno).marked) != mark_ambiguous {
            continue;
        }
        if dl.ndefects() == MAX_DEFECTS && !warned {
            warned = true;
            g.notices.add(
                &FS_1544,
                format!(
                    "mris_topo_fixer: more than {MAX_DEFECTS} defects: FreeSurfer writes the next ones past its defect list (memory it does not own); all kept here"
                ),
            );
        }
        let mut defect = Defect {
            defect_number: dl.ndefects() as i32,
            ..Defect::default()
        };
        nadded += segment_defect(
            g,
            io,
            mris,
            vno,
            &mut defect,
            mark_ambiguous,
            mark_segmented,
        )?;
        simply_connected_defect(g, io, mris, &mut defect, mark_segmented)?;
        dl.defects.push(defect);
    }
    if nadded != 0 {
        let _ = writeln!(
            io.err,
            "   total of {nadded} vertices have been added to the surface"
        );
    }
    Ok(dl)
}

/// `mrisSegmentConnectedComponents(mris)`: every vertex's `undefval` 0; then, from the first vertex
/// (in vertex order) neither forbidden (`old_undefval`) nor labelled, its connected region of such
/// vertices (1-hop neighbours, breadth first) labelled `seed` (1, 2, ...), until none is left.
/// Returns the label of the largest region (the first of equal ones); none at all ends the program
/// (`0 labels found in mrisSegmentConnectedComponents`, `ERROR_BADPARM`).
fn segment_connected_components(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
) -> Result<i32, Fatal> {
    let nv = nverts(mris);
    for n in 0..nv {
        mris.vertex_mut(n).undefval = 0;
    }
    let mut seed = 1i32;
    let (mut maxv, mut maxn) = (0usize, 0i32);
    let mut vlist: Vec<i32> = Vec::with_capacity(nv);
    let mut next: Vec<i32> = Vec::with_capacity(nv);
    let mut from = 0usize;
    loop {
        // the first vertex neither forbidden nor labelled (the earlier ones all are by now)
        let Some(vno) = (from..nv).find(|&n| {
            let v = mris.vertex(n);
            v.old_undefval == 0 && v.undefval == 0
        }) else {
            break;
        };
        from = vno;
        mris.vertex_mut(vno).undefval = seed;
        vlist.clear();
        vlist.push(vno as i32);
        let mut total = 1usize;
        while !vlist.is_empty() {
            next.clear();
            for &vi in &vlist {
                for k in 0..neighbours(mris, vi as usize).len() {
                    let p = neighbours(mris, vi as usize)[k];
                    let vp = mris.vertex(p as usize);
                    if vp.old_undefval != 0 || vp.undefval != 0 {
                        continue;
                    }
                    next.push(p);
                    mris.vertex_mut(p as usize).undefval = seed;
                }
            }
            std::mem::swap(&mut vlist, &mut next);
            total += vlist.len();
        }
        if maxv < total {
            maxn = seed;
            maxv = total;
        }
        seed += 1;
    }
    if maxn == 0 {
        log::error_exit(
            g,
            io.err,
            ERROR_BADPARM,
            "0 labels found in mrisSegmentConnectedComponents\n",
        )?;
    }
    Ok(maxn)
}

/// `mrisSimplyConnectedDefect(mris, defect, mark_ambiguous, mark_segmented)`: the defect made simply
/// connected and its border a single closed loop of edges.
///
/// The defect's vertices and border are forbidden; of the rest, every vertex outside the largest
/// connected region ([`segment_connected_components`]) joins the defect (`undefval` 1, in vertex
/// order), the defect's vertices too (1), the border 2. A border vertex `b` keeps its place in the
/// border (`undefval` 3) when, for some 1-hop neighbour `p` on the border (2 or 3), the faces around
/// `b` that hold `p` give an outside vertex (0) and an inside one (1, or another border vertex than
/// `b` and `p`); the edge `b`-`p` is then counted, and stored once, oriented: with `out` and `in`
/// the last such vertices found (face order around `b`), `a = p - b`, `c = in - out` (canonical
/// positions, `float`), `n = a x c`, a negative `(b + p) . n` reverses it. The good vertices less
/// the edges (counted from both ends, halved) must be 0 (`mrisSimplyConnectedDefect : euler number
/// of loop is not 0!`). The defect's vertices become the added ones, its own, then its border
/// vertices that were not kept; its border the kept ones (in border order). The edges are then
/// ordered along the loop from the first one's second vertex (its errors: `initialization of the
/// closed loop`, `propagation of the closed loop`, `loop self-intersecting`, `loop smaller than
/// border`, each `ERROR_BADPARM`). Last: every vertex `KEEP_VERTEX` and marked `mark_segmented`,
/// the centroid (current positions) and area (original areas) summed from 0 in `float`, every
/// border vertex unmarked, the border's summed normal normalized (a length below `FLT_EPSILON`
/// taken as 1).
pub fn simply_connected_defect(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    defect: &mut Defect,
    mark_segmented: i32,
) -> Result<(), Fatal> {
    let nv = nverts(mris);
    for n in 0..nv {
        let v = mris.vertex_mut(n);
        v.undefval = 0;
        v.old_undefval = 0;
    }
    for &b in &defect.border {
        mris.vertex_mut(b as usize).old_undefval = 1;
    }
    for &d in &defect.vertices {
        mris.vertex_mut(d as usize).old_undefval = 1;
    }
    let label = segment_connected_components(g, io, mris)?;
    let mut varray: Vec<i32> = Vec::new();
    for n in 0..nv {
        let v = mris.vertex_mut(n);
        if v.old_undefval != 0 {
            continue;
        }
        if v.undefval != label {
            varray.push(n as i32);
            v.undefval = 1;
        } else {
            v.undefval = 0;
        }
    }
    for &d in &defect.vertices {
        let v = mris.vertex_mut(d as usize);
        v.old_undefval = 0;
        v.undefval = 1;
    }
    for &b in &defect.border {
        let v = mris.vertex_mut(b as usize);
        v.old_undefval = 0;
        v.undefval = 2;
    }
    let uv = |mris: &Mris, vno: i32| mris.vertex(vno as usize).undefval;
    let mut edges: Vec<Edge> = Vec::new();
    let (mut nvertices, mut nedges) = (0i32, 0i32);
    for n in 0..defect.nborder() {
        let bv = defect.border[n];
        let mut add_vertex = false;
        let mut add_edges = 0i32;
        let vnum = neighbours(mris, bv as usize).len();
        for p in 0..vnum {
            let vp = neighbours(mris, bv as usize)[p];
            let u = uv(mris, vp);
            if u != 2 && u != 3 {
                continue;
            }
            let (mut inside_face, mut outside_face) = (false, false);
            let (mut vno_in, mut vno_out) = (-1i32, -1i32);
            for &fno in faces_of(mris, bv as usize) {
                let fv = mris.face(fno as usize).v;
                for j in 0..3 {
                    if fv[j] != vp {
                        continue;
                    }
                    if let Some(&w) = fv.iter().find(|&&w| uv(mris, w) == 0) {
                        outside_face = true;
                        vno_out = w;
                    }
                    if let Some(&w) = fv.iter().find(|&&w| {
                        let x = uv(mris, w);
                        x == 1 || ((x == 2 || x == 3) && w != bv && w != vp)
                    }) {
                        inside_face = true;
                        vno_in = w;
                    }
                }
            }
            if !(inside_face && outside_face) {
                continue;
            }
            add_edges += 1;
            add_vertex = true;
            mris.vertex_mut(bv as usize).undefval = 3;
            let (mut vno1, mut vno2) = (bv, vp);
            let isedge = edges
                .iter()
                .any(|e| (e.vno1 == vno1 && e.vno2 == vno2) || (e.vno1 == vno2 && e.vno2 == vno1));
            if !isedge {
                let c = |vno: i32| {
                    let v = mris.vertex(vno as usize);
                    [v.cx, v.cy, v.cz]
                };
                let (v1, v2, vout, vin) = (c(vno1), c(vno2), c(vno_out), c(vno_in));
                let a = [v2[0] - v1[0], v2[1] - v1[1], v2[2] - v1[2]];
                let b = [vin[0] - vout[0], vin[1] - vout[1], vin[2] - vout[2]];
                let nrm = [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ];
                let (cx, cy, cz) = (v1[0] + v2[0], v1[1] + v2[1], v1[2] + v2[2]);
                let dot = cx * nrm[0] + cy * nrm[1] + cz * nrm[2];
                if dot < 0.0 {
                    std::mem::swap(&mut vno1, &mut vno2);
                }
                edges.push(Edge {
                    vno1,
                    vno2,
                    ..Edge::default()
                });
            }
        }
        nedges += add_edges;
        if add_vertex {
            nvertices += 1;
        }
    }
    nedges /= 2;
    if nvertices - nedges != 0 {
        log::error_exit(
            g,
            io.err,
            ERROR_BADPARM,
            "mrisSimplyConnectedDefect : euler number of loop is not 0!\n",
        )?;
    }
    let mut barray: Vec<i32> = Vec::new();
    varray.extend_from_slice(&defect.vertices);
    for &b in &defect.border {
        if uv(mris, b) == 3 {
            barray.push(b);
        } else {
            varray.push(b);
        }
    }
    defect.status = vec![0; varray.len()];
    defect.vertices = varray;
    defect.border = barray;
    defect.edges = order_loop(g, io, &edges, defect.nborder())?;

    let (mut cx, mut cy, mut cz, mut area) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for n in 0..defect.nvertices() {
        defect.status[n] = KEEP_VERTEX;
        let v = mris.vertex_mut(defect.vertices[n] as usize);
        v.marked = mark_segmented as i16;
        cx = add(cx, v.x);
        cy = add(cy, v.y);
        cz = add(cz, v.z);
        area = add(area, v.origarea);
    }
    let nvf = defect.nvertices() as f32;
    defect.cx = div(cx, nvf);
    defect.cy = div(cy, nvf);
    defect.cz = div(cz, nvf);
    defect.area = area;
    let (mut nx, mut ny, mut nz) = (0.0f32, 0.0f32, 0.0f32);
    for &b in &defect.border {
        let v = mris.vertex_mut(b as usize);
        v.marked = 0;
        nx = add(nx, v.nx);
        ny = add(ny, v.ny);
        nz = add(nz, v.nz);
    }
    let mut len = sqrt(add(add(mul(nx, nx), mul(ny, ny)), mul(nz, nz)));
    if fzero(len) {
        len = 1.0;
    }
    defect.nx = div(nx, len);
    defect.ny = div(ny, len);
    defect.nz = div(nz, len);
    Ok(())
}

/// The closed loop's edges in order: from `edges[0]` (`final` its first vertex, `init` its
/// second), the edge `final -> init`, then from `init` the first edge (from the second on) holding
/// it, then repeatedly the first edge (from the first) holding the current vertex but not the
/// previous one; until the walk comes back to `final`. Its errors end the program.
fn order_loop(
    g: &mut Globals,
    io: &mut Io,
    edges: &[Edge],
    nborder: usize,
) -> Result<Vec<Edge>, Fatal> {
    let fail = |g: &mut Globals, io: &mut Io, what: &str| {
        log::error_exit(
            g,
            io.err,
            ERROR_BADPARM,
            &format!("mrisSimplyConnectedDefect : {what}\n"),
        )
    };
    let e = |a: i32, b: i32| Edge {
        vno1: a,
        vno2: b,
        ..Edge::default()
    };
    // with no edge FreeSurfer reads its first one outside the list, but finds no second: the
    // initialization's error whatever it read
    let (mut init, fin) = edges.first().map_or((-1, -1), |x| (x.vno2, x.vno1));
    let mut cur = -1i32;
    for edge in edges.iter().skip(1) {
        if edge.vno1 == init {
            cur = edge.vno2;
            break;
        }
        if edge.vno2 == init {
            cur = edge.vno1;
            break;
        }
    }
    if cur < 0 {
        fail(g, io, "initialization of the closed loop")?;
    }
    let mut tab = vec![init, cur];
    let mut out = vec![e(fin, init), e(init, cur)];
    while cur != fin {
        let mut next = -1i32;
        for edge in edges {
            if edge.vno1 == cur && edge.vno2 != init {
                next = edge.vno2;
                break;
            }
            if edge.vno2 == cur && edge.vno1 != init {
                next = edge.vno1;
                break;
            }
        }
        if next < 0 {
            fail(g, io, "propagation of the closed loop")?;
        }
        if tab.contains(&next) {
            fail(g, io, "loop self-intersecting")?;
        }
        tab.push(next);
        init = cur;
        cur = next;
        out.push(e(init, cur));
    }
    if tab.len() != nborder {
        fail(g, io, "loop smaller than border")?;
    }
    Ok(out)
}

/// `mrisRemoveOverlappingDefects(mris, dl)`: `analyzing defects for overlaps...` on standard
/// error; then, every vertex's `ripflag`, `marked`, `fixedval`, `undefval` and `old_undefval` 0,
/// the defects' vertices are marked with their defect's index plus 1 in defect order; the first
/// vertex found already marked (by an earlier defect, inside this one) removes that defect
/// (`  -removing defect <j> (overlapping defect <i>)`), and the search starts again on the list
/// without it, until no vertex is found twice.
///
/// FreeSurfer's list after a removal keeps the other defects only when the removed one is the
/// first: any other removal leaves no defect at all, and the program then corrects nothing
/// (FS-1545, rule A: the other defects kept; `reproduce`: FreeSurfer's empty list).
pub fn remove_overlapping_defects(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    mut dl: DefectList,
) -> DefectList {
    let _ = writeln!(io.err, "analyzing defects for overlaps...");
    let nv = nverts(mris);
    loop {
        for n in 0..nv {
            let v = mris.vertex_mut(n);
            v.ripflag = 0;
            v.marked = 0;
            v.fixedval = 0;
            v.undefval = 0;
            v.old_undefval = 0;
        }
        let mut removed: Option<(usize, usize)> = None;
        'defects: for (i, defect) in dl.defects.iter().enumerate() {
            for &vno in &defect.vertices {
                let m = mris.vertex(vno as usize).marked;
                if m != 0 {
                    removed = Some(((m - 1) as usize, i));
                    break 'defects;
                }
                // `int` into the vertex's `short`
                mris.vertex_mut(vno as usize).marked = (i + 1) as i16;
            }
        }
        let Some((j, i)) = removed else {
            return dl;
        };
        let _ = writeln!(io.err, "  -removing defect {j} (overlapping defect {i})");
        let gone = &mut dl.defects[j];
        gone.vertices = Vec::new();
        gone.status = Vec::new();
        gone.border = Vec::new();
        let kept = dl.defects.iter().filter(|d| d.nvertices() != 0).count();
        if j != 0 && kept != 0 {
            g.notices.add(
                &FS_1545,
                format!(
                    "mris_topo_fixer: defect {j} lies inside defect {i}: FreeSurfer then drops every defect ({kept} left) and corrects none; larmorx keeps the others"
                ),
            );
            if g.notices.reproduce() {
                dl.defects.clear();
                continue;
            }
        }
        dl.defects.retain(|d| d.nvertices() != 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::run::Environment;
    use larmorx_freesurfer_surf::aaa::SurfGlobals;
    use larmorx_freesurfer_surf::alloc;

    fn defect(number: i32, vertices: &[i32]) -> Defect {
        Defect {
            defect_number: number,
            vertices: vertices.to_vec(),
            status: vec![KEEP_VERTEX; vertices.len()],
            border: vec![99],
            ..Defect::default()
        }
    }

    /// Three defects, the second inside the third: FreeSurfer's message, then the other two kept
    /// (rule A, FS-1545 noted) or none (`reproduce`).
    fn removal(mode: UpstreamDefects) -> (Vec<i32>, String, usize) {
        let mut g = Globals::new(mode);
        let env = Environment::of_process();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut mris = alloc::alloc(&mut g, &mut out, &mut err, &SurfGlobals::default(), 100, 0)
            .expect("alloc");
        mris.vertex_mut(5).ripflag = 1;
        let dl = DefectList {
            defects: vec![
                defect(0, &[1, 2]),
                defect(1, &[10, 11]),
                defect(2, &[20, 10, 11, 21]),
            ],
        };
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            env: &env,
        };
        let dl = remove_overlapping_defects(&mut g, &mut io, &mut mris, dl);
        assert_eq!(mris.vertex(5).ripflag, 0, "every vertex unripped");
        let numbers = dl.defects.iter().map(|d| d.defect_number).collect();
        (
            numbers,
            String::from_utf8(err).expect("text"),
            g.notices.as_slice().len(),
        )
    }

    #[test]
    fn a_defect_inside_a_later_one_is_removed() {
        let text =
            "analyzing defects for overlaps...\n  -removing defect 1 (overlapping defect 2)\n";
        let (fixed, err, notes) = removal(UpstreamDefects::Fix);
        assert_eq!((fixed, err.as_str(), notes), (vec![0, 2], text, 1));
        let (repro, err, _) = removal(UpstreamDefects::Reproduce);
        assert_eq!((repro, err.as_str()), (vec![], text));
    }
}
