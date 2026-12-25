// SPDX-License-Identifier: Apache-2.0 AND libtiff
//! TIFF images (`.tif`, `.tiff`) and Zeiss LSM files (`.lsm`): ITK 5.4.5's `TIFFImageIO` and
//! `LSMImageIO` over libtiff 4.0.3 (Sam Leffler, Silicon Graphics; `LICENSES/libtiff.txt`).
//!
//! Written: little-endian files of one page for a 2D image and one for each slice of a 3D one,
//! PackBits data in strips of about 1 MiB, the in-plane spacing as the resolution (the spacing
//! across the slices has no place), the directories laid out as libtiff's. Read: samples of 8,
//! 16 and 32 bits, gray, RGB and palettes, plain, PackBits, LZW, Deflate or one of libtiff's rarer
//! codecs, with a predictor; TIFF of either byte order and BigTIFF; and through libtiff's RGBA
//! interface ([`rgba`]) samples of 1 to 4 bits and the other colour spaces. JPEG inside TIFF
//! (`tif_jpeg.c`) goes through [`crate::jpeg`] as release 9f reads it.
//!
//! - **ITK-171.** ITK reads strips of pixels itself; pictures in tiles or separate planes, or turned
//!   round, it hands to the RGBA interface, whatever their samples: 16-bit values lose their low byte
//!   and every picture gets an alpha channel, 32-bit ones are refused. By default they are read as
//!   the same picture in strips.
//! - **ITK-172.** The interface looks for the rows of a tile cut off by the picture's right edge at
//!   the wrong place when the picture is gray of 16 bits, or gray or a palette with further samples.
//! - **ITK-140.** Pages of 32-bit integers are never read: the voxels are what the memory holds.
//! - **ITK-141.** With thumbnails or masks among the pages, each page after one is put a page too
//!   far, the last ones beyond the image.
//! - **ITK-142.** A gray image with an alpha channel gives the first half of each row, gray and
//!   alpha values in turn.
//! - **ITK-143.** A 2D image written as LSM lacks the Zeiss block, and so its spacing.

use std::borrow::Cow;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use larmorx_core::cfmt::Silent;
use larmorx_core::defects::{self, Notices};
use rayon::prelude::*;

mod rgba;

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
    /// What the header, the directory and the values outside it take of the file.
    space: usize,
}

impl Page {
    fn get(&self, tag: u16) -> Option<&Field> {
        self.fields.iter().find(|f| f.tag == tag)
    }

    fn number(&self, tag: u16) -> Option<u64> {
        self.get(tag)?.numbers().first().copied()
    }

    /// What `TIFFReadDirectory` makes of values that cannot be: an orientation other than 1 to 8 is
    /// none, and a palette without its colours is gray, or red, green and blue.
    fn mended(mut self) -> Page {
        let value = |p: &Page, tag, default| p.number(tag).unwrap_or(default);
        if !(1..=8).contains(&value(&self, 274, 1)) {
            self.fields.retain(|f| f.tag != 274);
        }
        let bits = value(&self, 258, 1);
        let colours = self.get(320).map_or(0, |f| f.count as u64);
        if value(&self, 262, 0) == 3 && bits >= 8 && colours != 3 << bits.min(32) {
            let meant = if value(&self, 277, 1) == 3 { 2u16 } else { 1 };
            self.fields.retain(|f| !matches!(f.tag, 262 | 320));
            self.fields.push(Field {
                tag: 262,
                kind: 3,
                count: 1,
                bytes: meant.to_le_bytes().to_vec(),
            });
        }
        self
    }

    /// The bytes of each strip or tile, for those the file does not say, or says wrongly
    /// (`TIFFReadDirectory`'s and `EstimateStripByteCounts`' rules).
    fn counts(&self, plan: &Plan, offsets: &[u64], file: usize) -> Vec<u64> {
        let given = (self.get(if plan.tiled { 325 } else { 279 }))
            .or_else(|| self.get(279))
            .map(Field::numbers)
            .unwrap_or_default();
        let planes = if plan.separate {
            self.number(277).unwrap_or(1) as usize
        } else {
            1
        };
        let each = plan.height.div_ceil(plan.rows) * plan.width.div_ceil(plan.columns);
        let chunks = each * planes;
        let plain = self.number(259).unwrap_or(1) == 1;
        let (file, first) = (file as u64, offsets.first().copied().unwrap_or(0));
        let wrong = match given[..] {
            [] => true,
            [n] if chunks == 1 && first != 0 => {
                let picture = (plan.row_bytes * plan.height) as u64;
                n == 0 || plain && (n > file.saturating_sub(first) || n < picture)
            }
            [a, b, ..] => plain && !plan.separate && chunks > 2 && a != b && a != 0 && b != 0,
            _ => false,
        };
        if !wrong {
            return given;
        }
        if plain {
            let rows = if plan.tiled {
                plan.rows
            } else {
                plan.height / each.max(1)
            };
            return vec![(plan.row_bytes * rows) as u64; chunks];
        }
        let space = file.saturating_sub(self.space as u64) / planes.max(1) as u64;
        let mut counts = vec![space; chunks];
        if let (Some(last), Some(at)) = (counts.last_mut(), offsets.get(chunks - 1)) {
            *last = (*last).min(file.saturating_sub(*at));
        }
        counts
    }
}

