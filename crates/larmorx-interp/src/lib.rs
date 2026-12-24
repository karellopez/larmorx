// SPDX-License-Identifier: Apache-2.0
//! Image interpolators for larmorx (PLAN.md §5), ported from ITK v5.4.5.
//!
//! An interpolator evaluates a 3D image at a **continuous index** (voxel coordinates). Each one
//! reproduces the ITK class `antsApplyTransforms` uses for the same name, including its edge
//! handling and the order of its arithmetic:
//!
//! | [`Interpolation`] | ITK class |
//! |---|---|
//! | `Linear` | `LinearInterpolateImageFunction` |
//! | `NearestNeighbor` | `NearestNeighborInterpolateImageFunction` |
//! | `BSpline { order }` | `BSplineInterpolateImageFunction` (+ `BSplineDecompositionImageFilter`) |
//! | `Gaussian { sigma, alpha }` | `GaussianInterpolateImageFunction` |
//! | `MultiLabel { sigma, alpha }` | `LabelImageGaussianInterpolateImageFunction` |
//! | `GenericLabel` | `LabelImageGenericInterpolateImageFunction` (linear) |
//! | `WindowedSinc(window)` | `WindowedSincInterpolateImageFunction` (radius 3, zero outside) |
//! | `WindowedSincEdge(window)` | the same with ITK's default boundary (the nearest edge voxel outside) |
//!
//! [`nd`] has the B-spline, Gaussian, label-Gaussian and windowed-sinc interpolators in any
//! dimension.
//!
//! Callers check [`is_inside`] first, as ITK's resampler does: interpolators assume the index
//! lies within half a voxel of the grid.
//!
//! **Coordinate type.** ITK's interpolators take the continuous index in their `TCoordRep`,
//! `double` by default and `float` under `antsApplyTransforms --float 1`
//! ([`Interpolator::with_precision`]). The interpolated values are double either way; what
//! `float` changes is how the index is rounded: nearest neighbour rounds `2x + 0.5` in float,
//! the Gaussian interpolators store the ends of their support region as float, and the
//! windowed sincs evaluate their window on the float offset and store its value as float.
//! Linear, B-spline and generic-label interpolation compute the same as in double from the
//! float index.
//!
//! [`ndimage`] is the other family: SciPy's `map_coordinates` and spline prefilter (orders 0-5,
//! every boundary mode), as fMRIPrep and nitransforms use them; [`nilearn`] is nilearn's
//! `compute_epi_mask` on SciPy's filters and morphology.
#![forbid(unsafe_code)]

pub mod nd;
pub mod ndimage;
pub mod nilearn;
pub mod vnl;

use std::collections::BTreeMap;

use larmorx_core::defects::{self, Notices, UpstreamDefects};
use larmorx_core::math;
use larmorx_core::{IndexFloor, ItkReal, Precision, RealElement};
use rayon::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The mirror boundary of B-spline evaluation (defect ITK-98), and how many values it reached.
///
/// `BSplineInterpolateImageFunction::ApplyMirrorBoundaryConditions` mirrors a support index
/// once at each end of an axis. On an axis shorter than the support needs (2 voxels for orders
/// 3 and 4, 2 or 3 voxels for order 5) the mirrored index can still lie outside the
/// axis, and ITK reads the coefficient image outside its buffer: memory it never wrote. The
/// decomposition's boundary is the whole-sample mirror (period `2·(size − 1)`), so the exact
/// continuation mirrors again until the index lies inside: that is [`BSplineMirror::full`]
/// ([`UpstreamDefects::Fix`], and the default). [`UpstreamDefects::Reproduce`] keeps ITK's
/// single mirror, everything ITK reads inside the image reproduced, and fills the reads outside
/// it with 0 (deterministic, and named in the notice). Either way the values that needed the
/// second mirror are counted (atomically: one `BSplineMirror` serves every thread).
#[derive(Debug)]
pub struct BSplineMirror {
    full: bool,
    beyond: AtomicUsize,
}

impl Default for BSplineMirror {
    fn default() -> Self {
        Self::full()
    }
}

impl Clone for BSplineMirror {
    fn clone(&self) -> Self {
        BSplineMirror {
            full: self.full,
            beyond: AtomicUsize::new(self.beyond.load(Ordering::Relaxed)),
        }
    }
}

impl BSplineMirror {
    /// The repeated mirror with [`UpstreamDefects::Fix`], ITK's single one with
    /// [`UpstreamDefects::Reproduce`].
    pub fn new(mode: UpstreamDefects) -> Self {
        BSplineMirror {
            full: mode.fix(),
            beyond: AtomicUsize::new(0),
        }
    }

    /// The exact continuation (the default).
    pub fn full() -> Self {
        Self::new(UpstreamDefects::Fix)
    }

    /// How many values needed an index mirrored twice (ITK reads outside the image there).
    pub fn beyond(&self) -> usize {
        self.beyond.load(Ordering::Relaxed)
    }

    /// A fresh mirror of the same kind (count at 0), for one interpolator.
    pub fn local(&self) -> Self {
        BSplineMirror {
            full: self.full,
            beyond: AtomicUsize::new(0),
        }
    }

    /// Adds another mirror's count (an interpolator's, once it has run) to this one's.
    pub fn absorb(&self, other: &BSplineMirror) {
        self.beyond.fetch_add(other.beyond(), Ordering::Relaxed);
    }

