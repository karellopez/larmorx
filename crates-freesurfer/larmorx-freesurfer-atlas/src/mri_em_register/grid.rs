// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The samples' mean log probability at many transforms (relay 83 of track C): the searches of
//! `mri_em_register` ask for it tens of thousands of times, four fifths of the program's time.
//!
//! FreeSurfer goes through the samples once for each transform. Here [`LANES`] transforms go
//! through them together, a lane each, in the processor's widest vectors (`larmorx_core::wide`):
//! each lane's operations and their order are
//! [`larmorx_freesurfer_gca::samples::mean_log_p_pure`]'s, so the bits are the same, and a sample's
//! voxels under similar transforms, which are read one after the other, lie side by side in memory.

use larmorx_core::math::Libm;
use larmorx_core::wide::{self, Kernel, Width};
use larmorx_freesurfer_gca::samples::{GcaSample, OUTSIDE_LOG_P, VoxelReader};
use larmorx_freesurfer_mri::mri::{MRI_INT, MRI_SHORT, MRI_UCHAR, Mri};
use larmorx_freesurfer_surf::mp::romp_partials;

/// The transforms worked on together.
const LANES: usize = 64;

/// What the density reads of a sample.
struct Point {
    at: [f32; 3],
    mean: f32,
    variance: f32,
    /// `-log(sqrt(variance))` and the prior's logarithm.
    constant: f64,
    prior: f64,
}

/// The samples, and the ranges of FreeSurfer's reproducible sum.
pub struct Points {
    all: Vec<Point>,
    ranges: Vec<(i32, i32)>,
}

impl Points {
    pub fn new(gcas: &[GcaSample], libm: &Libm) -> Points {
        Points {
            all: gcas
                .iter()
                .map(|s| Point {
                    at: [s.xp as f32, s.yp as f32, s.zp as f32],
                    mean: s.means[0],
                    variance: s.covars[0],
                    constant: s.neg_log_sqrt_det(libm),
                    prior: s.prior_log,
                })
                .collect(),
            ranges: romp_partials(0, gcas.len() as i32),
        }
    }
}

/// The volume: its voxels as FreeSurfer's whole-coordinate sample reads them, and its sizes.
#[derive(Clone, Copy)]
pub struct Volume<'a> {
    data: &'a [u8],
    kind: i32,
    size: [f64; 3],
    /// The voxels from a row to the next in memory.
    row: f64,
}

