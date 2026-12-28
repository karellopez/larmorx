// SPDX-License-Identifier: Apache-2.0
//! The series as it is smoothed and measured: frame by frame, its trend taken out and its smoothings done on the way.
//!
//! FreeSurfer makes a copy of the series for each of these steps. Here the volume that was read stays as it is: the regressors' weights
//! (a frame each) are found once, and a few frames at a time are taken out of it, freed of the trend, smoothed and handed on.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::sse::{add32, div32, mul32, sub32};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::{each, pieces};

use super::gauss::{Gauss, LARGE};
use super::grid::Part;
use super::motion::Blur;
use crate::speech::refuse;

/// Voxels worked on together.
const TILE: usize = 4096;
/// Weights and regressors above this in size are taken as odd values.
const STEEP: f32 = 1e5;

/// A series and what is taken out of it.
pub(super) struct Series<'a> {
    pub values: &'a [[u8; 4]],
    pub grid: [usize; 3],
    pub frames: usize,
    pub trend: Option<&'a Trend>,
    /// Whether a value is infinite, no number or near the largest.
    pub odd: bool,
}

/// Whether one of the values is infinite, no number or near the largest.
pub(super) fn is_odd(values: &[[u8; 4]], threads: usize) -> bool {
    struct Odd<'a>(&'a [[u8; 4]]);
    impl Kernel for Odd<'_> {
        type Out = bool;
        #[inline(always)]
        fn run<const BYTES: usize>(self) -> bool {
            // (a NaN is not below anything)
            let below = |a: bool, b: &[u8; 4]| a & (f32::from_le_bytes(*b).abs() <= LARGE);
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
    from: &'a [[u8; 4]],
    by: f32,
    to: &'a mut [f32],
}

impl Kernel for Add<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (to, v) in self.to.iter_mut().zip(self.from) {
            *to += f32::from_le_bytes(*v) * self.by;
        }
    }
}

/// `values - Σ_k weights[k] x[k]`, the sum from +0 in the regressors' order.
struct Without<'a> {
    values: &'a mut [f32],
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
                *v -= *t;
            }
        }
    }
}

