// SPDX-License-Identifier: Apache-2.0
//! The field between the control points (`specs/mri_ca_normalize.md` §5, §10; `specs/freesurfer-filter.md` §9,
//! §10, §24): every voxel the mean of the ones before it on the way out from the points, then smoothed on every
//! second voxel, then once more on each.
//!
//! FreeSurfer's steps are volumes of 16-bit numbers, each of them rounded, and every rounding is kept here. What
//! is not made is what no one asks for. The way out from the points ([`super::layers`]) goes by rows of bits, a layer
//! at a time. The second smoothing is made for the box of the head's voxels alone, and since its input repeats each of its voxels twice on every axis, a row is made once for the two
//! that are the same.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use super::layers::{Around, Grid};

/// Control points on a grid, and the field's value at each.
pub struct Control {
    grid: Grid,
    /// Each voxel's value less [`Control::middle`] (0: it has none, or that one).
    held: Around<i16>,
    middle: i16,
}

/// A box of voxels, its end not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub from: [usize; 3],
    pub size: [usize; 3],
}

impl Region {
    pub fn len(&self) -> usize {
        self.size.iter().product()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The field in a box, x fastest.
pub struct Smooth {
    pub at: Region,
    pub v: Vec<i16>,
}

/// What stands for the last plane of an odd extent, which halving and doubling leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Past {
    /// The plane before it.
    Repeated,
    Zero,
}

/// The most that 27 numbers of 16 bits may lie from their middle for their sum to be one too.
const FAR: i16 = i16::MAX / 27;

impl Control {
    pub fn new(dims: [usize; 3]) -> Control {
        let grid = Grid::new(dims);
        Control {
            held: Around::new(&grid),
            grid,
            middle: 0,
        }
    }

    /// As new.
    pub fn clear(&mut self) {
        self.grid.clear();
        self.held.clear();
        self.middle = 0;
    }

    pub fn is_marked(&self, o: usize) -> bool {
        self.grid.has(o)
    }

    pub fn mark(&mut self, o: usize, value: i16) {
        self.grid.put(o, true);
        self.held.put(o, value);
    }

    pub fn unmark(&mut self, o: usize) {
        self.grid.put(o, false);
        self.held.put(o, 0);
    }

    /// The marked voxels and their values.
    pub fn marked(&self) -> Vec<(usize, i16)> {
        let value = |o: usize| self.held.at(o) + self.middle;
        self.grid.marked().map(|o| (o, value(o))).collect()
    }

    /// Every voxel given a value: a layer at a time, the mean of its neighbours in the layers before.
    pub fn fill(&mut self) {
        let points = self.marked();
        let places: Vec<usize> = points.iter().map(|p| p.0).collect();
        let ends = points.iter().map(|p| i32::from(p.1));
        let (Some(least), Some(most)) = (ends.clone().min(), ends.max()) else {
            return;
        };
        let middle = (least + most) / 2;
        let far = (most - middle).max(middle - least);
        if least >= 0 && far <= i32::from(FAR) {
            // (a mean lies between the points' values, so every sum fits)
            self.middle = middle as i16;
            for &(o, v) in &points {
                self.held.put(o, v - self.middle);
            }
            self.held.fill_from(&mut self.grid, &places);
            return;
        }
        let mut wide: Around<i32> = Around::new(&self.grid);
        for &(o, v) in &points {
            wide.put(o, i32::from(v) * 32 + 1);
        }
        wide.fill_from(&mut self.grid, &places);
        self.held.take(&wide, |v| (v >> 5) as i16);
    }

    /// The mean of every two by two by two voxels.
    fn halved(&self) -> Whole {
        let [w, h, d] = self.grid.dims;
        let half = [w / 2, h / 2, d / 2];
        // (halves away from 0: of the sum of eight values, each the middle one and what it holds)
        let middle = 8 * i32::from(self.middle);
        let mut out = Whole::new(half);
        out.v
            .par_chunks_mut((half[0] * half[1]).max(1))
            .enumerate()
            .for_each(|(z, out)| {
                let row = |y: usize, z: usize| self.held.row(z * h + y);
                for (y, out) in out.chunks_mut(half[0].max(1)).enumerate() {
                    let r =
                        [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(b, a)| row(2 * y + a, 2 * z + b));
                    for (x, out) in out.iter_mut().enumerate() {
                        let mut sum = middle;
                        for r in r {
                            sum += i32::from(r[2 * x]) + i32::from(r[2 * x + 1]);
                        }
                        let up = if sum >= 0 { sum + 4 } else { sum - 4 };
                        *out = (up / 8) as f32;
                    }
                }
            });
        out
    }

