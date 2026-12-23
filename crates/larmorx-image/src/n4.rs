// SPDX-License-Identifier: Apache-2.0
//! ITK's `N4BiasFieldCorrectionImageFilter` (ITK v5.4.5,
//! `Modules/Filtering/BiasCorrection/include/itkN4BiasFieldCorrectionImageFilter.hxx`):
//! Tustison et al.'s N4 (*N4ITK: Improved N3 Bias Correction*, IEEE TMI 29(6), 2010).
//!
//! The filter works on the log of the image. At each iteration it
//! 1. **sharpens** the histogram of the current log image: a triangular Parzen histogram of
//!    `bins` bins, Wiener deconvolution of a Gaussian of `fwhm` (in log intensity) with
//!    vnl's FFT ([`crate::vnl_fft`]), and the conditional expectation `E(u|v)` mapped back
//!    to the voxels;
//! 2. **fits** a B-spline to the residual (log image − sharpened image) at the voxels it uses
//!    ([`crate::bspline::fit`], weighted by the confidence image), and adds the control points
//!    to the total log bias field;
//! 3. evaluates the total log bias field on the image grid and measures convergence: the
//!    coefficient of variation of `exp(old field − new field)` over the voxels it uses.
//!
//! Each fitting level runs until its iteration count or until the convergence value is not
//! above the threshold; then the control-point lattice is refined to twice its resolution
//! (except after the last level). The result is the lattice of the log bias field; ANTs
//! evaluates it at full resolution ([`crate::bspline::evaluate`]).
//!
//! **Voxels used:** those where the mask is not 0 (`UseMaskLabel` off, as ANTs runs it; NaN
//! counts as not 0) and the confidence is above 0. Only those are log-transformed, and only
//! where the value is above 0; the others keep their value.
//!
//! **Precision** is ITK's: `float` images, histogram and parameters, `double` FFTs, the
//! mixed float/double arithmetic of the convergence measure, and `std::log(float)` /
//! `std::exp(float)` as correctly rounded [`larmorx_core::math::logf`] /
//! [`larmorx_core::math::expf`] (glibc's differ in 0.02 % and 0.004 % of inputs:
//! `docs/findings/ants-n4.md`).
//!
//! **Threads:** ITK's B-spline fit accumulates per thread, so ANTs' result depends on its
//! thread count. larmorx computes ITK's single-thread result on any number of threads.
//!
//! **Upstream defects (D13),** corrected unless [`N4Parameters::upstream_defects`] is
//! [`UpstreamDefects::Reproduce`]:
//! - ANTS-38: ITK finds the histogram's range with `if (v > max) ... else if (v < min)`, so
//!   the first voxel used is never compared with the minimum: if it is the unique smallest
//!   value it falls outside the histogram (and if the values only increase, the minimum is
//!   never set). Corrected: the true range.
//! - ANTS-39: the histogram is padded to `2^(ceil(logf(bins) / log(2.0)) + 1)` points, a float
//!   logarithm divided by a double one: for 256 bins the quotient is slightly above 8 and the
//!   FFT has 1024 points instead of 512. Corrected: an exact power-of-two test.

use std::borrow::Cow;

use larmorx_core::defects::{self, Notice, Notices, UpstreamDefects};
use rayon::prelude::*;

use crate::FilterError;
use crate::bspline::fit::{GridFit, GridFitPlan};
use crate::bspline::{Lattice, evaluate, refine};
use crate::grid::{ItkGrid, vnl_floor_f32};
use crate::vnl_fft::VnlFft1d;
use larmorx_core::math;

