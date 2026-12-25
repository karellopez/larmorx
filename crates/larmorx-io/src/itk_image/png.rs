// SPDX-License-Identifier: Apache-2.0 AND libpng-2.0
//! PNG images (`.png`): ITK 5.4.5's `PNGImageIO` over libpng 1.6.43. Two dimensions, 8 or 16 bits,
//! gray, gray and alpha, RGB or RGBA; palettes become RGB, transparent colours an alpha channel.
//! The spacing is written into a `sCAL` chunk (five significant digits) and read from one.
//!
//! - **ITK-146.** Of a volume only the first slice is written, and nothing says so: refused by
//!   default.

use std::io::Read;
use std::path::Path;

use larmorx_core::cscan;
use larmorx_core::defects::Notices;

use super::{
    Component, Dictionary, Format, Header, Image, Pixel, Result, Samples, failed, file_bytes,
    one_slice_only, swap_elements, write_file,
};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// By its first eight bytes, whatever its name.
pub(super) fn can_read(head: &[u8]) -> bool {
    head.starts_with(&SIGNATURE)
}

#[derive(Default)]
struct Chunks {
    width: usize,
    height: usize,
    depth: u8,
    colour: u8,
    interlaced: bool,
    palette: Vec<[u8; 3]>,
    transparent: Option<Vec<u8>>,
    significant: Option<Vec<u8>>,
    scale: Option<(f64, f64)>,
    data: Vec<u8>,
}

fn critical<T>(path: &Path, why: &str) -> Result<T> {
    failed(
        Format::Png,
        format!("PNG critical error in {} ({why})", path.display()),
    )
}

fn parse(path: &Path, b: &[u8]) -> Result<Chunks> {
    let mut c = Chunks::default();
    let mut at = SIGNATURE.len();
    let mut ended = false;
    while !ended {
        let Some(head) = b.get(at..at + 8) else {
            return critical(path, "the file ends early");
        };
        let length = u32::from_be_bytes(head[..4].try_into().expect("four bytes")) as usize;
        let kind: [u8; 4] = head[4..].try_into().expect("four bytes");
        let Some(data) = b.get(at + 8..at + 8 + length) else {
            if kind == *b"IDAT" {
                // Rows read before the end stay; the inflater says what is missing.
                c.data.extend_from_slice(&b[at + 8..]);
                break;
            }
            return critical(path, "the file ends early");
        };
        let sum = b.get(at + 8 + length..at + 12 + length);
        let whole = sum.is_some_and(|s| {
            let mut h = crc32fast::Hasher::new();
            h.update(&kind);
            h.update(data);
            h.finalize().to_be_bytes() == *s
        });
        // A lower-case first letter marks a chunk that may be left out.
        if !whole {
            if kind[0].is_ascii_uppercase() {
                return critical(path, "CRC error");
            }
            at += 12 + length;
            continue;
        }
        match &kind {
            b"IHDR" if length == 13 => {
                let int = |i: usize| {
                    u32::from_be_bytes(data[i..i + 4].try_into().expect("four bytes")) as usize
                };
                (c.width, c.height) = (int(0), int(4));
                (c.depth, c.colour) = (data[8], data[9]);
                c.interlaced = data[12] == 1;
                let known = matches!(
                    (c.colour, c.depth),
                    (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) | (2 | 4 | 6, 8 | 16)
                );
                if !known || c.width == 0 || c.height == 0 || data[10..12] != [0, 0] || data[12] > 1
                {
                    return critical(path, "invalid IHDR data");
                }
            }
            b"PLTE" => {
                c.palette = data.as_chunks::<3>().0.to_vec();
            }
            b"tRNS" => c.transparent = Some(data.to_vec()),
            b"sBIT" => c.significant = Some(data.to_vec()),
            b"sCAL" if length >= 4 => {
                let mut words = data[1..].splitn(2, |v| *v == 0);
                let mut number = || {
                    let w = words.next()?;
                    let (v, used) = cscan::strtod(w);
                    (used > 0 && used == w.len() && v > 0.0).then_some(v)
                };
                if let (Some(x), Some(y)) = (number(), number()) {
                    c.scale = Some((x, y));
                }
            }
            b"IDAT" => c.data.extend_from_slice(data),
            b"IEND" => ended = true,
            _ => {}
        }
        at += 12 + length;
    }
    if c.width == 0 || (c.colour == 3 && c.palette.is_empty()) {
        return critical(path, "missing IHDR or PLTE");
    }
    // libpng takes a transparent colour only where it means something.
    c.transparent = c.transparent.filter(|t| match c.colour {
        0 => t.len() == 2,
        2 => t.len() == 6,
        3 => !t.is_empty() && t.len() <= c.palette.len(),
        _ => false,
    });
    Ok(c)
}

