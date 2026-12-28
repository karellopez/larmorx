// SPDX-License-Identifier: Apache-2.0
//! The registration with several inputs (§3.1, §4.4, §4.7 step 2 with vectors), and the classes' Gaussians in any
//! number of inputs, which the terms recon-all does not use read too.
//!
//! The inputs' likelihood runs over one plain loop here: the lists and the wide vectors of
//! [`crate::likelihood`] are for the one input of recon-all's call.

use std::sync::Arc;

use larmorx_fs_core::Process;
use larmorx_fs_core::process::codes;
use rayon::prelude::*;

use crate::gca::Atlas;
use crate::image::Image;
use crate::model::{self, NO_CLASS};
use crate::reg::{D3, P3, PLACE_INVALID, Reg, Weights, along, dot, is_unknown};

/// Linux's number of `Numerical result out of range`.
const ERANGE: i32 = 34;

/// The classes' means, inverse covariances and `log det`.
#[derive(Clone, Debug, Default)]
pub struct Forms {
    pub n: usize,
    mean: Vec<f64>,
    inverse: Vec<f64>,
    pub logdet: Vec<f64>,
}

impl Forms {
    pub fn new(atlas: &Atlas) -> Forms {
        let n = atlas.ninputs;
        let classes = atlas.class_label.len();
        let each: Vec<(f64, Vec<f64>)> = (0..classes)
            .into_par_iter()
            .with_min_len(256)
            .map(|c| {
                let (det, inverse) = model::det_inverse(&model::covariance(atlas, c), n);
                (det, inverse.unwrap_or_else(|| vec![0.0; n * n]))
            })
            .collect();
        Forms {
            n,
            mean: atlas.class_mean.iter().map(|&m| f64::from(m)).collect(),
            inverse: each.iter().flat_map(|e| e.1.iter().copied()).collect(),
            logdet: each.iter().map(|e| larmorx_core::math::log(e.0)).collect(),
        }
    }

    pub fn mean(&self, c: usize) -> &[f64] {
        &self.mean[c * self.n..][..self.n]
    }

    /// `(v - mean)' S^-1 (v - mean)` of class `c`.
    pub fn squared(&self, c: usize, v: &[f64]) -> f64 {
        let (n, m, s) = (self.n, self.mean(c), &self.inverse[c * self.n * self.n..]);
        let mut sum = 0.0;
        for i in 0..n {
            for j in 0..n {
                sum += (v[i] - m[i]) * s[i * n + j] * (v[j] - m[j]);
            }
        }
        sum
    }

    /// `S^-1 (mean - v)` of class `c`, the differences held within 1000, into `out`.
    pub fn pull(&self, c: usize, v: &[f64], out: &mut [f64]) {
        let (n, m, s) = (self.n, self.mean(c), &self.inverse[c * self.n * self.n..]);
        for i in 0..n {
            out[i] = (0..n)
                .map(|j| s[i * n + j] * (m[j] - v[j]).clamp(-1000.0, 1000.0))
                .sum();
        }
    }

    /// The Gaussian density of class `c` at `v`.
    pub fn density(&self, c: usize, v: &[f64]) -> f64 {
        let turns = self.n as f64 * larmorx_core::math::log(2.0 * std::f64::consts::PI);
        larmorx_core::math::exp(-0.5 * (self.squared(c, v) + self.logdet[c] + turns))
    }
}

/// What a node reads: the inputs' values, the classes' pulls.
#[derive(Default)]
pub(crate) struct Values {
    pub v: Vec<f64>,
    pub pull: Vec<f64>,
}

