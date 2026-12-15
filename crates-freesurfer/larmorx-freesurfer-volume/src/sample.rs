// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The volume samplers of `utils/mri.cpp` (3.1-36): nearest, trilinear, cubic and windowed-sinc
//! samples of a volume at a point given in voxel coordinates (`MRIsampleVolume`,
//! `MRIsampleVolumeType`, `MRIsampleVolumeFrame`, `MRIsampleVolumeFrameType`, `MRIcubicCoeff`,
//! `MRIcubicSampleVolume`, `MRIcubicSampleVolumeFrame`, `ham_sinc`, `MRIsincSampleVolume`,
//! `MRIsincSampleVolumeFrame`).
//!
//! Every sampler takes FreeSurfer's `double *pval` as `pval`: FreeSurfer leaves it as it was when
//! it returns an error before setting it, and so does the port. The voxels are read through the row
//! pointers with the element type the code names (`MRIvox`, `MRIFvox`, ...), as [`crate::rows`]
//! models them (FS-289, FS-290 for frames and volumes without voxels).
//!
//! The NaNs (the porting guide's rule "NaN bits are part of the output"): a sample of a float
//! volume sums products of weights and voxels in `double`; where two NaN products meet, the one
//! the official build keeps is decided by its operand order, read from the object code
//! (`docs/findings/freesurfer-volume.md` §5) and followed with SSE's rules
//! ([`larmorx_freesurfer_core::sse`]).
//!
//! Defects (`larmorx_core::defects`; the findings in `docs/findings/freesurfer-volume.md` §5):
//! - **FS-298** (rule A): the samplers read a volume of 64-bit integers (`MRI_LONG`) as 32-bit
//!   integers at the voxel's index: the low and high halves of other voxels. The default reads
//!   the voxel; `reproduce` FreeSurfer's halves (noted where they differ).
//! - **FS-299** (rule A): `MRIcubicSampleVolume` divides the weighted sum by the number of points
//!   it added (64 inside the volume), where its weights sum to 8: a constant volume samples to an
//!   eighth of its value. The default divides by 8, as `MRIcubicSampleVolumeFrame` does.
//! - **FS-300** (memory): `MRIcubicSampleVolumeFrame` adds the 4 x 4 x 4 points of its window
//!   whatever the volume's edge, the points outside never written (stack contents). Both modes
//!   take them as 0 (the source's own comment: "accept zeroes for the border expansion"), noted.
//! - **FS-302** (crash): the sinc samplers keep at most 128 weights per axis; a half-width whose
//!   window holds more writes past the arrays. An error in both modes.

use std::io::Write;

use larmorx_core::defects::{FS_298, FS_299, FS_300, FS_302};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_UNSUPPORTED, Fatal, NO_ERROR};
use larmorx_freesurfer_core::sse::{add64, div64, mul64};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_INT, MRI_LONG, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri,
};

use crate::coords::{index_not_in_volume, sample_volume_nearest};
use crate::rows;

/// `SAMPLE_NEAREST` and the other sampling types (`mri.h`).
pub use crate::coords::SAMPLE_NEAREST;
pub const SAMPLE_TRILINEAR: i32 = 1;
pub const SAMPLE_SINC: i32 = 2;
pub const SAMPLE_CUBIC: i32 = 3;
pub const SAMPLE_WEIGHTED: i32 = 4;
pub const SAMPLE_CUBIC_BSPLINE: i32 = 5;
pub const SAMPLE_VOTE: i32 = 6;

/// x86-64's `(int) x` (`cvttsd2si`): `INT_MIN` for NaN and values outside the `int` range.
#[inline]
pub(crate) fn cvtt(x: f64) -> i32 {
    if x.is_nan() || x >= 2_147_483_648.0 || x <= -2_147_483_649.0 {
        i32::MIN
    } else {
        // `as` truncates toward zero (no call of libm's `trunc`: x86-64's baseline has no
        // `roundsd`)
        x as i32
    }
}

/// `FEQUAL((int)x, x)`: `fabs((int)x - x) < FLT_EPSILON`, the difference in `double`. (The
/// conversion is undefined for NaN and for values outside the `int` range; x86-64's `INT_MIN`
/// and any other `int` give the same answer there: not whole.)
#[inline]
fn whole(x: f64) -> bool {
    (f64::from(cvtt(x)) - x).abs() < f64::from(f32::EPSILON)
}

/// [`whole`] of a coordinate of magnitude below 1e9 (a number in the `int` range, so the truncation
/// is `cvtt`'s without its checks): the samplers' fast paths, which test the magnitude first.
#[inline(always)]
fn whole_in_range(x: f64) -> bool {
    (f64::from(x as i32) - x).abs() < f64::from(f32::EPSILON)
}

/// The voxel `x` of row `y` of slice `sl` (`z + frame depth`) as the samplers read it, in
/// `double`: the volume's type's element; for `MRI_LONG` FreeSurfer's `long32` (FS-298).
pub(crate) fn vox(g: &mut Globals, what: &str, m: &Mri, sl: i64, y: i64, x: i64) -> f64 {
    match m.mtype {
        MRI_LONG => {
            let half = rows::read(g, what, m, sl, y, x, MRI_INT).f64();
            let full = rows::read(g, what, m, sl, y, x, MRI_LONG).f64();
            if half.to_bits() != full.to_bits() {
                g.notices.add(
                    &FS_298,
                    format!("{what} reads a 64-bit integer voxel as a 32-bit integer"),
                );
                if g.notices.reproduce() {
                    return half;
                }
            }
            full
        }
        ty => rows::read(g, what, m, sl, y, x, ty).f64(),
    }
}

/// The types the trilinear, cubic and sinc samplers read.
pub(crate) fn sampled_type(ty: i32) -> bool {
    matches!(
        ty,
        MRI_UCHAR | MRI_FLOAT | MRI_SHORT | MRI_USHRT | MRI_INT | MRI_LONG
    )
}

/// `MRIsampleVolumeType(mri, x, y, z, &val, type)`: `SAMPLE_TRILINEAR` [`sample_volume`],
/// `SAMPLE_CUBIC` [`cubic_sample_volume`], `SAMPLE_SINC` [`sinc_sample_volume`] with a half-width
/// of 5, any other type the nearest voxel ([`sample_volume_nearest`]).
#[allow(clippy::too_many_arguments)]
pub fn sample_volume_type(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    pval: &mut f64,
    ty: i32,
) -> Result<i32, Fatal> {
    match ty {
        SAMPLE_TRILINEAR => Ok(sample_volume(g, err, mri, x, y, z, pval)),
        SAMPLE_CUBIC => Ok(cubic_sample_volume(g, err, mri, x, y, z, pval)),
        SAMPLE_SINC => sinc_sample_volume(g, err, mri, x, y, z, 5, pval),
        _ => {
            let (r, v) = sample_volume_nearest(g, err, mri, x, y, z);
            *pval = v;
            Ok(r)
        }
    }
}

/// `MRIsampleVolumeFrameType(mri, x, y, z, frame, type, &val)`: whole coordinates (each within
/// `FLT_EPSILON` of its `int`) take the nearest voxel whatever the type; `SAMPLE_TRILINEAR`
/// [`sample_volume_frame`]; `SAMPLE_CUBIC_BSPLINE` the error `MRIsampleVolumeFrameType(5): First
/// create coeff image and then use it to sample (see mriBSpline).` and `SAMPLE_SINC` the error
/// `MRIsampleVolumeFrameType(2): unsupported interpolation type` (`ERROR_UNSUPPORTED`, `pval`
/// unchanged); any other type the nearest voxel of the frame ([`sample_volume_frame_nearest`]).
#[allow(clippy::too_many_arguments)]
pub fn sample_volume_frame_type(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: i32,
    ty: i32,
    pval: &mut f64,
) -> i32 {
    let ty = if whole(x) && whole(y) && whole(z) {
        SAMPLE_NEAREST
    } else {
        ty
    };
    match ty {
        SAMPLE_TRILINEAR => sample_volume_frame(g, err, mri, x, y, z, frame, pval),
        SAMPLE_CUBIC_BSPLINE => {
            log::error_printf(
                g,
                err,
                ERROR_UNSUPPORTED,
                &format!(
                    "MRIsampleVolumeFrameType({ty}): First create coeff image and then use it to sample (see mriBSpline)."
                ),
            );
            ERROR_UNSUPPORTED
        }
        SAMPLE_SINC => {
            log::error_printf(
                g,
                err,
                ERROR_UNSUPPORTED,
                &format!("MRIsampleVolumeFrameType({ty}): unsupported interpolation type"),
            );
            ERROR_UNSUPPORTED
        }
        _ => {
            let (r, v) = sample_volume_frame_nearest(g, err, mri, x, y, z, frame);
            *pval = v;
            r
        }
    }
}

/// `MRIsampleVolumeFrameType(mri, x, y, z, frame, SAMPLE_NEAREST, &val)`: `outside_val` for a
/// point unambiguously outside ([`index_not_in_volume`] 1); else the voxel of `frame` nearest to
/// it (`nint`, clamped to the volume) as a `float`, read through the row pointers (a frame the
/// volume does not have reads memory it does not own: FS-289, FS-290); another type than bytes,
/// shorts, unsigned shorts, ints and floats gives 0 and the error `MRIsampleVolumeFrameType:
/// unsupported volume type <t>` (`ERROR_UNSUPPORTED`).
#[allow(clippy::too_many_arguments)]
pub fn sample_volume_frame_nearest(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: i32,
) -> (i32, f64) {
    if index_not_in_volume(mri, x, y, z) == 1 {
        return (NO_ERROR, mri.outside_val);
    }
    let clamp = |v: i32, n: i32| {
        let v = if v < 0 { 0 } else { v };
        if v >= n { n - 1 } else { v }
    };
    let xv = clamp(nint(g, x), mri.vg.width);
    let yv = clamp(nint(g, y), mri.vg.height);
    let zv = clamp(nint(g, z), mri.vg.depth);
    let ty = mri.mtype;
    if !matches!(ty, MRI_UCHAR | MRI_SHORT | MRI_USHRT | MRI_INT | MRI_FLOAT) {
        log::error_printf(
            g,
            err,
            ERROR_UNSUPPORTED,
            &format!("MRIsampleVolumeFrameType: unsupported volume type {ty}"),
        );
        return (ERROR_UNSUPPORTED, 0.0);
    }
    let sl = i64::from(zv) + i64::from(frame) * i64::from(mri.vg.depth);
    let v = rows::read(
        g,
        "MRIsampleVolumeFrameType",
        mri,
        sl,
        i64::from(yv),
        i64::from(xv),
        ty,
    );
    (NO_ERROR, f64::from(v.f()))
}

