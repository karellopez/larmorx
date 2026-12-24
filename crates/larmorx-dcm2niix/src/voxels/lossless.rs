// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Lossless JPEG (ITU-T T.81, process 14, start of frame 0xC3), as dcm2niix decodes it
//! (`jpg_0XC3.cpp`), with the same messages.
//!
//! The original looks a pixel's difference up bit by bit; here one table of twelve bits answers
//! nearly every code, longer codes follow the original's own search ([`Table::search`]), so that a
//! damaged stream gives what the original gives.

use larmorx_core::defects::{self, Notices};

use crate::message::{Messages, text};

/// Bits looked up at once.
const FIRST: u32 = 12;

/// A decoded picture: its colours one after the other, whole.
pub(crate) struct Picture {
    pub width: usize,
    pub height: usize,
    pub components: usize,
    /// 8 or 16 bits a value.
    pub bits: u32,
    pub values: Vec<u8>,
}

/// A Huffman table.
#[derive(Clone)]
struct Table {
    /// Its number in the file (class and identifier).
    id: u8,
    /// Codes of each length.
    counts: [u8; 17],
    /// Each code's length, itself and its value, from entry 1 on; the original's own room.
    codes: [(u8, i32, u8); 32],
    longest: u32,
    last_value: u8,
    /// `length << 8 | value` for each start of twelve bits; 0: longer.
    fast: Vec<u16>,
}

impl Table {
    /// Reads one table at `at`; the bytes of its codes follow their counts.
    fn read(
        bytes: &mut Bytes,
        verbose: bool,
        log: &mut Messages,
        notices: &mut Notices,
    ) -> Result<Table, &'static str> {
        let mut t = Table {
            id: bytes.next(),
            counts: [0; 17],
            codes: [(0, -1, 0); 32],
            longest: 0,
            last_value: 0,
            fast: Vec::new(),
        };
        let mut n = 0u8;
        for length in 1..=16 {
            let count = bytes.next();
            t.counts[length] = count;
            n = n.wrapping_add(count);
            if count != 0 {
                t.longest = length as u32;
            }
            if verbose {
                log.out(text![
                    "DHT has ",
                    i32::from(count),
                    " combinations with ",
                    length,
                    " bits\n"
                ]);
            }
        }
        if n > 17 {
            return Err("Huffman table corrupted.\n");
        }
        let mut entry = 0;
        for length in 1..=16u8 {
            for _ in 0..t.counts[usize::from(length)] {
                entry += 1;
                let value = bytes.next();
                t.last_value = value;
                if verbose {
                    log.out(text![
                        "DHT combination ",
                        entry,
                        " has a value of ",
                        i32::from(value),
                        "\n"
                    ]);
                }
                // The original adds the counts in a byte: 256 codes and more pass its test above and
                // leave its table, where no value stops them. They are refused in both modes.
                if entry >= t.codes.len() {
                    notices.add(&defects::DCM_31, "a Huffman table of 32 codes and more");
                }
                if value > 16 || entry >= t.codes.len() {
                    return Err("Huffman size array corrupted.\n");
                }
                t.codes[entry] = (length, -1, value);
            }
        }
        // Codes are given to the entries the byte counts, and to those as long as the last of them.
        let (mut code, mut length, mut k) = (0, t.codes[1].0, 1);
        while k < t.codes.len() {
            if t.codes[k].0 == length {
                t.codes[k].1 = code;
                code += 1;
                k += 1;
            } else if k <= usize::from(n) && t.codes[k].0 > length {
                code <<= 1;
                length += 1;
            } else {
                break;
            }
        }
        t.fill(entry);
        Ok(t)
    }

    fn fill(&mut self, entries: usize) {
        // The original's own table of eight bits: a later code of the same value gives its length.
        let mut first = [255u8; 256];
        let mut sizes = [123u8; 18];
        for &(length, code, value) in self.codes[1..=entries].iter().filter(|c| c.0 <= 8) {
            sizes[usize::from(value)] = length;
            let from = ((code << (8 - length)) & 255) as usize;
            let to = (from + (1 << (8 - length))).min(256);
            first[from..to].fill(value);
        }
        self.fast = (0..1u32 << FIRST)
            .map(|start| {
                let value = first[(start >> (FIRST - 8)) as usize];
                if value < 255 {
                    return u16::from(sizes[usize::from(value)]) << 8 | u16::from(value);
                }
                match self.search(start << (16 - FIRST)) {
                    (length, _) if length > FIRST => 0,
                    (length, value) => (length as u16) << 8 | u16::from(value),
                }
            })
            .collect();
    }

    /// The code at the start of the 16 bits `next`, longer than eight bits: its length and value.
    /// Where no code fits, the last value of the table after its longest length.
    fn search(&self, next: u32) -> (u32, u8) {
        let mut length = 8;
        loop {
            length += 1;
            let code = (next >> (16 - length)) as i32;
            let mut found = None;
            for &(size, own, value) in &self.codes[1..] {
                if u32::from(size) == length && own == code {
                    found = Some(value);
                }
            }
            if let Some(value) = found {
                return (length, value);
            }
            if length >= self.longest {
                return (length, self.last_value);
            }
        }
    }
}

