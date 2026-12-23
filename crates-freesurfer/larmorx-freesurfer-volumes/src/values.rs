// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A volume read a row at a time (larmorx's own code): what `MRIgetVoxVal` gives for each voxel of
//! the row, straight from the volume's bytes where they lie one after the other, and through
//! [`mri_get_vox_val`] (its bounds, its other types, its notices) anywhere else.

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;

/// A volume's rows.
pub struct Rows<'a> {
    mri: &'a Mri,
    /// The bytes and a voxel's size, for a volume of a common type kept in one piece.
    plain: Option<(&'a [u8], usize)>,
    /// `MRIgetVoxVal`'s `mode` (a complex volume's part).
    mode: i32,
}

impl<'a> Rows<'a> {
    pub fn new(mri: &'a Mri, mode: i32) -> Rows<'a> {
        let size: usize = match mri.mtype {
            MRI_UCHAR => 1,
            MRI_SHORT | MRI_USHRT => 2,
            MRI_INT | MRI_FLOAT => 4,
            _ => 0,
        };
        let count = [mri.vg.width, mri.vg.height, mri.vg.depth, mri.nframes]
            .iter()
            .try_fold(size, |n, &k| n.checked_mul(usize::try_from(k).ok()?));
        let w = u64::from(mri.vg.width.unsigned_abs());
        let h = u64::from(mri.vg.height.unsigned_abs());
        let d = u64::from(mri.vg.depth.unsigned_abs());
        let in_order = size > 0
            && mri.bytes_per_vox == size
            && mri.vox_per_row == w
            && mri.vox_per_slice == w * h
            && mri.vox_per_vol == w * h * d;
        let plain = match (&mri.chunk, count) {
            (Some(c), Some(n)) if in_order && c.len() >= n => Some((&c[..], size)),
            _ => None,
        };
        Rows { mri, plain, mode }
    }

    /// Row `r` of slice `s` of frame `f`, `into.len()` voxels from column `c` on (`at`: `c`, `r`, `s`, `f`).
    pub fn row(
        &self,
        g: &mut Globals,
        err: &mut dyn Write,
        at: [i32; 4],
        into: &mut [f32],
    ) -> Result<(), Fatal> {
        let [from, r, s, f] = at;
        let vg = &self.mri.vg;
        let inside = (0..vg.height).contains(&r)
            && (0..vg.depth).contains(&s)
            && (0..self.mri.nframes).contains(&f)
            && usize::try_from(from).is_ok_and(|c| c + into.len() <= vg.width.max(0) as usize);
        if let Some((bytes, size)) = self.plain.filter(|_| inside) {
            let (w, h, d) = (vg.width as usize, vg.height as usize, vg.depth as usize);
            let first =
                ((((f as usize * d) + s as usize) * h + r as usize) * w + from as usize) * size;
            let b = &bytes[first..first + into.len() * size];
            match self.mri.mtype {
                MRI_UCHAR => {
                    for (v, b) in into.iter_mut().zip(b) {
                        *v = f32::from(*b);
                    }
                }
                MRI_SHORT => each(into, b, |b| f32::from(i16::from_le_bytes(b))),
                MRI_USHRT => each(into, b, |b| f32::from(u16::from_le_bytes(b))),
                MRI_INT => each(into, b, |b| i32::from_le_bytes(b) as f32),
                _ => each(into, b, f32::from_le_bytes),
            }
            return Ok(());
        }
        for (c, v) in (from..).zip(into) {
            *v = mri_get_vox_val(g, err, self.mri, c, r, s, f, self.mode)?;
        }
        Ok(())
    }
}

fn each<const N: usize>(into: &mut [f32], bytes: &[u8], value: impl Fn([u8; N]) -> f32) {
    for (v, b) in into.iter_mut().zip(bytes.chunks_exact(N)) {
        *v = value(b.try_into().expect("a chunk of the voxel's size"));
    }
}