/// `MRIsampleVolume(mri, x, y, z, &val)`: the trilinear sample of frame 0 (see
/// [`sample_volume_frame`]); whole coordinates take [`sample_volume_type`]'s nearest voxel; another
/// type gives the error `MRIsampleVolume: unsupported type <t>` (`pval` unchanged).
pub fn sample_volume(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    pval: &mut f64,
) -> i32 {
    // a volume the fast sampler reads straight: its bits, no state touched (relay 62 of track C:
    // mri_segment's plane fits call this per point)
    if let Some(v) = VolumeSampler::new(mri).and_then(|s| s.try_sample(mri, x, y, z, 0)) {
        *pval = v;
        return NO_ERROR;
    }
    if whole(x) && whole(y) && whole(z) {
        let (r, v) = sample_volume_nearest(g, err, mri, x, y, z);
        *pval = v;
        return r;
    }
    trilinear(g, err, "MRIsampleVolume", mri, x, y, z, 0, pval)
}

/// `MRIsampleVolumeFrame(mri, x, y, z, frame, &val)`: whole coordinates take the frame's nearest
/// voxel ([`sample_volume_frame_type`]); a frame at or past the volume's frames gives
/// `outside_val`, as does a point unambiguously outside; else the point is clamped to `[0, extent -
/// 1]` on each axis and the eight voxels around it are weighted by the distances (`x - (float)
/// xm`, `1 - that`, in `double`): `sum of ((wx wy) wz) v` over the corners in the order (xm, ym,
/// zm), (xm, ym, zp), (xm, yp, zm), ... (xp, yp, zp); another type gives the error
/// `MRIsampleVolumeFrame: unsupported type <t>` (`pval` unchanged).
#[allow(clippy::too_many_arguments)]
pub fn sample_volume_frame(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: i32,
    pval: &mut f64,
) -> i32 {
    // a volume the fast sampler reads straight: its bits, no state touched (relay 62 of track C)
    if let Some(v) = VolumeSampler::new(mri).and_then(|s| s.try_sample(mri, x, y, z, frame)) {
        *pval = v;
        return NO_ERROR;
    }
    sample_volume_frame_general(g, err, mri, x, y, z, frame, pval)
}

/// [`sample_volume_frame`] without its fast path ([`VolumeSampler`]): every point through the
/// general reads (the samplers' tests and benchmarks compare against it).
#[allow(clippy::too_many_arguments)]
pub fn sample_volume_frame_general(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: i32,
    pval: &mut f64,
) -> i32 {
    if whole(x) && whole(y) && whole(z) {
        return sample_volume_frame_type(g, err, mri, x, y, z, frame, SAMPLE_NEAREST, pval);
    }
    if frame >= mri.nframes {
        *pval = mri.outside_val;
        return NO_ERROR;
    }
    trilinear(g, err, "MRIsampleVolumeFrame", mri, x, y, z, frame, pval)
}

/// [`sample_volume_frame`] of a volume of bytes, faster (the Powell registration's costs sample
/// its byte images millions of times an evaluation): the same operations in the same order, the
/// voxels read straight from the volume's buffer where every corner lies inside it; any other
/// call (a frame the volume does not have, a coordinate past the `int` range) goes through
/// [`sample_volume_frame`] itself. Made by [`ByteSampler::new`] for a byte volume whose rows are
/// laid out as its row pointers step them (`None` otherwise). A copy is cheap (the threads of a
/// cost each read their own).
#[derive(Clone, Copy)]
pub struct ByteSampler<'a> {
    data: &'a [u8],
    w: i32,
    h: i32,
    d: i32,
    /// `w - 1`, `h - 1`, `d - 1` as [`index_not_in_volume`] compares them
    last: [f64; 3],
    nframes: i32,
    /// the bytes from one row to the next (`vox_per_row`)
    row: usize,
    outside: f64,
}

impl<'a> ByteSampler<'a> {
    /// The sampler of `mri` when it is a byte volume with its voxels (`None` otherwise).
    pub fn new(mri: &'a Mri) -> Option<ByteSampler<'a>> {
        let data = mri.chunk.as_deref()?;
        let (w, h, d, nf) = (mri.vg.width, mri.vg.height, mri.vg.depth, mri.nframes);
        if mri.mtype != MRI_UCHAR || mri.bytes_per_vox != 1 || w < 1 || h < 1 || d < 1 || nf < 1 {
            return None;
        }
        let row = usize::try_from(mri.vox_per_row).ok()?;
        let rows = (d as usize)
            .checked_mul(nf as usize)?
            .checked_mul(h as usize)?;
        let need = rows.checked_mul(row)?;
        if row < w as usize || (need as u64) > mri.bytes_total || need > data.len() {
            return None;
        }
        Some(ByteSampler {
            data,
            w,
            h,
            d,
            last: [f64::from(w - 1), f64::from(h - 1), f64::from(d - 1)],
            nframes: nf,
            row,
            outside: mri.outside_val,
        })
    }

    #[inline(always)]
    fn at(&self, sl: i32, y: i32, x: i32) -> f64 {
        let o = (sl as usize * self.h as usize + y as usize) * self.row + x as usize;
        f64::from(self.data[o])
    }

    /// `MRIsampleVolumeFrame(mri, x, y, z, frame, &v)` (`mri` the sampler's volume).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn sample(
        &self,
        g: &mut Globals,
        err: &mut dyn Write,
        mri: &Mri,
        x: f64,
        y: f64,
        z: f64,
        frame: i32,
        pval: &mut f64,
    ) -> i32 {
        match self.try_sample(mri, x, y, z, frame) {
            Some(v) => {
                *pval = v;
                NO_ERROR
            }
            None => sample_volume_frame_general(g, err, mri, x, y, z, frame, pval),
        }
    }

    /// [`ByteSampler::sample`] where it reads the buffer straight (`Some(value)`, the same bits),
    /// `None` where it would go through [`sample_volume_frame`] (a frame the volume does not have,
    /// a coordinate of magnitude 1e9 or more): no state touched, so the samples of a cost can be
    /// taken on several threads and a chunk that meets a `None` taken again in order.
    #[inline]
    pub fn try_sample(&self, mri: &Mri, x: f64, y: f64, z: f64, frame: i32) -> Option<f64> {
        let lim = 1.0e9;
        if !(0..self.nframes).contains(&frame) || !(x.abs() < lim && y.abs() < lim && z.abs() < lim)
        {
            return None;
        }
        let (w, h, d) = (self.w, self.h, self.d);
        if whole_in_range(x) && whole_in_range(y) && whole_in_range(z) {
            // the nearest voxel (`sample_volume_frame_nearest`, `nint` of a number in range)
            if index_not_in_volume(mri, x, y, z) == 1 {
                return Some(self.outside);
            }
            let near = |v: f64, n: i32| {
                let v = (if v < 0.0 { v - 0.5 } else { v + 0.5 }) as i32;
                v.clamp(0, n - 1)
            };
            let (xv, yv, zv) = (near(x, w), near(y, h), near(z, d));
            return Some(self.at(zv + frame * d, yv, xv));
        }
        // a point inside the volume's extent: `MRIindexNotInVolume` 0 and no clamping (relay 56:
        // tested here, with the extent's limits kept, before the general test)
        let [lw, lh, ld] = self.last;
        let inside = x >= 0.0 && x <= lw && y >= 0.0 && y <= lh && z >= 0.0 && z <= ld;
        let (x, y, z) = if inside {
            (x, y, z)
        } else {
            if index_not_in_volume(mri, x, y, z) == 1 {
                return Some(self.outside);
            }
            let clampf = |v: f64, n: i32| {
                let v = if v >= f64::from(n) {
                    f64::from(n) - 1.0
                } else {
                    v
                };
                if v < 0.0 { 0.0 } else { v }
            };
            (clampf(x, w), clampf(y, h), clampf(z, d))
        };
        // each coordinate a number in [0, extent): `cvtt`'s truncation, never below 0
        let (xm, ym, zm) = (x as i32, y as i32, z as i32);
        let (xp, yp, zp) = (
            (xm + 1).min(w - 1),
            (ym + 1).min(h - 1),
            (zm + 1).min(d - 1),
        );
        let xmd = x - f64::from(xm as f32);
        let ymd = y - f64::from(ym as f32);
        let zmd = z - f64::from(zm as f32);
        let (xpd, ypd, zpd) = (1.0 - xmd, 1.0 - ymd, 1.0 - zmd);
        // the corners' rows (slice and row of each), then the corners and the additions as
        // `trilinear`'s; a byte voxel and these weights are finite, so no NaN arises and the plain
        // operations are SSE's
        let (h, row) = (self.h as usize, self.row);
        let base = (frame * d) as usize;
        let r = |yi: i32, zi: i32| ((base + zi as usize) * h + yi as usize) * row;
        let (rmm, rpm, rmp, rpp) = (r(ym, zm), r(yp, zm), r(ym, zp), r(yp, zp));
        let (xm, xp) = (xm as usize, xp as usize);
        let v = |o: usize| f64::from(self.data[o]);
        let t1 = xpd * ypd * zpd * v(rmm + xm);
        let t2 = xpd * ypd * zmd * v(rmp + xm);
        let t3 = xpd * ymd * zpd * v(rpm + xm);
        let t4 = xpd * ymd * zmd * v(rpp + xm);
        let t5 = xmd * ypd * zpd * v(rmm + xp);
        let t6 = xmd * ypd * zmd * v(rmp + xp);
        let t7 = xmd * ymd * zpd * v(rpm + xp);
        let t8 = xmd * ymd * zmd * v(rpp + xp);
        // `trilinear`'s order of additions (IEEE addition commutes: `t4 + s` is `s + t4` here)
        let mut s = t1 + t2;
        s += t3;
        s += t4;
        s += t5;
        s += t6;
        s += t7;
        s += t8;
        Some(s)
    }
}

