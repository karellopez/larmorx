// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas normalization of `mri_ca_normalize`, from `utils/gca.cpp` of FreeSurfer 8.2.0 (track
//! D's relay 62, queue item 3.3-14): `GCAcomputeSampleCoords` (12735), `GCAnormalizeSamplesOneChannel`
//! (8235), `GCAnormalizeSamplesAllChannels` (8507) and `GCAregularizeConditionalDensities` (11223).
//!
//! Every function takes a voxel-to-voxel linear transform (`t`, its inverse filled here as
//! `TransformInvert` fills it); a linear transform of another type ends the program as FreeSurfer's
//! prior-to-source mapping does (`GCApriorToSourceVoxelFloat: needs vox-to-vox transform`), a morph
//! is not ported yet (the atlas programs' morph paths come with `mri_ca_register`'s).
//!
//! Defects (`larmorx_core::defects`): FS-1466 (an odd-extent volume's bias field padded with 0),
//! FS-1467 (an atlas label past the regularization's tables).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1466, FS_1467, FS_1472};
use larmorx_freesurfer_core::diag::{DIAG_SHOW, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{Matrix, rows4x4};
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::conv::{mri_convolve_gaussian, mri_gaussian1d};
use larmorx_freesurfer_filter::norm::{
    CONTROL_MARKED, CONTROL_NONE, mri_build_voronoi_diagram, mri_soap_bubble,
};
use larmorx_freesurfer_filter::normalize::{
    NormState, mri_3d_use_file_control_points, mri_norm_add_file_control_points,
};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::lta::{LINEAR_VOX_TO_VOX, MORPH_3D_TYPE};
use larmorx_freesurfer_mri::mri::{
    MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, mri_alloc, mri_copy_header,
};
use larmorx_freesurfer_mri::voxel::{PlainVoxels, mri_get_vox_val, mri_set_vox_val, set_plain};
use larmorx_freesurfer_volume::arith::{Pair, mri_copy_frame, mri_extract_into};
use larmorx_freesurfer_volume::cma::{Brain_Stem, is_cerebellar_wm, is_wm};
use larmorx_freesurfer_volume::frames::mri_clone_different_type;
use larmorx_freesurfer_volume::resize::{mri_downsample2, mri_upsample2};
use larmorx_freesurfer_volume::sample::sample_volume_frame;

use crate::gca::{Gca, gca_prior_to_node, gca_source_voxel_to_prior, get_prior};
use crate::samples::{
    GcaSample, gca_prior_to_source_voxel, get_node_prior, prior_to_source_matrix,
    template_to_prior_matrix,
};
use crate::transform::{Transform, transform_invert};

/// `NO_BIAS`, `MIN_BIAS`, `MAX_BIAS` (the bias field in thousandths).
const NO_BIAS: i32 = 1000;
const MIN_BIAS: f32 = 750.0;
const MAX_BIAS: f32 = 1250.0;
/// `DEFAULT_DESIRED_WHITE_MATTER_VALUE` (`include/mrinorm.h`).
const DEFAULT_DESIRED_WHITE_MATTER_VALUE: i32 = 110;

/// A morph where these functions take a linear transform: FreeSurfer's morph paths (the inverse
/// morph's samples) are not ported yet (status 1).
pub fn morph_not_ported(err: &mut dyn Write, what: &str) -> Fatal {
    let _ = writeln!(
        err,
        "larmorx-freesurfer: {what} with a nonlinear morph (FreeSurfer's morph paths of the atlas normalization) is not ported yet"
    );
    Fatal::Exit(1)
}

/// The prior-to-source matrix's rows of a voxel-to-voxel transform after `TransformInvert(t, mri)`
/// (`GCAgetPriorToSourceVoxelMatrix`); another linear type ends the program as
/// `GCApriorToSourceVoxelFloat` does; a morph is [`morph_not_ported`].
#[allow(clippy::too_many_arguments)]
pub fn prior_to_source_rows(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    t: &mut Transform,
    mri: &Mri,
    p2t: &Matrix,
    what: &str,
) -> Result<[[f32; 4]; 4], Fatal> {
    if t.ttype == MORPH_3D_TYPE {
        return Err(morph_not_ported(err, what));
    }
    transform_invert(g, out, err, env, dir, t, Some(mri))?;
    if t.ttype != LINEAR_VOX_TO_VOX {
        log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            "GCApriorToSourceVoxelFloat: needs vox-to-vox transform",
        )?;
    }
    let inv = t.lta().inv_xforms[0].m_l.clone().expect("a filled inverse");
    let m = prior_to_source_matrix(g, out, err, &inv, p2t)?;
    Ok(rows4x4(&m).expect("a 4 x 4 real matrix"))
}

