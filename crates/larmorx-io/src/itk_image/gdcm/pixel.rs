// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! GDCM's description of a pixel, its colours, its look-up tables and the slope and intercept of
//! its values, with the arithmetic that uses them.
//!
//! Translated, modified, from GDCM 3.0 as ITK 5.4.5 bundles it (`gdcmPixelFormat`,
//! `gdcmPhotometricInterpretation`, `gdcmLookupTable`, `gdcmSegmentedPaletteColorLookupTable`,
//! `gdcmRescaler`, `gdcmImageCodec`, `gdcmUnpacker12Bits`, `gdcmImageChangePhotometricInterpretation`;
//! Copyright (c) 2006-2016 Mathieu Malaterre, 1993-2005 CREATIS).

use super::stream::{Fault, Parsed};
use super::vr::c_string;

/// `PixelFormat::ScalarType`, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Scalar {
    U8,
    I8,
    U12,
    I12,
    U16,
    I16,
    U32,
    I32,
    U64,
    I64,
    F64,
    Bit,
    Unknown,
}

/// `gdcm::PixelFormat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Format {
    pub samples: u16,
    pub allocated: u16,
    pub stored: u16,
    pub high: u16,
    pub signed: bool,
}

impl Default for Format {
    fn default() -> Self {
        Format {
            samples: 1,
            allocated: 8,
            stored: 8,
            high: 7,
            signed: false,
        }
    }
}

impl Format {
    pub fn of(scalar: Scalar) -> Self {
        let mut f = Format::default();
        let bits = match scalar {
            Scalar::U8 | Scalar::I8 => 8,
            Scalar::U12 | Scalar::I12 => 12,
            Scalar::U16 | Scalar::I16 => 16,
            Scalar::U32 | Scalar::I32 => 32,
            Scalar::U64 | Scalar::I64 | Scalar::F64 => 64,
            Scalar::Bit => 1,
            Scalar::Unknown => 0,
        };
        f.set_allocated(bits);
        f.signed = matches!(
            scalar,
            Scalar::I8 | Scalar::I12 | Scalar::I16 | Scalar::I32 | Scalar::I64
        );
        f
    }

    /// `SetBitsAllocated`: also the bits stored and the highest one. Some devices write a mask.
    pub fn set_allocated(&mut self, bits: u16) {
        let bits = unmasked(bits);
        if bits == 0 {
            self.allocated = 0;
            self.signed = false;
        } else {
            self.allocated = bits;
            self.stored = bits;
            self.high = bits - 1;
        }
    }

    /// `SetBitsStored`: not more than are allocated.
    pub fn set_stored(&mut self, bits: u16) {
        let bits = unmasked(bits);
        if bits != 0 && bits <= self.allocated {
            self.stored = bits;
            self.set_high(bits - 1);
        }
    }

    pub fn set_high(&mut self, bit: u16) {
        let bit = match bit {
            0xfffe => 15,
            0x0ffe => 11,
            0x00fe => 7,
            b => b,
        };
        if bit < self.stored {
            self.high = bit;
        }
    }

    /// `IsValid()`.
    pub fn is_valid(&self) -> bool {
        self.allocated >= self.stored && self.allocated >= self.high && self.stored <= 32
    }

    /// `Validate()`: ACR-NEMA's way of colours in 24 bits becomes three samples of 8.
    pub fn validate(&mut self) {
        if !self.is_valid() {
            return;
        }
        if self.stored == 0 {
            self.stored = self.allocated;
        }
        if (self.allocated, self.stored, self.high, self.samples) == (24, 24, 23, 1) {
            *self = Format {
                samples: 3,
                signed: self.signed,
                ..Format::default()
            };
        }
    }

    /// `GetScalarType()`.
    pub fn scalar(&self) -> Scalar {
        match (self.allocated, self.signed) {
            (1, _) => Scalar::Bit,
            (8 | 24, false) => Scalar::U8,
            (8 | 24, true) => Scalar::I8,
            (12, false) => Scalar::U12,
            (12, true) => Scalar::I12,
            (16, false) => Scalar::U16,
            (16, true) => Scalar::I16,
            (32, false) => Scalar::U32,
            (32, true) => Scalar::I32,
            (64, false) => Scalar::U64,
            (64, true) => Scalar::I64,
            _ => Scalar::Unknown,
        }
    }

    /// `GetPixelSize()`: the bytes of one pixel, all its samples.
    pub fn size(&self) -> usize {
        let one = if self.allocated == 12 {
            2
        } else {
            self.allocated as u8 / 8
        };
        usize::from(one.wrapping_mul(self.samples as u8))
    }

