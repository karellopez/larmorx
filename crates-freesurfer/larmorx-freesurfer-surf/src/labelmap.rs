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

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1453, FS_1498, FS_1500, FS_1502};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_UNSUPPORTED, Fatal, NO_ERROR};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_io::label::{
    LABEL_COORDS_SCANNER_RAS, LABEL_COORDS_TKREG_RAS, Label, label_alloc, label_remove_duplicates,
};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri, mri_alloc_header, use_vol_geom_to_mri};
use larmorx_freesurfer_mri::vol_geom::world_to_voxel;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;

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

/// `MaskSurfLabel(lbl, SurfMask, thresh, masksign, frame)`: a new label (`LabelAlloc` with the
/// label's subject name: `SUBJECTS_DIR` must be set) of the points whose vertex's mask value (one
/// voxel per vertex, frame `frame`; its absolute value for `abs`, its negative for `neg`) is not
/// below `thresh`, in order. `None` after (on standard output) `ERROR:  MaskSurfLabel: specified
/// frame <f> is greater than the number of frame <n>` for a frame the mask does not have, `ERROR:
/// MaskSurfLabel: all label vertices are 0, proably` and `       not a label created from a
/// surface` when every point's vertex is 0, `ERROR: MaskSurfLabel: label vertex <k> has vno <v>
/// which is larger than the number of vertices <n> in mask` at a point beyond the mask, or
/// `WARNING: MaskSurfLabel: no overlap between label and mask` when no point is kept.
///
/// **FS-1498:** FreeSurfer gives a kept point the position and statistic of the label's point at
/// the kept count (its vertex number its own); by default each point keeps its own (`reproduce`:
/// FreeSurfer's), noted when they differ.
#[allow(clippy::too_many_arguments)]
pub fn mask_surf_label(
    g: &mut Globals,
    env: &Environment,
    out: &mut dyn Write,
    err: &mut dyn Write,
    lbl: &Label,
    mask: &Mri,
    thresh: f32,
    masksign: &str,
    frame: i32,
) -> Result<Option<Label>, Fatal> {
    if frame >= mask.nframes {
        let _ = writeln!(
            out,
            "ERROR:  MaskSurfLabel: specified frame {frame} is greater than the number of frame {}",
            mask.nframes
        );
        return Ok(None);
    }
    let np = usize::try_from(lbl.n_points).unwrap_or(0).min(lbl.lv.len());
    if !lbl.lv[..np].iter().any(|lv| lv.vno != 0) {
        let _ = writeln!(out, "ERROR: MaskSurfLabel: all label vertices are 0, proably");
        let _ = writeln!(out, "       not a label created from a surface");
        return Ok(None);
    }
    let mut msk = label_alloc(
        g,
        env,
        err,
        lbl.n_points,
        Some(&lbl.subject_name),
        Some(b"labelfilenamehere"),
    )?;
    msk.n_points = lbl.n_points;
    let mut noverlap = 0usize;
    let mut moved = 0usize;
    for (n, lv) in lbl.lv[..np].iter().enumerate() {
        let vno = lv.vno;
        if vno >= mask.width {
            let _ = writeln!(
                out,
                "ERROR: MaskSurfLabel: label vertex {n} has vno {vno} which is larger than the number of vertices {} in mask",
                mask.width
            );
            return Ok(None);
        }
        let mut maskval = mri_get_vox_val(g, err, mask, vno, 0, 0, frame, 0)?;
        if masksign == "abs" {
            maskval = maskval.abs();
        }
        if masksign == "neg" {
            maskval = -maskval;
        }
        if maskval < thresh {
            continue;
        }
        let src = if g.notices.reproduce() {
            &lbl.lv[noverlap]
        } else {
            lv
        };
        if noverlap != n {
            let o = &lbl.lv[noverlap];
            if (o.x, o.y, o.z, o.stat) != (lv.x, lv.y, lv.z, lv.stat) {
                moved += 1;
            }
        }
        let (x, y, z, stat) = (src.x, src.y, src.z, src.stat);
        let d = &mut msk.lv[noverlap];
        d.vno = vno;
        (d.x, d.y, d.z, d.stat) = (x, y, z, stat);
        noverlap += 1;
    }
    if moved > 0 {
        g.notices.add(
            &FS_1498,
            format!(
                "MaskSurfLabel: {moved} kept points take another point's position and statistic in FreeSurfer"
            ),
        );
    }
    if noverlap == 0 {
        let _ = writeln!(
            out,
            "WARNING: MaskSurfLabel: no overlap between label and mask"
        );
        return Ok(None);
    }
    msk.n_points = noverlap as i32;
    Ok(Some(msk))
}

/// What [`label_bary_fill`] ended with.
pub enum BaryFill {
    /// The filled label.
    Label(Label),
    /// The label's mask failed (a point beyond the surface's vertices; its message printed):
    /// FreeSurfer then crashes.
    NoMask,
    /// FS-1502, `reproduce`: a point at a negative vertex made FreeSurfer write before the mask's
    /// memory, and glibc aborts when the mask is freed (its message printed; status 134).
    Aborted,
}

/// glibc 2.35's message when FreeSurfer frees the mask it wrote before (FS-1502; measured with a
/// mask of fewer than 32,768 vertices, kept in the heap).
pub const MASK_CORRUPTED: &str = "double free or corruption (out)\n";

