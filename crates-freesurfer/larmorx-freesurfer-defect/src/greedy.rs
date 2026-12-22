// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The greedy retessellation (`mris_fix_topology` without `-ga`; `utils/mrisurf_defect.cpp`):
//! each defect's edges added shortest first where they cross nothing already there
//! (`mrisRetessellateDefect` 14015-14080, with `intersectDefectEdges`' test of one edge after
//! another, 14191-14316), then after every defect the faces of the new edges
//! (`mrisAddAllDefectFaces` 14655-14720) and at the end the faces turned outward
//! (`mrisOrientRetessellatedSurface` 14731-14820).

use larmorx_freesurfer_core::diag::diag_break;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_deform::addface::add_face;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{Io, set_vertex_face_index};
use larmorx_freesurfer_surf::mp_slow::normal_face;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props4::contains_another_vertex_on_sphere;
use larmorx_freesurfer_surf::props8::is_face;
use larmorx_freesurfer_surf::topology::vertex_neighbor;
use larmorx_freesurfer_surf::toprest::add_edge;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{discrete, mp, positions};

use crate::patch::{ET_OVERLAP_LIST_INCOMPLETE, EdgeTable};
use crate::retess::{
    IntersectStatics, USED_IN_BOTH_TESSELLATION, intersect_defect_convex_hull_edges,
    intersect_defect_edges_old,
};
use crate::tessellate::{USED_IN_NEW_TESSELLATION, USED_IN_ORIGINAL_TESSELLATION};
use crate::types::{DISCARD_VERTEX, Defect, DefectList, Edge};

/// The `n`th neighbour of `vno`.
fn nbr(mris: &Mris, vno: i32, n: usize) -> i32 {
    mris.topology(vno as usize).v.as_deref().unwrap_or(&[])[n]
}

/// `mrisRetessellateDefect(mris, mris_corrected, defect, vertex_trans, et, nedges, ordering,
/// NULL)` as the greedy search calls it (the identity order, no edge table): each edge of `et` in
/// turn (they are sorted by length) that is not in the surface yet (or only in the original
/// tessellation) and crosses no edge of a defect or convex-hull vertex
/// ([`intersect_defect_edges_old`]) is added to the corrected surface and marked as used in the
/// new tessellation (or in both).
#[allow(clippy::too_many_arguments)]
pub fn retessellate_defect(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    ist: &mut IntersectStatics,
    mris_corrected: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    et: &mut [Edge],
) -> Result<(), Fatal> {
    for e in et.iter_mut() {
        let used = e.used;
        if used != 0 && used != USED_IN_ORIGINAL_TESSELLATION {
            continue;
        }
        if intersect_defect_edges_old(g, io, ist, mris_corrected, defect, e, vertex_trans)? {
            continue;
        }
        add_edge(g, sg, io, mris_corrected, e.vno1 as usize, e.vno2 as usize);
        e.used = if used != 0 {
            USED_IN_BOTH_TESSELLATION
        } else {
            USED_IN_NEW_TESSELLATION
        };
    }
    Ok(())
}

/// `mrisRetessellateDefect(mris, mris_corrected, defect, vertex_trans, etable->edges, nedges,
/// ordering, etable)`, as the genetic search's diagnostic snapshot calls it
/// ([`crate::save::save_snapshot`]): [`retessellate_defect`] in `ordering`'s order on the edge
/// table's edges; with the table's overlap lists (`-edge_table`) an edge that crosses a used one
/// (not only in the original tessellation) is left out, and one whose list is complete is tested
/// against the convex hull's edges alone.
#[allow(clippy::too_many_arguments)]
pub fn retessellate_in_order(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    ist: &mut IntersectStatics,
    mris_corrected: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    etable: &mut EdgeTable,
    ordering: &[i32],
) -> Result<(), Fatal> {
    let taken = |used: i16| used != 0 && used != USED_IN_ORIGINAL_TESSELLATION;
    for &i in ordering {
        let i = i as usize;
        let e = etable.edges[i];
        if taken(e.used) {
            continue;
        }
        let mut every_edge = true;
        if etable.use_overlap != 0 {
            let list = &etable.overlapping_edges[i][..etable.noverlap[i] as usize];
            if list.iter().any(|&j| taken(etable.edges[j as usize].used)) {
                continue;
            }
            every_edge = etable.flags[i] & ET_OVERLAP_LIST_INCOMPLETE != 0;
        }
        let crosses = if every_edge {
            intersect_defect_edges_old(g, io, ist, mris_corrected, defect, &e, vertex_trans)?
        } else {
            intersect_defect_convex_hull_edges(mris_corrected, defect, &e, vertex_trans).is_some()
        };
        if crosses {
            continue;
        }
        add_edge(g, sg, io, mris_corrected, e.vno1 as usize, e.vno2 as usize);
        etable.edges[i].used = if e.used != 0 {
            USED_IN_BOTH_TESSELLATION
        } else {
            USED_IN_NEW_TESSELLATION
        };
    }
    Ok(())
}

