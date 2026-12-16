// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! FS-1486 (track E's relay 34, rule A; the replica's relay 71 of track A): `mri_ca_register`'s
//! Gaussian blur of its input (each registration level's smoothed input, and `-B`) through
//! `MRIconvolveGaussian`. FreeSurfer's separable passes refuse an unsigned 16-bit destination
//! (`MRIconvolve1d: unsupported dst pixel format 10`, three times per blur) and the blur ends with
//! the input unchanged. By default such an input is blurred as a short one is (each pass's sum of
//! `float` products rounded to the nearest integer, here kept within 0 to 65535 and stored as an
//! unsigned 16-bit voxel), with FS-1486's notice; `reproduce` keeps FreeSurfer's (the library's
//! blur, its messages and the input unchanged). Other types: the library's blur.

use std::io::Write;

use larmorx_core::defects::FS_1486;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_filter::conv::mri_convolve_gaussian;
use larmorx_freesurfer_mri::mri::{MRI_USHRT, Mri};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val, ushort_voxel_value};
use larmorx_freesurfer_volume::arith::{Pair, mri_clone};

/// `MRIconvolveGaussian(mri, NULL, kernel)` of `mri_ca_register`'s input, FS-1486 corrected by
/// default for an unsigned 16-bit input (`what` names the blur in the notice).
pub fn blur_input(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mri: &Mri,
    kernel: &Mri,
    what: &str,
) -> Result<Mri, Fatal> {
    if mri.mtype == MRI_USHRT && mri.chunk.is_some() {
        if g.notices.reproduce() {
            g.notices.add(
                &FS_1486,
                format!("{what}: the unsigned 16-bit input left unblurred (FreeSurfer's)"),
            );
        } else {
            g.notices.add(
                &FS_1486,
                format!(
                    "{what}: the unsigned 16-bit input blurred (FreeSurfer leaves it unblurred)"
                ),
            );
            return gaussian_ushort(g, out, err, mri, kernel);
        }
    }
    Ok(mri_convolve_gaussian(g, out, err, Pair::New(mri), kernel)?
        .into_new()
        .expect("the blurred input"))
}

/// The three passes (width, height, depth) of each frame for an unsigned 16-bit volume, as
/// `MRIconvolve1dShort` computes them: each output voxel the `float` sum from 0 of the kernel's
/// weights times the voxels along the axis (indices past an edge taken at the edge), rounded by
/// `nint` within 0 to 65535; the clone of the source's header.
fn gaussian_ushort(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    kernel: &Mri,
) -> Result<Mri, Fatal> {
    let len = kernel.width.max(0);
    let mut k = Vec::with_capacity(len as usize);
    for i in 0..len {
        k.push(mri_get_vox_val(g, err, kernel, i, 0, 0, 0, 0)?);
    }
    let (w, h, d) = (src.width, src.height, src.depth);
    let mut dst = mri_clone(g, out, err, src, None)?.unwrap_new();
    let n = (w.max(0) * h.max(0) * d.max(0)) as usize;
    let at = |x: i32, y: i32, z: i32| ((z * h + y) * w + x) as usize;
    for f in 0..src.nframes {
        let mut a = vec![0f32; n];
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    a[at(x, y, z)] = mri_get_vox_val(g, err, src, x, y, z, f, 0)?;
                }
            }
        }
        for axis in 0..3 {
            let (lim, step) = match axis {
                0 => (w, 1i32),
                1 => (h, w),
                _ => (d, w * h),
            };
            let mut b = vec![0f32; n];
            for z in 0..d {
                for y in 0..h {
                    for x in 0..w {
                        let p = [x, y, z][axis];
                        let base = at(x, y, z) as i32 - p * step;
                        let mut total = 0.0f32;
                        for (i, &ki) in k.iter().enumerate() {
                            let q = (p + i as i32 - len / 2).clamp(0, lim - 1);
                            total = sse::add(total, sse::mul(ki, a[(base + q * step) as usize]));
                        }
                        b[at(x, y, z)] = f32::from(ushort_voxel_value(g, total));
                    }
                }
            }
            a = b;
        }
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    mri_set_vox_val(g, err, &mut dst, x, y, z, f, a[at(x, y, z)], 0)?;
                }
            }
        }
    }
    Ok(dst)
}
