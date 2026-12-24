// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Compressed pixels of a DICOM file: the fragments of an image, one frame each or all together,
//! and what their own headers say.
//!
//! Translated, modified, from GDCM 3.0 as ITK 5.4.5 bundles it (`gdcmRLECodec`, `gdcmJPEGCodec`,
//! `gdcmJPEG2000Codec`; Copyright (c) 2006-2016 Mathieu Malaterre, 1993-2005 CREATIS).

use super::element::Fragments;
use super::image::Image;
use super::jpeg::Problem;
use super::pixel::{Colour, Format, Scalar};

/// Why the pixels of a file are not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    /// GDCM does not read them either.
    Broken,
    /// GDCM reads them; larmorx does not yet.
    NotYet(&'static str),
}

type Decoded = Result<Vec<u8>, Failure>;

/// What the header of a compressed stream says.
pub(super) struct Head {
    pub dims: [u32; 2],
    pub format: Format,
    pub colour: Colour,
}

fn parts<'b>(stream: &'b Fragments<'_>) -> impl Iterator<Item = &'b [u8]> {
    (stream.parts.iter()).map(|p| p.bytes().unwrap_or_default())
}

/// `RLECodec::Decode`: one fragment a frame, or all fragments of a single frame.
///
/// **ITK-154.** GDCM mixes the bytes of colours that take two bytes a sample. With `fix` they are
/// put together.
pub(super) fn run_lengths(image: &Image<'_>, stream: &Fragments<'_>, length: usize) -> Decoded {
    let format = &image.format;
    let one = |data: &[u8], length: usize| run_lengths_of_frame(data, format, length, image.fix);
    if !image.three {
        return one(&stream.joined(), length).ok_or(Failure::Broken);
    }
    let frames = image.dims[2] as usize;
    if stream.parts.len() != frames {
        return Err(Failure::Broken);
    }
    let mut out = Vec::with_capacity(length);
    for part in parts(stream) {
        let frame = one(part, length / frames);
        out.extend_from_slice(&frame.ok_or(Failure::Broken)?);
    }
    Ok(out)
}

/// `RLECodec::DecodeByStreams`: a segment for every byte of every sample, the highest byte first.
fn run_lengths_of_frame(data: &[u8], format: &Format, length: usize, fix: bool) -> Option<Vec<u8>> {
    let word = |i: usize| -> usize {
        let b = data
            .get(4 * i..4 * i + 4)
            .map_or([0; 4], |b| b.try_into().expect("four bytes"));
        u32::from_le_bytes(b) as usize
    };
    let segments = word(0);
    if data.len() < 64 || segments == 0 || word(1) != 64 {
        return None;
    }
    let each = length / segments;
    let mut bytes = Vec::with_capacity(length);
    let mut at = 64;
    for i in 0..segments {
        // The header names 15 segments at most.
        let start = if i < 15 { word(1 + i) } else { 0 };
        if start != 0 {
            at = start;
        }
        let end = bytes.len() + each;
        while bytes.len() < end {
            let run = *data.get(at)? as i8;
            at += 1;
            if run >= 0 {
                let n = run as usize + 1;
                let from = data.get(at..).unwrap_or_default();
                bytes.extend(from.iter().copied().chain(std::iter::repeat(0)).take(n));
                at += n;
            } else if run != i8::MIN {
                let value = data.get(at).copied().unwrap_or(0);
                at += 1;
                bytes.resize(bytes.len() + run.unsigned_abs() as usize + 1, value);
            }
        }
        if bytes.len() != end {
            return None;
        }
    }
    let wide = usize::from(format.allocated / 8).max(1);
    let samples = usize::from(format.samples);
    if segments == 1 {
        return Some(bytes);
    }
    if segments != wide * samples || !fix && wide > 1 && samples > 1 {
        return Some(as_gdcm(bytes, wide, samples));
    }
    let mut out = vec![0; bytes.len()];
    for (segment, plane) in bytes.chunks_exact(each).enumerate() {
        let (sample, byte) = (segment / wide, wide - 1 - segment % wide);
        for (p, v) in out.chunks_exact_mut(segments).zip(plane) {
            p[sample * wide + byte] = *v;
        }
    }
    Some(out)
}

