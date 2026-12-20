// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A label's points given vertices on a surface, and the icosahedron by its order (fs.surf, wave
//! 3.4, track C relay 66, for `mri_label2label`, queue item 3.4-29): FreeSurfer 8.2.0's
//! `utils/label.cpp` `LabelFillUnassignedVertices` (line 1842) with its file-local
//! `labelGetSurfaceRasCoords` (3978), `LabelUnassign` (2836), and `utils/icosahedron.cpp`'s
//! `ReadIcoByOrder` (1979).
//!
//! FS-1453: a point whose vertex number is the surface's vertex count is counted as unassigned
//! but left as it is.

use std::path::Path;

use larmorx_core::defects::FS_1453;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_UNSUPPORTED, Fatal, NO_ERROR};
use larmorx_freesurfer_io::label::{
    LABEL_COORDS_SCANNER_RAS, LABEL_COORDS_TKREG_RAS, Label, label_remove_duplicates,
};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri, mri_alloc_header, use_vol_geom_to_mri};
use larmorx_freesurfer_mri::vol_geom::world_to_voxel;

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::ico::ico_read_over_alloc;
use crate::mht::Mht;
use crate::mris::Mris;
use crate::props::{Positions, compute_vertex_spacing_stats, find_closest_in, find_closest_vertex};
use crate::sras::mris_surface_ras_from_voxel;
use crate::views::{
    CANONICAL_VERTICES, CURRENT_VERTICES, ORIGINAL_VERTICES, WHITE_VERTICES, vertex_coord2xyz_float,
};

/// `labelGetSurfaceRasCoords(area, lv, ...)`: a point's tkregister RAS position: its coordinates
/// for a tkregister label; for a scanner label the template's voxel of the point
/// (`MRIworldToVoxel`) in the surface's tkregister RAS (`MRISsurfaceRASFromVoxel`), each made
/// `float`; another kind ends the program (`labelGetSurfaceRAScoords: coords <k> not supported
/// yet`, `ERROR_UNSUPPORTED`).
#[allow(clippy::too_many_arguments)]
fn surface_ras_coords(
    g: &mut Globals,
    io: &mut Io,
    area: &Label,
    n: usize,
    mris: &Mris,
    template: &mut Mri,
) -> Result<[f32; 3], Fatal> {
    let lv = area.lv[n];
    match area.coords {
        LABEL_COORDS_TKREG_RAS => Ok([lv.x, lv.y, lv.z]),
        LABEL_COORDS_SCANNER_RAS => {
            let (xv, yv, zv) = world_to_voxel(
                g,
                io.out,
                io.err,
                &mut template.vg,
                f64::from(lv.x),
                f64::from(lv.y),
                f64::from(lv.z),
            )?;
            let w = mris_surface_ras_from_voxel(g, io, mris, template, xv, yv, zv)?;
            Ok([w[0] as f32, w[1] as f32, w[2] as f32])
        }
        k => {
            log::error_exit(
                g,
                io.err,
                ERROR_UNSUPPORTED,
                &format!("labelGetSurfaceRAScoords: coords {k} not supported yet"),
            )?;
            Ok([lv.x, lv.y, lv.z])
        }
    }
}

