// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! JPEG-LS (ISO/IEC 14495-1), lossless and nearly so: a port of the decoder of CharLS as dcm2niix
//! v1.0.20241211 carries it (`console/charls/`; Copyright (c) 2007-2010, Jan de Vaan), made for
//! larmorx's dcm2niix and used for DICOM as GDCM reads it too ([`crate::itk_image`]; GDCM 3.0 carries
//! CharLS 2, which reads the same pictures alike).
//!
//! Each sample is predicted from the ones before it, and its error read as a Golomb code whose length
//! follows from the errors of the same surroundings; where the surroundings are even, a run of the
//! same value is read.

/// A decoded picture: its samples pixel by pixel, two bytes each (the lowest first) above eight bits.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub components: usize,
    pub bits: u32,
    pub values: Vec<u8>,
    /// The file holds each colour by itself: `values` too, one plane after the other.
    pub planes: bool,
}

/// What went wrong: before the picture's data, or in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    Header,
    Image,
}

type Result<T> = std::result::Result<T, Failed>;

/// How long the runs are that one bit stands for.
const RUNS: [u32; 32] = [
    0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 9, 10, 11, 12, 13,
    14, 15,
];
const RESET: i32 = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Interleave {
    #[default]
    None,
    Line,
    Sample,
}

/// What the picture's segments tell.
#[derive(Clone, Copy, Debug, Default)]
struct Told {
    bits: i32,
    height: usize,
    width: usize,
    components: usize,
    /// The largest sample, three thresholds and the reset value (0: as the standard has them).
    preset: [i32; 5],
    /// HP's colour transform (1 to 3).
    transform: u8,
    near: i32,
    interleave: Interleave,
}

struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    fn byte(&mut self) -> Result<u8> {
        let b = self.data.get(self.at).copied().ok_or(Failed::Header)?;
        self.at += 1;
        Ok(b)
    }

    fn word(&mut self) -> Result<i32> {
        Ok(i32::from(self.byte()?) * 256 + i32::from(self.byte()?))
    }

    fn marker(&mut self) -> Result<u8> {
        if self.byte()? != 0xff {
            return Err(Failed::Header);
        }
        loop {
            let b = self.byte()?;
            if b != 0xff {
                return Ok(b);
            }
        }
    }

    /// The segments before the first scan.
    fn segments(&mut self) -> Result<Told> {
        let mut told = Told::default();
        if self.marker()? != 0xd8 {
            return Err(Failed::Header);
        }
        loop {
            let marker = self.marker()?;
            if marker == 0xda {
                return Ok(told);
            }
            let begins = self.at;
            let length = self.word()?;
            match marker {
                0xf7 => {
                    told.bits = self.byte()?.into();
                    told.height = self.word()? as usize;
                    told.width = self.word()? as usize;
                    told.components = self.byte()?.into();
                }
                0xf8 => {
                    if self.byte()? != 1 {
                        return Err(Failed::Header); // (tables, and pictures beyond 65,535 pixels)
                    }
                    for value in &mut told.preset {
                        *value = self.word()?;
                    }
                }
                0xe8 => {
                    let mut name = [0; 4];
                    for b in &mut name {
                        *b = self.byte()?;
                    }
                    if name == *b"mrfx" {
                        told.transform = self.byte()?;
                        if told.transform > 3 {
                            return Err(Failed::Header);
                        }
                    }
                }
                0xfe | 0xe0 | 0xe7 => {}
                _ => return Err(Failed::Header),
            }
            let ends = begins + length as usize;
            if ends < self.at {
                return Err(Failed::Header);
            }
            if ends > self.data.len() {
                return Err(Failed::Header);
            }
            self.at = ends;
        }
    }

    fn scan(&mut self, told: &mut Told, first: bool) -> Result<()> {
        if !first && (self.byte()? != 0xff || self.byte()? != 0xda) {
            return Err(Failed::Header);
        }
        self.word()?;
        let components = usize::from(self.byte()?);
        if components != 1 && components != told.components {
            return Err(Failed::Header);
        }
        for _ in 0..components * 2 {
            self.byte()?;
        }
        told.near = self.byte()?.into();
        told.interleave = match self.byte()? {
            0 => Interleave::None,
            1 => Interleave::Line,
            2 => Interleave::Sample,
            _ => return Err(Failed::Header),
        };
        if self.byte()? != 0 {
            return Err(Failed::Header);
        }
        Ok(())
    }
}