    /// The index of support point `i` on an axis of `size` voxels, and whether ITK's single
    /// mirror leaves it outside the axis (`None`: a read outside the image, with ITK's mirror).
    #[inline]
    pub(crate) fn index(&self, i: i64, size: usize) -> (Option<usize>, bool) {
        if size == 1 {
            return (Some(0), false);
        }
        let end = size as i64 - 1;
        let mut j = i;
        if j < 0 {
            j = -j;
        }
        if j >= end {
            j = end - (j - end);
        }
        if (0..=end).contains(&j) {
            return (Some(j as usize), false);
        }
        if !self.full {
            return (None, true);
        }
        let period = 2 * end;
        let mut k = i.rem_euclid(period);
        if k > end {
            k = period - k;
        }
        (Some(k as usize), true)
    }

    #[inline]
    pub(crate) fn count(&self) {
        self.beyond.fetch_add(1, Ordering::Relaxed);
    }

    /// Adds the ITK-98 notice to `notices` if any value needed the second mirror (`what` names
    /// the values: "output voxels").
    pub fn notice(&self, notices: &mut Notices, what: &str) {
        let n = self.beyond();
        if n == 0 {
            return;
        }
        let detail = if self.full {
            format!(
                "{n} {what} use B-spline coefficients mirrored twice on an axis too short for                  the spline's support, where ITK reads outside the coefficient image (memory it                  never wrote)"
            )
        } else {
            format!(
                "{n} {what} read B-spline coefficients outside the image as ITK's single mirror                  does; ITK reads memory it never wrote there, filled with 0 here"
            )
        };
        notices.add(&defects::ITK_98, detail);
    }
}

/// A 3D scalar image in Fortran order (`x` fastest), read as f64.
#[derive(Clone, Copy, Debug)]
pub struct Volume<'a, T> {
    pub data: &'a [T],
    pub size: [usize; 3],
}

impl<'a, T: RealElement> Volume<'a, T> {
    pub fn new(data: &'a [T], size: [usize; 3]) -> Self {
        assert_eq!(
            data.len(),
            size.iter().product::<usize>(),
            "volume size mismatch"
        );
        Volume { data, size }
    }

    #[inline]
    fn at(&self, i: usize, j: usize, k: usize) -> f64 {
        self.data[i + self.size[0] * (j + self.size[1] * k)].to_f64()
    }
}

/// Whether a continuous index lies within half a voxel of the grid (ITK's `IsInsideBuffer`).
pub fn is_inside(cidx: [f64; 3], size: [usize; 3]) -> bool {
    (0..3).all(|d| cidx[d] >= -0.5 && cidx[d] < size[d] as f64 - 0.5)
}

/// The window of a windowed-sinc interpolator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Cosine,
    Hamming,
    Welch,
    Lanczos,
    Blackman,
}

/// An interpolation method, with ITK's parameters.
#[derive(Clone, Debug, PartialEq)]
pub enum Interpolation {
    Linear,
    NearestNeighbor,
    /// Order 0 to 5 (ANTs' default is 3).
    BSpline {
        order: u32,
    },
    /// `sigma` in physical units (ANTs' default: the input spacing), `alpha` the cut-off in
    /// sigmas (ANTs' default: 1).
    Gaussian {
        sigma: [f64; 3],
        alpha: f64,
    },
    /// Label-wise Gaussian voting (ANTs' `MultiLabel`; default alpha 4).
    MultiLabel {
        sigma: [f64; 3],
        alpha: f64,
    },
    /// Label-wise linear interpolation (ANTs' `GenericLabel`).
    GenericLabel,
    WindowedSinc(Window),
    /// Windowed sinc with `WindowedSincInterpolateImageFunction`'s default boundary condition,
    /// `ZeroFluxNeumannBoundaryCondition` (outside the image, the nearest edge voxel), as
    /// ANTs' `ResampleImage` uses it (`antsApplyTransforms` uses zero outside).
    WindowedSincEdge(Window),
}

/// The interpolator could not be built.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InterpError {
    #[error("B-spline order must be between 0 and 5, not {0}")]
    BSplineOrder(u32),
    #[error("Gaussian sigma and alpha must be positive")]
    GaussianParameters,
}

/// An interpolator prepared for one image.
pub struct Interpolator<'a, T> {
    volume: Volume<'a, T>,
    kind: Kind,
    precision: Precision,
    /// The floor of the windowed sinc's base index (ITK's by default; defect ITK-01).
    floor: IndexFloor,
    /// The B-spline's mirror boundary (the exact one by default; defect ITK-98).
    mirror: BSplineMirror,
}

enum Kind {
    Linear,
    NearestNeighbor,
    BSpline { order: u32, coefficients: Vec<f64> },
    Gaussian(GaussianParams),
    MultiLabel(GaussianParams),
    GenericLabel,
    WindowedSinc(Window, bool),
}

#[derive(Clone, Copy)]
struct GaussianParams {
    scaling: [f64; 3],
    cutoff: [f64; 3],
}

impl GaussianParams {
    fn new(sigma: [f64; 3], alpha: f64, spacing: [f64; 3]) -> Result<Self, InterpError> {
        if alpha <= 0.0 || sigma.iter().any(|&s| s <= 0.0) {
            return Err(InterpError::GaussianParameters);
        }
        Ok(GaussianParams {
            scaling: std::array::from_fn(|d| {
                1.0 / (std::f64::consts::SQRT_2 * sigma[d] / spacing[d])
            }),
            cutoff: std::array::from_fn(|d| sigma[d] * alpha / spacing[d]),
        })
    }
}