/// `GCAcomputeSampleCoords(gca, mri, gcas, nsamples, transform)`: the transform inverted
/// (`TransformInvert`; a voxel-to-voxel one printed: `INFO: compute sample coordinates transform`
/// and its matrix), `INFO: transform used`, then each sample's image voxel where its prior point
/// maps inside the volume (`GCApriorToSourceVoxel`; the others keep theirs).
#[allow(clippy::too_many_arguments)]
pub fn gca_compute_sample_coords(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    mri: &Mri,
    gcas: &mut [GcaSample],
    t: &mut Transform,
    p2t: &Matrix,
) -> Result<i32, Fatal> {
    if t.ttype == MORPH_3D_TYPE {
        return Err(morph_not_ported(err, "GCAcomputeSampleCoords"));
    }
    transform_invert(g, out, err, env, dir, t, Some(mri))?;
    if t.ttype == LINEAR_VOX_TO_VOX {
        let _ = writeln!(out, "INFO: compute sample coordinates transform");
        let m = t.lta().xforms[0].m_l.clone();
        let mut sink: Vec<u8> = Vec::new();
        let mut none = std::io::sink();
        matrix_print(g, Some(&mut sink), &mut none, err, m.as_ref(), 5);
        let _ = out.write_all(&sink);
    }
    let _ = writeln!(out, "INFO: transform used");
    if gcas.is_empty() {
        return Ok(NO_ERROR);
    }
    let rows = prior_to_source_rows(g, out, err, env, dir, t, mri, p2t, "GCAcomputeSampleCoords")?;
    let show = verbose_on(g) && g.gdiag & DIAG_SHOW != 0;
    for s in gcas.iter_mut() {
        let (code, [x, y, z]) = gca_prior_to_source_voxel(g, &rows, mri, [s.xp, s.yp, s.zp]);
        if code == NO_ERROR {
            s.x = x;
            s.y = y;
            s.z = z;
            if show {
                let _ = writeln!(
                    out,
                    "label {}: ({}, {}, {}) <-- ({x}, {y}, {z})",
                    s.label, s.xp, s.yp, s.zp
                );
            }
        }
    }
    Ok(NO_ERROR)
}

/// `GCAnormalizeSamplesAllChannels(mri_in, gca, gcas, nsamples, transform, ctl_point_fname,
/// bias_sigma)`: a copy of `mri_in` normalized channel by channel
/// ([`gca_normalize_samples_one_channel`]): each frame alone when the atlas has one input and the
/// volume several, else each of the atlas's inputs.
#[allow(clippy::too_many_arguments)]
pub fn gca_normalize_samples_all_channels(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    mri_in: &Mri,
    gca: &Gca,
    gcas: &mut [GcaSample],
    nsamples: usize,
    t: &mut Transform,
    ctl_point_fname: Option<&str>,
    bias_sigma: f64,
) -> Result<Mri, Fatal> {
    let mut dst = mri_copy(g, out, err, mri_in, None)?.unwrap_new();
    if gca.ninputs == 1 && dst.nframes > 1 {
        for input in 0..dst.nframes {
            let mut frame = mri_copy_frame(g, out, err, Pair::New(&dst), input, 0)?.unwrap_new();
            gca_normalize_samples_one_channel(
                g,
                out,
                err,
                env,
                dir,
                &mut frame,
                gca,
                gcas,
                nsamples,
                t,
                ctl_point_fname,
                0,
                bias_sigma,
            )?;
            mri_copy_frame(g, out, err, Pair::Given(&frame, &mut dst), 0, input)?;
        }
    } else {
        for input in 0..gca.ninputs.max(0) {
            gca_normalize_samples_one_channel(
                g,
                out,
                err,
                env,
                dir,
                &mut dst,
                gca,
                gcas,
                nsamples,
                t,
                ctl_point_fname,
                input,
                bias_sigma,
            )?;
        }
    }
    Ok(dst)
}

