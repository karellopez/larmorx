// SPDX-License-Identifier: Apache-2.0 AND IJG
//! The JPEG streams of DICOM files, their samples as they stand in the file: no colours turned.
//!
//! Lossless streams (process 14, 2 to 16 bits) and lossy ones of 12 bits are decoded here; lossy
//! ones of 8 bits by [`crate::jpeg`], the Independent JPEG Group's release 6b.
//!
//! This software is based in part on the work of the Independent JPEG Group: the copy of its
//! release 6b that GDCM 3.0 bundles (`gdcmjpeg`), with Ken Murchison's lossless codec: `jdmarker.c`,
//! `jdhuff.c`, `jdlhuff.c`, `jddiffct.c`, `jdpred.c`, `jdscale.c`, `jidctint.c`, `jdapimin.c`.
//! Copyright (C) 1991-1998, Thomas G. Lane; its README is `LICENSES/IJG.txt`. The changes: written
//! in Rust, one decoder for a whole stream in memory instead of the library's modules; data that
//! end too soon are an error, as they are for GDCM, which waits for more.

use super::pixel::Colour;
use larmorx_core::cfmt::Streams;
use larmorx_core::defects::{Notices, UpstreamDefects};

/// How a stream is coded (`J_CODEC_PROCESS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Process {
    Sequential,
    Progressive,
    Lossless,
}

#[derive(Clone, Copy, Debug, Default)]
struct Component {
    id: u8,
    h: usize,
    v: usize,
    quant: usize,
}

/// What stands before the first scan (`jpeg_read_header`).
#[derive(Clone, Debug)]
pub(super) struct Header {
    pub width: usize,
    pub height: usize,
    /// The bits of a sample.
    pub precision: u32,
    pub lossless: bool,
    /// The samples of a pixel, and what they are; `None` for colours GDCM does not know.
    pub samples: usize,
    pub colour: Option<Colour>,
    process: Process,
    components: Vec<Component>,
}

/// Why a stream gives no samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    Broken,
    /// Read by GDCM, not here.
    NotYet,
}

type Decoded<T> = Result<T, Problem>;

/// A Huffman table: the length and value of the code each 16 bits start with.
struct Huffman {
    /// By the next ten bits: length and value of a short code.
    short: Vec<(u8, u8)>,
    /// The largest code of each length, one number for all below; the values' offsets.
    max: [i32; 18],
    offset: [i32; 17],
    values: Vec<u8>,
}

const LOOK: u32 = 10;

impl Huffman {
    fn new(counts: &[u8], values: &[u8]) -> Self {
        let mut short = vec![(0, 0); 1 << LOOK];
        let mut max = [-1; 18];
        let mut offset = [0; 17];
        let (mut code, mut k) = (0i32, 0usize);
        for length in 1..=16u32 {
            let n = usize::from(counts[length as usize - 1]);
            offset[length as usize] = k as i32 - code;
            for _ in 0..n {
                if length <= LOOK {
                    let free = LOOK - length;
                    let from = (code as usize) << free;
                    let to = (from + (1 << free)).min(1 << LOOK);
                    if from < to {
                        short[from..to].fill((length as u8, values.get(k).copied().unwrap_or(0)));
                    }
                }
                code += 1;
                k += 1;
            }
            max[length as usize] = if n > 0 { code - 1 } else { -1 };
            code <<= 1;
        }
        // A code longer than any is the last one's fault: its value is 0.
        max[17] = i32::MAX;
        Huffman {
            short,
            max,
            offset,
            values: values.to_vec(),
        }
    }

    /// Whether the table may stand for the lengths of differences (`jpeg_make_d_derived_tbl`).
    fn is_for_lengths(&self) -> bool {
        self.values.iter().all(|v| *v <= 15)
    }
}

/// The markers of a stream and the tables they define.
struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    quant: [Option<[u16; 64]>; 4],
    dc: [Option<Huffman>; 4],
    ac: [Option<Huffman>; 4],
    restart: usize,
    jfif: bool,
    adobe: Option<u8>,
    frame: Option<(Process, u32, usize, usize, Vec<Component>)>,
}

