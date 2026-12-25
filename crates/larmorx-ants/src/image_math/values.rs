// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on voxel values and their statistics (`ImageMath_Templates.hxx`,
//! ANTs v2.6.5): `Byte` ([`byte_image`]), `WindowImage` ([`window_image`]), `SigmoidImage`
//! ([`sigmoid`]), `FlattenImage` ([`flatten`]), `Finite` ([`replace_non_finite`]),
//! `CorruptImage` ([`corrupt`]), `PValueImage` ([`p_values`]), `PearsonCorrelation`
//! ([`pearson_correlation`]), `CountVoxelDifference` ([`voxel_differences`]), `MajorityVoting`
//! ([`majority_vote`]), `MostLikely` ([`most_likely`]), `AverageLabels` ([`label_fractions`]),
//! `NeighborhoodStats` ([`neighborhood_statistic`]) and `CorrelationUpdate`
//! ([`correlation_update`]).

use std::sync::atomic::{AtomicUsize, Ordering};

use larmorx_core::defects::{self, Notice, Notices, UpstreamDefects};
use larmorx_core::glibc_random::GlibcRandom;
use larmorx_core::{math, parallel};
use larmorx_image::discrete_gaussian::{DiscreteGaussianOptions, discrete_gaussian};
use larmorx_image::intensity::rescale_intensity_u8;
use larmorx_image::moving_histogram::{Kernel, Tally, lines_lose_their_place, walk};
use larmorx_image::{FilterError, VolumeRef, strides, t_distribution};
use rayon::prelude::*;

use crate::cli::cstd::format_g;

const CHUNK: usize = 1 << 16;

/// `v` mapped voxel by voxel in parallel.
fn map<T: Copy + Sync, U: Send>(
    v: &[T],
    n_threads: usize,
    f: impl Fn(T) -> U + Sync + Send,
) -> Result<Vec<U>, FilterError> {
    Ok(parallel::with_threads(n_threads, || {
        v.par_iter().with_min_len(CHUNK).map(|&x| f(x)).collect()
    })?)
}

/// `Byte` (`ByteImage`): the image's range stretched to 0 to 255 and truncated
/// (`RescaleIntensityImageFilter<float, unsigned char>`).
pub fn byte_image(data: &[f32], n_threads: usize) -> Result<Vec<u8>, FilterError> {
    rescale_intensity_u8(data, 0, 255, n_threads)
}

/// `WindowImage` (`IntensityWindowingImageFilter<float, float>`): values below `window.0`
/// become `output.0`, values above `window.1` `output.1`, the others are mapped linearly in
/// double.
pub fn window_image(
    data: &[f32],
    window: (f32, f32),
    output: (f32, f32),
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let scale =
        (f64::from(output.1) - f64::from(output.0)) / (f64::from(window.1) - f64::from(window.0));
    let shift = f64::from(output.0) - f64::from(window.0) * scale;
    map(data, n_threads, |x| {
        if x < window.0 {
            output.0
        } else if x > window.1 {
            output.1
        } else {
            (f64::from(x) * scale + shift) as f32
        }
    })
}

/// `SigmoidImage` (`SigmoidImageFilter`, output 0 to 1): `1 / (1 + exp(−(v − beta) / alpha))`
/// in double.
pub fn sigmoid(
    data: &[f32],
    alpha: f64,
    beta: f64,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    map(data, n_threads, |v| {
        let x = (f64::from(v) - beta) / alpha;
        let e = 1.0 / (1.0 + math::exp(-x));
        // (maximum − minimum) · e + minimum, with 1 and 0.
        (1.0 * e + 0.0) as f32
    })
}

/// `FlattenImage`: values above `fraction` of the image's maximum become that value. The
/// maximum is searched from −1e9, as ANTs does.
pub fn flatten(data: &[f32], fraction: f32, n_threads: usize) -> Result<Vec<f32>, FilterError> {
    let max = parallel::with_threads(n_threads, || {
        data.par_iter()
            .with_min_len(CHUNK)
            .fold(|| -1.0e9f32, |m, &v| if v > m { v } else { m })
            .reduce(|| -1.0e9f32, |a, b| if b > a { b } else { a })
    })?;
    let limit = max * fraction;
    map(data, n_threads, |v| if v > limit { limit } else { v })
}

