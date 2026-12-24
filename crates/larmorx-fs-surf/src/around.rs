// SPDX-License-Identifier: Apache-2.0
//! What the neighbours of every vertex of a surface in patches give at the positions as they are, all in one pass: the pull towards the
//! original distances (`specs/mris_inflate.md` §4), the sum of the offsets to the first ring, for the springs, and how folded the surface
//! is (`MRISrmsTPHeight`). The offset to a neighbour and its length are the same number in all of them.

// a loop over the sixteen says so: several rows are read and written at the same place
#![allow(clippy::needless_range_loop)]

use larmorx_core::wide::{self, Kernel};

use crate::average::BLOCK;
use crate::lanes::{LANES, Many, Number, Triple, less};
use crate::patches::{Patch, Patches, fetch, lists, row, turn};
use crate::shape::Four;
use crate::threads::each;

/// `FLT_EPSILON`.
const SMALL: f32 = f32::EPSILON;
/// A surface's height in single precision, each square off by a few of its last digits.
#[derive(Clone, Copy, Debug, Default)]
pub struct Height {
    /// Of the squares, and how many there are.
    pub sum: f64,
    pub count: f64,
    /// A neighbour so near that single precision cannot say whether it counts.
    pub close: bool,
}

/// What a patch's neighbours give at the positions as they are.
struct Around<'a> {
    patch: &'a Patch,
    normal: &'a [Four],
    original: &'a [[f32; LANES]],
    /// How much longer the original distances were on a surface of the same area.
    scale: f32,
    /// One over the mean number of neighbours.
    share: f32,
    pull: &'a mut [Four],
    spring: &'a mut [Four],
}

/// `1e-15` as the single-precision number a square lies below when it lies below the double.
const NOTHING: f32 = 1e-15;
/// The sums of a pack over its rows of neighbours.
struct Sums {
    pull: Triple<Many>,
    spring: Triple<Many>,
    height: Many,
    /// The neighbours so near that they have no height.
    near: Many,
}

/// `then` where `a` is below `limit`, else `other`.
#[inline(always)]
fn below(a: Many, limit: f32, then: Many, other: Many) -> Many {
    let mut r = [0f32; LANES];
    for i in 0..LANES {
        r[i] = if a.0[i] < limit {
            then.0[i]
        } else {
            other.0[i]
        };
    }
    Many(r)
}

/// A pack's neighbours: their coordinates, two rows in, and the original distances; the pack's own positions and normals.
struct Rows<'a> {
    q: &'a [Vec<f32>; 3],
    original: &'a [[f32; LANES]],
    scale: f32,
    own: [Triple<Many>; 2],
}

impl Rows<'_> {
    /// Some rows added to the sums: of the first ring, or beyond it.
    #[inline(always)]
    fn add<const FIRST: bool>(&self, rows: std::ops::Range<usize>, s: &mut Sums) {
        let (none, one) = (Many([0.0; LANES]), Many([1.0; LANES]));
        let scale = Many([self.scale; LANES]);
        let [p, n] = self.own;
        for r in rows {
            let y = less(row(self.q, r + 2), p);
            if FIRST {
                s.spring = [
                    s.spring[0].add(y[0]),
                    s.spring[1].add(y[1]),
                    s.spring[2].add(y[2]),
                ];
            }
            let square = y[0].mul(y[0]).add(y[1].mul(y[1])).add(y[2].mul(y[2]));
            let l = square.sqrt();
            let along = y[0].mul(n[0]).add(y[1].mul(n[1])).add(y[2].mul(n[2]));
            let inverse = one.div(below(l, SMALL, one, l));
            // (a neighbour at no distance, and a place without one, pulls nowhere)
            let by = below(square, NOTHING, none, inverse);
            let e = l.sub(Many(self.original[r]).div(scale));
            let t = along.mul(by);
            s.height = s.height.add(t.mul(t));
            s.near = s.near.add(below(square, 1.1 * SMALL, one, none));
            s.pull = [
                y[0].mul(by).mul(e).add(s.pull[0]),
                y[1].mul(by).mul(e).add(s.pull[1]),
                y[2].mul(by).mul(e).add(s.pull[2]),
            ];
        }
    }
}

