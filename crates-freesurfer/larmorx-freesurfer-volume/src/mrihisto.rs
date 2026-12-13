// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The volume histograms of `utils/mrihisto.cpp` (3.1-38): `MRIhistogramRegion` (101-187) and its
//! static `mriHistogramRegion` (321-447), `MRIgetEqualizeHisto` (568-601), `MRIhistoEqualize`
//! (643-696), `MRIhistogram` (725-753), `MRIhistogramLabelRegion` (754-830), `MRIhistogramLabel`
//! (831-939), `MRIhistoSegment` (940-1091), `MRIhistogramVoxel` (1194-1230) and
//! `MRIhistogramRegionWithThreshold` (1231-1335). `FZERO`'s constant in this file is
//! `FLT_EPSILON` (the object code's `.rodata`).
//!
//! `MRIhistogramRegion` keeps a static state for an optimisation of overlapping windows that is
//! compiled out (`if (0 && overlap)`): it copies each result into a static histogram and changes
//! no result, so it is not kept here.
//!
//! Defects (`larmorx_core::defects`; the findings in `docs/findings/freesurfer-volume.md` §21):
//! - **FS-498** (a, memory): the histograms that do not keep a voxel's bin inside the histogram
//!   (`MRIhistogram`, the region histogram's byte path, `MRIhistogramLabelRegion`) count a voxel
//!   whose bin falls outside it (a NaN voxel or bin size, a rounding past the last bin) in memory
//!   they do not own, or crash. By default the bin is kept inside, as the other paths keep it
//!   (rule A); `reproduce` counts it where FreeSurfer does when that is inside the histogram's
//!   arrays, and nowhere when not.
//! - **FS-499** (a, memory): the equalisation histograms index the histogram by intensity from
//!   `low` to `high`, past its arrays when `low` is below 0 or `high` beyond its bins: reads give
//!   0 and writes go nowhere in both modes.
//! - **FS-500** (c): `MRIgetEqualizeHisto` sets the bin values from `low` to `high` in the volume's
//!   histogram it then frees, not in its result; by default the result's (rule A).
//! - **FS-501** (a, crash): `MRIhistoSegment` smooths the region histogram of a type it does not
//!   support (`int`, `long`: no histogram), or clears a given histogram of a negative bin count (a
//!   range of 2^31 bins or more): an error in both modes.
//! - **FS-502** (a, hang): `MRIhistoSegment` never ends when the gray-matter peak search returns to
//!   a peak it has found (a `gray_hi` below -1 with no peak): an error in both modes.
//! - **FS-503** (b): `MRIhistogramRegionWithThreshold` with several threads sums per-thread
//!   histograms whose fractional counts then depend on the thread count; one thread's order here.
//! - **FS-965** (a, memory): a histogram whose bin count comes from the values' range (one bin per
//!   unit, `nbins` 0 or below) of values spanning more than 2^26 asks for gigabytes (FreeSurfer
//!   allocates and fills them); an error in both modes.

use std::collections::HashSet;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use larmorx_core::defects::{FS_12, FS_498, FS_499, FS_500, FS_501, FS_502, FS_965, Notice};
use larmorx_freesurfer_core::cstd;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_add_into_second, histo_add_sample, histo_alloc, histo_clear_in_place,
    histo_find_last_peak_in_region, histo_find_valley, histo_init, histo_plot, histo_realloc,
    histo_smooth, histo_soap_bubble_zeros_in_place,
};
use larmorx_freesurfer_core::log::{
    self, ERROR_BADPARM, ERROR_NO_MEMORY, ERROR_UNSUPPORTED, Fatal,
};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse::{add, add64, div, mul, sub, sub64};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, MriRegion};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};

use crate::arith::{Pair, mri_clone, mri_label_val_range, mri_val_range, mri_val_range_region};
use crate::labels::int_of;
use crate::rows::{self, Num};

/// `MRI_NOT_WHITE`, `MRI_AMBIGUOUS`, `MRI_WHITE` (`include/mri.h`).
pub const MRI_NOT_WHITE: i64 = 1;
pub const MRI_AMBIGUOUS: i64 = 128;
pub const MRI_WHITE: i64 = 255;

/// `MRIhistoSegment`'s constants: `PEAK_SEPARATION`, `MIN_VOXELS_PCT`, `VALLEY_WIDTH`, `GRAY_LOW`,
/// `SMOOTH_SIGMA`.
const PEAK_SEPARATION: i32 = 11;
const MIN_VOXELS_PCT: f32 = 0.15;
const VALLEY_WIDTH: i32 = 3;
const GRAY_LOW: i32 = 65;
const SMOOTH_SIGMA: f32 = 4.0;

/// `(double)` of a `float` as `cvtss2sd` makes it (a signalling NaN quieted).
fn widen(x: f32) -> f64 {
    if x.is_nan() {
        f64::from(f32::from_bits(x.to_bits() | 0x0040_0000))
    } else {
        f64::from(x)
    }
}

/// A `double` stored in a `float` (`cvtsd2ss`): rounded to nearest; a NaN keeps its sign and the
/// top 22 bits of its payload, quieted.
fn narrow(x: f64) -> f32 {
    if x.is_nan() {
        let b = x.to_bits();
        f32::from_bits(
            (((b >> 32) as u32) & 0x8000_0000) | 0x7fc0_0000 | (((b >> 29) as u32) & 0x003f_ffff),
        )
    } else {
        x as f32
    }
}

/// `FEQUAL(a, b)` of two `float`s with this file's `FLT_EPSILON`.
fn fequal(a: f32, b: f32) -> bool {
    sub(a, b).abs() < f32::EPSILON
}

/// `nint(fmax - fmin + 1.0)`: the difference in `float`, the sum in `double`. A count beyond the
/// `int` range (or NaN) is FreeSurfer's -2147483648 in both modes (FS-12 noted): a histogram that
/// cannot be allocated, where a saturated count would ask for 2^31 bins. A count above
/// [`MAX_SPAN_BINS`] (two `float` arrays of that many bins: 512 MiB) ends with an error in both
/// modes (FS-965: FreeSurfer allocates and fills gigabytes there).
fn span_bins(g: &mut Globals, err: &mut dyn Write, fmin: f32, fmax: f32) -> Result<i32, Fatal> {
    let v = add64(widen(sub(fmax, fmin)), 1.0);
    if v.is_nan() || v >= 2147483647.5 {
        g.notices.add(
            &FS_12,
            format!("nint of {v}, outside the int range: a histogram of -2147483648 bins"),
        );
        return Ok(i32::MIN);
    }
    let n = nint(g, v);
    if n > MAX_SPAN_BINS {
        g.notices.add(
            &FS_965,
            format!("a histogram of {n} bins from the values' range"),
        );
        log::error_exit(
            g,
            err,
            ERROR_NO_MEMORY,
            &format!(
                "HISTOalloc({n}): a histogram of {n} bins (the values' range, {fmin:e} to {fmax:e}) is refused (FreeSurfer allocates {} bytes here)",
                8 * i64::from(n)
            ),
        )?;
        return Err(Fatal::Exit(ERROR_NO_MEMORY));
    }
    Ok(n)
}

/// The largest bin count [`span_bins`] accepts (FS-965).
pub const MAX_SPAN_BINS: i32 = 1 << 26;

/// `HISTOalloc(nbins)`; a negative count's `calloc` fails with `ENOMEM`, which its error message
/// prints first.
fn alloc(g: &mut Globals, err: &mut dyn Write, nbins: i32) -> Result<Histogram, Fatal> {
    if nbins < 0 {
        g.errno = 12;
    }
    histo_alloc(g, err, nbins)
}

/// The histograms' common preparation: a new histogram of `nbins`, or the given one reallocated
/// when it has fewer bins in use (`HISTOrealloc`), else its `nbins` set.
fn prepare<'h>(
    g: &mut Globals,
    err: &mut dyn Write,
    histo: Option<&'h mut Histogram>,
    nbins: i32,
    fresh: &'h mut Option<Histogram>,
) -> Result<&'h mut Histogram, Fatal> {
    Ok(match histo {
        None => fresh.insert(alloc(g, err, nbins)?),
        Some(h) => {
            if h.nbins < nbins {
                histo_realloc(g, err, Some(&mut *h), nbins)?;
            } else {
                h.nbins = nbins;
            }
            h
        }
    })
}

fn ret_of(fresh: Option<Histogram>) -> Ret<Histogram> {
    match fresh {
        Some(h) => Ret::New(h),
        None => Ret::Given,
    }
}