/// `Finite`: NaN and infinite values become `value`, in place.
pub fn replace_non_finite(
    data: &mut [f32],
    value: f32,
    n_threads: usize,
) -> Result<(), FilterError> {
    Ok(parallel::with_threads(n_threads, || {
        data.par_iter_mut().with_min_len(CHUNK).for_each(|v| {
            if !v.is_finite() {
                *v = value;
            }
        });
    })?)
}

/// `CorruptImage`: adds uniform noise in `[−noise / 2, noise / 2)` drawn from C's `rand()`,
/// which ANTs never seeds (glibc's stream of seed 1, the same in every run), then smooths with
/// a Gaussian of variance `smooth` in voxels² when that is above 0
/// (`DiscreteGaussianImageFilter` without the image spacing, maximum error 0.01).
pub fn corrupt(
    mut noisy: Vec<f32>,
    size: &[usize],
    spacing: &[f64],
    noise: f32,
    smooth: f32,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<(Vec<f32>, Vec<Notice>), FilterError> {
    let mut rng = GlibcRandom::seeded(1);
    for v in noisy.iter_mut() {
        let r = f64::from(rng.rand()) / 2_147_483_648.0 - 0.5;
        *v += r as f32 * noise;
    }
    let mut notices = Notices::new(mode);
    if smooth > 0.0 {
        let d = size.len();
        let mut options = DiscreteGaussianOptions::new(d, f64::from(smooth));
        options.maximum_error = vec![f64::from(0.01f32); d];
        options.use_image_spacing = false;
        options.upstream_defects = mode;
        if !options.overflowing_axes(spacing).is_empty() {
            notices.add(
                &defects::ANTS_14,
                if mode.fix() {
                    format!(
                        "a variance of {smooth} voxels squared: the kernel is computed without \
                         the overflow; ANTs writes NaN everywhere"
                    )
                } else {
                    format!(
                        "a variance of {smooth} voxels squared gives NaN everywhere, as in ANTs"
                    )
                },
            );
        }
        let volume = VolumeRef::new(&noisy, size, spacing);
        noisy = discrete_gaussian(volume, &options, n_threads)?;
    }
    Ok((noisy, notices.into_vec()))
}

/// `PValueImage`: the one-sided p-value of each voxel's t statistic with `dof` degrees of
/// freedom (`itk::Statistics::TDistribution`); 0 stays 0, NaN and infinities become 0.
///
/// ANTs takes `1 − CDF(t)` only from `t = 1` on and `CDF(t)` below, so a `t` between 0 and 1
/// gets 0.5 to 0.84 instead of 0.5 down to 0.16 (ANTS-167): reproduced with
/// [`UpstreamDefects::Reproduce`], `1 − CDF(t)` for every positive `t` otherwise. In place.
pub fn p_values(
    data: &mut [f32],
    dof: u32,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<Vec<Notice>, FilterError> {
    let mut notices = Notices::new(mode);
    // The t values between 0 and 1 whose two readings differ (at a tiny t both are 0.5).
    let between = AtomicUsize::new(0);
    parallel::with_threads(n_threads, || {
        data.par_iter_mut().with_min_len(1 << 10).for_each(|v| {
            let t = *v;
            if !t.is_finite() {
                *v = 0.0;
            } else if t != 0.0 {
                // ANTs leaves a zero as it is (its sign too).
                let cdf = t_distribution::cdf(f64::from(t), u64::from(dof));
                let (lower, upper) = (cdf as f32, (1.0 - cdf) as f32);
                let (ants, own) = if t >= 1.0 {
                    (upper, upper)
                } else if t > 0.0 {
                    (lower, upper)
                } else {
                    (lower, lower)
                };
                if ants != own {
                    between.fetch_add(1, Ordering::Relaxed);
                }
                *v = if mode.fix() { own } else { ants };
            }
        });
    })?;
    let between = between.into_inner();
    if between > 0 {
        notices.add(
            &defects::ANTS_167,
            if mode.fix() {
                format!(
                    "{between} t value(s) between 0 and 1 get the upper tail's probability; \
                     ANTs gives them 1 minus it"
                )
            } else {
                format!(
                    "{between} t value(s) between 0 and 1 get 1 minus the upper tail's \
                     probability, as in ANTs"
                )
            },
        );
    }
    Ok(notices.into_vec())
}

/// `PearsonCorrelation`: the correlation of `a` and `b` over the voxels where `mask` is
/// positive (`None`: every voxel), in memory order, printed as a float. ANTs keeps every sum
/// in float (ANTS-172): with [`UpstreamDefects::Reproduce`] so does this; otherwise the sums
/// are double. Without a voxel, or with a constant image, it is NaN (or infinite) as in ANTs:
/// x86-64's NaN, whose sign prints.
pub fn pearson_correlation(
    a: &[f32],
    b: &[f32],
    mask: Option<&[f32]>,
    mode: UpstreamDefects,
) -> (f32, Vec<Notice>) {
    macro_rules! correlation {
        ($t:ty) => {{
            let (mut xmean, mut ymean) = (0.0 as $t, 0.0 as $t);
            let (mut xsquared, mut ysquared, mut product, mut k) =
                (0.0 as $t, 0.0 as $t, 0.0 as $t, 0.0 as $t);
            for (i, (&x, &y)) in a.iter().zip(b).enumerate() {
                if mask.is_none_or(|m| m[i] > 0.0) {
                    let (x, y) = (<$t>::from(x), <$t>::from(y));
                    k += 1.0;
                    xmean += x;
                    xsquared += x * x;
                    ymean += y;
                    ysquared += y * y;
                    product += x * y;
                }
            }
            xmean /= k;
            ymean /= k;
            let r = (product - k * xmean * ymean)
                / ((xsquared - (k * xmean * xmean)).sqrt()
                    * (ysquared - (k * ymean * ymean)).sqrt());
            // Every NaN here is an invalid operation's, whose sign x86-64 sets.
            (if r.is_nan() { -<$t>::NAN.abs() } else { r }) as f32
        }};
    }
    let (ants, own) = (correlation!(f32), correlation!(f64));
    let shown = [ants, own].map(|v| format_g(f64::from(v)));
    let mut notices = Notices::new(mode);
    if shown[0] != shown[1] {
        notices.add(&defects::ANTS_172, sums_detail(mode, &shown[1], &shown[0]));
    }
    (if mode.fix() { own } else { ants }, notices.into_vec())
}

/// What ANTS-172 changed: `own` with sums in double, `ants` with sums in float.
fn sums_detail(mode: UpstreamDefects, own: &str, ants: &str) -> String {
    if mode.fix() {
        format!("summed in double: {own}; ANTs, in single precision, gives {ants}")
    } else {
        format!("summed in single precision as in ANTs: {ants} (in double: {own})")
    }
}

/// What `CountVoxelDifference` writes: the sum of `|a − b|` over the mask, that per voxel and
/// the sum of the negative differences per voxel, both times 100.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoxelDifferences {
    pub error: f32,
    pub percent: f32,
    pub negative_percent: f32,
}

impl VoxelDifferences {
    /// The line ANTs writes.
    pub fn text(&self) -> String {
        let g = |v: f32| format_g(f64::from(v));
        format!(
            " Err  : {} %ER  : {} NER  : {}\n",
            g(self.error),
            g(self.percent),
            g(self.negative_percent)
        )
    }
}

/// `CountVoxelDifference`: the differences of `a` and `b` where `mask` is positive, in memory
/// order, summed in float with [`UpstreamDefects::Reproduce`] as ANTs does and in double
/// otherwise (ANTS-172).
pub fn voxel_differences(
    a: &[f32],
    b: &[f32],
    mask: &[f32],
    mode: UpstreamDefects,
) -> (VoxelDifferences, Vec<Notice>) {
    macro_rules! differences {
        ($t:ty) => {{
            let (mut error, mut negative, mut n) = (0.0 as $t, 0.0 as $t, 0u64);
            for ((&x, &y), &m) in a.iter().zip(b).zip(mask) {
                if m > 0.0 {
                    let d = <$t>::from(x) - <$t>::from(y);
                    error += d.abs();
                    if d < 0.0 {
                        negative += d;
                    }
                    n += 1;
                }
            }
            let n = n.max(1) as $t;
            VoxelDifferences {
                error: error as f32,
                percent: (error / n * 100.0) as f32,
                negative_percent: (negative / n * 100.0) as f32,
            }
        }};
    }
    let (ants, own) = (differences!(f32), differences!(f64));
    let mut notices = Notices::new(mode);
    let shown = [ants, own].map(|v| v.text().trim().to_owned());
    if shown[0] != shown[1] {
        notices.add(&defects::ANTS_172, sums_detail(mode, &shown[1], &shown[0]));
    }
    (if mode.fix() { own } else { ants }, notices.into_vec())
}

/// `MajorityVoting`: at each voxel the label most of `images` have; of labels with as many
/// votes, the one that reached them first in the images' order. With `fraction`, a voxel whose
/// winner has a smaller share of the votes keeps 0 and is marked 1 in the second result. ANTs
/// counts a negative label's votes outside its array (ANTS-186); here it is a label like any
/// other.
pub fn majority_vote(
    images: &[&[i32]],
    fraction: Option<f32>,
    n_threads: usize,
) -> Result<(Vec<i32>, Vec<i32>), FilterError> {
    let n = images.first().map_or(0, |v| v.len());
    let count = images.len();
    let pairs: Vec<(i32, i32)> = parallel::with_threads(n_threads, || {
        (0..n)
            .into_par_iter()
            .with_min_len(1 << 14)
            .map_init(
                || Vec::with_capacity(count),
                |votes: &mut Vec<(i32, u64)>, i| {
                    votes.clear();
                    let (mut most, mut winner) = (0u64, 0i32);
                    for image in images {
                        let label = image[i];
                        let k = match votes.iter_mut().find(|v| v.0 == label) {
                            Some(v) => {
                                v.1 += 1;
                                v.1
                            }
                            None => {
                                votes.push((label, 1));
                                1
                            }
                        };
                        if k > most {
                            most = k;
                            winner = label;
                        }
                    }
                    match fraction {
                        Some(f) if f.is_nan() || (most as f32 / count as f32) < f => (0, 1),
                        _ => (winner, 0),
                    }
                },
            )
            .collect()
    })?;
    Ok(pairs.into_iter().unzip())
}

/// `MostLikely`, one probability image after the other: the number (from 1) of the image with
/// the largest value at each voxel among those above the threshold and above 0; 0 where there is
/// none. Of equal values the first image's wins.
#[derive(Clone, Debug)]
pub struct MostLikely {
    threshold: f32,
    best: Vec<f32>,
    labels: Vec<i32>,
    images: i32,
}

impl MostLikely {
    pub fn new(voxels: usize, threshold: f32) -> Self {
        MostLikely {
            threshold,
            best: vec![0.0; voxels],
            labels: vec![0; voxels],
            images: 0,
        }
    }

    /// The next image.
    pub fn add(&mut self, image: &[f32], n_threads: usize) -> Result<(), FilterError> {
        self.images += 1;
        let (number, threshold) = (self.images, self.threshold);
        Ok(parallel::with_threads(n_threads, || {
            self.best
                .par_iter_mut()
                .with_min_len(CHUNK)
                .zip(&mut self.labels)
                .zip(image)
                .for_each(|((best, label), &v)| {
                    if v > threshold && v > *best {
                        *best = v;
                        *label = number;
                    }
                });
        })?)
    }

    /// The label of each voxel.
    pub fn labels(self) -> Vec<i32> {
        self.labels
    }
}

/// `AverageLabels`: for the labels 1 to the largest, the share of `images` that have the label
/// at each voxel, summed in float in the images' order (`1 / count` each).
pub fn label_fractions(images: &[&[i32]], n_threads: usize) -> Result<Vec<Vec<f32>>, FilterError> {
    let largest = images
        .iter()
        .flat_map(|v| v.iter().copied())
        .max()
        .unwrap_or(0)
        .max(0);
    let step = 1.0 / images.len() as f32;
    Ok(parallel::with_threads(n_threads, || {
        (1..=largest)
            .into_par_iter()
            .map(|label| {
                let mut out = vec![0.0f32; images[0].len()];
                for image in images {
                    for (o, &l) in out.iter_mut().zip(*image) {
                        if l == label {
                            *o += step;
                        }
                    }
                }
                out
            })
            .collect()
    })?)
}

/// The statistics of `NeighborhoodStats`, by their number on the command line
/// (`itk::Function::TextureHistogram`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeighborhoodStatistic {
    Mean,
    Minimum,
    Maximum,
    Variance,
    Sigma,
    Skewness,
    Kurtosis,
    Entropy,
}

