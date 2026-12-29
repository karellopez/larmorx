// SPDX-License-Identifier: Apache-2.0
//! The registration with several inputs (§3.1, §4.4, §4.7 step 2 with vectors), and the classes' Gaussians in any
//! number of inputs, which the terms recon-all does not use read too.
//!
//! The inputs' likelihood runs over one plain loop here: the lists and the wide vectors of
//! [`crate::likelihood`] are for the one input of recon-all's call.

use std::sync::Arc;

use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Environment, Process};
use rayon::prelude::*;

use crate::ca::several::{squared_by, wide_inverse};
use crate::em::criteria::matrix;
use crate::gca::Atlas;
use crate::image::Image;
use crate::model::{self, NO_CLASS};
use crate::reg::{D3, P3, PLACE_INVALID, Reg, Weights, along, dot, is_unknown};

/// Linux's number of `Numerical result out of range`.
pub(crate) const ERANGE: i32 = 34;

/// The classes' means, inverse covariances and `log det`, in FreeSurfer's precisions (§4.4). With several inputs the
/// distance's inverse is not the pull's: it leaves out the directions in which a class is ten thousand times narrower
/// than in its widest one.
#[derive(Clone, Debug, Default)]
pub struct Forms {
    pub n: usize,
    mean: Vec<f32>,
    /// The distance's: with one input the variance itself.
    wide: Vec<f32>,
    /// The pull's.
    inverse: Vec<f32>,
    pub logdet: Vec<f64>,
}

/// One class's numbers of [`Forms`], from its atlas.
fn form(p: &mut Process, atlas: &Atlas, c: usize) -> (Vec<f32>, Vec<f32>, f64) {
    let n = atlas.ninputs;
    let det = model::determinant(atlas, c);
    let logdet = larmorx_core::math::log(f64::from(det));
    if n == 1 {
        return (vec![det], vec![(1.0 / f64::from(det)) as f32], logdet);
    }
    let k = atlas.ncov();
    let whole = matrix(&atlas.class_cov[c * k..][..k], n, true);
    let plain = if det == 0.0 {
        vec![0.0; n * n]
    } else {
        larmorx_core::vnl_fixed::inverse::<f32>(&whole, n)
    };
    (wide_inverse(p, &whole, n), plain, logdet)
}

impl Forms {
    pub fn new(atlas: &Atlas) -> Forms {
        let n = atlas.ninputs;
        let classes = atlas.class_label.len();
        let own = || Process::silent(Environment::default(), Default::default());
        let each: Vec<(Vec<f32>, Vec<f32>, f64)> = (0..classes)
            .into_par_iter()
            .with_min_len(256)
            .map_init(own, |p, c| form(p, atlas, c))
            .collect();
        Forms {
            n,
            mean: atlas.class_mean.clone(),
            wide: each.iter().flat_map(|e| e.0.iter().copied()).collect(),
            inverse: each.iter().flat_map(|e| e.1.iter().copied()).collect(),
            logdet: each.iter().map(|e| e.2).collect(),
        }
    }

    pub fn mean(&self, c: usize) -> &[f32] {
        &self.mean[c * self.n..][..self.n]
    }

    /// `(v - mean)' S^-1 (v - mean)` of class `c`.
    pub fn squared(&self, c: usize, v: &[f64]) -> f64 {
        let (n, m, s) = (self.n, self.mean(c), &self.wide[c * self.n * self.n..]);
        if n == 1 {
            let d = v[0] as f32 - m[0];
            return f64::from(d * d / s[0]);
        }
        squared_by(&s[..n * n], n, |k| m[k] - v[k] as f32)
    }

    /// `S^-1 (mean - v)` of class `c`, the differences held within 1000, into `out`.
    pub fn pull(&self, c: usize, v: &[f64], out: &mut [f64]) {
        let (n, m, s) = (self.n, self.mean(c), &self.inverse[c * self.n * self.n..]);
        for i in 0..n {
            let part = |j: usize| s[i * n + j] * (m[j] - v[j] as f32).clamp(-1000.0, 1000.0);
            out[i] = f64::from((0..n).map(part).fold(0f32, |a, b| a + b));
        }
    }

    /// The Gaussian density of class `c` at `v`.
    pub fn density(&self, c: usize, v: &[f64]) -> f64 {
        let turns = self.n as f64 * larmorx_core::math::log(2.0 * std::f64::consts::PI);
        larmorx_core::math::exp(-0.5 * (self.squared(c, v) + self.logdet[c] + turns))
    }
}

