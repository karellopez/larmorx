// SPDX-License-Identifier: Apache-2.0
//! The series as it is smoothed and measured: frame by frame, its trend taken out and its smoothings done on the way.
//!
//! FreeSurfer makes a copy of the series for each of these steps. Here the volume that was read stays as it is: the regressors' weights
//! (a frame each) are found once, and a few frames at a time are taken out of it, freed of the trend, smoothed and handed on.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::sse::{add32, div32, mul32, sub32};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;

use super::gauss::{Gauss, LARGE};
use super::grid::{Number, Part, get};
use super::motion::Blur;
use crate::speech::refuse;

/// Voxels worked on together.
const TILE: usize = 4096;
/// Weights and regressors above this in size are taken as odd values.
const STEEP: f32 = 1e5;

/// A series and what is taken out of it.
pub(super) struct Series<'a> {
    pub values: &'a [Number],
    pub grid: [usize; 3],
    pub frames: usize,
    pub trend: Option<&'a Trend>,
    /// Whether a value is infinite, no number or near the largest.
    pub odd: bool,
}

/// Whether a value is a number no larger than `most` in size.
#[inline(always)]
fn within(v: f32, most: f32) -> bool {
    v.abs() <= most
}

/// Whether one of the values is infinite, no number or near the largest.
pub(super) fn is_odd(values: &[Number], threads: usize) -> bool {
    struct Odd<'a>(&'a [Number]);
    impl Kernel for Odd<'_> {
        type Out = bool;
        #[inline(always)]
        fn run<const BYTES: usize>(self) -> bool {
            // (a NaN is not below anything)
            let below = |a: bool, v: &Number| a & within(get(v), LARGE);
            !self.0.iter().fold(true, below)
        }
    }
    let odd = std::sync::atomic::AtomicBool::new(false);
    each(threads, values.chunks(1 << 18).collect(), |c| {
        if wide::run(Odd(c)) {
            odd.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    odd.into_inner()
}

/// The regressors' part of every voxel's course.
pub(super) struct Trend {
    /// The regressors, a row a frame.
    of: Matrix,
    /// A regressor's weight at every voxel, regressor after regressor.
    weights: Vec<f32>,
    pub odd: bool,
}

/// `to + from by`.
struct Add<'a> {
    from: &'a [Number],
    by: f32,
    to: &'a mut [f32],
}

impl Kernel for Add<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (to, v) in self.to.iter_mut().zip(self.from) {
            *to += get(v) * self.by;
        }
    }
}

/// `values - Σ_k weights[k] x[k]`, the sum from +0 in the regressors' order.
struct Without<'a> {
    values: &'a mut [Number],
    weights: &'a [Vec<f32>],
    x: &'a [f32],
}

impl Kernel for Without<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const N: usize = 1024;
        let mut t = [0f32; N];
        for (c, v) in self.values.chunks_mut(N).enumerate() {
            let t = &mut t[..v.len()];
            t.fill(0.0);
            for (w, &x) in self.weights.iter().zip(self.x) {
                for (t, &w) in t.iter_mut().zip(&w[c * N..]) {
                    *t += w * x;
                }
            }
            for (v, t) in v.iter_mut().zip(t) {
                *v = (get(v) - *t).to_le_bytes();
            }
        }
    }
}

impl Trend {
    /// The regressors' weights at every voxel, by least squares.
    pub fn new(
        p: &mut Process,
        x: Matrix,
        values: &[Number],
        voxels: usize,
        odd: bool,
        threads: usize,
    ) -> Result<Trend, Stop> {
        let frames = values.len() / voxels.max(1);
        if x.rows as usize != frames {
            let text = b"ERROR: dimension mismatch between X and input";
            return Err(refuse(p, &[text]));
        }
        let turned = p.matrix_transpose(&x, None)?.new_object();
        let turned = turned.ok_or(Stop::Exit(1))?;
        let squares = p.matrix_multiply_d(Some(&turned), Some(&x), None)?;
        let squares = squares.new_object().ok_or(Stop::Exit(1))?;
        let Some(inverse) = p.matrix_inverse(Some(&squares), None)?.new_object() else {
            let text = b"ERROR: could not compute psuedo inverse of X";
            return Err(refuse(p, &[text]));
        };
        let solve = p.matrix_multiply_d(Some(&inverse), Some(&turned), None)?;
        let solve = solve.new_object().ok_or(Stop::Exit(1))?;
        let count = x.cols as usize;
        let steep =
            |m: &Matrix| (1..=m.rows).any(|r| (1..=m.cols).any(|c| !within(m.at(r, c), STEEP)));
        let mut odd = odd || steep(&x) || steep(&solve);
        let mut weights = vec![0f32; count * voxels];
        // (some voxels' weights of every regressor together: the series goes by once)
        let mut jobs: Vec<Vec<&mut [f32]>> =
            (0..voxels.div_ceil(TILE)).map(|_| Vec::new()).collect();
        for of in weights.chunks_mut(voxels.max(1)) {
            for (job, part) in jobs.iter_mut().zip(of.chunks_mut(TILE)) {
                job.push(part);
            }
        }
        let jobs = jobs.into_iter().enumerate().collect();
        each(threads, jobs, |(tile, mut of): (usize, Vec<&mut [f32]>)| {
            for f in 0..frames {
                for (k, to) in of.iter_mut().enumerate() {
                    let from = &values[f * voxels + tile * TILE..][..to.len()];
                    let by = solve.at(k as i32 + 1, f as i32 + 1);
                    if odd {
                        for (to, v) in to.iter_mut().zip(from) {
                            *to = add32(mul32(get(v), by), *to);
                        }
                    } else {
                        wide::run(Add { from, by, to });
                    }
                }
            }
        });
        odd |= weights.iter().any(|w| !within(*w, LARGE));
        Ok(Trend {
            of: x,
            weights,
            odd,
        })
    }

