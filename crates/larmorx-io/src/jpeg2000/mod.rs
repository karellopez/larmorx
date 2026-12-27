// SPDX-License-Identifier: Apache-2.0 AND BSD-2-Clause
//! JPEG 2000 (ISO/IEC 15444-1): codestreams and `.jp2` files, read as OpenJPEG reads them. ITK carries two versions of
//! OpenJPEG, one for its own `.jp2` and `.j2k` files and one within GDCM for DICOM files; the standard fixes every step of
//! the lossless mode, and both round the lossy one alike.

mod block;
mod codestream;
mod encode;
mod mq;
mod tile;
mod wavelet;

pub use codestream::{Precision, Size, read_size};
pub use encode::{Shape, Writer, boxed, encode, has_room, without_picture};

/// Why a file is refused, in OpenJPEG's words where it has some.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Error(pub String);

pub(crate) type Result<T> = std::result::Result<T, Error>;

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(Error(message.into()))
}

/// The first bytes of a `.jp2` file: its signature box.
pub const SIGNATURE: [u8; 12] = *b"\0\0\0\x0cjP  \r\n\x87\n";

/// What a `.jp2` file says beside its codestream.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Boxes {
    /// `EnumCS` of the first colour specification: 16 sRGB, 17 gray, 18 sYCC.
    pub colour: Option<u32>,
    /// The components are entries of a palette.
    pub palette: bool,
}

/// The codestream of a `.jp2` file and what its boxes say (`jp2.c`).
pub fn codestream_of(b: &[u8]) -> Result<(&[u8], Boxes)> {
    if !b.starts_with(&SIGNATURE) {
        return fail("The signature box must be the first box in the file.");
    }
    let mut out = Boxes::default();
    let mut header = false;
    let mut at = 0;
    while let Some(head) = b.get(at..at + 8) {
        let short = u32::from_be_bytes([head[0], head[1], head[2], head[3]]);
        let (start, size) = match short {
            0 => (at + 8, b.len() - at),
            1 => match b.get(at + 8..at + 16) {
                Some(v) => (
                    at + 16,
                    v.iter().fold(0u64, |n, b| n << 8 | u64::from(*b)) as usize,
                ),
                None => return fail("Stream error while reading JP2 Header box"),
            },
            n => (at + 8, n as usize),
        };
        let Some(end) = at.checked_add(size).filter(|e| *e >= start) else {
            return fail("bad placed box");
        };
        match &head[4..8] {
            b"jp2c" => {
                if !header {
                    return fail("bad placed jpeg codestream");
                }
                return Ok((&b[start..end.min(b.len())], out));
            }
            b"jp2h" => {
                let Some(inside) = b.get(start..end) else {
                    return fail("Stream error while reading JP2 Header box");
                };
                boxes(inside, &mut out);
                header = true;
            }
            _ => {}
        }
        at = end;
    }
    fail("a JP2 file without a codestream")
}

fn boxes(mut b: &[u8], out: &mut Boxes) {
    while b.len() >= 8 {
        let size = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let size = if size == 0 { b.len() } else { size };
        let Some(body) = b.get(8..size) else {
            return;
        };
        match &b[4..8] {
            b"colr" if out.colour.is_none() && body.first() == Some(&1) => {
                out.colour = body
                    .get(3..7)
                    .map(|v| u32::from_be_bytes([v[0], v[1], v[2], v[3]]));
            }
            b"pclr" => out.palette = true,
            _ => {}
        }
        b = &b[size..];
    }
}

/// A component's samples: those of the columns and rows its step leaves in the image.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    pub precision: Precision,
    pub width: usize,
    pub height: usize,
    pub values: Vec<i32>,
}

/// A decoded picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub size: Size,
    pub planes: Vec<Plane>,
    /// The codestream has its end marker. Every version of OpenJPEG refuses one without; only where
    /// just two other bytes stand in its place do the newer ones (GDCM's, dcm2niix') read it.
    pub ended: bool,
    pub nearly_ended: bool,
    /// Some precinct has no code-block, some tile stands in several parts, the main header holds the packet headers.
    pub vacant: bool,
    pub split: bool,
    pub packed: bool,
}

