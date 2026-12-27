// SPDX-License-Identifier: Apache-2.0 AND IJG
//! JPEG images (`.jpg`, `.jpeg`): ITK 5.4.5's `JPEGImageIO` over IJG's libjpeg 9f (this software
//! is based in part on the work of the Independent JPEG Group; `LICENSES/IJG.txt`). Gray images of
//! 8 bits are written progressive, at quality 95, with optimal Huffman tables. Gray, colour and
//! four-ink images are read through the decoder of [`crate::jpeg`] as release 9f reads them; four inks
//! become red, green and blue, taken as inverted, as Photoshop writes them.
//!
//! **ITK-138.** The spacing is written as dots an inch or a centimetre, whichever is closer; in
//! the second case ITK marks the numbers as having no unit, so that they are never read back.

use std::path::Path;

use larmorx_core::defects::{self, Notices};

use super::{
    Component, Dictionary, Format, Header, Image, Pixel, Result, Samples, failed, file_bytes,
    has_extension, unsupported, write_file,
};
use crate::jpeg as ijg;

pub(super) const EXTENSIONS: [&str; 4] = [".jpg", ".JPG", ".jpeg", ".JPEG"];

pub(super) fn can_read(path: &Path, name: &str, head: &[u8]) -> bool {
    has_extension(name, &EXTENSIONS, false)
        && head.starts_with(&[0xff, 0xd8])
        && std::fs::read(path).is_ok_and(|b| {
            ijg::read_own_header(&b, &mut larmorx_core::cfmt::Silent, options()).is_ok()
        })
}

fn options() -> (ijg::Options, ijg::Reading) {
    let reading = ijg::Reading {
        release: ijg::Release::R9f,
        ..Default::default()
    };
    (ijg::Options::default(), reading)
}

fn header_of(h: &ijg::Header) -> Header {
    let components = match h.num_components {
        1 => 1,
        3 | 4 => 3,
        n => n as usize,
    };
    let size = vec![h.image_width as usize, h.image_height as usize];
    let mut out = Header::new(Format::Jpeg, Component::U8, size);
    out.dictionary = Dictionary::new();
    out.components = components;
    out.pixel = match h.num_components {
        1 => Pixel::Scalar,
        3 | 4 => Pixel::Rgb,
        // "JPEG image may be opened incorrectly", ITK says.
        _ => Pixel::Vector,
    };
    let (x, y) = (f64::from(h.x_density), f64::from(h.y_density));
    let unit = match h.density_unit {
        1 => 25.4,
        2 => 10.0,
        _ => 0.0,
    };
    if unit > 0.0 && x > 0.0 && y > 0.0 {
        out.spacing = vec![unit / x, unit / y];
    }
    out
}

fn fatal<T>(path: &Path) -> Result<T> {
    failed(
        Format::Jpeg,
        format!("JPEG fatal error in the file: {}", path.display()),
    )
}

pub(super) fn read_header(path: &Path) -> Result<Header> {
    let b = file_bytes(path, Format::Jpeg)?;
    match ijg::read_own_header(&b, &mut larmorx_core::cfmt::Silent, options()) {
        Ok(h) => Ok(header_of(&h)),
        Err(_) => fatal(path),
    }
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let h = read_header(path)?;
    let b = file_bytes(path, Format::Jpeg)?;
    let mut out = Vec::with_capacity(h.values());
    let width = h.size[0];
    // What is wrong after the last row is no matter, as in ITK; rows that are missing are.
    let _ = ijg::decode_own(
        &b,
        &mut larmorx_core::cfmt::Silent,
        options(),
        notices,
        &mut |row| {
            if h.pixel != Pixel::Rgb || row.len() != 4 * width {
                out.extend_from_slice(row);
                return;
            }
            for ink in row.as_chunks::<4>().0 {
                let black = f32::from(ink[3]);
                out.extend(
                    ink[..3]
                        .iter()
                        .map(|v| (f32::from(*v) * black / 255.0) as u8),
                );
            }
        },
    );
    if out.len() != h.values() {
        return fatal(path);
    }
    Ok((h, Samples::U8(out)))
}

// ------------------------------------------------------------------------------------------------
// Writing: `jchuff.c`'s progressive coding, `jcmarker.c`, `jcparam.c`'s script for one component.