impl Kernel for Around<'_> {
    type Out = Height;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Height {
        let (mut height, mut near) = ([0f64; LANES], [0f64; LANES]);
        let most = self.patch.packs.iter().map(|p| p.rows as usize).max();
        let most = most.unwrap_or(0) + 2;
        // a pack's own positions and normals, then its neighbours' positions
        let mut fours = vec![[0f32; 4]; most * LANES];
        let mut turned = lists(most);
        let none = Many([0.0; LANES]);
        for pack in &self.patch.packs {
            let (begin, rows) = (pack.at as usize, pack.rows as usize);
            let r = begin..begin + rows;
            let fours = &mut fours[..(rows + 2) * LANES];
            fetch(&self.patch.at, &[pack.own], &mut fours[..LANES]);
            for (n, &i) in fours[LANES..].iter_mut().zip(&pack.own) {
                *n = self.normal[usize::from(i)];
            }
            fetch(
                &self.patch.at,
                &self.patch.near[r.clone()],
                &mut fours[2 * LANES..],
            );
            turn(fours, turned.each_mut().map(|l| &mut l[..]));
            let own = [row(&turned, 0), row(&turned, 1)];
            let mut s = Sums {
                pull: [none; 3],
                spring: [none; 3],
                height: none,
                near: none,
            };
            // (the rows of the lists begin with the pack's own two)
            let original = &self.original[r];
            let ring = pack.near as usize;
            let near_rows = Rows {
                q: &turned,
                original,
                scale: self.scale,
                own,
            };
            near_rows.add::<true>(0..ring, &mut s);
            near_rows.add::<false>(ring..rows, &mut s);
            for i in 0..LANES {
                height[i] += f64::from(s.height.0[i]);
            }
            for i in 0..LANES {
                near[i] += f64::from(s.near.0[i]);
            }
            let n = own[1];
            let d = s.pull.map(|c| c.times(self.share));
            let along = n[0].mul(d[0]).add(n[1].mul(d[1])).add(n[2].mul(d[2]));
            let back = along.times(-1.0);
            let d = [0, 1, 2].map(|k| d[k].add(n[k].mul(back)));
            for (l, &i) in pack.own.iter().enumerate().take(pack.count as usize) {
                let i = usize::from(i);
                self.pull[i] = [d[0].0[l], d[1].0[l], d[2].0[l], 0.0];
                let s = &s.spring;
                self.spring[i] = [s[0].0[l], s[1].0[l], s[2].0[l], 0.0];
            }
        }
        let places = self.patch.near.len() * LANES;
        Height {
            sum: height.iter().sum(),
            count: (places - self.patch.empty) as f64,
            // (the places without a neighbour are as near as can be)
            close: near.iter().sum::<f64>() != self.patch.empty as f64,
        }
    }
}

/// The distances to a patch's neighbours.
struct Distances<'a> {
    patch: &'a Patch,
    to: &'a mut [[f32; LANES]],
}

impl Kernel for Distances<'_> {
    /// Whether a neighbour lies at no distance.
    type Out = bool;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> bool {
        let (mut none, mut empty) = (0u32, 0u32);
        for pack in &self.patch.packs {
            let own = pack.own;
            let (mut p, mut q) = ([[0f32; 4]; LANES], [[0f32; 4]; LANES]);
            fetch(&self.patch.at, &[own], &mut p);
            let rows = pack.at as usize..(pack.at + pack.rows) as usize;
            for (near, to) in self.patch.near[rows.clone()].iter().zip(&mut self.to[rows]) {
                fetch(&self.patch.at, &[*near], &mut q);
                for i in 0..LANES {
                    let y = [p[i][0] - q[i][0], p[i][1] - q[i][1], p[i][2] - q[i][2]];
                    to[i] = (y[2] * y[2] + (y[1] * y[1] + y[0] * y[0])).sqrt();
                }
                for (l, (d, &w)) in to.iter().zip(near).enumerate() {
                    none += u32::from(f64::from(*d) < 1e-15);
                    empty += u32::from(w == own[l]);
                }
            }
        }
        none != empty
    }
}

