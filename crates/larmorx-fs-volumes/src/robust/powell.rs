// SPDX-License-Identifier: Apache-2.0
//! The registrations by Powell's method (`specs/mri_robust_register.md` §2.2, §2.3): both images as bytes,
//! and a measure of how they differ in the space half-way between them, minimized over the parameters of the
//! transform.
//!
//! A measure is a sum over the target's voxels (or over the bins they fall into), in their order: the
//! images are sampled a row at a time, on all threads, and the sum goes over the samples in one order.

use std::sync::{Mutex, PoisonError};

use larmorx_core::defects::{FS_1336, FS_1847};
use larmorx_core::math::Libm;
use larmorx_core::stdsort::sort_by;
use larmorx_core::vnl_matrix::matlab_print_long_vector;
use larmorx_core::vnl_minimize::Brent;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::functions;
use super::images::scale;
use super::matrices::{IDENTITY, M4, end, fixed, half, inverse, product, say};
use super::models::Model;
use super::registration::{Found, Options};
use crate::regrid::Bytes;
use crate::text::doubles;
use crate::voxels::Values;

/// How two images are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    LeastSquares,
    Absolute,
    Biweight,
    Correlation,
    /// Correlations of small blocks.
    Local,
    Mutual,
    Normalized,
    Entropies,
    /// The symmetric correlation ratio.
    Ratio,
    /// Aganj and Fischl's cost by a segmentation.
    Segments,
}

/// Where a registration starts.
pub enum Start<'a> {
    /// From the level before.
    Known(&'a M4),
    /// From a transform that was given.
    Given(M4),
    /// From the images themselves.
    Found,
}

/// The step from voxel to voxel when nothing is said, above which images are walked every second one.
const LARGE: i32 = 150;
/// The bins of a joint histogram along each axis, and the bins beside one that its filter reaches.
const BINS: usize = 256;
const REACH: usize = 9;

/// The two images as the measures take them.
struct Pair<'a> {
    source: &'a Mri,
    target: &'a Mri,
    /// Every so many voxels.
    step: usize,
    threads: usize,
    libm: Libm,
    filter: [f64; 2 * REACH + 1],
    /// Where the parts of a joint histogram that threads share begin, the first one's aside.
    shares: Mutex<Vec<usize>>,
}