/// The scans of `jpeg_simple_progression`: first and last coefficient, `Ah`, `Al`.
const SCANS: [(usize, usize, u8, u8); 6] = [
    (0, 0, 0, 1),
    (1, 5, 0, 2),
    (6, 63, 0, 2),
    (1, 63, 2, 1),
    (0, 0, 1, 0),
    (1, 63, 1, 0),
];

/// What a scan is made of: Huffman symbols and plain bits.
enum Item {
    Symbol(u8),
    Bits(u32, u8),
}

/// `MAX_CORR_BITS`.
const MAX_CORRECTIONS: usize = 1000;

/// The items of one scan over the blocks' coefficients (in zigzag order).
fn scan(blocks: &[[i32; 64]], (first, last, ah, al): (usize, usize, u8, u8)) -> Vec<Item> {
    let mut out = Vec::new();
    let bits = |v: i32| 32 - v.leading_zeros();
    if first == 0 {
        let mut before = 0;
        for b in blocks {
            if ah != 0 {
                out.push(Item::Bits((b[0] >> al) as u32 & 1, 1));
                continue;
            }
            let dc = b[0] >> al;
            let d = dc - before;
            before = dc;
            let n = bits(d.abs());
            out.push(Item::Symbol(n as u8));
            if n > 0 {
                let v = if d < 0 { d - 1 } else { d };
                out.push(Item::Bits(v as u32 & ((1 << n) - 1), n as u8));
            }
        }
        return out;
    }
    let mut run = 0u32;
    let mut corrections: Vec<u8> = Vec::new();
    let emit = |out: &mut Vec<Item>, bits: &[u8]| {
        out.extend(bits.iter().map(|b| Item::Bits(u32::from(*b), 1)));
    };
    let emit_run = |out: &mut Vec<Item>, run: &mut u32, corrections: &mut Vec<u8>| {
        if *run > 0 {
            let n = 31 - run.leading_zeros();
            out.push(Item::Symbol((n << 4) as u8));
            if n > 0 {
                out.push(Item::Bits(*run & ((1 << n) - 1), n as u8));
            }
            *run = 0;
            emit(out, corrections);
            corrections.clear();
        }
    };
    for b in blocks {
        let mut zeros = 0;
        if ah == 0 {
            for &c in &b[first..=last] {
                let v = c.abs() >> al;
                if v == 0 {
                    zeros += 1;
                    continue;
                }
                emit_run(&mut out, &mut run, &mut corrections);
                while zeros > 15 {
                    out.push(Item::Symbol(0xf0));
                    zeros -= 16;
                }
                let n = bits(v);
                out.push(Item::Symbol((zeros << 4) as u8 + n as u8));
                let v = if c < 0 { !v } else { v };
                out.push(Item::Bits(v as u32 & ((1 << n) - 1), n as u8));
                zeros = 0;
            }
            if zeros > 0 {
                run += 1;
                if run == 0x7fff {
                    emit_run(&mut out, &mut run, &mut corrections);
                }
            }
            continue;
        }
        let end = (first..=last)
            .rev()
            .find(|&k| b[k].abs() >> al == 1)
            .unwrap_or(0);
        let mut own: Vec<u8> = Vec::new();
        for (k, &c) in b.iter().enumerate().take(last + 1).skip(first) {
            let v = c.abs() >> al;
            if v == 0 {
                zeros += 1;
                continue;
            }
            while zeros > 15 && k <= end {
                emit_run(&mut out, &mut run, &mut corrections);
                out.push(Item::Symbol(0xf0));
                zeros -= 16;
                emit(&mut out, &own);
                own.clear();
            }
            if v > 1 {
                own.push((v & 1) as u8);
                continue;
            }
            emit_run(&mut out, &mut run, &mut corrections);
            out.push(Item::Symbol((zeros << 4) as u8 + 1));
            out.push(Item::Bits(u32::from(c >= 0), 1));
            emit(&mut out, &own);
            own.clear();
            zeros = 0;
        }
        if zeros > 0 || !own.is_empty() {
            run += 1;
            corrections.append(&mut own);
            if run == 0x7fff || corrections.len() > MAX_CORRECTIONS - 64 + 1 {
                emit_run(&mut out, &mut run, &mut corrections);
            }
        }
    }
    emit_run(&mut out, &mut run, &mut corrections);
    out
}

