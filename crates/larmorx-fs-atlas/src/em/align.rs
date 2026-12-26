// SPDX-License-Identifier: Apache-2.0
//! The alignments after the search (`specs/freesurfer-mri-em-register.md` §4.7; the rules in full: the
//! options spec's §4a, "The EM alignment"): L-BFGS on minus the criterion over the transform's
//! twelve numbers, with FreeSurfer's gradient, which is not the criterion's own.

use std::cell::Cell;
use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use larmorx_core::defects::{FS_37, FS_38, UpstreamDefects};
use larmorx_fs_core::{Process, Stop};

use super::affine::single;
use super::cli::{Rows, f};
use super::criteria::{Judge, determinant_and_inverse, matrix};
use super::criterion::{Grid, LANES, Single, Voxel, nearest};
use super::samples::Samples;
use crate::gca::Atlas;

/// The most rounds of the minimiser.
const ROUNDS: i32 = 6;
/// The samples of one piece of work; their sums are added in this order for any thread count.
const PIECE: usize = 4096;

/// The samples worth a copy of the volume in their order.
const MANY: usize = 50_000;

/// What an alignment works on.
pub struct Alignment<'a> {
    pub atlas: &'a Atlas,
    pub samples: &'a Samples,
    /// The samples' scores with the alignment's clamp.
    pub exact: &'a Single,
    /// The input's voxel sizes and its value outside.
    pub sizes: [f32; 3],
    pub outside: f32,
    pub tolerance: f64,
    /// `-dt`, which scales the gradient.
    pub dt: f64,
    pub classes: &'a Classes,
    /// `-rigid`: the rotation part made orthonormal after each round.
    pub rigid: bool,
}

/// What the gradient needs of the atlas at each step: the nodes, and each sample's class at its
/// own node, where nearly every sample falls again.
pub struct Classes {
    /// The node of each prior point on each axis ([`Atlas::node_of_prior`]).
    nodes: [Vec<usize>; 3],
    /// Each sample's own node (`u32::MAX`: its class is another node's).
    own: Vec<u32>,
    /// Its class's inverse variance (0 where it has none).
    inverse: Vec<f32>,
}

/// A variance's inverse, 0 when it has none.
fn inverse(variance: f32) -> f32 {
    let v = (1.0 / f64::from(variance)) as f32;
    if variance != 0.0 && v.is_finite() {
        v
    } else {
        0.0
    }
}

impl Classes {
    /// `changed`: the atlas's classes are not the samples' any more.
    pub fn new(atlas: &Atlas, samples: &Samples, changed: bool) -> Classes {
        let nodes = [0, 1, 2].map(|a| {
            (0..atlas.prior_dims[a])
                .map(|p| atlas.node_of_prior(p, a))
                .collect::<Vec<_>>()
        });
        let own = (0..samples.len())
            .into_par_iter()
            .with_min_len(PIECE)
            .map(|i| {
                let at = [0, 1, 2].map(|a| nodes[a][usize::from(samples.point[a][i])]);
                let n = atlas.node_index(at[0], at[1], at[2]);
                match atlas.class_of(n, samples.label[i]) {
                    // (the sample's own, unless the atlas changed or the node has several of its label)
                    Some(c)
                        if !changed
                            && atlas.class_mean[c * atlas.ninputs].to_bits()
                                == samples.mean[i].to_bits()
                            && atlas.class_cov[c * atlas.ncov()].to_bits()
                                == samples.variance[i].to_bits() =>
                    {
                        n as u32
                    }
                    _ => u32::MAX,
                }
            })
            .collect();
        Classes {
            nodes,
            own,
            inverse: samples.variance.iter().map(|&v| inverse(v)).collect(),
        }
    }
}

/// What an alignment leaves: the transform, the last value (minus the criterion) and the lines of
/// the log (`<step>: rms = ...`).
pub struct Aligned {
    pub transform: Rows,
    pub value: f32,
    pub steps: i32,
    pub log: Vec<String>,
}

/// Bytes several writers add to.
#[derive(Clone, Default)]
pub(crate) struct Shared(Arc<Mutex<Vec<u8>>>);

impl Shared {
    fn add(&self, bytes: &[u8]) {
        let mut v = self.0.lock().unwrap_or_else(|e| e.into_inner());
        v.extend_from_slice(bytes);
    }

