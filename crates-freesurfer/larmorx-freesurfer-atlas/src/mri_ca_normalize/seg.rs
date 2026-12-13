// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_normalize -seg` / `-aseg` / `-long`: a normalization driven by a segmentation
//! (`mri_ca_normalize/mri_ca_normalize.cpp` 213-239, 1693-1763, 1976-2177 of FreeSurfer 8.2.0:
//! `normalize_from_segmentation_volume`, `normalizeChannelFromLabel`; track D's relay 62).
//!
//! Defects (`larmorx_core::defects`): FS-1475 (a volume of odd extent: the bias field is a voxel
//! short and read past its end), FS-1476 (a volume of another type than bytes, shorts, unsigned
//! shorts and floats gives no volume).

use std::io::Write;

use larmorx_core::defects::{FS_1475, FS_1476};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::conv::{mri_convolve_gaussian, mri_gaussian1d};
use larmorx_freesurfer_filter::norm::{CONTROL_MARKED, CONTROL_NONE, mri_build_voronoi_diagram};
use larmorx_freesurfer_filter::normalize::{NormState, mri_norm_gently_find_control_points};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, mri_alloc, mri_copy_header,
};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, Tri, mri_add, mri_binarize, mri_clear, mri_clone};
use larmorx_freesurfer_volume::cma::{
    Brain_Stem, Left_Cerebellum_White_Matter, Left_Cerebral_White_Matter, Left_VentralDC,
    Right_Cerebellum_White_Matter, Right_Cerebral_White_Matter, Right_VentralDC,
};
use larmorx_freesurfer_volume::mriset::{mri_copy_label, mri_erode, mri_mask, mri_open};
use larmorx_freesurfer_volume::resize::{mri_downsample2, mri_upsample2};
use larmorx_freesurfer_volume::sample::sample_volume_frame;

use super::main::{NAME, Run, SEGFAULT, cf};

/// `NO_BIAS`, `DEFAULT_DESIRED_WHITE_MATTER_VALUE`.
const NO_BIAS: i32 = 1000;
const DEFAULT_DESIRED_WHITE_MATTER_VALUE: i32 = 110;

/// `-long`'s control-point volume (`main` 213-239): for each normalization structure the voxels
/// of its label, eroded twice, their labels added into a clone of the segmentation.
pub fn long_ctrl_volume(
    g: &mut Globals,
    r: &mut Run,
    seg: &Mri,
    structures: &[i32],
) -> Result<Mri, Fatal> {
    let mut tmp = mri_clone(g, r.out, r.err, seg, None)?.unwrap_new();
    let mut ctrl = mri_clone(g, r.out, r.err, &tmp, None)?.unwrap_new();
    let mut tmp2: Option<Mri> = None;
    for &label in structures {
        mri_copy_label(g, r.err, seg, &mut tmp, label)?;
        mri_binarize(g, r.out, r.err, Pair::Same(&mut tmp), 1.0, 0.0, 1.0)?;
        mri_erode(g, r.out, r.err, Pair::Same(&mut tmp))?;
        mri_erode(g, r.out, r.err, Pair::Same(&mut tmp))?;
        match tmp2.as_mut() {
            None => {
                let m = mri_mask(g, r.out, r.err, r.env, Pair::New(seg), &tmp, 0, 0.0)?;
                tmp2 = m.into_new();
            }
            Some(t2) => {
                mri_mask(g, r.out, r.err, r.env, Pair::Given(seg, t2), &tmp, 0, 0.0)?;
            }
        }
        let t2 = tmp2.as_mut().expect("MRImask made it");
        mri_add(g, r.out, r.err, Tri::Second(t2, &mut ctrl))?;
        mri_clear(g, r.err, &mut tmp)?;
        mri_clear(g, r.err, t2)?;
    }
    Ok(ctrl)
}

