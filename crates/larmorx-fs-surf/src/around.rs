// SPDX-License-Identifier: Apache-2.0
//! What the neighbours of every vertex of a surface in patches give at the positions as they are, all in one pass: the pull towards the
//! original distances (`specs/mris_inflate.md` §4), the sum of the offsets to the first ring, for the springs, and how folded the surface
//! is (`MRISrmsTPHeight`). The offset to a neighbour and its length are the same number in all of them.

use larmorx_core::wide::{self, Kernel};

use crate::average::BLOCK;
use crate::lanes::LANES;
use crate::patches::{Patch, Patches, fetch};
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
/// The rows of neighbours worked on at a time, and their places.
const ROWS: usize = 24;
const MANY: usize = ROWS * LANES;

/// What each neighbour of a pack gives.
struct Terms {
    /// The offset to it, and its pull.
    offset: [[f32; MANY]; 3],
    pull: [[f32; MANY]; 3],
    /// Its height over the vertex's tangent plane against its distance, squared.
    height: [f32; MANY],
    /// 1 for one so near that it has no height.
    near: [f32; MANY],
}

/// A pack's neighbours `q`: the vertex of each is `p`, with the normal `n`, its original distance `original`.
#[inline(always)]
fn terms(q: &[Four], p: &[Four], n: &[Four], original: &[f32], scale: f32, to: &mut Terms) {
    let many = q.len();
    let (p, n, original) = (&p[..many], &n[..many], &original[..many]);
    let Terms {
        offset: [x, y, z],
        pull: [px, py, pz],
        height,
        near,
    } = to;
    let (x, y, z) = (&mut x[..many], &mut y[..many], &mut z[..many]);
    let (px, py, pz) = (&mut px[..many], &mut py[..many], &mut pz[..many]);
    let (height, near) = (&mut height[..many], &mut near[..many]);
    for i in 0..many {
        let o = [q[i][0] - p[i][0], q[i][1] - p[i][1], q[i][2] - p[i][2]];
        (x[i], y[i], z[i]) = (o[0], o[1], o[2]);
        let square = o[0] * o[0] + o[1] * o[1] + o[2] * o[2];
        let l = square.sqrt();
        let inverse = 1.0 / if l < SMALL { 1.0 } else { l };
        // (a neighbour at no distance, and a place without one, pulls nowhere)
        let by = if square < NOTHING { 0.0 } else { inverse };
        let e = l - original[i] / scale;
        px[i] = o[0] * by * e;
        py[i] = o[1] * by * e;
        pz[i] = o[2] * by * e;
        let t = (o[0] * n[i][0] + o[1] * n[i][1] + o[2] * n[i][2]) * by;
        height[i] = t * t;
        near[i] = if square < 1.1 * SMALL { 1.0 } else { 0.0 };
    }
}

/// Rows of terms added to a pack's sums.
#[inline(always)]
fn add_rows(terms: &[f32], sums: &mut [f32; LANES]) {
    for row in terms.as_chunks::<LANES>().0 {
        for i in 0..LANES {
            sums[i] += row[i];
        }
    }
}

impl Kernel for Around<'_> {
    type Out = Height;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Height {
        let (mut height, mut near) = ([0f64; LANES], [0f64; LANES]);
        // the neighbours' positions; beside each its vertex's position and normal
        let mut from = [[0f32; 4]; MANY];
        let (mut at, mut normal) = (from, from);
        let mut t = Terms {
            offset: [[0.0; MANY]; 3],
            pull: [[0.0; MANY]; 3],
            height: [0.0; MANY],
            near: [0.0; MANY],
        };
        for pack in &self.patch.packs {
            let (begin, rows) = (pack.at as usize, pack.rows as usize);
            let own = pack.own;
            let mut centre = [[[0f32; 4]; LANES]; 2];
            fetch(&self.patch.at, &[own], &mut centre[0]);
            for (n, &i) in centre[1].iter_mut().zip(&own) {
                *n = self.normal[usize::from(i)];
            }
            let mut pull = [[0f32; LANES]; 3];
            let mut spring = pull;
            for done in (0..rows).step_by(ROWS) {
                let rows = ROWS.min(rows - done);
                let many = rows * LANES;
                let r = begin + done..begin + done + rows;
                fetch(
                    &self.patch.at,
                    &self.patch.near[r.clone()],
                    &mut from[..many],
                );
                for row in at[..many].as_chunks_mut::<LANES>().0 {
                    *row = centre[0];
                }
                for row in normal[..many].as_chunks_mut::<LANES>().0 {
                    *row = centre[1];
                }
                let original = self.original[r].as_flattened();
                terms(&from[..many], &at, &normal, original, self.scale, &mut t);
                let (mut h, mut c) = ([0f32; LANES], [0f32; LANES]);
                add_rows(&t.height[..many], &mut h);
                add_rows(&t.near[..many], &mut c);
                for i in 0..LANES {
                    height[i] += f64::from(h[i]);
                    near[i] += f64::from(c[i]);
                }
                let ring = (pack.near as usize).saturating_sub(done).min(rows) * LANES;
                for k in 0..3 {
                    add_rows(&t.pull[k][..many], &mut pull[k]);
                    add_rows(&t.offset[k][..ring], &mut spring[k]);
                }
            }
            let mut to = [[[0f32; 4]; LANES]; 2];
            let [to_pull, to_spring] = &mut to;
            for i in 0..LANES {
                let n = &centre[1][i];
                let d = [
                    pull[0][i] * self.share,
                    pull[1][i] * self.share,
                    pull[2][i] * self.share,
                ];
                let back = -(n[0] * d[0] + n[1] * d[1] + n[2] * d[2]);
                to_pull[i] = [
                    d[0] + n[0] * back,
                    d[1] + n[1] * back,
                    d[2] + n[2] * back,
                    0.0,
                ];
                to_spring[i] = [spring[0][i], spring[1][i], spring[2][i], 0.0];
            }
            for (l, &i) in own.iter().enumerate().take(pack.count as usize) {
                self.pull[usize::from(i)] = to[0][l];
                self.spring[usize::from(i)] = to[1][l];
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
