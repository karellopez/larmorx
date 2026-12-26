// SPDX-License-Identifier: Apache-2.0 AND libtiff
//! TIFF images (`.tif`, `.tiff`) and Zeiss LSM files (`.lsm`): ITK 5.4.5's `TIFFImageIO` and
//! `LSMImageIO` over libtiff 4.0.3 (Sam Leffler, Silicon Graphics; `LICENSES/libtiff.txt`).
//!
//! Written: little-endian files of one page for a 2D image and one for each slice of a 3D one,
//! PackBits data in strips of about 1 MiB, the in-plane spacing as the resolution (the spacing
//! across the slices has no place), the directories laid out as libtiff's. Read: strips of 8-,
//! 16- and 32-bit samples side by side, plain, PackBits, LZW or Deflate, with a predictor; gray,
//! RGB and palettes; TIFF of either byte order and BigTIFF. What ITK hands to libtiff's RGBA
//! reader (tiles, separate planes, 1 to 4 bits, other colour spaces and codecs) is not
//! supported yet.
//!
//! - **ITK-140.** Pages of 32-bit integers are never read: the voxels are what the memory holds.
//! - **ITK-141.** With thumbnails or masks among the pages, each page after one is put a page too
//!   far, the last ones beyond the image.
//! - **ITK-142.** A gray image with an alpha channel gives the first half of each row, gray and
//!   alpha values in turn.
//! - **ITK-143.** A 2D image written as LSM lacks the Zeiss block, and so its spacing.

use std::borrow::Cow;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use larmorx_core::defects::{self, Notices};
use rayon::prelude::*;

use super::{
    Component, Dictionary, Format, Header, Image, Pixel, Result, Samples, failed, file_bytes,
    has_extension, one_slice_only, swap_elements, unsupported, write_with,
};

/// The Zeiss tag and the size of its block.
const LSM: u16 = 34412;
const LSM_SIZE: usize = 512;

/// The fields of a directory: tag, type, the values' bytes in the machine's order.
struct Field {
    tag: u16,
    kind: u16,
    count: usize,
    bytes: Vec<u8>,
}