/// `normalize_from_segmentation_volume(mri_src, NULL, mri_seg, structs, nstructs)`: the voxels of
/// the structures' labels, each eroded twice, together, opened; each frame normalized to them;
/// the control points `MRInormGentlyFindControlPoints` finds in the result (110, 20 above, 10
/// below, within them) kept where the segmentation is white matter, cerebellar white matter,
/// brain stem or ventral diencephalon; each frame normalized again to those.
pub fn normalize_from_segmentation_volume(
    g: &mut Globals,
    r: &mut Run,
    src: &Mri,
    seg: &Mri,
    structs: &[i32],
    fas: &[f64],
) -> Result<Mri, Fatal> {
    let _ = fas;
    let mut tmp = mri_clone(g, r.out, r.err, seg, None)?.unwrap_new();
    let mut bin = mri_clone(g, r.out, r.err, seg, None)?.unwrap_new();
    for &label in structs {
        mri_copy_label(g, r.err, seg, &mut tmp, label)?;
        mri_binarize(g, r.out, r.err, Pair::Same(&mut tmp), 1.0, 0.0, 1.0)?;
        mri_erode(g, r.out, r.err, Pair::Same(&mut tmp))?;
        mri_erode(g, r.out, r.err, Pair::Same(&mut tmp))?;
        mri_add(g, r.out, r.err, Tri::Second(&tmp, &mut bin))?;
        mri_clear(g, r.err, &mut tmp)?;
    }
    mri_open(g, r.out, r.err, Pair::Same(&mut bin))?;
    let mut dst = mri_clone(g, r.out, r.err, src, None)?.unwrap_new();
    for i in 0..src.nframes {
        normalize_channel_from_label(g, r, Some(src), &mut dst, &bin, i)?;
    }
    let mut st = NormState::default();
    mri_norm_gently_find_control_points(
        g,
        r.out,
        r.err,
        &mut st,
        &dst,
        110.0,
        20.0,
        10.0,
        Some(&mut bin),
        None,
    )?;
    // remove the control points that do not agree with the segmentation
    for x in 0..dst.vg.width {
        for y in 0..dst.vg.height {
            for z in 0..dst.vg.depth {
                let c = mri_get_vox_val(g, r.err, &bin, x, y, z, 0, 0)?;
                if nint(g, f64::from(c)) == 0 {
                    continue;
                }
                let l = mri_get_vox_val(g, r.err, seg, x, y, z, 0, 0)?;
                let label = nint(g, f64::from(l));
                let ok = [
                    Left_Cerebral_White_Matter,
                    Right_Cerebral_White_Matter,
                    Left_Cerebellum_White_Matter,
                    Right_Cerebellum_White_Matter,
                    Brain_Stem,
                    Left_VentralDC,
                    Right_VentralDC,
                ]
                .contains(&label);
                if !ok {
                    mri_set_vox_val(g, r.err, &mut bin, x, y, z, 0, 0.0, 0)?;
                }
            }
        }
    }
    for i in 0..src.nframes {
        normalize_channel_from_label(g, r, None, &mut dst, &bin, i)?;
    }
    Ok(dst)
}

/// The bias field's value at `(x, y, z)`: inside the field its voxel; outside it (FS-1475: a
/// volume of odd extent, whose field down- and upsampled is a voxel short) FreeSurfer reads on
/// through the field's memory: with `reproduce` the voxel that flat position names (`NO_BIAS`
/// past its end), by default the nearest voxel of the field.
fn bias_at(
    g: &mut Globals,
    err: &mut dyn Write,
    bias: &Mri,
    x: i32,
    y: i32,
    z: i32,
) -> Result<f32, Fatal> {
    let (w, h, d) = (bias.vg.width, bias.vg.height, bias.vg.depth);
    if x < w && y < h && z < d {
        return mri_get_vox_val(g, err, bias, x, y, z, 0, 0);
    }
    g.notices.add(
        &FS_1475,
        format!("{NAME}: a volume of odd extent: the segmentation normalization's bias field is a voxel short and FreeSurfer reads past it"),
    );
    if g.notices.reproduce() {
        if y < h && z < d {
            let flat = (i64::from(z) * i64::from(h) + i64::from(y)) * i64::from(w) + i64::from(x);
            let (x2, rest) = ((flat % i64::from(w)) as i32, flat / i64::from(w));
            let (y2, z2) = ((rest % i64::from(h)) as i32, (rest / i64::from(h)) as i32);
            if z2 < d {
                return mri_get_vox_val(g, err, bias, x2, y2, z2, 0, 0);
            }
        }
        return Ok(NO_BIAS as f32);
    }
    mri_get_vox_val(g, err, bias, x.min(w - 1), y.min(h - 1), z.min(d - 1), 0, 0)
}