/// `histo->counts[bin]++` where FreeSurfer keeps the bin inside only from above (`clamp_high`) or
/// not at all (FS-498).
fn count(g: &mut Globals, h: &mut Histogram, bin: i32, what: &str) {
    let mut b = bin;
    if b < 0 || b >= h.nbins {
        g.notices.add(
            &FS_498,
            format!(
                "{what}: a voxel's bin {bin} outside the histogram's {} bins",
                h.nbins
            ),
        );
        if !g.notices.reproduce() {
            b = b.clamp(0, (h.nbins - 1).max(0));
        }
    }
    match usize::try_from(b).ok().filter(|&i| i < h.counts.len()) {
        Some(i) => h.counts[i] += 1.0,
        None => g.notices.add(
            &FS_498,
            format!("{what}: a voxel counted outside the histogram's arrays (dropped)"),
        ),
    }
}

/// `counts[i]` of the equalisation histograms (FS-499: 0 outside the arrays).
fn rd(g: &mut Globals, v: &[f32], i: i32, what: &str) -> f32 {
    match usize::try_from(i).ok().and_then(|i| v.get(i)) {
        Some(&x) => x,
        None => {
            g.notices.add(
                &FS_499,
                format!("{what}: bin {i} read outside the histogram's arrays (0 used)"),
            );
            0.0
        }
    }
}

/// `v[i] = x` of the equalisation histograms (FS-499: dropped outside the arrays).
fn wr(g: &mut Globals, v: &mut [f32], i: i32, x: f32, what: &str) {
    match usize::try_from(i).ok().and_then(|i| v.get_mut(i)) {
        Some(p) => *p = x,
        None => g.notices.add(
            &FS_499,
            format!("{what}: bin {i} written outside the histogram's arrays (dropped)"),
        ),
    }
}

/// A region clipped to the volume: `[x0, x1) x [y0, y1) x [z0, z1)`.
fn clip(mri: &Mri, r: &MriRegion) -> (i32, i32, i32, i32, i32, i32) {
    (
        r.x.max(0),
        r.x.wrapping_add(r.dx).min(mri.vg.width),
        r.y.max(0),
        r.y.wrapping_add(r.dy).min(mri.vg.height),
        r.z.max(0),
        r.z.wrapping_add(r.dz).min(mri.vg.depth),
    )
}

/// `MRIhistogramRegion(mri, nbins, histo, region)`: frame 0's histogram over the region clipped to
/// the volume. With `nbins` of 0 or below: `MRIhistogramRegion: input mri <fname> is blank`
/// (`ERROR_UNSUPPORTED`) and `NULL` when the region's range is within `FLT_EPSILON`, else
/// `nint(max - min + 1)` bins (255 when that is not above 0). The histogram (a new one, or the
/// given one reallocated when it has fewer bins in use, else its bin count set) is filled as the
/// region histogram ([`region_histogram`]) fills it; its result is not checked (a volume type it
/// does not support leaves the histogram's bins set and its counts 0, after its message).
pub fn mri_histogram_region(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    nbins: i32,
    histo: Option<&mut Histogram>,
    region: &MriRegion,
) -> Result<Ret<Histogram>, Fatal> {
    let (_, fmin, fmax) = mri_val_range_region(g, err, mri, region)?;
    let mut nbins = nbins;
    if nbins <= 0 && fequal(fmin, fmax) {
        let mut msg = b"MRIhistogramRegion: input mri ".to_vec();
        msg.extend_from_slice(mri.vg.fname.c_bytes());
        msg.extend_from_slice(b" is blank");
        log::error_printf_bytes(g, err, ERROR_UNSUPPORTED, &msg);
        return Ok(Ret::Null);
    }
    if nbins <= 0 {
        nbins = span_bins(g, err, fmin, fmax)?;
    }
    if nbins <= 0 {
        nbins = 255;
    }
    let mut fresh = None;
    let h = prepare(g, err, histo, nbins, &mut fresh)?;
    histo_clear_in_place(h);
    h.bin_size = div(add(sub(fmax, fmin), 1.0), nbins as f32);
    region_histogram(g, err, mri, nbins, Some(&mut *h), region)?;
    Ok(ret_of(fresh))
}

/// A region's bin of value `v`: `(v - min) / bin_size` in `float`, widened (`nint`'s argument).
fn bin_quotient(v: f32, fmin: f32, bin_size: f32) -> f64 {
    widen(div(sub(v, fmin), bin_size))
}

/// `nint(q)` where it lies in the `int` range (no notice); `None` otherwise (a NaN fails both
/// tests: the general call notes it).
fn nint_in_range(q: f64) -> Option<i32> {
    let r = if q < 0.0 { q - 0.5 } else { q + 0.5 };
    (r > -2147483649.0 && r < 2147483648.0).then_some(r as i32)
}

/// How many voxels of each byte value frame 0 holds in a region clipped to the volume, with the
/// smallest and largest value present (relay 61 of track C).
struct ByteCounts {
    counts: Box<[u32; 256]>,
    min: f32,
    max: f32,
}

/// The [`ByteCounts`] of `region` in a volume of bytes, read straight from its rows, when the
/// clipped region is not empty, holds fewer than 2^24 voxels (every count and partial sum of
/// counts is then exact in `float`) and each of its rows is a run of the buffer: there
/// `MRIvalRangeRegion` reads the same bytes with no notice and its range is the smallest and
/// largest value present. `None` otherwise (the general loops then run).
fn byte_counts(mri: &Mri, region: &MriRegion) -> Option<ByteCounts> {
    if mri.mtype != MRI_UCHAR {
        return None;
    }
    let (x0, x1, y0, y1, z0, z1) = clip(mri, region);
    if x0 >= x1 || y0 >= y1 || z0 >= z1 {
        return None;
    }
    let n = i64::from(x1 - x0) * i64::from(y1 - y0) * i64::from(z1 - z0);
    if n >= 1 << 24 {
        return None;
    }
    let c = mri.chunk.as_deref()?;
    let len = (x1 - x0) as usize;
    let mut counts = Box::new([0u32; 256]);
    for z in z0..z1 {
        for y in y0..y1 {
            let o = rows::row_run(
                mri,
                i64::from(z),
                i64::from(y),
                i64::from(x0),
                i64::from(x1),
                1,
            )?;
            for &b in &c[o..o + len] {
                counts[b as usize] += 1;
            }
        }
    }
    let lo = counts.iter().position(|&k| k > 0)?;
    let hi = counts.iter().rposition(|&k| k > 0)?;
    Some(ByteCounts {
        counts,
        min: lo as f32,
        max: hi as f32,
    })
}

/// The region histogram's byte tally from [`ByteCounts`]: each value's bin as the voxel loop
/// computes it (kept below `nbins`), its count added at once (the same integer the loop's
/// increments reach, exactly). `false`, with nothing changed, when a bin would need `nint`'s
/// notice or lies outside the histogram (the voxel loop then counts, with its notices).
fn tally_byte_counts(h: &mut Histogram, c: &ByteCounts, fmin: f32, nbins: i32) -> bool {
    let mut bins = [0usize; 256];
    for (v, &k) in c.counts.iter().enumerate() {
        if k == 0 {
            continue;
        }
        let Some(mut bin) = nint_in_range(bin_quotient(v as f32, fmin, h.bin_size)) else {
            return false;
        };
        if bin >= nbins {
            bin = nbins - 1;
        }
        match usize::try_from(bin) {
            Ok(i) if bin < h.nbins && i < h.counts.len() => bins[v] = i,
            _ => return false,
        }
    }
    for (v, &k) in c.counts.iter().enumerate() {
        if k > 0 {
            h.counts[bins[v]] += k as f32;
        }
    }
    true
}

/// FreeSurfer's static `mriHistogramRegion(mri, nbins, histo, region)`: frame 0's histogram over
/// the region clipped to the volume, of `nint(max - min + 1)` bins when `nbins` is 0, between the
/// region's minimum and maximum (`HISTOinit`), bin `b`'s value `b bin_size + min` (in `float`);
/// each voxel's bin `nint((v - min) / bin_size)` (in `float`), kept below the bin count, and above
/// 0 but for bytes (FS-498). Volume types other than bytes, shorts, unsigned shorts and floats:
/// `mriHistogramRegion: unsupported mri type <type>` (`ERROR_UNSUPPORTED`) and `NULL` (a new
/// histogram is lost; a given one keeps its bins and zero counts). A given histogram with a
/// negative bin count crashes FreeSurfer (FS-501).
pub fn region_histogram(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    nbins: i32,
    histo: Option<&mut Histogram>,
    region: &MriRegion,
) -> Result<Ret<Histogram>, Fatal> {
    // a window of bytes counted once, its range from the counts (relay 61 of track C)
    region_histogram_from(g, err, mri, nbins, histo, region, byte_counts(mri, region))
}

