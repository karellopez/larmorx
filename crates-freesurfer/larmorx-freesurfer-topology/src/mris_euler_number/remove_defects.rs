// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISremoveTopologicalDefects(mris, curv_thresh)` (`utils/mrisurf_deform.cpp` 44-92): the
//! tangent planes computed (`mrisComputeTangentPlanes`); then for each unripped vertex, in order,
//! each unripped 1-hop neighbour: the edge to it projected onto the vertex's tangent plane (`u`,
//! `v` along `e1`, `e2`) and its height `z` along the normal, all in `float` (`VECTOR_LOAD` of
//! `float` differences, `V3_DOT` as `x x' + y y' + z z'`, left to right); where `rsq = u u + v v`
//! is not below `FLT_EPSILON` (`FZERO`) and `|z / rsq|` passes `curv_thresh`, the link removed
//! (`mrisRemoveLink`) and the same place of the (shortened) neighbour list looked at again. The
//! list's length is read again at every step; a vertex ripped by a removal keeps being looked at
//! (its flag is read once, before its neighbours). `NO_ERROR`.

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props::compute_tangent_planes;
use larmorx_freesurfer_surf::toprest::remove_link;

/// `FLT_EPSILON`, the bound of `FZERO` (`include/macros.h`).
const FLT_EPSILON: f32 = f32::EPSILON;

/// `x x' + y y' + z z'` in `float`, left to right (`V3_DOT`).
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `MRISremoveTopologicalDefects(mris, curv_thresh)`; `NO_ERROR` (0).
pub fn remove_topological_defects(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    curv_thresh: f32,
) -> i32 {
    compute_tangent_planes(g, io, mris);
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..nv {
        let vertex = mris.vertex(vno);
        if vertex.ripflag != 0 {
            continue;
        }
        let v_n = [vertex.nx, vertex.ny, vertex.nz];
        let v_e1 = [vertex.e1x, vertex.e1y, vertex.e1z];
        let v_e2 = [vertex.e2x, vertex.e2y, vertex.e2z];
        let (x, y, z0) = (vertex.x, vertex.y, vertex.z);
        // `i < vertext->vnum`, read again at every step
        let mut i: i32 = 0;
        while i < i32::from(mris.topology(vno).vnum) {
            let nb = mris
                .topology(vno)
                .v
                .as_ref()
                .expect("VERTEX_TOPOLOGY::v is NULL")[i as usize];
            let vnb = mris.vertex(nb as usize);
            if vnb.ripflag != 0 {
                i += 1;
                continue;
            }
            let v_i = [vnb.x - x, vnb.y - y, vnb.z - z0];
            // the projection onto the tangent plane
            let u = dot(v_i, v_e1);
            let v = dot(v_i, v_e2);
            let rsq = u * u + v * v;
            // the height above the tangent plane
            let z = dot(v_i, v_n);
            if rsq.abs() >= FLT_EPSILON && (z / rsq).abs() > curv_thresh {
                // `mrisRemoveLink(mris, vno, vertext->v[i--])`
                remove_link(g, sg, io.err, mris, vno, nb as usize);
                i -= 1;
            }
            i += 1;
        }
    }
    0
}
