// SPDX-License-Identifier: Apache-2.0
//! Where each voxel of the image falls in the atlas (`specs/mri_ca_label.md` §4.1): the morph's
//! inverse (`specs/freesurfer-mri-ca-register.md` §4.10, `specs/freesurfer-io.md` §142,
//! `specs/freesurfer-filter.md` §24) to FreeSurfer's last bit, so that every voxel gets FreeSurfer's
//! prior point.
//!
//! Every node of the morph is spread over the eight voxels around its place; a voxel that got enough
//! of them is a *control* and keeps its mean; the others are filled from the controls: outward layer
//! by layer, then the mean of the controls within two voxels, then means of 27 voxels until no index
//! moves by one. The sums are in single precision in FreeSurfer's order, which the rounding to a
//! prior point can show.
//!
//! The work is by slices and rows: a slice takes the nodes just below and just above it, merged in
//! the nodes' order; a row's sums run many voxels at a time (the additions of one voxel in their
//! order), and three index volumes side by side.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use crate::invert::MorphFile;
use crate::renorm::NONE;

/// The three index volumes (x fastest).
type Three = [Vec<f32>; 3];
/// Voxels a row kernel takes at a time.
const LANES: usize = 16;

/// Each voxel's prior point (its index with x outermost), [`NONE`] outside the grid.
pub fn prior_points(m: &MorphFile, img: [usize; 3], grid: [usize; 3]) -> Vec<u32> {
    let index = indices(m, img);
    let slice = img[0] * img[1];
    let mut out = vec![NONE; slice * img[2]];
    out.par_chunks_mut(slice.max(1))
        .enumerate()
        .for_each(|(s, out)| {
            let of = |a: usize| &index[a][s * slice..(s + 1) * slice];
            let (x, y, z) = (of(0), of(1), of(2));
            for (o, out) in out.iter_mut().enumerate() {
                let p = [x[o], y[o], z[o]].map(nint);
                if (0..3).all(|a| p[a] >= 0 && (p[a] as usize) < grid[a]) {
                    *out = ((p[0] as usize * grid[1] + p[1] as usize) * grid[2] + p[2] as usize)
                        as u32;
                }
            }
        });
    out
}

fn nint(v: f32) -> i32 {
    let v = f64::from(v);
    (if v >= 0.0 { v + 0.5 } else { v - 0.5 }) as i32
}

/// The index volumes: each voxel the node coordinates of the morph there.
pub fn indices(m: &MorphFile, img: [usize; 3]) -> Three {
    let mut marks = crate::diag::Marks::new("LARMORX_CALABEL_TIMES");
    let (mut value, control) = spread(m, img);
    marks.mark("map: spread");
    let Some(mut region) = bounds(&control, img) else {
        return value; // no node in the image
    };
    let mut now = near_means(&value, &control, img, widened(region, 2, img));
    marks.mark("map: means of the near controls");
    layers(&mut value, &control, img);
    marks.mark("map: layers");
    // from here on `value` is FreeSurfer's work copy, `now` its destination: the layers' value where
    // no control was near
    let slice = img[0] * img[1];
    let mut change = [0.0f32; 3];
    for a in 0..3 {
        change[a] = now[a]
            .par_chunks_mut(slice)
            .zip(value[a].par_chunks(slice))
            .map(|(now, old)| {
                let mut most = 0.0f32;
                for (n, &o) in now.iter_mut().zip(old) {
                    if n.is_nan() {
                        *n = o;
                    }
                    most = most.max((*n - o).abs());
                }
                most
            })
            .reduce(|| 0.0, f32::max);
    }
    // each volume is filled on its own, so each has its own count of passes
    let mut left = [50; 3];
    let mut first = true;
    while left.iter().any(|&n| n > 0) {
        for a in 0..3 {
            if left[a] == 0 {
                continue;
            }
            let moved = if !first && region == whole(img) {
                whole_pass(&now[a], &mut value[a], &control, img)
            } else {
                pass(&now[a], &mut value[a], &control, img, region, first)
            };
            std::mem::swap(&mut now[a], &mut value[a]);
            if first {
                // the first means outside the region are undone with this pass
                copy_outside(&now[a], &mut value[a], img, region);
            }
            left[a] = if moved.max(change[a]) < 1.0 {
                0
            } else {
                left[a] - 1
            };
            change[a] = 0.0;
        }
        region = widened(region, 1, img);
        first = false;
    }
    marks.mark(&format!("map: the passes, {left:?} left"));
    now
}

