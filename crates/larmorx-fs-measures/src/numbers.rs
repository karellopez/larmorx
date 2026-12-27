// SPDX-License-Identifier: Apache-2.0
//! A volume's numbers, a row at a time, whatever their type.

use larmorx_fs_core::mri::{Mri, types};

/// Numbers of a volume, whatever their type, without their fractions.
#[derive(Clone, Copy)]
pub(crate) struct Numbers<'a> {
    kind: i32,
    bytes: &'a [u8],
    pub dims: [usize; 3],
}

impl<'a> Numbers<'a> {
    pub fn of(m: &'a Mri) -> Numbers<'a> {
        let g = &m.geom;
        Numbers {
            kind: m.kind,
            bytes: m.voxels.as_deref().unwrap_or_default(),
            dims: [g.width, g.height, g.depth].map(|n| n.max(0) as usize),
        }
    }

    /// The row `(r, s)` without its fractions, 0 beyond the volume.
    pub fn row(&self, r: usize, s: usize, out: &mut [i32]) {
        out.fill(0);
        let b = self.bytes;
        let Some(at) = self.begins(r, s) else {
            return;
        };
        let n = out.len().min(self.dims[0]);
        let out = &mut out[..n];
        match self.kind {
            types::UCHAR => each::<1, _>(b, at, out, |v| v[0].into()),
            types::SHORT => each::<2, _>(b, at, out, |v| i16::from_le_bytes(v).into()),
            types::USHRT => each::<2, _>(b, at, out, |v| u16::from_le_bytes(v).into()),
            types::INT => each::<4, _>(b, at, out, |v| i32::from_le_bytes(v) as f32 as i32),
            types::FLOAT => each::<4, _>(b, at, out, |v| f32::from_le_bytes(v) as i32),
            _ => {}
        }
    }

    /// The row `(r, s)` in single precision, 0 beyond the volume.
    pub fn values(&self, r: usize, s: usize, out: &mut [f32]) {
        out.fill(0.0);
        let b = self.bytes;
        let Some(at) = self.begins(r, s) else {
            return;
        };
        let n = out.len().min(self.dims[0]);
        let out = &mut out[..n];
        match self.kind {
            types::UCHAR => each::<1, _>(b, at, out, |v| v[0].into()),
            types::SHORT => each::<2, _>(b, at, out, |v| i16::from_le_bytes(v).into()),
            types::USHRT => each::<2, _>(b, at, out, |v| u16::from_le_bytes(v).into()),
            types::INT => each::<4, _>(b, at, out, |v| i32::from_le_bytes(v) as f32),
            types::FLOAT => each::<4, _>(b, at, out, f32::from_le_bytes),
            _ => {}
        }
    }

    fn begins(&self, r: usize, s: usize) -> Option<usize> {
        let [w, h, d] = self.dims;
        (r < h && s < d).then_some((s * h + r) * w)
    }
}

/// Numbers of `N` bytes from the `at`th on.
fn each<const N: usize, T>(b: &[u8], at: usize, out: &mut [T], of: impl Fn([u8; N]) -> T) {
    for (to, &v) in out.iter_mut().zip(b.as_chunks::<N>().0.iter().skip(at)) {
        *to = of(v);
    }
}
