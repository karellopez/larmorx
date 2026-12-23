// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! How alike neighbouring voxels' time courses are, and the smoothness it stands for (relay 8 of
//! track G, for `mri_fwhm`): `utils/fmriutils.cpp`'s `fMRIsumSquare` (237), `fMRIdetrend` (1770),
//! `fMRIspatialAR1` (1812), `fMRIspatialAR2` (1979), `fMRIspatialAR1Mean` (2140),
//! `fMRIspatialARreduce` (2185), `fMRIarToFWHM` (2238), `fMRIspatialAR2Mean` (2278), `SpatialINorm`
//! (3109) and `fMRIspatialARN` (3144); `utils/randomfields.cpp`'s `RFglobalStats` (313),
//! `RFar1ToGStd` (524) and `RFar1ToFWHM` (538).
//!
//! The correlations are taken a row of voxels at a time, frame after frame (FreeSurfer: a voxel at a
//! time): each voxel's six sums add the same products in the same order, in `double`. The slices run
//! on `g.threads` threads (FreeSurfer's loops are serial), each voxel by itself; the means are
//! added in FreeSurfer's order (columns outermost, then rows, slices).
//!
//! The volumes are `float`: [`Floats`] refuses another type (the program converts its input).

use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply_d};
use larmorx_freesurfer_core::matrix_ops::{matrix_inverse, matrix_transpose};
use larmorx_freesurfer_core::sse::{add64, div64, mul64, sqrt64, sub64};
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, Mri, mri_alloc_sequence, mri_copy_header, mri_copy_pulse_parameters,
};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Tri, mri_clone, mri_clone_by_space, mri_subtract};

use crate::fmri::{fmri_covariance, fmri_matrix_multiply};

/// Below this a voxel's sum of squares (or variance) counts as none.
const TINY: f64 = 1e-6;

/// A `float` volume's rows, read straight from its buffer.
#[derive(Clone, Copy)]
pub struct Floats<'a> {
    data: &'a [u8],
    pub w: usize,
    pub h: usize,
    pub d: usize,
    pub n: usize,
    row: usize,
}

impl<'a> Floats<'a> {
    /// `None` for a volume that is not `float` or has no voxels.
    pub fn of(m: &'a Mri) -> Option<Floats<'a>> {
        let data = m.chunk.as_deref()?;
        let e = |v: i32| usize::try_from(v).ok();
        let f = Floats {
            data,
            w: e(m.vg.width)?,
            h: e(m.vg.height)?,
            d: e(m.vg.depth)?,
            n: e(m.nframes)?,
            row: m.vox_per_row as usize * 4,
        };
        (m.mtype == MRI_FLOAT && f.row * f.h * f.d * f.n <= data.len()).then_some(f)
    }

    /// The row `r` of slice `s` of frame `f`.
    #[inline]
    pub fn row(&self, f: usize, s: usize, r: usize) -> &'a [[u8; 4]] {
        let o = ((f * self.d + s) * self.h + r) * self.row;
        self.data[o..o + self.w * 4].as_chunks::<4>().0
    }

    #[inline]
    pub fn at(&self, c: usize, r: usize, s: usize, f: usize) -> f32 {
        f32::from_ne_bytes(self.row(f, s, r)[c])
    }
}

/// A `float` volume of the program (always: it converts its input).
fn floats(m: &Mri) -> Floats<'_> {
    Floats::of(m).expect("a float volume with voxels")
}

/// Whether each voxel of the mask's first frame is in it (0.5 or more), the columns innermost.
pub fn in_mask(g: &mut Globals, err: &mut dyn Write, mask: &Mri) -> Result<Vec<bool>, Fatal> {
    let (w, h, d) = (mask.vg.width, mask.vg.height, mask.vg.depth);
    let mut v = Vec::with_capacity((w.max(0) * h.max(0) * d.max(0)) as usize);
    for s in 0..d {
        for r in 0..h {
            for c in 0..w {
                let m = f64::from(mri_get_vox_val(g, err, mask, c, r, s, 0, 0)?);
                // a NaN is not below 0.5
                v.push(m >= 0.5 || m.is_nan());
            }
        }
    }
    Ok(v)
}

fn mask_of(
    g: &mut Globals,
    err: &mut dyn Write,
    mask: Option<&Mri>,
) -> Result<Option<Vec<bool>>, Fatal> {
    mask.map(|m| in_mask(g, err, m)).transpose()
}