/// A scan's own numbers: its components with their tables, and Ss, Se, Ah and Al.
struct Scan {
    components: Vec<(usize, usize, usize)>,
    first: u8,
    last: usize,
    /// `Ah`: a scan that refines what an earlier one brought.
    high: u32,
    low: u32,
}

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Decoded<Self> {
        if !data.starts_with(&[0xff, 0xd8]) {
            return Err(Problem::Broken);
        }
        Ok(Reader {
            data,
            at: 2,
            quant: [None; 4],
            dc: [const { None }; 4],
            ac: [const { None }; 4],
            restart: 0,
            jfif: false,
            adobe: None,
            frame: None,
        })
    }

    /// The next marker; bytes between markers are passed over.
    fn marker(&mut self) -> Decoded<u8> {
        loop {
            while *self.data.get(self.at).ok_or(Problem::Broken)? != 0xff {
                self.at += 1;
            }
            while *self.data.get(self.at).ok_or(Problem::Broken)? == 0xff {
                self.at += 1;
            }
            let m = self.data[self.at];
            self.at += 1;
            if m != 0 {
                return Ok(m);
            }
        }
    }

    /// The bytes of a marker's segment.
    fn segment(&mut self) -> Decoded<&'a [u8]> {
        let size = self.data.get(self.at..self.at + 2).ok_or(Problem::Broken)?;
        let n = usize::from(u16::from_be_bytes([size[0], size[1]]));
        let body = self.data.get(self.at + 2..self.at + n);
        self.at += n;
        body.ok_or(Problem::Broken)
    }

    /// Markers up to the next scan, or `None` at the image's end.
    fn next_scan(&mut self) -> Decoded<Option<Scan>> {
        loop {
            match self.marker()? {
                0xd9 => return Ok(None),
                0x01 | 0xd0..=0xd7 => {}
                m @ (0xc0..=0xc3) => {
                    let process = match m {
                        0xc2 => Process::Progressive,
                        0xc3 => Process::Lossless,
                        _ => Process::Sequential,
                    };
                    let b = self.segment()?;
                    self.read_frame(process, b).ok_or(Problem::Broken)?;
                }
                0xc4 => {
                    let mut b = self.segment()?;
                    while b.len() >= 17 {
                        let (table, counts) = (b[0], &b[1..17]);
                        let n: usize = counts.iter().map(|c| usize::from(*c)).sum();
                        let values = b.get(17..17 + n).ok_or(Problem::Broken)?;
                        let slot = usize::from(table & 15);
                        if n > 256 || slot > 3 || table > 0x1f {
                            return Err(Problem::Broken);
                        }
                        let tables = if table & 0x10 == 0 {
                            &mut self.dc
                        } else {
                            &mut self.ac
                        };
                        tables[slot] = Some(Huffman::new(counts, values));
                        b = &b[17 + n..];
                    }
                }
                0xdb => {
                    let mut b = self.segment()?;
                    while let Some((&head, rest)) = b.split_first() {
                        let wide = usize::from(head >> 4 != 0) + 1;
                        let values = rest.get(..64 * wide).ok_or(Problem::Broken)?;
                        let mut table = [0; 64];
                        for (i, v) in values.chunks_exact(wide).enumerate() {
                            table[ZIGZAG[i]] = v.iter().fold(0, |n, b| n << 8 | u16::from(*b));
                        }
                        *(self.quant.get_mut(usize::from(head & 15))).ok_or(Problem::Broken)? =
                            Some(table);
                        b = &rest[64 * wide..];
                    }
                }
                0xdd => {
                    let b = self.segment()?;
                    if b.len() != 2 {
                        return Err(Problem::Broken);
                    }
                    self.restart = usize::from(u16::from_be_bytes([b[0], b[1]]));
                }
                0xda => {
                    let b = self.segment()?;
                    return self.read_scan(b).map(Some).ok_or(Problem::Broken);
                }
                0xe0 => self.jfif |= self.segment()?.starts_with(b"JFIF\0"),
                0xee => {
                    let b = self.segment()?;
                    if b.len() >= 12 && b.starts_with(b"Adobe") {
                        self.adobe = Some(b[11]);
                    }
                }
                0xc8 | 0xd8 => return Err(Problem::Broken),
                // Arithmetic coding, and the hierarchical processes.
                0xc5..=0xcf => return Err(Problem::Broken),
                _ => {
                    self.segment()?;
                }
            }
        }
    }

    fn read_frame(&mut self, process: Process, b: &[u8]) -> Option<()> {
        let [precision, h1, h2, w1, w2, n, rest @ ..] = b else {
            return None;
        };
        let (height, width) = (
            u16::from_be_bytes([*h1, *h2]).into(),
            u16::from_be_bytes([*w1, *w2]).into(),
        );
        let components: Vec<_> = rest
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| Component {
                id: c[0],
                h: (c[1] >> 4).into(),
                v: (c[1] & 15).into(),
                quant: c[2].into(),
            })
            .collect();
        let sampled = |c: &Component| (1..=4).contains(&c.h) && (1..=4).contains(&c.v);
        let whole = components.len() == usize::from(*n) && rest.len() == 3 * components.len();
        if self.frame.is_some()
            || !whole
            || width == 0
            || height == 0
            || !(1..=10).contains(n)
            || !components.iter().all(sampled)
        {
            return None;
        }
        self.frame = Some((process, u32::from(*precision), width, height, components));
        Some(())
    }

    fn read_scan(&self, b: &[u8]) -> Option<Scan> {
        let (_, _, _, _, all) = self.frame.as_ref()?;
        let n = usize::from(*b.first()?);
        if !(1..=4).contains(&n) || b.len() != 2 * n + 4 {
            return None;
        }
        let components = b[1..1 + 2 * n]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                let which = all.iter().position(|a| a.id == c[0])?;
                Some((which, usize::from(c[1] >> 4), usize::from(c[1] & 15)))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Scan {
            components,
            first: b[1 + 2 * n],
            last: usize::from(b[2 + 2 * n]),
            high: u32::from(b[3 + 2 * n] >> 4),
            low: u32::from(b[3 + 2 * n] & 15),
        })
    }

    /// The header, once the first scan was met: what `default_decompress_parms` and
    /// `JPEGBITSCodec::GetHeaderInfo` make of it.
    fn header(&self) -> Decoded<Header> {
        let (process, precision, width, height, components) =
            self.frame.clone().ok_or(Problem::Broken)?;
        let lossless = process == Process::Lossless;
        let ids: Vec<u8> = components.iter().map(|c| c.id).collect();
        let ybr = if lossless {
            Colour::Rgb
        } else {
            Colour::YbrFull422
        };
        let colour = match components.len() {
            1 => Some(Colour::Monochrome2),
            3 if self.jfif => Some(ybr),
            3 => Some(match (self.adobe, ids.as_slice()) {
                (Some(0), _) | (None, b"RGB") => Colour::Rgb,
                (None, ids) if lossless && ids != [1, 2, 3] => Colour::Rgb,
                _ => ybr,
            }),
            4 if self.adobe.is_none_or(|t| t == 0) => Some(Colour::Cmyk),
            _ => None,
        };
        Ok(Header {
            width,
            height,
            precision,
            lossless,
            samples: components.len(),
            colour,
            process,
            components,
        })
    }
}

