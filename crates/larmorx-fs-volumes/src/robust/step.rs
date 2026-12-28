// SPDX-License-Identifier: Apache-2.0
//! One step of the registration (`specs/freesurfer-robust.md` §13): from two images in one space the small
//! transform that brings the first closer to the second.
//!
//! Every voxel of the two images gives one equation: the smoothed difference of the images against the
//! derivatives of their mean, times what each parameter does there. FreeSurfer writes seven smoothed
//! volumes and reads them into the system; here a slice's derivatives are made from five slices of
//! half-smoothed values, kept in a ring, and written into the system at once.

use larmorx_core::defects::FS_1062;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::functions;
use super::matrices::{M4, end, say, short};
use super::models::{Model, Shape};
use super::select::Real;
use super::solver::{System, plain, robust};
use crate::voxels::Reading;

/// The weights of the smoothing and of the derivative.
const SMOOTH: [f32; 5] = [0.03504, 0.24878, 0.43234, 0.24878, 0.03504];
const SLOPE: [f32; 5] = [-0.10689, -0.28461, 0.0, 0.28461, 0.10689];

/// FreeSurfer's fixed numbers in the place of random ones: which voxel of two is taken.
#[rustfmt::skip]
const DRAWS: [f64; 101] = [
    0.825960894329359, 0.391799656122844, 0.606822280998442, 0.923192169644637, 0.772662867376799,
    0.394913419972908, 0.562648884384293, 0.821213453107628, 0.077777173551299, 0.536306917657496,
    0.514107239245956, 0.761227511728186, 0.978425890910315, 0.157030594951506, 0.147496203406248,
    0.783403101626463, 0.637363106003275, 0.257349279177570, 0.109403726553149, 0.136954287985675,
    0.654171911591805, 0.204476823923606, 0.164700938803686, 0.566376934840801, 0.854095286894540,
    0.430581644078462, 0.397193805113614, 0.045536084142315, 0.140620297119782, 0.724179303888238,
    0.210184975302471, 0.346103835004574, 0.226683913788046, 0.308131967172401, 0.451070768412025,
    0.831843821825446, 0.086760750364257, 0.854135129404520, 0.742590231477529, 0.053858310273945,
    0.122791324135168, 0.526967625411493, 0.320307444448230, 0.520062337463421, 0.878893684505441,
    0.443226585521493, 0.320014638636649, 0.868171615160687, 0.764138797526944, 0.864611801159897,
    0.083244000805187, 0.340050247951733, 0.581607039757426, 0.291315250124114, 0.467637373824935,
    0.596640965216293, 0.897387480194169, 0.121159463814373, 0.018178277226624, 0.747666956017887,
    0.670108792666926, 0.092391423049263, 0.917528192569663, 0.347581829497044, 0.857229173664249,
    0.632564501155682, 0.363593396666436, 0.385827512659221, 0.003355759148503, 0.969283884272977,
    0.459201707491767, 0.800715562489883, 0.296945204007638, 0.619917383791628, 0.748749776544515,
    0.394902341568457, 0.354479046607957, 0.867388084434840, 0.627567204750354, 0.984294463747630,
    0.824472893444168, 0.295272747204669, 0.927251152590456, 0.119266587069099, 0.241265513320426,
    0.527775796652046, 0.060203502196487, 0.835363100840541, 0.148398316485924, 0.121273963075904,
    0.683207184266160, 0.500002874704566, 0.561265939626174, 0.234256657698203, 0.486854859925734,
    0.071141206079346, 0.442630693187859, 0.327200604299592, 0.226827609433358, 0.971944076189183,
    0.302612670611030,
];

/// The first or the second of two voxels, by the `k`th draw.
pub fn drawn(k: usize) -> usize {
    (2.0 * DRAWS[k % 101]) as usize
}

/// How a step is made.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub model: Model,
    /// One more parameter: the logarithm of the images' ratio.
    pub intensity: bool,
    /// Tukey's biweight, else plain least squares.
    pub robust: bool,
    /// Beyond so many standard deviations a residual counts nothing; below 0 the usual 4.685.
    pub saturation: f64,
    /// Images larger than this on every axis: every second voxel; -1 never.
    pub subsample: i32,
    /// The system in double precision.
    pub double: bool,
    pub verbose: i32,
    pub threads: usize,
}

