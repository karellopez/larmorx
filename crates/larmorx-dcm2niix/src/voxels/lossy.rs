// SPDX-License-Identifier: Apache-2.0 AND MIT
//! Lossy JPEG (baseline, 8 bits), a port of NanoJPEG 1.3.5, the decoder inside dcm2niix
//! (`ujpeg.cpp`), with its own inverse cosine transform and its bicubic filter for the colours'
//! missing pixels, so that the same bytes come out.
//!
//! NanoJPEG is Copyright (c) 2009-2016 Martin J. Fiedler, under the MIT licence (`NOTICE`).

/// Why a picture was not decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    NoJpeg,
    Unsupported,
    TooLarge,
    Internal,
    Syntax,
}

const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// Most bytes of a picture (the original's sizes are 32-bit whole numbers).
const MOST: usize = i32::MAX as usize;

#[derive(Clone, Default)]
struct Component {
    id: u8,
    /// Its sampling, horizontal and vertical.
    samples: [usize; 2],
    width: usize,
    height: usize,
    stride: usize,
    quantisation: usize,
    ac: usize,
    dc: usize,
    predicted: i32,
    pixels: Vec<u8>,
}

/// A decoded picture: its colours in triplets.
pub(crate) struct Picture {
    pub width: usize,
    pub height: usize,
    pub components: usize,
    pub values: Vec<u8>,
}

struct Decoder<'a> {
    data: &'a [u8],
    at: usize,
    /// Bytes left before the end (an end mark in the scan sets it to 0).
    size: usize,
    length: usize,
    width: usize,
    height: usize,
    blocks: [usize; 2],
    components: Vec<Component>,
    quantisation: [[u8; 64]; 4],
    codes: [Codes; 4],
    held: i32,
    count: i32,
    restart: i32,
    /// The first error in the scan's bits.
    damaged: bool,
    /// Whether an Adobe mark says the colours were not turned into luminance and chrominance.
    adobe_rgb: bool,
}

type Done<T = ()> = Result<T, Refused>;

/// Bits of a code looked up at once.
const FIRST: usize = 9;

/// The codes of a Huffman table. (The original keeps the answer for each 16 bits; the same answers.)
#[derive(Default)]
struct Codes {
    /// For each start of nine bits: the code's length and value; a length of 0: longer, or none.
    fast: Vec<(u8, u8)>,
    /// The longer codes of one length: the 16 bits they begin and end at, the length, the values.
    longer: Vec<(usize, usize, u8, Vec<u8>)>,
}

impl Codes {
    /// The length and value of the code the 16 bits `next` begin with; a length of 0: none.
    #[inline(always)]
    fn find(&self, next: usize) -> (u8, u8) {
        match self.fast.get(next >> (16 - FIRST)) {
            Some(&found) if found.0 > 0 => found,
            _ => {
                let group = self.longer.iter().find(|g| (g.0..g.1).contains(&next));
                group.map_or((0, 0), |(from, _, length, values)| {
                    (*length, values[(next - from) >> (16 - length)])
                })
            }
        }
    }
}

