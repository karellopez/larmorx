// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The pieces of `GCAcomputeRenormalizationWithAlignment`'s linear branch (`mri_ca_register
//! -align`; track A's relay 76, wave 3.3), from FreeSurfer 8.2.0's `utils/gca.cpp`:
//! `GCAbuildMostLikelyVolumeForStructure` (18783-18991) and the linear branch's structure step of
//! `GCAcomputeRenormalizationWithAlignment` (15228-15418, relay 77: [`linear_structure`]); the
//! rest of the branch is the morph's ([`crate::renorm_align`]).

// FreeSurfer's label names
#![allow(non_upper_case_globals)]

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_1418;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::DIAG_WRITE;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::matrix_ops::{matrix_determinant, matrix_print};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_filter::segment::mri_segment;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::lta::Lta;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, Tri, mri_add, mri_clone, mri_subtract};
use larmorx_freesurfer_volume::cma::{
    Left_Cerebral_Cortex, Left_Cerebral_White_Matter, Left_Hippocampus, Left_Lateral_Ventricle,
    MAX_CMA_LABELS, Right_Cerebral_Cortex, Right_Cerebral_White_Matter, Right_Hippocampus,
    Right_Lateral_Ventricle, is_amygdala, is_caudate, is_gm, is_hippo, is_inf_lat_vent,
    is_lat_vent, is_pallidum, is_putamen, is_white_class,
};
use larmorx_freesurfer_volume::mriset::mri_erode;
use larmorx_freesurfer_volume::orient::mri_get_voxel_to_voxel_xform;
use larmorx_freesurfer_volume::xform::mri_linear_transform;

use crate::farid::mri_farid_align_images;
use crate::gca::{Gc1d, Gca, gca_prior_to_node, gca_source_voxel_to_prior};
use crate::gcam::cma_label_to_name;
use crate::samples::template_to_prior_matrix;
use crate::transform::Transform;

/// `BORDER_SIZE`: the context kept around a structure.
const BORDER_SIZE: i32 = 2;
/// `WM_BORDER_SIZE`: the white matter's.
const WM_BORDER_SIZE: i32 = 5;

/// A voxel's most likely class: its prior point's label of largest prior (the last of equal
/// priors, compared in `double` from the first) and that label's class at the voxel's node (the
/// last with that label). `None` where the prior grid is left (`GCAsourceVoxelToPrior`'s
/// `ERROR_BADPARM`); `Some(None)` where the point has no labels; `Some(Some((label, prior,
/// None)))` where the node has no class of the label.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn most_likely_class<'a>(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gca: &'a Gca,
    tal: &larmorx_freesurfer_core::affine::AffineMatrix,
    transform: &mut Transform,
    v: [i32; 3],
) -> Result<Option<Option<(i32, f64, Option<&'a Gc1d>)>>, Fatal> {
    // GCAsourceVoxelToNode maps the voxel to its prior point too (the same computation): its
    // node is the clamped prior point's
    let (code, p) = gca_source_voxel_to_prior(g, out, err, env, gca, tal, transform, v)?;
    let n = gca_prior_to_node(g, gca, p);
    if code != NO_ERROR {
        return Ok(None);
    }
    let Some(gcap) = gca.prior(p[0], p[1], p[2]) else {
        return Ok(Some(None));
    };
    if gcap.nlabels <= 0 {
        return Ok(Some(None));
    }
    let mut max_prior = f64::from(gcap.priors[0]);
    let mut max_label = i32::from(gcap.labels[0]);
    for k in 1..gcap.nlabels as usize {
        if f64::from(gcap.priors[k]) >= max_prior {
            max_prior = f64::from(gcap.priors[k]);
            max_label = i32::from(gcap.labels[k]);
        }
    }
    let gcan = gca.node(n[0], n[1], n[2]);
    let nl = (gcan.nlabels.max(0) as usize)
        .min(gcan.labels.len())
        .min(gcan.gcs.len());
    let gc = gcan.labels[..nl]
        .iter()
        .zip(gcan.gcs[..nl].iter())
        .rev()
        .find(|(l, _)| i32::from(**l) == max_label)
        .map(|(_, gc)| gc);
    Ok(Some(Some((max_label, max_prior, gc))))
}

