// SPDX-License-Identifier: Apache-2.0
//! `mri_info`'s answers from the voxels (`specs/mri_info.md` §3.2, 16 to 19): `--voxvolsum`,
//! `--entropy`, `--stats` and `--voxel`.

use larmorx_core::defects::FS_1153;
use larmorx_core::x87::F80;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::widen;
use larmorx_fs_core::{Process, Stop};

use crate::text::{doubles, floats, long_double};

/// The voxels whose values `MRIgetVoxVal` gives without a message, in the memory's order.
struct Values<'a> {
    bytes: &'a [u8],
    kind: i32,
    size: usize,
}

impl Values<'_> {
    /// None for a volume without voxels, and for the types without a single number (complex,
    /// tensor, ...) or that no program meets (long), which are then read voxel by voxel.
    fn of(m: &Mri) -> Option<Values<'_>> {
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

    fn count(&self) -> usize {
        self.bytes.len() / self.size
    }

    /// The values from the `start`th on.
    fn read(&self, start: usize, to: &mut [f32]) {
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
    fn pieces(&self, range: std::ops::Range<usize>, mut take: impl FnMut(&[f32])) {
        let mut piece = [0f32; 1024];
        for start in range.clone().step_by(piece.len()) {
            let piece = &mut piece[..(range.end - start).min(1024)];
            self.read(start, piece);
            take(piece);
        }
    }
}

/// `--voxvolsum`: the sum of every voxel in `long double`, column by column (the frame changes
/// fastest), times the three voxel sizes.
pub(super) fn voxel_sum(p: &mut Process, m: &Mri) -> Result<Vec<u8>, Stop> {
    let sum = match Values::of(m) {
        Some(v) => exact_sum(&v).unwrap_or_else(|| ordered_sum(m, &v)),
        None => {
            let mut sum = F80::ZERO;
            for x in 0..m.geom.width {
                for y in 0..m.geom.height {
                    for z in 0..m.geom.depth {
                        for f in 0..m.nframes {
                            sum += F80::from_f32(p.mri_get_vox_val(m, x, y, z, f, 0)?);
                        }
                    }
                }
            }
            sum
        }
    };
    let g = &m.geom;
    let volume = [g.xsize, g.ysize, g.zsize]
        .iter()
        .fold(sum, |s, &size| s * F80::from_f32(size));
    Ok(format!("{}\n", long_double(volume)).into_bytes())
}

/// The sum when 64 bits hold it and every partial sum exactly, whatever the order: every number
/// is then a multiple of one power of two, and the sum of their magnitudes less than 2^63 of it.
fn exact_sum(v: &Values<'_>) -> Option<F80> {
    // the power of two is that of the lowest digit set in any number
    let (mut low, mut size, mut finite) = (i32::MAX, 0.0f64, true);
    let whole = v.kind != types::FLOAT;
    v.pieces(0..v.count(), |piece| {
        size += piece.iter().map(|x| f64::from(x.abs())).sum::<f64>();
        if whole {
            return;
        }
        for x in piece {
            let bits = x.to_bits();
            let field = (bits >> 23 & 0xff) as i32;
            let digits = bits & 0x7f_ffff | u32::from(field > 0) << 23;
            finite &= field != 0xff;
            if digits != 0 {
                low = low.min(field.max(1) - 150 + digits.trailing_zeros() as i32);
            }
        }
    });
    if whole {
        low = 0;
    }
    if !finite {
        return None;
    }
    if low == i32::MAX {
        // zeros only: the sum from +0 stays +0
        return Some(F80::ZERO);
    }
    let unit = 2f64.powi(low);
    if size / unit >= 9e18 {
        return None;
    }
    let mut sum = 0i64;
    v.pieces(0..v.count(), |piece| {
        sum += piece
            .iter()
            .map(|&x| (f64::from(x) / unit) as i64)
            .sum::<i64>();
    });
    Some(F80::from_i64(sum) * F80::from_f64(unit))
}

/// The sum in FreeSurfer's order, the voxels of 16 columns gathered at a time.
fn ordered_sum(m: &Mri, v: &Values<'_>) -> F80 {
    const COLUMNS: usize = 16;
    let [w, h, d] = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n as usize);
    let per_column = h * d * m.nframes as usize;
    let mut block = vec![0f32; COLUMNS.min(w) * per_column];
    let mut sum = F80::ZERO;
    for x in (0..w).step_by(COLUMNS) {
        let columns = COLUMNS.min(w - x);
        let mut row = [0f32; COLUMNS];
        for i in 0..per_column {
            v.read(i * w + x, &mut row[..columns]);
            let (y, z, f) = (i % h, i / h % d, i / h / d);
            let to = (y * d + z) * m.nframes as usize + f;
            for (k, &value) in row[..columns].iter().enumerate() {
                block[k * per_column + to] = value;
            }
        }
        for &value in &block[..columns * per_column] {
            sum += F80::from_f32(value);
        }
    }
    sum
}

/// `--entropy`: that of the volume's histogram of 256 bins.
pub(super) fn entropy(p: &mut Process, m: &Mri) -> Result<Vec<u8>, Stop> {
    let h = match Values::of(m).and_then(|v| histogram(p, &v)) {
        Some(h) => h,
        None => p.mri_histogram(m, 256)?,
    };
    Ok(doubles("%f\n", &[p.histo_get_entropy(&h)]))
}