/// `jpeg_gen_optimal_table` of libjpeg 9: the number of codes of each length (1 to 16) and the
/// symbols by falling frequency.
fn optimal_table(count: &[u32; 256]) -> ([u8; 17], Vec<u8>) {
    let mut freq = [0i64; 257];
    for (f, c) in freq.iter_mut().zip(count) {
        *f = i64::from(*c);
    }
    freq[256] = 1;
    // The symbols by falling frequency, the smaller symbol first among equal ones.
    let mut symbols: Vec<usize> = (0..256).filter(|&i| freq[i] > 0).collect();
    symbols.sort_by_key(|&i| std::cmp::Reverse(freq[i]));
    let mut length = [0usize; 257];
    let mut next: [Option<usize>; 257] = [None; 257];
    loop {
        // The two smallest frequencies, the larger symbol among equal ones.
        let smallest = |skip: Option<usize>, freq: &[i64; 257]| -> Option<usize> {
            let mut found: Option<usize> = None;
            for i in 0..257 {
                if freq[i] > 0 && Some(i) != skip && found.is_none_or(|f| freq[i] <= freq[f]) {
                    found = Some(i);
                }
            }
            found
        };
        let Some(a) = smallest(None, &freq) else {
            break;
        };
        let Some(b) = smallest(Some(a), &freq) else {
            break;
        };
        freq[a] += freq[b];
        freq[b] = 0;
        let mut lengthen = |mut i: usize| {
            length[i] += 1;
            while let Some(n) = next[i] {
                i = n;
                length[i] += 1;
            }
            i
        };
        let end = lengthen(a);
        lengthen(b);
        next[end] = Some(b);
    }
    let mut bits = [0i32; 64];
    for l in length.iter().filter(|l| **l > 0) {
        bits[*l] += 1;
    }
    for i in (17..64).rev() {
        while bits[i] > 0 {
            let mut j = i - 2;
            while bits[j] == 0 {
                j -= 1;
            }
            bits[i] -= 2;
            bits[i - 1] += 1;
            bits[j + 1] += 2;
            bits[j] -= 1;
        }
    }
    let longest = (1..=16).rev().find(|&i| bits[i] > 0).expect("a code");
    bits[longest] -= 1;
    (
        std::array::from_fn(|i| bits[i] as u8),
        symbols.into_iter().map(|s| s as u8).collect(),
    )
}

/// The entropy-coded bytes: high bits first, a zero after each `0xFF`, ones at the end.
#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    held: u64,
    count: u32,
}

impl BitWriter {
    fn put(&mut self, v: u32, n: u32) {
        self.held = (self.held << n) | u64::from(v);
        self.count += n;
        while self.count >= 8 {
            self.count -= 8;
            let b = (self.held >> self.count) as u8;
            self.out.push(b);
            if b == 0xff {
                self.out.push(0);
            }
        }
        self.held &= (1 << self.count) - 1;
    }
}

/// The quantised coefficients of every block, in zigzag order (`forward_DCT`, the right and
/// lower edges repeated).
fn blocks(data: &[u8], w: usize, rows: usize, quant: &[i32; 64]) -> Vec<[i32; 64]> {
    use rayon::prelude::*;
    let (across, down) = (w.div_ceil(8), rows.div_ceil(8));
    (0..across * down)
        .into_par_iter()
        .map(|b| {
            let (bx, by) = (b % across, b / across);
            let mut s: [i32; 64] = std::array::from_fn(|i| {
                let x = (8 * bx + i % 8).min(w - 1);
                let y = (8 * by + i / 8).min(rows - 1);
                i32::from(data[y * w + x]) - 128
            });
            ijg::fdct_islow(&mut s);
            std::array::from_fn(|k| {
                let at = ijg::NATURAL_ORDER[k];
                let q = quant[at] << 3;
                let v = (s[at].abs() + (q >> 1)) / q;
                if s[at] < 0 { -v } else { v }
            })
        })
        .collect()
}

/// The unit (1: inch, 2: centimetre) and the dots per unit that hold the spacing best; `None` for a
/// spacing that is not positive.
fn density(spacing: &[f64]) -> Option<(u8, u16, u16)> {
    let (x, y) = (spacing[0], spacing[1]);
    if !(x > 0.0 && y > 0.0) {
        return None;
    }
    // x86-64's conversion to 16 bits: the low ones of the truncation.
    let dots = |unit: f64, s: f64| (unit / s + 0.5) as i64 as u16;
    let error = |unit: f64| {
        (unit / x - f64::from(dots(unit, x))).abs() + (unit / y - f64::from(dots(unit, y))).abs()
    };
    let (code, unit) = if error(25.4) <= error(10.0) {
        (1, 25.4)
    } else {
        (2, 10.0)
    };
    Some((code, dots(unit, x), dots(unit, y)))
}