/// First and last voxels on each axis.
type Region = [[usize; 2]; 3];

fn whole(img: [usize; 3]) -> Region {
    img.map(|n| [0, n - 1])
}

fn widened(r: Region, by: usize, img: [usize; 3]) -> Region {
    [0, 1, 2].map(|a| [r[a][0].saturating_sub(by), (r[a][1] + by).min(img[a] - 1)])
}

/// The box of the controls.
fn bounds(control: &[u8], img: [usize; 3]) -> Option<Region> {
    let [w, h, _] = img;
    let boxes: Vec<Option<Region>> = control
        .par_chunks(w * h)
        .enumerate()
        .map(|(z, s)| {
            let mut r: Option<Region> = None;
            for (y, row) in s.chunks_exact(w).enumerate() {
                let Some(a) = row.iter().position(|&c| c != 0) else {
                    continue;
                };
                let b = row.iter().rposition(|&c| c != 0).unwrap_or(a);
                let r = r.get_or_insert([[a, b], [y, y], [z, z]]);
                r[0] = [r[0][0].min(a), r[0][1].max(b)];
                r[1][1] = y;
            }
            r
        })
        .collect();
    boxes
        .into_iter()
        .flatten()
        .reduce(|a, b| [0, 1, 2].map(|k| [a[k][0].min(b[k][0]), a[k][1].max(b[k][1])]))
}

/// The nodes spread over the image, and which voxels are controls. The volumes hold the controls'
/// values, 0 elsewhere.
fn spread(m: &MorphFile, img: [usize; 3]) -> (Three, Vec<u8>) {
    let [w, h, d] = img;
    let [nx, ny, nz] = m.dims;
    let at = |i: usize, j: usize, k: usize| (i * ny + j) * nz + k;
    let tiny = f64::from(f32::EPSILON);
    // the nodes in FreeSurfer's order (z outermost), by the slice below them
    let low = |v: f64, n: usize| v.clamp(0.0, (n - 1) as f64);
    let lists: Vec<Vec<Vec<u32>>> = (0..nz)
        .into_par_iter()
        .map(|k| {
            let mut by = vec![Vec::new(); d];
            for j in 0..ny {
                for i in 0..nx {
                    let n = at(i, j, k);
                    let (p, o) = (m.pos[n], m.orig[n]);
                    if p.iter().chain(&o).all(|v| v.abs() < tiny) {
                        continue; // no valid place
                    }
                    by[low(p[2], d) as usize].push(((k * ny + j) * nx + i) as u32);
                }
            }
            by
        })
        .collect();
    let mut value: Three = std::array::from_fn(|_| vec![0.0f32; w * h * d]);
    let mut control = vec![0u8; w * h * d];
    let [vx, vy, vz] = &mut value;
    let slice = w * h;
    vx.par_chunks_mut(slice)
        .zip(vy.par_chunks_mut(slice))
        .zip(vz.par_chunks_mut(slice))
        .zip(control.par_chunks_mut(slice))
        .enumerate()
        .for_each_init(
            || vec![[0.0f32; 4]; slice],
            |sum, (s, (((vx, vy), vz), control))| {
                sum.fill([0.0; 4]);
                // the nodes whose lower corner lies in this slice, and those of the slice before
                // (their upper corner), in the nodes' order: list by list of `lists`
                for of_k in &lists {
                    let here = &of_k[s];
                    let before: &[u32] = if s > 0 { &of_k[s - 1] } else { &[] };
                    let (mut a, mut b) = (0, 0);
                    while a < here.len() || b < before.len() {
                        let upper = a == here.len() || (b < before.len() && before[b] < here[a]);
                        let id = if upper {
                            b += 1;
                            before[b - 1]
                        } else {
                            a += 1;
                            here[a - 1]
                        } as usize;
                        let (i, j, k) = (id % nx, (id / nx) % ny, id / (nx * ny));
                        let p = m.pos[at(i, j, k)];
                        let (x, y, z) = (low(p[0], w), low(p[1], h), low(p[2], d));
                        let (x0, y0) = (x as usize, y as usize);
                        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
                        let (dx, dy) = (x - x0 as f64, y - y0 as f64);
                        let dz = z - (z as usize) as f64;
                        // at the last slice both corners are this one: the upper has no weight
                        let wz = if upper { dz } else { 1.0 - dz };
                        if wz == 0.0 {
                            continue;
                        }
                        let v = [i as f64, j as f64, k as f64, 1.0];
                        for (xx, wx) in [(x0, 1.0 - dx), (x1, dx)] {
                            for (yy, wy) in [(y0, 1.0 - dy), (y1, dy)] {
                                let weight = wx * wy * wz;
                                let to = &mut sum[xx + w * yy];
                                for c in 0..4 {
                                    to[c] = (f64::from(to[c]) + weight * v[c]) as f32;
                                }
                            }
                        }
                    }
                }
                for (o, s) in sum.iter().enumerate() {
                    if s[3] > 0.0 && f64::from(s[3]) >= 0.1 {
                        control[o] = 1;
                        vx[o] = s[0] / s[3];
                        vy[o] = s[1] / s[3];
                        vz[o] = s[2] / s[3];
                    }
                }
            },
        );
    (value, control)
}