    fn length(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub(crate) fn take(&self) -> Vec<u8> {
        std::mem::take(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.add(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What a step of an alignment is shown to: the transform, the step's number and its number within the
/// minimiser's round, from 1.
pub type Shown<'a> = &'a mut dyn FnMut(&mut Process, &Rows, (i32, i32)) -> Result<(), Stop>;

/// The first line of one step of the minimiser, and those after a snapshot of it.
fn step_lines(step: i32, value: f32, at: &[f32]) -> (Vec<u8>, Vec<u8>) {
    let row = |r: usize| {
        let v: Vec<String> = at[1 + 4 * r..5 + 4 * r]
            .iter()
            .map(|&v| f("%2.2f", f64::from(v)))
            .collect();
        format!("( {})\n", v.join(", "))
    };
    let blank = " ".repeat(22);
    let first = format!(
        "dfp_em_step_func: {step:03}: -log(p) = {}\n",
        f("%2.1f", f64::from(value))
    );
    let rest = format!(
        "after pass:transform: {}{blank}{}{blank}{}",
        row(0),
        row(1),
        row(2)
    );
    (first.into_bytes(), rest.into_bytes())
}

/// The transform with the columns of its 3 x 3 part made orthonormal one after the other
/// (Gram-Schmidt, in double precision).
fn orthonormal(l: &Rows) -> Rows {
    let mut out = *l;
    let mut done: Vec<[f64; 3]> = Vec::new();
    for c in 0..3 {
        let own = [0, 1, 2].map(|r| f64::from(l[r][c]));
        let mut v = own;
        for d in &done {
            let along: f64 = own.iter().zip(d).map(|(a, b)| a * b).sum();
            v.iter_mut().zip(d).for_each(|(a, b)| *a -= along * b);
        }
        let length = v.iter().map(|a| a * a).sum::<f64>().sqrt();
        let v = v.map(|a| a / length);
        for (r, a) in v.iter().enumerate() {
            out[r][c] = *a as f32;
        }
        done.push(v);
    }
    out
}

/// One piece's terms of the gradient.
#[derive(Default)]
struct Terms {
    /// The nine numbers of [`LANES`] samples at a time.
    terms: Vec<[[f32; LANES]; 9]>,
    /// The sum of the inverse variances, and how many samples had a part in the gradient.
    det: f64,
    count: usize,
}

/// Where the inverse transform puts some samples: the voxel nearest to each, whether the volume has
/// it, and the prior point nearest to where the transform puts that voxel.
struct Place {
    voxel: [[i32; LANES]; 3],
    inside: [i32; LANES],
    point: [[i32; LANES]; 3],
}

struct There<'a> {
    at: [[f32; LANES]; 3],
    extent: [i32; 3],
    spacing: f32,
    l: &'a Rows,
    m: &'a Rows,
}

impl Kernel for There<'_> {
    type Out = Place;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Place {
        let mut out = Place {
            voxel: [[0; LANES]; 3],
            inside: [1; LANES],
            point: [[0; LANES]; 3],
        };
        let [x, y, z] = self.at;
        for a in 0..3 {
            let (r, n) = (self.m[a], self.extent[a]);
            for k in 0..LANES {
                let v = r[0] * x[k] + r[1] * y[k] + r[2] * z[k] + r[3];
                // (the gradient leaves out a sample whose place itself is beyond the outermost voxels'
                // centres, though the criterion scores it at the nearest voxel: observed)
                let inside = (v >= 0.0) & (v <= (n - 1) as f32);
                out.voxel[a][k] = nearest(v, n).0;
                out.inside[k] &= i32::from(inside);
            }
        }
        let [x, y, z] = out.voxel;
        for a in 0..3 {
            let r = self.l[a];
            for k in 0..LANES {
                let v = r[0] * x[k] as f32 + r[1] * y[k] as f32 + r[2] * z[k] as f32 + r[3];
                out.point[a][k] = nearest(v / self.spacing, i32::MAX).0;
            }
        }
        out
    }
}

/// What the memory holds for some samples: the image one voxel after and before on each axis, the
/// class's mean less the voxel, and the class's inverse variance.
#[derive(Default)]
struct Fetched {
    after: [[f32; LANES]; 3],
    before: [[f32; LANES]; 3],
    off: [f32; LANES],
    weight: [f32; LANES],
}

/// The gradient's nine terms: the image's slope on one axis times the weighted difference times the
/// voxel's place on another.
struct Products<'a> {
    fetched: &'a Fetched,
    at: &'a [[i32; LANES]; 3],
    sizes: [f32; 3],
}

impl Kernel for Products<'_> {
    type Out = [[f32; LANES]; 9];

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [[f32; LANES]; 9] {
        let f = self.fetched;
        let mut out = [[0f32; LANES]; 9];
        for r in 0..3 {
            for c in 0..3 {
                for k in 0..LANES {
                    let g = (f.after[r][k] - f.before[r][k]) / self.sizes[r];
                    out[3 * r + c][k] = g * (f.weight[k] * (f.off[k] * self.at[c][k] as f32));
                }
            }
        }
        out
    }
}

/// The parameters (from 1) of a transform's first three rows, and back.
fn parameters(l: &Rows) -> Vec<f32> {
    let mut p = vec![0.0];
    p.extend(l.iter().take(3).flatten());
    p
}

fn transform(p: &[f32]) -> Rows {
    let mut l = single::IDENTITY;
    l.iter_mut()
        .take(3)
        .flatten()
        .zip(&p[1..])
        .for_each(|(a, b)| *a = *b);
    l
}

impl Alignment<'_> {
    /// Minus the criterion of the transform whose inverse is `m`.
    fn cost<V: Voxel>(&self, grid: Grid<'_, V>, m: &Rows) -> f32 {
        -self.exact.value(grid, m)
    }

