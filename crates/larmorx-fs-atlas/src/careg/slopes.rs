// SPDX-License-Identifier: Apache-2.0
//! The slopes that `-LIKELIHOOD` moves the nodes along: how far each voxel of a window around the node is from the mean
//! of the node's class, blurred inside that window alone (what lies past the window counts as the window's edge), and
//! its slope at the window's centre.

use crate::image::{Image, gaussian_kernel};
use crate::reg::P3;

/// A window's blur: its kernel, and how a window stands in the image.
pub(crate) struct Slopes {
    kernel: Vec<f32>,
    /// The window's half width in voxels.
    half: i64,
    /// Whether the windows are moved as FreeSurfer moves them where the image ends (FS-2327).
    moved: bool,
}

/// The window's buffers: its voxels' distances, and each blur's values where the next one reads them.
#[derive(Default)]
pub(crate) struct Window {
    voxels: Vec<f32>,
    along_x: [Vec<f32>; 3],
    along_y: [Vec<f32>; 5],
}

impl Slopes {
    /// `None` where the blur is too narrow for a window: no slope at all.
    pub(crate) fn new(sigma: f64, moved: bool) -> Option<Slopes> {
        let half = ((4.0 * sigma + 0.5).floor() as i64 + 1) / 2;
        (half >= 1).then(|| Slopes {
            kernel: gaussian_kernel(sigma),
            half,
            moved,
        })
    }

    /// The slope, per millimetre, of the distance to `mean` in units of `deviation` in the window around the voxel
    /// nearest to `p`: the window's voxels in single precision, blurred along x, y and z in turn (each sum over the
    /// kernel in single precision, the window's edge repeated), then half the difference of the centre's neighbours.
    pub(crate) fn at(
        &self,
        image: &Image,
        p: P3,
        [mean, deviation]: [f64; 2],
        of: &mut Window,
    ) -> P3 {
        let n = image.dims.map(|v| v as i64);
        let wide = 2 * self.half + 1;
        let mut first = [0i64; 3];
        for a in 0..3 {
            let c = (p[a] + 0.5).floor();
            if !c.is_finite() {
                return [0.0; 3];
            }
            first[a] = c as i64 - self.half;
            if self.moved {
                // a window that starts before the image starts with it; one that ends past it gives nothing
                if first[a] + wide > n[a] {
                    return [0.0; 3];
                }
                first[a] = first[a].max(0);
            }
        }
        let at = |a: usize, k: i64| (first[a] + k).clamp(0, n[a] - 1) as usize;
        of.voxels.clear();
        for z in 0..wide {
            for y in 0..wide {
                let row = (at(2, z) * image.dims[1] + at(1, y)) * image.dims[0];
                for x in 0..wide {
                    let v = f64::from(image.data[row + at(0, x)]) - mean;
                    of.voxels.push((v.abs() / deviation) as f32);
                }
            }
        }
        // a blurred value `by` voxels from the window's centre: `v(k)` its line
        let blurred = |v: &dyn Fn(usize) -> f32, by: i64| -> f32 {
            let reach = self.kernel.len() as i64 / 2;
            let mut sum = 0f32;
            for (j, &k) in self.kernel.iter().enumerate() {
                let at = (self.half + by + j as i64 - reach).clamp(0, wide - 1);
                sum += k * v(at as usize);
            }
            sum
        };
        let w = wide as usize;
        for (by, out) in (-1..=1).zip(&mut of.along_x) {
            let line = |yz: usize| blurred(&|x| of.voxels[yz * w + x], by);
            out.clear();
            out.extend((0..w * w).map(line));
        }
        // (the places the last blur reads: the centre's neighbours along x and y, and the centre)
        let places = [(0, 0), (2, 0), (1, -1), (1, 1), (1, 0)];
        for ((x, by), out) in places.into_iter().zip(&mut of.along_y) {
            let line = |z: usize| blurred(&|y| of.along_x[x][z * w + y], by);
            out.clear();
            out.extend((0..w).map(line));
        }
        let value = |k: usize, by: i64| f64::from(blurred(&|z| of.along_y[k][z], by));
        let slope = [
            value(1, 0) - value(0, 0),
            value(3, 0) - value(2, 0),
            value(4, 1) - value(4, -1),
        ];
        std::array::from_fn(|a| slope[a] / (2.0 * image.sizes[a]))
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
                let g = of.at(
                    &ramp,
                    [12.3, 11.0, 12.0],
                    [mean, 1.0],
                    &mut Window::default(),
                );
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
        let at = |s: &Slopes, x: f64| {
            s.at(&bowl, [x, 12.0, 12.0], [0.0, 1.0], &mut Window::default())[0]
        };
        assert_eq!(at(&moved, 0.0), at(&moved, 2.0));
        assert_eq!(at(&moved, 22.0), 0.0);
        assert_eq!(at(&moved, 12.0), at(&own, 12.0));
        assert!(at(&own, 0.0) < at(&own, 1.0));
        assert!(at(&own, 22.0) > 20.0);
    }
}