/// `DoPaddedCompositePixelCode` and `DoPlanarConfiguration`: the bytes of a value from the halves
/// or quarters of the whole, then three samples from its thirds, byte by byte. With one sample a
/// pixel, or samples of one byte, that is the order they stand in.
fn as_gdcm(mut bytes: Vec<u8>, wide: usize, samples: usize) -> Vec<u8> {
    let together = |bytes: &[u8], parts: usize, highest_first: bool| -> Vec<u8> {
        let each = bytes.len() / parts;
        let part = |p: usize| if highest_first { parts - 1 - p } else { p };
        (0..each)
            .flat_map(|i| (0..parts).map(move |p| part(p) * each + i))
            .map(|at| bytes[at])
            .collect()
    };
    if wide == 2 || wide == 4 {
        bytes = together(&bytes, wide, true);
    }
    if samples == 3 {
        bytes = together(&bytes, 3, false);
    }
    bytes
}

/// `JPEGCodec::GetHeaderInfo`.
pub(super) fn jpeg_header(data: &[u8], own: Format) -> Option<Head> {
    let h = super::jpeg::read_header(data)?;
    let mut format = Format::of(match h.precision {
        0..=8 => Scalar::U8,
        9..=12 => Scalar::U12,
        _ => Scalar::U16,
    });
    format.signed = own.signed;
    format.set_stored(h.precision as u16);
    format.samples = h.samples as u16;
    Some(Head {
        dims: [h.width as u32, h.height as u32],
        format,
        colour: h.colour?,
    })
}

/// `JPEGCodec::Decode`: a stream for every frame, and whether one stood in several fragments.
///
/// **ITK-155.** DICOM lets it; GDCM gives up on it. With `fix` it is read.
pub(super) fn jpeg(
    image: &Image<'_>,
    stream: &Fragments<'_>,
    length: usize,
) -> Result<(Vec<u8>, bool), Failure> {
    let refused = matches!(
        image.colour,
        Colour::Hsv | Colour::Cmyk | Colour::YbrPartial420
    );
    if refused || image.format.allocated > 16 {
        return Err(Failure::Broken);
    }
    let mut out = Vec::with_capacity(length);
    let mut frame = Vec::new();
    let mut frames = 0;
    let mut split = false;
    for part in parts(stream) {
        if part.is_empty() {
            return Err(Failure::Broken);
        }
        let whole = if frame.is_empty() {
            super::jpeg::decode(part)
        } else {
            frame.extend_from_slice(part);
            super::jpeg::decode(&frame)
        };
        let (h, samples) = match whole {
            Ok(found) => found,
            Err(Problem::NotYet) => return Err(Failure::NotYet("this kind of JPEG")),
            // The rest of the frame stands in the next fragment.
            Err(Problem::Broken) if frames < image.dims[2] => {
                if frame.is_empty() {
                    frame = part.to_vec();
                }
                split = true;
                continue;
            }
            Err(Problem::Broken) => continue,
        };
        frame.clear();
        frames += 1;
        if [h.width as u32, h.height as u32] != image.dims[..2] {
            return Err(Failure::Broken);
        }
        // The codec is the one of the file's bits, or of the stream's where that cannot be.
        let own = u32::from(image.format.allocated);
        let codec = if h.lossless {
            own.max(h.precision)
        } else {
            h.precision
        };
        if codec <= 8 {
            out.extend(samples.iter().map(|v| *v as u8));
        } else {
            out.extend(samples.iter().flat_map(|v| v.to_le_bytes()));
        }
    }
    if out.len() < length {
        return Err(Failure::Broken);
    }
    out.truncate(length);
    Ok((out, split))
}

/// `JPEG2000Codec::GetHeaderInfo`.
pub(super) fn jpeg2000_header(_data: &[u8]) -> Option<Format> {
    None
}

pub(super) fn jpeg2000(_image: &Image<'_>, _stream: &Fragments<'_>, _length: usize) -> Decoded {
    Err(Failure::NotYet("JPEG 2000"))
}

pub(super) fn jpeg_ls(_image: &Image<'_>, _stream: &Fragments<'_>, _length: usize) -> Decoded {
    Err(Failure::NotYet("JPEG-LS"))
}