impl Settings {
    /// Whether every second voxel of an image of that extent is taken.
    pub fn subsamples(&self, [w, h, d]: [i32; 3]) -> bool {
        let n = self.subsample;
        n > 0 && w > n && h > n && (d > n || d == 1)
    }
}

/// What a step gives.
pub struct Step {
    pub update: M4,
    /// The logarithm of the images' ratio (0 where it is not looked for).
    pub intensity: f64,
    /// Of the robust solution: how each voxel weighed.
    pub rest: Option<Rest>,
}

/// The weights of a step, from which their image and their check are made when they are asked for.
pub struct Rest {
    grid: Grid,
    kinds: Vec<Vec<u8>>,
    roots: Roots,
    extent: [usize; 3],
}

/// The square roots of the rows' weights in the system's precision.
enum Roots {
    Single(Vec<f32>),
    Double(Vec<f64>),
}

/// The two images as the step reads them.
struct Pair<'a> {
    images: [Reading<'a>; 2],
    /// The values that say "outside".
    outside: [f64; 2],
    extent: [usize; 3],
    flat: bool,
}

impl Pair<'_> {
    /// Whether voxels of a row are outside, one bit an image.
    #[inline(always)]
    fn outside_of(&self, rows: [&[f32]; 2], to: &mut [u8]) {
        to.fill(0);
        for (k, row) in rows.into_iter().enumerate() {
            let value = self.outside[k];
            let near = 0.00001 + value / 255.0;
            for (to, v) in to.iter_mut().zip(row) {
                *to |= u8::from((f64::from(*v) - value).abs() <= near) << k;
            }
        }
    }
}

/// The half-smoothed values of one slice: along the columns and the rows (the derivative along one of them,
/// or neither), and the difference's.
struct Slice<'a> {
    pair: &'a Pair<'a>,
    z: usize,
    /// Rows of the mean's two kinds and of the difference, before the rows are smoothed.
    rows: &'a mut [Vec<f32>; 3],
    to: &'a mut [Vec<f32>; 4],
}

#[inline(always)]
fn along(row: &[f32], k: &[f32; 5], to: &mut [f32]) {
    let n = to.len();
    let r: [&[f32]; 5] = std::array::from_fn(|i| &row[i..i + n]);
    for x in 0..n {
        let mut sum = 0.0 + r[0][x] * k[0];
        for i in 1..5 {
            sum += r[i][x] * k[i];
        }
        to[x] = sum;
    }
}

#[inline(always)]
fn across(r: [&[f32]; 5], k: &[f32; 5], to: &mut [f32]) {
    let n = to.len();
    let r = r.map(|r| &r[..n]);
    for x in 0..n {
        let mut sum = 0.0 + r[0][x] * k[0];
        for i in 1..5 {
            sum += r[i][x] * k[i];
        }
        to[x] = sum;
    }
}

/// The five places around `i` on an axis of `n` voxels, the end's again past it.
#[inline(always)]
fn around(i: usize, n: usize) -> [usize; 5] {
    std::array::from_fn(|k| (i + k).saturating_sub(2).min(n - 1))
}

impl Kernel for Slice<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [w, h, _] = self.pair.extent;
        let mut lines = [vec![0f32; w], vec![0f32; w]];
        let mut wide = [vec![0f32; w + 4], vec![0f32; w + 4]];
        for y in 0..h {
            let start = (self.z * h + y) * w;
            for (image, line) in self.pair.images.iter().zip(&mut lines) {
                image.read(start, line);
            }
            let [mean, difference] = &mut wide;
            for x in 0..w {
                let (s, t) = (lines[0][x], lines[1][x]);
                mean[x + 2] = (s + t) * 0.5;
                difference[x + 2] = s - t;
            }
            for line in &mut wide {
                let (first, last) = (line[2], line[w + 1]);
                line[..2].fill(first);
                line[w + 2..].fill(last);
            }
            let [slope, smooth, difference] = &mut *self.rows;
            let at = y * w..(y + 1) * w;
            if w > 1 {
                along(&wide[0], &SLOPE, &mut slope[at.clone()]);
                along(&wide[0], &SMOOTH, &mut smooth[at.clone()]);
                along(&wide[1], &SMOOTH, &mut difference[at]);
            } else {
                slope[y] = wide[0][2];
                smooth[y] = wide[0][2];
                difference[y] = wide[1][2];
            }
        }
        for y in 0..h {
            let at = y * w..(y + 1) * w;
            let from = |of: usize| around(y, h).map(|y| &self.rows[of][y * w..(y + 1) * w]);
            if h > 1 {
                across(from(0), &SMOOTH, &mut self.to[0][at.clone()]);
                across(from(1), &SLOPE, &mut self.to[1][at.clone()]);
                across(from(1), &SMOOTH, &mut self.to[2][at.clone()]);
                across(from(2), &SMOOTH, &mut self.to[3][at]);
            } else {
                for (to, of) in [(0, 0), (1, 1), (2, 1), (3, 2)] {
                    self.to[to].copy_from_slice(&self.rows[of]);
                }
            }
        }
    }
}

