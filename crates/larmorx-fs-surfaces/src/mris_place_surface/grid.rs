// SPDX-License-Identifier: Apache-2.0
//! A volume as the placement reads it: one frame of voxels, sampled between them, and the way from a surface's millimetres to
//! its voxels (`specs/freesurfer-mris-place-surface.md` §8, `specs/freesurfer-volume.md` §15, §18, §28).

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use larmorx_core::math;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::{each, pieces, team_size};

/// `FLT_EPSILON` of C, in double precision.
const EPSILON: f64 = f32::EPSILON as f64;

/// A voxel's number.
pub(crate) trait Voxel: Copy + Send + Sync + PartialEq {
    /// Whether the volume is one of bytes.
    const BYTES: bool;
    /// Nothing: 0.
    const NONE: Self;
    fn number(self) -> f64;
    /// The nearest number a voxel can hold.
    fn of(v: f32) -> Self;
    /// The voxels at the corners of eight cells, each cell by its first voxel's place: the four of the lower side on the first axis in the
    /// order of [`Grid::at`]'s sum, then those behind them. `row` and `slice`: the places from one voxel to the next on the other axes.
    fn corners(voxels: &[Self], at: &[u32; 8], row: usize, slice: usize) -> [Eight; 8];
    /// The greatest difference between the voxels of two lists, one by one.
    fn furthest_apart(a: &[Self], b: &[Self]) -> f64 {
        let pairs = a.iter().zip(b);
        pairs.fold(0.0, |most, (a, b)| {
            most.max((a.number() - b.number()).abs())
        })
    }
}

/// Eight numbers.
pub(crate) type Eight = [f64; 8];

impl Voxel for u8 {
    const BYTES: bool = true;
    const NONE: u8 = 0;
    #[inline(always)]
    fn number(self) -> f64 {
        f64::from(self)
    }
    fn of(v: f32) -> u8 {
        v as u8
    }
    fn furthest_apart(a: &[u8], b: &[u8]) -> f64 {
        let pairs = a.iter().zip(b);
        pairs
            .fold(0u8, |most, (a, b)| most.max(a.abs_diff(*b)))
            .into()
    }
    #[inline(always)]
    fn corners(voxels: &[u8], at: &[u32; 8], row: usize, slice: usize) -> [Eight; 8] {
        // (two neighbours in one load)
        let two = |i: usize| match voxels.get(i..i + 2) {
            Some(&[a, b]) => u32::from(u16::from_le_bytes([a, b])),
            _ => 0,
        };
        let mut words = [[0u32; 8]; 4];
        for l in 0..8 {
            let i = at[l] as usize;
            words[0][l] = two(i);
            words[1][l] = two(i + slice);
            words[2][l] = two(i + row);
            words[3][l] = two(i + row + slice);
        }
        #[inline(always)]
        fn bytes(w: &[u32; 8], shift: u32) -> Eight {
            let mut b = [0i32; 8];
            for l in 0..8 {
                b[l] = ((w[l] >> shift) & 255) as i32;
            }
            eight(|l| f64::from(b[l]))
        }
        let [a, b, c, d] = &words;
        [
            bytes(a, 0),
            bytes(b, 0),
            bytes(c, 0),
            bytes(d, 0),
            bytes(a, 8),
            bytes(b, 8),
            bytes(c, 8),
            bytes(d, 8),
        ]
    }
}

impl Voxel for f32 {
    const BYTES: bool = false;
    const NONE: f32 = 0.0;
    #[inline(always)]
    fn number(self) -> f64 {
        f64::from(self)
    }
    fn of(v: f32) -> f32 {
        v
    }
    #[inline(always)]
    fn corners(voxels: &[f32], at: &[u32; 8], row: usize, slice: usize) -> [Eight; 8] {
        let one = |by: usize| {
            eight(|l| {
                let v = voxels.get(at[l] as usize + by);
                f64::from(v.copied().unwrap_or(0.0))
            })
        };
        let rows = [0, slice, row, row + slice];
        [
            one(rows[0]),
            one(rows[1]),
            one(rows[2]),
            one(rows[3]),
            one(rows[0] + 1),
            one(rows[1] + 1),
            one(rows[2] + 1),
            one(rows[3] + 1),
        ]
    }
}

/// Eight numbers, each by its own place: a loop the compiler makes one operation of.
#[inline(always)]
pub(crate) fn eight(f: impl Fn(usize) -> f64) -> Eight {
    let mut r = [0.0; 8];
    for (l, r) in r.iter_mut().enumerate() {
        *r = f(l);
    }
    r
}

