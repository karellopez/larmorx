// SPDX-License-Identifier: Apache-2.0
//! `-gsmooth` (`specs/mri_ca_label.md` §5.20): an atlas smoothed by a Gaussian over its two grids.

use std::collections::BTreeMap;

use larmorx_core::defects::FS_2190;
use larmorx_core::math::exp_glibc;
use larmorx_fs_core::Process;
use rayon::prelude::*;

use crate::gca::{Atlas, Neighbours};

/// The first input's variance in every class of a smoothed atlas.
const VARIANCE: f32 = 25.0;

/// A weight below it counts for nothing.
const LEAST: f64 = f32::EPSILON as f64;

fn nint(v: f64) -> i32 {
    (if v < 0.0 { v - 0.5 } else { v + 0.5 }) as i32
}

/// The places of a window with their weights.
struct Window {
    /// Steps on the three axes, x outermost.
    steps: Vec<([i64; 3], f64)>,
    dims: [usize; 3],
}

impl Window {
    fn new(sigma: f32, dims: [usize; 3]) -> Window {
        let half = (3.0 * f64::from(sigma)).ceil() as i64;
        let two = 2.0 * f64::from(sigma) * f64::from(sigma);
        let mut steps = Vec::new();
        for x in -half..=half {
            for y in -half..=half {
                for z in -half..=half {
                    let far = (x * x + y * y + z * z) as f64;
                    let w = exp_glibc(-far / two);
                    if w >= LEAST {
                        steps.push(([x, y, z], w));
                    }
                }
            }
        }
        Window { steps, dims }
    }

    /// The places inside the grid around `o`, their weights adding up to 1.
    fn around(&self, o: usize) -> Vec<(usize, f64)> {
        let [_, ny, nz] = self.dims;
        let at = [o / (ny * nz), o / nz % ny, o % nz].map(|v| v as i64);
        let inside: Vec<(usize, f64)> = self
            .steps
            .iter()
            .filter_map(|&(by, w)| {
                let q = [0, 1, 2].map(|a| at[a] + by[a]);
                (0..3)
                    .all(|a| (0..self.dims[a] as i64).contains(&q[a]))
                    .then(|| ((q[0] as usize * ny + q[1] as usize) * nz + q[2] as usize, w))
            })
            .collect();
        let sum: f64 = inside.iter().map(|v| v.1).sum();
        inside
            .into_iter()
            .map(|(q, w)| (q, w / sum))
            .filter(|v| v.1 >= LEAST)
            .collect()
    }
}

/// A class in the making.
struct Class {
    mean: Vec<f32>,
    cov: Vec<f32>,
    training: f64,
    /// The labels on each side of the trained classes, with their sums over all of them.
    beside: [BTreeMap<u16, f32>; 6],
}

/// A smoothed node: its classes by label, and its training.
type Node = (BTreeMap<u16, Class>, i32);

fn node(a: &Atlas, window: &Window, n: usize) -> Node {
    let (inputs, ncov) = (a.ninputs, a.ncov());
    let mut classes: BTreeMap<u16, Class> = BTreeMap::new();
    let mut total = 0.0f64;
    let around = window.around(n);
    for &(q, w) in &around {
        total += w * f64::from(a.node_total[q]);
        for c in a.class_start[q] as usize..a.class_start[q + 1] as usize {
            if a.class_ntrain[c] < 1 {
                continue;
            }
            let by = w * f64::from(a.class_ntrain[c]);
            let class = classes.entry(a.class_label[c]).or_insert_with(|| Class {
                mean: vec![0.0; inputs],
                cov: vec![0.0; ncov],
                training: 0.0,
                beside: Default::default(),
            });
            class.training += by;
            let add = |s: &mut f32, v: f32| {
                // (the training times the value in single precision: a real atlas's likelihoods show it)
                let own = a.class_ntrain[c] as f32 * v;
                *s = (f64::from(*s) + w * f64::from(own)) as f32;
            };
            for (s, &v) in class.mean.iter_mut().zip(&a.class_mean[c * inputs..]) {
                add(s, v);
            }
            for (s, &v) in class.cov.iter_mut().zip(&a.class_cov[c * ncov..]) {
                add(s, v);
            }
            if let Some(nb) = &a.neighbours {
                for (s, side) in class.beside.iter_mut().enumerate() {
                    let of = nb.start[6 * c + s] as usize..nb.start[6 * c + s + 1] as usize;
                    side.extend(nb.label[of].iter().map(|&l| (l, 0.0)));
                }
            }
        }
    }
    if let Some(nb) = &a.neighbours {
        // (the trained classes choose the labels, every class adds to them)
        for &(q, w) in &around {
            for c in a.class_start[q] as usize..a.class_start[q + 1] as usize {
                let Some(class) = classes.get_mut(&a.class_label[c]) else {
                    continue;
                };
                for (s, side) in class.beside.iter_mut().enumerate() {
                    for i in nb.start[6 * c + s] as usize..nb.start[6 * c + s + 1] as usize {
                        if let Some(sum) = side.get_mut(&nb.label[i]) {
                            *sum = (f64::from(*sum) + w * f64::from(nb.prior[i])) as f32;
                        }
                    }
                }
            }
        }
    }
    for class in classes.values_mut() {
        for v in class.mean.iter_mut().chain(&mut class.cov) {
            *v = (f64::from(*v) / class.training) as f32;
        }
        class.cov[0] = VARIANCE;
        for side in &mut class.beside {
            let sum: f64 = side.values().map(|&v| f64::from(v)).sum();
            for v in side.values_mut() {
                *v = (f64::from(*v) / sum) as f32;
            }
        }
    }
    (classes, nint(total))
}

