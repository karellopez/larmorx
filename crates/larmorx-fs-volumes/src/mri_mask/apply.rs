// SPDX-License-Identifier: Apache-2.0
//! The mask applied (`specs/mri_mask.md` §2.13): `MRImask`, in one pass through the memory for the
//! volumes FreeSurfer's programs meet, by the library's own function for the others.

use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use crate::voxels::{Values, encode};

/// The volume with `value` in every frame where the mask is `mask_value`; none when it cannot be
/// masked.
pub(super) fn mask(
    p: &mut Process,
    mut m: Mri,
    mask: &mut Mri,
    mask_value: i32,
    value: f32,
) -> Result<Option<Mri>, Stop> {
    if plain(p, &m, mask, value) {
        return in_place(p, m, mask, mask_value, value).map(Some);
    }
    Ok(
        match p.mri_mask(&mut m, mask, Dst::New, mask_value, value)? {
            VolOut::New(masked) => Some(masked),
            VolOut::Src => Some(m),
            _ => None,
        },
    )
}

/// Whether both volumes have one geometry and voxels that nothing special happens to.
fn plain(p: &mut Process, m: &Mri, mask: &Mri, value: f32) -> bool {
    let (mut a, mut b) = (VolGeom::default(), VolGeom::default());
    p.get_vol_geom(&m.geom, &mut a);
    p.get_vol_geom(&mask.geom, &mut b);
    let same = p.vg_is_not_equal_thresh(&a, &b, 1e-4) == 0;
    let (Some(voxels), Some(masks)) = (Values::of(m), Values::of(mask)) else {
        return false;
    };
    let within = |v: &Values<'_>, limit: f32| {
        let mut all = true;
        v.pieces(0..v.count(), |piece| {
            all &= piece.iter().fold(true, |all, v| all & (v.abs() < limit));
        });
        all
    };
    same
        && p.gdiag == 0
        && value.is_finite()
        && encode(m.kind, value).is_some()
        // (an integer goes through a `float`, a label through an `int`)
        && (m.kind != types::INT || within(&voxels, 16_777_216.0))
        && (mask.kind == types::UCHAR || within(&masks, 2_147_483_648.0))
}

fn in_place(
    p: &mut Process,
    mut m: Mri,
    mask: &Mri,
    mask_value: i32,
    value: f32,
) -> Result<Mri, Stop> {
    let mut out = p.mri_clone_new(&m)?;
    out.voxels = m.voxels.take();
    let (Some(voxels), Some(masks)) = (out.voxels.as_deref_mut(), Values::of(mask)) else {
        return Ok(out);
    };
    let (size, count) = (out.bytes_per_vox as usize, out.vox_per_vol as usize);
    let value = encode(out.kind, value).unwrap_or_default();
    if count == 0 {
        return Ok(out);
    }
    let mut labels = [0f32; 1024];
    for frame in voxels.chunks_exact_mut(count * size) {
        for (k, piece) in frame.chunks_mut(1024 * size).enumerate() {
            let labels = &mut labels[..piece.len() / size];
            masks.read(k * 1024, labels);
            let on = labels.iter().map(|&v| v as i32 == mask_value);
            match size {
                1 => put::<1>(piece, on, value),
                2 => put::<2>(piece, on, value),
                _ => put::<4>(piece, on, value),
            }
        }
    }
    Ok(out)
}

fn put<const N: usize>(piece: &mut [u8], on: impl Iterator<Item = bool>, value: [u8; 4]) {
    let value: [u8; N] = std::array::from_fn(|k| value[k]);
    for (v, on) in piece.as_chunks_mut::<N>().0.iter_mut().zip(on) {
        *v = if on { value } else { *v };
    }
}