/// Eight coordinates on one axis: the voxel below each, how far it is behind that one and before the next, and which need a look of their
/// own (before the first voxel, not before the last) or are next to a voxel's centre.
struct Axis {
    low: [u32; 8],
    far: Eight,
    near: Eight,
    aside: [u64; 8],
    whole: [u64; 8],
}

impl Axis {
    #[inline(always)]
    fn new(q: &Eight, size: usize) -> Axis {
        let last = size as f64 - 1.0;
        let mut aside = [0u64; 8];
        for l in 0..8 {
            aside[l] = u64::from(!((q[l] >= 0.0) & (q[l] < last)));
        }
        let c = eight(|l| if q[l] > 0.0 { q[l] } else { 0.0 });
        let c = eight(|l| if c[l] < last { c[l] } else { 0.0 });
        // the whole number below: the nearest one, read off the last bits of a sum with 2^52, less one where it is above. (A conversion
        // to an integer would be made one by one.)
        const TWO_52: f64 = 4_503_599_627_370_496.0;
        let sum = eight(|l| c[l] + TWO_52);
        let nearest = eight(|l| sum[l] - TWO_52);
        let mut bits = [0u64; 8];
        for l in 0..8 {
            bits[l] = sum[l].to_bits().wrapping_sub(u64::from(nearest[l] > c[l]));
        }
        let mut low = [0u32; 8];
        for l in 0..8 {
            low[l] = bits[l] as u32;
        }
        let below = eight(|l| nearest[l] - if nearest[l] > c[l] { 1.0 } else { 0.0 });
        let far = eight(|l| c[l] - below[l]);
        let near = eight(|l| 1.0 - far[l]);
        let mut whole = [0u64; 8];
        for l in 0..8 {
            whole[l] = u64::from(far[l] < EPSILON);
        }
        Axis {
            low,
            far,
            near,
            aside,
            whole,
        }
    }
}

/// The first frame of a volume.
#[derive(Clone, Debug)]
pub(crate) struct Grid<T> {
    pub size: [usize; 3],
    pub voxels: Vec<T>,
    /// What a point beyond the volume has.
    pub outside: f64,
}

impl<T: Voxel> Grid<T> {
    /// The voxels of `m`, each through `of`.
    pub fn new(p: &mut Process, m: &Mri, of: impl Fn(f32) -> T + Sync) -> Result<Grid<T>, Stop> {
        let g = &m.geom;
        let size = [g.width, g.height, g.depth].map(|e| e.max(0) as usize);
        let n = size.iter().product();
        // (a list as long as the volume, a piece of it to a thread)
        fn turned<const N: usize, T: Voxel>(
            v: &[u8],
            n: usize,
            of: impl Fn([u8; N]) -> T + Sync,
        ) -> Vec<T> {
            let mut all = vec![T::NONE; n];
            let from = &v.as_chunks::<N>().0[..n];
            each(team_size(), pieces(&mut all, 1 << 16), |(first, to)| {
                for (to, b) in to.iter_mut().zip(&from[first..]) {
                    *to = of(*b);
                }
            });
            all
        }
        let voxels = match (&m.voxels, m.kind) {
            (Some(v), types::UCHAR) if v.len() >= n => turned(v, n, |[b]| of(f32::from(b))),
            (Some(v), types::FLOAT) if v.len() >= 4 * n => {
                turned(v, n, |b| of(f32::from_le_bytes(b)))
            }
            (Some(v), types::INT) if v.len() >= 4 * n => {
                turned(v, n, |b| of(i32::from_le_bytes(b) as f32))
            }
            (Some(v), types::SHORT) if v.len() >= 2 * n => {
                turned(v, n, |b| of(f32::from(i16::from_le_bytes(b))))
            }
            _ => {
                let mut all = Vec::with_capacity(n);
                for z in 0..g.depth {
                    for y in 0..g.height {
                        for x in 0..g.width {
                            all.push(of(p.mri_get_vox_val(m, x, y, z, 0, 0)?));
                        }
                    }
                }
                all
            }
        };
        Ok(Grid {
            size,
            voxels,
            outside: 0.0,
        })
    }

    #[inline(always)]
    pub fn voxel(&self, [x, y, z]: [usize; 3]) -> T {
        self.voxels[(z * self.size[1] + y) * self.size[0] + x]
    }

