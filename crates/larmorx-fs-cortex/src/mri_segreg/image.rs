// SPDX-License-Identifier: Apache-2.0
//! The volume as the search reads it (spec §4): floats in one list, each axis one plane longer (a copy of its last), so the
//! upper neighbour of any voxel inside is the next number and nothing is clamped in the loops.

use larmorx_fs_core::mri::{Mri, types};

use super::tanh::LANES;

/// A point's four numbers of a 4 x 4 matrix's first three rows.
pub(crate) type Rows = [[f32; 4]; 3];

/// A column of a pack.
pub(crate) type Lane = [f32; LANES];

pub(crate) struct Image {
    data: Vec<f32>,
    /// The voxels of a row and of a slice of `data`.
    row: usize,
    slice: usize,
    /// Its own extent.
    pub extent: [usize; 3],
}

/// A voxel type's numbers as floats.
fn floats(kind: i32, bytes: &[u8]) -> Vec<f32> {
    match kind {
        types::UCHAR => bytes.iter().map(|&b| f32::from(b)).collect(),
        types::SHORT => each(bytes, |b| f32::from(i16::from_le_bytes(b))),
        types::USHRT => each(bytes, |b| f32::from(u16::from_le_bytes(b))),
        types::INT => each(bytes, |b| i32::from_le_bytes(b) as f32),
        types::LONG => each(bytes, |b| i64::from_le_bytes(b) as f32),
        _ => each(bytes, f32::from_le_bytes),
    }
}

fn each<const N: usize>(bytes: &[u8], f: impl Fn([u8; N]) -> f32) -> Vec<f32> {
    bytes.as_chunks::<N>().0.iter().map(|&b| f(b)).collect()
}