/// The bias of the atlas's most likely white matter, cerebellar white matter or brain stem class
/// at the node voxel `(x, y, z)` maps to (`1000 * mean / value`, a value of 0 taken as 1, clamped
/// to 750..1250, rounded); `None` where the voxel maps outside the prior grid or no such class is
/// there (`GCAsourceVoxelToNode`, `getGCAP`).
#[allow(clippy::too_many_arguments)]
fn file_point_bias(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gca: &Gca,
    tal: &larmorx_freesurfer_core::affine::AffineMatrix,
    t: &mut Transform,
    mri: &Mri,
    v: [i32; 3],
    input_index: i32,
) -> Result<Option<i16>, Fatal> {
    let (_, p) = gca_source_voxel_to_prior(g, out, err, env, gca, tal, t, v)?;
    let n = gca_prior_to_node(g, gca, p);
    let (pc, pp) = gca_source_voxel_to_prior(g, out, err, env, gca, tal, t, v)?;
    if pc != NO_ERROR {
        return Ok(None);
    }
    let Some(gcap) = gca.prior(pp[0], pp[1], pp[2]) else {
        return Ok(None);
    };
    let gcan = gca.node(n[0], n[1], n[2]);
    let mut max_p = 0.0f64;
    let mut max_n: i32 = -1;
    let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
    for k in 0..nl {
        let l = i32::from(gcan.labels[k]);
        if !is_wm(l) && !is_cerebellar_wm(l) && l != Brain_Stem {
            continue;
        }
        let pr = f64::from(get_prior(gcap, l));
        if pr >= max_p {
            max_p = pr;
            max_n = k as i32;
        }
    }
    if max_n < 0 {
        return Ok(None);
    }
    let mean = gcan.gcs[max_n as usize].means[input_index as usize];
    let mut val = 0.0f64;
    sample_volume_frame(
        g,
        err,
        mri,
        f64::from(v[0]),
        f64::from(v[1]),
        f64::from(v[2]),
        input_index,
        &mut val,
    );
    if val.abs() < f64::from(f32::EPSILON) {
        val = 1.0;
    }
    let mut b = (f64::from(NO_BIAS as f32) * (f64::from(mean) / val)) as f32;
    // a NaN stays NaN, as FreeSurfer's two comparisons leave it
    if b < MIN_BIAS {
        b = MIN_BIAS;
    }
    if b > MAX_BIAS {
        b = MAX_BIAS;
    }
    Ok(Some(nint(g, f64::from(b)) as i16))
}