/// `fMRIsumSquare(fmri, 0, NULL)`: each voxel's squares summed over the frames, in `float`.
pub fn sum_square(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    fmri: &Mri,
) -> Result<Mri, Fatal> {
    let (w, h, d) = (fmri.vg.width, fmri.vg.height, fmri.vg.depth);
    let mut sum = mri_alloc_sequence(g, out, err, w, h, d, MRI_FLOAT, 1)?;
    mri_copy_header(g, out, err, fmri, Some(&mut sum))?;
    let src = floats(fmri);
    let row = sum.vox_per_row as usize * 4;
    let parts: Vec<(usize, &mut [u8])> = sum
        .chunk
        .as_mut()
        .expect("voxels")
        .chunks_mut(row * src.h)
        .enumerate()
        .collect();
    team::run(g.threads, parts, |(s, part)| {
        for f in 0..src.n {
            for r in 0..src.h {
                let to = &mut part[r * row..r * row + src.w * 4];
                for (cell, v) in to.as_chunks_mut::<4>().0.iter_mut().zip(src.row(f, s, r)) {
                    let v = f32::from_ne_bytes(*v);
                    *cell = (f32::from_ne_bytes(*cell) + v * v).to_ne_bytes();
                }
            }
        }
    });
    Ok(sum)
}

/// The loop `fMRIspatialAR1` (`lag` 1) and `fMRIspatialAR2` (`lag` 2) share: for each voxel at least
/// `lag` from the edges whose `power` is not below 1e-6 and whose 27 voxels `lag` apart (itself
/// among them) are all in the mask, the six correlations with the voxels `lag` before and after it on
/// each axis: `sum(v0 v) / (scale sqrt(power0 power))`, 0 where the neighbour's power is not above
/// 1e-6. A voxel at the edge or without its neighbours in the mask is 0; one without power keeps
/// what `ar` held. The count of the voxels taken.
fn correlations(
    threads: usize,
    src: &Floats,
    power: &Floats,
    mask: Option<&[bool]>,
    lag: usize,
    scale: f64,
    ar: &mut Mri,
) -> i32 {
    let (w, h, d) = (src.w, src.h, src.d);
    let at = |c: usize, r: usize, s: usize| (s * h + r) * w + c;
    // one slice's correlations: `None` for a voxel left as it is
    let slice = |s: usize| -> (Vec<Option<[f32; 6]>>, i32) {
        let mut cells = vec![Some([0.0f32; 6]); w * h];
        let mut hits = 0;
        if s < lag || s + lag >= d {
            return (cells, hits);
        }
        let mut sums = vec![[0.0f64; 6]; w];
        let mut take = vec![false; w];
        for r in lag..h.saturating_sub(lag) {
            let p0 = power.row(0, s, r);
            let mut any = false;
            for c in lag..w.saturating_sub(lag) {
                take[c] = false;
                if f64::from(f32::from_ne_bytes(p0[c])) < TINY {
                    cells[r * w + c] = None;
                    continue;
                }
                let out_of_mask = mask.is_some_and(|m| {
                    [s - lag, s, s + lag].iter().any(|&zs| {
                        [r - lag, r, r + lag]
                            .iter()
                            .any(|&zr| [c - lag, c, c + lag].iter().any(|&zc| !m[at(zc, zr, zs)]))
                    })
                });
                if !out_of_mask {
                    take[c] = true;
                    any = true;
                    hits += 1;
                }
            }
            if !any {
                continue;
            }
            sums.fill([0.0; 6]);
            for f in 0..src.n {
                let v = src.row(f, s, r);
                let (ru, rd) = (src.row(f, s, r - lag), src.row(f, s, r + lag));
                let (su, sd) = (src.row(f, s - lag, r), src.row(f, s + lag, r));
                let g = |b: &[[u8; 4]], c: usize| f64::from(f32::from_ne_bytes(b[c]));
                for (c, t) in sums.iter_mut().enumerate().take(w - lag).skip(lag) {
                    let v0 = g(v, c);
                    t[0] += v0 * g(v, c - lag);
                    t[1] += v0 * g(v, c + lag);
                    t[2] += v0 * g(ru, c);
                    t[3] += v0 * g(rd, c);
                    t[4] += v0 * g(su, c);
                    t[5] += v0 * g(sd, c);
                }
            }
            for c in lag..w - lag {
                if !take[c] {
                    continue;
                }
                // a sum that is not a number: which one it is follows the processor's rule for the
                // operands (the neighbour's value, then the product, first)
                if sums[c].iter().any(|t| t.is_nan()) {
                    let near = [
                        (c - lag, r, s),
                        (c + lag, r, s),
                        (c, r - lag, s),
                        (c, r + lag, s),
                        (c, r, s - lag),
                        (c, r, s + lag),
                    ];
                    for (t, (x, y, z)) in sums[c].iter_mut().zip(near) {
                        *t = (0..src.n).fold(0.0, |t, f| {
                            let (v, v0) = (src.at(x, y, z, f), src.at(c, r, s, f));
                            add64(mul64(f64::from(v), f64::from(v0)), t)
                        });
                    }
                }
                let v0 = f64::from(f32::from_ne_bytes(p0[c]));
                let near = [
                    power.at(c - lag, r, s, 0),
                    power.at(c + lag, r, s, 0),
                    power.at(c, r - lag, s, 0),
                    power.at(c, r + lag, s, 0),
                    power.at(c, r, s - lag, 0),
                    power.at(c, r, s + lag, 0),
                ];
                cells[r * w + c] = Some(std::array::from_fn(|k| {
                    let p = f64::from(near[k]);
                    if p > TINY {
                        div64(sums[c][k], mul64(scale, sqrt64(mul64(p, v0)))) as f32
                    } else {
                        0.0
                    }
                }));
            }
        }
        (cells, hits)
    };
    let row = ar.vox_per_row as usize * 4;
    let chunk = ar.chunk.as_mut().expect("voxels");
    let mut hits = 0;
    // some slices at a time: no second volume of six frames
    let batch = threads.max(1) * 2;
    let mut s0 = 0;
    while s0 < d {
        let end = (s0 + batch).min(d);
        let done = team::map(threads, (s0..end).collect(), slice);
        for (s, (cells, n)) in (s0..end).zip(done) {
            hits += n;
            for (i, cell) in cells.iter().enumerate() {
                let Some(v) = cell else { continue };
                let (r, c) = (i / w, i % w);
                for (k, x) in v.iter().enumerate() {
                    let o = ((k * d + s) * h + r) * row + c * 4;
                    chunk[o..o + 4].copy_from_slice(&x.to_ne_bytes());
                }
            }
        }
        s0 = end;
    }
    hits
}

