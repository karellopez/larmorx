// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The smoothings `mri_fwhm` has beside the Gaussian ones (relay 8 of track G):
//! `utils/mrifilter.cpp`'s `MRImedian` (2164), `MRItemporalGSmooth` (6775) and `MRImotionBlur2D`
//! (7021), and `MRImaskedGaussianSmooth` with the mixture of two Gaussians its external variables
//! ask for ([`masked_gaussian_smooth_mix`]; `conv.rs` has it with one).
//!
//! The median's slices, the temporal filter's rows and the blur's planes run on `g.threads`
//! threads, each voxel by itself: one answer for any count.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_2076, FS_2231};
use larmorx_core::glibc_qsort::qsort;
use larmorx_core::math::{self, Libm};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::gaussian_matrix;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{
    MAX_INDEX, MRI_FLOAT, Mri, mri_alloc_sequence, mri_copy_header, mri_copy_pulse_parameters,
};
use larmorx_freesurfer_volume::arith::{Pair, mri_clone, mri_clone_by_space};

use crate::conv::{Smni, mri_gaussian_smooth_ni};
use crate::gaussmat::{self, Smoothing};
use crate::spatial_ar::Floats;

/// A volume of the program (always `float`: it converts its input).
fn floats(m: &Mri) -> Floats<'_> {
    Floats::of(m).expect("a float volume with voxels")
}

/// `compare_sort_array`: -1, 0 or 1; 0 where either is not a number.
fn compare(a: &f32, b: &f32) -> std::cmp::Ordering {
    a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
}

/// `MRImedian(mri_src, NULL, wsize, NULL)`: each voxel the element `n / 2` of the sorted `n = wsize^3`
/// values around it (`wsize^2` in a volume of one slice), the faces' voxels repeated outside.
/// Prints `wsize <w> wcubed <n>  whalf <w / 2>` (`performing 2D median filter...` for one slice).
///
/// FS-2076: the window is `2 (wsize / 2) + 1` voxels wide, so an even `wsize` gives more values than
/// the array holds. `None` after an error by default; with `reproduce` the first `n` of them, as
/// FreeSurfer sorts (what it writes past its array is not followed). Below 0: an error in both.
///
/// FS-2231: a series whose type the program changed keeps the slice table of all its frames' slices in one
/// row, so the window of a frame's last slices reaches into the next frame instead of repeating the last
/// slice. By default the last slice; with `reproduce` the next frame's (after the last frame FreeSurfer
/// reads memory that is not the volume's: the last slice).
pub fn median(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    wsize: i32,
) -> Result<Option<Mri>, Fatal> {
    if wsize < 0 || (wsize % 2 == 0 && wsize > 0) {
        g.notices.add(
            &FS_2076,
            format!("a median filter {wsize} voxels wide: FreeSurfer writes outside its array"),
        );
        if wsize < 0 || !g.notices.reproduce() {
            let _ = writeln!(
                out,
                "ERROR: the median filter's width must be an odd number: {wsize}"
            );
            return Ok(None);
        }
    }
    let mut dst = mri_clone(g, out, err, src, None)?.unwrap_new();
    mri_copy_header(g, out, err, src, Some(&mut dst))?;
    let half = wsize / 2;
    let flat = src.vg.depth == 1;
    let n = if flat {
        let _ = writeln!(out, "performing 2D median filter...");
        wsize * wsize
    } else {
        let n = wsize * wsize * wsize;
        let _ = writeln!(out, "wsize {wsize} wcubed {n}  whalf {half}");
        n
    };
    let (n, middle) = (n as usize, n as usize / 2);
    let v = floats(src);
    let row = dst.vox_per_row as usize * 4;
    let parts: Vec<(usize, &mut [u8])> = dst
        .chunk
        .as_mut()
        .expect("voxels")
        .chunks_mut(row * v.h)
        .take(v.d * v.n)
        .enumerate()
        .collect();
    // the slice (of the whole series) a window's slice `z + k` is in frame `f`
    let table = src.zi.as_deref().unwrap_or(&[]);
    let long = !flat
        && v.n > 1
        && half > 0
        && table.get((MAX_INDEX + src.vg.depth) as usize) == Some(&src.vg.depth);
    if long {
        g.notices.add(
            &FS_2231,
            "the median filter's window of a frame's last slices: FreeSurfer takes the next frame's first slices for a series that was not of floats",
        );
    }
    let long = long && g.notices.reproduce();
    let slice = |f: usize, z: usize, k: i32| {
        let zi = (z as i32 + k).max(0) as usize;
        let zi = if long { zi } else { zi.min(v.d - 1) };
        (f * v.d + zi).min(v.d * v.n - 1)
    };
    let around = |i: usize, last: usize| {
        (-half..=half).map(move |k| (i as i32 + k).clamp(0, last as i32 - 1) as usize)
    };
    team::run(g.threads, parts, |(plane, part)| {
        let (f, z) = (plane / v.d, plane % v.d);
        let mut values: Vec<f32> = Vec::with_capacity(n + 1);
        for y in 0..v.h {
            for x in 0..v.w {
                values.clear();
                for k in if flat { 0..=0 } else { -half..=half } {
                    let zi = slice(f, z, k);
                    for yi in around(y, v.h) {
                        let r = v.row(0, zi, yi);
                        for xi in around(x, v.w) {
                            values.push(f32::from_ne_bytes(r[xi]));
                        }
                    }
                }
                // (a width of 0: the voxel itself, FreeSurfer's one value in an array of none)
                values.truncate(n.max(1));
                let m = pick(&mut values, middle);
                part[y * row + x * 4..][..4].copy_from_slice(&m.to_ne_bytes());
            }
        }
    });
    Ok(Some(dst))
}

