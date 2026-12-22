// SPDX-License-Identifier: Apache-2.0
//! The voxels of a whole volume in the memory's order, as `MRIgetVoxVal` and `MRIsetVoxVal` give
//! and take them (`specs/freesurfer-mri.md` §5), many at a time.

use larmorx_fs_core::mri::{Mri, types};

/// The voxels whose values `MRIgetVoxVal` gives without a message, in the memory's order.
pub struct Values<'a> {
    bytes: &'a [u8],
    pub kind: i32,
    size: usize,
}

impl<'a> Values<'a> {
    /// None for a volume without voxels, and for the types without a single number (complex,
    /// tensor, ...) or that no program meets (long), which are then read voxel by voxel.
    pub fn of(m: &'a Mri) -> Option<Self> {
        let size = m.bytes_per_vox as usize;
        let count = m.vox_per_vol.checked_mul(m.nframes.max(0) as u64)? as usize;
        let bytes = m.voxels.as_deref()?.get(..count.checked_mul(size)?)?;
        let kind = m.kind;
        matches!(
            kind,
            types::UCHAR | types::SHORT | types::USHRT | types::INT | types::FLOAT
        )
        .then_some(Values { bytes, kind, size })
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        self.bytes.len() / self.size
    }

    /// The values from the `start`th on.
    pub fn read(&self, start: usize, to: &mut [f32]) {
        fn put<const N: usize>(from: &[u8], to: &mut [f32], value: impl Fn([u8; N]) -> f32) {
            for (v, b) in to.iter_mut().zip(from.as_chunks().0) {
                *v = value(*b);
            }
        }
        let from = &self.bytes[start * self.size..][..to.len() * self.size];
        match self.kind {
            types::UCHAR => put(from, to, |[b]| f32::from(b)),
            types::SHORT => put(from, to, |b| f32::from(i16::from_le_bytes(b))),
            types::USHRT => put(from, to, |b| f32::from(u16::from_le_bytes(b))),
            types::INT => put(from, to, |b| i32::from_le_bytes(b) as f32),
            _ => put(from, to, f32::from_le_bytes),
        }
    }

    /// The values of `range`, a piece at a time.
    pub fn pieces(&self, range: std::ops::Range<usize>, mut take: impl FnMut(&[f32])) {
        let mut piece = [0f32; 1024];
        for start in range.clone().step_by(piece.len()) {
            let piece = &mut piece[..(range.end - start).min(1024)];
            self.read(start, piece);
            take(piece);
        }
    }
}

/// `MRIsetVoxVal` of a value into a byte: kept within 0 and 255, rounded half up (0 for a NaN).
#[inline]
pub fn to_byte(v: f32) -> u8 {
    // (`as` keeps a number within the byte and gives 0 for a NaN)
    (f64::from(v) + 0.5) as u8
}

#[cfg(test)]
mod tests {
    use super::to_byte;

    #[test]
    fn bytes_are_rounded_half_up() {
        let cases = [
            (0.5, 1),
            (0.499_999_97, 0),
            (-3.0, 0),
            (-0.4, 0),
            (254.5, 255),
            (255.4, 255),
            (1e30, 255),
            (f32::NAN, 0),
            (f32::NEG_INFINITY, 0),
        ];
        for (v, b) in cases {
            assert_eq!(to_byte(v), b, "{v}");
        }
    }
}
