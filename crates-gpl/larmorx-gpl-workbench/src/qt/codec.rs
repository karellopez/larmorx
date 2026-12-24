// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2016 The Qt Company Ltd. (qt5compat 6.9.1, src/core5/sax/qxml.cpp and
// src/core5/codecs, and qtbase 6.9.1's UTF-8 decoder: LicenseRef-Qt-Commercial OR LGPL-3.0-only OR
// GPL-2.0-only OR GPL-3.0-only, used here under GPL-3.0-only). Translated to Rust for larmorx-gpl,
// 2026: Copyright 2026 Karel Lopez Vilaret.
//! The encoding of an XML file as Qt's parser finds it (`QXmlInputSource::fromRawData`), and the
//! decoders to UTF-16: UTF-8, UTF-16 and UTF-32 in both byte orders, Latin-1 and Latin-9.
//!
//! Qt knows about fifty more names (Windows, ISO 8859, KOI8, Japanese, Korean and Chinese
//! encodings). No program writes GIFTI in them, and [`Decoder::unsupported`] says so instead of
//! reading such a file wrongly. A name Qt does not know changes nothing: the file is read as UTF-8.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Encoding {
    Utf8,
    /// Byte order from the mark, little-endian without one.
    Utf16,
    Utf16Be,
    Utf16Le,
    Utf32,
    Utf32Be,
    Utf32Le,
    Latin1,
    Latin9,
}

/// A decoder with its state between blocks (`QTextDecoder`).
#[derive(Debug)]
pub struct Decoder {
    encoding: Encoding,
    /// The bytes of a character that the last block cut.
    rest: Vec<u8>,
    /// Whether nothing has been decoded yet: a byte order mark is dropped here only.
    at_start: bool,
    unsupported: Option<String>,
}

/// The encodings Qt has and this port does not, by their names' letters and digits in lower case.
const OTHERS: &[&str] = &[
    "koi8r",
    "cskoi8r",
    "koi8u",
    "koi8ru",
    "iso88592",
    "latin2",
    "isoir101",
    "csisolatin2",
    "iso88593",
    "latin3",
    "isoir109",
    "csisolatin3",
    "iso88594",
    "latin4",
    "isoir110",
    "csisolatin4",
    "iso88595",
    "cyrillic",
    "isoir144",
    "csisolatincyrillic",
    "iso88596",
    "iso88596i",
    "ecma114",
    "asmo708",
    "arabic",
    "isoir127",
    "csisolatinarabic",
    "iso88597",
    "ecma118",
    "greek",
    "isoir126",
    "csisolatingreek",
    "iso88598",
    "iso88598i",
    "isoir138",
    "hebrew",
    "csisolatinhebrew",
    "iso88599",
    "isoir148",
    "latin5",
    "csisolatin5",
    "iso885910",
    "isoir157",
    "latin6",
    "iso8859101992",
    "csisolatin6",
    "iso885913",
    "iso885914",
    "isoir199",
    "latin8",
    "isoceltic",
    "iso885916",
    "isoir226",
    "latin10",
    "ibm850",
    "cp850",
    "cspc850multilingual",
    "ibm874",
    "cp874",
    "ibm866",
    "cp866",
    "csibm866",
    "windows1250",
    "cp1250",
    "windows1251",
    "cp1251",
    "windows1252",
    "cp1252",
    "windows1253",
    "cp1253",
    "windows1254",
    "cp1254",
    "windows1255",
    "cp1255",
    "windows1256",
    "cp1256",
    "windows1257",
    "cp1257",
    "windows1258",
    "cp1258",
    "macintosh",
    "appleroman",
    "macroman",
    "winsami2",
    "ws2",
    "tis620",
    "iso885911",
    "hproman8",
    "roman8",
    "cshproman8",
    "gb18030",
    "gbk",
    "cp936",
    "ms936",
    "windows936",
    "gb2312",
    "eucjp",
    "iso2022jp",
    "shiftjis",
    "sjis",
    "mskanji",
    "euckr",
    "cp949",
    "big5",
    "big5eten",
    "cp950",
    "big5hkscs",
    "tscii",
];

