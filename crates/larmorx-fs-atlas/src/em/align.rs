// SPDX-License-Identifier: Apache-2.0
//! The alignments after the search (`specs/freesurfer-mri-em-register.md` §4.7; the rules in full: the
//! options spec's §4a, "The EM alignment"): L-BFGS on minus the criterion over the transform's
//! twelve numbers, with FreeSurfer's gradient, which is not the criterion's own.

use std::cell::Cell;
use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use larmorx_fs_core::{Process, Stop};

use super::affine::single;
use super::cli::{Rows, f};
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
    pub fn new(atlas: &Atlas, samples: &Samples) -> Classes {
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
                    Some(_) => n as u32,
                    None => u32::MAX,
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
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Shared {
    fn add(&self, bytes: &[u8]) {
        let mut v = self.0.lock().unwrap_or_else(|e| e.into_inner());
        v.extend_from_slice(bytes);
    }

    fn length(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    fn take(&self) -> Vec<u8> {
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

/// The lines of one step of the minimiser.
fn step_lines(step: i32, value: f32, at: &[f32]) -> Vec<u8> {
    let row = |r: usize| {
        let v: Vec<String> = at[1 + 4 * r..5 + 4 * r]
            .iter()
            .map(|&v| f("%2.2f", f64::from(v)))
            .collect();
        format!("( {})\n", v.join(", "))
    };
    let blank = " ".repeat(22);
    format!(
        "dfp_em_step_func: {step:03}: -log(p) = {}\nafter pass:transform: {}{blank}{}{blank}{}",
        f("%2.1f", f64::from(value)),
        row(0),
        row(1),
        row(2)
    )
    .into_bytes()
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
    /// Minus the criterion of the parameters; none for a transform without an inverse.
    fn cost<V: Voxel>(&self, grid: Grid<'_, V>, p: &[f32]) -> Option<f32> {
        single::inverse(&transform(p)).map(|m| -self.exact.value(grid, &m))
    }

    /// FreeSurfer's gradient at the parameters: a sum over the samples in their order, in single
    /// precision.
    fn gradient<V: Voxel>(&self, grid: Grid<'_, V>, p: &[f32], out: &mut [f32]) {
        let l = transform(p);
        let Some(m) = single::inverse(&l) else {
            return;
        };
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
                    self.terms(grid, (&l, &m), k * PIECE..((k + 1) * PIECE).min(n), room);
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
    ) -> Result<Option<Aligned>, Stop> {
        // every sample again and again: the volume in the order they stand in
        let mut room = Vec::new();
        let grid = if self.samples.len() > MANY {
            grid.turned(&mut room)
        } else {
            grid
        };
        let mut at = parameters(l);
        let mut value = self.cost(grid, &at).unwrap_or(f32::INFINITY);
        let mut log = Vec::new();
        let mut steps = 0;
        if crate::diag::switch("LARMORX_EMREG_GRADIENT").is_some() {
            let mut g = vec![0f32; 13];
            self.gradient(grid, &at, &mut g);
            eprintln!(
                "start {:?} value {value:?} gradient {:?}",
                &at[1..],
                &g[1..]
            );
        }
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
            let mut inner = Process::new(
                p.env.clone(),
                p.mode(),
                Box::new(text.clone()),
                Box::new(std::io::sink()),
            );
            {
                let mut step = |_: i32, v: f32, x: &[f32]| {
                    let now = first + steps;
                    if crate::diag::switch("LARMORX_EMREG_GRADIENT").is_some() {
                        eprintln!("step {:?} value {v:?}", &x[1..]);
                    }
                    steps += 1;
                    text.add(&step_lines(now, v, x));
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
                        self.cost(grid, x).unwrap_or_else(|| {
                            // a transform without an inverse ends the program there
                            if lost.get().is_none() {
                                lost.set(Some(text.length()));
                            }
                            f32::INFINITY
                        })
                    },
                    &mut |x: &[f32], g: &mut [f32]| self.gradient(grid, x, g),
                    Some(&mut step),
                    None,
                )?;
            }
            inner.flush();
            let mut said = text.take();
            if let Some(n) = lost.get() {
                said.truncate(n);
                p.put_out(&said);
                return Ok(None);
            }
            p.put_out(&said);
            for n in inner.take_notices().into_vec() {
                p.note(n.defect, n.detail);
            }
            if !((old - value) / old > self.tolerance as f32) {
                break;
            }
            if self.rigid {
                at = parameters(&orthonormal(&transform(&at)));
            }
        }
        if self.rigid {
            at = parameters(&orthonormal(&transform(&at)));
        }
        Ok(Some(Aligned {
            transform: transform(&at),
            value,
            steps,
            log,
        }))
    }
}
