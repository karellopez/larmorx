// SPDX-License-Identifier: Apache-2.0
//! The energy's terms that recon-all gives no weight (`-MAP`, `-DIST`, `-area`, `-LIKELIHOOD`), found by running
//! FreeSurfer's program on made heads and atlases. Over the nodes `p` at their places:
//!
//! - `-MAP`: `-log` of the sum of the densities of the image there under the labels that the atlas lists for `p` (their
//!   priors do not enter; a sum below 2^-23 counts as a millionth), over every node, the unknown ones too; its direction
//!   is the likelihood's, the pulls of the classes weighted by their shares of that sum;
//! - `-DIST`: `(|d| - |d0|)^2` over a node's 26 neighbours, `d` and `d0` the ways to them now and at the start; its
//!   direction `(|d| - |d0|) d / |d|`, summed;
//! - `-area`: `(a - a0)^2`, `a` the mean of the node's two volumes; its direction moves each corner of the two cells along
//!   the unit vector that changes the cell's volume most, by `a - a0`;
//! - `-LIKELIHOOD`: the energy of `-LL` once more; its direction the blurred image's slope over the class's deviation,
//!   towards the class's mean.

use rayon::prelude::*;

use crate::gca::Atlas;
use crate::model::NO_CLASS;
use crate::reg::{P3, PLACE_INVALID, Reg, Weights, cross, dot, sub};

use super::forms::Values;

/// The terms' weights.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extra {
    pub likelihood: f64,
    pub map: f64,
    pub distance: f64,
    pub area: f64,
}

impl Extra {
    pub fn any(&self) -> bool {
        *self != Extra::default()
    }
}

/// The least sum of densities that counts, and what a lesser one counts as.
const LEAST: f64 = f32::EPSILON as f64;
const TINY: f64 = 1e-6;
/// The least that pulls at all.
const NOTHING: f64 = 1e-15;

/// `v` made of length 1 (0 where it has none).
fn unit(v: P3) -> P3 {
    let n = dot(v, v).sqrt();
    if n > 0.0 { v.map(|c| c / n) } else { [0.0; 3] }
}

fn add(to: &mut P3, w: f64, v: P3) {
    for a in 0..3 {
        to[a] += w * v[a];
    }
}

/// The mean of a node's two volumes, or the one it has; 0 without any.
pub(crate) fn mean_volume(a: f32, b: f32) -> f64 {
    f64::from(match (a.is_nan(), b.is_nan()) {
        (false, false) => 0.5 * (a + b),
        (false, true) => a,
        (true, false) => b,
        (true, true) => 0.0,
    })
}

