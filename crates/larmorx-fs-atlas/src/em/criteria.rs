// SPDX-License-Identifier: Apache-2.0
//! The criteria that are not the usual one of one input (`specs/mri_em_register.md` §4, §2a, §2b): the
//! mean log probability of several inputs, the count of samples that fit well (`-robust`), the labels'
//! intensity variance (`-var`) and the distances between the tissues' means (`-exvivo`).
//!
//! They have no bound to leave a candidate by, so a search looks at every one: the samples' places are
//! made some at a time in the widest vectors the processor has, their values then summed one by one.

use larmorx_core::defects::{FS_1450, UpstreamDefects};
use larmorx_core::math::log;
use larmorx_core::vnl_fixed;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::Process;
use larmorx_fs_core::volume::cma;
use rayon::prelude::*;

use super::cli::Rows;
use super::criterion::{LANES, nearest};
use super::samples::Samples;

/// What a search maximises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Criterion {
    /// The samples' mean log probability.
    Mean,
    /// Minus the count of how far the samples are from their classes, in whole deviations up to 4.
    Robust,
    /// Minus the root of the labels' mean intensity variance.
    Variance,
    /// How far apart the means of the gray matter, the white matter and the fluid are.
    Tissues,
}

/// The samples' Gaussian classes of `n` inputs, ready for distances.
pub struct Gaussians {
    n: usize,
    mean: Vec<f32>,
    /// One input: the variance. Several: the covariance's inverse, row by row.
    spread: Vec<f32>,
    /// The covariance's determinant.
    pub det: Vec<f32>,
    /// Whether a covariance has anything beside its variances (FS-1450 loses half of that).
    beside: bool,
}

impl Gaussians {
    /// `reproduce`: the covariances of several inputs with their lower half left 0 (FS-1450).
    pub fn new(samples: &Samples, reproduce: bool) -> Gaussians {
        let n = samples.inputs.max(1);
        if n == 1 {
            return Gaussians {
                n,
                mean: samples.mean.clone(),
                spread: samples.variance.clone(),
                det: samples.variance.clone(),
                beside: false,
            };
        }
        let half = n * (n + 1) / 2;
        let (mut spread, mut det) = (Vec::new(), Vec::new());
        let mut beside = false;
        for tri in samples.covariances.chunks(half) {
            let m = matrix(tri, n, !reproduce);
            let (d, inverse) = determinant_and_inverse(&m, n);
            det.push(d);
            spread.extend(inverse);
            let whole = matrix(tri, n, true);
            beside |= (0..n).any(|r| (0..n).any(|c| r != c && whole[r * n + c] != 0.0));
        }
        Gaussians {
            n,
            mean: samples.means.clone(),
            spread,
            det,
            beside,
        }
    }

    /// The defect's notice for several inputs.
    pub fn note(&self, p: &mut Process) {
        if self.beside {
            p.note(
                &FS_1450,
                "the whole covariances of a multispectral atlas's samples",
            );
        }
    }

    /// [`Gaussians::distance`] with the products summed in single precision, as the posteriors take it.
    pub fn distance_single(&self, i: usize, v: impl Fn(usize) -> f32) -> f32 {
        let n = self.n;
        if n == 1 {
            return self.distance(i, v);
        }
        let d = |k: usize| self.mean[i * n + k] - v(k);
        let row = |r: usize| (0..n).fold(0f32, |s, c| s + self.spread[(i * n + r) * n + c] * d(c));
        (0..n).fold(0f32, |s, r| s + d(r) * row(r))
    }

    /// The squared distance of the values `v` from sample `i`'s class.
    #[inline(always)]
    pub fn distance(&self, i: usize, v: impl Fn(usize) -> f32) -> f32 {
        self.distance_from(i, &self.mean[i * self.n..(i + 1) * self.n], v)
    }

    /// The squared distance of the values `v` from the means `mean` by sample `i`'s covariance.
    #[inline(always)]
    pub fn distance_from(&self, i: usize, mean: &[f32], v: impl Fn(usize) -> f32) -> f32 {
        let n = self.n;
        if n == 1 {
            let d = v(0) - mean[0];
            return d * d / self.spread[i];
        }
        let d = |k: usize| mean[k] - v(k);
        // (each product with the inverse summed in double, then kept in single precision; the last sum in
        // single: observed in the criteria's last printed digits)
        let mut sum = 0f32;
        for r in 0..n {
            let mut row = 0f64;
            for c in 0..n {
                row += f64::from(self.spread[(i * n + r) * n + c]) * f64::from(d(c));
            }
            sum += d(r) * row as f32;
        }
        sum
    }
}