/// Five slices of half-smoothed values, by the slice's number.
struct Ring<'a> {
    pair: &'a Pair<'a>,
    rows: [Vec<f32>; 3],
    slices: [(usize, [Vec<f32>; 4]); 5],
}

impl<'a> Ring<'a> {
    fn new(pair: &'a Pair<'a>) -> Self {
        let n = pair.extent[0] * pair.extent[1];
        Ring {
            pair,
            rows: std::array::from_fn(|_| vec![0.0; n]),
            slices: std::array::from_fn(|_| (usize::MAX, std::array::from_fn(|_| vec![0.0; n]))),
        }
    }

    fn slice(&mut self, z: usize) {
        let (is, to) = &mut self.slices[z % 5];
        if *is != z {
            *is = z;
            wide::run(Slice {
                pair: self.pair,
                z,
                rows: &mut self.rows,
                to,
            });
        }
    }

    /// The smoothed values of slice `z`: the three derivatives, the mean, the difference.
    fn smoothed(&mut self, z: usize, to: &mut [Vec<f32>; 5]) {
        if self.pair.flat {
            self.slice(z);
            let from = &self.slices[z % 5].1;
            to[2].fill(FLAT);
            for (k, from) in [0, 1, 3, 4].into_iter().zip(from) {
                to[k].copy_from_slice(from);
            }
            return;
        }
        let near = around(z, self.pair.extent[2]);
        near.iter().for_each(|&z| self.slice(z));
        wide::run(Through {
            from: near.map(|z| &self.slices[z % 5].1),
            to,
        });
    }
}

/// What stands for the third derivative of a flat image: too small to count.
const FLAT: f32 = 0.000005;

/// From slice to slice, the last axis of every smoothed value.
struct Through<'a> {
    from: [&'a [Vec<f32>; 4]; 5],
    to: &'a mut [Vec<f32>; 5],
}

impl Kernel for Through<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const FEW: usize = 1024;
        let kinds = [
            (0, &SMOOTH),
            (1, &SMOOTH),
            (2, &SLOPE),
            (2, &SMOOTH),
            (3, &SMOOTH),
        ];
        for start in (0..self.to[0].len()).step_by(FEW) {
            for ((of, k), to) in kinds.iter().zip(&mut *self.to) {
                let end = (start + FEW).min(to.len());
                across(
                    self.from.map(|slice| &slice[*of][start..end]),
                    k,
                    &mut to[start..end],
                );
            }
        }
    }
}

/// What a voxel of the grid is to the system.
mod is {
    pub const ROW: u8 = 0;
    /// Outside one of the images, outside both.
    pub const OUTSIDE: u8 = 1;
    pub const BEYOND: u8 = 2;
    pub const NAN: u8 = 3;
    /// Where the images do not change.
    pub const EVEN: u8 = 4;
}

/// The equations of one slice of the grid.
struct Equations<'a, T, const L: usize> {
    /// The three derivatives, the mean and the difference on the grid.
    values: &'a [Vec<f32>; 5],
    /// On entry whether a voxel is outside an image (a bit each), then what it is.
    kinds: &'a mut [u8],
    /// Columns and rows of the grid; the slice's number.
    grid: [usize; 2],
    z: usize,
    /// Every second voxel: where the grid's voxels lie in the image. None: in every voxel, or as FreeSurfer has them
    /// (FS-1062: at half their places).
    places: Option<&'a Grid>,
    model: Model,
    intensity: bool,
    to: &'a mut Vec<[T; L]>,
}