/// `jpeg_read_header` of a stream: `None` where it has none.
pub(super) fn read_header(data: &[u8]) -> Option<Header> {
    let mut r = Reader::new(data).ok()?;
    r.next_scan().ok()??;
    r.header().ok()
}

/// Bits of a scan's data, with the zeros stuffed after 0xff taken out, up to the next marker.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    buffer: u64,
    count: u32,
    /// A marker stands at `at`: what follows are zeros.
    marker: bool,
    /// Some of those zeros were asked for (`insufficient_data`).
    short: bool,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8], at: usize) -> Self {
        Bits {
            data,
            at,
            buffer: 0,
            count: 0,
            marker: false,
            short: false,
        }
    }

    fn fill(&mut self, wanted: u32) -> Decoded<()> {
        while self.count <= 48 && !self.marker {
            let Some(&b) = self.data.get(self.at) else {
                break;
            };
            if b == 0xff {
                let mut next = self.at + 1;
                while self.data.get(next) == Some(&0xff) {
                    next += 1;
                }
                match self.data.get(next) {
                    Some(0) => self.at = next,
                    Some(_) => {
                        self.marker = true;
                        break;
                    }
                    None => break,
                }
            }
            self.at += 1;
            self.buffer = self.buffer << 8 | u64::from(b);
            self.count += 8;
        }
        if self.count < wanted {
            if !self.marker {
                return Err(Problem::Broken);
            }
            self.short = true;
            self.buffer <<= 32;
            self.count += 32;
        }
        Ok(())
    }

    /// The next `n` bits, not taken.
    fn peek(&self, n: u32) -> u32 {
        (self.buffer >> (self.count - n)) as u32 & ((1 << n) - 1)
    }

    fn take(&mut self, n: u32) -> Decoded<u32> {
        if n == 0 {
            return Ok(0);
        }
        if self.count < n {
            self.fill(n)?;
        }
        let v = self.peek(n);
        self.count -= n;
        Ok(v)
    }

    /// `HUFF_DECODE`.
    fn code(&mut self, table: &Huffman) -> Decoded<u8> {
        if self.count < 16 {
            // The last code of a stream may be shorter than what is looked at.
            let _ = self.fill(0);
            if self.count < 16 {
                return self.code_by_bits(table);
            }
        }
        let (length, value) = table.short[self.peek(LOOK) as usize];
        if length > 0 {
            self.count -= u32::from(length);
            return Ok(value);
        }
        self.code_by_bits(table)
    }

    fn code_by_bits(&mut self, table: &Huffman) -> Decoded<u8> {
        let mut code = 0i32;
        for length in 1..=16 {
            code = code << 1 | self.take(1)? as i32;
            if code <= table.max[length] {
                let i = (code + table.offset[length]) as usize;
                return Ok(table.values.get(i).copied().unwrap_or(0));
            }
        }
        Ok(0)
    }

    /// `HUFF_EXTEND` of the next `s` bits.
    fn signed(&mut self, s: u32) -> Decoded<i32> {
        let v = self.take(s)? as i32;
        Ok(if s > 0 && v < 1 << (s - 1) {
            v - (1 << s) + 1
        } else {
            v
        })
    }

    /// `process_restart`: on to the data after the restart marker `which`; another marker stays
    /// where it is.
    fn restart(&mut self, which: u8) -> Decoded<()> {
        self.buffer = 0;
        self.count = 0;
        loop {
            match self.data.get(self.at..self.at + 2) {
                Some([0xff, 0xff]) => self.at += 1,
                Some([0xff, m]) if *m != 0 => {
                    if *m == 0xd0 + which {
                        self.at += 2;
                        self.marker = false;
                        self.short = false;
                    }
                    return Ok(());
                }
                Some(_) => self.at += 1,
                None => return Err(Problem::Broken),
            }
        }
    }
}

