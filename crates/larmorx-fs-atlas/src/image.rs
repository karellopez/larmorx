// SPDX-License-Identifier: Apache-2.0
//! The input image as the registration samples it: trilinear samples (spec §4.4,
//! `specs/freesurfer-volume.md` §18), the blurred image's gradient (§4.7 step 2,
//! `specs/freesurfer-volume.md` §28's six-sample gradient) and the Gaussian blur
//! (`specs/freesurfer-filter.md` §9's kernel), all on `f32` voxels.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

/// One frame of a volume (x fastest, then y, then z).
#[derive(Clone, Debug)]
pub struct Image {
    pub dims: [usize; 3],
    /// The voxel sizes (x, y, z).
    pub sizes: [f64; 3],
    pub data: Vec<f32>,
    /// The same voxels as bytes when every one is exactly a byte value (recon-all's input and
    /// its blurs, rounded to bytes after each pass): the samplers read these, a quarter of the
    /// memory traffic for the same values (relay 35; FREE: the data layout). Here z is the fastest
    /// axis, as in the node grids, so that a row of nodes reads along its voxels (relay 38).
    bytes: Option<Vec<u8>>,
}

/// `data` (x fastest) as bytes with z fastest, when every value is exactly one (the same bits back as
/// `f32`, so `-0.0` and fractions are not).
fn pack(data: &[f32], [w, h, d]: [usize; 3]) -> Option<Vec<u8>> {
    let exact = |v: f32| (0.0..=255.0).contains(&v) && (v as u8 as f32).to_bits() == v.to_bits();
    if !data.par_iter().with_min_len(1 << 16).all(|&v| exact(v)) {
        return None;
    }
    let mut out = vec![0u8; data.len()];
    if out.is_empty() {
        return Some(out);
    }
    // sixteen slabs of x at a time: a cache line of `data` holds sixteen neighbours along x
    const X: usize = 16;
    out.par_chunks_mut(X * h * d)
        .enumerate()
        .for_each(|(c, out)| {
            let mut slabs: Vec<&mut [u8]> = out.chunks_mut(h * d).collect();
            for y in 0..h {
                for z in 0..d {
                    let row = c * X + w * (y + h * z);
                    for (slab, &v) in slabs.iter_mut().zip(&data[row..]) {
                        slab[y * d + z] = v as u8;
                    }
                }
            }
        });
    Some(out)
}

impl Image {
    /// A volume from its voxels (x fastest).
    pub fn new(dims: [usize; 3], sizes: [f64; 3], data: Vec<f32>) -> Image {
        let bytes = if crate::descent::experiment("NOBYTES") {
            None
        } else {
            pack(&data, dims)
        };
        Image {
            dims,
            sizes,
            data,
            bytes,
        }
    }

    /// Several images of one grid, one after the other, for whatever reads their values alone.
    pub fn of_several(dims: [usize; 3], sizes: [f64; 3], data: Vec<f32>) -> Image {
        Image {
            dims,
            sizes,
            data,
            bytes: None,
        }
    }

    /// The image for the samplers alone: without its single-precision voxels when it has its bytes.
    pub fn for_sampling(mut self) -> Image {
        if self.is_bytes() {
            self.data = Vec::new();
        }
        self
    }

    /// Whether the samplers read bytes.
    pub fn is_bytes(&self) -> bool {
        self.bytes.is_some()
    }

    /// Whether `(x, y, z)` is unambiguously outside (the nearest integer, ties to even, outside
    /// `[0, extent)`, or a NaN coordinate).
    #[inline]
    fn outside(&self, p: [f64; 3]) -> bool {
        for (a, &c) in p.iter().enumerate() {
            let r = c.round_ties_even();
            if !(r >= 0.0 && r < self.dims[a] as f64) {
                return true;
            }
        }
        false
    }

    /// The steps in memory from a voxel to the next along x, y and z: of the bytes, of the data.
    #[inline(always)]
    fn steps(&self) -> [[usize; 3]; 2] {
        let [w, h, d] = self.dims;
        [[h * d, d, 1], [1, w, w * h]]
    }

