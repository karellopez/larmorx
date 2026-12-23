// SPDX-License-Identifier: Apache-2.0
//! The labels under the atlas's Markov field (`specs/mri_ca_label.md` §4.3): what every step of the
//! labelling asks of a voxel.

use rayon::prelude::*;

use super::table::{Form, IMPOSSIBLE, Table};
use crate::gca::{Atlas, Neighbours};
use crate::model::NO_CLASS;
use crate::renorm::NONE;

/// What the labelling reads of the image and the atlas.
pub struct Field<'a> {
    pub atlas: &'a Atlas,
    pub table: &'a Table,
    pub forms: &'a [Form],
    pub beside: Option<&'a Neighbours>,
    /// The image's values and extents (x fastest).
    pub image: &'a [f32],
    pub dims: [usize; 3],
    /// Each voxel's prior point.
    pub point: &'a [u32],
}

/// A label at a voxel: its class and the parts of its posterior that no neighbour changes.
#[derive(Clone, Copy, Debug)]
pub struct Own {
    pub class: u32,
    pub log: f64,
}

/// The six face neighbours of a voxel, itself where the volume ends.
#[derive(Clone, Copy, Debug)]
pub struct Beside(pub [usize; 6]);

impl Field<'_> {
    #[inline]
    pub fn beside_of(&self, o: usize) -> Beside {
        let [w, h, d] = self.dims;
        let wh = w * h;
        let (x, y, z) = (o % w, (o / w) % h, o / wh);
        Beside([
            if x + 1 < w { o + 1 } else { o },
            if x > 0 { o - 1 } else { o },
            if y + 1 < h { o + w } else { o },
            if y > 0 { o - w } else { o },
            if z + 1 < d { o + wh } else { o },
            if z > 0 { o - wh } else { o },
        ])
    }

    /// The labels that prior point `p` lists.
    #[inline]
    pub fn listed(&self, p: u32) -> std::ops::Range<usize> {
        let p = p as usize;
        self.atlas.prior_start[p] as usize..self.atlas.prior_start[p + 1] as usize
    }

    /// The class and the density with the prior of the label listed at `e`.
    #[inline]
    pub fn own_listed(&self, e: usize, v: f64) -> Own {
        let class = self.table.class[e];
        if class == NO_CLASS {
            return Own {
                class,
                log: IMPOSSIBLE,
            };
        }
        Own {
            class,
            log: self.forms[class as usize].log_density(v) + self.table.log_prior[e],
        }
    }

    /// The same for `label` at voxel `o`, listed or not.
    #[inline]
    pub fn own(&self, o: usize, label: u16) -> Own {
        let p = self.point[o];
        let nothing = Own {
            class: NO_CLASS,
            log: if label == 0 { 0.0 } else { IMPOSSIBLE },
        };
        if p == NONE {
            return nothing;
        }
        let v = f64::from(self.image[o]);
        let listed = self.listed(p);
        if listed.is_empty() {
            return nothing;
        }
        for e in listed {
            if self.atlas.prior_label[e] == label {
                return self.own_listed(e, v);
            }
        }
        let class = self.table.class_unlisted(self.atlas, p as usize, label);
        if class == NO_CLASS {
            return Own {
                class,
                log: IMPOSSIBLE,
            };
        }
        Own {
            class,
            log: self.forms[class as usize].log_density(v) + self.table.log_unlisted[p as usize],
        }
    }

    /// The logarithm of `other`'s share on side `s` of `class`; `never` for a label not seen there.
    #[inline]
    pub fn log_side(&self, class: u32, s: usize, other: u16, never: f64) -> f64 {
        let Some(nb) = self.beside else {
            return never;
        };
        let at = class as usize * 6 + s;
        let (a, b) = (nb.start[at] as usize, nb.start[at + 1] as usize);
        for i in a..b {
            if nb.label[i] == other {
                // a share of about nothing is one never seen
                return if f64::from(nb.prior[i]).abs() < 1e-15 {
                    never
                } else {
                    self.table.log_beside[i]
                };
            }
        }
        never
    }

    /// The logarithm for a label never seen beside voxel `o`.
    #[inline]
    pub fn never(&self, o: usize) -> f64 {
        self.table.log_never[self.table.node[self.point[o] as usize] as usize]
    }

    /// The part of the posterior the neighbours make: `label`, tried at voxel `o`.
    #[inline]
    pub fn sides(&self, labels: &[u16], o: usize, label: u16, class: u32, beside: &Beside) -> f64 {
        let never = self.never(o);
        if self.beside.is_none() {
            return never;
        }
        let mut sum = 0.0;
        for (s, &q) in beside.0.iter().enumerate() {
            let other = if q == o { label } else { labels[q] };
            sum += self.log_side(class, s, other, never);
        }
        sum
    }

    /// The Gibbs log posterior of `label` at voxel `o` with weight `w`.
    pub fn posterior(&self, labels: &[u16], o: usize, label: u16, w: f64) -> f64 {
        let own = self.own(o, label);
        if own.class == NO_CLASS {
            return own.log;
        }
        own.log + w * self.sides(labels, o, label, own.class, &self.beside_of(o))
    }

    /// The mean of the posterior over the volume (weight `w`): slice by slice, in order.
    pub fn mean_posterior(&self, labels: &[u16], w: f64) -> f64 {
        let slice = self.dims[0] * self.dims[1];
        let sums: Vec<f64> = (0..self.dims[2])
            .into_par_iter()
            .map(|z| {
                (z * slice..(z + 1) * slice)
                    .map(|o| self.posterior(labels, o, labels[o], w))
                    .sum()
            })
            .collect();
        sums.iter().sum::<f64>() / labels.len() as f64
    }

    /// The first labelling (§4.4): of the labels a voxel's prior point lists the one with the largest
    /// density times prior, in single precision, the first of equal ones.
    pub fn first_labels(&self) -> Vec<u16> {
        let mut out = vec![0u16; self.point.len()];
        out.par_chunks_mut(4096).enumerate().for_each(|(k, out)| {
            for (i, out) in out.iter_mut().enumerate() {
                let o = k * 4096 + i;
                let p = self.point[o];
                if p == NONE {
                    continue;
                }
                let listed = self.listed(p);
                if listed.len() <= 1 {
                    *out = listed
                        .map(|e| self.atlas.prior_label[e])
                        .next()
                        .unwrap_or(0);
                    continue;
                }
                let v = f64::from(self.image[o]);
                let mut best: Option<(f32, u16)> = None;
                for e in listed {
                    let s = self.own_listed(e, v).log as f32;
                    if best.is_none_or(|(b, _)| s > b) {
                        best = Some((s, self.atlas.prior_label[e]));
                    }
                }
                *out = best.map_or(0, |(_, l)| l);
            }
        });
        out
    }
}