/// [`region_histogram`] with the window's byte counts when they were taken ([`byte_counts`]).
fn region_histogram_from(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    nbins: i32,
    histo: Option<&mut Histogram>,
    region: &MriRegion,
    bytes: Option<ByteCounts>,
) -> Result<Ret<Histogram>, Fatal> {
    const WHAT: &str = "mriHistogramRegion";
    let (fmin, fmax) = match &bytes {
        Some(c) => (c.min, c.max),
        None => {
            let (_, fmin, fmax) = mri_val_range_region(g, err, mri, region)?;
            (fmin, fmax)
        }
    };
    let mut nbins = nbins;
    if nbins == 0 {
        nbins = span_bins(g, err, fmin, fmax)?;
    }
    let given = histo.is_some();
    let mut fresh = None;
    let h = prepare(g, err, histo, nbins, &mut fresh)?;
    if given && h.nbins < 0 {
        g.notices.add(
            &FS_501,
            "a region histogram of a negative bin count cleared (FreeSurfer crashes)",
        );
        log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            &format!(
                "{WHAT}: a histogram of {} bins cannot be cleared (FreeSurfer crashes here)\n",
                h.nbins
            ),
        )?;
        return Ok(Ret::Null);
    }
    histo_clear_in_place(h);
    histo_init(
        g,
        err,
        Some(&mut *h),
        nbins,
        f64::from(fmin),
        f64::from(fmax),
    )?;
    let (x0, x1, y0, y1, z0, z1) = clip(mri, region);
    for b in 0..nbins.max(0) {
        let v = add(mul(b as f32, h.bin_size), fmin);
        if let Some(p) = h.bins.get_mut(b as usize) {
            *p = v;
        }
    }
    let ty = mri.mtype;
    if !matches!(ty, MRI_UCHAR | MRI_SHORT | MRI_USHRT | MRI_FLOAT) {
        log::error_printf(
            g,
            err,
            ERROR_UNSUPPORTED,
            &format!("{WHAT}: unsupported mri type {ty}"),
        );
        return Ok(Ret::Null);
    }
    if let Some(c) = &bytes
        && tally_byte_counts(h, c, fmin, nbins)
    {
        return Ok(ret_of(fresh));
    }
    let size = rows::elem_size(ty);
    for z in z0..z1 {
        for y in y0..y1 {
            rows::touch(g, WHAT, mri, i64::from(z), i64::from(y));
            // the row's voxels straight from the buffer where every one is inside, a bin's
            // `nint` and count without the general calls where they cannot note (relay 56)
            let run = rows::row_run(
                mri,
                i64::from(z),
                i64::from(y),
                i64::from(x0),
                i64::from(x1),
                size,
            );
            let mut tally = |g: &mut Globals, v: f32| {
                let q = bin_quotient(v, fmin, h.bin_size);
                let mut bin = match nint_in_range(q) {
                    Some(b) => b,
                    None => nint(g, q),
                };
                if ty == MRI_UCHAR {
                    if bin >= nbins {
                        bin = nbins - 1;
                    }
                } else {
                    if bin < 0 {
                        bin = 0;
                    }
                    if bin >= h.nbins {
                        bin = h.nbins - 1;
                    }
                }
                match usize::try_from(bin) {
                    Ok(i) if bin < h.nbins && i < h.counts.len() => h.counts[i] += 1.0,
                    _ => count(g, h, bin, WHAT),
                }
            };
            match (run, mri.chunk.as_deref()) {
                (Some(o), Some(c)) if ty == MRI_UCHAR => {
                    for &b in &c[o..o + (x1 - x0) as usize] {
                        tally(g, f32::from(b));
                    }
                }
                (Some(o), Some(c)) => {
                    for k in 0..(x1 - x0) as usize {
                        tally(g, rows::decode(c, o + k * size, ty).f());
                    }
                }
                _ => {
                    for x in x0..x1 {
                        let v =
                            rows::read(g, WHAT, mri, i64::from(z), i64::from(y), i64::from(x), ty);
                        tally(g, v.f());
                    }
                }
            }
        }
    }
    Ok(ret_of(fresh))
}

/// `MRIhistogram(mri, nbins)`: the histogram of every frame's voxels (`MRIgetVoxVal`), of
/// `nint(max - min + 1)` bins when `nbins` is 0, between the volume's minimum and maximum
/// (`MRIvalRange`; a maximum equal to the minimum becomes 255), each voxel's bin
/// `nint((float)(v - min) / bin_size)`, not kept inside the histogram (FS-498).
pub fn mri_histogram(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    nbins: i32,
) -> Result<Histogram, Fatal> {
    const WHAT: &str = "MRIhistogram";
    let (_, fmin, mut fmax) = mri_val_range(g, err, mri)?;
    let mut nbins = nbins;
    if nbins == 0 {
        nbins = span_bins(g, err, fmin, fmax)?;
    }
    if fmin == fmax {
        fmax = 255.0;
    }
    let mut h = alloc(g, err, nbins)?;
    histo_init(
        g,
        err,
        Some(&mut h),
        nbins,
        f64::from(fmin),
        f64::from(fmax),
    )?;
    if let Some((c, size)) = rows::plain_elems(mri) {
        // the buffer in the loops' order, each voxel `MRIgetVoxVal`'s value; `nint` and the count
        // without the general calls where neither can note (a bin of a number in the `int` range,
        // inside the histogram), else theirs, in the same order (relay 60 of track C, speed)
        let fmin64 = f64::from(fmin);
        for i in 0..c.len() / size {
            let val = widen(rows::elem_f32(c, i, mri.mtype));
            let q = widen(div(narrow(sub64(val, fmin64)), h.bin_size));
            if q.abs() < 1.0e9 {
                let bin = (if q < 0.0 { q - 0.5 } else { q + 0.5 }) as i32;
                if let Some(n) = usize::try_from(bin)
                    .ok()
                    .filter(|&b| bin < h.nbins && b < h.counts.len())
                {
                    h.counts[n] += 1.0;
                    continue;
                }
            }
            let bin = nint(g, q);
            count(g, &mut h, bin, WHAT);
        }
        return Ok(h);
    }
    histogram_voxels(g, err, mri, fmin, &mut h)?;
    Ok(h)
}

/// [`mri_histogram`]'s loops through `MRIgetVoxVal`.
fn histogram_voxels(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    fmin: f32,
    h: &mut Histogram,
) -> Result<(), Fatal> {
    const WHAT: &str = "MRIhistogram";
    for frame in 0..mri.nframes {
        for z in 0..mri.vg.depth {
            for y in 0..mri.vg.height {
                for x in 0..mri.vg.width {
                    let val = widen(mri_get_vox_val(g, err, mri, x, y, z, frame, 0)?);
                    let q = div(narrow(sub64(val, f64::from(fmin))), h.bin_size);
                    let bin = nint(g, widen(q));
                    count(g, h, bin, WHAT);
                }
            }
        }
    }
    Ok(())
}

/// `MRIgetEqualizeHisto(mri, histo_eq, low, high, norm)`: the volume's histogram
/// ([`mri_histogram`] of `nint(max - min + 1)` bins), `high` lowered to its maximum (`(int)`);
/// the result (a new histogram of as many bins, or the given one) holds 0 and the bin's number
/// below `low`; from `low` to `high` the running count of the histogram's bins (`int` sums of the
/// `float` counts), as `nint(255 total / total_pix)` (in `float`) with `norm`; above `high` the
/// count at `high` plus the bin's number, and the bin's number as its value; its bin count the
/// histogram's. The histogram is indexed by intensity (FS-499 past its arrays); the values of the
/// bins from `low` to `high` are set in the volume's histogram, not the result (FS-500).
pub fn mri_get_equalize_histo(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    histo_eq: Option<&mut Histogram>,
    low: i32,
    high: i32,
    norm: i32,
) -> Result<Ret<Histogram>, Fatal> {
    const WHAT: &str = "MRIgetEqualizeHisto";
    let mut histo = mri_histogram(g, err, mri, 0)?;
    let mut fresh = None;
    let eq: &mut Histogram = match histo_eq {
        Some(h) => h,
        None => fresh.insert(alloc(g, err, histo.nbins)?),
    };
    let mut high = high;
    if high as f32 > histo.max {
        high = int_of(g, WHAT, f64::from(histo.max));
    }
    let mut total_pix: i32 = 0;
    for i in low..=high {
        let c = rd(g, &histo.counts, i, WHAT);
        total_pix = int_of(g, WHAT, f64::from(total_pix as f32 + c));
    }
    for i in 0..low {
        wr(g, &mut eq.counts, i, 0.0, WHAT);
        wr(g, &mut eq.bins, i, i as f32, WHAT);
    }
    let mut total: i32 = 0;
    for i in low..=high {
        let c = rd(g, &histo.counts, i, WHAT);
        total = int_of(g, WHAT, f64::from(total as f32 + c));
        let v = if norm != 0 {
            let q = div(mul(255.0, total as f32), total_pix as f32);
            nint(g, widen(q)) as f32
        } else {
            total as f32
        };
        wr(g, &mut eq.counts, i, v, WHAT);
        let have = usize::try_from(i)
            .ok()
            .and_then(|k| eq.bins.get(k))
            .copied();
        if have.is_some_and(|b| b != i as f32) {
            g.notices.add(
                &FS_500,
                "MRIgetEqualizeHisto: a bin's value set in the volume's histogram, not the result",
            );
        }
        if g.notices.reproduce() {
            wr(g, &mut histo.bins, i, i as f32, WHAT);
        } else {
            wr(g, &mut eq.bins, i, i as f32, WHAT);
        }
    }
    for i in high.saturating_add(1)..histo.nbins {
        let v = add(rd(g, &eq.counts, high, WHAT), i as f32);
        wr(g, &mut eq.counts, i, v, WHAT);
        wr(g, &mut eq.bins, i, i as f32, WHAT);
    }
    eq.nbins = histo.nbins;
    Ok(ret_of(fresh))
}

