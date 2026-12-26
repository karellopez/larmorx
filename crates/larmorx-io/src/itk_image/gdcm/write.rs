// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Writing DICOM: `GDCMImageIO::Write` over GDCM's `ImageWriter`, `PixmapWriter` and `ImageHelper`.
//!
//! One slice becomes a secondary capture, several a multi-frame one (gray bytes, gray words or colours), gray pictures in
//! lossless JPEG 2000, one codestream a frame, colours as they are. A file of one slice holds neither its position nor its
//! direction (**ITK-135**); of several, both stand in the functional groups.
//!
//! What GDCM makes anew in every run is the same in every run here: the four identifiers are UUIDs of the image itself under
//! the root the standard gives them (2.25), and the study's date and time, which the standard lets be empty, are.
//!
//! # Defects (D13)
//!
//! - **ITK-164**: a series is written as one volume whose frames are every `n`-th slice of the series.
//! - **ITK-165**: the slices' positions run along the cross product of the first two axes: the other way where the image's
//!   axes are left-handed (LAS and every other such NIfTI file).
//! - **ITK-167**: a slice of 32-bit integers is written in JPEG 2000, which no reader of GDCM's takes in 32 bits, ITK's own
//!   among them; and OpenJPEG's arithmetic does not hold them: unsigned ones are half the range off, signed ones beyond 2²⁵
//!   without their highest bits. Such a slice is written as it is, without compression.
//! - **ITK-166**: a picture whose code is longer than four bytes a pixel, as that of a few pixels is, is refused.

use rayon::prelude::*;

use larmorx_core::defects::{self, Notices};

use super::super::{
    Component, Image, Pixel, Result, axis_aligned, failed, unsupported, write_file,
};
use super::FORMAT;
use crate::jpeg2000::{self, Shape, Writer};

const SECONDARY_CAPTURE: &str = "1.2.840.10008.5.1.4.1.1.7";
const JPEG2000_LOSSLESS: &str = "1.2.840.10008.1.2.4.90";
const IMPLICIT: &str = "1.2.840.10008.1.2";
const EXPLICIT: &str = "1.2.840.10008.1.2.1";
/// GDCM's own identifier with ITK's letters.
const IMPLEMENTATION: &str = "1.2.826.0.1.3680043.2.1143.107.104.103.115.3.0.24.111.124.113";

/// A data set as it is written.
struct Out {
    bytes: Vec<u8>,
    /// Whether every element names its type (`Explicit VR`).
    explicit: bool,
}

impl Out {
    fn new(explicit: bool) -> Self {
        Out {
            bytes: Vec::new(),
            explicit,
        }
    }

    fn tag(&mut self, (group, element): (u16, u16)) {
        self.bytes.extend_from_slice(&group.to_le_bytes());
        self.bytes.extend_from_slice(&element.to_le_bytes());
    }

    fn start(&mut self, tag: (u16, u16), vr: &[u8; 2], length: u32) {
        self.tag(tag);
        if !self.explicit {
            self.bytes.extend_from_slice(&length.to_le_bytes());
            return;
        }
        self.bytes.extend_from_slice(vr);
        if matches!(vr, b"OB" | b"OW" | b"SQ") {
            self.bytes.extend_from_slice(&[0, 0]);
            self.bytes.extend_from_slice(&length.to_le_bytes());
        } else {
            self.bytes.extend_from_slice(&(length as u16).to_le_bytes());
        }
    }

    fn put(&mut self, tag: (u16, u16), vr: &[u8; 2], value: &[u8]) {
        self.start(tag, vr, value.len().next_multiple_of(2) as u32);
        self.bytes.extend_from_slice(value);
        if value.len() % 2 == 1 {
            // An identifier and bytes end with a zero, text with a blank.
            self.bytes
                .push(if matches!(vr, b"UI" | b"OB") { 0 } else { b' ' });
        }
    }

