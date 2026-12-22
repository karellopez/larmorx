// SPDX-License-Identifier: Apache-2.0
//! The blur of the head's image (spec §4.3): the 3-D Gaussian whose transfer function is 1/2 at
//! `f_half` = 1.1 cycles/cm, `H(f) = exp(-ln 2 (f / f_half)²)`, i.e. a standard deviation of
//! `sqrt(ln 2 / 2) / (π f_half)` = 1.7036 mm.
//!
//! FreeSurfer multiplies the image's Fourier transform; here three passes of a direct symmetric
//! kernel, over the box of the image's nonzero voxels grown by the kernel's radius (outside it the
//! result is 0). The kernel stops where its weight falls below 1e-6 of its middle, so the two agree
//! to single precision away from the grid's faces; outside the grid the image is taken as 0 (FREE).

use larmorx_core::math;
use rayon::prelude::*;

/// The half frequency of the registration's blur (`gauss_4dfp talsrcimg 1.1`), in cycles/cm.
pub const F_HALF_PER_CM: f64 = 1.1;

/// The Gaussian's standard deviation (mm) for a half frequency in cycles/cm.
pub fn sigma_mm(f_half_per_cm: f64) -> f64 {
    10.0 * (std::f64::consts::LN_2 / 2.0).sqrt() / (std::f64::consts::PI * f_half_per_cm)
}

/// One side of the symmetric kernel for a standard deviation in voxels: `k[0]` the middle, summing
/// to 1 over both sides.
fn kernel(sigma: f64) -> Vec<f32> {
    // exp(-r² / 2 sigma²) = 1e-6 at r = 5.26 sigma
    let radius = (5.26 * sigma).ceil().max(1.0) as usize;
    let k: Vec<f64> = (0..=radius)
        .map(|r| math::exp(-((r * r) as f64) / (2.0 * sigma * sigma)))
        .collect();
    let sum = k[0] + 2.0 * k[1..].iter().sum::<f64>();
    k.iter().map(|v| (v / sum) as f32).collect()
}

/// `out[i] += w (a[i] + b[i])`.
#[inline]
fn add_pair(out: &mut [f32], a: &[f32], b: &[f32], w: f32) {
    for ((o, &p), &q) in out.iter_mut().zip(a).zip(b) {
        *o += w * (p + q);
    }
}

/// `out[i] += w a[i]`.
#[inline]
fn add_one(out: &mut [f32], a: &[f32], w: f32) {
    for (o, &p) in out.iter_mut().zip(a) {
        *o += w * p;
    }
}

/// The sum, into `out`, of the lines `line(c - r)` and `line(c + r)` weighted by the kernel, those
/// outside `0..n` left out (zeros).
#[inline]
fn weigh<'a>(
    out: &mut [f32],
    k: &[f32],
    c: usize,
    lines: std::ops::RangeInclusive<usize>,
    line: impl Fn(usize) -> &'a [f32],
) {
    out.fill(0.0);
    if lines.contains(&c) {
        add_one(out, line(c), k[0]);
    }
    for (r, &w) in k.iter().enumerate().skip(1) {
        let (lo, hi) = (c.checked_sub(r).filter(|l| lines.contains(l)), c + r);
        match (lo, lines.contains(&hi)) {
            (Some(lo), true) => add_pair(out, line(lo), line(hi), w),
            (Some(lo), false) => add_one(out, line(lo), w),
            (None, true) => add_one(out, line(hi), w),
            (None, false) => {}
        }
    }
}

/// The box of the nonzero voxels: per axis the first and last index, or `None` for an image of
/// zeros.
fn nonzero_box(data: &[f32], dims: [usize; 3]) -> Option<[(usize, usize); 3]> {
    let [nx, ny, _] = dims;
    let slices: Vec<Option<[usize; 4]>> = data
        .par_chunks(nx * ny)
        .map(|s| {
            let mut b: Option<[usize; 4]> = None;
            for (y, row) in s.chunks(nx).enumerate() {
                if let Some(first) = row.iter().position(|&v| v != 0.0) {
                    let last = row.iter().rposition(|&v| v != 0.0).unwrap_or(first);
                    let e = b.get_or_insert([first, last, y, y]);
                    *e = [e[0].min(first), e[1].max(last), e[2], y];
                }
            }
            b
        })
        .collect();
    let mut out: Option<[(usize, usize); 3]> = None;
    for (z, s) in slices.iter().enumerate() {
        if let Some([x0, x1, y0, y1]) = *s {
            let e = out.get_or_insert([(x0, x1), (y0, y1), (z, z)]);
            *e = [
                (e[0].0.min(x0), e[0].1.max(x1)),
                (e[1].0.min(y0), e[1].1.max(y1)),
                (e[2].0, z),
            ];
        }
    }
    out
}