/// `codecForName`'s comparison: letters and digits only, whatever their case.
fn key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn named(name: &str) -> Option<Encoding> {
    Some(match key(name).as_str() {
        "utf8" => Encoding::Utf8,
        "utf16" => Encoding::Utf16,
        "utf16be" => Encoding::Utf16Be,
        "utf16le" => Encoding::Utf16Le,
        "utf32" => Encoding::Utf32,
        "utf32be" => Encoding::Utf32Be,
        "utf32le" => Encoding::Utf32Le,
        "iso88591" | "latin1" | "cp819" | "ibm819" | "isoir100" | "csisolatin1" => Encoding::Latin1,
        "iso885915" | "latin9" => Encoding::Latin9,
        _ => return None,
    })
}

/// `extractEncodingDecl`: the name in the XML declaration, when the text begins with one.
fn declared(text: &[u16]) -> Option<String> {
    let snip: Vec<u16> = "<?xml".encode_utf16().take(text.len()).collect();
    if !text.starts_with(&snip) {
        return None;
    }
    let end = text.iter().position(|&c| c == u16::from(b'>'))?;
    let word: Vec<u16> = "encoding".encode_utf16().collect();
    let at = text
        .windows(word.len())
        .position(|w| w == word.as_slice())?;
    if at >= end {
        return None;
    }
    let quote = |c: &u16| *c == u16::from(b'\'') || *c == u16::from(b'"');
    let open = at + text[at..end].iter().position(quote)? + 1;
    let close = open + text[open..end].iter().position(quote).unwrap_or(end - open);
    let name = String::from_utf16_lossy(&text[open..close]);
    (!name.is_empty()).then_some(name)
}

/// The decoder for a file that begins with `data` (its first block, not empty).
pub fn detect(data: &[u8]) -> Decoder {
    let mut encoding = Encoding::Utf8;
    if let [a, b, c, d, ..] = *data {
        if matches!([a, b, c, d], [0, 0, 0xfe, 0xff] | [0xff, 0xfe, 0, 0]) {
            encoding = Encoding::Utf32;
        } else if [a, b, c, d] == [0x3c, 0, 0, 0] {
            encoding = Encoding::Utf32Le;
        } else if [a, b, c, d] == [0, 0, 0, 0x3c] {
            encoding = Encoding::Utf32Be;
        }
    }
    if encoding == Encoding::Utf8
        && let [a, b, ..] = *data
    {
        if matches!([a, b], [0xfe, 0xff] | [0xff, 0xfe]) {
            encoding = Encoding::Utf16;
        } else if [a, b] == [0x3c, 0] {
            encoding = Encoding::Utf16Le;
        } else if [a, b] == [0, 0x3c] {
            encoding = Encoding::Utf16Be;
        }
    }
    let mut text = Vec::new();
    Decoder::new(encoding).decode(data, &mut text);
    let mut unsupported = None;
    if let Some(name) = declared(&text) {
        match named(&name) {
            Some(other) => encoding = other,
            None if OTHERS.contains(&key(&name).as_str()) => unsupported = Some(name),
            None => {}
        }
    }
    Decoder {
        unsupported,
        ..Decoder::new(encoding)
    }
}

/// A whole text in UTF-8 (`QString::fromUtf8`).
pub(crate) fn from_utf8(data: &[u8]) -> Vec<u16> {
    let mut out = Vec::with_capacity(data.len());
    let mut decoder = Decoder::new(Encoding::Utf8);
    decoder.decode(data, &mut out);
    // the bytes of a last character that is not whole
    out.extend(decoder.rest.iter().map(|_| 0xfffd));
    out
}

impl Decoder {
    fn new(encoding: Encoding) -> Decoder {
        Decoder {
            encoding,
            rest: Vec::new(),
            at_start: true,
            unsupported: None,
        }
    }