/// `GCAbuildMostLikelyVolumeForStructure(gca, mri, label, border, transform, mri_labels)` (`mri`
/// and the transform given, as every caller here gives them): the program ends when `mri`'s frame
/// count is not the atlas's input count (`GCAbuildMostLikelyVolume: mri->frames (<f>) does not
/// match gca->ninputs (<n>)`). Each voxel whose most likely class (through the transform) is
/// `label`'s takes that class's means (and `label` in `mri_labels`); a voxel of another most
/// likely label, or outside the prior grid, takes 0 (and 0 in `mri_labels` for another label);
/// a voxel whose point has no labels, or whose node has no class of the label, keeps what it
/// held. FreeSurfer's `MRIsegment(mri, 1, 255)` (its result unused) is run only where it can end
/// the program (a volume of more than 32,768 voxels along an axis). With `border` above 0, each voxel still 0 in
/// frame 0 with a nonzero voxel in its window of `2 border + 1` takes its own most likely class's
/// means (and its label in `mri_labels`) where that class exists with a prior of at least 0.25,
/// written into a copy then copied back.
#[allow(clippy::too_many_arguments)]
pub fn gca_build_most_likely_volume_for_structure(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gca: &Gca,
    mri: &mut Mri,
    label: i32,
    border: i32,
    transform: &mut Transform,
    mut mri_labels: Option<&mut Mri>,
) -> Result<(), Fatal> {
    if mri.nframes != gca.ninputs {
        let message = format!(
            "GCAbuildMostLikelyVolume: mri->frames ({}) does not match gca->ninputs ({})",
            mri.nframes, gca.ninputs
        );
        log::error_exit(g, err, ERROR_BADPARM, &message)?;
    }
    let tal = template_to_prior_matrix(gca);
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let class = most_likely_class(g, out, err, env, gca, &tal, transform, [x, y, z])?;
                match class {
                    None => {
                        for r in 0..gca.ninputs {
                            mri_set_vox_val(g, err, mri, x, y, z, r, 0.0, 0)?;
                        }
                    }
                    Some(None) => {}
                    Some(Some((max_label, _, gc))) => {
                        if max_label != label {
                            if let Some(ml) = mri_labels.as_deref_mut() {
                                mri_set_vox_val(g, err, ml, x, y, z, 0, 0.0, 0)?;
                            }
                            for r in 0..gca.ninputs {
                                mri_set_vox_val(g, err, mri, x, y, z, r, 0.0, 0)?;
                            }
                            continue;
                        }
                        let Some(gc) = gc else {
                            continue;
                        };
                        if let Some(ml) = mri_labels.as_deref_mut() {
                            mri_set_vox_val(g, err, ml, x, y, z, 0, label as f32, 0)?;
                        }
                        for r in 0..gca.ninputs {
                            mri_set_vox_val(g, err, mri, x, y, z, r, gc.means[r as usize], 0)?;
                        }
                    }
                }
            }
        }
    }
    // FreeSurfer segments the volume and frees the segmentation unread: skipped (speed only); it
    // can only end the program for a volume of more than 32,768 voxels along an axis (kept)
    if w > 32768 || h > 32768 || d > 32768 {
        let _ = mri_segment(g, out, err, mri, 1.0, 255.0)?;
    }
    if border > 0 {
        let mut tmp = mri_copy(g, out, err, mri, None)?.unwrap_new();
        let near = nonzero_near(g, err, mri, border)?;
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if mri_get_vox_val(g, err, mri, x, y, z, 0, 0)? > 0.0 {
                        continue;
                    }
                    // MRIareNonzeroInNbhd(mri, 2 border + 1, x, y, z), for all voxels at once
                    let i = x as usize + w as usize * (y as usize + h as usize * z as usize);
                    if !near[i] {
                        continue;
                    }
                    let class =
                        most_likely_class(g, out, err, env, gca, &tal, transform, [x, y, z])?;
                    let Some(Some((max_label, max_prior, Some(gc)))) = class else {
                        continue;
                    };
                    if max_prior < 0.25 {
                        continue;
                    }
                    if let Some(ml) = mri_labels.as_deref_mut() {
                        mri_set_vox_val(g, err, ml, x, y, z, 0, max_label as f32, 0)?;
                    }
                    for r in 0..gca.ninputs {
                        mri_set_vox_val(g, err, &mut tmp, x, y, z, r, gc.means[r as usize], 0)?;
                    }
                }
            }
        }
        mri_copy(g, out, err, &tmp, Some(mri))?;
    }
    Ok(())
}