impl Chunks {
    /// Channels in the file.
    fn channels(&self) -> usize {
        match self.colour {
            2 => 3,
            4 => 2,
            6 => 4,
            _ => 1,
        }
    }

    /// Channels of the image (a palette is RGB, a transparent colour an alpha channel).
    fn components(&self) -> usize {
        let base = if self.colour == 3 { 3 } else { self.channels() };
        base + usize::from(self.transparent.is_some())
    }

    fn header(&self) -> Header {
        let component = if self.depth <= 8 {
            Component::U8
        } else {
            Component::U16
        };
        let mut h = Header::new(Format::Png, component, vec![self.width, self.height]);
        h.dictionary = Dictionary::new();
        h.components = self.components();
        h.pixel = match h.components {
            3 => Pixel::Rgb,
            4 => Pixel::Rgba,
            _ => Pixel::Scalar,
        };
        if let Some((x, y)) = self.scale {
            h.spacing = vec![x, y];
        }
        h
    }
}

pub(super) fn read_header(path: &Path) -> Result<Header> {
    parse(path, &file_bytes(path, Format::Png)?).map(|c| c.header())
}

/// The starts and steps of the seven passes of an interlaced image (x, y, step x, step y).
const PASSES: [[usize; 4]; 7] = [
    [0, 0, 8, 8],
    [4, 0, 8, 8],
    [0, 4, 4, 8],
    [2, 0, 4, 4],
    [0, 2, 2, 4],
    [1, 0, 2, 2],
    [0, 1, 1, 2],
];

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i32::from(a), i32::from(b), i32::from(c));
    let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Takes the filter off a row; `above` is the row before it (zeros for the first).
fn unfilter(kind: u8, row: &mut [u8], above: &[u8], bpp: usize) -> bool {
    for i in 0..row.len() {
        let left = if i >= bpp { row[i - bpp] } else { 0 };
        let corner = if i >= bpp { above[i - bpp] } else { 0 };
        let add = match kind {
            0 => return true,
            1 => left,
            2 => above[i],
            3 => ((u16::from(left) + u16::from(above[i])) / 2) as u8,
            4 => paeth(left, above[i], corner),
            _ => return false,
        };
        row[i] = row[i].wrapping_add(add);
    }
    kind <= 4
}