impl<'a> Volume<'a> {
    /// `None` when the volume is not read straight ([`VoxelReader::new`]'s answer), or holds more
    /// voxels than an `int` counts.
    pub fn new(mri: &'a Mri) -> Option<Volume<'a>> {
        VoxelReader::new(mri)?;
        let data = mri.chunk.as_deref()?;
        let size = [mri.vg.width, mri.vg.height, mri.vg.depth].map(f64::from);
        let row = mri.vox_per_row as f64;
        (row * size[1] * size[2] < 2147483648.0).then_some(Volume {
            data,
            kind: mri.mtype,
            size,
            row,
        })
    }

    /// The values of the voxels numbered `at` (the volume's first frame).
    #[inline(always)]
    fn values(&self, at: &[u64; LANES]) -> [f32; LANES] {
        /// The bytes of number `n`.
        #[inline(always)]
        fn bytes<const N: usize>(data: &[u8], n: u64) -> [u8; N] {
            let o = n as usize * N;
            data[o..o + N].try_into().expect("a voxel")
        }
        let mut v = [0f32; LANES];
        match self.kind {
            MRI_UCHAR => (0..LANES).for_each(|l| v[l] = f32::from(self.data[at[l] as usize])),
            MRI_SHORT => (0..LANES)
                .for_each(|l| v[l] = f32::from(i16::from_le_bytes(bytes(self.data, at[l])))),
            MRI_INT => {
                (0..LANES).for_each(|l| v[l] = i32::from_le_bytes(bytes(self.data, at[l])) as f32);
            }
            _ => (0..LANES).for_each(|l| v[l] = f32::from_le_bytes(bytes(self.data, at[l]))),
        }
        v
    }
}

/// A `double` that holds every whole number to 2^31 in the low bits of its sum with one.
const BIG: f64 = 6755399441055744.0;

/// The whole part of a number from above -1 to 2^31, as a `double`, in operations that every
/// vector has (a conversion to `int` that checks its range has none): the nearest whole number,
/// less one where that is above the number.
#[inline(always)]
fn whole_part(v: f64) -> f64 {
    let near = (v + BIG) - BIG;
    let low = if near > v { near - 1.0 } else { near };
    // (above -1: a number below 0 has the whole part 0)
    if low < 0.0 { 0.0 } else { low }
}

/// `v` where the mask is set, `other` where it is not.
#[inline(always)]
fn choose(mask: u64, v: f64, other: f64) -> f64 {
    f64::from_bits((v.to_bits() & mask) | (other.to_bits() & !mask))
}

/// A sample's coordinates under [`LANES`] transforms before their whole part is taken, and whether
/// each voxel is inside the volume (every bit set, or none).
struct Places {
    v: [[f64; LANES]; 3],
    inside: [u64; LANES],
}

/// The prior-to-source matrices of [`LANES`] transforms: the first three rows, an entry's lanes
/// together.
type Lanes = [[[f32; LANES]; 4]; 3];

/// `rows` as [`Lanes`], its last matrix again in the lanes left.
fn lanes(rows: &[[[f32; 4]; 4]]) -> Lanes {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| std::array::from_fn(|l| rows[l.min(rows.len() - 1)][r][c]))
    })
}

/// A sample's places: the rows' `float` sums, term by term, then `nint` but for its last step (the
/// whole part). `None` when one is not an `int`.
#[inline(always)]
fn places(m: &Lanes, at: [f32; 3], size: [f64; 3]) -> Option<Places> {
    let mut v = [[0f64; LANES]; 3];
    // (an axis' masks of its own, joined at the end: a mask narrowed in place becomes a store under
    // a mask, which some processors make one lane at a time)
    let mut whole = [[0u64; LANES]; 3];
    let mut within = [[0u64; LANES]; 3];
    let mask = |b: bool| u64::from(b).wrapping_neg();
    for k in 0..3 {
        let (v, m, whole, within) = (&mut v[k], &m[k], &mut whole[k], &mut within[k]);
        for l in 0..LANES {
            let f = 0.0 + at[0] * m[0][l] + at[1] * m[1][l] + at[2] * m[2][l] + m[3][l];
            let f = f64::from(f);
            let r = if f < 0.0 { f - 0.5 } else { f + 0.5 };
            v[l] = r;
            // (`&`: every comparison made, in lanes)
            whole[l] = mask((r > -2147483649.0) & (r < 2147483648.0));
            // (the whole part is at least 0 from just above -1, below the size below it)
            within[l] = mask((r > -1.0) & (r < size[k]));
        }
    }
    let mut inside = [0u64; LANES];
    let mut all = [0u64; LANES];
    for l in 0..LANES {
        inside[l] = within[0][l] & within[1][l] & within[2][l];
        all[l] = whole[0][l] & whole[1][l] & whole[2][l];
    }
    (all.iter().fold(u64::MAX, |a, b| a & b) == u64::MAX).then_some(Places { v, inside })
}

/// The means at some transforms, and each sample's voxel at the last of them that has it inside
/// the volume (what FreeSurfer leaves in the sample).
struct Scan<'a> {
    points: &'a Points,
    volume: Volume<'a>,
    clamp: f64,
    rows: &'a [[[f32; 4]; 4]],
}

/// [`Scan`]'s answer.
pub type Scanned = (Vec<f32>, Vec<Option<[i32; 3]>>);