/// For each voxel (x fastest): whether a voxel of its window of `2 h + 1` (clipped to the volume,
/// as the index tables clamp it) is above 0 in frame 0 (`MRIareNonzeroInNbhd`), by three passes of a
/// sliding count over two buffers (speed only, the same answers as FreeSurfer's voxel-by-voxel
/// search).
fn nonzero_near(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    h: i32,
) -> Result<Vec<bool>, Fatal> {
    let (w, hh, d) = (
        mri.vg.width.max(0) as usize,
        mri.vg.height.max(0) as usize,
        mri.vg.depth.max(0) as usize,
    );
    let n = w * hh * d;
    if n == 0 {
        return Ok(Vec::new());
    }
    let mut a = vec![false; n];
    for z in 0..d {
        for y in 0..hh {
            for x in 0..w {
                let v = mri_get_vox_val(g, err, mri, x as i32, y as i32, z as i32, 0, 0)?;
                a[x + w * (y + hh * z)] = v > 0.0;
            }
        }
    }
    let h = h.max(0) as usize;
    let mut b = vec![false; n];
    let mut pre = vec![0u32; w.max(hh).max(d) + 1];
    // one axis: each line's sliding window over the clipped range, from `src` into `dst`
    let mut pass = |src: &[bool], dst: &mut [bool], len: usize, stride: usize, start: usize| {
        for k in 0..len {
            pre[k + 1] = pre[k] + u32::from(src[start + k * stride]);
        }
        for k in 0..len {
            let lo = k.saturating_sub(h);
            let hi = (k + h).min(len - 1);
            dst[start + k * stride] = pre[hi + 1] > pre[lo];
        }
    };
    for l in 0..hh * d {
        pass(&a, &mut b, w, 1, l * w);
    }
    for z in 0..d {
        for x in 0..w {
            pass(&b, &mut a, hh, w, x + w * hh * z);
        }
    }
    for l in 0..w * hh {
        pass(&a, &mut b, d, w * hh, l);
    }
    Ok(b)
}

/// What the linear branch keeps from structure to structure of one call: the structure and label
/// volumes (`mri_seg`, `mri_labels`: FreeSurfer clones the image into the same two volumes for
/// every structure, keeping their voxels), the transforms found (`m_by_label`) and the last
/// determinant (`det`: a structure whose transform comes from the caller's array keeps the one
/// before it).
pub(crate) struct LinearState {
    pub seg: Option<Mri>,
    pub labels: Option<Mri>,
    pub m_by_label: Vec<Option<Matrix>>,
    pub det: f64,
    /// Whether the caller handles enlarged ventricles (`mri_ca_label -bigventricles`).
    pub expanded_ventricles: bool,
}

/// The left or right lateral ventricle (not the inferior ones).
fn is_lat_ventricle(l: i32) -> bool {
    l == Left_Lateral_Ventricle || l == Right_Lateral_Ventricle
}