    /// FreeSurfer's gradient at the parameters: a sum over the samples in their order, in single
    /// precision.
    fn gradient<V: Voxel>(&self, grid: Grid<'_, V>, (l, m): (&Rows, &Rows), out: &mut [f32]) {
        let n = self.samples.len();
        let pieces = n.div_ceil(PIECE);
        // as many pieces at a time as there are threads, their terms added in the samples' order
        let batch = rayon::current_num_threads().max(1);
        let mut rooms: Vec<Terms> = (0..batch.min(pieces)).map(|_| Terms::default()).collect();
        let (mut sum, mut det, mut had) = ([0f32; 9], 0.0f64, 0usize);
        for first in (0..pieces).step_by(batch) {
            let count = batch.min(pieces - first);
            rooms[..count]
                .par_iter_mut()
                .enumerate()
                .for_each(|(k, room)| {
                    let k = first + k;
                    self.terms(grid, (l, m), k * PIECE..((k + 1) * PIECE).min(n), room);
                });
            for room in &rooms[..count] {
                for t in &room.terms {
                    for (s, t) in sum.iter_mut().zip(t) {
                        *s = t.iter().fold(*s, |a, v| a + v);
                    }
                }
                det += room.det;
                had += room.count;
            }
        }
        // (the mean inverse variance over the samples that had a part, times all of them: observed)
        let scale = (self.dt / (det / had.max(1) as f64 * n as f64)) as f32;
        for r in 0..3 {
            for c in 0..3 {
                out[1 + 4 * r + c] = scale * sum[3 * r + c];
            }
        }
    }

    /// The gradient's terms of the samples `rows`, 0 for those outside the volume.
    fn terms<V: Voxel>(
        &self,
        grid: Grid<'_, V>,
        (l, m): (&Rows, &Rows),
        rows: std::ops::Range<usize>,
        room: &mut Terms,
    ) {
        room.terms.clear();
        (room.det, room.count) = (0.0, 0);
        for first in rows.clone().step_by(LANES) {
            let count = LANES.min(rows.end - first);
            // where the inverse puts each sample, and the prior point nearest to where the transform
            // puts that voxel back
            let place = wide::run(There {
                at: [0, 1, 2].map(|a| {
                    let mut v = [0f32; LANES];
                    for (v, &p) in v
                        .iter_mut()
                        .zip(&self.samples.point[a][first..first + count])
                    {
                        *v = f32::from(p) * self.atlas.prior_spacing;
                    }
                    v
                }),
                extent: grid.extent.map(|v| v as i32),
                spacing: self.atlas.prior_spacing,
                l,
                m,
            });
            let mut fetched = Fetched::default();
            for k in 0..count {
                if place.inside[k] != 0 {
                    room.count += 1;
                    self.fetch(grid, first + k, k, &place, &mut fetched, &mut room.det);
                }
            }
            let sizes = self.sizes.map(|v| 2.0 * v);
            room.terms.push(wide::run(Products {
                fetched: &fetched,
                at: &place.voxel,
                sizes,
            }));
        }
    }