/// Decodes a codestream.
pub fn decode(b: &[u8]) -> Result<Picture> {
    let stream = codestream::read(b)?;
    let size = stream.size.clone();
    let ceil = |v: u32, d: u32| v.div_ceil(d) as usize;
    let mut planes: Vec<Plane> = size
        .components
        .iter()
        .map(|&p| {
            let width = ceil(size.x[1], p.dx) - ceil(size.x[0], p.dx);
            let height = ceil(size.y[1], p.dy) - ceil(size.y[0], p.dy);
            (p, width, height)
        })
        .map(|(precision, width, height)| Plane {
            precision,
            width,
            height,
            values: Vec::new(),
        })
        .collect();
    let all: usize = planes
        .iter()
        .map(|p| p.width.saturating_mul(p.height))
        .fold(0, usize::saturating_add);
    if all > 1 << 33 {
        return fail("an image too large");
    }
    for p in &mut planes {
        p.values = vec![0; p.width * p.height];
    }
    let mut vacant = false;
    for index in 0..stream.tiles.len() {
        if !stream.tiles[index].seen {
            continue;
        }
        for (part, p) in tile::decode(&stream, index)?.into_iter().zip(&mut planes) {
            vacant |= part.vacant;
            let across = (part.x[1] - part.x[0]).max(0) as usize;
            if across == 0 {
                continue;
            }
            let x = part.x[0] as usize - ceil(size.x[0], p.precision.dx);
            let y = part.y[0] as usize - ceil(size.y[0], p.precision.dy);
            for (j, row) in part.values.chunks_exact(across).enumerate() {
                p.values[(y + j) * p.width + x..][..across].copy_from_slice(row);
            }
        }
    }
    Ok(Picture {
        size,
        planes,
        ended: stream.ended,
        nearly_ended: stream.nearly_ended,
        vacant,
        split: stream.split,
        packed: stream.packed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of plain arithmetic: smooth, with some noise.
    fn picture(w: usize, h: usize, bits: u32) -> Vec<i32> {
        let mut seed = 12345u32;
        (0..w * h)
            .map(|i| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let v = ((i % w) * 7 + (i / w) * 5) as u32 % 120 + (seed >> 16) % 30;
                (v << (bits - 8)) as i32 & ((1 << bits) - 1)
            })
            .collect()
    }

    #[test]
    fn what_is_written_is_read_back() {
        for (w, h) in [
            (1, 1),
            (1, 9),
            (2, 2),
            (3, 70),
            (64, 64),
            (65, 64),
            (150, 201),
            (300, 7),
        ] {
            for (bits, writer) in [(8, Writer::Itk), (16, Writer::Itk), (16, Writer::Gdcm)] {
                let x = picture(w, h, bits);
                let shape = Shape::gray((w, h), bits);
                let b = encode(&x, shape, writer).unwrap();
                let p = decode(&b).unwrap();
                assert_eq!((p.planes[0].width, p.planes[0].height), (w, h));
                assert_eq!(p.planes[0].values, x, "{w} by {h}, {bits} bits");
                assert!(p.ended && !p.split && !p.packed);
                let end = b.len() - 2;
                for (tail, ended, nearly) in [
                    (&[][..], false, false),
                    (&[0xff, 0xd9, 0], true, false),
                    (&[0xff, 0xd8], false, true),
                    (&[0, 0, 0], false, false),
                ] {
                    let p = decode(&[&b[..end], tail].concat()).unwrap();
                    assert_eq!((p.ended, p.nearly_ended), (ended, nearly));
                }
                let file = boxed(&b, shape);
                let (inside, boxes) = codestream_of(&file).unwrap();
                assert_eq!(
                    (inside, boxes.colour, boxes.palette),
                    (&b[..], Some(17), false)
                );
            }
        }
        let flat = vec![7; 40 * 30];
        let b = encode(&flat, Shape::gray((40, 30), 8), Writer::Itk).unwrap();
        assert_eq!(decode(&b).unwrap().planes[0].values, flat);
        let signed: Vec<i32> = picture(20, 9, 12).iter().map(|v| v - 2000).collect();
        let shape = Shape {
            signed: true,
            ..Shape::gray((20, 9), 16)
        };
        let b = encode(&signed, shape, Writer::Gdcm).unwrap();
        let p = decode(&b).unwrap();
        assert!(p.size.components[0].signed && p.planes[0].values == signed);
    }

    #[test]
    fn colours_and_wide_samples() {
        for writer in [Writer::Itk, Writer::Gdcm] {
            let x = picture(3 * 45, 31, 8);
            let shape = Shape {
                components: 3,
                ..Shape::gray((45, 31), 8)
            };
            let p = decode(&encode(&x, shape, writer).unwrap()).unwrap();
            assert_eq!(p.planes.len(), 3);
            for (c, plane) in p.planes.iter().enumerate() {
                let own: Vec<i32> = x[c..].iter().step_by(3).copied().collect();
                assert_eq!(plane.values, own);
            }
        }
        // Of 32 bits OpenJPEG's coefficients keep 26 (and no OpenJPEG reads them back).
        let shape = Shape {
            signed: true,
            ..Shape::gray((20, 9), 32)
        };
        let coded = |v: i32| encode(&vec![v; 180], shape, Writer::Gdcm).unwrap();
        assert_eq!(coded(5), coded(5 + (1 << 26)));
        assert_ne!(coded(5), coded(6));
    }

    #[test]
    fn a_small_picture_has_no_room_in_itk() {
        // Noise costs more than its samples; a flat picture next to nothing.
        let mut state = 1u32;
        let mut noise = || {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (state >> 16 & 255) as i32
        };
        let noise: Vec<i32> = (0..64).map(|_| noise()).collect();
        for (samples, room) in [(noise, false), (vec![9; 64], true)] {
            let shape = Shape::gray((8, 8), 8);
            let s = encode(&samples, shape, Writer::Itk).expect("a stream");
            assert_eq!(has_room(&s, shape, Writer::Itk), room);
        }
        let empty = without_picture(Shape::gray((4, 4), 0), Writer::Itk);
        assert_eq!((empty.len(), empty[42]), (109, 0xff));
        assert!(decode(&empty).is_err());
    }

    #[test]
    fn broken_streams_do_no_harm() {
        let whole = encode(&picture(37, 23, 8), Shape::gray((37, 23), 8), Writer::Itk).unwrap();
        for n in 0..whole.len() {
            let _ = decode(&whole[..n]);
        }
        let mut seed = 77u32;
        for _ in 0..3000 {
            let mut b = whole.clone();
            for _ in 0..3 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                // The size of the picture stays: another one is only large.
                let at = 49 + (seed >> 8) as usize % (b.len() - 49);
                b[at] = (seed >> 24) as u8;
            }
            let _ = decode(&b);
        }
    }
}
