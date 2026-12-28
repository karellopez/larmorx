// SPDX-License-Identifier: Apache-2.0
//! The voxels of a whole volume in the memory's order, as `MRIgetVoxVal` and `MRIsetVoxVal` give
//! and take them (`specs/freesurfer-mri.md` §5), many at a time.

use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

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

    /// Values of bytes that hold voxels of one of [`Values::of`]'s kinds.
    pub fn from_bytes(kind: i32, bytes: &'a [u8]) -> Self {
        let size = match kind {
            types::UCHAR => 1,
            types::SHORT | types::USHRT => 2,
            _ => 4,
        };
        Self { bytes, kind, size }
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

/// A volume's frame to read any part of, whatever its type.
pub struct Reading<'a> {
    values: Option<Values<'a>>,
    /// The frame's first voxel, or its voxels where they are not read many at a time.
    start: usize,
    /// Voxels of the frame.
    count: usize,
    floats: Vec<f32>,
}

impl<'a> Reading<'a> {
    /// Voxels of the frame.
    pub fn count(&self) -> usize {
        self.count
    }

    /// (A frame the volume does not have: what the library makes of it.)
    pub fn of(p: &mut Process, m: &'a Mri, f: i32) -> Result<Self, Stop> {
        let values = Values::of(m).filter(|_| (0..m.nframes).contains(&f));
        let floats = match values {
            Some(_) => Vec::new(),
            None => one_by_one(p, m, f)?,
        };
        Ok(Self {
            values,
            start: f.max(0) as usize * m.vox_per_vol as usize,
            count: m.vox_per_vol as usize,
            floats,
        })
    }

    /// A frame of these values (a complex volume's real or imaginary parts).
    pub fn of_floats(floats: Vec<f32>) -> Self {
        Self {
            values: None,
            start: 0,
            count: floats.len(),
            floats,
        }
    }

    /// The values from the `k`th voxel of the frame on.
    pub fn read(&self, k: usize, to: &mut [f32]) {
        match &self.values {
            Some(values) => values.read(self.start + k, to),
            None => to.copy_from_slice(&self.floats[k..k + to.len()]),
        }
    }

    /// The frame's voxels where they are bytes.
    pub fn bytes(&self) -> Option<&'a [u8]> {
        let values = self.values.as_ref()?;
        (values.kind == types::UCHAR).then(|| &values.bytes[self.start..][..self.count])
    }

    /// Whether every value of the frame is as `is` asks.
    pub fn all_of(&self, threads: usize, is: impl Fn(f32) -> bool + Sync) -> bool {
        let pieces = self.count.div_ceil(PIECE);
        crate::segmentation::parallel(threads, || {
            (0..pieces).into_par_iter().all(|k| {
                let mut values = [0f32; PIECE];
                let values = &mut values[..PIECE.min(self.count - k * PIECE)];
                self.read(k * PIECE, values);
                values.iter().fold(true, |all, &v| all & is(v))
            })
        })
    }

    pub fn at(&self, k: usize) -> f32 {
        let mut v = [0.0];
        self.read(k, &mut v);
        v[0]
    }
}

/// What `each` makes of a frame's values, a piece at a time with the place of its first, on `threads`
/// threads: read by `MRIgetVoxVal`, stored by `MRIsetVoxVal` into the same voxels.
pub fn change(
    p: &mut Process,
    m: &mut Mri,
    f: i32,
    threads: usize,
    each: impl Fn(usize, &mut [f32]) + Sync,
) -> Result<(), Stop> {
    let (w, h) = (m.geom.width as usize, m.geom.height as usize);
    let (count, size, kind) = (m.vox_per_vol as usize, m.bytes_per_vox as usize, m.kind);
    let left = std::sync::Mutex::new(Vec::new());
    if Values::of(m).is_some() && (0..m.nframes).contains(&f) {
        let start = f as usize * count * size;
        if let Some(bytes) = m.voxels.as_deref_mut() {
            in_pieces_of(
                threads,
                size,
                &mut bytes[start..start + count * size],
                |k, piece| {
                    let mut values = [0f32; PIECE];
                    let values = &mut values[..piece.len() / size];
                    Values::from_bytes(kind, piece).read(0, values);
                    each(k, values);
                    let odd = encode_all(kind, values, piece);
                    if let (false, Ok(mut left)) = (odd.is_empty(), left.lock()) {
                        left.extend(odd.into_iter().map(|(i, v)| (k + i, v)));
                    }
                },
            );
        }
    } else {
        let mut values = one_by_one(p, m, f)?;
        for (k, piece) in values.chunks_mut(PIECE).enumerate() {
            each(k * PIECE, piece);
        }
        left.lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(values.into_iter().enumerate());
    }
    let mut left = left.into_inner().unwrap_or_default();
    left.sort_unstable_by_key(|&(k, _)| k);
    for (k, v) in left {
        let [x, y, z] = [k % w, k / w % h, k / w / h].map(|n| n as i32);
        p.mri_set_vox_val(m, x, y, z, f, v, 0)?;
    }
    Ok(())
}