/// `GCAnormalizeSamplesOneChannel(mri_in, gca, gcas, nsamples, transform, ctl_point_fname,
/// input_index, bias_sigma)`: frame `input_index` of `mri` normalized in place by a bias field (in
/// thousandths, 1000 by default) from the control points of `ctl_point_fname` (each voxel's most
/// likely white matter class, or `1000 * 110 / value` without samples) and from the first
/// `nsamples` samples of a label above 0 (29 and 61 made unknown, kept so) at their image voxels
/// (`1000 * mean / value`, a value of 0 taken as 1); its outliers (beyond 4 standard deviations,
/// `bias field = <mean> +- <sd>`, `<n> of <total> control points discarded`) reset; spread by a
/// Voronoi diagram; smoothed (without file control points: downsampled by 2, a Gaussian of 16,
/// upsampled and padded back to the volume's extent (FS-1466), a Gaussian of 2; with them: a soap
/// bubble of 10 iterations, then a Gaussian of `bias_sigma`); each voxel times its bias (bytes
/// clamped to 0..255), stored as `MRIsetVoxVal` stores it.
#[allow(clippy::too_many_arguments)]
pub fn gca_normalize_samples_one_channel(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    mri: &mut Mri,
    gca: &Gca,
    gcas: &mut [GcaSample],
    nsamples: usize,
    t: &mut Transform,
    ctl_point_fname: Option<&str>,
    input_index: i32,
    bias_sigma: f64,
) -> Result<(), Fatal> {
    let (width, height, depth) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let mut ctrl = mri_alloc(g, out, err, width, height, depth, MRI_UCHAR)?;
    mri_copy_header(g, out, err, mri, Some(&mut ctrl))?;
    let mut bias = mri_alloc(g, out, err, width, height, depth, MRI_SHORT)?;
    mri_copy_header(g, out, err, mri, Some(&mut bias))?;
    let nctrl = if let Some(f) = ctl_point_fname {
        let mut st = NormState::default();
        mri_3d_use_file_control_points(g, out, err, env, dir, &mut st, &mut ctrl, f)?;
        mri_norm_add_file_control_points(g, out, err, &mut st, &mut ctrl, CONTROL_MARKED, None)?
    } else {
        0
    };
    let tal = (nsamples > 0 && ctl_point_fname.is_some()).then(|| template_to_prior_matrix(gca));
    // the control and bias volumes laid out in one buffer (as MRIalloc makes them): their loops
    // read and write the buffers in the loops' order (relay 62, speed; the same values)
    let fast = PlainVoxels::of(&ctrl).is_some() && PlainVoxels::of(&bias).is_some();
    let nvox = (width.max(0) as usize) * (height.max(0) as usize) * (depth.max(0) as usize);
    let marked: Vec<[i32; 3]> = if fast {
        let bc = bias.chunk.as_mut().expect("a plain volume");
        for v in bc[..2 * nvox].chunks_exact_mut(2) {
            v.copy_from_slice(&(NO_BIAS as i16).to_le_bytes());
        }
        let cc = ctrl.chunk.as_deref().expect("a plain volume");
        let (w, h) = (width as usize, height as usize);
        (0..nvox)
            .filter(|&i| i32::from(cc[i]) == CONTROL_MARKED)
            .map(|i| [(i % w) as i32, ((i / w) % h) as i32, (i / (w * h)) as i32])
            .collect()
    } else {
        let mut m = Vec::new();
        for z in 0..depth {
            for y in 0..height {
                for x in 0..width {
                    mri_set_vox_val(g, err, &mut bias, x, y, z, 0, NO_BIAS as f32, 0)?;
                    if mri_get_vox_val(g, err, &ctrl, x, y, z, 0, 0)? == CONTROL_MARKED as f32 {
                        m.push([x, y, z]);
                    }
                }
            }
        }
        m
    };
    // the control points read from the file
    for [x, y, z] in marked {
        if nsamples == 0 {
            let mut val = 0.0f64;
            sample_volume_frame(
                g,
                err,
                mri,
                f64::from(x),
                f64::from(y),
                f64::from(z),
                input_index,
                &mut val,
            );
            let b = (f64::from(NO_BIAS * DEFAULT_DESIRED_WHITE_MATTER_VALUE) / val) as f32;
            let v = nint(g, f64::from(b)) as i16;
            mri_set_vox_val(g, err, &mut bias, x, y, z, 0, f32::from(v), 0)?;
        } else {
            let tal = tal.as_ref().expect("made with file control points");
            let v = file_point_bias(g, out, err, env, gca, tal, t, mri, [x, y, z], input_index)?;
            if let Some(v) = v {
                mri_set_vox_val(g, err, &mut bias, x, y, z, 0, f32::from(v), 0)?;
            }
        }
    }
    transform_invert(g, out, err, env, dir, t, Some(mri))?;
    for s in gcas.iter_mut().take(nsamples) {
        let (xv, yv, zv) = (s.x, s.y, s.z);
        if xv < 0 || xv > width - 1 || yv < 0 || yv > height - 1 || zv < 0 || zv > depth - 1 {
            continue;
        }
        if s.label == 29 || s.label == 61 {
            s.label = 0;
        }
        if s.label > 0 {
            mri_set_vox_val(g, err, &mut ctrl, xv, yv, zv, 0, CONTROL_MARKED as f32, 0)?;
            let mut val = 0.0f64;
            sample_volume_frame(
                g,
                err,
                mri,
                f64::from(xv),
                f64::from(yv),
                f64::from(zv),
                input_index,
                &mut val,
            );
            if val.abs() < f64::from(f32::EPSILON) {
                val = 1.0;
            }
            let mean = match s.means.get(input_index as usize) {
                Some(&m) => m,
                None => {
                    // FS-1472: a control point of one mean (-r, -long) with several inputs
                    g.notices.add(
                        &FS_1472,
                        "GCAnormalizeSamplesOneChannel: a control point without the input's mean (FreeSurfer reads past its means; 0 here)",
                    );
                    0.0
                }
            };
            let b = (f64::from(NO_BIAS as f32) * (f64::from(mean) / val)) as f32;
            let v = nint(g, f64::from(b)) as i16;
            mri_set_vox_val(g, err, &mut bias, xv, yv, zv, 0, f32::from(v), 0)?;
        } else {
            mri_set_vox_val(g, err, &mut ctrl, xv, yv, zv, 0, CONTROL_NONE as f32, 0)?;
        }
    }
    // the outliers
    let (mut mean, mut sigma) = (0.0f64, 0.0f64);
    let mut num = 0i32;
    if fast {
        let cc = ctrl.chunk.as_deref().expect("a plain volume");
        let bc = bias.chunk.as_deref().expect("a plain volume");
        for i in 0..nvox {
            if i32::from(cc[i]) == CONTROL_MARKED {
                num += 1;
                let b = f32::from(i16::from_le_bytes([bc[2 * i], bc[2 * i + 1]]));
                mean = sse::add64(mean, f64::from(b));
                sigma = sse::add64(sigma, f64::from(sse::mul(b, b)));
            }
        }
    } else {
        for z in 0..depth {
            for y in 0..height {
                for x in 0..width {
                    if mri_get_vox_val(g, err, &ctrl, x, y, z, 0, 0)? == CONTROL_MARKED as f32 {
                        num += 1;
                        let b = mri_get_vox_val(g, err, &bias, x, y, z, 0, 0)?;
                        mean = sse::add64(mean, f64::from(b));
                        sigma = sse::add64(sigma, f64::from(sse::mul(b, b)));
                    }
                }
            }
        }
    }
    if num > 0 {
        mean = sse::div64(mean, f64::from(num));
        sigma = sse::sub64(sse::div64(sigma, f64::from(num)), sse::mul64(mean, mean)).sqrt();
        let _ = writeln!(
            out,
            "bias field = {} +- {}",
            cf("%2.3f", mean / f64::from(NO_BIAS)),
            cf("%2.3f", sigma / f64::from(NO_BIAS))
        );
    }
    let (mut total, mut ndisc) = (0i32, 0i32);
    let lim = sse::mul64(4.0, sigma);
    if fast {
        let cc = ctrl.chunk.as_mut().expect("a plain volume");
        let bc = bias.chunk.as_mut().expect("a plain volume");
        for i in 0..nvox {
            if i32::from(cc[i]) == CONTROL_MARKED {
                let b = f32::from(i16::from_le_bytes([bc[2 * i], bc[2 * i + 1]]));
                total += 1;
                if (f64::from(b) - mean).abs() > lim {
                    cc[i] = CONTROL_NONE as u8;
                    ndisc += 1;
                    bc[2 * i..2 * i + 2].copy_from_slice(&(NO_BIAS as i16).to_le_bytes());
                }
            }
        }
    } else {
        for z in 0..depth {
            for y in 0..height {
                for x in 0..width {
                    if mri_get_vox_val(g, err, &ctrl, x, y, z, 0, 0)? == CONTROL_MARKED as f32 {
                        let b = mri_get_vox_val(g, err, &bias, x, y, z, 0, 0)?;
                        total += 1;
                        if (f64::from(b) - mean).abs() > lim {
                            mri_set_vox_val(g, err, &mut ctrl, x, y, z, 0, CONTROL_NONE as f32, 0)?;
                            ndisc += 1;
                            mri_set_vox_val(g, err, &mut bias, x, y, z, 0, NO_BIAS as f32, 0)?;
                        }
                    }
                }
            }
        }
    }
    let _ = writeln!(out, "{ndisc} of {total} control points discarded");
    {
        // FreeSurfer passes the field as both source and destination; the source is read only at
        // the control voxels before they are written
        let src = mri_copy(g, out, err, &bias, None)?.unwrap_new();
        mri_build_voronoi_diagram(g, out, err, &src, &mut ctrl, Some(&mut bias))?;
    }
    let bias = if nctrl == 0 {
        // smooth it quite a bit
        let Ret::New(down) = mri_downsample2(g, out, err, &bias, None)? else {
            unreachable!("MRIdownsample2 without a destination makes one")
        };
        let kernel = mri_gaussian1d(g, out, err, 16.0, 100)?;
        let Ret::New(smooth) = mri_convolve_gaussian(g, out, err, Pair::New(&down), &kernel)?
        else {
            unreachable!("MRIconvolveGaussian without a destination makes one")
        };
        let Ret::New(mut up) = mri_upsample2(g, out, err, &smooth, None)? else {
            unreachable!("MRIupsample2 without a destination makes one")
        };
        if up.vg.width != width || up.vg.height != height || up.vg.depth != depth {
            let mut tmp = mri_clone_different_type(g, out, err, mri, up.mtype)?;
            let size = [up.vg.width, up.vg.height, up.vg.depth];
            mri_extract_into(
                g,
                out,
                err,
                &mut up,
                Some(&mut tmp),
                [0, 0, 0],
                size,
                [0, 0, 0],
            )?;
            pad_bias(g, err, &mut tmp, size)?;
            up = tmp;
        }
        let kernel = mri_gaussian1d(g, out, err, 2.0, 100)?;
        let Ret::New(smooth) = mri_convolve_gaussian(g, out, err, Pair::New(&up), &kernel)? else {
            unreachable!("MRIconvolveGaussian without a destination makes one")
        };
        smooth
    } else {
        // manually specified control points: don't let them be overwhelmed
        let Ret::New(smooth) = mri_soap_bubble(g, out, err, Pair::New(&bias), &ctrl, 10, -1.0)?
        else {
            unreachable!("MRIsoapBubble without a destination makes one")
        };
        let kernel = mri_gaussian1d(g, out, err, bias_sigma as f32, 100)?;
        mri_convolve_gaussian(g, out, err, Pair::Given(&smooth, &mut bias), &kernel)?;
        bias
    };
    let bias_plain = PlainVoxels::of(&bias).is_some() && bias.mtype == MRI_SHORT;
    let dst_plain = PlainVoxels::of(mri);
    let in_frames = (0..mri.nframes).contains(&input_index);
    let (w, h) = (width as usize, height as usize);
    let fbase = (input_index.max(0) as usize) * w * h * (depth.max(0) as usize);
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                let i = (z as usize * h + y as usize) * w + x as usize;
                let braw = if bias_plain {
                    let bc = bias.chunk.as_deref().expect("a plain volume");
                    f32::from(i16::from_le_bytes([bc[2 * i], bc[2 * i + 1]]))
                } else {
                    mri_get_vox_val(g, err, &bias, x, y, z, 0, 0)?
                };
                let b = sse::div(braw, NO_BIAS as f32);
                // the voxel's value (MRIsampleVolumeFrame at whole coordinates inside the volume)
                let mut val = match (dst_plain, in_frames, mri.chunk.as_deref()) {
                    (Some(_), true, Some(c)) => plain_value(c, mri.mtype, fbase + i),
                    _ => {
                        let mut v = 0.0f64;
                        sample_volume_frame(
                            g,
                            err,
                            mri,
                            f64::from(x),
                            f64::from(y),
                            f64::from(z),
                            input_index,
                            &mut v,
                        );
                        v
                    }
                };
                val = sse::mul64(val, f64::from(b));
                if mri.mtype == MRI_UCHAR {
                    if val < 0.0 {
                        val = 0.0;
                    } else if val > 255.0 {
                        val = 255.0;
                    }
                }
                let v = val as f32;
                let done =
                    dst_plain.is_some_and(|p| set_plain(g, mri, &p, x, y, z, input_index, v));
                if !done {
                    mri_set_vox_val(g, err, mri, x, y, z, input_index, v, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// The value of voxel `i` (frames, slices, rows, columns) of a plain volume's buffer, as
/// `MRIsampleVolumeFrame` gives it at whole coordinates inside the volume.
#[inline(always)]
fn plain_value(c: &[u8], mtype: i32, i: usize) -> f64 {
    match mtype {
        MRI_UCHAR => f64::from(c[i]),
        MRI_SHORT => f64::from(i16::from_le_bytes([c[2 * i], c[2 * i + 1]])),
        MRI_USHRT => f64::from(u16::from_le_bytes([c[2 * i], c[2 * i + 1]])),
        _ => f64::from(f32::from_le_bytes([
            c[4 * i],
            c[4 * i + 1],
            c[4 * i + 2],
            c[4 * i + 3],
        ])),
    }
}

/// FS-1466: the smoothed bias field of a volume of odd extent is a voxel short in that direction;
/// FreeSurfer pads it with 0 (a bias of 0: the last plane's voxels made 0 before the last
/// smoothing spreads them); by default the pad repeats the field's last plane (`reproduce`: 0).
fn pad_bias(
    g: &mut Globals,
    err: &mut dyn Write,
    tmp: &mut Mri,
    size: [i32; 3],
) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1466,
        "GCAnormalizeSamplesOneChannel: a volume of odd extent: its smoothed bias field is a voxel short and padded with 0",
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let (w, h, d) = (tmp.vg.width, tmp.vg.height, tmp.vg.depth);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                if x < size[0] && y < size[1] && z < size[2] {
                    continue;
                }
                let (xs, ys, zs) = (
                    x.min(size[0] - 1).max(0),
                    y.min(size[1] - 1).max(0),
                    z.min(size[2] - 1).max(0),
                );
                let v = mri_get_vox_val(g, err, tmp, xs, ys, zs, 0, 0)?;
                mri_set_vox_val(g, err, tmp, x, y, z, 0, v, 0)?;
            }
        }
    }
    Ok(())
}