/// One level's registration; `first` finds the start from the two images as bytes where it is not known yet.
pub fn register(
    p: &mut Process,
    [source, target]: [&mut Mri; 2],
    (first, ratio): (Start, f64),
    measure: Measure,
    (o, flat): (&Options, bool),
) -> Result<Found, Stop> {
    say(p, "RegPowell::computeIterativeRegistrationFull");
    say(p, &format!(" sym: {}", u8::from(o.symmetric)));
    if (source.geom.depth == 1) != (target.geom.depth == 1) {
        say(p, "ERROR: both source and target need to be 2D or 3D");
        return Err(Stop::Exit(1));
    }
    let libm = functions();
    let source = bytes(p, source, o.threads)?;
    let target = bytes(p, target, o.threads)?;
    let first = &match first {
        Start::Known(m) => {
            if o.verbose > 1 {
                say(p, "     initial M passed ... ");
            }
            *m
        }
        Start::Given(m) => {
            if o.verbose > 1 {
                say(p, "     initial M from resample ... ");
            }
            m
        }
        Start::Found => {
            if o.verbose > 1 {
                say(p, "     initialize transform M ... ");
            }
            super::registration::first_guess(p, [&source, &target], o)?
        }
    };
    let start = libm.log(ratio);
    if o.verbose > 1 {
        say(p, &format!("   - initial iscale: {}", o.number(ratio)));
        say(p, "   - initial transform:");
        for row in first {
            say(p, &row.map(|v| o.number(v)).join(" "));
        }
        say(p, "");
    }
    let halves = if o.symmetric {
        let mh = half(p, first)?;
        [inverse(&fixed(&mh, &inverse(first))), mh]
    } else {
        [IDENTITY, *first]
    };
    let model = o.model(flat);
    let mut q = model.identity();
    if o.intensity {
        q.push(start);
    }
    let g = &target.geom;
    let limit = if o.subsample > 0 { o.subsample } else { LARGE };
    let mut step = 1;
    if g.width > limit && g.height > limit && g.depth > limit {
        say(p, "   - subsampling this resolution ... ");
        step = 2;
    }
    say(
        p,
        &format!("   - compute new registration ( {} params )", q.len()),
    );
    if o.threads > 1 {
        p.note(&FS_1336, "the one-thread order of the sums");
    }
    let mut look = Look {
        o,
        measure,
        model,
        halves,
        pair: Pair {
            source: &source,
            target: &target,
            step,
            threads: o.threads,
            filter: filter(&libm),
            shares: Mutex::default(),
            libm,
        },
        evaluations: 0,
    };
    let cost = look.cost(p, &q)?;
    look.evaluations = 0;
    say(p, &format!("   - initial cost: {}", o.number(cost)));
    say(p, " START POWELL");
    let mut steps = model.steps();
    if o.intensity {
        steps.push(0.02);
    }
    let run = minimize(p, &mut look, &mut q, &steps, o.tolerance)?;
    say(p, &format!(" iter: {}", run.0));
    o.digits.set(o.digits.get().fourteen());
    let last = o.number(run.1);
    say(p, &format!(" final e = {last}"));
    p.put_out((matlab_print_long_vector(&q, "p") + "\n").as_bytes());
    let found = look.matrix(p, &q)?;
    let (transform, maps) = if o.symmetric {
        let m = fixed(&fixed(&halves[0], &found), &halves[1]);
        if o.verbose > 1 {
            say(p, "     -- adjusting half-way maps ");
        }
        let root = half(p, &m)?;
        (m, Some([root, product(&root, &inverse(&m))]))
    } else {
        (fixed(&found, first), None)
    };
    let ratio = if o.intensity {
        look.pair.libm.exp(q[q.len() - 1])
    } else {
        ratio
    };
    say(p, "\n DONE ");
    let grid = super::images::kept_header(p, &target)?;
    Ok(Found {
        transform,
        ratio,
        converged: true,
        halves: maps,
        weights: None,
        check: 0.0,
        grid: Some(grid),
    })
}

/// An image as bytes from 0 to 255.
fn bytes(p: &mut Process, m: &mut Mri, threads: usize) -> Result<Mri, Stop> {
    let mut to = if m.kind == types::UCHAR {
        m.clone()
    } else {
        say(
            p,
            &format!("changing data type from {} to 0 (noscale = 0)...", m.kind),
        );
        match p.mri_seq_change_type(m, types::UCHAR, 0.0, 0.999, 0)? {
            Some(to) => to,
            None => {
                say(p, "ERROR: MRISeqchangeType");
                return Err(Stop::Exit(1));
            }
        }
    };
    let mut ends = (f32::INFINITY, f32::NEG_INFINITY);
    if let Some(values) = Values::of(&to) {
        values.pieces(0..values.count(), |v| {
            ends = v.iter().fold(ends, |(a, b), &v| (a.min(v), b.max(v)));
        });
    }
    let (low, high) = ends;
    let by = 255.0 / (high - low);
    scale(p, &mut to, f64::from(by), f64::from(low), threads)?;
    to.outside_val = m.outside_val;
    Ok(to)
}

/// The histogram's filter, 7 bins wide at half its height.
fn filter(m: &Libm) -> [f64; 2 * REACH + 1] {
    // sqrt(8 ln 2)
    let sigma = 7.0 / (8.0 * larmorx_core::math::log(2.0)).sqrt();
    let square = -sigma * sigma;
    let mut to: [f64; 2 * REACH + 1] = std::array::from_fn(|k| {
        let i = k as f64 - REACH as f64;
        m.exp(i * i / square)
    });
    let sum = to.iter().fold(0.0, |a, b| a + b);
    to.iter_mut().for_each(|v| *v /= sum);
    to
}

/// What is minimized.
struct Look<'a> {
    o: &'a Options,
    measure: Measure,
    model: Model,
    /// The two halves of the way that is known already.
    halves: [M4; 2],
    pair: Pair<'a>,
    evaluations: usize,
}