impl Scan<'_> {
    /// The means of one group of transforms.
    #[inline(always)]
    fn means(&self, m: &Lanes) -> Option<[f32; LANES]> {
        let Volume { size, row, .. } = self.volume;
        let least = -self.clamp;
        let mut total = [0f64; LANES];
        for &(from, to) in &self.points.ranges {
            let mut sum = [0f64; LANES];
            for p in &self.points.all[from as usize..to as usize] {
                let Places { v, inside } = places(m, p.at, size)?;
                let mut at = [0u64; LANES];
                for l in 0..LANES {
                    // (exact: whole numbers far below 2^53)
                    let slice = whole_part(v[2][l]) * size[1] + whole_part(v[1][l]);
                    let n = slice * row + whole_part(v[0][l]);
                    at[l] = (choose(inside[l], n, 0.0) + BIG).to_bits() & 0x7fff_ffff;
                }
                let value = self.volume.values(&at);
                for l in 0..LANES {
                    let v = value[l] - p.mean;
                    let far = f64::from(v * v / p.variance);
                    let log_p = p.constant - 0.5 * far + p.prior;
                    let log_p = if log_p < least { least } else { log_p };
                    sum[l] += choose(inside[l], log_p, OUTSIDE_LOG_P);
                }
            }
            for l in 0..LANES {
                total[l] += sum[l];
            }
        }
        let n = self.points.all.len() as f32;
        Some(total.map(|t| t as f32 / n))
    }
}

impl Kernel for Scan<'_> {
    type Out = Option<Scanned>;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Option<Scanned> {
        let mut means = Vec::with_capacity(self.rows.len().next_multiple_of(LANES));
        for group in self.rows.chunks(LANES) {
            means.extend_from_slice(&self.means(&lanes(group))?);
            means.truncate(means.len() - (LANES - group.len()));
        }
        // the voxels left in the samples: nearly always the last transform's
        let mut last = vec![None; self.points.all.len()];
        let mut left = last.len();
        for group in self.rows.rchunks(LANES) {
            if left == 0 {
                break;
            }
            let m = lanes(group);
            for (p, last) in self.points.all.iter().zip(&mut last) {
                if last.is_some() {
                    continue;
                }
                let place = places(&m, p.at, self.volume.size)?;
                if let Some(l) = (0..group.len()).rev().find(|&l| place.inside[l] != 0) {
                    *last = Some(std::array::from_fn(|k| place.v[k][l] as i32));
                    left -= 1;
                }
            }
        }
        Some((means, last))
    }
}

/// [`larmorx_freesurfer_gca::samples::mean_log_p_pure`] at each of `rows`, on this thread: `None`
/// when one of its coordinates is not an `int` after rounding.
pub fn scan(
    points: &Points,
    volume: Volume,
    clamp: f64,
    rows: &[[[f32; 4]; 4]],
) -> Option<Scanned> {
    scan_at(wide::width(), points, volume, clamp, rows)
}

/// [`scan`] in the vectors of `width` (the tests').
pub fn scan_at(
    width: Width,
    points: &Points,
    volume: Volume,
    clamp: f64,
    rows: &[[[f32; 4]; 4]],
) -> Option<Scanned> {
    wide::run_at(
        width,
        Scan {
            points,
            volume,
            clamp,
            rows,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::whole_part;

    #[test]
    fn whole_parts() {
        for k in 0..70000 {
            for e in [0.0, 1e-9, 0.25, 0.5, 0.75, 1.0 - 1e-9] {
                let v = f64::from(k) + e;
                assert_eq!(whole_part(v), f64::from(v as i32), "{v}");
            }
        }
        for v in [
            -0.0,
            -1e-300,
            -0.25,
            -0.5,
            -0.75,
            -1.0 + 1e-12,
            2147483646.5,
        ] {
            assert_eq!(whole_part(v), f64::from(v as i32), "{v}");
        }
    }
}