impl<'a, T: RealElement> Interpolator<'a, T> {
    /// Prepares `method` for `volume`; `spacing` is the image spacing (for the Gaussian ones).
    /// B-spline coefficients are computed here (in parallel on the current rayon pool).
    pub fn new(
        volume: Volume<'a, T>,
        method: &Interpolation,
        spacing: [f64; 3],
    ) -> Result<Self, InterpError> {
        Self::with_precision(volume, method, spacing, Precision::Double)
    }

    /// [`Interpolator::new`] with ITK's coordinate type `TCoordRep` (`double`, or `float` as
    /// in `antsApplyTransforms --float 1`). With `float`, [`Interpolator::evaluate`] expects
    /// indices that are `f32` values.
    pub fn with_precision(
        volume: Volume<'a, T>,
        method: &Interpolation,
        spacing: [f64; 3],
        precision: Precision,
    ) -> Result<Self, InterpError> {
        let kind = match method {
            Interpolation::Linear => Kind::Linear,
            Interpolation::NearestNeighbor => Kind::NearestNeighbor,
            Interpolation::BSpline { order } => {
                if *order > 5 {
                    return Err(InterpError::BSplineOrder(*order));
                }
                Kind::BSpline {
                    order: *order,
                    coefficients: bspline::coefficients(&volume, *order),
                }
            }
            Interpolation::Gaussian { sigma, alpha } => {
                Kind::Gaussian(GaussianParams::new(*sigma, *alpha, spacing)?)
            }
            Interpolation::MultiLabel { sigma, alpha } => {
                Kind::MultiLabel(GaussianParams::new(*sigma, *alpha, spacing)?)
            }
            Interpolation::GenericLabel => Kind::GenericLabel,
            Interpolation::WindowedSinc(w) => Kind::WindowedSinc(*w, false),
            Interpolation::WindowedSincEdge(w) => Kind::WindowedSinc(*w, true),
        };
        Ok(Interpolator {
            volume,
            kind,
            precision,
            floor: IndexFloor::itk(),
            mirror: BSplineMirror::full(),
        })
    }

    /// The B-spline's mirror boundary: the repeated one (the default) or ITK's (ITK-98).
    pub fn with_bspline_mirror(mut self, mirror: BSplineMirror) -> Self {
        self.mirror = mirror;
        self
    }

    /// The mirror choice, with its count ([`BSplineMirror::beyond`]).
    pub fn bspline_mirror(&self) -> &BSplineMirror {
        &self.mirror
    }

    /// The floor the windowed sinc takes of its base index: ITK's (the default here; 0 just
    /// below 0, defect ITK-01) or the exact one.
    pub fn with_index_floor(mut self, floor: IndexFloor) -> Self {
        self.floor = floor;
        self
    }

    /// The floor choice, with its counts ([`IndexFloor::checked`]).
    pub fn index_floor(&self) -> &IndexFloor {
        &self.floor
    }

    /// The coordinate type this interpolator was prepared with.
    pub fn precision(&self) -> Precision {
        self.precision
    }

    /// The value at a continuous index inside the image (see [`is_inside`]).
    #[inline]
    pub fn evaluate(&self, cidx: [f64; 3]) -> f64 {
        self.evaluate_with_floor(cidx, &self.floor)
    }

    /// [`Interpolator::evaluate`] with the floor choice `floor` instead of the interpolator's
    /// own (ITK-01).
    #[inline]
    pub fn evaluate_with_floor(&self, cidx: [f64; 3], floor: &IndexFloor) -> f64 {
        match self.precision {
            Precision::Double => self.evaluate_as::<f64>(cidx, floor),
            Precision::Float => self.evaluate_as::<f32>(cidx, floor),
        }
    }

