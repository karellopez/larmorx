// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A GCA morph made from an atlas, as `mri_ca_register` makes it (track A's relay 64 of
//! FreeSurfer's foundations; wave 3.3's `mri_ca_register`): `GCAMinit` with an atlas
//! (gcamorph.cpp 1417-1678), `GCAMcomputeMaxPriorLabels` (7227), `GCAMsetStatus` (7971),
//! `GCAMsetLabelStatus` (7989), and from gca.cpp `GCAsetVolGeom` (222) and `GCAunifyVariance`
//! (10922).
//!
//! Each node of the morph sits on a point of the atlas's prior grid: it takes the label with the
//! largest prior there (the last of equal priors), that label's class at the point's atlas node
//! (or, when the node has none, the nearest node's with training samples:
//! `GCAfindClosestValidGC`), and its position in the image (the prior point through the atlas's
//! template and the inverse of the voxel-to-voxel transform, in `float`). A node's class is a
//! [`GcRef`] into the atlas: the atlas is passed beside the morph to the functions that read it.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_1349;
use larmorx_core::math::Libm;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{matrix_copy, mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_ops::matrix_determinant;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_mri::lta::{LINEAR_VOX_TO_VOX, MORPH_3D_TYPE};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc};
use larmorx_freesurfer_mri::vol_geom::VolGeom;
use larmorx_freesurfer_mri::voxel::{PlainVoxels, mri_set_vox_val};
use larmorx_freesurfer_volume::cma::MAX_CMA_LABEL;
use larmorx_freesurfer_volume::sample::sample_volume;
use larmorx_freesurfer_volume::vgeom::get_vol_geom;

use crate::covar::covariance_determinant;
use crate::gca::{Gc1d, Gca, gca_prior_to_node};
use crate::gcam::{
    GCAM_AREA_INVALID, GCAM_POSITION_INVALID, GCAM_VALID, GCAM_VOX, GcRef, Gcam,
    ORIGINAL_POSITIONS, SAVED_ORIGINAL_POSITIONS, cma_label_to_name,
    gcam_compute_metric_properties, gcam_compute_original_properties, gcam_copy_node_positions,
};
use crate::gcam_energy::GCAM_NEVER_USE_LIKELIHOOD;
use crate::regional::gca_compute_conditional_log_density;
use crate::samples::{
    gca_find_closest_valid_gc, load_vals, prior_to_source_matrix, prior_to_source_voxel_float,
    prior_to_template_matrix,
};
use crate::transform::{Transform, transform_invert, transform_sample};

/// `MIN_VAR` (gca.cpp): the variance `GCAunifyVariance` gives every class.
pub const MIN_VAR: f32 = 25.0;

/// Where each class of an atlas lives, to turn a class found by address (a `&Gc1d` from the
/// searches) into the [`GcRef`] a morph node keeps: the start of every node's classes, sorted.
pub struct GcLocator {
    starts: Vec<(usize, u32, usize)>,
}

impl GcLocator {
    /// The table of `gca`'s nodes (built once; the atlas's classes never move afterwards).
    pub fn new(gca: &Gca) -> GcLocator {
        let mut starts: Vec<(usize, u32, usize)> = gca
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.gcs.is_empty())
            .map(|(i, n)| (n.gcs.as_ptr() as usize, i as u32, n.gcs.len()))
            .collect();
        starts.sort_unstable();
        GcLocator { starts }
    }

    /// The reference of a class of the atlas the table was built from.
    pub fn locate(&self, gc: &Gc1d) -> GcRef {
        let a = gc as *const Gc1d as usize;
        let i = self.starts.partition_point(|s| s.0 <= a);
        assert!(i > 0, "a class outside the atlas");
        let (start, node, len) = self.starts[i - 1];
        let n = (a - start) / std::mem::size_of::<Gc1d>();
        assert!(n < len, "a class outside the atlas");
        GcRef { node, n: n as u32 }
    }
}

/// The class a [`GcRef`] names.
pub fn gc_of(gca: &Gca, r: GcRef) -> &Gc1d {
    &gca.nodes[r.node as usize].gcs[r.n as usize]
}