/// `out[x]`: the sum over `rows` and the voxels within `reach` of `x` (held inside the row), the
/// rows in their order, a row's voxels from the left, each addition rounded.
struct Around<'a, T> {
    rows: &'a [&'a [T]],
    reach: usize,
    out: &'a mut [T],
}

impl<T: Copy + Default + Sum> Kernel for Around<'_, T> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        match self.reach {
            1 => self.of::<3>(),
            _ => self.of::<5>(),
        }
    }
}

/// Addition as [`Around`] makes it.
trait Sum {
    fn plus(self, other: Self) -> Self;
}
impl Sum for f32 {
    #[inline(always)]
    fn plus(self, other: f32) -> f32 {
        self + other
    }
}
impl Sum for u8 {
    #[inline(always)]
    fn plus(self, other: u8) -> u8 {
        self.wrapping_add(other)
    }
}

impl<T: Copy + Default + Sum> Around<'_, T> {
    #[inline(always)]
    fn of<const WIDE: usize>(self) {
        let reach = WIDE / 2;
        let n = self.out.len();
        let mut x = 0;
        while x < n {
            if x < reach || x + LANES + reach > n {
                let mut s = T::default();
                for r in self.rows {
                    for d in 0..WIDE {
                        s = s.plus(r[(x + d).saturating_sub(reach).min(n - 1)]);
                    }
                }
                self.out[x] = s;
                x += 1;
                continue;
            }
            let mut s = [T::default(); LANES];
            for r in self.rows {
                let r = &r[x - reach..x + LANES + reach];
                for d in 0..WIDE {
                    let r: &[T] = &r[d..d + LANES];
                    for l in 0..LANES {
                        s[l] = s[l].plus(r[l]);
                    }
                }
            }
            self.out[x..x + LANES].copy_from_slice(&s);
            x += LANES;
        }
    }
}

/// The rows within `reach` of row (`y`, `z`), slice by slice (held inside the volume).
fn rows_around<'a, T>(
    v: &'a [T],
    [w, h, d]: [usize; 3],
    y: usize,
    z: usize,
    reach: usize,
    rows: &mut Vec<&'a [T]>,
) {
    rows.clear();
    for dz in 0..=2 * reach {
        let zz = (z + dz).saturating_sub(reach).min(d - 1);
        for dy in 0..=2 * reach {
            let yy = (y + dy).saturating_sub(reach).min(h - 1);
            let o = w * (yy + h * zz);
            rows.push(&v[o..o + w]);
        }
    }
}

/// Of a row, the voxels in `asked` get in `out` the mean of the voxels within `reach` of them that
/// have a value: `rows` hold 0 for one that has none, `has` says which have; NaN where none has.
/// Voxels are taken [`LANES`] at a time, and only where one of them is asked for.
struct Means<'a> {
    rows: [&'a [&'a [f32]]; 3],
    has: &'a [&'a [u8]],
    asked: &'a [u8],
    reach: usize,
    out: [&'a mut [f32]; 3],
}