/// Distances to the neighbours of every pack, by the places of [`Patch::near`], a list a patch.
pub type Lengths = Vec<Vec<[f32; LANES]>>;

impl Patches {
    /// The distances to the neighbours at the positions of the last measure; `None` when a neighbour lies at no distance.
    pub fn lengths(&self, threads: usize) -> Option<Lengths> {
        let mut all: Lengths = (self.patches.iter())
            .map(|p| vec![[0.0; LANES]; p.near.len()])
            .collect();
        let mut touching = vec![false; all.len()];
        let jobs = (self.patches.iter())
            .zip(&mut all)
            .zip(&mut touching)
            .collect();
        each(
            threads,
            jobs,
            |((patch, to), touching): ((&Patch, &mut Vec<[f32; LANES]>), &mut bool)| {
                *touching = wide::run(Distances { patch, to });
            },
        );
        (!touching.contains(&true)).then_some(all)
    }

    /// The pull towards the distances `original`, made `1 / scale` as long, without its part along the normals and before its weight; the
    /// sum of the offsets to the first ring; the height. At the positions of the last measure, by the arrangement's numbers.
    pub fn look_around(
        &self,
        normal: &[Four],
        original: &Lengths,
        scale: f32,
        pull: &mut [Four],
        spring: &mut [Four],
        threads: usize,
    ) -> Height {
        let share = 1.0 / self.mean_neighbours;
        let mut heights = vec![Height::default(); self.patches.len()];
        let jobs = (self.patches.iter())
            .zip(original)
            .zip(normal.chunks(BLOCK))
            .zip(pull.chunks_mut(BLOCK).zip(spring.chunks_mut(BLOCK)))
            .zip(&mut heights)
            .collect();
        type Job<'a> = (
            (
                ((&'a Patch, &'a Vec<[f32; LANES]>), &'a [Four]),
                (&'a mut [Four], &'a mut [Four]),
            ),
            &'a mut Height,
        );
        each(
            threads,
            jobs,
            |((((patch, original), normal), (pull, spring)), height): Job| {
                *height = wide::run(Around {
                    patch,
                    normal,
                    original,
                    scale,
                    share,
                    pull,
                    spring,
                });
            },
        );
        let mut all = Height::default();
        for h in heights {
            all.sum += h.sum;
            all.count += h.count;
            all.close |= h.close;
        }
        all
    }

    /// The height in FreeSurfer's order and precision (`MRISrmsTPHeight`), at the positions of the last measure.
    pub fn exact_height(&self, normal: &[Four]) -> f64 {
        // where each vertex is, by the arrangement's numbers
        let mut pack_of = vec![(0u32, 0u32, 0u32); normal.len()];
        for (k, patch) in self.patches.iter().enumerate() {
            for (i, p) in patch.packs.iter().enumerate() {
                for l in 0..p.count {
                    pack_of[k * BLOCK + usize::from(p.own[l as usize])] = (k as u32, i as u32, l);
                }
            }
        }
        let (mut sum, mut n) = (0f64, 0i64);
        for &v in self.arrangement.order.new_of() {
            let v = v as usize;
            let (k, i, l) = pack_of[v];
            let patch = &self.patches[k as usize];
            let pack = &patch.packs[i as usize];
            let (p, normal) = (patch.at[v % BLOCK], normal[v].map(f64::from));
            for near in &patch.near[pack.at as usize..(pack.at + pack.rows) as usize] {
                let q = patch.at[usize::from(near[l as usize])];
                let x: [f64; 3] = std::array::from_fn(|k| f64::from(q[k] - p[k]));
                let far = (x[0] * x[0] + x[1] * x[1]) + x[2] * x[2];
                if far.abs() < f64::from(SMALL) {
                    continue;
                }
                let t = (x[0] * normal[0] + x[1] * normal[1]) + x[2] * normal[2];
                sum += t * t / far;
                n += 1;
            }
        }
        (sum / n as f64).sqrt()
    }
}