/// `GCAfindGC` at a node, as a reference: the class of `label` among the node's first `nlabels`
/// (none outside the node grid, as [`Gca::node`]'s empty node).
pub fn gca_find_gc_ref(gca: &Gca, xn: i32, yn: i32, zn: i32, label: i32) -> Option<GcRef> {
    if xn < 0
        || yn < 0
        || zn < 0
        || xn >= gca.node_width
        || yn >= gca.node_height
        || zn >= gca.node_depth
    {
        return None;
    }
    let idx = ((xn as usize * gca.node_height as usize) + yn as usize) * gca.node_depth as usize
        + zn as usize;
    let node = gca.nodes.get(idx)?;
    let nl = (node.nlabels.max(0) as usize).min(node.labels.len());
    (0..nl)
        .find(|&n| i32::from(node.labels[n]) == label)
        .filter(|&n| n < node.gcs.len())
        .map(|n| GcRef {
            node: idx as u32,
            n: n as u32,
        })
}

/// `GCAfindPriorGC(gca, xp, yp, zp, label)` as a reference.
pub fn gca_find_prior_gc_ref(
    g: &mut Globals,
    gca: &Gca,
    xp: i32,
    yp: i32,
    zp: i32,
    label: i32,
) -> Option<GcRef> {
    let n = gca_prior_to_node(g, gca, [xp, yp, zp]);
    gca_find_gc_ref(gca, n[0], n[1], n[2], label)
}

/// `GCAfindClosestValidGC(gca, xn, yn, zn, label, 0)` as a reference.
#[allow(clippy::too_many_arguments)]
fn closest_valid_gc_ref(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
    loc: &GcLocator,
    n: [i32; 3],
    label: i32,
) -> Result<Option<GcRef>, Fatal> {
    let found = gca_find_closest_valid_gc(g, out, err, gca, n[0], n[1], n[2], label, false)?;
    Ok(found.map(|gc| loc.locate(gc)))
}

/// `GCAsetVolGeom(gca, vg)`: the atlas's extent, voxel sizes, direction cosines and centre into
/// `vg` (its other fields kept), `valid` 1.
pub fn gca_set_vol_geom(gca: &Gca, vg: &mut VolGeom) {
    vg.width = gca.width;
    vg.height = gca.height;
    vg.depth = gca.depth;
    vg.xsize = gca.xsize;
    vg.ysize = gca.ysize;
    vg.zsize = gca.zsize;
    vg.x_r = gca.x_r;
    vg.y_r = gca.y_r;
    vg.z_r = gca.z_r;
    vg.x_a = gca.x_a;
    vg.y_a = gca.y_a;
    vg.z_a = gca.z_a;
    vg.x_s = gca.x_s;
    vg.y_s = gca.y_s;
    vg.z_s = gca.z_s;
    vg.c_r = gca.c_r;
    vg.c_a = gca.c_a;
    vg.c_s = gca.c_s;
    vg.valid = 1;
}

/// `GCAunifyVariance(gca)`: every class of every node gets the covariance `MIN_VAR` times the
/// identity (the upper triangle, row by row: `MIN_VAR` on the diagonal, 0 elsewhere). `NO_ERROR`.
pub fn gca_unify_variance(gca: &mut Gca) -> i32 {
    let ni = gca.ninputs.max(0) as usize;
    for node in &mut gca.nodes {
        let nl = (node.nlabels.max(0) as usize).min(node.gcs.len());
        for gc in &mut node.gcs[..nl] {
            let mut v = 0;
            for r in 0..ni {
                for c in r..ni {
                    gc.covars[v] = if r == c { MIN_VAR } else { 0.0 };
                    v += 1;
                }
            }
        }
    }
    NO_ERROR
}

/// `GCAMsetStatus(gcam, status)`: every node's status. `NO_ERROR`.
pub fn gcam_set_status(gcam: &mut Gcam, status: i32) -> i32 {
    for n in &mut gcam.nodes {
        n.status = status;
    }
    NO_ERROR
}

/// `GCAMsetLabelStatus(gcam, label, status)`: the status of every node with `label`. `NO_ERROR`.
pub fn gcam_set_label_status(gcam: &mut Gcam, label: i32, status: i32) -> i32 {
    for n in &mut gcam.nodes {
        if n.label == label {
            n.status = status;
        }
    }
    NO_ERROR
}