impl<T: Real, const L: usize> Equations<'_, T, L> {
    #[inline(always)]
    fn sort(&mut self) {
        let [fx, fy, fz, ft, _] = self.values;
        let still = |v: f32| f64::from(v.abs()) < 0.00001;
        for (i, kind) in self.kinds.iter_mut().enumerate() {
            let (x, y, z) = (fx[i], fy[i], fz[i]);
            let nan = x.is_nan() | y.is_nan() | z.is_nan() | ft[i].is_nan();
            let even = still(x) & still(y) & still(z);
            let inside = if even { is::EVEN } else { is::ROW };
            let inside = if nan { is::NAN } else { inside };
            *kind = match *kind {
                0 => inside,
                3 => is::BEYOND,
                _ => is::OUTSIDE,
            };
        }
    }

    /// The rows, column by column of the slice: `numbers` gives those of the transform's parameters.
    #[inline(always)]
    fn write<N: Into<f64>, const M: usize>(
        &mut self,
        numbers: impl Fn([f32; 3], [f32; 3]) -> [N; M],
    ) {
        // (so many columns of the slice side by side: a walk down one would take a line of memory a voxel)
        const SIDE: usize = 8;
        let [w, h] = self.grid;
        let [fx, fy, fz, ft, difference] = self.values;
        let c = M + usize::from(self.intensity);
        let mut made = vec![[T::ZERO; L]; SIDE * h];
        for from in (0..w).step_by(SIDE) {
            let side = SIDE.min(w - from);
            let mut counts = [0usize; SIDE];
            for y in 0..h {
                let at = y * w + from;
                for i in 0..side {
                    let k = at + i;
                    let to = &mut made[i * h + counts[i]];
                    let at = [from + i, y, self.z];
                    let at = self.places.map_or(at, |grid| grid.sampled(at));
                    let place = at.map(|v| v as f32);
                    let of = numbers([fx[k], fy[k], fz[k]], place);
                    for (to, v) in to.iter_mut().zip(of) {
                        *to = T::of(v.into());
                    }
                    if self.intensity {
                        to[M] = T::of(f64::from(ft[k]));
                    }
                    to[c] = T::of(f64::from(difference[k]));
                    counts[i] += usize::from(self.kinds[k] == is::ROW);
                }
            }
            for (i, n) in counts.iter().enumerate().take(side) {
                self.to.extend_from_slice(&made[i * h..][..*n]);
            }
        }
    }
}

impl<T: Real, const L: usize> Kernel for Equations<'_, T, L> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        self.sort();
        match (self.model.shape, self.model.flat) {
            (Shape::Nothing, _) => self.write(|_, _| [0f32; 0]),
            (Shape::Translation, true) => self.write(|[x, y, _], _| [x, y]),
            (Shape::Translation, false) => self.write(|f, _| f),
            (Shape::Rigid, true) => self.write(|[fx, fy, _], [x, y, _]| [fx, fy, fy * x - fx * y]),
            (Shape::Rigid, false) => self.write(|[fx, fy, fz], [x, y, z]| {
                [
                    fx,
                    fy,
                    fz,
                    fz * y - fy * z,
                    fx * z - fz * x,
                    fy * x - fx * y,
                ]
            }),
            (Shape::Isoscale, _) => {
                self.write(|[fx, fy, _], [x, y, _]| [fx, fy, fx * x + fy * y, fy * x - fx * y])
            }
            (Shape::Affine, true) => self.write(|[fx, fy, _], [x, y, _]| {
                let [fx, fy, x, y] = [fx, fy, x, y].map(f64::from);
                [x * fx, y * fx, fx, x * fy, y * fy, fy]
            }),
            (Shape::Affine, false) => self.write(|[fx, fy, fz], [x, y, z]| {
                [
                    fx * x,
                    fx * y,
                    fx * z,
                    fx,
                    fy * x,
                    fy * y,
                    fy * z,
                    fy,
                    fz * x,
                    fz * y,
                    fz * z,
                    fz,
                ]
            }),
        }
    }
}

