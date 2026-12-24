// SPDX-License-Identifier: Apache-2.0
//! Volumes with their values, as Workbench reads them from NIfTI files (`specs/wb-command.md` §9.1).

use std::path::Path;

use larmorx_core::x87::F80;
use rayon::prelude::*;

use crate::caret::Caret;
use crate::matrix::Matrix;
use crate::metadata::PROVENANCE;
use crate::nifti::{Body, Header};
use crate::report::{Failure, Report};

/// Where a volume's voxels are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub dims: [usize; 3],
    /// From a voxel's indices to its middle in millimetres.
    pub matrix: Matrix,
}

impl Grid {
    /// How many voxels there are.
    pub fn voxels(&self) -> usize {
        self.dims.iter().product()
    }

    /// Whether another grid is this one: as many voxels, and matrices whose numbers differ by less than a
    /// thousandth.
    pub fn same(&self, other: &Grid) -> bool {
        let near =
            |a: f32, b: f32| a == b || (a != 0.0 && b != 0.0 && a / b >= 0.999 && b / a >= 0.999);
        self.dims == other.dims
            && (0..3).all(|r| (0..4).all(|c| near(self.matrix[r][c], other.matrix[r][c])))
    }
}

/// A volume: one or more maps, each with one or more components, a value for each voxel.
#[derive(Clone, Debug)]
pub struct Volume {
    /// Its file's name as it was given, for messages.
    pub name: String,
    pub grid: Grid,
    /// The maps' names.
    pub maps: Vec<String>,
    /// Values a voxel has in a map: 3 for colours, 2 for complex numbers.
    pub components: usize,
    /// Frame after frame, the components of a map one behind the other; in a frame the first index runs
    /// fastest.
    pub values: Vec<f32>,
    /// Each map's value where there is none: 0, or a volume of labels' key for that.
    pub nothing: Vec<f32>,
    /// How its file was made, when the file says so.
    pub provenance: Option<String>,
}

impl Volume {
    /// Frames: components of maps.
    pub fn frames(&self) -> usize {
        self.maps.len() * self.components
    }

    /// A frame's values.
    pub fn frame(&self, frame: usize) -> &[f32] {
        let n = self.grid.voxels();
        &self.values[frame * n..(frame + 1) * n]
    }

    /// The map that a text means: a whole number is its number from 1, another text its name.
    pub fn map(&self, text: &str) -> Option<usize> {
        match crate::numbers::to_i32(text) {
            Some(n) => usize::try_from(n)
                .ok()?
                .checked_sub(1)
                .filter(|&m| m < self.maps.len()),
            None => self.maps.iter().position(|m| m == text),
        }
    }

    /// Reads the file `name`; `path`: where it is.
    pub fn read(name: &str, path: &Path, report: &mut Report) -> Result<Volume, Failure> {
        let (mut header, mut body) = Header::open(name, path, report)?;
        if header.cifti {
            return Err(Failure::of_file(
                name,
                "Cifti files cannot be used as volume files",
            ));
        }
        let dims = header.grid_dims();
        let maps: i64 = header.dims.iter().skip(3).product();
        if dims == [1; 3] && maps > 10_000 {
            return Err(Failure::of_file(
                name,
                "volume FOV is 1x1x1 voxel, with over 10,000 frames, which suggests a broken cifti file (no header extension)",
            ));
        }
        let matrix = header.matrix(report);
        let components = match header.datatype {
            128 => 3,
            32 | 1792 | 2048 => 2,
            _ => 1,
        };
        let values = values(&header, &mut body, components);
        header.leave(body);
        header.close(report);
        let values = values.map_err(|e| match e {
            Missing::Values => Failure(format!("error while reading from nifti file '{name}'")),
            Missing::Memory => Failure("std::bad_alloc".to_owned()),
        })?;
        let caret = header
            .caret
            .as_deref()
            .map_or_else(Caret::default, |c| Caret::read(c, maps as usize, report));
        let mut nothing = caret.nothing();
        nothing.resize(maps as usize, 0.0);
        let mut names: Vec<String> = caret.maps.into_iter().map(|m| m.name).collect();
        names.resize(maps as usize, String::new());
        Ok(Volume {
            name: name.to_owned(),
            grid: Grid { dims, matrix },
            maps: names,
            components,
            values,
            nothing,
            provenance: caret.metadata.get(PROVENANCE).map(str::to_owned),
        })
    }
}

/// Why there are no values.
enum Missing {
    Values,
    Memory,
}

/// A value's scale: its slope and its intercept.
#[derive(Clone, Copy)]
struct Scale {
    slope: f64,
    intercept: f64,
    /// The slope is a `float`.
    short: bool,
}

/// Bytes that are read at a time.
const BLOCK: usize = 1 << 21;

/// Values that one thread converts at a time.
const SOME: usize = 1 << 15;