impl Kernel for Means<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        match self.reach {
            1 => self.of::<3>(),
            _ => self.of::<5>(),
        }
    }
}

/// The sum over the rows and the `WIDE` voxels around each of the lanes from `x`.
#[inline(always)]
fn lanes_around<T: Copy + Default + Sum, const WIDE: usize>(rows: &[&[T]], x: usize) -> [T; LANES] {
    let mut s = [T::default(); LANES];
    for r in rows {
        let r = &r[x - WIDE / 2..x + LANES + WIDE / 2];
        for d in 0..WIDE {
            let r: &[T] = &r[d..d + LANES];
            for l in 0..LANES {
                s[l] = s[l].plus(r[l]);
            }
        }
    }
    s
}

/// The same for one voxel, the voxels around it held inside the row.
#[inline(always)]
fn one_around<T: Copy + Default + Sum, const WIDE: usize>(rows: &[&[T]], x: usize) -> T {
    let mut s = T::default();
    for r in rows {
        for d in 0..WIDE {
            s = s.plus(r[(x + d).saturating_sub(WIDE / 2).min(r.len() - 1)]);
        }
    }
    s
}

impl Means<'_> {
    #[inline(always)]
    fn of<const WIDE: usize>(self) {
        let n = self.asked.len();
        let mut out = self.out;
        let mut x = 0;
        while x < n {
            if x < WIDE / 2 || x + LANES + WIDE / 2 > n {
                if self.asked[x] != 0 {
                    let count = f32::from(one_around::<u8, WIDE>(self.has, x));
                    for (rows, out) in self.rows.into_iter().zip(&mut out) {
                        out[x] = one_around::<f32, WIDE>(rows, x) / count;
                    }
                }
                x += 1;
                continue;
            }
            let asked = &self.asked[x..x + LANES];
            if asked.iter().fold(0, |a, &b| a | b) == 0 {
                x += LANES;
                continue;
            }
            let count = lanes_around::<u8, WIDE>(self.has, x);
            let none = count.iter().fold(0, |a, &b| a | b) == 0;
            for (rows, out) in self.rows.into_iter().zip(&mut out) {
                let s = if none {
                    [0.0; LANES]
                } else {
                    lanes_around::<f32, WIDE>(rows, x)
                };
                let out = &mut out[x..x + LANES];
                for l in 0..LANES {
                    let mean = s[l] / f32::from(count[l]);
                    out[l] = if asked[l] != 0 { mean } else { out[l] };
                }
            }
            x += LANES;
        }
    }
}

/// The volumes a filling starts from: a control's value, for another voxel of the region the mean of
/// the controls within two voxels of it, NaN where there is none.
fn near_means(value: &Three, control: &[u8], img: [usize; 3], region: Region) -> Three {
    let [w, h, _] = img;
    let mut out: Three = std::array::from_fn(|_| vec![0.0f32; value[0].len()]);
    let [ox, oy, oz] = &mut out;
    let slice = w * h;
    ox.par_chunks_mut(slice)
        .zip(oy.par_chunks_mut(slice))
        .zip(oz.par_chunks_mut(slice))
        .enumerate()
        .for_each(|(z, ((ox, oy), oz))| {
            let mut asked = vec![0u8; w];
            let mut has = Vec::with_capacity(25);
            let mut rows: [Vec<&[f32]>; 3] = std::array::from_fn(|_| Vec::with_capacity(25));
            for y in 0..h {
                let at = w * y..w * (y + 1);
                let held = &control[slice * z..][at.clone()];
                for (out, value) in [&mut *ox, oy, oz].into_iter().zip(value) {
                    let own = &value[slice * z..][at.clone()];
                    for ((o, &v), &h) in out[at.clone()].iter_mut().zip(own).zip(held) {
                        *o = if h != 0 { v } else { f32::NAN };
                    }
                }
                if !(region[1][0]..=region[1][1]).contains(&y)
                    || !(region[2][0]..=region[2][1]).contains(&z)
                {
                    continue;
                }
                for (x, (a, &h)) in asked.iter_mut().zip(held).enumerate() {
                    *a = u8::from(h == 0) & u8::from(region[0][0] <= x && x <= region[0][1]);
                }
                rows_around(control, img, y, z, 2, &mut has);
                for (rows, value) in rows.iter_mut().zip(value) {
                    rows_around(value, img, y, z, 2, rows);
                }
                wide::run(Means {
                    rows: [&rows[0], &rows[1], &rows[2]],
                    has: &has,
                    asked: &asked,
                    reach: 2,
                    out: [&mut ox[at.clone()], &mut oy[at.clone()], &mut oz[at]],
                });
            }
        });
    out
}