/// The bits of a scan, without those stuffed in after a byte of ones.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    cache: u64,
    valid: i32,
}

impl Bits<'_> {
    fn fill(&mut self) -> Result<()> {
        while self.valid < 56 {
            let next = self.data.get(self.at).copied();
            let ends = match (next, self.data.get(self.at + 1)) {
                (None, _) => true,
                (Some(0xff), after) => after.is_none_or(|b| b & 0x80 != 0),
                _ => false,
            };
            let Some(b) = next.filter(|_| !ends) else {
                return if self.valid <= 0 {
                    Err(Failed::Image)
                } else {
                    Ok(())
                };
            };
            // (Bits taken beyond the last ones leave fewer than none.)
            let bits = u64::from(b).checked_shl((56 - self.valid) as u32);
            self.cache |= bits.unwrap_or(0);
            self.at += 1;
            self.valid += if b == 0xff { 7 } else { 8 };
        }
        Ok(())
    }

    fn skip(&mut self, n: i32) {
        self.valid -= n;
        self.cache = self.cache.checked_shl(n as u32).unwrap_or(0);
    }

    fn need(&mut self, n: i32) -> Result<()> {
        if self.valid < n { self.fill() } else { Ok(()) }
    }

    fn value(&mut self, n: i32) -> Result<i32> {
        self.need(n)?;
        if self.valid < n {
            return Err(Failed::Image);
        }
        let v = (self.cache >> (64 - n)) as i32;
        self.skip(n);
        Ok(v)
    }

    fn bit(&mut self) -> Result<bool> {
        self.need(1)?;
        let set = self.cache >> 63 != 0;
        self.skip(1);
        Ok(set)
    }

    /// Zeros before the next one, which is taken too.
    fn zeros(&mut self) -> Result<i32> {
        self.need(16)?;
        let n = self.cache.leading_zeros() as i32;
        if n < 16 {
            self.skip(n + 1);
            return Ok(n);
        }
        self.skip(15);
        let mut n = 15;
        while !self.bit()? {
            n += 1;
        }
        Ok(n)
    }

    /// The scan's end; where the next one begins.
    fn end(mut self) -> Result<usize> {
        let one = |s: &Self| s.data.get(s.at) == Some(&0xff);
        if !one(&self) {
            self.bit()?;
            if !one(&self) {
                return Err(Failed::Image);
            }
        }
        if self.cache != 0 {
            return Err(Failed::Image);
        }
        loop {
            let last = if self.at > 0 && self.data[self.at - 1] == 0xff {
                7
            } else {
                8
            };
            if self.valid < last {
                return Ok(self.at);
            }
            self.valid -= last;
            self.at -= 1;
        }
    }
}

/// What the errors before in the same surroundings were like.
#[derive(Clone, Copy)]
struct Context {
    a: i32,
    b: i32,
    c: i32,
    n: i32,
}

impl Context {
    fn golomb(&self) -> i32 {
        let mut k = 0;
        while k < 32 && i64::from(self.n) << k < i64::from(self.a) {
            k += 1;
        }
        k
    }