    /// The field in the box `at` of a grid of `dims`: filled, then smoothed by the weights `wide` on every
    /// second voxel and by `narrow` on each. (The control points are no more afterwards.)
    pub fn smoothed(
        &mut self,
        at: Region,
        (wide, narrow): (&[f32], &[f32]),
        (dims, past): ([usize; 3], Past),
    ) -> Smooth {
        let mut marks = crate::diag::Marks::new("LARMORX_CANORM_TIMES");
        self.fill();
        marks.mark("    filled");
        let small = self.halved();
        marks.mark("    halved");
        // the voxels of the half grid under the box and what is around it
        let mut under = Region {
            from: [0; 3],
            size: [0; 3],
        };
        for a in 0..3 {
            let (half, n) = (narrow.len() / 2, small.dims[a]);
            let from = at.from[a].saturating_sub(half) / 2;
            let to = (at.from[a] + at.size[a] + narrow.len() - half).min(dims[a]);
            under.from[a] = from.min(n);
            under.size[a] = to.div_ceil(2).min(n).saturating_sub(under.from[a]);
        }
        if at.is_empty() || small.v.is_empty() {
            return Smooth {
                at,
                v: vec![0; at.len()],
            };
        }
        let small = small.convolved(wide, under);
        marks.mark("    the wide Gaussian");
        let v = small.doubled(narrow, at, dims, past);
        marks.mark("    the narrow Gaussian");
        Smooth { at, v }
    }
}

/// To the nearest whole number, halves away from 0 (the fraction is exact in single precision).
#[inline(always)]
fn rounded(v: f32) -> i32 {
    // (no value here comes near the ends of the whole numbers; a mean of none is not used)
    let whole = v as i32;
    let left = v - whole as f32;
    whole + i32::from(left >= 0.5) - i32::from(left <= -0.5)
}

/// Whole numbers on a grid, as real ones, x fastest.
struct Whole {
    dims: [usize; 3],
    v: Vec<f32>,
}

/// A row of weighted sums: each of `out` the sum of `rows[i][x] * weights[i]` in order, rounded.
struct Sums<'a> {
    rows: &'a [&'a [f32]],
    weights: &'a [f32],
    out: &'a mut [f32],
}

impl Sums<'_> {
    #[inline(always)]
    fn block<const T: usize>(&mut self, x: usize) {
        let mut sum = [0f32; T];
        for (row, &k) in self.rows.iter().zip(self.weights) {
            let row: &[f32; T] = row[x..x + T].try_into().expect("a block");
            for (s, v) in sum.iter_mut().zip(row) {
                *s += v * k;
            }
        }
        for (o, s) in self.out[x..x + T].iter_mut().zip(sum) {
            // (kept in 16 bits)
            *o = f32::from(rounded(s) as i16);
        }
    }
}

impl Kernel for Sums<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let n = self.out.len();
        let mut x = 0;
        while x + 64 <= n {
            self.block::<64>(x);
            x += 64;
        }
        while x + 16 <= n {
            self.block::<16>(x);
            x += 16;
        }
        while x < n {
            self.block::<1>(x);
            x += 1;
        }
    }
}

impl Whole {
    fn new(dims: [usize; 3]) -> Whole {
        Whole {
            dims,
            v: vec![0.0; dims.iter().product()],
        }
    }

    fn row(&self, y: usize, z: usize) -> &[f32] {
        &self.v[(z * self.dims[1] + y) * self.dims[0]..][..self.dims[0]]
    }

