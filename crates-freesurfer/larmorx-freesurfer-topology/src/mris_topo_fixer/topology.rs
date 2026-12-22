// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The program's surface helpers (relay 75 of track D, `mris_topo_fixer` part 2):
//! `mris_topo_fixer/mris_topology.cpp`'s `MRISduplicateOver` (475-538), `MRISgetEuler`
//! (541-593), `MRISgetEulerNumber` (595-671), `MRIPextractFromMRIS` (673-791), `MRISinitSurface`
//! (793-877), `MRIPalloc` (880-891), `MRIScopyHeader` (953-996), `SurfaceToMRIS` with its new
//! worker (998-1023, 1100-1115) and `MRISaddMRIP` (1117-1173). `MRIStoSurface` is
//! [`super::surface::surface_from_mris`]; the old `SurfaceToMRIS` worker (not selected) and
//! `MRIPclone` (no caller) are not translated. `MRIScorrectDefect`, `MRIScorrectPatchTopology` and
//! `MRISincreaseEuler` need the library's fitness (part 3).

use std::io::Write;

use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::ORIGINAL_VERTICES;
use larmorx_freesurfer_surf::{alloc, mp_slow, nbhd, positions, props8, topology};

use super::surface::Surface;

/// `mris_topo_fixer/mris_topology.cpp` as FreeSurfer's build names it in its messages.
fn file() -> String {
    format!(
        "{}/mris_topo_fixer/mris_topology.cpp",
        larmorx_freesurfer_core::diag::BUILD_ROOT
    )
}

