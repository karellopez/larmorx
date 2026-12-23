// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A `float` volume of many frames sampled at many points (relay 4 of track F, for `mri_vol2surf`):
//! `MRIsampleSeqVolume`'s corners and weights computed once per point ([`Trilinear`]), the frames then
//! read straight from the volume's voxels ([`Frames`]), which threads can share. The same values as
//! [`crate::seq::sample_seq_volume`] gives.

use larmorx_freesurfer_core::sse::{add64, mul64};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri};

use crate::coords::index_not_in_volume;
use crate::rows;
use crate::seq::Corners;

/// A point's eight voxels (their place in a frame) and their weights.
#[derive(Clone, Copy, Debug)]
pub struct Trilinear {
    at: [u32; 8],
    w: [f64; 8],
}

impl Trilinear {
    /// The point `(x, y, z)` in voxels; `None` outside the volume.
    pub fn of(mri: &Mri, x: f64, y: f64, z: f64) -> Option<Trilinear> {
        if index_not_in_volume(mri, x, y, z) == 1 {
            return None;
        }
        let (w, h) = (mri.vg.width as u32, mri.vg.height as u32);
        let eight = Corners::of(mri, x, y, z).eight();
        Some(Trilinear {
            at: eight.map(|(x, y, z, _)| (z as u32 * h + y as u32) * w + x as u32),
            w: eight.map(|e| e.3),
        })
    }
}

/// The voxels of a `float` volume laid out as `MRIalloc` makes it.
#[derive(Clone, Copy)]
pub struct Frames<'a> {
    voxels: &'a [[u8; 4]],
    plane: usize,
    /// The volume's value outside itself.
    pub outside: f32,
}

impl<'a> Frames<'a> {
    /// `None` for a volume of another type or layout.
    pub fn of(mri: &'a Mri) -> Option<Frames<'a>> {
        if mri.mtype != MRI_FLOAT {
            return None;
        }
        let (bytes, _) = rows::plain_elems(mri)?;
        let plane = mri.vg.width as usize * mri.vg.height as usize * mri.vg.depth as usize;
        (plane <= u32::MAX as usize).then_some(Frames {
            voxels: bytes.as_chunks::<4>().0,
            plane,
            outside: mri.outside_val as f32,
        })
    }

    /// The voxel at place `at` of frame `f`.
    #[inline]
    pub fn voxel(&self, f: usize, at: usize) -> f32 {
        f32::from_ne_bytes(self.voxels[f * self.plane + at])
    }

    /// `MRIsampleSeqVolume`'s value of frame `f` at a point.
    #[inline]
    pub fn trilinear(&self, f: usize, p: &Trilinear) -> f32 {
        let plane = &self.voxels[f * self.plane..(f + 1) * self.plane];
        let v: [f64; 8] =
            std::array::from_fn(|k| f64::from(f32::from_ne_bytes(plane[p.at[k] as usize])));
        let mut s = p.w[0] * v[0];
        for (w, v) in p.w.iter().zip(&v).skip(1) {
            s += w * v;
        }
        if s.is_nan() {
            // (SSE's NaN rules choose its bits)
            s = mul64(p.w[0], v[0]);
            for (w, v) in p.w.iter().zip(&v).skip(1) {
                s = add64(s, mul64(*w, *v));
            }
        }
        s as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seq::sample_seq_volume;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_mri::mri::mri_alloc_sequence;

    #[test]
    fn the_values_of_sample_seq_volume() {
        let mut g = Globals::new(UpstreamDefects::Fix);
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let mut m = mri_alloc_sequence(&mut g, &mut o, &mut e, 5, 4, 3, MRI_FLOAT, 2).unwrap();
        let c = m.chunk.as_mut().unwrap();
        for (k, b) in c.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let v = if k == 37 {
                f32::from_bits(0x7fa0_1234)
            } else {
                (k * 7919 % 211) as f32 / 8.0
            };
            *b = v.to_ne_bytes();
        }
        let frames = Frames::of(&m).unwrap();
        for k in 0..600 {
            let at = |m: usize, n: f64| (k * m % 97) as f64 / 96.0 * (n + 1.5) - 1.0;
            let (x, y, z) = (at(31, 5.0), at(57, 4.0), at(13, 3.0));
            let mut want = [0f32; 2];
            sample_seq_volume(&mut g, &mut e, &m, x, y, z, &mut want, 0, 1).unwrap();
            let p = Trilinear::of(&m, x, y, z);
            for (f, w) in want.iter().enumerate() {
                let got = p.map_or(frames.outside, |p| frames.trilinear(f, &p));
                assert_eq!(got.to_bits(), w.to_bits(), "{x} {y} {z} {f}");
            }
        }
    }
}
