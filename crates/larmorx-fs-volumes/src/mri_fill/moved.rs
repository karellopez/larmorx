// SPDX-License-Identifier: Apache-2.0
//! A volume moved by a matrix, a voxel at a time, where a step asks for few of them: the values that
//! `MRIlinearTransformInterp` gives the whole volume.

use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::{Process, Stop};

use super::extents;
use crate::voxels::{Reading, to_byte};

/// The matrix from the new volume's voxels to the source's.
pub(super) struct Moved {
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

    /// The voxel between the source's, as a byte.
    pub fn byte(&self, p: &mut Process, source: &Mri, at: [i32; 3]) -> Result<u8, Stop> {
        Ok(to_byte(self.sample(
            p,
            source,
            at,
            sample_type::TRILINEAR,
        )?))
    }

    /// A row of the source's nearest voxels.
    pub fn nearest_row(
        &self,
        p: &mut Process,
        source: &Mri,
        values: &Reading<'_>,
        [y, z]: [i32; 2],
        row: &mut [f32],
    ) -> Result<(), Stop> {
        let e = extents(source);
        for (x, v) in row.iter_mut().enumerate() {
            let voxel = [x as i32, y, z];
            let at = self.at(voxel).map(|c| f64::from(c).round());
            let far = |k: usize| at[k] >= f64::from(e[k]) + 1.0 || at[k] <= -2.0;
            *v = if (0..3).all(|k| at[k] >= 0.0 && at[k] < f64::from(e[k])) {
                let [x, y, z] = at.map(|c| c as i32);
                values.at(((z * e[1] + y) * e[0] + x) as usize)
            } else if (0..3).any(far) {
                0.0
            } else {
                self.sample(p, source, voxel, sample_type::NEAREST)?
            };
        }
        Ok(())
    }
}