/// `fMRIspatialAR1(src, mask, ar1)`: six frames: each voxel's correlation with the voxel before and
/// after it on each axis ([`correlations`]); `ar1`, when given, is written over (a voxel without
/// power keeps what it held). Prints the count of voxels.
pub fn spatial_ar1(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    mask: Option<&Mri>,
    ar1: Option<Mri>,
) -> Result<Mri, Fatal> {
    let mut ar1 = match ar1 {
        Some(a) => a,
        None => mri_clone_by_space(g, out, err, src, MRI_FLOAT, 6)?,
    };
    let sum = sum_square(g, out, err, src)?;
    let m = mask_of(g, err, mask)?;
    let hits = correlations(
        g.threads,
        &floats(src),
        &floats(&sum),
        m.as_deref(),
        1,
        1.0,
        &mut ar1,
    );
    let _ = writeln!(out, "fMRIspatialAR1(): hit {hits} voxels");
    if hits == 0 {
        let _ = writeln!(out, "WARNING: no voxels in AR1 computation");
    }
    Ok(ar1)
}

/// The three means of `fMRIspatialAR1Mean` and `fMRIspatialAR2Mean`: over the voxels one or more
/// from the edges, in the mask, whose first frame is not 0: the sum of each axis's two frames over
/// twice their count (none: not a number).
pub fn spatial_ar_mean(ar: &Mri, mask: Option<&[bool]>) -> [f64; 3] {
    let a = floats(ar);
    let mut sum = [0.0f64; 3];
    let mut hits = 0i64;
    for c in 1..a.w.saturating_sub(1) {
        for r in 1..a.h.saturating_sub(1) {
            for s in 1..a.d.saturating_sub(1) {
                if mask.is_some_and(|m| !m[(s * a.h + r) * a.w + c]) || a.at(c, r, s, 0) == 0.0 {
                    continue;
                }
                for (k, t) in sum.iter_mut().enumerate() {
                    *t = add64(f64::from(a.at(c, r, s, 2 * k)), *t);
                    *t = add64(*t, f64::from(a.at(c, r, s, 2 * k + 1)));
                }
                hits += 1;
            }
        }
    }
    sum.map(|t| div64(t, (2 * hits) as f64))
}