    fn min(&self) -> f64 {
        if self.signed {
            -((1i64 << self.stored >> 1) as f64)
        } else {
            0.0
        }
    }

    fn max(&self) -> f64 {
        let bits = self.stored - u16::from(self.signed);
        ((1i64 << bits) - 1) as f64
    }
}

fn unmasked(bits: u16) -> u16 {
    match bits {
        0xffff => 16,
        0x0fff => 12,
        0x00ff => 8,
        b => b,
    }
}

/// `gdcm::PhotometricInterpretation`: what the samples of a pixel are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Colour {
    Monochrome1,
    Monochrome2,
    Palette,
    Rgb,
    Hsv,
    Argb,
    Cmyk,
    YbrFull,
    YbrFull422,
    YbrPartial422,
    YbrPartial420,
    YbrIct,
    YbrRct,
}

const COLOURS: [(&[u8], Colour); 13] = [
    (b"MONOCHROME1 ", Colour::Monochrome1),
    (b"MONOCHROME2 ", Colour::Monochrome2),
    (b"PALETTE COLOR ", Colour::Palette),
    (b"RGB ", Colour::Rgb),
    (b"HSV ", Colour::Hsv),
    (b"ARGB", Colour::Argb),
    (b"CMYK", Colour::Cmyk),
    (b"YBR_FULL", Colour::YbrFull),
    (b"YBR_FULL_422", Colour::YbrFull422),
    (b"YBR_PARTIAL_422 ", Colour::YbrPartial422),
    (b"YBR_PARTIAL_420 ", Colour::YbrPartial420),
    (b"YBR_ICT ", Colour::YbrIct),
    (b"YBR_RCT ", Colour::YbrRct),
];

impl Colour {
    /// `GetPIType` of an element's value: its name, or the first one that starts with it.
    pub fn named(value: &[u8]) -> Option<Colour> {
        let even = |v: &[u8]| {
            let mut v = v.to_vec();
            v.resize(v.len() + v.len() % 2, b' ');
            v
        };
        let word = even(super::file::trimmed(&even(c_string(value))));
        if let Some((_, c)) = COLOURS.iter().find(|(n, _)| *n == word) {
            return Some(*c);
        }
        let start = word.strip_suffix(b" ").unwrap_or(&word);
        let found = COLOURS.iter().find(|(n, _)| n.starts_with(start));
        found.map(|(_, c)| *c)
    }

    pub fn samples(self) -> u16 {
        match self {
            Colour::Monochrome1 | Colour::Monochrome2 | Colour::Palette => 1,
            Colour::Argb | Colour::Cmyk => 4,
            _ => 3,
        }
    }
}

/// `gdcm::LookupTable` of a palette: three tables of 8 or 16 bits.
#[derive(Clone, Debug, Default)]
pub(super) struct Palette {
    /// The bits of an index (`BitSample`).
    pub bits: u16,
    incomplete: bool,
    lengths: [usize; 3],
    sizes: [u16; 3],
    /// The three tables interleaved, a value in each.
    table: Vec<u16>,
}

impl Palette {
    /// `Allocate`.
    pub fn new(bits: u16) -> Parsed<Self> {
        if bits != 8 && bits != 16 {
            return Err(Fault::Other);
        }
        Ok(Palette {
            bits,
            table: vec![0; 3 << bits],
            ..Self::default()
        })
    }

    /// `InitializeLUT` with an element's three numbers.
    pub fn describe(&mut self, colour: usize, [length, _, size]: [u16; 3]) {
        if size != 8 && size != 16 {
            return;
        }
        if length != 0 && length != 256 {
            self.incomplete = true;
        }
        self.lengths[colour] = if length == 0 { 65536 } else { length.into() };
        self.sizes[colour] = size;
    }

    pub fn is_complete(&self) -> bool {
        self.bits != 0 && self.sizes.iter().all(|s| *s != 0)
    }

    /// `SetLUT`.
    pub fn set(&mut self, colour: usize, data: &[u8]) {
        let n = self.lengths[colour];
        if n == 0 || (!self.incomplete && self.table.len() != 3 * n) {
            return;
        }
        let at = |i: usize| data.get(i).copied().unwrap_or(0);
        let wide = usize::from(self.sizes[colour] / 8);
        let exact = n * wide == data.len() || n * wide + 1 == data.len();
        for (i, v) in self
            .table
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .take(n)
            .enumerate()
        {
            v[colour] = if self.bits == 16 {
                u16::from_le_bytes([at(2 * i), at(2 * i + 1)])
            } else if exact {
                u16::from(at(i * wide + usize::from(wide == 2)))
            } else {
                u16::from(at(i * (data.len() / n)))
            };
        }
    }

