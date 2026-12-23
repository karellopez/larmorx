// SPDX-License-Identifier: Apache-2.0
//! The alignments after the search (`specs/freesurfer-mri-em-register.md` §4.7; the rules in full: the
//! options spec's §4a, "The EM alignment"): L-BFGS on minus the criterion over the transform's
//! twelve numbers, with FreeSurfer's gradient, which is not the criterion's own.

use std::io::Write;
use std::sync::{Arc, Mutex};

use rayon::prelude::*;

use larmorx_fs_core::{Process, Stop};

use super::affine::single;
use super::cli::{Rows, f};
use super::criterion::{Grid, Single};
use super::samples::Samples;
use crate::gca::Atlas;

/// The most rounds of the minimiser.
const ROUNDS: i32 = 6;
/// The samples of one piece of work; their sums are added in this order for any thread count.
const PIECE: usize = 4096;

/// What an alignment works on.
pub struct Problem<'a, V> {
    pub atlas: &'a Atlas,
    pub samples: &'a Samples,
    /// The samples' scores with the alignment's clamp.
    pub exact: &'a Single,
    pub grid: Grid<'a, V>,
    /// The input's voxel sizes and its value outside.
    pub sizes: [f32; 3],
    pub outside: f32,
    pub tolerance: f64,
    /// `-dt`, which scales the gradient.
    pub dt: f64,
    pub rigid: bool,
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

impl<V: Copy + Into<f32> + Sync> Problem<'_, V> {
    /// Minus the criterion of the parameters.
    fn cost(&self, p: &[f32]) -> f32 {
        single::inverse(&transform(p)).map_or(f32::INFINITY, |m| -self.exact.value(self.grid, &m))
    }

    /// FreeSurfer's gradient at the parameters.
    fn gradient(&self, p: &[f32], out: &mut [f32]) {
        let l = transform(p);
        let Some(m) = single::inverse(&l) else {
            return;
        };
        let s = self.samples;
        let spacing = self.atlas.prior_spacing;
        let [w, h, d] = self.grid.extent;
        let [sx, sy, sz] = self.sizes.map(|v| 2.0 * v);
        let value = |x: i64, y: i64, z: i64| -> f32 {
            let inside = |v: i64, n: usize| v >= 0 && v < n as i64;
            if inside(x, w) && inside(y, h) && inside(z, d) {
                self.grid.data[(z as usize * h + y as usize) * w + x as usize].into()
            } else {
                self.outside
            }
        };
        let pieces: Vec<(Vec<[f32; 9]>, f64)> = (0..s.len().div_ceil(PIECE))
            .into_par_iter()
            .map(|k| {
                let (mut terms, mut det) = (Vec::with_capacity(PIECE), 0.0f64);
                for i in k * PIECE..((k + 1) * PIECE).min(s.len()) {
                    let at = [0, 1, 2].map(|a| f32::from(s.point[a][i]) * spacing);
                    let q = single::place(&m, at).map(f32::round);
                    let ok = (0..3).all(|a| q[a] >= 0.0 && q[a] < self.grid.extent[a] as f32);
                    if !ok {
                        continue;
                    }
                    let [x, y, z] = q.map(|v| v as i64);
                    // the class of the sample's label at the node of the prior point nearest to
                    // where the transform puts the voxel (observed)
                    let v = single::place(&l, q);
                    let node = [0, 1, 2].map(|a| {
                        let last = self.atlas.prior_dims[a] - 1;
                        let p = (v[a] / spacing).round().max(0.0) as usize;
                        self.atlas.node_of_prior(p.min(last), a)
                    });
                    let n = self.atlas.node_index(node[0], node[1], node[2]);
                    let (mean, weight) = match self.atlas.class_of(n, s.label[i]) {
                        Some(c) => {
                            let v = self.atlas.class_cov[c * self.atlas.ncov()];
                            let inverse = (1.0 / f64::from(v)) as f32;
                            if v == 0.0 || !inverse.is_finite() {
                                continue;
                            }
                            det += f64::from(inverse);
                            (self.atlas.class_mean[c * self.atlas.ninputs], inverse)
                        }
                        None => (0.0, 1.0),
                    };
                    let slope = [
                        (value(x + 1, y, z) - value(x - 1, y, z)) / sx,
                        (value(x, y + 1, z) - value(x, y - 1, z)) / sy,
                        (value(x, y, z + 1) - value(x, y, z - 1)) / sz,
                    ];
                    let off = mean - value(x, y, z);
                    let mut t = [0f32; 9];
                    for (r, g) in slope.into_iter().enumerate() {
                        for (c, v) in q.into_iter().enumerate() {
                            t[3 * r + c] = g * (weight * (off * v));
                        }
                    }
                    terms.push(t);
                }
                (terms, det)
            })
            .collect();
        let (mut sum, mut det) = ([0f32; 9], 0.0f64);
        for (terms, d) in &pieces {
            for t in terms {
                sum.iter_mut().zip(t).for_each(|(a, b)| *a += b);
            }
            det += d;
        }
        let n = s.len().max(1) as f64;
        let scale = (self.dt / (det / n * n)) as f32;
        for r in 0..3 {
            for c in 0..3 {
                out[1 + 4 * r + c] = scale * sum[3 * r + c];
            }
        }
    }

    /// The alignment of `l`; its steps are numbered from `first`.
    pub fn run(&self, p: &mut Process, l: &Rows, first: i32) -> Result<Aligned, Stop> {
        let mut at = parameters(l);
        let mut value = self.cost(&at);
        let mut log = Vec::new();
        let mut steps = 0;
        if crate::diag::switch("LARMORX_EMREG_GRADIENT").is_some() {
            let mut g = vec![0f32; 13];
            self.gradient(&at, &mut g);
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
            let mut inner = Process::new(
                p.env.clone(),
                p.mode(),
                Box::new(text.clone()),
                Box::new(std::io::sink()),
            );
            {
                let mut step = |_: i32, v: f32, x: &[f32]| {
                    let now = first + steps;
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
                    &mut |x: &[f32]| self.cost(x),
                    &mut |x: &[f32], g: &mut [f32]| self.gradient(x, g),
                    Some(&mut step),
                    None,
                )?;
            }
            inner.flush();
            p.put_out(&text.take());
            for n in inner.take_notices().into_vec() {
                p.note(n.defect, n.detail);
            }
            if !((old - value) / old > self.tolerance as f32) {
                break;
            }
        }
        Ok(Aligned {
            transform: transform(&at),
            value,
            steps,
            log,
        })
    }
}
