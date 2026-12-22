// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! How a retessellation adds an edge (`utils/mrisurf_defect.cpp`: `possiblyAddEdgesAndFaces`
//! 6927-7024), with the mode that uses only some of the defect's vertices (`USE_SOME_VERTICES`,
//! `-retessellation_mode`): the vertices' kinds (inside, edge, triangle, discarded), a vertex inside
//! a face dropped (`isVertexInsideFace` 649-705, `isDiscarded` 6768-6780, `removeVertex`
//! 6782-6832, `updateVertexTriangle` 6834-6855), the triangles an edge closes added
//! (`possiblyAddNewFaces` 6886-6925).

use larmorx_core::defects::FS_1573;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_deform::addface::add_face;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::set_nsize_cur;
use larmorx_freesurfer_surf::props8::is_face;
use larmorx_freesurfer_surf::topology::{clear_vnum, mod_vnum, vertex_neighbor};
use larmorx_freesurfer_surf::toprest::add_edge;

use crate::patch::USE_ALL_VERTICES;
use crate::retess::{DISCARDED_VERTEX, INSIDE_VERTEX, TRIANGLE_VERTEX};

/// `OUTSIDE_VERTEX`.
pub const OUTSIDE_VERTEX: i16 = 0;
/// `EDGE_VERTEX`.
pub const EDGE_VERTEX: i16 = 2;

fn marked(mris: &Mris, vno: i32) -> i16 {
    mris.vertex(vno as usize).marked
}

fn nbr(mris: &Mris, vno: i32, n: usize) -> i32 {
    mris.topology(vno as usize).v.as_deref().unwrap_or(&[])[n]
}

fn vnum(mris: &Mris, vno: i32) -> usize {
    usize::try_from(mris.topology(vno as usize).vnum).unwrap_or(0)
}

