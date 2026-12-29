// SPDX-License-Identifier: Apache-2.0
//! How alike a voxel's course over the frames is to its neighbours' (spec §4), and the width of the Gaussian that would make noise so
//! alike.
//!
//! A pair of neighbours has one sum of products, whichever of the two it is asked for, so there are three sums a voxel (with the next one
//! along each axis) and not six. They are gathered slice by slice, a few frames at a time.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::sse::{add32, add64, div64, mul32, mul64, narrow, sqrt64, widen};
use larmorx_fs_surf::threads::{each, filled};

use super::grid::{Number, get};
use super::options::per_deviation;

/// A sum of squares below this is no signal.
const LEAST: f64 = 1e-6;

/// The voxels that are asked, and how far their neighbours are.
pub(super) struct Centres {
    n: [usize; 3],
    apart: usize,
    pub list: Vec<u32>,
}

impl Centres {
    /// Those of a box of `n` voxels whose 27 neighbours `apart` voxels away are all in the mask. `inside`: whether each voxel of the box is
    /// in it; outside the box nothing is.
    /// (`inside` empty: all of it is.)
    pub fn surrounded(n: [usize; 3], inside: &[bool], apart: usize) -> Centres {
        let mut all = match inside.is_empty() {
            true => vec![true; n.iter().product()],
            false => inside.to_vec(),
        };
        for (k, step) in [1, n[0], n[0] * n[1]].into_iter().enumerate() {
            let far = apart * step;
            let was = all.clone();
            for (i, a) in all.iter_mut().enumerate() {
                let at = i / step % n[k];
                *a = at >= apart && at + apart < n[k] && was[i] && was[i - far] && was[i + far];
            }
        }
        Centres::these(n, &all, apart)
    }

    /// The voxels marked in `list`.
    pub fn these(n: [usize; 3], list: &[bool], apart: usize) -> Centres {
        let list = list.iter().zip(0u32..).filter(|(a, _)| **a);
        Centres {
            n,
            apart,
            list: list.map(|(_, i)| i).collect(),
        }
    }

    /// The centres' numbers in the list with the slices innermost and the columns outermost.
    pub fn columns_first(&self) -> Vec<usize> {
        let place = |k: &usize| {
            let i = self.list[*k] as usize;
            let (w, h) = (self.n[0], self.n[1]);
            (i % w, i / w % h, i / w / h)
        };
        let mut order: Vec<usize> = (0..self.list.len()).collect();
        order.sort_unstable_by_key(place);
        order
    }

    /// The neighbour of a voxel along an axis, before it or after it.
    pub fn neighbour(&self, i: usize, axis: usize, after: bool) -> Option<usize> {
        let step = [1, self.n[0], self.n[0] * self.n[1]][axis];
        let at = i / step % self.n[axis];
        match after {
            true if at + self.apart < self.n[axis] => Some(i + self.apart * step),
            false if at >= self.apart => Some(i - self.apart * step),
            _ => None,
        }
    }
}

/// The sums over the frames.
pub(super) struct Sums {
    /// Each voxel's squares.
    own: Vec<f32>,
    /// What they are taken times.
    times: f64,
    /// Each voxel's products with the one `apart` further along each axis.
    pairs: [Vec<f64>; 3],
    /// The same for each centre and each of its six neighbours, where values may be infinite or no numbers.
    six: Vec<[f64; 6]>,
}

struct Slice<'a> {
    from: &'a [Number],
    next: Option<&'a [Number]>,
    own: &'a mut [f32],
    pairs: [&'a mut [f64]; 3],
    row: usize,
    apart: usize,
}

impl Kernel for Slice<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        #[inline(always)]
        fn products(a: &[Number], b: &[Number], to: &mut [f64]) {
            for ((t, a), b) in to.iter_mut().zip(a).zip(b) {
                *t += f64::from(get(a)) * f64::from(get(b));
            }
        }
        let Slice {
            from,
            next,
            own,
            pairs: [x, y, z],
            row,
            apart,
        } = self;
        for (t, v) in own.iter_mut().zip(from) {
            let v = get(v);
            *t += v * v;
        }
        // (the last ones of a row take the next row's first ones: no centre reads them)
        products(from, from.get(apart..).unwrap_or_default(), x);
        products(from, from.get(apart * row..).unwrap_or_default(), y);
        if let Some(next) = next {
            products(from, next, z);
        }
    }
}

impl Sums {
    pub fn new(c: &Centres, odd: bool) -> Sums {
        let n: usize = c.n.iter().product();
        let pairs = if odd { 0 } else { n };
        Sums {
            own: vec![0.0; n],
            times: 1.0,
            pairs: std::array::from_fn(|_| vec![0.0; pairs]),
            six: vec![[0.0; 6]; if odd { c.list.len() } else { 0 }],
        }
    }