    /// `SegmentedPaletteColorLookupTable::SetLUT`: a table written as runs and slopes.
    pub fn set_segments(&mut self, colour: usize, data: &[u8]) {
        if self.bits != 16 {
            return;
        }
        let words: Vec<u16> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        let mut starts = Vec::new();
        let mut at = 0;
        while at < words.len() {
            let next = match words[at] {
                0 => at + 2 + usize::from(words.get(at + 1).copied().unwrap_or(0)),
                1 => at + 3,
                2 => at + 4,
                _ => break,
            };
            starts.push(at);
            at = next;
        }
        let mut out = Vec::new();
        for i in 0..starts.len() {
            expand(&words, &starts, i, &mut out, 0);
        }
        let bytes: Vec<u8> = out.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.set(colour, &bytes);
    }

    /// `Decode`: three values for every index.
    pub fn apply(&self, data: &[u8]) -> Option<Vec<u8>> {
        if !self.is_complete() {
            return None;
        }
        let entry = |i: usize| &self.table[3 * i..3 * i + 3];
        Some(if self.bits == 8 {
            data.iter()
                .flat_map(|b| entry(usize::from(*b)).iter().map(|v| *v as u8))
                .collect()
        } else {
            data.as_chunks::<2>()
                .0
                .iter()
                .flat_map(|b| entry(u16::from_le_bytes([b[0], b[1]]).into()))
                .flat_map(|v| v.to_le_bytes())
                .collect()
        })
    }
}

/// `Segment::Expand` of the segment `which`: values, a line to a value, or earlier segments again.
fn expand(words: &[u16], starts: &[usize], which: usize, out: &mut Vec<u16>, depth: usize) {
    let at = starts[which];
    let word = |i: usize| words.get(at + i).copied().unwrap_or(0);
    let count = usize::from(word(1));
    match word(0) {
        0 => out.extend((0..count).map(|i| word(2 + i))),
        1 => {
            let Some(&first) = out.last() else { return };
            let rise = f64::from(i32::from(word(2)) - i32::from(first));
            out.extend((0..count).map(|i| {
                (f64::from(first) + i as f64 / count as f64 * rise).round() as i64 as u16
            }));
        }
        _ => {
            let offset = (usize::from(word(2)) | usize::from(word(3)) << 16) / 2;
            let Some(head) = starts.iter().position(|s| *s == offset) else {
                return;
            };
            if depth < 64 && out.len() <= 1 << 17 {
                for i in head..(head + count).min(starts.len()) {
                    expand(words, starts, i, out, depth + 1);
                }
            }
        }
    }
}

/// `Rescaler::ComputeInterceptSlopePixelType`: the type that holds the values after slope and
/// intercept.
pub(super) fn rescaled_type(format: &Format, intercept: f64, slope: f64) -> Scalar {
    if format.samples != 1 || format.scalar() == Scalar::Bit {
        return format.scalar();
    }
    let whole = |v: f64| v == f64::from(v as i32);
    if !whole(slope) || !whole(intercept) {
        return Scalar::F64;
    }
    let (a, b) = (format.min(), format.max());
    let (low, high) = if slope >= 0.0 { (a, b) } else { (b, a) };
    let (min, max) = (slope * low + intercept, slope * high + intercept);
    if min >= 0.0 {
        if max <= f64::from(u8::MAX) {
            Scalar::U8
        } else if max <= f64::from(u16::MAX) {
            Scalar::U16
        } else if max <= f64::from(u32::MAX) {
            Scalar::U32
        } else {
            Scalar::F64
        }
    } else if max <= f64::from(i8::MAX) && min >= f64::from(i8::MIN) {
        Scalar::I8
    } else if max <= f64::from(i16::MAX) && min >= f64::from(i16::MIN) {
        Scalar::I16
    } else if max <= f64::from(i32::MAX) && min >= f64::from(i32::MIN) {
        Scalar::I32
    } else {
        Scalar::F64
    }
}