pub(super) fn read(path: &Path) -> Result<(Header, Samples)> {
    let b = file_bytes(path, Format::Png)?;
    let c = parse(path, &b)?;
    drop(b);
    let h = c.header();
    let wrong = |why: &str| {
        failed(
            Format::Png,
            format!("Error while reading file: {} ({why})", path.display()),
        )
    };
    let channels = c.channels();
    let bits = channels * usize::from(c.depth);
    let bpp = bits.div_ceil(8);
    // The samples as the file holds them, 16 bits wide.
    let mut raw = vec![0u16; c.width * c.height * channels];
    let mut data = flate2::read::ZlibDecoder::new(c.data.as_slice());
    let whole = [[0, 0, 1, 1]];
    let passes: &[[usize; 4]] = if c.interlaced { &PASSES } else { &whole };
    for &[x0, y0, dx, dy] in passes {
        let w = c.width.saturating_sub(x0).div_ceil(dx);
        let rows = c.height.saturating_sub(y0).div_ceil(dy);
        if w == 0 || rows == 0 {
            continue;
        }
        let bytes = (w * bits).div_ceil(8);
        let mut above = vec![0u8; bytes];
        let mut line = vec![0u8; bytes + 1];
        for y in 0..rows {
            if data.read_exact(&mut line).is_err() {
                return wrong("the image data end early");
            }
            let (kind, row) = line.split_first_mut().expect("a filter byte");
            if !unfilter(*kind, row, &above, bpp) {
                return wrong("bad adaptive filter value");
            }
            for x in 0..w {
                for k in 0..channels {
                    let i = x * channels + k;
                    let v = match c.depth {
                        16 => u16::from_be_bytes([row[2 * i], row[2 * i + 1]]),
                        8 => u16::from(row[i]),
                        d => {
                            let d = usize::from(d);
                            let shift = 8 - d - (i * d) % 8;
                            u16::from(row[i * d / 8] >> shift) & ((1 << d) - 1)
                        }
                    };
                    raw[((y0 + y * dy) * c.width + x0 + x * dx) * channels + k] = v;
                }
            }
            above.copy_from_slice(row);
        }
    }
    let comps = h.components;
    let wide = c.depth == 16;
    let full: u16 = if wide { u16::MAX } else { 255 };
    let key = |i: usize| -> Option<u16> {
        let t = c.transparent.as_ref()?;
        Some(u16::from_be_bytes([*t.get(2 * i)?, *t.get(2 * i + 1)?]))
    };
    // `png_set_shift`: the significant bits of each channel moved to the low end.
    let shift: Vec<u32> = (0..comps)
        .map(|k| {
            let deep = if wide { 16 } else { 8 };
            let bits = c.significant.as_ref().and_then(|s| s.get(k)).copied();
            match bits {
                Some(b) if c.colour != 3 && b > 0 && b < deep => u32::from(deep - b),
                _ => 0,
            }
        })
        .collect();
    let mut values = Vec::with_capacity(h.values());
    for v in raw.chunks_exact(channels) {
        let from = values.len();
        match c.colour {
            3 => {
                let i = usize::from(v[0]);
                let p = c.palette.get(i).copied().unwrap_or([0; 3]);
                values.extend(p.map(u16::from));
                if let Some(t) = &c.transparent {
                    values.push(u16::from(t.get(i).copied().unwrap_or(255)));
                }
            }
            0 => {
                let max = (1u32 << c.depth.min(8)) - 1;
                values.push(if c.depth < 8 {
                    (u32::from(v[0]) * 255 / max) as u16
                } else {
                    v[0]
                });
                if let Some(t) = key(0) {
                    values.push(if v[0] == t { 0 } else { full });
                }
            }
            _ => {
                values.extend_from_slice(v);
                if c.transparent.is_some() {
                    let hit = (0..3).all(|k| key(k) == Some(v[k]));
                    values.push(if hit { 0 } else { full });
                }
            }
        }
        for (x, s) in values[from..].iter_mut().zip(&shift) {
            *x >>= s;
        }
    }
    let samples = if wide {
        Samples::U16(values)
    } else {
        Samples::U8(values.into_iter().map(|v| v as u8).collect())
    };
    Ok((h, samples))
}

