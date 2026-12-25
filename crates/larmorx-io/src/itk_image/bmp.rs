// SPDX-License-Identifier: Apache-2.0
//! Windows bitmaps (`.bmp`): ITK 5.4.5's `BMPImageIO`. Two dimensions, 8-bit values in 1, 3 or 4
//! components; read with 8 (a palette, always given as RGB), 24 or 32 bits per pixel, plain or
//! run-length coded. The spacing is written as the resolution, and never read.
//!
//! **ITK-139.** The palette of a bitmap with the old header of 12 bytes has three bytes an
//! entry; ITK reads four: the colours of every entry after the first are others.

use std::path::Path;

use larmorx_core::defects::{self, Notices};

use super::{
    Component, Dictionary, Format, Header, Image, Pixel, Result, Samples, copy_voxels, failed,
    file_bytes, write_file,
};

/// `BM` and a header of 40 or 12 bytes, whatever the name.
pub(super) fn can_read(head: &[u8]) -> bool {
    head.len() >= 18 && head.starts_with(b"BM") && matches!(i32_at(head, 14), 40 | 12)
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    let mut v = [0; 4];
    for (i, x) in v.iter_mut().enumerate() {
        *x = b.get(at + i).copied().unwrap_or(0);
    }
    i32::from_le_bytes(v)
}

fn i16_at(b: &[u8], at: usize) -> i16 {
    i32_at(b, at) as i16
}

struct Parsed {
    header: Header,
    data: usize,
    /// The first row in the file is the image's last.
    bottom_up: bool,
    bits: usize,
    run_length: bool,
    data_size: usize,
    palette: Vec<[u8; 3]>,
}

fn parse(path: &Path, b: &[u8], notices: &mut Notices) -> Result<Parsed> {
    if !can_read(b) {
        return failed(
            Format::Bmp,
            format!(
                "Unknown file type! {} is not a Windows BMP file!",
                path.display()
            ),
        );
    }
    let old = i32_at(b, 14) == 12;
    let (x, y, mut at) = if old {
        (i32::from(i16_at(b, 18)), i32::from(i16_at(b, 20)), 22)
    } else {
        (i32_at(b, 18), i32_at(b, 22), 26)
    };
    let bits = i16_at(b, at + 2);
    at += 4;
    if !matches!(bits, 8 | 24 | 32) {
        return failed(
            Format::Bmp,
            format!("Only BMP depths of (8,24,32) are supported. Not {bits}"),
        );
    }
    let (mut compression, mut data_size, mut colours) = (0, 0, 0);
    if !old {
        compression = i32_at(b, at);
        data_size = i32_at(b, at + 4).max(0) as usize;
        colours = usize::from(i32_at(b, at + 16) as u16);
        at += 24;
    }
    if compression == 1 && y < 0 {
        return failed(
            Format::Bmp,
            "Compressed BMP are not supposed to be upper-left.",
        );
    }
    let mut palette = Vec::new();
    if bits == 8 {
        let count = if colours == 0 { 256 } else { colours.min(256) };
        let entry = if old {
            let name = path.display();
            if notices.fix() {
                notices.add(
                    &defects::ITK_139,
                    format!("the palette of '{name}' has 3 bytes an entry; ITK reads 4"),
                );
                3
            } else {
                notices.add(
                    &defects::ITK_139,
                    format!("the palette of '{name}' is read with 4 bytes an entry, as in ITK"),
                );
                4
            }
        } else {
            4
        };
        palette = (0..count)
            .map(|i| [0, 1, 2].map(|c| b.get(at + i * entry + c).copied().unwrap_or(0)))
            .collect();
    }
    let size = vec![x.max(0) as usize, y.unsigned_abs() as usize];
    let mut header = Header::new(Format::Bmp, Component::U8, size);
    header.dictionary = Dictionary::new();
    (header.components, header.pixel) = if bits == 32 {
        (4, Pixel::Rgba)
    } else {
        (3, Pixel::Rgb)
    };
    Ok(Parsed {
        header,
        data: i32_at(b, 10).max(0) as usize,
        bottom_up: y >= 0,
        bits: bits as usize,
        run_length: compression == 1,
        data_size,
        palette,
    })
}

