// SPDX-License-Identifier: Apache-2.0 AND libtiff
//! libtiff 4.0.3's RGBA interface (`TIFFReadRGBAImageOriented`: `tif_getimage.c`, `tif_color.c`; Sam
//! Leffler, Silicon Graphics: `LICENSES/libtiff.txt`), through which ITK 5.4.5 reads the TIFF pages
//! it does not read itself: tiles, separate planes, samples of 1 to 4 bits, orientations other than
//! top-left and bottom-left, inks, luma and chroma, L\*a\*b\* and logarithmic light. Every picture
//! comes out as red, green, blue and alpha of 8 bits, for display: 16-bit samples lose their low
//! byte, gray levels of few bits are stretched to 0 to 255.
//!
//! The library picks one of some thirty routines by the picture's colours, bits and layout. Here one
//! function per kind of colour gives a pixel's value from its samples; what differs otherwise
//! between the routines is where they look for a row's samples in a tile that reaches beyond the
//! picture's right edge ([`Chunk::row_step`], ITK-172).

use larmorx_core::math;

use super::{File, Page, Reader};

/// A tile's (or strip's) samples and where each row of it starts.
struct Chunk<'a> {
    /// One buffer, or one for each plane that is used: red, green, blue, alpha.
    planes: &'a [Vec<u8>],
    /// The bytes from one row to the next, as the library steps.
    row_step: usize,
}

/// The kinds of colour.
#[derive(Clone, Copy, PartialEq)]
enum Ink {
    /// Gray levels or a palette's colours, looked up in [`Picture::table`].
    Table,
    /// Gray with its alpha beside it (8 bits, two samples).
    GrayAlpha,
    Rgb,
    Cmyk,
    YCbCr,
    Lab,
}

/// `EXTRASAMPLE_*`.
#[derive(Clone, Copy, PartialEq)]
enum Alpha {
    None,
    Associated,
    Unassociated,
}

/// `TIFFRGBAImage`: how a page's samples become colours.
struct Picture {
    ink: Ink,
    alpha: Alpha,
    bits: usize,
    samples: usize,
    separate: bool,
    /// The colour of each gray level or palette entry (of a 16-bit gray value's high byte).
    table: Vec<[u8; 4]>,
    luma: Option<Luma>,
    lab: Option<Lab>,
    /// Luma samples for each pair of chroma samples, across and down.
    subsampling: (usize, usize),
}

/// The numbers of a tag, or its default.
fn numbers(page: &Page, tag: u16, default: &[f32]) -> Vec<f32> {
    let Some(field) = page.get(tag) else {
        return default.to_vec();
    };
    let floats = super::floats(field);
    if floats.len() < default.len() {
        default.to_vec()
    } else {
        floats
    }
}