/// A voxel type [`VolumeSampler`] reads: its size and its value as the trilinear sum reads it
/// (`(double)` of the element) and as the nearest voxel reads it (`(float)`, then `double`).
trait Elem {
    const SIZE: usize;
    /// whether a value can be NaN or infinite (then the sums follow SSE's NaN rules)
    const SPECIALS: bool;
    fn tri(b: &[u8], o: usize) -> f64;
    fn near(b: &[u8], o: usize) -> f64;
}

struct U8;
struct I16;
struct U16;
struct I32;
struct F32;

impl Elem for U8 {
    const SIZE: usize = 1;
    const SPECIALS: bool = false;
    #[inline(always)]
    fn tri(b: &[u8], o: usize) -> f64 {
        f64::from(b[o])
    }
    #[inline(always)]
    fn near(b: &[u8], o: usize) -> f64 {
        f64::from(b[o])
    }
}

impl Elem for I16 {
    const SIZE: usize = 2;
    const SPECIALS: bool = false;
    #[inline(always)]
    fn tri(b: &[u8], o: usize) -> f64 {
        // one range check for the two bytes
        let v: [u8; 2] = b[o..o + 2].try_into().expect("two bytes");
        f64::from(i16::from_le_bytes(v))
    }
    #[inline(always)]
    fn near(b: &[u8], o: usize) -> f64 {
        Self::tri(b, o)
    }
}

impl Elem for U16 {
    const SIZE: usize = 2;
    const SPECIALS: bool = false;
    #[inline(always)]
    fn tri(b: &[u8], o: usize) -> f64 {
        // one range check for the two bytes
        let v: [u8; 2] = b[o..o + 2].try_into().expect("two bytes");
        f64::from(u16::from_le_bytes(v))
    }
    #[inline(always)]
    fn near(b: &[u8], o: usize) -> f64 {
        Self::tri(b, o)
    }
}

impl Elem for I32 {
    const SIZE: usize = 4;
    const SPECIALS: bool = false;
    #[inline(always)]
    fn tri(b: &[u8], o: usize) -> f64 {
        let v: [u8; 4] = b[o..o + 4].try_into().expect("four bytes");
        f64::from(i32::from_le_bytes(v))
    }
    #[inline(always)]
    fn near(b: &[u8], o: usize) -> f64 {
        // the nearest voxel is read as a `float` (an integer above 2^24 rounded to nearest)
        let v: [u8; 4] = b[o..o + 4].try_into().expect("four bytes");
        f64::from(i32::from_le_bytes(v) as f32)
    }
}

impl Elem for F32 {
    const SIZE: usize = 4;
    const SPECIALS: bool = true;
    #[inline(always)]
    fn tri(b: &[u8], o: usize) -> f64 {
        let v: [u8; 4] = b[o..o + 4].try_into().expect("four bytes");
        f64::from(f32::from_le_bytes(v))
    }
    #[inline(always)]
    fn near(b: &[u8], o: usize) -> f64 {
        Self::tri(b, o)
    }
}

/// The voxel types of a [`VolumeSampler`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    U8,
    I16,
    U16,
    I32,
    F32,
}

/// [`sample_volume_frame`] (`MRIsampleVolumeFrame`, and so `MRIsampleVolume` at frame 0) of a
/// volume of bytes, shorts, unsigned shorts, ints or `float`s, faster: [`ByteSampler`]'s twin for
/// every type the trilinear sum reads straight (relay 60 of track C, for mri_ca_register's float
/// volumes). The same operations in the same order: the nearest voxel for whole coordinates (read
/// as a `float`), else the eight corners' weighted sum in `double` (a `float` volume's with SSE's
/// NaN rules, the official build's operand order). Made by [`VolumeSampler::new`] for a volume
/// whose rows lie in its buffer as its row pointers step them, as the general function reads them
/// straight (`None` otherwise: `MRI_LONG`, FS-298, and every other type included);
/// [`VolumeSampler::try_sample`] answers `None` where the general function must decide (a frame the
/// volume does not have, a coordinate that is not finite or of magnitude 1e9 or more). A copy is
/// cheap (the threads of a cost each read their own).
#[derive(Clone, Copy)]
pub struct VolumeSampler<'a> {
    data: &'a [u8],
    w: i32,
    h: i32,
    d: i32,
    /// `w - 1`, `h - 1`, `d - 1` as [`index_not_in_volume`] compares them
    last: [f64; 3],
    nframes: i32,
    /// the voxels from one row to the next (`vox_per_row`)
    row: usize,
    kind: Kind,
    outside: f64,
}

impl<'a> VolumeSampler<'a> {
    /// The sampler of `mri` when it is a volume of bytes, shorts, unsigned shorts, ints or
    /// `float`s with its voxels, laid out as [`sample_volume_frame`] reads them straight.
    pub fn new(mri: &'a Mri) -> Option<VolumeSampler<'a>> {
        let (kind, size) = match mri.mtype {
            MRI_UCHAR => (Kind::U8, 1usize),
            MRI_SHORT => (Kind::I16, 2),
            MRI_USHRT => (Kind::U16, 2),
            MRI_INT => (Kind::I32, 4),
            MRI_FLOAT => (Kind::F32, 4),
            _ => return None,
        };
        // the general function's direct reads (`plain_rows`) for every frame
        let (data, row, s) = plain_rows(mri, 0)?;
        if s != size {
            return None;
        }
        let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
        Some(VolumeSampler {
            data,
            w,
            h,
            d,
            last: [f64::from(w - 1), f64::from(h - 1), f64::from(d - 1)],
            nframes: mri.nframes,
            row,
            kind,
            outside: mri.outside_val,
        })
    }

    /// `MRIsampleVolumeFrame(mri, x, y, z, frame, &v)` (`mri` the sampler's volume).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn sample(
        &self,
        g: &mut Globals,
        err: &mut dyn Write,
        mri: &Mri,
        x: f64,
        y: f64,
        z: f64,
        frame: i32,
        pval: &mut f64,
    ) -> i32 {
        match self.try_sample(mri, x, y, z, frame) {
            Some(v) => {
                *pval = v;
                NO_ERROR
            }
            None => sample_volume_frame_general(g, err, mri, x, y, z, frame, pval),
        }
    }

    /// [`VolumeSampler::sample`] where it reads the buffer straight (`Some(value)`, the same
    /// bits), `None` where it would go through [`sample_volume_frame`]: no state touched, so the
    /// samples of a cost can be taken on several threads and a chunk that meets a `None` taken
    /// again in order.
    #[inline]
    pub fn try_sample(&self, mri: &Mri, x: f64, y: f64, z: f64, frame: i32) -> Option<f64> {
        match self.kind {
            Kind::U8 => self.sample_as::<U8>(mri, x, y, z, frame),
            Kind::I16 => self.sample_as::<I16>(mri, x, y, z, frame),
            Kind::U16 => self.sample_as::<U16>(mri, x, y, z, frame),
            Kind::I32 => self.sample_as::<I32>(mri, x, y, z, frame),
            Kind::F32 => self.sample_as::<F32>(mri, x, y, z, frame),
        }
    }

    #[inline(always)]
    fn sample_as<E: Elem>(&self, mri: &Mri, x: f64, y: f64, z: f64, frame: i32) -> Option<f64> {
        let lim = 1.0e9;
        if !(0..self.nframes).contains(&frame) || !(x.abs() < lim && y.abs() < lim && z.abs() < lim)
        {
            return None;
        }
        let (w, h, d) = (self.w, self.h, self.d);
        let (hu, row) = (h as usize, self.row);
        let base = (frame * d) as usize;
        if whole_in_range(x) && whole_in_range(y) && whole_in_range(z) {
            // the nearest voxel (`sample_volume_frame_nearest`, `nint` of a number in range)
            if index_not_in_volume(mri, x, y, z) == 1 {
                return Some(self.outside);
            }
            let near = |v: f64, n: i32| {
                let v = (if v < 0.0 { v - 0.5 } else { v + 0.5 }) as i32;
                v.clamp(0, n - 1)
            };
            let (xv, yv, zv) = (near(x, w), near(y, h), near(z, d));
            let o = ((base + zv as usize) * hu + yv as usize) * row + xv as usize;
            return Some(E::near(self.data, o * E::SIZE));
        }
        // a point inside the volume's extent: `MRIindexNotInVolume` 0 and no clamping
        let [lw, lh, ld] = self.last;
        let inside = x >= 0.0 && x <= lw && y >= 0.0 && y <= lh && z >= 0.0 && z <= ld;
        let (x, y, z) = if inside {
            (x, y, z)
        } else {
            if index_not_in_volume(mri, x, y, z) == 1 {
                return Some(self.outside);
            }
            let clampf = |v: f64, n: i32| {
                let v = if v >= f64::from(n) {
                    f64::from(n) - 1.0
                } else {
                    v
                };
                if v < 0.0 { 0.0 } else { v }
            };
            (clampf(x, w), clampf(y, h), clampf(z, d))
        };
        // each coordinate a number in [0, extent): `cvtt`'s truncation, never below 0
        let (xm, ym, zm) = (x as i32, y as i32, z as i32);
        let (xp, yp, zp) = (
            (xm + 1).min(w - 1),
            (ym + 1).min(h - 1),
            (zm + 1).min(d - 1),
        );
        let xmd = x - f64::from(xm as f32);
        let ymd = y - f64::from(ym as f32);
        let zmd = z - f64::from(zm as f32);
        let (xpd, ypd, zpd) = (1.0 - xmd, 1.0 - ymd, 1.0 - zmd);
        let r = |yi: i32, zi: i32| ((base + zi as usize) * hu + yi as usize) * row;
        let (rmm, rpm, rmp, rpp) = (r(ym, zm), r(yp, zm), r(ym, zp), r(yp, zp));
        let (xm, xp) = (xm as usize, xp as usize);
        let v = |o: usize| E::tri(self.data, o * E::SIZE);
        // the plain operations: SSE's wherever no NaN arises (integer voxels never make one); a NaN
        // anywhere in the products or the sums leaves the total NaN, so a NaN total is taken again
        // with SSE's NaN rules
        let t1 = xpd * ypd * zpd * v(rmm + xm);
        let t2 = xpd * ypd * zmd * v(rmp + xm);
        let t3 = xpd * ymd * zpd * v(rpm + xm);
        let t4 = xpd * ymd * zmd * v(rpp + xm);
        let t5 = xmd * ypd * zpd * v(rmm + xp);
        let t6 = xmd * ypd * zmd * v(rmp + xp);
        let t7 = xmd * ymd * zpd * v(rpm + xp);
        let t8 = xmd * ymd * zmd * v(rpp + xp);
        let plain = ((((((t1 + t2) + t3) + t4) + t5) + t6) + t7) + t8;
        if !E::SPECIALS || !plain.is_nan() {
            return Some(plain);
        }
        // [`trilinear`]'s corners and additions (the first operand kept where two NaNs meet)
        let t1 = mul64(xpd * ypd * zpd, v(rmm + xm));
        let t2 = mul64(xpd * ypd * zmd, v(rmp + xm));
        let t3 = mul64(xpd * ymd * zpd, v(rpm + xm));
        let t4 = mul64(xpd * ymd * zmd, v(rpp + xm));
        let t5 = mul64(xmd * ypd * zpd, v(rmm + xp));
        let t6 = mul64(xmd * ypd * zmd, v(rmp + xp));
        let t7 = mul64(xmd * ymd * zpd, v(rpm + xp));
        let t8 = mul64(xmd * ymd * zmd, v(rpp + xp));
        let mut s = add64(t1, t2);
        s = add64(s, t3);
        s = add64(t4, s);
        s = add64(s, t5);
        s = add64(t6, s);
        s = add64(t7, s);
        s = add64(s, t8);
        Some(s)
    }
}