    /// The trilinear sample at `p` (outside: 0).
    #[inline(always)]
    pub fn sample(&self, p: [f64; 3]) -> f64 {
        let [bytes, data] = self.steps();
        match &self.bytes {
            Some(b) => self.sample_by(p, bytes, |i| f64::from(b[i])),
            None => self.sample_by(p, data, |i| f64::from(self.data[i])),
        }
    }

    /// The trilinear sample at `p` with the voxel at index `i` read by `at(i)`.
    #[inline(always)]
    fn sample_by(&self, p: [f64; 3], step: [usize; 3], at: impl Fn(usize) -> f64) -> f64 {
        if self.outside(p) {
            return 0.0;
        }
        let mut m = [0usize; 3];
        let mut q = [0usize; 3];
        let mut f = [0.0f64; 3];
        for a in 0..3 {
            let ext = self.dims[a];
            let mut c = p[a];
            if c >= ext as f64 {
                c = (ext - 1) as f64;
            }
            if c < 0.0 {
                c = 0.0;
            }
            let mi = (c.trunc() as usize).min(ext - 1);
            m[a] = mi;
            q[a] = (mi + 1).min(ext - 1);
            f[a] = c - mi as f64;
        }
        let ix = |x: usize, y: usize, z: usize| at(x * step[0] + y * step[1] + z * step[2]);
        let (fx, fy, fz) = (f[0], f[1], f[2]);
        let (gx, gy, gz) = (1.0 - fx, 1.0 - fy, 1.0 - fz);
        gx * gy * gz * ix(m[0], m[1], m[2])
            + gx * gy * fz * ix(m[0], m[1], q[2])
            + gx * fy * gz * ix(m[0], q[1], m[2])
            + gx * fy * fz * ix(m[0], q[1], q[2])
            + fx * gy * gz * ix(q[0], m[1], m[2])
            + fx * gy * fz * ix(q[0], m[1], q[2])
            + fx * fy * gz * ix(q[0], q[1], m[2])
            + fx * fy * fz * ix(q[0], q[1], q[2])
    }