/// The grid of the equations' voxels: the image's, or every second one of it.
struct Grid {
    extent: [usize; 3],
    halved: bool,
    /// Halved, and the equations take the places in the image.
    whole: bool,
    flat: bool,
}

impl Grid {
    /// Where the grid's voxel, the `k`th of a walk of `draws` draws a voxel, lies in the image.
    fn place(&self, [x, y, z]: [usize; 3], k: usize, draws: usize) -> [usize; 3] {
        if !self.halved {
            return [x, y, z];
        }
        // (the draws come again after 101)
        let at = (k % 101) * draws;
        let third = if draws > 2 {
            2 * z + drawn(at + 2)
        } else {
            2 * z
        };
        let third = if self.flat { z } else { third };
        [2 * x + drawn(at), 2 * y + drawn(at + 1), third]
    }

    /// The place of a voxel in the walk that writes the equations.
    fn walked(&self, at: [usize; 3]) -> [usize; 3] {
        let [w, h, _] = self.extent;
        let [x, y, z] = at;
        self.place(at, (z * w + x) * h + y, if self.flat { 2 } else { 3 })
    }

    /// The place of a voxel in the walk that halves an image.
    fn sampled(&self, at: [usize; 3]) -> [usize; 3] {
        let [w, h, d] = self.extent;
        let [x, y, z] = at;
        self.place(at, (z * h + y) * w + x, if d > 1 { 3 } else { 2 })
    }
}

/// A slice's equations, and what each of its voxels is.
struct Part<T, const L: usize> {
    rows: Vec<[T; L]>,
    kinds: Vec<u8>,
}

/// The system of two images (`constructAb`).
fn system<T: Real, const L: usize>(
    pair: &Pair,
    grid: &Grid,
    s: &Settings,
    threads: usize,
) -> Vec<Part<T, L>> {
    let [gw, gh, gd] = grid.extent;
    let [w, h, _] = pair.extent;
    let slices = |range: std::ops::Range<usize>| {
        let mut ring = Ring::new(pair);
        let planes = |n: usize| -> [Vec<f32>; 5] { std::array::from_fn(|_| vec![0f32; n]) };
        let mut whole = planes(w * h);
        let mut few = planes(if grid.halved { gw * gh } else { 0 });
        let mut lines = [vec![0f32; w], vec![0f32; w]];
        let mut parts = Vec::with_capacity(range.len());
        for z in range {
            let mut kinds = vec![0u8; gw * gh];
            let values = if grid.halved {
                let slices = if grid.flat { 1 } else { 2 };
                for next in 0..slices {
                    let from = if grid.flat { z } else { 2 * z + next };
                    ring.smoothed(from, &mut whole);
                    for y in 0..gh {
                        for x in 0..gw {
                            let [px, py, pz] = grid.sampled([x, y, z]);
                            if pz == from {
                                for (few, whole) in few.iter_mut().zip(&whole) {
                                    few[y * gw + x] = whole[py * w + px];
                                }
                            }
                        }
                    }
                }
                for y in 0..gh {
                    for x in 0..gw {
                        let [px, py, pz] = grid.walked([x, y, z]);
                        let at = (pz * h + py) * w + px;
                        let of = [0, 1].map(|k| [pair.images[k].at(at)]);
                        let to = &mut kinds[y * gw + x..][..1];
                        pair.outside_of([&of[0], &of[1]], to);
                    }
                }
                &few
            } else {
                ring.smoothed(z, &mut whole);
                for (y, kinds) in kinds.chunks_mut(w).enumerate() {
                    for (image, line) in pair.images.iter().zip(&mut lines) {
                        image.read((z * h + y) * w, line);
                    }
                    wide::run(Outside {
                        pair,
                        rows: [&lines[0], &lines[1]],
                        to: kinds,
                    });
                }
                &whole
            };
            let mut rows = Vec::with_capacity(gw * gh);
            wide::run(Equations {
                values,
                kinds: &mut kinds,
                grid: [gw, gh],
                z,
                places: grid.whole.then_some(grid),
                model: s.model,
                intensity: s.intensity,
                to: &mut rows,
            });
            // (a slice near the edge of the head has few)
            if rows.len() < gw * gh / 4 * 3 {
                rows.shrink_to_fit();
            }
            parts.push(Part { rows, kinds });
        }
        parts
    };
    if threads <= 1 {
        return slices(0..gd);
    }
    // (each piece makes the slices at its ends anew)
    let pieces = (2 * threads).min(gd.div_ceil(4)).max(1);
    let piece = |k: usize| k * gd / pieces..(k + 1) * gd / pieces;
    let parts: Vec<_> = (0..pieces)
        .into_par_iter()
        .map(|k| slices(piece(k)))
        .collect();
    parts.into_iter().flatten().collect()
}