/// The label with the largest prior at prior point `(x, y, z)` (the last of equal priors, a prior
/// compared in `float` against `>=`), its index and prior; `(0, -1, 0)` with no labels. Labels at
/// or past `MAX_CMA_LABEL` print `invalid label <l> at (<x>, <y>, <z>) in prior volume` first.
fn max_prior(out: &mut dyn Write, gca: &Gca, x: i32, y: i32, z: i32) -> (i32, i32, f32) {
    let (mut max_p, mut max_n, mut max_label) = (0.0f32, -1i32, 0i32);
    if let Some(p) = gca.prior(x, y, z) {
        let nl = (p.nlabels.max(0) as usize)
            .min(p.labels.len())
            .min(p.priors.len());
        for n in 0..nl {
            let label = i32::from(p.labels[n]);
            if label >= MAX_CMA_LABEL {
                let _ = writeln!(
                    out,
                    "invalid label {label} at ({x}, {y}, {z}) in prior volume"
                );
            }
            if p.priors[n] >= max_p {
                max_n = n as i32;
                max_p = p.priors[n];
                max_label = label;
            }
        }
    }
    (max_label, max_n, max_p)
}

/// `GCAMinit(gcam, mri_image, gca, transform, relabel)` with an atlas and a voxel-to-voxel
/// transform (`mri_ca_register`'s call): the inputs are the image's frames and the image geometry
/// the image's; the transform is inverted for the image; the atlas geometry is the atlas's
/// (`GCAsetVolGeom`); a morph whose grid is not the atlas's prior grid ends the program
/// (`GCA_MORPH (w, h, d) must agree with GCA prior (w, h, d)` on standard error, then `Exiting
/// ....`). Each node: the label of largest prior, its index and prior, its class (at the point's
/// atlas node, else the nearest valid one), its node coordinates its own, its original and current
/// positions the prior point in the image (`float`), `log_p` 0, valid unless the atlas already
/// said otherwise. Then the labels again ([`gcam_compute_max_prior_labels`]; with `relabel`,
/// `GCAMcomputeLabels`, not ported yet), the affine matrix (a copy of the transform's, `det` its
/// determinant), the metric properties, each node's original areas its areas (a valid node with
/// neither area above 0 becomes `GCAM_AREA_INVALID`), the inverse index volumes on the image's
/// grid (the transform's sample of each voxel over the spacing), the original positions saved, the
/// original properties and the metric properties again; type `GCAM_VOX`. With `Gx`, `Gy`, `Gz` at
/// a node, `node(<x>,<y>,<z>) --> MRI (<ox>, <oy>, <oz>), label <name> (<l>) = <mean>` on standard
/// output. `NO_ERROR`.
#[allow(clippy::too_many_arguments)]
pub fn gcam_init(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gcam: &mut Gcam,
    mri_image: &Mri,
    gca: &Gca,
    loc: &GcLocator,
    transform: &mut Transform,
    relabel: bool,
) -> Result<i32, Fatal> {
    gcam.ninputs = mri_image.nframes;
    get_vol_geom(&mri_image.vg, &mut gcam.image);
    let (width, height, depth) = (gcam.width, gcam.height, gcam.depth);
    transform_invert(g, out, err, env, dir, transform, Some(mri_image))?;
    gca_set_vol_geom(gca, &mut gcam.atlas);
    gcam.geom_unset = false;
    if width != gca.prior_width || height != gca.prior_height || depth != gca.prior_depth {
        let _ = writeln!(
            err,
            "GCA_MORPH ({width}, {height}, {depth}) must agree with GCA prior ({}, {}, {})",
            gca.prior_width, gca.prior_height, gca.prior_depth
        );
        log::error_exit(g, err, ERROR_BADPARM, "Exiting ....\n")?;
    }
    gcam.spacing = gca.prior_spacing as i32;
    if transform.ttype != LINEAR_VOX_TO_VOX {
        let msg = format!(
            "GCAMinit: a transform of type {} is not ported yet (larmorx)",
            transform.ttype
        );
        log::error_exit(g, err, ERROR_BADPARM, &msg)?;
    }
    // GCAgetPriorToSourceVoxelMatrix: the same matrix for every point
    let p2t = prior_to_template_matrix(g, out, err, gca)?;
    let inv = transform.lta().inv_xforms[0]
        .m_l
        .clone()
        .expect("an inverted voxel-to-voxel transform");
    let m = prior_to_source_matrix(g, out, err, &inv, &p2t)?;
    let rows = rows4x4(&m).expect("a 4 x 4 real matrix");
    for x in 0..width.max(0) {
        for y in 0..height.max(0) {
            for z in 0..depth.max(0) {
                let (max_label, max_n, max_p) = max_prior(out, gca, x, y, z);
                let (_, [ox, oy, oz]) = prior_to_source_voxel_float(&rows, mri_image, [x, y, z]);
                let mut gc = gca_find_prior_gc_ref(g, gca, x, y, z, max_label);
                if gc.is_none() {
                    let n = gca_prior_to_node(g, gca, [x, y, z]);
                    gc = closest_valid_gc_ref(g, out, err, gca, loc, n, max_label)?;
                }
                let node = gcam.node_mut(x, y, z);
                node.xn = x;
                node.yn = y;
                node.zn = z;
                if x > 0 && x < width - 1 && y > 0 && y < height - 1 && z > 0 && z < depth - 1 {
                    node.invalid = GCAM_VALID;
                }
                node.origx = f64::from(ox);
                node.x = node.origx;
                node.origy = f64::from(oy);
                node.y = node.origy;
                node.origz = f64::from(oz);
                node.z = node.origz;
                node.label = max_label;
                node.n = max_n;
                node.prior = max_p;
                node.gc = gc;
                node.log_p = 0.0;
                if x == g.gx && y == g.gy && z == g.gz {
                    let mean = gc.map_or(-1.0, |r| f64::from(gc_of(gca, r).means[0]));
                    let _ = writeln!(
                        out,
                        "node({x},{y},{z}) --> MRI ({}, {}, {}), label {} ({max_label}) = {}",
                        fmt_f(f64::from(ox), 2, 1),
                        fmt_f(f64::from(oy), 2, 1),
                        fmt_f(f64::from(oz), 2, 1),
                        cma_label_to_name(max_label),
                        fmt_f(mean, 2, 1)
                    );
                }
            }
        }
    }
    if relabel {
        gcam_compute_labels(g, out, err, gcam, Some(gca), mri_image, loc)?;
    } else {
        gcam_compute_max_prior_labels(g, out, err, gcam, Some(gca), loc)?;
    }
    if transform.ttype != MORPH_3D_TYPE {
        let m_l = transform.lta().xforms[0].m_l.clone();
        let a = matrix_copy(g, out, err, m_l.as_ref(), None)?.into_new();
        gcam.det = a
            .as_ref()
            .map_or(0.0, |m| f64::from(matrix_determinant(g, err, m)));
        gcam.m_affine = a;
    }
    gcam_compute_metric_properties(g, out, err, env, gcam)?;
    for n in &mut gcam.nodes {
        n.orig_area = n.area;
        n.orig_area1 = n.area1;
        n.orig_area2 = n.area2;
        if n.orig_area1 <= 0.0 && n.orig_area2 <= 0.0 && n.invalid == GCAM_VALID {
            n.invalid = GCAM_AREA_INVALID;
        }
    }
    let (iw, ih, id) = (mri_image.vg.width, mri_image.vg.height, mri_image.vg.depth);
    gcam.mri_xind = None;
    gcam.mri_yind = None;
    gcam.mri_zind = None;
    let mut xind = mri_alloc(g, out, err, iw, ih, id, MRI_FLOAT)?;
    let mut yind = mri_alloc(g, out, err, iw, ih, id, MRI_FLOAT)?;
    let mut zind = mri_alloc(g, out, err, iw, ih, id, MRI_FLOAT)?;
    let sp = gcam.spacing as f32;
    if !inverse_index_volumes(
        g,
        out,
        err,
        env,
        transform,
        sp,
        [&mut xind, &mut yind, &mut zind],
    )? {
        for x in 0..iw.max(0) {
            for y in 0..ih.max(0) {
                for z in 0..id.max(0) {
                    let (_, [ox, oy, oz]) = transform_sample(
                        g, out, err, env, transform, x as f32, y as f32, z as f32,
                    )?;
                    mri_set_vox_val(g, err, &mut xind, x, y, z, 0, sse::div(ox, sp), 0)?;
                    mri_set_vox_val(g, err, &mut yind, x, y, z, 0, sse::div(oy, sp), 0)?;
                    mri_set_vox_val(g, err, &mut zind, x, y, z, 0, sse::div(oz, sp), 0)?;
                }
            }
        }
    }
    gcam.mri_xind = Some(xind);
    gcam.mri_yind = Some(yind);
    gcam.mri_zind = Some(zind);
    gcam_copy_node_positions(g, err, gcam, ORIGINAL_POSITIONS, SAVED_ORIGINAL_POSITIONS);
    gcam_compute_original_properties(g, out, err, env, gcam)?;
    gcam_compute_metric_properties(g, out, err, env, gcam)?;
    gcam.mtype = GCAM_VOX;
    Ok(NO_ERROR)
}