/// `fMRIspatialAR2Mean(src, mask, ...)`: the means of the correlations two voxels apart, normalized
/// by the frames less one times the variances (`fMRIspatialAR2`). `None` when there is no variance
/// (one frame: the covariance's message on standard output) and a voxel two or more from every face
/// needs it; in a volume without such a voxel nothing reads it: `MRIfree`'s message of a volume that is
/// not there, and means of nothing (not a number).
pub fn spatial_ar2_mean(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    mask: Option<&Mri>,
) -> Result<Option<[f64; 3]>, Fatal> {
    let mut ar2 = mri_clone_by_space(g, out, err, src, MRI_FLOAT, 6)?;
    let Some(var) = fmri_covariance(g, out, err, src, 0, -1.0, mask, None)?.into_new() else {
        if [src.vg.width, src.vg.height, src.vg.depth]
            .iter()
            .all(|n| *n > 4)
        {
            return Ok(None);
        }
        log::error_printf(g, err, ERROR_BADPARM, "MRIfree: null pointer\n");
        return Ok(Some([div64(0.0, 0.0); 3]));
    };
    let m = mask_of(g, err, mask)?;
    correlations(
        g.threads,
        &floats(src),
        &floats(&var),
        m.as_deref(),
        2,
        f64::from(src.nframes - 1),
        &mut ar2,
    );
    Ok(Some(spatial_ar_mean(&ar2, m.as_deref())))
}

/// `fMRIspatialARreduce(arVol, mask, NULL)`: three frames: each axis's two correlations averaged,
/// where [`spatial_ar_mean`] counts the voxel; 0 elsewhere.
pub fn spatial_ar_reduce(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    ar: &Mri,
    mask: Option<&[bool]>,
) -> Result<Mri, Fatal> {
    let (w, h, d) = (ar.vg.width, ar.vg.height, ar.vg.depth);
    let mut red = mri_alloc_sequence(g, out, err, w, h, d, MRI_FLOAT, 3)?;
    mri_copy_header(g, out, err, ar, Some(&mut red))?;
    mri_copy_pulse_parameters(ar, &mut red);
    let a = floats(ar);
    for c in 1..w - 1 {
        for r in 1..h - 1 {
            for s in 1..d - 1 {
                let (x, y, z) = (c as usize, r as usize, s as usize);
                if mask.is_some_and(|m| !m[(z * a.h + y) * a.w + x]) || a.at(x, y, z, 0) == 0.0 {
                    continue;
                }
                for k in 0..3 {
                    let p = f64::from(a.at(x, y, z, 2 * k));
                    let q = f64::from(a.at(x, y, z, 2 * k + 1));
                    mri_set_vox_val(
                        g,
                        err,
                        &mut red,
                        c,
                        r,
                        s,
                        k as i32,
                        ((p + q) / 2.0) as f32,
                        0,
                    )?;
                }
            }
        }
    }
    Ok(red)
}

/// `RFar1ToFWHM(ar1, d)`: the full width at half maximum of the Gaussian that would give white noise
/// the correlation `ar1` between points `d` apart: `d / sqrt(-4 log(ar1)) sqrt(log(256))`; 0 for
/// `ar1` at or below 0.
pub fn ar1_to_fwhm(libm: &Libm, ar1: f64, d: f64) -> f64 {
    let gstd = if ar1 <= 0.0 {
        0.0
    } else {
        div64(d, sqrt64(mul64(-4.0, libm.log(ar1))))
    };
    mul64(gstd, libm.log(256.0).sqrt())
}

