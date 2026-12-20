// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mrisTessellateDefect` (`utils/mrisurf_defect.cpp` 11140-11169) and the first part of its
//! worker (11195-11545): the defect's statistics, the table of every possible edge among its kept
//! vertices and its border with each edge's intensity cost, the edges crossing an edge still in the
//! corrected surface discarded, the table sorted (glibc's `qsort`, `compare_edge_length`) and the
//! original tessellation's edges listed. The searches that follow (genetic, random, greedy) are
//! the next parts.

use larmorx_core::glibc_qsort;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_VERBOSE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOMEMORY, Fatal};
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sqrt, sqrt64, sub64};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::edges::edges_intersect;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props3::{Set, compute_set_normal};
use larmorx_freesurfer_surf::{props9, toprest};
use larmorx_freesurfer_volume::deriv::sample_volume_gradient;

use crate::types::{Defect, Edge, KEEP_VERTEX, MAX_DEFECT_VERTICES};

/// `USED_IN_TESSELLATION`: an edge in the final tessellation.
pub const USED_IN_TESSELLATION: i16 = 1;
/// `USED_IN_ORIGINAL_TESSELLATION`: an edge of the original tessellation, not (yet) in the new one.
pub const USED_IN_ORIGINAL_TESSELLATION: i16 = 2;
/// `USED_IN_NEW_TESSELLATION`.
pub const USED_IN_NEW_TESSELLATION: i16 = 3;

/// `EDGE_STRUCTURE` (`ES`): an edge of the original tessellation, its place in the edge table and
/// its cluster.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Es {
    pub n: i32,
    pub vno1: i32,
    pub vno2: i32,
    pub segment: i32,
    pub xedges: Vec<i32>,
}

/// The worker's edge table: the edges (sorted), the original tessellation's edges among them, the
/// count of vertex pairs and of edges discarded.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EdgeTable {
    pub et: Vec<Edge>,
    pub es: Vec<Es>,
    pub npairs: i32,
    pub ndiscarded: i32,
}

/// `compare_edge_length(e0, e1)`: by length, then 1 when the first's `vno1` is the larger, else
/// -1 (never 0: equal lengths and first vertices compare as less both ways).
fn compare_edge_length(e0: &Edge, e1: &Edge) -> i32 {
    if e0.len > e1.len {
        1
    } else if e0.len < e1.len {
        -1
    } else if e0.vno1 > e1.vno1 {
        1
    } else {
        -1
    }
}

/// `mriSurfaceRASToVoxel` then `MRIsampleVolume` (a value FreeSurfer's stack held, 0 here, when
/// the conversion gave none).
fn sample(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
) -> Result<f64, Fatal> {
    crate::segment::sample_at(g, sg, io, mri, x, y, z)
}

