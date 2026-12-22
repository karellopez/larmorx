// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The midline freeze of the surface placement (`utils/mrisurf.cpp` 358-882, queue item 3.5-08,
//! relay 78 of track D): `MRISripMidline`, which rips the vertices a segmentation shows beside
//! non-cortical tissue (the callosum, the ventricles, the deep gray matter), and
//! `MRIcomputeLabelNormal`, the mean normal of a label's edge near a voxel.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mris-place-surface.md`): FS-1549 (an annotation whose colour table
//! has no `entorhinal`: every vertex whose colour the table does not hold passes for entorhinal),
//! FS-1550 (one without `unknown`: the clusters' fraction is taken against memory never written).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1549, FS_1550};
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_freesurfer_core::diag::diag_break;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::utils::{nint, stricmp};
use larmorx_freesurfer_io::colortab::{
    ctab_annotation_at_index, ctab_find_annotation, ctab_find_name,
};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_volume::cma;
use larmorx_freesurfer_volume::coords::sample_volume_nearest;
use larmorx_freesurfer_volume::sample::sample_volume;

use crate::aaa::SurfGlobals;
use crate::basemisc::count_ripped;
use crate::coords::Io;
use crate::cortexlabel::segment_marked;
use crate::discrete::{clear_marks, dilate_marked};
use crate::mris::{Mris, Vertex};
use crate::props11::vertex_to_voxel;
use crate::sras::mris_surface_ras_to_voxel_cached;
use crate::valmarks::{clear_mark2s, erode_marked, rip_marked, set_all_marks};

/// `GRAY_WHITE` (`include/mrisurf.h`): the white surface.
pub const GRAY_WHITE: i32 = 1;
/// `GRAY_CSF`: the pial surface.
pub const GRAY_CSF: i32 = 2;

/// `printf`'s `%2.2f`.
fn f22(v: f64) -> String {
    cfmt::pad(&cfmt::f(v, 2), 2)
}

/// `MRIcomputeLabelNormal(mri_aseg, x0, y0, z0, label, whalf, &nx, &ny, &nz, use_abs)`: over the
/// voxels of `label` in the window of `whalf` voxels around the point (the boundary index tables
/// repeat the edge), each of the six face neighbours of another label adds its direction (its
/// absolute value with `use_abs`); the mean, scaled to length 1 (0 where no edge was found).
#[allow(clippy::too_many_arguments)]
pub fn compute_label_normal(
    g: &mut Globals,
    err: &mut dyn Write,
    mri_aseg: &Mri,
    x0: i32,
    y0: i32,
    z0: i32,
    label: i32,
    whalf: i32,
    use_abs: bool,
) -> Result<[f64; 3], Fatal> {
    // `mri->xi[i]` (the tables' edges, 500 voxels away, are never reached from a voxel whose
    // label was read)
    let clamp = |i: i32, n: i32| i.clamp(0, (n - 1).max(0));
    let (w, h, d) = (mri_aseg.vg.width, mri_aseg.vg.height, mri_aseg.vg.depth);
    let mut n = [0.0f64; 3];
    let mut nvox = 0i32;
    let mut at = |g: &mut Globals, x: i32, y: i32, z: i32| -> Result<i32, Fatal> {
        let v = mri_get_vox_val(g, err, mri_aseg, x, y, z, 0, 0)?;
        Ok(float_to_int(g, f64::from(v), "MRIcomputeLabelNormal"))
    };
    for xk in -whalf..=whalf {
        let xi = clamp(x0 + xk, w);
        for yk in -whalf..=whalf {
            let yi = clamp(y0 + yk, h);
            for zk in -whalf..=whalf {
                let zi = clamp(z0 + zk, d);
                if at(g, xi, yi, zi)? != label {
                    continue;
                }
                for (dx, dy, dz) in [
                    (-1, 0, 0),
                    (0, -1, 0),
                    (0, 0, -1),
                    (0, 0, 1),
                    (0, 1, 0),
                    (1, 0, 0),
                ] {
                    let v = at(
                        g,
                        clamp(xi + dx, w),
                        clamp(yi + dy, h),
                        clamp(zi + dz, d),
                    )?;
                    if v != label {
                        nvox += 1;
                        for (s, c) in n.iter_mut().zip([dx, dy, dz]) {
                            *s += f64::from(if use_abs { c.abs() } else { c });
                        }
                    }
                }
            }
        }
    }
    if nvox > 0 {
        for s in &mut n {
            *s /= f64::from(nvox);
        }
    }
    let mag = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if mag > 0.0 {
        for s in &mut n {
            *s /= mag;
        }
    }
    Ok(n)
}