/// `each` on every [`PIECE`] voxels of `size` bytes, with the place of the first.
fn in_pieces_of(
    threads: usize,
    size: usize,
    bytes: &mut [u8],
    each: impl Fn(usize, &mut [u8]) + Sync,
) {
    let one = |(k, piece): (usize, &mut [u8])| each(k * PIECE, piece);
    crate::segmentation::parallel(threads, || {
        bytes.par_chunks_mut(PIECE * size).enumerate().for_each(one);
    });
}

/// A volume of that type and those frames on another's grid, with its header: every voxel 0.
pub fn like(p: &mut Process, m: &Mri, kind: i32, frames: i32) -> Result<Mri, Stop> {
    let g = &m.geom;
    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, kind, frames)?;
    p.mri_copy_header(m, Some(&mut out))?;
    p.copy_pulse_parameters(m, &mut out);
    Ok(out)
}

fn one_by_one(p: &mut Process, m: &Mri, f: i32) -> Result<Vec<f32>, Stop> {
    let g = &m.geom;
    let mut out = Vec::with_capacity(m.vox_per_vol as usize);
    for z in 0..g.depth {
        for y in 0..g.height {
            for x in 0..g.width {
                out.push(p.mri_get_vox_val(m, x, y, z, f, 0)?);
            }
        }
    }
    Ok(out)
}

/// The voxels of one frame by `MRIgetVoxVal`, in the memory's order, read on `threads` threads.
pub fn frame(p: &mut Process, m: &Mri, f: i32, threads: usize) -> Result<Vec<f32>, Stop> {
    let from = Reading::of(p, m, f)?;
    if from.values.is_none() {
        return Ok(from.floats);
    }
    let mut out = vec![0f32; m.vox_per_vol as usize];
    in_pieces(threads, &mut out, |k, piece| from.read(k, piece));
    Ok(out)
}

/// Stores a frame's values by `MRIsetVoxVal`, a piece of `piece` voxels at a time on `threads`
/// threads: `value` gives the values from a place in the memory's order on, with what `work` makes
/// for each thread.
pub fn store<S>(
    p: &mut Process,
    m: &mut Mri,
    f: i32,
    (threads, piece): (usize, usize),
    work: impl Fn() -> S + Sync,
    value: impl Fn(&mut S, usize, &mut [f32]) + Sync,
) -> Result<(), Stop> {
    let (w, h) = (m.geom.width as usize, m.geom.height as usize);
    let (count, size, kind) = (m.vox_per_vol as usize, m.bytes_per_vox as usize, m.kind);
    let start = f as usize * count * size;
    // the places whose values the library stores: those that are not finite, or too large
    let left = std::sync::Mutex::new(Vec::new());
    if let Some(bytes) = m.voxels.as_deref_mut() {
        let one = |(values, work): &mut (Vec<f32>, S), k: usize, bytes: &mut [u8]| {
            values.resize(bytes.len() / size, 0.0);
            value(work, k * piece, values);
            let mut odd = encode_all(kind, values, bytes);
            if let (false, Ok(mut left)) = (odd.is_empty(), left.lock()) {
                left.extend(odd.drain(..).map(|(i, v)| (k * piece + i, v)));
            }
        };
        let bytes = &mut bytes[start..start + count * size];
        let new = || (Vec::new(), work());
        let done = threads > 1
            && larmorx_core::parallel::with_threads(threads, || {
                let pieces = bytes.par_chunks_mut(piece * size).enumerate();
                pieces.for_each_init(new, |work, (k, bytes)| one(work, k, bytes));
            })
            .is_ok();
        if !done {
            let mut work = new();
            let pieces = bytes.chunks_mut(piece * size).enumerate();
            pieces.for_each(|(k, bytes)| one(&mut work, k, bytes));
        }
    }
    let mut left = left.into_inner().unwrap_or_default();
    left.sort_unstable_by_key(|&(k, _)| k);
    for (k, v) in left {
        let [x, y, z] = [k % w, k / w % h, k / w / h].map(|n| n as i32);
        p.mri_set_vox_val(m, x, y, z, f, v, 0)?;
    }
    Ok(())
}