/// Up to [`LANES`] voxels of a row that a layer has filled.
struct Filled {
    at: u32,
    asked: [u8; LANES],
    value: [[f32; LANES]; 3],
}

/// The voxels that are no controls filled outward: each layer the voxels beside what is filled, each
/// the mean of the filled ones around it. Which they are is found from one bit a voxel, a row's 64 at
/// a time.
fn layers(value: &mut Three, control: &[u8], img: [usize; 3]) {
    /// The slices found before they are written: a slice is written once the one after it is found.
    const TOGETHER: usize = 32;
    let [w, h, d] = img;
    let slice = w * h;
    let words = w.div_ceil(64);
    let mut filled = control.to_vec();
    let mut bits: Vec<u64> = filled.par_chunks(w).flat_map_iter(row_bits).collect();
    let mut open: Vec<usize> = filled
        .par_chunks(slice)
        .map(|s| s.iter().filter(|&&c| c == 0).count())
        .collect();
    while open.iter().any(|&n| n > 0) {
        let left: usize = open.iter().sum();
        let mut held: Option<(usize, Vec<Filled>)> = None;
        let mut from = 0;
        let bits_before = bits.clone();
        while from < d {
            let to = (from + TOGETHER).min(d);
            let mut found: Vec<(usize, Vec<Filled>)> = (from..to)
                .into_par_iter()
                .map(|z| {
                    let made = if open[z] > 0 {
                        layer_of(value, &filled, &bits_before, img, z)
                    } else {
                        Vec::new()
                    };
                    (z, made)
                })
                .collect();
            let last = found.pop();
            let ready = held.take().into_iter().chain(found);
            let ready: Vec<(usize, Vec<Filled>)> = if to == d {
                ready.chain(last).collect()
            } else {
                held = last;
                ready.collect()
            };
            // (the slices ready are one after the other)
            let first = ready.first().map_or(from, |r| r.0);
            let part = first * slice..(first + ready.len()) * slice;
            let [vx, vy, vz] = &mut *value;
            vx[part.clone()]
                .par_chunks_mut(slice)
                .zip(vy[part.clone()].par_chunks_mut(slice))
                .zip(vz[part.clone()].par_chunks_mut(slice))
                .zip(filled[part].par_chunks_mut(slice))
                .zip(bits[first * h * words..].par_chunks_mut(h * words))
                .zip(&mut open[first..])
                .zip(ready)
                .for_each(|((((((vx, vy), vz), filled), bits), open), (_, of))| {
                    for f in of {
                        let at = f.at as usize;
                        let n = LANES.min(w - at % w);
                        for (v, new) in [&mut *vx, vy, vz].into_iter().zip(&f.value) {
                            for ((v, &new), &asked) in
                                v[at..at + n].iter_mut().zip(new).zip(&f.asked)
                            {
                                *v = if asked != 0 { new } else { *v };
                            }
                        }
                        let word = &mut bits[at / w * words + at % w / 64];
                        for (k, (c, &asked)) in
                            filled[at..at + n].iter_mut().zip(&f.asked).enumerate()
                        {
                            *c |= asked;
                            *word |= u64::from(asked) << (at % w % 64 + k);
                            *open -= usize::from(asked);
                        }
                    }
                });
            from = to;
        }
        if open.iter().sum::<usize>() == left {
            return; // nothing is filled beside what is left
        }
    }
}

/// A row's voxels as bits.
fn row_bits(row: &[u8]) -> impl Iterator<Item = u64> + '_ {
    row.chunks(64).map(|c| {
        (0..)
            .zip(c)
            .fold(0, |b, (k, &v)| b | u64::from(v != 0) << k)
    })
}