/// The element `middle` of `values` sorted by the C library's `qsort` with [`compare`]: values that are
/// equal but differ in their bits (the two zeros), and those that are not numbers, stand where its
/// merges leave them.
fn pick(values: &mut [f32], middle: usize) -> f32 {
    if values.iter().any(|v| v.is_nan()) {
        qsort(values, compare);
        return values[middle];
    }
    let zeros = values.iter().any(|v| v.to_bits() == (-0.0f32).to_bits());
    if zeros {
        qsort(values, compare);
        return values[middle];
    }
    *values
        .select_nth_unstable_by(middle, |a, b| a.total_cmp(b))
        .1
}

/// `MRItemporalGSmooth(src, mask, tstd, NULL, normtype)`: each voxel's frames multiplied by the
/// matrix of Gaussian weights of standard deviation `tstd / tr` frames (`GaussianMatrix`; `normtype`
/// 2: each row sums to 1), in `float`; the voxels outside the mask (below 0.5) copied. Prints `tstd = <g>, tr=<g>,
/// nstd <g>, normtype <n>`.
#[allow(clippy::too_many_arguments)]
pub fn temporal_gaussian_smooth(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    mask: Option<&[bool]>,
    tstd: f64,
    normtype: i32,
) -> Result<Mri, Fatal> {
    let (w, h, d) = (src.vg.width, src.vg.height, src.vg.depth);
    let mut targ = mri_alloc_sequence(g, out, err, w, h, d, MRI_FLOAT, src.nframes)?;
    mri_copy(g, out, err, src, Some(&mut targ))?;
    mri_copy_pulse_parameters(src, &mut targ);
    let nstd = sse::div64(tstd, f64::from(src.tr));
    let _ = writeln!(
        out,
        "tstd = {}, tr={}, nstd {}, normtype {normtype}",
        cfmt::g(tstd, 6),
        cfmt::g(f64::from(src.tr), 6),
        cfmt::g(nstd, 6)
    );
    let gm = gaussian_matrix(g, out, err, src.nframes, nstd as f32, normtype, None)?.unwrap_new();
    let v = floats(src);
    let n = v.n;
    let weights: Vec<f32> = (0..n * n)
        .map(|i| gm.relt((i / n) as i32 + 1, (i % n) as i32 + 1))
        .collect();
    let rows: Vec<usize> = (0..v.d * v.h).collect();
    // a row's voxels together: `sum += w v`, the frames in order, from 0
    let done = team::map(g.threads, rows, |i| {
        let (s, r) = (i / v.h, i % v.h);
        let mut sums = vec![0.0f32; n * v.w];
        for (to, w) in sums.chunks_mut(v.w).zip(weights.chunks(n)) {
            for (f, k) in w.iter().enumerate() {
                for (t, x) in to.iter_mut().zip(v.row(f, s, r)) {
                    *t = sse::add(*t, sse::mul(*k, f32::from_ne_bytes(*x)));
                }
            }
        }
        sums
    });
    let row = targ.vox_per_row as usize * 4;
    let chunk = targ.chunk.as_mut().expect("voxels");
    for (i, sums) in done.iter().enumerate() {
        let (s, r) = (i / v.h, i % v.h);
        for (f, line) in sums.chunks(v.w).enumerate() {
            let o = ((f * v.d + s) * v.h + r) * row;
            for (c, x) in line.iter().enumerate() {
                if mask.is_none_or(|m| m[i * v.w + c]) {
                    chunk[o + c * 4..][..4].copy_from_slice(&x.to_ne_bytes());
                }
            }
        }
    }
    Ok(targ)
}

