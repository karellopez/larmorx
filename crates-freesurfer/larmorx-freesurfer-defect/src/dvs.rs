// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The corrected surface's state around a defect, saved before each trial retessellation and
//! put back after it (`utils/mrisurf_defect.cpp` 175-394: `mrisRecordVertexState`,
//! `mrisRestoreOneVertexFaceState`, `mrisRestoreOneVertexState`, `mrisRestoreFaceVertexState`,
//! `mrisRestoreVertexState`). `MRIS_FIX_TOPOLOGY_ERROR_MODE` is 1 in FreeSurfer's build
//! (`include/mrisurf_base.h` 286): the defect's vertices and its convex hull are saved (not its
//! border).

use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::diag::{self, BUILD_ROOT};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::aaa::MrisHash;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisurf::vertex_hash;
use larmorx_freesurfer_surf::{alloc, nbhd, topology};

use crate::types::Defect;

/// `VERTEX_STATE`: a vertex's topology, original position and normal (`vtotal` -1: the vertex
/// was ripped, nothing saved).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VertexState {
    pub vno: i32,
    pub nsize_max: u8,
    pub nsize_cur: u8,
    pub vnum: i16,
    pub v2num: i16,
    pub v3num: i16,
    pub vtotal: i16,
    pub v: Vec<i32>,
    pub origx: f32,
    pub origy: f32,
    pub origz: f32,
    pub nx: f32,
    pub ny: f32,
    pub nz: f32,
    pub f: Vec<i32>,
    pub n: Vec<u8>,
    pub num: u8,
    /// The vertex's hash when this record took one (0: none).
    pub hash: u64,
}

/// `DEFECT_VERTEX_STATE`: the defect's vertices then its convex hull (their numbers in the
/// corrected surface), and the corrected surface's face count before the retessellation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dvs {
    pub vs: Vec<VertexState>,
    pub nfaces: i32,
}

/// `mrisRecordVertexState`'s static counters: a vertex's hash is taken at the record after each
/// doubling of `limit` (back to 1 past 1,048,576), the program's whole run long.
#[derive(Clone, Debug, PartialEq)]
pub struct HashClock {
    pub count: u64,
    pub limit: u64,
}

impl Default for HashClock {
    fn default() -> Self {
        HashClock { count: 0, limit: 1 }
    }
}

/// `mrisVertexHash` where the vertex's lists hold what it reads (FreeSurfer reads past a shorter
/// list; then no hash is kept and no check made).
fn safe_hash(mris: &Mris, vno: usize) -> u64 {
    let vt = mris.topology(vno);
    let v = mris.vertex(vno);
    let vsize = usize::try_from(topology::vertex_vsize(mris, vno)).unwrap_or(0);
    let num = usize::from(vt.num);
    let short = |len: Option<usize>, need: usize| len.is_some_and(|l| l < need);
    if short(vt.v.as_ref().map(|a| a.len()), vsize)
        || short(vt.f.as_ref().map(|a| a.len()), num)
        || (vt.f.is_some() && vt.n.as_ref().is_none_or(|a| a.len() < num))
        || short(v.dist.as_ref().map(|a| a.len()), vsize)
        || short(v.dist_orig.as_ref().map(|a| a.len()), vsize)
    {
        return 0;
    }
    let MrisHash { hash } = vertex_hash(mris, vno);
    hash
}

/// `mrisRecordVertexState(mris, defect, vertex_trans)`: for the defect's vertices then its convex
/// hull,
/// their numbers in `mris` (`vertex_trans`); for each of them with a number (not negative) not
/// ripped, its neighbourhood sizes and counts, its neighbour list (as long as `mrisVertexVSize`),
/// its faces and their positions, its original position and its normal; and `mris`'s face count.
pub fn record_vertex_state(
    clock: &mut HashClock,
    mris: &Mris,
    defect: &Defect,
    vertex_trans: &[i32],
) -> Dvs {
    let mut vs: Vec<VertexState> = defect
        .vertices
        .iter()
        .chain(defect.chull.iter())
        .map(|&vno| VertexState {
            vno: vertex_trans[vno as usize],
            ..VertexState::default()
        })
        .collect();
    for s in &mut vs {
        if s.vno < 0 {
            continue;
        }
        let vno = s.vno as usize;
        let vt = mris.topology(vno);
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            s.vtotal = -1;
        } else {
            s.nsize_cur = vt.nsizeCur;
            s.nsize_max = vt.nsizeMax;
            s.vtotal = vt.vtotal;
            s.vnum = vt.vnum;
            s.v2num = vt.v2num;
            s.v3num = vt.v3num;
            let vsize = usize::try_from(topology::vertex_vsize(mris, vno)).unwrap_or(0);
            if vsize != 0 {
                let list = vt.v.as_deref().unwrap_or(&[]);
                s.v = list[..vsize.min(list.len())].to_vec();
            }
            if vt.num > 0 {
                let num = usize::from(vt.num);
                let f = vt.f.as_deref().unwrap_or(&[]);
                let n = vt.n.as_deref().unwrap_or(&[]);
                s.f = f[..num.min(f.len())].to_vec();
                s.n = n[..num.min(n.len())].to_vec();
                s.num = vt.num;
            }
            (s.origx, s.origy, s.origz) = (v.origx, v.origy, v.origz);
            (s.nx, s.ny, s.nz) = (v.nx, v.ny, v.nz);
        }
        let c = clock.count;
        clock.count += 1;
        if c > clock.limit {
            clock.limit *= 2;
            if clock.limit > 1024 * 1024 {
                clock.limit = 1;
            }
            s.hash = safe_hash(mris, vno);
        }
    }
    Dvs {
        vs,
        nfaces: mris.nfaces,
    }
}