/// The label of the segmentation `d` millimetres from the vertex along `dir`
/// (`MRISsurfaceRASToVoxelCached`, `MRIsampleVolumeType(SAMPLE_NEAREST)`, `nint`), and the voxel.
#[allow(clippy::too_many_arguments)]
fn label_at(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    seg: &Mri,
    p: [f64; 3],
) -> Result<(i32, [f64; 3]), Fatal> {
    let v = mris_surface_ras_to_voxel_cached(g, sg, io, mris, seg, p[0], p[1], p[2])?;
    let (_, val) = sample_volume_nearest(g, io.err, seg, v[0], v[1], v[2]);
    Ok((nint(g, val), v))
}

/// The point `d` millimetres outward along the vertex's normal, in `double`.
pub fn outward(v: &Vertex, d: f64) -> [f64; 3] {
    [
        f64::from(v.x) + d * f64::from(v.nx),
        f64::from(v.y) + d * f64::from(v.ny),
        f64::from(v.z) + d * f64::from(v.nz),
    ]
}

/// The point `d` millimetres inward (`v->x - d * v->nx`).
fn inward(v: &Vertex, d: f64) -> [f64; 3] {
    [
        f64::from(v.x) - d * f64::from(v.nx),
        f64::from(v.y) - d * f64::from(v.ny),
        f64::from(v.z) - d * f64::from(v.nz),
    ]
}

/// The labels, outward or inward, that never bound the cortex of this hemisphere: the other
/// hemisphere's white matter, the ventricles, the vessels, the chiasm, the choroid plexus, the
/// deep gray matter but the putamen, the callosum, the brain stem; with `accumbens` the
/// accumbens too.
fn beside_midline(label: i32, contra_wm: i32, accumbens: bool) -> bool {
    use cma::*;
    label == contra_wm
        || [
            Left_Lateral_Ventricle,
            Left_vessel,
            Right_vessel,
            Optic_Chiasm,
            Left_choroid_plexus,
            Right_choroid_plexus,
            Third_Ventricle,
            Right_Lateral_Ventricle,
            Left_Caudate,
            Right_Caudate,
            Left_Pallidum,
            Right_Pallidum,
            Right_Thalamus_Proper,
            Left_Thalamus_Proper,
            Brain_Stem,
            Left_VentralDC,
            Right_VentralDC,
        ]
        .contains(&label)
        || is_cc(label)
        || (accumbens && is_accumbens(label))
}

/// The hypointensities the outward search takes for the white surface (the segmentation's "future"
/// signal abnormalities are not among them; the inward one takes `IS_WMSA`).
const HYPO: [i32; 5] = [
    cma::WM_hypointensities,
    cma::Left_WM_hypointensities,
    cma::Right_WM_hypointensities,
    cma::Left_non_WM_hypointensities,
    cma::Right_non_WM_hypointensities,
];

/// Where a vertex's search ends: what `MRISripMidline`'s loops leave in it.
#[derive(Clone, Copy, Default)]
struct Freeze {
    marked: bool,
    marked2: bool,
    val2: bool,
    /// the brain's intensity at the vertex, with `d` 0
    val: Option<f32>,
    /// `d` 0 without a value
    d0: bool,
}