/// The filter's parameters (ITK's defaults through [`N4Parameters::itk_defaults`]).
#[derive(Clone, Debug, PartialEq)]
pub struct N4Parameters {
    /// Maximum iterations per fitting level (`SetMaximumNumberOfIterations`); the number of
    /// levels is its length.
    pub iterations: Vec<u32>,
    /// `SetConvergenceThreshold`.
    pub convergence_threshold: f32,
    /// Control points per axis at the first level (`SetNumberOfControlPoints`); each axis
    /// has `control points − spline order` spans.
    pub control_points: Vec<usize>,
    /// `SetSplineOrder`.
    pub spline_order: usize,
    /// `SetBiasFieldFullWidthAtHalfMaximum`.
    pub fwhm: f32,
    /// `SetWienerFilterNoise`.
    pub wiener_noise: f32,
    /// `SetNumberOfHistogramBins`.
    pub bins: u32,
    /// 0 (the default): ITK's source. A non-zero value computes that many leading axes of the
    /// B-spline fit in double precision where the source says float (the parametric scale
    /// `r` and the points' coordinates), as ANTs built by GCC 11.4 at `-O3` does (GCC bug
    /// 110182; [`gcc11_double_axes`](crate::bspline::fit::gcc11_double_axes)). For
    /// comparisons with such a build only.
    pub double_axes: usize,
    /// Correct ITK's defects (ANTS-38, ANTS-39; the default) or reproduce them (see the
    /// module).
    pub upstream_defects: UpstreamDefects,
    /// The bytes the B-spline fit may use to cache its factors for a fitting level
    /// ([`GridFitPlan::with_factor_budget`]: faster fits, the same result); `None`: two float
    /// images of the grid N4 runs on. `N4BiasFieldCorrection` gives two images of the
    /// full-resolution grid, which its last step needs anyway, so the cache never raises its
    /// peak memory (random testing, 2026-10-25: 1.31 times ANTs' with a cache of 256 bytes
    /// per point in 3D).
    pub factor_budget: Option<usize>,
    /// The C library's last bits for `logf`, `expf` and `exp`: `false` (the default) the
    /// correctly rounded functions of [`larmorx_core::math`] (rule 5); `true` glibc 2.35's
    /// (`logf_glibc`, `expf_glibc`, `exp_glibc`), as an original program linked with the
    /// system's C library computes them (FreeSurfer's `AntsN4BiasFieldCorrectionFs` with
    /// `reproduce`: `docs/findings/freesurfer-ants-n4.md`). The FFT's twiddles stay correctly
    /// rounded: glibc's `cos` and `sin` give the same bits for every twiddle up to 512 points
    /// (`docs/findings/ants-n4.md`, "glibc's math in N4"), the size 200 to 256 bins pad to.
    pub glibc_math: bool,
    /// ANTS-40's own choice, apart from [`N4Parameters::upstream_defects`]: `None` (the
    /// default) follows it; `Some(true)` keeps ITK's behaviour (the zero and negative voxels
    /// used stay in the log image) without naming ANTS-40, for a caller that keeps it by a
    /// decision of its own and names that ([`N4Result::nonpositive`] counts them: FreeSurfer's
    /// `AntsN4BiasFieldCorrectionFs`, FS-1335); `Some(false)` corrects it, named ANTS-40.
    pub keep_nonpositive: Option<bool>,
}

impl N4Parameters {
    /// ITK's defaults for a `dim`-dimensional image: one level of 50 iterations, threshold
    /// 0.001, 4 control points per axis, cubic splines, FWHM 0.15, Wiener noise 0.01, 200
    /// bins.
    pub fn itk_defaults(dim: usize) -> Self {
        N4Parameters {
            iterations: vec![50],
            convergence_threshold: 0.001,
            control_points: vec![4; dim],
            spline_order: 3,
            fwhm: 0.15,
            wiener_noise: 0.01,
            bins: 200,
            double_axes: 0,
            upstream_defects: UpstreamDefects::Fix,
            factor_budget: None,
            glibc_math: false,
            keep_nonpositive: None,
        }
    }
}

/// One iteration, as ITK reports it to observers (`IterationEvent`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct N4Iteration {
    /// The fitting level, from 0.
    pub level: usize,
    /// The iteration within the level, from 1.
    pub iteration: u32,
    /// The convergence value after this iteration.
    pub convergence: f32,
}

/// What [`n4_bias_field`] computes.
#[derive(Clone, Debug, PartialEq)]
pub struct N4Result {
    /// The control points of the log bias field (`GetLogBiasFieldControlPointLattice`).
    pub lattice: Lattice,
    /// Every iteration, in order.
    pub iterations: Vec<N4Iteration>,
    /// The upstream defects that changed this result (or, reproduced, would have).
    pub notices: Vec<Notice>,
    /// How many of the voxels N4 uses have no logarithm (0, negative, NaN): ANTS-40's reach.
    pub nonpositive: usize,
}

/// The voxels N4 uses: mask not 0 and confidence above 0 (ITK's test).
fn included(mask: Option<&[f32]>, confidence: Option<&[f32]>, len: usize) -> Vec<usize> {
    (0..len)
        .filter(|&i| {
            mask.is_none_or(|m| m[i] != 0.0) && confidence.is_none_or(|c| f64::from(c[i]) > 0.0)
        })
        .collect()
}

/// ANTS-40: of the voxels ITK uses, those whose value has no logarithm (0, negative, NaN):
/// their count and how many are 0.
fn nonpositive(input: &[f32], voxels: &[usize]) -> (usize, usize) {
    let bad: Vec<f32> = voxels
        .iter()
        .map(|&i| input[i])
        .filter(|&v| v.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater))
        .collect();
    let zeros = bad.iter().filter(|&&v| v == 0.0).count();
    (bad.len(), zeros)
}

/// The exponent of the histogram's padded size: ITK's `ceil(logf(bins) / log(2.0)) + 1`
/// (ANTS-39), or the exact `ceil(log2(bins)) + 1`.
fn padding_exponent(bins: u32, mode: UpstreamDefects, glibc: bool) -> u32 {
    if mode.fix() {
        bins.next_power_of_two().trailing_zeros() + 1
    } else {
        let ln2 = std::f64::consts::LN_2;
        ((f64::from(logf_of(glibc, bins as f32)) / ln2).ceil() + 1.0) as f32 as u32
    }
}

/// `std::log(float)`: correctly rounded, or glibc's ([`N4Parameters::glibc_math`]).
#[inline]
fn logf_of(glibc: bool, x: f32) -> f32 {
    if glibc {
        math::logf_glibc(x)
    } else {
        math::logf(x)
    }
}