impl Look<'_> {
    /// The model's matrix of its parameters, as FreeSurfer passes them on.
    fn matrix(&self, p: &mut Process, q: &[f64]) -> Result<M4, Stop> {
        let mut own = q.to_vec();
        if self.o.intensity {
            super::registration::set_longer(p, &mut own, self.model.count());
        }
        self.model.matrix(p, &own, &self.pair.libm)
    }

    fn cost(&mut self, p: &mut Process, q: &[f64]) -> Result<f64, Stop> {
        let found = self.matrix(p, q)?;
        let m = fixed(&fixed(&self.halves[0], &found), &self.halves[1]);
        let maps = if self.o.symmetric {
            let t = half(p, &m)?;
            [fixed(&inverse(&m), &t), t]
        } else {
            [inverse(&m), IDENTITY]
        };
        let log = if self.o.intensity {
            q[q.len() - 1]
        } else {
            0.0
        };
        let cost = self.pair.cost(p, self.measure, &maps, log)?;
        if self.o.debug.is_some() {
            self.report(p, q, cost, &maps)?;
        }
        Ok(cost)
    }

    /// The debug output of the histogram's measures.
    fn report(
        &mut self,
        p: &mut Process,
        q: &[f64],
        cost: f64,
        maps: &[M4; 2],
    ) -> Result<(), Stop> {
        use Measure::{Entropies, Mutual, Normalized, Ratio};
        if !matches!(self.measure, Mutual | Normalized | Entropies | Ratio) {
            return Ok(());
        }
        self.o.digits.set(super::registration::Digits::Fixed);
        p.put_out(format!(" e = {}  @  ", self.o.number(cost)).as_bytes());
        p.put_err(matlab_print_long_vector(q, "p").as_bytes());
        if self.evaluations == 0 {
            let images = [self.pair.source, self.pair.target];
            super::debug::compared(p, images, maps, self.pair.threads)?;
        }
        self.evaluations += 1;
        Ok(())
    }
}

/// The samples of some slices, a row after the other: the source's and the target's.
type Samples = [Vec<f64>; 2];