impl NeighborhoodStatistic {
    pub const ALL: [NeighborhoodStatistic; 8] = [
        Self::Mean,
        Self::Minimum,
        Self::Maximum,
        Self::Variance,
        Self::Sigma,
        Self::Skewness,
        Self::Kurtosis,
        Self::Entropy,
    ];

    /// Statistic `n` (0 to 7).
    pub fn from_number(n: u32) -> Option<Self> {
        Self::ALL.get(n as usize).copied()
    }
}

/// The distinct values of a neighbourhood in ascending order with their counts: ITK's
/// `std::map<float, size_t>`.
#[derive(Default)]
struct Counts {
    values: Vec<(f32, u64)>,
    total: u64,
    /// `−p · ln p` for `p = k / total`, by total and then by count: made when a total first
    /// comes, for boxes of at most [`Counts::TABLE`] voxels.
    entropy: Vec<Vec<f64>>,
}

impl Counts {
    const TABLE: u64 = 4096;

    /// `−p · ln p` for a value that is there `k` times.
    fn entropy_term(k: u64, total: u64) -> f64 {
        let p = k as f64 / total as f64;
        -p * math::log(p)
    }

    /// The entropy of the box, summed over its values in ascending order.
    fn entropy(&mut self) -> f64 {
        let total = self.total;
        // More of one value than there are: only where ITK has lost count (`Texture`).
        let more = self.values.iter().any(|e| e.1 > total);
        if total > Self::TABLE || more {
            let term = |e: &(f32, u64)| Self::entropy_term(e.1, total);
            return self.values.iter().map(term).fold(0.0, |s, t| s + t);
        }
        if self.entropy.len() <= total as usize {
            self.entropy.resize(total as usize + 1, Vec::new());
        }
        let table = &mut self.entropy[total as usize];
        if table.is_empty() {
            table.push(0.0);
            table.extend((1..=total).map(|k| Self::entropy_term(k, total)));
        }
        let table = &self.entropy[total as usize];
        self.values
            .iter()
            .fold(0.0, |s, &(_, k)| s + table[k as usize])
    }