/// The values behind a header, frame after frame.
fn values(header: &Header, body: &mut Body, components: usize) -> Result<Vec<f32>, Missing> {
    let voxels = header.grid_dims().iter().product::<usize>();
    let total = header
        .dims
        .iter()
        .try_fold(components as i64, |n, &d| n.checked_mul(d))
        .and_then(|n| usize::try_from(n).ok())
        .ok_or(Missing::Memory)?;
    let mut out: Vec<f32> = Vec::new();
    out.try_reserve_exact(total).map_err(|_| Missing::Memory)?;
    if !body.values(header.offset) {
        return Err(Missing::Values);
    }
    let size = match header.datatype {
        2 | 128 | 256 => 1,
        4 | 512 => 2,
        8 | 16 | 32 | 768 => 4,
        1536 | 2048 => 16,
        _ => 8,
    };
    let (slope, intercept) = (header.slope, header.intercept);
    let counts = slope != 0.0
        && (slope, intercept) != (1.0, 0.0)
        && (slope as f32).is_finite()
        && (intercept as f32).is_finite()
        && header.datatype != 128;
    let scale = counts.then_some(Scale {
        slope,
        intercept,
        short: f64::from(slope as f32) == slope,
    });
    let convert = |from: &[u8], step: usize, to: &mut [f32]| {
        converted(header.datatype, header.big_endian, from, step, scale, to);
    };
    if components > 1 {
        // (a voxel's components stand together in the file)
        let mut bytes = vec![0; voxels * components * size];
        while out.len() < total {
            if !body.next(&mut bytes) {
                return Err(Missing::Values);
            }
            let begin = out.len();
            out.resize(begin + voxels * components, 0.0);
            out[begin..]
                .par_chunks_mut(voxels)
                .enumerate()
                .for_each(|(c, to)| convert(&bytes[c * size..], components * size, to));
        }
        return Ok(out);
    }
    // one thread reads on while the others convert what was read
    let at = |n: usize| (total - n).min(BLOCK / size);
    let mut bytes = vec![0; at(0) * size];
    let mut next = vec![0; at(0) * size];
    let mut there = body.next(&mut bytes);
    while there && out.len() < total {
        let begin = out.len();
        let end = begin + at(begin);
        out.resize(end, 0.0);
        let more = at(end);
        let turn = |to: &mut [f32]| {
            to.par_chunks_mut(SOME)
                .zip(bytes.par_chunks(SOME * size))
                .for_each(|(to, from)| convert(from, size, to));
        };
        (_, there) = rayon::join(
            || turn(&mut out[begin..]),
            || more == 0 || body.next(&mut next[..more * size]),
        );
        std::mem::swap(&mut bytes, &mut next);
    }
    if there { Ok(out) } else { Err(Missing::Values) }
}

/// A stored number.
trait Number: Copy {
    /// Its significant bits, when `f64` holds it.
    const BITS: u32;
    /// The number at the beginning of some bytes.
    fn at(bytes: &[u8], big: bool) -> Self;
    fn single(self) -> f32;
    fn double(self) -> f64;
    fn extended(self) -> F80;
}

macro_rules! number {
    ($t:ty, $bits:expr, $extended:expr) => {
        impl Number for $t {
            const BITS: u32 = $bits;
            #[inline(always)]
            fn at(bytes: &[u8], big: bool) -> $t {
                let b = *bytes.first_chunk().expect("a number's bytes");
                if big {
                    <$t>::from_be_bytes(b)
                } else {
                    <$t>::from_le_bytes(b)
                }
            }
            #[inline(always)]
            fn single(self) -> f32 {
                self as f32
            }
            #[inline(always)]
            fn double(self) -> f64 {
                self as f64
            }
            fn extended(self) -> F80 {
                #[allow(clippy::redundant_closure_call)]
                $extended(self)
            }
        }
    };
}

number!(u8, 8, |v: u8| F80::from(f64::from(v)));
number!(i8, 8, |v: i8| F80::from(f64::from(v)));
number!(u16, 16, |v: u16| F80::from(f64::from(v)));
number!(i16, 16, |v: i16| F80::from(f64::from(v)));
number!(u32, 32, |v: u32| F80::from(v));
number!(i32, 32, |v: i32| F80::from(v));
number!(f32, 24, |v: f32| F80::from(v));
number!(f64, 53, |v: f64| F80::from(v));
number!(u64, 64, |v: u64| F80::from(v));
number!(i64, 64, |v: i64| F80::from(v));

/// x86's 80-bit number in 16 bytes.
#[derive(Clone, Copy)]
struct Extended(F80);

impl Number for Extended {
    const BITS: u32 = 64;
    fn at(bytes: &[u8], big: bool) -> Extended {
        let mut b: [u8; 16] = *bytes.first_chunk().expect("a number's bytes");
        if big {
            b.reverse();
        }
        Extended(F80::from_le_bytes(*b.first_chunk().expect("ten of them")))
    }
    fn single(self) -> f32 {
        self.0.to_f32()
    }
    fn double(self) -> f64 {
        self.0.to_f64()
    }
    fn extended(self) -> F80 {
        self.0
    }
}

