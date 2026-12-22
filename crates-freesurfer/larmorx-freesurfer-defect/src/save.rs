// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology -save <folder> <defect>`'s and `-movie`'s files (`utils/mrisurf_defect.cpp`):
//! a patch's three surfaces (`savePatch` 4967-5137, with `EXTRACT_SMALL_SURFACE` 0: the whole
//! corrected surface), the edge clusters' annotation (`saveSegmentation` 4708-4760), the defect's
//! white and gray volumes (12348-12354, 13708-13714), the eliminated vertices and the vertices'
//! fitnesses (13333-13361, 13833-13861), the genetic search's diagnostic snapshot (12645-12671) and
//! the end's orientation files (8879-8912).

use std::path::Path;

use larmorx_core::defects::{FS_1578, FS_1580};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_FLOAT, mri_alloc};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::{clear_annotations, write_annotation};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::curvfile::write_curvature;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, ORIGINAL_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{metric, positions, props8, readwrite};

use crate::dvs::restore_vertex_state;
use crate::fitness::defect_match;
use crate::optimal::{GaStatics, Setup};
use crate::patch::{DefectPatch, RandomPatch};
use crate::retess::{
    NOT_USED, USED_IN_BOTH_TESSELLATION, detect_defect_faces, orient_defect_faces, reset_edge_uses,
    restore_after_patch, retessellate_defect,
};
use crate::search::VERBOSE_MODE_LOW;
use crate::tessellate::{Es, USED_IN_NEW_TESSELLATION};
use crate::types::{DISCARD_VERTEX, Defect, DefectList, TopologyParms};
use crate::volume::DefectVolume;

/// The bytes of FreeSurfer's file-name buffers (`char fname[500]`).
const NAME_ROOM: usize = 500;

/// Where `-save`'s files go: the working folder relative names are taken in and the uncorrected
/// surface (`mris`), whose curvatures and annotations the files of a defect are written from.
pub struct Saver<'a> {
    pub dir: Option<&'a Path>,
    pub mris: &'a mut Mris,
}

/// `parms->save_fname && (parms->defect_number < 0 || parms->defect_number ==
/// defect->defect_number)`: this defect's files are written.
pub fn saving(parms: &TopologyParms, defect: &Defect) -> bool {
    parms.save_fname.is_some()
        && (parms.defect_number < 0 || parms.defect_number == defect.defect_number)
}

/// A file name of `-save`'s folder as FreeSurfer's `sprintf` into its 500-byte buffer makes it
/// (FS-1578: a longer one overflows the buffer; larmorx keeps the whole name, noted).
pub fn file_name(g: &mut Globals, parms: &TopologyParms, rest: &str) -> String {
    let folder = parms.save_fname.as_deref().unwrap_or("");
    let name = format!("{folder}/{rest}");
    noted_length(g, &name);
    name
}

/// FS-1578's notice for a name of `NAME_ROOM` bytes or more (with its end, a C string of more than
/// the buffer).
fn noted_length(g: &mut Globals, name: &str) {
    if name.len() >= NAME_ROOM {
        g.notices.add(
            &FS_1578,
            format!(
                "mris_fix_topology: -save's file name of {} bytes is longer than FreeSurfer's 500-byte buffer",
                name.len()
            ),
        );
    }
}

