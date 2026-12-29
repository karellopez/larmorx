// SPDX-License-Identifier: Apache-2.0
//! The atlas made ready for the labelling: the posterior of a label at a voxel
//! (`specs/mri_ca_label.md` §4.3) as a few loads.
//!
//! - Per prior point: its node; per label it lists: the class (the node's, or the nearest node's
//!   trained one) and the logarithm of the prior; the logarithm for a label it does not list.
//! - Per class: mean, inverse variance and the density's constant; per side the labels seen there
//!   with the logarithms of their priors.
//! - Per node: the logarithm for a label never seen on a side.
//!
//! A label that its voxel's prior point does not list (one that an earlier step gave) is looked up in
//! the node, then among the nearest nodes; what the search finds is kept.

use std::collections::HashMap;
use std::sync::RwLock;

use rayon::prelude::*;

use crate::gca::Atlas;
use crate::model::{NO_CLASS, nearest_class};

/// The density of a class of one input. The operations are FreeSurfer's one by one, in its precisions:
/// `(255 m) / m` falls on either side of 255 with the last bit of `m`, so the order of the first
/// Gibbs pass, and with it a voxel in a head, shows every one of them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Form {
    pub mean: f64,
    pub variance: f64,
    /// `-log(sqrt(variance))`.
    pub top: f64,
    /// `1 / (sqrt(2 pi) sqrt(variance))`.
    pub height: f64,
}

impl Form {
    pub fn new(mean: f32, variance: f32) -> Form {
        let var = f64::from(variance);
        Form {
            mean: f64::from(mean),
            variance: var,
            top: -log(var.sqrt()),
            height: 1.0 / ((2.0 * std::f64::consts::PI).sqrt() * var.sqrt()),
        }
    }

    /// The squared distance of `v` from the mean in standard deviations, in single precision throughout.
    #[inline(always)]
    pub fn squared(&self, v: f64) -> f64 {
        let d = v as f32 - self.mean as f32;
        f64::from(d * d / self.variance as f32)
    }

    /// The logarithm of the density at `v`, without the `2 pi`.
    #[inline(always)]
    pub fn log_density(&self, v: f64) -> f64 {
        self.top - 0.5 * self.squared(v)
    }

    /// The density at `v`.
    pub fn density(&self, v: f64) -> f64 {
        self.height * larmorx_core::math::exp_glibc(-0.5 * self.squared(v))
    }
}

/// A label that its voxel cannot have.
pub const IMPOSSIBLE: f64 = -1e8;

/// Of [`Table::only`]: a prior point that lists several labels.
pub const SEVERAL: u16 = u16::MAX;

/// The hypointensities.
pub fn is_hypo(l: u16) -> bool {
    (77..=82).contains(&l)
}

/// The white matter's hypointensities: of the hypointensities, those §4.6 leaves alone (label 80,
/// another tissue's, is relabelled where it is unlikely: observed).
pub fn is_white_hypo(l: u16) -> bool {
    (77..=79).contains(&l)
}

/// The prior the program computes with where a stored one is about nothing.
const LEAST: f64 = 1e-10;

/// The C library's logarithm, as FreeSurfer's program has it, in both modes ([`Form`]).
fn log(v: f64) -> f64 {
    larmorx_core::math::log_glibc(v)
}

/// The logarithm of a prior: single precision throughout (observed in `-write_probs`' images).
fn log_prior(v: f64) -> f64 {
    f64::from(larmorx_core::math::logf_glibc(v as f32))
}

/// Of a run of prior points: their entries' classes and logarithms, and a point's logarithm of a label it does not
/// list and its likeliest label.
type Points = (Vec<u32>, Vec<f64>, Vec<f64>, Vec<i32>);

/// The atlas's grids and priors, which no step of the labelling changes, with the classes chosen.
pub struct Table {
    /// The node of each prior point.
    pub node: Vec<u32>,
    /// Per prior entry the class of its label at the point ([`NO_CLASS`]: none in the atlas).
    pub class: Vec<u32>,
    /// Per prior entry the logarithm of its prior.
    pub log_prior: Vec<f64>,
    /// Per prior entry whether its label stands earlier in its point's list (after `-lh`, `-rh` or
    /// `-nocerebellum`, which make several labels the unknown one); empty when none does. The
    /// program finds the first.
    pub again: Vec<bool>,
    /// Per prior point the logarithm for a label it does not list.
    pub log_unlisted: Vec<f64>,
    /// Per prior point the only label it lists, 0 when it lists none, [`SEVERAL`] when it lists more.
    pub only: Vec<u16>,
    /// Per class the sum of the logarithms on its six sides when its own label is on all of them, NaN
    /// where one was never seen there.
    pub calm: Vec<f64>,
    /// Per prior point its likeliest label (the first largest prior), -1 without labels.
    pub likeliest: Vec<i32>,
    /// The logarithms of the priors of [`crate::gca::Neighbours`].
    pub log_beside: Vec<f64>,
    /// Per node the logarithm for a label never seen on a side of it.
    pub log_never: Vec<f64>,
    /// The classes found for labels their points do not list, by node and label.
    found: RwLock<HashMap<(u32, u16), u32>>,
}

/// The share a table gives a label it has never seen: `0.1` over the training count.
fn unseen(total: i32) -> f64 {
    if total > 0 {
        f64::from(0.1f32 / total as f32)
    } else {
        LEAST
    }
}