impl Picture {
    /// `TIFFRGBAImageOK` and `TIFFRGBAImageBegin`; the library's words when it cannot.
    fn new(page: &Page) -> Result<Picture, String> {
        let or = |tag: u16, default: u64| page.number(tag).unwrap_or(default);
        let bits = or(258, 1) as usize;
        let samples = or(277, 1) as usize;
        let compression = or(259, 1);
        let extra: Vec<u64> = page.get(338).map(super::Field::numbers).unwrap_or_default();
        if !matches!(bits, 1 | 2 | 4 | 8 | 16) {
            return Err(format!(
                "Sorry, can not handle images with {bits}-bit samples"
            ));
        }
        let separate = or(284, 1) == 2;
        let channels = samples.saturating_sub(extra.len());
        let photometric = match (page.number(262), channels) {
            (Some(p), _) => p,
            (None, 1) => u64::from(!matches!(compression, 2 | 3 | 4 | 32771)),
            (None, 3) => 2,
            _ => return Err("Missing needed PhotometricInterpretation tag".into()),
        };
        // (`DEFAULT_EXTRASAMPLE_AS_ALPHA` is not set in ITK's build: a fourth sample without a word
        // about it is left out.)
        let alpha = match extra.first() {
            Some(0) if samples > 3 => Alpha::Associated,
            Some(1) => Alpha::Associated,
            Some(2) => Alpha::Unassociated,
            _ => Alpha::None,
        };
        let cannot = || Err::<Picture, String>("Sorry, can not handle image".into());
        let mut picture = Picture {
            ink: Ink::Table,
            alpha,
            bits,
            samples,
            separate: separate && samples > 1,
            table: Vec::new(),
            luma: None,
            lab: None,
            subsampling: (1, 1),
        };
        match photometric {
            0 | 1 | 3 => {
                if !separate && samples != 1 && bits < 8 {
                    return Err(format!(
                        "Sorry, can not handle contiguous data with PhotometricInterpretation={photometric}, and Samples/pixel={samples} and Bits/Sample={bits}"
                    ));
                }
                if picture.separate {
                    // Planes of gray are treated as red, green and blue, all three the first.
                    if photometric == 3 || bits < 8 {
                        return cannot();
                    }
                    picture.ink = Ink::Rgb;
                } else if photometric == 3 {
                    if bits > 8 {
                        return cannot();
                    }
                    let Some(map) = page.get(320).map(super::Field::numbers) else {
                        return Err("Missing required \"Colormap\" tag".into());
                    };
                    let n = 1usize << bits;
                    if map.len() < 3 * n {
                        return Err("Missing required \"Colormap\" tag".into());
                    }
                    let deep = map[..3 * n].iter().any(|v| *v > 255);
                    let level = |v: u64| if deep { (v >> 8) as u8 } else { v as u8 };
                    picture.table = (0..n)
                        .map(|i| [level(map[i]), level(map[n + i]), level(map[2 * n + i]), 255])
                        .collect();
                } else {
                    let range = if bits == 16 {
                        255
                    } else {
                        (1usize << bits) - 1
                    };
                    picture.table = (0..=range)
                        .map(|x| {
                            let x = if photometric == 0 { range - x } else { x };
                            let v = (x * 255 / range) as u8;
                            [v, v, v, 255]
                        })
                        .collect();
                    if bits == 8 && samples == 2 && alpha != Alpha::None {
                        picture.ink = Ink::GrayAlpha;
                    }
                }
            }
            2 => {
                if channels < 3 {
                    return Err(format!(
                        "Sorry, can not handle RGB image with Color channels={channels}"
                    ));
                }
                if bits < 8 {
                    return cannot();
                }
                picture.ink = Ink::Rgb;
            }
            5 => {
                if or(332, 1) != 1 {
                    return Err(format!(
                        "Sorry, can not handle separated image with InkSet={}",
                        or(332, 1)
                    ));
                }
                if samples < 4 {
                    return Err(format!(
                        "Sorry, can not handle separated image with Samples/pixel={samples}"
                    ));
                }
                if bits != 8 || separate && samples != 4 {
                    return cannot();
                }
                picture.ink = Ink::Cmyk;
            }
            6 if compression == 7 && !separate => {
                // libjpeg makes the colours.
                if bits != 8 || channels < 3 {
                    return cannot();
                }
                picture.ink = Ink::Rgb;
            }
            6 => {
                let of = page.get(530).map(super::Field::numbers).unwrap_or_default();
                let sub = match of[..] {
                    [h, v, ..] => (h as usize, v as usize),
                    _ => (2, 2),
                };
                let known = [(4, 4), (4, 2), (4, 1), (2, 2), (2, 1), (1, 2), (1, 1)];
                if bits != 8 || samples != 3 || !known.contains(&sub) || separate && sub != (1, 1) {
                    return cannot();
                }
                picture.ink = Ink::YCbCr;
                picture.subsampling = sub;
                picture.luma = Some(Luma::new(
                    &numbers(page, 529, &[0.299, 0.587, 0.114]),
                    &numbers(page, 532, &[0.0, 255.0, 128.0, 255.0, 128.0, 255.0]),
                ));
            }
            8 => {
                if bits != 8 || separate || samples != 3 {
                    return cannot();
                }
                picture.ink = Ink::Lab;
                // `TIFFTAG_WHITEPOINT`'s default: D50.
                let d50 = [
                    96.425_0f32 / (96.425_0 + 100.0 + 82.468),
                    100.0 / (96.425 + 100.0 + 82.468),
                ];
                picture.lab = Some(Lab::new(&numbers(page, 318, &d50)));
            }
            32844 => {
                if compression != 34676 {
                    return Err("Sorry, LogL data must have Compression=34676".into());
                }
                // The codec gives gray values of 8 bits.
                picture.bits = 8;
                picture.table = (0..=255).map(|v| [v, v, v, 255]).collect();
            }
            32845 => {
                if !matches!(compression, 34676 | 34677) {
                    return Err("Sorry, LogLuv data must have Compression=34676 or 34677".into());
                }
                if separate {
                    return Err(
                        "Sorry, can not handle LogLuv images with Planarconfiguration=2".into(),
                    );
                }
                picture.bits = 8;
                picture.ink = Ink::Rgb;
            }
            p => {
                return Err(format!(
                    "Sorry, can not handle image with PhotometricInterpretation={p}"
                ));
            }
        }
        Ok(picture)
    }