/// One component's samples as they are decoded.
struct Plane {
    stride: usize,
    rows: usize,
    width: usize,
    height: usize,
    values: Vec<i32>,
}

/// The samples of a stream, those of a pixel together, a row after the other.
pub(super) fn decode(data: &[u8]) -> Decoded<(Header, Vec<u16>)> {
    let mut r = Reader::new(data)?;
    let mut scan = r.next_scan()?.ok_or(Problem::Broken)?;
    let header = r.header()?;
    if header.colour.is_none() {
        return Err(Problem::Broken);
    }
    if !header.lossless && header.precision == 8 {
        return decode_eight_bits(data, header);
    }
    let unit = match header.process {
        Process::Lossless if (2..=16).contains(&header.precision) => 1,
        Process::Sequential | Process::Progressive if header.precision == 12 => 8,
        _ => return Err(Problem::Broken),
    };
    let max_h = header.components.iter().map(|c| c.h).max().unwrap_or(1);
    let max_v = header.components.iter().map(|c| c.v).max().unwrap_or(1);
    // The frame in its largest unit, and every component in its own.
    let across = header.width.div_ceil(max_h * unit);
    let down = header.height.div_ceil(max_v * unit);
    let mut planes: Vec<Plane> = header
        .components
        .iter()
        .map(|c| Plane {
            stride: across * c.h * unit,
            rows: down * c.v * unit,
            width: (header.width * c.h).div_ceil(max_h),
            height: (header.height * c.v).div_ceil(max_v),
            values: vec![0; across * c.h * down * c.v * unit * unit],
        })
        .collect();
    // The coefficients of a progressive stream, and each component's table as its first scan had it.
    let progressive = header.process == Process::Progressive;
    let mut coefficients: Vec<Vec<[i16; 64]>> = planes
        .iter()
        .map(|p| vec![[0; 64]; if progressive { p.values.len() / 64 } else { 0 }])
        .collect();
    let mut tables: Vec<Option<[u16; 64]>> = vec![None; planes.len()];
    loop {
        let mut bits = Bits::new(data, r.at);
        if header.lossless {
            lossless_scan(&header, &r, &scan, &mut planes, &mut bits, (across, down))?;
        } else if progressive {
            for &(which, ..) in &scan.components {
                if tables[which].is_none() {
                    let table = r
                        .quant
                        .get(header.components[which].quant)
                        .copied()
                        .flatten();
                    tables[which] = Some(table.ok_or(Problem::Broken)?);
                }
            }
            let grid = (across, down);
            progressive_scan(
                &header,
                &r,
                &scan,
                &planes,
                &mut coefficients,
                &mut bits,
                grid,
            )?;
        } else {
            sequential_scan(&header, &r, &scan, &mut planes, &mut bits, (across, down))?;
        }
        r.at = bits.at;
        // The stream may end without saying so.
        match r.next_scan() {
            Ok(Some(next)) => scan = next,
            Ok(None) | Err(_) => break,
        }
    }
    if progressive {
        for ((plane, blocks), table) in planes.iter_mut().zip(&coefficients).zip(&tables) {
            let table = table.ok_or(Problem::Broken)?;
            for (at, block) in blocks.iter().enumerate() {
                let c = std::array::from_fn(|k| i32::from(block[k]) * i32::from(table[k]));
                let columns = plane.stride / 8;
                let place = 8 * (at / columns * plane.stride + at % columns);
                inverse_dct_12(&c, &mut plane.values[place..], plane.stride);
            }
        }
    }
    let n = planes.len();
    let mut out = vec![0u16; header.width * header.height * n];
    for (which, (plane, c)) in planes.iter().zip(&header.components).enumerate() {
        // `int_upsample`: a sample for all the pixels it stands for.
        if max_h % c.h != 0 || max_v % c.v != 0 {
            return Err(Problem::Broken);
        }
        let (dx, dy) = (max_h / c.h, max_v / c.v);
        if unit == 8 && dx == 2 && dy <= 2 && plane.width > 2 {
            // (`h2v1_fancy_upsample`, `h2v2_fancy_upsample`.)
            let mut line = vec![0i32; 2 * plane.width];
            for (y, row) in out.chunks_exact_mut(header.width * n).enumerate() {
                smooth_row(plane, y, dy, &mut line);
                for (p, v) in row.chunks_exact_mut(n).zip(&line) {
                    p[which] = *v as u16;
                }
            }
            continue;
        }
        for (y, row) in out.chunks_exact_mut(header.width * n).enumerate() {
            let from = &plane.values[y / dy * plane.stride..];
            for (x, p) in row.chunks_exact_mut(n).enumerate() {
                p[which] = from[x / dx] as u16;
            }
        }
    }
    Ok((header, out))
}