/// `MRIhistoEqualize(mri_src, mri_template, mri_dst, low, high)`: frame 0 of the destination (a
/// clone of the source when none is given) over the source's extent: each voxel's value `(int)`;
/// one from `low` to `high` becomes the first bin from `low` up whose count in the template's
/// cumulative histogram ([`mri_get_equalize_histo`], normalised) reaches the source's at its
/// value, any other keeps its value. The template must be another volume than the destination.
pub fn mri_histo_equalize(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    template: &Mri,
    low: i32,
    high: i32,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIhistoEqualize";
    let mut fresh = None;
    let (src, dst): (Option<&Mri>, &mut Mri) = match p {
        Pair::New(src) => (
            Some(src),
            fresh.insert(
                mri_clone(g, out, err, src, None)?
                    .into_new()
                    .expect("MRIclone without a destination"),
            ),
        ),
        Pair::Given(src, dst) => (Some(src), dst),
        Pair::Same(m) => (None, m),
    };
    let hsrc = mri_get_equalize_histo(g, err, src.unwrap_or(dst), None, low, high, 1)?
        .into_new()
        .expect("a new histogram");
    let htpl = mri_get_equalize_histo(g, err, template, None, low, high, 1)?
        .into_new()
        .expect("a new histogram");
    if g.gdiag & DIAG_WRITE != 0 && diag::verbose_on(g) {
        histo_plot(&hsrc, None, "cum_src.plt");
        histo_plot(&htpl, None, "cum_template.plt");
    }
    let (w, h, d) = {
        let s = src.unwrap_or(dst);
        (s.vg.width, s.vg.height, s.vg.depth)
    };
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let v = mri_get_vox_val(g, err, src.unwrap_or(dst), x, y, z, 0, 0)?;
                let sval = int_of(g, WHAT, f64::from(v));
                let mut dval = sval;
                if sval >= low && sval <= high {
                    let pct = rd(g, &hsrc.counts, sval, WHAT);
                    for index in low..htpl.nbins {
                        if rd(g, &htpl.counts, index, WHAT) >= pct {
                            dval = index;
                            break;
                        }
                    }
                }
                mri_set_vox_val(g, err, dst, x, y, z, 0, dval as f32, 0)?;
            }
        }
    }
    Ok(match fresh {
        Some(m) => Ret::New(m),
        None => Ret::Given,
    })
}

/// `MRIhistogramLabelRegion(mri, mri_labeled, region, label, nbins)`: frame 0's histogram, over
/// the region clipped to the volume, of the voxels whose label (`nint` of the labelled volume's
/// frame 0) is `label`; `nint(max - min + 1)` bins when `nbins` is not above 0, between the
/// region's minimum and maximum. A constant region: bin size 1 and the histogram returned after
/// `MRIhistogramLabelRegion: constant image` (`ERROR_BADPARM`). Each voxel's bin
/// `nint((v - (int)min) / bin_size)` for the integer types (the difference in `int`), `nint((v -
/// min) / bin_size)` for floats, not kept inside the histogram (FS-498); another type, at the first
/// voxel with the label: `MRIhistogramLabelRegion: unsupported type <type>` (`ERROR_UNSUPPORTED`)
/// and `NULL` (`None`).
pub fn mri_histogram_label_region(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    labeled: &Mri,
    region: &MriRegion,
    label: i32,
    nbins: i32,
) -> Result<Option<Histogram>, Fatal> {
    const WHAT: &str = "MRIhistogramLabelRegion";
    let (_, fmin, fmax) = mri_val_range_region(g, err, mri, region)?;
    let bmin = int_of(g, WHAT, f64::from(fmin));
    let mut nbins = nbins;
    if nbins <= 0 {
        nbins = span_bins(g, err, fmin, fmax)?;
    }
    let mut h = alloc(g, err, nbins)?;
    histo_init(
        g,
        err,
        Some(&mut h),
        nbins,
        f64::from(fmin),
        f64::from(fmax),
    )?;
    if fequal(fmin, fmax) {
        h.bin_size = 1.0;
        log::error_printf(g, err, ERROR_BADPARM, &format!("{WHAT}: constant image"));
        return Ok(Some(h));
    }
    let (x0, x1, y0, y1, z0, z1) = clip(mri, region);
    let ty = mri.mtype;
    for z in z0..z1 {
        for y in y0..y1 {
            for x in x0..x1 {
                let lv = mri_get_vox_val(g, err, labeled, x, y, z, 0, 0)?;
                if nint(g, widen(lv)) != label {
                    continue;
                }
                let q = match ty {
                    MRI_UCHAR | MRI_SHORT | MRI_USHRT => {
                        let v = match rows::read(
                            g,
                            WHAT,
                            mri,
                            i64::from(z),
                            i64::from(y),
                            i64::from(x),
                            ty,
                        ) {
                            Num::I(v) => v as i32,
                            Num::F(_) => unreachable!("an integer type"),
                        };
                        div(v.wrapping_sub(bmin) as f32, h.bin_size)
                    }
                    MRI_FLOAT => {
                        let v =
                            rows::read(g, WHAT, mri, i64::from(z), i64::from(y), i64::from(x), ty);
                        div(sub(v.f(), fmin), h.bin_size)
                    }
                    _ => {
                        log::error_printf(
                            g,
                            err,
                            ERROR_UNSUPPORTED,
                            &format!("{WHAT}: unsupported type {ty}"),
                        );
                        return Ok(None);
                    }
                };
                let bin = nint(g, widen(q));
                count(g, &mut h, bin, WHAT);
            }
        }
    }
    Ok(Some(h))
}

/// `MRIhistogramLabel(mri, mri_labeled, label, nbins)`: frame 0's histogram of the voxels whose
/// labelled value (frame 0, as a `float`) equals `label`, over the volume's extent; between the
/// range of the labelled voxels (`MRIlabelValRange`, every frame, `nint` labels), of `nint(max -
/// min + 1)` bins when `nbins` is not above 0 (no labelled voxel: a negative count, the program's
/// end); each bin `nint((v - (int)min) / bin_size)` for bytes, shorts and unsigned shorts (the
/// difference in `int`), `nint((v - min) / bin_size)` for the other types (`MRIgetVoxVal`), kept
/// inside the histogram.
pub fn mri_histogram_label(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    labeled: &Mri,
    label: i32,
    nbins: i32,
) -> Result<Histogram, Fatal> {
    const WHAT: &str = "MRIhistogramLabel";
    let (_, fmin, fmax) = mri_label_val_range(g, err, mri, labeled, label)?;
    let bmin = int_of(g, WHAT, f64::from(fmin));
    let mut nbins = nbins;
    if nbins <= 0 {
        nbins = span_bins(g, err, fmin, fmax)?;
    }
    let mut h = alloc(g, err, nbins)?;
    histo_init(
        g,
        err,
        Some(&mut h),
        nbins,
        f64::from(fmin),
        f64::from(fmax),
    )?;
    let ty = mri.mtype;
    let lab = label as f32;
    for z in 0..mri.vg.depth {
        for y in 0..mri.vg.height {
            for x in 0..mri.vg.width {
                if mri_get_vox_val(g, err, labeled, x, y, z, 0, 0)? != lab {
                    continue;
                }
                let q = match ty {
                    MRI_UCHAR | MRI_SHORT | MRI_USHRT => {
                        let v = match rows::read(
                            g,
                            WHAT,
                            mri,
                            i64::from(z),
                            i64::from(y),
                            i64::from(x),
                            ty,
                        ) {
                            Num::I(v) => v as i32,
                            Num::F(_) => unreachable!("an integer type"),
                        };
                        div(v.wrapping_sub(bmin) as f32, h.bin_size)
                    }
                    MRI_FLOAT => {
                        let v =
                            rows::read(g, WHAT, mri, i64::from(z), i64::from(y), i64::from(x), ty);
                        div(sub(v.f(), fmin), h.bin_size)
                    }
                    _ => {
                        let v = mri_get_vox_val(g, err, mri, x, y, z, 0, 0)?;
                        div(sub(v, fmin), h.bin_size)
                    }
                };
                let mut bin = nint(g, widen(q));
                if bin < 0 {
                    bin = 0;
                } else if bin >= h.nbins {
                    bin = h.nbins - 1;
                }
                count(g, &mut h, bin, WHAT);
            }
        }
    }
    Ok(h)
}