    /// How many planes are read, and which one is the alpha.
    fn planes(&self, gray: bool) -> Vec<usize> {
        if !self.separate {
            return vec![0];
        }
        let colours = if gray { 1 } else { 3 };
        let mut planes: Vec<usize> = (0..colours).collect();
        if self.alpha != Alpha::None || self.ink == Ink::Cmyk {
            planes.push(colours);
        }
        planes
    }

    /// Bytes from one pixel's samples to the next in a buffer (whole bytes only).
    fn pixel_bytes(&self) -> usize {
        self.bits / 8 * if self.separate { 1 } else { self.samples }
    }

    /// The colour of pixel `x` of the row `r` of a chunk.
    fn colour(&self, c: &Chunk<'_>, r: usize, x: usize, planes: usize) -> [u8; 4] {
        let start = r * c.row_step;
        if self.bits < 8 {
            let at = x * self.bits;
            let v = c.planes[0].get(start + at / 8).copied().unwrap_or(0);
            let level = v >> (8 - self.bits - at % 8) & ((1 << self.bits) - 1);
            return self.table[usize::from(level)];
        }
        let size = self.bits / 8;
        let at = start + x * self.pixel_bytes();
        let raw = |k: usize| -> u16 {
            let (plane, at) = if self.separate {
                // One plane of gray stands for three.
                let k = if planes < 3 && k < 3 { 0 } else { k.min(3) };
                (k.min(c.planes.len() - 1), at)
            } else {
                (0, at + k * size)
            };
            let p = &c.planes[plane];
            let byte = |i: usize| p.get(i).copied().unwrap_or(0);
            if size == 1 {
                u16::from(byte(at))
            } else {
                u16::from_ne_bytes([byte(at), byte(at + 1)])
            }
        };
        // `Bitdepth16To8`.
        let sample = |k: usize| -> u8 {
            let v = raw(k);
            if size == 1 {
                v as u8
            } else {
                ((u32::from(v) + 128) / 257) as u8
            }
        };
        match self.ink {
            Ink::Table if size == 2 => self.table[usize::from(raw(0) >> 8)],
            Ink::Table => self.table[usize::from(raw(0))],
            Ink::GrayAlpha => {
                let [v, ..] = self.table[usize::from(raw(0))];
                [v, v, v, sample(1)]
            }
            Ink::Rgb => {
                let rgb = [sample(0), sample(1), sample(2)];
                match self.alpha {
                    Alpha::None => [rgb[0], rgb[1], rgb[2], 255],
                    Alpha::Associated => [rgb[0], rgb[1], rgb[2], sample(3)],
                    Alpha::Unassociated => {
                        let a = u32::from(sample(3));
                        let m = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
                        [m(rgb[0]), m(rgb[1]), m(rgb[2]), a as u8]
                    }
                }
            }
            Ink::Cmyk => {
                let k = 255 - raw(3);
                let m = |v: u16| (k * (255 - v) / 255) as u8;
                [m(raw(0)), m(raw(1)), m(raw(2)), 255]
            }
            Ink::YCbCr => {
                let luma = self.luma.as_ref().expect("made with the picture");
                luma.rgb(sample(0), sample(1), sample(2))
            }
            Ink::Lab => {
                let lab = self.lab.as_ref().expect("made with the picture");
                lab.rgb(sample(0), sample(1) as i8, sample(2) as i8)
            }
        }
    }
}

/// How many of a pixel's four values say something, 1 for gray, 3 for colours, 4 with an alpha
/// channel in the file; or why the interface cannot read the page.
pub(super) fn channels(page: &Page) -> Result<usize, String> {
    let picture = Picture::new(page)?;
    let alpha = match picture.ink {
        Ink::GrayAlpha => true,
        Ink::Rgb => picture.alpha != Alpha::None,
        _ => false,
    };
    let gray = matches!(page.number(262), Some(0 | 1))
        || picture.ink == Ink::Table && picture.table.iter().all(|c| c[0] == c[1] && c[0] == c[2]);
    Ok(match (alpha, gray) {
        (true, _) => 4,
        (_, true) => 1,
        _ => 3,
    })
}