/// `savePatch(mri, mris, mris_corrected, dvs, dp, fname, parms)`: the patch retessellated
/// ([`retessellate_defect`]: its crossing tests counted as a scored patch's), its faces found and
/// oriented; with `-verbose_low` `(<ninside> , <nedges> , <nfaces> ) - <ndiscarded> vertices were
/// discarded ` (standard error); every vertex of the corrected surface put at its original position
/// and the surface written to `fname` (FreeSurfer's buffer is not restored: the positions stay
/// original); the patch smoothed (`smooth`, no match: [`defect_match`]) and written to `fname` +
/// `s`; matched (no smoothing) and written to `fname` + `sm`; with `-smooth 3` the kept defect
/// vertices whose `old_undefval` is set given curvature 1 (all others 0) and written to `fname` +
/// `sm_c`, the curvatures cleared again; then the surface's state put back and the edges' uses
/// reset ([`restore_after_patch`]) and the patch's lists freed. The writers' failures print their
/// messages and go on.
#[allow(clippy::too_many_arguments)]
pub fn save_patch(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    dir: Option<&Path>,
    mri: &larmorx_freesurfer_mri::mri::Mri,
    mris_corrected: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    dp: &mut DefectPatch,
    setup: &mut Setup,
    parms: &TopologyParms,
    fname: &str,
) -> Result<(), Fatal> {
    // FreeSurfer's retessellation sets the patch's lists and counts only: the fitness terms of the
    // patch's last scoring stay (printed after this with `-verbose_low`)
    let terms = dp.tp.clone();
    retessellate_defect(
        g,
        sg,
        io,
        &mut st.ist,
        mris_corrected,
        defect,
        vertex_trans,
        dp,
        &mut setup.etable,
        &setup.dvs,
    )?;
    keep_terms(&terms, &mut dp.tp);
    detect_defect_faces(g, sg, io, mris_corrected, defect, dp)?;
    orient_defect_faces(mris_corrected, dp);
    if parms.verbose == VERBOSE_MODE_LOW {
        let _ = writeln!(
            io.err,
            "({} , {} , {} ) - {} vertices were discarded ",
            dp.tp.ninside, dp.tp.nedges, dp.tp.nfaces, dp.tp.ndiscarded
        );
    }
    let mut name = fname.to_owned();
    positions::restore_vertex_positions(g, io, mris_corrected, ORIGINAL_VERTICES)?;
    readwrite::write(g, io, dir, mris_corrected, &name)?;
    defect_match(
        g,
        sg,
        io,
        mri,
        mris_corrected,
        &dp.tp,
        defect,
        parms.smooth,
        0,
    )?;
    name.push('s');
    noted_length(g, &name);
    positions::restore_vertex_positions(g, io, mris_corrected, ORIGINAL_VERTICES)?;
    readwrite::write(g, io, dir, mris_corrected, &name)?;
    defect_match(
        g,
        sg,
        io,
        mri,
        mris_corrected,
        &dp.tp,
        defect,
        0,
        parms.r#match,
    )?;
    name.push('m');
    noted_length(g, &name);
    positions::restore_vertex_positions(g, io, mris_corrected, ORIGINAL_VERTICES)?;
    readwrite::write(g, io, dir, mris_corrected, &name)?;
    if parms.smooth == 3 {
        metric::clear_curvature(mris_corrected);
        let nv = mris_corrected.nvertices;
        for (i, &dv) in defect.vertices.iter().enumerate() {
            if defect.status[i] == DISCARD_VERTEX {
                continue;
            }
            let vno = vertex_trans[dv as usize];
            if vno < 0 || vno >= nv {
                continue;
            }
            let v = mris_corrected.vertex_mut(vno as usize);
            if v.old_undefval != 0 {
                v.curv = 1.0;
            }
        }
        name.push_str("_c");
        noted_length(g, &name);
        write_curvature(g, io, dir, mris_corrected, &name, None)?;
        metric::clear_curvature(mris_corrected);
    }
    restore_after_patch(g, sg, io, mris_corrected, &setup.dvs, &mut setup.etable)?;
    dp.tp.vertices.clear();
    dp.tp.faces.clear();
    dp.tp.edges.clear();
    Ok(())
}

