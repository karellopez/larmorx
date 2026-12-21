// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mrisAddFace` (`utils/mrisurf_deform.cpp` 5433-5508), the face the topology fixer's
//! retessellation adds (relay 73 of track C; a file of its own in track D's crate).

use larmorx_freesurfer_core::diag::{self, BUILD_ROOT, DIAG_SHOW};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::sse::{add, mul};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::alloc;
use larmorx_freesurfer_surf::coords::{Io, set_vertex_face_index};
use larmorx_freesurfer_surf::mp_slow::normal_face;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::can_attach_face_to_vertices;
use larmorx_freesurfer_surf::props::{Centroid, face_centroid};

/// `mrisAddFace(mris, vno0, vno1, vno2)`: a negative vertex is `mrisAddFace(<a>,<b>,<c>)!`
/// (`ErrorReturn`, `ERROR_BADPARM`); with `DIAG_SHOW` and verbose `adding face (<a>, <b>, <c>)`
/// on standard output. The face appended (`MRISgrowNFaces`; it must be attachable:
/// `cheapAssert`, line 5455) with the three vertices; each vertex with fewer than 255 faces gets
/// it at the end of its list, with its place in the face. Then for each corner `n` in turn, a
/// normal at that corner (`mrisNormalFace`) pointing away from the canonical centroid swaps the
/// corners before and after `n` (their places in the vertices' lists updated).
pub fn add_face(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    vno0: i32,
    vno1: i32,
    vno2: i32,
) -> Result<i32, Fatal> {
    if vno0 < 0 || vno1 < 0 || vno2 < 0 {
        log::error_printf(
            g,
            io.err,
            ERROR_BADPARM,
            &format!("mrisAddFace({vno0},{vno1},{vno2})!\n"),
        );
        return Ok(ERROR_BADPARM);
    }
    if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        let _ = writeln!(io.out, "adding face ({vno0}, {vno1}, {vno2})");
    }
    let fno = mris.nfaces;
    alloc::grow_nfaces(g, io.out, io.err, mris, fno + 1)?;
    if !can_attach_face_to_vertices(g, io, mris, vno0, vno1, vno2)? {
        return Err(diag::assert_failed(
            g,
            io.out,
            io.err,
            &format!("{BUILD_ROOT}/utils/mrisurf_deform.cpp"),
            5455,
            "mrisCanAttachFaceToVertices(mris, vno0, vno1, vno2)",
        ));
    }
    let f = fno as usize;
    mris.face_mut(f).v = [vno0, vno1, vno2];
    for n in 0..3usize {
        let vno = mris.face(f).v[n] as usize;
        let vt = mris.topology_mut(vno);
        if vt.num == 255 {
            continue;
        }
        let num = usize::from(vt.num);
        let mut flist: Vec<i32> = vt.f.as_deref().unwrap_or(&[])[..num].to_vec();
        flist.push(fno);
        let mut nlist: Vec<u8> = vt.n.as_deref().unwrap_or(&[])[..num].to_vec();
        nlist.push(n as u8);
        vt.num += 1;
        vt.f = Some(flist.into());
        vt.n = Some(nlist.into());
    }
    let c = face_centroid(mris, f, Centroid::Canonical);
    for n in 0..3usize {
        let norm = normal_face(sg, mris, f, n);
        let dot = add(
            add(mul(norm[0], c[0]), mul(norm[1], c[1])),
            mul(norm[2], c[2]),
        );
        if dot < 0.0 {
            let n0 = if n == 0 { 2 } else { n - 1 };
            let n1 = if n == 2 { 0 } else { n + 1 };
            let fv = &mut mris.face_mut(f).v;
            let (a, b) = (fv[n0], fv[n1]);
            fv[n0] = b;
            fv[n1] = a;
            set_vertex_face_index(g, io, mris, a as usize, f)?;
            set_vertex_face_index(g, io, mris, b as usize, f)?;
        }
    }
    Ok(NO_ERROR)
}