    /// The gradient at `p`: six trilinear samples at `p +- 1` per axis (at `p` itself where the
    /// neighbour is not inside `[0, extent - 1]`), `(plus - minus) / (2 size)`.
    ///
    /// FREE (relay 38): away from the faces the six samples share their fractions, so each axis's
    /// difference is one sample of the voxels' differences: eight weights once, 32 voxels read once.
    #[inline(always)]
    pub fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        let [bytes, data] = self.steps();
        let inside = (0..3).all(|a| p[a] >= 1.0 && p[a] < self.dims[a] as f64 - 2.0);
        match &self.bytes {
            Some(b) if inside => self.gradient_inside(p, bytes, |i| f64::from(b[i])),
            Some(b) => self.gradient_shared(p, bytes, |i| f64::from(b[i])),
            None if inside => self.gradient_inside(p, data, |i| f64::from(self.data[i])),
            None => self.gradient_shared(p, data, |i| f64::from(self.data[i])),
        }
    }

    /// [`Image::gradient`] at `p` at least one voxel from the first voxels and two from the last.
    #[inline(always)]
    fn gradient_inside(
        &self,
        p: [f64; 3],
        step: [usize; 3],
        at: impl Fn(usize) -> f64,
    ) -> [f64; 3] {
        let m = p.map(|c| c as usize);
        let f: [f64; 3] = std::array::from_fn(|a| p[a] - m[a] as f64);
        let base = m[0] * step[0] + m[1] * step[1] + m[2] * step[2];
        let mut g = [0.0f64; 3];
        for corner in 0..8usize {
            let (mut i, mut w) = (base, 1.0);
            for a in 0..3 {
                if corner >> (2 - a) & 1 == 1 {
                    i += step[a];
                    w *= f[a];
                } else {
                    w *= 1.0 - f[a];
                }
            }
            for a in 0..3 {
                g[a] += w * (at(i + step[a]) - at(i - step[a]));
            }
        }
        std::array::from_fn(|a| g[a] / (2.0 * self.sizes[a]))
    }

    /// One axis's part of a trilinear sample at coordinate `c` (as [`Image::sample_by`] computes
    /// it).
    #[inline(always)]
    fn axis(&self, a: usize, c: f64) -> Axis {
        let r = c.round_ties_even();
        let ext = self.dims[a];
        let out = !(r >= 0.0 && r < ext as f64);
        let mut c = c;
        if c >= ext as f64 {
            c = (ext - 1) as f64;
        }
        if c < 0.0 {
            c = 0.0;
        }
        let m = (c.trunc() as usize).min(ext - 1);
        Axis {
            out,
            m,
            q: (m + 1).min(ext - 1),
            f: c - m as f64,
        }
    }

    /// The trilinear sample from its three axes' parts (outside: 0), the same sum as
    /// [`Image::sample_by`].
    #[inline(always)]
    fn sample_axes(
        &self,
        [ax, ay, az]: [&Axis; 3],
        step: [usize; 3],
        at: impl Fn(usize) -> f64,
    ) -> f64 {
        if ax.out || ay.out || az.out {
            return 0.0;
        }
        let ix = |x: usize, y: usize, z: usize| at(x * step[0] + y * step[1] + z * step[2]);
        let (fx, fy, fz) = (ax.f, ay.f, az.f);
        let (gx, gy, gz) = (1.0 - fx, 1.0 - fy, 1.0 - fz);
        let (m, q) = ([ax.m, ay.m, az.m], [ax.q, ay.q, az.q]);
        gx * gy * gz * ix(m[0], m[1], m[2])
            + gx * gy * fz * ix(m[0], m[1], q[2])
            + gx * fy * gz * ix(m[0], q[1], m[2])
            + gx * fy * fz * ix(m[0], q[1], q[2])
            + fx * gy * gz * ix(q[0], m[1], m[2])
            + fx * gy * fz * ix(q[0], m[1], q[2])
            + fx * fy * gz * ix(q[0], q[1], m[2])
            + fx * fy * fz * ix(q[0], q[1], q[2])
    }

    /// [`Image::gradient_by`] with each axis's part computed once for the six samples (FREE: the
    /// same numbers; relay 37).
    #[inline(always)]
    fn gradient_shared(
        &self,
        p: [f64; 3],
        step: [usize; 3],
        at: impl Fn(usize) -> f64 + Copy,
    ) -> [f64; 3] {
        let centre = [self.axis(0, p[0]), self.axis(1, p[1]), self.axis(2, p[2])];
        let mut g = [0.0f64; 3];
        for a in 0..3 {
            let ext = (self.dims[a] - 1) as f64;
            let side = |c: f64| {
                if c >= 0.0 && c <= ext {
                    self.axis(a, c)
                } else {
                    centre[a]
                }
            };
            let (plus, minus) = (side(p[a] + 1.0), side(p[a] - 1.0));
            let with = |s: &Axis| {
                let mut v = [&centre[0], &centre[1], &centre[2]];
                v[a] = s;
                self.sample_axes(v, step, at)
            };
            g[a] = (with(&plus) - with(&minus)) / (2.0 * self.sizes[a]);
        }
        g
    }

    #[cfg(test)]
    fn gradient_plain(&self, p: [f64; 3]) -> [f64; 3] {
        let [bytes, data] = self.steps();
        match &self.bytes {
            Some(b) => self.gradient_by(p, bytes, |i| f64::from(b[i])),
            None => self.gradient_by(p, data, |i| f64::from(self.data[i])),
        }
    }

    #[inline(always)]
    #[cfg(test)]
    fn gradient_by(
        &self,
        p: [f64; 3],
        step: [usize; 3],
        at: impl Fn(usize) -> f64 + Copy,
    ) -> [f64; 3] {
        let mut g = [0.0f64; 3];
        for a in 0..3 {
            let ext = (self.dims[a] - 1) as f64;
            let mut pp = p;
            pp[a] = p[a] + 1.0;
            let plus = if pp[a] >= 0.0 && pp[a] <= ext {
                self.sample_by(pp, step, at)
            } else {
                self.sample_by(p, step, at)
            };
            pp[a] = p[a] - 1.0;
            let minus = if pp[a] >= 0.0 && pp[a] <= ext {
                self.sample_by(pp, step, at)
            } else {
                self.sample_by(p, step, at)
            };
            g[a] = (plus - minus) / (2.0 * self.sizes[a]);
        }
        g
    }
}