/// A covariance from its upper triangle; `whole`: the lower one too.
pub fn matrix(tri: &[f32], n: usize, whole: bool) -> Vec<f32> {
    let mut m = vec![0f32; n * n];
    let mut k = 0;
    for r in 0..n {
        for c in r..n {
            m[r * n + c] = tri[k];
            if whole {
                m[c * n + r] = tri[k];
            }
            k += 1;
        }
    }
    m
}

/// A matrix's determinant and inverse in single precision (zeros for a singular one).
pub fn determinant_and_inverse(m: &[f32], n: usize) -> (f32, Vec<f32>) {
    if n <= 4 {
        let d = vnl_fixed::determinant::<f32>(m, n);
        if d == 0.0 {
            return (d, vec![0.0; n * n]);
        }
        return (d, vnl_fixed::inverse::<f32>(m, n));
    }
    let wide: Vec<f64> = m.iter().map(|&v| f64::from(v)).collect();
    let (d, inverse) = crate::model::det_inverse(&wide, n);
    let inverse = inverse.map_or(vec![0.0; n * n], |v| v.iter().map(|&v| v as f32).collect());
    (d as f32, inverse)
}

/// A sample outside the volume.
pub const OUTSIDE: u32 = u32::MAX;

/// Where samples lie: their places in the atlas's voxels, in whole lanes.
pub struct Places {
    n: usize,
    at: [Vec<f32>; 3],
}

impl Places {
    pub fn new(samples: &Samples, spacing: f32) -> Places {
        let n = samples.len();
        Places {
            n,
            at: [0, 1, 2].map(|a| {
                let mut v: Vec<f32> = samples.point[a]
                    .iter()
                    .map(|&p| (f64::from(p) * f64::from(spacing)) as f32)
                    .collect();
                v.resize(n.next_multiple_of(LANES), 0.0);
                v
            }),
        }
    }

    /// The voxel of each sample under the inverse transform `m`, [`OUTSIDE`] where the volume of
    /// `extent` has none; `strict`: also where the sample's place itself is beyond the outermost
    /// voxels' centres, though a voxel is nearest to it.
    pub fn voxels(&self, m: &Rows, extent: [usize; 3], strict: bool, out: &mut Vec<u32>) {
        out.clear();
        out.resize(self.at[0].len(), 0);
        wide::run(Where {
            at: &self.at,
            m,
            extent: extent.map(|v| v as i32),
            strict,
            out,
        });
        out.truncate(self.n);
    }
}

struct Where<'a> {
    at: &'a [Vec<f32>; 3],
    m: &'a Rows,
    extent: [i32; 3],
    strict: bool,
    out: &'a mut [u32],
}

impl Kernel for Where<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [w, h, d] = self.extent;
        let [mx, my, mz, _] = *self.m;
        let column = |a: usize| self.at[a].as_chunks::<LANES>().0;
        let (xs, ys, zs) = (column(0), column(1), column(2));
        let out = self.out.as_chunks_mut::<LANES>().0;
        for (((x, y), z), out) in xs.iter().zip(ys).zip(zs).zip(out) {
            for k in 0..LANES {
                let place = |m: [f32; 4]| m[0] * x[k] + m[1] * y[k] + m[2] * z[k] + m[3];
                let (x, y, z) = (place(mx), place(my), place(mz));
                let (a, i) = nearest(x, w);
                let (b, j) = nearest(y, h);
                let (c, l) = nearest(z, d);
                let within = |v: f32, n: i32| (v >= 0.0) & (v <= (n - 1) as f32);
                let all = within(x, w) & within(y, h) & within(z, d);
                let at = (c * h + b) * w + a;
                out[k] = if i & j & l & (all | !self.strict) {
                    at as u32
                } else {
                    OUTSIDE
                };
            }
        }
    }
}

/// One criterion over some samples and an input.
pub struct Judge<'a> {
    pub kind: Criterion,
    pub places: Places,
    pub gauss: Gaussians,
    pub frames: &'a [Vec<f32>],
    pub extent: [usize; 3],
    /// Each sample's log prior less half the log of its determinant.
    peak: Vec<f64>,
    least: f64,
    labels: Vec<u16>,
    /// Each sample's tissue: 0 gray, 1 white, 2 fluid, 3 none of them.
    tissue: Vec<u8>,
}

/// The tissues' means under a transform, as `-exvivo` prints them.
pub type Means = [f64; 3];