/// `std::exp(float)`: correctly rounded, or glibc's ([`N4Parameters::glibc_math`]).
#[inline]
fn expf_of(glibc: bool, x: f32) -> f32 {
    if glibc {
        math::expf_glibc(x)
    } else {
        math::expf(x)
    }
}

/// `std::exp(double)`: correctly rounded, or glibc's ([`N4Parameters::glibc_math`]).
#[inline]
fn exp_of(glibc: bool, x: f64) -> f64 {
    if glibc {
        math::exp_glibc(x)
    } else {
        math::exp(x)
    }
}

/// How many values the loops over the voxels take at a time.
const PIECE: usize = 1024;

/// The smallest and the largest of the values (NaN aside).
fn range_of(values: &[f32]) -> (f32, f32) {
    let (mut low, mut high) = ([f32::MAX; 16], [-f32::MAX; 16]);
    let (whole, rest) = values.as_chunks::<16>();
    let mut take = |k: usize, v: f32| {
        low[k] = if v < low[k] { v } else { low[k] };
        high[k] = if v > high[k] { v } else { high[k] };
    };
    for lanes in whole {
        for (k, &v) in lanes.iter().enumerate() {
            take(k, v);
        }
    }
    for (k, &v) in rest.iter().enumerate() {
        take(k, v);
    }
    (
        low.into_iter().fold(f32::MAX, f32::min),
        high.into_iter().fold(-f32::MAX, f32::max),
    )
}

/// The range as ITK finds it: a voxel that raises the maximum is not compared with the minimum
/// (ANTS-38). So it is the true one as soon as a voxel after the first holds the smallest value: a
/// value no larger than the first cannot raise the maximum.
fn itk_range_of(values: &[f32], (true_min, true_max): (f32, f32)) -> (f32, f32) {
    if values.iter().skip(1).any(|&v| v == true_min) {
        return (true_min, true_max);
    }
    let (mut low, mut high) = (f32::MAX, -f32::MAX);
    for &v in values {
        if v > high {
            high = v;
        } else if v < low {
            low = v;
        }
    }
    (low, high)
}

/// Where values lie among the histogram's bins: the bin below each, and how far it is from it.
struct Bins {
    min: f32,
    slope: f32,
}

impl Bins {
    /// Calls `each` with every value's place in turn, a value's bin as ITK's floor gives it.
    #[inline]
    fn places(&self, values: &[f32], mut each: impl FnMut(usize, usize, f32)) {
        let (mut at, mut bin) = ([0f32; PIECE], [0i32; PIECE]);
        let at = &mut at[..values.len()];
        let bin = &mut bin[..values.len()];
        let mut plain = true;
        for (at, &v) in at.iter_mut().zip(values) {
            *at = (v - self.min) / self.slope;
            plain &= *at >= 0.0 && *at < 65_536.0;
        }
        if plain {
            for (bin, &at) in bin.iter_mut().zip(&*at) {
                *bin = at as i32;
            }
        } else {
            for (bin, &at) in bin.iter_mut().zip(&*at) {
                *bin = vnl_floor_f32(at);
            }
        }
        for (k, (&bin, &at)) in bin.iter().zip(&*at).enumerate() {
            each(k, bin as u32 as usize, at - bin as u32 as f32);
        }
    }
}