/// The edge table of `mrisTessellateDefect_wkr` (lines 11218-11545) for `defect` (its statistics
/// already computed): `None` for a defect without vertices.
///
/// The vertices: the defect's kept ones, then its border. For each pair (`i < j`, in order): the
/// mean of the two vertices' original-surface normals (`mrisComputeOrigNormal`, in `float`,
/// normalized; a length below `FLT_EPSILON` taken as 1), the volume's gradient at the midpoint of
/// their original positions (`MRIsampleVolumeGradient`, normalized the same way; FreeSurfer does
/// not use it), the corrected surface's vertex numbers; the cost: the volume sampled half a
/// millimetre outside and inside along the mean normal at both end points and at 9 points along the
/// edge (`d` from 0.1 by 0.1 while at most 0.9, in `double`), the absolute differences from the
/// pair's mean gray (`val2bak`) and white (`val2`) values summed and divided by 22. An edge already
/// in the corrected surface is `USED_IN_TESSELLATION`; an edge not in the original surface costs
/// 100 more; an original edge not in the corrected surface is `USED_IN_ORIGINAL_TESSELLATION`.
/// Then every edge crossing an earlier edge of the tessellation (`edgesIntersect` on the canonical
/// positions) removed (its place taken by the next ones); the table sorted by cost
/// ([`compare_edge_length`] with glibc's `qsort`); the original tessellation's edges listed with
/// their places. With `DIAG_SHOW` and verbose each existing edge is named (`excluding existing edge
/// <a> <--> <b>`, standard output); with verbose the vertex count and the discarded count are
/// printed.
#[allow(clippy::too_many_arguments)]
pub fn edge_table(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    mris_corrected: &Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    mri: &Mri,
) -> Result<Option<EdgeTable>, Fatal> {
    let verbose = g.gdiag & DIAG_VERBOSE != 0;
    let mut vlist: Vec<i32> = Vec::new();
    for (i, &v) in defect.vertices.iter().enumerate() {
        if vlist.len() >= MAX_DEFECT_VERTICES {
            log::error_exit(
                g,
                io.err,
                ERROR_NOMEMORY,
                &format!(
                    "mrisTessellateDefect: too many vertices in defect ({MAX_DEFECT_VERTICES})"
                ),
            )?;
        }
        if defect.status[i] == KEEP_VERTEX {
            vlist.push(v);
        }
    }
    vlist.extend_from_slice(&defect.border);
    let nvertices = vlist.len();
    if verbose {
        let _ = writeln!(
            io.err,
            "retessellating defect {} with {nvertices} vertices (convex hull={}).",
            defect.defect_number,
            defect.nchull()
        );
    }
    if nvertices == 0 {
        return Ok(None);
    }
    let mut et: Vec<Edge> = Vec::with_capacity(nvertices * (nvertices - 1) / 2);
    let mut n = 0i32;
    let normal = |vno: i32| compute_set_normal(mris, vno as usize, Set::Original).1;
    for i in 0..nvertices {
        let v = mris.vertex(vlist[i] as usize);
        let norm1 = normal(vlist[i]);
        for j in i + 1..nvertices {
            n += 1;
            let norm2 = normal(vlist[j]);
            let mut nx = div(add(norm1[0], norm2[0]), 2.0);
            let mut ny = div(add(norm1[1], norm2[1]), 2.0);
            let mut nz = div(add(norm1[2], norm2[2]), 2.0);
            let mut total = f64::from(sqrt(add(add(mul(nx, nx), mul(ny, ny)), mul(nz, nz))));
            if total.abs() < f64::from(f32::EPSILON) {
                total = 1.0;
            }
            nx = (f64::from(nx) / total) as f32;
            ny = (f64::from(ny) / total) as f32;
            nz = (f64::from(nz) / total) as f32;
            let v2 = mris.vertex(vlist[j] as usize);
            let x = f64::from(div(add(v.origx, v2.origx), 2.0));
            let y = f64::from(div(add(v.origy, v2.origy), 2.0));
            let z = f64::from(div(add(v.origz, v2.origz), 2.0));
            let (_, vox) = props9::mri_surface_ras_to_voxel(g, sg, io, x, y, z)?;
            let (xv, yv, zv) = vox.unwrap_or((0.0, 0.0, 0.0));
            let (mut ix, mut iy, mut iz) = (0.0, 0.0, 0.0);
            sample_volume_gradient(g, io.err, mri, xv, yv, zv, &mut ix, &mut iy, &mut iz);
            let _ = sqrt64(add64(add64(mul64(ix, ix), mul64(iy, iy)), mul64(iz, iz)));
            let mut e = Edge {
                vno1: vertex_trans[vlist[i] as usize],
                vno2: vertex_trans[vlist[j] as usize],
                len: 0.0,
                used: 0,
            };
            let val0 = div(add(v.val, v2.val), 2.0);
            let _ = val0;
            let wval = f64::from(div(add(v.val2, v2.val2), 2.0));
            let gval = f64::from(div(add(v.val2bak, v2.val2bak), 2.0));
            let (dnx, dny, dnz) = (f64::from(nx), f64::from(ny), f64::from(nz));
            let both = |g: &mut Globals,
                        sg: &mut SurfGlobals,
                        io: &mut Io,
                        total: f64,
                        x: f64,
                        y: f64,
                        z: f64|
             -> Result<f64, Fatal> {
                let val = sample(g, sg, io, mri, x + 0.5 * dnx, y + 0.5 * dny, z + 0.5 * dnz)?;
                let t = add64(total, sub64(val, gval).abs());
                let val = sample(g, sg, io, mri, x - 0.5 * dnx, y - 0.5 * dny, z - 0.5 * dnz)?;
                Ok(add64(t, sub64(val, wval).abs()))
            };
            let (x1, y1, z1) = (f64::from(v.origx), f64::from(v.origy), f64::from(v.origz));
            // the first end point's gray difference starts the sum (FreeSurfer's `total = fabs(...)`)
            let mut total = both(g, sg, io, 0.0, x1, y1, z1)?;
            let (x2, y2, z2) = (
                f64::from(v2.origx),
                f64::from(v2.origy),
                f64::from(v2.origz),
            );
            total = both(g, sg, io, total, x2, y2, z2)?;
            let dx = f64::from(v2.origx - v.origx);
            let dy = f64::from(v2.origy - v.origy);
            let dz = f64::from(v2.origz - v.origz);
            let mut d = 0.1f64;
            while d <= 0.9 {
                let x = add64(x1, mul64(d, dx));
                let y = add64(y1, mul64(d, dy));
                let z = add64(z1, mul64(d, dz));
                total = both(g, sg, io, total, x, y, z)?;
                d += 0.1;
            }
            e.len = div64(total, 4.0 + 18.0) as f32;
            if toprest::edge_exists(mris_corrected, e.vno1 as usize, e.vno2) != 0 {
                e.used = USED_IN_TESSELLATION;
                if g.gdiag & DIAG_SHOW != 0 && verbose {
                    let _ = writeln!(
                        io.out,
                        "excluding existing edge {} <--> {}",
                        vlist[i], vlist[j]
                    );
                }
            }
            if toprest::edge_exists(mris, vlist[i] as usize, vlist[j]) == 0 {
                e.len = add(e.len, 100.0);
            } else {
                if e.used == USED_IN_TESSELLATION {
                    et.push(e);
                    continue;
                }
                e.used = USED_IN_ORIGINAL_TESSELLATION;
            }
            et.push(e);
        }
    }
    let mut ndiscarded = 0i32;
    let mut i = 0usize;
    while i < et.len() {
        if et[i].used != USED_IN_TESSELLATION {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < et.len() {
            if et[j].used == USED_IN_TESSELLATION {
                j += 1;
                continue;
            }
            if edges_intersect(mris_corrected, &et[i], &et[j]) != 0 {
                ndiscarded += 1;
                et.remove(j);
                continue;
            }
            j += 1;
        }
        i += 1;
    }
    if verbose {
        let _ = writeln!(
            io.err,
            "{ndiscarded} of {} overlapping edges discarded",
            et.len()
        );
    }
    glibc_qsort::qsort(&mut et, compare_edge_length);
    let mut es = Vec::new();
    for (k, e) in et.iter().enumerate() {
        if e.used == USED_IN_ORIGINAL_TESSELLATION {
            es.push(Es {
                n: k as i32,
                vno1: e.vno1,
                vno2: e.vno2,
                segment: -1,
                xedges: Vec::new(),
            });
        }
    }
    Ok(Some(EdgeTable {
        et,
        es,
        npairs: n,
        ndiscarded,
    }))
}

/// The inputs of `mrisTessellateDefect` that stay the same for every defect.
pub struct Inputs<'a> {
    pub mri: &'a Mri,
    pub h_k1: &'a larmorx_freesurfer_core::histo::Histogram,
    pub h_k2: &'a larmorx_freesurfer_core::histo::Histogram,
    pub mri_k1_k2: &'a Mri,
    pub mri_gray_white: &'a Mri,
    pub h_dot: &'a larmorx_freesurfer_core::histo::Histogram,
}