impl Reg<'_> {
    /// The inputs after the first; the energies read them all from here on.
    pub(crate) fn with_more(&mut self, more: Vec<Image>, atlas: &Atlas) {
        self.blurred_more = more.iter().map(|m| Arc::new(m.clone())).collect();
        self.more = more;
        self.forms = Some(Forms::new(atlas));
    }

    pub(crate) fn several(&self) -> bool {
        !self.more.is_empty()
    }

    /// Every input's value at `p`.
    pub(crate) fn values(&self, p: P3, out: &mut Vec<f64>) {
        out.clear();
        out.push(self.image.sample(p));
        out.extend(self.more.iter().map(|m| m.sample(p)));
    }

    /// Adds `w` times each input's part of `pull` along its own slope at `p`, a slope of length 1.
    pub(crate) fn along_slopes(&self, p: P3, w: f64, pull: &[f64], g: &mut P3) {
        let mut add = |image: &Image, e: f64| {
            let mut u = image.gradient(p);
            let n = dot(u, u).sqrt();
            if n >= f64::from(f32::EPSILON) {
                u = u.map(|c| c / n);
            }
            for a in 0..3 {
                g[a] += w * e * u[a];
            }
        };
        if self.mending {
            let images = std::iter::once(self.image).chain(&self.more);
            images.zip(pull).for_each(|(image, &e)| add(image, e));
        } else {
            let images = std::iter::once(&self.blurred).chain(&self.blurred_more);
            images.zip(pull).for_each(|(image, &e)| add(image, e));
        }
    }

    /// A class without an inverse covariance that a node reads (FS-2325): FreeSurfer's error, and its status.
    pub(crate) fn stops_at_a_singular_class(&mut self, p: &mut Process) -> bool {
        let Some(forms) = self.forms.as_ref().filter(|f| f.n > 1) else {
            return false;
        };
        let flat = |i: usize| match self.class[i] {
            NO_CLASS => false,
            c => !forms.logdet[c as usize].is_finite(),
        };
        if !(0..self.pos.len()).any(|i| self.likely(i) && flat(i)) {
            return false;
        }
        p.errno = 0;
        self.fails(p, codes::BAD_PARM, b"singular covariance matrix!");
        true
    }

    /// `-LIKELIHOOD` with several inputs, which FreeSurfer refuses at the first step.
    pub(crate) fn stops_at_several_likelihoods(&mut self, p: &mut Process, w: &Weights) -> bool {
        if !self.several() || w.extra.likelihood == 0.0 {
            return false;
        }
        // (the label term comes first: its densities leave their error number, and `-TWM`'s points are read)
        p.errno = if w.l_label != 0.0 { ERANGE } else { 0 };
        if w.l_label != 0.0 && self.temporal.is_some() {
            self.temporal_at.clone_from(&self.pos);
        }
        let text = b"vector-based likelihood not written yet";
        self.fails(p, codes::UNSUPPORTED, text);
        true
    }

    fn fails(&mut self, p: &mut Process, code: i32, text: &[u8]) {
        p.flush();
        p.error_printf(code, text);
        p.flush();
        self.failed = Some(larmorx_fs_core::messages::exit_status(code));
    }

    fn likely(&self, i: usize) -> bool {
        !self.skip[i]
            && !self.label_node[i]
            && self.invalid.get(i).is_none_or(|&v| v != PLACE_INVALID)
    }

    /// The likelihood's energy (§4.4) of all the inputs at `p`, or at `p + dt g`.
    pub(crate) fn several_energy(&self, p: &[P3], line: Option<(&[D3], f64)>) -> f64 {
        let Some(forms) = &self.forms else {
            return 0.0;
        };
        let plane = (self.dims[1] * self.dims[2]).max(1);
        let slabs: Vec<f64> = (0..p.len().div_ceil(plane))
            .into_par_iter()
            .map_init(Values::default, |of, x| {
                let mut sum = 0.0;
                for i in (x * plane..((x + 1) * plane).min(p.len())).filter(|&i| self.likely(i)) {
                    let at = line.map_or(p[i], |(g, dt)| along(p[i], g[i], dt as f32));
                    self.values(at, &mut of.v);
                    sum += match self.class[i] {
                        NO_CLASS => of.v.iter().map(|v| v * v).sum::<f64>() / 4.0,
                        c => forms.squared(c as usize, &of.v) + forms.logdet[c as usize],
                    };
                }
                sum
            })
            .collect();
        slabs.iter().sum()
    }

    /// The likelihood's part of node `i`'s direction (§4.7 step 2).
    pub(crate) fn several_direction(&self, i: usize, w: f64, of: &mut Values, g: &mut P3) {
        let Some(forms) = self.forms.as_ref().filter(|_| self.likely(i)) else {
            return;
        };
        self.values(self.pos[i], &mut of.v);
        of.pull.resize(of.v.len(), 0.0);
        match self.class[i] {
            NO_CLASS => {
                for (e, v) in of.pull.iter_mut().zip(&of.v) {
                    *e = -v.clamp(-1000.0, 1000.0) / 4.0;
                }
            }
            c => forms.pull(c as usize, &of.v, &mut of.pull),
        }
        if is_unknown(self.label[i]) && of.v.iter().all(|&v| v == 0.0) {
            of.pull[0] = of.pull[0].min(0.5);
        }
        let pull = std::mem::take(&mut of.pull);
        self.along_slopes(self.pos[i], w, &pull, g);
        of.pull = pull;
    }
}

