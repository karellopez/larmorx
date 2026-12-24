// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! A volume read with its values (`VolumeFile::readFile`, `NiftiIO::readData`,
//! `VolumeFile::interpolateValue`): every number in single precision, scaled in the 80 bits of C's
//! `long double`; the axes beyond the third count as one, of maps.

use std::path::Path;

use larmorx_core::x87::F80;
use rayon::prelude::*;

use super::binary::BinaryFile;
use super::extension::Extension;
use super::metadata::MetaData;
use super::nifti::Header;
use crate::Error;
use crate::fileinfo::check_readable;
use crate::log::Events;
use crate::maths::{Number, Vec3, X86};
use crate::qt::number::to_i32;
use crate::space::VolumeSpace;
use crate::spline::Spline;

/// The code of a CIFTI file's extension.
const CIFTI: i32 = 32;
/// More maps than this of one voxel are taken for a broken CIFTI file.
const MOST_OF_ONE_VOXEL: i64 = 10_000;
/// How many numbers are converted at a time.
const AT_A_TIME: usize = 1 << 16;

/// A volume with its values.
#[derive(Clone, Debug)]
pub(crate) struct SourceVolume {
    /// The metadata of its extension.
    pub metadata: MetaData,
    /// The file's name, for messages.
    pub file: String,
    pub space: VolumeSpace,
    /// The numbers of maps and of numbers a voxel has.
    pub maps: usize,
    pub components: usize,
    names: Vec<String>,
    /// For a volume of labels: each map's key for "no label".
    unassigned: Option<Vec<i32>>,
    /// The voxels of the first map's first component, of the next map's, and so on.
    values: Vec<f32>,
}

/// How values between the voxels' centres are found (`VolumeFile::InterpType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Interpolation {
    Enclosing,
    Trilinear,
    Cubic,
}

impl SourceVolume {
    /// Reads a volume file.
    pub fn read(dir: &Path, name: &str, events: &mut Events) -> Result<SourceVolume, Error> {
        check_readable(dir, name)?;
        let (header, mut input) = Header::open(dir, name, events)?;
        let volume = SourceVolume::from_file(&header, &mut input, name, events);
        input.close(events);
        volume
    }

    fn from_file(
        header: &Header,
        input: &mut BinaryFile,
        name: &str,
        events: &mut Events,
    ) -> Result<SourceVolume, Error> {
        if header.extensions.iter().any(|(code, _)| *code == CIFTI) {
            return Err(Error::data_file(
                name,
                "Cifti files cannot be used as volume files",
            ));
        }
        let mut dims = [1; 3];
        for (d, &given) in dims.iter_mut().zip(&header.dims) {
            *d = given;
        }
        let maps = header
            .dims
            .iter()
            .skip(3)
            .fold(1, |n: i64, &d| n.saturating_mul(d));
        if dims == [1; 3] && maps > MOST_OF_ONE_VOXEL {
            return Err(Error::data_file(
                name,
                "volume FOV is 1x1x1 voxel, with over 10,000 frames, which suggests a broken \
                 cifti file (no header extension)",
            ));
        }
        let space = VolumeSpace::new(dims, header.sform(events));
        let (components, _) = header.element();
        let size = |n: i64| usize::try_from(n).map_err(|_| Error::out_of_memory());
        let (voxels, maps) = (size(space.count())?, size(maps)?);
        let values = values(header, input, [voxels, maps, components], name)?;
        let extension = Extension::read(&header.extensions, events);
        Ok(SourceVolume {
            file: name.to_owned(),
            space,
            maps,
            components,
            names: (0..maps).map(|k| extension.name(k)).collect(),
            unassigned: extension
                .is_label()
                .then(|| (0..maps).map(|k| extension.unassigned(k)).collect()),
            metadata: extension.metadata,
            values,
        })
    }

    /// The name of a map.
    pub fn map_name(&self, map: usize) -> &str {
        &self.names[map]
    }