/// The fitness terms of `from` (the means and the area-weighted ones) put into `to`.
fn keep_terms(from: &crate::types::Tp, to: &mut crate::types::Tp) {
    to.face_ll = from.face_ll;
    to.vertex_ll = from.vertex_ll;
    to.curv_ll = from.curv_ll;
    to.qcurv_ll = from.qcurv_ll;
    to.mri_ll = from.mri_ll;
    to.unmri_ll = from.unmri_ll;
    to.fll = from.fll;
    to.vll = from.vll;
    to.cll = from.cll;
    to.qcll = from.qcll;
    to.mrill = from.mrill;
    to.unmrill = from.unmrill;
}

/// The ten colours of the edge clusters (`MRISRGBToAnnot`: red in the low byte).
const CLUSTER_RGB: [(i32, i32, i32); 10] = [
    (0, 225, 225),
    (205, 62, 78),
    (120, 62, 78),
    (196, 58, 250),
    (0, 148, 0),
    (220, 248, 164),
    (230, 148, 34),
    (0, 118, 14),
    (12, 48, 255),
    (122, 186, 220),
];

/// `(int)((int)(v_rgb << 8) >> 8)`: the low 24 bits, their top bit spread over the high byte.
fn low24(v: i32) -> i32 {
    v.wrapping_shl(8) >> 8
}

/// `saveSegmentation(mris, mris_corrected, defect, vertex_trans, es, nes, fname)`: both ends of
/// every edge with a cluster given the cluster's colour (its number modulo 10) as their
/// annotation on the corrected surface; the uncorrected surface's annotations cleared (its unripped
/// vertices), then its defect vertices (one without a number on the corrected surface:
/// `saveSegmentation: vertex < 0 : should not happen`, no new line, standard error) and border
/// vertices given their corrected vertex's annotation (the low 24 bits, sign-extended); `writting
/// annotation file for edge clustering segmentation of defect <n>` (standard error) and the
/// uncorrected surface's annotation written to `<folder>/rh.annotation<n>`.
#[allow(clippy::too_many_arguments)]
pub fn save_segmentation(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    sv: &mut Saver,
    mris_corrected: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    es: &[Es],
    parms: &TopologyParms,
) -> Result<(), Fatal> {
    let rgb = CLUSTER_RGB.map(|(r, gg, b)| (r & 0xff) | ((gg & 0xff) << 8) | ((b & 0xff) << 16));
    for e in es {
        if e.segment >= 0 {
            let v_rgb = rgb[(e.segment % 10) as usize];
            mris_corrected.vertex_mut(e.vno1 as usize).annotation = v_rgb;
            mris_corrected.vertex_mut(e.vno2 as usize).annotation = v_rgb;
        }
    }
    clear_annotations(sv.mris);
    let nc = mris_corrected.nvertices;
    for &v in &defect.vertices {
        let vtn = vertex_trans[v as usize];
        if vtn < 0 || vtn >= nc {
            let _ = write!(io.err, "saveSegmentation: vertex < 0 : should not happen");
            continue;
        }
        let a = mris_corrected.vertex(vtn as usize).annotation;
        sv.mris.vertex_mut(v as usize).annotation = low24(a);
    }
    for &b in &defect.border {
        // a border vertex is never inside a defect: it always has a corrected vertex
        let vtn = vertex_trans[b as usize];
        if vtn < 0 || vtn >= nc {
            continue;
        }
        let a = mris_corrected.vertex(vtn as usize).annotation;
        sv.mris.vertex_mut(b as usize).annotation = low24(a);
    }
    let name = file_name(g, parms, &format!("rh.annotation{}", defect.defect_number));
    let _ = writeln!(
        io.err,
        "writting annotation file for edge clustering segmentation of defect {}",
        defect.defect_number
    );
    write_annotation(g, sg, io, sv.dir, sv.mris, &name, true)?;
    Ok(())
}