/// `MRISripMidline(mris, mri_aseg, mri_brain, hemi, which, fix_mtl)`: the unripped vertices whose
/// surroundings in the segmentation are not this hemisphere's cortex are marked, the marks closed
/// (dilated and eroded 3 times), their clusters of less than 5 vertices and (with an annotation)
/// those less than 60 % `unknown` unmarked, and the marked vertices ripped. `which` is
/// [`GRAY_WHITE`] or [`GRAY_CSF`] (the accumbens, the lesions, the putamen and the insula count for
/// the white surface only). A frozen vertex's `val` is the brain's intensity at it and its `d` 0;
/// `marked2` marks the ones beside a lesion; every `marked` ends 0. `name` is
/// `cma_label_to_name` (fs.gca's, for the diagnostic vertex's lines).
///
/// The distances are FreeSurfer's: each vertex's normal outward to 2 mm in steps of 0.5 (ending
/// at this hemisphere's cortex), inward to 2 mm, and for the white surface 10 mm along the third
/// surface axis for the putamen above the vertex.
#[allow(clippy::too_many_arguments)]
pub fn rip_midline(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    aseg: &Mri,
    brain: &Mri,
    hemi: &str,
    which: i32,
    fix_mtl: bool,
    name: fn(i32) -> &'static str,
) -> Result<i32, Fatal> {
    let _ = writeln!(
        io.out,
        "Entering: MRISripMidline(): inhibiting deformation at non-cortical midline structures...\n  which={which}, fix_mtl={}, using annot = {}\n#FML0# MRISripMidline(): nripped={}",
        i32::from(fix_mtl),
        i32::from(mris.ct.is_some()),
        count_ripped(mris)
    );
    let _ = io.out.flush();
    let lh = stricmp(g, hemi, "lh") == 0;
    let (contra_wm, wm, gm) = if lh {
        (
            cma::Right_Cerebral_White_Matter,
            cma::Left_Cerebral_White_Matter,
            cma::Left_Cerebral_Cortex,
        )
    } else {
        (
            cma::Left_Cerebral_White_Matter,
            cma::Right_Cerebral_White_Matter,
            cma::Right_Cerebral_Cortex,
        )
    };
    clear_marks(mris);
    clear_mark2s(mris);

    let entorhinal = match mris.ct.as_ref() {
        Some(ct) => ctab_find_name(g, ct, b"entorhinal"),
        None => -1,
    };
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.marked2 > 0 {
            mris.vertex_mut(vno).marked = 1;
            continue;
        }
        let diag = vno as i32 == g.gdiag_no;
        if let Some(ct) = mris.ct.as_ref() {
            let index = ctab_find_annotation(ct, v.annotation);
            if diag {
                let _ = writeln!(
                    io.out,
                    "vno {vno}: annotation {:x}, index {index}, EC {entorhinal}",
                    v.annotation
                );
                diag_break();
            }
            if index == entorhinal {
                if index != -1 {
                    continue;
                }
                g.notices.add(
                    &FS_1549,
                    "MRISripMidline: the annotation's colour table has no entorhinal: FreeSurfer takes every vertex whose colour the table does not hold for entorhinal and never freezes it",
                );
                if g.notices.reproduce() {
                    continue;
                }
            }
        } else if diag {
            let _ = writeln!(
                io.out,
                "vno {vno}: annotation {:x}, index 0, EC {entorhinal}",
                v.annotation
            );
        }
        let f = one_vertex(
            g, sg, io, mris, aseg, brain, vno, which, fix_mtl, contra_wm, wm, gm, diag, name,
        )?;
        let v = mris.vertex_mut(vno);
        if f.marked2 {
            v.marked2 = 1;
        }
        if f.val2 {
            v.val2 = 1.0;
        }
        if let Some(x) = f.val {
            v.val = x;
        }
        if f.val.is_some() || f.d0 {
            v.d = 0.0;
        }
        if f.marked {
            v.marked = 1;
        }
    }
    let gv = usize::try_from(g.gdiag_no).ok().filter(|&n| n < nv);
    if let Some(n) = gv {
        let v = mris.vertex(n);
        let index = mris
            .ct
            .as_ref()
            .map_or(-1, |ct| ctab_find_annotation(ct, v.annotation));
        let _ = writeln!(
            io.out,
            "v {n}: ripflag = {} before connected components, annot {} ({index})",
            v.marked, v.annotation
        );
        diag_break();
    }

    dilate_marked(mris, 3);
    erode_marked(mris, 3);
    let labels = segment_marked(g, io, mris, 1.0)?;
    let gv = gv.filter(|&n| n > 0);
    if let Some(n) = gv {
        let _ = writeln!(
            io.out,
            "v {n}: ripflag = {} after morphology",
            mris.vertex(n).marked
        );
    }
    let unknown = match mris.ct.as_ref() {
        Some(ct) => Some(ctab_find_name(g, ct, b"unknown")),
        None => None,
    };
    for (n, l) in labels.iter().enumerate() {
        let pts = &l.lv[..usize::try_from(l.n_points).unwrap_or(0)];
        if l.n_points < 5 {
            // (`omp_get_thread_num()` outside a parallel region)
            let _ = writeln!(
                io.out,
                "removing {} vertices from ripped group in thread:0",
                l.n_points
            );
            for p in pts {
                mris.vertex_mut(p.vno as usize).marked = 0;
            }
        }
        let Some(index) = unknown else { continue };
        let annotation = match mris.ct.as_ref() {
            Some(ct) => ctab_annotation_at_index(g, io.err, ct, index).ok(),
            None => None,
        };
        if annotation.is_none() {
            g.notices.add(
                &FS_1550,
                "MRISripMidline: the annotation's colour table has no unknown: FreeSurfer compares each cluster with a number never written (only vertices without a colour count as unknown here)",
            );
        }
        let count = pts
            .iter()
            .filter(|p| {
                let v = mris.vertex(p.vno as usize);
                (Some(v.annotation) == annotation || v.annotation == 0) && v.marked2 == 0
            })
            .count();
        let pct = count as f64 / f64::from(l.n_points);
        if pct < 0.6 {
            let _ = writeln!(
                io.out,
                "deleting segment {n} with {} points - only {}% unknown, v={}",
                l.n_points,
                f22(100.0 * pct),
                pts[0].vno
            );
            for p in pts {
                let v = mris.vertex_mut(p.vno as usize);
                if v.marked2 == 0 {
                    v.marked = 0;
                    if p.vno == g.gdiag_no {
                        let _ = writeln!(
                            io.out,
                            "removing mark from v {} due to non-unknown aparc",
                            p.vno
                        );
                    }
                }
            }
        }
    }
    if let Some(n) = gv {
        let _ = writeln!(
            io.out,
            "v {n}: ripflag = {} after connected components",
            mris.vertex(n).marked
        );
    }
    rip_marked(mris);
    let (mut nmarked, mut nmarked2, mut nripped) = (0, 0, 0);
    for vno in 0..nv {
        let v = mris.vertex(vno);
        nmarked += i32::from(v.marked != 0);
        nmarked2 += i32::from(v.marked2 != 0);
        nripped += i32::from(v.ripflag != 0);
    }
    let _ = writeln!(
        io.out,
        "#FML# MRISripMidline(): nmarked={nmarked}, nmarked2={nmarked2}, nripped={nripped}"
    );
    let _ = io.out.flush();
    set_all_marks(mris, 0);
    Ok(NO_ERROR)
}