    #[inline]
    fn evaluate_as<R: ItkReal>(&self, cidx: [f64; 3], floor: &IndexFloor) -> f64 {
        match &self.kind {
            Kind::Linear => linear(&self.volume, cidx),
            Kind::NearestNeighbor => match R::PRECISION {
                Precision::Double => nearest(&self.volume, cidx),
                Precision::Float => nearest_as::<T, R>(&self.volume, cidx),
            },
            Kind::BSpline {
                order,
                coefficients,
            } => bspline::evaluate(coefficients, self.volume.size, *order, cidx, &self.mirror),
            Kind::Gaussian(p) => gaussian::<T, R>(&self.volume, p, cidx),
            Kind::MultiLabel(p) => multi_label::<T, R>(&self.volume, p, cidx),
            Kind::GenericLabel => generic_label(&self.volume, cidx),
            Kind::WindowedSinc(w, edge) => {
                windowed_sinc::<T, R>(&self.volume, *w, *edge, cidx, floor)
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Linear

/// ITK's nearest-neighbour interpolation at `cidx` (inside the image, see [`is_inside`]): the
/// voxel at `floor(c + 0.5)` on each axis (rounding half up). What
/// [`Interpolation::NearestNeighbor`] evaluates, callable directly in a tight loop.
#[inline]
pub fn nearest<T: RealElement>(v: &Volume<'_, T>, cidx: [f64; 3]) -> f64 {
    NearestYz::new(v, cidx[1], cidx[2]).evaluate(v, cidx[0])
}

/// Nearest-neighbour interpolation with ITK's coordinate type `R`: each index rounded by
/// `itk::Math::RoundHalfIntegerUp` (`round_half_to_even(2c + 0.5) >> 1`, computed in `R`). In
/// double this is [`nearest`]; in float `2c + 0.5` rounds in float, so the largest float below
/// a half-integer can round up.
#[inline]
pub fn nearest_as<T: RealElement, R: ItkReal>(v: &Volume<'_, T>, cidx: [f64; 3]) -> f64 {
    let i = cidx.map(|c| R::from_f64(c).itk_round_half_up().max(0) as usize);
    v.at(i[0], i[1], i[2])
}

/// `floor(c + 0.5)`: the truncation of `c + 0.5` for the non-negative values inside an image
/// (and both saturate to 0 below it). For doubles it equals ITK's `RoundHalfIntegerUp`
/// (tested in `larmorx_core::itk_real`).
#[inline]
fn round_half_up(c: f64) -> usize {
    (c + 0.5) as i64 as usize
}

/// [`nearest`] split into the part that depends on y and z, computed once for a row of points
/// that share them, and the part along x.
#[derive(Clone, Copy, Debug)]
pub struct NearestYz {
    offset: usize,
}

impl NearestYz {
    #[inline]
    pub fn new<T: RealElement>(v: &Volume<'_, T>, cy: f64, cz: f64) -> Self {
        NearestYz {
            offset: v.size[0] * (round_half_up(cy) + v.size[1] * round_half_up(cz)),
        }
    }

    /// The value at `(cx, cy, cz)`.
    #[inline]
    pub fn evaluate<T: RealElement>(&self, v: &Volume<'_, T>, cx: f64) -> f64 {
        v.data[self.offset + round_half_up(cx)].to_f64()
    }
}

/// ITK's 3D linear interpolation at `cidx` (inside the image, see [`is_inside`]): trilinear,
/// combining x, then y, then z as `a + (b − a)·d`. An axis is skipped when its fractional
/// distance is ≤ 0 or its upper neighbour lies beyond the last voxel (both happen within half
/// a voxel of the edges). What [`Interpolation::Linear`] evaluates, callable directly in a
/// tight loop.
#[inline]
pub fn linear<T: RealElement>(v: &Volume<'_, T>, cidx: [f64; 3]) -> f64 {
    LinearYz::new(v, cidx[1], cidx[2]).evaluate(v, cidx[0])
}

/// One axis of [`linear`]: the base index `max(floor(c), 0)` as an integer (the same as
/// `max(trunc(c), 0)` for every `c`, and a truncation is one instruction where `f64::floor`
/// is a call into the C library on baseline x86-64), the fractional distance, and whether
/// the axis is interpolated.
#[inline]
fn axis(c: f64, size: usize) -> (usize, f64, bool) {
    let b = (c as i64).max(0);
    let dist = c - b as f64;
    let base = b as usize;
    (base, dist, dist > 0.0 && base + 1 < size)
}

/// [`linear`] split into the part that depends on y and z, computed once for a row of points
/// that share them, and the part along x. The arithmetic is exactly [`linear`]'s.
#[derive(Clone, Copy, Debug)]
pub struct LinearYz {
    origin: usize,
    oy: usize,
    oz: usize,
    dy: f64,
    dz: f64,
    ay: bool,
    az: bool,
}

impl LinearYz {
    #[inline]
    pub fn new<T: RealElement>(v: &Volume<'_, T>, cy: f64, cz: f64) -> Self {
        let [nx, ny, nz] = v.size;
        let (by, dy, ay) = axis(cy, ny);
        let (bz, dz, az) = axis(cz, nz);
        LinearYz {
            origin: nx * (by + ny * bz),
            oy: if ay { nx } else { 0 },
            oz: if az { nx * ny } else { 0 },
            dy,
            dz,
            ay,
            az,
        }
    }

    /// The value at `(cx, cy, cz)`.
    #[inline]
    pub fn evaluate<T: RealElement>(&self, v: &Volume<'_, T>, cx: f64) -> f64 {
        let (bx, dx, ax) = axis(cx, v.size[0]);
        let data = v.data;
        let origin = bx + self.origin;
        let ox = usize::from(ax);
        let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
        // Along x at the (y, z) corner starting at `i`.
        let along_x = |i: usize| {
            let a = data[i].to_f64();
            if ax {
                lerp(a, data[i + ox].to_f64(), dx)
            } else {
                a
            }
        };
        // Along y, for the z corner starting at `i`.
        let along_y = |i: usize| {
            let a = along_x(i);
            if self.ay {
                lerp(a, along_x(i + self.oy), self.dy)
            } else {
                a
            }
        };
        let line0 = along_y(origin);
        if self.az {
            lerp(line0, along_y(origin + self.oz), self.dz)
        } else {
            line0
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Gaussian and label-Gaussian

/// The voxels within the cut-off of `cidx` along one axis, and their Gaussian weights
/// (ITK's `ComputeInterpolationRegion` and `ComputeErrorFunctionArray`). The ends of the
/// region, `c + 0.5 ∓ cutoff`, are computed in double and stored in the coordinate type `R`
/// before `floor` and `ceil`.
fn erf_weights<R: ItkReal>(c: f64, size: usize, scaling: f64, cutoff: f64) -> Weights {
    let begin = R::from_f64(c + 0.5 - cutoff).to_f64().floor().max(0.0) as usize;
    let end = (R::from_f64(c + 0.5 + cutoff).to_f64().ceil().max(0.0) as usize).min(size);
    let n = end.saturating_sub(begin);
    let mut t = (-0.5 - c + begin as f64) * scaling;
    let mut e_last = vnl::erf(t);
    let mut out = Weights::new(begin, n);
    for slot in out.as_mut_slice() {
        t += scaling;
        let e_now = vnl::erf(t);
        *slot = e_now - e_last;
        e_last = e_now;
    }
    out
}

/// The weights of one axis of a Gaussian interpolator's region, from voxel `begin`: on the
/// stack up to [`Weights::INLINE`] of them (no allocation per evaluation), else on the heap.
struct Weights {
    begin: usize,
    len: usize,
    inline: [f64; Weights::INLINE],
    heap: Vec<f64>,
}

impl Weights {
    const INLINE: usize = 32;

    fn new(begin: usize, len: usize) -> Self {
        Weights {
            begin,
            len,
            inline: [0.0; Weights::INLINE],
            heap: if len > Weights::INLINE {
                vec![0.0; len]
            } else {
                Vec::new()
            },
        }
    }

    fn as_slice(&self) -> &[f64] {
        if self.len > Weights::INLINE {
            &self.heap
        } else {
            &self.inline[..self.len]
        }
    }

    fn as_mut_slice(&mut self) -> &mut [f64] {
        if self.len > Weights::INLINE {
            &mut self.heap
        } else {
            &mut self.inline[..self.len]
        }
    }
}

fn gaussian_region<R: ItkReal>(
    size: [usize; 3],
    p: &GaussianParams,
    cidx: [f64; 3],
) -> [Weights; 3] {
    std::array::from_fn(|d| erf_weights::<R>(cidx[d], size[d], p.scaling[d], p.cutoff[d]))
}

#[inline(never)]
fn gaussian<T: RealElement, R: ItkReal>(
    v: &Volume<'_, T>,
    p: &GaussianParams,
    cidx: [f64; 3],
) -> f64 {
    let [wx, wy, wz] = gaussian_region::<R>(v.size, p, cidx);
    let (bx, by, bz) = (wx.begin, wy.begin, wz.begin);
    let (mut sum_me, mut sum_m) = (0.0f64, 0.0f64);
    for (k, &w2) in wz.as_slice().iter().enumerate() {
        for (j, &w1) in wy.as_slice().iter().enumerate() {
            let row = &v.data[v.size[0] * (by + j + v.size[1] * (bz + k)) + bx..];
            for (&w0, value) in wx.as_slice().iter().zip(row) {
                let w = w0 * w1 * w2;
                sum_me += value.to_f64() * w;
                sum_m += w;
            }
        }
    }
    sum_me / sum_m
}

/// Label voting: the label whose summed Gaussian weight first exceeds the running maximum, in
/// scan order (x fastest), wins.
#[inline(never)]
fn multi_label<T: RealElement, R: ItkReal>(
    v: &Volume<'_, T>,
    p: &GaussianParams,
    cidx: [f64; 3],
) -> f64 {
    let [wx, wy, wz] = gaussian_region::<R>(v.size, p, cidx);
    let (bx, by, bz) = (wx.begin, wy.begin, wz.begin);
    // (label, summed weight) in order of appearance; a few labels on the stack.
    const INLINE: usize = 16;
    let mut inline = [(0.0f64, 0.0f64); INLINE];
    let mut n_labels = 0usize;
    let mut heap: Vec<(f64, f64)> = Vec::new();
    let (mut wmax, mut vmax) = (0.0f64, 0.0f64);
    for (k, &w2) in wz.as_slice().iter().enumerate() {
        for (j, &w1) in wy.as_slice().iter().enumerate() {
            let row = &v.data[v.size[0] * (by + j + v.size[1] * (bz + k)) + bx..];
            for (&w0, value) in wx.as_slice().iter().zip(row) {
                let w = w0 * w1 * w2;
                let value = value.to_f64();
                let weights = if heap.is_empty() {
                    &mut inline[..n_labels]
                } else {
                    &mut heap[..]
                };
                // Labels compare by value, like ITK's std::map key.
                let total = match weights.iter_mut().find(|(k, _)| *k == value) {
                    Some((_, acc)) => {
                        *acc += w;
                        *acc
                    }
                    None => {
                        if heap.is_empty() && n_labels < INLINE {
                            inline[n_labels] = (value, w);
                            n_labels += 1;
                        } else {
                            if heap.is_empty() {
                                heap.extend_from_slice(&inline[..n_labels]);
                            }
                            heap.push((value, w));
                        }
                        w
                    }
                };
                if total > wmax {
                    wmax = total;
                    vmax = value;
                }
            }
        }
    }
    vmax
}

// ------------------------------------------------------------------------------------------------
// Generic label

/// For each label (ascending), the linear interpolation of its indicator image; the label with
/// the strictly highest value wins, starting from label 0 at 0. Only labels present among the
/// neighbours can be non-zero, so only those are evaluated.
#[inline(never)]
fn generic_label<T: RealElement>(v: &Volume<'_, T>, cidx: [f64; 3]) -> f64 {
    let base = cidx.map(|c| c.floor().max(0.0) as usize);
    let mut labels = BTreeMap::new();
    for dz in 0..2 {
        for dy in 0..2 {
            for dx in 0..2 {
                let (i, j, k) = (
                    (base[0] + dx).min(v.size[0] - 1),
                    (base[1] + dy).min(v.size[1] - 1),
                    (base[2] + dz).min(v.size[2] - 1),
                );
                let value = v.at(i, j, k);
                labels.insert(OrderedF64(value), ());
            }
        }
    }
    let (mut best_value, mut best_label) = (0.0f64, 0.0f64);
    for OrderedF64(label) in labels.into_keys() {
        let indicator = Volume {
            data: v.data,
            size: v.size,
        };
        let value = linear_indicator(&indicator, cidx, label);
        if value > best_value {
            best_value = value;
            best_label = label;
        }
    }
    best_label
}

/// [`linear`] applied to the indicator image `value == label`.
fn linear_indicator<T: RealElement>(v: &Volume<'_, T>, cidx: [f64; 3], label: f64) -> f64 {
    let mut base = [0usize; 3];
    let mut dist = [0.0f64; 3];
    let mut active = [false; 3];
    for d in 0..3 {
        let b = cidx[d].floor().max(0.0);
        dist[d] = cidx[d] - b;
        base[d] = b as usize;
        active[d] = dist[d] > 0.0 && base[d] + 1 < v.size[d];
    }
    let step = |d: usize, on: usize| if active[d] { base[d] + on } else { base[d] };
    let corner = |x: usize, y: usize, z: usize| {
        if v.at(step(0, x), step(1, y), step(2, z)) == label {
            1.0
        } else {
            0.0
        }
    };
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let ys: &[usize] = if active[1] { &[0, 1] } else { &[0] };
    let zs: &[usize] = if active[2] { &[0, 1] } else { &[0] };
    let mut plane = [[0.0f64; 2]; 2];
    for &z in zs {
        for &y in ys {
            let a = corner(0, y, z);
            plane[z][y] = if active[0] {
                lerp(a, corner(1, y, z), dist[0])
            } else {
                a
            };
        }
    }
    let mut line = [0.0f64; 2];
    for &z in zs {
        line[z] = if active[1] {
            lerp(plane[z][0], plane[z][1], dist[1])
        } else {
            plane[z][0]
        };
    }
    if active[2] {
        lerp(line[0], line[1], dist[2])
    } else {
        line[0]
    }
}

/// Total order on f64 label values (bit-exact equality, numeric order).
#[derive(Clone, Copy, PartialEq)]
struct OrderedF64(f64);
impl Eq for OrderedF64 {}
impl PartialOrd for OrderedF64 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for OrderedF64 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

// ------------------------------------------------------------------------------------------------
// Windowed sinc

const SINC_RADIUS: i64 = 3;

fn window(w: Window, a: f64) -> f64 {
    window_of(w, a, SINC_RADIUS)
}

/// The window function of `radius` (`HammingWindowFunction<VRadius>` and the others).
fn window_of(w: Window, a: f64, radius: i64) -> f64 {
    let r = radius as f64;
    let pi = std::f64::consts::PI;
    match w {
        Window::Cosine => math::cos(a * (pi / (2.0 * r))),
        Window::Hamming => 0.54 + 0.46 * math::cos(a * (pi / r)),
        Window::Welch => 1.0 - a * (1.0 / (r * r)) * a,
        Window::Lanczos => {
            if a == 0.0 {
                1.0
            } else {
                let z = (pi / r) * a;
                math::sin(z) / z
            }
        }
        Window::Blackman => {
            0.42 + 0.5 * math::cos(a * (pi / r)) + 0.08 * math::cos(a * (2.0 * pi / r))
        }
    }
}

fn sinc(x: f64) -> f64 {
    let px = std::f64::consts::PI * x;
    if x == 0.0 { 1.0 } else { math::sin(px) / px }
}

/// ITK's windowed sinc with radius 3: 6 taps per axis (offsets −2..=3 around
/// `Math::Floor(index)`), a delta when the index falls on a voxel, zero outside the image (or,
/// with `edge`, the nearest edge voxel), summed in neighbourhood order (x fastest) with weights
/// multiplied in axis order. Each weight is `window(x) · sinc(x)`; the window function is
/// `XWindowFunction<3, R, R>`, so its argument and its value are stored as `R` (its arithmetic
/// is double), while `sinc` is double.
#[inline(never)]
fn windowed_sinc<T: RealElement, R: ItkReal>(
    v: &Volume<'_, T>,
    w: Window,
    edge: bool,
    cidx: [f64; 3],
    floor: &IndexFloor,
) -> f64 {
    let taps = (2 * SINC_RADIUS) as usize;
    let mut base = [0i64; 3];
    let mut weights = [[0.0f64; 6]; 3];
    for d in 0..3 {
        let c = R::from_f64(cidx[d]);
        base[d] = floor.pick(c.itk_floor(), c.to_f64());
        let dist = cidx[d] - base[d] as f64;
        if dist == 0.0 {
            for (i, wt) in weights[d].iter_mut().enumerate() {
                *wt = if i as i64 == SINC_RADIUS - 1 {
                    1.0
                } else {
                    0.0
                };
            }
        } else {
            let mut x = dist + SINC_RADIUS as f64;
            for wt in weights[d].iter_mut().take(taps) {
                x -= 1.0;
                let windowed = R::from_f64(window(w, R::from_f64(x).to_f64())).to_f64();
                *wt = windowed * sinc(x);
            }
        }
    }
    let pixel = |o: [i64; 3]| -> f64 {
        let mut idx: [i64; 3] = std::array::from_fn(|d| base[d] + o[d]);
        if edge {
            for (i, &n) in idx.iter_mut().zip(&v.size) {
                *i = (*i).clamp(0, n as i64 - 1);
            }
        }
        if (0..3).all(|d| idx[d] >= 0 && idx[d] < v.size[d] as i64) {
            v.at(idx[0] as usize, idx[1] as usize, idx[2] as usize)
        } else {
            0.0
        }
    };
    let mut sum = 0.0f64;
    for oz in (1 - SINC_RADIUS)..=SINC_RADIUS {
        for oy in (1 - SINC_RADIUS)..=SINC_RADIUS {
            for ox in (1 - SINC_RADIUS)..=SINC_RADIUS {
                let mut value = pixel([ox, oy, oz]);
                value *= weights[0][(ox + SINC_RADIUS - 1) as usize];
                value *= weights[1][(oy + SINC_RADIUS - 1) as usize];
                value *= weights[2][(oz + SINC_RADIUS - 1) as usize];
                sum += value;
            }
        }
    }
    sum
}

// ------------------------------------------------------------------------------------------------
// B-spline

/// ITK's `BSplineDecompositionImageFilter::DataToCoefficients1D` of one line (in place, in
/// double) for a spline order (0 and 1: unchanged).
pub fn bspline_line_to_coefficients(line: &mut [f64], order: u32) {
    let poles = bspline::poles(order);
    if !poles.is_empty() {
        bspline::line_to_coefficients(line, &poles);
    }
}

// The arithmetic follows ITK's expression for expression (e.g. `z2n *= z2n * iz`), so the
// result rounds the same way.
#[allow(clippy::misrefactored_assign_op)]
mod bspline {
    use super::*;

    /// The z columns filtered together before they are written back (a few MiB).
    const COLUMN_BLOCK: usize = 1 << 12;

    const TOLERANCE: f64 = 1e-10;

    pub(super) fn poles(order: u32) -> Vec<f64> {
        match order {
            2 => vec![8f64.sqrt() - 3.0],
            3 => vec![3f64.sqrt() - 2.0],
            4 => vec![
                (664.0 - 438_976f64.sqrt()).sqrt() + 304f64.sqrt() - 19.0,
                (664.0 + 438_976f64.sqrt()).sqrt() - 304f64.sqrt() - 19.0,
            ],
            5 => vec![
                (135.0 / 2.0 - (17745.0f64 / 4.0).sqrt()).sqrt() + (105.0f64 / 4.0).sqrt()
                    - 13.0 / 2.0,
                (135.0 / 2.0 + (17745.0f64 / 4.0).sqrt()).sqrt()
                    - (105.0f64 / 4.0).sqrt()
                    - 13.0 / 2.0,
            ],
            _ => vec![],
        }
    }

    /// ITK's `DataToCoefficients1D` on one line (in place).
    pub(super) fn line_to_coefficients(c: &mut [f64], poles: &[f64]) {
        let n = c.len();
        if n == 1 {
            return;
        }
        let mut c0 = 1.0;
        for &z in poles {
            c0 = c0 * (1.0 - z) * (1.0 - 1.0 / z);
        }
        for v in c.iter_mut() {
            *v *= c0;
        }
        for &z in poles {
            // Initial causal coefficient.
            let horizon = (math::log(TOLERANCE) / math::log(z.abs())).ceil() as usize;
            let mut zn = z;
            if horizon < n {
                let mut sum = c[0];
                for v in c.iter().take(horizon).skip(1) {
                    sum += zn * v;
                    zn *= z;
                }
                c[0] = sum;
            } else {
                let iz = 1.0 / z;
                // the correctly rounded pow (rule 5): glibc 2.35's, so ITK's on Linux, on all 91
                // (pole, line length) pairs that reach here (the `libm` crate's differed on 6:
                // orders 4 and 5, lines of 12, 13, 17, 20 and 21 samples)
                let mut z2n = math::pow(z, (n - 1) as f64);
                let mut sum = c[0] + z2n * c[n - 1];
                z2n *= z2n * iz;
                for v in c.iter().take(n - 1).skip(1) {
                    sum += (zn + z2n) * v;
                    zn *= z;
                    z2n *= iz;
                }
                c[0] = sum / (1.0 - zn * zn);
            }
            for i in 1..n {
                c[i] += z * c[i - 1];
            }
            // Initial anti-causal coefficient.
            c[n - 1] = (z / (z * z - 1.0)) * (z * c[n - 2] + c[n - 1]);
            for i in (0..n - 1).rev() {
                c[i] = z * (c[i + 1] - c[i]);
            }
        }
    }

    /// The B-spline coefficients of a volume (ITK's `BSplineDecompositionImageFilter`): the 1D
    /// filter along x, then y, then z, each line independently.
    pub(super) fn coefficients<T: RealElement>(v: &Volume<'_, T>, order: u32) -> Vec<f64> {
        let [nx, ny, nz] = v.size;
        let mut c: Vec<f64> = v.data.iter().map(|x| x.to_f64()).collect();
        let poles = poles(order);
        if poles.is_empty() {
            return c;
        }
        // x lines are contiguous.
        c.par_chunks_mut(nx)
            .for_each(|line| line_to_coefficients(line, &poles));
        // y lines: within each z plane, gather, filter, scatter.
        c.par_chunks_mut(nx * ny).for_each(|plane| {
            let mut line = vec![0.0; ny];
            for i in 0..nx {
                for (j, v) in line.iter_mut().enumerate() {
                    *v = plane[i + nx * j];
                }
                line_to_coefficients(&mut line, &poles);
                for (j, v) in line.iter().enumerate() {
                    plane[i + nx * j] = *v;
                }
            }
        });
        // z lines: across planes; columns of the (x, y) plane in parallel, a block of them at a
        // time (all of them at once held a second copy of the volume: on a 7 T head, 140 MB
        // more than ITK, the user's memory rule of 2026-10-25). Each column is independent: the
        // values are the same.
        let plane = nx * ny;
        let mut start = 0;
        while start < plane {
            let end = (start + COLUMN_BLOCK).min(plane);
            let columns: Vec<Vec<f64>> = (start..end)
                .into_par_iter()
                .map(|xy| {
                    let mut line: Vec<f64> = (0..nz).map(|k| c[xy + plane * k]).collect();
                    line_to_coefficients(&mut line, &poles);
                    line
                })
                .collect();
            for (xy, line) in (start..end).zip(columns) {
                for (k, v) in line.into_iter().enumerate() {
                    c[xy + plane * k] = v;
                }
            }
            start = end;
        }
        c
    }

    pub(super) fn weights(order: u32, x: f64, first: i64) -> [f64; 6] {
        let mut w = [0.0f64; 6];
        match order {
            0 => w[0] = 1.0,
            1 => {
                let t = x - first as f64;
                w[1] = t;
                w[0] = 1.0 - t;
            }
            2 => {
                let t = x - (first + 1) as f64;
                w[1] = 0.75 - t * t;
                w[2] = 0.5 * (t - w[1] + 1.0);
                w[0] = 1.0 - w[1] - w[2];
            }
            3 => {
                let t = x - (first + 1) as f64;
                w[3] = (1.0 / 6.0) * t * t * t;
                w[0] = (1.0 / 6.0) + 0.5 * t * (t - 1.0) - w[3];
                w[2] = t + w[0] - 2.0 * w[3];
                w[1] = 1.0 - w[0] - w[2] - w[3];
            }
            4 => {
                let t = x - (first + 2) as f64;
                let t2 = t * t;
                let tt = (1.0 / 6.0) * t2;
                w[0] = 0.5 - t;
                w[0] *= w[0];
                w[0] *= (1.0 / 24.0) * w[0];
                let t0 = t * (tt - 11.0 / 24.0);
                let t1 = 19.0 / 96.0 + t2 * (0.25 - tt);
                w[1] = t1 + t0;
                w[3] = t1 - t0;
                w[4] = w[0] + t0 + 0.5 * t;
                w[2] = 1.0 - w[0] - w[1] - w[3] - w[4];
            }
            5 => {
                let mut t = x - (first + 2) as f64;
                let mut t2 = t * t;
                w[5] = (1.0 / 120.0) * t * t2 * t2;
                t2 -= t;
                let t4 = t2 * t2;
                t -= 0.5;
                let tt = t2 * (t2 - 3.0);
                w[0] = (1.0 / 24.0) * (1.0 / 5.0 + t2 + t4) - w[5];
                let mut t0 = (1.0 / 24.0) * (t2 * (t2 - 5.0) + 46.0 / 5.0);
                let mut t1 = (-1.0 / 12.0) * t * (tt + 4.0);
                w[2] = t0 + t1;
                w[3] = t0 - t1;
                t0 = (1.0 / 16.0) * (9.0 / 5.0 - tt);
                t1 = (1.0 / 24.0) * t * (t4 - t2 - 5.0);
                w[1] = t0 + t1;
                w[4] = t0 - t1;
            }
            _ => unreachable!("order checked when building"),
        }
        w
    }

    /// ITK's B-spline evaluation: support from `floor(float(x) + ½·even)`, weights per axis,
    /// mirror boundaries, then the sum over the support with x fastest.
    #[inline(never)]
    pub(super) fn evaluate(
        coefficients: &[f64],
        size: [usize; 3],
        order: u32,
        cidx: [f64; 3],
        mirror: &BSplineMirror,
    ) -> f64 {
        let n = order as usize + 1;
        let half: f32 = if order & 1 == 1 { 0.0 } else { 0.5 };
        let mut index = [[0usize; 6]; 3];
        let mut inside = [[true; 6]; 3];
        let mut w = [[0.0f64; 6]; 3];
        let (mut beyond, mut outside) = (false, false);
        for d in 0..3 {
            let first = ((cidx[d] as f32) + half).floor() as i64 - i64::from(order / 2);
            w[d] = weights(order, cidx[d], first);
            for (k, slot) in index[d].iter_mut().take(n).enumerate() {
                let (i, twice) = mirror.index(first + k as i64, size[d]);
                beyond |= twice;
                match i {
                    Some(i) => *slot = i,
                    None => {
                        inside[d][k] = false;
                        outside = true;
                    }
                }
            }
        }
        if beyond {
            mirror.count();
        }
        let (nx, ny) = (size[0], size[1]);
        let mut sum = 0.0f64;
        for kz in 0..n {
            for ky in 0..n {
                for kx in 0..n {
                    let weight = w[0][kx] * w[1][ky] * w[2][kz];
                    // ITK-98, reproduced: a read outside the coefficient image is 0 here.
                    let c = if outside && !(inside[0][kx] && inside[1][ky] && inside[2][kz]) {
                        0.0
                    } else {
                        coefficients[index[0][kx] + nx * (index[1][ky] + ny * index[2][kz])]
                    };
                    sum += weight * c;
                }
            }
        }
        sum
    }
}

#[cfg(test)]
mod tests;