/// One axis's part of a trilinear sample: outside, the lower and upper voxels, the fraction.
#[derive(Clone, Copy)]
struct Axis {
    out: bool,
    m: usize,
    q: usize,
    f: f64,
}

/// The Gaussian kernel of `specs/freesurfer-filter.md` §9 for `sigma` (no length limit).
pub fn gaussian_kernel(sigma: f64) -> Vec<f32> {
    gaussian_kernel_max(sigma, 0)
}

/// The Gaussian kernel of `specs/freesurfer-filter.md` §9 for `sigma`, at most `max_len` taps
/// when `max_len` is above 0 (which may make it even; `half` taken after that limit).
pub fn gaussian_kernel_max(sigma: f64, max_len: i64) -> Vec<f32> {
    let s = sigma as f32;
    let mut len = (8.0f32 * s).round() as i64 + 1;
    if len % 2 == 0 {
        len += 1;
    }
    if max_len > 0 && max_len < len {
        len = max_len;
    }
    let half = len / 2;
    let len = len.max(1) as usize;
    if len == 1 {
        return vec![1.0];
    }
    let c = 1.0f32 / (16.0f32 * (std::f64::consts::E * std::f64::consts::E) as f32);
    let mut k = vec![0.0f32; len];
    for (x, w) in k.iter_mut().enumerate() {
        let f = (x as i64 - half) as f32;
        let a = f.abs();
        *w = if a <= 2.0 * s {
            let q = (-f * f) / (s * 2.0 * s);
            larmorx_core::math::exp(q as f64) as f32
        } else if a <= 4.0 * s {
            c * larmorx_core::math::pow(4.0 - a as f64 / s as f64, 4.0) as f32
        } else {
            0.0
        };
    }
    let sum: f32 = k.iter().sum();
    for w in k.iter_mut() {
        *w /= sum;
    }
    k
}

/// Convolves `data` (extents `dims`, x fastest) with `k` along `axis` (0 x, 1 y, 2 z), the
/// nearest voxel taken past the ends: each line copied once into a buffer padded with its end
/// voxels, then a plain sum per output voxel (taps in order).
pub fn convolve_axis(data: &[f32], dims: [usize; 3], k: &[f32], axis: usize) -> Vec<f32> {
    let mut out = Vec::new();
    convolve_axis_into(data, dims, k, axis, &mut out);
    out
}

/// [`convolve_axis`] into `out` (resized; its memory kept between calls).
///
/// Each output keeps its own sum over the taps in order (from 0.0), as one at a time, so the bits
/// are those of the plain form ([`convolve_axis_rows`], in the tests). FREE (relays 37 and 38): a block
/// of neighbouring outputs carries its sums in registers over all the taps, in the copy compiled for
/// the processor's vectors, and along the two slower axes a block's inputs are first copied side by
/// side (the lines of a column of voxels are a power of two apart in memory and would push each other
/// out of the caches).
pub fn convolve_axis_into(
    data: &[f32],
    dims: [usize; 3],
    k: &[f32],
    axis: usize,
    out: &mut Vec<f32>,
) {
    let [w, h, d] = dims;
    let plane = w * h;
    out.resize(data.len(), 0.0);
    if data.is_empty() {
        return;
    }
    match axis {
        0 => out
            .par_chunks_mut(w)
            .enumerate()
            .with_min_len(32)
            .for_each_init(Vec::new, |buf, (line, out)| {
                let row = &data[line * w..(line + 1) * w];
                wide::run(RowTaps { row, k, out, buf });
            }),
        1 => out
            .par_chunks_mut(plane)
            .enumerate()
            .for_each_init(Vec::new, |buf, (z, out)| {
                wide::run(ColumnTaps {
                    src: &data[z * plane..(z + 1) * plane],
                    stride: w,
                    lines: h,
                    w,
                    k,
                    out,
                    buf,
                });
            }),
        _ => {
            let mut swapped = Vec::new();
            convolve_slowest_swapped(data, dims, k, &mut swapped);
            out.par_chunks_mut(plane).enumerate().for_each(|(z, out)| {
                for (y, row) in out.chunks_mut(w).enumerate() {
                    let at = (y * d + z) * w;
                    row.copy_from_slice(&swapped[at..at + w]);
                }
            });
        }
    }
}