/// [`sample_volume_frame_type`] with `SAMPLE_TRILINEAR` of a volume of bytes or `float`s, faster
/// (the robust registration resamples its images at every step: `MRIlinearTransform`): the same
/// operations in the same order (the nearest voxel for whole coordinates, else the trilinear
/// sample with SSE's NaN rules), the voxels read straight from the volume's buffer. Made by
/// [`FrameSampler::new`] for a volume whose rows are laid out as its row pointers step them
/// (`None` otherwise); [`FrameSampler::try_sample`] answers `None` where the general function
/// must decide (a frame the volume does not have, a coordinate that is not finite or of magnitude
/// 1e9 or more).
pub struct FrameSampler<'a> {
    data: &'a [u8],
    w: i32,
    h: i32,
    d: i32,
    /// `w - 1`, `h - 1`, `d - 1` as [`index_not_in_volume`] compares them
    last: [f64; 3],
    nframes: i32,
    /// the voxels from one row to the next (`vox_per_row`)
    row: usize,
    /// 4 for `float`s, 1 for bytes
    size: usize,
    outside: f64,
    /// every voxel a number of magnitude below 1e30 (bytes always): a sample's products and sums
    /// then meet no NaN, and plain arithmetic gives `mul64`'s and `add64`'s bits (relay 56)
    numbers: bool,
}

impl<'a> FrameSampler<'a> {
    /// The sampler of `mri` when it is a volume of bytes or `float`s with its voxels.
    pub fn new(mri: &'a Mri) -> Option<FrameSampler<'a>> {
        let data = mri.chunk.as_deref()?;
        let (w, h, d, nf) = (mri.vg.width, mri.vg.height, mri.vg.depth, mri.nframes);
        let size = match (mri.mtype, mri.bytes_per_vox) {
            (MRI_UCHAR, 1) => 1usize,
            (MRI_FLOAT, 4) => 4usize,
            _ => return None,
        };
        // the row pointers as the header's extent lays them out
        let sh = &mri.shape;
        if w < 1
            || h < 1
            || d < 1
            || nf < 1
            || (sh.height, sh.depth, sh.nframes) != (i64::from(h), i64::from(d), i64::from(nf))
        {
            return None;
        }
        let row = usize::try_from(mri.vox_per_row).ok()?;
        let rows = (d as usize)
            .checked_mul(nf as usize)?
            .checked_mul(h as usize)?;
        let need = rows.checked_mul(row)?.checked_mul(size)?;
        if row < w as usize || (need as u64) > mri.bytes_total || need > data.len() {
            return None;
        }
        let numbers = size == 1
            || data[..need]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|b| f32::from_le_bytes(*b).abs() < 1.0e30);
        Some(FrameSampler {
            data,
            w,
            h,
            d,
            last: [f64::from(w - 1), f64::from(h - 1), f64::from(d - 1)],
            nframes: nf,
            row,
            size,
            outside: mri.outside_val,
            numbers,
        })
    }

    #[inline(always)]
    fn at(&self, sl: i32, y: i32, x: i32) -> f64 {
        let o = ((sl as usize * self.h as usize + y as usize) * self.row + x as usize) * self.size;
        if self.size == 4 {
            // one range check for the four bytes
            let b: [u8; 4] = self.data[o..o + 4].try_into().expect("four bytes");
            f64::from(f32::from_le_bytes(b))
        } else {
            f64::from(self.data[o])
        }
    }

    /// `MRIsampleVolumeFrameType(mri, x, y, z, frame, SAMPLE_TRILINEAR, &v)` (`mri` the sampler's
    /// volume), or `None` (see [`FrameSampler`]).
    #[inline]
    pub fn try_sample(&self, mri: &Mri, x: f64, y: f64, z: f64, frame: i32) -> Option<f64> {
        let lim = 1.0e9;
        if !(0..self.nframes).contains(&frame) || !(x.abs() < lim && y.abs() < lim && z.abs() < lim)
        {
            return None;
        }
        let (w, h, d) = (self.w, self.h, self.d);
        // a point inside the volume's extent: `MRIindexNotInVolume` 0 and no clamping (relay 56:
        // tested here, with the extent's limits kept, before the general test)
        let [lw, lh, ld] = self.last;
        let inside = x >= 0.0 && x <= lw && y >= 0.0 && y <= lh && z >= 0.0 && z <= ld;
        if !inside && index_not_in_volume(mri, x, y, z) == 1 {
            return Some(self.outside);
        }
        if whole_in_range(x) && whole_in_range(y) && whole_in_range(z) {
            // the nearest voxel (`sample_volume_frame_nearest`, `nint` of a number in range)
            let near = |v: f64, n: i32| {
                let v = (if v < 0.0 { v - 0.5 } else { v + 0.5 }) as i32;
                v.clamp(0, n - 1)
            };
            let (xv, yv, zv) = (near(x, w), near(y, h), near(z, d));
            // a float voxel as `float`, then `double`
            return Some(self.at(zv + frame * d, yv, xv));
        }
        let (x, y, z) = if inside {
            (x, y, z)
        } else {
            let clampf = |v: f64, n: i32| {
                let v = if v >= f64::from(n) {
                    f64::from(n) - 1.0
                } else {
                    v
                };
                if v < 0.0 { 0.0 } else { v }
            };
            (clampf(x, w), clampf(y, h), clampf(z, d))
        };
        // each coordinate a number in [0, extent): `cvtt`'s truncation, never below 0
        let (xm, ym, zm) = (x as i32, y as i32, z as i32);
        let (xp, yp, zp) = (
            (xm + 1).min(w - 1),
            (ym + 1).min(h - 1),
            (zm + 1).min(d - 1),
        );
        let xmd = x - f64::from(xm as f32);
        let ymd = y - f64::from(ym as f32);
        let zmd = z - f64::from(zm as f32);
        let (xpd, ypd, zpd) = (1.0 - xmd, 1.0 - ymd, 1.0 - zmd);
        let base = frame * d;
        let v = |xi: i32, yi: i32, zi: i32| self.at(base + zi, yi, xi);
        // [`trilinear`]'s corners and additions
        if self.numbers {
            // weights in [0, 1] and voxels below 1e30: no product or sum is NaN or infinite
            let t1 = xpd * ypd * zpd * v(xm, ym, zm);
            let t2 = xpd * ypd * zmd * v(xm, ym, zp);
            let t3 = xpd * ymd * zpd * v(xm, yp, zm);
            let t4 = xpd * ymd * zmd * v(xm, yp, zp);
            let t5 = xmd * ypd * zpd * v(xp, ym, zm);
            let t6 = xmd * ypd * zmd * v(xp, ym, zp);
            let t7 = xmd * ymd * zpd * v(xp, yp, zm);
            let t8 = xmd * ymd * zmd * v(xp, yp, zp);
            return Some(((((((t1 + t2) + t3) + t4) + t5) + t6) + t7) + t8);
        }
        let t1 = mul64(xpd * ypd * zpd, v(xm, ym, zm));
        let t2 = mul64(xpd * ypd * zmd, v(xm, ym, zp));
        let t3 = mul64(xpd * ymd * zpd, v(xm, yp, zm));
        let t4 = mul64(xpd * ymd * zmd, v(xm, yp, zp));
        let t5 = mul64(xmd * ypd * zpd, v(xp, ym, zm));
        let t6 = mul64(xmd * ypd * zmd, v(xp, ym, zp));
        let t7 = mul64(xmd * ymd * zpd, v(xp, yp, zm));
        let t8 = mul64(xmd * ymd * zmd, v(xp, yp, zp));
        let mut s = add64(t1, t2);
        s = add64(s, t3);
        s = add64(t4, s);
        s = add64(s, t5);
        s = add64(t6, s);
        s = add64(t7, s);
        s = add64(s, t8);
        Some(s)
    }
}