/// `decompress_data` of the lossless codec: differences a row after the other, each undone by the
/// scan's predictor.
fn lossless_scan(
    header: &Header,
    r: &Reader<'_>,
    scan: &Scan,
    planes: &mut [Plane],
    bits: &mut Bits<'_>,
    (across, down): (usize, usize),
) -> Decoded<()> {
    if !(1..=7).contains(&scan.first) || scan.low >= header.precision {
        return Err(Problem::Broken);
    }
    let alone = scan.components.len() == 1;
    // (component, table, samples across and down in a unit of the scan)
    let mut parts = Vec::new();
    for &(which, table, _) in &scan.components {
        let c = header.components[which];
        let table = r.dc.get(table).and_then(Option::as_ref);
        let size = if alone { (1, 1) } else { (c.h, c.v) };
        parts.push((which, table.ok_or(Problem::Broken)?, size));
    }
    let (units, rows) = if alone {
        let p = &planes[parts[0].0];
        (p.width, p.height)
    } else {
        (across, down)
    };
    if !r.restart.is_multiple_of(units) {
        return Err(Problem::Broken);
    }
    let interval = r.restart / units;
    let initial = 1i32 << (header.precision - scan.low - 1);
    let mut first_row = vec![true; planes.len()];
    let mut differences: Vec<Vec<i32>> = planes
        .iter()
        .map(|p| vec![0; p.stride * p.rows / down.max(1)])
        .collect();
    let mut restarts = 0u8;
    for row in 0..rows {
        if interval > 0 && row > 0 && row % interval == 0 {
            bits.restart(restarts)?;
            restarts = (restarts + 1) % 8;
            first_row.fill(true);
        }
        if bits.short {
            // Nothing is left: rows of the middle value.
            differences.iter_mut().for_each(|d| d.fill(0));
            first_row.fill(true);
        } else if let [(which, table, (1, 1))] = parts[..] {
            for d in &mut differences[which][..units] {
                *d = difference(bits, table)?;
            }
        } else {
            for unit in 0..units {
                for &(which, table, (h, v)) in &parts {
                    let stride = planes[which].stride;
                    for y in 0..v {
                        for x in 0..h {
                            differences[which][y * stride + unit * h + x] =
                                difference(bits, table)?;
                        }
                    }
                }
            }
        }
        for &(which, _, (_, v)) in &parts {
            let plane = &mut planes[which];
            let (stride, width) = (plane.stride, plane.width);
            for y in 0..v {
                let at = row * v + y;
                if at >= plane.height {
                    break;
                }
                let (above, here) = plane.values.split_at_mut(at * stride);
                let above = &above[(at.max(1) - 1) * stride..];
                let d = &differences[which][y * stride..][..width];
                let predictor = if std::mem::take(&mut first_row[which]) {
                    0
                } else {
                    scan.first
                };
                undo(predictor, d, above, &mut here[..width], initial);
            }
        }
    }
    let shift = scan.low;
    for &(which, ..) in &parts {
        planes[which].values.iter_mut().for_each(|v| *v <<= shift);
    }
    Ok(())
}

/// One difference of a lossless scan.
fn difference(bits: &mut Bits<'_>, table: &Huffman) -> Decoded<i32> {
    match bits.code(table)? {
        16 => Ok(32768),
        s => bits.signed(u32::from(s.min(16))),
    }
}

/// `jpeg_undifference*`: a row of samples from its differences and the row above. Predictor 0 is
/// the first row's.
fn undo(predictor: u8, d: &[i32], above: &[i32], row: &mut [i32], initial: i32) {
    let start = if predictor == 0 { initial } else { above[0] };
    let mut a = (d[0] + start) & 0xffff;
    row[0] = a;
    macro_rules! along {
        ($a:ident, $b:ident, $c:ident => $p:expr) => {
            for x in 1..row.len() {
                let ($b, $c) = (above[x], above[x - 1]);
                let $a = a;
                a = (d[x] + $p) & 0xffff;
                row[x] = a;
            }
        };
    }
    match predictor {
        0 | 1 => {
            for (v, d) in row.iter_mut().zip(d).skip(1) {
                a = (d + a) & 0xffff;
                *v = a;
            }
        }
        2 => along!(_a, b, _c => b),
        3 => along!(_a, _b, c => c),
        4 => along!(a, b, c => a + b - c),
        5 => along!(a, b, c => a + ((b - c) >> 1)),
        6 => along!(a, b, c => b + ((a - c) >> 1)),
        _ => along!(a, b, _c => (a + b) >> 1),
    }
}