/// Decodes the picture at the start of `data`. With `colours_told`, a picture that says it holds
/// red, green and blue (its components' names, or Adobe's mark) is not taken for luminance and
/// chrominance, as libjpeg decides; the second answer: whether it says so.
pub(crate) fn decode(data: &[u8], colours_told: bool) -> Done<(Picture, bool)> {
    let mut d = Decoder {
        data,
        at: 0,
        size: data.len() & MOST,
        length: 0,
        width: 0,
        height: 0,
        blocks: [0; 2],
        components: Vec::new(),
        quantisation: [[0; 64]; 4],
        codes: Default::default(),
        held: 0,
        count: 0,
        restart: 0,
        damaged: false,
        adobe_rgb: false,
    };
    if d.size < 2 || data[..2] != [0xFF, 0xD8] {
        return Err(Refused::NoJpeg);
    }
    d.skip(2)?;
    loop {
        if d.size < 2 || d.byte(0) != 0xFF {
            return Err(Refused::Syntax);
        }
        let marker = d.byte(1);
        d.skip(2)?;
        match marker {
            0xC0 => d.frame()?,
            0xC4 => d.huffman()?,
            0xDB => d.quantisation()?,
            0xDD => d.restarts()?,
            0xDA => {
                d.scan()?;
                break;
            }
            0xFE | 0xE0..=0xEF => {
                d.segment()?;
                if marker == 0xEE && d.length >= 12 {
                    let mark = &d.data[d.at..d.at + 12];
                    d.adobe_rgb = &mark[..5] == b"Adobe" && mark[11] == 0;
                }
                d.skip(d.length)?;
            }
            _ => return Err(Refused::Unsupported),
        }
    }
    let ids: Vec<u8> = d.components.iter().map(|c| c.id).collect();
    let rgb = d.components.len() == 3 && (d.adobe_rgb || ids == *b"RGB");
    d.convert(rgb && colours_told).map(|p| (p, rgb))
}

fn clip(x: i32) -> u8 {
    x.clamp(0, 255) as u8
}

const W1: i32 = 2841;
const W2: i32 = 2676;
const W3: i32 = 2408;
const W5: i32 = 1609;
const W6: i32 = 1108;
const W7: i32 = 565;

/// `a * b` in the original's 32 bits.
fn m(a: i32, b: i32) -> i32 {
    a.wrapping_mul(b)
}

/// The butterfly both directions share: eight sums from the inputs scaled by `round` and `down`.
fn butterfly(x: [i32; 8], round: i32, down: u32) -> [i32; 8] {
    let [
        mut x0,
        mut x1,
        mut x2,
        mut x3,
        mut x4,
        mut x5,
        mut x6,
        mut x7,
    ] = x;
    let add = |a: i32, b: i32| a.wrapping_add(b);
    let sub = |a: i32, b: i32| a.wrapping_sub(b);
    let mut x8 = add(m(W7, add(x4, x5)), round);
    x4 = add(x8, m(W1 - W7, x4)) >> down;
    x5 = sub(x8, m(W1 + W7, x5)) >> down;
    x8 = add(m(W3, add(x6, x7)), round);
    x6 = sub(x8, m(W3 - W5, x6)) >> down;
    x7 = sub(x8, m(W3 + W5, x7)) >> down;
    x8 = add(x0, x1);
    x0 = sub(x0, x1);
    x1 = add(m(W6, add(x3, x2)), round);
    x2 = sub(x1, m(W2 + W6, x2)) >> down;
    x3 = add(x1, m(W2 - W6, x3)) >> down;
    x1 = add(x4, x6);
    x4 = sub(x4, x6);
    x6 = add(x5, x7);
    x5 = sub(x5, x7);
    x7 = add(x8, x3);
    x8 = sub(x8, x3);
    x3 = add(x0, x2);
    x0 = sub(x0, x2);
    x2 = add(m(181, add(x4, x5)), 128) >> 8;
    x4 = add(m(181, sub(x4, x5)), 128) >> 8;
    [
        add(x7, x1),
        add(x3, x2),
        add(x0, x4),
        add(x8, x6),
        sub(x8, x6),
        sub(x0, x4),
        sub(x3, x2),
        sub(x7, x1),
    ]
}

fn row_transform(b: &mut [i32]) {
    let x = [
        (b[0] << 11).wrapping_add(128),
        b[4] << 11,
        b[6],
        b[2],
        b[1],
        b[7],
        b[5],
        b[3],
    ];
    if x[1..].iter().all(|&v| v == 0) {
        let v = b[0] << 3;
        b[..8].fill(v);
        return;
    }
    for (out, v) in b.iter_mut().zip(butterfly(x, 0, 0)) {
        *out = v >> 8;
    }
}