/// What a node reads: the inputs' values, their slopes, a class's pulls.
#[derive(Default)]
pub(crate) struct Values {
    pub v: Vec<f64>,
    pub slopes: Vec<D3>,
    pub pull: Vec<f64>,
    pub window: super::slopes::Window,
}

impl Values {
    /// The pulls along the inputs' slopes, summed in single precision.
    pub fn along(&self) -> P3 {
        let mut sum = [0f32; 3];
        for (u, &e) in self.slopes.iter().zip(&self.pull) {
            for a in 0..3 {
                sum[a] += u[a] * e as f32;
            }
        }
        sum.map(f64::from)
    }
}

/// `g` with `w v` added, kept in single precision.
pub(crate) fn plus(g: P3, w: f64, v: P3) -> P3 {
    std::array::from_fn(|a| f64::from((g[a] + w * v[a]) as f32))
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

    /// Every input's value at `p` as the energies read it ([`Image::sample_single`]).
    pub(crate) fn values_single(&self, p: P3, out: &mut Vec<f64>) {
        out.clear();
        let every = std::iter::once(self.image).chain(&self.more);
        out.extend(every.map(|m| f64::from(m.sample_single(p))));
    }

    /// Every input's value at `p`.
    pub(crate) fn values(&self, p: P3, out: &mut Vec<f64>) {
        out.clear();
        out.push(self.image.sample(p));
        out.extend(self.more.iter().map(|m| m.sample(p)));
    }

    /// Every input's slope at `p`, of length 1 (one of nothing stays as it is), in single precision: the blurred
    /// inputs', or while folds are mended the inputs' own.
    pub(crate) fn unit_slopes(&self, p: P3, out: &mut Vec<D3>) {
        let unit = |image: &Image| -> D3 {
            let u = image.gradient(p);
            let n = dot(u, u).sqrt();
            let n = if n >= f64::from(f32::EPSILON) { n } else { 1.0 };
            u.map(|c| (c / n) as f32)
        };
        out.clear();
        if self.mending {
            out.extend(std::iter::once(self.image).chain(&self.more).map(unit));
        } else {
            let more = self.blurred_more.iter().map(|m| &**m);
            out.extend(std::iter::once(&*self.blurred).chain(more).map(unit));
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
                    self.values_single(at, &mut of.v);
                    sum += match self.class[i] {
                        NO_CLASS => {
                            let add = |s: f32, v: &f64| s + *v as f32 * *v as f32;
                            f64::from(of.v.iter().fold(0f32, add) / 4.0)
                        }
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
        self.values_single(self.pos[i], &mut of.v);
        of.pull.resize(of.v.len(), 0.0);
        match self.class[i] {
            NO_CLASS => {
                for (e, v) in of.pull.iter_mut().zip(&of.v) {
                    *e = -v.clamp(-1000.0, 1000.0) / 4.0;
                }
            }
            c => forms.pull(c as usize, &of.v, &mut of.pull),
        }
        if is_unknown(self.label[i]) && of.v.iter().all(|v| v.abs() < f64::from(f32::EPSILON)) {
            of.pull[0] = of.pull[0].min(0.5);
        }
        self.unit_slopes(self.pos[i], &mut of.slopes);
        *g = plus(*g, w, of.along());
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
        let mut sums: std::collections::BTreeMap<u16, (f32, Vec<f32>)> = Default::default();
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
                let w = atlas.prior_weight(point, label);
                let (sum, of) = sums.entry(label).or_insert_with(|| (0.0, vec![0.0; n + k]));
                *sum += w;
                let numbers = atlas.class_mean[c * n..][..n]
                    .iter()
                    .chain(&atlas.class_cov[c * k..][..k]);
                for (s, &v) in of.iter_mut().zip(numbers) {
                    *s += w * v;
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
        let mut p = Process::silent(Environment::default(), Default::default());
        for (label, (sum, of)) in sums {
            let share = (1.0 / f64::from(sum)) as f32;
            let of: Vec<f32> = of.iter().map(|v| v * share).collect();
            let full = matrix(&of[n..], n, true);
            let det = larmorx_core::vnl_fixed::determinant::<f32>(&full, n);
            let bright = matches!(label, 16 | 28 | 60) && of[0] > 90.0;
            r.label.push(if bright { white } else { label });
            r.forms.mean.extend_from_slice(&of[..n]);
            r.forms.logdet.push(larmorx_core::math::log(f64::from(det)));
            r.forms.wide.extend(wide_inverse(&mut p, &full, n));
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