    /// One sample's class and the image around its voxel.
    #[inline]
    fn fetch<V: Voxel>(
        &self,
        grid: Grid<'_, V>,
        i: usize,
        k: usize,
        place: &Place,
        out: &mut Fetched,
        det: &mut f64,
    ) {
        let (atlas, c) = (self.atlas, self.classes);
        let node = [0, 1, 2].map(|a| {
            let p = place.point[a][k].max(0) as usize;
            c.nodes[a][p.min(c.nodes[a].len() - 1)]
        });
        let n = atlas.node_index(node[0], node[1], node[2]);
        let (mean, weight) = if c.own[i] == n as u32 {
            *det += f64::from(c.inverse[i]);
            (self.samples.mean[i], c.inverse[i])
        } else {
            match atlas.class_of(n, self.samples.label[i]) {
                Some(c) => {
                    let v = inverse(atlas.class_cov[c * atlas.ncov()]);
                    *det += f64::from(v);
                    (atlas.class_mean[c * atlas.ninputs], v)
                }
                None => (0.0, 1.0),
            }
        };
        let [x, y, z] = [0, 1, 2].map(|a| place.voxel[a][k] as usize);
        let here = grid.at(x, y, z);
        let around = |inside: bool, at: usize| -> f32 {
            if inside {
                grid.data[at].into()
            } else {
                self.outside
            }
        };
        for (a, v) in [x, y, z].into_iter().enumerate() {
            let s = grid.stride[a];
            out.after[a][k] = around(v + 1 < grid.extent[a], here + s);
            out.before[a][k] = around(v > 0, here.wrapping_sub(s));
        }
        let here: f32 = grid.data[here].into();
        out.off[k] = mean - here;
        out.weight[k] = weight;
    }

    /// The alignment of `l`, its steps numbered from `first`; none when a transform without an
    /// inverse was met.
    pub fn run<V: Voxel>(
        &self,
        p: &mut Process,
        grid: Grid<'_, V>,
        l: &Rows,
        first: i32,
        shown: Shown<'_>,
    ) -> Result<Option<Aligned>, Stop> {
        // every sample again and again: the volume in the order they stand in
        let mut room = Vec::new();
        let grid = if self.samples.len() > MANY {
            grid.turned(&mut room)
        } else {
            grid
        };
        Minimiser {
            tolerance: self.tolerance,
            rigid: self.rigid,
            cost: &|m| self.cost(grid, m),
            gradient: &|l, g| self.gradient(grid, l, g),
        }
        .run(p, l, first, shown)
    }
}

/// An alignment to an atlas of several inputs (the options spec's §4a, "The EM alignment").
pub struct Several<'a> {
    pub atlas: &'a Atlas,
    pub samples: &'a Samples,
    /// The samples' mean log probability, with the alignment's clamp.
    pub judge: &'a Judge<'a>,
    pub sizes: [f32; 3],
    pub outside: f32,
    pub tolerance: f64,
    pub dt: f64,
    pub rigid: bool,
}