    fn number(&mut self, tag: (u16, u16), value: usize) {
        self.put(tag, b"US", &(value as u16).to_le_bytes());
    }

    fn decimals(&mut self, tag: (u16, u16), values: &[f64]) {
        let text: Vec<String> = values.iter().map(|v| decimal(*v)).collect();
        self.put(tag, b"DS", text.join("\\").as_bytes());
    }

    /// A sequence of items, every length left open.
    fn sequence(&mut self, tag: (u16, u16), items: usize, mut item: impl FnMut(&mut Self, usize)) {
        self.start(tag, b"SQ", u32::MAX);
        for k in 0..items {
            self.delimiter(0xe000, u32::MAX);
            item(self, k);
            self.delimiter(0xe00d, 0);
        }
        self.delimiter(0xe0dd, 0);
    }

    fn delimiter(&mut self, element: u16, length: u32) {
        self.tag((0xfffe, element));
        self.bytes.extend_from_slice(&length.to_le_bytes());
    }
}

/// A number as GDCM writes it into a decimal string of 16 characters (`x16printf`).
fn decimal(value: f64) -> String {
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let size = 16 - sign.len() as i32;
    let text = format!("{:.16e}", value.abs());
    let (mantissa, exponent) = text.split_once('e').expect("an exponent");
    let exponent: i32 = exponent.parse().expect("a number");
    let digits = mantissa.replace('.', "");
    // The first `n` digits, rounded; a text of its own where every one of them was 9.
    let rounded = |n: i32| -> std::result::Result<String, String> {
        let n = n.max(0) as usize;
        if n >= digits.len() {
            return Ok(digits.clone());
        }
        let mut kept = digits.as_bytes()[..n].to_vec();
        if digits.as_bytes()[n] >= b'5' {
            match kept.iter().rposition(|d| *d != b'9') {
                Some(k) => {
                    kept[k] += 1;
                    kept[k + 1..].fill(b'0');
                }
                None => {
                    return Err(match exponent + 1 {
                        -2 => ".01".into(),
                        -1 => ".1".into(),
                        0 => "1.".into(),
                        1 => "10".into(),
                        2 => "100".into(),
                        e => format!("1e{e}"),
                    });
                }
            }
        }
        Ok(String::from_utf8(kept).expect("digits"))
    };
    // Cut to the room there is (the digits were rounded for one more), without zeros at the end.
    let clean = |mut s: String| -> String {
        s.truncate(size as usize);
        s.truncate(s.trim_end_matches('0').len().max(1));
        if s.ends_with('.') {
            s.pop();
        }
        s
    };
    let body = if exponent >= size || exponent < -3 {
        let power = format!("e{exponent}");
        rounded(size - 1 - power.len() as i32)
            .map(|d| clean(format!("{}.{}", &d[..1], &d[1..])) + &power)
    } else if exponent >= size - 2 {
        rounded(exponent + 1)
    } else if exponent >= 0 {
        rounded(size - 1).map(|d| {
            let whole = exponent as usize + 1;
            clean(format!("{}.{}", &d[..whole], &d[whole..]))
        })
    } else {
        rounded(size + 1 + exponent)
            .map(|d| clean(format!(".{}{d}", "0".repeat((-1 - exponent) as usize))))
    };
    sign.to_owned() + &body.unwrap_or_else(|own| own)
}

/// The identifiers of an image, its study, its series and its place: UUIDs (version 8: a hash) under the standard's root for
/// them, 2.25.
fn identifiers(image: &Image<'_>) -> [String; 4] {
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    let start: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    let eat = |h: u128, bytes: &[u8]| {
        bytes
            .iter()
            .fold(h, |h, b| (h ^ u128::from(*b)).wrapping_mul(PRIME))
    };
    let g = image.geometry;
    let mut h = eat(
        start,
        &[image.components as u8, image.component.size() as u8],
    );
    for n in &g.size {
        h = eat(h, &(*n as u64).to_le_bytes());
    }
    for v in g
        .spacing
        .iter()
        .chain(&g.origin)
        .chain(g.direction.iter().flatten())
    {
        h = eat(h, &v.to_le_bytes());
    }
    // The voxels in pieces, whose order counts.
    let pieces: Vec<u128> = (image.data.par_chunks(1 << 16).map(|p| eat(start, p))).collect();
    for p in pieces {
        h = eat(h, &p.to_le_bytes());
    }
    [0u8, 1, 2, 3].map(|which| {
        let h = eat(h, &[which]) & !(0xf << 76) & !(0x3 << 62) | 0x8 << 76 | 0x2 << 62;
        format!("2.25.{h}")
    })
}