/// `MRIhistogramVoxel(mri, nbins, histo, x0, y0, z0, wsize, mri_thresh, thresh)`: the histogram of
/// the `wsize`-wide window whose corner is `(wsize - 1) / 2` before the voxel: of
/// `nint(max - min + 1)` bins of the window's range when `nbins` is not above 0 (255 when that is
/// not above 0); the region histogram ([`region_histogram`]) without a threshold volume, else
/// [`mri_histogram_region_with_threshold`] (frame 0); then its empty bins filled
/// (`HISTOsoapBubbleZeros`, 100 times).
#[allow(clippy::too_many_arguments)]
pub fn mri_histogram_voxel(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    nbins: i32,
    histo: Option<&mut Histogram>,
    x0: i32,
    y0: i32,
    z0: i32,
    wsize: i32,
    mri_thresh: Option<&Mri>,
    thresh: f32,
) -> Result<Ret<Histogram>, Fatal> {
    let whalf = wsize.wrapping_sub(1) / 2;
    let region = MriRegion {
        x: x0.wrapping_sub(whalf),
        y: y0.wrapping_sub(whalf),
        z: z0.wrapping_sub(whalf),
        dx: wsize,
        dy: wsize,
        dz: wsize,
    };
    let (_, fmin, fmax) = mri_val_range_region(g, err, mri, &region)?;
    let mut nbins = nbins;
    if nbins <= 0 {
        nbins = span_bins(g, err, fmin, fmax)?;
    }
    if nbins <= 0 {
        nbins = 255;
    }
    let mut fresh = None;
    let h = prepare(g, err, histo, nbins, &mut fresh)?;
    histo_clear_in_place(h);
    histo_init(
        g,
        err,
        Some(&mut *h),
        nbins,
        f64::from(fmin),
        f64::from(fmax),
    )?;
    match mri_thresh {
        None => {
            region_histogram(g, err, mri, nbins, Some(&mut *h), &region)?;
        }
        Some(t) => {
            mri_histogram_region_with_threshold(
                g,
                err,
                mri,
                nbins,
                Some(&mut *h),
                &region,
                t,
                thresh,
                0,
            )?;
        }
    }
    histo_soap_bubble_zeros_in_place(g, h, 100);
    Ok(ret_of(fresh))
}

/// `MRIhistogramRegionWithThreshold(mri, nbins, histo, region, mri_thresh, thresh, frame)`: over
/// the region clipped to the volume, the voxels of `frame` whose threshold value is not below
/// `thresh`: their range (from 1e10 and -1e10), `nint(max - min + 1)` bins when `nbins` is 0, and
/// each added with `HISTOaddSample` between that range; the histogram (new, or the given one
/// reallocated or its bin count set) set over the range (`HISTOinit`) with the samples' counts
/// (`HISTOadd` of the per-thread histograms: one thread's here, FS-503).
#[allow(clippy::too_many_arguments)]
pub fn mri_histogram_region_with_threshold(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    nbins: i32,
    histo: Option<&mut Histogram>,
    region: &MriRegion,
    mri_thresh: &Mri,
    thresh: f32,
    frame: i32,
) -> Result<Ret<Histogram>, Fatal> {
    let (x0, x1, y0, y1, z0, z1) = clip(mri, region);
    let mut fmin: f32 = 1e10;
    let mut fmax: f32 = -fmin;
    for z in z0..z1 {
        for y in y0..y1 {
            for x in x0..x1 {
                if mri_get_vox_val(g, err, mri_thresh, x, y, z, frame, 0)? < thresh {
                    continue;
                }
                let val = mri_get_vox_val(g, err, mri, x, y, z, frame, 0)?;
                if val < fmin {
                    fmin = val;
                }
                if val > fmax {
                    fmax = val;
                }
            }
        }
    }
    let mut nbins = nbins;
    if nbins == 0 {
        nbins = span_bins(g, err, fmin, fmax)?;
    }
    let mut fresh = None;
    let h = prepare(g, err, histo, nbins, &mut fresh)?;
    // the per-thread histograms: allocated and set over the range, the first one filled
    let mut t0 = alloc(g, err, nbins)?;
    histo_clear_in_place(&mut t0);
    histo_init(
        g,
        err,
        Some(&mut t0),
        nbins,
        f64::from(fmin),
        f64::from(fmax),
    )?;
    histo_clear_in_place(h);
    histo_init(
        g,
        err,
        Some(&mut *h),
        nbins,
        f64::from(fmin),
        f64::from(fmax),
    )?;
    for z in z0..z1 {
        for y in y0..y1 {
            for x in x0..x1 {
                if mri_get_vox_val(g, err, mri_thresh, x, y, z, frame, 0)? < thresh {
                    continue;
                }
                let val = mri_get_vox_val(g, err, mri, x, y, z, frame, 0)?;
                histo_add_sample(g, &mut t0, val, fmin, fmax);
            }
        }
    }
    // the other threads' histograms are zeros: adding them changes no count
    histo_add_into_second(g, &t0, h);
    Ok(ret_of(fresh))
}

/// `MRIhistoSegment(mri_src, mri_labeled, wm_low, wm_hi, gray_hi, wsize, sigma)`: the labelled
/// volume (a clone of the source when none is given) relabelled where it holds `MRI_AMBIGUOUS`
/// (128), reading both volumes' rows as bytes whatever their types: the source's region histogram
/// of the `wsize`-wide window starting `wsize / 2` before the voxel ([`region_histogram`], bin
/// count from the window's range), smoothed (`HISTOsmooth`, `sigma`, 4 when negative); its last
/// white-matter peak between `wm_low` and `wm_hi - 7` and the last gray-matter peak between 72 and
/// 10 below it (`HISTOfindLastPeakInRegion`, 11 bins, 15 %), as intensities (`(int)` of the bins'
/// values), the white-matter peak moved to the gray-matter one while that is above `gray_hi`; the
/// valley between them (`HISTOfindValley`, 3 bins) as an intensity, -1 when either peak is
/// missing or it is above `gray_hi`; the voxel stays ambiguous when there is no valley, its value
/// is within 2 of it, or the valley is at or above `gray_hi`, else becomes `MRI_WHITE` (255) at or
/// above the valley and `MRI_NOT_WHITE` (1) below. With `DIAG_SHOW` in `Gdiag`, the counts of
/// voxels processed and labelled on standard error. FS-501, FS-502.
#[allow(clippy::too_many_arguments)]
pub fn mri_histo_segment(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    wm_low: i32,
    wm_hi: i32,
    gray_hi: i32,
    wsize: i32,
    sigma: f32,
) -> Result<Ret<Mri>, Fatal> {
    let sigma = if sigma < 0.0 { SMOOTH_SIGMA } else { sigma };
    let mut fresh = None;
    let (src, lab): (Option<&Mri>, &mut Mri) = match p {
        Pair::New(src) => (
            Some(src),
            fresh.insert(
                mri_clone(g, out, err, src, None)?
                    .into_new()
                    .expect("MRIclone without a destination"),
            ),
        ),
        Pair::Given(src, dst) => (Some(src), dst),
        Pair::Same(m) => (None, m),
    };
    let (width, height, depth) = {
        let s = src.unwrap_or(lab);
        (s.vg.width, s.vg.height, s.vg.depth)
    };
    let a = SegArgs {
        wm_low,
        wm_hi,
        gray_hi,
        wsize,
        whalf: wsize / 2,
        sigma,
    };
    // the voxels on the run's threads where each one's label depends on the source only (relay
    // 61 of track C); `None` (nothing changed) sends the voxels through FreeSurfer's loop
    let threaded = match src {
        Some(s) => segment_threads(g, s, lab, &a),
        None => None,
    };
    let (mut nvox, mut nlabeled) = (0i32, 0i32);
    if let Some(slices) = threaded {
        for z in 0..depth {
            diag::diag_show_pct_done(g, err, z as f32 / (depth - 1) as f32, 5);
        }
        for (z, sl) in slices.into_iter().enumerate() {
            g.notices.extend(sl.notices);
            nvox += sl.nvox;
            nlabeled += sl.nlabeled;
            for (&i, &v) in sl.at.iter().zip(&sl.labels) {
                let (y, x) = (i64::from(i / width as u32), i64::from(i % width as u32));
                rows::write(
                    g,
                    HISTO_SEG,
                    lab,
                    z as i64,
                    y,
                    x,
                    MRI_UCHAR,
                    Num::I(i64::from(v)),
                );
            }
        }
    } else {
        let mut histo: Option<Histogram> = None;
        let mut hsmooth: Option<Histogram> = None;
        for z in 0..depth {
            diag::diag_show_pct_done(g, err, z as f32 / (depth - 1) as f32, 5);
            for y in 0..height {
                let (zl, yl) = (i64::from(z), i64::from(y));
                rows::touch(g, HISTO_SEG, lab, zl, yl);
                rows::touch(g, HISTO_SEG, src.unwrap_or(lab), zl, yl);
                for x in 0..width {
                    let xl = i64::from(x);
                    let label = byte(rows::read(g, HISTO_SEG, lab, zl, yl, xl, MRI_UCHAR));
                    let s = src.unwrap_or(lab);
                    let in_val = byte(rows::read(g, HISTO_SEG, s, zl, yl, xl, MRI_UCHAR));
                    if label != MRI_AMBIGUOUS {
                        continue;
                    }
                    nvox += 1;
                    let new = match segment_voxel(
                        g,
                        err,
                        s,
                        in_val,
                        [x, y, z],
                        &a,
                        &mut histo,
                        &mut hsmooth,
                    )? {
                        Some(new) => new,
                        None => return Ok(Ret::Null),
                    };
                    if new != MRI_AMBIGUOUS {
                        nlabeled += 1;
                    }
                    rows::write(g, HISTO_SEG, lab, zl, yl, xl, MRI_UCHAR, Num::I(new));
                }
            }
        }
    }
    if g.gdiag & DIAG_SHOW != 0 {
        let n = width.wrapping_mul(height).wrapping_mul(depth) as f32;
        for (k, what) in [(nvox, "processed"), (nlabeled, "labeled")] {
            let pct = div(mul(100.0, k as f32), n);
            let _ = writeln!(
                err,
                "              {k:8} voxels {what} ({}%)",
                cstd::fmt_f(f64::from(pct), 2, 2)
            );
        }
    }
    Ok(match fresh {
        Some(m) => Ret::New(m),
        None => Ret::Given,
    })
}