/// `decode_mcu` and the inverse DCT of a sequential scan of 12-bit samples.
fn sequential_scan(
    header: &Header,
    r: &Reader<'_>,
    scan: &Scan,
    planes: &mut [Plane],
    bits: &mut Bits<'_>,
    (across, down): (usize, usize),
) -> Decoded<()> {
    let alone = scan.components.len() == 1;
    let mut parts = Vec::new();
    for &(which, dc, ac) in &scan.components {
        let c = header.components[which];
        let find = |t: &'_ [Option<Huffman>; 4], i: usize| t.get(i).is_some_and(Option::is_some);
        let quant = r.quant.get(c.quant).copied().flatten();
        let lengths = r.dc.get(dc).and_then(Option::as_ref);
        if !lengths.is_some_and(Huffman::is_for_lengths) || !find(&r.ac, ac) {
            return Err(Problem::Broken);
        }
        let size = if alone { (1, 1) } else { (c.h, c.v) };
        parts.push((which, dc, ac, quant.ok_or(Problem::Broken)?, size));
    }
    let (units, rows) = if alone {
        let p = &planes[parts[0].0];
        (p.width.div_ceil(8), p.height.div_ceil(8))
    } else {
        (across, down)
    };
    let mut last = vec![0i32; planes.len()];
    let mut restarts = 0u8;
    for unit in 0..units * rows {
        if r.restart > 0 && unit > 0 && unit % r.restart == 0 {
            bits.restart(restarts)?;
            restarts = (restarts + 1) % 8;
            last.fill(0);
        }
        for (which, dc, ac, quant, (h, v)) in &parts {
            for y in 0..*v {
                for x in 0..*h {
                    let mut block = [0i32; 64];
                    if !bits.short {
                        let dc = r.dc[*dc].as_ref().expect("looked for before");
                        let ac = r.ac[*ac].as_ref().expect("looked for before");
                        read_block(bits, dc, ac, &mut last[*which], &mut block)?;
                    }
                    block
                        .iter_mut()
                        .zip(quant)
                        .for_each(|(c, q)| *c *= i32::from(*q));
                    let plane = &mut planes[*which];
                    let (column, line) = (unit % units * h + x, unit / units * v + y);
                    let at = 8 * (line * plane.stride + column);
                    inverse_dct_12(&block, &mut plane.values[at..], plane.stride);
                }
            }
        }
    }
    Ok(())
}

/// One row of the picture from a component of half its width, and half its height with `dy` 2: each
/// sample three parts the nearer one and one part the farther, along the row and across the rows.
fn smooth_row(plane: &Plane, y: usize, dy: usize, out: &mut [i32]) {
    let at = y / dy;
    let near = &plane.values[at * plane.stride..][..plane.width];
    let other = if dy == 1 {
        at
    } else if y.is_multiple_of(2) {
        at.saturating_sub(1)
    } else {
        (at + 1).min(plane.height - 1)
    };
    let far = &plane.values[other * plane.stride..][..plane.width];
    // The columns' sums, and the parts and the rounding that go with them.
    let sum = |x: usize| {
        if dy == 1 {
            near[x]
        } else {
            near[x] * 3 + far[x]
        }
    };
    let (shift, before, after) = if dy == 1 { (2, 1, 2) } else { (4, 8, 7) };
    let last = plane.width - 1;
    for x in 0..=last {
        let own = sum(x);
        out[2 * x] = if x > 0 {
            (own * 3 + sum(x - 1) + before) >> shift
        } else if dy == 1 {
            own
        } else {
            (own * 4 + 8) >> 4
        };
        out[2 * x + 1] = if x < last {
            (own * 3 + sum(x + 1) + after) >> shift
        } else if dy == 1 {
            own
        } else {
            (own * 4 + 7) >> 4
        };
    }
}