/// GCAMinit's inverse index volumes the fast way (speed only, track A relay 65): every voxel's
/// `TransformSample` through a voxel-to-voxel transform is `m_L` times `(x, y, z, 1)` in `float`
/// (the first voxel's call made as FreeSurfer makes it, so a conversion of the transform and its
/// messages happen as before), over the spacing, stored straight into the three `float`
/// volumes, slices on the call's threads. `false`, with nothing written past the first voxel's
/// call, when the transform or the volumes are not of that kind (the caller's loop then runs).
fn inverse_index_volumes(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    transform: &mut Transform,
    sp: f32,
    vols: [&mut Mri; 3],
) -> Result<bool, Fatal> {
    let (w, h, d) = (vols[0].vg.width, vols[0].vg.height, vols[0].vg.depth);
    if transform.ttype != LINEAR_VOX_TO_VOX || w < 1 || h < 1 || d < 1 {
        return Ok(false);
    }
    if vols
        .iter()
        .any(|m| m.mtype != MRI_FLOAT || PlainVoxels::of(m).is_none())
    {
        return Ok(false);
    }
    // the first voxel as FreeSurfer computes it: the transform made voxel-to-voxel, its checks
    let (_, first) = transform_sample(g, out, err, env, transform, 0.0, 0.0, 0.0)?;
    let Some(rows) = transform.lta().xforms[0].m_l.as_ref().and_then(rows4x4) else {
        return Ok(false);
    };
    if mul_rows4(&rows, [0.0, 0.0, 0.0, 1.0])[..3] != first[..] {
        return Ok(false);
    }
    let (wu, hu, du) = (w as usize, h as usize, d as usize);
    let slice = wu * hu * 4;
    let [a, b, c] = vols;
    let (Some(ca), Some(cb), Some(cc)) = (a.chunk.as_mut(), b.chunk.as_mut(), c.chunk.as_mut())
    else {
        return Ok(false);
    };
    let fill = |z0: usize, sa: &mut [u8], sb: &mut [u8], sc: &mut [u8]| {
        for (k, ((pa, pb), pc)) in sa
            .chunks_exact_mut(slice)
            .zip(sb.chunks_exact_mut(slice))
            .zip(sc.chunks_exact_mut(slice))
            .enumerate()
        {
            let z = (z0 + k) as f32;
            for y in 0..hu {
                for x in 0..wu {
                    let v = mul_rows4(&rows, [x as f32, y as f32, z, 1.0]);
                    let o = (y * wu + x) * 4;
                    pa[o..o + 4].copy_from_slice(&sse::div(v[0], sp).to_le_bytes());
                    pb[o..o + 4].copy_from_slice(&sse::div(v[1], sp).to_le_bytes());
                    pc[o..o + 4].copy_from_slice(&sse::div(v[2], sp).to_le_bytes());
                }
            }
        }
    };
    let (ca, cb, cc) = (
        &mut ca[..slice * du],
        &mut cb[..slice * du],
        &mut cc[..slice * du],
    );
    let nt = g.threads.clamp(1, 64).min(du);
    if nt <= 1 {
        fill(0, ca, cb, cc);
    } else {
        let per = du.div_ceil(nt) * slice;
        let fill = &fill;
        std::thread::scope(|sc| {
            for (k, ((sa, sb), sc2)) in ca
                .chunks_mut(per)
                .zip(cb.chunks_mut(per))
                .zip(cc.chunks_mut(per))
                .enumerate()
            {
                sc.spawn(move || fill(k * (per / slice), sa, sb, sc2));
            }
        });
    }
    Ok(true)
}

