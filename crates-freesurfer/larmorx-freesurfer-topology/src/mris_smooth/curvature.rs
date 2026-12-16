// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_smooth`'s own functions on curvatures (`mris_smooth/mris_smooth.cpp` 518-912), for its
//! `-gt` path ([`find_curvature_threshold`]) and its `-g` path
//! ([`histo_threshold_gaussian_curvature_to_marked`], [`threshold_gaussian_curvature_to_marked`],
//! [`count_big_curvatures`]). `MRISthresholdPrincipalCurvatures` is not translated: its only call
//! is in code the program never compiles (`#if 0`).

use std::io::Write;

use larmorx_core::defects::FS_1136;
use larmorx_freesurfer_core::cstd::{double_to_int_x86, fmt_f};
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    histo_add_sample, histo_alloc, histo_find_bin_with_count, histo_init, histo_make_cdf,
};
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse::{add64, div, div64, mul, mul64, sqrt64, sub64};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props::compute_vertex_spacing_stats;
use larmorx_freesurfer_surf::views::CURRENT_VERTICES;

/// `NBINS`: the histograms' bins.
const NBINS: i32 = 1000;
/// `EDOM` (Linux): glibc's `sqrt` of a number below 0.
const EDOM: i32 = 33;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// A vertex's neighbours in use (`v[0 .. vtotal]`).
fn total_nbrs(mris: &Mris, vno: usize) -> Vec<usize> {
    let vt = mris.topology(vno);
    let n = usize::try_from(vt.vtotal).unwrap_or(0);
    if n == 0 {
        return Vec::new();
    }
    vt.v.as_deref().expect("VERTEX_TOPOLOGY::v is NULL")[..n]
        .iter()
        .map(|&x| usize::try_from(x).expect("a neighbour outside the surface"))
        .collect()
}

/// `fabs(v->K)` as the program reads it: the `float` magnitude, as a double.
fn abs_k(k: f32) -> f64 {
    f64::from(k.abs())
}

/// `MRISfindCurvatureThreshold(mris, pct)`: over the unripped vertices, the smallest and largest
/// `|K|` (each taken as at most 100) make a histogram of 1,000 bins (`HISTOinit`); each `|K|` (not
/// limited) added (`HISTOaddSample(h, |K|, 0, 0)`); of its cumulative histogram (`HISTOmakeCDF`)
/// the value of the first bin whose count is nearest `pct` (`HISTOfindBinWithCount`).
pub fn find_curvature_threshold(
    g: &mut Globals,
    err: &mut dyn Write,
    mris: &Mris,
    pct: f64,
) -> Result<f64, Fatal> {
    let (mut min_curv, mut max_curv) = (1e10f64, -1e10f64);
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let mut k = abs_k(v.K);
        if k > 100.0 {
            k = 100.0;
        }
        if k < min_curv {
            min_curv = k;
        }
        if k > max_curv {
            max_curv = k;
        }
    }
    let mut h = histo_alloc(g, err, NBINS)?;
    let _ = histo_init(g, err, Some(&mut h), NBINS, min_curv, max_curv)?;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        histo_add_sample(g, &mut h, abs_k(v.K) as f32, 0.0, 0.0);
    }
    let hcdf = match histo_make_cdf(g, err, &h, None)? {
        Ret::New(c) => c,
        _ => unreachable!("HISTOmakeCDF without an output makes a new histogram"),
    };
    let bin = histo_find_bin_with_count(g, &hcdf, pct as f32);
    Ok(f64::from(hcdf.bins[bin as usize]))
}

/// The bin of `|K|` as the program computes it: `(int)((float)(|K| - min) / (float)bin_size)`
/// (x86-64's conversion: `INT_MIN` out of range or NaN).
fn bin_of(k: f64, min_curv: f64, bin_size: f64) -> (i32, f32) {
    let q = div(sub64(k, min_curv) as f32, bin_size as f32);
    (double_to_int_x86(f64::from(q)), q)
}