    /// Convolved along x, y and z, each rounded, a voxel past the ends the last one: the values in `at`.
    fn convolved(&self, weights: &[f32], at: Region) -> Whole {
        let [w, h, d] = self.dims;
        let (taps, half) = (weights.len(), weights.len() / 2);
        // the place on an axis that weight `i` is for at `v`
        let near = |v: usize, i: usize, n: usize| (v + i).saturating_sub(half).min(n - 1);
        let reach = |a: usize, n: usize| {
            at.from[a].saturating_sub(half)..(at.from[a] + at.size[a] + taps - half).min(n)
        };
        let (lines, slices) = (reach(1, h), reach(2, d));
        let mut two = Whole::new([at.size[0], at.size[1], slices.len()]);
        two.v
            .par_chunks_mut(at.size[0] * at.size[1])
            .enumerate()
            .for_each(|(k, out)| {
                let mut one = Whole::new([at.size[0], lines.len(), 1]);
                let mut padded = vec![0f32; w + taps];
                for (y, out) in one.v.chunks_mut(at.size[0]).enumerate() {
                    let row = self.row(lines.start + y, slices.start + k);
                    padded[..half].fill(row[0]);
                    padded[half..half + w].copy_from_slice(row);
                    padded[half + w..].fill(row[w - 1]);
                    along(weights, |i| &padded[at.from[0] + i..], out);
                }
                for (y, out) in out.chunks_mut(at.size[0]).enumerate() {
                    let y = at.from[1] + y;
                    along(weights, |i| one.row(near(y, i, h) - lines.start, 0), out);
                }
            });
        let mut out = Whole::new(self.dims);
        out.v
            .par_chunks_mut(w * h)
            .enumerate()
            .skip(at.from[2])
            .take(at.size[2])
            .for_each(|(z, out)| {
                for y in 0..at.size[1] {
                    let out = &mut out[(at.from[1] + y) * w + at.from[0]..][..at.size[0]];
                    along(weights, |i| two.row(y, near(z, i, d) - slices.start), out);
                }
            });
        out
    }

    /// Every voxel made two by two by two on a grid of `dims`, then convolved along x, y and z, each rounded:
    /// the values in `at`.
    fn doubled(&self, weights: &[f32], at: Region, dims: [usize; 3], past: Past) -> Vec<i16> {
        let (taps, half) = (weights.len(), weights.len() / 2);
        // the pair of voxels of the doubled grid that weight `i` is for at `v`
        let near = |v: usize, i: usize, a: usize| (v + i).saturating_sub(half).min(dims[a] - 1) / 2;
        // the half grid's voxel of a pair (`None`: a 0)
        let of = |k: usize, a: usize| match past {
            Past::Repeated => Some(k.min(self.dims[a] - 1)),
            Past::Zero => (k < self.dims[a]).then_some(k),
        };
        // (the two rows, and the two slices, of a pair are the same: they are made once)
        let reach = |a: usize| {
            let last = (at.from[a] + at.size[a] + taps - half).min(dims[a]);
            at.from[a].saturating_sub(half) / 2..last.div_ceil(2)
        };
        let (lines, slices) = (reach(1), reach(2));
        let mut two = Whole::new([at.size[0], at.size[1], slices.len()]);
        two.v
            .par_chunks_mut(at.size[0] * at.size[1])
            .enumerate()
            .for_each(|(k, out)| {
                let Some(z) = of(slices.start + k, 2) else {
                    return;
                };
                let mut one = Whole::new([at.size[0], lines.len(), 1]);
                let mut padded = vec![0f32; at.size[0] + taps];
                for (y, out) in one.v.chunks_mut(at.size[0]).enumerate() {
                    let Some(y) = of(lines.start + y, 1) else {
                        continue;
                    };
                    let row = self.row(y, z);
                    for (i, v) in padded.iter_mut().enumerate() {
                        *v = of(near(at.from[0], i, 0), 0).map_or(0.0, |x| row[x]);
                    }
                    along(weights, |i| &padded[i..], out);
                }
                for (y, out) in out.chunks_mut(at.size[0]).enumerate() {
                    let y = at.from[1] + y;
                    along(weights, |i| one.row(near(y, i, 1) - lines.start, 0), out);
                }
            });
        let mut out = vec![0i16; at.len()];
        out.par_chunks_mut(at.size[0] * at.size[1])
            .enumerate()
            .for_each(|(k, out)| {
                let z = at.from[2] + k;
                let mut sums = vec![0f32; at.size[0]];
                for (y, out) in out.chunks_mut(at.size[0]).enumerate() {
                    let row = |i: usize| two.row(y, near(z, i, 2) - slices.start);
                    along(weights, row, &mut sums);
                    for (o, &v) in out.iter_mut().zip(&sums) {
                        *o = v as i16;
                    }
                }
            });
        out
    }
}