    /// The declared encoding, when Qt knows it and this port does not.
    pub fn unsupported(&self) -> Option<&str> {
        self.unsupported.as_deref()
    }

    /// Appends the characters of the next block to `out`.
    pub fn decode(&mut self, data: &[u8], out: &mut Vec<u16>) {
        if matches!(self.encoding, Encoding::Latin1 | Encoding::Latin9) {
            out.extend(data.iter().map(|&b| u16::from(b)));
            if self.encoding == Encoding::Latin9 {
                let n = out.len() - data.len();
                for c in &mut out[n..] {
                    *c = latin9(*c);
                }
            }
            return;
        }
        let joined;
        let data = if self.rest.is_empty() {
            data
        } else {
            joined = [&self.rest[..], data].concat();
            &joined
        };
        let used = match self.encoding {
            Encoding::Utf8 => self.utf8(data, out),
            Encoding::Utf16 | Encoding::Utf16Be | Encoding::Utf16Le => self.utf16(data, out),
            _ => self.utf32(data, out),
        };
        self.rest = data[used..].to_vec();
    }

    /// Qt's UTF-8 decoder: each byte that begins no valid character becomes U+FFFD.
    fn utf8(&mut self, data: &[u8], out: &mut Vec<u16>) -> usize {
        let mut i = 0;
        if self.at_start {
            const MARK: [u8; 3] = [0xef, 0xbb, 0xbf];
            if data.len() < 3 && MARK.starts_with(data) {
                return 0;
            }
            if data.starts_with(&MARK) {
                i = 3;
            }
            self.at_start = false;
        }
        while i < data.len() {
            let run = data[i..].iter().position(|b| *b >= 0x80);
            let end = run.map_or(data.len(), |n| i + n);
            out.extend(data[i..end].iter().map(|&b| u16::from(b)));
            i = end;
            if i == data.len() {
                break;
            }
            match utf8_character(&data[i..]) {
                Utf8::Character(c, n) => {
                    push(c, out);
                    i += n;
                }
                Utf8::Invalid => {
                    out.push(0xfffd);
                    i += 1;
                }
                Utf8::Cut => return i,
            }
        }
        i
    }

    fn utf16(&mut self, data: &[u8], out: &mut Vec<u16>) -> usize {
        let mut i = 0;
        if self.at_start && data.len() >= 2 {
            let mark = [data[0], data[1]];
            if self.encoding == Encoding::Utf16 {
                self.encoding = if mark == [0xfe, 0xff] {
                    Encoding::Utf16Be
                } else {
                    Encoding::Utf16Le
                };
            }
            let big = self.encoding == Encoding::Utf16Be;
            if mark == if big { [0xfe, 0xff] } else { [0xff, 0xfe] } {
                i = 2;
            }
            self.at_start = false;
        }
        let big = self.encoding == Encoding::Utf16Be;
        while i + 1 < data.len() {
            let b = [data[i], data[i + 1]];
            out.push(if big {
                u16::from_be_bytes(b)
            } else {
                u16::from_le_bytes(b)
            });
            i += 2;
        }
        i
    }

    fn utf32(&mut self, data: &[u8], out: &mut Vec<u16>) -> usize {
        let mut i = 0;
        if self.at_start && data.len() >= 4 {
            let mark = [data[0], data[1], data[2], data[3]];
            if self.encoding == Encoding::Utf32 {
                self.encoding = if mark == [0, 0, 0xfe, 0xff] {
                    Encoding::Utf32Be
                } else {
                    Encoding::Utf32Le
                };
            }
            let big = self.encoding == Encoding::Utf32Be;
            if mark
                == if big {
                    [0, 0, 0xfe, 0xff]
                } else {
                    [0xff, 0xfe, 0, 0]
                }
            {
                i = 4;
            }
            self.at_start = false;
        }
        let big = self.encoding == Encoding::Utf32Be;
        while i + 3 < data.len() {
            let b = [data[i], data[i + 1], data[i + 2], data[i + 3]];
            let c = if big {
                u32::from_be_bytes(b)
            } else {
                u32::from_le_bytes(b)
            };
            push(c, out);
            i += 4;
        }
        i
    }
}