    /// The map a user names: by its number from 1, when the text is a whole number, else by its
    /// name (`getMapIndexFromNameOrNumber`).
    pub fn map_index(&self, text: &str) -> Option<usize> {
        match to_i32(text) {
            Some(n) => usize::try_from(n)
                .ok()
                .and_then(|n| n.checked_sub(1))
                .filter(|&k| k < self.maps),
            None => self.names.iter().position(|name| name == text),
        }
    }

    /// The voxels of one component of a map.
    pub fn frame(&self, map: usize, component: usize) -> &[f32] {
        let voxels = self.space.count() as usize;
        let at = voxels * (component * self.maps + map);
        &self.values[at..at + voxels]
    }

    /// Replaces the first three maps' values of each voxel, a vector: `new` gets the voxel's
    /// indices, its vector and its place in millimetres.
    pub fn displace(&mut self, new: impl Fn(Vec3, Vec3, Vec3) -> Vec3 + Sync) {
        let voxels = self.space.count() as usize;
        let space = &self.space;
        let (x, rest) = self.values.split_at_mut(voxels);
        let (y, z) = rest.split_at_mut(voxels);
        x.par_chunks_mut(AT_A_TIME)
            .zip(y.par_chunks_mut(AT_A_TIME))
            .zip(z.par_chunks_mut(AT_A_TIME))
            .enumerate()
            .for_each(|(part, ((x, y), z))| {
                for (k, ((x, y), z)) in x.iter_mut().zip(y).zip(z).enumerate() {
                    let voxel = space.voxel(part * AT_A_TIME + k);
                    let given = [*x, *y, *z];
                    [*x, *y, *z] = new(voxel.map(|v| v as f32), given, space.to_space(voxel));
                }
            });
    }

    /// What a place outside the volume has.
    fn outside(&self, map: usize) -> f32 {
        self.unassigned
            .as_ref()
            .map_or(0.0, |keys| keys[map] as f32)
    }

    /// Values between the voxels of one component of a map. A volume of one slice along any axis
    /// has only the enclosing voxel's.
    pub fn sampler(
        &self,
        map: usize,
        component: usize,
        how: Interpolation,
        events: &mut Events,
    ) -> Sampler<'_> {
        let frame = self.frame(map, component);
        let one_slice = self.space.dims.contains(&1);
        let mut spline = None;
        if how == Interpolation::Cubic {
            if !frame.iter().all(|v| v.is_finite()) {
                events.warning(format!(
                    "ignored non-numeric input value when calculating cubic splines in volume \
                     '{}', frame #{}",
                    self.file,
                    map + 1
                ));
            }
            if !one_slice {
                spline = Some(Spline::new(frame, self.space.dims.map(|d| d as usize)));
            }
        }
        Sampler {
            frame,
            space: &self.space,
            outside: self.outside(map),
            how: match spline {
                Some(spline) => How::Cubic(spline),
                None if one_slice || how == Interpolation::Enclosing => How::Enclosing,
                None => How::Trilinear,
            },
        }
    }
}

#[derive(Debug)]
enum How {
    Enclosing,
    Trilinear,
    Cubic(Spline),
}

/// The values between the voxels of a frame.
#[derive(Debug)]
pub(crate) struct Sampler<'a> {
    frame: &'a [f32],
    space: &'a VolumeSpace,
    outside: f32,
    how: How,
}

