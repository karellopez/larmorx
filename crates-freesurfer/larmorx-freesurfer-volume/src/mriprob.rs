// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Two of `utils/mriprob.cpp`'s functions (relay 8 of track G, for `mri_fill -atlas`):
//! `MRIcomputeConditionalProbabilities` (64-103) and `MRIapplyBayesLaw` (29-63).
//!
//! FreeSurfer reads and writes the volumes through byte pointers (`&MRIvox(mri, 0, y, z)`) and
//! `float` pointers whatever their type: so do these ([`covers`]: whether the bytes a loop reads
//! are the volume's; the caller stops where they are not).

use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc};

use crate::arith::mri_clone;

/// Whether a loop that reads `bytes` bytes from the start of each row of `h` rows of `d` slices
/// stays in `m`'s rows, slices and buffer (a row read past its end is the next row's start).
pub fn covers(m: &Mri, bytes: usize, h: i32, d: i32) -> bool {
    if h < 1 || d < 1 || bytes == 0 {
        return true;
    }
    if h > m.vg.height || i64::from(d) > i64::from(m.vg.depth) * i64::from(m.nframes) {
        return false;
    }
    let last = (d as usize - 1) * m.vg.height as usize + (h as usize - 1);
    let row = m.vox_per_row as usize * m.bytes_per_vox;
    m.chunk
        .as_ref()
        .is_some_and(|c| last * row + bytes <= c.len())
}

/// `bytes` bytes from the start of row `y` of slice `z` (see [`covers`]).
#[inline]
pub fn row(m: &Mri, bytes: usize, y: i32, z: i32) -> &[u8] {
    let o = (z as usize * m.vg.height as usize + y as usize)
        * (m.vox_per_row as usize * m.bytes_per_vox);
    &m.chunk.as_ref().expect("voxels")[o..o + bytes]
}

/// `MRIcomputeConditionalProbabilities(mri_T1, mri_mean, mri_std, NULL)`: a `float` volume of the
/// T1's extent: 100 times the normal density of the T1's byte given the mean's and the standard
/// deviation's bytes (a deviation of 0 is 1): `n = (float)(1 / (std * sqrt(2 pi)))`,
/// `p = n * expf(-(v - m)^2 / (2 std^2))`, `p * 100`, in `float`. The bytes give at most 65,536
/// different values: computed once each.
pub fn compute_conditional_probabilities(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    t1: &Mri,
    mean: &Mri,
    std: &Mri,
) -> Result<Mri, Fatal> {
    let (w, h, d) = (t1.vg.width, t1.vg.height, t1.vg.depth);
    let mut dst = mri_alloc(g, out, err, w, h, d, MRI_FLOAT)?;
    let libm = Libm::quiet(g.mode());
    let table: Vec<f32> = (0..=255u16)
        .flat_map(|s| {
            let std = if s == 0 { 1.0f32 } else { f32::from(s) };
            let n = (1.0 / (f64::from(std) * (2.0 * std::f64::consts::PI).sqrt())) as f32;
            let var = std * std;
            let two_var = var + var;
            (0..=255u16)
                .map(|a| {
                    let a = f32::from(a);
                    n * libm.expf(-(a * a) / two_var) * 100.0
                })
                .collect::<Vec<f32>>()
        })
        .collect();
    let n = w.max(0) as usize;
    let drow = dst.vox_per_row as usize * dst.bytes_per_vox;
    let Some(chunk) = dst.chunk.as_mut().filter(|_| n > 0) else {
        return Ok(dst);
    };
    for z in 0..d {
        for y in 0..h {
            let (pt, pm, ps) = (row(t1, n, y, z), row(mean, n, y, z), row(std, n, y, z));
            let o = (z as usize * h as usize + y as usize) * drow;
            let pd = &mut chunk[o..o + n * 4];
            for (((v, m), s), cell) in pt.iter().zip(pm).zip(ps).zip(pd.as_chunks_mut::<4>().0) {
                let p = table[usize::from(*s) * 256 + usize::from(v.abs_diff(*m))];
                *cell = p.to_ne_bytes();
            }
        }
    }
    Ok(dst)
}

/// `MRIapplyBayesLaw(mri_priors, mri_p1, mri_p2, NULL)`: a volume like the priors: the byte
/// `nint(100 p1 q / (p1 q + p2 (1 - q)))` of the two conditional probabilities and the prior `q`,
/// each a percentage, in `float`. Where both products are 0 the quotient is not a number and the
/// byte 0 (`nint`'s conversion gives the smallest `int`).
pub fn apply_bayes_law(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    priors: &Mri,
    p1: &Mri,
    p2: &Mri,
) -> Result<Mri, Fatal> {
    let mut dst = mri_clone(g, out, err, priors, None)?.unwrap_new();
    let (w, h, d) = (dst.vg.width, dst.vg.height, dst.vg.depth);
    let n = w.max(0) as usize;
    let drow = dst.vox_per_row as usize * dst.bytes_per_vox;
    let Some(chunk) = dst.chunk.as_mut().filter(|_| n > 0) else {
        return Ok(dst);
    };
    for z in 0..d {
        for y in 0..h {
            let pq = row(priors, n, y, z);
            let (a, b) = (row(p1, n * 4, y, z), row(p2, n * 4, y, z));
            let o = (z as usize * h as usize + y as usize) * drow;
            let pd = &mut chunk[o..o + n];
            for (((q, a), b), cell) in pq
                .iter()
                .zip(a.as_chunks::<4>().0)
                .zip(b.as_chunks::<4>().0)
                .zip(pd)
            {
                let prior = f32::from(*q) / 100.0;
                let mut x1 = f32::from_ne_bytes(*a) / 100.0;
                let mut x2 = f32::from_ne_bytes(*b) / 100.0;
                x1 *= prior;
                x2 *= 1.0 - prior;
                let p = x1 / (x1 + x2);
                *cell = if p.is_nan() {
                    0
                } else {
                    nint(g, f64::from(p * 100.0)) as u8
                };
            }
        }
    }
    Ok(dst)
}