/// ISO 8859-15 differs from Latin-1 in eight characters.
fn latin9(c: u16) -> u16 {
    match c {
        0xa4 => 0x20ac,
        0xa6 => 0x0160,
        0xa8 => 0x0161,
        0xb4 => 0x017d,
        0xb8 => 0x017e,
        0xbc => 0x0152,
        0xbd => 0x0153,
        0xbe => 0x0178,
        _ => c,
    }
}

/// A code point in one or two units.
fn push(c: u32, out: &mut Vec<u16>) {
    if c >= 0x10000 {
        out.push(((c >> 10) as u16).wrapping_add(0xd7c0));
        out.push((c % 0x400) as u16 + 0xdc00);
    } else {
        out.push(c as u16);
    }
}

enum Utf8 {
    Character(u32, usize),
    Invalid,
    Cut,
}

/// `QUtf8Functions::fromUtf8` at a byte from 0x80 on.
fn utf8_character(s: &[u8]) -> Utf8 {
    let b = s[0];
    let (n, min, first) = match b {
        0xc2..=0xdf => (2, 0x80, b & 0x1f),
        0xe0..=0xef => (3, 0x800, b & 0x0f),
        0xf0..=0xf4 => (4, 0x10000, b & 0x07),
        _ => return Utf8::Invalid,
    };
    let more = |k: usize| s.get(k).is_none_or(|&b| b & 0xc0 == 0x80);
    if s.len() < n {
        // the first two of the missing ones are looked at: an error rather than a cut
        return if more(1) && more(2) {
            Utf8::Cut
        } else {
            Utf8::Invalid
        };
    }
    let mut c = u32::from(first);
    for &b in &s[1..n] {
        if b & 0xc0 != 0x80 {
            return Utf8::Invalid;
        }
        c = c << 6 | u32::from(b & 0x3f);
    }
    if c < min || (0xd800..0xe000).contains(&c) || c > 0x10_ffff {
        return Utf8::Invalid;
    }
    Utf8::Character(c, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(data: &[u8], block: usize) -> String {
        let mut d = detect(&data[..data.len().min(1024)]);
        let mut out = Vec::new();
        for b in data.chunks(block) {
            d.decode(b, &mut out);
        }
        String::from_utf16_lossy(&out)
    }

    #[test]
    fn encodings() {
        let s = "<?xml version=\"1.0\"?><a>é€𝄞</a>";
        let mark16: Vec<u8> = [0xfeff]
            .into_iter()
            .chain(s.encode_utf16())
            .flat_map(u16::to_be_bytes)
            .collect();
        let le16: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let be32: Vec<u8> = s.chars().flat_map(|c| u32::from(c).to_be_bytes()).collect();
        for block in [1, 2, 3, 5, 64, 4096] {
            assert_eq!(all(s.as_bytes(), block), s);
            assert_eq!(all(&["\u{feff}", s].concat().into_bytes(), block), s);
            assert_eq!(all(&mark16, block), s);
            assert_eq!(all(&le16, block), s);
            assert_eq!(all(&be32, block), s);
        }
        let latin = b"<?xml version=\"1.0\" encoding='ISO_8859-1'?>\xe9\xa4";
        assert!(all(latin, 7).ends_with("é¤"));
        let latin = b"<?xml version=\"1.0\" encoding='latin9'?>\xe9\xa4";
        assert!(all(latin, 7).ends_with("é€"));
        assert_eq!(all(b"a\xff\xe9b\xc3", 2), "a\u{fffd}\u{fffd}b");
        let other = b"<?xml version=\"1.0\" encoding='KOI8-R'?>";
        assert_eq!(detect(other).unsupported(), Some("KOI8-R"));
        assert_eq!(detect(b"<?xml encoding='US-ASCII'?>").unsupported(), None);
    }
}