/// `MRImaskedGaussianSmooth(vol, mask, std, vol)` with the mixture `mix`: the voxels outside the mask 0, the
/// volume and the mask smoothed ([`gaussmat`]'s bits are `MRIgaussianSmoothNI`'s), the voxels in the mask
/// divided (in `double`) by the smoothed mask, the others 0. Without a mask only smoothed.
#[allow(clippy::too_many_arguments)]
pub fn masked_gaussian_smooth_mix(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    vol: &mut Mri,
    mask: Option<(&Mri, &[bool])>,
    std: f64,
    mix: &Smni,
) -> Result<(), Fatal> {
    // (the smoother flushes standard output: what a crash later keeps)
    let _ = out.flush();
    let Some((mask, inside)) = mask else {
        return gaussmat::smooth(g, out, err, vol, [std; 3], mix);
    };
    let threads = g.threads;
    let plane = vol.vg.width as usize * vol.vg.height as usize;
    let planes = vol.vg.depth as usize;
    let each = |vol: &mut Mri, f: &(dyn Fn(usize, f32) -> f32 + Sync)| {
        let c = vol.chunk.as_mut().expect("voxels");
        let parts: Vec<(usize, &mut [u8])> = c.chunks_mut(plane * 4).enumerate().collect();
        team::run(threads, parts, |(i, part)| {
            let first = i % planes * plane;
            for (x, cell) in part.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *cell = f(first + x, f32::from_ne_bytes(*cell)).to_ne_bytes();
            }
        });
    };
    each(vol, &|i, v| if inside[i] { v } else { 0.0 });
    // a `float` volume of the mask (its smoothed values are kept in its own type)
    let mut sm = mri_copy(g, out, err, mask, None)?.unwrap_new();
    let s = Smoothing::of(g, out, err, vol, [std; 3], mix)?;
    let done = s.as_ref().is_some_and(|s| s.apply(threads, vol));
    if !done {
        mri_gaussian_smooth_ni(g, out, err, Pair::Same(vol), std, std, std, mix)?;
    }
    if sm.mtype == MRI_FLOAT && done {
        s.as_ref().expect("weights").apply(threads, &mut sm);
    } else {
        sm = mri_gaussian_smooth_ni(g, out, err, Pair::New(mask), std, std, std, mix)?.unwrap_new();
    }
    let weights: Vec<f32> = {
        let m = floats(&sm);
        (0..planes)
            .flat_map(|z| (0..m.h).flat_map(move |y| m.row(0, z, y)))
            .map(|b| f32::from_ne_bytes(*b))
            .collect()
    };
    each(vol, &|i, v| {
        if inside[i] {
            sse::div64(f64::from(v), f64::from(weights[i])) as f32
        } else {
            0.0
        }
    });
    Ok(())
}

/// `MB_RADIAL`, `MB_TANGENTIAL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Radius,
    Circle,
}

/// `MB2D` as the program fills it: the nearest voxel, the kernel cut off at 4 deviations.
#[derive(Clone, Debug)]
pub struct MotionBlur {
    pub along: Along,
    /// The width (mm) at the centre, and what it grows by per 100 mm from it.
    pub offset: f64,
    pub slope: f64,
    /// The centre (column, row).
    pub c0: i32,
    pub r0: i32,
    /// The step along the line (mm).
    pub delta: f64,
}