/// `mrisRestoreOneVertexFaceState(mris, dvs, i)`: the saved face count, and (when there are
/// faces) the saved faces and positions as the vertex's lists.
fn restore_one_face_state(mris: &mut Mris, s: &VertexState) {
    if s.vno < 0 || s.vtotal == -1 {
        return;
    }
    let vt = mris.topology_mut(s.vno as usize);
    vt.num = s.num;
    if s.num > 0 {
        vt.n = Some(ThinList::from_slice(&s.n));
        vt.f = Some(ThinList::from_slice(&s.f));
    }
}

/// `mrisRestoreOneVertexState(mris, dvs, i)`: for a vertex saved unripped, its faces
/// ([`restore_one_face_state`]), its normal, its original position (`MRISsetOriginalXYZ`), its
/// neighbourhood sizes and counts (`modVnum`, `MRIS_setNsizeCur`; `vtotal` must come back as
/// saved: `cheapAssert`, line 353) and, when `mrisVertexVSize` is not 0, its neighbour list; then
/// a hash taken at the record compared (`cheapAssert`, line 372).
fn restore_one_state(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    s: &VertexState,
) -> Result<(), Fatal> {
    if s.vno < 0 {
        return Ok(());
    }
    let vno = s.vno as usize;
    let file = format!("{BUILD_ROOT}/utils/mrisurf_defect.cpp");
    if s.vtotal != -1 {
        restore_one_face_state(mris, s);
        {
            let v = mris.vertex_mut(vno);
            (v.nx, v.ny, v.nz) = (s.nx, s.ny, s.nz);
        }
        coords::set_original_xyz(g, io, mris, s.vno, s.origx, s.origy, s.origz, &file, 344)?;
        mris.topology_mut(vno).nsizeMax = s.nsize_max;
        topology::mod_vnum(g, sg, io.err, mris, vno, s.vnum, true);
        {
            let vt = mris.topology_mut(vno);
            vt.v2num = s.v2num;
            vt.v3num = s.v3num;
        }
        nbhd::set_nsize_cur(g, io, mris, vno, i32::from(s.nsize_cur))?;
        if mris.topology(vno).vtotal != s.vtotal {
            return Err(diag::assert_failed(
                g,
                io.out,
                io.err,
                &file,
                353,
                "vt->vtotal == vs->vtotal",
            ));
        }
        let vsize = usize::try_from(topology::vertex_vsize(mris, vno)).unwrap_or(0);
        if vsize > 0 {
            let mut list = s.v.clone();
            list.resize(vsize, 0);
            mris.topology_mut(vno).v = Some(ThinList::from(list));
        }
    }
    if s.hash != 0 && safe_hash(mris, vno) != s.hash {
        return Err(diag::assert_failed(
            g,
            io.out,
            io.err,
            &file,
            372,
            "hash.hash == vs->hash.hash",
        ));
    }
    Ok(())
}

/// `mrisRestoreFaceVertexState(mris, dvs)`: the faces added since the record removed
/// (`MRIStruncateNFaces`), every saved vertex's faces put back.
pub fn restore_face_vertex_state(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    dvs: &Dvs,
) -> Result<(), Fatal> {
    alloc::truncate_nfaces(g, io.out, io.err, mris, dvs.nfaces)?;
    for s in &dvs.vs {
        restore_one_face_state(mris, s);
    }
    Ok(())
}

/// `mrisRestoreVertexState(mris, dvs)`: the faces added since the record removed, every saved
/// vertex put back ([`restore_one_state`]); `mrisCheckVertexFaceTopology` is `returnTrue()` in
/// FreeSurfer's build.
pub fn restore_vertex_state(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    dvs: &Dvs,
) -> Result<(), Fatal> {
    alloc::truncate_nfaces(g, io.out, io.err, mris, dvs.nfaces)?;
    for s in &dvs.vs {
        restore_one_state(g, sg, io, mris, s)?;
    }
    Ok(())
}
