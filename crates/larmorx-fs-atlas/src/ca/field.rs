// SPDX-License-Identifier: Apache-2.0
//! The labels under the atlas's Markov field (`specs/mri_ca_label.md` §4.3): what every step of the
//! labelling asks of a voxel.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use super::table::{Form, IMPOSSIBLE, SEVERAL, Table};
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

    /// The class of `label` at voxel `o`'s own node, [`NO_CLASS`] without one.
    #[inline]
    pub fn class_at(&self, o: usize, label: u16) -> u32 {
        match self.point[o] {
            NONE => NO_CLASS,
            p => self
                .atlas
                .class_of(self.table.node[p as usize] as usize, label)
                .map_or(NO_CLASS, |c| c as u32),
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

    /// The mean of the posterior over the volume (weight `w`): slice by slice, in order. A voxel among
    /// its own label (nearly all are) takes its class's sum over the sides ([`Table::calm`]), and one
    /// of the dark background what its prior point always gives (`dark`: [`Field::in_the_dark`]).
    pub fn mean_posterior(&self, labels: &[u16], w: f64, dark: &[f64]) -> f64 {
        let [nx, ny, nz] = self.dims;
        let slice = nx * ny;
        let sums: Vec<f64> = (0..nz)
            .into_par_iter()
            .map_init(
                || vec![0u8; nx],
                |calm, z| {
                    let mut sum = 0.0;
                    for y in 0..ny {
                        let row = nx * (y + ny * z);
                        calm.fill(0);
                        if z > 0 && z + 1 < nz && y > 0 && y + 1 < ny {
                            let at = |o: usize| &labels[o..o + nx];
                            wide::run(Calm {
                                own: at(row),
                                beside: [
                                    at(row - nx),
                                    at(row + nx),
                                    at(row - slice),
                                    at(row + slice),
                                ],
                                calm,
                            });
                        }
                        for (x, &calm) in calm.iter().enumerate() {
                            let o = row + x;
                            let l = labels[o];
                            if calm != 0 {
                                let p = self.point[o];
                                if l == 0 && self.image[o] == 0.0 && p != NONE {
                                    let v = dark[p as usize];
                                    if !v.is_nan() {
                                        sum += v;
                                        continue;
                                    }
                                }
                                if let Some(v) = self.among_its_own(self.own(o, l), w) {
                                    sum += v;
                                    continue;
                                }
                            }
                            sum += self.posterior(labels, o, l, w);
                        }
                    }
                    sum
                },
            )
            .collect();
        sums.iter().sum::<f64>() / labels.len() as f64
    }

    /// The posterior of a label with itself on every side, where its class has seen that.
    #[inline]
    fn among_its_own(&self, own: Own, w: f64) -> Option<f64> {
        if own.class == NO_CLASS {
            return Some(own.log);
        }
        let sides = self.table.calm[own.class as usize];
        (!sides.is_nan()).then_some(own.log + w * sides)
    }

    /// Per prior point that lists only the unknown label, the posterior of that label with itself
    /// around it where the image is 0; NaN for another point.
    pub fn in_the_dark(&self, w: f64) -> Vec<f64> {
        (0..self.table.only.len() as u32)
            .into_par_iter()
            .with_min_len(4096)
            .map(|p| {
                let listed = self.listed(p);
                if self.table.only[p as usize] != 0 || listed.is_empty() {
                    return f64::NAN;
                }
                self.among_its_own(self.own_listed(listed.start, 0.0), w)
                    .unwrap_or(f64::NAN)
            })
            .collect()
    }

    /// The first labelling (§4.4): of the labels a voxel's prior point lists the one with the largest
    /// density times prior, the first of equal ones. The sum of the two logarithms is a single-precision
    /// number, and the prior's logarithm is one before it is added (three voxels in FreeSurfer's runs
    /// tell this from the other ways).
    pub fn first_labels(&self) -> Vec<u16> {
        let mut out = vec![0u16; self.point.len()];
        out.par_chunks_mut(4096).enumerate().for_each(|(k, out)| {
            for (i, out) in out.iter_mut().enumerate() {
                let o = k * 4096 + i;
                let p = self.point[o];
                if p == NONE {
                    continue;
                }
                let only = self.table.only[p as usize];
                if only != SEVERAL {
                    *out = only;
                    continue;
                }
                let listed = self.listed(p);
                let v = f64::from(self.image[o]);
                let mut best: Option<(f32, u16)> = None;
                for e in listed {
                    let class = self.table.class[e];
                    let s = if class == NO_CLASS {
                        IMPOSSIBLE as f32
                    } else {
                        let prior = f64::from(self.table.log_prior[e] as f32);
                        (self.forms[class as usize].log_density(v) + prior) as f32
                    };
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

/// Whether each voxel of a row has its own label on all six sides (never at the row's ends).
struct Calm<'a> {
    own: &'a [u16],
    beside: [&'a [u16]; 4],
    calm: &'a mut [u8],
}

impl Kernel for Calm<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let n = self.own.len();
        if n < 3 {
            return;
        }
        let (left, own, right) = (&self.own[..n - 2], &self.own[1..n - 1], &self.own[2..]);
        let [a, b, c, d] = self.beside.map(|r| &r[1..n - 1]);
        let calm = &mut self.calm[1..n - 1];
        for x in 0..n - 2 {
            let l = own[x];
            let same = (left[x] == l)
                & (right[x] == l)
                & (a[x] == l)
                & (b[x] == l)
                & (c[x] == l)
                & (d[x] == l);
            calm[x] = u8::from(same);
        }
    }
}