/// `GCAMcomputeMaxPriorLabels(gcam)`: without an atlas nothing. Each node not position-invalid
/// takes the label of largest prior at its prior point (the last of equal priors, compared in
/// `double` against `>=` from -1), its index and prior, and that label's class (at the node, else
/// the nearest valid one); a point with no labels gives label 0, index 0, prior 1 and the nearest
/// valid class of label 0. Then `label assignment complete, <n> changed (<p>%)` on standard error,
/// `<n>` the labels that changed. With `Gx`, `Gy`, `Gz` at a node, `MPRIOR: node(<x>, <y>, <z>):
/// label <name> (<l>), mean <m>+-<s>, prior <p>` on standard output. `NO_ERROR`.
pub fn gcam_compute_max_prior_labels(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: Option<&Gca>,
    loc: &GcLocator,
) -> Result<i32, Fatal> {
    let Some(gca) = gca else {
        return Ok(NO_ERROR);
    };
    if gca.priors.is_empty() {
        return Ok(NO_ERROR);
    }
    let (width, height, depth) = (gcam.width, gcam.height, gcam.depth);
    let mut nchanged = 0i32;
    for x in 0..width.max(0) {
        for y in 0..height.max(0) {
            for z in 0..depth.max(0) {
                if gcam.node(x, y, z).invalid == GCAM_POSITION_INVALID {
                    continue;
                }
                let (mut max_prior, mut max_n) = (-1.0f64, -1i32);
                let mut chosen = (0i32, 0.0f32);
                if let Some(p) = gca.prior(x, y, z) {
                    let nl = (p.nlabels.max(0) as usize)
                        .min(p.labels.len())
                        .min(p.priors.len());
                    for n in 0..nl {
                        if f64::from(p.priors[n]) >= max_prior {
                            max_prior = f64::from(p.priors[n]);
                            max_n = n as i32;
                            chosen = (i32::from(p.labels[n]), p.priors[n]);
                        }
                    }
                }
                let (label, n, prior, gc) = if max_n >= 0 {
                    let label = chosen.0;
                    let mut gc = gca_find_prior_gc_ref(g, gca, x, y, z, label);
                    if gc.is_none() {
                        let nd = gca_prior_to_node(g, gca, [x, y, z]);
                        gc = closest_valid_gc_ref(g, out, err, gca, loc, nd, label)?;
                    }
                    (label, max_n, chosen.1, gc)
                } else {
                    let nd = gca_prior_to_node(g, gca, [x, y, z]);
                    let gc = closest_valid_gc_ref(g, out, err, gca, loc, nd, 0)?;
                    (0, 0, 1.0, gc)
                };
                let node = gcam.node_mut(x, y, z);
                if max_n >= 0 && label != node.label {
                    nchanged += 1;
                }
                node.label = label;
                node.n = n;
                node.prior = prior;
                node.gc = gc;
                if x == g.gx && y == g.gy && z == g.gz {
                    let (mean, sd) = match gc {
                        Some(r) => {
                            let c = gc_of(gca, r);
                            let det = covariance_determinant(g, out, err, &c.covars, gcam.ninputs)?;
                            (f64::from(c.means[0]), det.sqrt())
                        }
                        None => (0.0, 0.0),
                    };
                    let _ = writeln!(
                        out,
                        "MPRIOR: node({x}, {y}, {z}): label {} ({label}), mean {}+-{}, prior {}",
                        cma_label_to_name(label),
                        fmt_f(mean, 2, 1),
                        fmt_f(sd, 2, 1),
                        fmt_f(f64::from(prior), 2, 1)
                    );
                }
            }
        }
    }
    let total = width * height * depth;
    let pct = 100.0 * f64::from(nchanged as f32) / f64::from(total);
    let _ = writeln!(
        err,
        "label assignment complete, {nchanged} changed ({}%)",
        fmt_f(pct, 2, 2)
    );
    Ok(NO_ERROR)
}