/// The trilinear sample of `MRIsampleVolume` and `MRIsampleVolumeFrame` once the whole
/// coordinates and the frames past the volume's are dealt with.
#[allow(clippy::too_many_arguments)]
fn trilinear(
    g: &mut Globals,
    err: &mut dyn Write,
    what: &str,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: i32,
    pval: &mut f64,
) -> i32 {
    if index_not_in_volume(mri, x, y, z) == 1 {
        *pval = mri.outside_val;
        return NO_ERROR;
    }
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let clampf = |v: f64, n: i32| {
        let v = if v >= f64::from(n) {
            f64::from(n) - 1.0
        } else {
            v
        };
        if v < 0.0 { 0.0 } else { v }
    };
    let (x, y, z) = (clampf(x, w), clampf(y, h), clampf(z, d));
    // xm = MAX((int)x, 0), xp = MIN(width - 1, xm + 1); the distances against (float) xm
    let lo = |v: f64| cvtt(v).max(0);
    let (xm, ym, zm) = (lo(x), lo(y), lo(z));
    let (xp, yp, zp) = (
        (xm + 1).min(w - 1),
        (ym + 1).min(h - 1),
        (zm + 1).min(d - 1),
    );
    let xmd = x - f64::from(xm as f32);
    let ymd = y - f64::from(ym as f32);
    let zmd = z - f64::from(zm as f32);
    let (xpd, ypd, zpd) = (1.0 - xmd, 1.0 - ymd, 1.0 - zmd);
    if !sampled_type(mri.mtype) {
        log::error_printf(
            g,
            err,
            ERROR_UNSUPPORTED,
            &format!("{what}: unsupported type {}", mri.mtype),
        );
        return ERROR_UNSUPPORTED;
    }
    let base = i64::from(frame) * i64::from(d);
    // relay 56: the corners straight from the buffer when every row of the frame lies in it as
    // the row pointers step them and the type reads as itself (not MRI_LONG's two reads, FS-298):
    // each corner is then `In` its row, the value [`vox`] reads
    let plain = plain_rows(mri, frame);
    let v = |g: &mut Globals, xi: i32, yi: i32, zi: i32| match plain {
        Some((c, row, size)) => {
            let sl = (base + i64::from(zi)) as usize;
            let o = ((sl * h as usize + yi as usize) * row + xi as usize) * size;
            rows::decode(c, o, mri.mtype).f64()
        }
        None => vox(
            g,
            what,
            mri,
            base + i64::from(zi),
            i64::from(yi),
            i64::from(xi),
        ),
    };
    // the corners in the source's order; the weights are finite (only a voxel can be NaN)
    let t1 = mul64(xpd * ypd * zpd, v(g, xm, ym, zm));
    let t2 = mul64(xpd * ypd * zmd, v(g, xm, ym, zp));
    let t3 = mul64(xpd * ymd * zpd, v(g, xm, yp, zm));
    let t4 = mul64(xpd * ymd * zmd, v(g, xm, yp, zp));
    let t5 = mul64(xmd * ypd * zpd, v(g, xp, ym, zm));
    let t6 = mul64(xmd * ypd * zmd, v(g, xp, ym, zp));
    let t7 = mul64(xmd * ymd * zpd, v(g, xp, yp, zm));
    let t8 = mul64(xmd * ymd * zmd, v(g, xp, yp, zp));
    // the official build's additions (the first operand kept where two NaNs meet)
    let mut s = add64(t1, t2);
    s = add64(s, t3);
    s = add64(t4, s);
    s = add64(s, t5);
    s = add64(t6, s);
    s = add64(t7, s);
    s = add64(s, t8);
    *pval = s;
    NO_ERROR
}

/// The buffer, the elements per row and the element size of a volume of bytes, shorts, unsigned
/// shorts, ints or floats whose rows (every slice of every frame) lie in its buffer as its row
/// pointers step them, for `frame` one it has: [`trilinear`]'s direct corners (relay 56).
fn plain_rows(m: &Mri, frame: i32) -> Option<(&[u8], usize, usize)> {
    let size = match m.mtype {
        MRI_UCHAR => 1,
        MRI_SHORT | MRI_USHRT => 2,
        MRI_INT | MRI_FLOAT => 4,
        _ => return None,
    };
    let c = m.chunk.as_deref()?;
    let (w, h, d, nf) = (m.vg.width, m.vg.height, m.vg.depth, m.nframes);
    if m.bytes_per_vox != size || w < 1 || h < 1 || d < 1 || !(0..nf).contains(&frame) {
        return None;
    }
    let row = usize::try_from(m.vox_per_row).ok()?;
    let need = (d as usize)
        .checked_mul(nf as usize)?
        .checked_mul(h as usize)?
        .checked_mul(row)?
        .checked_mul(size)?;
    (row >= w as usize && need as u64 <= m.bytes_total && need <= c.len()).then_some((c, row, size))
}

/// `MRIcubicCoeff(x, iter)`: the cubic weights `((2 - x) x - 1) x`, `(3 x - 5) x x + 2`, `((4 - 3
/// x) x + 1) x` and `(x - 1) x x` for `iter` 0 to 3 (they sum to 2); another `iter` gives the error
/// `MRIcubicCoeff: called wrong by MRIcubicSampleVolume!` and `ERROR_UNSUPPORTED` as the value.
pub fn cubic_coeff(g: &mut Globals, err: &mut dyn Write, x: f64, iter: i32) -> f64 {
    match iter {
        0 => ((2.0 - x) * x - 1.0) * x,
        1 => (3.0 * x - 5.0) * x * x + 2.0,
        2 => ((4.0 - 3.0 * x) * x + 1.0) * x,
        3 => (x - 1.0) * x * x,
        _ => {
            log::error_printf(
                g,
                err,
                ERROR_UNSUPPORTED,
                "MRIcubicCoeff: called wrong by MRIcubicSampleVolume!",
            );
            f64::from(ERROR_UNSUPPORTED)
        }
    }
}

/// The cubic window of a coordinate clamped to `[0, n - 1]`: the first of the four points
/// (`floor(x) - 1`, one less at the last voxel) and the fraction (`x - floor(x)`, 1 at the last
/// voxel).
fn cubic_axis(v: f64, n: i32) -> (i32, f64) {
    let v = if v > f64::from(n) - 1.0 {
        f64::from(n) - 1.0
    } else {
        v
    };
    let v = if v < 0.0 { 0.0 } else { v };
    let low = cvtt(v.floor());
    if low < n - 1 {
        (low, v - f64::from(low))
    } else {
        (low - 1, 1.0)
    }
}

/// `MRIcubicSampleVolume(mri, x, y, z, &val)`: whole coordinates take the nearest voxel
/// ([`sample_volume_type`]); a point unambiguously outside gives `outside_val`; else the point is
/// clamped to `[0, extent - 1]` and the points of the 4 x 4 x 4 window inside the volume (`ix` from
/// `max(0, 1 - low)` below `min(4, extent + 1 - low)`, each axis) are summed: `val = ((v fx) fy)
/// fz + val`, z outermost, x innermost, with [`cubic_coeff`]'s weights; the sum is divided by the
/// number of points (FS-299: by 8 by default). Another type gives the error
/// `MRIcubicSampleVolume: unsupported type <t>` (`pval` unchanged).
pub fn cubic_sample_volume(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    pval: &mut f64,
) -> i32 {
    if whole(x) && whole(y) && whole(z) {
        let (r, v) = sample_volume_nearest(g, err, mri, x, y, z);
        *pval = v;
        return r;
    }
    cubic(g, err, "MRIcubicSampleVolume", mri, x, y, z, None, pval)
}

/// `MRIcubicSampleVolumeFrame(mri, x, y, z, frame, &val)`: as [`cubic_sample_volume`] on `frame`
/// (whole coordinates its nearest voxel, [`sample_volume_frame_type`]; no check of the frame),
/// but every point of the 4 x 4 x 4 window is added (those outside the volume as 0: FS-300) and
/// the sum is divided by 8 (`val * 0.125`).
#[allow(clippy::too_many_arguments)]
pub fn cubic_sample_volume_frame(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: i32,
    pval: &mut f64,
) -> i32 {
    if whole(x) && whole(y) && whole(z) {
        return sample_volume_frame_type(g, err, mri, x, y, z, frame, SAMPLE_NEAREST, pval);
    }
    cubic(
        g,
        err,
        "MRIcubicSampleVolumeFrame",
        mri,
        x,
        y,
        z,
        Some(frame),
        pval,
    )
}

#[allow(clippy::too_many_arguments)]
fn cubic(
    g: &mut Globals,
    err: &mut dyn Write,
    what: &str,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: Option<i32>,
    pval: &mut f64,
) -> i32 {
    if index_not_in_volume(mri, x, y, z) == 1 {
        *pval = mri.outside_val;
        return NO_ERROR;
    }
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let (ixl, xx) = cubic_axis(x, w);
    let (iyl, yy) = cubic_axis(y, h);
    let (izl, zz) = cubic_axis(z, d);
    let range = |low: i32, n: i32| (1 - low).max(0)..(n + 1 - low).min(4);
    let (rx, ry, rz) = (range(ixl, w), range(iyl, h), range(izl, d));
    let base = i64::from(frame.unwrap_or(0)) * i64::from(d);
    let mut vv = [[[0.0f64; 4]; 4]; 4];
    for iz in rz.clone() {
        for iy in ry.clone() {
            for ix in rx.clone() {
                if !sampled_type(mri.mtype) {
                    log::error_printf(
                        g,
                        err,
                        ERROR_UNSUPPORTED,
                        &format!("{what}: unsupported type {}", mri.mtype),
                    );
                    return ERROR_UNSUPPORTED;
                }
                vv[ix as usize][iy as usize][iz as usize] = vox(
                    g,
                    what,
                    mri,
                    base + i64::from(izl - 1 + iz),
                    i64::from(iyl - 1 + iy),
                    i64::from(ixl - 1 + ix),
                );
            }
        }
    }
    let full = frame.is_some();
    if full && (rx.len() < 4 || ry.len() < 4 || rz.len() < 4) {
        g.notices.add(
            &FS_300,
            format!("{what} adds window points outside the volume that it never read (memory contents); taken as 0"),
        );
    }
    let (rx, ry, rz) = if full {
        (0..4, 0..4, 0..4)
    } else {
        (rx, ry, rz)
    };
    let mut val = 0.0f64;
    let mut nvals = 0i32;
    for iz in rz {
        let fz = cubic_coeff(g, err, zz, iz);
        for iy in ry.clone() {
            let fy = cubic_coeff(g, err, yy, iy);
            for ix in rx.clone() {
                let fx = cubic_coeff(g, err, xx, ix);
                // the official build: fx * v first, then fy, fz; the term first in the sum
                let t = mul64(
                    mul64(mul64(fx, vv[ix as usize][iy as usize][iz as usize]), fy),
                    fz,
                );
                val = add64(t, val);
                nvals += 1;
            }
        }
    }
    *pval = if full {
        mul64(val, 0.125)
    } else if nvals == 8 {
        div64(val, 8.0)
    } else {
        g.notices.add(
            &FS_299,
            format!("{what} divides its sum by {nvals} points where its weights sum to 8"),
        );
        if g.notices.reproduce() {
            div64(val, f64::from(nvals))
        } else {
            div64(val, 8.0)
        }
    };
    NO_ERROR
}