/// `jdphuff.c`: one scan of a progressive stream, into the blocks of its components.
fn progressive_scan(
    header: &Header,
    r: &Reader<'_>,
    scan: &Scan,
    planes: &[Plane],
    blocks: &mut [Vec<[i16; 64]>],
    bits: &mut Bits<'_>,
    (across, down): (usize, usize),
) -> Decoded<()> {
    let (first, last, low) = (usize::from(scan.first), scan.last, scan.low);
    let alone = scan.components.len() == 1;
    let fits = if first == 0 {
        last == 0
    } else {
        first <= last && last < 64 && alone
    };
    if !fits || low > 13 || scan.high != 0 && scan.high != low + 1 {
        return Err(Problem::Broken);
    }
    let table = |of: &'_ [Option<Huffman>; 4], i: usize| of.get(i).is_some_and(Option::is_some);
    for &(_, dc, ac) in &scan.components {
        let there = if first > 0 {
            table(&r.ac, ac)
        } else {
            scan.high != 0
                || (r.dc.get(dc).and_then(Option::as_ref)).is_some_and(Huffman::is_for_lengths)
        };
        if !there {
            return Err(Problem::Broken);
        }
    }
    let (units, rows) = if alone {
        let p = &planes[scan.components[0].0];
        (p.width.div_ceil(8), p.height.div_ceil(8))
    } else {
        (across, down)
    };
    let mut before = vec![0i32; planes.len()];
    let mut ended = 0u32;
    let mut restarts = 0u8;
    for unit in 0..units * rows {
        if r.restart > 0 && unit > 0 && unit % r.restart == 0 {
            bits.restart(restarts)?;
            restarts = (restarts + 1) % 8;
            before.fill(0);
            ended = 0;
        }
        for &(which, dc, ac) in &scan.components {
            let c = header.components[which];
            let (h, v) = if alone { (1, 1) } else { (c.h, c.v) };
            let columns = planes[which].stride / 8;
            for y in 0..v {
                for x in 0..h {
                    let at = (unit / units * v + y) * columns + unit % units * h + x;
                    let block = &mut blocks[which][at];
                    if first > 0 {
                        if bits.short && scan.high == 0 {
                            continue;
                        }
                        let ac = r.ac[ac].as_ref().expect("looked for before");
                        if scan.high == 0 {
                            new_part(bits, ac, (first, last), low, &mut ended, block)?;
                        } else {
                            finer_part(bits, ac, (first, last), low, &mut ended, block)?;
                        }
                    } else if scan.high != 0 {
                        if bits.take(1)? != 0 {
                            block[0] |= 1 << low;
                        }
                    } else if !bits.short {
                        let dc = r.dc[dc].as_ref().expect("looked for before");
                        let s = bits.code(dc)?;
                        before[which] += bits.signed(u32::from(s.min(16)))?;
                        block[0] = (before[which] << low) as i16;
                    }
                }
            }
        }
    }
    Ok(())
}

/// `decode_mcu_AC_first`: the coefficients `first` to `last` of a block, without their `low` last
/// bits; `ended`: the blocks to come that have none.
fn new_part(
    bits: &mut Bits<'_>,
    table: &Huffman,
    (first, last): (usize, usize),
    low: u32,
    ended: &mut u32,
    block: &mut [i16; 64],
) -> Decoded<()> {
    if *ended > 0 {
        *ended -= 1;
        return Ok(());
    }
    let mut k = first;
    while k <= last {
        let rs = bits.code(table)?;
        let (run, s) = (usize::from(rs >> 4), u32::from(rs & 15));
        if s > 0 {
            k += run;
            let v = bits.signed(s)?;
            block[ZIGZAG[k.min(63)]] = (v << low) as i16;
        } else if run == 15 {
            k += 15;
        } else {
            *ended = (1 << run) + bits.take(run as u32)? - 1;
            break;
        }
        k += 1;
    }
    Ok(())
}

/// `decode_mcu_AC_refine`: one more bit of the coefficients that are there, and those that begin
/// with it.
fn finer_part(
    bits: &mut Bits<'_>,
    table: &Huffman,
    (first, last): (usize, usize),
    low: u32,
    ended: &mut u32,
    block: &mut [i16; 64],
) -> Decoded<()> {
    let bit = 1i16 << low;
    // One more bit of a coefficient that is there.
    let refine = |bits: &mut Bits<'_>, c: &mut i16| -> Decoded<()> {
        if bits.take(1)? != 0 && *c & bit == 0 {
            *c += if *c >= 0 { bit } else { -bit };
        }
        Ok(())
    };
    let mut k = first;
    if *ended == 0 {
        while k <= last {
            let rs = bits.code(table)?;
            let (mut run, s) = (usize::from(rs >> 4), rs & 15);
            let mut new = 0;
            if s > 0 {
                new = if bits.take(1)? != 0 { bit } else { -bit };
            } else if run != 15 {
                *ended = (1 << run) + bits.take(run as u32)?;
                break;
            }
            // Past the zeros of the run, refining what stands between them.
            while k <= last {
                let c = &mut block[ZIGZAG[k]];
                if *c != 0 {
                    refine(bits, c)?;
                } else if run == 0 {
                    break;
                } else {
                    run -= 1;
                }
                k += 1;
            }
            if new != 0 {
                block[ZIGZAG[k.min(63)]] = new;
            }
            k += 1;
        }
    }
    if *ended > 0 {
        while k <= last {
            let c = &mut block[ZIGZAG[k]];
            if *c != 0 {
                refine(bits, c)?;
            }
            k += 1;
        }
        *ended -= 1;
    }
    Ok(())
}