/// The atlas smoothed by a Gaussian of `mm` millimetres.
pub fn smooth(p: &mut Process, a: &Atlas, mm: f64) -> Atlas {
    let window = Window::new((mm / f64::from(a.node_spacing)) as f32, a.node_dims);
    let nodes: Vec<Node> = (0..a.nodes())
        .into_par_iter()
        .with_min_len(64)
        .map(|n| node(a, &window, n))
        .collect();
    let (inputs, ncov) = (a.ninputs, a.ncov());
    let mut out = Atlas {
        class_start: vec![0],
        class_label: Vec::new(),
        class_mean: Vec::new(),
        class_cov: Vec::new(),
        class_ntrain: Vec::new(),
        node_total: Vec::with_capacity(nodes.len()),
        prior_start: vec![0],
        prior_label: Vec::new(),
        prior_value: Vec::new(),
        prior_total: Vec::with_capacity(a.priors()),
        neighbours: a.neighbours.as_ref().map(|_| Neighbours {
            start: vec![0],
            ..Default::default()
        }),
        table: None,
        mr: a.mr.clone(),
        geometry: a.geometry.clone(),
        said: Vec::new(),
        ..*a
    };
    for (classes, total) in &nodes {
        out.node_total.push(*total);
        if classes.is_empty() {
            // (nothing trained around: the unknown label)
            out.class_label.push(0);
            out.class_mean.extend(std::iter::repeat_n(0.0, inputs));
            out.class_cov.push(VARIANCE);
            out.class_cov.extend(std::iter::repeat_n(0.0, ncov - 1));
            out.class_ntrain.push(0);
            if let Some(nb) = &mut out.neighbours {
                let end = nb.label.len() as u32;
                nb.start.extend([end; 6]);
            }
        }
        for (&label, class) in classes {
            out.class_label.push(label);
            out.class_mean.extend_from_slice(&class.mean);
            out.class_cov.extend_from_slice(&class.cov);
            out.class_ntrain.push(nint(class.training).max(1));
            if let Some(nb) = &mut out.neighbours {
                for side in &class.beside {
                    nb.label.extend(side.keys());
                    nb.prior.extend(side.values());
                    nb.start.push(nb.label.len() as u32);
                }
            }
        }
        out.class_start.push(out.class_label.len() as u32);
    }
    drop(nodes);
    // the priors: of the labels that the point's own node has now
    let window = Window::new((mm / f64::from(a.prior_spacing)) as f32, a.prior_dims);
    let [_, py, pz] = a.prior_dims;
    let points: Vec<(BTreeMap<u16, f32>, i32)> = (0..a.priors())
        .into_par_iter()
        .with_min_len(256)
        .map(|o| {
            let n = out.node_index(
                out.node_of_prior(o / (py * pz), 0),
                out.node_of_prior(o / pz % py, 1),
                out.node_of_prior(o % pz, 2),
            );
            let known =
                &out.class_label[out.class_start[n] as usize..out.class_start[n + 1] as usize];
            let mut found: BTreeMap<u16, f32> = BTreeMap::new();
            let mut total = 0.0f64;
            for (q, w) in window.around(o) {
                total += w * f64::from(a.prior_total[q].max(1));
                for e in a.prior_start[q] as usize..a.prior_start[q + 1] as usize {
                    if known.contains(&a.prior_label[e]) {
                        let sum = found.entry(a.prior_label[e]).or_insert(0.0);
                        *sum = (f64::from(*sum) + w * f64::from(a.prior_value[e])) as f32;
                    }
                }
            }
            let sum: f64 = found.values().map(|&v| f64::from(v)).sum();
            let found = found
                .into_iter()
                .map(|(l, v)| (l, (f64::from(v) / sum) as f32))
                .collect();
            (found, nint(total).max(1))
        })
        .collect();
    p.note(
        &FS_2190,
        "-gsmooth: the prior points keep their training counts",
    );
    let lost = p.mode().reproduce();
    for (found, total) in points {
        if found.is_empty() {
            out.prior_label.push(0);
            out.prior_value.push(1.0);
        }
        out.prior_label.extend(found.keys());
        out.prior_value.extend(found.values());
        out.prior_total.push(if lost { 0 } else { total });
        out.prior_start.push(out.prior_label.len() as u32);
    }
    out
}