/// A file's bytes one after the other; zeros past their end.
struct Bytes<'a> {
    all: &'a [u8],
    at: i64,
}

impl Bytes<'_> {
    fn next(&mut self) -> u8 {
        let byte = usize::try_from(self.at).ok().and_then(|i| self.all.get(i));
        self.at += 1;
        byte.copied().unwrap_or(0)
    }

    fn word(&mut self) -> u16 {
        u16::from(self.next()) << 8 | u16::from(self.next())
    }

    fn len(&self) -> i64 {
        self.all.len() as i64
    }
}

/// The scan's bits.
struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The next bits, from the highest on.
    held: u64,
    count: u32,
}

impl Bits<'_> {
    /// At least 32 bits are held after it.
    #[inline(always)]
    fn refill(&mut self) {
        if self.count >= 32 {
            return;
        }
        let word = match self.bytes.get(self.at..self.at + 8) {
            Some(b) => u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
            None => {
                let mut b = [0; 8];
                let rest = self.bytes.get(self.at..).unwrap_or(&[]);
                b[..rest.len()].copy_from_slice(rest);
                u64::from_be_bytes(b)
            }
        };
        self.held |= word >> self.count;
        let taken = (64 - self.count) / 8;
        self.at += taken as usize;
        self.count += taken * 8;
        if self.count < 64 {
            // Bits of the next byte may already stand there: they are read again.
            self.held &= !(u64::MAX >> self.count);
        }
    }

    #[inline(always)]
    fn take(&mut self, n: u32) {
        self.held <<= n;
        self.count -= n;
    }

    /// A pixel's difference from what is expected.
    #[inline(always)]
    fn difference(&mut self, table: &Table) -> i32 {
        self.refill();
        let entry = table.fast[(self.held >> (64 - FIRST)) as usize];
        let (length, value) = if entry != 0 {
            (u32::from(entry >> 8), u32::from(entry & 255))
        } else {
            let (length, value) = table.search((self.held >> 48) as u32);
            (length, u32::from(value))
        };
        self.take(length);
        match value {
            0 => 0,
            16 => 32768, // no bits follow
            n => {
                let bits = (self.held >> (64 - n)) as i32;
                self.take(n);
                if bits < 1 << (n - 1) {
                    bits - ((1 << n) - 1)
                } else {
                    bits
                }
            }
        }
    }

    /// Whole bytes read.
    fn used(&self) -> usize {
        self.at - (self.count as usize).div_ceil(8)
    }

    fn overrun(&self) -> bool {
        self.at * 8 - self.count as usize > self.bytes.len() * 8
    }
}

/// A value of a picture.
trait Value: Copy + Default {
    fn new(v: i32) -> Self;
    fn get(self) -> i32;
}

impl Value for u8 {
    fn new(v: i32) -> u8 {
        v as u8
    }
    fn get(self) -> i32 {
        i32::from(self)
    }
}

impl Value for u16 {
    fn new(v: i32) -> u16 {
        v as u16
    }
    fn get(self) -> i32 {
        i32::from(self)
    }
}