    /// Whether a point lies in the volume or within half a voxel of it.
    #[inline(always)]
    pub fn holds(&self, q: [f64; 3]) -> bool {
        // (halves to the nearest even whole number)
        (0..3).all(|k| {
            let r = q[k].round_ties_even();
            r >= 0.0 && r <= self.size[k] as f64 - 1.0
        })
    }

    /// Whether a point lies between the centres of the volume's first and last voxels (where a segmentation is asked: observed at both
    /// ends).
    #[inline(always)]
    pub fn spans(&self, q: [f64; 3]) -> bool {
        (0..3).all(|k| q[k] >= 0.0 && q[k] <= self.size[k] as f64 - 1.0)
    }

    /// The voxel nearest to a point that need not lie in the volume.
    #[inline(always)]
    pub fn nearest(&self, q: [f64; 3]) -> T {
        self.voxel(std::array::from_fn(|k| {
            // (halves away from 0; a negative number and one that is none: the first voxel)
            (q[k].round() as usize).min(self.size[k] - 1)
        }))
    }

    /// The volume at a point, between its voxels linearly.
    #[inline(always)]
    pub fn at(&self, q: [f64; 3]) -> f64 {
        if !self.holds(q) {
            return self.outside;
        }
        if q.iter().all(|c| (c.trunc() - c).abs() < EPSILON) {
            return self.nearest(q).number();
        }
        let mut low = [0usize; 3];
        let mut high = [0usize; 3];
        let mut far = [0f64; 3];
        let mut near = [0f64; 3];
        for k in 0..3 {
            let c = if q[k] >= self.size[k] as f64 {
                (self.size[k] - 1) as f64
            } else if q[k] < 0.0 {
                0.0
            } else {
                q[k]
            };
            low[k] = c as usize;
            high[k] = (low[k] + 1).min(self.size[k] - 1);
            far[k] = c - low[k] as f64;
            near[k] = 1.0 - far[k];
        }
        let row = |y: usize, z: usize| (z * self.size[1] + y) * self.size[0];
        let rows = [
            row(low[1], low[2]),
            row(low[1], high[2]),
            row(high[1], low[2]),
            row(high[1], high[2]),
        ];
        let v = |x: usize, r: usize| self.voxels[rows[r] + x].number();
        let w = [
            [near[1], near[2]],
            [near[1], far[2]],
            [far[1], near[2]],
            [far[1], far[2]],
        ];
        let mut sum = near[0] * w[0][0] * w[0][1] * v(low[0], 0);
        for r in 1..4 {
            sum += near[0] * w[r][0] * w[r][1] * v(low[0], r);
        }
        for (r, w) in w.iter().enumerate() {
            sum += far[0] * w[0] * w[1] * v(high[0], r);
        }
        sum
    }

    /// The volume at eight points: [`Grid::at`] of each, side by side.
    #[inline(always)]
    pub fn at_eight(&self, q: &[Eight; 3]) -> Eight {
        // (the axes one by one, not in a loop: the compiler would go through the points in that loop's order)
        let x = Axis::new(&q[0], self.size[0]);
        let y = Axis::new(&q[1], self.size[1]);
        let z = Axis::new(&q[2], self.size[2]);
        let mut aside = [0u64; 8];
        for l in 0..8 {
            aside[l] =
                x.aside[l] | y.aside[l] | z.aside[l] | (x.whole[l] & y.whole[l] & z.whole[l]);
        }
        let (nx, ny) = (self.size[0] as u32, self.size[1] as u32);
        let mut at = [0u32; 8];
        for l in 0..8 {
            at[l] = (z.low[l] * ny + y.low[l]) * nx + x.low[l];
        }
        let v = T::corners(&self.voxels, &at, self.size[0], self.size[0] * self.size[1]);
        #[inline(always)]
        fn term(x: &Eight, y: &Eight, z: &Eight, v: &Eight) -> Eight {
            eight(|l| x[l] * y[l] * z[l] * v[l])
        }
        #[inline(always)]
        fn plus(a: Eight, b: Eight) -> Eight {
            eight(|l| a[l] + b[l])
        }
        let mut sum = term(&x.near, &y.near, &z.near, &v[0]);
        sum = plus(sum, term(&x.near, &y.near, &z.far, &v[1]));
        sum = plus(sum, term(&x.near, &y.far, &z.near, &v[2]));
        sum = plus(sum, term(&x.near, &y.far, &z.far, &v[3]));
        sum = plus(sum, term(&x.far, &y.near, &z.near, &v[4]));
        sum = plus(sum, term(&x.far, &y.near, &z.far, &v[5]));
        sum = plus(sum, term(&x.far, &y.far, &z.near, &v[6]));
        sum = plus(sum, term(&x.far, &y.far, &z.far, &v[7]));
        if aside.iter().fold(0, |a, b| a | b) != 0 {
            for l in 0..8 {
                if aside[l] != 0 {
                    sum[l] = self.at([q[0][l], q[1][l], q[2][l]]);
                }
            }
        }
        sum
    }