impl Image {
    /// A volume's first frame.
    pub fn new(m: &Mri) -> Image {
        let extent = [0, 1, 2].map(|k| usize::try_from(m.geom.extent(k)).unwrap_or(0));
        let [nx, ny, nz] = extent;
        let bytes = m.voxels.as_deref().unwrap_or_default();
        let one = nx * ny * nz * m.bytes_per_vox as usize;
        let from = floats(m.kind, &bytes[..one.min(bytes.len())]);
        let (row, slice) = (nx + 1, (nx + 1) * (ny + 1));
        let mut data = Vec::new();
        if from.len() == nx * ny * nz && !from.is_empty() {
            data.reserve_exact(slice * (nz + 1));
            for z in 0..=nz {
                for y in 0..=ny {
                    let at = nx * (y.min(ny - 1) + ny * z.min(nz - 1));
                    data.extend_from_slice(&from[at..at + nx]);
                    data.push(from[at + nx - 1]);
                }
            }
        }
        Image {
            data,
            row,
            slice,
            extent,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// The voxel `at` (inside the volume).
    #[inline]
    pub fn voxel(&self, at: [usize; 3]) -> f32 {
        self.data[at[0] + self.row * at[1] + self.slice * at[2]]
    }

    /// The voxel nearest to a place (halves away from 0), when it is inside.
    #[inline]
    pub fn nearest(&self, at: [f32; 3]) -> Option<[usize; 3]> {
        let mut to = [0; 3];
        for k in 0..3 {
            let n = self.extent[k];
            if !(at[k] > -0.5 && at[k] < n as f32 - 0.5) {
                return None;
            }
            to[k] = ((f64::from(at[k]) + 0.5) as usize).min(n - 1);
        }
        Some(to)
    }

    /// The trilinear value at a place whose nearest voxel is inside (0 elsewhere): the eight voxels' shares in FreeSurfer's
    /// order, in `double`, their sum a `float` (observed).
    #[inline]
    pub fn linear(&self, at: [f32; 3]) -> f64 {
        if self.nearest(at).is_none() {
            return 0.0;
        }
        let low = at.map(|c| c.max(0.0).floor());
        let [x, y, z] = [0, 1, 2].map(|k| f64::from(at[k].max(0.0) - low[k]));
        let base = low[0] as usize + self.row * low[1] as usize + self.slice * low[2] as usize;
        let v = self.corners(base).map(f64::from);
        f64::from(blend([x, y, z], v) as f32)
    }

    /// The eight voxels of the cell that begins at `base`: slices fastest, then rows, then columns.
    #[inline]
    fn corners(&self, base: usize) -> [f32; 8] {
        let (r, s) = (self.row, self.slice);
        [0, s, r, r + s, 1, 1 + s, 1 + r, 1 + r + s].map(|k| self.data[base + k])
    }
}

#[inline(always)]
fn blend([x, y, z]: [f64; 3], v: [f64; 8]) -> f64 {
    let (nx, ny, nz) = (1.0 - x, 1.0 - y, 1.0 - z);
    let (a, b, c, d) = (nx * ny, nx * y, x * ny, x * y);
    a * nz * v[0]
        + a * z * v[1]
        + b * nz * v[2]
        + b * z * v[3]
        + c * nz * v[4]
        + c * z * v[5]
        + d * nz * v[6]
        + d * z * v[7]
}

/// The voxels around sixteen points: each point's cell and its eight voxels, kept from one position to the next (a point
/// rarely leaves its cell between two steps of a line search, and the volume is then not read again).
#[derive(Clone)]
pub(crate) struct Around {
    cell: [u32; LANES],
    voxels: [Lane; 8],
}

impl Default for Around {
    fn default() -> Around {
        Around {
            cell: [u32::MAX; LANES],
            voxels: [[0.0; LANES]; 8],
        }
    }
}

/// A whole number below 2^23 given as a float, from its bits.
#[inline(always)]
fn whole(x: f32) -> u32 {
    (x + 8_388_608.0).to_bits() & 0x007f_ffff
}

impl Image {
    /// Sixteen points moved by `m`.
    #[inline(always)]
    pub fn moved(m: &Rows, at: &[Lane; 3]) -> [Lane; 3] {
        let mut c = [[0.0; LANES]; 3];
        for (c, m) in c.iter_mut().zip(m) {
            for i in 0..LANES {
                c[i] = m[0] * at[0][i] + m[1] * at[1][i] + m[2] * at[2][i] + m[3];
            }
        }
        c
    }

    /// The trilinear values at sixteen points moved by `m` (0 where the nearest voxel is outside), as [`Image::linear`]'s.
    #[inline(always)]
    pub fn linear_pack(&self, m: &Rows, at: &[Lane; 3], around: &mut Around) -> [f64; LANES] {
        let c = Image::moved(m, at);
        let [nx, ny, nz] = self.extent.map(|n| n as f32);
        let (row, slice) = (self.row as u32, self.slice as u32);
        let mut part = [[0f64; LANES]; 3];
        let mut inside = [0u32; LANES];
        let mut cell = [0u32; LANES];
        for i in 0..LANES {
            let [x, y, z] = [c[0][i], c[1][i], c[2][i]];
            let low = (x > -0.5) & (y > -0.5) & (z > -0.5);
            let high = (x < nx - 0.5) & (y < ny - 0.5) & (z < nz - 0.5);
            // (outside: a cell that is there)
            let [x, y, z] = [x, y, z].map(|c| if low & high & (c > 0.0) { c } else { 0.0 });
            let [a, b, c] = [x.floor(), y.floor(), z.floor()];
            part[0][i] = f64::from(x - a);
            part[1][i] = f64::from(y - b);
            part[2][i] = f64::from(z - c);
            inside[i] = u32::from(low & high);
            cell[i] = whole(a) + row * whole(b) + slice * whole(c);
        }
        let mut new = 0;
        for i in 0..LANES {
            new |= inside[i] & u32::from(cell[i] != around.cell[i]);
        }
        if new != 0 {
            self.fetch(&cell, &inside, around);
        }
        let v = &around.voxels;
        let mut to = [0.0; LANES];
        for i in 0..LANES {
            let voxels = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| f64::from(v[k][i]));
            let value = blend([part[0][i], part[1][i], part[2][i]], voxels);
            to[i] = if inside[i] != 0 {
                f64::from(value as f32)
            } else {
                0.0
            };
        }
        to
    }

    /// The voxels of the points that changed cell.
    #[inline(never)]
    fn fetch(&self, cell: &[u32; LANES], inside: &[u32; LANES], around: &mut Around) {
        for i in 0..LANES {
            if inside[i] != 0 && cell[i] != around.cell[i] {
                around.cell[i] = cell[i];
                let v = self.corners(cell[i] as usize);
                for k in 0..8 {
                    around.voxels[k][i] = v[k];
                }
            }
        }
    }

    /// The nearest voxels' values at sixteen points moved by `m` (0 outside).
    #[inline(always)]
    pub fn nearest_pack(&self, m: &Rows, at: &[Lane; 3]) -> [f64; LANES] {
        let c = Image::moved(m, at);
        let mut to = [0.0; LANES];
        for i in 0..LANES {
            let near = self.nearest([c[0][i], c[1][i], c[2][i]]);
            to[i] = near.map_or(0.0, |v| f64::from(self.voxel(v)));
        }
        to
    }
}