/// A field's numbers, whole or not, as the `float`s libtiff keeps.
fn floats(field: &Field) -> Vec<f32> {
    let one = |at: usize, size: usize| {
        let part = Field {
            tag: field.tag,
            kind: field.kind,
            count: 1,
            bytes: field.bytes[at..at + size].to_vec(),
        };
        part.float().unwrap_or(0.0)
    };
    match field.kind {
        5 | 10 | 12 => (0..field.bytes.len() / 8).map(|i| one(8 * i, 8)).collect(),
        11 => (0..field.bytes.len() / 4).map(|i| one(4 * i, 4)).collect(),
        _ => field.numbers().iter().map(|v| *v as f32).collect(),
    }
}

struct File {
    path: PathBuf,
    bytes: Vec<u8>,
    big_endian: bool,
    pages: Vec<Page>,
    /// Found while the pages were read: PackBits' runs that cross rows (ITK-176), and rows of CCITT's
    /// codes in 16-bit words that end within a word (ITK-175).
    cut_runs: AtomicBool,
    within_words: AtomicBool,
    /// A damaged tile in CCITT's codes (ITK-177).
    torn_tiles: AtomicBool,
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
        let mut space = if wide { 16 + 8 + 8 } else { 8 + 2 + 4 } + n as usize * entry;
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
                space = space.saturating_add(length);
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
        pages.push(Page { fields, space }.mended());
        next = int(first + n as usize * entry, word).unwrap_or(0);
    }
    if pages.is_empty() || pages[0].number(256).is_none() || pages[0].number(257).is_none() {
        return bad("no image in it");
    }
    Ok(File {
        path: path.to_path_buf(),
        bytes,
        big_endian,
        pages,
        cut_runs: AtomicBool::new(false),
        within_words: AtomicBool::new(false),
        torn_tiles: AtomicBool::new(false),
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
    /// What libtiff's RGBA interface makes of the page ([`rgba`]).
    Interface,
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

/// Whether ITK reads a page by itself, as far as its layout goes (`TIFFReaderInternal::CanRead`).
fn own_rows(page: &Page) -> bool {
    page.get(322).is_none()
        && (page.number(284).unwrap_or(1) == 1 || page.number(277).unwrap_or(1) == 1)
        && matches!(page.number(274).unwrap_or(1), 1 | 4)
}

fn layout(path: &Path, f: &File, format: Format, notices: &mut Notices) -> Result<Layout> {
    let page = &f.pages[0];
    let or = |tag: u16, default: u64| page.number(tag).unwrap_or(default);
    let (width, height) = (or(256, 0) as usize, or(257, 0) as usize);
    let samples = or(277, 1) as usize;
    let bits = or(258, 1) as usize;
    let sample_format = or(339, 1);
    let photometric = page.number(262);
    let compression = or(259, 1);
    if bits == 64 {
        // `TIFFRGBAImageOK`.
        return failed(
            format,
            "Unable to read tiff file: Sorry, can not handle images with 64-bit samples",
        );
    }
    if !CODECS.contains(&compression) {
        return failed(
            format,
            format!("TIFF CODEC of compression {compression} is not supported."),
        );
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
        _ => Colours::Interface,
    };
    let strips = own_rows(page);
    let own = matches!(bits, 8 | 16 | 32) && colours != Colours::Interface;
    // How many of the interface's four values are kept.
    let mut kept = 4;
    let colours = if own && (strips || notices.fix()) {
        if !strips && !rgba::as_they_are(page) {
            notices.add(
                &defects::ITK_171,
                format!("'{}', in tiles or separate planes or turned round, is read like the same picture in strips; ITK reads 8-bit colours with an alpha channel, and refuses 32 bits", path.display()),
            );
        }
        colours
    } else {
        let channels = match rgba::channels(page) {
            Ok(n) => n,
            Err(why) => return failed(format, format!("Unable to read tiff file: {why}")),
        };
        if own && !rgba::as_they_are(page) || channels < 4 {
            let name = path.display();
            notices.add(
                &defects::ITK_171,
                if notices.fix() {
                    format!("'{name}' has no alpha channel, and gets none; ITK adds one of 255")
                } else {
                    format!("'{name}' is read as 8-bit colours with an alpha channel, as in ITK")
                },
            );
        }
        if notices.fix() {
            kept = channels;
        }
        Colours::Interface
    };
    let palette = matches!(colours, Colours::PaletteGray | Colours::PaletteRgb);
    let component = if colours == Colours::Interface {
        Component::U8
    } else if palette {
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
        Colours::Interface => match kept {
            1 => (1, Pixel::Scalar),
            3 => (3, Pixel::Rgb),
            _ => (4, Pixel::Rgba),
        },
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
    if l.slices.iter().any(|&i| left_alone(&f, &f.pages[i])) {
        notices.add(
            &defects::ITK_174,
            if notices.fix() {
                format!("the values of '{name}', one pixel wide, are read in their byte order; libtiff leaves their bytes turned round")
            } else {
                format!("the bytes of the values of '{name}', one pixel wide, stay turned round, as in libtiff")
            },
        );
    }
    if l.colours == Colours::Interface {
        return read_rgba(&f, h, &l.slices, format, notices);
    }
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
    let (flip_x, flip_y) = rgba::flips(f.pages[0].number(274).unwrap_or(1));
    let pages: Vec<(usize, &mut [u8])> = l
        .slices
        .iter()
        .copied()
        .zip(out.bytes_mut().chunks_mut(page_size.max(1)))
        .collect();
    pages
        .into_par_iter()
        .map(|(page, out)| -> Result<()> {
            let raw =
                rows(&f, page, row, (l.height, l.samples, bytes), reproduce).or_else(|why| {
                    failed(
                        format,
                        format!("Problem reading the rows of {name} ({why})"),
                    )
                })?;
            for (y, line) in raw.chunks_exact(row.max(1)).enumerate() {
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
                    Colours::Interface => unreachable!("read by the interface"),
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
            flip(out, l.width, l.height, voxel_bytes, flip_x, flip_y);
            Ok(())
        })
        .collect::<Result<Vec<()>>>()?;
    found(&f, notices);
    Ok((h, out))
}

/// What was found while the pages were read.
fn found(f: &File, notices: &mut Notices) {
    let name = f.path.display();
    if f.within_words.load(Relaxed) {
        notices.add(
            &defects::ITK_175,
            if notices.fix() {
                format!("every row of '{name}' begins at the next 16-bit word; libtiff loses some of the words")
            } else {
                format!("some rows of '{name}' begin a word too late, as in libtiff")
            },
        );
    }
    if f.torn_tiles.load(Relaxed) && notices.reproduce() {
        notices.add(
            &defects::ITK_177,
            format!(
                "a tile of '{name}' is damaged, and what follows in it stays empty, as in libtiff"
            ),
        );
    }
    if f.cut_runs.load(Relaxed) {
        notices.add(
            &defects::ITK_176,
            if notices.fix() {
                format!("the runs of '{name}' go on from one row to the next; libtiff cuts them")
            } else {
                format!("the runs of '{name}' are cut at the ends of the rows, as in libtiff")
            },
        );
    }
}

/// The pages as libtiff's RGBA interface gives them.
fn read_rgba(
    f: &File,
    h: Header,
    slices: &[usize],
    format: Format,
    notices: &mut Notices,
) -> Result<(Header, Samples)> {
    let pixels = h.size[0] * h.size[1];
    let page_size = (pixels * h.components).max(1);
    let mut out = Samples::zeros(h.component, h.values());
    let mut sheared = 0;
    for (&page, out) in slices.iter().zip(out.bytes_mut().chunks_mut(page_size)) {
        let read = match rgba::read(f, page, notices.reproduce()) {
            Ok(r) if r.pixels.len() == pixels * 4 => Ok(r),
            Ok(_) => Err("a page of another size".to_owned()),
            Err(why) => Err(why),
        };
        let read = match read {
            Ok(r) => r,
            Err(why) => {
                return failed(
                    format,
                    format!("Cannot read TIFF image as a TIFF RGBA image ({why})"),
                );
            }
        };
        let pixels = read.pixels.as_chunks::<4>().0.iter();
        for (o, v) in out.chunks_exact_mut(h.components).zip(pixels) {
            o.copy_from_slice(&v[..h.components]);
        }
        sheared += read.sheared;
    }
    found(f, notices);
    if sheared > 0 {
        let name = f.path.display();
        notices.add(
            &defects::ITK_172,
            if notices.fix() {
                format!("the tiles at the right edge of '{name}' are read row by row; libtiff looks for {sheared} of their pixels at a wrong place")
            } else {
                format!("{sheared} pixels of the tiles at the right edge of '{name}' come from a wrong place, as in libtiff")
            },
        );
    }
    Ok((h, out))
}

/// Turns the rows of a picture round (`x`), and their order (`y`).
fn flip(data: &mut [u8], width: usize, height: usize, pixel: usize, x: bool, y: bool) {
    let row = width * pixel;
    if row == 0 {
        return;
    }
    if y {
        for i in 0..height / 2 {
            let (a, b) = data.split_at_mut((height - 1 - i) * row);
            a[i * row..][..row].swap_with_slice(&mut b[..row]);
        }
    }
    if x {
        for line in data.chunks_exact_mut(row) {
            for i in 0..width / 2 {
                for k in 0..pixel {
                    line.swap(i * pixel + k, (width - 1 - i) * pixel + k);
                }
            }
        }
    }
}

/// **ITK-174.** libtiff 4.0.3 turns the bytes of big-endian values where it undoes the predictor, but
/// only in rows of more than one pixel (`swabHorAcc16`, `swabHorAcc32`).
fn left_alone(f: &File, page: &Page) -> bool {
    f.big_endian
        && page.number(317) == Some(2)
        && page.number(256) == Some(1)
        && page.get(322).is_none()
        && matches!(page.number(258), Some(16 | 32))
        && matches!(page.number(259), Some(5 | 8 | 32946))
}

/// The compressions ITK's build of libtiff reads: none, CCITT's, LZW, Deflate, PackBits, and the
/// codecs of NeXT, ThunderScan and SGILog ([`crate::tiff`] decodes CCITT's and these), not PixarLog.
const CODECS: [u64; 14] = [
    1, 2, 3, 4, 5, 8, 32766, 32771, 32773, 32809, 32946, 34676, 34677, 7,
];

/// How a page's samples are cut into tiles or strips.
#[derive(Clone, Copy)]
struct Plan {
    width: usize,
    height: usize,
    /// A tile's columns and rows; a strip's are the picture's columns and its own rows.
    columns: usize,
    rows: usize,
    tiled: bool,
    separate: bool,
    /// The bytes of a chunk's row, and the samples from one pixel to the next in it.
    row_bytes: usize,
    stride: usize,
    bits: usize,
    /// Luma samples for each pair of chroma samples, where they are packed in blocks.
    subsampling: Option<(usize, usize)>,
}

/// Reads the tiles or strips of one page, unpacked, in the machine's byte order.
struct Reader<'a> {
    f: &'a File,
    page: &'a Page,
    plan: Plan,
    offsets: Vec<u64>,
    counts: Vec<u64>,
    /// Whether ITK reads this page itself, a row at a time.
    by_rows: bool,
}

impl<'a> Reader<'a> {
    fn new(f: &'a File, number: usize) -> std::result::Result<Reader<'a>, String> {
        let page = &f.pages[number];
        let or = |tag: u16, default: u64| page.number(tag).unwrap_or(default) as usize;
        let (width, height) = (or(256, 0), or(257, 0));
        let (samples, separate) = (or(277, 1), or(284, 1) == 2);
        let compression = or(259, 1);
        let light = matches!(compression, 34676 | 34677);
        let bits = if light { 8 } else { or(258, 1) };
        let tiled = page.get(322).is_some();
        let (columns, rows) = if tiled {
            (or(322, 0), or(323, 0))
        } else {
            (width, or(278, height as u64).clamp(1, height.max(1)))
        };
        if columns == 0 || rows == 0 {
            return Err("no size of a tile".into());
        }
        let stride = if separate { 1 } else { samples };
        // JPEG gives red, green and blue.
        let ycbcr = page.number(262) == Some(6) && !separate && samples == 3 && compression != 7;
        let subsampling = page.get(530).map(Field::numbers).unwrap_or_default();
        let subsampling = match subsampling[..] {
            [h, v, ..] => (h as usize, v as usize),
            _ => (2, 2),
        };
        if ycbcr && (subsampling.0 == 0 || subsampling.1 == 0) {
            return Err("Invalid YCbCr subsampling".into());
        }
        let plan = Plan {
            width,
            height,
            columns,
            rows,
            tiled,
            separate,
            row_bytes: (columns * stride * bits).div_ceil(8),
            stride,
            bits,
            subsampling: (ycbcr && subsampling != (1, 1)).then_some(subsampling),
        };
        let offsets = page
            .get(if tiled { 324 } else { 273 })
            .or_else(|| page.get(273))
            .ok_or("no strips")?
            .numbers();
        Ok(Reader {
            f,
            page,
            plan,
            counts: page.counts(&plan, &offsets, f.bytes.len()),
            offsets,
            by_rows: false,
        })
    }

    /// The chunk that holds the picture's pixel at (`left`, `top`) in a plane. With `reproduce`, a
    /// strip of blocks of luma and chroma ends where libtiff's length of a row, cut to whole bytes,
    /// ends it.
    fn chunk(
        &mut self,
        left: usize,
        top: usize,
        plane: usize,
        out: &mut Vec<u8>,
        reproduce: bool,
    ) -> std::result::Result<(), String> {
        let p = self.plan;
        let across = p.width.div_ceil(p.columns);
        let down = p.height.div_ceil(p.rows);
        let plane = if p.separate { plane } else { 0 };
        let i = plane * across * down + top / p.rows * across + left / p.columns;
        let rows = if p.tiled {
            p.rows
        } else {
            p.rows.min(p.height - top)
        };
        let mut row_bytes = p.row_bytes;
        let mut size = row_bytes * rows;
        if let Some((h, v)) = p.subsampling {
            row_bytes = p.columns.div_ceil(h) * (h * v + 2);
            size = row_bytes * rows.div_ceil(v);
        }
        out.clear();
        out.resize(size, 0);
        let mut wanted = size;
        if let (Some((_, v)), false, true) = (p.subsampling, p.tiled, reproduce) {
            wanted = size.min(rows.next_multiple_of(v) * (row_bytes / v));
        }
        let compression = self.page.number(259).unwrap_or(1);
        let from = *self.offsets.get(i).ok_or("a strip is missing")? as usize;
        let length = self.counts.get(i).map_or(usize::MAX, |c| *c as usize);
        let end = from.saturating_add(length).min(self.f.bytes.len());
        let mut data = self
            .f
            .bytes
            .get(from..end)
            .ok_or("a strip lies outside the file")?;
        if !matches!(compression, 1 | 5 | 7 | 8 | 32773 | 32946) {
            return self.by_codec(data, rows, out, reproduce);
        }
        let turned: Vec<u8>;
        if self.page.number(266) == Some(2) {
            turned = data.iter().map(|b| b.reverse_bits()).collect();
            data = &turned;
        }
        let out = &mut out[..wanted];
        match compression {
            1 => {
                if data.len() < out.len() {
                    return Err("a strip ends early".into());
                }
                out.copy_from_slice(&data[..out.len()]);
            }
            32773 => {
                let mut crosses = false;
                let whole = unpack_bits(data, out, row_bytes, &mut crosses);
                if self.by_rows && crosses {
                    let mut lines = vec![0u8; out.len()];
                    let by_rows = unpack_rows(data, &mut lines, row_bytes);
                    if by_rows.is_err() || lines != out {
                        self.f.cut_runs.store(true, Relaxed);
                    }
                    if reproduce {
                        by_rows?;
                        out.copy_from_slice(&lines);
                    } else {
                        whole?;
                    }
                } else {
                    whole?;
                }
            }
            // The codes of the years before the format's fifth version: low bits first.
            5 if matches!(data, [0, b, ..] if b & 1 == 1) => {
                self.by_codec(data, rows, out, reproduce)?;
            }
            5 => lzw(data, out)?,
            7 => self.jpeg(data, out)?,
            _ => super::meta::inflate(data, out).map_err(|e| e.to_string())?,
        }
        let predictor = if matches!(compression, 1 | 7 | 32773) {
            1
        } else {
            self.page.number(317).unwrap_or(1)
        };
        let bytes = p.bits / 8;
        let left_alone = reproduce && left_alone(self.f, self.page);
        if self.f.big_endian && predictor != 3 && bytes > 1 && !left_alone {
            swap_elements(out, bytes);
        }
        match predictor {
            1 => {}
            2 if matches!(bytes, 1 | 2 | 4) => out
                .chunks_exact_mut(row_bytes.max(1))
                .for_each(|r| add_left(r, p.stride, bytes)),
            2 => {
                return Err(format!(
                    "Horizontal differencing \"Predictor\" not supported with {}-bit samples",
                    p.bits
                ));
            }
            3 if self.page.number(339) == Some(3) => out
                .chunks_exact_mut(row_bytes.max(1))
                .for_each(|r| add_planes(r, p.stride, bytes)),
            _ => return Err(format!("\"Predictor\" value {predictor} not supported")),
        }
        Ok(())
    }

    /// A JPEG stream, its tables perhaps kept once for all (`JPEGTables`): the components as they are,
    /// but luma and chroma side by side as red, green and blue.
    fn jpeg(&self, data: &[u8], out: &mut [u8]) -> std::result::Result<(), String> {
        use crate::jpeg::{ColorSpace, Options, Reading, Release, decode_own};
        let mut whole = Vec::new();
        if let Some(tables) = self.page.get(347).map(|t| t.bytes.as_slice()) {
            // The tables without their end, the picture without its beginning.
            whole.extend_from_slice(tables.strip_suffix(&[0xff, 0xd9]).unwrap_or(tables));
            whole.extend_from_slice(data.strip_prefix(&[0xff, 0xd8]).unwrap_or(data));
        }
        let colours = self.page.number(262) == Some(6) && !self.plan.separate;
        let reading = Reading {
            release: Release::R9f,
            color_space: Some(if colours {
                ColorSpace::YCbCr
            } else {
                ColorSpace::Unknown
            }),
        };
        let how = (Options::default(), reading);
        let mut notices = Notices::new(defects::UpstreamDefects::Fix);
        let (mut lines, mut fits) = (out.chunks_exact_mut(self.plan.row_bytes.max(1)), true);
        let data = if whole.is_empty() { data } else { &whole };
        decode_own(data, &mut Silent, how, &mut notices, &mut |row| {
            if let Some(line) = lines.next() {
                fits &= row.len() == line.len();
                let n = row.len().min(line.len());
                line[..n].copy_from_slice(&row[..n]);
            }
        })
        .map_err(|_| "libjpeg cannot read a strip".to_owned())?;
        if fits && lines.next().is_none() {
            Ok(())
        } else {
            Err("Improper JPEG strip/tile size".into())
        }
    }

    /// A chunk of `rows` rows through the codecs of [`crate::tiff`], in a file of its own of one strip.
    fn by_codec(
        &self,
        data: &[u8],
        rows: usize,
        out: &mut [u8],
        reproduce: bool,
    ) -> std::result::Result<(), String> {
        use crate::tiff::{Options, SetValue, Tiff, tag};
        let s = &mut Silent;
        let failed = |u: crate::tiff::Unported| u.to_string();
        let page = self.page;
        let compression = page.number(259).unwrap_or(1) as u32;
        let light = matches!(compression, 34676 | 34677);
        let samples = self.plan.stride as u32;
        let one = |tag: u16, default: u64| page.number(tag).unwrap_or(default) as u32;
        let (bits, kind) = if light {
            (16, 2)
        } else {
            (one(258, 1), one(339, 1))
        };
        let mut e = vec![
            Entry::longs(256, &[self.plan.columns as u32]),
            Entry::longs(257, &[rows as u32]),
            Entry::shorts(258, &vec![bits as u16; samples as usize]),
            Entry::shorts(259, &[compression as u16]),
            Entry::shorts(262, &[one(262, 0) as u16]),
            Entry::shorts(266, &[if one(266, 1) == 2 { 2 } else { 1 }]),
            Entry::longs(273, &[8]),
            Entry::shorts(277, &[samples as u16]),
            Entry::longs(278, &[rows as u32]),
            Entry::longs(279, &[data.len() as u32]),
            Entry::shorts(284, &[1]),
        ];
        if compression == 3 {
            e.push(Entry::longs(292, &[one(292, 0)]));
        }
        if let Some(map) = page.get(320) {
            let map: Vec<u16> = map.numbers().iter().map(|v| *v as u16).collect();
            e.push(Entry::shorts(320, &map));
        }
        e.push(Entry::shorts(339, &vec![kind as u16; samples as usize]));
        let mut file = b"II*\0".to_vec();
        let at = 8 + data.len().next_multiple_of(2);
        file.extend_from_slice(&(at as u32).to_le_bytes());
        file.extend_from_slice(data);
        file.resize(at, 0);
        file.extend_from_slice(&directory(at, &e).0);
        let options = Options {
            // Of the defects of libtiff 3.6.1 only the one of the 16-bit words is 4.0.3's too.
            upstream_defects: if reproduce && compression == 32771 {
                defects::UpstreamDefects::Reproduce
            } else {
                defects::UpstreamDefects::Fix
            },
            ..Default::default()
        };
        let mut t = Tiff::of_bytes(file, "strip", options, s)
            .map_err(failed)?
            .ok_or("a strip of an impossible shape")?;
        if light {
            // `SGILOGDATAFMT_8BIT`.
            t.set_field(tag::SGILOGDATAFMT, SetValue::Int(3), s)
                .map_err(failed)?;
        }
        let row = out.len() / rows.max(1);
        for (y, line) in out.chunks_exact_mut(row.max(1)).enumerate() {
            let read = t.read_scanline(line, y as u32, 0, s);
            if read.map_err(failed)? <= 0 {
                if y > 0 && compression == 4 {
                    // "don't error on badly-terminated strips": the rows left stay as they are.
                    break;
                }
                if self.plan.tiled && matches!(compression, 2 | 3 | 4 | 32771) {
                    self.f.torn_tiles.store(true, Relaxed);
                    if reproduce {
                        break;
                    }
                }
                return Err("a row cannot be read".into());
            }
        }
        if t.notices().contains(&defects::FS_839) {
            self.f.within_words.store(true, Relaxed);
        }
        Ok(())
    }
}

/// The rows of a page, unpacked, in the machine's byte order, a pixel's samples side by side.
fn rows(
    f: &File,
    page: usize,
    row: usize,
    (height, samples, bytes): (usize, usize, usize),
    reproduce: bool,
) -> std::result::Result<Vec<u8>, String> {
    let mut reader = Reader::new(f, page)?;
    let p = reader.plan;
    reader.by_rows = own_rows(reader.page);
    let mut out = vec![0u8; row * height];
    if p.width * samples * bytes != row || p.height < height {
        return Err("a page of another size".into());
    }
    let whole = !p.tiled && (!p.separate || samples == 1);
    let (planes, pixel) = if p.separate {
        (samples, bytes)
    } else {
        (1, samples * bytes)
    };
    let mut chunk = Vec::new();
    for top in (0..height).step_by(p.rows) {
        for left in (0..p.width).step_by(p.columns) {
            for plane in 0..planes {
                reader.chunk(left, top, plane, &mut chunk, reproduce)?;
                if whole {
                    let n = chunk.len().min(row * (height - top));
                    out[top * row..][..n].copy_from_slice(&chunk[..n]);
                    continue;
                }
                let columns = p.columns.min(p.width - left);
                for (y, line) in chunk.chunks_exact(p.row_bytes).enumerate() {
                    let Some(to) = out.get_mut((top + y) * row..(top + y + 1) * row) else {
                        break;
                    };
                    let to = to[left * samples * bytes + plane * bytes..]
                        .chunks_mut(samples * bytes)
                        .take(columns);
                    for (o, v) in to.zip(line.chunks_exact(pixel)) {
                        o[..pixel].copy_from_slice(v);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// The floating point predictor (`fpAcc`): the row's bytes, each the difference from the one a pixel's
/// samples before it, hold all highest bytes first, then the next ones.
fn add_planes(row: &mut [u8], samples: usize, bytes: usize) {
    for at in samples..row.len() {
        row[at] = row[at].wrapping_add(row[at - samples]);
    }
    let planes = row.to_vec();
    let n = row.len() / bytes;
    for (i, o) in row.chunks_exact_mut(bytes).enumerate() {
        for (k, o) in o.iter_mut().enumerate() {
            // Little-endian values.
            *o = planes[(bytes - 1 - k) * n + i];
        }
    }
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

///
/// `crosses` tells whether a run goes beyond a row's end.
fn unpack_bits(
    data: &[u8],
    out: &mut [u8],
    row: usize,
    crosses: &mut bool,
) -> std::result::Result<(), String> {
    let (mut i, mut o) = (0, 0);
    let mut within = |o: usize, n: usize| *crosses |= o % row.max(1) + n > row;
    while o < out.len() {
        let n = *data.get(i).ok_or("the packed data end early")? as i8;
        i += 1;
        if n >= 0 {
            within(o, n as usize + 1);
            let n = (n as usize + 1).min(out.len() - o);
            let from = data.get(i..i + n).ok_or("the packed data end early")?;
            out[o..o + n].copy_from_slice(from);
            i += n;
            o += n;
        } else if n != -128 {
            within(o, (1 - i32::from(n)) as usize);
            let n = ((1 - i32::from(n)) as usize).min(out.len() - o);
            let v = *data.get(i).ok_or("the packed data end early")?;
            out[o..o + n].fill(v);
            i += 1;
            o += n;
        }
    }
    Ok(())
}

/// **ITK-176.** PackBits as libtiff decodes it for one row at a time: a run that goes on in the next
/// row is cut at the row's end. What is left of a repeated value is lost, and what is left of
/// values one by one is taken for the next runs' lengths.
fn unpack_rows(data: &[u8], out: &mut [u8], row: usize) -> std::result::Result<(), String> {
    let mut i = 0;
    for line in out.chunks_mut(row.max(1)) {
        let mut o = 0;
        while o < line.len() {
            let early = || "the packed data end early".to_owned();
            let n = *data.get(i).ok_or_else(early)? as i8;
            i += 1;
            let left = line.len() - o;
            if n >= 0 {
                let n = (n as usize + 1).min(left);
                line[o..o + n].copy_from_slice(data.get(i..i + n).ok_or_else(early)?);
                i += n;
                o += n;
            } else if n != -128 {
                let n = ((1 - i32::from(n)) as usize).min(left);
                line[o..o + n].fill(*data.get(i).ok_or_else(early)?);
                i += 1;
                o += n;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// ITK-176: 2 3 3 3 | 3 3 4 5, packed as one: a run of five crosses the rows of four.
    #[test]
    fn runs_from_row_to_row() {
        let packed = [0, 2, 252, 3, 1, 4, 5, 0, 9, 0, 9];
        let (mut whole, mut rows, mut crosses) = ([0u8; 8], [0u8; 8], false);
        unpack_bits(&packed, &mut whole, 4, &mut crosses).unwrap();
        assert!(crosses);
        assert_eq!(whole, [2, 3, 3, 3, 3, 3, 4, 5]);
        unpack_rows(&packed, &mut rows, 4).unwrap();
        assert_eq!(rows[..7], [2, 3, 3, 3, 4, 5, 9]);
        crosses = false;
        unpack_bits(&[253, 7, 253, 8], &mut whole, 4, &mut crosses).unwrap();
        assert!(!crosses);
    }

    fn field(tag: u16, v: &[u32]) -> Field {
        Field {
            tag,
            kind: 4,
            count: v.len(),
            bytes: v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        }
    }

    #[test]
    fn directories_are_mended() {
        let page = |fields| Page { fields, space: 100 }.mended();
        let p = page(vec![field(258, &[8]), field(262, &[3]), field(274, &[9])]);
        assert_eq!((p.number(262), p.number(274)), (Some(1), None));
        let p = page(vec![field(258, &[8]), field(262, &[3]), field(277, &[3])]);
        assert_eq!(p.number(262), Some(2));
        let p = page(vec![field(258, &[4]), field(262, &[3]), field(274, &[8])]);
        assert_eq!((p.number(262), p.number(274)), (Some(3), Some(8)));
    }

    #[test]
    fn lengths_the_file_does_not_say() {
        let plan = |rows| Plan {
            width: 10,
            height: 9,
            columns: 10,
            rows,
            tiled: false,
            separate: false,
            row_bytes: 20,
            stride: 1,
            bits: 16,
            subsampling: None,
        };
        let page = |fields| Page { fields, space: 100 };
        // Plain: the picture's bytes, whatever stands there that cannot be.
        for said in [
            vec![],
            vec![field(279, &[0])],
            vec![field(279, &[100])],
            vec![field(279, &[9999])],
        ] {
            assert_eq!(page(said).counts(&plan(9), &[8], 400), [180]);
        }
        assert_eq!(
            page(vec![field(279, &[200])]).counts(&plan(9), &[8], 400),
            [200]
        );
        // Packed: the file without its directory.
        let packed = |n: &[u32]| page(vec![field(259, &[8]), field(279, n)]);
        assert_eq!(packed(&[0]).counts(&plan(9), &[8], 400), [300]);
        assert_eq!(packed(&[0]).counts(&plan(9), &[250], 400), [150]);
        assert_eq!(packed(&[50]).counts(&plan(9), &[8], 400), [50]);
        // Several plain strips, of which the first two differ.
        let three = page(vec![field(279, &[60, 8, 60])]);
        assert_eq!(three.counts(&plan(3), &[8, 68, 128], 400), [60, 60, 60]);
    }

    #[test]
    fn the_floating_point_predictor() {
        // 1.5 and -2.0 in one row: their highest bytes first, each less the byte before.
        let bytes = [1.5f32, -2.0].map(f32::to_be_bytes);
        let planes: Vec<u8> = (0..4).flat_map(|k| bytes.map(|b| b[k])).collect();
        let mut row: Vec<u8> = (0..8)
            .map(|i| planes[i].wrapping_sub(if i > 0 { planes[i - 1] } else { 0 }))
            .collect();
        add_planes(&mut row, 1, 4);
        assert_eq!(row[..4], 1.5f32.to_le_bytes());
        assert_eq!(row[4..], (-2.0f32).to_le_bytes());
    }

    #[test]
    fn a_picture_turned_round() {
        let mut p = [1, 2, 3, 4, 5, 6];
        flip(&mut p, 3, 2, 1, true, false);
        assert_eq!(p, [3, 2, 1, 6, 5, 4]);
        flip(&mut p, 3, 2, 1, false, true);
        assert_eq!(p, [6, 5, 4, 3, 2, 1]);
    }
}