/// `possiblyAddEdgesAndFaces(mris, vno1, vno2, mode)`: with `USE_ALL_VERTICES` the edge added
/// (`mrisAddEdge`) and both ends made triangle vertices (1). Otherwise by the ends' kinds, the lower
/// first: inside with triangle: the inside one discarded when it lies in one of the other's faces
/// on the sphere (0), else the edge added and it becomes an edge vertex (1); inside with inside or
/// edge: the edge added, both edge vertices (1); edge with edge, and triangle with triangle: the
/// edge added and the triangles it closes added ([`possibly_add_new_faces`]) (1); edge with
/// triangle: the edge vertex removed when it lies in one of the other's faces (0), else the edge
/// and its triangles added (1). Any other kind: 0.
pub fn possibly_add_edges_and_faces(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    vno1: i32,
    vno2: i32,
    mode: i32,
) -> Result<bool, Fatal> {
    if mode == USE_ALL_VERTICES {
        add_edge(g, sg, io, mris, vno1 as usize, vno2 as usize);
        mris.vertex_mut(vno1 as usize).marked = TRIANGLE_VERTEX;
        mris.vertex_mut(vno2 as usize).marked = TRIANGLE_VERTEX;
        return Ok(true);
    }
    let (mut vno1, mut vno2) = (vno1, vno2);
    let (mut mark1, mut mark2) = (marked(mris, vno1), marked(mris, vno2));
    if mark2 < mark1 {
        std::mem::swap(&mut vno1, &mut vno2);
        std::mem::swap(&mut mark1, &mut mark2);
    }
    match mark1 {
        INSIDE_VERTEX => {
            if mark2 == TRIANGLE_VERTEX {
                if is_discarded(mris, vno1, vno2) {
                    mris.vertex_mut(vno1 as usize).marked = DISCARDED_VERTEX;
                    return Ok(false);
                }
                add_edge(g, sg, io, mris, vno1 as usize, vno2 as usize);
                mris.vertex_mut(vno1 as usize).marked = EDGE_VERTEX;
                Ok(true)
            } else {
                add_edge(g, sg, io, mris, vno1 as usize, vno2 as usize);
                mris.vertex_mut(vno1 as usize).marked = EDGE_VERTEX;
                mris.vertex_mut(vno2 as usize).marked = EDGE_VERTEX;
                Ok(true)
            }
        }
        EDGE_VERTEX => {
            if mark2 == EDGE_VERTEX {
                add_edge(g, sg, io, mris, vno1 as usize, vno2 as usize);
                possibly_add_new_faces(g, sg, io, mris, vno1, vno2)?;
                return Ok(true);
            }
            if is_discarded(mris, vno1, vno2) {
                remove_vertex(g, sg, io, mris, vno1)?;
                return Ok(false);
            }
            add_edge(g, sg, io, mris, vno1 as usize, vno2 as usize);
            possibly_add_new_faces(g, sg, io, mris, vno1, vno2)?;
            Ok(true)
        }
        TRIANGLE_VERTEX => {
            add_edge(g, sg, io, mris, vno1 as usize, vno2 as usize);
            possibly_add_new_faces(g, sg, io, mris, vno1, vno2)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// `isVertexInsideFace(mris, vno, fno)`: 0 when a corner of the face is outside the defect (its
/// mark 0); else on the canonical positions, for each edge of the face in turn (corners rotated),
/// the edge's normal in the plane through the origin (`double`: the cross product of the edge's
/// midpoint, its `float` sum halved, and its direction), the opposite corner's side and the
/// vertex's: opposite sides (their product below 0) mean outside. Inside when no edge says
/// outside.
pub fn is_vertex_inside_face(mris: &Mris, vno: i32, fno: i32) -> bool {
    let f = mris.face(fno as usize).v;
    let mut c = [
        mris.vertex(f[0] as usize),
        mris.vertex(f[1] as usize),
        mris.vertex(f[2] as usize),
    ];
    if c.iter().any(|v| v.marked == OUTSIDE_VERTEX) {
        return false;
    }
    let vn = mris.vertex(vno as usize);
    for i in 0..3 {
        if i != 0 {
            c.rotate_left(1);
        }
        let (v0, v1, v2) = (c[0], c[1], c[2]);
        let orgn = [
            f64::from(v1.cx + v2.cx) / 2.0,
            f64::from(v1.cy + v2.cy) / 2.0,
            f64::from(v1.cz + v2.cz) / 2.0,
        ];
        let tangent = [
            f64::from(v2.cx - v1.cx),
            f64::from(v2.cy - v1.cy),
            f64::from(v2.cz - v1.cz),
        ];
        let normal = [
            orgn[1] * tangent[2] - tangent[1] * orgn[2],
            orgn[2] * tangent[0] - tangent[2] * orgn[0],
            orgn[0] * tangent[1] - tangent[0] * orgn[1],
        ];
        let dot = |p: &larmorx_freesurfer_surf::mris::Vertex| {
            let t = [
                f64::from(p.cx) - orgn[0],
                f64::from(p.cy) - orgn[1],
                f64::from(p.cz) - orgn[2],
            ];
            t[0] * normal[0] + t[1] * normal[1] + t[2] * normal[2]
        };
        let sign = dot(v0);
        let test = dot(vn);
        if sign * test < 0.0 {
            return false;
        }
    }
    true
}

/// `isDiscarded(mris, vno1, vno2)`: whether `vno1` lies inside one of `vno2`'s faces.
pub fn is_discarded(mris: &Mris, vno1: i32, vno2: i32) -> bool {
    let t = mris.topology(vno2 as usize);
    let num = usize::from(t.num);
    let faces = t.f.as_deref().unwrap_or(&[]);
    (0..num).any(|n| is_vertex_inside_face(mris, vno1, faces[n]))
}

/// `removeVertex(mris, vno)`: a vertex not marked ends the program (`removeVertex: the vertex <vno>
/// was not marked - SHOULD NOT HAPPEN`, `ErrorExit`). Each neighbour loses it from its list (its
/// count one less, neighbourhood size 1; one left with no neighbour becomes an inside vertex); the
/// vertex becomes discarded, with no neighbour.
pub fn remove_vertex(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    vno: i32,
) -> Result<(), Fatal> {
    if marked(mris, vno) == 0 {
        log::error_exit(
            g,
            io.err,
            ERROR_BADPARM,
            &format!("removeVertex: the vertex {vno} was not marked - SHOULD NOT HAPPEN\n"),
        )?;
        return Ok(());
    }
    let n0 = vnum(mris, vno);
    for n in 0..n0 {
        let vno2 = nbr(mris, vno, n);
        let old: Vec<i32> = {
            let t = mris.topology(vno2 as usize);
            let k = usize::try_from(t.vnum).unwrap_or(0);
            t.v.as_deref().unwrap_or(&[])[..k].to_vec()
        };
        let mut count = old.len().saturating_sub(1);
        if count != 0 {
            let kept: Vec<i32> = old.iter().copied().filter(|&x| x != vno).collect();
            count = kept.len();
            mris.topology_mut(vno2 as usize).v =
                Some(larmorx_core::thinlist::ThinList::from_slice(&kept));
        } else {
            mris.topology_mut(vno2 as usize).v = None;
        }
        mod_vnum(g, sg, io.err, mris, vno2 as usize, count as i16, true);
        mris.topology_mut(vno2 as usize).nsizeMax = 1;
        set_nsize_cur(g, io, mris, vno2 as usize, 1)?;
        if mris.topology(vno2 as usize).vnum == 0 {
            mris.vertex_mut(vno2 as usize).marked = INSIDE_VERTEX;
        }
    }
    mris.vertex_mut(vno as usize).marked = DISCARDED_VERTEX;
    mris.topology_mut(vno as usize).v = None;
    clear_vnum(g, sg, io.err, mris, vno as usize);
    let t = mris.topology_mut(vno as usize);
    t.v2num = 0;
    t.v3num = 0;
    t.vtotal = 0;
    Ok(())
}

/// `updateVertexTriangle(mris, vno, fno)`: each neighbour of `vno` that is not a triangle vertex
/// and lies inside face `fno` removed ([`remove_vertex`]; the next neighbour then takes its
/// place). Returns how many were removed.
fn update_vertex_triangle(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    vno: i32,
    fno: i32,
) -> Result<i32, Fatal> {
    let mut m = 0;
    let mut n = 0usize;
    while n < vnum(mris, vno) {
        let vn = nbr(mris, vno, n);
        if marked(mris, vn) != TRIANGLE_VERTEX && is_vertex_inside_face(mris, vn, fno) {
            remove_vertex(g, sg, io, mris, vn)?;
            m += 1;
            continue;
        }
        n += 1;
    }
    Ok(m)
}

/// `possiblyAddNewFaces(mris, vno1, vno2)`: each neighbour `vn` of `vno1` (other than `vno2`) that
/// is also `vno2`'s, not outside the defect and not yet a face with them: the face added
/// (`mrisAddFace`), its corners made triangle vertices, and the vertices inside it among the
/// neighbours of `vno1`, `vn` and `vno2` removed ([`update_vertex_triangle`]; those of `vno1`
/// counted back from the walk's place, which can fall before the list's start: FS-1573, those
/// places skipped).
pub fn possibly_add_new_faces(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    vno1: i32,
    vno2: i32,
) -> Result<(), Fatal> {
    let mut n: i64 = 0;
    while n < vnum(mris, vno1) as i64 {
        if n < 0 {
            // FreeSurfer reads the place before the list (memory it does not own)
            g.notices.add(
                &FS_1573,
                format!(
                    "possiblyAddNewFaces({vno1}, {vno2}): place {n} of a neighbour list read; larmorx skips it"
                ),
            );
            n += 1;
            continue;
        }
        let vn = nbr(mris, vno1, n as usize);
        if vn != vno2
            && vertex_neighbor(mris, vno2 as usize, vn) != 0
            && marked(mris, vn) != OUTSIDE_VERTEX
            && !is_face(mris, vno1, vno2, vn)
        {
            add_face(g, sg, io, mris, vno1, vno2, vn)?;
            let fno = mris.nfaces - 1;
            for v in [vno1, vno2, vn] {
                mris.vertex_mut(v as usize).marked = TRIANGLE_VERTEX;
            }
            let m = update_vertex_triangle(g, sg, io, mris, vno1, fno)?;
            update_vertex_triangle(g, sg, io, mris, vn, fno)?;
            update_vertex_triangle(g, sg, io, mris, vno2, fno)?;
            n -= i64::from(m);
        }
        n += 1;
    }
    Ok(())
}