/// [`encode`] of many values: those it leaves, with their places.
pub fn encode_all(kind: i32, values: &[f32], bytes: &mut [u8]) -> Vec<(usize, f32)> {
    let finite = values.iter().fold(true, |all, v| all & v.is_finite());
    match kind {
        types::UCHAR if finite => {
            for (to, &v) in bytes.iter_mut().zip(values) {
                *to = to_byte(v);
            }
            return Vec::new();
        }
        types::INT if finite && values.iter().fold(true, |all, v| all & (v.abs() < 2e9)) => {
            for (to, &v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
                let v = f64::from(v);
                *to = ((v + 0.5f64.copysign(v)) as i32).to_le_bytes();
            }
            return Vec::new();
        }
        types::FLOAT if finite => {
            for (to, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
                *to = v.to_le_bytes();
            }
            return Vec::new();
        }
        _ => {}
    }
    let size = bytes.len() / values.len().max(1);
    let mut left = Vec::new();
    for (i, (&v, to)) in values.iter().zip(bytes.chunks_exact_mut(size)).enumerate() {
        match encode(kind, v) {
            Some(b) => to.copy_from_slice(&b[..size]),
            None => left.push((i, v)),
        }
    }
    left
}

/// `each` on every piece of [`PIECE`] items, with the place of its first, on `threads` threads.
pub fn in_pieces<T: Send>(threads: usize, items: &mut [T], each: impl Fn(usize, &mut [T]) + Sync) {
    let serial = |items: &mut [T]| {
        let pieces = items.chunks_mut(PIECE).enumerate();
        pieces.for_each(|(k, piece)| each(k * PIECE, piece));
    };
    if threads <= 1 {
        return serial(items);
    }
    let done = larmorx_core::parallel::with_threads(threads, || {
        let pieces = items.par_chunks_mut(PIECE).enumerate();
        pieces.for_each(|(k, piece)| each(k * PIECE, piece));
    });
    if done.is_err() {
        // (no threads to be had: the same on this one)
        serial(items);
    }
}

/// The voxels of one piece of a volume's work.
pub const PIECE: usize = 4096;

/// `MRIsetVoxVal` of a value into a byte: kept within 0 and 255, rounded half up (0 for a NaN).
#[inline]
pub fn to_byte(v: f32) -> u8 {
    // (these comparisons, unlike a cast to a byte, take many values at a time)
    let v = f64::from(v) + 0.5;
    let v = if v > 0.0 { v } else { 0.0 };
    let v = if v < 255.0 { v } else { 255.0 };
    v as i32 as u8
}

/// `MRIsetVoxVal` of a finite value: the voxel's bytes, the first ones of four. None for the types
/// [`Values::of`] does not read, and for a number that no `int` holds.
pub fn encode(kind: i32, v: f32) -> Option<[u8; 4]> {
    if !v.is_finite() {
        return None;
    }
    // rounded half away from 0
    let rounded = |low: f32, high: f32| {
        let v = f64::from(v.clamp(low, high));
        (v + 0.5f64.copysign(v)) as i32
    };
    Some(match kind {
        types::UCHAR => [to_byte(v), 0, 0, 0],
        types::SHORT => rounded(-32768.0, 32767.0).to_le_bytes(),
        types::USHRT => rounded(0.0, 65535.0).to_le_bytes(),
        types::INT if v.abs() < 2_147_483_648.0 => rounded(-f32::MAX, f32::MAX).to_le_bytes(),
        types::FLOAT => v.to_le_bytes(),
        _ => return None,
    })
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