fn column_transform(b: &[i32; 64], column: usize, out: &mut [u8], stride: usize) {
    let v: [i32; 8] = std::array::from_fn(|i| b[i * 8 + column]);
    let x = [
        (v[0] << 8).wrapping_add(8192),
        v[4] << 8,
        v[6],
        v[2],
        v[1],
        v[7],
        v[5],
        v[3],
    ];
    if x[1..].iter().all(|&v| v == 0) {
        let value = clip((v[0].wrapping_add(32) >> 6) + 128);
        for y in 0..8 {
            out[y * stride + column] = value;
        }
        return;
    }
    for (y, v) in butterfly(x, 4, 3).into_iter().enumerate() {
        out[y * stride + column] = clip((v >> 14) + 128);
    }
}

/// A sum of the colours' filter, `(x + 64) >> 7`.
fn filtered(x: i32) -> u8 {
    clip((x + 64) >> 7)
}

/// The filter's first three values at an edge, from the edge's own three.
fn edge(a: i32, b: i32, c: i32) -> [u8; 3] {
    [
        filtered(139 * a - 11 * b),
        filtered(104 * a + 27 * b - 3 * c),
        filtered(28 * a + 109 * b - 9 * c),
    ]
}

/// The two values between the second and the third of four.
fn between(a: i32, b: i32, c: i32, d: i32) -> [u8; 2] {
    [
        filtered(-9 * a + 111 * b + 29 * c - 3 * d),
        filtered(-3 * a + 29 * b + 111 * c - 9 * d),
    ]
}

impl Component {
    fn wider(&mut self) -> Done {
        let w = self.width;
        if w < 3 || 2 * w * self.height > MOST {
            return Err(Refused::TooLarge);
        }
        let mut out = vec![0; 2 * w * self.height];
        for (line, to) in self
            .pixels
            .chunks(self.stride)
            .zip(out.chunks_exact_mut(2 * w))
        {
            let at = |i: usize| i32::from(line[i]);
            to[..3].copy_from_slice(&edge(at(0), at(1), at(2)));
            for x in 0..w - 3 {
                let pair = between(at(x), at(x + 1), at(x + 2), at(x + 3));
                to[2 * x + 3..2 * x + 5].copy_from_slice(&pair);
            }
            // The original steps a whole stride before it reads the last three: where the
            // blocks reach past the picture, those are the blocks' own last pixels.
            let end = self.stride;
            let [a, b, c] = edge(at(end - 1), at(end - 2), at(end - 3));
            to[2 * w - 3..].copy_from_slice(&[c, b, a]);
        }
        self.width = 2 * w;
        self.stride = self.width;
        self.pixels = out;
        Ok(())
    }

    fn taller(&mut self) -> Done {
        let (w, h, s) = (self.width, self.height, self.stride);
        if h < 3 || 2 * w * h > MOST {
            return Err(Refused::TooLarge);
        }
        let mut out = vec![0; 2 * w * h];
        let row = |y: usize| &self.pixels[y * s..y * s + w];
        let of = |lines: [&[u8]; 3], x: usize| lines.map(|l| i32::from(l[x]));
        let mut put = |y: usize, x: usize, v: u8| out[y * w + x] = v;
        let ends = [
            [row(0), row(1), row(2)],
            [row(h - 1), row(h - 2), row(h - 3)],
        ];
        for x in 0..w {
            for (lines, top) in ends.into_iter().zip([true, false]) {
                let [a, b, c] = of(lines, x);
                for (y, v) in edge(a, b, c).into_iter().enumerate() {
                    put(if top { y } else { 2 * h - 1 - y }, x, v);
                }
            }
        }
        for y in 0..h - 3 {
            let (lines, last) = ([row(y), row(y + 1), row(y + 2)], row(y + 3));
            for (x, d) in last.iter().enumerate() {
                let [a, b, c] = of(lines, x);
                let [first, second] = between(a, b, c, i32::from(*d));
                put(2 * y + 3, x, first);
                put(2 * y + 4, x, second);
            }
        }
        self.height = 2 * h;
        self.stride = w;
        self.pixels = out;
        Ok(())
    }
}