/// `LabelBaryFill(mris, srclabel, delta)`: the points of every face that has a corner in the label
/// (`MRISlabel2Mask`, a corner's mask value at least 0.5) at the barycentric weights `l1`, `l2` from
/// 0 by 0.1 (`double` sums, while not above 1; pairs whose sum is above 1 left out), `l3 = 1 - (l1
/// + l2)`, each point `l1 v1 + l2 v2 + l3 v3` of the face's corners' current positions in `double`,
/// stored as `float`; faces in order, `l1` outer. A new label (`LabelAlloc` with the label's
/// subject name: `SUBJECTS_DIR` must be set) of exactly those points (vertex -1, statistic 0).
///
/// **FS-1500:** FreeSurfer's step is always 0.1, whatever `delta` asks; by default the step is
/// `delta` (`reproduce`: 0.1), noted when they differ. **FS-1502:** a label point at a negative
/// vertex (a volume label's) is written before the mask's memory by FreeSurfer, and glibc aborts
/// the program when the mask is freed; by default such points are left out of the mask
/// (`reproduce`: the abort, [`BaryFill::Aborted`]). A step that is not above 0 or is not a
/// number would never end: larmorx stops with an error in both modes (`Err(Fatal::Exit(1))`).
#[allow(clippy::too_many_arguments)]
pub fn label_bary_fill(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    srclabel: &Label,
    delta: f64,
) -> Result<BaryFill, Fatal> {
    let step = if delta == 0.1 {
        0.1
    } else {
        g.notices.add(
            &FS_1500,
            format!("LabelBaryFill: a step of {delta}: FreeSurfer's step is always 0.1"),
        );
        if g.notices.reproduce() { 0.1 } else { delta }
    };
    if step.is_nan() || step <= 0.0 {
        let _ = writeln!(
            io.err,
            "ERROR: LabelBaryFill: a step of {delta} never ends"
        );
        return Err(Fatal::Exit(1));
    }
    // about (1 / step + 2)^2 / 2 weights a face: a step that would make more points than a
    // label holds is an error (only reachable with the corrected step)
    let per_face = (1.0 / step + 2.0).powi(2) / 2.0;
    if per_face * f64::from(mris.nfaces.max(1)) > f64::from(i32::MAX) {
        let _ = writeln!(
            io.err,
            "ERROR: LabelBaryFill: a step of {delta} makes more points than a label holds"
        );
        return Err(Fatal::Exit(1));
    }
    let mask = match crate::labelsurf::mris_label2mask(g, io, mris, srclabel, None, 0, false)? {
        larmorx_freesurfer_core::ret::Ret::New(m) => m,
        _ => return Ok(BaryFill::NoMask),
    };
    let np = usize::try_from(srclabel.n_points)
        .unwrap_or(0)
        .min(srclabel.lv.len());
    let negative = srclabel.lv[..np].iter().filter(|lv| lv.vno < 0).count();
    if negative > 0 {
        g.notices.add(
            &FS_1502,
            format!(
                "LabelBaryFill: {negative} label points at a negative vertex: FreeSurfer writes before the mask's memory and glibc aborts when it is freed (status 134); larmorx leaves them out of the mask"
            ),
        );
        if g.notices.reproduce() {
            let _ = io.err.write_all(MASK_CORRUPTED.as_bytes());
            return Ok(BaryFill::Aborted);
        }
    }
    let weights = || {
        let mut w = Vec::new();
        let mut l1 = 0.0f64;
        while l1 <= 1.0 {
            let mut l2 = 0.0f64;
            while l2 <= 1.0 {
                if l1 + l2 <= 1.0 {
                    w.push((l1, l2));
                }
                l2 += step;
            }
            l1 += step;
        }
        w
    };
    let w = weights();
    let mut inside = Vec::new();
    for k in 0..usize::try_from(mris.nfaces).unwrap_or(0) {
        let f = mris.face(k);
        let mut ok = false;
        for &v in f.v.iter() {
            if mri_get_vox_val(g, io.err, &mask, v, 0, 0, 0, 0)? < 0.5 {
                continue;
            }
            ok = true;
            break;
        }
        if ok {
            inside.push(k);
        }
    }
    let total = (w.len() as i32).wrapping_mul(inside.len() as i32);
    let mut out = label_alloc(
        g,
        io.env,
        io.err,
        total,
        Some(&srclabel.subject_name),
        None,
    )?;
    out.n_points = total;
    let mut nth = 0usize;
    for &k in &inside {
        let f = mris.face(k);
        let (v1, v2, v3) = (
            mris.vertex(f.v[0] as usize),
            mris.vertex(f.v[1] as usize),
            mris.vertex(f.v[2] as usize),
        );
        for &(l1, l2) in &w {
            let l3 = 1.0 - (l1 + l2);
            let x = l1 * f64::from(v1.x) + l2 * f64::from(v2.x) + l3 * f64::from(v3.x);
            let y = l1 * f64::from(v1.y) + l2 * f64::from(v2.y) + l3 * f64::from(v3.y);
            let z = l1 * f64::from(v1.z) + l2 * f64::from(v2.z) + l3 * f64::from(v3.z);
            if let Some(lv) = out.lv.get_mut(nth) {
                (lv.x, lv.y, lv.z) = (x as f32, y as f32, z as f32);
            }
            nth += 1;
        }
    }
    Ok(BaryFill::Label(out))
}