impl Reg<'_> {
    fn placed(&self, i: usize) -> bool {
        self.invalid.get(i).is_none_or(|&v| v != PLACE_INVALID)
    }

    /// Whether the terms pull at node `i`: it counts, and has a volume (at an edge between a first and a last face of
    /// the grid it has none).
    fn pulls(&self, i: usize) -> bool {
        self.counts(i) && !(self.a1o[i].is_nan() && self.a2o[i].is_nan())
    }

    fn at(&self, i: usize) -> [usize; 3] {
        let [_, ny, nz] = self.dims;
        [i / (ny * nz), i / nz % ny, i % nz]
    }

    /// The classes of the labels listed at node `i`'s prior point.
    fn listed<'a>(&self, atlas: &'a Atlas, i: usize) -> impl Iterator<Item = usize> + 'a {
        let own = self.at(i);
        let inside = (0..3).all(|a| own[a] < atlas.prior_dims[a]);
        let (point, node) = if inside {
            let [x, y, z] = own;
            let of = |a: usize| atlas.node_of_prior(own[a], a);
            (
                atlas.prior_index(x, y, z),
                atlas.node_index(of(0), of(1), of(2)),
            )
        } else {
            (0, 0)
        };
        let entries = if inside {
            atlas.prior_start[point] as usize..atlas.prior_start[point + 1] as usize
        } else {
            0..0
        };
        entries.filter_map(move |e| atlas.class_of(node, atlas.prior_label[e]))
    }

    /// The sum of the listed classes' densities at the inputs' values `of.v`, and into `of.pull` the pulls
    /// `S^-1 (mean - v)` by their shares of it.
    fn mixture(&self, atlas: &Atlas, i: usize, of: &mut Values) -> f64 {
        let Some(forms) = &self.forms else {
            return TINY;
        };
        let n = forms.n;
        of.pull.clear();
        of.pull.resize(2 * n, 0.0);
        let (sum_of, one) = of.pull.split_at_mut(n);
        let mut sum = 0.0;
        for c in self.listed(atlas, i) {
            let p = forms.density(c, &of.v);
            forms.pull(c, &of.v, one);
            sum += p;
            for (s, e) in sum_of.iter_mut().zip(&*one) {
                *s += p * e;
            }
        }
        for s in sum_of {
            *s = if sum < NOTHING { 0.0 } else { *s / sum };
        }
        of.pull.truncate(n);
        if sum < LEAST { TINY } else { sum }
    }

    /// The 26 neighbours of node `i`, held inside the grid.
    fn around(&self, i: usize) -> impl Iterator<Item = usize> {
        let (own, dims) = (self.at(i), self.dims);
        (0..27).filter(|k| *k != 13).map(move |k| {
            let step = [k / 9, k / 3 % 3, k % 3];
            let q: [usize; 3] =
                std::array::from_fn(|a| (own[a] + step[a]).saturating_sub(1).min(dims[a] - 1));
            (q[0] * dims[1] + q[1]) * dims[2] + q[2]
        })
    }

    /// `|d| - |d0|` and `d` for the way from node `i` to `q`.
    fn stretch(&self, p: &[P3], i: usize, q: usize) -> (f64, P3) {
        let (d, d0) = (sub(p[q], p[i]), sub(self.orig[q], self.orig[i]));
        (dot(d, d).sqrt() - dot(d0, d0).sqrt(), d)
    }

    /// Node `i`'s volume less its volume at the start (the means of those it has), 0 without one. (The start is the
    /// morph's making: `-align`'s new start does not move it.)
    fn swelling(&self, p: &[P3], i: usize) -> f64 {
        let [x, y, z] = self.at(i);
        let start = match self.area_start.get(i) {
            Some(&a) => a,
            None => mean_volume(self.a1o[i], self.a2o[i]),
        };
        let (a1, a2) = self.node_volumes(p, x, y, z);
        mean_volume(a1, a2) - start
    }

    /// The weighted sum of the terms at the positions `p` (without `-LIKELIHOOD`'s, which is the likelihood's own).
    pub(crate) fn extra_energy(&self, p: &[P3], w: &Extra) -> f64 {
        let atlas = self.atlas.as_ref().filter(|_| w.map != 0.0);
        let plane = (self.dims[1] * self.dims[2]).max(1);
        let slabs: Vec<[f64; 3]> = (0..p.len().div_ceil(plane))
            .into_par_iter()
            .map_init(Values::default, |of, x| {
                let mut s = [0.0f64; 3];
                for i in x * plane..((x + 1) * plane).min(p.len()) {
                    // (a label node is left out here as it is in the likelihood)
                    if let Some(atlas) = atlas.filter(|_| self.placed(i) && !self.label_node[i]) {
                        self.values_single(p[i], &mut of.v);
                        let sum = self.mixture(atlas, i, of);
                        s[0] -= larmorx_core::math::log(sum);
                    }
                    if w.distance != 0.0 && self.pulls(i) {
                        for q in self.around(i).filter(|&q| self.placed(q)) {
                            let (t, _) = self.stretch(p, i, q);
                            s[1] += t * t;
                        }
                    }
                    if w.area != 0.0 && self.pulls(i) {
                        let t = self.swelling(p, i);
                        s[2] += t * t;
                    }
                }
                s
            })
            .collect();
        let sum = |k: usize| slabs.iter().map(|s| s[k]).sum::<f64>();
        w.map * sum(0) + w.distance * sum(1) + w.area * sum(2)
    }

    /// The terms' part of every node's direction at the current positions, with several inputs' likelihood.
    pub(crate) fn extra_direction(&self, weights: &Weights) -> Vec<P3> {
        let w = &weights.extra;
        let atlas = self.atlas.as_ref();
        let p = &self.pos;
        let mut out = vec![[0.0f64; 3]; p.len()];
        out.par_iter_mut()
            .enumerate()
            .with_min_len(1024)
            .filter(|(i, _)| self.placed(*i))
            .for_each_init(Values::default, |of, (i, g)| {
                if let Some(to) = self.drawn_to.get(i).filter(|t| !t[0].is_nan()) {
                    *g = std::array::from_fn(|a| f64::from(to[a]) - p[i][a]);
                }
                if let Some(v) = self.pulled.get(i) {
                    *g = v.map(f64::from);
                }
                if self.several() && weights.l_ll != 0.0 {
                    self.several_direction(i, weights.l_ll, of, g);
                }
                if let Some(atlas) =
                    atlas.filter(|_| w.map != 0.0 && !(self.mending && self.label_node[i]))
                {
                    self.values_single(p[i], &mut of.v);
                    self.mixture(atlas, i, of);
                    self.along_slopes(p[i], w.map, &of.pull, g);
                }
                if let Some(atlas) = atlas.filter(|_| w.likelihood != 0.0 && !self.label_node[i])
                    && let Some(slopes) = &self.slopes
                    && self.class[i] != NO_CLASS
                {
                    let c = self.class[i] as usize;
                    let mean = f64::from(atlas.class_mean[c * atlas.ninputs]);
                    let var = f64::from(atlas.class_cov[c * atlas.ncov()]);
                    add(
                        g,
                        -w.likelihood / var.sqrt(),
                        slopes.at(self.image, p[i], mean),
                    );
                }
                if w.distance != 0.0 {
                    // (the energy counts the ways to neighbours without a volume, but not the ways from a node
                    // without one; the direction the other way round)
                    for q in self.around(i).filter(|&q| self.pulls(q)) {
                        let (t, d) = self.stretch(p, i, q);
                        add(g, w.distance * t, unit(d));
                    }
                }
                if w.area != 0.0 && (!self.invalid.is_empty() || self.pulls(i)) {
                    // (in an earlier morph every node is pulled)
                    self.area_direction(i, w.area, g);
                }
            });
        out
    }

    /// The vectors that change the volume of the cell of node `q` most, by its corners along x, y and z: the cell
    /// towards the next nodes, or towards the previous ones (`back`).
    fn normals(&self, q: usize, back: bool) -> Option<[P3; 3]> {
        let own = self.at(q);
        let mut edge = [[0.0; 3]; 3];
        for (a, e) in edge.iter_mut().enumerate() {
            let mut n = own;
            n[a] = if back {
                own[a].checked_sub(1)?
            } else {
                own[a] + 1
            };
            if n[a] >= self.dims[a] {
                return None;
            }
            let n = (n[0] * self.dims[1] + n[1]) * self.dims[2] + n[2];
            if !self.placed(n) || !self.placed(q) {
                return None;
            }
            *e = sub(self.pos[n], self.pos[q]);
        }
        let [x, y, z] = edge;
        Some([cross(y, z), cross(z, x), cross(x, y)])
    }

    /// `-area`'s part of node `i`'s direction.
    fn area_direction(&self, i: usize, w: f64, g: &mut P3) {
        let own = self.at(i);
        let t = self.swelling(&self.pos, i);
        let sum = |n: [P3; 3]| -> P3 { std::array::from_fn(|a| n[0][a] + n[1][a] + n[2][a]) };
        if let Some(n) = self.normals(i, false) {
            add(g, w * t, unit(sum(n)));
        }
        if let Some(n) = self.normals(i, true) {
            add(g, -w * t, unit(sum(n)));
        }
        for a in 0..3 {
            for back in [false, true] {
                // the neighbour one of whose cells node `i` is a corner of
                let mut q = own;
                q[a] = match back {
                    false if own[a] > 0 => own[a] - 1,
                    true if own[a] + 1 < self.dims[a] => own[a] + 1,
                    _ => continue,
                };
                let q = (q[0] * self.dims[1] + q[1]) * self.dims[2] + q[2];
                if let Some(n) = self.normals(q, back) {
                    let by = w * self.swelling(&self.pos, q);
                    add(g, if back { by } else { -by }, unit(n[a]));
                }
            }
        }
    }
}