/// Whether voxels of a row are outside, in the widest vectors.
struct Outside<'a> {
    pair: &'a Pair<'a>,
    rows: [&'a [f32]; 2],
    to: &'a mut [u8],
}

impl Kernel for Outside<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        self.pair.outside_of(self.rows, self.to);
    }
}

/// `computeRegistrationStep(S, T)`.
pub fn step(p: &mut Process, [from, to]: [&Mri; 2], s: &Settings) -> Result<Step, Stop> {
    let few = s.model.count() + usize::from(s.intensity) < 8;
    let threads = s.threads;
    match (s.double, few) {
        (false, true) => in_precision::<f32, 8>(p, [from, to], s, threads),
        (false, false) => in_precision::<f32, 16>(p, [from, to], s, threads),
        (true, true) => in_precision::<f64, 8>(p, [from, to], s, threads),
        (true, false) => in_precision::<f64, 16>(p, [from, to], s, threads),
    }
}

/// The message of two images without a voxel in common.
const APART: &str = "
 ERROR: All entries are zero! Images do not overlap (anymore?).
    This can have several reasons (i.e. different modalities, different 
    intensity scales, large non-linearities, too diff. voxel sizes ...)
    Try calling with --noinit (if the original images are well aligned)
    Maybe use --ixform <init.lta> with an approx. alignment
    obtained from tkregister or another registration program.
    Or do some prior intensity correction? 
    You can also try to switch off symmetric reg. via --nosym 
    or manually play around with the --sat parameter. 
";