/// Whether the interface's values are the file's own: colours of 8 bits with their alpha, multiplied
/// by it already.
pub(super) fn as_they_are(page: &Page) -> bool {
    Picture::new(page).is_ok_and(|p| {
        p.ink == Ink::Rgb && p.bits == 8 && p.samples == 4 && p.alpha == Alpha::Associated
    })
}

/// A page read by the RGBA interface, top-left first.
pub(super) struct Read {
    pub pixels: Vec<u8>,
    /// The pixels where the library's step from row to row in a clipped tile gives another colour.
    pub sheared: usize,
}

/// `TIFFReadRGBAImageOriented(..., ORIENTATION_TOPLEFT, stop)` of a page; its rows as the library
/// steps through them with `reproduce`, else where they are.
pub(super) fn read(f: &File, page: usize, reproduce: bool) -> Result<Read, String> {
    let mut reader = Reader::new(f, page)?;
    let page = &f.pages[page];
    let picture = Picture::new(page)?;
    let gray = matches!(page.number(262), Some(0 | 1));
    let planes = picture.planes(gray);
    let plan = reader.plan;
    let (width, height) = (plan.width, plan.height);
    let mut out = vec![0u8; width * height * 4];
    let mut sheared = 0;
    let mut buffers: Vec<Vec<u8>> = vec![Vec::new(); planes.len()];
    let sub = picture.subsampling;
    let packed = plan.subsampling.is_some();
    for top in (0..height).step_by(plan.rows) {
        let rows = plan.rows.min(height - top);
        for left in (0..width).step_by(plan.columns) {
            for (plane, buffer) in planes.iter().zip(&mut buffers) {
                reader.chunk(left, top, *plane, buffer, reproduce)?;
            }
            let columns = plan.columns.min(width - left);
            let clipped = plan.columns - columns;
            if packed {
                if reproduce && endless(sub, columns, rows) {
                    return Err("libtiff counts down from 0 and never ends (ITK-172)".into());
                }
                let luma = picture.luma.as_ref().expect("made with the picture");
                let area = Area {
                    at: top * width + left,
                    width,
                    columns,
                    rows,
                    clipped,
                };
                let right = subsampled(luma, &buffers[0], sub, &area, false);
                let theirs = subsampled(luma, &buffers[0], sub, &area, true);
                let same = right == theirs;
                for (r, t) in right.iter().zip(&theirs) {
                    sheared += usize::from(!same && r != t);
                    let (at, v) = if reproduce { t } else { r };
                    if let Some(o) = out.get_mut(at * 4..at * 4 + 4) {
                        o.copy_from_slice(v);
                    }
                }
                continue;
            }
            // Where the routine for gray levels and palettes of whole bytes steps on by the pixels
            // cut off, not by their bytes.
            let bytes = picture.pixel_bytes();
            let table = matches!(picture.ink, Ink::Table | Ink::GrayAlpha);
            let sheared_step = columns * bytes + clipped;
            let quirk = table && picture.bits >= 8 && sheared_step != plan.row_bytes;
            let chunks = [plan.row_bytes, sheared_step].map(|row_step| Chunk {
                planes: &buffers,
                row_step,
            });
            for r in 0..rows {
                let line = &mut out[((top + r) * width + left) * 4..][..columns * 4];
                for (x, o) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    *o = picture.colour(&chunks[0], r, x, planes.len());
                    if quirk {
                        let other = picture.colour(&chunks[1], r, x, planes.len());
                        sheared += usize::from(*o != other);
                        if reproduce {
                            *o = other;
                        }
                    }
                }
            }
        }
    }
    let (flip_x, flip_y) = flips(page.number(274).unwrap_or(1));
    super::flip(&mut out, width, height, 4, flip_x, flip_y);
    Ok(Read {
        pixels: out,
        sheared,
    })
}

/// Where a chunk's pixels go in the picture.
struct Area {
    /// The picture's pixel at the chunk's top left.
    at: usize,
    width: usize,
    columns: usize,
    rows: usize,
    /// The columns of the tile beyond the picture.
    clipped: usize,
}