impl Sampler<'_> {
    /// The value at a place in voxels ([`VolumeSpace::to_index`]); `None` outside of the volume.
    #[inline(always)]
    pub fn inside(&self, index: Vec3) -> Option<f32> {
        let dims = self.space.dims;
        if let How::Enclosing = self.how {
            let voxel = index.map(|v| (0.5 + v).floor() as i64);
            return (!index.iter().any(|v| v.is_nan()) && self.space.holds(voxel))
                .then(|| self.frame[self.space.index(voxel)]);
        }
        // a hundredth of a voxel beyond the last centre is still inside
        let within = index.iter().zip(dims).all(|(v, d)| {
            let (low, high) = ((v + 0.01).floor(), (v - 0.01).ceil());
            low >= 0.0 && (low as i64) < d && high >= 0.0 && (high as i64) < d
        });
        if !within {
            return None;
        }
        Some(match &self.how {
            How::Cubic(spline) => spline.sample(index),
            _ => self.trilinear(index),
        })
    }

    /// The value at a place in voxels, or what the volume has outside.
    #[inline(always)]
    pub fn at(&self, index: Vec3) -> f32 {
        self.inside(index).unwrap_or(self.outside)
    }

    #[inline(always)]
    fn trilinear(&self, index: Vec3) -> f32 {
        let dims = self.space.dims;
        let low: [i64; 3] =
            std::array::from_fn(|i| (index[i].floor() as i64).max(0).min(dims[i] - 2));
        let part: Vec3 = std::array::from_fn(|i| index[i] - low[i] as f32);
        let at = self.space.index(low);
        let value = self.between::<f32>(at, part);
        if value.is_nan() {
            self.between::<X86<f32>>(at, part)
        } else {
            value
        }
    }

    /// The value between eight voxels, the first one at `at`.
    #[inline(always)]
    fn between<N: Number>(&self, at: usize, part: Vec3) -> f32 {
        let [nx, ny, _] = self.space.dims.map(|d| d as usize);
        let (after, before) = (part.map(N::of), part.map(|v| N::of(1.0 - v)));
        let along_x = |at: usize| {
            let v = &self.frame[at..at + 2];
            before[0] * N::of(v[0]) + after[0] * N::of(v[1])
        };
        let along_y = |at: usize| before[1] * along_x(at) + after[1] * along_x(at + nx);
        (before[2] * along_y(at) + after[2] * along_y(at + nx * ny)).single()
    }
}

// ---- the values --------------------------------------------------------------------------------

/// Reads all values, a map at a time, and turns those of one map while the next is read.
fn values(
    header: &Header,
    input: &mut BinaryFile,
    [voxels, maps, components]: [usize; 3],
    name: &str,
) -> Result<Vec<f32>, Error> {
    let (_, bytes) = header.element();
    let all = voxels
        .checked_mul(components)
        .and_then(|n| n.checked_mul(maps))
        .ok_or_else(Error::out_of_memory)?;
    let mut values: Vec<f32> = Vec::new();
    values
        .try_reserve_exact(all)
        .map_err(|_| Error::out_of_memory())?;
    values.resize(all, 0.0);
    let one_map = voxels * components;
    // (small maps are read several at once)
    let together = (AT_A_TIME * 4 / one_map).clamp(1, maps);
    let raw = |maps: usize| -> Result<Vec<u8>, Error> {
        let size = (one_map * maps)
            .checked_mul(bytes)
            .ok_or_else(Error::out_of_memory)?;
        let mut raw = Vec::new();
        raw.try_reserve_exact(size)
            .map_err(|_| Error::out_of_memory())?;
        raw.resize(size, 0);
        Ok(raw)
    };
    let mut reading = raw(together)?;
    let mut turning = if maps > together {
        raw(together)?
    } else {
        Vec::new()
    };
    let decode = Decoder::new(header);
    input.seek(header.data_offset())?;
    let failed = |_| Error::new(format!("error while reading from nifti file '{name}'"));
    let mut read = |first: usize, into: &mut Vec<u8>| -> Result<usize, Error> {
        let some = together.min(maps - first.min(maps));
        if some > 0 {
            input
                .read(&mut into[..some * one_map * bytes])
                .map_err(failed)?;
        }
        Ok(some)
    };
    let mut first = 0;
    let mut some = read(0, &mut reading)?;
    if components == 1 {
        let mut rest = &mut values[..];
        while some > 0 {
            std::mem::swap(&mut reading, &mut turning);
            let (out, after) = rest.split_at_mut(some * one_map);
            rest = after;
            first += some;
            let done = &turning[..some * one_map * bytes];
            let (next, ()) = rayon::join(|| read(first, &mut reading), || decode.all(done, out));
            some = next?;
        }
        return Ok(values);
    }
    let mut mixed = vec![0.0; one_map];
    while some > 0 {
        for (k, raw) in reading.chunks(one_map * bytes).take(some).enumerate() {
            decode.all(raw, &mut mixed);
            for c in 0..components {
                let at = voxels * (c * maps + first + k);
                for (v, m) in values[at..at + voxels]
                    .iter_mut()
                    .zip(mixed.chunks(components))
                {
                    *v = m[c];
                }
            }
        }
        first += some;
        some = read(first, &mut reading)?;
    }
    Ok(values)
}