fn in_precision<T: Kept, const L: usize>(
    p: &mut Process,
    [from, to]: [&Mri; 2],
    s: &Settings,
    threads: usize,
) -> Result<Step, Stop> {
    let told = s.verbose > 1;
    if told {
        say(p, "   - constructAb: ");
    }
    if s.model.shape == Shape::Isoscale && !s.model.flat {
        let what = " Isoscale in 3D not implemented yet, use ridig or affine";
        return Err(end(p, what));
    }
    let g = &from.geom;
    let extent = [g.width, g.height, g.depth];
    if (extent[2] == 1) != (to.geom.depth == 1) {
        say(p, "ERROR: both source and target need to be 2D or 3D");
        return Err(Stop::Exit(1));
    }
    let [w, h, d] = extent.map(|n| n.max(1) as usize);
    let halved = s.subsamples(extent);
    let flat = d == 1;
    let megabytes = |n: f64| n / (1024.0 * 1024.0);
    if told {
        say(p, "     -- using INT for indexing ... ");
        let size = short(megabytes((w * h * d) as f64 * 4.0));
        p.put_out(format!("     -- allocating {size}Mb mem for indexing ... ").as_bytes());
        say(p, " done!");
        p.put_out(b"     -- compute derivatives ... ");
        say(p, " done!");
        if halved {
            p.put_out(b"     -- subsample ... ");
            say(p, " done! ");
        }
    }
    let grid = Grid {
        extent: if halved {
            [w / 2, h / 2, if flat { 1 } else { d / 2 }]
        } else {
            [w, h, d]
        },
        halved,
        whole: halved && !p.mode().reproduce(),
        flat,
    };
    if halved && s.model.shape != Shape::Translation && s.model.shape != Shape::Nothing {
        let how = if grid.whole {
            "the voxels' places in the image"
        } else {
            "half their places"
        };
        p.note(&FS_1062, how);
    }
    let pair = Pair {
        images: [Reading::of(p, from, 0)?, Reading::of(p, to, 0)?],
        outside: [from.outside_val, to.outside_val],
        extent: [w, h, d],
        flat,
    };
    let parts = crate::segmentation::parallel(threads, || system::<T, L>(&pair, &grid, s, threads));
    let [gw, gh, gd] = grid.extent;
    let voxels = gw * gh * gd;
    let (slabs, kinds): (Vec<_>, Vec<_>) = parts.into_iter().map(|p| (p.rows, p.kinds)).unzip();
    let columns = s.model.count() + usize::from(s.intensity);
    let system = System { slabs, columns };
    let rows = system.count();
    if told {
        p.put_out(format!("     -- size {gw} x {gh} x {gd} x 1 = {voxels}").as_bytes());
        if rows < voxels {
            say(p, &format!("  need only: {rows}"));
        }
    }
    if rows == 0 {
        p.put_err(APART.as_bytes());
        p.put_err(b"\n");
        return Err(Stop::Exit(1));
    }
    if told {
        let mut counts = [0usize; 5];
        for kind in kinds.iter().flatten() {
            counts[usize::from(*kind)] += 1;
        }
        let outside = counts[usize::from(is::OUTSIDE)] + counts[usize::from(is::BEYOND)];
        say(
            p,
            &format!(
                "     -- nans: {} zeros: {} outside: {outside}",
                counts[usize::from(is::NAN)],
                counts[usize::from(is::EVEN)],
            ),
        );
    }
    let matrix = megabytes(rows as f64 * (columns + 1) as f64 * T::SIZE as f64);
    let side = megabytes(rows as f64 * T::SIZE as f64);
    let most = (matrix + 3.0 * side) + 2.0 * (matrix + side);
    if told {
        let size = short(matrix + side);
        p.put_out(format!("     -- allocating {size}Mb mem for A and b ... ").as_bytes());
        say(p, " done! ");
        let most = short(most);
        say(
            p,
            &format!("         (MAX usage in SVD-float will be > {most}Mb mem + 6 MRI) "),
        );
    }
    if most > 3800.0 {
        let most = short(most);
        say(
            p,
            &format!("     -- WARNING: mem usage large: {most}Mb mem + 6 MRI"),
        );
        say(p, "          Maybe use --subsample <int> ");
    }
    if told {
        p.put_out(b"   - checking A and b for nan ...");
    }
    let finite = crate::segmentation::parallel(threads, || {
        let whole = |row: &[T; L]| row.iter().fold(true, |all, v| all & v.wide().is_finite());
        let slab = |s: &Vec<[T; L]>| s.iter().fold(true, |all, row| all & whole(row));
        system.slabs.par_iter().all(slab)
    });
    if !finite {
        return Err(end(p, " A or b constain NAN or infinity values!!"));
    }
    if told {
        say(p, "  DONE");
    }
    let (q, roots) = if s.robust {
        let limit = if s.saturation < 0.0 {
            4.685
        } else {
            s.saturation
        };
        if told {
            let sat = short(s.saturation);
            p.put_out(format!("   - compute robust estimate ( sat {sat} )...").as_bytes());
        }
        let mut found = None;
        crate::segmentation::parallel(threads, || {
            found = Some(robust(p, &system, limit, s.verbose, threads));
        });
        let found = found.unwrap_or(Err(Stop::Exit(1)))?;
        (found.q, Some(found.roots))
    } else {
        if told {
            p.put_out(b"   - compute least squares estimate ...");
        }
        (plain(p, &system)?, None)
    };
    if told {
        say(p, "  DONE");
    }
    drop(system);
    let rest = roots.map(|roots| Rest {
        grid,
        kinds,
        roots: T::kept(roots),
        extent: [w, h, d],
    });
    if let Some(rest) = rest.as_ref().filter(|_| told) {
        let [check, plain] = rest.checks().map(short);
        say(p, &format!("   - Weight Check: {check}  wsqrt: {plain}"));
    }
    let intensity = if s.intensity {
        q[columns - 1].wide()
    } else {
        0.0
    };
    let mut q: Vec<f64> = q.iter().map(|v| v.wide()).collect();
    if s.double && s.intensity {
        super::registration::set_longer(p, &mut q, s.model.count());
    }
    let libm = functions();
    Ok(Step {
        update: s.model.matrix(p, &q, &libm)?,
        intensity,
        rest,
    })
}