    fn update(&mut self, error: i32, near: i32, reset: i32) {
        self.a += error.abs();
        self.b += error * (2 * near + 1);
        if self.n == reset {
            self.a >>= 1;
            self.b >>= 1;
            self.n >>= 1;
        }
        self.n += 1;
        if self.b + self.n <= 0 {
            self.b = (self.b + self.n).max(1 - self.n);
            self.c = (self.c - 1).max(-128);
        } else if self.b > 0 {
            self.b = (self.b - self.n).min(0);
            self.c = (self.c + 1).min(127);
        }
    }
}

/// ... of the samples that end a run.
#[derive(Clone, Copy)]
struct Ending {
    a: i32,
    kind: i32,
    n: u8,
    negative: u8,
    reset: u8,
}

impl Ending {
    fn golomb(&self) -> i32 {
        let sum = i64::from(self.a) + i64::from(self.n >> 1) * i64::from(self.kind);
        let mut k = 0;
        while k < 32 && i64::from(self.n) << k < sum {
            k += 1;
        }
        k
    }

    fn error(&self, mapped: i32, k: i32) -> i32 {
        let odd = mapped & 1 != 0;
        let size = (mapped + i32::from(odd)) / 2;
        let most = 2 * i32::from(self.negative) >= i32::from(self.n);
        if (k != 0 || most) == odd { -size } else { size }
    }

    fn update(&mut self, error: i32, mapped: i32) {
        if error < 0 {
            self.negative = self.negative.wrapping_add(1);
        }
        self.a += (mapped + 1 - self.kind) >> 1;
        if self.n == self.reset {
            self.a >>= 1;
            self.n >>= 1;
            self.negative >>= 1;
        }
        self.n = self.n.wrapping_add(1);
    }
}

/// How samples of a scan are coded.
struct Coding {
    most: i32,
    range: i32,
    near: i32,
    /// Bits of an error, and the longest code.
    bits: i32,
    limit: i32,
    reset: i32,
    thresholds: [i32; 3],
    /// Every sample of the range is one of so many bits: they wrap round.
    whole: bool,
}

fn log2(n: i32) -> i32 {
    let mut x = 0;
    while n > 1 << x {
        x += 1;
    }
    x
}

impl Coding {
    fn new(told: &Told) -> Coding {
        let full = (1 << told.bits) - 1;
        let (near, preset) = (told.near, told.preset);
        let usual = preset[4] == 0 || preset[4] == RESET;
        let range = (full + 2 * near) / (2 * near + 1) + 1;
        // (The largest sample counts only beside a reset value of its own.)
        let most = if usual || preset[0] == 0 {
            full
        } else {
            preset[0]
        };
        let bits = log2(full);
        let factor = (most.min(4095) + 128) / 256;
        let clamp = |v: i32, least: i32| if v > most || v < least { least } else { v };
        let one = clamp(factor + 2 + 3 * near, near + 1);
        let two = clamp(factor * 4 + 3 + 5 * near, one);
        let three = clamp(factor * 17 + 4 + 7 * near, two);
        let mut thresholds = [one, two, three];
        for (its, told) in thresholds.iter_mut().zip(&preset[1..4]) {
            if *told != 0 {
                *its = *told;
            }
        }
        Coding {
            most,
            range,
            near,
            bits: log2(range),
            limit: 2 * (bits + bits.max(8)),
            reset: if preset[4] == 0 { RESET } else { preset[4] },
            thresholds,
            whole: near == 0 && usual && [8, 12, 16].contains(&told.bits),
        }
    }

    /// One of nine kinds of step between two samples.
    fn step(&self, d: i32) -> i32 {
        let [one, two, three] = self.thresholds;
        // (In this order, which counts where a file's thresholds are below its error.)
        match d {
            _ if d <= -three => -4,
            _ if d <= -two => -3,
            _ if d <= -one => -2,
            _ if d < -self.near => -1,
            _ if d <= self.near => 0,
            _ if d < one => 1,
            _ if d < two => 2,
            _ if d < three => 3,
            _ => 4,
        }
    }

    fn within(&self, v: i32) -> i32 {
        if v & self.most == v {
            v
        } else {
            !(v >> 31) & self.most
        }
    }