pub(super) fn read_header(path: &Path, notices: &mut Notices) -> Result<Header> {
    parse(path, &file_bytes(path, Format::Bmp)?, notices).map(|p| p.header)
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let b = file_bytes(path, Format::Bmp)?;
    let p = parse(path, &b, notices)?;
    let h = p.header;
    let (w, rows, c) = (h.size[0], h.size[1], h.components);
    let mut out = Samples::zeros(Component::U8, h.values());
    let data = b.get(p.data..).unwrap_or(&[]);
    // A palette's entry as red, green, blue.
    let colour = |i: u8| -> [u8; 3] {
        p.palette
            .get(usize::from(i))
            .map_or([0; 3], |e| [e[2], e[1], e[0]])
    };
    if p.run_length && c == 3 {
        run_length(data, p.data_size, w, rows, &colour, out.bytes_mut());
        return Ok((h, out));
    }
    let used = w * p.bits / 8;
    let padded = used.div_ceil(4) * 4;
    let mut packed = vec![0u8; padded * rows];
    // (The padding of the last row may be missing.)
    let whole = data.len() + padded - used >= packed.len();
    if whole {
        let n = data.len().min(packed.len());
        packed[..n].copy_from_slice(&data[..n]);
    } else {
        copy_voxels(&mut packed, data, path, Format::Bmp, notices)?;
    }
    for (y, row) in out.bytes_mut().chunks_exact_mut((w * c).max(1)).enumerate() {
        let line = if p.bottom_up { rows - 1 - y } else { y };
        let from = &packed[line * padded..line * padded + used];
        for (x, voxel) in row.chunks_exact_mut(c).enumerate() {
            match p.bits {
                8 => voxel.copy_from_slice(&colour(from[x])),
                24 => {
                    let v = &from[3 * x..3 * x + 3];
                    voxel.copy_from_slice(&[v[2], v[1], v[0]]);
                }
                _ => {
                    let v = &from[4 * x..4 * x + 4];
                    voxel.copy_from_slice(&[v[2], v[1], v[0], v[3]]);
                }
            }
        }
    }
    Ok((h, out))
}

/// The 8-bit run-length coding, from the lower left; what lies outside the image is left out.
fn run_length(
    data: &[u8],
    size: usize,
    w: usize,
    rows: usize,
    colour: &dyn Fn(u8) -> [u8; 3],
    out: &mut [u8],
) {
    let data = &data[..size.min(data.len())];
    let (mut x, mut line) = (0usize, rows as i64 - 1);
    let mut put = |x: &mut usize, line: i64, v: u8| {
        if line >= 0 && *x < w {
            let at = 3 * (line as usize * w + *x);
            out[at..at + 3].copy_from_slice(&colour(v));
        }
        *x += 1;
    };
    let mut i = 0;
    while i + 1 < data.len() {
        let (a, b) = (data[i], data[i + 1]);
        i += 2;
        match (a, b) {
            (0, 0) => {
                line -= 1;
                x = 0;
            }
            (0, 1) => break,
            (0, 2) => {
                x += usize::from(data.get(i).copied().unwrap_or(0));
                line -= i64::from(data.get(i + 1).copied().unwrap_or(0));
                i += 2;
            }
            (0, n) => {
                for _ in 0..n {
                    put(&mut x, line, data.get(i).copied().unwrap_or(0));
                    i += 1;
                }
                i += usize::from(n % 2);
            }
            (n, v) => {
                for _ in 0..n {
                    put(&mut x, line, v);
                }
            }
        }
    }
}

pub(super) fn write(name: &str, image: &Image<'_>) -> Result<()> {
    let bad = |why: &str| failed(Format::Bmp, why);
    if image.ndim() != 2 {
        return bad("BMPImageIO cannot write images with a dimension != 2");
    }
    if image.component != Component::U8 {
        return bad("BMPImageIO supports unsigned char only");
    }
    let c = image.components;
    if !matches!(c, 1 | 3 | 4) {
        return bad("BMPImageIO supports 1,3 or 4 components only");
    }
    let g = image.geometry;
    let (w, rows) = (g.size[0], g.size[1]);
    let padded = (w * c).div_ceil(4) * 4;
    let start = if c == 1 { 54 + 1024 } else { 54 };
    let mut out: Vec<u8> = b"BM".to_vec();
    let mut int = |v: u32| out.extend_from_slice(&v.to_le_bytes());
    int((start + padded * rows) as u32);
    int(0);
    int(start as u32);
    int(40);
    int(w as u32);
    int(rows as u32);
    int(1 | (8 * c as u32) << 16);
    int(0);
    int((padded * rows) as u32);
    // Pixels a metre.
    for s in &g.spacing[..2] {
        int((1000.0 / s + 0.5).floor() as u32);
    }
    int(0);
    int(0);
    if c == 1 {
        // The fourth byte is the last letter of `BM`, left in ITK's variable.
        for v in 0..=255u8 {
            out.extend_from_slice(&[v, v, v, b'M']);
        }
    }
    for row in image.data.chunks_exact((w * c).max(1)).rev() {
        for v in row.chunks_exact(c) {
            match v {
                [r, g, b] => out.extend_from_slice(&[*b, *g, *r]),
                [r, g, b, a] => out.extend_from_slice(&[*b, *g, *r, *a]),
                _ => out.extend_from_slice(v),
            }
        }
        out.resize(out.len() + padded - w * c, 0);
    }
    write_file(Path::new(name), Format::Bmp, &[&out])
}