/// `MAX_GCA_LABELS`: the length of `GCAregularizeConditionalDensities`' tables.
const MAX_GCA_LABELS: usize = 1000;

/// `GCAregularizeConditionalDensities(gca, smooth)`: each class's means moved towards the mean of
/// its label over the atlas (weighted by the label's prior at each node):
/// `mean * smooth + own * (1 - smooth)`. FS-1467: an atlas label of 1000 or more is past
/// FreeSurfer's tables (it writes memory it does not own); larmorx's tables hold it, in both
/// modes, noted.
pub fn gca_regularize_conditional_densities(g: &mut Globals, gca: &mut Gca, smooth: f32) {
    let nu = gca.ninputs.max(0) as usize;
    let top = gca
        .nodes
        .iter()
        .flat_map(|n| n.labels.iter())
        .map(|&l| usize::from(l))
        .max()
        .unwrap_or(0);
    if top >= MAX_GCA_LABELS {
        g.notices.add(
            &FS_1467,
            format!("GCAregularizeConditionalDensities: an atlas label of {top}, past FreeSurfer's tables of {MAX_GCA_LABELS}"),
        );
    }
    let nlab = MAX_GCA_LABELS.max(top + 1);
    let mut means = vec![vec![0.0f64; nlab]; nu];
    let mut wts = vec![0.0f64; nlab];
    let mut max_label = 1usize;
    for zn in 0..gca.node_depth {
        for yn in 0..gca.node_height {
            for xn in 0..gca.node_width {
                let nl = {
                    let node = gca.node(xn, yn, zn);
                    (node.nlabels.max(0) as usize).min(node.labels.len())
                };
                for n in 0..nl {
                    let label = usize::from(gca.node(xn, yn, zn).labels[n]);
                    let prior = get_node_prior(g, gca, label as i32, xn, yn, zn);
                    if prior != 0.0 {
                        let gc = &gca.node(xn, yn, zn).gcs[n];
                        wts[label] = sse::add64(wts[label], f64::from(prior));
                        for r in 0..nu {
                            means[r][label] = sse::add64(
                                means[r][label],
                                f64::from(sse::mul(gc.means[r], prior)),
                            );
                        }
                        if label > max_label {
                            max_label = label;
                        }
                    }
                }
            }
        }
    }
    for i in 0..=max_label.min(nlab - 1) {
        if wts[i].abs() >= f64::from(f32::EPSILON) {
            for r in 0..nu {
                means[r][i] = sse::div64(means[r][i], wts[i]);
            }
        }
    }
    let keep = sse::sub(1.0, smooth);
    for node in gca.nodes.iter_mut() {
        let nl = (node.nlabels.max(0) as usize)
            .min(node.labels.len())
            .min(node.gcs.len());
        for n in 0..nl {
            let label = usize::from(node.labels[n]);
            if label == 0 {
                continue;
            }
            let gc = &mut node.gcs[n];
            for r in 0..nu {
                let v = sse::add64(
                    sse::mul64(means[r][label], f64::from(smooth)),
                    f64::from(sse::mul(gc.means[r], keep)),
                );
                gc.means[r] = v as f32;
            }
        }
    }
}

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}