fn read_block(
    bits: &mut Bits<'_>,
    dc: &Huffman,
    ac: &Huffman,
    last: &mut i32,
    block: &mut [i32; 64],
) -> Decoded<()> {
    let s = bits.code(dc)?;
    *last += bits.signed(u32::from(s.min(16)))?;
    // Coefficients are kept in 16 bits.
    block[0] = i32::from(*last as i16);
    let mut k = 1;
    while k < 64 {
        let rs = bits.code(ac)?;
        let (run, s) = (usize::from(rs >> 4), u32::from(rs & 15));
        if s == 0 {
            if run != 15 {
                break;
            }
            k += 16;
            continue;
        }
        k += run;
        let v = bits.signed(s)?;
        // A run beyond the block's end is written to its last place.
        block[ZIGZAG[k.min(63)]] = i32::from(v as i16);
        k += 1;
    }
    Ok(())
}

/// `jpeg_idct_islow` with `BITS_IN_JSAMPLE` 12: eight rows of samples into `out`.
fn inverse_dct_12(c: &[i32; 64], out: &mut [i32], stride: usize) {
    const PASS1: u32 = 1;
    fn one(v: [i64; 8]) -> [i64; 8] {
        let z1 = (v[2] + v[6]) * 4433;
        let (t2, t3) = (z1 - v[6] * 15137, z1 + v[2] * 6270);
        let (t0, t1) = ((v[0] + v[4]) << 13, (v[0] - v[4]) << 13);
        let even = [t0 + t3, t1 + t2, t1 - t2, t0 - t3];
        let [a, b, c, d] = [v[7], v[5], v[3], v[1]];
        let z5 = (a + c + b + d) * 9633;
        let (z1, z2) = (-(a + d) * 7373, -(b + c) * 20995);
        let (z3, z4) = (-(a + c) * 16069 + z5, -(b + d) * 3196 + z5);
        let odd = [
            d * 12299 + z1 + z4,
            c * 25172 + z2 + z3,
            b * 16819 + z2 + z4,
            a * 2446 + z1 + z3,
        ];
        std::array::from_fn(|i| {
            if i < 4 {
                even[i] + odd[i]
            } else {
                even[7 - i] - odd[7 - i]
            }
        })
    }
    let round = |v: i64, n: u32| (v + (1 << (n - 1))) >> n;
    let mut half = [0i64; 64];
    for x in 0..8 {
        let v = one(std::array::from_fn(|y| i64::from(c[8 * y + x])));
        for (y, v) in v.into_iter().enumerate() {
            half[8 * y + x] = round(v, 13 - PASS1);
        }
    }
    for y in 0..8 {
        let v = one(std::array::from_fn(|x| half[8 * y + x]));
        for (o, v) in out[y * stride..][..8].iter_mut().zip(v) {
            // `range_limit`: the low 14 bits, with their sign, around the middle value.
            let v = round(v, 13 + PASS1 + 3) as i32 & 0x3fff;
            *o = ((v ^ 0x2000) - 0x2000 + 2048).clamp(0, 4095);
        }
    }
}

/// A lossy stream of 8 bits through [`crate::jpeg`]. Its colours stay as they are: the stream is
/// given to the decoder as one whose colours need no turning.
fn decode_eight_bits(data: &[u8], header: Header) -> Decoded<(Header, Vec<u16>)> {
    struct Messages(bool);
    impl Streams for Messages {
        fn out(&mut self, _: &str) {}
        fn err(&mut self, text: &str) {
            self.0 |= text.starts_with("Premature end of JPEG file");
        }
    }
    if header.samples != 1 && header.samples != 3 {
        return Err(Problem::NotYet);
    }
    // An Adobe marker that says "no transform", and none of the markers that say otherwise.
    let mut plain = b"\xff\xd8\xff\xee\0\x0eAdobe\0\x64\0\0\0\0\0".to_vec();
    let mut r = Reader::new(data)?;
    loop {
        let from = r.at;
        let m = r.marker()?;
        if m == 0xda {
            plain.extend_from_slice(&data[from..]);
            break;
        }
        if m != 0x01 && !(0xd0..=0xd7).contains(&m) {
            r.segment()?;
        }
        if m != 0xe0 && m != 0xee {
            plain.extend_from_slice(&data[from..r.at]);
        }
    }
    let mut messages = Messages(false);
    let mut out = Vec::with_capacity(header.width * header.height * header.samples);
    let options = crate::jpeg::Options {
        release: Default::default(),
        color_space: None,
        upstream_defects: UpstreamDefects::Reproduce,
        max_alloc: None,
    };
    let one = header.samples == 1;
    let done = crate::jpeg::decode_rgb(
        &plain,
        &mut messages,
        options,
        &mut Notices::new(UpstreamDefects::Reproduce),
        &mut |row| {
            if one {
                out.extend(row.as_chunks::<3>().0.iter().map(|p| u16::from(p[0])));
            } else {
                out.extend(row.iter().map(|v| u16::from(*v)));
            }
        },
    );
    if done.is_err() || messages.0 {
        return Err(Problem::Broken);
    }
    Ok((header, out))
}