/// Decodes a scan: `width` by `height` pixels of `N` colours that take turns. `expect` gives what a
/// pixel should be from its left, upper and upper left neighbours.
fn scan<V: Value, const N: usize>(
    out: &mut [V],
    width: usize,
    tables: [&Table; N],
    bits: &mut Bits,
    start: i32,
    expect: impl Fn(i32, i32, i32) -> i32,
) {
    let plane = out.len() / N;
    let mut planes = out.chunks_exact_mut(plane);
    let mut planes: [&mut [V]; N] = std::array::from_fn(|_| planes.next().unwrap_or_default());
    let mut left = [start; N];
    // The first row knows its left neighbours only.
    for x in 0..width {
        for (f, plane) in planes.iter_mut().enumerate() {
            left[f] = V::new(left[f] + bits.difference(tables[f])).get();
            plane[x] = V::new(left[f]);
        }
    }
    for row in 1..plane / width {
        let rows = planes.each_mut().map(|p| {
            let (above, rest) = p.split_at_mut(row * width);
            (&above[(row - 1) * width..], &mut rest[..width])
        });
        let mut corner = [0; N];
        for f in 0..N {
            corner[f] = rows[f].0[0].get();
            left[f] = V::new(corner[f] + bits.difference(tables[f])).get();
            rows[f].1[0] = V::new(left[f]);
        }
        for x in 1..width {
            for f in 0..N {
                let above = rows[f].0[x].get();
                let expected = expect(left[f], above, corner[f]);
                left[f] = V::new(expected + bits.difference(tables[f])).get();
                rows[f].1[x] = V::new(left[f]);
                corner[f] = above;
            }
        }
    }
}

fn picture<V: Value, const N: usize>(
    size: [usize; 2],
    tables: [&Table; N],
    bits: &mut Bits,
    start: i32,
    predictor: u8,
) -> Vec<V> {
    let [width, height] = size;
    let mut out = vec![V::default(); width * height * N];
    if out.is_empty() {
        return out;
    }
    match predictor {
        2 => scan(&mut out, width, tables, bits, start, |_, b, _| b),
        3 => scan(&mut out, width, tables, bits, start, |_, _, c| c),
        4 => scan(&mut out, width, tables, bits, start, |a, b, c| a + b - c),
        5 => scan(&mut out, width, tables, bits, start, |a, b, c| {
            a + ((b - c) >> 1)
        }),
        6 => scan(&mut out, width, tables, bits, start, |a, b, c| {
            b + ((a - c) >> 1)
        }),
        7 => scan(&mut out, width, tables, bits, start, |a, b, _| (a + b) >> 1),
        _ => scan(&mut out, width, tables, bits, start, |a, _, _| a),
    }
    out
}

/// `%#02X`.
fn hex(v: u8) -> String {
    if v == 0 {
        "00".to_owned()
    } else {
        format!("0X{v:X}")
    }
}

/// Where a picture lies, for the messages.
#[derive(Clone, Copy)]
pub(crate) struct Place<'a> {
    pub file: &'a [u8],
    pub at: i64,
    pub verbose: bool,
}

/// Decodes the picture at the start of `raw`, which may go on past its end.
pub(crate) fn decode(
    raw: &[u8],
    place: Place,
    log: &mut Messages,
    notices: &mut Notices,
) -> Option<Picture> {
    let Place { file, at, verbose } = place;
    if raw.len() <= 8 {
        log.error(text!["Unable to load 0XC3 JPEG ", file, "\n"]);
        return None;
    }
    if raw[..3] != [0xFF, 0xD8, 0xFF] {
        log.error(text![
            "JPEG signature 0xFFD8FF not found at offset ",
            at,
            " of ",
            file,
            "\n"
        ]);
        return None;
    }
    if verbose {
        log.out(text![
            "JPEG signature 0xFFD8FF found at offset ",
            at,
            " of ",
            file,
            "\n"
        ]);
    }
    match read(raw, place, log, notices) {
        Ok(picture) => Some(picture),
        Err(message) => {
            log.error(message);
            None
        }
    }
}