    fn add(&mut self, v: f32) {
        self.total += 1;
        let at = self.values.partition_point(|e| e.0 < v);
        match self.values.get_mut(at) {
            Some(e) if e.0 == v => e.1 += 1,
            _ => self.values.insert(at, (v, 1)),
        }
    }

    fn remove(&mut self, v: f32) {
        self.total -= 1;
        let at = self.values.partition_point(|e| e.0 < v);
        self.values[at].1 -= 1;
        if self.values[at].1 == 0 {
            self.values.remove(at);
        }
    }

    /// `TextureHistogram::GetValue`, one statistic of its eight, in its expressions' order.
    fn statistic(&mut self, which: NeighborhoodStatistic) -> f64 {
        use NeighborhoodStatistic as S;
        match which {
            S::Minimum => return f64::from(self.values[0].0),
            S::Maximum => return f64::from(self.values[self.values.len() - 1].0),
            S::Entropy => return self.entropy(),
            _ => {}
        }
        let (mut sum, mut sum2, mut sum3, mut sum4) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for &(v, k) in &self.values {
            let v = f64::from(v);
            let mut t = v * k as f64;
            sum += t;
            t *= v;
            sum2 += t;
            t *= v;
            sum3 += t;
            t *= v;
            sum4 += t;
        }
        let icount = 1.0 / self.total as f64;
        let mean = sum * icount;
        // `count − 1` is ITK's size_t: 0 for one voxel, so the variance is 0 / 0.
        let variance = (sum2 - (sum * sum * icount)) / self.total.wrapping_sub(1) as f64;
        let sigma = variance.sqrt();
        match which {
            S::Mean => mean,
            S::Variance => variance,
            S::Sigma => sigma,
            S::Skewness if (variance * sigma).abs() > f64::MIN_POSITIVE => {
                ((sum3 - 3.0 * mean * sum2) * icount + 2.0 * mean * mean * mean)
                    / (variance * sigma)
            }
            S::Kurtosis if variance.abs() > f64::MIN_POSITIVE => {
                (sum4 * icount
                    + mean
                        * (-4.0 * sum3 * icount + mean * (6.0 * sum2 * icount - 3.0 * mean * mean)))
                    / (variance * variance)
                    - 3.0
            }
            _ => 0.0,
        }
    }
}