/// `ham_sinc(x, fullwidth)`: 1 for `|x| < 1e-5`, else `sin(pi x) / (pi x)` times the Hamming
/// window `0.54 + 0.46 cos(2 pi x / fullwidth)` (`sin` and `cos` of `double`: glibc 2.35's with
/// `reproduce`, the correctly rounded ones by default; an infinite argument gives SSE's default
/// NaN in both, as glibc's does on x86-64).
pub fn ham_sinc(libm: &Libm, x: f64, fullwidth: f64) -> f64 {
    if x.abs() < 1.0e-5 {
        return 1.0;
    }
    let px = mul64(std::f64::consts::PI, x);
    let ham = div64(libm_nan(libm.sin(px), px), px);
    let a = div64(mul64(2.0 * std::f64::consts::PI, x), fullwidth);
    let window = add64(mul64(0.46, libm_nan(libm.cos(a), a)), 0.54);
    mul64(ham, window)
}

/// A C library result `r` of the argument `a` with x86-64's NaN: a NaN argument passed on quieted,
/// a NaN made from a number (an infinite argument) SSE's default NaN.
fn libm_nan(r: f64, a: f64) -> f64 {
    if !r.is_nan() {
        r
    } else if a.is_nan() {
        f64::from_bits(a.to_bits() | 0x0008_0000_0000_0000)
    } else {
        larmorx_freesurfer_core::sse::DEFAULT_NAN64
    }
}

/// `MRIsincSampleVolume(mri, x, y, z, hw, &val)`: see [`sinc_sample_volume_frame`] (frame 0;
/// errors name `MRIsincSampleVolume`).
#[allow(clippy::too_many_arguments)]
pub fn sinc_sample_volume(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    hw: i32,
    pval: &mut f64,
) -> Result<i32, Fatal> {
    let mut cache = SincWeights::default();
    sinc(
        g,
        err,
        "MRIsincSampleVolume",
        mri,
        x,
        y,
        z,
        0,
        hw,
        pval,
        &mut cache,
    )
}

/// [`sinc_sample_volume`] keeping each axis's last weights in `cache` (a caller sampling many
/// points, most sharing a coordinate with the point before: `MRIvol2Vol`'s voxels; the same
/// value, relay 62 of track C).
#[allow(clippy::too_many_arguments)]
pub(crate) fn sinc_sample_volume_cached(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    (x, y, z): (f64, f64, f64),
    hw: i32,
    pval: &mut f64,
    cache: &mut SincWeights,
) -> Result<i32, Fatal> {
    sinc(
        g,
        err,
        "MRIsincSampleVolume",
        mri,
        x,
        y,
        z,
        0,
        hw,
        pval,
        cache,
    )
}

/// One axis's normalised sinc weights and what they are of: the coordinate's bits, the window,
/// the full width's bits and the mathematics' mode.
#[derive(Clone)]
struct AxisWeights {
    key: Option<(u64, i32, i32, u64, bool)>,
    c: [f64; 128],
}

impl Default for AxisWeights {
    fn default() -> Self {
        AxisWeights {
            key: None,
            c: [0.0; 128],
        }
    }
}

impl AxisWeights {
    /// The weights `ham_sinc(v - j, fw)` of the window `s` (at most 128) divided by their sum
    /// (summed `w + sum` in the window's order), unless they are already those of the key.
    fn fill(&mut self, libm: &Libm, v: f64, s: std::ops::Range<i32>, fw: f64) {
        let key = Some((v.to_bits(), s.start, s.end, fw.to_bits(), libm.is_glibc()));
        if self.key == key {
            return;
        }
        let n = s.len();
        let mut sum = 0.0f64;
        for (c, j) in self.c.iter_mut().zip(s) {
            let w = ham_sinc(libm, v - f64::from(j), fw);
            *c = w;
            sum = add64(w, sum);
        }
        for w in &mut self.c[..n] {
            *w = div64(*w, sum);
        }
        self.key = key;
    }
}

/// The last weights of each axis of [`sinc`] (a pure function of its key).
#[derive(Clone, Default)]
pub(crate) struct SincWeights {
    axes: [AxisWeights; 3],
}

/// `MRIsincSampleVolumeFrame(mri, x, y, z, frame, hw, &val)`: a point unambiguously outside gives
/// `outside_val`; else, clamped as the trilinear sampler clamps it, the separable Hamming-windowed
/// sinc over the voxels `max(ceil(v) - hw, 0)` to below `min(floor(v) + hw, extent - 1)` on each
/// axis (the last voxel of an axis never taken), each axis's weights [`ham_sinc`]`(v - j, 2 hw)`
/// normalised by their sum: `sum_x += v (cx / sx)`, `sum_y += sum_x (cy / sy)`, `sum_z += sum_y
/// (cz / sz)`; a byte or short volume clips a negative sum to 0, a byte one a sum above 255 to
/// 255, a short one above 65535 to 65535. A point whose `ceil(z)` is the depth gives 0. More than
/// 128 weights on an axis: FS-302, an error. Another type gives the error
/// `MRIsincSampleVolumeFrame: unsupported type <t>` at its first voxel (`pval` unchanged).
#[allow(clippy::too_many_arguments)]
pub fn sinc_sample_volume_frame(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: i32,
    hw: i32,
    pval: &mut f64,
) -> Result<i32, Fatal> {
    sinc(
        g,
        err,
        "MRIsincSampleVolumeFrame",
        mri,
        x,
        y,
        z,
        frame,
        hw,
        pval,
        &mut SincWeights::default(),
    )
}

#[allow(clippy::too_many_arguments)]
fn sinc(
    g: &mut Globals,
    err: &mut dyn Write,
    what: &str,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
    frame: i32,
    hw: i32,
    pval: &mut f64,
    cache: &mut SincWeights,
) -> Result<i32, Fatal> {
    if index_not_in_volume(mri, x, y, z) == 1 {
        *pval = mri.outside_val;
        return Ok(NO_ERROR);
    }
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let clampf = |v: f64, n: i32| {
        let v = if v >= f64::from(n) {
            f64::from(n) - 1.0
        } else {
            v
        };
        if v < 0.0 { 0.0 } else { v }
    };
    let (x, y, z) = (clampf(x, w), clampf(y, h), clampf(z, d));
    let (ixl, ixh) = (cvtt(x.floor()), cvtt(x.ceil()));
    let (iyl, iyh) = (cvtt(y.floor()), cvtt(y.ceil()));
    let (izl, izh) = (cvtt(z.floor()), cvtt(z.ceil()));
    if !(izl >= 0 && izh < d) {
        *pval = 0.0;
        return Ok(NO_ERROR);
    }
    // the window of an axis: from IMAX(high - hw, 0) to below IMIN(low + hw, n - 1)
    let span = |low: i32, high: i32, n: i32| {
        let a = high.wrapping_sub(hw).max(0);
        let b = low.wrapping_add(hw).min(n - 1);
        a..b.max(a)
    };
    let (sx, sy, sz) = (span(ixl, ixh, w), span(iyl, iyh, h), span(izl, izh, d));
    if sx.len() > 128 || sy.len() > 128 || sz.len() > 128 {
        g.notices.add(
            &FS_302,
            format!("{what} with a half-width of {hw} writes past its 128 weights per axis"),
        );
        log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            &format!(
                "{what}: a half-width of {hw} needs more than 128 weights on an axis (FreeSurfer writes past its arrays here)\n"
            ),
        )?;
        return Ok(ERROR_BADPARM);
    }
    let libm = Libm::quiet(g.mode());
    let fw = f64::from(hw.wrapping_mul(2));
    // each axis's weights normalised by their sum once (FreeSurfer divides at every use: the same
    // quotients), kept for the next point with the same coordinate and window (relay 62 of track
    // C, speed only)
    let [ax, ay, az] = &mut cache.axes;
    ax.fill(&libm, x, sx.clone(), fw);
    ay.fill(&libm, y, sy.clone(), fw);
    az.fill(&libm, z, sz.clone(), fw);
    let (cx, cy, cz) = (&ax.c, &ay.c, &az.c);
    let plain = if (0..mri.nframes).contains(&frame) {
        rows::plain_elems(mri)
    } else {
        None
    };
    let sum_z = if let Some((buf, _)) = plain {
        // every voxel of the window `In` its row (no notice): read straight from the buffer
        sinc_plain(buf, mri, frame, (&sx, &sy, &sz), (cx, cy, cz))
    } else {
        let base = i64::from(frame) * i64::from(d);
        let mut sum_z = 0.0f64;
        for (kz, jz) in sz.enumerate() {
            let mut sum_y = 0.0f64;
            for (ky, jy) in sy.clone().enumerate() {
                let mut sum_x = 0.0f64;
                for (kx, jx) in sx.clone().enumerate() {
                    if !sampled_type(mri.mtype) {
                        log::error_printf(
                            g,
                            err,
                            ERROR_UNSUPPORTED,
                            &format!("{what}: unsupported type {}", mri.mtype),
                        );
                        return Ok(ERROR_UNSUPPORTED);
                    }
                    let v = vox(
                        g,
                        what,
                        mri,
                        base + i64::from(jz),
                        i64::from(jy),
                        i64::from(jx),
                    );
                    sum_x = add64(sum_x, mul64(v, cx[kx]));
                }
                sum_y = add64(sum_y, mul64(sum_x, cy[ky]));
            }
            sum_z = add64(sum_z, mul64(sum_y, cz[kz]));
        }
        sum_z
    };
    let ty = mri.mtype;
    *pval = if (ty == MRI_UCHAR || ty == MRI_SHORT) && sum_z < 0.0 {
        0.0
    } else if ty == MRI_UCHAR && sum_z > 255.0 {
        255.0
    } else if ty == MRI_SHORT && sum_z > 65535.0 {
        65535.0
    } else {
        sum_z
    };
    Ok(NO_ERROR)
}

