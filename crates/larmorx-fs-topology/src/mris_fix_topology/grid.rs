// SPDX-License-Identifier: Apache-2.0
//! A volume read between its voxels from a surface's millimetres (`specs/freesurfer-volume.md` §18, `specs/freesurfer-surfio.md` §113).

use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

/// `FLT_EPSILON` of C, in double precision.
const EPSILON: f64 = f32::EPSILON as f64;

/// A volume's first frame.
#[derive(Clone, Debug)]
pub(crate) struct Grid {
    size: [usize; 3],
    voxels: Vec<f32>,
}

impl Grid {
    /// Of numbers that lie there: the first axis fastest.
    pub fn of(size: [usize; 3], voxels: Vec<f32>) -> Grid {
        assert_eq!(voxels.len(), size.iter().product(), "a number per voxel");
        Grid { size, voxels }
    }

    /// The voxels of `m`.
    pub fn new(p: &mut Process, m: &Mri) -> Result<Grid, Stop> {
        let g = &m.geom;
        let size = [g.width, g.height, g.depth].map(|e| e.max(0) as usize);
        let n = size.iter().product();
        let voxels = match (&m.voxels, m.kind) {
            (Some(v), types::UCHAR) if v.len() >= n => {
                v[..n].iter().map(|&b| f32::from(b)).collect()
            }
            (Some(v), types::FLOAT) if v.len() >= 4 * n => {
                let numbers = v.as_chunks::<4>().0[..n].iter();
                numbers.map(|b| f32::from_le_bytes(*b)).collect()
            }
            _ => {
                let mut all = Vec::with_capacity(n);
                for z in 0..g.depth {
                    for y in 0..g.height {
                        for x in 0..g.width {
                            all.push(p.mri_get_vox_val(m, x, y, z, 0, 0)?);
                        }
                    }
                }
                all
            }
        };
        Ok(Grid { size, voxels })
    }

    /// The largest number, and every one times `by`.
    pub fn largest(&self) -> f32 {
        self.voxels
            .iter()
            .fold(f32::NEG_INFINITY, |m, &v| if v > m { v } else { m })
    }

    pub fn scale(&mut self, by: f32) {
        for v in &mut self.voxels {
            *v *= by;
        }
    }

    /// Whether a point lies in the volume or within half a voxel of it.
    #[inline(always)]
    fn holds(&self, q: [f64; 3]) -> bool {
        // (halves to the nearest even whole number)
        (0..3).all(|k| {
            let r = q[k].round_ties_even();
            r >= 0.0 && r <= self.size[k] as f64 - 1.0
        })
    }

    /// The voxel nearest to a point that need not lie in the volume.
    #[cold]
    fn nearest(&self, q: [f64; 3]) -> f64 {
        let [x, y, z]: [usize; 3] =
            std::array::from_fn(|k| (q[k].round() as usize).min(self.size[k] - 1));
        f64::from(self.voxels[(z * self.size[1] + y) * self.size[0] + x])
    }

    /// Next to the volume's side, or in the middle of a voxel.
    #[cold]
    fn aside(&self, q: [f64; 3]) -> f64 {
        if q.iter().all(|c| (c.trunc() - c).abs() < EPSILON) {
            if !self.holds(q) {
                return 0.0;
            }
            return self.nearest(q);
        }
        if !self.holds(q) {
            return 0.0;
        }
        let mut low = [0usize; 3];
        let mut far = [0f64; 3];
        for k in 0..3 {
            let mut c = q[k];
            if c >= self.size[k] as f64 {
                c = (self.size[k] - 1) as f64;
            }
            if c < 0.0 {
                c = 0.0;
            }
            low[k] = c as usize;
            far[k] = c - low[k] as f64;
        }
        self.between(low, far)
    }

    /// The volume at a point, between its voxels linearly; 0 outside.
    #[inline(always)]
    pub fn at(&self, q: [f64; 3]) -> f64 {
        let low = q.map(|c| c as i32);
        let far: [f64; 3] = std::array::from_fn(|k| q[k] - f64::from(low[k]));
        let inside = (0..3).all(|k| q[k] >= 0.0 && low[k] + 1 < self.size[k] as i32);
        let whole = far[0] < EPSILON && far[1] < EPSILON && far[2] < EPSILON;
        if !inside || whole {
            return self.aside(q);
        }
        self.between(low.map(|l| l as usize), far)
    }

    #[inline(always)]
    fn between(&self, low: [usize; 3], far: [f64; 3]) -> f64 {
        let step = |k: usize, by: usize| if low[k] + 1 < self.size[k] { by } else { 0 };
        let (dx, dy) = (step(0, 1), step(1, self.size[0]));
        let dz = step(2, self.size[0] * self.size[1]);
        let i = (low[2] * self.size[1] + low[1]) * self.size[0] + low[0];
        let v = |by: usize| f64::from(self.voxels[i + by]);
        let near = far.map(|f| 1.0 - f);
        let (a, b) = (near[0] * near[1], near[0] * far[1]);
        let (c, d) = (far[0] * near[1], far[0] * far[1]);
        let mut sum = a * near[2] * v(0);
        sum += a * far[2] * v(dz);
        sum += b * near[2] * v(dy);
        sum += b * far[2] * v(dy + dz);
        sum += c * near[2] * v(dx);
        sum += c * far[2] * v(dx + dz);
        sum += d * near[2] * v(dx + dy);
        sum += d * far[2] * v(dx + dy + dz);
        sum
    }
}

/// The way from a surface's coordinates to a volume's voxels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way([[f64; 4]; 3]);

impl Way {
    /// For the volume `m`.
    pub fn new(p: &mut Process, m: &Mri) -> Result<Way, Stop> {
        let mut g = m.geom.clone();
        let Some(w) = p.voxel_from_surface_ras(&mut g)? else {
            return Err(Stop::Exit(1));
        };
        Ok(Way(std::array::from_fn(|r| {
            std::array::from_fn(|c| f64::from(w.at(r as i32 + 1, c as i32 + 1)))
        })))
    }

    /// The voxel (between voxels) of a point, which is rounded to single precision before and after.
    #[inline(always)]
    pub fn of(&self, q: [f64; 3]) -> [f64; 3] {
        let q = q.map(|c| f64::from(c as f32));
        self.0
            .map(|m| f64::from((((m[0] * q[0] + m[1] * q[1]) + m[2] * q[2]) + m[3]) as f32))
    }
}

/// A volume on a surface's coordinates.
#[derive(Clone, Debug)]
pub(crate) struct Image {
    pub grid: Grid,
    pub way: Way,
}

impl Image {
    #[inline(always)]
    pub fn at(&self, q: [f64; 3]) -> f64 {
        self.grid.at(self.way.of(q))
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
        let g = Grid::new(&mut p, &m).unwrap();
        for i in 0..20_000 {
            let mut q = [0; 3].map(|_| draw() * 9.0 - 1.0);
            if i % 5 == 0 {
                q = q.map(|c| (c * 2.0).round() / 2.0);
            }
            let mut want = 0.0;
            p.mri_sample_volume(&m, q[0], q[1], q[2], &mut want)
                .unwrap();
            assert_eq!(g.at(q).to_bits(), want.to_bits(), "{q:?}");
        }
    }
}