/// The numbers of a type that stand `step` bytes apart, scaled, as `f32`.
fn converted(
    datatype: i16,
    big: bool,
    from: &[u8],
    step: usize,
    scale: Option<Scale>,
    to: &mut [f32],
) {
    let of = match datatype {
        2 | 128 => numbers::<u8>,
        4 => numbers::<i16>,
        8 => numbers::<i32>,
        16 | 32 => numbers::<f32>,
        256 => numbers::<i8>,
        512 => numbers::<u16>,
        768 => numbers::<u32>,
        1024 => numbers::<i64>,
        1280 => numbers::<u64>,
        1536 | 2048 => numbers::<Extended>,
        _ => numbers::<f64>,
    };
    of(big, from, step, scale, to);
}

fn numbers<T: Number>(big: bool, from: &[u8], step: usize, scale: Option<Scale>, to: &mut [f32]) {
    let Some(s) = scale else {
        if step == size_of::<T>() && !big {
            for (to, b) in to.iter_mut().zip(from.chunks_exact(size_of::<T>())) {
                *to = T::at(b, false).single();
            }
        } else {
            for (i, to) in to.iter_mut().enumerate() {
                *to = T::at(&from[i * step..], big).single();
            }
        }
        return;
    };
    let slowly = |v: T| (F80::from(s.intercept) + F80::from(s.slope) * v.extended()).to_f32();
    if T::BITS > 53 {
        for (i, to) in to.iter_mut().enumerate() {
            *to = slowly(T::at(&from[i * step..], big));
        }
        return;
    }
    // Workbench rounds to 64 bits and then to 24. Rounding to 53 first gives the same `float`, unless the
    // sum stands (nearly) in the middle of two of them, is very small, or lost what the product was
    // rounded by.
    let exact = s.short && T::BITS <= 29;
    for (k, to) in to.chunks_mut(256).enumerate() {
        let from = &from[k * 256 * step..];
        let mut doubtful = false;
        for (i, to) in to.iter_mut().enumerate() {
            let product = s.slope * T::at(&from[i * step..], big).double();
            let sum = s.intercept + product;
            let low = sum.to_bits() & 0x1fff_ffff;
            doubtful |= low.wrapping_sub(0x1000_0000 - 8) <= 16;
            doubtful |= !(sum.abs() >= 1e-37 && sum.abs() < 1e39);
            doubtful |= !exact && sum.abs() < product.abs() * 0.5;
            *to = sum as f32;
        }
        if doubtful {
            for (i, to) in to.iter_mut().enumerate() {
                *to = slowly(T::at(&from[i * step..], big));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fast_way_gives_the_long_ones_numbers() {
        let mut seed = 7u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 16
        };
        for round in 0..200 {
            let slope = f32::from_bits(0x3a00_0000 + (next() % 0x0400_0000) as u32);
            let intercept = if round % 3 == 0 {
                0.0
            } else {
                (next() % 9000) as f32 * 0.7 - 3000.0
            };
            // (some scales are powers of two: their sums do stand between two numbers)
            let slope = if round % 5 == 0 { 0.125 } else { slope };
            let s = Scale {
                slope: f64::from(slope),
                intercept: f64::from(intercept),
                short: true,
            };
            let bytes: Vec<u8> = (0..4096).map(|_| next() as u8).collect();
            let slowly = |v: F80| (F80::from(s.intercept) + F80::from(s.slope) * v).to_f32();
            let mut out = vec![0.0; 2048];
            numbers::<i16>(false, &bytes, 2, Some(s), &mut out);
            for (o, b) in out.iter().zip(bytes.as_chunks::<2>().0) {
                assert_eq!(o.to_bits(), slowly(i16::at(b, false).extended()).to_bits());
            }
            let mut out = vec![0.0; 1024];
            numbers::<i32>(true, &bytes, 4, Some(s), &mut out);
            for (o, b) in out.iter().zip(bytes.as_chunks::<4>().0) {
                assert_eq!(o.to_bits(), slowly(i32::at(b, true).extended()).to_bits());
            }
        }
    }

    #[test]
    fn grids_that_are_nearly_the_same() {
        let a = Grid {
            dims: [4, 5, 6],
            matrix: crate::matrix::of_rows([
                [2.0, 0.0, 0.0, -4.0],
                [0.0, 2.0, 0.0, 1.0],
                [0.0, 0.0, 2.0, 3.0],
            ]),
        };
        let mut b = a;
        b.matrix[0][0] = 2.001;
        assert!(a.same(&b));
        b.matrix[0][0] = 2.01;
        assert!(!a.same(&b));
        b = a;
        b.matrix[0][1] = 1e-9;
        assert!(!a.same(&b));
    }
}