    fn sample(&self, predicted: i32, error: i32) -> i32 {
        if self.whole {
            return predicted.wrapping_add(error) & self.most;
        }
        let part = 2 * self.near + 1;
        let mut v = predicted + error * part;
        if v < -self.near {
            v += self.range * part;
        } else if v > self.most + self.near {
            v -= self.range * part;
        }
        self.within(v)
    }
}

/// The sample expected after `a` (before it), `b` (above) and `c` (above `a`).
fn predicted(a: i32, b: i32, c: i32) -> i32 {
    if c >= a.max(b) {
        a.min(b)
    } else if c <= a.min(b) {
        a.max(b)
    } else {
        a + b - c
    }
}

struct Decoder<'a> {
    bits: Bits<'a>,
    coding: Coding,
    contexts: Vec<Context>,
    endings: [Ending; 2],
    run: usize,
}

impl<'a> Decoder<'a> {
    fn new(data: &'a [u8], at: usize, told: &Told) -> Result<Decoder<'a>> {
        let coding = Coding::new(told);
        let a = ((coding.range + 32) / 64).max(2);
        let ending = |kind| Ending {
            a,
            kind,
            n: 1,
            negative: 0,
            reset: coding.reset as u8,
        };
        let mut bits = Bits {
            data,
            at,
            cache: 0,
            valid: 0,
        };
        bits.fill()?;
        Ok(Decoder {
            bits,
            endings: [ending(0), ending(1)],
            contexts: vec![
                Context {
                    a,
                    b: 0,
                    c: 0,
                    n: 1
                };
                365
            ],
            coding,
            run: 0,
        })
    }

    fn mapped(&mut self, k: i32, limit: i32) -> Result<i32> {
        let high = self.bits.zeros()?;
        let bits = self.coding.bits;
        if high >= limit - (bits + 1) {
            return Ok(self.bits.value(bits)? + 1);
        }
        if k == 0 {
            return Ok(high);
        }
        if k > 24 {
            return Err(Failed::Image);
        }
        Ok((high << k).wrapping_add(self.bits.value(k)?))
    }

    fn regular(&mut self, surroundings: i32, predicted: i32) -> Result<i32> {
        let sign = surroundings >> 31;
        let signed = |v: i32| (sign ^ v) - sign;
        let context = &mut self.contexts[signed(surroundings) as usize];
        let (k, kept) = (context.golomb(), *context);
        let expected = self.coding.within(predicted + signed(kept.c));
        self.bits.need(8)?;
        let first = (self.bits.cache >> 56) as u8;
        let length = first.leading_zeros() as i32 + k + 1;
        let mapped = if length <= 8 {
            self.bits.skip(length);
            let low = i32::from(first) >> (8 - length) & ((1 << k) - 1);
            (first.leading_zeros() as i32) << k | low
        } else {
            self.mapped(k, self.coding.limit)?
        };
        let mut error = -(mapped & 1) ^ (mapped >> 1);
        if error.abs() > 65535 {
            return Err(Failed::Image);
        }
        if k == 0 && self.coding.near == 0 {
            error ^= (2 * kept.b + kept.n - 1) >> 31;
        }
        let context = &mut self.contexts[signed(surroundings) as usize];
        context.update(error, self.coding.near, self.coding.reset);
        Ok(self.coding.sample(expected, signed(error)))
    }

    fn ending(&mut self, kind: usize) -> Result<i32> {
        let k = self.endings[kind].golomb();
        let limit = self.coding.limit - RUNS[self.run] as i32 - 1;
        let mapped = self.mapped(k, limit)?;
        let ending = &mut self.endings[kind];
        let error = ending.error(mapped + ending.kind, k);
        ending.update(error, mapped);
        Ok(error)
    }

    /// How many of `left` pixels are like the one before.
    fn run(&mut self, left: usize) -> Result<usize> {
        let mut n = 0;
        while self.bits.bit()? {
            let whole = 1 << RUNS[self.run];
            let its = whole.min(left - n);
            n += its;
            if its == whole {
                self.run = (self.run + 1).min(31);
            }
            if n == left {
                break;
            }
        }
        if n != left && RUNS[self.run] > 0 {
            n += self.bits.value(RUNS[self.run] as i32)? as usize;
        }
        if n > left { Err(Failed::Image) } else { Ok(n) }
    }

    /// A line of `N` colours at once. The lines have one pixel before the first and one behind the last.
    fn line<const N: usize>(&mut self, above: &[[i32; N]], line: &mut [[i32; N]]) -> Result<()> {
        let width = line.len() - 2;
        let mut x = 1;
        while x <= width {
            let (a, b, c, d) = (line[x - 1], above[x], above[x - 1], above[x + 1]);
            let mut its = [0; N];
            for i in 0..N {
                let step = |v: i32| self.coding.step(v);
                its[i] = (step(d[i] - b[i]) * 9 + step(b[i] - c[i])) * 9 + step(c[i] - a[i]);
            }
            if its != [0; N] {
                for i in 0..N {
                    line[x][i] = self.regular(its[i], predicted(a[i], b[i], c[i]))?;
                }
                x += 1;
                continue;
            }
            let n = self.run(width + 1 - x)?;
            line[x..x + n].fill(a);
            x += n;
            if x > width {
                break;
            }
            let b = above[x];
            for i in 0..N {
                let even = N == 1 && (a[i] - b[i]).abs() <= self.coding.near;
                let error = self.ending(usize::from(even))?;
                line[x][i] = if even {
                    self.coding.sample(a[i], error)
                } else {
                    self.coding.sample(b[i], error * ((b[i] - a[i]) >> 31 | 1))
                };
            }
            self.run = self.run.saturating_sub(1);
            x += 1;
        }
        Ok(())
    }

    /// A scan of lines, `together` of them for each line of the picture, each with runs of its own.
    fn scan<const N: usize>(
        mut self,
        told: &Told,
        together: usize,
        mut put: impl FnMut(usize, usize, &[[i32; N]]),
    ) -> Result<usize> {
        let width = told.width;
        let mut above = vec![vec![[0; N]; width + 2]; together];
        let mut lines = above.clone();
        let mut runs = vec![0; together];
        for y in 0..told.height {
            for i in 0..together {
                self.run = runs[i];
                above[i][width + 1] = above[i][width];
                lines[i][0] = above[i][1];
                self.line(&above[i], &mut lines[i])?;
                runs[i] = self.run;
                put(y, i, &lines[i][1..=width]);
            }
            std::mem::swap(&mut above, &mut lines);
        }
        self.bits.end()
    }
}

/// The colours from those HP's transforms leave; `shift`: bits a sample of two bytes does not use.
fn untransformed(told: &Told, [a, b, c]: [i32; 3]) -> [i32; 3] {
    let wide = told.bits > 8;
    let shift = if wide { 16 - told.bits } else { 0 };
    let range = if wide { 1 << 16 } else { 1 << 8 };
    let [a, b, c] = [a, b, c].map(|v| v << shift);
    let kept = |v: i32| v & (range - 1);
    let [r, g, b] = match told.transform {
        1 => [a + b - range / 2, b, c + b - range / 2],
        2 => {
            let r = kept(a + b - range / 2);
            [r, b, c + ((r + kept(b)) >> 1) - range / 2]
        }
        _ => {
            let g = a - ((c + b) >> 2) + range / 4;
            [c + g - range / 2, g, b + g - range / 2]
        }
    };
    [r, g, b].map(|v| kept(v) >> shift)
}

/// Decodes a picture of at most `room` bytes.
pub fn decode(data: &[u8], room: usize) -> Result<Picture> {
    let mut bytes = Bytes { data, at: 0 };
    let mut told = bytes.segments()?;
    bytes.scan(&mut told, true)?;
    let n = told.components;
    let several = told.interleave != Interleave::None;
    let known = match n {
        3 => true,
        4 => told.interleave != Interleave::Sample,
        0 => false,
        _ => !several,
    };
    let transformed = told.transform > 0 && several;
    if !(2..=16).contains(&told.bits) || !known || (transformed && (n != 3 || told.bits < 8)) {
        return Err(Failed::Image);
    }
    let size = if told.bits > 8 { 2 } else { 1 };
    let (width, all) = (told.width, told.width * told.height);
    if all * n * size > room {
        return Err(Failed::Image);
    }
    let mut values = vec![0; all * n * size];
    let mut put = |at: usize, v: i32| {
        let at = at * size;
        values[at..at + size].copy_from_slice(&(v as u16).to_le_bytes()[..size]);
    };
    let image = |_| Failed::Image;
    match told.interleave {
        Interleave::None => {
            for plane in 0..n {
                if plane > 0 {
                    bytes.scan(&mut told, false).map_err(image)?;
                }
                let decoder = Decoder::new(data, bytes.at, &told)?;
                bytes.at = decoder.scan::<1>(&told, 1, |y, _, line| {
                    for (x, v) in line.iter().enumerate() {
                        put(plane * all + y * width + x, v[0]);
                    }
                })?;
            }
        }
        Interleave::Line => {
            let mut lines = vec![0; width * n];
            Decoder::new(data, bytes.at, &told)?.scan::<1>(&told, n, |y, i, line| {
                for (x, v) in line.iter().enumerate() {
                    lines[x * n + i] = v[0];
                }
                if i + 1 == n {
                    if transformed {
                        for v in lines.as_chunks_mut::<3>().0 {
                            *v = untransformed(&told, *v);
                        }
                    }
                    for (x, &v) in lines.iter().enumerate() {
                        put(y * width * n + x, v);
                    }
                }
            })?;
        }
        Interleave::Sample => {
            Decoder::new(data, bytes.at, &told)?.scan::<3>(&told, 1, |y, _, line| {
                for (x, v) in line.iter().enumerate() {
                    let v = if transformed {
                        untransformed(&told, *v)
                    } else {
                        *v
                    };
                    for (i, v) in v.into_iter().enumerate() {
                        put((y * width + x) * 3 + i, v);
                    }
                }
            })?;
        }
    }
    Ok(Picture {
        width,
        height: told.height,
        components: n,
        bits: told.bits as u32,
        values,
        planes: n > 1 && !several,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_nothing() {
        // 16 by 4 pixels of 0: runs only, one bit for each (T.87's first lengths: 1, 1, 1, 1, 2, ...).
        let mut data = vec![0xff, 0xd8, 0xff, 0xf7, 0, 11, 8, 0, 4, 0, 16, 1, 1, 0x11, 0];
        data.extend([0xff, 0xda, 0, 8, 1, 1, 0, 0, 0, 0]);
        // Row by row: 4 x 1 and 4 x 2 and 4; then 4 x 4; then 8 and 8; then 8 and 8.
        let bits = 9 + 4 + 2 + 2;
        let mut left = bits;
        while left > 0 {
            let n = left.min(if data.last() == Some(&0xff) { 7 } else { 8 });
            let full = if data.last() == Some(&0xff) { 7 } else { 8 };
            data.push((((1u16 << n) - 1) << (full - n)) as u8);
            left -= n;
        }
        data.extend([0xff, 0xd9]);
        let p = decode(&data, 1 << 20).unwrap();
        assert_eq!((p.width, p.height, p.bits), (16, 4, 8));
        assert!(p.values.iter().all(|v| *v == 0));
        assert_eq!(decode(&data[..20], 1 << 20), Err(Failed::Header));
    }
}