/// `MRIShistoThresholdGaussianCurvatureToMarked(mris, pct)`: the vertex spacing statistics first
/// (`MRIScomputeVertexSpacingStats`, which computes the metric properties; its answer unused).
/// Each unripped vertex's `d` set to the mean of its `vtotal` distances (in `float`); `dmean` their
/// mean (in double). Over the unripped vertices whose `d` is at least `0.01 dmean` (the others
/// skipped), the smallest and largest `|K|` (the largest taken as at most 1000) make a histogram
/// of 1,000 bins (`HISTOinit`), each such vertex counted in bin `(int)((float)(|K| - min) /
/// (float)bin_size)` (the last bin when outside). Walking the bins but the last, the first whose
/// running total over `nvertices - skipped` (ripped vertices counted) reaches `pct` sets the
/// threshold one bin above it; none: 0 returned, nothing marked. With `DIAG_SHOW` and verbose,
/// `mode at <bin of the largest count>, max <largest>` (`%2.2f`) on standard output. Every
/// unripped vertex whose bin reaches the threshold marked 1 (the skipped ones too); then each
/// unmarked neighbour (`vtotal`) of a vertex marked 1 marked 2. Returns `NO_ERROR`.
///
/// FS-1136 (corrected by default, rule A): a vertex whose `|K|` lies 2^31 bins or more above the
/// smallest gets the bin `INT_MIN` from x86-64's conversion and is never marked; larmorx marks it
/// (its bin past every threshold), with a notice; `reproduce` leaves it unmarked.
pub fn histo_threshold_gaussian_curvature_to_marked(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    pct: f64,
) -> Result<i32, Fatal> {
    let _ = compute_vertex_spacing_stats(g, sg, io, mris, CURRENT_VERTICES)?;
    let (mut min_curv, mut max_curv) = (1e8f64, -1e8f64);
    let nv = nverts(mris);
    let mut dmean = 0.0f64;
    let mut num = 0i32;
    for vno in 0..nv {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let vtotal = mris.topology(vno).vtotal;
        let v = mris.vertex_mut(vno);
        v.d = 0.0;
        if vtotal > 0 {
            let d = v.dist.as_deref().expect("VERTEX::dist is NULL");
            for &x in &d[..vtotal as usize] {
                v.d = larmorx_freesurfer_core::sse::add(v.d, x);
            }
        }
        v.d = div(v.d, f32::from(vtotal));
        dmean = add64(dmean, f64::from(v.d));
        num += 1;
    }
    dmean = div64(dmean, f64::from(num));
    let low = mul64(0.01, dmean);
    let (mut mean, mut std) = (0.0f64, 0.0f64);
    let mut skipped = 0i32;
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        if f64::from(v.d) < low {
            skipped += 1;
            continue;
        }
        let k = abs_k(v.K);
        if k < min_curv {
            min_curv = k;
        }
        if k > max_curv {
            max_curv = k;
        }
        mean = add64(mean, k);
        std = add64(std, mul64(k, k));
    }
    let nvertices = mris.nvertices.wrapping_sub(skipped);
    // MIN(max_curv, 1000): 1000 unless max_curv is below it
    if !matches!(
        max_curv.partial_cmp(&1000.0),
        Some(std::cmp::Ordering::Less)
    ) {
        max_curv = 1000.0;
    }
    // the mean and deviation are computed and never used (glibc's sqrt sets EDOM below 0)
    let fnv = f64::from(nvertices as f32);
    mean = div64(mean, fnv);
    let var = sub64(div64(std, fnv), mul64(mean, mean));
    if var < 0.0 {
        g.errno = EDOM;
    }
    let _ = sqrt64(var);
    let mut h = histo_alloc(g, io.err, NBINS)?;
    let _ = histo_init(g, io.err, Some(&mut h), NBINS, min_curv, max_curv)?;
    let bin_size = f64::from(h.bin_size);
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || f64::from(v.d) < low {
            continue;
        }
        let (mut b, _) = bin_of(abs_k(v.K), min_curv, bin_size);
        if !(0..=NBINS - 1).contains(&b) {
            b = NBINS - 1;
        }
        h.counts[b as usize] += 1.0;
    }
    let (mut mode_peak, mut mode) = (0.0f64, 0.0f64);
    let mut total = 0.0f64;
    let mut bin_thresh = 0;
    for b in 0..(NBINS - 1) as usize {
        let c = h.counts[b];
        if f64::from(c) > mode_peak {
            mode_peak = f64::from(c);
            mode = f64::from(h.bins[b]);
        }
        total = add64(total, f64::from(c));
        if div64(total, f64::from(nvertices)) >= pct {
            bin_thresh = b as i32 + 1;
            break;
        }
    }
    if bin_thresh == 0 {
        return Ok(0);
    }
    if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        let _ = writeln!(
            io.out,
            "mode at {}, max {}",
            fmt_f(mode, 2, 2),
            fmt_f(max_curv, 2, 2)
        );
    }
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let (b, q) = bin_of(abs_k(v.K), min_curv, bin_size);
        let mut marked = b >= bin_thresh;
        if b == i32::MIN && f64::from(q) >= 2147483648.0 {
            g.notices.add(
                &FS_1136,
                format!("vertex {vno}: its Gaussian curvature lies 2^31 bins or more above the smallest: marked for smoothing (FreeSurfer's bin number wraps to INT_MIN and leaves it unmarked)"),
            );
            marked = !g.notices.reproduce();
        }
        if marked {
            mris.vertex_mut(vno).marked = 1;
        }
    }
    mark_neighbours_of_marked(mris);
    Ok(NO_ERROR)
}