/// The convolution along the slowest axis of `data` (extents `[w, h, d]`) into `out` with the two
/// slower axes exchanged (extents `[w, d, h]`): twice in a row, it convolves along the slowest axis,
/// then along the middle one, and gives the values back in their order.
pub fn convolve_slowest_swapped(
    data: &[f32],
    [w, h, d]: [usize; 3],
    k: &[f32],
    out: &mut Vec<f32>,
) {
    out.resize(data.len(), 0.0);
    if data.is_empty() {
        return;
    }
    out.par_chunks_mut(w * d)
        .enumerate()
        .for_each_init(Vec::new, |buf, (y, out)| {
            wide::run(ColumnTaps {
                src: &data[y * w..],
                stride: w * h,
                lines: d,
                w,
                k,
                out,
                buf,
            });
        });
}

/// `N` neighbouring outputs' sums over the taps `k`, in order from 0.0: tap `q`'s inputs start at
/// `src[q * step]`.
#[inline(always)]
fn taps<const N: usize>(src: &[f32], step: usize, k: &[f32]) -> [f32; N] {
    let mut acc = [0.0f32; N];
    for (q, &kw) in k.iter().enumerate() {
        let s: &[f32; N] = src[q * step..q * step + N].try_into().expect("N lanes");
        for v in 0..N {
            acc[v] += s[v] * kw;
        }
    }
    acc
}

/// A row's convolution along itself, its ends repeated.
struct RowTaps<'a> {
    row: &'a [f32],
    k: &'a [f32],
    out: &'a mut [f32],
    buf: &'a mut Vec<f32>,
}

impl Kernel for RowTaps<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        // four vectors of sums at a time
        match BYTES {
            64 => self.blocks::<64>(),
            32 => self.blocks::<32>(),
            _ => self.blocks::<16>(),
        }
    }
}

impl RowTaps<'_> {
    #[inline(always)]
    fn blocks<const N: usize>(self) {
        let RowTaps { row, k, out, buf } = self;
        let n = row.len();
        let half = k.len() / 2;
        buf.clear();
        buf.resize(half, row[0]);
        buf.extend_from_slice(row);
        buf.resize(n + k.len(), row[n - 1]);
        let mut x = 0;
        while x + N <= n {
            out[x..x + N].copy_from_slice(&taps::<N>(&buf[x..], 1, k));
            x += N;
        }
        while x < n {
            [out[x]] = taps::<1>(&buf[x..], 1, k);
            x += 1;
        }
    }
}

/// The convolution of `w` columns of `lines` voxels, their ends repeated: voxel `j` of column `x`
/// is `src[j * stride + x]`, its output `out[j * w + x]`.
struct ColumnTaps<'a> {
    src: &'a [f32],
    stride: usize,
    lines: usize,
    w: usize,
    k: &'a [f32],
    out: &'a mut [f32],
    buf: &'a mut Vec<f32>,
}

impl Kernel for ColumnTaps<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        // two vectors of columns, two outputs of each at a time
        let done = match BYTES {
            64 => self.blocks::<32, 64>(0),
            32 => self.blocks::<16, 32>(0),
            _ => self.blocks::<8, 16>(0),
        };
        self.blocks::<1, 2>(done);
    }
}