/// `putcontig8bitYCbCr<h><v>tile`: blocks of `h * v` luma samples and two of chroma. Each pixel's
/// place in the picture and its colour, in the order of the chunk's pixels.
///
/// With `quirks`, as the library's routines find them (ITK-172): in a tile cut off by the picture's
/// edge they step from row to row by the bytes of the pixels cut off, not by those of their whole
/// blocks (the 4:1 one by the pixels, the 1:2 one by half); and the 4:2 one drops the last two
/// columns of a chunk whose width is even but no multiple of 4 and whose height is a multiple of 4,
/// and begins every further pair of rows two pixels early. [`endless`]: the widths they crash at.
fn subsampled(
    luma: &Luma,
    data: &[u8],
    (h, v): (usize, usize),
    area: &Area,
    quirks: bool,
) -> Vec<(usize, [u8; 4])> {
    let block = h * v + 2;
    let mut blocks = area.columns.div_ceil(h) * block;
    let mut skew = (area.columns + area.clipped).div_ceil(h) * block - blocks;
    let mut shift = 0;
    if quirks {
        skew = match (h, v) {
            (4, 1) => area.clipped,
            (2, 2) => area.clipped / 2 * 6,
            (1, 2) => area.clipped / 2 * 4,
            _ => area.clipped * block / h,
        };
        if (h, v) == (4, 2) && area.rows.is_multiple_of(4) && area.columns % 4 == 2 {
            blocks -= block;
            shift = 2;
        }
    }
    let byte = |i: usize| data.get(i).copied().unwrap_or(0);
    let mut out = Vec::with_capacity(area.rows * area.columns);
    for r in 0..area.rows {
        let first = r / v * (blocks + skew);
        for x in 0..area.columns {
            let at = area.at + r * area.width + x - r / v * shift;
            if shift > 0 && x >= area.columns - shift {
                out.push((usize::MAX / 8, [0; 4]));
                continue;
            }
            let b = first + x / h * block;
            let y = byte(b + r % v * h + x % h);
            out.push((at, luma.rgb(y, byte(b + h * v), byte(b + h * v + 1))));
        }
    }
    out
}

/// Whether the library's routine counts the blocks of a row down from 0, for ever.
fn endless((h, v): (usize, usize), columns: usize, rows: usize) -> bool {
    match (h, v) {
        (4, 1) => columns < 4,
        (4, 2) => rows.is_multiple_of(4) && columns == 2,
        (2, 1) => columns < 2,
        _ => false,
    }
}

/// `setorientation` for a raster that begins top left: whether each row, and the order of the rows,
/// is turned round. Pictures stored by columns are treated as those stored by rows.
pub(super) fn flips(orientation: u64) -> (bool, bool) {
    match orientation {
        2 | 6 => (true, false),
        3 | 7 => (true, true),
        4 | 8 => (false, true),
        _ => (false, false),
    }
}

/// `TIFFYCbCrToRGB`: luma and chroma to colours, by tables in whole numbers.
struct Luma {
    y: [i32; 256],
    red: [i32; 256],
    blue: [i32; 256],
    green: [[i32; 256]; 2],
}

impl Luma {
    /// `TIFFYCbCrToRGBInit`.
    fn new(luma: &[f32], reference: &[f32]) -> Luma {
        const SHIFT: i32 = 16;
        const HALF: i32 = 1 << (SHIFT - 1);
        let fix = |x: f32| (f64::from(x * 65536.0) + 0.5) as i32;
        let (red, green, blue) = (luma[0], luma[1], luma[2]);
        let f1 = 2.0 - 2.0 * red;
        let f2 = red * f1 / green;
        let f3 = 2.0 - 2.0 * blue;
        let f4 = blue * f3 / green;
        let (d1, d2, d3, d4) = (fix(f1), -fix(f2), fix(f3), -fix(f4));
        // `Code2V`.
        let value = |c: i32, black: f32, white: f32, range: f32| -> i32 {
            let span = if white - black != 0.0 {
                white - black
            } else {
                1.0
            };
            ((c.wrapping_sub(black as i32) as f32 * range) / span) as i32
        };
        let r = reference;
        let mut t = Luma {
            y: [0; 256],
            red: [0; 256],
            blue: [0; 256],
            green: [[0; 256]; 2],
        };
        for i in 0..256usize {
            let x = i as i32 - 128;
            let cr = value(x, r[4] - 128.0, r[5] - 128.0, 127.0);
            let cb = value(x, r[2] - 128.0, r[3] - 128.0, 127.0);
            t.red[i] = d1.wrapping_mul(cr).wrapping_add(HALF) >> SHIFT;
            t.blue[i] = d3.wrapping_mul(cb).wrapping_add(HALF) >> SHIFT;
            t.green[1][i] = d2.wrapping_mul(cr);
            t.green[0][i] = d4.wrapping_mul(cb).wrapping_add(HALF);
            t.y[i] = value(i as i32, r[0], r[1], 255.0);
        }
        t
    }