/// `normalizeChannelFromLabel(mri_in, mri_dst, mri_seg, fas, input_index)` (`mri_in` `None`:
/// the destination itself): frame `input_index` normalized by a bias field (in thousandths) set
/// to `1000 * 110 / value` at every voxel of `seg` (its outliers, beyond 2 standard deviations,
/// reset: `bias field = <mean> +- <sd>`, `<n> of <total> control points discarded`), spread by a
/// Voronoi diagram and smoothed (downsampled by 2, a Gaussian of 16, upsampled, a Gaussian of 2);
/// bytes clamped to 0..255 and rounded, shorts and unsigned shorts rounded, floats as computed.
/// FS-1476: another type gives FreeSurfer's `GCAnormalizeSamples: unsupported input type <t>`
/// and no volume (it then crashes).
fn normalize_channel_from_label(
    g: &mut Globals,
    r: &mut Run,
    src: Option<&Mri>,
    dst: &mut Mri,
    seg: &Mri,
    input_index: i32,
) -> Result<(), Fatal> {
    let (width, height, depth) = (dst.vg.width, dst.vg.height, dst.vg.depth);
    let mut ctrl = mri_alloc(g, r.out, r.err, width, height, depth, MRI_UCHAR)?;
    mri_copy_header(g, r.out, r.err, src.unwrap_or(dst), Some(&mut ctrl))?;
    let mut bias = mri_alloc(g, r.out, r.err, width, height, depth, MRI_SHORT)?;
    mri_copy_header(g, r.out, r.err, src.unwrap_or(dst), Some(&mut bias))?;
    // use every voxel of the segmentation as a control point
    mri_binarize(
        g,
        r.out,
        r.err,
        Pair::Given(seg, &mut ctrl),
        1.0,
        0.0,
        CONTROL_MARKED as f32,
    )?;
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                mri_set_vox_val(g, r.err, &mut bias, x, y, z, 0, NO_BIAS as f32, 0)?;
                if mri_get_vox_val(g, r.err, &ctrl, x, y, z, 0, 0)? != CONTROL_MARKED as f32 {
                    continue;
                }
                let mut val = 0.0f64;
                sample_volume_frame(
                    g,
                    r.err,
                    src.unwrap_or(dst),
                    f64::from(x),
                    f64::from(y),
                    f64::from(z),
                    input_index,
                    &mut val,
                );
                let b = (f64::from(NO_BIAS * DEFAULT_DESIRED_WHITE_MATTER_VALUE) / val) as f32;
                let v = nint(g, f64::from(b)) as i16;
                mri_set_vox_val(g, r.err, &mut bias, x, y, z, 0, f32::from(v), 0)?;
            }
        }
    }
    // the outliers
    let (mut mean, mut sigma) = (0.0f64, 0.0f64);
    let mut num = 0i32;
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                if mri_get_vox_val(g, r.err, &ctrl, x, y, z, 0, 0)? == CONTROL_MARKED as f32 {
                    num += 1;
                    let b = mri_get_vox_val(g, r.err, &bias, x, y, z, 0, 0)?;
                    mean = sse::add64(mean, f64::from(b));
                    sigma = sse::add64(sigma, f64::from(sse::mul(b, b)));
                }
            }
        }
    }
    if num > 0 {
        mean = sse::div64(mean, f64::from(num));
        sigma = sse::sub64(sse::div64(sigma, f64::from(num)), sse::mul64(mean, mean)).sqrt();
        let _ = writeln!(
            r.out,
            "bias field = {} +- {}",
            cf("%2.3f", mean / f64::from(NO_BIAS)),
            cf("%2.3f", sigma / f64::from(NO_BIAS))
        );
    }
    let (mut total, mut ndisc) = (0i32, 0i32);
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                if mri_get_vox_val(g, r.err, &ctrl, x, y, z, 0, 0)? == CONTROL_MARKED as f32 {
                    let b = mri_get_vox_val(g, r.err, &bias, x, y, z, 0, 0)?;
                    total += 1;
                    if (f64::from(b) - mean).abs() > sse::mul64(2.0, sigma) {
                        mri_set_vox_val(g, r.err, &mut ctrl, x, y, z, 0, CONTROL_NONE as f32, 0)?;
                        ndisc += 1;
                        mri_set_vox_val(g, r.err, &mut bias, x, y, z, 0, NO_BIAS as f32, 0)?;
                    }
                }
            }
        }
    }
    let _ = writeln!(r.out, "{ndisc} of {total} control points discarded");
    {
        let copy = mri_copy(g, r.out, r.err, &bias, None)?.unwrap_new();
        mri_build_voronoi_diagram(g, r.out, r.err, &copy, &mut ctrl, Some(&mut bias))?;
    }
    let bias = {
        let Ret::New(down) = mri_downsample2(g, r.out, r.err, &bias, None)? else {
            unreachable!("MRIdownsample2 without a destination makes one")
        };
        let kernel = mri_gaussian1d(g, r.out, r.err, 16.0, 100)?;
        let Ret::New(smooth) = mri_convolve_gaussian(g, r.out, r.err, Pair::New(&down), &kernel)?
        else {
            unreachable!("MRIconvolveGaussian without a destination makes one")
        };
        let Ret::New(up) = mri_upsample2(g, r.out, r.err, &smooth, None)? else {
            unreachable!("MRIupsample2 without a destination makes one")
        };
        let kernel = mri_gaussian1d(g, r.out, r.err, 2.0, 100)?;
        let Ret::New(smooth) = mri_convolve_gaussian(g, r.out, r.err, Pair::New(&up), &kernel)?
        else {
            unreachable!("MRIconvolveGaussian without a destination makes one")
        };
        smooth
    };
    let ty = src.unwrap_or(dst).mtype;
    if !matches!(ty, MRI_UCHAR | MRI_SHORT | MRI_USHRT | MRI_FLOAT) {
        g.notices.add(
            &FS_1476,
            format!(
                "{NAME}: -seg/-aseg: a volume of type {ty}: FreeSurfer gives no volume and crashes"
            ),
        );
        log::error_printf(
            g,
            r.err,
            ERROR_UNSUPPORTED,
            &format!("GCAnormalizeSamples: unsupported input type {ty}"),
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        let _ = writeln!(
            r.err,
            "{NAME}: a volume of type {ty} cannot be normalized from a segmentation"
        );
        return Err(Fatal::Exit(1));
    }
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                let b = sse::div(bias_at(g, r.err, &bias, x, y, z)?, NO_BIAS as f32);
                let mut val = 0.0f64;
                sample_volume_frame(
                    g,
                    r.err,
                    src.unwrap_or(dst),
                    f64::from(x),
                    f64::from(y),
                    f64::from(z),
                    input_index,
                    &mut val,
                );
                val = sse::mul64(val, f64::from(b));
                let v = match ty {
                    MRI_UCHAR => {
                        let c = if val < 0.0 {
                            0.0
                        } else if val > 255.0 {
                            255.0
                        } else {
                            val
                        };
                        f32::from(nint(g, c) as u8)
                    }
                    MRI_SHORT => f32::from(nint(g, val) as i16),
                    MRI_USHRT => f32::from(nint(g, val) as u16),
                    _ => val as f32,
                };
                mri_set_vox_val(g, r.err, dst, x, y, z, input_index, v, 0)?;
            }
        }
    }
    Ok(())
}