    /// The regressors' weights in a box, a list a regressor.
    fn within(&self, part: &Part) -> Vec<Vec<f32>> {
        let voxels: usize = part.grid.iter().product();
        let of = self.weights.chunks(voxels.max(1));
        of.map(|w| part.out_of(w)).collect()
    }

    /// Takes the trend out of frame `f` of a box; `weights`: the regressors' there.
    fn take_out(&self, values: &mut [Number], weights: &[Vec<f32>], f: usize) {
        let x: Vec<f32> = (1..=self.of.cols)
            .map(|c| self.of.at(f as i32 + 1, c))
            .collect();
        if self.odd {
            for (i, v) in values.iter_mut().enumerate() {
                let terms = weights.iter().zip(&x);
                let fit = terms.fold(0f32, |t, (w, &x)| add32(mul32(w[i], x), t));
                *v = sub32(get(v), fit).to_le_bytes();
            }
        } else {
            wide::run(Without {
                values,
                weights,
                x: &x,
            });
        }
    }
}

/// The voxels outside the mask made 0, the others divided by the smoothed mask where there is one.
struct Inside<'a> {
    values: &'a mut [Number],
    inside: &'a [bool],
    by: Option<&'a [f32]>,
}

impl Kernel for Inside<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let list = self.values.iter_mut().zip(self.inside);
        match self.by {
            None => {
                for (v, &i) in list {
                    *v = if i { *v } else { [0; 4] };
                }
            }
            Some(by) => {
                for ((v, &i), &by) in list.zip(by) {
                    let q = get(v) / by;
                    *v = if i { q } else { 0.0 }.to_le_bytes();
                }
            }
        }
    }
}

/// Something done to every frame.
pub(super) enum Step {
    /// A smoothing within the mask: what is outside is 0 before and after, and each voxel is divided by the mask's own smoothed value.
    Within(Gauss, Vec<f32>),
    Everywhere(Gauss),
    Motion(Blur),
}

/// The steps in their order, and the box they are done in.
pub(super) struct Steps {
    pub list: Vec<Step>,
    pub part: Part,
    /// Whether each voxel of the box is in the mask.
    pub inside: Vec<bool>,
    /// Whether the smoothed mask holds a value that is no number or 0.
    odd: bool,
}

impl Steps {
    pub fn new(part: Part, inside: &[bool]) -> Steps {
        Steps {
            list: Vec::new(),
            inside: match inside.is_empty() {
                true => Vec::new(),
                false => part.out_of(inside),
            },
            part,
            odd: false,
        }
    }

    /// Adds a smoothing.
    pub fn everywhere(&mut self, gauss: Gauss) {
        self.list.push(Step::Everywhere(gauss));
    }

    /// Adds a smoothing within the mask; `own`: the one that the mask itself gets, where it is another.
    pub fn within(&mut self, gauss: Gauss, own: Option<Gauss>, threads: usize) {
        let one = |&i: &bool| f32::from(i).to_le_bytes();
        let mut mask: Vec<Number> = self.inside.iter().map(one).collect();
        let of_mask = own.as_ref().unwrap_or(&gauss);
        of_mask.smooth(&mut mask, self.part.n, false, threads);
        let mask: Vec<f32> = mask.iter().map(get).collect();
        let mut inside = mask.iter().zip(&self.inside).filter(|(_, i)| **i);
        self.odd |= inside.any(|(v, _)| v.is_nan() || *v < f32::MIN_POSITIVE);
        self.list.push(Step::Within(gauss, mask));
    }

    fn done(&self, v: &mut [Number], odd: bool, threads: usize) {
        let odd = odd || self.odd;
        for step in &self.list {
            match step {
                Step::Everywhere(gauss) => gauss.smooth(v, self.part.n, odd, threads),
                Step::Motion(blur) => blur.apply(v, threads),
                Step::Within(gauss, mask) => {
                    let inside = &self.inside[..];
                    wide::run(Inside {
                        values: v,
                        inside,
                        by: None,
                    });
                    gauss.smooth(v, self.part.n, odd, threads);
                    if odd {
                        for ((v, &m), &i) in v.iter_mut().zip(mask).zip(inside) {
                            *v = if i { div32(get(v), m) } else { 0.0 }.to_le_bytes();
                        }
                        continue;
                    }
                    wide::run(Inside {
                        values: v,
                        inside,
                        by: Some(mask),
                    });
                }
            }
        }
    }
}