pub(super) fn write(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    let bad = |why: &str| failed(Format::Jpeg, why);
    if image.ndim() != 2 {
        return bad("JPEG Writer can only write 2-dimensional images");
    }
    if image.component != Component::U8 {
        return bad("JPEG supports unsigned char only");
    }
    let g = image.geometry;
    let (w, rows) = (g.size[0], g.size[1]);
    if w > 65500 || rows > 65500 {
        return bad("JPEG: image is too large");
    }
    if image.components != 1 {
        return unsupported(format!(
            "{name}: JPEG images of {} components are not supported yet",
            image.components
        ));
    }
    let (mut unit, dx, dy) = density(&g.spacing).unwrap_or((0, 1, 1));
    if unit == 2 {
        if notices.fix() {
            notices.add(
                &defects::ITK_138,
                format!("the spacing of '{name}' is written as dots per centimetre; ITK writes the numbers without their unit"),
            );
        } else {
            unit = 0;
            notices.add(
                &defects::ITK_138,
                format!("the dots per centimetre of '{name}' have no unit, as in ITK"),
            );
        }
    }
    // jpeg_set_quality(95)
    let quant: [i32; 64] = std::array::from_fn(|i| {
        ((ijg::STD_LUMINANCE_QUANT[i] as i32 * 10 + 50) / 100).clamp(1, 255)
    });
    let mut out: Vec<u8> = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16];
    out.extend_from_slice(b"JFIF\0\x01\x01");
    out.push(unit);
    out.extend_from_slice(&dx.to_be_bytes());
    out.extend_from_slice(&dy.to_be_bytes());
    out.extend_from_slice(&[0, 0, 0xff, 0xdb, 0, 67, 0]);
    out.extend(ijg::NATURAL_ORDER.iter().map(|&k| quant[k] as u8));
    out.extend_from_slice(&[0xff, 0xc2, 0, 11, 8]);
    out.extend_from_slice(&(rows as u16).to_be_bytes());
    out.extend_from_slice(&(w as u16).to_be_bytes());
    out.extend_from_slice(&[1, 1, 0x11, 0]);
    let blocks = blocks(image.data, w, rows, &quant);
    for s in SCANS {
        let (first, last, ah, al) = s;
        let items = scan(&blocks, s);
        let mut codes = [(0u32, 0u32); 256];
        // A refinement of the first coefficient is made of plain bits.
        if first > 0 || ah == 0 {
            let mut count = [0u32; 256];
            for i in &items {
                if let Item::Symbol(s) = i {
                    count[usize::from(*s)] += 1;
                }
            }
            let (bits, symbols) = optimal_table(&count);
            out.extend_from_slice(&[0xff, 0xc4]);
            out.extend_from_slice(&(symbols.len() as u16 + 19).to_be_bytes());
            out.push(if first > 0 { 0x10 } else { 0 });
            out.extend_from_slice(&bits[1..]);
            out.extend_from_slice(&symbols);
            let (mut code, mut next) = (0u32, symbols.iter());
            for (length, n) in bits.iter().enumerate().skip(1) {
                for s in next.by_ref().take(usize::from(*n)) {
                    codes[usize::from(*s)] = (code, length as u32);
                    code += 1;
                }
                code <<= 1;
            }
        }
        out.extend_from_slice(&[0xff, 0xda, 0, 8, 1, 1, 0]);
        out.extend_from_slice(&[first as u8, last as u8, ah << 4 | al]);
        let mut coded = BitWriter::default();
        for i in &items {
            match i {
                Item::Symbol(s) => {
                    let (code, n) = codes[usize::from(*s)];
                    coded.put(code, n);
                }
                Item::Bits(v, n) => coded.put(*v, u32::from(*n)),
            }
        }
        if coded.count > 0 {
            coded.put(0x7f >> (coded.count - 1), 8 - coded.count);
        }
        out.append(&mut coded.out);
    }
    out.extend_from_slice(&[0xff, 0xd9]);
    write_file(Path::new(name), Format::Jpeg, &[&out])
}
