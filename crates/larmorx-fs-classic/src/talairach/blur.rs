// SPDX-License-Identifier: Apache-2.0
//! The blur of the head's image (spec §4.3): the 3-D Gaussian whose transfer function is 1/2 at
//! `f_half` = 1.1 cycles/cm, `H(f) = exp(-ln 2 (f / f_half)²)`, i.e. a standard deviation of
//! `sqrt(ln 2 / 2) / (π f_half)` = 1.7036 mm.
//!
//! FreeSurfer multiplies the Fourier transform of the image set in a longer grid ([`Axis`]); here
//! three passes of a direct symmetric kernel, over the box of the image's nonzero voxels grown by
//! the kernel's radius (outside it the result is 0). The kernel is the transfer function's own
//! inverse transform on the longer grid's frequencies (the sampled Gaussian for 1 mm voxels; for
//! large voxels, whose frequencies end where `H` is not yet 0, its rippled form) and stops where
//! its weights stay below 1e-6 of its middle, so the two agree to single precision.

use larmorx_core::math;
use rayon::prelude::*;

/// The half frequency of the registration's blur (`gauss_4dfp talsrcimg 1.1`), in cycles/cm.
pub const F_HALF_PER_CM: f64 = 1.1;

/// The Gaussian's standard deviation (mm) for a half frequency in cycles/cm.
pub fn sigma_mm(f_half_per_cm: f64) -> f64 {
    10.0 * (std::f64::consts::LN_2 / 2.0).sqrt() / (std::f64::consts::PI * f_half_per_cm)
}

/// One axis of the transform: the grid's `n` lines set in a ring of `length`, and what the added
/// lines hold (spec §4.3, observed): zeros along the first two axes; along the third the last
/// plane fading to 0 and the first one rising from 0, each over half of the added planes by
/// `(1 + cos(π m / P)) / 2`, `P` half their number rounded down (an odd one is the last plane,
/// whole).
struct Axis {
    n: usize,
    length: usize,
    /// One side of the symmetric kernel, `kernel[0]` its middle, summing to 1 over both sides.
    kernel: Vec<f32>,
    /// The added lines' share of the plane they go on from (empty: zeros).
    fade: Vec<f32>,
}

/// The ring's length: the next of `{8, 9, 10, 12} · 2^k` at least `margin` lines longer than `n`.
fn ring_length(n: usize, margin: usize) -> usize {
    (0..usize::BITS - 4)
        .flat_map(|k| [8, 9, 10, 12].map(|b| b << k))
        .find(|&l| l >= n + margin)
        .unwrap_or(n + margin)
}

impl Axis {
    /// The axis `a` of `n` voxels of `mm` mm. The margin is `2 round(2 sigma)` voxels along the
    /// first two axes, `2 round(4 sigma)` along the third.
    fn new(a: usize, n: usize, mm: f64, f_half_per_cm: f64) -> Axis {
        let sigma = sigma_mm(f_half_per_cm) / mm;
        let reach = if a == 2 { 4.0 } else { 2.0 };
        let length = ring_length(n, 2 * (reach * sigma).round() as usize);
        // H at the frequencies j / (length mm), both signs together
        let h: Vec<f64> = (0..=length / 2)
            .map(|j| {
                let f = 10.0 * j as f64 / (length as f64 * mm) / f_half_per_cm;
                let twice = if j == 0 || 2 * j == length { 1.0 } else { 2.0 };
                twice * math::exp(-std::f64::consts::LN_2 * f * f)
            })
            .collect();
        let k: Vec<f64> = (0..=length / 2)
            .map(|r| {
                let turn = |j: usize| (j * r % length) as f64 / length as f64;
                h.iter()
                    .enumerate()
                    .map(|(j, h)| h * math::cos(2.0 * std::f64::consts::PI * turn(j)))
                    .sum::<f64>()
                    / length as f64
            })
            .collect();
        let end = k.iter().rposition(|v| v.abs() >= 1e-6 * k[0]).unwrap_or(0);
        let mut kernel: Vec<f32> = k[..=end].iter().map(|&v| v as f32).collect();
        if 2 * end == length {
            // the ring's far side is one line, met from both sides
            kernel[end] /= 2.0;
        }
        let (half, odd) = ((length - n) / 2, (length - n) % 2);
        let share = |m: usize| {
            let turn = std::f64::consts::PI * m as f64 / half as f64;
            (0.5 * (1.0 + math::cos(turn))) as f32
        };
        let fade = if a != 2 {
            Vec::new()
        } else if half == 0 {
            vec![1.0; odd]
        } else {
            (1..=half + odd)
                .map(|m| share(m - odd))
                .chain((1..=half).rev().map(share))
                .collect()
        };
        Axis {
            n,
            length,
            kernel,
            fade,
        }
    }

    fn radius(&self) -> usize {
        self.kernel.len() - 1
    }