/// `Rescaler::Rescale`: `slope × value + intercept` in the type `to`.
pub(super) fn rescaled(
    data: &[u8],
    from: Scalar,
    to: Scalar,
    intercept: f64,
    slope: f64,
) -> Vec<u8> {
    fn values<const N: usize>(
        data: &[u8],
        value: impl Fn([u8; N]) -> f64,
        out: impl FnMut(f64),
        intercept: f64,
        slope: f64,
    ) {
        data.as_chunks::<N>()
            .0
            .iter()
            .map(|b| slope * value(*b) + intercept)
            .for_each(out);
    }
    fn each(data: &[u8], from: Scalar, i: f64, s: f64, out: impl FnMut(f64)) {
        match from {
            Scalar::U8 => values(data, |b: [u8; 1]| f64::from(b[0]), out, i, s),
            Scalar::I8 => values(data, |b: [u8; 1]| f64::from(b[0] as i8), out, i, s),
            Scalar::U12 | Scalar::U16 => {
                values(data, |b| f64::from(u16::from_le_bytes(b)), out, i, s);
            }
            Scalar::I12 | Scalar::I16 => {
                values(data, |b| f64::from(i16::from_le_bytes(b)), out, i, s);
            }
            Scalar::U32 => values(data, |b| f64::from(u32::from_le_bytes(b)), out, i, s),
            _ => values(data, |b| f64::from(i32::from_le_bytes(b)), out, i, s),
        }
    }
    let mut out = Vec::with_capacity(2 * data.len());
    let v = &mut out;
    let (i, s) = (intercept, slope);
    match to {
        Scalar::U8 | Scalar::I8 => each(data, from, i, s, |x| v.push(x as i64 as u8)),
        Scalar::U12 | Scalar::I12 | Scalar::U16 | Scalar::I16 => each(data, from, i, s, |x| {
            v.extend_from_slice(&(x as i64 as u16).to_le_bytes());
        }),
        Scalar::U32 | Scalar::I32 => each(data, from, i, s, |x| {
            v.extend_from_slice(&(x as i64 as u32).to_le_bytes());
        }),
        _ => each(data, from, i, s, |x| v.extend_from_slice(&x.to_le_bytes())),
    }
    out
}

/// `Unpacker12Bits::Unpack`: two values of 12 bits in every three bytes.
pub(super) fn unpacked12(data: &[u8]) -> Option<Vec<u8>> {
    if !data.len().is_multiple_of(3) {
        return None;
    }
    let mut out = Vec::with_capacity(data.len() / 3 * 4);
    for b in data.as_chunks::<3>().0.iter() {
        let [x, y, z] = [b[0], b[1], b[2]].map(u16::from);
        out.extend_from_slice(&(((y & 0xf) << 8) + x).to_le_bytes());
        out.extend_from_slice(&((y >> 4) + (z << 4)).to_le_bytes());
    }
    Some(out)
}

/// `ImageCodec::DoOverlayCleanup`: the bits of a 16-bit value (or, corrected, a 32-bit one) that the
/// pixels do not use, cleared, or set to its sign.
pub(super) fn clean_unused_bits(data: &mut [u8], format: &Format) {
    let shift = u32::from(format.stored - format.high - 1);
    let bits = u32::from(format.stored);
    let clean = |v: u32| {
        let v = v >> shift;
        if format.signed && v >> (bits - 1) & 1 == 1 {
            v | u32::MAX.checked_shl(bits - 1).unwrap_or(0)
        } else {
            v & u32::MAX >> (32 - bits)
        }
    };
    if format.allocated == 32 {
        for b in data.as_chunks_mut::<4>().0.iter_mut() {
            let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            b.copy_from_slice(&clean(v).to_le_bytes());
        }
    } else {
        for b in data.as_chunks_mut::<2>().0.iter_mut() {
            let v = u16::from_le_bytes([b[0], b[1]]);
            b.copy_from_slice(&(clean(v.into()) as u16).to_le_bytes());
        }
    }
}

/// `ImageChangePhotometricInterpretation::YBR2RGB` of 8-bit samples, a pixel after the other.
pub(super) fn ybr_to_rgb(data: &mut [u8]) {
    let clamp = |v: f64| ((v + 0.5) as i32).clamp(0, 255) as u8;
    for p in data.as_chunks_mut::<3>().0.iter_mut() {
        let [y, cb, cr] = [p[0], p[1], p[2]].map(f64::from);
        let r = y + 1.402 * (cr - 128.0);
        let g = y - (0.114 * 1.772 * (cb - 128.0) + 0.299 * 1.402 * (cr - 128.0)) / 0.587;
        let b = y + 1.772 * (cb - 128.0);
        p.copy_from_slice(&[clamp(r), clamp(g), clamp(b)]);
    }
}

/// `DoYBRFull422`: two pixels in every four bytes become two of three samples.
pub(super) fn from_422(data: &[u8]) -> Vec<u8> {
    data.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|b| [b[0], b[2], b[3], b[1], b[2], b[3]])
        .collect()
}
