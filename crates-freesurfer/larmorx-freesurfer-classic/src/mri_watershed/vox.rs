// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIvox(mri, x, y, z)` (`include/mri.h`: frame 0's byte at column `x`, row `y`, slice `z`) as
//! an index into the volume's voxels, for the watershed's loops over `uchar` volumes.

use larmorx_freesurfer_mri::mri::Mri;

/// The element index of voxel `(x, y, z)` of frame 0 (`((z height) + y) vox_per_row + x`); the
/// callers stay inside the volume.
#[inline]
pub fn idx(m: &Mri, x: i32, y: i32, z: i32) -> usize {
    ((z as i64 * m.vg.height as i64 + y as i64) * m.vox_per_row as i64 + x as i64) as usize
}

/// The same index for a `float` volume (elements, not bytes).
#[inline]
pub fn fidx(m: &Mri, x: i32, y: i32, z: i32) -> usize {
    idx(m, x, y, z)
}

/// `MRIvox(mri, x, y, z)`.
#[inline]
pub fn vox(m: &Mri, x: i32, y: i32, z: i32) -> u8 {
    m.chunk.as_ref().expect("voxels")[idx(m, x, y, z)]
}

/// `MRIvox(mri, x, y, z) = v`.
#[inline]
pub fn set_vox(m: &mut Mri, x: i32, y: i32, z: i32, v: u8) {
    let o = idx(m, x, y, z);
    m.chunk.as_mut().expect("voxels")[o] = v;
}