/// `GCAcomputeMAPlabelAtLocation(gca, xp, yp, zp, vals, &n, &log_p)`: of the prior point's labels
/// that have a class at the point's node, the one of the largest log density (`log(prior)` plus
/// the class's conditional log density, kept as a `float`; the first label's `-100000` without a
/// class; ties keep the earlier): `(label, n, log_p)`. A point without labels gives
/// `(Unknown, -1, 0)` (as one outside the prior grid, where FreeSurfer reads past it).
fn gca_compute_map_label_at_location(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gca: &Gca,
    p: [i32; 3],
    vals: &[f32],
) -> Result<(i32, i32, f32), Fatal> {
    let Some(gcap) = gca.prior(p[0], p[1], p[2]) else {
        return Ok((0, -1, 0.0));
    };
    let nl = (gcap.nlabels.max(0) as usize)
        .min(gcap.labels.len())
        .min(gcap.priors.len());
    if nl == 0 {
        return Ok((0, -1, 0.0));
    }
    let density = |g: &mut Globals,
                       out: &mut dyn Write,
                       err: &mut dyn Write,
                       n: usize|
     -> Result<Option<f32>, Fatal> {
        let label = i32::from(gcap.labels[n]);
        let Some(r) = gca_find_prior_gc_ref(g, gca, p[0], p[1], p[2], label) else {
            return Ok(None);
        };
        let c = gca_compute_conditional_log_density(
            g,
            out,
            err,
            libm,
            gc_of(gca, r),
            vals,
            gca.ninputs,
        )?;
        Ok(Some(
            sse::add64(c, libm.log(f64::from(gcap.priors[n]))) as f32
        ))
    };
    let mut max_label = i32::from(gcap.labels[0]);
    let mut max_n = 0i32;
    let mut max_log_p = density(g, out, err, 0)?.unwrap_or(-100000.0);
    for n in 1..nl {
        let Some(log_p) = density(g, out, err, n)? else {
            continue;
        };
        if log_p > max_log_p {
            max_log_p = log_p;
            max_n = n as i32;
            max_label = i32::from(gcap.labels[n]);
        }
    }
    Ok((max_label, max_n, max_log_p))
}