impl<'a> Judge<'a> {
    pub fn new(
        kind: Criterion,
        samples: &Samples,
        spacing: f32,
        clamp: f64,
        frames: &'a [Vec<f32>],
        extent: [usize; 3],
        mode: UpstreamDefects,
    ) -> Judge<'a> {
        let gauss = Gaussians::new(samples, mode.reproduce());
        let peak = samples
            .prior
            .iter()
            .zip(&gauss.det)
            .map(|(&p, &d)| log(f64::from(p)) - log(f64::from(d).sqrt()))
            .collect();
        let tissue = samples.label.iter().map(|&l| tissue_of(l)).collect();
        Judge {
            kind,
            places: Places::new(samples, spacing),
            gauss,
            frames,
            extent,
            peak,
            least: -clamp,
            labels: samples.label.clone(),
            tissue,
        }
    }

    /// The criterion under the inverse transform `m`.
    pub fn value(&self, m: &Rows, room: &mut Vec<u32>) -> f64 {
        self.voxels(m, room);
        match self.kind {
            Criterion::Mean => f64::from(self.mean(room)),
            Criterion::Robust => f64::from(self.robust(room)),
            Criterion::Variance => f64::from(self.variance(room)),
            // (the one that is not in single precision: observed)
            Criterion::Tissues => apart(self.tissues(room)),
        }
    }

    /// The samples' voxels as this criterion takes them (the count of deviations and the tissues' means
    /// leave out a sample beyond the outermost voxels' centres, the others take its nearest voxel:
    /// observed).
    pub fn voxels(&self, m: &Rows, out: &mut Vec<u32>) {
        let strict = matches!(self.kind, Criterion::Robust | Criterion::Tissues);
        self.places.voxels(m, self.extent, strict, out);
    }

    fn mean(&self, at: &[u32]) -> f32 {
        let mut sum = 0f64;
        for (i, &o) in at.iter().enumerate() {
            sum += if o == OUTSIDE {
                -1_000_000.0
            } else {
                let far = self.gauss.distance(i, |k| self.frames[k][o as usize]);
                let e = self.peak[i] - 0.5 * f64::from(far);
                if e > self.least { e } else { self.least }
            };
        }
        sum as f32 / at.len().max(1) as f32
    }

    fn robust(&self, at: &[u32]) -> f32 {
        let mut count = 0u32;
        for (i, &o) in at.iter().enumerate() {
            count += if o == OUTSIDE {
                1
            } else {
                let far = self.gauss.distance(i, |k| self.frames[k][o as usize]);
                u32::from(far > 1.0)
                    + u32::from(far > 4.0)
                    + u32::from(far > 9.0)
                    + u32::from(far > 16.0)
            };
        }
        -(count as f32)
    }

    fn variance(&self, at: &[u32]) -> f32 {
        const LOST: f64 = 1_000_000.0;
        let most = self.labels.iter().copied().max().unwrap_or(0);
        let mut sums = vec![[0f64; 3]; usize::from(most) + 1];
        let mut total = 0f64;
        for (&l, &o) in self.labels.iter().zip(at) {
            let [n, sum, squares] = &mut sums[usize::from(l)];
            *n += 1.0;
            if o == OUTSIDE {
                *sum += LOST;
                *squares += LOST;
            } else {
                let v = self.frames[0][o as usize];
                if l > 0 && v < 20.0 {
                    total += LOST;
                }
                *sum += f64::from(v);
                *squares += f64::from(v * v);
            }
        }
        let mut labels = 0;
        for [n, sum, squares] in sums {
            if n > 0.0 {
                let mean = sum / n;
                total += squares / n - mean * mean;
                labels += 1;
            }
        }
        -((total / f64::from(labels.max(1))).sqrt()) as f32
    }

    /// The gray matter's, the white matter's and the fluid's mean.
    pub fn tissues(&self, at: &[u32]) -> Means {
        let mut sums = [[0f64; 2]; 4];
        for (&t, &o) in self.tissue.iter().zip(at) {
            if o != OUTSIDE {
                let [n, sum] = &mut sums[usize::from(t)];
                *n += 1.0;
                *sum += f64::from(self.frames[0][o as usize]);
            }
        }
        [0, 1, 2].map(|t| sums[t][1] / sums[t][0].max(1.0))
    }
}

fn tissue_of(label: u16) -> u8 {
    let l = f64::from(label);
    if cma::is_gray_matter(l) {
        0
    } else if cma::is_white_matter(l) {
        1
    } else if cma::is_fluid(l) {
        2
    } else {
        3
    }
}

/// `-exvivo`'s criterion of the tissues' means.
fn apart([g, w, f]: Means) -> f64 {
    (g - w) * (g - w) + (g - f) * (g - f) + (f - w) * (f - w) + g * g - f * f
}

/// The criterion of each of `n` transforms, given by their inverses.
pub fn values(
    judge: &Judge<'_>,
    n: usize,
    inverse: impl Fn(usize) -> Option<Rows> + Sync,
) -> Vec<f64> {
    let mut out = vec![0f64; n];
    out.par_chunks_mut(256)
        .enumerate()
        .for_each_init(Vec::new, |room, (k, out)| {
            for (j, v) in out.iter_mut().enumerate() {
                *v = inverse(256 * k + j).map_or(f64::NEG_INFINITY, |m| judge.value(&m, room));
            }
        });
    out
}