impl Decoder<'_> {
    fn byte(&self, i: usize) -> u8 {
        self.data.get(self.at + i).copied().unwrap_or(0)
    }

    fn word(&self, i: usize) -> usize {
        usize::from(self.byte(i)) << 8 | usize::from(self.byte(i + 1))
    }

    fn skip(&mut self, n: usize) -> Done {
        self.at += n;
        self.length = self.length.saturating_sub(n);
        self.size = self.size.checked_sub(n).ok_or(Refused::Syntax)?;
        Ok(())
    }

    /// A segment's length; its two bytes are passed over.
    fn segment(&mut self) -> Done {
        if self.size < 2 {
            return Err(Refused::Syntax);
        }
        self.length = self.word(0);
        if self.length > self.size || self.length < 2 {
            return Err(Refused::Syntax);
        }
        self.skip(2)
    }

    fn frame(&mut self) -> Done {
        self.segment()?;
        if self.length < 9 {
            return Err(Refused::Syntax);
        }
        if self.byte(0) != 8 {
            return Err(Refused::Unsupported);
        }
        (self.height, self.width) = (self.word(1), self.word(3));
        if self.width == 0 || self.height == 0 {
            return Err(Refused::Syntax);
        }
        let n = usize::from(self.byte(5));
        self.skip(6)?;
        if n != 1 && n != 3 {
            return Err(Refused::Unsupported);
        }
        if self.length < n * 3 {
            return Err(Refused::Syntax);
        }
        let mut components = vec![Component::default(); n];
        for c in &mut components {
            c.id = self.byte(0);
            c.samples = [self.byte(1) >> 4, self.byte(1) & 15].map(usize::from);
            for s in c.samples {
                if s == 0 {
                    return Err(Refused::Syntax);
                }
                if !s.is_power_of_two() {
                    return Err(Refused::Unsupported);
                }
            }
            c.quantisation = usize::from(self.byte(2));
            if c.quantisation & 0xFC != 0 {
                return Err(Refused::Syntax);
            }
            self.skip(3)?;
        }
        if n == 1 {
            components[0].samples = [1, 1];
        }
        let most = [0, 1].map(|i| components.iter().map(|c| c.samples[i]).max().unwrap_or(1));
        let size = [self.width, self.height];
        self.blocks = [0, 1].map(|i| size[i].div_ceil(most[i] * 8));
        for c in &mut components {
            c.width = (self.width * c.samples[0]).div_ceil(most[0]);
            c.height = (self.height * c.samples[1]).div_ceil(most[1]);
            c.stride = self.blocks[0] * c.samples[0] * 8;
            if (c.width < 3 && c.samples[0] != most[0]) || (c.height < 3 && c.samples[1] != most[1])
            {
                return Err(Refused::Unsupported);
            }
            let bytes = c.stride * self.blocks[1] * c.samples[1] * 8;
            if bytes > MOST {
                return Err(Refused::TooLarge);
            }
            c.pixels = vec![0; bytes];
        }
        if self.width * self.height * n > MOST {
            return Err(Refused::TooLarge);
        }
        self.components = components;
        self.skip(self.length)
    }

    fn huffman(&mut self) -> Done {
        self.segment()?;
        while self.length >= 17 {
            let id = usize::from(self.byte(0));
            if id & 0xEC != 0 {
                return Err(Refused::Syntax);
            }
            if id & 2 != 0 {
                return Err(Refused::Unsupported);
            }
            let counts: [usize; 16] = std::array::from_fn(|i| usize::from(self.byte(i + 1)));
            self.skip(17)?;
            let mut codes = Codes::default();
            let mut from = 0;
            for (length, &count) in (1u8..).zip(&counts) {
                if self.length < count {
                    return Err(Refused::Syntax);
                }
                let to = from + (count << (16 - length));
                if to > 65536 {
                    return Err(Refused::Syntax);
                }
                let values: Vec<u8> = (0..count).map(|k| self.byte(k)).collect();
                self.skip(count)?;
                if usize::from(length) <= FIRST {
                    let each = 1 << (FIRST - usize::from(length));
                    for v in values {
                        codes.fast.resize(codes.fast.len() + each, (length, v));
                    }
                } else if count > 0 {
                    codes.longer.push((from, to, length, values));
                }
                from = to;
            }
            self.codes[(id | (id >> 3)) & 3] = codes;
        }
        if self.length != 0 {
            return Err(Refused::Syntax);
        }
        Ok(())
    }

    fn quantisation(&mut self) -> Done {
        self.segment()?;
        while self.length >= 65 {
            let id = usize::from(self.byte(0));
            if id & 0xFC != 0 {
                return Err(Refused::Syntax);
            }
            self.quantisation[id] = std::array::from_fn(|i| self.byte(i + 1));
            self.skip(65)?;
        }
        if self.length != 0 {
            return Err(Refused::Syntax);
        }
        Ok(())
    }

    fn restarts(&mut self) -> Done {
        self.segment()?;
        if self.length < 2 {
            return Err(Refused::Syntax);
        }
        self.restart = self.word(0) as i32;
        self.skip(self.length)
    }

    fn next(&mut self) -> u8 {
        let b = self.byte(0);
        self.at += 1;
        self.size -= 1;
        b
    }

    fn show(&mut self, bits: i32) -> i32 {
        while self.count < bits {
            if self.size == 0 {
                self.held = self.held << 8 | 0xFF;
                self.count += 8;
                continue;
            }
            let b = self.next();
            self.count += 8;
            self.held = self.held << 8 | i32::from(b);
            if b == 0xFF {
                if self.size == 0 {
                    self.damaged = true;
                    continue;
                }
                match self.next() {
                    0 | 0xFF => {}
                    0xD9 => self.size = 0,
                    mark @ 0xD0..=0xD7 => {
                        self.held = self.held << 8 | i32::from(mark);
                        self.count += 8;
                    }
                    _ => self.damaged = true,
                }
            }
        }
        (self.held >> (self.count - bits)) & ((1 << bits) - 1)
    }

    fn take(&mut self, bits: i32) -> i32 {
        let v = self.show(bits);
        self.count -= bits;
        v
    }

    /// A number and its code.
    fn number(&mut self, table: usize) -> (i32, u8) {
        let next = self.show(16) as usize;
        let (length, code) = self.codes[table].find(next);
        if length == 0 {
            self.damaged = true;
            return (0, 0);
        }
        self.count -= i32::from(length);
        let bits = i32::from(code & 15);
        if bits == 0 {
            return (0, code);
        }
        let mut v = self.take(bits);
        if v < 1 << (bits - 1) {
            v += (-1 << bits) + 1;
        }
        (v, code)
    }

    fn block(&mut self, c: usize, at: usize) -> Done {
        let Component {
            dc,
            ac,
            quantisation,
            stride,
            ..
        } = self.components[c];
        let scale = self.quantisation[quantisation].map(i32::from);
        let mut block = [0i32; 64];
        let (difference, _) = self.number(dc);
        let predicted = &mut self.components[c].predicted;
        *predicted = predicted.wrapping_add(difference);
        block[0] = m(*predicted, scale[0]);
        let mut i = 0;
        loop {
            let (v, code) = self.number(ac);
            if code == 0 {
                break;
            }
            if code & 15 == 0 && code != 0xF0 {
                return Err(Refused::Syntax);
            }
            i += usize::from(code >> 4) + 1;
            if i > 63 {
                return Err(Refused::Syntax);
            }
            block[usize::from(ZIGZAG[i])] = m(v, scale[i]);
            if i == 63 {
                break;
            }
        }
        for row in block.as_chunks_mut::<8>().0.iter_mut() {
            row_transform(row);
        }
        let out = &mut self.components[c].pixels[at..];
        for column in 0..8 {
            column_transform(&block, column, out, stride);
        }
        if self.damaged {
            return Err(Refused::Syntax);
        }
        Ok(())
    }

    fn scan(&mut self) -> Done {
        self.segment()?;
        let n = self.components.len();
        if self.length < 4 + 2 * n {
            return Err(Refused::Syntax);
        }
        if usize::from(self.byte(0)) != n || n == 0 {
            return Err(Refused::Unsupported);
        }
        self.skip(1)?;
        for c in 0..n {
            let tables = self.byte(1);
            if self.byte(0) != self.components[c].id || tables & 0xEE != 0 {
                return Err(Refused::Syntax);
            }
            self.components[c].dc = usize::from(tables >> 4);
            self.components[c].ac = usize::from(tables & 1 | 2);
            self.skip(2)?;
        }
        if self.byte(0) != 0 || self.byte(1) != 63 || self.byte(2) != 0 {
            return Err(Refused::Unsupported);
        }
        self.skip(self.length)?;
        let (mut left, mut next) = (self.restart, 0);
        let all = self.blocks[0] * self.blocks[1];
        for i in 0..all {
            let (x, y) = (i % self.blocks[0], i / self.blocks[0]);
            for c in 0..n {
                let Component {
                    samples: [across, down],
                    stride,
                    ..
                } = self.components[c];
                for v in 0..down {
                    for h in 0..across {
                        self.block(c, ((y * down + v) * stride + x * across + h) * 8)?;
                    }
                }
            }
            left -= 1;
            if self.restart != 0 && left == 0 && i + 1 < all {
                self.count &= 0xF8;
                let mark = self.take(16);
                if mark & 0xFFF8 != 0xFFD0 || mark & 7 != next {
                    return Err(Refused::Syntax);
                }
                next = (next + 1) & 7;
                left = self.restart;
                for c in &mut self.components {
                    c.predicted = 0;
                }
            }
        }
        Ok(())
    }

    /// Fills the colours' missing pixels and makes red, green and blue of them.
    fn convert(mut self, rgb: bool) -> Done<Picture> {
        for c in &mut self.components {
            while c.width < self.width || c.height < self.height {
                if c.width < self.width {
                    c.wider()?;
                }
                if c.height < self.height {
                    c.taller()?;
                }
            }
            if c.width < self.width || c.height < self.height {
                return Err(Refused::Internal);
            }
        }
        let n = self.components.len();
        let mut values = vec![0; self.width * self.height * n];
        let line = |c: usize, y: usize| {
            let c = &self.components[c];
            &c.pixels[y * c.stride..y * c.stride + self.width]
        };
        for (y, out) in values.chunks_exact_mut(self.width * n).enumerate() {
            if n == 1 {
                out.copy_from_slice(line(0, y));
                continue;
            }
            let (a, b, c) = (line(0, y), line(1, y), line(2, y));
            for (x, out) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                if rgb {
                    out.copy_from_slice(&[a[x], b[x], c[x]]);
                    continue;
                }
                let luminance = i32::from(a[x]) << 8;
                let (cb, cr) = (i32::from(b[x]) - 128, i32::from(c[x]) - 128);
                out[0] = clip((luminance + 359 * cr + 128) >> 8);
                out[1] = clip((luminance - 88 * cb - 183 * cr + 128) >> 8);
                out[2] = clip((luminance + 454 * cb + 128) >> 8);
            }
        }
        Ok(Picture {
            width: self.width,
            height: self.height,
            components: n,
            values,
        })
    }
}
