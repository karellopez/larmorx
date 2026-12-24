// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The grid of a volume (`VolumeSpace`): its size and the way from its indices to millimetres and
//! back, in single precision.

use crate::maths::{Matrix, Vec3};

/// The grid of a volume.
#[derive(Clone, Debug)]
pub(crate) struct VolumeSpace {
    /// The number of voxels along each axis.
    pub dims: [i64; 3],
    /// From indices to millimetres.
    pub sform: Matrix,
    inverse: Matrix,
}

#[inline(always)]
fn apply(m: &Matrix, v: Vec3) -> Vec3 {
    std::array::from_fn(|i| {
        let r = &m.0[i];
        v[0] * r[0] + v[1] * r[1] + v[2] * r[2] + r[3]
    })
}

impl VolumeSpace {
    /// The grid of this size and matrix.
    pub fn new(dims: [i64; 3], sform: Matrix) -> VolumeSpace {
        let mut sform = sform;
        sform.0[3] = [0.0, 0.0, 0.0, 1.0];
        VolumeSpace {
            dims,
            sform,
            inverse: sform.inverse(),
        }
    }

    /// The number of voxels.
    pub fn count(&self) -> i64 {
        self.dims[0] * self.dims[1] * self.dims[2]
    }

    /// The place of a voxel in millimetres.
    #[inline(always)]
    pub fn to_space(&self, [i, j, k]: [i64; 3]) -> Vec3 {
        apply(&self.sform, [i as f32, j as f32, k as f32])
    }

    /// The place of indices with fractions in millimetres.
    #[inline(always)]
    pub fn place(&self, index: Vec3) -> Vec3 {
        apply(&self.sform, index)
    }

    /// Whether another grid is this one, to a thousandth of each number of the matrix
    /// (`matches`).
    pub fn matches(&self, other: &VolumeSpace) -> bool {
        let same =
            |a: f32, b: f32| a == b || !(a == 0.0 || b == 0.0 || a / b < 0.999 || b / a < 0.999);
        let rows = |s: &VolumeSpace| [s.sform.0[0], s.sform.0[1], s.sform.0[2]];
        self.dims == other.dims
            && rows(self)
                .iter()
                .flatten()
                .zip(rows(other).iter().flatten())
                .all(|(&a, &b)| same(a, b))
    }

    /// The indices of a place, with their fractions.
    pub fn to_index(&self, p: Vec3) -> Vec3 {
        apply(&self.inverse, p)
    }

    /// Whether a voxel is inside.
    #[inline(always)]
    pub fn holds(&self, v: [i64; 3]) -> bool {
        (0..3).all(|i| v[i] >= 0 && v[i] < self.dims[i])
    }

    /// The voxel at a place in the data.
    #[inline(always)]
    pub fn voxel(&self, at: usize) -> [i64; 3] {
        let [ni, nj, _] = self.dims.map(|d| d as usize);
        let row = at / ni;
        [(at - row * ni) as i64, (row % nj) as i64, (row / nj) as i64]
    }

    /// A voxel's place in the data.
    #[inline(always)]
    pub fn index(&self, [i, j, k]: [i64; 3]) -> usize {
        (i + self.dims[0] * (j + self.dims[1] * k)) as usize
    }
}