impl ColumnTaps<'_> {
    /// Blocks of `N` columns from column `x` while they fit (`M` is `2 N`): the first column left.
    #[inline(always)]
    fn blocks<const N: usize, const M: usize>(&mut self, mut x: usize) -> usize {
        let (n, k) = (self.lines, self.k);
        let half = k.len() / 2;
        self.buf.resize((n + k.len()) * N, 0.0);
        while x + N <= self.w {
            // the block's lines side by side, the first and last ones repeated
            for (j, line) in self.buf.as_chunks_mut::<N>().0.iter_mut().enumerate() {
                let at = j.saturating_sub(half).min(n - 1) * self.stride + x;
                line.copy_from_slice(&self.src[at..at + N]);
            }
            let mut put = |j: usize, v: &[f32]| {
                self.out[j * self.w + x..j * self.w + x + N].copy_from_slice(v);
            };
            let mut j = 0;
            while j + 2 <= n {
                let two = taps::<M>(&self.buf[j * N..], N, k);
                put(j, &two[..N]);
                put(j + 1, &two[N..]);
                j += 2;
            }
            if j < n {
                put(j, &taps::<N>(&self.buf[j * N..], N, k));
            }
            x += N;
        }
        x
    }
}

/// The convolution as relay 35 wrote it (rows of outputs advanced one tap at a time): the
/// reference of the tests.
#[cfg(test)]
fn convolve_axis_rows(data: &[f32], dims: [usize; 3], k: &[f32], axis: usize) -> Vec<f32> {
    let [w, h, d] = dims;
    let half = (k.len() / 2) as i64;
    let plane = w * h;
    let mut out = vec![0.0f32; data.len()];
    let axpy = |o: &mut [f32], v: &[f32], kw: f32| {
        for (oi, &vi) in o.iter_mut().zip(v) {
            *oi += vi * kw;
        }
    };
    match axis {
        0 => out.chunks_mut(w).enumerate().for_each(|(line, o)| {
            let src = &data[line * w..(line + 1) * w];
            let buf: Vec<f32> = (0..w + 2 * half as usize)
                .map(|j| src[(j as i64 - half).clamp(0, w as i64 - 1) as usize])
                .collect();
            for (q, &kw) in k.iter().enumerate() {
                axpy(o, &buf[q..q + w], kw);
            }
        }),
        1 => out.chunks_mut(plane).enumerate().for_each(|(z, op)| {
            let ip = &data[z * plane..(z + 1) * plane];
            for (y, orow) in op.chunks_mut(w).enumerate() {
                for (q, &kw) in k.iter().enumerate() {
                    let yy = (y as i64 + q as i64 - half).clamp(0, h as i64 - 1) as usize;
                    axpy(orow, &ip[yy * w..(yy + 1) * w], kw);
                }
            }
        }),
        _ => out.chunks_mut(plane).enumerate().for_each(|(z, op)| {
            for (q, &kw) in k.iter().enumerate() {
                let zz = (z as i64 + q as i64 - half).clamp(0, d as i64 - 1) as usize;
                axpy(op, &data[zz * plane..(zz + 1) * plane], kw);
            }
        }),
    }
    out
}

/// One pass's sums stored in the volume's type `kind` (spec §4.5 step 3, §4.11's `-B`): integer
/// types take `nint` of the sum (halves away from zero) in the type's range, floats stay as they
/// are.
pub fn store_in_type(v: &mut [f32], kind: i32) {
    use crate::mgh::kind;
    let nint = |t: f32| (t as f64).round() as i64;
    match kind {
        kind::UCHAR => v
            .par_iter_mut()
            .with_min_len(4096)
            .for_each(|t| *t = f32::from(nint(*t) as u8)),
        kind::SHORT => v
            .par_iter_mut()
            .with_min_len(4096)
            .for_each(|t| *t = f32::from(nint(*t) as i16)),
        kind::USHRT => v
            .par_iter_mut()
            .with_min_len(4096)
            .for_each(|t| *t = f32::from(nint(*t) as u16)),
        kind::INT => v
            .par_iter_mut()
            .with_min_len(4096)
            .for_each(|t| *t = nint(*t) as i32 as f32),
        _ => {}
    }
}