/// `LabelFillUnassignedVertices(mris, area, coords)`: the vertex spacing of the positions `coords`
/// names (`MRIScomputeVertexSpacingStats`, which computes the metric properties first) always;
/// then, when some point's vertex is not one of the surface's (below 0, or the vertex count or
/// more), `<n> unassigned vertices in label - building spatial LUT...` and `assigning vertex
/// numbers to label...` (standard error), a vertex table of the positions at twice the largest
/// spacing, and each such point (its tkregister RAS position: for a scanner label through the
/// template, `template`, or a header of the surface's geometry when the label has none) given the
/// closest vertex of its table bucket (the `float` distance, from 10000), else of the whole
/// surface in those positions (current, original, white or canonical; another set leaves it -1);
/// `LabelRemoveDuplicates`; `Couldn't assign <n> vertices.` for those left at -1. The label takes
/// the surface and template handles. Returns the points visited.
///
/// **FS-1453:** FreeSurfer counts a point whose vertex number is the surface's vertex count as
/// unassigned but then leaves it as it is (it tests `vno <= nvertices` there); by default it is
/// assigned as the others (`reproduce`: left), noted.
#[allow(clippy::too_many_arguments)]
pub fn label_fill_unassigned_vertices(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    area: &mut Label,
    coords: i32,
    template: Option<&Mri>,
) -> Result<i32, Fatal> {
    let stats = compute_vertex_spacing_stats(g, sg, io, mris, coords)?;
    let max_spacing = stats.max;
    let nv = mris.nvertices;
    let npts = usize::try_from(area.n_points)
        .unwrap_or(0)
        .min(area.lv.len());
    let unassigned = area.lv[..npts]
        .iter()
        .filter(|lv| !(lv.vno >= 0 && lv.vno < nv))
        .count();
    if unassigned == 0 {
        return Ok(0);
    }
    let _ = writeln!(
        io.err,
        "{unassigned} unassigned vertices in label - building spatial LUT..."
    );
    let mht =
        Mht::create_vertex_table_resolution(g, io.err, mris, coords, (2.0 * max_spacing) as f32)?;
    let _ = writeln!(io.err, "assigning vertex numbers to label...");
    // the geometry alone serves (FreeSurfer allocates the template's voxels too)
    let mut tmpl = match template {
        Some(t) if area.mri_template.is_some() => {
            let vg = &t.vg;
            let mut h =
                mri_alloc_header(g, io.out, io.err, vg.width, vg.height, vg.depth, t.mtype, 1)?;
            h.vg = vg.clone();
            h
        }
        _ => {
            let vg = mris.vg.clone();
            let mut t = mri_alloc_header(
                g, io.out, io.err, vg.width, vg.height, vg.depth, MRI_UCHAR, 1,
            )?;
            use_vol_geom_to_mri(g, io.out, io.err, &vg, &mut t.vg)?;
            t
        }
    };
    if area.mri_template.is_none() {
        area.mri_template = Some(1);
    }
    if area.mris.is_none() {
        area.mris = Some(1);
    }
    let reproduce = g.notices.reproduce();
    let (mut nfilled, mut num_not_found) = (0i32, 0i32);
    for n in 0..npts {
        let vno = area.lv[n].vno;
        if vno >= 0 && vno <= nv {
            if vno < nv {
                continue;
            }
            g.notices.add(
                &FS_1453,
                format!(
                    "LabelFillUnassignedVertices: a point at vertex {vno} (the surface's vertex count) counted as unassigned but left as it is by FreeSurfer"
                ),
            );
            if reproduce {
                continue;
            }
        }
        nfilled += 1;
        let [x, y, z] = surface_ras_coords(g, io, area, n, mris, &mut tmpl)?;
        let (mut min_dist, mut min_vno) = (10000.0f32, -1i32);
        if let Some((_, bins)) = mht.acq_bucket(g, io.err, x, y, z)? {
            for &bvno in bins {
                let (vx, vy, vz) =
                    vertex_coord2xyz_float(g, io.err, mris.vertex(bvno as usize), coords)?;
                let (dx, dy, dz) = (vx - x, vy - y, vz - z);
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                if dist < min_dist {
                    min_dist = dist;
                    min_vno = bvno;
                }
            }
        }
        if min_vno == -1 {
            let lv = area.lv[n];
            let p = [lv.x, lv.y, lv.z];
            min_vno = match coords {
                ORIGINAL_VERTICES => find_closest_in(mris, p, Positions::Original),
                WHITE_VERTICES => find_closest_in(mris, p, Positions::White),
                CURRENT_VERTICES => find_closest_vertex(g, io, mris, p, CURRENT_VERTICES)?.0,
                CANONICAL_VERTICES => find_closest_in(mris, p, Positions::Canonical),
                _ => -1,
            };
        }
        if min_vno == -1 {
            num_not_found += 1;
        }
        area.lv[n].vno = min_vno;
    }
    label_remove_duplicates(g, io.err, area);
    drop(mht);
    if num_not_found > 0 {
        let _ = writeln!(io.err, "Couldn't assign {num_not_found} vertices.");
    }
    Ok(nfilled)
}

/// `LabelUnassign(area)`: every point's vertex -1. `NO_ERROR`.
pub fn label_unassign(area: &mut Label) -> i32 {
    let n = usize::try_from(area.n_points)
        .unwrap_or(0)
        .min(area.lv.len());
    for lv in &mut area.lv[..n] {
        lv.vno = -1;
    }
    NO_ERROR
}

/// `ReadIcoByOrder(order, RescaleFactor)`: `FREESURFER_HOME` must be set (else `FREESURFER_HOME
/// must be defined`, `ERROR_BADPARM`); `   Reading icosahedron <FREESURFER_HOME>/lib/bem/ic<order>.tri`
/// (standard output), the file read with room for its own counts and scaled by the factor (1 when
/// it is not above 0; `ICOreadOverAlloc`); `None` after `ERROR: ReadIcoByOrder: failed reading
/// icosahedron file` (standard error) when it cannot be read.
pub fn read_ico_by_order(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    order: i32,
    rescale: f32,
) -> Result<Option<Mris>, Fatal> {
    let Some(home) = io
        .env
        .get("FREESURFER_HOME")
        .map(|h| h.to_string_lossy().into_owned())
    else {
        log::error_exit(g, io.err, ERROR_BADPARM, "FREESURFER_HOME must be defined")?;
        return Ok(None);
    };
    let trifile = format!("{home}/lib/bem/ic{order}.tri");
    let _ = writeln!(io.out, "   Reading icosahedron {trifile}");
    let scale = if rescale > 0.0 { rescale } else { 1.0 };
    let surf = ico_read_over_alloc(g, sg, io, dir, &trifile, 1.0, scale)?;
    if surf.is_none() {
        let _ = writeln!(
            io.err,
            "ERROR: ReadIcoByOrder: failed reading icosahedron file"
        );
    }
    Ok(surf)
}