/// `GCAMcomputeLabels(mri, gcam)` (relay 72): nothing without an atlas; each node whose position
/// is valid takes the most probable label of its prior point for the input's values at the node's
/// position ([`load_vals`], [`gca_compute_map_label_at_location`]): its label, index, prior,
/// log probability and class (the prior point's; else the closest valid class to its node); a
/// point without labels gives label 0 (`Unknown`), index 0, prior 1 (not counted as a change).
/// With `Gx`, `Gy`, `Gz` at a node, `RELABEL: node(<x>, <y>, <z>): label <name> (<label>), mean
/// <m>+-<s>, prior <p>[, MRI=<v>]`. Then `label assignment complete, <n> changed (<pct>%)` on
/// standard error. The number of labels changed.
pub fn gcam_compute_labels(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: Option<&Gca>,
    mri: &Mri,
    loc: &GcLocator,
) -> Result<i32, Fatal> {
    let Some(gca) = gca else {
        return Ok(NO_ERROR);
    };
    let libm = Libm::quiet(g.mode());
    let (width, height, depth) = (gcam.width, gcam.height, gcam.depth);
    let ni = gcam.ninputs;
    let mut vals = vec![0.0f32; ni.max(1) as usize];
    let mut nchanged = 0i32;
    for x in 0..width.max(0) {
        for y in 0..height.max(0) {
            for z in 0..depth.max(0) {
                let node = gcam.node(x, y, z);
                if node.invalid == GCAM_POSITION_INVALID {
                    continue;
                }
                let (px, py, pz) = (node.x as f32, node.y as f32, node.z as f32);
                load_vals(g, err, mri, px, py, pz, &mut vals, ni);
                let (label, n, log_p) =
                    gca_compute_map_label_at_location(g, out, err, &libm, gca, [x, y, z], &vals)?;
                let (idx, prior) = if n >= 0 {
                    let p = gca.prior(x, y, z).map_or(0.0, |p| p.priors[n as usize]);
                    (n, p)
                } else {
                    (0, 1.0)
                };
                let mut gc = gca_find_prior_gc_ref(g, gca, x, y, z, label);
                if gc.is_none() {
                    let nd = gca_prior_to_node(g, gca, [x, y, z]);
                    gc = closest_valid_gc_ref(g, out, err, gca, loc, nd, label)?;
                }
                let node = gcam.node_mut(x, y, z);
                if n >= 0 && label != node.label {
                    nchanged += 1;
                }
                node.label = label;
                node.n = idx;
                node.prior = prior;
                node.log_p = log_p;
                node.gc = gc;
                if x == g.gx && y == g.gy && z == g.gz {
                    // the class found at the prior point (FreeSurfer prints before the closest one)
                    let found = gca_find_prior_gc_ref(g, gca, x, y, z, label);
                    let (mean, sd) = match found.filter(|_| n >= 0) {
                        Some(r) => {
                            let c = gc_of(gca, r);
                            let det = covariance_determinant(g, out, err, &c.covars, ni)?;
                            (f64::from(c.means[0]), det.sqrt())
                        }
                        None => (0.0, 0.0),
                    };
                    let _ = write!(
                        out,
                        "RELABEL: node({x}, {y}, {z}): label {} ({label}), mean {}+-{}, prior {}",
                        cma_label_to_name(label),
                        fmt_f(mean, 2, 1),
                        fmt_f(sd, 2, 1),
                        fmt_f(f64::from(prior), 2, 1)
                    );
                    if n >= 0 {
                        let _ = write!(out, ", MRI={}", fmt_f(f64::from(vals[0]), 2, 0));
                    }
                    let _ = writeln!(out);
                }
            }
        }
    }
    let total = width * height * depth;
    let pct = 100.0 * f64::from(nchanged as f32) / f64::from(total);
    let _ = writeln!(
        err,
        "label assignment complete, {nchanged} changed ({}%)",
        fmt_f(pct, 2, 2)
    );
    Ok(nchanged)
}