fn len(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// `MRI_PATCH` (`MRIP`): a defect's patch, its surface and the maps to and from the source.
#[derive(Debug, Default)]
pub struct Mrip {
    pub mris: Mris,
    /// The vertices and faces before the correction.
    pub n_vertices: i32,
    pub n_faces: i32,
    /// `max_vertices` (`max_faces`) entries: the source's vertex (face) of each patch vertex
    /// (face), -1 for none yet.
    pub vtrans_to: Vec<i32>,
    pub ftrans_to: Vec<i32>,
    /// The source's `nvertices` (`nfaces`) entries: the patch's vertex (face), -1 for none.
    pub vtrans_from: Vec<i32>,
    pub ftrans_from: Vec<i32>,
}

/// `MRISduplicateOver(mris, mode)`: `MRISclone` (`mode` has no effect: its reallocation is not
/// compiled), then each vertex's `marked2`, original position and three values copied, its
/// `marked` and `ripflag` 0.
pub fn duplicate_over(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
) -> Result<Mris, Fatal> {
    let mut dst = props8::clone(g, sg, io, mris)?;
    let file = file();
    for n in 0..len(mris.nvertices) {
        let s = mris.vertex(n);
        let (origx, origy, origz) = (s.origx, s.origy, s.origz);
        let (marked2, val, val2, val2bak) = (s.marked2, s.val, s.val2, s.val2bak);
        {
            let d = dst.vertex_mut(n);
            d.marked2 = marked2;
            d.marked = 0;
            d.ripflag = 0;
        }
        coords::set_original_xyz(g, io, &mut dst, n as i32, origx, origy, origz, &file, 489)?;
        let d = dst.vertex_mut(n);
        d.val = val;
        d.val2 = val2;
        d.val2bak = val2bak;
    }
    Ok(dst)
}

/// The faces whose three vertices have `marked2 == defect`, in face order.
fn faces_of_defect(mris: &Mris, defect: i32) -> Vec<i32> {
    (0..mris.nfaces)
        .filter(|&n| {
            let f = mris.face(n as usize);
            f.v.iter()
                .all(|&v| i32::from(mris.vertex(v as usize).marked2) == defect)
        })
        .collect()
}

/// `MRISgetEuler(mris, defect_number)`: the Euler number ([`get_euler_number`]) of every face
/// (a negative `defect_number`) or of the faces whose three vertices are marked2
/// `defect_number`; 0 when there is no face.
pub fn get_euler(mris: &mut Mris, defect_number: i32) -> i32 {
    let list: Vec<i32> = if defect_number < 0 {
        (0..mris.nfaces).collect()
    } else {
        faces_of_defect(mris, defect_number)
    };
    if list.is_empty() {
        return 0;
    }
    get_euler_number(mris, &list)
}

/// `MRISgetEulerNumber(mris, list_of_faces, nfs)`: vertices less edges plus faces of the listed
/// faces (each counted once). Every vertex's `marked` and its edge list (`e`) are cleared (the
/// lists dropped), every face's `marked` 0.
pub fn get_euler_number(mris: &mut Mris, list: &[i32]) -> i32 {
    for n in 0..len(mris.nvertices) {
        mris.vertex_mut(n).marked = 0;
        mris.topology_mut(n).e = None;
    }
    let mut nv = 0;
    for &fno in list {
        for i in 0..3 {
            let vno = mris.face(fno as usize).v[i] as usize;
            if mris.vertex(vno).marked == 0 {
                nv += 1;
                mris.vertex_mut(vno).marked = 1;
                let vnum = usize::try_from(mris.topology(vno).vnum).unwrap_or(0);
                mris.topology_mut(vno).e = Some(ThinList::from_elem(0, vnum));
            }
        }
    }
    for n in 0..len(mris.nfaces) {
        mris.face_mut(n).marked = 0;
    }
    let (mut nf, mut ne) = (0, 0);
    for &fno in list {
        if mris.face(fno as usize).marked != 0 {
            continue;
        }
        nf += 1;
        mris.face_mut(fno as usize).marked = 1;
        let fv = mris.face(fno as usize).v;
        for i in 0..3 {
            let vn0 = fv[i];
            let vn1 = fv[(i + 1) % 3];
            let vnum0 = usize::try_from(mris.topology(vn0 as usize).vnum).unwrap_or(0);
            let found = (0..vnum0).find(|&p| {
                let t = mris.topology(vn0 as usize);
                t.v.as_deref().expect("neighbours")[p] == vn1
                    && t.e.as_deref().expect("edge list")[p] == 0
            });
            let Some(p) = found else { continue };
            ne += 1;
            mris.topology_mut(vn0 as usize)
                .e
                .as_mut()
                .expect("edge list")[p] = 1;
            let t1 = mris.topology(vn1 as usize);
            let vnum1 = usize::try_from(t1.vnum).unwrap_or(0);
            if let Some(m) = (0..vnum1).find(|&m| t1.v.as_deref().expect("neighbours")[m] == vn0) {
                mris.topology_mut(vn1 as usize)
                    .e
                    .as_mut()
                    .expect("edge list")[m] = 1;
            }
        }
    }
    for &fno in list {
        mris.face_mut(fno as usize).marked = 0;
        let fv = mris.face(fno as usize).v;
        for vno in fv {
            let vno = vno as usize;
            if mris.vertex(vno).marked != 0 {
                mris.vertex_mut(vno).marked = 0;
                mris.topology_mut(vno).e = None;
            }
        }
    }
    nv - ne + nf
}

/// `MRIPextractFromMRIS(mris, defect_number)`: the patch of the vertices marked2
/// `defect_number` and the faces whose three vertices are (each face's `marked` set to whether
/// it is). `None` without such a vertex, when the faces' Euler number is 1, or when it is even
/// (after `\n\n Surface non Valid <euler>\n\n` on standard error). The patch's room: for `k = (1 -
/// euler) / 2` cuts, `nv + k (2 nv + 100)` vertices and `nf + k (4 nv + 150)` faces; its vertices'
/// positions and faces copied, the maps filled, [`init_surface`].
pub fn extract_mrip(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    defect_number: i32,
) -> Result<Option<Mrip>, Fatal> {
    let nvertices = (0..len(mris.nvertices))
        .filter(|&n| i32::from(mris.vertex(n).marked2) == defect_number)
        .count() as i32;
    if nvertices == 0 {
        return Ok(None);
    }
    let mut list = Vec::new();
    for n in 0..mris.nfaces {
        let is_face = mris
            .face(n as usize)
            .v
            .iter()
            .all(|&v| i32::from(mris.vertex(v as usize).marked2) == defect_number);
        mris.face_mut(n as usize).marked = i32::from(is_face);
        if is_face {
            list.push(n);
        }
    }
    let nfaces = list.len() as i32;
    let euler = get_euler_number(mris, &list);
    if euler == 1 {
        return Ok(None);
    }
    if (euler + 1) % 2 != 0 {
        let _ = write!(io.err, "\n\n Surface non Valid {euler}\n\n");
        return Ok(None);
    }
    let ncorrections = (1 - euler) / 2;
    let max_vertices = nvertices + ncorrections * (2 * nvertices + MAX_EXTRA_VERTICES);
    let max_faces = nfaces + ncorrections * (4 * nvertices + MAX_EXTRA_FACES);
    let mut dst = alloc::over_alloc(
        g,
        io.out,
        io.err,
        sg,
        max_vertices,
        max_faces,
        max_vertices,
        max_faces,
    )?;
    alloc::realloc_vertices_and_faces(g, io.out, io.err, sg, &mut dst, nvertices, nfaces)?;
    let file = file();
    let mut vt_to = vec![-1; len(max_vertices)];
    let mut vt_from = vec![-1; len(mris.nvertices)];
    let mut k = 0i32;
    for n in 0..mris.nvertices {
        let s = mris.vertex(n as usize);
        if i32::from(s.marked2) == defect_number {
            let (x, y, z) = (s.x, s.y, s.z);
            vt_from[n as usize] = k;
            vt_to[k as usize] = n;
            coords::set_xyz(g, io, &mut dst, k, x, y, z, &file, 752)?;
            k += 1;
        }
    }
    let mut ft_to = vec![-1; len(max_faces)];
    let mut ft_from = vec![-1; len(mris.nfaces)];
    for (k, &n) in list.iter().enumerate() {
        ft_from[n as usize] = k as i32;
        ft_to[k] = n;
        let sv = mris.face(n as usize).v;
        dst.face_mut(k).v = sv.map(|x| vt_from[x as usize]);
    }
    init_surface(g, sg, io.err, &mut dst);
    Ok(Some(Mrip {
        mris: dst,
        n_vertices: nvertices,
        n_faces: nfaces,
        vtrans_to: vt_to,
        ftrans_to: ft_to,
        vtrans_from: vt_from,
        ftrans_from: ft_from,
    }))
}

/// `MAX_EXTRA_VERTICES`, `MAX_EXTRA_FACES` (`patchdisk.h`).
const MAX_EXTRA_VERTICES: i32 = super::patchdisk::MAX_EXTRA_VERTICES;
const MAX_EXTRA_FACES: i32 = super::patchdisk::MAX_EXTRA_FACES;

/// `MRISinitSurface(mris)`: every vertex unmarked, its face and neighbour lists rebuilt from the
/// faces: its faces in face order with its corner in each; its 1-hop neighbours in the order its
/// faces' corners first meet them (`v2num`, `v3num`, `vtotal` the same count).
pub fn init_surface(g: &Globals, sg: &mut SurfGlobals, err: &mut dyn Write, mris: &mut Mris) {
    let nv = len(mris.nvertices);
    for n in 0..nv {
        let t = mris.topology_mut(n);
        t.num = 0;
        t.f = None;
        t.n = None;
        t.v = None;
        mris.vertex_mut(n).marked = 0;
    }
    let nf = len(mris.nfaces);
    for n in 0..nf {
        for i in 0..3 {
            let vno = mris.face(n).v[i] as usize;
            let t = mris.topology_mut(vno);
            // `uchar`
            t.num = t.num.wrapping_add(1);
        }
    }
    for n in 0..nv {
        let t = mris.topology_mut(n);
        let num = usize::from(t.num);
        t.f = Some(ThinList::from_elem(0, num));
        t.n = Some(ThinList::from_elem(0, num));
        t.num = 0;
    }
    for n in 0..nf {
        for i in 0..3 {
            let vno = mris.face(n).v[i] as usize;
            let t = mris.topology_mut(vno);
            let k = usize::from(t.num);
            t.f.as_mut().expect("faces")[k] = n as i32;
            t.n.as_mut().expect("corners")[k] = i as u8;
            t.num = t.num.wrapping_add(1);
        }
    }
    for n in 0..nv {
        topology::clear_vnum(g, sg, err, mris, n);
        let num = usize::from(mris.topology(n).num);
        let mut nbrs = Vec::new();
        for p in 0..num {
            let fno = mris.topology(n).f.as_deref().expect("faces")[p] as usize;
            for i in 0..3 {
                let vn = mris.face(fno).v[i];
                if vn as usize == n || mris.vertex(vn as usize).marked != 0 {
                    continue;
                }
                mris.vertex_mut(vn as usize).marked = 1;
                topology::vnum_add(g, sg, err, mris, n, 1);
                nbrs.push(vn);
            }
        }
        let vnum = usize::try_from(mris.topology(n).vnum).unwrap_or(0);
        mris.topology_mut(n).v = Some(ThinList::from_elem(0, vnum));
        topology::clear_vnum(g, sg, err, mris, n);
        for p in 0..num {
            let fno = mris.topology(n).f.as_deref().expect("faces")[p] as usize;
            for i in 0..3 {
                let vn = mris.face(fno).v[i];
                if vn as usize == n || mris.vertex(vn as usize).marked == 0 {
                    continue;
                }
                mris.vertex_mut(vn as usize).marked = 0;
                let k = topology::vnum_add(g, sg, err, mris, n, 1);
                mris.topology_mut(n).v.as_mut().expect("neighbours")[k as usize] = vn;
            }
        }
        let t = mris.topology_mut(n);
        t.v2num = t.vnum;
        t.v3num = t.vnum;
        t.vtotal = t.vnum;
        drop(nbrs);
    }
}

/// `MRIScopyHeader(mris_src, mris_dst)`: the type, hemisphere, centre and bounds, curvature
/// range, total and original areas, radius, the transforms (shared in FreeSurfer, copied here;
/// `free_transform` 0), the three poles' vertex numbers and the volume geometry.
pub fn copy_header(g: &mut Globals, io: &mut Io, src: &Mris, dst: &mut Mris) -> Result<(), Fatal> {
    dst.r#type = src.r#type;
    dst.hemisphere = src.hemisphere;
    (dst.xctr, dst.yctr, dst.zctr) = (src.xctr, src.yctr, src.zctr);
    (dst.xlo, dst.ylo, dst.zlo) = (src.xlo, src.ylo, src.zlo);
    (dst.xhi, dst.yhi, dst.zhi) = (src.xhi, src.yhi, src.zhi);
    dst.min_curv = src.min_curv;
    dst.max_curv = src.max_curv;
    dst.total_area = src.total_area;
    dst.orig_area = src.orig_area;
    dst.radius = src.radius;
    // FreeSurfer shares the source's transform; a copy of it here (`LTAcopy`), as `MRISclone`'s
    dst.lta = match &src.lta {
        Some(l) => larmorx_freesurfer_surf::lta::lta_copy(g, io.out, io.err, l, None)?.into_new(),
        None => None,
    };
    dst.SRASToTalSRAS_ = src.SRASToTalSRAS_.clone();
    dst.TalSRASToSRAS_ = src.TalSRASToSRAS_.clone();
    dst.free_transform = 0;
    if src.v_frontal_pole.is_some() {
        dst.v_frontal_pole = src.v_frontal_pole;
    }
    if src.v_occipital_pole.is_some() {
        dst.v_occipital_pole = src.v_occipital_pole;
    }
    if src.v_temporal_pole.is_some() {
        dst.v_temporal_pole = src.v_temporal_pole;
    }
    dst.vg = src.vg.clone();
    Ok(())
}

/// `SurfaceToMRIS(surface)`: a surface with the fixer's room (`maxvertices`, `maxfaces`), the
/// positions rounded to `float`, each face attached to its vertices (the missing edges added),
/// the topology completed; then the normals, the triangle properties, the positions saved as the
/// original ones.
pub fn surface_to_mris(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    surface: &Surface,
) -> Result<Mris, Fatal> {
    let mut mris = alloc::over_alloc(
        g,
        io.out,
        io.err,
        sg,
        surface.maxvertices,
        surface.maxfaces,
        surface.nvertices,
        surface.nfaces,
    )?;
    let file = file();
    for n in 0..surface.nvertices {
        let v = &surface.vertices[n as usize];
        // `double` arguments of `float` parameters
        let (x, y, z) = (v.x as f32, v.y as f32, v.z as f32);
        coords::set_xyz(g, io, &mut mris, n, x, y, z, &file, 1009)?;
    }
    for n in 0..surface.nfaces {
        let f = surface.faces[n as usize].v;
        nbhd::attach_face_wkr(g, sg, io, &mut mris, n, f[0], f[1], f[2], false)?;
    }
    nbhd::complete_topology(g, sg, io, &mut mris)?;
    mp_slow::compute_normals(g, sg, io, &mut mris);
    mp_slow::compute_triangle_properties(g, sg, io, &mut mris);
    positions::save_vertex_positions(g, io, &mut mris, ORIGINAL_VERTICES)?;
    Ok(mris)
}

/// `MRISaddMRIP(mris_dst, mrip)`: the corrected patch put back: room for its new vertices and
/// faces; each patch vertex (the new ones numbered after the surface's, recorded in the map) gets
/// the patch's position as current and original position; each patch face (the new ones
/// likewise) its vertices through the map; then [`init_surface`].
pub fn add_mrip(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dst: &mut Mris,
    mrip: &mut Mrip,
) -> Result<bool, Fatal> {
    let mris = &mrip.mris;
    let (nvertices, nfaces) = (mrip.n_vertices, mrip.n_faces);
    let mut cur_v = dst.nvertices;
    let mut cur_f = dst.nfaces;
    let new_v = cur_v + mris.nvertices - nvertices;
    let new_f = cur_f + mris.nfaces - nfaces;
    alloc::realloc_vertices_and_faces(g, io.out, io.err, sg, dst, new_v, new_f)?;
    let file = file();
    for n in 0..mris.nvertices {
        let s = mris.vertex(n as usize);
        let (x, y, z) = (s.x, s.y, s.z);
        if n >= nvertices {
            mrip.vtrans_to[n as usize] = cur_v;
            cur_v += 1;
        }
        let vno = mrip.vtrans_to[n as usize];
        coords::set_xyz(g, io, dst, vno, x, y, z, &file, 1144)?;
        coords::set_original_xyz(g, io, dst, vno, x, y, z, &file, 1149)?;
    }
    for n in 0..mris.nfaces {
        let sv = mris.face(n as usize).v;
        if n >= nfaces {
            mrip.ftrans_to[n as usize] = cur_f;
            cur_f += 1;
        }
        let fno = mrip.ftrans_to[n as usize] as usize;
        dst.face_mut(fno).v = sv.map(|x| mrip.vtrans_to[x as usize]);
    }
    init_surface(g, sg, io.err, dst);
    Ok(true)
}