/// Each unmarked neighbour (`vtotal`) of an unripped vertex marked 1 marked 2, in vertex order.
fn mark_neighbours_of_marked(mris: &mut Mris) {
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.marked != 1 {
            continue;
        }
        for vn in total_nbrs(mris, vno) {
            let w = mris.vertex_mut(vn);
            if w.marked == 0 {
                w.marked = 2;
            }
        }
    }
}

/// `MRISthresholdGaussianCurvatureToMarked(mris, low_thresh, hi_thresh)`: each unripped vertex
/// not marked 2, in vertex order, with `K = |k1 k2|` (the product in `float`): below `low_thresh`
/// unmarked, with its neighbours (`vtotal`) marked 2 unmarked too; above `hi_thresh` marked 1.
/// Then each unmarked neighbour of a vertex marked 1 marked 2. Returns `NO_ERROR`.
pub fn threshold_gaussian_curvature_to_marked(
    mris: &mut Mris,
    low_thresh: f64,
    hi_thresh: f64,
) -> i32 {
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.marked == 2 {
            continue;
        }
        let k = f64::from(mul(v.k1, v.k2).abs());
        if k < low_thresh {
            mris.vertex_mut(vno).marked = 0;
            for vn in total_nbrs(mris, vno) {
                let w = mris.vertex_mut(vn);
                if w.marked == 2 {
                    w.marked = 0;
                }
            }
        } else if k > hi_thresh {
            mris.vertex_mut(vno).marked = 1;
        }
    }
    mark_neighbours_of_marked(mris);
    NO_ERROR
}

/// `count_big_curvatures(mris, thresh)`: the vertices (ripped ones too) whose `|k1|` and `|k2|`
/// both exceed `thresh`.
pub fn count_big_curvatures(mris: &Mris, thresh: f64) -> i32 {
    (0..nverts(mris))
        .filter(|&vno| {
            let v = mris.vertex(vno);
            f64::from(v.k1.abs()) > thresh && f64::from(v.k2.abs()) > thresh
        })
        .count() as i32
}