/// What a layer fills in slice `z`.
fn layer_of(value: &Three, filled: &[u8], bits: &[u64], img: [usize; 3], z: usize) -> Vec<Filled> {
    let [w, h, d] = img;
    let words = w.div_ceil(64);
    let mut made = Vec::new();
    let mut asked = vec![0u8; w];
    let mut out: [Vec<f32>; 3] = std::array::from_fn(|_| vec![0.0f32; w]);
    let mut has = Vec::with_capacity(9);
    let mut rows: [Vec<&[f32]>; 3] = std::array::from_fn(|_| Vec::with_capacity(9));
    let mut near = vec![0u64; words];
    for y in 0..h {
        let own = &bits[words * (h * z + y)..][..words];
        if own.iter().all(|&b| b == u64::MAX) {
            continue;
        }
        near.fill(0);
        for z in z.saturating_sub(1)..=(z + 1).min(d - 1) {
            for y in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for (n, &b) in near.iter_mut().zip(&bits[words * (h * z + y)..]) {
                    *n |= b;
                }
            }
        }
        let mut any = 0;
        asked.fill(0);
        for k in 0..words {
            let left = if k > 0 { near[k - 1] >> 63 } else { 0 };
            let right = near.get(k + 1).map_or(0, |n| n << 63);
            let beside = (near[k] | near[k] << 1 | near[k] >> 1 | left | right) & !own[k];
            any |= beside;
            let mut beside = beside;
            while beside != 0 {
                let x = 64 * k + beside.trailing_zeros() as usize;
                if x < w {
                    asked[x] = 1;
                }
                beside &= beside - 1;
            }
        }
        if any == 0 {
            continue;
        }
        rows_around(filled, img, y, z, 1, &mut has);
        for (rows, value) in rows.iter_mut().zip(value) {
            rows_around(value, img, y, z, 1, rows);
        }
        let [a, b, c] = &mut out;
        wide::run(Means {
            rows: [&rows[0], &rows[1], &rows[2]],
            has: &has,
            asked: &asked,
            reach: 1,
            out: [a, b, c],
        });
        for (k, part) in asked.chunks(LANES).enumerate() {
            if part.iter().all(|&a| a == 0) {
                continue;
            }
            let mut f = Filled {
                at: (w * y + LANES * k) as u32,
                asked: [0; LANES],
                value: [[0.0; LANES]; 3],
            };
            f.asked[..part.len()].copy_from_slice(part);
            for (v, out) in f.value.iter_mut().zip(&out) {
                v[..part.len()].copy_from_slice(&out[LANES * k..][..part.len()]);
            }
            made.push(f);
        }
    }
    made
}

/// A pass after the first over the whole volume (every row of [`Pass`]); the largest change.
fn whole_pass(now: &[f32], next: &mut [f32], control: &[u8], img: [usize; 3]) -> f32 {
    let [w, h, d] = img;
    next.par_chunks_mut(w * h)
        .enumerate()
        .map(|(z, next)| {
            let zs = [z.saturating_sub(1), z, (z + 1).min(d - 1)];
            let mut most = 0.0f32;
            for (y, next) in next.chunks_exact_mut(w).enumerate() {
                let ys = [y.saturating_sub(1), y, (y + 1).min(h - 1)];
                most = most.max(wide::run(Pass {
                    rows: std::array::from_fn(|s| &now[w * (h * zs[s / 3] + ys[s % 3])..][..w]),
                    control: &control[w * (h * z + y)..][..w],
                    next,
                }));
            }
            most
        })
        .reduce(|| 0.0, f32::max)
}

/// A row of a pass over the whole volume.
struct Pass<'a> {
    /// The nine rows around it, slice by slice; the fifth is its own.
    rows: [&'a [f32]; 9],
    control: &'a [u8],
    next: &'a mut [f32],
}