impl LinearState {
    pub fn new() -> LinearState {
        LinearState {
            seg: None,
            labels: None,
            m_by_label: vec![None; MAX_CMA_LABELS as usize],
            det: -1.0,
            expanded_ventricles: false,
        }
    }
}

/// `MRIgetVoxelToVoxelXform(mri_seg, mri)` (the same grid: the identity as the two headers give it).
fn voxel_xform(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    seg: &Mri,
    mri: &Mri,
) -> Result<Matrix, Fatal> {
    Ok(mri_get_voxel_to_voxel_xform(g, out, err, seg, mri)?.unwrap_or_else(|| Matrix::real(4, 4)))
}

/// Each voxel of `seg`'s `frame` (x outermost) whose label in `labels` is one of `which` set to
/// `val`.
#[allow(clippy::too_many_arguments)]
fn set_where_label(
    g: &mut Globals,
    err: &mut dyn Write,
    seg: &mut Mri,
    labels: &Mri,
    frame: i32,
    which: fn(i32) -> bool,
    val: f32,
) -> Result<(), Fatal> {
    for x in 0..labels.vg.width {
        for y in 0..labels.vg.height {
            for z in 0..labels.vg.depth {
                let label = mri_get_vox_val(g, err, labels, x, y, z, 0, 0)? as i32;
                if which(label) {
                    mri_set_vox_val(g, err, seg, x, y, z, frame, val, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// `MRIerode(mri, mri)` `n` times.
fn erode_times(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    m: &mut Mri,
    n: i32,
) -> Result<(), Fatal> {
    for _ in 0..n {
        mri_erode(g, out, err, Pair::Same(m))?;
    }
    Ok(())
}

/// The linear branch's structure step of `GCAcomputeRenormalizationWithAlignment` for label `l`
/// (`frame`'s pass): the structure's most likely volume with a border of context (3 for the
/// hippocampus, amygdala, caudate, putamen and pallidum, 0 for the cerebral cortex, 5 for the
/// cerebral white matter, else 2), its voxels of labels already fitted in this pass rescaled by
/// their fit (`val * scale + offset` in `double`, stored as a `float`), the lateral and inferior
/// lateral ventricles set to 0 for the hippocampus, the white matter's interior (its volume with a
/// border of 2, eroded six times) put back under its border; `DIAG_WRITE`: `<base>_label<l>.mgz`.
/// Then its transform: the caller's array's transform of the label when it has one, else
/// `aligning <name>` and the voxel transform refined by [`mri_farid_align_images`] (the cerebral
/// cortex: the white matter's transform of its side when that one was fitted and kept, without
/// alignment), `det = <%2.3f>, M=` and the matrix (a lateral ventricle's determinant in (4, 8)
/// counts as 1; below 0.25 or above 4: `invalid transform detected (det=<%2.4f>) `, the
/// determinant -1 and the voxel transform instead); `DIAG_WRITE`: `<base>_label<l>_after.mgz`,
/// the structure moved by it. Then the volume histogrammed: the white matter's rebuilt with no
/// border and eroded twice; another structure's eroded `border + 1` times (the hippocampus'
/// ventricles set to 128 first); moved by the transform (`MRIlinearTransform`). Returns that
/// moved volume and the transform. FS-1418: a transform from the caller's array that cannot be
/// inverted: FreeSurfer goes on with no volume and crashes; by default a clear error.
#[allow(clippy::too_many_arguments)]
pub(crate) fn linear_structure(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &Gca,
    mri: &Mri,
    frame: i32,
    l: i32,
    transform: &mut Transform,
    st: &mut LinearState,
    computed: &[i32],
    scales: &[f32],
    offsets: &[f32],
    lta: Option<&Lta>,
    diag_base: Option<&str>,
) -> Result<(Mri, Matrix), Fatal> {
    let mut seg = match st.seg.take() {
        Some(mut s) => {
            mri_clone(g, out, err, mri, Some(&mut s))?;
            s
        }
        None => mri_clone(g, out, err, mri, None)?.unwrap_new(),
    };
    let mut labels = match st.labels.take() {
        Some(mut s) => {
            mri_clone(g, out, err, mri, Some(&mut s))?;
            s
        }
        None => mri_clone(g, out, err, mri, None)?.unwrap_new(),
    };
    let border =
        if is_hippo(l) || is_amygdala(l) || is_caudate(l) || is_putamen(l) || is_pallidum(l) {
            // need more context for hippo
            BORDER_SIZE + 1
        } else if is_gm(l) {
            0
        } else if is_white_class(l) {
            WM_BORDER_SIZE
        } else {
            BORDER_SIZE
        };
    gca_build_most_likely_volume_for_structure(
        g,
        out,
        err,
        env,
        gca,
        &mut seg,
        l,
        border,
        transform,
        Some(&mut labels),
    )?;
    for x in 0..labels.vg.width {
        for y in 0..labels.vg.height {
            for z in 0..labels.vg.depth {
                let label = mri_get_vox_val(g, err, &labels, x, y, z, 0, 0)? as i32;
                // a label beyond the tables (an atlas's labels are below them): not fitted
                let li = label as usize;
                if label < 0 || li >= computed.len() || computed[li] == 0 {
                    continue;
                }
                let val = f64::from(mri_get_vox_val(g, err, &seg, x, y, z, frame, 0)?);
                let val = val * f64::from(scales[li]) + f64::from(offsets[li]);
                mri_set_vox_val(g, err, &mut seg, x, y, z, frame, val as f32, 0)?;
            }
        }
    }
    let hippo = l == Left_Hippocampus || l == Right_Hippocampus;
    let ventricle = |label: i32| is_lat_vent(label) || is_inf_lat_vent(label);
    if hippo {
        // ventricle at the posterior part of hippo frequently makes local minima in alignment
        // energy functional - remove them
        set_where_label(g, err, &mut seg, &labels, frame, ventricle, 0.0)?;
    }
    let white = l == Left_Cerebral_White_Matter || l == Right_Cerebral_White_Matter;
    if white {
        // the white matter eroded (six times) plus its border voxels
        let mut tmp = mri_clone(g, out, err, &seg, None)?.unwrap_new();
        gca_build_most_likely_volume_for_structure(
            g,
            out,
            err,
            env,
            gca,
            &mut tmp,
            l,
            BORDER_SIZE,
            transform,
            None,
        )?;
        let bord = mri_subtract(g, out, err, Tri::New(&seg, &tmp))?.unwrap_new();
        erode_times(g, out, err, &mut tmp, 6)?;
        mri_add(g, out, err, Tri::Given(&tmp, &bord, &mut seg))?;
    }
    if g.gdiag & DIAG_WRITE != 0 {
        let b = diag_base.unwrap_or("(null)");
        larmorx_freesurfer_io::mriio::mri_write(
            g,
            out,
            err,
            env,
            dir,
            &mut seg,
            &format!("{b}_label{l}.mgz"),
            None,
            -1,
        )?;
    }
    let n = lta.and_then(|t| t.xforms.iter().position(|x| x.label == l));
    let m_l = match n {
        None => {
            let _ = writeln!(out, "aligning {}", cma_label_to_name(l));
            let mut m_l = voxel_xform(g, out, err, &seg, mri)?;
            if !is_gm(l) {
                if st.expanded_ventricles && is_lat_ventricle(l) {
                    crate::renorm_ventricles::initialize_ventricle_alignment(
                        g, out, err, env, dir, &seg, mri, &mut m_l, border, l, diag_base,
                    )?;
                }
                m_l = mri_farid_align_images(g, out, err, &seg, mri, Some(m_l))?;
            } else {
                // assume that cortical gm goes as wm
                for (gm, wm) in [
                    (Left_Cerebral_Cortex, Left_Cerebral_White_Matter),
                    (Right_Cerebral_Cortex, Right_Cerebral_White_Matter),
                ] {
                    if l == gm
                        && computed[wm as usize] != 0
                        && let Some(m) = st.m_by_label[wm as usize].as_ref()
                    {
                        m_l = m.clone();
                    }
                }
            }
            let mut det = f64::from(matrix_determinant(g, err, &m_l));
            if det > 4.0
                && det < 8.0
                && (l == Left_Lateral_Ventricle || l == Right_Lateral_Ventricle)
            {
                // allow large determinants for the ventricles
                det = 1.0;
            }
            let _ = writeln!(out, "det = {}, M=", fmt_f(det, 2, 3));
            let mut buf: Vec<u8> = Vec::new();
            let mut none: Vec<u8> = Vec::new();
            matrix_print(g, Some(&mut buf), &mut none, err, Some(&m_l), 5);
            let _ = out.write_all(&none);
            let _ = out.write_all(&buf);
            if det < 0.25 || det > 4.0 {
                let _ = writeln!(
                    out,
                    "invalid transform detected (det={}) ",
                    fmt_f(det, 2, 4)
                );
                // mark it as invalid for later
                det = -1.0;
                m_l = voxel_xform(g, out, err, &seg, mri)?;
            }
            st.det = det;
            m_l
        }
        Some(n) => {
            // use previously computed transform
            let t = &lta.expect("found in it").xforms[n];
            t.m_l.clone().unwrap_or_else(|| Matrix::real(4, 4))
        }
    };
    if g.gdiag & DIAG_WRITE != 0 {
        let b = diag_base.unwrap_or("(null)");
        if let Some(mut moved) =
            mri_linear_transform(g, out, err, &seg, None, Some(&m_l))?.into_new()
        {
            larmorx_freesurfer_io::mriio::mri_write(
                g,
                out,
                err,
                env,
                dir,
                &mut moved,
                &format!("{b}_label{l}_after.mgz"),
                None,
                -1,
            )?;
        } else {
            singular(g, out, err)?;
        }
    }
    if white {
        // wm so big it's hard to localize with a linear xform
        gca_build_most_likely_volume_for_structure(
            g, out, err, env, gca, &mut seg, l, 0, transform, None,
        )?;
        erode_times(g, out, err, &mut seg, 2)?;
    } else {
        if hippo {
            // put ventricles back in for erosion to remove (otherwise a bunch of hippo gets
            // removed)
            set_where_label(g, err, &mut seg, &labels, frame, ventricle, 128.0)?;
        }
        // the outside border, then the inside one
        erode_times(g, out, err, &mut seg, border + 1)?;
    }
    let aligned = mri_linear_transform(g, out, err, &seg, None, Some(&m_l))?.into_new();
    st.seg = Some(seg);
    st.labels = Some(labels);
    match aligned {
        Some(a) => Ok((a, m_l)),
        None => {
            singular(g, out, err)?;
            unreachable!("singular() always ends the run")
        }
    }
}

/// FS-1418: a structure's transform that cannot be inverted (only from the caller's array:
/// `-read_lta`): `MRIlinearTransform` gives no volume, which FreeSurfer then uses (a crash,
/// `reproduce`: status 139); by default a clear error, status 1.
fn singular(g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1418,
        "GCAcomputeRenormalizationWithAlignment: a structure's transform cannot be inverted: FreeSurfer uses the missing aligned volume and crashes",
    );
    let _ = out.flush();
    if g.notices.reproduce() {
        return Err(Fatal::Exit(139));
    }
    let _ = writeln!(
        err,
        "{}: a structure's transform cannot be inverted (renormalization by structure alignment)",
        g.progname
    );
    Err(Fatal::Exit(1))
}