/// `MRIhistoSegment`'s name in messages and notices.
const HISTO_SEG: &str = "MRIhistoSegment";

/// `MRIhistoSegment`'s parameters (`wsize / 2` as `whalf`; `sigma` already 4 when negative).
struct SegArgs {
    wm_low: i32,
    wm_hi: i32,
    gray_hi: i32,
    wsize: i32,
    whalf: i32,
    sigma: f32,
}

/// The new label of an ambiguous voxel at `[x, y, z]` of value `in_val` (the source's byte):
/// [`mri_histo_segment`]'s steps from the region histogram on, with the histograms FreeSurfer
/// keeps from voxel to voxel; `None` where FreeSurfer would crash or never end (FS-501, FS-502:
/// the error printed, the segmentation returns `NULL`).
#[allow(clippy::too_many_arguments)]
fn segment_voxel(
    g: &mut Globals,
    err: &mut dyn Write,
    s: &Mri,
    in_val: i64,
    [x, y, z]: [i32; 3],
    a: &SegArgs,
    histo: &mut Option<Histogram>,
    hsmooth: &mut Option<Histogram>,
) -> Result<Option<i64>, Fatal> {
    const WHAT: &str = HISTO_SEG;
    let region = MriRegion {
        x: x.wrapping_sub(a.whalf),
        y: y.wrapping_sub(a.whalf),
        z: z.wrapping_sub(a.whalf),
        dx: a.wsize,
        dy: a.wsize,
        dz: a.wsize,
    };
    match region_histogram(g, err, s, 0, histo.as_mut(), &region)? {
        Ret::New(h) => *histo = Some(h),
        Ret::Given => {}
        Ret::Null => *histo = None,
    }
    let Some(hh) = histo.as_ref() else {
        g.notices.add(
            &FS_501,
            "a missing region histogram smoothed (FreeSurfer crashes)",
        );
        log::error_exit(
            g,
            err,
            ERROR_UNSUPPORTED,
            &format!("{WHAT}: no region histogram to smooth (FreeSurfer crashes here)\n"),
        )?;
        return Ok(None);
    };
    if let Ret::New(h) = histo_smooth(g, hh, hsmooth.as_mut(), a.sigma) {
        *hsmooth = Some(h);
    }
    let hs = hsmooth.as_ref().expect("a smoothed histogram");
    let peak_value = |g: &mut Globals, b: i32| -> i32 {
        let v = usize::try_from(b)
            .ok()
            .and_then(|i| hs.bins.get(i))
            .copied()
            .unwrap_or(0.0);
        int_of(g, WHAT, f64::from(v))
    };
    let (wm_low, wm_hi, gray_hi) = (a.wm_low, a.wm_hi, a.gray_hi);
    let mut wm_peak = histo_find_last_peak_in_region(
        hs,
        PEAK_SEPARATION,
        MIN_VOXELS_PCT,
        wm_low,
        wm_hi.wrapping_sub(PEAK_SEPARATION / 2 + 2),
    );
    if wm_peak >= 0 {
        wm_peak = peak_value(g, wm_peak);
    }
    let gray_lo = GRAY_LOW + PEAK_SEPARATION / 2 + 2;
    let mut gray_peak = histo_find_last_peak_in_region(
        hs,
        PEAK_SEPARATION,
        MIN_VOXELS_PCT,
        gray_lo,
        wm_peak.wrapping_sub(PEAK_SEPARATION - 1),
    );
    if gray_peak >= 0 {
        gray_peak = peak_value(g, gray_peak);
    }
    if gray_peak >= 0 && wm_peak >= 0 {
        let mut seen = HashSet::new();
        while gray_peak > gray_hi {
            // white matter is bimodal
            wm_peak = gray_peak;
            if !seen.insert(wm_peak) {
                g.notices.add(
                    &FS_502,
                    "the gray-matter peak search came back to a peak it had found (FreeSurfer never ends)",
                );
                log::error_exit(
                    g,
                    err,
                    ERROR_BADPARM,
                    &format!(
                        "{WHAT}: the gray-matter peak {gray_peak} stays above {gray_hi} (FreeSurfer never ends here)\n"
                    ),
                )?;
                return Ok(None);
            }
            gray_peak = histo_find_last_peak_in_region(
                hs,
                PEAK_SEPARATION,
                MIN_VOXELS_PCT,
                gray_lo,
                wm_peak.wrapping_sub(PEAK_SEPARATION - 1),
            );
            if gray_peak >= 0 {
                gray_peak = peak_value(g, gray_peak);
            }
        }
    }
    let mut valley = if wm_peak < 0 || gray_peak < 0 {
        -1
    } else {
        histo_find_valley(
            g,
            hs,
            VALLEY_WIDTH,
            gray_peak.wrapping_add(VALLEY_WIDTH - 1),
            wm_peak.wrapping_sub(VALLEY_WIDTH - 1),
        )
    };
    if valley >= 0 {
        valley = peak_value(g, valley);
    }
    if valley > gray_hi {
        valley = -1;
    }
    let iv = in_val as i32;
    Ok(Some(
        if valley < 0 || (iv - valley).abs() <= 2 || valley >= gray_hi {
            MRI_AMBIGUOUS
        } else if iv >= valley {
            MRI_WHITE
        } else {
            MRI_NOT_WHITE
        },
    ))
}

/// One slice of [`segment_threads`]: the ambiguous voxels' places in the slice (`x + y width`)
/// and new labels, the notices the slice added in order, and its counts of voxels processed and
/// labelled.
struct SegSlice {
    at: Vec<u32>,
    labels: Vec<u8>,
    notices: Vec<Notice>,
    nvox: i32,
    nlabeled: i32,
}

