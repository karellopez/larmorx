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
    /// Of a small volume, each voxel's cell: its eight voxels in FreeSurfer's order, two in a number. Vertices share cells, so
    /// reading them there touches less memory than keeping eight voxels beside every vertex.
    cells: Vec<[u64; 4]>,
    /// The voxels of a row and of a slice of `data`.
    row: usize,
    slice: usize,
    /// Its own extent.
    pub extent: [usize; 3],
}

/// The voxels of a volume whose cells are kept (32 bytes each: 32 MiB at most).
const SMALL: usize = 1 << 20;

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
        let mut image = Image {
            data,
            cells: Vec::new(),
            row,
            slice,
            extent,
        };
        if nx * ny * nz <= SMALL && !image.data.is_empty() {
            image.make_cells();
        }
        image
    }

    fn make_cells(&mut self) {
        let [nx, ny, nz] = self.extent;
        let pair = |v: [f32; 2]| u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32;
        self.cells = vec![[0; 4]; self.slice * nz];
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let k = x + self.row * y + self.slice * z;
                    let v = self.corners(k);
                    self.cells[k] = [0, 2, 4, 6].map(|j| pair([v[j], v[j + 1]]));
                }
            }
        }
    }

    /// Whether the volume is read cell by cell, so that nothing is kept beside the vertices.
    pub fn is_small(&self) -> bool {
        !self.cells.is_empty()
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

/// The values of the points inside, 0 for the others.
#[inline(always)]
fn within(inside: &[u32; LANES], mut to: [f64; LANES]) -> [f64; LANES] {
    for i in 0..LANES {
        to[i] = if inside[i] != 0 { to[i] } else { 0.0 };
    }
    to
}

/// Sixteen trilinear values, each a `float`: `pair` gives the two voxels of a column and row that differ in slice (the pairs in
/// FreeSurfer's order) for a point.
#[inline(always)]
fn blended(part: &[Lane; 3], pair: impl Fn(usize, usize) -> [f32; 2]) -> [f64; LANES] {
    // each axis' share of the lower and of the upper neighbour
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
    for k in 0..4 {
        let (x, y) = (&xs[k >> 1], &ys[k & 1]);
        for i in 0..LANES {
            let [a, b] = pair(k, i).map(f64::from);
            let xy = x[i] * y[i];
            sum[i] = sum[i] + xy * zs[0][i] * a + xy * zs[1][i] * b;
        }
    }
    for s in &mut sum {
        *s = f64::from(*s as f32);
    }
    sum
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

    /// The trilinear values at sixteen points moved by `m` (0 where the nearest voxel is outside), as [`Image::linear`]'s, of a
    /// volume whose cells are kept.
    #[inline(always)]
    pub fn linear_small(&self, m: &Rows, at: &[Lane; 3]) -> [f64; LANES] {
        let (inside, cell, part) = self.placed(m, at);
        let mut pairs = [[0u64; LANES]; 4];
        for i in 0..LANES {
            let c = &self.cells[cell[i] as usize];
            for j in 0..4 {
                pairs[j][i] = c[j];
            }
        }
        let to = blended(&part, |pair, i| {
            let v = pairs[pair][i];
            [f32::from_bits(v as u32), f32::from_bits((v >> 32) as u32)]
        });
        within(&inside, to)
    }

    /// The same of a large volume: only the points that changed cell make it be read.
    #[inline(always)]
    pub fn linear_large(&self, m: &Rows, at: &[Lane; 3], around: &mut Around) -> [f64; LANES] {
        let (inside, cell, part) = self.placed(m, at);
        let mut new = 0;
        for i in 0..LANES {
            new |= inside[i] & (cell[i] ^ around.cell[i]);
        }
        if new != 0 {
            self.fetch(&cell, &inside, around);
        }
        let v = &around.voxels;
        let to = blended(&part, |pair, i| [v[2 * pair][i], v[2 * pair + 1][i]]);
        within(&inside, to)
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