    /// The indices `first..=last` grown by the kernel's radius: the whole axis when the kernel
    /// goes round the ring.
    fn grown(&self, (first, last): (usize, usize)) -> (usize, usize) {
        let r = self.radius();
        if self.length - self.n < r {
            return (0, self.n - 1);
        }
        (first.saturating_sub(r), (last + r).min(self.n - 1))
    }

    /// What the ring's line `l` (from minus the radius to the length plus it) holds: a line of the
    /// grid and its share, or nothing.
    fn holds(&self, l: isize) -> Option<(usize, f32)> {
        let l = l.rem_euclid(self.length as isize) as usize;
        if l < self.n {
            return Some((l, 1.0));
        }
        let added = l - self.n;
        let share = *self.fade.get(added)?;
        let last = (self.length - self.n).div_ceil(2);
        Some((if added < last { self.n - 1 } else { 0 }, share))
    }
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

/// The blurred line `c` of the axis into `out`; `line` gives the grid's lines, those outside
/// `lines` being zeros.
#[inline]
fn weigh<'a>(
    out: &mut [f32],
    axis: &Axis,
    c: usize,
    lines: std::ops::RangeInclusive<usize>,
    line: impl Fn(usize) -> &'a [f32],
) {
    out.fill(0.0);
    let k = &axis.kernel;
    if lines.contains(&c) {
        add_one(out, line(c), k[0]);
    }
    let inner = c >= axis.radius() && c + axis.radius() < axis.n;
    // the first and last planes going on beyond the faces: their added lines' weights
    let (mut before, mut after) = (0.0f32, 0.0f32);
    for (r, &w) in k.iter().enumerate().skip(1) {
        let (lo, hi) = (c as isize - r as isize, (c + r) as isize);
        let real = |l: isize| (0..axis.n as isize).contains(&l) && lines.contains(&(l as usize));
        if inner || (lo >= 0 && hi < axis.n as isize) {
            match (real(lo), real(hi)) {
                (true, true) => add_pair(out, line(lo as usize), line(hi as usize), w),
                (true, false) => add_one(out, line(lo as usize), w),
                (false, true) => add_one(out, line(hi as usize), w),
                (false, false) => {}
            }
            continue;
        }
        for l in [lo, hi] {
            match axis.holds(l) {
                Some((g, 1.0)) => {
                    if lines.contains(&g) {
                        add_one(out, line(g), w);
                    }
                }
                Some((0, share)) => before += w * share,
                Some((_, share)) => after += w * share,
                None => {}
            }
        }
    }
    for (g, w) in [(0, before), (axis.n - 1, after)] {
        if w != 0.0 && lines.contains(&g) {
            add_one(out, line(g), w);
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
    let axes = [0, 1, 2].map(|a| Axis::new(a, dims[a], mm[a], f_half_per_cm));
    let [gx, gy, gz] = [0, 1, 2].map(|a| axes[a].grown(b[a]));
    let width = gx.1 - gx.0 + 1;
    data.par_chunks_mut(nx * ny)
        .enumerate()
        .filter(|(z, _)| (b[2].0..=b[2].1).contains(z))
        .for_each_init(
            || {
                (
                    vec![0.0f32; nx + 2 * axes[0].radius()],
                    vec![0.0f32; nx * ny],
                )
            },
            |(ring, copy), (_, s)| {
                // along x: each row, the ring's lines on both sides
                let (r, k) = (axes[0].radius(), &axes[0].kernel);
                for y in b[1].0..=b[1].1 {
                    let row = &mut s[y * nx..(y + 1) * nx];
                    ring[r..r + nx].copy_from_slice(row);
                    for d in 1..=r {
                        let at = |l: isize| axes[0].holds(l).map_or(0.0, |(g, w)| row[g] * w);
                        ring[r - d] = at(-(d as isize));
                        ring[r + nx + d - 1] = at((nx + d - 1) as isize);
                    }
                    let out = &mut row[gx.0..=gx.1];
                    out.fill(0.0);
                    add_one(out, &ring[r + gx.0..], k[0]);
                    for (t, &w) in k.iter().enumerate().skip(1) {
                        add_pair(out, &ring[r + gx.0 - t..], &ring[r + gx.0 + t..], w);
                    }
                }
                // along y: whole rows
                let rows = b[1].0 * nx..(b[1].1 + 1) * nx;
                copy[rows.clone()].copy_from_slice(&s[rows]);
                for y in gy.0..=gy.1 {
                    let out = &mut s[y * nx + gx.0..=y * nx + gx.1];
                    weigh(out, &axes[1], y, b[1].0..=b[1].1, |l| {
                        &copy[l * nx + gx.0..l * nx + gx.0 + width]
                    });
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
                let out = &mut s[y * nx + gx.0..=y * nx + gx.1];
                weigh(out, &axes[2], z, b[2].0..=b[2].1, |l| {
                    let o = (l * ny + y) * nx + gx.0;
                    &data[o..o + width]
                });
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
        let kx = Axis::new(0, 40, 1.0, 1.1).kernel;
        let kz = Axis::new(2, 38, 2.0, 1.1).kernel;
        // the sampled Gaussian at 1 mm
        let sigma = sigma_mm(1.1);
        for (r, k) in kx.iter().enumerate() {
            let gauss = (-((r * r) as f64) / (2.0 * sigma * sigma)).exp()
                / (sigma * (2.0 * std::f64::consts::PI).sqrt());
            assert!((f64::from(*k) - gauss).abs() < 3e-7, "{r}: {k} {gauss}");
        }
        for (x, y, z, w) in [
            (20, 3, 30, kx[0] * kx[0] * kz[0]),
            (23, 1, 29, kx[3] * kx[2] * kz[1]),
            (12, 3, 30, kx[8] * kx[0] * kz[0]),
        ] {
            assert!((g[at(x, y, z)] - 1000.0 * w).abs() < 1e-4, "{x} {y} {z}");
        }
        assert_eq!(g[at(10, 3, 30)], 0.0);
        let zero = blur(vec![0.0; 8], [2, 2, 2], [1.0; 3], F_HALF_PER_CM);
        assert_eq!(zero, [0.0; 8]);
    }

    #[test]
    fn the_faces_as_observed() {
        // gauss_4dfp on constant images of 100 (32³ at 1 mm): the faces of the first two axes
        // fade as beside zeros, the third's as beside its own plane fading over 8 planes
        let g = blur(
            vec![100.0f32; 32 * 32 * 32],
            [32; 3],
            [1.0; 3],
            F_HALF_PER_CM,
        );
        let at = |x: usize, y: usize, z: usize| f64::from(g[(z * 32 + y) * 32 + x]);
        for (got, want) in [
            (at(16, 16, 16), 100.0),
            (at(0, 16, 16), 61.7092),
            (at(16, 31, 16), 61.7092),
            (at(16, 16, 0), 94.9875),
            (at(16, 16, 30), 98.1709),
            (at(0, 0, 31), 36.1714),
        ] {
            assert!((got - want).abs() < 2e-3, "{got} instead of {want}");
        }
    }

    #[test]
    fn the_ring_s_lengths_as_observed() {
        for (n, mm, xy, z) in [
            (32, 1.0, 40, 48),
            (256, 1.0, 288, 288),
            (200, 1.0, 256, 256),
            (31, 1.0, 40, 48),
            (128, 2.0, 144, 144),
            (32, 4.0, 36, 36),
            (8, 0.8, 16, 32),
            (8, 1.2, 16, 20),
            (20, 2.0, 24, 32),
            (12, 1.2, 18, 24),
        ] {
            let l = |a| Axis::new(a, n, mm, F_HALF_PER_CM).length;
            assert_eq!([l(0), l(1), l(2)], [xy, xy, z], "{n} {mm}");
        }
    }

    #[test]
    fn an_odd_number_of_added_planes() {
        // 31 planes in a ring of 48: after the last plane it is met once whole, then fades
        // (observed: 1, 0.962, 0.852, ...); before the first plane it fades at once
        let a = Axis::new(2, 31, 1.0, F_HALF_PER_CM);
        let share = |l: isize| a.holds(l).unwrap();
        assert_eq!(share(30), (30, 1.0));
        assert_eq!(share(31), (30, 1.0));
        assert!((share(32).1 - 0.96194).abs() < 1e-5 && share(32).0 == 30);
        assert!((share(-1).1 - 0.96194).abs() < 1e-5 && share(-1).0 == 0);
        assert!((share(-2).1 - 0.85355).abs() < 1e-5);
        assert_eq!((share(39), share(40)), ((30, 0.0), (0, 0.0)));
        assert_eq!(Axis::new(0, 31, 1.0, F_HALF_PER_CM).holds(31), None);
    }

    #[test]
    fn large_voxels_go_round_the_ring() {
        // 4 mm voxels: the kernel is longer than the 4 lines added; the sum of the weights a
        // voxel's value is given stays 1 along the first two axes only when it goes round
        let mut d = vec![0.0f32; 32 * 32 * 32];
        d[(16 * 32 + 16) * 32] = 1.0;
        let g = blur(d, [32; 3], [4.0; 3], F_HALF_PER_CM);
        let a = Axis::new(0, 32, 4.0, F_HALF_PER_CM);
        assert!(a.radius() > a.length - a.n);
        let k = &a.kernel;
        let at = |x: usize| g[(16 * 32 + 16) * 32 + x] / g[(16 * 32 + 16) * 32];
        assert!((at(3) - k[3] / k[0]).abs() < 1e-6);
        assert!(
            (at(31) - k[5] / k[0]).abs() < 1e-6,
            "{} {}",
            at(31),
            k[5] / k[0]
        );
    }
}
