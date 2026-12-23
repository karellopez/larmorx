// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A segmentation's cortex set from a hemisphere's surfaces (`utils/cma.cpp` 369-461,
//! `insert_ribbon_into_aseg`; queue item 3.5-19, `mris_volmask --edit_aseg`).

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::mri_clone;
use larmorx_freesurfer_volume::cma::*;

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::mriflood::{mris_fill_interior, mris_ribbon};
use crate::mris::Mris;

/// The structures beside which a ribbon voxel keeps its label.
const NOT_CORTEX: [i32; 20] = [
    Left_Hippocampus,
    Right_Hippocampus,
    Left_Amygdala,
    Right_Amygdala,
    Left_VentralDC,
    Right_VentralDC,
    Brain_Stem,
    Left_Lateral_Ventricle,
    Right_Lateral_Ventricle,
    Left_Inf_Lat_Vent,
    Right_Inf_Lat_Vent,
    Left_Thalamus,
    Right_Thalamus,
    Left_choroid_plexus,
    Right_choroid_plexus,
    CC_Posterior,
    CC_Mid_Posterior,
    CC_Central,
    CC_Mid_Anterior,
    CC_Anterior,
];

/// `insert_ribbon_into_aseg(aseg, aseg, white, pial, hemi)`, the segmentation changed in place, its
/// voxels with x slowest and z fastest: between the surfaces (`MRISribbon`), a voxel of either
/// hemisphere's cortex or white matter becomes this hemisphere's cortex, unless one of its 27
/// neighbours (as changed so far; the edge voxels repeated outside) is a deep structure; elsewhere
/// this hemisphere's cortex becomes its white matter inside the white surface (`MRISfillInterior`
/// at the voxel's column size), else 0. The first frame only.
pub fn insert_ribbon_into_aseg(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    aseg: &mut Mri,
    white: &mut Mris,
    pial: &Mris,
    left: bool,
) -> Result<(), Fatal> {
    let (gm, wm) = if left {
        (Left_Cerebral_Cortex, Left_Cerebral_White_Matter)
    } else {
        (Right_Cerebral_Cortex, Right_Cerebral_White_Matter)
    };
    let mut mri_white = mri_clone(g, io.out, io.err, aseg, None)?.unwrap_new();
    let ribbon = mris_ribbon(g, sg, io, white, pial, aseg, None)?.unwrap_new();
    let size = f64::from(aseg.vg.xsize);
    mris_fill_interior(g, sg, io, white, size, Some(&mut mri_white))?;
    let (w, h, d) = (aseg.vg.width, aseg.vg.height, aseg.vg.depth);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let v = mri_get_vox_val(g, io.err, aseg, x, y, z, 0, 0)?;
                let label = nint(g, f64::from(v));
                let r = mri_get_vox_val(g, io.err, &ribbon, x, y, z, 0, 0)?;
                let new = if nint(g, f64::from(r)) == 255 {
                    if !(is_cortex(label) || is_white_class(label)) {
                        continue;
                    }
                    let mut deep = false;
                    for n in 0..27 {
                        let at = |c: i32, k: i32, end: i32| (c + k - 1).clamp(0, end - 1);
                        let (i, j, k) = (at(x, n / 9, w), at(y, n / 3 % 3, h), at(z, n % 3, d));
                        let v = mri_get_vox_val(g, io.err, aseg, i, j, k, 0, 0)?;
                        deep |= NOT_CORTEX.contains(&(v as i32));
                    }
                    if deep {
                        continue;
                    }
                    gm
                } else if label != gm {
                    continue;
                } else if mri_get_vox_val(g, io.err, &mri_white, x, y, z, 0, 0)? > 0.0 {
                    wm
                } else {
                    Unknown
                };
                mri_set_vox_val(g, io.err, aseg, x, y, z, 0, new as f32, 0)?;
            }
        }
    }
    Ok(())
}