    /// The eight voxels of a cell by its first voxel, those behind it on the first axis next to each other, then on the second, then on the
    /// third; `None` for a cell that does not lie in the volume.
    #[inline(always)]
    pub fn cell(&self, [x, y, z]: [i32; 3]) -> Option<[f32; 8]> {
        let [nx, ny, nz] = self.size.map(|n| n as i32);
        if x < 0 || y < 0 || z < 0 || x >= nx - 1 || y >= ny - 1 || z >= nz - 1 {
            return None;
        }
        let (row, slice) = (self.size[0], self.size[0] * self.size[1]);
        let at = (z as usize * self.size[1] + y as usize) * row + x as usize;
        let two = |i: usize| match self.voxels.get(i..i + 2) {
            Some(&[a, b]) => [a.number() as f32, b.number() as f32],
            _ => [0.0; 2],
        };
        let [a, b, c, d] = [
            two(at),
            two(at + row),
            two(at + slice),
            two(at + slice + row),
        ];
        Some([a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1]])
    }

    /// The volume's slope along `u` (a unit vector in voxels) at a point, smoothed by the weights `w`.
    #[inline(always)]
    pub fn slope(&self, q: [f64; 3], u: [f64; 3], w: &Weights) -> f64 {
        let q: [f64; 3] = std::array::from_fn(|k| {
            if q[k] >= self.size[k] as f64 {
                self.size[k] as f64 - 1.0
            } else if q[k] < 0.0 {
                0.0
            } else {
                q[k]
            }
        });
        let (mut up, mut down) = (0f64, 0f64);
        for four in w.each.chunks(4) {
            // four distances to either side (the last ones again where there are fewer)
            let mut d = [0f64; 8];
            for l in 0..4 {
                d[l] = four[l.min(four.len() - 1)].0;
                d[l + 4] = d[l];
            }
            let along = |q: f64, u: f64| {
                eight(|l| {
                    let far = d[l] * u;
                    if l < 4 { q + far } else { q - far }
                })
            };
            let at = [along(q[0], u[0]), along(q[1], u[1]), along(q[2], u[2])];
            let v = self.at_eight(&at);
            for (l, (_, weight)) in four.iter().enumerate() {
                up += weight * v[l];
                down += weight * v[l + 4];
            }
        }
        (up / w.sum - down / w.sum) / (2.0 * w.distance)
    }
}

/// A Gaussian's weights at the distances of a smoothed slope.
#[derive(Clone, Debug)]
pub(crate) struct Weights {
    /// The distances, in voxels, and their weights.
    each: Vec<(f64, f64)>,
    sum: f64,
    /// The distances' sum over the weights' sum.
    distance: f64,
}

impl Weights {
    /// The distances and their weights.
    pub fn each(&self) -> &[(f64, f64)] {
        &self.each
    }

    /// The weights' sum, and the distances' over it.
    pub fn sums(&self) -> (f64, f64) {
        (self.sum, self.distance)
    }

    pub fn new(p: &mut Process, sigma: f64) -> Weights {
        let step = (sigma / 5.0).max(0.25);
        let last = (2.0 * sigma).max(step);
        let mut w = Weights {
            each: Vec::new(),
            sum: 0.0,
            distance: 0.0,
        };
        let mut d = step;
        while d <= last {
            let k = if sigma.abs() < EPSILON {
                1.0
            } else {
                gauss(p, -(d * d) / (2.0 * sigma * sigma))
            };
            w.sum += k;
            w.distance += d;
            w.each.push((d, k));
            d += step;
        }
        w.distance /= w.sum;
        w
    }
}

/// `exp`: correctly rounded, or the C library's with FreeSurfer's own results asked for.
pub(crate) fn gauss(p: &mut Process, x: f64) -> f64 {
    if p.mode().reproduce() {
        math::exp_glibc(x)
    } else {
        math::exp(x)
    }
}

/// The way from a surface's coordinates to a volume's voxels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way([[f32; 4]; 3]);