impl Table {
    pub fn new(a: &Atlas) -> Table {
        let [px, py, pz] = a.prior_dims;
        let to = |n: usize, axis: usize| -> Vec<usize> {
            (0..n).map(|p| a.node_of_prior(p, axis)).collect()
        };
        let (tx, ty, tz) = (to(px, 0), to(py, 1), to(pz, 2));
        let point = |p: usize| [tx[p / (py * pz)], ty[(p / pz) % py], tz[p % pz]];
        let node: Vec<u32> = (0..a.priors())
            .into_par_iter()
            .with_min_len(4096)
            .map(|p| {
                let [x, y, z] = point(p);
                a.node_index(x, y, z) as u32
            })
            .collect();
        let entries = |p: usize| a.prior_start[p] as usize..a.prior_start[p + 1] as usize;
        let per_point: Vec<Points> = (0..a.priors())
            .into_par_iter()
            .fold(
                || (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
                |(mut class, mut logs, mut unlisted, mut likeliest), p| {
                    let mut most = (0.0f32, -1);
                    for e in entries(p) {
                        let l = a.prior_label[e];
                        class.push(class_near(a, node[p] as usize, || point(p), l));
                        let v = a.prior_value[e];
                        logs.push(if v == 1.0 {
                            0.0
                        } else {
                            log_prior(if f64::from(v).abs() < 1e-15 {
                                LEAST
                            } else {
                                f64::from(v)
                            })
                        });
                        if v > most.0 || most.1 < 0 {
                            most = (v, i32::from(l));
                        }
                    }
                    unlisted.push(log_prior(unseen(a.prior_total[p])));
                    likeliest.push(most.1);
                    (class, logs, unlisted, likeliest)
                },
            )
            .collect();
        let mut t = Table {
            node,
            class: Vec::with_capacity(a.prior_label.len()),
            log_prior: Vec::with_capacity(a.prior_label.len()),
            again: again(a),
            log_unlisted: Vec::with_capacity(a.priors()),
            likeliest: Vec::with_capacity(a.priors()),
            only: Vec::with_capacity(a.priors()),
            calm: Vec::new(),
            log_beside: Vec::new(),
            log_never: a.node_total.iter().map(|&n| log_prior(unseen(n))).collect(),
            found: RwLock::new(HashMap::new()),
        };
        for (class, logs, unlisted, likeliest) in per_point {
            t.class.extend(class);
            t.log_prior.extend(logs);
            t.log_unlisted.extend(unlisted);
            t.likeliest.extend(likeliest);
        }
        t.only = a
            .prior_start
            .par_windows(2)
            .with_min_len(4096)
            .map(|s| match s[1] - s[0] {
                0 => 0,
                1 => a.prior_label[s[0] as usize],
                _ => SEVERAL,
            })
            .collect();
        t.calm = vec![f64::NAN; a.class_label.len()];
        if let Some(nb) = &a.neighbours {
            t.log_beside = nb
                .prior
                .par_iter()
                .with_min_len(4096)
                .map(|&v| {
                    if v == 1.0 {
                        0.0
                    } else {
                        log_prior(f64::from(v))
                    }
                })
                .collect();
            t.calm = a
                .class_label
                .par_iter()
                .enumerate()
                .with_min_len(4096)
                .map(|(c, &l)| {
                    (0..6)
                        .map(|s| {
                            let of = nb.start[6 * c + s] as usize..nb.start[6 * c + s + 1] as usize;
                            of.clone()
                                .find(|&i| nb.label[i] == l)
                                .filter(|&i| nb.prior[i].abs() >= f32::EPSILON)
                                .map_or(f64::NAN, |i| t.log_beside[i])
                        })
                        .sum()
                })
                .collect();
        }
        t
    }

    /// The class of `label` at a voxel of prior point `p` that does not list it.
    pub fn class_unlisted(&self, a: &Atlas, p: usize, label: u16) -> u32 {
        let node = self.node[p];
        if let Some(c) = a.class_of(node as usize, label) {
            return c as u32;
        }
        let key = (node, label);
        if let Some(&c) = self
            .found
            .read()
            .ok()
            .and_then(|f| f.get(&key).copied())
            .as_ref()
        {
            return c;
        }
        let [_, ny, nz] = a.node_dims;
        let n = node as usize;
        let c = class_near(a, n, || [n / (ny * nz), (n / nz) % ny, n % nz], label);
        if let Ok(mut f) = self.found.write() {
            f.insert(key, c);
        }
        c
    }
}

/// [`Table::again`].
fn again(a: &Atlas) -> Vec<bool> {
    let twice: Vec<bool> = (0..a.priors())
        .into_par_iter()
        .with_min_len(4096)
        .flat_map_iter(|p| {
            let of = &a.prior_label[a.prior_start[p] as usize..a.prior_start[p + 1] as usize];
            (0..of.len()).map(move |k| of[..k].contains(&of[k]))
        })
        .collect();
    if twice.contains(&true) {
        twice
    } else {
        Vec::new()
    }
}

/// The class of `label` at a node: its own, else the nearest node's trained one.
fn class_near(a: &Atlas, node: usize, at: impl Fn() -> [usize; 3], label: u16) -> u32 {
    a.class_of(node, label)
        .or_else(|| nearest_class(a, at(), label))
        .map_or(NO_CLASS, |c| c as u32)
}

/// The classes' densities, made again whenever a step has changed the means or the variances.
pub fn forms(a: &Atlas) -> Vec<Form> {
    a.class_mean
        .par_iter()
        .zip(&a.class_cov)
        .with_min_len(4096)
        .map(|(&mean, &var)| Form::new(mean, var))
        .collect()
}