impl Several<'_> {
    pub fn run(
        &self,
        p: &mut Process,
        l: &Rows,
        first: i32,
        shown: Shown<'_>,
    ) -> Result<Option<Aligned>, Stop> {
        Minimiser {
            tolerance: self.tolerance,
            rigid: self.rigid,
            cost: &|m| -self.judge.value(m, &mut Vec::new()) as f32,
            gradient: &|(l, m), g| self.gradient(l, m, g),
        }
        .run(p, l, first, shown)
    }

    /// The gradient, its terms added in the samples' order in single precision.
    fn gradient(&self, l: &Rows, m: &Rows, out: &mut [f32]) {
        let all: Vec<Option<([f32; 9], f64)>> = (0..self.samples.len())
            .into_par_iter()
            .with_min_len(PIECE)
            .map(|i| self.term(i, l, m))
            .collect();
        let (mut sum, mut det, mut had) = ([0f32; 9], 0.0f64, 0usize);
        for (t, d) in all.iter().flatten() {
            sum.iter_mut().zip(t).for_each(|(s, t)| *s += t);
            det += d;
            had += 1;
        }
        let n = (self.atlas.ninputs * self.samples.len()) as f64;
        let scale = (self.dt / (det / had.max(1) as f64 * n)) as f32;
        for r in 0..3 {
            for c in 0..3 {
                out[1 + 4 * r + c] = scale * sum[3 * r + c];
            }
        }
    }

    /// One sample's term and the determinant of its class's inverse covariance; none outside.
    fn term(&self, i: usize, l: &Rows, m: &Rows) -> Option<([f32; 9], f64)> {
        let (atlas, n) = (self.atlas, self.atlas.ninputs);
        let extent = self.judge.extent;
        let at = single::place(
            m,
            [0, 1, 2].map(|a| f32::from(self.samples.point[a][i]) * atlas.prior_spacing),
        );
        if (0..3).any(|a| !(at[a] >= 0.0 && at[a] <= (extent[a] - 1) as f32)) {
            return None;
        }
        let voxel = [0, 1, 2].map(|a| nearest(at[a], extent[a] as i32).0 as usize);
        let there = single::place(l, voxel.map(|v| v as f32));
        let node = [0, 1, 2].map(|a| {
            let p = nearest(there[a] / atlas.prior_spacing, i32::MAX).0.max(0) as usize;
            atlas.node_of_prior(p.min(atlas.prior_dims[a] - 1), a)
        });
        let class = atlas.class_of(
            atlas.node_index(node[0], node[1], node[2]),
            self.samples.label[i],
        );
        let (mean, spread, det) = match class {
            Some(c) => {
                let ncov = atlas.ncov();
                let tri = &atlas.class_cov[c * ncov..(c + 1) * ncov];
                let (_, spread) = determinant_and_inverse(&matrix(tri, n, true), n);
                let det = f64::from(determinant_and_inverse(&spread, n).0);
                (atlas.class_mean[c * n..(c + 1) * n].to_vec(), spread, det)
            }
            None => {
                let unit = (0..n * n).map(|k| f32::from(u8::from(k % (n + 1) == 0)));
                (vec![0.0; n], unit.collect(), 0.0)
            }
        };
        let stride = [1, extent[0], extent[0] * extent[1]];
        let here = voxel[0] + voxel[1] * stride[1] + voxel[2] * stride[2];
        let mut out = [0f32; 9];
        let off: Vec<f32> = (0..n)
            .map(|k| mean[k] - self.judge.frames[k][here])
            .collect();
        for r in 0..n {
            let frame = &self.judge.frames[r];
            let slope = [0, 1, 2].map(|a| {
                let v = voxel[a];
                let after = if v + 1 < extent[a] {
                    frame[here + stride[a]]
                } else {
                    self.outside
                };
                let before = if v > 0 {
                    frame[here - stride[a]]
                } else {
                    self.outside
                };
                (after - before) / (2.0 * self.sizes[a])
            });
            for c in 0..3 {
                let mut row = 0f32;
                for (j, d) in off.iter().enumerate() {
                    row += spread[r * n + j] * (d * voxel[c] as f32);
                }
                for (a, s) in slope.iter().enumerate() {
                    out[3 * a + c] += s * row;
                }
            }
        }
        Some((out, det))
    }
}

/// The gradient at a transform, given with its inverse.
type Gradient<'a> = dyn Fn((&Rows, &Rows), &mut [f32]) + 'a;

/// L-BFGS in rounds over a transform's twelve numbers.
struct Minimiser<'a> {
    tolerance: f64,
    rigid: bool,
    /// What is minimised, by the transform's inverse.
    cost: &'a dyn Fn(&Rows) -> f32,
    gradient: &'a Gradient<'a>,
}