/// Where the frames of a picture lie.
struct Place {
    axes: [[f64; 3]; 2],
    origin: [f64; 3],
    spacing: [f64; 3],
}

impl Place {
    /// `DirectionCosines::IsValid`.
    fn is_valid(&self) -> bool {
        let dot = |a: &[f64; 3], b: &[f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let [x, y] = &self.axes;
        [dot(x, x) - 1.0, dot(y, y) - 1.0, dot(x, y)]
            .iter()
            .all(|v| v.abs() < 1e-3)
    }

    /// The unit vector along which the slices follow each other.
    fn normal(&self) -> [f64; 3] {
        let [x, y] = &self.axes;
        let z = [
            x[1] * y[2] - x[2] * y[1],
            x[2] * y[0] - x[0] * y[2],
            x[0] * y[1] - x[1] * y[0],
        ];
        let den = (z[0] * z[0] + z[1] * z[1] + z[2] * z[2]).sqrt();
        if den == 0.0 { z } else { z.map(|v| v / den) }
    }
}

pub(in super::super) fn write(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    // `gggg|eeee`: an element of the DICOM file the image was read from.
    let is_tag = |k: &[u8]| {
        k.len() == 9
            && k.iter().enumerate().all(|(i, c)| {
                if i == 4 {
                    *c == b'|'
                } else {
                    c.is_ascii_hexdigit()
                }
            })
    };
    if image.meta.dictionary.iter().any(|(k, _)| is_tag(k)) {
        return unsupported(format!(
            "{name}: writing a DICOM file with the elements of another is not supported yet"
        ));
    }
    let g = image.geometry;
    let (bits, signed) = match image.component {
        Component::U8 => (8, false),
        Component::I8 => (8, true),
        Component::U16 => (16, false),
        Component::I16 => (16, true),
        Component::U32 => (32, false),
        Component::I32 => (32, true),
        Component::F32 | Component::F64 => {
            return failed(
                FORMAT,
                "A Floating point buffer was passed but the stored pixel type was not specified.\
                 This is currently not supported",
            );
        }
        _ => return failed(FORMAT, "DICOM does not support this component type"),
    };
    let colour = match image.components {
        1 => false,
        3 if image.pixel == Pixel::Rgb => true,
        _ => return failed(FORMAT, "DICOM does not support this component type"),
    };
    if colour && image.compress {
        return unsupported(format!(
            "{name}: colours in compressed DICOM files are not supported yet"
        ));
    }

    // GDCM knows three dimensions; ITK gives it no third component of a series' axes and origin.
    let three = g.ndim == 3;
    let axis = |k: usize| {
        [
            g.direction[0][k],
            g.direction[1][k],
            if three { g.direction[2][k] } else { 0.0 },
        ]
    };
    let at = image.origin();
    let mut place = Place {
        axes: [axis(0), axis(1)],
        origin: [at[0], at[1], if three { at[2] } else { 0.0 }],
        spacing: [
            g.spacing[0],
            g.spacing[1],
            g.spacing.get(2).copied().unwrap_or(1.0),
        ],
    };
    if !place.is_valid() {
        return failed(
            FORMAT,
            "Invalid direction cosines, non-orthogonal or unit length.",
        );
    }
    let (w, h) = (g.size[0], g.size[1]);
    let slices = g.size.get(2).copied().unwrap_or(1);
    let volumes: usize = g.size.iter().skip(3).product();
    if volumes > 1 {
        let what = format!("'{name}': a DICOM file holds one volume, and the image has {volumes}");
        if notices.fix() {
            notices.add(
                &defects::ITK_164,
                format!("{what}: an error; ITK mixes their slices"),
            );
            return failed(
                FORMAT,
                format!("such a file holds one volume and the image has {volumes}"),
            );
        }
        notices.add(
            &defects::ITK_164,
            format!("{what}: every {volumes}th slice is written, as ITK does"),
        );
    }
    if slices > 1 && !(bits == 8 && !signed || bits == 16 && !signed && !colour) {
        // No multi-frame secondary capture of the kind.
        return failed(FORMAT, "DICOM does not support this component type");
    }

    // The slices in the order they are written.
    let mut backwards = false;
    if slices > 1 && three {
        let normal = place.normal();
        let along: f64 = (0..3).map(|i| normal[i] * g.direction[i][2]).sum();
        if along < 0.0 {
            let what = format!("'{name}': the image's axes are left-handed");
            if notices.fix() {
                notices.add(
                    &defects::ITK_165,
                    format!("{what}: the slices are written from the last to the first, each at its place; ITK's positions run the other way"),
                );
                backwards = true;
                for (i, v) in place.origin.iter_mut().enumerate() {
                    *v += g.direction[i][2] * g.spacing[2] * (slices - 1) as f64;
                }
            } else {
                notices.add(
                    &defects::ITK_165,
                    format!("{what}: the slices' positions run the other way, as in ITK"),
                );
            }
        }
    }
    let one = w * h * image.components * image.component.size();
    // GDCM takes the frames a slices' share of all bytes apart.
    let step = one * volumes;
    let slice = |k: usize| -> &[u8] {
        let k = if backwards { slices - 1 - k } else { k };
        &image.data[k * step..][..one]
    };
    if slices == 1 && !axis_aligned(g) {
        notices.add(
            &defects::ITK_135,
            format!("'{name}' does not hold the image's direction: a DICOM file of one slice has no place for it"),
        );
    }

    let class = match (slices > 1, colour, bits) {
        (false, ..) => SECONDARY_CAPTURE.to_owned(),
        (true, true, _) => format!("{SECONDARY_CAPTURE}.4"),
        (true, false, 8) => format!("{SECONDARY_CAPTURE}.2"),
        (true, false, _) => format!("{SECONDARY_CAPTURE}.3"),
    };
    let [instance, study, series, frame] = identifiers(image);

    let shape = Shape {
        size: (w, h),
        components: 1,
        bits,
        signed,
    };
    let frames = if image.compress {
        compressed(
            name,
            (0..slices).into_par_iter().map(slice),
            shape,
            step,
            notices,
        )?
    } else {
        None
    };

    let mut out = Out::new(image.compress);
    out.put((0x0008, 0x0016), b"UI", class.as_bytes());
    out.put((0x0008, 0x0018), b"UI", instance.as_bytes());
    out.put((0x0008, 0x0020), b"DA", b"");
    out.put((0x0008, 0x0030), b"TM", b"");
    out.put((0x0008, 0x0050), b"SH", b"");
    out.put((0x0008, 0x0060), b"CS", b"OT");
    if slices == 1 {
        out.put((0x0008, 0x0064), b"CS", b"WSD ");
    }
    out.put((0x0008, 0x0090), b"PN", b"");
    out.put((0x0010, 0x0010), b"PN", b"");
    out.put((0x0010, 0x0020), b"LO", b"");
    out.put((0x0010, 0x0030), b"DA", b"");
    out.put((0x0010, 0x0040), b"CS", b"");
    if slices == 1 {
        out.decimals((0x0018, 0x2010), &[place.spacing[1], place.spacing[0]]);
    }
    out.put((0x0020, 0x000d), b"UI", study.as_bytes());
    out.put((0x0020, 0x000e), b"UI", series.as_bytes());
    out.put((0x0020, 0x0010), b"SH", b"");
    out.put((0x0020, 0x0011), b"IS", b"");
    out.put((0x0020, 0x0013), b"IS", b"");
    if slices == 1 {
        out.put((0x0020, 0x0020), b"CS", b"");
    }
    out.put((0x0020, 0x0052), b"UI", frame.as_bytes());
    out.number((0x0028, 0x0002), image.components);
    out.put(
        (0x0028, 0x0004),
        b"CS",
        if colour { b"RGB" } else { b"MONOCHROME2" },
    );
    if colour {
        out.number((0x0028, 0x0006), 0);
    }
    const PER_FRAME: (u16, u16) = (0x5200, 0x9230);
    if slices > 1 {
        out.put((0x0028, 0x0008), b"IS", slices.to_string().as_bytes());
        // The frames follow the functional groups.
        out.put((0x0028, 0x0009), b"AT", &[0x00, 0x52, 0x30, 0x92]);
    }
    out.number((0x0028, 0x0010), h);
    out.number((0x0028, 0x0011), w);
    out.number((0x0028, 0x0100), bits as usize);
    out.number((0x0028, 0x0101), bits as usize);
    out.number((0x0028, 0x0102), bits as usize - 1);
    out.number((0x0028, 0x0103), usize::from(signed));
    if !colour {
        out.decimals((0x0028, 0x1052), &[0.0]);
        out.decimals((0x0028, 0x1053), &[1.0]);
        out.put((0x0028, 0x1054), b"LO", b"US");
    }
    if slices > 1 {
        out.sequence((0x5200, 0x9229), 1, |out, _| {
            out.sequence((0x0020, 0x9116), 1, |out, _| {
                out.decimals((0x0020, 0x0037), place.axes.as_flattened());
            });
            out.sequence((0x0028, 0x9110), 1, |out, _| {
                out.decimals((0x0018, 0x0088), &[place.spacing[2].abs()]);
                out.decimals((0x0028, 0x0030), &[place.spacing[1], place.spacing[0]]);
            });
        });
        let normal = place.normal();
        out.sequence(PER_FRAME, slices, |out, k| {
            let position: [f64; 3] =
                std::array::from_fn(|j| place.origin[j] + normal[j] * k as f64 * place.spacing[2]);
            out.sequence((0x0020, 0x9113), 1, |out, _| {
                out.decimals((0x0020, 0x0032), &position);
            });
        });
    }
    if let Some(frames) = &frames {
        out.start((0x7fe0, 0x0010), b"OB", u32::MAX);
        out.delimiter(0xe000, 0);
        for f in frames {
            out.delimiter(0xe000, f.len().next_multiple_of(2) as u32);
            out.bytes.extend_from_slice(f);
            if f.len() % 2 == 1 {
                out.bytes.push(0);
            }
        }
        out.delimiter(0xe0dd, 0);
    } else {
        let length = one * slices;
        let vr = if bits == 8 { b"OB" } else { b"OW" };
        out.start((0x7fe0, 0x0010), vr, length.next_multiple_of(2) as u32);
        (0..slices).for_each(|k| out.bytes.extend_from_slice(slice(k)));
        if length % 2 == 1 {
            out.bytes.push(0);
        }
    }

    let mut meta = Out::new(true);
    meta.put((0x0002, 0x0001), b"OB", &[0, 1]);
    meta.put((0x0002, 0x0002), b"UI", class.as_bytes());
    meta.put((0x0002, 0x0003), b"UI", instance.as_bytes());
    let syntax = match (&frames, image.compress) {
        (Some(_), _) => JPEG2000_LOSSLESS,
        (None, true) => EXPLICIT,
        (None, false) => IMPLICIT,
    };
    meta.put((0x0002, 0x0010), b"UI", syntax.as_bytes());
    meta.put((0x0002, 0x0012), b"UI", IMPLEMENTATION.as_bytes());
    meta.put((0x0002, 0x0013), b"SH", b"GDCM 3.0.24");
    meta.put((0x0002, 0x0016), b"AE", b"GDCM/ITK 5.4.5");
    let mut head = Out::new(true);
    head.bytes.resize(128, 0);
    head.bytes.extend_from_slice(b"DICM");
    head.put(
        (0x0002, 0x0000),
        b"UL",
        &(meta.bytes.len() as u32).to_le_bytes(),
    );
    write_file(
        std::path::Path::new(name),
        FORMAT,
        &[&head.bytes, &meta.bytes, &out.bytes],
    )
}

/// The slices in lossless JPEG 2000; `None` where they are better written as they are (ITK-167). `given` is how many bytes
/// GDCM takes for a slice.
fn compressed<'a>(
    name: &str,
    slices: impl ParallelIterator<Item = &'a [u8]>,
    shape: Shape,
    given: usize,
    notices: &mut Notices,
) -> Result<Option<Vec<Vec<u8>>>> {
    if shape.bits == 32 {
        let what = format!("'{name}': voxels of 32 bits");
        if notices.fix() {
            notices.add(
                &defects::ITK_167,
                format!("{what} are written without compression; ITK's own reader refuses its files of them"),
            );
            return Ok(None);
        }
        notices.add(
            &defects::ITK_167,
            format!("{what}: a file ITK's own reader refuses, as ITK writes it"),
        );
    }
    let frames = slices
        .map(|data| codestream(name, data, shape))
        .collect::<Result<Vec<_>>>()?;
    let (w, h) = shape.size;
    // GDCM refuses a longer code than the first; one longer than the second overwrites its memory.
    let room = (w * h * 4).min(given * 2);
    if w.min(h) < 2 || frames.iter().any(|f| f.len() > room) {
        let what = format!("'{name}': the code of so small a picture has no room in GDCM");
        notices.add(
            &defects::ITK_166,
            format!("{what}, which refuses it or crashes"),
        );
        if notices.reproduce() {
            return failed(
                FORMAT,
                "Could not change the Transfer Syntax for Compression",
            );
        }
    }
    Ok(Some(frames))
}

