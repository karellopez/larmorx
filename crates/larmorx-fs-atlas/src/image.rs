// SPDX-License-Identifier: Apache-2.0
//! The input image as the registration samples it: trilinear samples (spec §4.4,
//! `specs/freesurfer-volume.md` §18), the blurred image's gradient (§4.7 step 2,
//! `specs/freesurfer-volume.md` §28's six-sample gradient) and the Gaussian blur
//! (`specs/freesurfer-filter.md` §9's kernel), all on `f32` voxels.

use rayon::prelude::*;

/// One frame of a volume (x fastest, then y, then z).
#[derive(Clone, Debug)]
pub struct Image {
    pub dims: [usize; 3],
    /// The voxel sizes (x, y, z).
    pub sizes: [f64; 3],
    pub data: Vec<f32>,
}

impl Image {
    #[inline]
    fn at(&self, x: usize, y: usize, z: usize) -> f64 {
        self.data[x + self.dims[0] * (y + self.dims[1] * z)] as f64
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

    /// The trilinear sample at `p` (outside: 0).
    #[inline]
    pub fn sample(&self, p: [f64; 3]) -> f64 {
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
        let (fx, fy, fz) = (f[0], f[1], f[2]);
        let (gx, gy, gz) = (1.0 - fx, 1.0 - fy, 1.0 - fz);
        gx * gy * gz * self.at(m[0], m[1], m[2])
            + gx * gy * fz * self.at(m[0], m[1], q[2])
            + gx * fy * gz * self.at(m[0], q[1], m[2])
            + gx * fy * fz * self.at(m[0], q[1], q[2])
            + fx * gy * gz * self.at(q[0], m[1], m[2])
            + fx * gy * fz * self.at(q[0], m[1], q[2])
            + fx * fy * gz * self.at(q[0], q[1], m[2])
            + fx * fy * fz * self.at(q[0], q[1], q[2])
    }

    /// The gradient at `p`: six trilinear samples at `p +- 1` per axis (at `p` itself where the
    /// neighbour is not inside `[0, extent - 1]`), `(plus - minus) / (2 size)`.
    #[inline]
    pub fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        let mut g = [0.0f64; 3];
        for a in 0..3 {
            let ext = (self.dims[a] - 1) as f64;
            let mut pp = p;
            pp[a] = p[a] + 1.0;
            let plus = if pp[a] >= 0.0 && pp[a] <= ext {
                self.sample(pp)
            } else {
                self.sample(p)
            };
            pp[a] = p[a] - 1.0;
            let minus = if pp[a] >= 0.0 && pp[a] <= ext {
                self.sample(pp)
            } else {
                self.sample(p)
            };
            g[a] = (plus - minus) / (2.0 * self.sizes[a]);
        }
        g
    }
}

/// The Gaussian kernel of `specs/freesurfer-filter.md` §9 for `sigma` (no length limit).
pub fn gaussian_kernel(sigma: f64) -> Vec<f32> {
    let s = sigma as f32;
    let mut len = (8.0f32 * s).round() as i64 + 1;
    if len % 2 == 0 {
        len += 1;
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
    let [w, h, d] = dims;
    let half = k.len() / 2;
    let ext = dims[axis];
    let stride = [1usize, w, w * h][axis];
    // the lines: their first voxel's index
    let others: Vec<usize> = match axis {
        0 => (0..h * d).map(|yz| yz * w).collect(),
        1 => (0..w * d).map(|i| (i % w) + w * h * (i / w)).collect(),
        _ => (0..w * h).collect(),
    };
    let lines: Vec<Vec<f32>> = others
        .par_iter()
        .with_min_len(64)
        .map(|&start| {
            let mut buf = vec![0.0f32; ext + 2 * half];
            for (j, b) in buf.iter_mut().enumerate() {
                let o = (j as i64 - half as i64).clamp(0, ext as i64 - 1) as usize;
                *b = data[start + o * stride];
            }
            (0..ext)
                .map(|i| {
                    let mut t = 0.0f32;
                    for (q, &kw) in buf[i..i + k.len()].iter().zip(k) {
                        t += q * kw;
                    }
                    t
                })
                .collect()
        })
        .collect();
    let mut out = vec![0.0f32; data.len()];
    for (line, &start) in lines.iter().zip(&others) {
        for (i, &v) in line.iter().enumerate() {
            out[start + i * stride] = v;
        }
    }
    out
}

/// The image blurred with a Gaussian of `sigma` voxels (x, then y, then z).
pub fn blur(img: &Image, sigma: f64) -> Image {
    let k = gaussian_kernel(sigma);
    let a = convolve_axis(&img.data, img.dims, &k, 0);
    let b = convolve_axis(&a, img.dims, &k, 1);
    let c = convolve_axis(&b, img.dims, &k, 2);
    Image {
        dims: img.dims,
        sizes: img.sizes,
        data: c,
    }
}