/// [`mri_histo_segment`]'s voxels on the run's threads (relay 61 of track C), slice by slice in
/// increasing order on each thread, each thread with a copy of the program's state and its own
/// histograms; `None`, with nothing changed, unless the result is the voxel loop's in every bit:
///
/// - a source of bytes apart from the labelled volume (`MRIhistoSegment(src, src, ...)` reads the
///   labels it writes: one thread), of the labelled volume's extent with voxels in both (no row
///   read or written outside them, so no notice comes from the labels' reads or writes);
/// - a voxel's label then depends on the source and its own label only, but for the histogram
///   FreeSurfer keeps from voxel to voxel: of its state only the allocated size can show (a
///   window of one value, one bin: its bin size is infinite when more than one bin was ever
///   allocated, NaN when not). A thread that meets such a window before its histogram held two
///   bins cannot know the loop's state there: `None`;
/// - nothing written to the error stream, no error, and no state changed but notices: a thread's
///   notices are kept per slice and added in the slices' order (one notice per defect, the first
///   detail: the loop's own order, because each thread takes its slices in increasing order).
fn segment_threads(g: &Globals, s: &Mri, lab: &Mri, a: &SegArgs) -> Option<Vec<SegSlice>> {
    let (width, height, depth) = (s.vg.width, s.vg.height, s.vg.depth);
    let threads = g.threads.min(usize::try_from(depth).ok()?);
    if threads < 2
        || s.mtype != MRI_UCHAR
        || (lab.vg.width, lab.vg.height, lab.vg.depth) != (width, height, depth)
        || s.chunk.is_none()
        || lab.chunk.is_none()
        || s.nframes < 1
        || lab.nframes < 1
        || width < 1
        || height < 1
    {
        return None;
    }
    let state = format!("{g:?}");
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let notices = g.notices.clone();
    let work = |mut gw: Globals| -> Option<Vec<(usize, SegSlice)>> {
        let mut sink: Vec<u8> = Vec::new();
        let (mut histo, mut hsmooth): (Option<Histogram>, Option<Histogram>) = (None, None);
        let mut done = Vec::new();
        loop {
            let z = next.fetch_add(1, Ordering::Relaxed);
            if z >= depth as usize || stop.load(Ordering::Relaxed) {
                break;
            }
            let known = gw.notices.as_slice().len();
            let mut sl = SegSlice {
                at: Vec::new(),
                labels: Vec::new(),
                notices: Vec::new(),
                nvox: 0,
                nlabeled: 0,
            };
            let zl = z as i64;
            for y in 0..height {
                let yl = i64::from(y);
                rows::touch(&mut gw, HISTO_SEG, lab, zl, yl);
                rows::touch(&mut gw, HISTO_SEG, s, zl, yl);
                for x in 0..width {
                    let xl = i64::from(x);
                    let label = byte(rows::read(&mut gw, HISTO_SEG, lab, zl, yl, xl, MRI_UCHAR));
                    let in_val = byte(rows::read(&mut gw, HISTO_SEG, s, zl, yl, xl, MRI_UCHAR));
                    if label != MRI_AMBIGUOUS {
                        continue;
                    }
                    sl.nvox += 1;
                    let wide = histo.as_ref().is_some_and(|h| h.max_bins >= 2);
                    let new = segment_voxel(
                        &mut gw,
                        &mut sink,
                        s,
                        in_val,
                        [x, y, z as i32],
                        a,
                        &mut histo,
                        &mut hsmooth,
                    );
                    let one_bin = histo.as_ref().is_some_and(|h| h.nbins == 1);
                    let Ok(Some(new)) = new else {
                        stop.store(true, Ordering::Relaxed);
                        return None;
                    };
                    if (one_bin && !wide) || !sink.is_empty() {
                        stop.store(true, Ordering::Relaxed);
                        return None;
                    }
                    if new != MRI_AMBIGUOUS {
                        sl.nlabeled += 1;
                    }
                    sl.at.push(y as u32 * width as u32 + x as u32);
                    sl.labels.push(new as u8);
                }
            }
            sl.notices = gw.notices.as_slice()[known..].to_vec();
            done.push((z, sl));
        }
        // no state changed but notices
        gw.notices = notices.clone();
        (format!("{gw:?}") == state).then_some(done)
    };
    let parts: Vec<Option<Vec<(usize, SegSlice)>>> = std::thread::scope(|sc| {
        let work = &work;
        let hs: Vec<_> = (0..threads)
            .map(|_| {
                let gw = g.clone();
                sc.spawn(move || work(gw))
            })
            .collect();
        hs.into_iter()
            .map(|h| h.join().expect("a segmentation thread"))
            .collect()
    });
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    let mut slices: Vec<Option<SegSlice>> = (0..depth).map(|_| None).collect();
    for part in parts {
        for (z, sl) in part? {
            slices[z] = Some(sl);
        }
    }
    slices.into_iter().collect()
}