impl Pair<'_> {
    /// How many voxels are walked along each axis of the target.
    fn counts(&self) -> [usize; 3] {
        let g = &self.target.geom;
        [g.width, g.height, g.depth].map(|n| (n as usize + 1 - self.step).div_ceil(self.step))
    }

    /// The two images' voxels.
    fn bytes(&self, outside: [f64; 2]) -> Result<[Bytes<'_>; 2], Stop> {
        Ok([
            Bytes::of(self.source, outside[0]).ok_or(Stop::Exit(1))?,
            Bytes::of(self.target, outside[1]).ok_or(Stop::Exit(1))?,
        ])
    }

    /// The samples of both images in one slice.
    fn slice(&self, from: &[Bytes; 2], maps: &[M4; 2], last: bool, z: usize, to: &mut Samples) {
        let (w, step) = (self.counts()[0].max(1), self.step as f64);
        for ((from, map), to) in from.iter().zip(maps).zip(to) {
            for (y, row) in to.chunks_mut(w).enumerate() {
                from.row(map, (step, last), [y as f64 * step, z as f64 * step], row);
            }
        }
    }

    /// The samples of both images at every place, slice after slice, taken on all threads, handed on in
    /// their order. `last`: as [`Bytes::row`] takes it.
    fn walk(
        &self,
        maps: &[M4; 2],
        (outside, last): ([f64; 2], bool),
        mut take: impl FnMut(usize, &Samples) -> Result<(), Stop>,
    ) -> Result<(), Stop> {
        let [w, h, d] = self.counts();
        let from = self.bytes(outside)?;
        let slice = |z: usize, to: &mut Samples| {
            to.iter_mut().for_each(|to| to.resize(w * h, 0.0));
            self.slice(&from, maps, last, z, to);
        };
        let few = if self.threads > 1 {
            2 * self.threads
        } else {
            1
        };
        let mut all: Vec<Samples> = vec![[Vec::new(), Vec::new()]; few];
        for start in (0..d).step_by(few) {
            let some = &mut all[..few.min(d - start)];
            if self.threads > 1 {
                crate::segmentation::parallel(self.threads, || {
                    let some = some.par_iter_mut().enumerate();
                    some.for_each(|(k, to)| slice(start + k, to));
                });
            } else {
                slice(start, &mut some[0]);
            }
            for (k, samples) in some.iter().enumerate() {
                take(start + k, samples)?;
            }
        }
        Ok(())
    }

    fn cost(
        &self,
        p: &mut Process,
        measure: Measure,
        maps: &[M4; 2],
        log: f64,
    ) -> Result<f64, Stop> {
        match measure {
            Measure::LeastSquares | Measure::Absolute | Measure::Biweight => {
                self.differences(measure, maps, log)
            }
            Measure::Correlation => self.correlation(p, maps),
            Measure::Local => self.local(p, maps),
            Measure::Segments => self.segments(p, maps),
            _ => self.histogram(p, measure, maps),
        }
    }

    /// Sums over the differences of the two images.
    fn differences(&self, measure: Measure, maps: &[M4; 2], log: f64) -> Result<f64, Stop> {
        const LIMIT: f64 = 4.6851;
        let by = self.libm.exp(log).sqrt();
        let back = 1.0 / by;
        let mut sum = 0f64;
        self.walk(maps, ([-1.0; 2], true), |_, [s, t]| {
            for (s, t) in s.iter().zip(t) {
                if *s == -1.0 || *t == -1.0 {
                    continue;
                }
                sum += match measure {
                    Measure::LeastSquares => {
                        let v = by * s - back * t;
                        v * v
                    }
                    Measure::Absolute => (by * s - back * t).abs(),
                    _ => {
                        let e = f64::from((s - t) as f32);
                        let whole = LIMIT * LIMIT / 2.0;
                        if e.abs() > LIMIT {
                            whole
                        } else {
                            let a = e / LIMIT;
                            let b = 1.0 - a * a;
                            whole * (1.0 - b * b * b)
                        }
                    }
                };
            }
            Ok(())
        })?;
        Ok(sum)
    }

    /// Both images on the target's walk, as floats.
    fn floats(&self, maps: &[M4; 2], outside: [f64; 2]) -> Result<[Vec<f32>; 2], Stop> {
        let [w, h, d] = self.counts();
        let mut to = [0, 1].map(|_| Vec::with_capacity(w * h * d));
        self.walk(maps, (outside, true), |_, samples| {
            for (to, v) in to.iter_mut().zip(samples) {
                to.extend(v.iter().map(|&v| v as f32));
            }
            Ok(())
        })?;
        Ok(to)
    }

    /// Both images on the target's walk, and their means. FreeSurfer takes each image on a grid of its own
    /// size and reads the source's by the target's places (FS-1847).
    fn sampled(&self, p: &mut Process, maps: &[M4; 2]) -> Result<([Vec<f32>; 2], [f64; 2]), Stop> {
        let all = self.floats(maps, [-1.0; 2])?;
        let target = mean(&all[1]);
        let own = Pair {
            target: self.source,
            libm: functions(),
            shares: Mutex::default(),
            ..*self
        };
        let (n, of) = (self.counts(), own.counts());
        if n == of {
            let source = mean(&all[0]);
            return Ok((all, [source, target]));
        }
        let reproduce = p.mode().reproduce();
        let how = if reproduce {
            "the source's voxels by the target's places"
        } else {
            "both images at the same places"
        };
        p.note(&FS_1847, how);
        if !reproduce {
            let source = mean(&all[0]);
            return Ok((all, [source, target]));
        }
        let [_, t] = all;
        let [_, source] = own.floats(&[maps[0]; 2], [-1.0; 2])?;
        let middle = mean(&source);
        let mut s = Vec::with_capacity(t.len());
        for z in 0..n[2] {
            for y in 0..n[1] {
                let row = of[0] * (y + of[1] * z);
                // (past the source's last voxel FreeSurfer reads whatever is there)
                s.extend((row..row + n[0]).map(|k| source.get(k).copied().unwrap_or(0.0)));
            }
        }
        Ok(([s, t], [middle, target]))
    }

    fn correlation(&self, p: &mut Process, maps: &[M4; 2]) -> Result<f64, Stop> {
        let (all, means) = self.sampled(p, maps)?;
        let (mut both, mut s2, mut t2) = (0f64, 0f64, 0f64);
        for (s, t) in all[0].iter().zip(&all[1]) {
            if *s == -1.0 || *t == -1.0 {
                continue;
            }
            let (s, t) = (f64::from(*s) - means[0], f64::from(*t) - means[1]);
            both += s * t;
            s2 += s * s;
            t2 += t * t;
        }
        Ok(-both.abs() / (s2.sqrt() * t2.sqrt()))
    }

    /// The mean of the correlations of blocks of 5 x 5 x 5 voxels.
    fn local(&self, p: &mut Process, maps: &[M4; 2]) -> Result<f64, Stop> {
        let one = Pair {
            step: 1,
            libm: functions(),
            shares: Mutex::default(),
            ..*self
        };
        let ([s, t], _) = one.sampled(p, maps)?;
        let [w, h, d] = one.counts();
        const SIDE: usize = 5;
        let centres = |n: usize| (2..(n as i64 - 7).max(2) as usize).step_by(SIDE);
        let (mut total, mut count) = (0f64, 0usize);
        for z in centres(d) {
            for y in centres(h) {
                for x in centres(w) {
                    let mut block = [[0f64; 125]; 2];
                    let mut k = 0;
                    for z in z - 2..z + 3 {
                        for y in y - 2..y + 3 {
                            let row = (z * h + y) * w;
                            for x in x - 2..x + 3 {
                                block[0][k] = f64::from(s[row + x]);
                                block[1][k] = f64::from(t[row + x]);
                                k += 1;
                            }
                        }
                    }
                    if block.iter().flatten().any(|&v| v == -1.0) {
                        continue;
                    }
                    let means = block.map(|v| v.iter().fold(0.0, |a, b| a + b) / 125.0);
                    let (mut both, mut s2, mut t2) = (0f64, 0f64, 0f64);
                    for (s, t) in block[0].iter().zip(&block[1]) {
                        let (s, t) = (s - means[0], t - means[1]);
                        both += t * s;
                        s2 += s * s;
                        t2 += t * t;
                    }
                    if s2 == 0.0 || t2 == 0.0 {
                        continue;
                    }
                    total += both.abs() / (t2.sqrt() * s2.sqrt());
                    if total.is_nan() {
                        let of = |v: f64| super::matrices::short(v);
                        say(p, &format!("d is nan {} {} {}", of(both), of(s2), of(t2)));
                        return Err(Stop::Exit(1));
                    }
                    count += 1;
                }
            }
        }
        if count == 0 {
            return Ok(f64::NAN);
        }
        Ok(-total / count as f64)
    }

    /// The cost by the best segmentation of the sum of the two images.
    fn segments(&self, p: &mut Process, maps: &[M4; 2]) -> Result<f64, Stop> {
        let extent = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
        if extent(self.source) != extent(self.target) {
            return Err(end(p, "CostFunctions::SBCost image dimensions differ!"));
        }
        let outside = [self.source.outside_val, self.target.outside_val];
        let all = self.floats(maps, outside)?;
        let [a, b] = all.map(|v| {
            let mean = mean(&v);
            let mut to: Vec<f64> = v.iter().map(|&v| f64::from(v) - mean).collect();
            let norm = to.iter().fold(0.0, |sum, v| sum + v * v).sqrt();
            to.iter_mut().for_each(|v| *v /= norm);
            to
        });
        let both = a.iter().zip(&b).fold(0.0, |sum, (a, b)| sum + a * b);
        let sign = if both.is_sign_negative() { -1.0 } else { 1.0 };
        let keys: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a + sign * b).collect();
        let mut order: Vec<u32> = (0..a.len() as u32).collect();
        sort_by(&mut order, |&i, &j| keys[i as usize] > keys[j as usize]);
        let n = a.len();
        let (mut x, mut y, mut most) = (0f64, 0f64, 0f64);
        for (i, &k) in order.iter().enumerate().take(n.saturating_sub(1)) {
            // (of the keys, not of the first image alone: observed)
            x += keys[k as usize];
            y += b[k as usize];
            let v = (x * x + y * y) / ((i + 1) as f64 * (n - 1 - i) as f64);
            if v > most {
                most = v;
            }
        }
        Ok(-most * n as f64)
    }

    /// The joint histogram, and how many places it counts. Bytes, and what lies between them, are always in it.
    fn joint(&self, maps: &[M4; 2]) -> Result<(Vec<f64>, usize), Stop> {
        let mut bins = vec![0f64; BINS * BINS];
        if self.threads <= 1 {
            let mut count = 0;
            self.walk(maps, ([-1.0; 2], false), |_, [s, t]| {
                count += added(&mut bins, 0, s.iter().copied().zip(t.iter().copied()));
                Ok(())
            })?;
            return Ok((bins, count));
        }
        let [w, h, d] = self.counts();
        let from = self.bytes([-1.0; 2])?;
        // (parts of the histogram that the last one's samples fell into about equally)
        let mut shares = self.shares.lock().unwrap_or_else(PoisonError::into_inner);
        let count = crate::segmentation::parallel(self.threads, || {
            // every sample first, then every part of the histogram from all of them in their order
            let slices = (0..d)
                .into_par_iter()
                .map_init(Samples::default, |samples, z| {
                    samples.iter_mut().for_each(|to| to.resize(w * h, 0.0));
                    self.slice(&from, maps, false, z, samples);
                    let [s, t] = &*samples;
                    let both = s.iter().copied().zip(t.iter().copied());
                    both.filter(|(s, t)| *s != -1.0 && *t != -1.0).collect()
                });
            let slices: Vec<Vec<(f64, f64)>> = slices.collect();
            let (mut left, mut first) = (&mut bins[..], 0);
            let mut parts = Vec::new();
            for &end in shares.iter() {
                let (part, others) = left.split_at_mut(end - first);
                parts.push((first, part));
                (left, first) = (others, end);
            }
            parts.push((first, left));
            let parts = parts.into_par_iter().with_max_len(1);
            parts.for_each(|(first, part)| {
                for samples in &slices {
                    added(part, first, samples.iter().copied());
                }
            });
            slices.iter().map(Vec::len).sum()
        });
        shares.clear();
        let (mut held, each) = (0.0, count as f64 / self.threads as f64);
        for (k, v) in bins.iter().enumerate() {
            held += v;
            if held >= each {
                shares.push(k + 1);
                held = 0.0;
            }
        }
        Ok((bins, count))
    }

    /// The measures of the joint histogram.
    fn histogram(&self, p: &mut Process, measure: Measure, maps: &[M4; 2]) -> Result<f64, Stop> {
        let (mut bins, count) = self.joint(maps)?;
        if count == 0 {
            say(
                p,
                " WARNING JointHisto::create : histogram is empty (no overlap?) ",
            );
        }
        let mut sum = self.smoothed(&mut bins);
        let empty = sum == 0.0;
        if sum != 0.0 && sum != 1.0 {
            bins.iter_mut().for_each(|v| *v /= sum);
            sum = 1.0;
        }
        let _ = sum;
        let mut rows = [0f64; BINS];
        let mut columns = [0f64; BINS];
        for (row, sum) in bins.as_chunks::<BINS>().0.iter().zip(&mut rows) {
            *sum = row.iter().fold(0.0, |a, b| a + b);
            columns.iter_mut().zip(row).for_each(|(c, v)| *c += v);
        }
        let log2 = |v: f64| self.libm.log2(v);
        Ok(match measure {
            Measure::Ratio => ratio(&bins, &rows, &columns),
            Measure::Normalized if empty => 100.0,
            Measure::Normalized => {
                let (mut s, mut t) = (0f64, 0f64);
                for (i, row) in bins.as_chunks::<BINS>().0.iter().enumerate() {
                    for v in [rows[i], columns[i]] {
                        if v != 0.0 {
                            s += v * log2(v);
                        }
                    }
                    for &v in row.iter().filter(|v| **v != 0.0) {
                        t += v * log2(v);
                    }
                }
                -(s / t)
            }
            _ => {
                let (mut s, mut mutual) = (0f64, 0f64);
                for (i, row) in bins.as_chunks::<BINS>().0.iter().enumerate() {
                    for v in [rows[i], columns[i]] {
                        if v != 0.0 && measure == Measure::Entropies {
                            s += v * log2(v);
                        }
                    }
                    for (v, c) in row.iter().zip(&columns).filter(|(v, _)| **v != 0.0) {
                        mutual += v * log2(v / (rows[i] * c));
                    }
                }
                if measure == Measure::Entropies {
                    -(-2.0 * mutual / s)
                } else {
                    -mutual
                }
            }
        })
    }

    /// The histogram under its filter, along its rows, then along its columns; its sum.
    fn smoothed(&self, bins: &mut [f64]) -> f64 {
        let mut half = vec![0f64; BINS * BINS];
        let mut wide = [0f64; BINS + 2 * REACH];
        for (row, to) in bins
            .as_chunks::<BINS>()
            .0
            .iter()
            .zip(half.as_chunks_mut::<BINS>().0)
        {
            wide[REACH..REACH + BINS].copy_from_slice(row);
            for (k, g) in self.filter.iter().enumerate() {
                for (to, v) in to.iter_mut().zip(&wide[k..]) {
                    *to += v * g;
                }
            }
        }
        for (i, to) in bins.as_chunks_mut::<BINS>().0.iter_mut().enumerate() {
            to.fill(0.0);
            for (k, g) in self.filter.iter().enumerate() {
                let Some(j) = (i + k).checked_sub(REACH).filter(|&j| j < BINS) else {
                    continue;
                };
                for (to, v) in to.iter_mut().zip(&half[j * BINS..][..BINS]) {
                    *to += v * g;
                }
            }
        }
        bins.iter().fold(0.0, |a, b| a + b)
    }
}