    /// `TIFFYCbCrtoRGB`.
    fn rgb(&self, y: u8, cb: u8, cr: u8) -> [u8; 4] {
        let (y, cb, cr) = (self.y[usize::from(y)], usize::from(cb), usize::from(cr));
        let level = |v: i32| v.clamp(0, 255) as u8;
        let green = self.green[0][cb].wrapping_add(self.green[1][cr]) >> 16;
        [
            level(y + self.red[cr]),
            level(y + green),
            level(y + self.blue[cb]),
            255,
        ]
    }
}

/// `TIFFCIELabToRGB` for libtiff's sRGB display.
struct Lab {
    white: [f32; 3],
    /// The gun's value by its luminosity, alike for the three.
    curve: Vec<f32>,
    step: f32,
}

impl Lab {
    /// `CIELABTORGB_TABLE_RANGE`.
    const RANGE: usize = 1500;
    /// `display_sRGB`'s matrix from XYZ to luminosity.
    const MATRIX: [[f32; 3]; 3] = [
        [3.2410, -1.5374, -0.4986],
        [-0.9692, 1.8760, 0.0416],
        [0.0556, -0.2040, 1.0570],
    ];

    /// `initCIELabConversion` and `TIFFCIELabToRGBInit`.
    fn new(white: &[f32]) -> Lab {
        let gamma = 1.0 / f64::from(2.4f32);
        Lab {
            white: [
                white[0] / white[1] * 100.0,
                100.0,
                (1.0 - white[0] - white[1]) / white[1] * 100.0,
            ],
            curve: (0..=Self::RANGE)
                .map(|i| 255.0 * math::pow(i as f64 / Self::RANGE as f64, gamma) as f32)
                .collect(),
            step: (100.0f32 - 1.0) / Self::RANGE as f32,
        }
    }

    /// `TIFFCIELabToXYZ` and `TIFFXYZToRGB`.
    fn rgb(&self, l: u8, a: i8, b: i8) -> [u8; 4] {
        let l = f32::from(l) * 100.0 / 255.0;
        let [x0, y0, z0] = self.white;
        let (y, cube) = if l < 8.856 {
            let y = (l * y0) / 903.292;
            (y, 7.787 * (y / y0) + 16.0 / 116.0)
        } else {
            let c = (l + 16.0) / 116.0;
            (y0 * c * c * c, c)
        };
        let axis = |t: f32, white: f32| {
            if t < 0.2069 {
                white * (t - 0.13793) / 7.787
            } else {
                white * t * t * t
            }
        };
        let x = axis(f32::from(a) / 500.0 + cube, x0);
        let z = axis(cube - f32::from(b) / 200.0, z0);
        let mut out = [255u8; 4];
        for (o, m) in out.iter_mut().zip(&Self::MATRIX) {
            let v = m[0] * x + m[1] * y + m[2] * z;
            let v = if v > 1.0 { v } else { 1.0 };
            let v = if v < 100.0 { v } else { 100.0 };
            let i = (((v - 1.0) / self.step) as usize).min(Self::RANGE);
            *o = ((f64::from(self.curve[i]) + 0.5) as u32).min(255) as u8;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_colours_stay_neutral() {
        let luma = Luma::new(
            &[0.299, 0.587, 0.114],
            &[0.0, 255.0, 128.0, 255.0, 128.0, 255.0],
        );
        assert_eq!(luma.rgb(100, 128, 128), [100, 100, 100, 255]);
        let lab = Lab::new(&[0.345_7, 0.358_5]);
        assert_eq!(lab.rgb(0, 0, 0)[..3], [0, 0, 0]);
        assert!(lab.rgb(255, 0, 0)[1] > 250);
    }

    #[test]
    fn blocks_of_chroma_cut_by_the_edge() {
        // Two rows of a tile 4 wide, of which 3 columns are the picture's: blocks of 2 by 2.
        let luma = Luma::new(
            &[0.299, 0.587, 0.114],
            &[0.0, 255.0, 128.0, 255.0, 128.0, 255.0],
        );
        let data = [10, 20, 30, 40, 128, 128, 50, 60, 70, 80, 128, 128];
        let area = Area {
            at: 0,
            width: 3,
            columns: 3,
            rows: 2,
            clipped: 1,
        };
        let got: Vec<u8> = subsampled(&luma, &data, (2, 2), &area, false)
            .iter()
            .map(|(_, v)| v[0])
            .collect();
        assert_eq!(got, [10, 20, 50, 30, 40, 70]);
        assert!(endless((4, 1), 3, 5) && !endless((4, 1), 4, 5));
    }
}