/// The three searches of [`rip_midline`] for one unripped vertex (its position and normal are
/// read, nothing is stored).
#[allow(clippy::too_many_arguments)]
fn one_vertex(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    aseg: &Mri,
    brain: &Mri,
    vno: usize,
    which: i32,
    fix_mtl: bool,
    contra_wm: i32,
    wm: i32,
    gm: i32,
    diag: bool,
    name: fn(i32) -> &'static str,
) -> Result<Freeze, Fatal> {
    let white = which == GRAY_WHITE;
    let v = mris.vertex(vno);
    let mut f = Freeze::default();
    // the brain's intensity at the vertex itself, as `v->val` keeps it (the segmentation's
    // voxel, read in the brain's volume)
    let mut at_vertex: Option<f32> = None;
    let mut here = |g: &mut Globals, sg: &mut SurfGlobals, io: &mut Io| -> Result<f32, Fatal> {
        if let Some(x) = at_vertex {
            return Ok(x);
        }
        let [x, y, z] = vertex_to_voxel(g, sg, io, mris, v, aseg)?;
        let mut val = 0.0;
        sample_volume(g, io.err, brain, x, y, z, &mut val);
        at_vertex = Some(val as f32);
        Ok(val as f32)
    };

    // outward
    for k in 0..=4 {
        let d = f64::from(k) * 0.5;
        let (label, _) = label_at(g, sg, io, mris, aseg, outward(v, d))?;
        if diag {
            let _ = writeln!(
                io.out,
                "vno {vno}: dist {} - {} ({label})",
                f22(d),
                name(label)
            );
            diag_break();
        }
        if d > 0.0 && label == gm {
            break;
        }
        let lesion = label == cma::Left_Lesion || label == cma::Right_Lesion;
        if beside_midline(label, contra_wm, white)
            || (white && (lesion || HYPO.contains(&label)))
            || (fix_mtl && (cma::is_hippo(label) || cma::is_amygdala(label)))
        {
            if lesion || cma::is_wmsa(label) {
                f.marked2 = true;
            }
            f.val = Some(here(g, sg, io)?);
            f.marked = true;
        }
    }

    if diag {
        let [x, y, z] = vertex_to_voxel(g, sg, io, mris, v, aseg)?;
        let (_, val) = sample_volume_nearest(g, io.err, aseg, x, y, z);
        if cma::is_putamen(nint(g, val)) {
            let _ = writeln!(
                io.out,
                "vno={vno}, putamen label: running compute_label_normal"
            );
        }
    }

    // inward, for the white surface: the lesions, and the putamen, the accumbens and the claustrum
    // beside the insula
    if white {
        for k in 0..=4 {
            let d = f64::from(k) * 0.5;
            let (label, [xv, yv, zv]) = label_at(g, sg, io, mris, aseg, inward(v, d))?;
            if diag {
                let _ = writeln!(
                    io.out,
                    "vno {vno}: dist {} - {} ({label})",
                    f22(-d),
                    name(label)
                );
                diag_break();
            }
            if d < 1.0
                && (label == cma::Left_Lesion
                    || label == cma::Right_Lesion
                    || cma::is_wmsa(label))
            {
                f.marked = true;
                f.marked2 = true;
            }
            if cma::is_putamen(label) || cma::is_accumbens(label) || cma::is_claustrum(label) {
                let [nx, ny, nz] =
                    compute_label_normal(g, io.err, aseg, xv as i32, yv as i32, zv as i32, label, 3, true)?;
                if nx.abs() > ny.abs() && nx.abs() > nz.abs() {
                    let what = if cma::is_accumbens(label) {
                        f.d0 = true;
                        "accumbens on midline"
                    } else {
                        f.val = Some(here(g, sg, io)?);
                        "putamen/claustrum in insula"
                    };
                    f.marked = true;
                    if diag {
                        let _ = writeln!(io.out, "marking vertex {vno} as adjacent to {what}");
                    }
                    break;
                }
            }
        }
    }

    // inward, for both surfaces
    for k in 0..=4 {
        let d = f64::from(k) * 0.5;
        let (label, _) = label_at(g, sg, io, mris, aseg, inward(v, d))?;
        if d < 1.1 && (label == wm || label == gm) {
            break;
        }
        if which == GRAY_CSF
            && d < 1.0
            && (label == cma::Left_Lesion || label == cma::Right_Lesion || cma::is_wmsa(label))
        {
            f.val2 = true;
        }
        if beside_midline(label, contra_wm, white)
            || (white && d < 1.1 && cma::is_putamen(label))
        {
            if (label == cma::Left_Lateral_Ventricle || label == cma::Right_Lateral_Ventricle)
                && d > 1.0
            {
                break;
            }
            f.val = Some(here(g, sg, io)?);
            f.marked = true;
        }
    }

    // the putamen above the vertex (the third surface axis), for the white surface
    if white {
        let (mut adjacent, mut total, mut nvox) = (false, 0, 0);
        for k in 0..=20 {
            let d = f64::from(k) * 0.5;
            let p = [f64::from(v.x), f64::from(v.y), f64::from(v.z) + d];
            let (label, _) = label_at(g, sg, io, mris, aseg, p)?;
            if cma::is_putamen(label) {
                nvox += 1;
                if d < 1.5 {
                    adjacent = true;
                }
            }
            total += 1;
        }
        if adjacent && f64::from(nvox) / f64::from(total) > 0.5 {
            let [x, y, z] = vertex_to_voxel(g, sg, io, mris, v, aseg)?;
            let (_, val) = sample_volume_nearest(g, io.err, aseg, x, y, z);
            let label = nint(g, val);
            let [nx, ny, nz] =
                compute_label_normal(g, io.err, aseg, x as i32, y as i32, z as i32, label, 3, true)?;
            if ny > 0.0 && ny.abs() > nx.abs() && ny.abs() > nz.abs() {
                f.val = Some(here(g, sg, io)?);
                f.marked = true;
            }
        }
    }
    Ok(f)
}
