// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology -mappings` (`utils/mrisurf_defect.cpp`): the defect's vertices judged again on
//! the sphere (`defectIdentifyDefectiveVertices` 7707-7806) and the reachable part of
//! `MRIScorrectTopology`'s optimal-mapping branch (8453-8536, then `mrisFindOptimalDefectMapping`
//! up to its first vertex, 10808-10985).
//!
//! FS-1579: FreeSurfer 8.2.0 never gets past that vertex. It writes the neighbours' distances into
//! lists its temporary surface does not have (a null pointer), on every defect. What follows in the
//! source (the clusters, the planar mappings and the second search) is not translated: no input
//! reaches it, and with that line and the lists' surface corrected it still tears the surface,
//! because the border edges it lays on a circle are made only by code FreeSurfer's build leaves out
//! (`FIND_ENCLOSING_LOOP` 0). `docs/findings/freesurfer-mris-fix-topology.md`.

use larmorx_core::defects::FS_1579;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add, mul, sqrt, sub};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::facenorm::{get_face_norm, set_face_orig_area};
use larmorx_freesurfer_surf::mris::Mris;

use crate::correct::corrected_euler;
use crate::segment::mark_retained_part_of_defect;
use crate::types::{DISCARD_VERTEX, Defect, KEEP_VERTEX};

/// The faces of `vno`, in its list's order.
fn faces_of(mris: &Mris, vno: usize) -> Vec<usize> {
    let vt = mris.topology(vno);
    let f = vt.f.as_deref().unwrap_or(&[]);
    f[..usize::from(vt.num).min(f.len())]
        .iter()
        .map(|&f| f as usize)
        .collect()
}

/// `defectIdentifyDefectiveVertices(mris, defect, fdl, area_threshold, mark_retained, mark_discard,
/// mht, mode)`: the areas of the faces around the defect's vertices kept as their original areas
/// and computed again on the canonical (spherical) positions, negative where the face's normal
/// points away from the first defect vertex that has the face; every status `KEEP_VERTEX`, then
/// [`mark_retained_part_of_defect`] with `mode`; the areas put back. Gives the number of discarded
/// vertices. The faces' rip flags end at 0. The face lists, the threshold, the marks and the table
/// are not used.
pub fn identify_defective_vertices(
    g: &Globals,
    mris: &mut Mris,
    defect: &mut Defect,
    mode: i32,
) -> i32 {
    for &vno in &defect.vertices {
        for fno in faces_of(mris, vno as usize) {
            let f = mris.face_mut(fno);
            f.ripflag = 0;
            let area = f.area;
            set_face_orig_area(mris, fno, area);
        }
    }
    let canonical = |mris: &Mris, vno: i32| {
        let v = mris.vertex(vno as usize);
        [v.cx, v.cy, v.cz]
    };
    for &vno in &defect.vertices {
        let c = canonical(mris, vno);
        for fno in faces_of(mris, vno as usize) {
            if mris.face(fno).ripflag != 0 {
                continue;
            }
            let p = mris.face(fno).v.map(|v| canonical(mris, v));
            let a: [f32; 3] = std::array::from_fn(|k| sub(p[1][k], p[0][k]));
            let b: [f32; 3] = std::array::from_fn(|k| sub(p[2][k], p[0][k]));
            let n = [
                sub(mul(a[1], b[2]), mul(a[2], b[1])),
                sub(mul(a[2], b[0]), mul(a[0], b[2])),
                sub(mul(a[0], b[1]), mul(a[1], b[0])),
            ];
            let dot3 = |x: [f32; 3], y: [f32; 3]| {
                add(add(mul(x[0], y[0]), mul(x[1], y[1])), mul(x[2], y[2]))
            };
            let area = mul(sqrt(dot3(n, n)), 0.5);
            let f = mris.face_mut(fno);
            f.ripflag = 1;
            f.area = if dot3(c, n) < 0.0 { -area } else { area };
        }
    }
    for &vno in &defect.vertices {
        for fno in faces_of(mris, vno as usize) {
            mris.face_mut(fno).ripflag = 0;
        }
    }
    defect.status = vec![KEEP_VERTEX; defect.vertices.len()];
    mark_retained_part_of_defect(g, mris, defect, mode);
    for &vno in &defect.vertices {
        for fno in faces_of(mris, vno as usize) {
            let area = get_face_norm(mris, fno).orig_area;
            mris.face_mut(fno).area = area;
        }
    }
    defect
        .status
        .iter()
        .filter(|&&s| s == DISCARD_VERTEX)
        .count() as i32
}

/// FS-1579 before any of the branch's work: larmorx's default ends with a clear error (status 1);
/// with `reproduce` the notice alone, and FreeSurfer's course follows ([`first_mapping`], the
/// search, [`after_first_search`]).
pub fn refuse(g: &mut Globals, io: &mut Io) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1579,
        "mris_fix_topology -mappings: FreeSurfer ends with a segmentation fault at its first defect's mapping",
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(
        io.err,
        "mris_fix_topology: -mappings never works in FreeSurfer 8.2.0 (it ends with a segmentation fault at the first defect, and its mappings have no usable result to correct to): run without it"
    );
    Err(Fatal::Exit(1))
}

/// The branch up to its first search (8462-8474): an empty line and `INITIAL MAPPING with <n>
/// vertices`, the defect's vertices judged again ([`identify_defective_vertices`]) and `<k> out of
/// <n> vertices were eliminated` (no new line), on standard error.
pub fn first_mapping(g: &Globals, io: &mut Io, mris: &mut Mris, defect: &mut Defect, keep: i32) {
    let n = defect.nvertices();
    let _ = write!(io.err, "\nINITIAL MAPPING with {n} vertices\n");
    let counting = identify_defective_vertices(g, mris, defect, keep);
    let _ = write!(io.err, "{counting} out of {n} vertices were eliminated");
}

/// The branch after its first search (8495-8536 and `mrisFindOptimalDefectMapping`'s start): the
/// Euler line without the defect's first vertex, on standard error, then the null pointer's
/// segmentation fault (status 139). Everything the source does in between (the corrected surface
/// put back, the convex hull replaced by the border, the 1-hop neighbourhoods) prints nothing.
pub fn after_first_search(
    io: &mut Io,
    mris_corrected: &Mris,
    defect: &Defect,
    i: usize,
    ndefects: usize,
) -> Fatal {
    let [euler, nv, ne, nf] = corrected_euler(mris_corrected);
    let theoric = 3 + defect.defect_number - ndefects as i32;
    let _ = writeln!(
        io.err,
        "After retessellation of defect {i}, euler #={euler} ({nv},{ne},{nf}) : difference with theory ({theoric}) = {} ",
        theoric - euler
    );
    Fatal::Exit(139)
}