/// `fMRIarToFWHM(arVol, 1, fvoxsize, mask, NULL)`: [`ar1_to_fwhm`] of each frame `k` of each voxel in
/// the mask with the distance `size[k]`; 0 outside the mask.
pub fn ar_to_fwhm(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    ar: &Mri,
    size: &[f64],
    mask: Option<&[bool]>,
) -> Result<Mri, Fatal> {
    let (w, h, d) = (ar.vg.width, ar.vg.height, ar.vg.depth);
    let mut fwhm = mri_alloc_sequence(g, out, err, w, h, d, MRI_FLOAT, ar.nframes)?;
    mri_copy_header(g, out, err, ar, Some(&mut fwhm))?;
    mri_copy_pulse_parameters(ar, &mut fwhm);
    let libm = Libm::quiet(g.mode());
    let a = floats(ar);
    for s in 0..d {
        for r in 0..h {
            for c in 0..w {
                let (x, y, z) = (c as usize, r as usize, s as usize);
                if mask.is_some_and(|m| !m[(z * a.h + y) * a.w + x]) {
                    continue;
                }
                for (k, mm) in size.iter().enumerate() {
                    let v = ar1_to_fwhm(&libm, f64::from(a.at(x, y, z, k)), *mm);
                    mri_set_vox_val(g, err, &mut fwhm, c, r, s, k as i32, v as f32, 0)?;
                }
            }
        }
    }
    Ok(fwhm)
}

/// `fMRIspatialARN(src, mask, N, NULL)`: `N + 1` frames: 1, then for each distance `l` up to `N`
/// the mean of the correlations with the voxels `l` before and after on the three axes (those
/// not on the volume's faces, in the mask, with a sum of squares of 1e-6 or more). 0 at the edges; a
/// voxel outside the mask or without power is left 0. Prints `N=<n>`.
pub fn spatial_arn(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    mask: Option<&Mri>,
    n: i32,
) -> Result<Mri, Fatal> {
    let _ = writeln!(out, "N={n}");
    let mut arn = mri_clone_by_space(g, out, err, src, MRI_FLOAT, n + 1)?;
    let sum = sum_square(g, out, err, src)?;
    let m = mask_of(g, err, mask)?;
    let (v, p) = (floats(src), floats(&sum));
    let inside =
        |c: usize, r: usize, s: usize| m.as_ref().is_none_or(|m| m[(s * v.h + r) * v.w + c]);
    let slices: Vec<usize> = (1..v.d.saturating_sub(1)).collect();
    let done = team::map(g.threads, slices, |s| {
        let mut cells: Vec<(usize, usize, Vec<f32>)> = Vec::new();
        for r in 1..v.h.saturating_sub(1) {
            for c in 1..v.w.saturating_sub(1) {
                let p0 = f64::from(p.at(c, r, s, 0));
                if !inside(c, r, s) || p0 < TINY {
                    continue;
                }
                let mut frames = vec![0.0f32; n.max(0) as usize + 1];
                frames[0] = 1.0;
                for lag in 1..=n.max(0) {
                    let (mut arsum, mut hits) = (0.0f64, 0);
                    for axis in 0..3 {
                        for step in [-lag, lag] {
                            let mut q = [c as i32, r as i32, s as i32];
                            q[axis] += step;
                            let last = [v.w, v.h, v.d][axis] as i32 - 1;
                            if q[axis] <= 0 || q[axis] >= last {
                                continue;
                            }
                            let [x, y, z] = q.map(|k| k as usize);
                            let near = f64::from(p.at(x, y, z, 0));
                            if !inside(x, y, z) || near < TINY {
                                continue;
                            }
                            hits += 1;
                            let mut t = 0.0f64;
                            for f in 0..v.n {
                                t += f64::from(v.at(c, r, s, f)) * f64::from(v.at(x, y, z, f));
                            }
                            arsum += t / (p0 * near).sqrt();
                        }
                    }
                    if hits > 0 {
                        frames[lag as usize] = (arsum / f64::from(hits)) as f32;
                    }
                }
                cells.push((c, r, frames));
            }
        }
        (s, cells)
    });
    for (s, cells) in done {
        for (c, r, frames) in cells {
            for (f, x) in frames.iter().enumerate() {
                mri_set_vox_val(
                    g, err, &mut arn, c as i32, r as i32, s as i32, f as i32, *x, 0,
                )?;
            }
        }
    }
    Ok(arn)
}