impl Kernel for Pass<'_> {
    type Out = f32;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f32 {
        let n = self.next.len();
        let mut most = [0.0f32; LANES];
        let mut x = 0;
        while x < n {
            if x == 0 || x + LANES + 1 > n {
                let mut s = 0.0f32;
                for r in self.rows {
                    for q in [x.saturating_sub(1), x, (x + 1).min(n - 1)] {
                        s += r[q];
                    }
                }
                let (old, mean) = (self.rows[4][x], s / 27.0);
                if self.control[x] == 0 {
                    self.next[x] = mean;
                    most[0] = most[0].max((mean - old).abs());
                } else {
                    self.next[x] = old;
                }
                x += 1;
                continue;
            }
            let mut s = [0.0f32; LANES];
            for r in self.rows {
                let r = &r[x - 1..x + LANES + 1];
                for d in 0..3 {
                    let r: &[f32] = &r[d..d + LANES];
                    for l in 0..LANES {
                        s[l] += r[l];
                    }
                }
            }
            let old = &self.rows[4][x..x + LANES];
            let held = &self.control[x..x + LANES];
            let next = &mut self.next[x..x + LANES];
            for l in 0..LANES {
                let new = if held[l] != 0 { old[l] } else { s[l] / 27.0 };
                next[l] = new;
                let change = (new - old[l]).abs();
                most[l] = if change > most[l] { change } else { most[l] };
            }
            x += LANES;
        }
        most.into_iter().fold(0.0, f32::max)
    }
}

/// One pass of the soap bubble: the voxels of the region that are no controls take the mean of the
/// 27 of `now` around them, in `next`; the largest change, against what `next` held in the first
/// pass, against `now` later.
fn pass(
    now: &[f32],
    next: &mut [f32],
    control: &[u8],
    img: [usize; 3],
    region: Region,
    first: bool,
) -> f32 {
    let [w, h, _] = img;
    let slice = w * h;
    next.par_chunks_mut(slice)
        .enumerate()
        .map(|(z, next)| {
            let mut most = 0.0f32;
            if !(region[2][0]..=region[2][1]).contains(&z) {
                return most;
            }
            let mut sum = vec![0.0f32; w];
            let mut rows = Vec::with_capacity(9);
            for y in region[1][0]..=region[1][1] {
                rows_around(now, img, y, z, 1, &mut rows);
                wide::run(Around {
                    rows: &rows,
                    reach: 1,
                    out: &mut sum,
                });
                let o = w * y;
                let across = region[0][0]..region[0][1] + 1;
                let old: &[f32] = if first {
                    &[]
                } else {
                    &now[slice * z + o..][..w]
                };
                most = most.max(wide::run(Settle {
                    sum: &sum[across.clone()],
                    control: &control[slice * z + o..][across.clone()],
                    old: old.get(across.clone()),
                    next: &mut next[o..][across],
                }));
            }
            most
        })
        .reduce(|| 0.0, f32::max)
}

/// The end of a row of [`pass`].
struct Settle<'a> {
    sum: &'a [f32],
    control: &'a [u8],
    old: Option<&'a [f32]>,
    next: &'a mut [f32],
}

impl Kernel for Settle<'_> {
    type Out = f32;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f32 {
        let n = self.next.len();
        let (sum, control) = (&self.sum[..n], &self.control[..n]);
        let mut most = [0.0f32; LANES];
        for x in 0..n {
            let mean = sum[x] / 27.0;
            let old = match self.old {
                Some(old) => old[x],
                None => self.next[x],
            };
            let held = control[x] != 0;
            // (a control has the same value in both volumes)
            self.next[x] = if held { self.next[x] } else { mean };
            // in double in FreeSurfer, kept in single: the two differ in the last place alone
            let change = if held { 0.0 } else { (mean - old).abs() };
            let l = x % LANES;
            most[l] = if change > most[l] { change } else { most[l] };
        }
        most.into_iter().fold(0.0, f32::max)
    }
}

/// `to` made `from` outside the region.
fn copy_outside(from: &[f32], to: &mut [f32], img: [usize; 3], region: Region) {
    let [w, h, _] = img;
    to.par_chunks_mut(w * h)
        .zip(from.par_chunks(w * h))
        .enumerate()
        .for_each(|(z, (to, from))| {
            for y in 0..h {
                let (to, from) = (&mut to[w * y..][..w], &from[w * y..][..w]);
                if (region[1][0]..=region[1][1]).contains(&y)
                    && (region[2][0]..=region[2][1]).contains(&z)
                {
                    let [a, b] = region[0];
                    to[..a].copy_from_slice(&from[..a]);
                    to[b + 1..].copy_from_slice(&from[b + 1..]);
                } else {
                    to.copy_from_slice(from);
                }
            }
        });
}