/// The image (first index fastest, `dims` voxels of `mm` mm) blurred by the Gaussian of
/// `f_half_per_cm`. The input's memory is reused for the first two passes.
pub fn blur(mut data: Vec<f32>, dims: [usize; 3], mm: [f64; 3], f_half_per_cm: f64) -> Vec<f32> {
    let [nx, ny, nz] = dims;
    let Some(b) = nonzero_box(&data, dims) else {
        return data;
    };
    let k: Vec<Vec<f32>> = mm
        .iter()
        .map(|d| kernel(sigma_mm(f_half_per_cm) / d))
        .collect();
    // the box grown by the kernel's radius, inside the grid
    let grown = |a: usize| {
        let r = k[a].len() - 1;
        (b[a].0.saturating_sub(r), (b[a].1 + r).min(dims[a] - 1))
    };
    let (gx, gy, gz) = (grown(0), grown(1), grown(2));
    let width = gx.1 - gx.0 + 1;
    data.par_chunks_mut(nx * ny)
        .enumerate()
        .filter(|(z, _)| (b[2].0..=b[2].1).contains(z))
        .for_each_init(
            || (vec![0.0f32; nx + 2 * k[0].len()], vec![0.0f32; nx * ny]),
            |(line, copy), (_, s)| {
                // along x: each row, zeros on both sides
                let r = k[0].len() - 1;
                for y in b[1].0..=b[1].1 {
                    let row = &mut s[y * nx..(y + 1) * nx];
                    line[r..r + nx].copy_from_slice(row);
                    let out = &mut row[gx.0..=gx.1];
                    out.fill(0.0);
                    add_one(out, &line[r + gx.0..], k[0][0]);
                    for (t, &w) in k[0].iter().enumerate().skip(1) {
                        add_pair(out, &line[r + gx.0 - t..], &line[r + gx.0 + t..], w);
                    }
                }
                // along y: whole rows
                copy[b[1].0 * nx..(b[1].1 + 1) * nx]
                    .copy_from_slice(&s[b[1].0 * nx..(b[1].1 + 1) * nx]);
                for y in gy.0..=gy.1 {
                    weigh(
                        &mut s[y * nx + gx.0..=y * nx + gx.1],
                        &k[1],
                        y,
                        b[1].0..=b[1].1,
                        |l| &copy[l * nx + gx.0..l * nx + gx.0 + width],
                    );
                }
            },
        );
    // along z: whole rows of the slices
    let mut out = vec![0.0f32; nx * ny * nz];
    out.par_chunks_mut(nx * ny)
        .enumerate()
        .filter(|(z, _)| (gz.0..=gz.1).contains(z))
        .for_each(|(z, s)| {
            for y in gy.0..=gy.1 {
                weigh(
                    &mut s[y * nx + gx.0..=y * nx + gx.1],
                    &k[2],
                    z,
                    b[2].0..=b[2].1,
                    |l| {
                        let o = (l * ny + y) * nx + gx.0;
                        &data[o..o + width]
                    },
                );
            }
        });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_half_frequency() {
        // the usage text of gauss_4dfp: FWHM x f_half = 2 ln2 / pi
        let fwhm = 2.0 * (2.0 * std::f64::consts::LN_2).sqrt() * sigma_mm(1.1);
        assert!((fwhm * 0.11 - 0.4412712).abs() < 1e-6);
    }

    #[test]
    fn an_impulse_gives_the_kernel() {
        let dims = [40, 34, 38];
        let mut d = vec![0.0f32; 40 * 34 * 38];
        let at = |x: usize, y: usize, z: usize| (z * 34 + y) * 40 + x;
        d[at(20, 3, 30)] = 1000.0;
        let g = blur(d, dims, [1.0, 1.0, 2.0], F_HALF_PER_CM);
        let (kx, kz) = (kernel(sigma_mm(1.1)), kernel(sigma_mm(1.1) / 2.0));
        for (x, y, z, w) in [
            (20, 3, 30, kx[0] * kx[0] * kz[0]),
            (23, 1, 29, kx[3] * kx[2] * kz[1]),
            (11, 3, 30, kx[9] * kx[0] * kz[0]),
        ] {
            assert!((g[at(x, y, z)] - 1000.0 * w).abs() < 1e-4, "{x} {y} {z}");
        }
        assert_eq!(g[at(10, 3, 30)], 0.0);
        // inside the grid's faces the sum is kept but for what leaves the grid (y = 3)
        let zero = blur(vec![0.0; 8], [2, 2, 2], [1.0; 3], F_HALF_PER_CM);
        assert_eq!(zero, [0.0; 8]);
    }

    #[test]
    fn a_constant_stays_away_from_the_faces() {
        let d = vec![7.0f32; 32 * 32 * 32];
        let g = blur(d, [32; 3], [1.0; 3], F_HALF_PER_CM);
        assert!((g[(16 * 32 + 16) * 32 + 16] - 7.0).abs() < 1e-5);
        assert!(g[0] < 7.0 / 4.0);
    }
}