fn read(
    raw: &[u8],
    place: Place,
    log: &mut Messages,
    notices: &mut Notices,
) -> Result<Picture, Vec<u8>> {
    let verbose = place.verbose;
    let mut bytes = Bytes { all: raw, at: 2 };
    let (mut precision, mut height, mut width, mut components) = (0u8, 0u16, 0u16, 0u8);
    let mut tables: Vec<Table> = Vec::new();
    let mut selected: Vec<u8> = Vec::new();
    let mut identifiers: Vec<u8> = Vec::new();
    let (mut predictor, mut low) = (0, 0);
    loop {
        let mut marker;
        loop {
            if bytes.next() != 0xFF {
                return Err(text!["JPEG header tag must begin with 0xFF\n"]);
            }
            marker = bytes.next();
            if matches!(marker, 0x01 | 0xFF | 0xD0..=0xD7) {
                marker = 0; // no length follows
            }
            if marker != 0 || bytes.at >= bytes.len() {
                break;
            }
        }
        let length = bytes.word();
        let end = bytes.at + i64::from(length) - 2;
        if end > bytes.len() {
            return Err(text!["Segment larger than image\n"]);
        }
        if verbose {
            log.out(text![
                "btMarkerType ",
                hex(marker),
                " length ",
                i32::from(length),
                "@",
                bytes.at,
                "\n"
            ]);
        }
        match marker {
            0xC0..=0xC3 | 0xC5..=0xCB | 0xCD..=0xCF => {
                precision = bytes.next();
                height = bytes.word();
                width = bytes.word();
                components = bytes.next();
                identifiers = (0..components)
                    .map(|_| {
                        let id = bytes.next();
                        bytes.at += 2;
                        id
                    })
                    .collect();
                if verbose {
                    log.out(text![
                        " [Precision ",
                        i32::from(precision),
                        " X*Y ",
                        i32::from(width),
                        "*",
                        i32::from(height),
                        " Frames ",
                        i32::from(components),
                        "]\n"
                    ]);
                }
                if marker != 0xC3 {
                    return Err(text![
                        "This JPEG decoder can only decompress lossless JPEG ITU-T81 images (SoF must be 0XC3, not ",
                        hex(marker),
                        ")\n"
                    ]);
                }
                if !(1..=16).contains(&precision)
                    || !matches!(components, 1 | 3)
                    || (components == 3 && precision > 8)
                {
                    return Err(text![
                        "Scalar data must be 1..16 bit, RGB data must be 8-bit (",
                        i32::from(precision),
                        "-bit, ",
                        i32::from(components),
                        " frames)\n"
                    ]);
                }
            }
            0xC4 => {
                if verbose {
                    log.out(text![" [Huffman Length ", i32::from(length), "]\n"]);
                }
                loop {
                    let table = Table::read(&mut bytes, verbose, log, notices)
                        .map_err(|message| text![message])?;
                    if tables.len() < 4 {
                        tables.push(table);
                    } else {
                        notices.add(&defects::DCM_31, "more than four Huffman tables");
                    }
                    if end - bytes.at < 18 {
                        break;
                    }
                }
                if verbose {
                    log.out(text![" [FrameCount ", tables.len(), "]\n"]);
                }
            }
            0xDD => {
                return Err(text![
                    "btMarkerType == 0xDD: unsupported Restart Segments\n"
                ]);
            }
            0xDA => {
                let n = bytes.next();
                selected = (0..n).flat_map(|_| [bytes.next(), bytes.next()]).collect();
                predictor = bytes.next();
                bytes.next();
                low = bytes.next();
                if verbose {
                    log.out(text![
                        " [Predictor: ",
                        i32::from(predictor),
                        " Transform ",
                        i32::from(low),
                        "]\n"
                    ]);
                }
            }
            _ => {}
        }
        bytes.at = end;
        if bytes.at >= bytes.len() || marker == 0xDA {
            break;
        }
    }
    let Some(last) = tables.len().checked_sub(1) else {
        return Err(text!["Decoding error: no Huffman tables.\n"]);
    };
    let begin = usize::try_from(bytes.at).unwrap_or(0).min(raw.len());
    let (data, ended) = unstuffed(&raw[begin..], notices.reproduce());
    if !ended {
        notices.add(&defects::DCM_31, "a lossless JPEG image without its end");
    }
    // The original takes the tables in the order they come, whatever the scan says.
    let mut chosen = [0, 1, 2].map(|f: usize| f.min(last));
    let scan_components = selected.len() / 2;
    if components > 0 && scan_components < usize::from(components) {
        notices.add(
            &defects::DCM_33,
            "colours stored one after the other in a lossless JPEG image",
        );
        if notices.fix() {
            return Err(text![
                "A lossless JPEG image whose colours are stored one after the other is not supported\n"
            ]);
        }
    } else {
        for f in 0..usize::from(components).min(3) {
            let of = |id: u8| tables.iter().rposition(|t| t.id == id);
            let own = selected
                .as_chunks::<2>()
                .0
                .iter()
                .find(|s| identifiers.get(f) == Some(&s[0]))
                .and_then(|s| of(s[1] >> 4));
            if let Some(own) = own.filter(|&own| own != chosen[f]) {
                if tables[own].codes != tables[chosen[f]].codes {
                    notices.add(
                        &defects::DCM_33,
                        "a lossless JPEG image whose Huffman tables are not in its colours' order",
                    );
                }
                if notices.fix() {
                    chosen[f] = own;
                }
            }
        }
    }
    let mut shift = 0;
    if low & 15 != 0 {
        notices.add(
            &defects::DCM_32,
            "a lossless JPEG image stored without its lowest bits",
        );
        if notices.fix() {
            shift = u32::from(low & 15).min(u32::from(precision.max(1)) - 1);
        }
    }
    let start = 1i32.wrapping_shl(
        u32::from(precision)
            .wrapping_sub(1 + u32::from(low & 16))
            .wrapping_sub(shift),
    );
    let mut bits = Bits {
        bytes: &data,
        at: 0,
        held: 0,
        count: 0,
    };
    let size = [usize::from(width), usize::from(height)];
    let t = chosen.map(|i| &tables[i]);
    let mut values;
    if precision > 8 {
        let mut v: Vec<u16> = picture(size, [t[0]], &mut bits, start, predictor);
        v.iter_mut().for_each(|v| *v <<= shift);
        values = v.iter().flat_map(|v| v.to_le_bytes()).collect();
    } else {
        values = match components {
            3 => picture::<u8, 3>(size, t, &mut bits, start, predictor),
            1 => picture::<u8, 1>(size, [t[0]], &mut bits, start, predictor),
            _ => Vec::new(),
        };
        values.iter_mut().for_each(|v| *v <<= shift);
    }
    if bits.overrun() {
        notices.add(
            &defects::DCM_31,
            "a lossless JPEG image that ends before its last pixel",
        );
    }
    if verbose {
        let ends = begin + bits.used();
        log.out(text!["JPEG ends ", ends, "@", ends as i64 + place.at, "\n"]);
    }
    Ok(Picture {
        width: size[0],
        height: size[1],
        components: usize::from(components),
        bits: if precision > 8 { 16 } else { 8 },
        values,
    })
}