impl Way {
    /// For a surface made from a volume of geometry `surface`, and the volume `m`.
    pub fn new(p: &mut Process, surface: &VolGeom, m: &Mri) -> Result<Way, Stop> {
        Way::to(p, surface, &m.geom)
    }

    /// For a volume of geometry `volume`.
    pub fn to(p: &mut Process, surface: &VolGeom, volume: &VolGeom) -> Result<Way, Stop> {
        let to_scanner = if surface.valid != 0 {
            p.vg_tkreg_to_ras(surface)?
        } else {
            p.vg_tkreg_to_ras(volume)?
        };
        let to_voxels = p.extract_r_to_i(volume)?;
        let mut whole = Matrix::zeros(4, 4, larmorx_fs_core::maths::matrix::MATRIX_REAL);
        p.matrix_multiply(to_voxels.as_ref(), to_scanner.as_ref(), Some(&mut whole))?;
        Ok(Way(std::array::from_fn(|r| {
            std::array::from_fn(|c| whole.at(r as i32 + 1, c as i32 + 1))
        })))
    }

    /// The matrix's three rows.
    pub fn rows(&self) -> [[f32; 4]; 3] {
        self.0
    }

    /// The voxel (between voxels) of a point.
    #[inline(always)]
    pub fn single(&self, q: [f32; 3]) -> [f32; 3] {
        self.0
            .map(|m| ((m[0] * q[0] + m[1] * q[1]) + m[2] * q[2]) + m[3])
    }

    /// The voxels of eight points in double precision, which are rounded first.
    #[inline(always)]
    pub fn of_eight(&self, q: &[Eight; 3]) -> [Eight; 3] {
        type Singles = [f32; 8];
        #[inline(always)]
        fn single(q: &Eight) -> Singles {
            let mut s = [0f32; 8];
            for l in 0..8 {
                s[l] = q[l] as f32;
            }
            s
        }
        #[inline(always)]
        fn row(m: &[f32; 4], x: &Singles, y: &Singles, z: &Singles) -> Eight {
            let mut r = [0f32; 8];
            for l in 0..8 {
                r[l] = ((m[0] * x[l] + m[1] * y[l]) + m[2] * z[l]) + m[3];
            }
            eight(|l| f64::from(r[l]))
        }
        let (x, y, z) = (single(&q[0]), single(&q[1]), single(&q[2]));
        let [a, b, c] = &self.0;
        [row(a, &x, &y, &z), row(b, &x, &y, &z), row(c, &x, &y, &z)]
    }

    /// The same of a point in double precision, which is rounded first.
    #[inline(always)]
    pub fn of(&self, q: [f64; 3]) -> [f64; 3] {
        self.single(q.map(|c| c as f32)).map(f64::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beside the library's sampler, inside, at the border, outside and at whole places.
    #[test]
    fn samples_are_the_librarys() {
        let mut p = Process::silent(
            larmorx_fs_core::Environment::default(),
            larmorx_core::defects::UpstreamDefects::Reproduce,
        );
        let Ok(mut m) = p.mri_alloc(7, 6, 5, types::UCHAR, 1, true) else {
            panic!("a volume");
        };
        let mut state = 1u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(state >> 8) / f64::from(1 << 24)
        };
        for v in m.voxels.as_mut().unwrap() {
            *v = (draw() * 256.0) as u8;
        }
        let g = Grid::<u8>::new(&mut p, &m, |v| v as u8).unwrap();
        let w = Weights::new(&mut p, 0.7);
        for i in 0..20_000 {
            let mut q = [0; 3].map(|_| draw() * 9.0 - 1.0);
            if i % 5 == 0 {
                q = q.map(|c| (c * 2.0).round() / 2.0);
            }
            let mut want = 0.0;
            p.mri_sample_volume(&m, q[0], q[1], q[2], &mut want)
                .unwrap();
            assert_eq!(g.at(q).to_bits(), want.to_bits(), "{q:?}");
            let turned = std::array::from_fn(|l| q[l % 3]);
            let eight = g.at_eight(&[[q[0]; 8], [q[1]; 8], turned]);
            for l in 0..8 {
                assert_eq!(eight[l].to_bits(), g.at([q[0], q[1], turned[l]]).to_bits());
            }
            let u = [0.6, -0.48, 0.64];
            p.mri_sample_volume_derivative_scale(
                &m, q[0], q[1], q[2], u[0], u[1], u[2], &mut want, 0.7,
            )
            .unwrap();
            assert_eq!(g.slope(q, u, &w).to_bits(), want.to_bits(), "{q:?}");
        }
    }
}