/// The label term's regional classifier (§4.8 step 1) in several inputs: per label, ascending, the averages of its
/// classes' means and covariances at the 27 nodes around one, by their priors.
pub(crate) struct RegionalOfMore {
    label: Vec<u16>,
    forms: Forms,
}

impl RegionalOfMore {
    pub fn new(atlas: &Atlas, node: [usize; 3], white: u16) -> RegionalOfMore {
        let (n, k) = (atlas.ninputs, atlas.ncov());
        let mut sums: std::collections::BTreeMap<u16, (f64, Vec<f64>)> = Default::default();
        for d in 0..27usize {
            let step = [d / 9, d / 3 % 3, d % 3];
            let mut q = [0usize; 3];
            let inside = (0..3).all(|a| {
                let at = node[a] + step[a];
                q[a] = at.wrapping_sub(1);
                at > 0 && at <= atlas.node_dims[a]
            });
            if !inside {
                continue;
            }
            let of = |a: usize| atlas.prior_of_node(q[a], a);
            let point = atlas.prior_index(of(0), of(1), of(2));
            let at = atlas.node_index(q[0], q[1], q[2]);
            for c in atlas.class_start[at] as usize..atlas.class_start[at + 1] as usize {
                let label = atlas.class_label[c];
                let w = f64::from(atlas.prior_weight(point, label));
                let (sum, of) = sums.entry(label).or_insert_with(|| (0.0, vec![0.0; n + k]));
                *sum += w;
                let numbers = atlas.class_mean[c * n..][..n]
                    .iter()
                    .chain(&atlas.class_cov[c * k..][..k]);
                for (s, &v) in of.iter_mut().zip(numbers) {
                    *s += w * f64::from(v);
                }
            }
        }
        let mut r = RegionalOfMore {
            label: Vec::new(),
            forms: Forms {
                n,
                ..Forms::default()
            },
        };
        for (label, (sum, of)) in sums {
            let of: Vec<f64> = of.iter().map(|v| v / sum).collect();
            let mut full = vec![0.0; n * n];
            let mut at = n;
            for i in 0..n {
                for j in i..n {
                    (full[i * n + j], full[j * n + i]) = (of[at], of[at]);
                    at += 1;
                }
            }
            let (det, inverse) = model::det_inverse(&full, n);
            let bright = matches!(label, 16 | 28 | 60) && of[0] > 90.0;
            r.label.push(if bright { white } else { label });
            r.forms.mean.extend_from_slice(&of[..n]);
            r.forms.logdet.push(larmorx_core::math::log(det));
            r.forms
                .inverse
                .extend(inverse.unwrap_or_else(|| vec![0.0; n * n]));
        }
        r
    }

    /// The most likely label at `v`: a later class wins a tie, an undefined density only as the first.
    pub fn most_likely(&self, v: &[f64]) -> u16 {
        let mut best = (0u16, f64::NEG_INFINITY);
        for (c, &label) in self.label.iter().enumerate() {
            let log = -0.5 * (self.forms.logdet[c] + self.forms.squared(c, v));
            if c == 0 && log.is_nan() {
                return label;
            }
            if c == 0 || log >= best.1 {
                best = (label, log);
            }
        }
        best.0
    }
}