/// [`global_stats`] of a volume of whole numbers below 2^20 (a scanner's): every sum is exact, whatever
/// its order. `None` for any other volume.
fn whole_stats(threads: usize, v: &Floats) -> Option<(f64, f64, f64)> {
    let nv = v.w * v.h * v.d * v.n;
    if nv == 0 || nv > 1 << 13 << 20 {
        return None;
    }
    let planes: Vec<(usize, usize)> = (0..v.n)
        .flat_map(|f| (0..v.d).map(move |s| (f, s)))
        .collect();
    let parts = team::map(threads, planes, |(f, s)| {
        let (mut sum, mut sq, mut max, mut whole) = (0i64, 0i64, i32::MIN, true);
        for r in 0..v.h {
            for x in v.row(f, s, r) {
                let x = f32::from_ne_bytes(*x);
                let k = x as i32;
                whole &= k as f32 == x && k.abs() < 1 << 20;
                sum += i64::from(k);
                sq = sq.wrapping_add(i64::from(k) * i64::from(k));
                max = max.max(k);
            }
        }
        (sum, sq, max, whole)
    });
    let (mut sum, mut sq, mut max) = (0i64, 0i64, i32::MIN);
    for (a, b, m, whole) in parts {
        if !whole {
            return None;
        }
        sum += a;
        sq = sq.checked_add(b)?;
        max = max.max(m);
    }
    // (the squares' sum as `double`s stays exact below 2^53)
    if sq >= 1 << 53 {
        return None;
    }
    let n = nv as f64;
    let mean = div64(sum as f64, n);
    let std = sqrt64(sub64(div64(sq as f64, n), mul64(mean, mean)));
    Some((mean, std, f64::from(max).max(-1_000_000.0)))
}

/// `RFglobalStats(rf, binmask, ...)`: over the voxels whose mask is not 0 as an `int` (all without a
/// mask) and their frames (the frames innermost, the columns outermost): the mean, the standard
/// deviation `sqrt(sumsq / n - mean^2)` and the maximum (from -1,000,000), in `double`.
pub fn global_stats(
    g: &mut Globals,
    err: &mut dyn Write,
    rf: &Mri,
    mask: Option<&Mri>,
) -> Result<(f64, f64, f64), Fatal> {
    let v = floats(rf);
    if mask.is_none()
        && let Some(s) = whole_stats(g.threads, &v)
    {
        return Ok(s);
    }
    let (mut sum, mut sumsq, mut nv, mut max) = (0.0f64, 0.0f64, 0i64, -1_000_000.0f64);
    for c in 0..v.w {
        for r in 0..v.h {
            for s in 0..v.d {
                if let Some(m) = mask
                    && mri_get_vox_val(g, err, m, c as i32, r as i32, s as i32, 0, 0)? as i32 == 0
                {
                    continue;
                }
                for f in 0..v.n {
                    let x = f64::from(v.at(c, r, s, f));
                    sum = add64(sum, x);
                    sumsq = add64(mul64(x, x), sumsq);
                    nv += 1;
                    if max < x {
                        max = x;
                    }
                }
            }
        }
    }
    let n = nv as f64;
    let mean = div64(sum, n);
    let std = sqrt64(sub64(div64(sumsq, n), mul64(mean, mean)));
    Ok((mean, std, max))
}

/// `SpatialINorm(vol, mask, NULL)`: the voxels whose mask is not 0 as an `int`, less the mean and
/// over the deviation of [`global_stats`]; the others 0. Prints both.
pub fn spatial_inorm(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    vol: &Mri,
    mask: Option<&Mri>,
) -> Result<Mri, Fatal> {
    let mut res = mri_clone(g, out, err, vol, None)?.unwrap_new();
    let (mean, std, _) = global_stats(g, err, vol, mask)?;
    let _ = writeln!(
        out,
        "gmean = {}, gstddev = {}",
        larmorx_freesurfer_core::cstd::fmt_f(mean, 0, 6),
        larmorx_freesurfer_core::cstd::fmt_f(std, 0, 6)
    );
    let v = floats(vol);
    for s in 0..v.d {
        for r in 0..v.h {
            for c in 0..v.w {
                let (x, y, z) = (c as i32, r as i32, s as i32);
                if let Some(m) = mask
                    && mri_get_vox_val(g, err, m, x, y, z, 0, 0)? as i32 == 0
                {
                    continue;
                }
                for f in 0..v.n {
                    let t = div64(sub64(f64::from(v.at(c, r, s, f)), mean), std);
                    mri_set_vox_val(g, err, &mut res, x, y, z, f as i32, t as f32, 0)?;
                }
            }
        }
    }
    Ok(res)
}