/// `MRImotionBlur2D(src, mb, NULL)`: every slice blurred along the line through each voxel and the
/// centre, or along the circle around it: a Gaussian whose width is `offset + d slope / 100` at `d`
/// mm from the centre, its samples `delta` apart (the nearest voxels; those outside the volume
/// left out, the weights not made up for it), added to the result one by one in `float`.
///
/// With a `delta` of 0 (FS-2075: the program never sets it but with `--smooth-only`) the count of
/// samples overflows to 1: each voxel is itself.
pub fn motion_blur(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    mb: &MotionBlur,
) -> Result<Mri, Fatal> {
    const CUTOFF: f64 = 4.0;
    let mut dst = mri_clone_by_space(g, out, err, src, MRI_FLOAT, -1)?;
    let v = floats(src);
    let (xs, ys) = (f64::from(src.vg.xsize), f64::from(src.vg.ysize));
    let libm = Libm::quiet(g.mode());
    let to_std = libm.log(256.0).sqrt();
    // `(int) x` as the processor converts (`cvttsd2si`)
    let int = |x: f64| {
        if x > -2147483649.0 && x < 2147483648.0 {
            x as i32
        } else {
            i32::MIN
        }
    };
    let nint = |x: f64| int(if x < 0.0 { x - 0.5 } else { x + 0.5 });
    // the samples of the voxel (c, r): the place in a plane and the weight; `None`: copied
    let samples = |c: usize, r: usize| -> Option<Vec<(usize, usize, f64)>> {
        let (dc, dr) = (c as i32 - mb.c0, r as i32 - mb.r0);
        let theta = math::atan2(f64::from(dr), f64::from(dc)) as f32;
        let (dx, dy) = (f64::from(dc) * xs, f64::from(dr) * ys);
        let d0 = (dx * dx + dy * dy).sqrt();
        let fwhm = mb.offset + d0 * mb.slope / 100.0;
        let ndlim = int((CUTOFF * (fwhm / to_std) / mb.delta).ceil());
        let nd = ndlim.wrapping_mul(2).wrapping_add(1) as f32;
        let dmin = d0 - f64::from(ndlim) * mb.delta;
        // each kept in `float`
        let (mut theta, fwhm) = (f64::from(theta), f64::from(fwhm as f32));
        let (dmin, d0) = (f64::from(dmin as f32), f64::from(d0 as f32));
        let nd = nd as i32;
        let std = fwhm / to_std;
        if std == 0.0 {
            return None;
        }
        let mut sum = 0.0f64;
        let mut kernel: Vec<f64> = (0..nd)
            .map(|k| {
                let dd = dmin + f64::from(k) * mb.delta - d0;
                let w = libm.exp(-dd * dd / (2.0 * std * std));
                sum += w;
                w
            })
            .collect();
        for w in &mut kernel {
            *w /= sum;
        }
        let step = mb.delta / d0;
        let start = theta - mb.delta * f64::from(nd) / d0 / 2.0;
        let mut d = d0;
        let mut list = Vec::with_capacity(kernel.len());
        for (k, w) in kernel.iter().enumerate() {
            match mb.along {
                Along::Radius => d = dmin + k as f64 * mb.delta,
                Along::Circle => theta = start + k as f64 * step,
            }
            let (x, y) = (d * libm.cos(theta), d * libm.sin(theta));
            let ci = nint(f64::from(mb.c0) + x / xs);
            let ri = nint(f64::from(mb.r0) + y / ys);
            if ci >= 0 && ri >= 0 && (ci as usize) < v.w && (ri as usize) < v.h {
                list.push((ci as usize, ri as usize, *w));
            }
        }
        Some(list)
    };
    let row = dst.vox_per_row as usize * 4;
    let chunk = dst.chunk.as_mut().expect("voxels");
    let planes = v.d * v.n;
    let share = planes.div_ceil(g.threads.max(1)).max(1);
    for r in 0..v.h {
        let lists = team::map(g.threads, (0..v.w).collect(), |c| samples(c, r));
        let parts: Vec<std::ops::Range<usize>> = (0..planes)
            .step_by(share)
            .map(|a| a..(a + share).min(planes))
            .collect();
        let done = team::map(g.threads, parts, |part| {
            let mut lines = Vec::with_capacity(part.len() * v.w);
            for p in part {
                let (f, s) = (p / v.d, p % v.d);
                for (c, list) in lists.iter().enumerate() {
                    lines.push(match list {
                        None => v.at(c, r, s, f),
                        Some(list) => list.iter().fold(0.0f32, |t, &(ci, ri, w)| {
                            (f64::from(t) + f64::from(v.at(ci, ri, s, f)) * w) as f32
                        }),
                    });
                }
            }
            lines
        });
        for (p, line) in done.iter().flat_map(|l| l.chunks(v.w)).enumerate() {
            let o = (p * v.h + r) * row;
            for (c, x) in line.iter().enumerate() {
                chunk[o + c * 4..][..4].copy_from_slice(&x.to_ne_bytes());
            }
        }
    }
    Ok(dst)
}