/// `out[x]` the sum of `row(i)[x] * weights[i]`, rounded.
fn along<'a>(weights: &[f32], row: impl Fn(usize) -> &'a [f32], out: &mut [f32]) {
    let rows: Vec<&[f32]> = (0..weights.len()).map(row).collect();
    wide::run(Sums {
        rows: &rows,
        weights,
        out,
    });
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::mri::types;
    use larmorx_fs_core::mri::volume::Mri;
    use larmorx_fs_core::volume::{Dst, VolOut};
    use larmorx_fs_core::{Environment, Process};

    use super::*;

    fn new(v: VolOut, or: Mri) -> Mri {
        match v {
            VolOut::New(m) => m,
            _ => or,
        }
    }

    fn numbers(m: &Mri) -> Vec<i16> {
        let v = m.voxels.as_deref().unwrap_or(&[]);
        v.chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect()
    }

    /// The steps against the library's, which make each volume whole.
    #[test]
    fn as_the_library_steps() {
        let mut z = 88_172_645_463_325_252u64;
        let mut draw = |n: usize| {
            z ^= z << 13;
            z ^= z >> 7;
            z ^= z << 17;
            (z % n as u64) as usize
        };
        // (the last two: values too far apart, and below 0, for sums of 16 bits)
        for (dims, least, range) in [
            ([40, 26, 32], 600, 900),
            ([18, 36, 20], 600, 900),
            ([34, 34, 8], 0, 2_426),
            ([70, 20, 24], 100, 9_000),
            ([34, 18, 24], -700, 900),
        ] {
            let n: usize = dims.iter().product();
            let mut p = Process::silent(Environment::from_process(), UpstreamDefects::Reproduce);
            let [w, h, d] = dims.map(|v| v as i32);
            let mut bias = p.mri_alloc(w, h, d, types::SHORT, 1, true).unwrap();
            let mut marked = p.mri_alloc(w, h, d, types::UCHAR, 1, true).unwrap();
            let mut control = Control::new(dims);
            for _ in 0..25 {
                let (o, v) = (draw(n), draw(range) as i16 + least);
                control.mark(o, v);
                bias.voxels.as_mut().unwrap()[2 * o..2 * o + 2].copy_from_slice(&v.to_le_bytes());
                marked.voxels.as_mut().unwrap()[o] = 1;
            }
            let v = p
                .mri_voronoi_diagram(&mut bias, &mut marked, Dst::Src, 1)
                .unwrap();
            let mut bias = new(v, bias);
            let mut mine = control;
            let kernels = [16.0, 2.0].map(|s| p.mri_gaussian_1d(s, 100).unwrap());
            let weights = kernels.each_ref().map(crate::em::intensity::values);
            let at = Region {
                from: [3, 5, 1],
                size: [dims[0] - 5, dims[1] - 5, dims[2] - 2],
            };
            let field = mine.smoothed(at, (&weights[0], &weights[1]), (dims, Past::Repeated));
            let filled: Vec<i16> = mine.marked().iter().map(|v| v.1).collect();
            assert_eq!(filled, numbers(&bias), "{dims:?}: filled");
            let small = p.mri_downsample2(&mut bias, Dst::New).unwrap();
            let mut small = new(small, bias);
            let whole = |w: &Whole| -> Vec<i16> { w.v.iter().map(|&v| v as i16).collect() };
            assert_eq!(whole(&mine.halved()), numbers(&small), "{dims:?}: halved");
            let smooth = p
                .mri_convolve_gaussian(&mut small, Dst::New, &kernels[0], 1)
                .unwrap();
            let mut smooth = new(smooth, small);
            let half = mine.halved();
            let all = Region {
                from: [0; 3],
                size: half.dims,
            };
            assert_eq!(
                whole(&half.convolved(&weights[0], all)),
                numbers(&smooth),
                "{dims:?}: smoothed"
            );
            let large = p.mri_upsample2(&mut smooth, Dst::New).unwrap();
            let mut large = new(large, smooth);
            let last = p
                .mri_convolve_gaussian(&mut large, Dst::New, &kernels[1], 1)
                .unwrap();
            let last = numbers(&new(last, large));
            let mut wanted = Vec::new();
            for z in 0..at.size[2] {
                for y in 0..at.size[1] {
                    let o = ((at.from[2] + z) * dims[1] + at.from[1] + y) * dims[0] + at.from[0];
                    wanted.extend_from_slice(&last[o..o + at.size[0]]);
                }
            }
            assert_eq!(field.v, wanted, "{dims:?}: the field");
        }
    }
}
