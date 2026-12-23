// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `GCAreinit` (`utils/gca.cpp` 448-486; relay 2 of track G, for `mri_watershed`'s atlas transforms
//! that are not voxel to voxel): an atlas given a volume's geometry.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::vol_geom::VolGeom;

use crate::gca::{Gca, gca_setup};

/// `GCAreinit(mri, gca)`: the atlas's direction cosines, centre, dimensions and voxel sizes set to
/// the volume's (a line on standard output for each dimension and voxel size that changes), then
/// its grids set up again ([`gca_setup`]).
pub fn gca_reinit(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    vg: &VolGeom,
    gca: &mut Gca,
) -> Result<(), Fatal> {
    (gca.x_r, gca.y_r, gca.z_r) = (vg.x_r, vg.y_r, vg.z_r);
    (gca.x_a, gca.y_a, gca.z_a) = (vg.x_a, vg.y_a, vg.z_a);
    (gca.x_s, gca.y_s, gca.z_s) = (vg.x_s, vg.y_s, vg.z_s);
    (gca.c_r, gca.c_a, gca.c_s) = (vg.c_r, vg.c_a, vg.c_s);
    for (name, was, is) in [
        ("width", &mut gca.width, vg.width),
        ("height", &mut gca.height, vg.height),
        ("depth", &mut gca.depth, vg.depth),
    ] {
        if *was != is {
            let _ = writeln!(out, "gca {name} modified from {was} to {is}");
        }
        *was = is;
    }
    for (name, was, is) in [
        ("xsize", &mut gca.xsize, vg.xsize),
        ("ysize", &mut gca.ysize, vg.ysize),
        ("zsize", &mut gca.zsize, vg.zsize),
    ] {
        if *was != is {
            let _ = writeln!(
                out,
                "gca {name} modified from {} to {}",
                cfmt::f(f64::from(*was), 3),
                cfmt::f(f64::from(is), 3)
            );
        }
        *was = is;
    }
    gca_setup(g, out, err, gca)?;
    let _ = out.flush();
    Ok(())
}