/// `SharpenImage`: what the sharpening takes from the log image at the voxels used (`values`), in
/// their order: the residual, which the bias field is fitted to.
fn residual(
    values: &[f32],
    p: &N4Parameters,
    n_threads: usize,
    notices: &mut Notices,
) -> Result<Vec<f32>, FilterError> {
    let bins = p.bins as usize;
    let (true_min, true_max) = range_of(values);
    let (mut bin_min, mut bin_max) = itk_range_of(values, (true_min, true_max));
    if !values.is_empty() && (bin_min, bin_max) != (true_min, true_max) {
        notices.add(
            &defects::ANTS_38,
            if notices.fix() {
                format!(
                    "the histogram's range is the log image's [{true_min}, {true_max}]; ITK \
                     finds [{bin_min}, {bin_max}] and leaves the first voxel used out"
                )
            } else {
                format!(
                    "the histogram's range is [{bin_min}, {bin_max}], as ITK finds it, not the \
                     log image's [{true_min}, {true_max}]"
                )
            },
        );
        if notices.fix() {
            (bin_min, bin_max) = (true_min, true_max);
        }
    }
    let slope = (bin_max - bin_min) / (p.bins.wrapping_sub(1)) as f32;

    // Triangular Parzen histogram.
    let places = Bins {
        min: bin_min,
        slope,
    };
    let mut h = vec![0.0f32; bins];
    for piece in values.chunks(PIECE) {
        places.places(piece, |_, idx, offset| {
            if offset == 0.0 {
                // ITK writes out of bounds when idx ≥ bins (undefined behaviour); larmorx skips.
                if let Some(hi) = h.get_mut(idx) {
                    *hi += 1.0;
                }
            } else if idx < bins.wrapping_sub(1) {
                h[idx] = (f64::from(h[idx]) + (1.0 - f64::from(offset))) as f32;
                h[idx + 1] += offset;
            }
        });
    }

    // Zero-pad to a power of 2 (ANTS-39). Both sizes avoid the circular wrap-around; they
    // differ in the FFTs' rounding, so the notice comes only when that changes a voxel's
    // sharpened value.
    let itk_exponent = padding_exponent(p.bins, UpstreamDefects::Reproduce, p.glibc_math);
    let exact_exponent = padding_exponent(p.bins, UpstreamDefects::Fix, p.glibc_math);
    let (exponent, other) = if notices.fix() {
        (exact_exponent, itk_exponent)
    } else {
        (itk_exponent, exact_exponent)
    };
    let e = conditional_means(&h, bin_min, slope, p, exponent)?;
    let alternative = if exponent != other {
        Some(conditional_means(&h, bin_min, slope, p, other)?)
    } else {
        None
    };

    // Map the voxels through E.
    let map = |e: &[f32], idx: usize, offset: f32| {
        if idx < bins.wrapping_sub(1) {
            e[idx] + (e[idx + 1] - e[idx]) * offset
        } else {
            e[bins - 1]
        }
    };
    let mut left = vec![0.0f32; values.len()];
    let differing: usize = larmorx_core::parallel::with_threads(n_threads, || {
        left.par_chunks_mut(PIECE)
            .zip(values.par_chunks(PIECE))
            .with_min_len(4)
            .map(|(left, values)| {
                let mut differing = 0;
                places.places(values, |k, idx, offset| {
                    let sharpened = map(&e, idx, offset);
                    if let Some(alt) = &alternative {
                        let other = map(alt, idx, offset);
                        differing += usize::from(other.to_bits() != sharpened.to_bits());
                    }
                    left[k] = values[k] - sharpened;
                });
                differing
            })
            .sum()
    })?;
    if differing > 0 {
        let (exact, itk) = (1u64 << exact_exponent, 1u64 << itk_exponent);
        let n = values.len();
        notices.add(
            &defects::ANTS_39,
            if notices.fix() {
                format!(
                    "{} histogram bins are padded to {exact} points; ITK pads them to {itk}, \
                     which changes the sharpened value of {differing} of {n} voxels",
                    p.bins
                )
            } else {
                format!(
                    "{} histogram bins are padded to {itk} points, as ITK pads them, not \
                     {exact}, which changes the sharpened value of {differing} of {n} voxels",
                    p.bins
                )
            },
        );
    }
    Ok(left)
}

/// The sharpened value of every histogram bin, E(u|v), with the histogram `h` zero-padded
/// to `2^exponent` points (`SharpenImage`'s FFT part).
fn conditional_means(
    h: &[f32],
    bin_min: f32,
    slope: f32,
    p: &N4Parameters,
    exponent: u32,
) -> Result<Vec<f32>, FilterError> {
    let bins = h.len();
    let ln2 = std::f64::consts::LN_2;
    let exponent = exponent as f32;
    let padded = (f64::from(2.0f32.powi(exponent as i32)) + 0.5) as u32 as usize;
    let offset = (0.5 * padded.wrapping_sub(bins) as u32 as f64) as u32 as usize;
    let fft = VnlFft1d::new(padded).ok_or_else(|| {
        FilterError::invalid(format!(
            "N4: cannot pad {bins} histogram bins to a power of 2"
        ))
    })?;

    // Interleaved complex vectors.
    let mut vf = vec![0.0f64; 2 * padded];
    for (n, &hn) in h.iter().enumerate() {
        vf[2 * (n + offset)] = f64::from(hn);
    }
    fft.fwd_transform(&mut vf);

    // The Gaussian filter.
    let scaled_fwhm = p.fwhm / slope;
    let exp_factor = (4.0 * ln2 / f64::from(scaled_fwhm * scaled_fwhm)) as f32;
    let scale_factor = (2.0 * (ln2 / std::f64::consts::PI).sqrt() / f64::from(scaled_fwhm)) as f32;
    let mut ff = vec![0.0f64; 2 * padded];
    ff[0] = f64::from(scale_factor);
    let half = (0.5 * padded as f64) as usize;
    for n in 1..=half {
        let nf = n as f32;
        let v = f64::from(scale_factor * expf_of(p.glibc_math, -(nf * nf) * exp_factor));
        ff[2 * n] = v;
        ff[2 * (padded - n)] = v;
    }
    if padded.is_multiple_of(2) {
        let pf = padded as f32;
        ff[2 * half] = f64::from(scale_factor)
            * exp_of(
                p.glibc_math,
                0.25 * f64::from(-(pf * pf)) * f64::from(exp_factor),
            );
    }
    fft.fwd_transform(&mut ff);

    // Wiener deconvolution: Uf = Vf · Re(conj(Ff) / (conj(Ff)·Ff + noise)). With the
    // imaginary part of the denominator exactly 0, libgcc's complex division gives
    // Re(Ff) / denominator.
    let noise = f64::from(p.wiener_noise);
    let mut u = vec![0.0f64; 2 * padded];
    for n in 0..padded {
        let (a, b) = (ff[2 * n], ff[2 * n + 1]);
        let den = (a * a - (-b) * b) + noise;
        let g = a / den;
        u[2 * n] = vf[2 * n] * g;
        u[2 * n + 1] = vf[2 * n + 1] * g;
    }
    fft.bwd_transform(&mut u);
    for n in 0..padded {
        let re = u[2 * n];
        u[2 * n] = if re < 0.0 { 0.0 } else { re };
        u[2 * n + 1] = 0.0;
    }

    // E(u|v) = (Ff ∗ (bin centre · U)) / (Ff ∗ U).
    let mut numerator = vec![0.0f64; 2 * padded];
    for n in 0..padded {
        let centre = bin_min + (n as f32 - offset as u32 as f32) * slope;
        numerator[2 * n] = f64::from(centre) * u[2 * n];
    }
    let convolve = |x: &mut [f64]| {
        fft.fwd_transform(x);
        for n in 0..padded {
            let (a, b) = (x[2 * n], x[2 * n + 1]);
            let (c, d) = (ff[2 * n], ff[2 * n + 1]);
            x[2 * n] = a * c - b * d;
            x[2 * n + 1] = a * d + b * c;
        }
        fft.bwd_transform(x);
    };
    convolve(&mut numerator);
    let mut denominator = u;
    convolve(&mut denominator);
    let e: Vec<f32> = (offset..offset + bins)
        .map(|n| {
            let den = denominator[2 * n];
            if den != 0.0 {
                (numerator[2 * n] / den) as f32
            } else {
                0.0
            }
        })
        .collect();

    Ok(e)
}

