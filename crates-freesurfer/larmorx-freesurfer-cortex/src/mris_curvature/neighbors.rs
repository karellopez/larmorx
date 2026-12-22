// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIScomputeNeighbors` (`mris_curvature/mris_curvature.cpp` 637-726), `mris_curvature
//! -distance`'s neighbourhoods: every vertex's neighbours within a distance on the canonical
//! (sphere) coordinates, grown ring by ring.


use larmorx_core::defects::FS_1604;
use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::diag::diag_break;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::sse::{add, mul, sqrt, sub};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::reset_neighborhood_size;

/// `MAX_NBHD_SIZE`: the room of a vertex's list.
const MAX_NBHD_SIZE: usize = 5000;

/// `MRIScomputeNeighbors(mris, max_mm)`: the neighbourhoods reset to their largest size; for each
/// vertex not ripped, its current neighbours (all `vtotal`) marked and listed, then, ring by ring
/// until a ring adds none, every unmarked direct neighbour (`vnum`) of a listed vertex whose
/// canonical position is less than `max_mm` from the vertex's (`sqrt` of the `float` squares,
/// in `float`) appended and marked; the vertex itself is reached through its neighbours and
/// listed too (FreeSurfer's behaviour, kept). The list replaces the vertex's (`vtotal` its
/// length) and the marks are cleared. A list reaching 5,000 vertices prints `max nbrs <n>
/// exceeded at vertex <vno>` (the first time) and stops growing: FS-1604, FreeSurfer goes on
/// writing past its room of 5,000 (both modes stop there, noted). Returns `NO_ERROR`.
pub fn compute_neighbors(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    max_mm: f32,
) -> Result<i32, Fatal> {
    reset_neighborhood_size(g, io, mris, -1)?;
    let nverts = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut first = true;
    let mut vlist: Vec<i32> = Vec::with_capacity(MAX_NBHD_SIZE);
    for vno in 0..nverts {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        if vno as i32 == g.gdiag_no {
            diag_break();
        }
        vlist.clear();
        let (cx, cy, cz) = {
            let v = mris.vertex(vno);
            (v.cx, v.cy, v.cz)
        };
        let own: Vec<i32> = {
            let vt = mris.topology(vno);
            let all = vt.v.as_ref().map(|l| l.as_slice()).unwrap_or(&[]);
            all[..usize::try_from(vt.vtotal).unwrap_or(0).min(all.len())].to_vec()
        };
        for &vn in &own {
            mris.vertex_mut(vn as usize).marked = 1;
            vlist.push(vn);
        }
        let mut full = false;
        loop {
            let mut found = 0;
            let mut n = 0;
            while n < vlist.len() && !full {
                let nb = vlist[n] as usize;
                let ring: Vec<i32> = {
                    let vt = mris.topology(nb);
                    let all = vt.v.as_ref().map(|l| l.as_slice()).unwrap_or(&[]);
                    all[..usize::try_from(vt.vnum).unwrap_or(0).min(all.len())].to_vec()
                };
                for vn2 in ring {
                    let w = mris.vertex(vn2 as usize);
                    if w.marked != 0 {
                        continue;
                    }
                    let dx = sub(w.cx, cx);
                    let dy = sub(w.cy, cy);
                    let dz = sub(w.cz, cz);
                    let dist = sqrt(add(add(mul(dx, dx), mul(dy, dy)), mul(dz, dz)));
                    if dist < max_mm {
                        vlist.push(vn2);
                        found += 1;
                        mris.vertex_mut(vn2 as usize).marked = 1;
                        if vlist.len() >= MAX_NBHD_SIZE {
                            if first {
                                let _ = writeln!(
                                    io.out,
                                    "max nbrs {} exceeded at vertex {vno}",
                                    vlist.len()
                                );
                            }
                            first = false;
                            g.notices.add(
                                &FS_1604,
                                format!("mris_curvature -distance: vertex {vno}'s neighbourhood reaches 5,000 vertices (FreeSurfer writes past its list; the list stops there)"),
                            );
                            full = true;
                            break;
                        }
                    }
                }
                n += 1;
            }
            if found == 0 || vlist.len() >= MAX_NBHD_SIZE {
                break;
            }
        }
        let vt = mris.topology_mut(vno);
        vt.v = Some(ThinList::from_slice(&vlist));
        vt.vtotal = vlist.len() as i16;
        for &vn in &vlist {
            mris.vertex_mut(vn as usize).marked = 0;
        }
    }
    // mrisCheckVertexFaceTopology: always true in FreeSurfer 8.2.0
    Ok(NO_ERROR)
}