    /// Adds some frames, each a box's values.
    pub fn add(&mut self, c: &Centres, frames: &[Vec<Number>], odd: bool, threads: usize) {
        let [w, h, _] = c.n;
        let size = w * h;
        if self.own.is_empty() {
            return;
        }
        if odd {
            for v in frames {
                for (t, v) in self.own.iter_mut().zip(v) {
                    *t = add32(*t, mul32(get(v), get(v)));
                }
                for (six, &i) in self.six.iter_mut().zip(&c.list) {
                    let i = i as usize;
                    for (f, to) in six.iter_mut().enumerate() {
                        if let Some(j) = c.neighbour(i, f / 2, f % 2 == 1) {
                            let product = mul64(widen(get(&v[j])), widen(get(&v[i])));
                            *to = add64(product, *to);
                        }
                    }
                }
            }
            return;
        }
        let [x, y, z] = &mut self.pairs;
        let pairs = x.chunks_mut(size).zip(y.chunks_mut(size));
        let pairs = pairs.zip(z.chunks_mut(size));
        let jobs: Vec<_> = self.own.chunks_mut(size).zip(pairs).enumerate().collect();
        each(threads, jobs, |(s, (own, ((x, y), z)))| {
            for v in frames {
                let next = v.get((s + c.apart) * size..(s + c.apart + 1) * size);
                wide::run(Slice {
                    from: &v[s * size..][..size],
                    next,
                    own: &mut *own,
                    pairs: [&mut *x, &mut *y, &mut *z],
                    row: w,
                    apart: c.apart,
                });
            }
        });
    }

    /// Takes each voxel's variance, times `n`, in place of its sum of squares.
    pub fn by_variances(&mut self, variances: Vec<f32>, n: f64) {
        self.own = variances;
        self.times = n;
    }

    /// A voxel's sum of squares.
    fn squares(&self, i: usize) -> f64 {
        mul64(widen(self.own[i]), self.times)
    }

    /// Whether a voxel has a signal (by its sum of squares, or its variance).
    pub fn has_signal(&self, i: usize) -> bool {
        // (one that is no number counts)
        let none = widen(self.own[i]) < LEAST;
        !none
    }

    /// The correlation of centre `k` (voxel `i`) with a neighbour of its, which lies at `j`.
    pub fn correlation(&self, k: usize, i: usize, axis: usize, after: bool, j: usize) -> f64 {
        let sum = match self.six.get(k) {
            Some(six) => six[2 * axis + usize::from(after)],
            None => self.pairs[axis][i.min(j)],
        };
        div64(sum, sqrt64(mul64(self.squares(i), self.squares(j))))
    }

    /// The correlations of each centre with its six neighbours (along each axis the one before and the one after), into `to`: how many
    /// voxels have a signal; the others keep what `to` holds.
    pub fn correlations(&self, c: &Centres, to: &mut [[f32; 6]], threads: usize) -> usize {
        let at = |k: usize| -> Option<[f32; 6]> {
            let i = c.list[k] as usize;
            self.has_signal(i).then(|| {
                std::array::from_fn(|f| {
                    let (axis, after) = (f / 2, f % 2 == 1);
                    match c.neighbour(i, axis, after) {
                        Some(j) if widen(self.own[j]) > LEAST => {
                            narrow(self.correlation(k, i, axis, after, j))
                        }
                        _ => 0.0,
                    }
                })
            })
        };
        let found = filled(threads, to.len(), at);
        let mut hit = 0;
        for (to, found) in to.iter_mut().zip(found) {
            if let Some(found) = found {
                *to = found;
                hit += 1;
            }
        }
        hit
    }
}

/// The means along each axis over the voxels whose first correlation is not 0.
pub(super) fn means(c: &Centres, six: &[[f32; 6]]) -> [f64; 3] {
    let mut sums = [0.0; 6];
    let mut n = 0.0;
    let mut add = |six: &[f32; 6]| {
        if six[0] != 0.0 {
            n += 1.0;
            for (sum, &v) in sums.iter_mut().zip(six) {
                *sum = add64(widen(v), *sum);
            }
        }
    };
    if six.iter().flatten().any(|v| v.is_nan()) {
        // (the last one that is no number gives the sum its sign: FreeSurfer goes along the slices first)
        for k in c.columns_first() {
            add(&six[k]);
        }
    } else {
        six.iter().for_each(add);
    }
    std::array::from_fn(|k| div64(add64(sums[2 * k], sums[2 * k + 1]), 2.0 * n))
}

/// The width of the Gaussian by which noise is as alike as `likeness` between voxels `size` mm apart.
pub(super) fn width(likeness: f64, size: f32) -> f64 {
    if likeness <= 0.0 {
        return 0.0;
    }
    let std = div64(
        widen(size),
        sqrt64(mul64(-4.0, larmorx_core::math::log(likeness))),
    );
    mul64(std, per_deviation())
}