impl Minimiser<'_> {
    /// The alignment with its lines. A rigid one ends each time with the transform's axes made
    /// orthonormal and begins again as long as that made the value larger (FreeSurfer's test of a gain
    /// has the sign of a log probability: observed, up to five times).
    fn run(
        &self,
        p: &mut Process,
        l: &Rows,
        first: i32,
        shown: Shown<'_>,
    ) -> Result<Option<Aligned>, Stop> {
        let mut all = Aligned {
            transform: *l,
            value: single::inverse(l).map_or(f32::INFINITY, |m| (self.cost)(&m)),
            steps: 0,
            log: Vec::new(),
        };
        for again in 1.. {
            p.put_out(b"Quasinewton: input matrix\n");
            p.matrix_print(
                Some(false),
                Some(&super::program::matrix(&all.transform)),
                5,
            );
            let Some(mut one) = self.rounds(p, &all.transform, first + all.steps, shown)? else {
                return Ok(None);
            };
            if self.rigid {
                one.transform = orthonormal(&one.transform);
                one.value =
                    single::inverse(&one.transform).map_or(f32::INFINITY, |m| (self.cost)(&m));
            }
            let old = all.value;
            all.transform = one.transform;
            all.value = one.value;
            all.steps += one.steps;
            all.log.append(&mut one.log);
            p.put_out(
                format!(
                    "outof QuasiNewtonEMA: {:03}: -log(p) = {}  tol {}\n",
                    first + all.steps + again,
                    f("%6.1f", f64::from(all.value)),
                    f("%f", self.tolerance)
                )
                .as_bytes(),
            );
            let worse = (all.value - old) / old > self.tolerance as f32;
            if !(self.rigid && worse) {
                break;
            }
        }
        Ok(Some(all))
    }

    /// One alignment: rounds of the minimiser as long as each gains.
    fn rounds(
        &self,
        p: &mut Process,
        l: &Rows,
        first: i32,
        shown: Shown<'_>,
    ) -> Result<Option<Aligned>, Stop> {
        let mut at = parameters(l);
        let cost = |x: &[f32]| single::inverse(&transform(x)).map(|m| (self.cost)(&m));
        let mut value = cost(&at).unwrap_or(f32::INFINITY);
        let mut log = Vec::new();
        let mut steps = 0;
        for round in 1..=ROUNDS {
            if round > 1 {
                p.put_out(
                    format!("pass {round} through quasi-newton minimization...\n").as_bytes(),
                );
            }
            let old = value;
            let mut iterations = 0;
            // the minimiser tells of each step while it runs, so its own lines and the steps' go to
            // one place in their order
            let text = Shared::default();
            let lost: Cell<Option<usize>> = Cell::new(None);
            let mut failed: Option<Stop> = None;
            let mut count = 0;
            // in both modes: FreeSurfer's rounds end with the best point and the best value, as the
            // default's do (every line and transform of its runs on 53 option sets; with FS-37's
            // other reading, the last value, a round more would follow)
            let mut inner = Process::new(
                p.env.clone(),
                UpstreamDefects::Fix,
                Box::new(text.clone()),
                Box::new(std::io::sink()),
            );
            {
                let mut step = |_: i32, v: f32, x: &[f32]| {
                    let now = first + steps;
                    steps += 1;
                    count += 1;
                    let (before, after) = step_lines(now, v, x);
                    text.add(&before);
                    if lost.get().is_none() && failed.is_none() {
                        // (what was said until here, then the snapshot's own lines)
                        p.put_out(&text.take());
                        failed = shown(p, &transform(x), (now, count)).err();
                    }
                    text.add(&after);
                    log.push(format!(
                        "{:03}: rms = {}",
                        now + 1,
                        f("%2.3f", f64::from(v))
                    ));
                };
                inner.open_dfp_min(
                    &mut at,
                    12,
                    self.tolerance as f32,
                    &mut iterations,
                    &mut value,
                    &mut |x: &[f32]| {
                        cost(x).unwrap_or_else(|| {
                            // a transform without an inverse ends the program there
                            if lost.get().is_none() {
                                lost.set(Some(text.length()));
                            }
                            f32::INFINITY
                        })
                    },
                    &mut |x: &[f32], g: &mut [f32]| {
                        let l = transform(x);
                        if let Some(m) = single::inverse(&l) {
                            (self.gradient)((&l, &m), g);
                        }
                    },
                    Some(&mut step),
                    None,
                )?;
            }
            inner.flush();
            if let Some(stop) = failed {
                return Err(stop);
            }
            let mut said = text.take();
            if let Some(n) = lost.get() {
                said.truncate(n);
                p.put_out(&said);
                return Ok(None);
            }
            p.put_out(&said);
            // (FS-37 and FS-38 change nothing here: the rounds end as FreeSurfer's)
            for n in inner.take_notices().into_vec() {
                if n.defect.id != FS_37.id && n.defect.id != FS_38.id {
                    p.note(n.defect, n.detail);
                }
            }
            // (a gain that is not a number ends the rounds too)
            let gained = (old - value) / old > self.tolerance as f32;
            if !gained {
                break;
            }
        }
        Ok(Some(Aligned {
            transform: transform(&at),
            value,
            steps,
            log,
        }))
    }
}