/// Turns the bytes of a type into numbers (`NiftiIO::convertRead`).
struct Decoder {
    datatype: i16,
    swapped: bool,
    scaling: Option<(f64, f64)>,
    bytes: usize,
}

/// A stored number: what it is as a `float`, and exactly.
trait Stored<const N: usize>: Copy {
    /// From its bytes, the lowest first.
    fn from_bytes(bytes: [u8; N]) -> Self;
    /// Itself in single precision.
    fn single(self) -> f32;
    /// Itself in the 80 bits of `long double`.
    fn exact(self) -> F80;
    /// Itself as a `double`, when that is exact.
    fn double(self) -> Option<f64>;
}

macro_rules! stored {
    ($t:ty, $n:literal, $exact:expr, $double:expr) => {
        impl Stored<$n> for $t {
            #[inline(always)]
            fn from_bytes(bytes: [u8; $n]) -> $t {
                <$t>::from_le_bytes(bytes)
            }
            #[inline(always)]
            fn single(self) -> f32 {
                self as f32
            }
            #[inline(always)]
            fn exact(self) -> F80 {
                $exact(self)
            }
            #[inline(always)]
            fn double(self) -> Option<f64> {
                $double(self)
            }
        }
    };
}
stored!(u8, 1, |v| F80::from_i64(i64::from(v)), |v| Some(f64::from(
    v
)));
stored!(i8, 1, |v| F80::from_i64(i64::from(v)), |v| Some(f64::from(
    v
)));
stored!(u16, 2, |v| F80::from_i64(i64::from(v)), |v| Some(
    f64::from(v)
));
stored!(i16, 2, |v| F80::from_i64(i64::from(v)), |v| Some(
    f64::from(v)
));
stored!(u32, 4, |v| F80::from_i64(i64::from(v)), |v| Some(
    f64::from(v)
));
stored!(i32, 4, |v| F80::from_i64(i64::from(v)), |v| Some(
    f64::from(v)
));
stored!(u64, 8, F80::from_u64, |_| None);
stored!(i64, 8, F80::from_i64, |_| None);
stored!(f32, 4, F80::from_f32, |v| Some(f64::from(v)));
stored!(f64, 8, F80::from_f64, Some);

/// C's `long double` in its 16 bytes.
#[derive(Clone, Copy)]
struct Long(F80);

impl Stored<16> for Long {
    fn from_bytes(bytes: [u8; 16]) -> Long {
        let mut ten = [0; 10];
        ten.copy_from_slice(&bytes[..10]);
        Long(F80::from_le_bytes(ten))
    }
    fn single(self) -> f32 {
        self.0.to_f32()
    }
    fn exact(self) -> F80 {
        self.0
    }
    fn double(self) -> Option<f64> {
        None
    }
}

impl Decoder {
    fn new(header: &Header) -> Decoder {
        Decoder {
            datatype: header.datatype,
            swapped: header.swapped,
            scaling: header.scaling(),
            bytes: header.element().1,
        }
    }