/// [`sinc`]'s sum over the window `sx sy sz` of frame `frame` of a [`rows::plain_elems`] volume
/// (`buf`, a sampled type) with the normalised weights `cx cy cz`: the same terms in the same
/// order.
fn sinc_plain(
    buf: &[u8],
    mri: &Mri,
    frame: i32,
    (sx, sy, sz): (
        &std::ops::Range<i32>,
        &std::ops::Range<i32>,
        &std::ops::Range<i32>,
    ),
    (cx, cy, cz): (&[f64; 128], &[f64; 128], &[f64; 128]),
) -> f64 {
    fn sum<const N: usize>(
        buf: &[u8],
        mri: &Mri,
        frame: i32,
        (sx, sy, sz): (
            &std::ops::Range<i32>,
            &std::ops::Range<i32>,
            &std::ops::Range<i32>,
        ),
        (cx, cy, cz): (&[f64; 128], &[f64; 128], &[f64; 128]),
        get: impl Fn([u8; N]) -> f64,
    ) -> f64 {
        let (w, h, d) = (
            mri.vg.width as usize,
            mri.vg.height as usize,
            mri.vg.depth as usize,
        );
        let base = frame as usize * d;
        let (x0, nx) = (sx.start as usize, sx.len());
        let wx = &cx[..nx];
        // plain arithmetic first: the same numbers wherever no NaN arises (SSE's NaN rules only
        // choose a NaN's bits; a NaN anywhere makes the sum one); a NaN summed again with them
        let mut sum_z = 0.0f64;
        for (kz, jz) in sz.clone().enumerate() {
            let mut sum_y = 0.0f64;
            for (ky, jy) in sy.clone().enumerate() {
                let row = (((base + jz as usize) * h + jy as usize) * w + x0) * N;
                let mut sum_x = 0.0f64;
                for (k, &wt) in wx.iter().enumerate() {
                    let o = row + k * N;
                    sum_x += get(buf[o..o + N].try_into().expect("an element")) * wt;
                }
                sum_y += sum_x * cy[ky];
            }
            sum_z += sum_y * cz[kz];
        }
        if !sum_z.is_nan() {
            return sum_z;
        }
        let mut sum_z = 0.0f64;
        for (kz, jz) in sz.clone().enumerate() {
            let mut sum_y = 0.0f64;
            for (ky, jy) in sy.clone().enumerate() {
                let row = (((base + jz as usize) * h + jy as usize) * w + x0) * N;
                let mut sum_x = 0.0f64;
                for (k, &wt) in wx.iter().enumerate() {
                    let o = row + k * N;
                    let v = get(buf[o..o + N].try_into().expect("an element"));
                    sum_x = add64(sum_x, mul64(v, wt));
                }
                sum_y = add64(sum_y, mul64(sum_x, cy[ky]));
            }
            sum_z = add64(sum_z, mul64(sum_y, cz[kz]));
        }
        sum_z
    }
    let s = (sx, sy, sz);
    let c = (cx, cy, cz);
    match mri.mtype {
        MRI_UCHAR => sum::<1>(buf, mri, frame, s, c, |b| f64::from(b[0])),
        MRI_SHORT => sum::<2>(buf, mri, frame, s, c, |b| f64::from(i16::from_le_bytes(b))),
        MRI_USHRT => sum::<2>(buf, mri, frame, s, c, |b| f64::from(u16::from_le_bytes(b))),
        MRI_INT => sum::<4>(buf, mri, frame, s, c, |b| f64::from(i32::from_le_bytes(b))),
        _ => sum::<4>(buf, mri, frame, s, c, |b| f64::from(f32::from_le_bytes(b))),
    }
}