/// `CalculateConvergenceMeasurement`: the coefficient of variation of `exp(old − new)` over
/// the voxels used, with ITK's running mean and variance in float (some steps in double).
fn convergence(old: &[f32], new: &[f32], voxels: &[usize], glibc: bool) -> f32 {
    let mut mu = 0.0f32;
    let mut sigma = 0.0f32;
    let mut n = 0.0f32;
    for &i in voxels {
        let pixel = expf_of(glibc, old[i] - new[i]);
        n = (f64::from(n) + 1.0) as f32;
        if n > 1.0 {
            let d = pixel - mu;
            sigma =
                (f64::from(sigma) + f64::from(d * d) * (f64::from(n) - 1.0) / f64::from(n)) as f32;
        }
        mu = (f64::from(mu) * (1.0 - 1.0 / f64::from(n)) + f64::from(pixel / n)) as f32;
    }
    sigma = (f64::from(sigma) / (f64::from(n) - 1.0)).sqrt() as f32;
    sigma / mu
}

/// Whether the field's change certainly gives a convergence value above 0, found without computing
/// it: every voxel's change is moderate, so nothing overflows, and two of them differ (the variance's
/// sum starts at 0 and only grows).
fn certainly_moves(old: &[f32], new: &[f32], voxels: &[usize], glibc: bool) -> bool {
    let start = &voxels[..voxels.len().min(PIECE)];
    let moderate = |old: &[f32], new: &[f32]| {
        let pairs = old.iter().zip(new);
        pairs.fold(true, |all, (a, b)| all & ((a - b).abs() <= 10.0))
    };
    let grid = old.chunks(PIECE).zip(new.chunks(PIECE));
    convergence(old, new, start, glibc) > 0.0 && grid.into_iter().all(|(a, b)| moderate(a, b))
}

/// [`n4_bias_field`] for a caller that wants the bias field only: the same lattice, and no list of
/// the iterations' convergence values, which are then computed only where the threshold needs them.
pub fn n4_lattice(
    input: &[f32],
    grid: &ItkGrid,
    mask: Option<&[f32]>,
    confidence: Option<&[f32]>,
    p: &N4Parameters,
    n_threads: usize,
) -> Result<N4Result, FilterError> {
    // (in the pool from the start to the end: its threads are not woken for each step)
    larmorx_core::parallel::with_threads(n_threads, || {
        run(input, grid, mask, confidence, p, n_threads, None)
    })?
}

/// Runs N4 on `input` (grid `grid`: the fit's points are the voxels' physical points with an
/// identity direction, as ITK's `UpdateBiasFieldEstimate` makes them), with an optional mask
/// and confidence (weight) image on the same grid. `observer` sees every iteration as it
/// ends. Returns the control points of the log bias field.
pub fn n4_bias_field(
    input: &[f32],
    grid: &ItkGrid,
    mask: Option<&[f32]>,
    confidence: Option<&[f32]>,
    p: &N4Parameters,
    n_threads: usize,
    observer: Option<&mut dyn FnMut(&N4Iteration)>,
) -> Result<N4Result, FilterError> {
    let mut log = Vec::new();
    let mut result = match observer {
        None => run(
            input,
            grid,
            mask,
            confidence,
            p,
            n_threads,
            Some(&mut |it| log.push(*it)),
        ),
        Some(observer) => {
            let mut both = |it: &N4Iteration| {
                observer(it);
                log.push(*it);
            };
            run(input, grid, mask, confidence, p, n_threads, Some(&mut both))
        }
    }?;
    result.iterations = log;
    Ok(result)
}