/// Each voxel's row of the system, or a number below 0 for what it is.
fn index(grid: &Grid, kinds: &[Vec<u8>], [w, h, d]: [usize; 3]) -> Vec<i32> {
    let mut to = vec![-10; w * h * d];
    let [gw, gh, _] = grid.extent;
    let mut next = 0;
    for (z, kinds) in kinds.iter().enumerate() {
        for x in 0..gw {
            for y in 0..gh {
                let [px, py, pz] = grid.walked([x, y, z]);
                to[(pz * h + py) * w + px] = match kinds[y * gw + x] {
                    is::ROW => {
                        next += 1;
                        next - 1
                    }
                    is::OUTSIDE => -4,
                    is::BEYOND => -5,
                    is::NAN => -2,
                    _ => -1,
                };
            }
        }
    }
    to
}

/// A precision whose weights are kept as they are.
trait Kept: Real {
    fn kept(roots: Vec<Self>) -> Roots;
}

impl Kept for f32 {
    fn kept(roots: Vec<f32>) -> Roots {
        Roots::Single(roots)
    }
}

impl Kept for f64 {
    fn kept(roots: Vec<f64>) -> Roots {
        Roots::Double(roots)
    }
}

impl Rest {
    /// How much of the images is left out, by the weights and by their roots, a voxel near the middle
    /// counting more.
    pub fn checks(&self) -> [f64; 2] {
        match &self.roots {
            Roots::Single(roots) => self.checks_of(roots),
            Roots::Double(roots) => self.checks_of(roots),
        }
    }

    fn checks_of<T: Real>(&self, roots: &[T]) -> [f64; 2] {
        let n = self.extent;
        let [w, h, d] = n;
        let index = index(&self.grid, &self.kinds, n);
        let libm = functions();
        let sigma = w.max(h).max(d) as f64 / 6.0;
        let square = 2.0 * sigma * sigma;
        let factor = 1.0 / (std::f64::consts::PI * square).sqrt();
        let middle = n.map(|n| 0.5 * n as f64);
        let (mut all, mut left, mut plain) = (0f64, 0f64, 0f64);
        let mut far = Vec::with_capacity(h);
        let mut of = Vec::with_capacity(h);
        for z in 0..d {
            for x in 0..w {
                far.clear();
                of.clear();
                for y in 0..h {
                    let row = index[(z * h + y) * w + x];
                    if row < 0 {
                        continue;
                    }
                    let [x, y, z] = [(x, 0), (y, 1), (z, 2)].map(|(v, k)| v as f64 - middle[k]);
                    far.push(-(x * x + y * y + z * z) / square);
                    of.push(roots[row as usize]);
                }
                libm.exp_in_place(&mut far);
                for (e, root) in far.iter().zip(&of) {
                    let g = factor * e;
                    all += g;
                    left += g * (1.0 - (*root * *root).wide());
                    plain += g * (1.0 - root.wide());
                }
            }
        }
        [left / all, plain / all]
    }

    /// The weights as an image on the grid of the images, `from` the first of them.
    pub fn image(&self, p: &mut Process, from: &Mri) -> Result<Mri, Stop> {
        let g = &from.geom;
        let mut to = p.mri_alloc_sequence(g.width, g.height, g.depth, types::FLOAT, 1)?;
        p.mri_copy_header(from, Some(&mut to))?;
        p.mri_set_resolution(&mut to, g.xsize, g.ysize, g.zsize)?;
        to.outside_val = 1.0;
        let index = index(&self.grid, &self.kinds, self.extent);
        if let Some(voxels) = to.voxels.as_deref_mut() {
            for (to, row) in voxels.as_chunks_mut::<4>().0.iter_mut().zip(index) {
                let v = match row {
                    -4 => 0.0,
                    ..0 => 1.0,
                    row => match &self.roots {
                        Roots::Single(roots) => roots[row as usize] * roots[row as usize],
                        Roots::Double(roots) => (roots[row as usize] * roots[row as usize]) as f32,
                    },
                };
                *to = v.to_le_bytes();
            }
        }
        Ok(to)
    }
}
