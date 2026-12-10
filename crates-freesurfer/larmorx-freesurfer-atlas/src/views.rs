// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A volume's three image views as TIFF files: `MRIwriteImageViews` and `mriWriteImageView`
//! (`utils/mrimorph.cpp` 3822-3906 of FreeSurfer 8.2.0; track C's relay 59, for `mri_em_register
//! -w`; the registration programs of the atlas wave share it).
//!
//! A coronal, a sagittal and a horizontal slice (the diagnostic slice `Gsz`, `Gsx`, `Gsy` for a
//! coronal volume, swapped for the others; else `Gvz`, `Gvx`, `Gvy`; else the middle slice), each
//! made an image of bytes (`MRItoImageView`), rescaled so that its rows number `target_size`
//! (unless the scale is within `FLT_EPSILON` of 1) and written as `<view>_<base>.tif` (`cor`,
//! `sag`, `hor`) in the working folder.

use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::diag::DIAG_SHOW;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal, NO_ERROR};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_io::image::image_rescale;
use larmorx_freesurfer_io::imageio::image_write;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::coords::get_slice_direction;
use larmorx_freesurfer_volume::image::mri_to_image_view;

/// `MRI_CORONAL`, `MRI_SAGITTAL`, `MRI_HORIZONTAL`.
const CORONAL: i32 = 0;
const SAGITTAL: i32 = 1;
const HORIZONTAL: i32 = 2;

/// `MRIwriteImageViews(mri, base_name, target_size)` in the folder `dir`: the three views as the
/// module's header describes; `NO_ERROR`.
pub fn mri_write_image_views(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&Path>,
    mri: &Mri,
    base_name: &str,
    target_size: i32,
) -> Result<i32, Fatal> {
    let (x, y, z) = match get_slice_direction(&mri.vg) {
        SAGITTAL | HORIZONTAL => (g.gsz, g.gsy, g.gsx),
        _ => (g.gsx, g.gsy, g.gsz),
    };
    if g.gdiag & DIAG_SHOW != 0 {
        let _ = writeln!(out, "writing image views to ???_{base_name}.tif...");
    }
    let cor = if z >= 0 {
        z
    } else if g.gvz >= 0 {
        g.gvz
    } else {
        -1
    };
    view(g, out, err, dir, mri, base_name, target_size, CORONAL, cor)?;
    let sag = if x >= 0 {
        x
    } else if g.gvx >= 0 {
        g.gvx
    } else {
        -1
    };
    view(g, out, err, dir, mri, base_name, target_size, SAGITTAL, sag)?;
    let hor = if y >= 0 {
        y
    } else if g.gvy >= 0 && g.gvy < mri.vg.height {
        g.gvy
    } else {
        -1
    };
    view(
        g,
        out,
        err,
        dir,
        mri,
        base_name,
        target_size,
        HORIZONTAL,
        hor,
    )?;
    Ok(NO_ERROR)
}

/// `mriWriteImageView(mri, base_name, target_size, view, slice)`: `MRItoImageView failed` (the
/// last error code) when the view cannot be made.
#[allow(clippy::too_many_arguments)]
fn view(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&Path>,
    mri: &Mri,
    base_name: &str,
    target_size: i32,
    view: i32,
    slice: i32,
) -> Result<i32, Fatal> {
    let prefix = match view {
        SAGITTAL => "sag",
        HORIZONTAL => "hor",
        _ => "cor",
    };
    let mut im = match mri_to_image_view(g, err, mri, None, slice, view, 0)? {
        Ret::New(i) => i,
        _ => {
            let code = g.gerror;
            log::error_printf(g, err, code, "MRItoImageView failed");
            return Ok(code);
        }
    };
    let scale = target_size as f32 / im.rows as f32;
    if f64::from(scale - 1.0).abs() >= f64::from(f32::EPSILON) {
        im = image_rescale(g, err, &mut im, None, scale)?;
    }
    let fname = format!("{prefix}_{base_name}.tif");
    image_write(g, out, err, dir, Some(&im), &fname)?;
    Ok(NO_ERROR)
}