/// Each voxel's course in the mask times a matrix of a row a frame, in FreeSurfer's order of the terms; outside the mask it stays.
pub(super) fn over_frames(
    values: &mut [Number],
    voxels: usize,
    inside: &[bool],
    g: &Matrix,
    threads: usize,
) {
    if voxels == 0 {
        return;
    }
    // (some voxels of every frame are one job)
    let piece = voxels.div_ceil(64 * threads.max(1)).max(256);
    let mut jobs: Vec<(&[bool], Vec<&mut [Number]>)> = (0..voxels.div_ceil(piece))
        .map(|k| (inside.get(k * piece..).unwrap_or_default(), Vec::new()))
        .collect();
    for frame in values.chunks_mut(voxels) {
        for (job, part) in jobs.iter_mut().zip(frame.chunks_mut(piece)) {
            job.1.push(part);
        }
    }
    let frames = g.rows as usize;
    each(threads, jobs, |(inside, mut course)| {
        let mut before = vec![0f32; frames];
        let count = course.first().map_or(0, |c| c.len());
        for i in (0..count).filter(|&i| inside.get(i).is_none_or(|i| *i)) {
            for (b, frame) in before.iter_mut().zip(&course) {
                *b = get(&frame[i]);
            }
            for (f, frame) in course.iter_mut().enumerate() {
                let terms = before
                    .iter()
                    .zip(1..)
                    .map(|(&v, c)| (g.at(f as i32 + 1, c), v));
                let sum = terms.fold(0f32, |t, (g, v)| add32(t, mul32(g, v)));
                frame[i] = sum.to_le_bytes();
            }
        }
    });
}

/// How many threads take a frame each, and how many work on one frame.
fn shared(threads: usize, frames: usize) -> (usize, usize) {
    let many = threads.clamp(1, frames.max(1));
    (many, threads.div_ceil(many).max(1))
}

impl Series<'_> {
    /// Frame `f`'s box, its trend taken out; `weights`: the trend's in the box.
    fn frame(&self, part: &Part, f: usize, weights: &[Vec<f32>], v: &mut Vec<Number>) {
        let voxels: usize = self.grid.iter().product();
        let frame = &self.values[f * voxels..][..voxels];
        v.clear();
        v.reserve(part.voxels());
        for at in part.rows() {
            v.extend_from_slice(&frame[at..at + part.n[0]]);
        }
        if let Some(t) = self.trend {
            t.take_out(v, weights, f);
        }
    }

    pub fn is_odd(&self) -> bool {
        self.odd || self.trend.is_some_and(|t| t.odd)
    }

    /// Some frames at a time, all steps done, given to `take` in their order.
    pub fn stream(&self, steps: &Steps, threads: usize, mut take: impl FnMut(&[Vec<Number>])) {
        let size = self.frames.min((2 * threads).max(8));
        let mut room: Vec<Vec<Number>> = vec![Vec::new(); size];
        let (many, each_ones) = shared(threads, size);
        let weights = self.trend.map(|t| t.within(&steps.part));
        let weights = weights.unwrap_or_default();
        let mut first = 0;
        while first < self.frames {
            let count = size.min(self.frames - first);
            let jobs = room[..count].iter_mut().enumerate().collect();
            each(many, jobs, |(k, v): (usize, &mut Vec<Number>)| {
                self.frame(&steps.part, first + k, &weights, v);
                steps.done(v, self.is_odd(), each_ones);
            });
            take(&room[..count]);
            first += count;
        }
    }
}

/// The steps done to every frame of a volume where it is; its trend taken out first.
pub(super) fn in_place(
    values: &mut [Number],
    grid: [usize; 3],
    trend: Option<&Trend>,
    steps: &Steps,
    odd: bool,
    threads: usize,
) {
    let voxels: usize = grid.iter().product();
    if voxels == 0 || steps.list.is_empty() && trend.is_none() {
        return;
    }
    // (nothing outside the box is touched only where all of it is 0 there)
    let whole = Steps::new(Part::all(grid), &[]);
    let steps = match steps.list.is_empty() {
        true => &whole,
        false => steps,
    };
    let frames: Vec<_> = values.chunks_mut(voxels).enumerate().collect();
    let (many, each_ones) = shared(threads, frames.len());
    let odd = odd || trend.is_some_and(|t| t.odd);
    let weights = trend.map(|t| t.within(&steps.part)).unwrap_or_default();
    each(many, frames, |(f, frame)| {
        if steps.part.is_all() {
            if let Some(t) = trend {
                t.take_out(frame, &weights, f);
            }
            steps.done(frame, odd, each_ones);
            return;
        }
        let mut v = steps.part.out_of(frame);
        if let Some(t) = trend {
            t.take_out(&mut v, &weights, f);
        }
        steps.done(&mut v, odd, each_ones);
        steps.part.put(&v, frame);
    });
}