/// `mrisTessellateDefect(...)` up to its search (lines 11140-11545): `CORRECTING DEFECT <n>
/// (vertices=<n>, convex hull=<n>, v0=<vno>)` on standard error; outside the greedy search the
/// defect's statistics ([`crate::stats::compute_defect_statistics`], not verbose); the edge table
/// ([`edge_table`]).
#[allow(clippy::too_many_arguments)]
pub fn tessellate_defect_head(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    mris_corrected: &Mris,
    defect: &mut Defect,
    vertex_trans: &[i32],
    inp: &Inputs,
    h_white: &larmorx_freesurfer_core::histo::Histogram,
    h_gray: &larmorx_freesurfer_core::histo::Histogram,
    parms: &crate::types::TopologyParms,
) -> Result<Option<EdgeTable>, Fatal> {
    let _ = writeln!(
        io.err,
        "CORRECTING DEFECT {} (vertices={}, convex hull={}, v0={})",
        defect.defect_number,
        defect.nvertices(),
        defect.nchull(),
        defect.vertices[0]
    );
    if parms.search_mode != crate::types::GREEDY_SEARCH {
        crate::stats::compute_defect_statistics(
            g,
            sg,
            io,
            inp.mri,
            mris,
            defect,
            h_white,
            h_gray,
            inp.mri_gray_white,
            inp.h_k1,
            inp.h_k2,
            inp.mri_k1_k2,
            false,
        )?;
    }
    edge_table(
        g,
        sg,
        io,
        mris,
        mris_corrected,
        defect,
        vertex_trans,
        inp.mri,
    )
}
