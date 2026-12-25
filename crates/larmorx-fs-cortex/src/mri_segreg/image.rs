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
    /// The voxels themselves, in the volume's own order, where a `float` does not hold them all (whole numbers past 2^24).
    exact: Option<Vec<f64>>,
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

fn each<const N: usize, T>(bytes: &[u8], f: impl Fn([u8; N]) -> T) -> Vec<T> {
    bytes.as_chunks::<N>().0.iter().map(|&b| f(b)).collect()
}

/// The voxel of a volume nearest to a place (halves away from 0), when it is inside.
#[inline]
pub(crate) fn nearest(extent: [usize; 3], at: [f32; 3]) -> Option<[usize; 3]> {
    let mut to = [0; 3];
    for k in 0..3 {
        let n = extent[k];
        if !(at[k] > -0.5 && at[k] < n as f32 - 0.5) {
            return None;
        }
        to[k] = ((f64::from(at[k]) + 0.5) as usize).min(n - 1);
    }
    Some(to)
}

impl Image {
    /// A volume's first frame.
    pub fn new(m: &Mri) -> Image {
        let extent = [0, 1, 2].map(|k| usize::try_from(m.geom.extent(k)).unwrap_or(0));
        let [nx, ny, nz] = extent;
        let bytes = m.voxels.as_deref().unwrap_or_default();
        let one = nx * ny * nz * m.bytes_per_vox as usize;
        let bytes = &bytes[..one.min(bytes.len())];
        let from = floats(m.kind, bytes);
        let exact =
            (m.kind == types::INT).then(|| each(bytes, |b| f64::from(i32::from_le_bytes(b))));
        let exact = exact.filter(|e| e.iter().zip(&from).any(|(e, f)| *e != f64::from(*f)));
        let (row, slice) = (nx + 1, (nx + 1) * (ny + 1));
        let mut data = Vec::new();
        if from.len() == nx * ny * nz && !from.is_empty() {
            data = larmorx_core::pages::room(slice * (nz + 1));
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
            exact,
        }
    }

    /// Whether the voxels are all what `float`s hold.
    pub fn is_single(&self) -> bool {
        self.exact.is_none()
    }

    /// The voxel `at` (inside the volume).
    #[inline]
    pub fn voxel(&self, at: [usize; 3]) -> f32 {
        self.data[at[0] + self.row * at[1] + self.slice * at[2]]
    }

    /// The voxel nearest to a place (halves away from 0), when it is inside.
    #[inline]
    pub fn nearest(&self, at: [f32; 3]) -> Option<[usize; 3]> {
        nearest(self.extent, at)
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
        let [i, j, k] = low.map(|c| c as usize);
        let v = match &self.exact {
            None => self
                .corners(i + self.row * j + self.slice * k)
                .map(f64::from),
            Some(v) => {
                let [nx, ny, nz] = self.extent;
                std::array::from_fn(|c| {
                    let up = |c: usize, bit: usize, n: usize| (c + bit).min(n - 1);
                    let (i, j, k) = (up(i, c >> 2, nx), up(j, c >> 1 & 1, ny), up(k, c & 1, nz));
                    v[i + nx * (j + ny * k)]
                })
            }
        };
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

/// The values of the points inside, 0 for the others.
#[inline(always)]
fn within(inside: &[u32; LANES], mut to: [f64; LANES]) -> [f64; LANES] {
    for i in 0..LANES {
        to[i] = if inside[i] != 0 { to[i] } else { 0.0 };
    }
    to
}

/// Sixteen trilinear values, each a `float`. Each pair is the two voxels of a row and slice that differ in column: FreeSurfer adds
/// the lower columns' voxels first, then the upper ones'.
#[inline(always)]
fn blended(part: &[Lane; 3], pairs: &[[u64; LANES]; 4]) -> [f64; LANES] {
    let mut share = [[[0f64; LANES]; 2]; 3];
    for k in 0..3 {
        for i in 0..LANES {
            let up = f64::from(part[k][i]);
            share[k][1][i] = up;
            share[k][0][i] = 1.0 - up;
        }
    }
    let [xs, ys, zs] = &share;
    let mut sum = [0f64; LANES];
    for k in 0..8 {
        let (x, y, z) = (&xs[k >> 2], &ys[k >> 1 & 1], &zs[k & 1]);
        let (pair, shift) = (&pairs[k & 3], 32 * (k >> 2));
        for i in 0..LANES {
            let v = f32::from_bits((pair[i] >> shift) as u32);
            sum[i] += x[i] * y[i] * z[i] * f64::from(v);
        }
    }
    for s in &mut sum {
        *s = f64::from(*s as f32);
    }
    sum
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

    /// Sixteen points moved by `m`: whether each is inside (all bits), its cell and its place in it.
    #[inline(always)]
    fn placed(&self, m: &Rows, at: &[Lane; 3]) -> ([u32; LANES], [u32; LANES], [Lane; 3]) {
        let strides = [1, self.row as u32, self.slice as u32];
        let mut part = [[0f32; LANES]; 3];
        let mut inside = [u32::MAX; LANES];
        let mut cell = [0u32; LANES];
        for k in 0..3 {
            let (m, stride) = (&m[k], strides[k]);
            let end = self.extent[k] as f32 - 0.5;
            for i in 0..LANES {
                let c = m[0] * at[0][i] + m[1] * at[1][i] + m[2] * at[2][i] + m[3];
                let ok = (c > -0.5) & (c < end);
                inside[i] &= if ok { u32::MAX } else { 0 };
                // (outside: a cell that is there)
                let c = if c > 0.0 { c } else { 0.0 };
                let c = if c < end { c } else { 0.0 };
                let low = c.floor();
                part[k][i] = c - low;
                cell[i] = cell[i].wrapping_add(stride.wrapping_mul(whole(low)));
            }
        }
        (inside, cell, part)
    }

    /// The trilinear values at sixteen points moved by `m` (0 where the nearest voxel is outside), as [`Image::linear`]'s. The
    /// voxels are read two at a time (neighbours in a row), the only step that is not made of vectors.
    #[inline(always)]
    pub fn linear_pack(&self, m: &Rows, at: &[Lane; 3]) -> [f64; LANES] {
        let (inside, cell, part) = self.placed(m, at);
        let mut pairs = [[0u64; LANES]; 4];
        let from = [0, self.slice, self.row, self.row + self.slice];
        for i in 0..LANES {
            for j in 0..4 {
                let k = cell[i] as usize + from[j];
                let v = &self.data[k..k + 2];
                pairs[j][i] = u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32;
            }
        }
        let to = blended(&part, &pairs);
        within(&inside, to)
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