/// `png_ascii_from_fp` with five digits (`PNG_sCAL_PRECISION`): no zero before the point, an
/// exponent only where it is needed.
fn scale_text(v: f64) -> String {
    if v.is_nan() || v < f64::MIN_POSITIVE {
        return "0".to_owned();
    }
    let s = format!("{v:.4e}");
    let (mantissa, exponent) = s.split_once('e').expect("an exponent");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    // The point stands before digit `point` of the digits.
    let point = exponent.parse::<i32>().expect("a number") + 1;
    let n = digits.len() as i32;
    if (-2..=0).contains(&point) {
        return format!(".{}{digits}", "0".repeat((-point) as usize));
    }
    if point > 0 && point < n {
        return format!(
            "{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        );
    }
    let zeros = point - n;
    if (0..=2).contains(&zeros) {
        return format!("{digits}{}", "0".repeat(zeros as usize));
    }
    format!("{digits}E{zeros}")
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut h = crc32fast::Hasher::new();
    h.update(kind);
    h.update(data);
    out.extend_from_slice(&h.finalize().to_be_bytes());
}

pub(super) fn write(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    let depth = match image.component {
        Component::U8 => 8u8,
        Component::U16 => 16,
        _ => return failed(Format::Png, "PNG supports unsigned char and unsigned short"),
    };
    let g = image.geometry;
    let c = image.components;
    if c > 4 {
        return failed(Format::Png, "a PNG image has at most 4 components");
    }
    let (w, rows) = (g.size[0], g.size.get(1).copied().unwrap_or(1));
    let slices: usize = g.size.iter().skip(2).product();
    one_slice_only(name, Format::Png, slices, notices)?;
    let mut out = SIGNATURE.to_vec();
    let mut head = Vec::new();
    head.extend_from_slice(&(w as u32).to_be_bytes());
    head.extend_from_slice(&(rows as u32).to_be_bytes());
    head.extend_from_slice(&[depth, [0, 4, 2, 6][c - 1], 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    let row_spacing = g.spacing.get(1).copied().unwrap_or(1.0);
    let mut scale = vec![1u8];
    scale.extend_from_slice(scale_text(g.spacing[0]).as_bytes());
    scale.push(0);
    scale.extend_from_slice(scale_text(row_spacing).as_bytes());
    chunk(&mut out, b"sCAL", &scale);

    let bpp = c * usize::from(depth / 8);
    let bytes = w * bpp;
    let mut data = image.data[..bytes * rows].to_vec();
    swap_elements(&mut data, usize::from(depth / 8));
    let filtered = filter(&data, bytes, bpp, w, rows);
    let mut packed = super::deflate(&filtered, if image.compress { 4 } else { 6 });
    small_window(&mut packed, filtered.len());
    for part in packed.chunks(8192) {
        chunk(&mut out, b"IDAT", part);
    }
    chunk(&mut out, b"IEND", &[]);
    write_file(Path::new(name), Format::Png, &[&out])
}

/// `optimize_cmf`: the zlib header names the smallest window that holds the data.
fn small_window(zlib: &mut [u8], size: usize) {
    if size > 16384 {
        return;
    }
    let mut info = zlib[0] >> 4;
    while info > 0 && size <= 1 << (info + 7) {
        info -= 1;
    }
    zlib[0] = (zlib[0] & 0x0f) | info << 4;
    let flags = zlib[1] & 0xe0;
    let rest = (u16::from(zlib[0]) << 8 | u16::from(flags)) % 31;
    zlib[1] = flags + (31 - rest) as u8;
}

/// libpng's choice of a filter for each row (`png_write_find_filter`): the least sum of the
/// filtered bytes' distances from zero, the first of equal ones.
fn filter(data: &[u8], bytes: usize, bpp: usize, w: usize, rows: usize) -> Vec<u8> {
    let zeros = vec![0u8; bytes];
    let mut out = Vec::with_capacity((bytes + 1) * rows);
    let mut best = vec![0u8; bytes];
    let mut tried = vec![0u8; bytes];
    for y in 0..rows {
        let row = &data[y * bytes..(y + 1) * bytes];
        let above = if y == 0 {
            &zeros
        } else {
            &data[(y - 1) * bytes..y * bytes]
        };
        let mut least = usize::MAX;
        let mut kind = 0u8;
        for k in 0..5u8 {
            // Filters over a single row or column are left out.
            if (rows == 1 && k >= 2) || (w == 1 && matches!(k, 1 | 3 | 4)) {
                continue;
            }
            let mut sum = 0usize;
            for i in 0..bytes {
                let left = if i >= bpp { row[i - bpp] } else { 0 };
                let corner = if i >= bpp { above[i - bpp] } else { 0 };
                let less = match k {
                    0 => 0,
                    1 => left,
                    2 => above[i],
                    3 => ((u16::from(left) + u16::from(above[i])) / 2) as u8,
                    _ => paeth(left, above[i], corner),
                };
                let v = row[i].wrapping_sub(less);
                tried[i] = v;
                sum += usize::from(if v < 128 { v } else { v.wrapping_neg() });
            }
            if sum < least {
                least = sum;
                kind = k;
                std::mem::swap(&mut best, &mut tried);
            }
        }
        out.push(kind);
        out.extend_from_slice(&best);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checked against libpng 1.6.43's own function (`png_ascii_from_fp`).
    #[test]
    fn scales_as_libpng_writes_them() {
        for (v, s) in [
            (1.0, "1"),
            (2.5, "2.5"),
            (0.5, ".5"),
            (0.012345678, ".012346"),
            (0.00123, ".00123"),
            (0.000123, "123E-6"),
            (100.0, "100"),
            (12345.678, "12346"),
            (1234567.0, "1234600"),
            (12345678.0, "12346E3"),
            (0.99999999, "1"),
            (3.0, "3"),
        ] {
            assert_eq!(scale_text(v), s, "{v}");
        }
    }
}