/// The image blurred with a Gaussian of `sigma` voxels (x, then y, then z), each pass stored in
/// the input's type `kind` (spec §4.5 step 3, relay 34: recon-all's byte input gives a byte
/// volume, rounded after each pass; a float input stays in single precision).
pub fn blur(img: &Image, sigma: f64, kind: i32) -> Image {
    let k = gaussian_kernel(sigma);
    let mut a = convolve_axis(&img.data, img.dims, &k, 0);
    store_in_type(&mut a, kind);
    let mut b = convolve_axis(&a, img.dims, &k, 1);
    store_in_type(&mut b, kind);
    let mut c = convolve_axis(&b, img.dims, &k, 2);
    store_in_type(&mut c, kind);
    Image::new(img.dims, img.sizes, c)
}

/// `-B`'s blur (spec §4.11): every frame of `data` (extents `dims`, `frames` frames) convolved
/// with `specs/freesurfer-filter.md` §9's kernel of `sigma` voxels and at most 100 taps along x,
/// then y, then z, each pass stored in the volume's type `kind` (integer types: `nint` of the sum
/// in the type's low bits). `|sigma|` below `FLT_EPSILON`: unchanged.
pub fn blur_in_type(data: &mut [f32], dims: [usize; 3], frames: usize, sigma: f64, kind: i32) {
    if (sigma.abs()) < f32::EPSILON as f64 {
        return;
    }
    let k = gaussian_kernel_max(sigma, 100);
    let n = dims[0] * dims[1] * dims[2];
    for f in 0..frames {
        let frame = &mut data[f * n..(f + 1) * n];
        let mut cur = frame.to_vec();
        for axis in 0..3 {
            if dims[axis] > 1 {
                cur = convolve_axis(&cur, dims, &k, axis);
                store_in_type(&mut cur, kind);
            }
        }
        frame.copy_from_slice(&cur);
    }
}