/// The samples (the source's and the target's value, -1 for none) added to the bins of a joint histogram from `first` on,
/// each to the four around it; how many of them lie by these.
fn added(bins: &mut [f64], first: usize, samples: impl Iterator<Item = (f64, f64)>) -> usize {
    let mut count = 0;
    let end = first + bins.len();
    for (s, t) in samples {
        if s == -1.0 || t == -1.0 {
            continue;
        }
        let (i, j) = (s as usize & (BINS - 1), t as usize & (BINS - 1));
        let at = i * BINS + j;
        if at >= end || at + BINS + 1 < first {
            continue;
        }
        count += 1;
        let (u, v) = (s - i as f64, t - j as f64);
        let (right, below) = (j + 1 < BINS, i + 1 < BINS);
        let mut add = |at: usize, there: bool, by: f64| {
            if there && let Some(bin) = at.checked_sub(first).and_then(|k| bins.get_mut(k)) {
                *bin += by;
            }
        };
        add(at, true, (1.0 - u) * (1.0 - v));
        add(at + BINS, below, u * (1.0 - v));
        add(at + 1, right, (1.0 - u) * v);
        add(at + BINS + 1, below && right, u * v);
    }
    count
}

/// The symmetric correlation ratio, its sign turned.
fn ratio(bins: &[f64], rows: &[f64; BINS], columns: &[f64; BINS]) -> f64 {
    let moments = |v: &[f64; BINS]| {
        let mean = (0..BINS).fold(0.0, |sum, i| sum + v[i] * i as f64);
        let far = |i: usize| i as f64 - mean;
        (0..BINS).fold(0.0, |sum, i| sum + v[i] * far(i) * far(i))
    };
    let spread = |all: &[f64; BINS], at: &dyn Fn(usize, usize) -> f64| {
        let mut to = 0f64;
        for (i, &all) in all.iter().enumerate().filter(|(_, v)| **v != 0.0) {
            let mean = (0..BINS).fold(0.0, |sum, j| sum + j as f64 * at(i, j)) / all;
            let far = |j: usize| j as f64 - mean;
            to += (0..BINS).fold(0.0, |sum, j| sum + at(i, j) * far(j) * far(j));
        }
        to
    };
    let first = spread(columns, &|i, j| bins[j * BINS + i]);
    let second = spread(rows, &|i, j| bins[i * BINS + j]);
    -((1.0 - first / moments(rows)) + (1.0 - second / moments(columns)))
}