/// Runs N4; every iteration's convergence value is computed for an `observer` only, unless it can
/// end a level.
fn run(
    input: &[f32],
    grid: &ItkGrid,
    mask: Option<&[f32]>,
    confidence: Option<&[f32]>,
    p: &N4Parameters,
    n_threads: usize,
    mut observer: Option<&mut dyn FnMut(&N4Iteration)>,
) -> Result<N4Result, FilterError> {
    let d = grid.dim();
    let len = grid.len();
    if input.len() != len {
        return Err(FilterError::SizeMismatch {
            what: "the image",
            actual: input.len(),
            expected: len,
        });
    }
    if mask.is_some_and(|m| m.len() != len) {
        return Err(FilterError::invalid(
            "If a mask image is specified, its size should be equal to the input image size",
        ));
    }
    if confidence.is_some_and(|c| c.len() != len) {
        return Err(FilterError::invalid(
            "If a confidence image is specified, its size should be equal to the input image size",
        ));
    }
    if p.control_points.len() != d {
        return Err(FilterError::invalid(format!(
            "{} control-point counts for a {d}-dimensional image",
            p.control_points.len()
        )));
    }
    if p.iterations.is_empty() {
        return Err(FilterError::invalid(
            "Number of iteration levels is not equal to the max number of levels.",
        ));
    }
    if p.bins == 0 {
        return Err(FilterError::invalid("N4 needs at least one histogram bin"));
    }
    let mut notices = Notices::new(p.upstream_defects);
    let mut voxels = included(mask, confidence, len);
    // ANTS-40: ITK log-transforms only the values above 0 and keeps 0 and negative values as
    // they are, inside its log image (0 is the log of an intensity of 1). Corrected: they take
    // no part in the histogram, the fit or the convergence measure, as a mask would leave
    // them out.
    let (bad, zeros) = nonpositive(input, &voxels);
    let correct = !p
        .keep_nonpositive
        .unwrap_or_else(|| p.upstream_defects.reproduce());
    if bad > 0 && p.keep_nonpositive != Some(true) {
        let what = format!(
            "{bad} of the {} voxels N4 uses have no logarithm ({zeros} are 0, {} negative or \
             NaN)",
            voxels.len(),
            bad - zeros
        );
        notices.add(
            &defects::ANTS_40,
            if correct {
                format!(
                    "{what}: they are left out of the histogram and the fit; ITK keeps them in \
                     its log image as they are (0 is the log of 1)"
                )
            } else {
                format!("{what}: they stay in the log image as they are, as in ITK")
            },
        );
    }
    if bad > 0 && correct {
        voxels.retain(|&i| input[i] > 0.0);
    }
    let weights: Vec<f32> = match confidence {
        Some(c) => voxels.iter().map(|&i| c[i]).collect(),
        None => vec![1.0; voxels.len()],
    };

    // The log of the image at the voxels used (where positive).
    let mut log_input = input.to_vec();
    for &i in &voxels {
        if log_input[i] > 0.0 {
            log_input[i] = logf_of(p.glibc_math, log_input[i]);
        }
    }

    // The fit's points: each axis's physical coordinates as float, identity direction
    // (`TransformIndexToPhysicalPoint` into a float point: the origin rounded to float, then
    // the index term added in double and rounded again; in double throughout on the
    // `double_axes`, which reproduce a miscompiled build only).
    let axis_points: Vec<Vec<f32>> = (0..d)
        .map(|a| {
            let o = if a < p.double_axes {
                grid.origin[a]
            } else {
                f64::from(grid.origin[a] as f32)
            };
            (0..grid.size[a])
                .map(|x| (o + grid.spacing[a] * (grid.start[a] + x as i64) as f64) as f32)
                .collect()
        })
        .collect();
    let parametric_origin: Vec<f64> = (0..d)
        .map(|a| grid.origin[a] + grid.spacing[a] * grid.start[a] as f64)
        .collect();

    let mut log_uncorrected = log_input.clone();
    let mut log_bias = vec![0.0f32; len];
    let mut lattice: Option<Lattice> = None;
    let levels = p.iterations.len();
    for level in 0..levels {
        let mut elapsed: u32 = 0;
        let mut measure = f32::MAX;
        // The lattice size is fixed within a level: prepare the fit once.
        let control_points = lattice
            .as_ref()
            .map_or_else(|| p.control_points.clone(), |l| l.size.clone());
        let fit = GridFit {
            axis_points: &axis_points,
            origin: &parametric_origin,
            spacing: &grid.spacing,
            size: &grid.size,
            control_points: &control_points,
            order: p.spline_order,
            double_axes: p.double_axes,
        };
        let mut plan: Option<GridFitPlan<'_>> = None;
        loop {
            let within = elapsed < p.iterations[level];
            elapsed += 1;
            if !(within && measure > p.convergence_threshold) {
                break;
            }
            let used: Cow<'_, [f32]> = if voxels.len() == len {
                Cow::Borrowed(&log_uncorrected)
            } else {
                voxels.iter().map(|&i| log_uncorrected[i]).collect()
            };
            let residual = residual(&used, p, n_threads, &mut notices)?;
            drop(used);
            if plan.is_none() {
                plan = Some(GridFitPlan::with_factor_budget(
                    &fit,
                    &grid.size,
                    &voxels,
                    Some(&weights),
                    p.factor_budget
                        .unwrap_or_else(|| len.saturating_mul(2 * size_of::<f32>())),
                    n_threads,
                )?);
            }
            let phi = plan
                .as_ref()
                .expect("the plan was just made")
                .fit(&residual, n_threads)?;
            let total = match lattice.take() {
                None => phi,
                Some(mut l) => {
                    for (a, b) in l.data.iter_mut().zip(&phi.data) {
                        *a += *b;
                    }
                    l
                }
            };
            let new_bias = evaluate(&total, p.spline_order, &grid.size, &grid.spacing, n_threads)?;
            lattice = Some(total);
            // (without an observer and with a threshold of 0, only whether it is above 0 matters)
            let quick = observer.is_none()
                && p.convergence_threshold == 0.0
                && certainly_moves(&log_bias, &new_bias, &voxels, p.glibc_math);
            measure = if quick {
                f32::MAX
            } else {
                convergence(&log_bias, &new_bias, &voxels, p.glibc_math)
            };
            log_bias = new_bias;
            larmorx_core::parallel::with_threads(n_threads, || {
                log_uncorrected
                    .par_iter_mut()
                    .zip(log_input.par_iter().zip(log_bias.par_iter()))
                    .with_min_len(1 << 14)
                    .for_each(|(u, (&li, &b))| *u = li - b);
            })?;
            if let Some(observer) = observer.as_deref_mut() {
                observer(&N4Iteration {
                    level,
                    iteration: elapsed,
                    convergence: measure,
                });
            }
        }
        if level + 1 < levels
            && let Some(l) = lattice.take()
        {
            lattice = Some(refine(&l, p.spline_order)?);
        }
    }
    Ok(N4Result {
        lattice: lattice.unwrap_or_else(|| Lattice::zeros(&p.control_points)),
        iterations: Vec::new(),
        notices: notices.into_vec(),
        nonpositive: bad,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phantom() -> (Vec<f32>, ItkGrid) {
        let size = [20usize, 18, 12];
        let mut data = Vec::new();
        for z in 0..size[2] {
            for y in 0..size[1] {
                for x in 0..size[0] {
                    let bias = 1.0 + 0.02 * x as f32 + 0.01 * y as f32 - 0.015 * z as f32;
                    let tissue = if (x + y + z) % 5 == 0 { 300.0 } else { 200.0 };
                    data.push(tissue * bias + ((x * 7 + y * 3 + z) % 11) as f32);
                }
            }
        }
        let dir = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];
        (
            data,
            ItkGrid::new(&size, &[2.0, 2.0, 3.0], &[-10.0, 5.0, 2.5], &dir),
        )
    }

    #[test]
    fn the_range_is_itk_s() {
        let of = |v: &[f32]| {
            let range = range_of(v);
            (range, itk_range_of(v, range))
        };
        let many: Vec<f32> = (0..50).map(|k| ((k * 37 + 11) % 50) as f32).collect();
        assert_eq!(of(&many), ((0.0, 49.0), (0.0, 49.0)));
        // the first voxel is the only smallest one: ITK leaves it out (ANTS-38)
        assert_eq!(of(&[1.0, 5.0, 2.0, 3.0]), ((1.0, 5.0), (2.0, 5.0)));
        assert_eq!(of(&[1.0, 5.0, 2.0, 1.0]), ((1.0, 5.0), (1.0, 5.0)));
        assert_eq!(of(&[1.0, 2.0, 3.0]), ((1.0, 3.0), (f32::MAX, 3.0)));
        assert_eq!(of(&[f32::NAN, 2.0, 1.0]).1, (1.0, 2.0));
        assert_eq!(of(&[]), ((f32::MAX, -f32::MAX), (f32::MAX, -f32::MAX)));
    }

    #[test]
    fn a_field_that_moves_is_told_from_one_that_may_not() {
        let voxels: Vec<usize> = (0..3000).collect();
        let still = vec![0.25f32; 3000];
        let moved: Vec<f32> = (0..3000).map(|k| 0.25 + (k % 3) as f32 * 1e-4).collect();
        assert!(certainly_moves(&still, &moved, &voxels, false));
        assert!(convergence(&still, &moved, &voxels, false) > 0.0);
        assert!(!certainly_moves(&still, &still, &voxels, false));
        for bad in [f32::NAN, f32::INFINITY, 80.0] {
            let mut far = moved.clone();
            far[2999] = bad;
            assert!(!certainly_moves(&still, &far, &voxels, false), "{bad}");
        }
    }

    #[test]
    fn runs_and_does_not_depend_on_threads() {
        let (data, grid) = phantom();
        let mut p = N4Parameters::itk_defaults(3);
        p.iterations = vec![5, 4];
        p.convergence_threshold = 0.0;
        let mask: Vec<f32> = (0..data.len())
            .map(|i| f32::from(u8::from(i % 7 != 0)))
            .collect();
        let a = n4_bias_field(&data, &grid, Some(&mask), None, &p, 1, None).unwrap();
        let b = n4_bias_field(&data, &grid, Some(&mask), None, &p, 4, None).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.iterations.len(), 9);
        // the same bias field for a caller that does not ask for the convergence values
        let c = n4_lattice(&data, &grid, Some(&mask), None, &p, 2).unwrap();
        assert_eq!((c.lattice, c.iterations.len()), (a.lattice.clone(), 0));
        assert_eq!(a.lattice.size, [5, 5, 5]);
        assert!(a.lattice.data.iter().all(|v| v.is_finite()));
    }

    /// ANTS-40: zero and negative voxels are left out of the fit by default, which is the
    /// same as a mask of the positive voxels; ITK keeps them in its log image.
    #[test]
    fn nonpositive_voxels_are_left_out() {
        let (mut data, grid) = phantom();
        for (i, v) in data.iter_mut().enumerate() {
            if i % 9 == 0 {
                *v = 0.0;
            } else if i % 23 == 0 {
                *v = -5.0;
            }
        }
        let mut p = N4Parameters::itk_defaults(3);
        p.iterations = vec![5, 4];
        p.convergence_threshold = 0.0;
        let fixed = n4_bias_field(&data, &grid, None, None, &p, 2, None).unwrap();
        assert_eq!(fixed.notices[0].defect.id, "ANTS-40");
        let positive: Vec<f32> = data.iter().map(|&v| f32::from(u8::from(v > 0.0))).collect();
        let masked = n4_bias_field(&data, &grid, Some(&positive), None, &p, 2, None).unwrap();
        assert_eq!(fixed.lattice, masked.lattice);
        assert!(masked.notices.is_empty());
        p.upstream_defects = UpstreamDefects::Reproduce;
        let ants = n4_bias_field(&data, &grid, None, None, &p, 2, None).unwrap();
        assert_ne!(ants.lattice, fixed.lattice);
        assert!(
            ants.notices[0].detail.contains("as in ITK"),
            "{:?}",
            ants.notices
        );
        // Without such voxels the two modes agree and nothing is named.
        let (clean, _) = phantom();
        let a = n4_bias_field(&clean, &grid, None, None, &p, 1, None).unwrap();
        p.upstream_defects = UpstreamDefects::Fix;
        let b = n4_bias_field(&clean, &grid, None, None, &p, 1, None).unwrap();
        assert_eq!(a, b);
        assert!(a.notices.is_empty());
    }

    #[test]
    fn histogram_padding() {
        // ANTS-39: logf(256) / log(2) is slightly above 8.
        assert_eq!(padding_exponent(256, UpstreamDefects::Reproduce, false), 10);
        assert_eq!(padding_exponent(256, UpstreamDefects::Fix, false), 9);
        for bins in [1, 2, 3, 100, 128, 200, 255, 257, 1000] {
            let k = padding_exponent(bins, UpstreamDefects::Fix, false);
            assert!(1u64 << (k - 1) >= u64::from(bins), "{bins}");
            assert!(bins == 1 || 1u64 << (k - 2) < u64::from(bins), "{bins}");
        }
        assert_eq!(
            padding_exponent(200, UpstreamDefects::Fix, false),
            padding_exponent(200, UpstreamDefects::Reproduce, false)
        );
    }

    #[test]
    fn histogram_range_with_the_minimum_first() {
        // ANTS-38: the first voxel used is the image's unique minimum.
        let (mut data, grid) = phantom();
        data[0] = 50.0;
        let mut p = N4Parameters::itk_defaults(3);
        p.iterations = vec![2];
        p.convergence_threshold = 0.0;
        let fixed = n4_bias_field(&data, &grid, None, None, &p, 1, None).unwrap();
        p.upstream_defects = UpstreamDefects::Reproduce;
        let ants = n4_bias_field(&data, &grid, None, None, &p, 1, None).unwrap();
        assert_eq!(fixed.notices[0].defect.id, "ANTS-38");
        assert_eq!(ants.notices[0].defect.id, "ANTS-38");
        assert_ne!(fixed.lattice, ants.lattice);
        // Without it the two agree.
        let (data, grid) = phantom();
        let a = n4_bias_field(&data, &grid, None, None, &p, 1, None).unwrap();
        p.upstream_defects = UpstreamDefects::Fix;
        let b = n4_bias_field(&data, &grid, None, None, &p, 1, None).unwrap();
        assert_eq!(a, b);
        assert!(a.notices.is_empty());
    }

    #[test]
    fn convergence_stops_a_level() {
        let (data, grid) = phantom();
        let mut p = N4Parameters::itk_defaults(3);
        p.iterations = vec![50];
        p.convergence_threshold = 0.5;
        let r = n4_bias_field(&data, &grid, None, None, &p, 2, None).unwrap();
        assert_eq!(r.iterations.len(), 1);
    }
}