impl Field {
    fn numbers(&self) -> Vec<u64> {
        match self.kind {
            1 | 6 | 7 => self.bytes.iter().map(|b| u64::from(*b)).collect(),
            3 | 8 => {
                let two = self.bytes.as_chunks().0;
                two.iter().map(|b| u16::from_le_bytes(*b).into()).collect()
            }
            4 | 9 | 13 => {
                let four = self.bytes.as_chunks().0;
                four.iter().map(|b| u32::from_le_bytes(*b).into()).collect()
            }
            16..=18 => {
                let eight = self.bytes.as_chunks().0;
                eight.iter().map(|b| u64::from_le_bytes(*b)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// A rational or a real number as the `float` libtiff keeps.
    fn float(&self) -> Option<f32> {
        let b = &self.bytes;
        Some(match self.kind {
            5 | 10 if b.len() >= 8 => {
                let int = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().expect("four"));
                let (n, d) = (int(0), int(4));
                if d == 0 {
                    0.0
                } else if self.kind == 5 {
                    (f64::from(n) / f64::from(d)) as f32
                } else {
                    (f64::from(n as i32) / f64::from(d as i32)) as f32
                }
            }
            11 if b.len() >= 4 => f32::from_le_bytes(b[..4].try_into().expect("four")),
            12 if b.len() >= 8 => f64::from_le_bytes(b[..8].try_into().expect("eight")) as f32,
            _ => return None,
        })
    }
}

struct Page {
    fields: Vec<Field>,
}

impl Page {
    fn get(&self, tag: u16) -> Option<&Field> {
        self.fields.iter().find(|f| f.tag == tag)
    }

    fn number(&self, tag: u16) -> Option<u64> {
        self.get(tag)?.numbers().first().copied()
    }
}

struct File {
    bytes: Vec<u8>,
    big_endian: bool,
    pages: Vec<Page>,
}

/// `TIFFOpen`'s test of the header: the byte order and 42 (43: BigTIFF).
fn magic(head: &[u8]) -> Option<(bool, bool)> {
    match head.get(..4)? {
        [b'I', b'I', 42, 0] => Some((false, false)),
        [b'M', b'M', 0, 42] => Some((true, false)),
        [b'I', b'I', 43, 0] => Some((false, true)),
        [b'M', b'M', 0, 43] => Some((true, true)),
        _ => None,
    }
}

fn open(path: &Path, format: Format) -> Result<File> {
    let bytes = file_bytes(path, format)?;
    let bad = |why: &str| {
        failed(
            format,
            format!("Cannot open file {}! ({why})", path.display()),
        )
    };
    let Some((big_endian, wide)) = magic(&bytes) else {
        return bad("not a TIFF file");
    };
    let int = |at: usize, n: usize| -> Option<u64> {
        let b = bytes.get(at..at.checked_add(n)?)?;
        let fold = |v: u64, b: &u8| v << 8 | u64::from(*b);
        Some(if big_endian {
            b.iter().fold(0, fold)
        } else {
            b.iter().rev().fold(0, fold)
        })
    };
    let (word, entry) = if wide { (8, 20) } else { (4, 12) };
    let mut pages: Vec<Page> = Vec::new();
    let mut seen: Vec<u64> = Vec::new();
    let mut next = int(if wide { 8 } else { 4 }, word).unwrap_or(0);
    while next != 0 && !seen.contains(&next) {
        seen.push(next);
        let at = next as usize;
        let head = if wide { 8 } else { 2 };
        let Some(n) = int(at, head) else { break };
        let first = at + head;
        let mut fields = Vec::new();
        for i in 0..n as usize {
            let e = first + i * entry;
            let (Some(tag), Some(kind), Some(count)) = (int(e, 2), int(e + 2, 2), int(e + 4, word))
            else {
                break;
            };
            let size = match kind {
                1 | 2 | 6 | 7 => 1,
                3 | 8 => 2,
                4 | 9 | 11 | 13 => 4,
                5 | 10 | 12 | 16 | 17 | 18 => 8,
                _ => continue,
            };
            let length = (count as usize).saturating_mul(size);
            let from = if length <= word {
                e + 4 + word
            } else {
                int(e + 4 + word, word).unwrap_or(0) as usize
            };
            let Some(b) = bytes.get(from..from.saturating_add(length)) else {
                continue;
            };
            let mut b = b.to_vec();
            if big_endian {
                swap_elements(&mut b, if matches!(kind, 5 | 10) { 4 } else { size });
            }
            fields.push(Field {
                tag: tag as u16,
                kind: kind as u16,
                count: count as usize,
                bytes: b,
            });
        }
        pages.push(Page { fields });
        next = int(first + n as usize * entry, word).unwrap_or(0);
    }
    if pages.is_empty() || pages[0].number(256).is_none() || pages[0].number(257).is_none() {
        return bad("no image in it");
    }
    Ok(File {
        bytes,
        big_endian,
        pages,
    })
}

/// Any name for TIFF; an LSM file by its extension and the Zeiss tag.
pub(super) fn can_read(path: &Path, name: &str, head: &[u8], format: Format) -> bool {
    magic(head).is_some()
        && (format == Format::Tiff || has_extension(name, &[".lsm"], true))
        && open(path, format).is_ok_and(|f| format == Format::Tiff || f.pages[0].get(LSM).is_some())
}

/// What a page's samples are.
#[derive(Clone, Copy, PartialEq)]
enum Colours {
    Gray,
    Rgb,
    /// A palette of grays, or of colours.
    PaletteGray,
    PaletteRgb,
}

struct Layout {
    header: Header,
    /// The pages that are slices, and the ones left out before each.
    slices: Vec<usize>,
    colours: Colours,
    width: usize,
    height: usize,
    samples: usize,
    bits: usize,
    map: Vec<u16>,
}

/// The names libtiff gives the text fields it keeps in its list of custom fields.
const TEXTS: [(u16, &str); 11] = [
    (269, "DocumentName"),
    (270, "ImageDescription"),
    (271, "Make"),
    (272, "Model"),
    (285, "PageName"),
    (305, "Software"),
    (306, "DateTime"),
    (315, "Artist"),
    (316, "HostComputer"),
    (337, "TargetPrinter"),
    (33432, "Copyright"),
];

fn layout(path: &Path, f: &File, format: Format, notices: &mut Notices) -> Result<Layout> {
    let page = &f.pages[0];
    let or = |tag: u16, default: u64| page.number(tag).unwrap_or(default);
    let (width, height) = (or(256, 0) as usize, or(257, 0) as usize);
    let samples = or(277, 1) as usize;
    let bits = or(258, 1) as usize;
    let sample_format = or(339, 1);
    let photometric = page.number(262);
    let orientation = or(274, 1);
    let compression = or(259, 1);
    let not_yet = |what: &str| {
        unsupported(format!(
            "{}: TIFF images with {what} are not supported yet",
            path.display()
        ))
    };
    if bits == 64 {
        // `TIFFRGBAImageOK`.
        return failed(
            format,
            "Unable to read tiff file: Sorry, can not handle images with 64-bit samples",
        );
    }
    if page.get(322).is_some() || page.get(323).is_some() {
        return not_yet("tiles");
    }
    if !matches!(compression, 1 | 5 | 8 | 32773 | 32946) {
        return not_yet(&format!("compression {compression}"));
    }
    if !matches!(bits, 8 | 16 | 32) {
        return not_yet(&format!("{bits} bits per sample"));
    }
    if or(284, 1) != 1 && samples != 1 {
        return not_yet("separate planes");
    }
    if !matches!(orientation, 1 | 4) {
        return not_yet(&format!("orientation {orientation}"));
    }
    let map: Vec<u16> = page
        .get(320)
        .map(|m| m.numbers().iter().map(|v| *v as u16).collect())
        .unwrap_or_default();
    let colours = match photometric {
        Some(2) => Colours::Rgb,
        Some(0 | 1) => Colours::Gray,
        Some(3) if bits != 32 && map.len() == 3 << bits => {
            let n = 1usize << bits;
            if (0..n).all(|i| map[i] == map[n + i] && map[i] == map[2 * n + i]) {
                Colours::PaletteGray
            } else {
                Colours::PaletteRgb
            }
        }
        _ => return not_yet("these colours"),
    };
    let palette = matches!(colours, Colours::PaletteGray | Colours::PaletteRgb);
    let component = if palette {
        if map.iter().any(|v| *v > 255) {
            Component::U16
        } else {
            Component::U8
        }
    } else {
        match (bits, sample_format) {
            (8, 2) => Component::I8,
            (8, _) => Component::U8,
            (32, 2) => Component::I32,
            (32, 3) => Component::F32,
            (32, _) => Component::U32,
            (_, 2) => Component::I16,
            _ => Component::U16,
        }
    };

    // Pages that are thumbnails or masks of others are left out.
    let kind = |p: &Page| p.number(254);
    let several = f.pages.len() > 1;
    let left_out = |p: &Page| several && kind(p).is_some_and(|k| k & 5 != 0);
    let mut slices: Vec<usize> = (0..f.pages.len())
        .filter(|&i| !left_out(&f.pages[i]))
        .collect();
    let whole = f.pages.iter().filter(|p| kind(p) == Some(0)).count();
    if several && whole > 0 {
        slices.truncate(whole);
    }
    let gap = slices.iter().enumerate().any(|(k, &i)| i != k);
    if gap && slices.len() > 1 {
        let name = path.display();
        if notices.reproduce() {
            notices.add(
                &defects::ITK_141,
                format!("'{name}' has thumbnails or masks before other pages: refused (ITK writes beyond its image)"),
            );
            return failed(format, "pages placed beyond the image");
        }
        notices.add(
            &defects::ITK_141,
            format!("the pages of '{name}' follow each other without its thumbnails and masks; ITK leaves their places open and writes beyond the image"),
        );
    }
    let mut size = vec![width, height];
    if slices.len() > 1 {
        size.push(slices.len());
    } else {
        slices = vec![0];
    }
    let mut h = Header::new(format, component, size);
    h.dictionary = Dictionary::new();
    (h.components, h.pixel) = match colours {
        Colours::Gray | Colours::PaletteGray => (1, Pixel::Scalar),
        Colours::Rgb => (samples, Pixel::Rgb),
        Colours::PaletteRgb => (3, Pixel::Rgb),
    };
    let unit = match page.number(296) {
        Some(2) => 25.4,
        Some(3) => 10.0,
        _ => 0.0,
    };
    let resolution = |tag: u16| page.get(tag).and_then(Field::float).unwrap_or(1.0);
    let (x, y) = (resolution(282), resolution(283));
    if unit > 0.0 && x > 0.0 && y > 0.0 {
        h.spacing[0] = unit / f64::from(x);
        h.spacing[1] = unit / f64::from(y);
    }
    for (tag, name) in TEXTS {
        if let Some(t) = page.get(tag).filter(|t| t.kind == 2 && t.count > 0) {
            let end = t.bytes.iter().position(|b| *b == 0).unwrap_or(t.count);
            h.dictionary.text(name, &t.bytes[..end]);
        }
    }
    if format == Format::Lsm
        && let Some(z) = page.get(LSM).filter(|z| z.bytes.len() == LSM_SIZE)
    {
        let double = |at: usize| f64::from_le_bytes(z.bytes[at..at + 8].try_into().expect("eight"));
        for (i, s) in h.spacing.iter_mut().enumerate() {
            *s = double(40 + 8 * i);
        }
    }
    Ok(Layout {
        header: h,
        slices,
        colours,
        width,
        height,
        samples,
        bits,
        map,
    })
}

pub(super) fn read_header(path: &Path, format: Format, notices: &mut Notices) -> Result<Header> {
    let f = open(path, format)?;
    layout(path, &f, format, notices).map(|l| l.header)
}

pub(super) fn read(
    path: &Path,
    format: Format,
    notices: &mut Notices,
) -> Result<(Header, Samples)> {
    let f = open(path, format)?;
    let l = layout(path, &f, format, notices)?;
    let h = l.header;
    let name = path.display();
    if matches!(h.component, Component::U32 | Component::I32) {
        if notices.reproduce() {
            notices.add(
                &defects::ITK_140,
                format!("the 32-bit integers of '{name}' are 0: ITK never reads them"),
            );
            let n = h.values();
            return Ok((h.clone(), Samples::zeros(h.component, n)));
        }
        notices.add(
            &defects::ITK_140,
            format!("the 32-bit integers of '{name}' are read; ITK leaves its memory unwritten"),
        );
    }
    let alpha = l.colours == Colours::Gray && l.samples > 1;
    if alpha {
        notices.add(
            &defects::ITK_142,
            if notices.fix() {
                format!("the gray values of '{name}' are read without its other channels; ITK reads the first of a row's values, channels in turn")
            } else {
                format!("the rows of '{name}' hold gray and alpha values in turn, as in ITK")
            },
        );
    }
    let bytes = l.bits / 8;
    let row = l.width * l.samples * bytes;
    let voxel_bytes = h.component.size() * h.components;
    let mut out = Samples::zeros(h.component, h.values());
    let page_size = l.width * l.height * voxel_bytes;
    let n_colours = 1usize << l.bits.min(16);
    let reproduce = notices.reproduce();
    let bottom_up = f.pages[0].number(274) == Some(4);
    let pages: Vec<(&Page, &mut [u8])> = l
        .slices
        .iter()
        .map(|&i| &f.pages[i])
        .zip(out.bytes_mut().chunks_mut(page_size.max(1)))
        .collect();
    pages
        .into_par_iter()
        .map(|(page, out)| -> Result<()> {
            let raw = strips(page, &f, row, l.height, l.samples, bytes).or_else(|why| {
                failed(
                    format,
                    format!("Problem reading the rows of {name} ({why})"),
                )
            })?;
            for (y, line) in raw.chunks_exact(row.max(1)).enumerate() {
                let y = if bottom_up { l.height - 1 - y } else { y };
                let out = &mut out[y * l.width * voxel_bytes..][..l.width * voxel_bytes];
                match l.colours {
                    Colours::Rgb => out.copy_from_slice(line),
                    Colours::Gray if alpha && !reproduce => {
                        for (o, v) in out
                            .chunks_exact_mut(bytes)
                            .zip(line.chunks_exact(bytes * l.samples))
                        {
                            o.copy_from_slice(&v[..bytes]);
                        }
                    }
                    Colours::Gray => {
                        let n = out.len();
                        out.copy_from_slice(&line[..n]);
                    }
                    Colours::PaletteGray | Colours::PaletteRgb => {
                        let size = h.component.size();
                        for (o, v) in out
                            .chunks_exact_mut(voxel_bytes)
                            .zip(line.chunks_exact(bytes))
                        {
                            let i = if bytes == 1 {
                                usize::from(v[0])
                            } else {
                                usize::from(u16::from_ne_bytes([v[0], v[1]]))
                            };
                            for (c, o) in o.chunks_exact_mut(size).enumerate() {
                                let v = l.map[c * n_colours + i].to_ne_bytes();
                                o.copy_from_slice(&v[..size]);
                            }
                        }
                    }
                }
            }
            Ok(())
        })
        .collect::<Result<Vec<()>>>()?;
    Ok((h, out))
}

/// The rows of a page, unpacked, in the machine's byte order.
fn strips(
    page: &Page,
    f: &File,
    row: usize,
    height: usize,
    samples: usize,
    bytes: usize,
) -> std::result::Result<Vec<u8>, String> {
    let offsets = page.get(273).ok_or("no strips")?.numbers();
    let counts = page.get(279).map(Field::numbers).unwrap_or_default();
    let per_strip = page
        .number(278)
        .map_or(height, |r| (r as usize).clamp(1, height.max(1)));
    let compression = page.number(259).unwrap_or(1);
    let predictor = page.number(317).unwrap_or(1);
    let reversed = page.number(266) == Some(2);
    let mut out = vec![0u8; row * height];
    for (i, out) in out.chunks_mut((row * per_strip).max(1)).enumerate() {
        let from = *offsets.get(i).ok_or("a strip is missing")? as usize;
        let length = counts.get(i).map_or(out.len(), |c| *c as usize);
        let end = from.saturating_add(length).min(f.bytes.len());
        let mut data = f
            .bytes
            .get(from..end)
            .ok_or("a strip lies outside the file")?;
        let turned: Vec<u8>;
        if reversed {
            turned = data.iter().map(|b| b.reverse_bits()).collect();
            data = &turned;
        }
        match compression {
            1 => {
                if data.len() < out.len() {
                    return Err("a strip ends early".into());
                }
                out.copy_from_slice(&data[..out.len()]);
            }
            32773 => unpack_bits(data, out)?,
            5 => lzw(data, out)?,
            _ => super::meta::inflate(data, out).map_err(|e| e.to_string())?,
        }
        if f.big_endian {
            swap_elements(out, bytes);
        }
        match predictor {
            1 => {}
            2 => out
                .chunks_exact_mut(row.max(1))
                .for_each(|r| add_left(r, samples, bytes)),
            _ => return Err(format!("predictor {predictor} is not supported yet")),
        }
    }
    Ok(out)
}

/// The horizontal predictor: each sample is the difference from the one before it.
fn add_left(row: &mut [u8], samples: usize, bytes: usize) {
    let step = samples * bytes;
    for at in (step..row.len()).step_by(bytes) {
        let mut carry = 0u16;
        // Little-endian addition of `bytes` bytes.
        for k in 0..bytes {
            let s = u16::from(row[at + k]) + u16::from(row[at + k - step]) + carry;
            row[at + k] = s as u8;
            carry = s >> 8;
        }
    }
}

fn unpack_bits(data: &[u8], out: &mut [u8]) -> std::result::Result<(), String> {
    let (mut i, mut o) = (0, 0);
    while o < out.len() {
        let n = *data.get(i).ok_or("the packed data end early")? as i8;
        i += 1;
        if n >= 0 {
            let n = (n as usize + 1).min(out.len() - o);
            let from = data.get(i..i + n).ok_or("the packed data end early")?;
            out[o..o + n].copy_from_slice(from);
            i += n;
            o += n;
        } else if n != -128 {
            let n = ((1 - i32::from(n)) as usize).min(out.len() - o);
            let v = *data.get(i).ok_or("the packed data end early")?;
            out[o..o + n].fill(v);
            i += 1;
            o += n;
        }
    }
    Ok(())
}

/// TIFF's LZW: codes of 9 to 12 bits, high bits first, each length one code early.
fn lzw(data: &[u8], out: &mut [u8]) -> std::result::Result<(), String> {
    const CLEAR: usize = 256;
    const END: usize = 257;
    // Each code: where its string starts in the output, and its length.
    let mut table: Vec<(usize, usize)> = Vec::with_capacity(4096);
    let mut before: Option<(usize, usize)> = None;
    let (mut held, mut count, mut width) = (0u32, 0u32, 9u32);
    let mut bytes = data.iter();
    let mut o = 0;
    while o < out.len() {
        while count < width {
            held = held << 8 | u32::from(*bytes.next().ok_or("the packed data end early")?);
            count += 8;
        }
        count -= width;
        let code = (held >> count) as usize & ((1 << width) - 1);
        if code == END {
            return Err("the packed data end early".into());
        }
        if code == CLEAR {
            table.clear();
            width = 9;
            before = None;
            continue;
        }
        let start = o;
        let mut put = |out: &mut [u8], v: u8| {
            if o < out.len() {
                out[o] = v;
            }
            o += 1;
        };
        if code < 256 {
            put(out, code as u8);
        } else if let Some(&(from, length)) = table.get(code - 258) {
            for k in 0..length {
                let v = out[from + k];
                put(out, v);
            }
        } else if let (Some((from, length)), true) = (before, code - 258 == table.len()) {
            for k in 0..=length {
                let v = out[from + k % length];
                put(out, v);
            }
        } else {
            return Err("a code outside the table".into());
        }
        if let Some((from, length)) = before {
            // The string before and this one's first byte, which follows it in the output.
            table.push((from, length + 1));
        }
        before = Some((start, o - start));
        width = match table.len() + 258 + 1 {
            n if n >= 2048 => 12,
            n if n >= 1024 => 11,
            n if n >= 512 => 10,
            _ => 9,
        };
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------
// Writing

/// `PackBitsEncode` of one row.
fn pack_bits(row: &[u8], out: &mut Vec<u8>) {
    #[derive(PartialEq)]
    enum State {
        Base,
        Literal,
        Run,
        LiteralRun,
    }
    let mut state = State::Base;
    let mut literal = 0;
    let mut i = 0;
    while i < row.len() {
        let b = row[i];
        let mut n = row[i..].iter().take_while(|v| **v == b).count();
        i += n;
        loop {
            if state == State::LiteralRun {
                // Two equal bytes between literals join them.
                if n == 1 && out[out.len() - 2] == 0xff && out[literal] < 126 {
                    out[literal] += 2;
                    state = if out[literal] == 127 {
                        State::Base
                    } else {
                        State::Literal
                    };
                    let k = out.len();
                    out[k - 2] = out[k - 1];
                } else {
                    state = State::Run;
                }
                continue;
            }
            if n > 1 {
                state = if state == State::Literal {
                    State::LiteralRun
                } else {
                    State::Run
                };
                if n > 128 {
                    out.extend_from_slice(&[0x81, b]);
                    n -= 128;
                    continue;
                }
                out.extend_from_slice(&[(1 - n as i32) as u8, b]);
            } else if state == State::Literal {
                out[literal] += 1;
                if out[literal] == 127 {
                    state = State::Base;
                }
                out.push(b);
            } else {
                literal = out.len();
                out.extend_from_slice(&[0, b]);
                state = State::Literal;
            }
            break;
        }
    }
}

/// `TIFFWriteDirectoryTagCheckedRational` of the `float` libtiff keeps.
fn rational(v: f64) -> [u32; 2] {
    let v = f64::from(v as f32);
    let max = f64::from(u32::MAX);
    if v <= 0.0 {
        [0, 1]
    } else if v == f64::from(v as u32) {
        [v as u32, 1]
    } else if v < 1.0 {
        [(v * max) as u32, u32::MAX]
    } else {
        [u32::MAX, (max / v) as u32]
    }
}

struct Entry {
    tag: u16,
    kind: u16,
    count: u32,
    bytes: Vec<u8>,
}

impl Entry {
    fn shorts(tag: u16, v: &[u16]) -> Entry {
        Entry {
            tag,
            kind: 3,
            count: v.len() as u32,
            bytes: v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        }
    }

    fn longs(tag: u16, v: &[u32]) -> Entry {
        Entry {
            tag,
            kind: 4,
            count: v.len() as u32,
            bytes: v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        }
    }

    /// A `SHORT` where the value fits one.
    fn short_long(tag: u16, v: usize) -> Entry {
        match u16::try_from(v) {
            Ok(v) => Entry::shorts(tag, &[v]),
            Err(_) => Entry::longs(tag, &[v as u32]),
        }
    }

    fn rational(tag: u16, v: f64) -> Entry {
        Entry {
            kind: 5,
            count: 1,
            ..Entry::longs(tag, &rational(v))
        }
    }
}

/// The Zeiss block (`FillZeissStruct`).
fn zeiss(image: &Image<'_>) -> Vec<u8> {
    let g = image.geometry;
    let mut b = vec![0u8; LSM_SIZE];
    let depth = g.size.get(2).copied().unwrap_or(0);
    let ints = [
        0x0400_494c,
        LSM_SIZE as u32,
        g.size[0] as u32,
        g.size[1] as u32,
        depth as u32,
        image.components as u32,
        1,
        0,
        (128 * g.size[0] / g.size[1]) as u32,
        128,
    ];
    for (i, v) in ints.iter().enumerate() {
        b[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }
    for (i, s) in g.spacing.iter().take(3).enumerate() {
        b[40 + 8 * i..48 + 8 * i].copy_from_slice(&s.to_le_bytes());
    }
    b
}

pub(super) fn write(
    name: &str,
    format: Format,
    image: &Image<'_>,
    notices: &mut Notices,
) -> Result<()> {
    let lsm = format == Format::Lsm;
    let g = image.geometry;
    let n = image.ndim();
    let c = image.components;
    let known = matches!(
        (image.component, lsm),
        (Component::U8 | Component::U16, _)
            | (Component::I8 | Component::I16 | Component::F32, false)
    );
    if !lsm && !(2..=3).contains(&n) {
        return failed(format, "TIFF Writer can only write 2-d or 3-d images");
    }
    if !known {
        return failed(
            format,
            if lsm {
                "TIFF supports unsigned char and unsigned short"
            } else {
                "TIFF supports unsigned/signed char, unsigned/signed short, and float"
            },
        );
    }
    if n < 2 {
        return failed(format, "TIFF requires images to have at least 2 dimensions");
    }
    if image.data.len() > 2 << 30 {
        return unsupported(format!(
            "{name}: TIFF files of more than 2 GiB (BigTIFF) are not written yet"
        ));
    }
    if n > 3 {
        one_slice_only(name, format, g.size[2..].iter().product(), notices)?;
    }
    let mut block = lsm;
    if lsm && n != 3 {
        block = notices.fix();
        notices.add(
            &defects::ITK_143,
            if block {
                format!("'{name}' holds the Zeiss block with its spacing; ITK leaves it out of 2D images")
            } else {
                format!("'{name}' lacks the Zeiss block with its spacing, as ITK's 2D images do")
            },
        );
    }
    let (w, rows) = (g.size[0], g.size[1]);
    let pages = if n == 3 { g.size[2] } else { 1 };
    let bytes = image.component.size();
    let line = w * c * bytes;
    let sample_format = match image.component {
        Component::I8 | Component::I16 => Some(2u16),
        Component::F32 => Some(3),
        _ => None,
    };
    let per_strip = if lsm { rows } else { ((1 << 20) / line).max(1) };
    let pack = |page: &[u8]| -> Vec<Vec<u8>> {
        page.chunks(line * per_strip)
            .map(|strip| {
                let mut out = Vec::new();
                strip.chunks(line).for_each(|r| pack_bits(r, &mut out));
                out
            })
            .collect()
    };
    let entries = |page: usize, offsets: &[u32], counts: &[u32]| -> Vec<Entry> {
        // In the order libtiff lays the values out; the directory is sorted by tag.
        let mut e = vec![Entry::short_long(256, w), Entry::short_long(257, rows)];
        if !lsm {
            let resolution = |s: f64| if s != 0.0 { 25.4 / s } else { 0.0 };
            let (x, y) = (resolution(g.spacing[0]), resolution(g.spacing[1]));
            if x > 0.0 && y > 0.0 {
                e.push(Entry::rational(282, x));
                e.push(Entry::rational(283, y));
                e.push(Entry::shorts(296, &[2]));
            }
        }
        if n == 3 {
            e.push(Entry::longs(254, &[2]));
        }
        e.push(Entry::shorts(258, &vec![8 * bytes as u16; c]));
        e.push(Entry::shorts(
            259,
            &[if image.compress { 32773 } else { 1 }],
        ));
        e.push(Entry::shorts(262, &[if c == 1 { 1 } else { 2 }]));
        if !lsm {
            e.push(Entry::shorts(274, &[1]));
        }
        e.push(Entry::shorts(277, &[c as u16]));
        if !lsm {
            e.push(Entry::short_long(278, per_strip));
        }
        e.push(Entry::shorts(284, &[1]));
        if n == 3 && !lsm {
            e.push(Entry::shorts(297, &[page as u16, pages as u16]));
        }
        e.push(Entry::longs(279, counts));
        e.push(Entry::longs(273, offsets));
        if c > 3 {
            let mut extra = vec![0u16; c - 3];
            extra[0] = 1;
            e.push(Entry::shorts(338, &extra));
        }
        if let Some(f) = sample_format {
            e.push(Entry::shorts(339, &vec![f; c]));
        }
        if !lsm {
            e.push(Entry {
                tag: 305,
                kind: 2,
                count: 15,
                bytes: b"InsightToolkit\0".to_vec(),
            });
        }
        if block && page == 0 {
            e.push(Entry {
                tag: LSM,
                kind: 1,
                count: LSM_SIZE as u32,
                bytes: zeiss(image),
            });
        }
        e
    };
    // A few pages are packed at a time, side by side, and written in their order.
    let batch = 2 * rayon::current_num_threads();
    let all: Vec<&[u8]> = image.data.chunks(line * rows).take(pages).collect();
    write_with(Path::new(name), format, |f| {
        f.write_all(&[b'I', b'I', 42, 0, 0, 0, 0, 0])?;
        let (mut at, mut link) = (8usize, 4u64);
        for (first, some) in all.chunks(batch).enumerate() {
            let packed: Vec<Vec<Cow<'_, [u8]>>> = if image.compress {
                some.par_iter()
                    .map(|page| pack(page).into_iter().map(Cow::Owned).collect())
                    .collect()
            } else {
                some.iter()
                    .map(|page| page.chunks(line * per_strip).map(Cow::Borrowed).collect())
                    .collect()
            };
            for (k, strips) in packed.iter().enumerate() {
                let page = first * batch + k;
                let mut offsets = Vec::new();
                for s in strips {
                    offsets.push(at as u32);
                    f.write_all(s)?;
                    at += s.len();
                }
                let counts: Vec<u32> = strips.iter().map(|s| s.len() as u32).collect();
                if at % 2 == 1 {
                    f.write_all(&[0])?;
                    at += 1;
                }
                let e = entries(page, &offsets, &counts);
                // The page before (or the header) names this one's directory.
                f.seek(SeekFrom::Start(link))?;
                f.write_all(&(at as u32).to_le_bytes())?;
                f.seek(SeekFrom::End(0))?;
                let (directory, next) = directory(at, &e);
                f.write_all(&directory)?;
                link = (at + next) as u64;
                at += directory.len();
            }
        }
        Ok(())
    })
}

/// The bytes of a directory that starts at `at`, its values after it, and where in it the offset of
/// the next directory stands.
fn directory(at: usize, e: &[Entry]) -> (Vec<u8>, usize) {
    let mut data_at = at + 2 + 12 * e.len() + 4;
    let mut tail: Vec<u8> = Vec::new();
    let mut lines: Vec<(u16, Vec<u8>)> = Vec::new();
    for v in e {
        let mut l = Vec::with_capacity(12);
        l.extend_from_slice(&v.tag.to_le_bytes());
        l.extend_from_slice(&v.kind.to_le_bytes());
        l.extend_from_slice(&v.count.to_le_bytes());
        if v.bytes.len() <= 4 {
            l.extend_from_slice(&v.bytes);
            l.resize(12, 0);
        } else {
            // Values start at even places; the last one's padding is not written.
            if data_at % 2 == 1 {
                data_at += 1;
                tail.push(0);
            }
            l.extend_from_slice(&(data_at as u32).to_le_bytes());
            tail.extend_from_slice(&v.bytes);
            data_at += v.bytes.len();
        }
        lines.push((v.tag, l));
    }
    lines.sort_by_key(|l| l.0);
    let mut out = (e.len() as u16).to_le_bytes().to_vec();
    lines.iter().for_each(|l| out.extend_from_slice(&l.1));
    let next = out.len();
    out.extend_from_slice(&[0; 4]);
    out.append(&mut tail);
    (out, next)
}