/// A byte read through a `BUFTYPE` pointer.
fn byte(v: Num) -> i64 {
    match v {
        Num::I(v) => v,
        Num::F(_) => unreachable!("a byte"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::mri::{
        MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, mri_alloc_sequence,
    };

    /// `MRIhistogram` straight on the buffer gives the loops' counts, notices and messages
    /// ([`histogram_voxels`]): volumes of bytes, shorts, unsigned shorts, ints (beyond 2^24) and
    /// `float`s (NaNs of several payloads, a signalling one, built from their bits, infinities,
    /// values far outside the histogram), one and two frames, bin counts from the range and given
    /// (bins past the histogram: FS-498; `nint` of an infinity: FS-12), both modes (relay 60).
    #[test]
    fn the_buffer_histogram_gives_the_loops_counts() {
        let floats = [
            f32::from_bits(0x7fc0_0123),
            f32::from_bits(0xffc0_0042),
            f32::from_bits(0x7f80_0001),
            f32::INFINITY,
            f32::NEG_INFINITY,
            3.0e9,
            -0.0,
        ];
        let mut seed = 0x415_7000u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 11
        };
        let mut cases = 0;
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for ty in [MRI_UCHAR, MRI_SHORT, MRI_USHRT, MRI_INT, MRI_FLOAT] {
                for (nf, specials) in [(1, false), (2, false), (1, true), (2, true)] {
                    for nbins in [0, 7, 300] {
                        let mut g = Globals::new(mode);
                        let (mut o, mut e) = (Vec::new(), Vec::new());
                        let mut m =
                            mri_alloc_sequence(&mut g, &mut o, &mut e, 9, 7, 5, ty, nf).unwrap();
                        let c = m.chunk.as_mut().unwrap();
                        match ty {
                            MRI_FLOAT => {
                                for v in c.as_chunks_mut::<4>().0 {
                                    let r = next();
                                    let x = if specials && r % 9 == 0 {
                                        floats[(r / 9 % floats.len() as u64) as usize]
                                    } else {
                                        ((r >> 8) % 40_000) as f32 / 16.0 - 300.0
                                    };
                                    *v = x.to_le_bytes();
                                }
                            }
                            MRI_INT => {
                                for v in c.as_chunks_mut::<4>().0 {
                                    let r = next();
                                    let x = if specials && r % 9 == 0 {
                                        (r >> 8) as i32
                                    } else {
                                        (r % 3000) as i32 - 500
                                    };
                                    *v = x.to_le_bytes();
                                }
                            }
                            MRI_UCHAR => {
                                for b in c.iter_mut() {
                                    *b = (next() >> 30) as u8;
                                }
                            }
                            _ => {
                                for v in c.as_chunks_mut::<2>().0 {
                                    let r = next();
                                    let x = if specials { r >> 30 } else { r % 4000 };
                                    *v = (x as u16).to_le_bytes();
                                }
                            }
                        }
                        cases += 1;
                        let mut g1 = Globals::new(mode);
                        let mut e1 = Vec::new();
                        let h1 = mri_histogram(&mut g1, &mut e1, &m, nbins);
                        // the general loops, after mri_histogram's own set-up
                        let mut g2 = Globals::new(mode);
                        let mut e2 = Vec::new();
                        let general = |g2: &mut Globals, e2: &mut Vec<u8>| {
                            let (_, fmin, mut fmax) = mri_val_range(g2, e2, &m)?;
                            let nb = if nbins == 0 {
                                span_bins(g2, e2, fmin, fmax)?
                            } else {
                                nbins
                            };
                            if fmin == fmax {
                                fmax = 255.0;
                            }
                            let mut h2 = alloc(g2, e2, nb)?;
                            histo_init(
                                g2,
                                e2,
                                Some(&mut h2),
                                nb,
                                f64::from(fmin),
                                f64::from(fmax),
                            )?;
                            histogram_voxels(g2, e2, &m, fmin, &mut h2)?;
                            Ok::<Histogram, Fatal>(h2)
                        };
                        let h2 = general(&mut g2, &mut e2);
                        let bits = |h: &Result<Histogram, Fatal>| {
                            h.as_ref()
                                .ok()
                                .map(|h| h.counts.iter().map(|v| v.to_bits()).collect::<Vec<_>>())
                        };
                        assert_eq!(
                            (bits(&h1), e1, g1.notices.as_slice().to_vec()),
                            (bits(&h2), e2, g2.notices.as_slice().to_vec()),
                            "type {ty}, {nf} frames, specials {specials}, {nbins} bins"
                        );
                    }
                }
            }
        }
        assert_eq!(cases, 120);
    }

    /// A seeded generator of the tests below.
    fn lcg(seed: u64) -> impl FnMut() -> u64 {
        let mut seed = seed;
        move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 11
        }
    }

    /// The byte window's counts ([`byte_counts`], [`tally_byte_counts`]) give the voxel loop's
    /// histogram: each region histogram of a volume of bytes against the voxel loop's (and, where
    /// nothing is noted, against the same values stored as shorts), over windows inside, across and outside the volume (empty),
    /// bin counts from the range and given, histograms new and given (larger and smaller), volumes
    /// of one value, of a few and of all 256, both modes (relay 61).
    #[test]
    fn the_byte_window_histogram_gives_the_loops_counts() {
        let mut next = lcg(0x6172_6531);
        let (mut cases, mut fast) = (0, 0);
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for spread in [1u64, 3, 40, 256] {
                let mut g = Globals::new(mode);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let mut b =
                    mri_alloc_sequence(&mut g, &mut o, &mut e, 11, 9, 7, MRI_UCHAR, 1).unwrap();
                let mut sh =
                    mri_alloc_sequence(&mut g, &mut o, &mut e, 11, 9, 7, MRI_SHORT, 1).unwrap();
                let base = next() % 200;
                let vals: Vec<u8> = (0..11 * 9 * 7)
                    .map(|_| ((base + next() % spread) % 256) as u8)
                    .collect();
                b.chunk.as_mut().unwrap()[..vals.len()].copy_from_slice(&vals);
                for (d, &v) in sh
                    .chunk
                    .as_mut()
                    .unwrap()
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(&vals)
                {
                    *d = i16::from(v).to_le_bytes();
                }
                let mut kept: [Option<Histogram>; 3] = [None, None, None];
                for k in 0..60 {
                    let r = |n: &mut dyn FnMut() -> u64, lo: i64, span: u64| {
                        (lo + (n() % span) as i64) as i32
                    };
                    let region = MriRegion {
                        x: r(&mut next, -8, 22),
                        y: r(&mut next, -8, 20),
                        z: r(&mut next, -8, 18),
                        dx: r(&mut next, 0, 14),
                        dy: r(&mut next, 0, 14),
                        dz: r(&mut next, 0, 14),
                    };
                    let nbins = [0, 0, 5, 300][k % 4];
                    let given = k % 3 != 0;
                    let mut run = |m: &Mri, slot: usize| {
                        let mut g = Globals::new(mode);
                        let mut e = Vec::new();
                        let h = if given { kept[slot].as_mut() } else { None };
                        let r = if slot == 0 {
                            region_histogram(&mut g, &mut e, m, nbins, h, &region)
                        } else {
                            region_histogram_from(&mut g, &mut e, m, nbins, h, &region, None)
                        };
                        let r = match r {
                            Ok(Ret::New(h)) => Some(h),
                            Ok(Ret::Given) => kept[slot].clone(),
                            _ => None,
                        };
                        if given && r.is_some() {
                            kept[slot].clone_from(&r);
                        }
                        let bits = r.map(|h| {
                            let n = h.nbins.max(0) as usize;
                            (
                                h.nbins,
                                h.bin_size.to_bits(),
                                h.counts[..n]
                                    .iter()
                                    .map(|v| v.to_bits())
                                    .collect::<Vec<_>>(),
                                h.bins[..n].iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                            )
                        });
                        (bits, e, g.notices.as_slice().to_vec())
                    };
                    let one = run(&b, 0);
                    let other = run(&b, 1);
                    // the shorts' loop where no bin falls below the histogram (a NaN bin size)
                    let shorts = run(&sh, 2);
                    if one.2.is_empty() && shorts.2.is_empty() {
                        assert_eq!(one, shorts, "{mode:?}, spread {spread}, case {k}: shorts");
                    }
                    assert_eq!(
                        one, other,
                        "{mode:?}, spread {spread}, case {k}: {region:?}"
                    );
                    cases += 1;
                    fast += usize::from(byte_counts(&b, &region).is_some());
                }
            }
        }
        assert_eq!(cases, 480);
        assert!(fast > 120, "{fast} windows through the counts");
    }

    /// `MRIhistoSegment` on 2, 3, 5 and 8 threads gives one thread's labels, messages, notices and
    /// counts (DIAG_SHOW's lines and the heartbeat included): bimodal sources with flat patches (a
    /// window of one value: the thread's histogram state unknown, so the voxel loop runs), labels
    /// with ambiguous voxels, new and given label volumes and the source relabelled in place, both
    /// modes (relay 61).
    #[test]
    fn the_threaded_histo_segment_gives_one_threads_labels() {
        let mut next = lcg(0x6873_6567);
        let (w, h, d) = (13, 11, 9);
        let (mut cases, mut threaded, mut changed) = (0, 0, 0);
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for flat in [0u64, 1, 2] {
                for pair in 0..3 {
                    for wsize in [5, 7] {
                        let mut g0 = Globals::new(mode);
                        let (mut o, mut e) = (Vec::new(), Vec::new());
                        let mut src =
                            mri_alloc_sequence(&mut g0, &mut o, &mut e, w, h, d, MRI_UCHAR, 1)
                                .unwrap();
                        let mut lab =
                            mri_alloc_sequence(&mut g0, &mut o, &mut e, w, h, d, MRI_UCHAR, 1)
                                .unwrap();
                        for (i, v) in src.chunk.as_mut().unwrap().iter_mut().enumerate() {
                            let z = i / (w * h) as usize;
                            *v = if flat == 1 && z < 3 || flat == 2 && z >= 6 {
                                100
                            } else if next().is_multiple_of(2) {
                                (80 + next() % 12) as u8
                            } else {
                                (108 + next() % 10) as u8
                            };
                        }
                        for v in lab.chunk.as_mut().unwrap().iter_mut() {
                            *v = [128u8, 128, 128, 1, 255, 0][(next() % 6) as usize];
                        }
                        if pair == 2 {
                            // the source relabelled in place: its ambiguous voxels are 128s
                            let mut c = src.chunk.clone();
                            for v in c.as_mut().unwrap().iter_mut() {
                                if next().is_multiple_of(3) {
                                    *v = 128;
                                }
                            }
                            lab.chunk = c;
                        }
                        let run = |threads: usize| {
                            let mut g = Globals::new(mode);
                            g.threads = threads;
                            g.gdiag = DIAG_SHOW | diag::DIAG_HEARTBEAT;
                            let (mut o, mut e) = (Vec::new(), Vec::new());
                            let mut g1 = Globals::new(mode);
                            let mut l =
                                mri_alloc_sequence(&mut g1, &mut o, &mut e, w, h, d, MRI_UCHAR, 1)
                                    .unwrap();
                            l.chunk = lab.chunk.clone();
                            let (mut o, mut e) = (Vec::new(), Vec::new());
                            let p = match pair {
                                0 => Pair::New(&src),
                                1 => Pair::Given(&src, &mut l),
                                _ => Pair::Same(&mut l),
                            };
                            let r = mri_histo_segment(
                                &mut g, &mut o, &mut e, p, 90, 125, 100, wsize, 3.0,
                            );
                            let vox = match r {
                                Ok(Ret::New(m)) => m.chunk,
                                Ok(Ret::Given) => l.chunk,
                                _ => None,
                            };
                            (vox, o, e, g.notices.as_slice().to_vec())
                        };
                        let one = run(1);
                        if one.0.as_ref() != lab.chunk.as_ref() && pair != 0 {
                            changed += 1;
                        }
                        for t in [2, 3, 5, 8] {
                            assert_eq!(
                                one,
                                run(t),
                                "{mode:?}, flat {flat}, pair {pair}, wsize {wsize}, {t} threads"
                            );
                            cases += 1;
                        }
                        if pair == 1 {
                            let mut g = Globals::new(mode);
                            g.threads = 4;
                            let a = SegArgs {
                                wm_low: 90,
                                wm_hi: 125,
                                gray_hi: 100,
                                wsize,
                                whalf: wsize / 2,
                                sigma: 3.0,
                            };
                            threaded += usize::from(segment_threads(&g, &src, &lab, &a).is_some());
                        }
                    }
                }
            }
        }
        assert_eq!(cases, 144);
        assert!(threaded >= 4, "{threaded} calls on threads");
        assert!(changed >= 8, "{changed} calls relabelled");
    }
}
