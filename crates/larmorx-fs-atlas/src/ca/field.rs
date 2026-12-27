// SPDX-License-Identifier: Apache-2.0
//! The labels under the atlas's Markov field (`specs/mri_ca_label.md` §4.3): what every step of the
//! labelling asks of a voxel.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use super::several::Densities;
use super::table::{IMPOSSIBLE, SEVERAL, Table};
use crate::gca::{Atlas, Neighbours};
use crate::model::NO_CLASS;
use crate::renorm::NONE;

/// What the labelling reads of the image and the atlas.
pub struct Field<'a> {
    pub atlas: &'a Atlas,
    pub table: &'a Table,
    pub forms: &'a Densities,
    pub beside: Option<&'a Neighbours>,
    /// The image's values (x fastest; of several inputs one image after the other) and extents.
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
    /// The logarithm of class `c`'s density at voxel `o`, without the `2 pi`.
    #[inline(always)]
    pub fn log_density(&self, c: usize, o: usize) -> f64 {
        match self.forms {
            Densities::One(f) => f[c].log_density(f64::from(self.image[o])),
            Densities::Several(s) => s.log_density(c, self.image, o),
        }
    }

    /// Class `c`'s density at voxel `o`.
    #[inline(always)]
    pub fn density(&self, c: usize, o: usize) -> f64 {
        match self.forms {
            Densities::One(f) => f[c].density(f64::from(self.image[o])),
            Densities::Several(s) => s.density(c, self.image, o),
        }
    }

    /// [`Field::density`] as the hippocampus asks for it: a single-precision number, 0 far from the class.
    pub fn plain_density(&self, c: usize, o: usize) -> f64 {
        f64::from(self.density(c, o) as f32)
    }

    /// The squared distance of voxel `o` from class `c`, in its deviations.
    #[inline(always)]
    pub fn squared(&self, c: usize, o: usize) -> f64 {
        match self.forms {
            Densities::One(f) => f[c].squared(f64::from(self.image[o])),
            Densities::Several(s) => s.squared(c, self.image, o),
        }
    }

    /// How many inputs there are.
    #[inline(always)]
    pub fn inputs(&self) -> usize {
        self.atlas.ninputs
    }

    /// The sum of the squares, in single precision, of how far voxel `o` is from the means `mean`.
    #[inline(always)]
    pub fn far_squared(&self, mean: &[f32], o: usize) -> f32 {
        let every = self.point.len();
        let mut sum = 0f32;
        for (k, m) in mean.iter().enumerate() {
            let d = m - self.image[o + k * every];
            sum += d * d;
        }
        sum
    }

    /// Class `c`'s means.
    #[inline(always)]
    pub fn means(&self, c: usize) -> &[f32] {
        let n = self.inputs();
        &self.atlas.class_mean[c * n..][..n]
    }

    /// How far voxel `o`'s values are from class `c`'s means.
    #[inline(always)]
    pub fn far(&self, c: usize, o: usize) -> f64 {
        if self.inputs() == 1 {
            return (f64::from(self.image[o]) - f64::from(self.atlas.class_mean[c])).abs();
        }
        f64::from(f64::from(self.far_squared(self.means(c), o)).sqrt() as f32)
    }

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

    /// The class and, at voxel `o`, the density with the prior of the label listed at `e`.
    #[inline]
    pub fn own_listed(&self, e: usize, o: usize) -> Own {
        let class = self.table.class[e];
        if class == NO_CLASS {
            return Own {
                class,
                log: IMPOSSIBLE,
            };
        }
        Own {
            class,
            log: self.log_density(class as usize, o) + self.table.log_prior[e],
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
        let listed = self.listed(p);
        if listed.is_empty() {
            return nothing;
        }
        for e in listed {
            if self.atlas.prior_label[e] == label {
                return self.own_listed(e, o);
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
            log: self.log_density(class as usize, o) + self.table.log_unlisted[p as usize],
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
                return if nb.prior[i].abs() < f32::EPSILON {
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

    /// The label of voxel `o` (prior point `p`), whose likeliest is `best`, when it may hold a share of each of two
    /// labels (§5.16): the likelier one of the pair whose mixtures fit the first input's value better than `best`.
    fn of_a_mixture(&self, o: usize, p: u32, best: (f32, u16)) -> u16 {
        use larmorx_core::math::{exp_glibc, log_glibc, pow_glibc};
        let node = self.table.node[p as usize] as usize;
        let x = f64::from(self.image[o]);
        // each label with a class at the node: its score, prior, first mean and variance
        let known: Vec<(u16, f32, f64, f64, f64)> = self
            .listed(p)
            .filter_map(|e| {
                let label = self.atlas.prior_label[e];
                let c = self.atlas.class_of(node, label)?;
                let own = self.log_density(c, o) + f64::from(self.table.log_prior[e] as f32);
                Some((
                    label,
                    own as f32,
                    f64::from(self.atlas.prior_value[e]),
                    f64::from(self.means(c)[0]),
                    f64::from(self.atlas.class_cov[c * self.atlas.ncov()]),
                ))
            })
            .collect();
        let mut most = (-10_000.0f32, None);
        for (i, a) in known.iter().enumerate() {
            for b in &known[i + 1..] {
                let (mut sum, mut share) = (0.0, 0.0);
                for _ in 0..100 {
                    let rest = 1.0 - share;
                    let (u, v) = (share * a.3 + rest * b.3, share * a.4 + rest * b.4);
                    sum += 0.01
                        * pow_glibc(v, -0.5)
                        * exp_glibc(-(x - u) * (x - u) / (2.0 * v))
                        * pow_glibc(a.2, share)
                        * pow_glibc(b.2, rest);
                    share += 0.01;
                }
                let of = log_glibc(sum) as f32;
                if of > most.0 {
                    most = (of, Some((a, b)));
                }
            }
        }
        match most {
            (of, Some((a, b))) if of > best.0 && a.0 != best.1 && b.0 != best.1 => {
                if a.1 > b.1 {
                    a.0
                } else {
                    b.0
                }
            }
            _ => best.1,
        }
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
    /// around it where the image is 0; NaN for another point, and for every one with several images.
    pub fn in_the_dark(&self, w: f64) -> Vec<f64> {
        let Densities::One(forms) = self.forms else {
            return vec![f64::NAN; self.table.only.len()];
        };
        (0..self.table.only.len() as u32)
            .into_par_iter()
            .with_min_len(4096)
            .map(|p| {
                let listed = self.listed(p);
                if self.table.only[p as usize] != 0 || listed.is_empty() {
                    return f64::NAN;
                }
                let class = self.table.class[listed.start];
                let log = if class == NO_CLASS {
                    IMPOSSIBLE
                } else {
                    forms[class as usize].log_density(0.0) + self.table.log_prior[listed.start]
                };
                self.among_its_own(Own { class, log }, w)
                    .unwrap_or(f64::NAN)
            })
            .collect()
    }

    /// The first labelling (§4.4): of the labels a voxel's prior point lists the one with the largest
    /// density times prior, the first of equal ones. The sum of the two logarithms is a single-precision
    /// number, and the prior's logarithm is one before it is added (three voxels in FreeSurfer's runs
    /// tell this from the other ways). `mixed`: [`Field::of_a_mixture`] asked too.
    pub fn first_labels(&self, mixed: bool) -> Vec<u16> {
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
                let mut best: Option<(f32, u16)> = None;
                for e in listed {
                    let class = self.table.class[e];
                    let s = if class == NO_CLASS {
                        IMPOSSIBLE as f32
                    } else {
                        let prior = f64::from(self.table.log_prior[e] as f32);
                        (self.log_density(class as usize, o) + prior) as f32
                    };
                    if best.is_none_or(|(b, _)| s > b) {
                        best = Some((s, self.atlas.prior_label[e]));
                    }
                }
                *out = match best {
                    Some(best) if mixed => self.of_a_mixture(o, p, best),
                    best => best.map_or(0, |(_, l)| l),
                };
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