/// `GCAMignoreZero(gcam, mri_target)` (`mri_ca_register -Z 0`, relay 71): each node's input
/// sampled at its position (`MRIsampleVolume`: frame 0, trilinear); a node without a label above 0
/// or whose sample is 0 (`FZERO`) is marked `GCAM_NEVER_USE_LIKELIHOOD` when it has no class, its
/// class's first mean is 0, or the sample is 0. The sample of a type the sampler refuses keeps the
/// previous node's (FreeSurfer's variable, unset before the first: 0 here).
pub fn gcam_ignore_zero(
    g: &mut Globals,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
) {
    let fz = |x: f64| x.abs() < f64::from(f32::EPSILON);
    let mut val = 0.0f64;
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                sample_volume(g, err, mri, n.x, n.y, n.z, &mut val);
                if n.label > 0 && !fz(val) {
                    continue;
                }
                let no_mean = match n.gc {
                    None => true,
                    Some(r) => fz(f64::from(gc_of(gca, r).means[0])),
                };
                if no_mean || fz(val) {
                    gcam.node_mut(x, y, z).status |= GCAM_NEVER_USE_LIKELIHOOD;
                }
            }
        }
    }
}

/// `mri_ca_register`'s set-up of a previous morph (`-X <morph>`, `-L <morph> <registration>`,
/// `main` 862-925; relay 71) in place of `GCAMinit`: the inputs are the image's frames, the image
/// geometry the image's, the atlas geometry the atlas's, the spacing the prior spacing; each node
/// gets the label of largest prior at its own prior point (the last of equal priors; `invalid label
/// <l> at (<x>, <y>, <z>) in prior volume` for a label past the table), its index and prior, the
/// class of that label at the point's atlas node (none when the node lacks it), `log_p` 0; its
/// positions are the morph's. Then the original properties. A morph whose grid passes the atlas's
/// prior grid on an axis: FS-1349 (FreeSurfer reads past the priors), a clear error in both modes.
#[allow(clippy::too_many_arguments)]
pub fn gcam_init_previous(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    mri_image: &Mri,
    gca: &Gca,
) -> Result<(), Fatal> {
    gcam.ninputs = mri_image.nframes;
    get_vol_geom(&mri_image.vg, &mut gcam.image);
    gca_set_vol_geom(gca, &mut gcam.atlas);
    gcam.spacing = gca.prior_spacing as i32;
    if gcam.width > gca.prior_width
        || gcam.height > gca.prior_height
        || gcam.depth > gca.prior_depth
    {
        g.notices.add(
            &FS_1349,
            format!(
                "mri_ca_register: the previous morph's grid ({}, {}, {}) passes the atlas's prior grid ({}, {}, {}): FreeSurfer reads past its priors",
                gcam.width,
                gcam.height,
                gcam.depth,
                gca.prior_width,
                gca.prior_height,
                gca.prior_depth
            ),
        );
        let _ = out.flush();
        let _ = writeln!(
            err,
            "mri_ca_register: the previous morph's grid ({}, {}, {}) is larger than the atlas's prior grid ({}, {}, {})",
            gcam.width, gcam.height, gcam.depth, gca.prior_width, gca.prior_height, gca.prior_depth
        );
        return Err(Fatal::Exit(1));
    }
    for x in 0..gcam.width.max(0) {
        for y in 0..gcam.height.max(0) {
            for z in 0..gcam.depth.max(0) {
                let (max_label, max_n, max_p) = max_prior(out, gca, x, y, z);
                let gc = gca_find_prior_gc_ref(g, gca, x, y, z, max_label);
                let node = gcam.node_mut(x, y, z);
                node.label = max_label;
                node.n = max_n;
                node.prior = max_p;
                node.gc = gc;
                node.log_p = 0.0;
            }
        }
    }
    gcam_compute_original_properties(g, out, err, env, gcam)?;
    Ok(())
}