/// `mrisAddAllDefectFaces(mris, dl, vertex_trans)`: for every defect, each kept vertex and then
/// each border vertex (on the corrected surface; one with no place there skipped), for each of its
/// neighbours `vno2` in turn and each other neighbour `vn` of it: a face (`mrisAddFace`) where
/// `vno2` and `vn` are neighbours, the three are not a face yet and no other vertex lies inside
/// their triangle on the sphere.
pub fn add_all_defect_faces(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    dl: &DefectList,
    vertex_trans: &[i32],
) -> Result<(), Fatal> {
    for defect in &dl.defects {
        let nv = defect.vertices.len();
        for i in 0..nv + defect.border.len() {
            let vno1 = if i < nv {
                if defect.status[i] == DISCARD_VERTEX {
                    continue;
                }
                vertex_trans[defect.vertices[i] as usize]
            } else {
                vertex_trans[defect.border[i - nv] as usize]
            };
            if vno1 < 0 {
                continue;
            }
            let mut m = 0usize;
            while m < usize::try_from(mris.topology(vno1 as usize).vnum).unwrap_or(0) {
                let vno2 = nbr(mris, vno1, m);
                m += 1;
                if vno1 == 108_332 && vno2 == 109_240 {
                    diag_break();
                }
                let mut n = 0usize;
                while n < usize::try_from(mris.topology(vno1 as usize).vnum).unwrap_or(0) {
                    let vn = nbr(mris, vno1, n);
                    n += 1;
                    if vn == vno2 {
                        continue;
                    }
                    if vertex_neighbor(mris, vno2 as usize, vn) == 0
                        || is_face(mris, vno1, vno2, vn)
                        || contains_another_vertex_on_sphere(g, mris, vno1, vno2, vn, 0) != 0
                    {
                        continue;
                    }
                    if mris.nfaces == g.gdiag_no {
                        diag_break();
                    }
                    add_face(g, sg, io, mris, vno1, vno2, vn)?;
                }
            }
        }
    }
    Ok(())
}

/// `mrisOrientRetessellatedSurface(mris, dl, vtrans)`: on the canonical (spherical) positions,
/// with their metric properties, each face whose normal (`float`: the cross product of its second
/// and third corners less its first) points against the sum of its corners has its last two
/// corners swapped (their places in the two vertices' lists updated); the metric properties again;
/// then on standard output for every vertex whose normal points inward `vertex <vno> seems to have
/// inverted normal!`, and for each of its faces with a negative area `face <fno> seems to have
/// negative area!` and for each corner whose face normal (`mrisNormalFace`) points inward `face
/// <fno> seems to have inverted normal!`. Marks cleared, the positions back, the metric properties
/// again.
pub fn orient_retessellated_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
) -> Result<(), Fatal> {
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    let nfaces = usize::try_from(mris.nfaces).unwrap_or(0);
    for fno in 0..nfaces {
        if fno as i32 == g.gdiag_no {
            diag_break();
        }
        let fv = mris.face(fno).v;
        let (v1, v2, v3) = (
            mris.vertex(fv[0] as usize),
            mris.vertex(fv[1] as usize),
            mris.vertex(fv[2] as usize),
        );
        let cx = v1.cx + v2.cx + v3.cx;
        let cy = v1.cy + v2.cy + v3.cy;
        let cz = v1.cz + v2.cz + v3.cz;
        let a = [v2.cx - v1.cx, v2.cy - v1.cy, v2.cz - v1.cz];
        let b = [v3.cx - v1.cx, v3.cy - v1.cy, v3.cz - v1.cz];
        let norm = [
            a[1] * b[2] - b[1] * a[2],
            a[2] * b[0] - b[2] * a[0],
            a[0] * b[1] - b[0] * a[1],
        ];
        let dot = norm[0] * cx + norm[1] * cy + norm[2] * cz;
        if dot < 0.0 {
            let (vno0, vno1) = (fv[1], fv[2]);
            let f = mris.face_mut(fno);
            f.v[1] = vno1;
            f.v[2] = vno0;
            set_vertex_face_index(g, io, mris, vno0 as usize, fno)?;
            set_vertex_face_index(g, io, mris, vno1 as usize, fno)?;
        }
    }
    mp::compute_metric_properties(g, sg, io, mris)?;
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..nv {
        if vno as i32 == g.gdiag_no {
            diag_break();
        }
        let v = mris.vertex(vno);
        let (x, y, z) = (v.x, v.y, v.z);
        let dot = v.nx * x + v.ny * y + v.nz * z;
        if dot < 0.0 {
            let _ = writeln!(io.out, "vertex {vno} seems to have inverted normal!");
            diag_break();
        }
        let num = usize::from(mris.topology(vno).num);
        for m in 0..num {
            let fno = mris.topology(vno).f.as_deref().unwrap_or(&[])[m] as usize;
            if fno as i32 == g.gdiag_no {
                diag_break();
            }
            if mris.face(fno).area < 0.0 {
                let _ = writeln!(io.out, "face {fno} seems to have negative area!");
                diag_break();
            }
            for n in 0..3 {
                let norm = normal_face(sg, mris, fno, n);
                let dot = norm[0] * x + norm[1] * y + norm[2] * z;
                if dot < 0.0 {
                    let _ = writeln!(io.out, "face {fno} seems to have inverted normal!");
                    diag_break();
                }
            }
        }
    }
    discrete::clear_marks(mris);
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    Ok(())
}