/// `TextureHistogram` as ITK's moving histogram drives it where it goes wrong: a value that is not
/// there is removed all the same.
///
/// `RemovePixel` does not look whether `std::map::find` found the value. The end of the map then
/// stands for it, and the count "behind" it is, in memory, the histogram's own number of voxels,
/// which so goes down twice. When that makes it 0, the map erases its own end: the program dies.
#[derive(Clone, Default)]
struct Texture {
    values: Vec<(f32, u64)>,
    /// `m_Count`.
    count: u64,
    dead: bool,
}

impl Texture {
    /// `std::map::find`: the place of `v`, or of the first value for a NaN, which is neither less nor
    /// greater than any; likewise a NaN that came first is found for every value.
    fn find(&self, v: f32) -> Result<usize, usize> {
        let before = |e: &(f32, u64)| e.0 < v;
        let at = self.values.partition_point(before);
        match self.values.get(at) {
            Some(e) if !matches!(v.partial_cmp(&e.0), Some(std::cmp::Ordering::Less)) => Ok(at),
            _ => Err(at),
        }
    }
}

impl Tally for Texture {
    fn add(&mut self, value: f32) {
        self.count = self.count.wrapping_add(1);
        match self.find(value) {
            Ok(at) => self.values[at].1 += 1,
            Err(at) => self.values.insert(at, (value, 1)),
        }
    }