/// `MRIhistogram(m, 256)` of numbers that all fall in its bins (none: the library's own answers).
fn histogram(p: &mut Process, v: &Values<'_>) -> Option<Histogram> {
    const BINS: usize = 256;
    let (mut lo, mut hi, mut finite) = (10_000.0f32, -10_000.0f32, true);
    v.pieces(0..v.count(), |piece| {
        for &x in piece {
            finite &= x.is_finite();
            lo = if x < lo { x } else { lo };
            hi = if x > hi { x } else { hi };
        }
    });
    if !finite {
        return None;
    }
    let top = if hi == lo { 255.0 } else { hi };
    let mut h = match p.histo_init(None, BINS as i32, widen(lo), widen(top)) {
        Ok(Returned::New(h)) => h,
        _ => return None,
    };
    let mut counts = [0u64; BINS + 1];
    v.pieces(0..v.count(), |piece| {
        let mut bins = [0u32; 1024];
        for (b, &x) in bins.iter_mut().zip(piece) {
            // (every number is at least `lo`: `nint` adds a half and cuts)
            *b = (f64::from((x - lo) / h.bin_size) + 0.5) as u32;
        }
        for &b in &bins[..piece.len()] {
            counts[(b as usize).min(BINS)] += 1;
        }
    });
    if counts[BINS] > 0 || !h.bin_size.is_normal() {
        return None;
    }
    for (b, &n) in counts[..BINS].iter().enumerate() {
        // a count in single precision stops growing at 2^24
        h.set_count(b as i32, n.min(1 << 24) as f32);
    }
    Some(h)
}

/// `--stats`: each frame's least and greatest value and its mean.
pub(super) fn stats(p: &mut Process, m: &Mri) -> Result<Vec<u8>, Stop> {
    let g = &m.geom;
    let voxels = i64::from(g.width) * i64::from(g.height) * i64::from(g.depth);
    let wrapped = voxels as i32;
    let mut count = voxels as f64;
    if i64::from(wrapped) != voxels {
        if p.mode().reproduce() {
            count = f64::from(wrapped);
            p.note(&FS_1153, "the count of voxels in 32 bits");
        } else {
            p.note(&FS_1153, "the count of voxels in 64 bits");
        }
    }
    let all = Values::of(m);
    let mut text = Vec::new();
    for f in 0..m.nframes {
        let first = p.mri_get_vox_val(m, 0, 0, 0, f, 0)?;
        let (mut least, mut greatest, mut sum) = (first, first, 0.0f64);
        let mut take = |v: f32| {
            least = if v < least { v } else { least };
            greatest = if v > greatest { v } else { greatest };
            sum += widen(v);
        };
        match &all {
            Some(v) => {
                let n = m.vox_per_vol as usize;
                let start = f as usize * n;
                v.pieces(start..start + n, |piece| {
                    piece.iter().copied().for_each(&mut take)
                });
            }
            None => {
                for z in 0..g.depth {
                    for y in 0..g.height {
                        for x in 0..g.width {
                            take(p.mri_get_vox_val(m, x, y, z, f, 0)?);
                        }
                    }
                }
            }
        }
        text.extend(format!("frame {f}:  ").bytes());
        let of = [widen(least), widen(greatest), sum / count];
        text.extend(doubles("min %f  max %f  mean %f\n", &of));
    }
    Ok(text)
}

/// `--voxel c r s`: the voxel's value in every frame.
pub(super) fn voxel(p: &mut Process, m: &Mri, at: [i32; 3]) -> Result<Vec<u8>, Stop> {
    let [c, r, s] = at;
    let mut text = Vec::new();
    for f in 0..m.nframes {
        let v = p.mri_get_vox_val(m, c, r, s, f, 0)?;
        if m.kind == types::FLOAT_COMPLEX {
            let imaginary = p.mri_get_vox_val(m, c, r, s, f, 1)?;
            text.extend(format!("[{c} {r} {s} {f}] ").bytes());
            text.extend(floats("real = %f, imag = %f\n", &[v, imaginary]));
        } else {
            text.extend(floats("%f\n", &[v]));
        }
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact(v: &[f32]) -> Option<F80> {
        let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        exact_sum(&Values {
            bytes: &bytes,
            kind: types::FLOAT,
            size: 4,
        })
    }

    fn in_turn(v: &[f32]) -> F80 {
        v.iter().fold(F80::ZERO, |s, &x| s + F80::from_f32(x))
    }

    #[test]
    fn exact_sums_are_the_sums_in_order() {
        let mut x = 1u32;
        let mut next = move || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            x >> 8
        };
        let sets: [Vec<f32>; 4] = [
            (0..999).map(|_| next() as f32 / 64.0 - 1e5).collect(),
            (0..999).map(|_| (next() % 511) as f32 - 255.0).collect(),
            vec![0.0, -0.0],
            vec![1.5e-45, -4.2e-45, 0.0],
        ];
        for v in &sets {
            let sum = exact(v).expect("an exact sum");
            assert_eq!(sum.to_bits(), in_turn(v).to_bits(), "{:?}", &v[..2]);
        }
        assert!(exact(&[1e30, 1e-30]).is_none() && exact(&[f32::NAN]).is_none());
    }
}