/// The mean of the values that are not outside.
fn mean(v: &[f32]) -> f64 {
    let (mut sum, mut n) = (0f64, 0u64);
    for &v in v.iter().filter(|v| **v != -1.0) {
        sum += f64::from(v);
        n += 1;
    }
    sum / n as f64
}

/// Powell's method (`fs_powell`) along the parameters' first steps: how often it went round, and the lowest
/// value that a line's search met (its end is another point at times).
fn minimize(
    p: &mut Process,
    look: &mut Look,
    q: &mut [f64],
    steps: &[f64],
    tolerance: f64,
) -> Result<(i64, f64), Stop> {
    const LINE: f64 = 0.0001;
    const MOST: i64 = 2000;
    let n = q.len();
    let mut ways: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| if i == j { steps[i] } else { 0.0 })
                .collect()
        })
        .collect();
    let mut value = look.cost(p, q)?;
    let mut lowest = value;
    let head = [
        b"fs_powell::minimize\n".to_vec(),
        format!("  nparams {n}\n  maxfev {MOST}\n").into_bytes(),
        doubles("  ftol   %f\n", &[tolerance]),
        doubles("  linmin_xtol_   %f\n", &[LINE]),
    ];
    p.put_out(&head.concat());
    let mut before = q.to_vec();
    let mut count = 0;
    while count < MOST {
        let started = value;
        let (mut most, mut best) = (0f64, 0);
        p.put_out(format!("  powell nthiter {count}: ").as_bytes());
        p.put_out(&doubles("fret = %f\n", &[value]));
        for (i, way) in ways.iter().enumerate() {
            let last = value;
            value = line(p, look, q, way, LINE, &mut lowest)?;
            if (last - value).abs() > most {
                most = (last - value).abs();
                best = i;
            }
        }
        if 2.0 * (started - value).abs() <= tolerance * (started.abs() + value.abs()) {
            break;
        }
        let further: Vec<f64> = q.iter().zip(&before).map(|(q, b)| 2.0 * q - b).collect();
        let way: Vec<f64> = q.iter().zip(&before).map(|(q, b)| q - b).collect();
        before.copy_from_slice(q);
        let there = look.cost(p, &further)?;
        if there < started {
            let square = |v: f64| v * v;
            let t = 2.0 * (started - 2.0 * value + there) * square(started - value - most)
                - most * square(started - there);
            if t < 0.0 {
                value = line(p, look, q, &way, LINE, &mut lowest)?;
                ways[best] = ways[n - 1].clone();
                ways[n - 1] = way;
            }
        }
        count += 1;
    }
    Ok((count, lowest))
}

/// The least value along a line from `q`, which is moved there.
fn line(
    p: &mut Process,
    look: &mut Look,
    q: &mut [f64],
    way: &[f64],
    tolerance: f64,
    lowest: &mut f64,
) -> Result<f64, Stop> {
    let mut stop = None;
    let start = q.to_vec();
    let (found, value) = {
        let mut at = |l: &[f64]| {
            if stop.is_some() {
                return 0.0;
            }
            let there: Vec<f64> = start.iter().zip(way).map(|(q, w)| q + l[0] * w).collect();
            match look.cost(p, &there) {
                Ok(v) => {
                    if v < *lowest {
                        *lowest = v;
                    }
                    v
                }
                Err(end) => {
                    stop = Some(end);
                    0.0
                }
            }
        };
        let mut brent = Brent::new();
        let ((high, middle, low), _) = brent.bracket_minimum(&mut at, 0.0, 1.0, 0.0);
        let (value, found) = brent.minimize_given_bounds(&mut at, low, middle, high, tolerance);
        (found, value)
    };
    if let Some(end) = stop {
        return Err(end);
    }
    q.iter_mut().zip(way).for_each(|(q, w)| *q += found * w);
    Ok(value)
}