    /// Turns `raw` into as many numbers as `out` takes.
    fn all(&self, raw: &[u8], out: &mut [f32]) {
        out.par_chunks_mut(AT_A_TIME)
            .zip(raw.par_chunks(AT_A_TIME * self.bytes))
            .for_each(|(out, raw)| match self.datatype {
                2 | 128 => self.each::<u8, 1>(raw, out),
                256 => self.each::<i8, 1>(raw, out),
                512 => self.each::<u16, 2>(raw, out),
                4 => self.each::<i16, 2>(raw, out),
                768 => self.each::<u32, 4>(raw, out),
                8 => self.each::<i32, 4>(raw, out),
                1280 => self.each::<u64, 8>(raw, out),
                1024 => self.each::<i64, 8>(raw, out),
                16 | 32 => self.each::<f32, 4>(raw, out),
                64 | 1792 => self.each::<f64, 8>(raw, out),
                _ => self.each::<Long, 16>(raw, out),
            });
    }

    #[inline(always)]
    fn each<T: Stored<N>, const N: usize>(&self, raw: &[u8], out: &mut [f32]) {
        let raw = raw.as_chunks::<N>().0;
        match (self.swapped, self.scaling) {
            (false, None) => {
                for (o, b) in out.iter_mut().zip(raw) {
                    *o = T::from_bytes(*b).single();
                }
            }
            (false, Some(scaling)) => {
                for (o, b) in out.iter_mut().zip(raw) {
                    *o = scaled(T::from_bytes(*b), scaling);
                }
            }
            (true, scaling) => {
                for (o, b) in out.iter_mut().zip(raw) {
                    let mut b = *b;
                    b.reverse();
                    let v = T::from_bytes(b);
                    *o = scaling.map_or_else(|| v.single(), |s| scaled(v, s));
                }
            }
        }
    }
}

/// `(float)(offset + slope * (long double)v)`. In double precision when that settles it: the two
/// ways differ by less than the last bit but one of the larger term, and both ends of twice that
/// round to one `float`.
#[inline(always)]
fn scaled<T: Stored<N>, const N: usize>(v: T, (slope, offset): (f64, f64)) -> f32 {
    if let Some(v) = v.double() {
        let part = slope * v;
        let sum = offset + part;
        let room = (part.abs() + sum.abs()) * f64::from_bits(0x3cc0_0000_0000_0000);
        let (low, high) = ((sum - room) as f32, (sum + room) as f32);
        if low.to_bits() == high.to_bits()
            && sum.is_finite()
            && room.is_finite()
            && (part.abs() > 1e-290 || v == 0.0)
        {
            return low;
        }
    }
    exactly(v.exact(), slope, offset)
}

#[cold]
#[inline(never)]
fn exactly(v: F80, slope: f64, offset: f64) -> f32 {
    (F80::from_f64(offset) + F80::from_f64(slope) * v).to_f32()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_values_are_those_of_eighty_bits() {
        let mut state = 5u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            state >> 11
        };
        let mut both = 0;
        for k in 0..200_000 {
            let bits = next();
            let slope = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1010 + next() % 20) << 52);
            let v = next() as i16;
            // offsets that cancel, and whole ones that put sums halfway between two floats
            let offset = match k % 4 {
                0 => 0.0,
                1 => -slope * f64::from(v),
                2 => (next() % 4096) as f64 * 0.5 - 300.0,
                _ => f64::from(f32::from_bits(next() as u32 & 0x4fff_ffff)),
            };
            let slope = if k % 8 > 4 {
                slope as f32 as f64
            } else {
                slope
            };
            let want = exactly(F80::from_i64(i64::from(v)), slope, offset);
            both += 1;
            assert_eq!(
                scaled(v, (slope, offset)).to_bits(),
                want.to_bits(),
                "{v} {slope} {offset}"
            );
        }
        assert_eq!(both, 200_000);
        assert_eq!(scaled(-0.0f32, (2.0, 0.0)).to_bits(), 0);
        assert_eq!(scaled(1e-40f32, (-1e-300, 0.0)).to_bits(), 0x8000_0000);
        assert!(scaled(f32::NAN, (2.0, 1.0)).is_nan());
    }
}