#[cfg(test)]
mod byte_sampler_tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::mri::mri_alloc_sequence;

    /// [`ByteSampler::sample`] gives [`sample_volume_frame`]'s value bits, status and notices at
    /// seeded points inside, on the edges, outside, at whole coordinates, at NaN (built from its
    /// bits), at huge values and at frames the volume does not have, in both modes.
    #[test]
    fn the_byte_sampler_gives_the_general_samplers_bits() {
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for &(w, h, d, nf, outside) in &[
                (7, 5, 4, 1, 0.0),
                (6, 9, 3, 3, -1.0),
                (1, 4, 2, 2, 7.0),
                (5, 1, 1, 1, 0.0),
            ] {
                let mut g = Globals::new(mode);
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let mut m = mri_alloc_sequence(&mut g, &mut out, &mut err, w, h, d, MRI_UCHAR, nf)
                    .expect("a volume");
                m.outside_val = outside;
                let mut x: u64 = 0x5eed_0000 + (w * 100 + h * 10 + d) as u64;
                let mut next = || {
                    x = x
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    x >> 11
                };
                for b in m.chunk.as_mut().expect("voxels").iter_mut() {
                    *b = (next() & 0xff) as u8;
                }
                let b = ByteSampler::new(&m).expect("a byte sampler");
                let nan = f64::from_bits(0x7ff8_0000_0000_0123);
                let neg_nan = f64::from_bits(0xfff8_0000_0000_0042);
                let specials = [
                    0.0,
                    -0.0,
                    0.5,
                    -0.5,
                    -0.49,
                    -0.51,
                    1.0,
                    2.0,
                    3.25,
                    1e9,
                    -1e9,
                    2.5e9,
                    -2.5e9,
                    nan,
                    neg_nan,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    4.000_000_1,
                    3.999_999_9,
                ];
                let mut coord = |n: i32, k: u64| -> f64 {
                    match k % 5 {
                        0 => specials[(next() % specials.len() as u64) as usize],
                        1 => f64::from((next() % (n as u64 + 4)) as i32 - 2),
                        _ => (next() % 100_000) as f64 / 100_000.0 * f64::from(n + 2) - 1.0,
                    }
                };
                for k in 0..4000u64 {
                    let (px, py, pz) = (coord(w, k), coord(h, k / 5), coord(d, k / 25));
                    let f = ((k / 7) % (nf as u64 + 2)) as i32 - (k % 13 == 0) as i32;
                    let (mut g1, mut g2) = (Globals::new(mode), Globals::new(mode));
                    let (mut e1, mut e2) = (Vec::new(), Vec::new());
                    let (mut v1, mut v2) = (12.5, 12.5);
                    let r1 =
                        sample_volume_frame_general(&mut g1, &mut e1, &m, px, py, pz, f, &mut v1);
                    let r2 = b.sample(&mut g2, &mut e2, &m, px, py, pz, f, &mut v2);
                    assert_eq!(
                        (r1, v1.to_bits(), e1, g1.notices.as_slice().to_vec()),
                        (r2, v2.to_bits(), e2, g2.notices.as_slice().to_vec()),
                        "({px}, {py}, {pz}) frame {f} of {w} x {h} x {d} x {nf}"
                    );
                }
            }
        }
    }

    /// [`FrameSampler::try_sample`] gives [`sample_volume_frame_type`]'s trilinear value bits,
    /// without status, message or notice, wherever it answers (relay 55 of track C): byte and
    /// `float` volumes (`float` voxels with NaNs of several payloads, built from their bits,
    /// infinities and large values), points inside, on the edges, outside, at whole coordinates,
    /// at NaN, at huge values and at frames the volume does not have, in both modes; and it
    /// answers for every finite point below 1e9 of a frame the volume has.
    #[test]
    fn the_frame_sampler_gives_the_general_samplers_bits() {
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            // kind 0: specials among the voxels; 1: numbers only (relay 56's plain sums); 2:
            // numbers up to just below 1e30 in magnitude, one voxel at 1e30 when `nf` is 2
            for &(w, h, d, nf, outside, ty, kind) in &[
                (7, 5, 4, 1, 0.0, MRI_FLOAT, 0),
                (6, 9, 3, 3, -1.0, MRI_FLOAT, 0),
                (1, 4, 2, 2, 7.0, MRI_FLOAT, 0),
                (5, 1, 1, 1, 0.0, MRI_FLOAT, 0),
                (7, 5, 4, 1, 0.0, MRI_FLOAT, 1),
                (6, 9, 3, 3, -1.0, MRI_FLOAT, 1),
                (4, 3, 5, 1, 0.0, MRI_FLOAT, 2),
                (4, 3, 5, 2, 0.0, MRI_FLOAT, 2),
                (7, 5, 4, 2, 0.0, MRI_UCHAR, 0),
                (1, 4, 2, 1, 3.0, MRI_UCHAR, 0),
            ] {
                let mut g = Globals::new(mode);
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let mut m = mri_alloc_sequence(&mut g, &mut out, &mut err, w, h, d, ty, nf)
                    .expect("a volume");
                m.outside_val = outside;
                let mut x: u64 = 0xf5a3_0000 + (w * 100 + h * 10 + d) as u64;
                let mut next = || {
                    x = x
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    x >> 11
                };
                let floats = [
                    f32::from_bits(0x7fc0_0123),
                    f32::from_bits(0xffc0_0042),
                    f32::from_bits(0x7f80_0001),
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    3.0e38,
                    -2.5e38,
                    -0.0,
                ];
                let c = m.chunk.as_mut().expect("voxels");
                if ty == MRI_FLOAT {
                    for v in c.as_chunks_mut::<4>().0 {
                        let r = next();
                        let val = if kind == 0 && r % 9 == 0 {
                            floats[(r / 9 % floats.len() as u64) as usize]
                        } else if kind == 2 {
                            ((r >> 8) % 20_000) as f32 / 20_001.0
                                * 9.99e29
                                * if r % 2 == 0 { 1.0 } else { -1.0 }
                        } else {
                            ((r >> 8) % 20_000) as f32 / 7.0 - 1000.0
                        };
                        *v = val.to_le_bytes();
                    }
                    if kind == 2 && nf == 2 {
                        c[8..12].copy_from_slice(&1.0e30f32.to_le_bytes());
                    }
                } else {
                    for b in c.iter_mut() {
                        *b = (next() & 0xff) as u8;
                    }
                }
                let s = FrameSampler::new(&m).expect("a frame sampler");
                // the plain sums apply exactly to the volumes of numbers below 1e30 (kinds 1 and 2
                // with one frame among them)
                let numbers = ty == MRI_UCHAR
                    || m.chunk
                        .as_ref()
                        .expect("voxels")
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .all(|b| f32::from_le_bytes(*b).abs() < 1.0e30);
                assert_eq!(s.numbers, numbers, "kind {kind} nf {nf}");
                assert!(numbers || kind == 0 || nf == 2, "kind {kind} nf {nf}");
                assert!(
                    !numbers || ty == MRI_UCHAR || kind != 2 || nf == 1,
                    "kind {kind} nf {nf}"
                );
                let nan = f64::from_bits(0x7ff8_0000_0000_0123);
                let specials = [
                    0.0,
                    -0.0,
                    0.5,
                    -0.5,
                    -0.49,
                    -0.51,
                    1.0,
                    2.0,
                    3.25,
                    1e9,
                    -1e9,
                    2.5e9,
                    nan,
                    f64::INFINITY,
                    4.000_000_1,
                    3.999_999_9,
                ];
                let mut coord = |n: i32, k: u64| -> f64 {
                    match k % 5 {
                        0 => specials[(next() % specials.len() as u64) as usize],
                        1 => f64::from((next() % (n as u64 + 4)) as i32 - 2),
                        _ => (next() % 100_000) as f64 / 100_000.0 * f64::from(n + 2) - 1.0,
                    }
                };
                let mut answered = 0;
                for k in 0..4000u64 {
                    let (px, py, pz) = (coord(w, k), coord(h, k / 5), coord(d, k / 25));
                    let f = ((k / 7) % (nf as u64 + 2)) as i32 - (k % 13 == 0) as i32;
                    let fast = s.try_sample(&m, px, py, pz, f);
                    let ok = |v: f64| v.is_finite() && v.abs() < 1e9;
                    if ok(px) && ok(py) && ok(pz) && (0..nf).contains(&f) {
                        assert!(fast.is_some(), "({px}, {py}, {pz}) frame {f}");
                    }
                    let Some(fv) = fast else { continue };
                    answered += 1;
                    let mut g1 = Globals::new(mode);
                    let mut e1 = Vec::new();
                    let mut v1 = 12.5;
                    let r1 = sample_volume_frame_type(
                        &mut g1,
                        &mut e1,
                        &m,
                        px,
                        py,
                        pz,
                        f,
                        SAMPLE_TRILINEAR,
                        &mut v1,
                    );
                    assert_eq!(
                        (r1, v1.to_bits(), e1.len(), g1.notices.as_slice().len()),
                        (NO_ERROR, fv.to_bits(), 0, 0),
                        "({px}, {py}, {pz}) frame {f} of {w} x {h} x {d} x {nf}, type {ty}"
                    );
                }
                assert!(answered > 1000);
            }
        }
    }

    /// [`VolumeSampler::sample`] gives [`sample_volume_frame`]'s value bits, status and notices
    /// for volumes of bytes, shorts, unsigned shorts, ints (values beyond 2^24, read as `float`s
    /// at whole coordinates) and `float`s (NaNs of several payloads, built from their bits,
    /// infinities, huge values), at seeded points inside, on the edges, outside, at whole
    /// coordinates, at NaN, at huge values and at frames the volume does not have, in both modes;
    /// and it answers for every finite point below 1e9 of a frame the volume has (relay 60).
    #[test]
    fn the_volume_sampler_gives_the_general_samplers_bits() {
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for &(w, h, d, nf, outside, ty) in &[
                (7, 5, 4, 1, 0.0, MRI_FLOAT),
                (6, 9, 3, 3, -1.0, MRI_FLOAT),
                (1, 4, 2, 2, 7.0, MRI_FLOAT),
                (5, 1, 1, 1, 0.0, MRI_FLOAT),
                (7, 5, 4, 2, 0.0, MRI_SHORT),
                (1, 4, 2, 1, 3.0, MRI_SHORT),
                (6, 9, 3, 3, -1.0, MRI_USHRT),
                (5, 1, 1, 1, 0.0, MRI_USHRT),
                (7, 5, 4, 2, 0.0, MRI_INT),
                (1, 4, 2, 1, -2.0, MRI_INT),
                (6, 9, 3, 3, 0.0, MRI_UCHAR),
            ] {
                let mut g = Globals::new(mode);
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let mut m = mri_alloc_sequence(&mut g, &mut out, &mut err, w, h, d, ty, nf)
                    .expect("a volume");
                m.outside_val = outside;
                let mut x: u64 = 0x7a11_0000 + (w * 100 + h * 10 + d) as u64 + ty as u64;
                let mut next = || {
                    x = x
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    x >> 11
                };
                let floats = [
                    f32::from_bits(0x7fc0_0123),
                    f32::from_bits(0xffc0_0042),
                    f32::from_bits(0x7f80_0001),
                    f32::from_bits(0xff80_0077),
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    3.0e38,
                    -2.5e38,
                    -0.0,
                ];
                let ints = [i32::MAX, i32::MIN, 16_777_217, -16_777_219, 33_554_435];
                let c = m.chunk.as_mut().expect("voxels");
                match ty {
                    MRI_FLOAT => {
                        for v in c.as_chunks_mut::<4>().0 {
                            let r = next();
                            let val = if r % 7 == 0 {
                                floats[(r / 7 % floats.len() as u64) as usize]
                            } else {
                                ((r >> 8) % 20_000) as f32 / 7.0 - 1000.0
                            };
                            *v = val.to_le_bytes();
                        }
                    }
                    MRI_INT => {
                        for v in c.as_chunks_mut::<4>().0 {
                            let r = next();
                            let val = if r % 5 == 0 {
                                ints[(r / 5 % ints.len() as u64) as usize]
                            } else {
                                (r >> 3) as i32
                            };
                            *v = val.to_le_bytes();
                        }
                    }
                    _ => {
                        for b in c.iter_mut() {
                            *b = (next() & 0xff) as u8;
                        }
                    }
                }
                let s = VolumeSampler::new(&m).expect("a volume sampler");
                let nan = f64::from_bits(0x7ff8_0000_0000_0123);
                let neg_nan = f64::from_bits(0xfff8_0000_0000_0042);
                let specials = [
                    0.0,
                    -0.0,
                    0.5,
                    -0.5,
                    -0.49,
                    -0.51,
                    1.0,
                    2.0,
                    3.25,
                    1e9,
                    -1e9,
                    2.5e9,
                    -2.5e9,
                    nan,
                    neg_nan,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    4.000_000_1,
                    3.999_999_9,
                ];
                let mut coord = |n: i32, k: u64| -> f64 {
                    match k % 5 {
                        0 => specials[(next() % specials.len() as u64) as usize],
                        1 => f64::from((next() % (n as u64 + 4)) as i32 - 2),
                        _ => (next() % 100_000) as f64 / 100_000.0 * f64::from(n + 2) - 1.0,
                    }
                };
                let mut answered = 0;
                for k in 0..4000u64 {
                    let (px, py, pz) = (coord(w, k), coord(h, k / 5), coord(d, k / 25));
                    let f = ((k / 7) % (nf as u64 + 2)) as i32 - (k % 13 == 0) as i32;
                    let ok = |v: f64| v.is_finite() && v.abs() < 1e9;
                    let fast = s.try_sample(&m, px, py, pz, f);
                    if ok(px) && ok(py) && ok(pz) && (0..nf).contains(&f) {
                        assert!(fast.is_some(), "({px}, {py}, {pz}) frame {f}");
                        answered += 1;
                    }
                    let (mut g1, mut g2) = (Globals::new(mode), Globals::new(mode));
                    let (mut e1, mut e2) = (Vec::new(), Vec::new());
                    let (mut v1, mut v2) = (12.5, 12.5);
                    let r1 =
                        sample_volume_frame_general(&mut g1, &mut e1, &m, px, py, pz, f, &mut v1);
                    let r2 = s.sample(&mut g2, &mut e2, &m, px, py, pz, f, &mut v2);
                    assert_eq!(
                        (r1, v1.to_bits(), e1, g1.notices.as_slice().to_vec()),
                        (r2, v2.to_bits(), e2, g2.notices.as_slice().to_vec()),
                        "({px}, {py}, {pz}) frame {f} of {w} x {h} x {d} x {nf}, type {ty}"
                    );
                    if let Some(fv) = fast {
                        assert_eq!(fv.to_bits(), v1.to_bits());
                    }
                }
                assert!(answered > 1000, "{answered}");
            }
        }
    }

    /// A volume sampler for every type the general sampler reads straight; none for `MRI_LONG`
    /// (FS-298), other types, a volume without voxels or rows not laid out as it reads them.
    #[test]
    fn volume_samplers_for_the_types_read_straight() {
        let mut g = Globals::new(UpstreamDefects::Fix);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        for ty in [MRI_UCHAR, MRI_SHORT, MRI_USHRT, MRI_INT, MRI_FLOAT] {
            let mut m =
                mri_alloc_sequence(&mut g, &mut out, &mut err, 4, 3, 2, ty, 2).expect("a volume");
            assert!(VolumeSampler::new(&m).is_some(), "type {ty}");
            m.vox_per_row = 3;
            assert!(VolumeSampler::new(&m).is_none(), "type {ty}");
            m.vox_per_row = 4;
            m.chunk = None;
            assert!(VolumeSampler::new(&m).is_none(), "type {ty}");
        }
        let l =
            mri_alloc_sequence(&mut g, &mut out, &mut err, 4, 3, 2, MRI_LONG, 1).expect("a volume");
        assert!(VolumeSampler::new(&l).is_none());
    }

    /// No sampler for a volume of another type or without voxels.
    #[test]
    fn only_byte_volumes_with_voxels_get_a_byte_sampler() {
        let mut g = Globals::new(UpstreamDefects::Fix);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let f = mri_alloc_sequence(&mut g, &mut out, &mut err, 4, 4, 4, MRI_FLOAT, 1)
            .expect("a volume");
        assert!(ByteSampler::new(&f).is_none());
        let mut u = mri_alloc_sequence(&mut g, &mut out, &mut err, 4, 4, 4, MRI_UCHAR, 1)
            .expect("a volume");
        assert!(ByteSampler::new(&u).is_some());
        u.chunk = None;
        assert!(ByteSampler::new(&u).is_none());
    }
}
