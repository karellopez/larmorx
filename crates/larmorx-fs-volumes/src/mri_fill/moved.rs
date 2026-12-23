// SPDX-License-Identifier: Apache-2.0
//! A volume moved by a matrix, a voxel at a time, where a step asks for few of them: the values that
//! `MRIlinearTransformInterp` gives the whole volume.

use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::{Process, Stop};

use crate::voxels::to_byte;

/// The matrix from the new volume's voxels to the source's.
pub struct Moved {
    rows: [[f32; 4]; 3],
}

impl Moved {
    /// For the matrix the other way; none where it has no inverse, or the source something of its own
    /// outside.
    pub fn new(p: &mut Process, source: &Mri, m: Option<&Matrix>) -> Result<Option<Moved>, Stop> {
        if source.outside_val != 0.0 {
            return Ok(None);
        }
        let Returned::New(inverse) = p.matrix_inverse(m, None)? else {
            return Ok(None);
        };
        let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| inverse.at(r, c)));
        Ok(rows
            .iter()
            .flatten()
            .all(|v| v.is_finite())
            .then_some(Moved { rows }))
    }

    /// Where a voxel lies in the source.
    #[inline(always)]
    fn at(&self, [x, y, z]: [i32; 3]) -> [f32; 3] {
        let at = [x as f32, y as f32, z as f32, 1.0];
        self.rows
            .map(|r| r.iter().zip(at).fold(0.0, |sum, (m, v)| sum + v * m))
    }

    fn sample(&self, p: &mut Process, source: &Mri, at: [i32; 3], how: i32) -> Result<f32, Stop> {
        let [x, y, z] = self.at(at).map(f64::from);
        let mut value = 0.0;
        p.mri_sample_volume_frame_type(source, x, y, z, 0, how, &mut value)?;
        Ok(value as f32)
    }

    /// The value between the source's voxels.
    pub fn between(&self, p: &mut Process, source: &Mri, at: [i32; 3]) -> Result<f32, Stop> {
        self.sample(p, source, at, sample_type::TRILINEAR)
    }

    /// Each voxel of a row that lies near the box, with its place in the source.
    #[inline(always)]
    pub fn each_near<T>(
        &self,
        within: [[i32; 2]; 3],
        [y, z]: [i32; 2],
        row: &mut [T],
        mut each: impl FnMut(usize, &mut T, [f64; 3]),
    ) {
        if self.passes_by(within, [y, z], row.len()) {
            return;
        }
        for (x, v) in row.iter_mut().enumerate() {
            let at = self.at([x as i32, y, z]).map(f64::from);
            let near = |k: usize| {
                let [a, b] = within[k].map(f64::from);
                (a - 1.0..=b + 1.0).contains(&at[k])
            };
            if near(0) & near(1) & near(2) {
                each(x, v, at);
            }
        }
    }

    /// Whether a row passes by a box of the source.
    fn passes_by(&self, within: [[i32; 2]; 3], [y, z]: [i32; 2], length: usize) -> bool {
        let ends = [self.at([0, y, z]), self.at([length as i32, y, z])];
        (0..3).any(|k| {
            let [a, b] = [ends[0][k], ends[1][k]];
            a.max(b) < within[k][0] as f32 - 2.0 || a.min(b) > within[k][1] as f32 + 2.0
        })
    }

    /// The voxel between the source's, as a byte.
    pub fn byte(&self, p: &mut Process, source: &Mri, at: [i32; 3]) -> Result<u8, Stop> {
        Ok(to_byte(self.sample(
            p,
            source,
            at,
            sample_type::TRILINEAR,
        )?))
    }

    /// A row of the nearest voxels of bytes on the source's grid, 0 outside it; false where the row
    /// passes by the box that holds all that are not 0.
    pub fn nearest_row(
        &self,
        bytes: &[u8],
        e: [i32; 3],
        within: [[i32; 2]; 3],
        [y, z]: [i32; 2],
        row: &mut [u8],
    ) -> bool {
        if self.passes_by(within, [y, z], row.len()) {
            return false;
        }
        // (a half goes away from 0; half a voxel past the last one is still inside where the count of
        // voxels is odd: FreeSurfer's test of that takes halves to the even number)
        let ends = e.map(|n| {
            if n % 2 == 1 {
                f64::from(n) - 0.5
            } else {
                f64::INFINITY
            }
        });
        for (x, v) in row.iter_mut().enumerate() {
            let at = self.at([x as i32, y, z]).map(f64::from);
            let [x, y, z] = [0, 1, 2].map(|k| {
                let i = (at[k] + 0.5).floor() as i32;
                i - i32::from(at[k] == ends[k])
            });
            let inside = (0..e[0]).contains(&x) & (0..e[1]).contains(&y) & (0..e[2]).contains(&z);
            *v = match inside {
                true => bytes[((z * e[1] + y) * e[0] + x) as usize],
                false => 0,
            };
        }
        true
    }
}
