// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISremoveRippedSurfaceElements` (`utils/mrisurf_deform.cpp` 3545-3705): a surface rebuilt
//! without its ripped vertices and faces (track C's relay 75, for `mris_fix_topology`; a new file
//! in track D's crate).

use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::diag::BUILD_ROOT;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::formats::MRIS_TRIANGULAR_SURFACE;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::{alloc, nbhd, topology};

/// The vertex fields the rebuilt surface keeps (besides the original position).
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

/// `MRISremoveRippedSurfaceElements(mris)`: `building final representation...` on standard error;
/// a surface with room for 1.5 times the kept vertices and faces (`nint`), the RAS flag, volume
/// geometry, statuses copied, triangles; each unripped vertex copied in order (positions, original
/// positions, temporary positions, normal, canonical positions, values, curvatures); each unripped
/// face's corners renumbered (a ripped corner reported: `Error with face <fno> (<new fno>): vertex
/// <vno> (<new vno>) is ripped`); each kept vertex's unripped faces (with its place in each) and
/// unripped neighbours renumbered, neighbourhood size 1; `<n> vertices and <n> faces have been
/// removed from triangulation` on standard error.
pub fn remove_ripped_surface_elements(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
) -> Result<Mris, Fatal> {
    let file = format!("{BUILD_ROOT}/utils/mrisurf_deform.cpp");
    let _ = writeln!(io.err, "building final representation...");
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    let nf = usize::try_from(mris.nfaces).unwrap_or(0);
    let mut vertex_trans = vec![-1i32; nv];
    let mut face_trans = vec![-1i32; nf];
    let kept_vertices = (0..nv).filter(|&v| mris.vertex(v).ripflag == 0).count() as i32;
    let kept_faces = (0..nf).filter(|&f| mris.face(f).ripflag == 0).count() as i32;
    let max_vertices = nint(g, 1.5 * f64::from(kept_vertices));
    let max_faces = nint(g, 1.5 * f64::from(kept_faces));
    let mut mc = alloc::over_alloc(
        g,
        io.out,
        io.err,
        sg,
        max_vertices,
        max_faces,
        kept_vertices,
        kept_faces,
    )?;
    mc.useRealRAS = mris.useRealRAS;
    mc.vg = mris.vg.clone();
    mc.r#type = MRIS_TRIANGULAR_SURFACE;
    mc.status = mris.status;
    mc.origxyz_status = mris.origxyz_status;
    let mut new_nvertices = 0i32;
    let mut nrippedvertices = 0;
    for (vno, trans) in vertex_trans.iter_mut().enumerate() {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            nrippedvertices += 1;
            continue;
        }
        let v = v.clone();
        copy_fields(mc.vertex_mut(new_nvertices as usize), &v);
        coords::set_original_xyz(
            g,
            io,
            &mut mc,
            new_nvertices,
            v.origx,
            v.origy,
            v.origz,
            &file,
            3596,
        )?;
        *trans = new_nvertices;
        new_nvertices += 1;
    }
    alloc::truncate_nvertices(g, io.out, io.err, &mut mc, new_nvertices)?;
    let mut new_nfaces = 0i32;
    let mut nrippedfaces = 0;
    for (fno, ft) in face_trans.iter_mut().enumerate() {
        let f = mris.face(fno);
        if f.ripflag != 0 {
            nrippedfaces += 1;
            continue;
        }
        let fv = f.v;
        for (n, &vno) in fv.iter().enumerate() {
            let dst = vertex_trans[vno as usize];
            mc.face_mut(new_nfaces as usize).v[n] = dst;
            if mris.vertex(vno as usize).ripflag != 0 {
                let _ = writeln!(
                    io.err,
                    "Error with face {fno} ({new_nfaces}): vertex {vno} ({dst}) is ripped"
                );
            }
        }
        *ft = new_nfaces;
        new_nfaces += 1;
    }
    alloc::truncate_nfaces(g, io.out, io.err, &mut mc, new_nfaces)?;
    for vno in 0..nv {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let dst = vertex_trans[vno] as usize;
        let vt = mris.topology(vno);
        let num = usize::from(vt.num);
        let fl = vt.f.as_deref().unwrap_or(&[]);
        let nl = vt.n.as_deref().unwrap_or(&[]);
        let (mut fs, mut ns) = (Vec::new(), Vec::new());
        for k in 0..num {
            let fno = fl[k] as usize;
            if mris.face(fno).ripflag != 0 {
                continue;
            }
            ns.push(nl[k]);
            fs.push(face_trans[fno]);
        }
        let vnum = usize::try_from(vt.vnum).unwrap_or(0);
        let vl = vt.v.as_deref().unwrap_or(&[]);
        let nbrs: Vec<i32> = vl[..vnum.min(vl.len())]
            .iter()
            .filter(|&&m| mris.vertex(m as usize).ripflag == 0)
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
            t.nsizeMax = 1;
            t.v = Some(ThinList::from_slice(&nbrs));
        }
        nbhd::set_nsize_cur(g, io, &mut mc, dst, 1)?;
    }
    let _ = writeln!(
        io.err,
        "{nrippedvertices} vertices and {nrippedfaces} faces have been removed from triangulation"
    );
    Ok(mc)
}