/// `y - X (B y)` into `res`, a row of voxels at a time: the sums of `fMRImatrixMultiply` (`v w + sum` in
/// `float`, the frames in order) and the difference of `MRIsubtract`. `false` when a number is not
/// finite (which one a sum gives then follows the operands' order: the library's functions).
fn residuals(threads: usize, y: &Mri, x: &Matrix, b: &Matrix, res: &mut Mri) -> bool {
    let v = floats(y);
    let regs = b.rows as usize;
    let weights = |m: &Matrix| -> Vec<Vec<f32>> {
        (1..=m.rows)
            .map(|r| (1..=m.cols).map(|c| m.relt(r, c)).collect())
            .collect()
    };
    let (wb, wx) = (weights(b), weights(x));
    let row = res.vox_per_row as usize * 4;
    let plane = row * v.h;
    let chunk = res.chunk.as_mut().expect("voxels");
    // the slices' planes, one of each frame
    let mut slices: Vec<Vec<&mut [u8]>> = (0..v.d).map(|_| Vec::with_capacity(v.n)).collect();
    for (k, p) in chunk.chunks_mut(plane).take(v.d * v.n).enumerate() {
        slices[k % v.d].push(p);
    }
    let parts: Vec<(usize, Vec<&mut [u8]>)> = slices.into_iter().enumerate().collect();
    team::map(threads, parts, |(s, mut planes)| {
        let mut beta = vec![vec![0.0f32; v.w]; regs];
        let mut hat = vec![0.0f32; v.w];
        let mut finite = true;
        for r in 0..v.h {
            for (sum, w) in beta.iter_mut().zip(&wb) {
                sum.fill(0.0);
                for (f, w) in w.iter().enumerate() {
                    for (t, x) in sum.iter_mut().zip(v.row(f, s, r)) {
                        *t += f32::from_ne_bytes(*x) * *w;
                    }
                }
            }
            for (f, w) in wx.iter().enumerate() {
                hat.fill(0.0);
                for (b, w) in beta.iter().zip(w) {
                    for (t, x) in hat.iter_mut().zip(b) {
                        *t += *x * *w;
                    }
                }
                let to = &mut planes[f][r * row..r * row + v.w * 4];
                let to = to.as_chunks_mut::<4>().0;
                for ((cell, x), h) in to.iter_mut().zip(v.row(f, s, r)).zip(&hat) {
                    let d = f32::from_ne_bytes(*x) - *h;
                    finite &= d.is_finite();
                    *cell = d.to_ne_bytes();
                }
            }
        }
        finite
    })
    .into_iter()
    .all(|f| f)
}

/// `fMRIdetrend(y, X)`: `y - X (X'X)^-1 X' y`, each voxel's frames. `None` after `ERROR: dimension
/// mismatch between X and input` (the rows of `x` are not the frames); a matrix without an inverse
/// ends the program (`ERROR: could not compute psuedo inverse of X`, status 1).
pub fn detrend(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    y: &Mri,
    x: &Matrix,
) -> Result<Option<Mri>, Fatal> {
    if x.rows != y.nframes {
        let _ = writeln!(out, "ERROR: dimension mismatch between X and input");
        return Ok(None);
    }
    let xt = matrix_transpose(g, out, err, x, None)?.unwrap_new();
    let xtx = matrix_multiply_d(g, out, err, Some(&xt), Some(x), None)?.unwrap_new();
    let inv = matrix_inverse(g, out, err, Some(&xtx), None)?;
    if inv.is_null() {
        let _ = writeln!(out, "ERROR: could not compute psuedo inverse of X");
        return Err(Fatal::Exit(1));
    }
    let b = matrix_multiply_d(g, out, err, Some(&inv.unwrap_new()), Some(&xt), None)?.unwrap_new();
    // (the volume the subtraction gives, to be filled)
    let mut res = mri_subtract(g, out, err, Tri::New(y, y))?.unwrap_new();
    if residuals(g.threads, y, x, &b, &mut res) {
        return Ok(Some(res));
    }
    drop(res);
    let beta = fmri_matrix_multiply(g, out, err, y, &b, None)?.unwrap_new();
    let yhat = fmri_matrix_multiply(g, out, err, &beta, x, None)?.unwrap_new();
    drop(beta);
    Ok(Some(
        mri_subtract(g, out, err, Tri::New(y, &yhat))?.unwrap_new(),
    ))
}