/// The scan's bytes up to its end mark, without the zero that follows each 0xFF; whether there was
/// an end mark. With `stale`, what the original's own buffer holds after them.
fn unstuffed(raw: &[u8], stale: bool) -> (Vec<u8>, bool) {
    let mut out = Vec::with_capacity(raw.len().min(1 << 24));
    let mut from = 0;
    let mut ended = false;
    while let Some(i) = raw[from..].iter().position(|&b| b == 0xFF) {
        let at = from + i;
        out.extend_from_slice(&raw[from..=at]);
        from = at + 1;
        match raw.get(from) {
            Some(0) => from += 1,
            Some(0xD9) => {
                ended = true;
                break;
            }
            _ => {}
        }
    }
    if !ended {
        out.extend_from_slice(&raw[from..]);
    } else if stale {
        out.extend_from_slice(&raw[out.len()..]);
    }
    (out, ended)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(all: &[u8]) -> Bytes<'_> {
        Bytes { all, at: 0 }
    }

    /// A table of codes of 2, 3, 3 and 14 bits.
    fn table() -> Table {
        let mut b = vec![0u8, 0, 1, 2];
        b.extend([0; 10]);
        b.extend([1, 0, 0]);
        b.extend([5, 0, 1, 16]);
        Table::read(
            &mut bytes(&b),
            false,
            &mut Messages::default(),
            &mut Notices::default(),
        )
        .unwrap()
    }

    #[test]
    fn codes() {
        let t = table();
        assert_eq!(t.codes[1], (2, 0, 5));
        assert_eq!(t.codes[2], (3, 0b010, 0));
        assert_eq!(t.codes[4].0, 14);
        // 00 + 5 bits, 010, 011 + 1 bit
        let data = [0b0010_1100, 0b1001_1100, 0, 0, 0, 0, 0, 0, 0];
        let mut bits = Bits {
            bytes: &data,
            at: 0,
            held: 0,
            count: 0,
        };
        let found: Vec<i32> = (0..3).map(|_| bits.difference(&t)).collect();
        assert_eq!(found, [22, 0, 1]);
    }

    #[test]
    fn a_long_code() {
        let t = table();
        let (length, value) = t.search((t.codes[4].1 as u32) << 2);
        assert_eq!((length, value), (14, 16));
        assert_eq!(t.search(0xFFFF), (14, 16), "no such code: the last value");
    }

    #[test]
    fn stuffing() {
        let raw = [1, 0xFF, 0, 2, 0xFF, 0xD0, 3, 0xFF, 0xD9, 9, 9];
        let (data, ended) = unstuffed(&raw, false);
        assert!(ended);
        assert_eq!(data, [1, 0xFF, 2, 0xFF, 0xD0, 3, 0xFF]);
        let (data, _) = unstuffed(&raw, true);
        assert_eq!(data, [1, 0xFF, 2, 0xFF, 0xD0, 3, 0xFF, 0xFF, 0xD9, 9, 9]);
        assert!(!unstuffed(&raw[..7], false).1);
    }
}