fn codestream(name: &str, data: &[u8], shape: Shape) -> Result<Vec<u8>> {
    let samples: Vec<i32> = match (shape.bits, shape.signed) {
        (8, false) => data.iter().map(|v| i32::from(*v)).collect(),
        (8, true) => data.iter().map(|v| i32::from(*v as i8)).collect(),
        (16, false) => (data.as_chunks::<2>().0.iter())
            .map(|b| i32::from(u16::from_le_bytes(*b)))
            .collect(),
        (16, true) => (data.as_chunks::<2>().0.iter())
            .map(|b| i32::from(i16::from_le_bytes(*b)))
            .collect(),
        _ => (data.as_chunks::<4>().0.iter())
            .map(|b| i32::from_le_bytes(*b))
            .collect(),
    };
    jpeg2000::encode(&samples, shape, Writer::Gdcm)
        .or_else(|e| failed(FORMAT, format!("{name}: {}", e.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_strings_have_sixteen_characters() {
        for (v, text) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.5, "1.5"),
            (1.2, "1.2"),
            (-12.25, "-12.25"),
            (0.1, ".1"),
            (0.955_336_489_125_606, ".955336489125606"),
            (-0.295_520_206_661_339_6, "-.29552020666134"),
            (1.0 / 3.0, ".333333333333333"),
            (1.0e-5 / 3.0, "3.33333333333e-6"),
            (0.999_999_999_999_999_9, ".999999999999999"),
            (123_456_789.123_456_79, "123456789.123457"),
            (1.0e20, "1e20"),
            (2.0e15 / 3.0, "666666666666667"),
        ] {
            assert_eq!(decimal(v), text, "{v:e}");
            assert!(text.len() <= 16);
        }
    }
}
