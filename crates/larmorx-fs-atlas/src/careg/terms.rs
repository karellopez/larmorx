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
use crate::reg::{D3, P3, PLACE_INVALID, Reg, Weights, dot, sub};

use super::forms::{Values, plus};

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
/// A sum of densities that counts as [`TINY`] in the pulls.
const NOTHING: f64 = 1e-15;

/// `v` made of length 1 (0 where it has none).
fn unit(v: P3) -> P3 {
    let n = dot(v, v).sqrt();
    if n > 0.0 { v.map(|c| c / n) } else { [0.0; 3] }
}

/// `v` in single precision.
fn single(v: P3) -> P3 {
    v.map(|c| f64::from(c as f32))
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

    /// The sum of the listed classes' densities at the inputs' values `of.v`.
    fn mixture(&self, atlas: &Atlas, i: usize, of: &Values) -> f64 {
        let forms = self.forms.as_ref();
        let sum = |forms: &super::forms::Forms| -> f64 {
            let of = |c| forms.density(c, &of.v);
            self.listed(atlas, i).map(of).sum()
        };
        let sum = forms.map_or(0.0, sum);
        if sum < LEAST { TINY } else { sum }
    }

    /// The listed classes' pulls `S^-1 (mean - v)` along the inputs' slopes `of.slopes`, by their shares of that sum
    /// (each pull along the slopes in single precision, the sums and the quotient in double).
    fn pull_of_mixture(&self, atlas: &Atlas, i: usize, of: &mut Values) -> P3 {
        let (mut along, mut sum) = ([0.0; 3], 0.0);
        if let Some(forms) = &self.forms {
            of.pull.resize(forms.n, 0.0);
            for c in self.listed(atlas, i) {
                let p = forms.density(c, &of.v);
                forms.pull(c, &of.v, &mut of.pull);
                add(&mut along, p, of.along());
                sum += p;
            }
        }
        let sum = if sum < NOTHING { TINY } else { sum };
        along.map(|v| v / sum)
    }

    /// `-MAP`'s part of node `i`'s direction, nothing without its weight: the mixture's pull at the node's place.
    pub(crate) fn pull_of_the_image(&self, atlas: &Atlas, i: usize, weights: &Weights) -> P3 {
        let map = weights.extra.map;
        // (while folds are mended nothing has cleared the label term's marks)
        if map == 0.0 || !self.placed(i) || (self.mending && self.label_node[i]) {
            return [0.0; 3];
        }
        let mut of = Values::default();
        self.values_single(self.pos[i], &mut of.v);
        self.unit_slopes(self.pos[i], &mut of.slopes);
        plus([0.0; 3], map, self.pull_of_mixture(atlas, i, &mut of))
    }

    /// What draws node `i` before any term: to its place while `-align` makes a new start, or to the ventricles' edge while
    /// `-bigventricles` registers them.
    pub(crate) fn drawn(&self, i: usize) -> P3 {
        if let Some(v) = self.pulled.get(i) {
            return v.map(f64::from);
        }
        match self.drawn_to.get(i) {
            Some(to) if !to[0].is_nan() => {
                std::array::from_fn(|a| f64::from((f64::from(to[a]) - self.pos[i][a]) as f32))
            }
            _ => [0.0; 3],
        }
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

    /// Adds the terms' part of node `i`'s direction at the current positions to `g`, with several inputs' likelihood;
    /// `g` is kept in single precision after each.
    pub(crate) fn extra_direction(&self, i: usize, weights: &Weights, of: &mut Values, g: &mut P3) {
        if !self.placed(i) {
            return;
        }
        let w = &weights.extra;
        let atlas = self.atlas.as_ref();
        let p = &self.pos;
        if self.several() && weights.l_ll != 0.0 {
            self.several_direction(i, weights.l_ll, of, g);
        }
        if let Some(atlas) = atlas.filter(|_| w.likelihood != 0.0 && !self.label_node[i])
            && let Some(slopes) = &self.slopes
            && self.class[i] != NO_CLASS
        {
            let c = self.class[i] as usize;
            let mean = f64::from(atlas.class_mean[c * atlas.ninputs]);
            let var = f64::from(atlas.class_cov[c * atlas.ncov()]);
            let slope = slopes.at(self.image, p[i], [mean, var.sqrt()], &mut of.window);
            *g = plus(*g, -w.likelihood, slope);
        }
        if w.distance != 0.0 {
            // (the energy counts the ways to neighbours without a volume, but not the ways from a node
            // without one; the direction the other way round)
            let mut sum = [0.0; 3];
            for q in self.around(i).filter(|&q| self.pulls(q)) {
                let (t, d) = self.stretch(p, i, q);
                add(&mut sum, t, unit(d));
            }
            add(g, w.distance, sum);
            *g = single(*g);
        }
        if w.area != 0.0 && (!self.invalid.is_empty() || self.pulls(i)) {
            // (in an earlier morph every node is pulled)
            self.area_direction(i, w.area, g);
        }
    }

    /// The areas across the edges along x, y and z of node `q`'s cell towards the next nodes, or towards the previous ones
    /// (`back`; its edge along x then comes from the neighbour), in single precision as the barrier's.
    fn areas(&self, q: usize, back: bool) -> Option<[D3; 3]> {
        let own = self.at(q);
        let mut edge = [[0f32; 3]; 3];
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
            let (from, to) = if back && a == 0 { (n, q) } else { (q, n) };
            *e = sub(self.pos[to], self.pos[from]).map(|v| v as f32);
        }
        let [x, y, z] = edge;
        let cross = |a: D3, b: D3| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        Some([cross(y, z), cross(z, x), cross(x, y)])
    }

    /// `-area`'s part of node `i`'s direction: each cell it is a corner of pushes it along the unit vector that changes
    /// the cell's volume most, by what the cell's node lacks of its volume at the start (in single precision, the
    /// cells in the barrier's order).
    fn area_direction(&self, i: usize, w: f64, g: &mut P3) {
        let own = self.at(i);
        let mut sum = [0f32; 3];
        let mut push = |q: usize, v: D3| {
            let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let by = -(self.swelling(&self.pos, q) as f32);
            if length > 0.0 {
                for a in 0..3 {
                    sum[a] += by * (v[a] / length);
                }
            }
        };
        for back in [false, true] {
            if let Some([x, y, z]) = self.areas(i, back) {
                let of = |a: usize| {
                    if back {
                        (x[a] - z[a]) - y[a]
                    } else {
                        -((x[a] + z[a]) + y[a])
                    }
                };
                push(i, [of(0), of(1), of(2)]);
            }
            for a in 0..3 {
                // the neighbour one of whose cells node `i` is a corner of
                let mut q = own;
                q[a] = match back {
                    false if own[a] > 0 => own[a] - 1,
                    true if own[a] + 1 < self.dims[a] => own[a] + 1,
                    _ => continue,
                };
                let q = (q[0] * self.dims[1] + q[1]) * self.dims[2] + q[2];
                if let Some(of) = self.areas(q, back) {
                    push(
                        q,
                        if back && a == 0 {
                            of[a].map(|v| -v)
                        } else {
                            of[a]
                        },
                    );
                }
            }
        }
        *g = plus(*g, w, sum.map(f64::from));
    }
}