    fn remove(&mut self, value: f32) {
        match self.find(value) {
            Ok(at) => {
                self.values[at].1 -= 1;
                if self.values[at].1 == 0 {
                    self.values.remove(at);
                }
            }
            Err(_) => {
                self.count = self.count.wrapping_sub(1);
                self.dead |= self.count == 0;
            }
        }
        self.count = self.count.wrapping_sub(1);
    }

    fn dead(&self) -> bool {
        self.dead
    }
}

/// The result of [`neighborhood_statistic`].
#[derive(Clone, Debug, Default)]
pub struct NeighborhoodStatistics {
    pub data: Vec<f32>,
    /// The voxels where ANTs gives another value ([`UpstreamDefects::Reproduce`] gives it too), or
    /// `None` where it dies instead, which nothing here reproduces.
    pub differing: Option<usize>,
    /// Why: the histogram of a wrong place on a thin image (ITK-169), or NaN (ITK-170).
    pub lost_lines: bool,
    pub nan: bool,
}

/// `NeighborhoodStats` (ANTs' `NeighborhoodFirstOrderStatisticsImageFilter`): `which` statistic
/// of the voxels within `radius` of each voxel along every axis (a box), those outside the
/// image left out. The variance of a single voxel is 0 / 0, NaN as in ANTs. Of `−0` and `+0`
/// in one neighbourhood the minimum and maximum give the one that entered ITK's moving histogram
/// first.
///
/// On an image one voxel wide ITK's histogram belongs to another place
/// ([`lines_lose_their_place`]), and it loses count of NaN. [`UpstreamDefects::Fix`]: the statistic
/// of the box, NaN where the box holds one.
pub fn neighborhood_statistics(
    input: VolumeRef<'_, f32>,
    which: NeighborhoodStatistic,
    radius: usize,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<NeighborhoodStatistics, FilterError> {
    use NeighborhoodStatistic as S;
    let lost_lines = lines_lose_their_place(input.size);
    let nan = input.data.iter().any(|v| v.is_nan());
    let signed = matches!(which, S::Minimum | S::Maximum)
        && input.data.iter().any(|v| *v == 0.0 && v.is_sign_negative());
    if !(lost_lines || nan || signed) {
        return Ok(NeighborhoodStatistics {
            data: neighborhood_statistic(input, which, radius, n_threads)?,
            differing: Some(0),
            ..Default::default()
        });
    }
    // No voxel is further away than the image is long.
    let reach = radius.min(input.size.iter().copied().max().unwrap_or(0));
    let kernel = Kernel::new(input.size.len(), reach, |_| true);
    let mut counts = Counts::default();
    let walked = walk(
        input.data,
        input.size,
        &kernel,
        None,
        Texture::default(),
        |t| {
            // An empty map's last value is behind a null pointer.
            t.dead |= t.values.is_empty();
            if t.dead {
                return 0.0;
            }
            counts.values.clone_from(&t.values);
            counts.total = t.count;
            counts.statistic(which) as f32
        },
    );
    if !(lost_lines || nan) {
        if let Some(data) = walked {
            return Ok(NeighborhoodStatistics {
                data,
                differing: Some(0),
                ..Default::default()
            });
        }
        unreachable!("every value removed was there");
    }
    let mut fixed = if nan {
        let whole: Vec<f32> = input
            .data
            .iter()
            .map(|v| if v.is_nan() { 0.0 } else { *v })
            .collect();
        let whole = VolumeRef::new(&whole, input.size, input.spacing);
        let mut fixed = neighborhood_statistic(whole, which, radius, n_threads)?;
        let there: Vec<f32> = input.data.iter().map(|v| f32::from(v.is_nan())).collect();
        let there = VolumeRef::new(&there, input.size, input.spacing);
        let there = neighborhood_statistic(there, S::Maximum, radius, n_threads)?;
        for (f, t) in fixed.iter_mut().zip(&there) {
            if *t > 0.0 {
                *f = f32::NAN;
            }
        }
        fixed
    } else {
        neighborhood_statistic(input, which, radius, n_threads)?
    };
    let differing = walked.as_ref().map(|w| {
        w.iter()
            .zip(&fixed)
            .filter(|(a, b)| a != b && !(a.is_nan() && b.is_nan()))
            .count()
    });
    if let (Some(walked), false) = (walked, mode.fix()) {
        fixed = walked;
    }
    Ok(NeighborhoodStatistics {
        data: fixed,
        differing,
        lost_lines,
        nan,
    })
}

/// [`neighborhood_statistics`] of an image without NaN, computed row by row; of `−0` and `+0` the
/// minimum and maximum give `+0`.
fn neighborhood_statistic(
    input: VolumeRef<'_, f32>,
    which: NeighborhoodStatistic,
    radius: usize,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let size = input.size;
    let d = size.len();
    let stride = strides(size);
    let nx = size[0];
    if input.data.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = vec![0.0f32; input.data.len()];
    parallel::with_threads(n_threads, || {
        out.par_chunks_mut(nx).enumerate().for_each_init(
            || (Vec::<usize>::new(), Counts::default()),
            |(rows, counts), (row, dst)| {
                // The starts of the rows of the box around this row, clipped to the image.
                rows.clear();
                rows.push(0);
                let mut rest = row;
                for axis in 1..d {
                    let i = rest % size[axis];
                    rest /= size[axis];
                    let lo = i.saturating_sub(radius);
                    let hi = (i + radius).min(size[axis] - 1);
                    let step = stride[axis];
                    let before = std::mem::take(rows);
                    rows.extend((lo..=hi).flat_map(|j| before.iter().map(move |&r| r + j * step)));
                }
                counts.values.clear();
                counts.total = 0;
                // Adding zero turns −0 into +0: one key either way, as in ITK's map.
                let at = |r: usize, x: usize| input.data[r + x] + 0.0;
                for x in 0..=radius.min(nx - 1) {
                    for &r in rows.iter() {
                        counts.add(at(r, x));
                    }
                }
                for (x, o) in dst.iter_mut().enumerate() {
                    if x > 0 {
                        if x + radius < nx {
                            for &r in rows.iter() {
                                counts.add(at(r, x + radius));
                            }
                        }
                        if x > radius {
                            for &r in rows.iter() {
                                counts.remove(at(r, x - radius - 1));
                            }
                        }
                    }
                    let v = counts.statistic(which) as f32;
                    *o = v;
                }
            },
        );
    })?;
    Ok(out)
}

/// `CorrelationUpdate`: where either image is positive, more than `radius` voxels from every
/// border, `(a − b)` minus its mean over the box of `radius` (summed in float in memory
/// order); 0 elsewhere.
pub fn correlation_update(
    a: &[f32],
    b: &[f32],
    size: &[usize],
    radius: usize,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let d = size.len();
    let stride = strides(size);
    let nx = size[0];
    let width = 2 * radius + 1;
    let count = width.pow(d as u32) as f32;
    let mut out = vec![0.0f32; a.len()];
    if size.iter().any(|&n| n < 2 * radius + 2) || a.is_empty() {
        return Ok(out);
    }
    // ANTs' borders: `radius + 1` to `size − radius − 1`.
    let inside = |i: usize, axis: usize| i > radius && i < size[axis] - radius;
    // The rows of the box, as offsets before the centre's row.
    let mut rows = vec![0isize];
    for &step in &stride[1..] {
        let before = std::mem::take(&mut rows);
        let r = radius as isize;
        rows.extend((-r..=r).flat_map(|j| before.iter().map(move |&o| o + j * step as isize)));
    }
    parallel::with_threads(n_threads, || {
        out.par_chunks_mut(nx).enumerate().for_each(|(row, dst)| {
            let mut rest = row;
            for (axis, &n) in size.iter().enumerate().skip(1) {
                if !inside(rest % n, axis) {
                    return;
                }
                rest /= n;
            }
            for (x, o) in dst.iter_mut().enumerate() {
                let c = row * nx + x;
                if !inside(x, 0) || !(a[c] > 0.0 || b[c] > 0.0) {
                    continue;
                }
                let mut diff = 0.0f32;
                for &r in &rows {
                    let start = (c as isize + r) as usize - radius;
                    for (p, q) in a[start..start + width].iter().zip(&b[start..start + width]) {
                        diff += p - q;
                    }
                }
                diff /= count;
                *o = (a[c] - b[c]) - diff;
            }
        });
    })?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voting_ties_and_fractions() {
        let (a, b, c) = ([1, 2, 3, 0], [2, 2, 1, 5], [2, 1, 2, 5]);
        let images: [&[i32]; 3] = [&a, &b, &c];
        // Voxel 2: three labels with one vote each: the first image's.
        assert_eq!(majority_vote(&images, None, 1).unwrap().0, [2, 2, 3, 5]);
        let (labels, mask) = majority_vote(&images, Some(0.5), 1).unwrap();
        assert_eq!(labels, [2, 2, 0, 5]);
        assert_eq!(mask, [0, 0, 1, 0]);
        assert_eq!(
            majority_vote(&[&[-1], &[-1], &[2]], None, 1).unwrap().0,
            [-1]
        );
    }

    #[test]
    fn the_most_likely_of_three() {
        let mut m = MostLikely::new(4, 0.2);
        for image in [
            [0.1, 0.5, 0.3, 0.0],
            [0.15, 0.5, 0.4, 0.0],
            [0.19, 0.6, 0.1, 0.0],
        ] {
            m.add(&image, 1).unwrap();
        }
        assert_eq!(m.labels(), [0, 3, 2, 0]);
    }

    #[test]
    fn neighbourhoods_against_a_direct_sum() {
        let size = [5usize, 4, 3];
        let data: Vec<f32> = (0..60).map(|i| ((i * 37) % 11) as f32).collect();
        let v = VolumeRef::new(&data, &size, &[1.0; 3]);
        for radius in [0usize, 1, 2] {
            let mean = neighborhood_statistic(v, NeighborhoodStatistic::Mean, radius, 1).unwrap();
            let max = neighborhood_statistic(v, NeighborhoodStatistic::Maximum, radius, 2).unwrap();
            for z in 0..3usize {
                for y in 0..4usize {
                    for x in 0..5usize {
                        let mut values = Vec::new();
                        for k in z.saturating_sub(radius)..=(z + radius).min(2) {
                            for j in y.saturating_sub(radius)..=(y + radius).min(3) {
                                for i in x.saturating_sub(radius)..=(x + radius).min(4) {
                                    values.push(data[i + 5 * (j + 4 * k)]);
                                }
                            }
                        }
                        let o = x + 5 * (y + 4 * z);
                        let m =
                            values.iter().map(|&v| f64::from(v)).sum::<f64>() / values.len() as f64;
                        assert!((f64::from(mean[o]) - m).abs() < 1e-5);
                        assert_eq!(max[o], values.iter().copied().fold(f32::MIN, f32::max));
                    }
                }
            }
        }
    }

    #[test]
    fn a_correlation() {
        let a = [1.0f32, 2.0, 3.0, 4.0];
        let b = [2.0f32, 4.0, 6.0, 8.0];
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            assert_eq!(pearson_correlation(&a, &b, None, mode), (1.0, vec![]));
            let (none, _) = pearson_correlation(&a, &b, Some(&[0.0; 4]), mode);
            assert!(none.is_nan() && none.is_sign_negative());
        }
    }

    #[test]
    fn p_values_of_both_tails() {
        let t = [-2.0f32, 0.0, 0.5, 2.0, f32::NAN];
        let run = |mode| {
            let mut data = t.to_vec();
            let notices = p_values(&mut data, 10, 1, mode).unwrap();
            (data, notices)
        };
        let (fix, notices) = run(UpstreamDefects::Fix);
        assert_eq!(notices.len(), 1);
        assert!((fix[0] - 0.036_694).abs() < 1e-5);
        assert_eq!(fix[1], 0.0);
        assert!((fix[2] - 0.313_947).abs() < 1e-5);
        assert_eq!(fix[3], fix[0]);
        assert_eq!(fix[4], 0.0);
        let (ants, _) = run(UpstreamDefects::Reproduce);
        assert!((ants[2] - 0.686_053).abs() < 1e-5);
    }
}