/// A defect volume of `float`s written as FreeSurfer's `MRIalloc`'d volume of its extent
/// (`MRIwrite`, the intent unknown).
fn write_volume(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    v: &DefectVolume<f32>,
    name: &str,
) -> Result<(), Fatal> {
    let mut m = mri_alloc(g, io.out, io.err, v.width, v.height, v.depth, MRI_FLOAT)?;
    let mut k = 0usize;
    for z in 0..v.depth {
        for y in 0..v.height {
            for x in 0..v.width {
                mri_set_vox_val(g, io.err, &mut m, x, y, z, 0, v.data[k], 0)?;
                k += 1;
            }
        }
    }
    larmorx_freesurfer_io::mriio::mri_write(
        g,
        io.out,
        io.err,
        io.env,
        dir,
        &mut m,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    Ok(())
}

/// The defect's white and gray likelihood volumes written to `<folder>/white_<n>.mgh` and
/// `<folder>/gray_<n>.mgh` (when the volume term is on, `l_unmri` not 0).
pub fn save_defect_volumes(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    vols: Option<&crate::optimal::PatchVolumes>,
    defect: &Defect,
    parms: &TopologyParms,
) -> Result<(), Fatal> {
    let Some(v) = vols else {
        return Ok(());
    };
    if !saving(parms, defect) {
        return Ok(());
    }
    let name = file_name(g, parms, &format!("white_{}.mgh", defect.defect_number));
    write_volume(g, io, dir, &v.white, &name)?;
    let name = file_name(g, parms, &format!("gray_{}.mgh", defect.defect_number));
    write_volume(g, io, dir, &v.gray, &name)?;
    Ok(())
}

/// The end of a search's `-save` files: every vertex of the uncorrected surface given curvature 0,
/// its defect vertices with a corrected vertex the corrected vertex's rip flag (when not 0), written
/// to `<folder>/rh.eliminated_<n>`; then its defect vertices' curvature their fitness in the
/// search's record (0 for a vertex discarded now), written to `<folder>/rh.rp_fitness_<n>`.
#[allow(clippy::too_many_arguments)]
pub fn save_eliminated(
    g: &mut Globals,
    io: &mut Io,
    sv: &mut Saver,
    mris_corrected: &Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    rp: &RandomPatch,
    parms: &TopologyParms,
) -> Result<(), Fatal> {
    for vno in 0..sv.mris.nvertices.max(0) as usize {
        sv.mris.vertex_mut(vno).curv = 0.0;
    }
    for &v in &defect.vertices {
        let vt = vertex_trans[v as usize];
        if vt < 0 {
            continue;
        }
        let k = mris_corrected.vertex(vt as usize).ripflag;
        if k != 0 {
            sv.mris.vertex_mut(v as usize).curv = f32::from(k);
        }
    }
    let name = file_name(g, parms, &format!("rh.eliminated_{}", defect.defect_number));
    write_curvature(g, io, sv.dir, sv.mris, &name, None)?;
    for (i, &v) in defect.vertices.iter().enumerate() {
        sv.mris.vertex_mut(v as usize).curv = 0.0;
        if defect.status[i] == DISCARD_VERTEX {
            continue;
        }
        sv.mris.vertex_mut(v as usize).curv = rp.vertex_fitness[i];
    }
    let name = file_name(g, parms, &format!("rh.rp_fitness_{}", defect.defect_number));
    write_curvature(g, io, sv.dir, sv.mris, &name, None)?;
    Ok(())
}

/// The genetic search's diagnostic snapshot after its first patch (`Gdiag & 0x1000000`,
/// 12645-12671): the defect retessellated with the patch's order
/// ([`crate::greedy::retessellate_in_order`]), `writing surface snapshow to <name>...` (standard
/// error) and the corrected surface on its original positions written to `<the uncorrected surface's
/// file>_defect<dno - 1>_000` (then `FS_GII`'s value); its positions and state put back. FreeSurfer
/// then marks as unused only the edges of the new tessellation: those in both tessellations stay
/// in use, and the next patch leaves them out (FS-1580: larmorx puts them back to the original
/// tessellation, as after every patch).
#[allow(clippy::too_many_arguments)]
pub fn save_snapshot(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    sv: &Saver,
    mris_corrected: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    dp: &DefectPatch,
    setup: &mut Setup,
) -> Result<(), Fatal> {
    let gii = io
        .env
        .get("FS_GII")
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = format!("{}_defect{}_000{gii}", sv.mris.fname, st.dno - 1);
    crate::greedy::retessellate_in_order(
        g,
        sg,
        io,
        &mut st.ist,
        mris_corrected,
        defect,
        vertex_trans,
        &mut setup.etable,
        &dp.ordering,
    )?;
    positions::save_vertex_positions(g, io, mris_corrected, TMP_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris_corrected, ORIGINAL_VERTICES)?;
    let _ = writeln!(io.err, "writing surface snapshow to {name}...");
    readwrite::write(g, io, sv.dir, mris_corrected, &name)?;
    positions::restore_vertex_positions(g, io, mris_corrected, TMP_VERTICES)?;
    restore_vertex_state(g, sg, io, mris_corrected, &setup.dvs)?;
    let both = setup
        .etable
        .edges
        .iter()
        .filter(|e| e.used == USED_IN_BOTH_TESSELLATION)
        .count();
    if both > 0 {
        g.notices.add(
            &FS_1580,
            format!(
                "mris_fix_topology: the snapshot leaves {both} edges in use for the next patch"
            ),
        );
    }
    if g.notices.reproduce() {
        for e in &mut setup.etable.edges {
            if e.used == USED_IN_NEW_TESSELLATION {
                e.used = NOT_USED;
            }
        }
    } else {
        reset_edge_uses(&mut setup.etable);
    }
    Ok(())
}

/// The end's `-save` files (8879-8912): when the corrected surface has orientation changes
/// ([`props8::mark_orientation_changes`], with its messages), the uncorrected surface's curvatures
/// cleared and each vertex with a corrected vertex given its curvature (the change's code), written
/// to `<folder>/orientation_changes`; the corrected surface on its canonical positions written to
/// `<folder>/new_sphere` and its curvatures to `<folder>/orientation_changes2`; then on its
/// original positions (where it stays) its curvatures cleared, the defects' border vertices given
/// -1, written to `<folder>/borders`.
#[allow(clippy::too_many_arguments)]
pub fn save_orientation(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    mc: &mut Mris,
    dl: &DefectList,
    vertex_trans: &[i32],
    parms: &TopologyParms,
) -> Result<(), Fatal> {
    if props8::mark_orientation_changes(mc, io) == 0 {
        return Ok(());
    }
    metric::clear_curvature(mris);
    let nc = mc.nvertices;
    for (i, &vno) in vertex_trans
        .iter()
        .enumerate()
        .take(mris.nvertices.max(0) as usize)
    {
        if vno >= 0 && vno < nc {
            mris.vertex_mut(i).curv = mc.vertex(vno as usize).curv;
        }
    }
    let name = file_name(g, parms, "orientation_changes");
    write_curvature(g, io, dir, mris, &name, None)?;
    positions::restore_vertex_positions(g, io, mc, CANONICAL_VERTICES)?;
    let name = file_name(g, parms, "new_sphere");
    readwrite::write(g, io, dir, mc, &name)?;
    let name = file_name(g, parms, "orientation_changes2");
    write_curvature(g, io, dir, mc, &name, None)?;
    positions::restore_vertex_positions(g, io, mc, ORIGINAL_VERTICES)?;
    metric::clear_curvature(mc);
    for d in &dl.defects {
        for &b in &d.border {
            let vno = vertex_trans[b as usize];
            if vno < 0 || vno >= nc {
                continue;
            }
            mc.vertex_mut(vno as usize).curv = -1.0;
        }
    }
    let name = file_name(g, parms, "borders");
    write_curvature(g, io, dir, mc, &name, None)?;
    Ok(())
}