#[cfg(test)]
mod tests {
    /// The gradient's two forms (away from the faces, near them) give the plain form's values (six
    /// samples), at 20,000 points, on and beside the faces and past them.
    #[test]
    fn gradient_forms_agree() {
        let dims = [9usize, 7, 6];
        let n = dims[0] * dims[1] * dims[2];
        let mut s = 4242u64;
        let mut next = || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64
        };
        let floats: Vec<f32> = (0..n).map(|i| (i % 13) as f32 * 0.37 - 1.0).collect();
        let bytes: Vec<f32> = (0..n).map(|i| ((i * 7) % 256) as f32).collect();
        for data in [floats, bytes] {
            let img = super::Image::new(dims, [1.0, 1.5, 0.75], data);
            let mut pts: Vec<[f64; 3]> = Vec::new();
            for _ in 0..20000 {
                pts.push([next() * 12.0 - 1.5, next() * 10.0 - 1.5, next() * 9.0 - 1.5]);
            }
            let edges = [
                -1.0, -0.5, -0.0, 0.0, 0.5, 1.0, 4.5, 5.0, 5.5, 6.0, 6.5, 7.0, 8.0, 8.5,
            ];
            for &a in &edges {
                for &b in &edges {
                    for &c in &edges {
                        pts.push([a, b, c]);
                    }
                }
            }
            pts.push([f64::NAN, 1.0, 1.0]);
            pts.push([1.0, f64::INFINITY, 1.0]);
            for p in pts {
                let (x, y) = (img.gradient(p), img.gradient_plain(p));
                assert!(
                    (0..3).all(|a| (x[a] - y[a]).abs() < 1e-11),
                    "{p:?}: {x:?} {y:?}"
                );
                // the voxels in the other order, whether they are bytes or not
                let [bytes, plain] = img.steps();
                let q = p.map(|c| c.round_ties_even());
                if !img.outside(p) {
                    let i = |s: [usize; 3]| (0..3).map(|a| q[a] as usize * s[a]).sum::<usize>();
                    if let Some(b) = &img.bytes {
                        assert_eq!(f32::from(b[i(bytes)]), img.data[i(plain)]);
                    }
                }
            }
        }
    }

    #[test]
    fn register_blocks_same_bits() {
        // sizes below, at and past a block of lanes, kernels shorter and longer than the axes
        for dims in [[70usize, 61, 13], [32, 5, 40], [3, 33, 2], [1, 1, 7]] {
            let n = dims[0] * dims[1] * dims[2];
            let mut s = 987654321u64;
            let data: Vec<f32> = (0..n)
                .map(|_| {
                    s = s
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    ((s >> 40) as f32) / 16777216.0 - 0.5
                })
                .collect();
            for klen in [1usize, 2, 9, 31, 103] {
                let k: Vec<f32> = (0..klen).map(|q| 1.0 / (1.0 + q as f32 * 0.37)).collect();
                for axis in 0..3 {
                    let want = super::convolve_axis_rows(&data, dims, &k, axis);
                    let got = super::convolve_axis(&data, dims, &k, axis);
                    assert!(
                        got.iter()
                            .zip(&want)
                            .all(|(a, b)| a.to_bits() == b.to_bits()),
                        "{dims:?}, {klen} taps, axis {axis}"
                    );
                }
            }
        }
    }

    /// The register blocks' speed against the rows' (a diagnostic, relay 37: both forms in turns
    /// in one process, so that both see the same load; `cargo test --release -p larmorx-fs-atlas
    /// -- --ignored --nocapture convolution_speed`).
    #[test]
    #[ignore]
    fn convolution_speed() {
        let dims = [128usize, 128, 128];
        let n = dims[0] * dims[1] * dims[2];
        let data: Vec<f32> = (0..n).map(|i| (i % 251) as f32 * 0.01).collect();
        for sigma in [12.77f64, 6.38, 3.19] {
            let k = super::gaussian_kernel(sigma);
            for axis in 0..3 {
                let (mut a, mut b) = (Vec::new(), Vec::new());
                for _ in 0..5 {
                    let t = std::time::Instant::now();
                    std::hint::black_box(super::convolve_axis_rows(&data, dims, &k, axis));
                    a.push(t.elapsed().as_secs_f64() * 1e3);
                    let t = std::time::Instant::now();
                    std::hint::black_box(super::convolve_axis(&data, dims, &k, axis));
                    b.push(t.elapsed().as_secs_f64() * 1e3);
                }
                a.sort_by(f64::total_cmp);
                b.sort_by(f64::total_cmp);
                eprintln!(
                    "speed {} taps axis {axis}: rows {:.2} ms, blocks {:.2} ms",
                    k.len(),
                    a[2],
                    b[2]
                );
            }
        }
    }

    /// The slowest axis's convolution: each output adds its taps in order from 0.0 (relay 36; a
    /// blocked version, eight output planes reading each input plane once, gave the same bits and
    /// no measurable gain): odd sizes and kernels longer than the axis (clamped ends).
    #[test]
    fn blocked_slow_axis_same_bits() {
        let dims = [70usize, 61, 13];
        let n = dims[0] * dims[1] * dims[2];
        // seeded values, plain arithmetic (a linear congruential sequence)
        let mut s = 12345u64;
        let data: Vec<f32> = (0..n)
            .map(|_| {
                s = s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((s >> 40) as f32) / 16777216.0 - 0.5
            })
            .collect();
        let plane = dims[0] * dims[1];
        for klen in [1usize, 9, 31] {
            let k: Vec<f32> = (0..klen).map(|q| 1.0 / (1.0 + q as f32 * 0.37)).collect();
            let half = (klen / 2) as i64;
            let mut want = vec![0.0f32; n];
            for z in 0..dims[2] {
                for (q, &kw) in k.iter().enumerate() {
                    let zz = (z as i64 + q as i64 - half).clamp(0, dims[2] as i64 - 1) as usize;
                    for i in 0..plane {
                        want[z * plane + i] += data[zz * plane + i] * kw;
                    }
                }
            }
            let mut got = Vec::new();
            super::convolve_axis_into(&data, dims, &k, 2, &mut got);
            assert!(
                got.iter()
                    .zip(&want)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "kernel of {klen} taps"
            );
        }
    }
}
