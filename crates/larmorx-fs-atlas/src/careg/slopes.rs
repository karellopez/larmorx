// SPDX-License-Identifier: Apache-2.0
//! The slopes that `-LIKELIHOOD` moves the nodes along: how far each voxel of a window around the node is from the mean
//! of the node's class, blurred inside that window alone (what lies past the window counts as the window's edge), and
//! its slope at the window's centre.

use crate::image::{Image, gaussian_kernel};
use crate::reg::P3;

/// The weights of a window's voxels for one width of the blur, along an axis: in the blurred value at the centre, and in
/// its slope there.
pub(crate) struct Slopes {
    own: Vec<f64>,
    slope: Vec<f64>,
    /// The window's half width in voxels.
    half: i64,
    /// Whether the windows are moved as FreeSurfer moves them where the image ends (FS-2327).
    moved: bool,
}

/// The weights of a window's voxels in its blurred value `at` voxels from its centre.
fn weights(kernel: &[f32], half: i64, at: i64) -> Vec<f64> {
    let mut w = vec![0.0; 2 * half as usize + 1];
    let reach = kernel.len() as i64 / 2;
    for (j, &k) in kernel.iter().enumerate() {
        let i = (at + j as i64 - reach).clamp(-half, half) + half;
        w[i as usize] += f64::from(k);
    }
    w
}

impl Slopes {
    /// `None` where the blur is too narrow for a window: no slope at all.
    pub(crate) fn new(sigma: f64, moved: bool) -> Option<Slopes> {
        let half = ((4.0 * sigma + 0.5).floor() as i64 + 1) / 2;
        if half < 1 {
            return None;
        }
        let kernel = gaussian_kernel(sigma);
        let (next, last) = (weights(&kernel, half, 1), weights(&kernel, half, -1));
        Some(Slopes {
            own: weights(&kernel, half, 0),
            slope: next.iter().zip(&last).map(|(a, b)| 0.5 * (a - b)).collect(),
            half,
            moved,
        })
    }

    /// The slope, per millimetre, of the distance to `mean` in the window around the voxel nearest to `p`.
    pub(crate) fn at(&self, image: &Image, p: P3, mean: f64) -> P3 {
        let (n, wide) = (image.dims, self.own.len() as i64);
        let mut first = [0i64; 3];
        for a in 0..3 {
            let c = (p[a] + 0.5).floor();
            if !c.is_finite() {
                return [0.0; 3];
            }
            first[a] = c as i64 - self.half;
            if self.moved {
                // a window that starts before the image starts with it; one that ends past it gives nothing
                if first[a] + wide > n[a] as i64 {
                    return [0.0; 3];
                }
                first[a] = first[a].max(0);
            }
        }
        let mean = mean as f32;
        let mut g = [0.0; 3];
        for (k, (&wz, &sz)) in self.own.iter().zip(&self.slope).enumerate() {
            let z = (first[2] + k as i64).clamp(0, n[2] as i64 - 1) as usize;
            let mut of = [0.0; 3];
            for (j, (&wy, &sy)) in self.own.iter().zip(&self.slope).enumerate() {
                let y = (first[1] + j as i64).clamp(0, n[1] as i64 - 1) as usize;
                let row = &image.data[(z * n[1] + y) * n[0]..][..n[0]];
                let (mut value, mut slope) = (0.0, 0.0);
                for (i, (&wx, &sx)) in self.own.iter().zip(&self.slope).enumerate() {
                    let x = (first[0] + i as i64).clamp(0, n[0] as i64 - 1) as usize;
                    let v = f64::from((row[x] - mean).abs());
                    value += wx * v;
                    slope += sx * v;
                }
                of[0] += wy * slope;
                of[1] += sy * value;
                of[2] += wy * value;
            }
            g[0] += wz * of[0];
            g[1] += wz * of[1];
            g[2] += sz * of[2];
        }
        [0, 1, 2].map(|a: usize| g[a] / image.sizes[a])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(n: usize, of: impl Fn(f32) -> f32) -> Image {
        let data = (0..n * n * n).map(|o| of((o % n) as f32)).collect();
        Image::new([n; 3], [1.0; 3], data)
    }

    /// On a ramp the window loses what it does not see: FreeSurfer's own shares (`-S` 0.5, 1, 1.2 and 2).
    #[test]
    fn a_ramp_keeps_the_share_its_window_sees() {
        let ramp = image(24, |x| 2.0 * x);
        for (sigma, share) in [
            (0.5, 0.893495),
            (1.0, 0.93911),
            (1.2, 0.98462),
            (2.0, 0.952225),
        ] {
            let of = Slopes::new(sigma, true).unwrap();
            for (mean, sign) in [(-10.0, 2.0), (100.0, -2.0)] {
                let g = of.at(&ramp, [12.3, 11.0, 12.0], mean);
                assert!((g[0] / sign - share).abs() < 2e-5, "{sigma}: {g:?}");
                assert!(g[1].abs() < 1e-5 && g[2].abs() < 1e-5);
            }
        }
        assert!(Slopes::new(0.1, true).is_none());
    }

    /// Where the image ends: FreeSurfer's window moves inside at the first voxels and gives nothing at the last.
    #[test]
    fn windows_at_the_ends() {
        let bowl = image(24, |x| x * x);
        let (moved, own) = (
            Slopes::new(1.0, true).unwrap(),
            Slopes::new(1.0, false).unwrap(),
        );
        let at = |s: &Slopes, x: f64| s.at(&bowl, [x, 12.0, 12.0], 0.0)[0];
        assert_eq!(at(&moved, 0.0), at(&moved, 2.0));
        assert_eq!(at(&moved, 22.0), 0.0);
        assert_eq!(at(&moved, 12.0), at(&own, 12.0));
        assert!(at(&own, 0.0) < at(&own, 1.0));
        assert!(at(&own, 22.0) > 20.0);
    }
}