impl Trend {
    /// The regressors' weights at every voxel, by least squares.
    pub fn new(
        p: &mut Process,
        x: Matrix,
        values: &[[u8; 4]],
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
        let steep = |m: &Matrix| {
            (1..=m.rows).any(|r| (1..=m.cols).any(|c| !(m.at(r, c).abs() <= STEEP)))
        };
        let mut odd = odd || steep(&x) || steep(&solve);
        let mut weights = vec![0f32; count * voxels];
        for (k, of) in weights.chunks_mut(voxels.max(1)).enumerate() {
            each(threads, pieces(of, TILE), |(first, to)| {
                for f in 0..frames {
                    let from = &values[f * voxels + first..][..to.len()];
                    let by = solve.at(k as i32 + 1, f as i32 + 1);
                    if odd {
                        for (to, v) in to.iter_mut().zip(from) {
                            *to = add32(mul32(f32::from_le_bytes(*v), by), *to);
                        }
                    } else {
                        wide::run(Add { from, by, to });
                    }
                }
            });
        }
        odd |= weights.iter().any(|w| !(w.abs() <= LARGE));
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
    fn take_out(&self, values: &mut [f32], weights: &[Vec<f32>], f: usize) {
        let x: Vec<f32> = (1..=self.of.cols)
            .map(|c| self.of.at(f as i32 + 1, c))
            .collect();
        if self.odd {
            for (i, v) in values.iter_mut().enumerate() {
                let terms = weights.iter().zip(&x);
                let fit = terms.fold(0f32, |t, (w, &x)| add32(mul32(w[i], x), t));
                *v = sub32(*v, fit);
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
    values: &'a mut [f32],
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
                    *v = if i { *v } else { 0.0 };
                }
            }
            Some(by) => {
                for ((v, &i), &by) in list.zip(by) {
                    let q = *v / by;
                    *v = if i { q } else { 0.0 };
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
        let mut mask: Vec<f32> = self.inside.iter().map(|&i| f32::from(i)).collect();
        let of_mask = own.as_ref().unwrap_or(&gauss);
        of_mask.smooth(&mut mask, &mut Vec::new(), self.part.n, false, threads);
        let mut inside = mask.iter().zip(&self.inside).filter(|(_, i)| **i);
        self.odd |= inside.any(|(v, _)| !(*v >= f32::MIN_POSITIVE));
        self.list.push(Step::Within(gauss, mask));
    }

    fn done(&self, v: &mut Vec<f32>, spare: &mut Vec<f32>, odd: bool, threads: usize) {
        let odd = odd || self.odd;
        for step in &self.list {
            match step {
                Step::Everywhere(gauss) => gauss.smooth(v, spare, self.part.n, odd, threads),
                Step::Motion(blur) => blur.apply(v, spare, threads),
                Step::Within(gauss, mask) => {
                    let inside = &self.inside[..];
                    wide::run(Inside {
                        values: v,
                        inside,
                        by: None,
                    });
                    gauss.smooth(v, spare, self.part.n, odd, threads);
                    if odd {
                        for ((v, &m), &i) in v.iter_mut().zip(mask).zip(inside) {
                            *v = if i { div32(*v, m) } else { 0.0 };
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
pub(super) fn over_frames(values: &mut [[u8; 4]], inside: &[bool], g: &Matrix, threads: usize) {
    let voxels = inside.len();
    if voxels == 0 {
        return;
    }
    // (some voxels of every frame are one job)
    let piece = voxels.div_ceil(64 * threads.max(1)).max(256);
    let mut jobs: Vec<(&[bool], Vec<&mut [[u8; 4]]>)> =
        inside.chunks(piece).map(|i| (i, Vec::new())).collect();
    for frame in values.chunks_mut(voxels) {
        for (job, part) in jobs.iter_mut().zip(frame.chunks_mut(piece)) {
            job.1.push(part);
        }
    }
    let frames = g.rows as usize;
    each(threads, jobs, |(inside, mut course)| {
        let mut before = vec![0f32; frames];
        for (i, _) in inside.iter().enumerate().filter(|(_, i)| **i) {
            for (b, frame) in before.iter_mut().zip(&course) {
                *b = f32::from_le_bytes(frame[i]);
            }
            for (f, frame) in course.iter_mut().enumerate() {
                let terms = before.iter().zip(1..).map(|(&v, c)| (g.at(f as i32 + 1, c), v));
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
    fn frame(&self, part: &Part, f: usize, weights: &[Vec<f32>], v: &mut Vec<f32>) {
        let voxels: usize = self.grid.iter().product();
        let frame = &self.values[f * voxels..][..voxels];
        v.clear();
        v.reserve(part.voxels());
        for at in part.rows() {
            let row = &frame[at..at + part.n[0]];
            v.extend(row.iter().map(|b| f32::from_le_bytes(*b)));
        }
        if let Some(t) = self.trend {
            t.take_out(v, weights, f);
        }
    }

    pub fn is_odd(&self) -> bool {
        self.odd || self.trend.is_some_and(|t| t.odd)
    }

    /// Some frames at a time, all steps done, given to `take` in their order: the first one's number, and the frames' boxes.
    pub fn stream(&self, steps: &Steps, threads: usize, mut take: impl FnMut(usize, &[Vec<f32>])) {
        let size = self.frames.min((2 * threads).max(8));
        let mut room: Vec<(Vec<f32>, Vec<f32>)> = vec![Default::default(); size];
        let mut ready: Vec<Vec<f32>> = Vec::with_capacity(size);
        let (many, each_ones) = shared(threads, size);
        let weights = self.trend.map(|t| t.within(&steps.part));
        let weights = weights.unwrap_or_default();
        let mut first = 0;
        while first < self.frames {
            let count = size.min(self.frames - first);
            each(
                many,
                room[..count].iter_mut().enumerate().collect(),
                |(k, (v, spare)): (usize, &mut (Vec<f32>, Vec<f32>))| {
                    self.frame(&steps.part, first + k, &weights, v);
                    steps.done(v, spare, self.is_odd(), each_ones);
                },
            );
            ready.extend(room[..count].iter_mut().map(|r| std::mem::take(&mut r.0)));
            take(first, &ready);
            for (r, v) in room.iter_mut().zip(ready.drain(..)) {
                r.0 = v;
            }
            first += count;
        }
    }
}

/// The steps done to every frame of a volume where it is; its trend taken out first.
pub(super) fn in_place(
    values: &mut [[u8; 4]],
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
    let room = std::sync::Mutex::new(Vec::<(Vec<f32>, Vec<f32>)>::new());
    let weights = trend.map(|t| t.within(&steps.part)).unwrap_or_default();
    let lock = || {
        room.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    each(many, frames, |(f, frame)| {
        let (mut v, mut spare) = lock().pop().unwrap_or_default();
        let one = Series {
            values: frame,
            grid,
            frames: 1,
            trend: None,
            odd,
        };
        one.frame(&steps.part, 0, &[], &mut v);
        if let Some(t) = trend {
            t.take_out(&mut v, &weights, f);
        }
        steps.done(&mut v, &mut spare, odd, each_ones);
        steps.part.put(&v, frame);
        lock().push((v, spare));
    });
}
