// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The corrected surface's first form (`MRIScorrectTopology`, `utils/mrisurf_defect.cpp`
//! 8155-8418): the surface without the defects' inside vertices and their faces, the defects'
//! vertices appended without neighbours, ready for the retessellation.

use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::diag::{BUILD_ROOT, diag_break};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::formats::MRIS_TRIANGULAR_SURFACE;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::views::{ORIGINAL_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{alloc, discrete, mp, nbhd, positions, props5, topology, valmarks};

use crate::segment::mark_defect;
use crate::types::{DISCARD_VERTEX, DefectList, GREEDY_SEARCH, KEEP_VERTEX, TopologyParms};

/// The corrected surface and the maps from the uncorrected surface's vertices and faces to its own
/// (-1: none).
pub struct Corrected {
    pub mris: Mris,
    pub vertex_trans: Vec<i32>,
    pub face_trans: Vec<i32>,
}

/// The fields `MRIScorrectTopology` copies from a vertex (positions as given by the caller).
fn copy_fields(vdst: &mut Vertex, v: &Vertex) {
    vdst.x = v.x;
    vdst.y = v.y;
    vdst.z = v.z;
    vdst.tx = v.tx;
    vdst.ty = v.ty;
    vdst.tz = v.tz;
    vdst.nx = v.nx;
    vdst.ny = v.ny;
    vdst.nz = v.nz;
    vdst.cx = v.cx;
    vdst.cy = v.cy;
    vdst.cz = v.cz;
    vdst.val = v.val;
    vdst.val2 = v.val2;
    vdst.valbak = v.valbak;
    vdst.val2bak = v.val2bak;
    vdst.imag_val = v.imag_val;
    vdst.curv = v.curv;
    vdst.curvbak = v.curvbak;
    vdst.stat = v.stat;
    vdst.mean = v.mean;
    vdst.mean_imag = v.mean_imag;
    vdst.std_error = v.std_error;
    vdst.H = v.H;
    vdst.K = v.K;
    vdst.k1 = v.k1;
    vdst.k2 = v.k2;
}

/// The corrected surface's first form: the marks cleared, the defects' inside vertices marked; a
/// surface with room for 10 more vertices and twice the faces (its vertex count first the
/// uncorrected one's), its RAS flag, hemisphere, volume geometry, type (triangles) and statuses
/// copied; on the uncorrected surface's temporary positions (metric properties computed) each
/// unmarked vertex copied in order (positions, original positions, temporary positions, normal,
/// canonical positions, values, curvatures; its face count; border 0); then each defect's vertices
/// (all of them, or only the kept ones in the greedy search: the vertex count is set to those
/// added) without neighbours (a discarded one ripped outside the greedy search); each face without
/// a marked vertex copied (the face count set to those); each copied vertex's faces without a
/// marked vertex (their map and their index in it) and unmarked neighbours, neighbourhood size 1.
/// Then the marks cleared, the original positions current, their metric properties, the normals
/// smoothed 10 times (`MRISsmoothSurfaceNormals`).
pub fn build_corrected(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    dl: &DefectList,
    parms: &TopologyParms,
) -> Result<Corrected, Fatal> {
    let file = format!("{BUILD_ROOT}/utils/mrisurf_defect.cpp");
    discrete::clear_marks(mris);
    let kept_vertices = mris.nvertices;
    for d in &dl.defects {
        mark_defect(mris, d, 1);
    }
    // GREEDY_SEARCH's count of the discarded vertices reads the defect after the last (FreeSurfer's
    // list is zero there): nothing is subtracted
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    let nf = usize::try_from(mris.nfaces).unwrap_or(0);
    let mut face_trans = vec![-1i32; nf];
    let mut vertex_trans = vec![-1i32; nv];
    let mut mc = alloc::over_alloc(
        g,
        io.out,
        io.err,
        sg,
        mris.nvertices + 10,
        2 * mris.nfaces,
        kept_vertices,
        2 * mris.nfaces,
    )?;
    mc.useRealRAS = mris.useRealRAS;
    mc.hemisphere = mris.hemisphere;
    mc.vg = mris.vg.clone();
    mc.r#type = MRIS_TRIANGULAR_SURFACE;
    mc.status = mris.status;
    mc.origxyz_status = mris.origxyz_status;
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;

    let mut new_nvertices = 0i32;
    for (vno, trans) in vertex_trans.iter_mut().enumerate() {
        if vno as i32 == g.gdiag_no {
            diag_break();
        }
        if mris.vertex(vno).marked != 0 {
            continue;
        }
        let dst = new_nvertices as usize;
        let v = mris.vertex(vno).clone();
        copy_fields(mc.vertex_mut(dst), &v);
        coords::set_original_xyz(
            g,
            io,
            &mut mc,
            new_nvertices,
            v.origx,
            v.origy,
            v.origz,
            &file,
            8222,
        )?;
        mc.topology_mut(dst).num = mris.topology(vno).num;
        mc.vertex_mut(dst).border = 0;
        *trans = new_nvertices;
        new_nvertices += 1;
    }
    for d in &dl.defects {
        for (n, &vno) in d.vertices.iter().enumerate() {
            if vno == g.gdiag_no {
                diag_break();
            }
            if parms.search_mode == GREEDY_SEARCH && d.status[n] != KEEP_VERTEX {
                continue;
            }
            let vno = vno as usize;
            let vno_dst = new_nvertices;
            new_nvertices += 1;
            alloc::grow_nvertices(g, io.out, io.err, &mut mc, new_nvertices)?;
            let v = mris.vertex(vno).clone();
            let dst = vno_dst as usize;
            copy_fields(mc.vertex_mut(dst), &v);
            coords::set_original_xyz(
                g, io, &mut mc, vno_dst, v.origx, v.origy, v.origz, &file, 8277,
            )?;
            mc.topology_mut(dst).num = 0;
            topology::clear_vnum(g, sg, io.err, &mut mc, dst);
            if parms.search_mode != GREEDY_SEARCH && d.status[n] == DISCARD_VERTEX {
                mc.vertex_mut(dst).ripflag = 1;
            }
            vertex_trans[vno] = vno_dst;
        }
    }

    let mut new_nfaces = 0i32;
    for (fno, ft) in face_trans.iter_mut().enumerate() {
        if valmarks::triangle_marked(mris, fno) {
            continue;
        }
        let f = mris.face(fno).v;
        let fdst = mc.face_mut(new_nfaces as usize);
        for n in 0..3 {
            fdst.v[n] = vertex_trans[f[n] as usize];
        }
        *ft = new_nfaces;
        new_nfaces += 1;
    }
    alloc::grow_nfaces(g, io.out, io.err, &mut mc, new_nfaces)?;

    for vno in 0..nv {
        if mris.vertex(vno).marked != 0 {
            continue;
        }
        let vt_dst = vertex_trans[vno];
        if vt_dst < 0 || vt_dst >= mc.nvertices {
            continue;
        }
        let dst = vt_dst as usize;
        let vt = mris.topology(vno);
        let num = usize::from(vt.num);
        let fl = vt.f.as_deref().unwrap_or(&[]);
        let nl = vt.n.as_deref().unwrap_or(&[]);
        let (mut fs, mut ns) = (Vec::new(), Vec::new());
        for k in 0..num {
            let fno = fl[k] as usize;
            if valmarks::triangle_marked(mris, fno) {
                continue;
            }
            ns.push(nl[k]);
            fs.push(face_trans[fno]);
        }
        let vnum = usize::try_from(vt.vnum).unwrap_or(0);
        let vl = vt.v.as_deref().unwrap_or(&[]);
        let nbrs: Vec<i32> = vl[..vnum.min(vl.len())]
            .iter()
            .filter(|&&m| mris.vertex(m as usize).marked == 0)
            .map(|&m| vertex_trans[m as usize])
            .collect();
        {
            let t = mc.topology_mut(dst);
            t.num = fs.len() as u8;
            t.f = Some(ThinList::from_slice(&fs));
            t.n = Some(ThinList::from_slice(&ns));
        }
        topology::clear_vnum(g, sg, io.err, &mut mc, dst);
        for _ in 0..nbrs.len() {
            topology::add_vnum(g, sg, io.err, &mut mc, dst, 1);
        }
        {
            let t = mc.topology_mut(dst);
            t.v = Some(ThinList::from_slice(&nbrs));
            t.nsizeMax = 1;
        }
        nbhd::set_nsize_cur(g, io, &mut mc, dst, 1)?;
    }

    discrete::clear_marks(mris);
    positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    props5::smooth_surface_normals(mris, 10);
    Ok(Corrected {
        mris: mc,
        vertex_trans,
        face_trans,
    })
}
