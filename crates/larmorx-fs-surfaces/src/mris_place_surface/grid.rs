// SPDX-License-Identifier: Apache-2.0
//! A volume as the placement reads it: one frame of voxels, sampled between them, and the way from a surface's millimetres to
//! its voxels (`specs/freesurfer-mris-place-surface.md` §8, `specs/freesurfer-volume.md` §15, §18, §28).

use larmorx_core::math;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::{Process, Stop};

/// `FLT_EPSILON` of C, in double precision.
const EPSILON: f64 = f32::EPSILON as f64;

/// A voxel's number.
pub(crate) trait Voxel: Copy + Send + Sync + PartialEq {
    fn number(self) -> f64;
    /// The nearest number a voxel can hold.
    fn of(v: f32) -> Self;
}

impl Voxel for u8 {
    #[inline(always)]
    fn number(self) -> f64 {
        f64::from(self)
    }
    fn of(v: f32) -> u8 {
        v as u8
    }
}

impl Voxel for f32 {
    #[inline(always)]
    fn number(self) -> f64 {
        f64::from(self)
    }
    fn of(v: f32) -> f32 {
        v
    }
}

/// The first frame of a volume.
#[derive(Clone, Debug)]
pub(crate) struct Grid<T> {
    pub size: [usize; 3],
    pub voxels: Vec<T>,
}

impl<T: Voxel> Grid<T> {
    /// The voxels of `m`, each through `of`.
    pub fn new(p: &mut Process, m: &Mri, of: impl Fn(f32) -> T) -> Result<Grid<T>, Stop> {
        let g = &m.geom;
        let size = [g.width, g.height, g.depth].map(|e| e.max(0) as usize);
        let n = size.iter().product();
        let voxels = match (&m.voxels, m.kind) {
            (Some(v), types::UCHAR) if v.len() >= n => {
                v[..n].iter().map(|&b| of(f32::from(b))).collect()
            }
            (Some(v), types::FLOAT) if v.len() >= 4 * n => {
                let numbers = v.as_chunks::<4>().0[..n].iter();
                numbers.map(|b| of(f32::from_le_bytes(*b))).collect()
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
        Ok(Grid { size, voxels })
    }

    #[inline(always)]
    fn voxel(&self, [x, y, z]: [usize; 3]) -> T {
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

    /// The voxel nearest to a point that need not lie in the volume.
    #[inline(always)]
    pub fn nearest(&self, q: [f64; 3]) -> T {
        self.voxel(std::array::from_fn(|k| {
            // (halves away from 0; a negative number and one that is none: the first voxel)
            (q[k].round() as usize).min(self.size[k] - 1)
        }))
    }

    /// The volume at a point, between its voxels linearly; 0 outside.
    #[inline(always)]
    pub fn at(&self, q: [f64; 3]) -> f64 {
        if !self.holds(q) {
            return 0.0;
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
        for &(d, weight) in &w.each {
            let far = u.map(|c| d * c);
            up += weight * self.at([q[0] + far[0], q[1] + far[1], q[2] + far[2]]);
            down += weight * self.at([q[0] - far[0], q[1] - far[1], q[2] - far[2]]);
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
        let to_scanner = if surface.valid != 0 {
            p.vg_tkreg_to_ras(surface)?
        } else {
            p.vg_tkreg_to_ras(&m.geom)?
        };
        let to_voxels = p.extract_r_to_i(&m.geom)?;
        let mut whole = Matrix::zeros(4, 4, larmorx_fs_core::maths::matrix::MATRIX_REAL);
        p.matrix_multiply(to_voxels.as_ref(), to_scanner.as_ref(), Some(&mut whole))?;
        Ok(Way(std::array::from_fn(|r| {
            std::array::from_fn(|c| whole.at(r as i32 + 1, c as i32 + 1))
        })))
    }

    /// The voxel (between voxels) of a point.
    #[inline(always)]
    pub fn single(&self, q: [f32; 3]) -> [f32; 3] {
        self.0
            .map(|m| ((m[0] * q[0] + m[1] * q[1]) + m[2] * q[2]) + m[3])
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
            let u = [0.6, -0.48, 0.64];
            p.mri_sample_volume_derivative_scale(
                &m, q[0], q[1], q[2], u[0], u[1], u[2], &mut want, 0.7,
            )
            .unwrap();
            assert_eq!(g.slope(q, u, &w).to_bits(), want.to_bits(), "{q:?}");
        }
    }
}
