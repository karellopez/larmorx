// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Where a file's frames lie and how each is decoded.

use std::io::{Seek, SeekFrom};

use larmorx_core::defects;
use larmorx_io::jpeg2000;

use super::lossless::{self, Place};
use super::{Load, Plan, Source, Stored, lossy, run_lengths};
use crate::code::Compression;
use crate::message::text;
use crate::nifti::{self, NiftiHeader};
use larmorx_io::jpeg_ls;

/// A decoded frame of a JPEG image.
struct Decoded {
    width: usize,
    height: usize,
    components: usize,
    bits: u32,
    values: Vec<u8>,
}

impl From<lossless::Picture> for Decoded {
    fn from(p: lossless::Picture) -> Decoded {
        Decoded {
            width: p.width,
            height: p.height,
            components: p.components,
            bits: p.bits,
            values: p.values,
        }
    }
}

/// The pieces of each frame: a new one begins with a JPEG image's first bytes.
fn begun(stored: &mut Stored, pieces: Vec<(u64, u64)>) -> Vec<Vec<(u64, u64)>> {
    let mut frames: Vec<Vec<(u64, u64)>> = Vec::new();
    for piece in pieces {
        let first = stored.at(piece.0, 8);
        let begins = [&b"\xff\xd8\xff"[..], b"\xff\x4f\xff\x51", b"\0\0\0\x0cjP  "]
            .iter()
            .any(|marker| first.starts_with(marker));
        match frames.last_mut() {
            Some(last) if !begins => last.push(piece),
            _ => frames.push(vec![piece]),
        }
    }
    frames
}

impl Load<'_> {
    /// Opens the file and finds its frames.
    pub(super) fn source(&mut self, plan: &Plan) -> Option<Source> {
        let d = self.d;
        if !self.prefs.newer_codecs() {
            // (FreeSurfer's build of the original has no decoder for these.)
            let message = match d.compression_scheme {
                Compression::JpegLs => "Software not compiled to decompress JPEG-LS DICOM images\n",
                Compression::Jpeg2000 => "Software not set up to decompress DICOM\n",
                _ => "",
            };
            if !message.is_empty() {
                self.log.out(text![message]);
                return None;
            }
        }
        let mut stored = match Stored::open(self.path) {
            Ok(stored) => stored,
            Err(_) => {
                self.log.error(match d.compression_scheme {
                    Compression::None => text!["Unable to open '", self.name, "'\n"],
                    Compression::JpegLossy => text!["Unable to find '", self.name, "'\n"],
                    Compression::JpegLossless => {
                        text!["Unable to load 0XC3 JPEG ", self.name, "\n"]
                    }
                    _ => text!["Unable to open ", self.name, "\n"],
                });
                return None;
            }
        };
        let jpeg = matches!(
            d.compression_scheme,
            Compression::JpegLossy
                | Compression::JpegLossless
                | Compression::Jpeg2000
                | Compression::JpegLs
        );
        if jpeg && self.notices.fix() {
            let all = self.items(&mut stored);
            if all.len() > plan.frames {
                let frames = begun(&mut stored, all);
                if frames.len() == plan.frames {
                    return Some(Source::Joined(stored, frames));
                }
            }
        }
        match d.compression_scheme {
            Compression::JpegLossy => self.lossy(stored, plan),
            Compression::JpegLossless => self.lossless(stored, plan),
            Compression::Jpeg2000 | Compression::JpegLs => self.newer(stored, plan),
            Compression::Rle => self.run_lengths(stored, plan),
            Compression::PmsctRle1 => self.philips(stored, plan),
            _ => self.plain(stored, plan),
        }
    }

    fn start(&self) -> i64 {
        i64::from(self.d.image_start)
    }

    fn plain(&mut self, mut stored: Stored, plan: &Plan) -> Option<Source> {
        let d = self.d;
        let bytes = plan.raw.image_bytes();
        let wanted = match d.bits_allocated {
            1 => bytes.div_ceil(8),
            12 => (bytes as f64 * 0.75).round() as usize,
            _ => bytes,
        };
        let start = self.start();
        // The original adds in 64 bits without a sign.
        let end = (wanted as u64).wrapping_add(start as u64);
        let colours = plan.raw.datatype == nifti::RGB24;
        if colours
            && d.photometric_interpretation.contains("YBR_FULL_422")
            && stored.len < end
            && start > 0
            && stored.len >= start as u64 + wanted as u64 / 3 * 2
            && plan.raw.dim[1] % 2 == 0
        {
            self.notices.add(
                &defects::DCM_28,
                "colours of which two pixels share one chrominance",
            );
            if self.notices.fix() {
                stored.file.seek(SeekFrom::Start(start as u64)).ok()?;
                return Some(Source::Halved(stored.file));
            }
        }
        if stored.len < end {
            self.log.out(text![
                "FileSize < (ImageSize+HeaderSize): ",
                stored.len,
                " < (",
                wanted,
                "+",
                start as u64,
                ") \n"
            ]);
            self.log.warning(text![
                "File not large enough to store image data: ",
                self.name,
                "\n"
            ]);
            return None;
        }
        if start < 0 {
            self.log.error(text![
                "Only loaded 0 of ",
                wanted,
                " bytes for ",
                self.name,
                "\n"
            ]);
            return None;
        }
        let start = start as u64;
        let mut words = false;
        if d.bits_allocated < 16 && !d.is_little_endian && start >= 12 {
            // Bytes stored as big-endian words: each pair of voxels is the other way round.
            let head = stored.at(start - 12, 12);
            if head[..6] == *b"\x7f\xe0\x00\x10OW" {
                self.notices.add(
                    &defects::DCM_37,
                    "voxels of one byte stored as big-endian words",
                );
                words = self.notices.fix();
            }
        }
        let mut bytes = |n: usize| {
            let mut all = stored.at(start, n as u64 + u64::from(words));
            if words {
                all.as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .for_each(|b| b.swap(0, 1));
            }
            all
        };
        match d.bits_allocated {
            1 => {
                self.one_bit();
                Some(Source::Bits(bytes(wanted)))
            }
            12 => {
                self.notices
                    .add(&defects::DCM_35, "voxels stored in twelve bits");
                Some(Source::Twelve(bytes(wanted)))
            }
            _ if words => Some(Source::Whole(bytes(wanted))),
            _ if self.volumes.is_some_and(|v| !v.stored.is_empty()) => {
                let stored_at = self.volumes.map(|v| v.stored.clone());
                Some(Source::Chosen(stored.file, stored_at.unwrap_or_default()))
            }
            _ => {
                stored.file.seek(SeekFrom::Start(start)).ok()?;
                Some(Source::Plain(stored.file))
            }
        }
    }

    fn one_bit(&mut self) {
        self.log.warning(text![
            "Support for images that allocate 1 bits is experimental\n"
        ]);
    }

    /// Where the compressed frames lie (`decode_JPEG_SOF_0XC3_stack`), each in an item of its own;
    /// `None`: fewer than `wanted`. With `jpeg`, items that do not begin as a JPEG image are passed
    /// over.
    fn pieces(
        &mut self,
        stored: &mut Stored,
        wanted: usize,
        jpeg: bool,
    ) -> Option<Vec<(u64, u64)>> {
        let first = self.start() - 8;
        let size = stored.len as i64 - first;
        let verbose = self.prefs.verbose != 0;
        let mut found = Vec::new();
        let mut at = 0i64;
        while found.len() < wanted && at + 10 < size && first + at >= 0 {
            let b = stored.at((first + at) as u64, 11);
            let word = |i: usize| {
                let b = [b[i], b[i + 1], b[i + 2], b[i + 3]];
                if self.d.is_little_endian {
                    i32::from_le_bytes(b)
                } else {
                    i32::from_be_bytes(b)
                }
            };
            let (tag, length) = (word(0), word(4));
            let end = at + 8 + i64::from(length);
            if verbose && jpeg {
                self.log.out(text![
                    "Frame ",
                    found.len() + 1,
                    " Tag ",
                    if tag == 0 {
                        "0".to_owned()
                    } else {
                        format!("{tag:#x}")
                    },
                    " length ",
                    length,
                    " end at ",
                    end + first,
                    "\n"
                ]);
            }
            if jpeg && b[8..] != [0xFF, 0xD8, 0xFF] {
                if verbose {
                    self.log.warning(text![
                        "JPEG signature 0xFFD8FF not found at offset ",
                        first,
                        " of ",
                        self.name,
                        "\n"
                    ]);
                }
            } else {
                found.push(((first + at + 8) as u64, length.max(0) as u64));
            }
            if end <= at {
                // The original goes round for ever, or before its memory.
                self.notices
                    .add(&defects::DCM_31, "a compressed frame of a negative length");
                break;
            }
            at = end;
        }
        if found.len() < wanted {
            self.log.out(if jpeg {
                text![
                    "Only found ",
                    found.len(),
                    " of ",
                    wanted,
                    " JPEG fragments. Please use dcmdjpeg or gdcmconv to uncompress data.\n"
                ]
            } else {
                text![
                    "Only found ",
                    found.len(),
                    " of ",
                    wanted,
                    " run-length fragments: ",
                    self.name,
                    "\n"
                ]
            });
            return None;
        }
        Some(found)
    }

    fn several(&mut self) {
        self.notices
            .add(&defects::DCM_26, "a compressed file of several frames");
    }

    fn lossy(&mut self, mut stored: Stored, plan: &Plan) -> Option<Source> {
        if stored.len as i64 - self.start() < 8 {
            self.log.error(text!["File too small '", self.name, "'\n"]);
            return None;
        }
        let mut pieces = vec![(self.start().max(0) as u64, 0)];
        if plan.frames > 1 {
            self.several();
            if self.notices.fix() {
                pieces = self.pieces(&mut stored, plan.frames, true)?;
            }
        }
        Some(Source::Pieces(stored, pieces))
    }

    /// JPEG 2000 and JPEG-LS.
    fn newer(&mut self, mut stored: Stored, plan: &Plan) -> Option<Source> {
        let (start, bytes) = (self.start(), i64::from(self.d.image_bytes));
        let long = stored.len as i64;
        if self.d.compression_scheme == Compression::JpegLs && (bytes < 1 || long < bytes + start) {
            self.log.out(text![
                "File not large enough to store JPEG-LS data: ",
                self.name,
                "\n"
            ]);
            return None;
        }
        if plan.frames > 1 {
            self.several();
        }
        if plan.frames > 1 && self.notices.fix() {
            let pieces = self.pieces(&mut stored, plan.frames, false)?;
            return Some(Source::Pieces(stored, pieces));
        }
        // (The original reads JPEG 2000 on to the file's end, JPEG-LS as far as its first piece tells.)
        let n = if self.d.compression_scheme == Compression::JpegLs {
            bytes as u64
        } else {
            0
        };
        Some(Source::Pieces(stored, vec![(start.max(0) as u64, n)]))
    }

    /// The pieces an encapsulated image lies in.
    fn items(&self, stored: &mut Stored) -> Vec<(u64, u64)> {
        let mut found = Vec::new();
        let mut at = self.start() - 8;
        while at >= 0 {
            let b = stored.at(at as u64, 8);
            if b.len() < 8 || b[..4] != [0xfe, 0xff, 0, 0xe0] {
                break;
            }
            let n = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
            if at as u64 + 8 + u64::from(n) > stored.len {
                break;
            }
            found.push((at as u64 + 8, u64::from(n)));
            at += 8 + i64::from(n);
        }
        found
    }

    fn lossless(&mut self, mut stored: Stored, plan: &Plan) -> Option<Source> {
        if self.d.image_bytes == 65536 {
            self.log.error(text![
                "One frame may span multiple fragments. SOFxC3 lossless JPEG. Please extract with dcmdjpeg or gdcmconv.\n"
            ]);
        }
        let verbose = self.prefs.verbose != 0;
        let start = self.start().max(0) as u64;
        // The original decodes the first frame to see whether it is all of them.
        let mut alone = self.notices.fix() && plan.frames == 1;
        let mut wanted = usize::try_from(plan.raw.dim[3]).unwrap_or(0);
        if self.notices.reproduce() || verbose {
            let data = stored.at(start, u64::MAX);
            let place = Place {
                file: self.name,
                at: self.start(),
                verbose,
            };
            let Some(p) = lossless::decode(&data, place, &mut self.log, &mut self.notices) else {
                self.undecoded();
                return None;
            };
            alone &= p.components == 1;
            if self.notices.reproduce() && wanted == p.components {
                let p = Decoded::from(p);
                let mut all = vec![0; plan.raw.image_bytes()];
                if p.values.len() != all.len() {
                    self.unlike(&p, &plan.raw);
                }
                let n = all.len().min(p.values.len());
                all[..n].copy_from_slice(&p.values[..n]);
                return Some(Source::Whole(all));
            }
        }
        if plan.frames > wanted {
            self.several();
            if self.notices.fix() {
                wanted = plan.frames;
            }
        }
        if alone {
            return Some(Source::Pieces(stored, vec![(start, 0)]));
        }
        let pieces = self.pieces(&mut stored, wanted, true)?;
        Some(Source::Pieces(stored, pieces))
    }

    fn undecoded(&mut self) {
        self.log.out(text![
            "Unable to decode JPEG. Please use dcmdjpeg to uncompress data.\n"
        ]);
    }

    /// A JPEG image that is not what its header says.
    fn unlike(&mut self, p: &Decoded, raw: &NiftiHeader) {
        self.notices.add(
            &defects::DCM_30,
            format!(
                "a JPEG image of {} x {} pixels, {} colours and {} bits in a file of {} x {}, {} and {}",
                p.width,
                p.height,
                p.components,
                p.bits,
                raw.dim[1],
                raw.dim[2],
                self.d.samples_per_pixel,
                self.d.bits_allocated
            ),
        );
    }

    /// The compressed bytes of a file whose image has a length; `named` as the original names them.
    fn run_bytes(&mut self, stored: &mut Stored, named: &str) -> Option<Vec<u8>> {
        let (n, start) = (i64::from(self.d.image_bytes), self.start());
        if n < 66 {
            self.log.error(text![
                n,
                " is not enough bytes for ",
                named,
                " compression '",
                self.name,
                "'\n"
            ]);
            return None;
        }
        if named != "RLE" {
            let weight = self
                .d
                .samples_per_pixel
                .wrapping_mul(self.d.bits_allocated / 8);
            if weight != 2 {
                self.log.error(text![
                    "PMSCT_RLE1 should be 16-bits per sample (please report on Github and use pmsct_rgb1).\n"
                ]);
                return None;
            }
        }
        if stored.len < 1 || (stored.len as i64) < i64::from((n + start) as i32) {
            self.log.out(text![
                "File not large enough to store image data: ",
                self.name,
                "\n"
            ]);
            return None;
        }
        let data = stored.at(start.max(0) as u64, n as u64);
        if (data.len() as i64) < n {
            self.log.error(text![
                "Only loaded ",
                data.len(),
                " of ",
                n,
                " bytes for ",
                self.name,
                "\n"
            ]);
            return None;
        }
        Some(data)
    }

    fn run_lengths(&mut self, mut stored: Stored, plan: &Plan) -> Option<Source> {
        if plan.frames > 1 {
            self.several();
            if self.notices.fix() {
                let pieces = self.pieces(&mut stored, plan.frames, false)?;
                return Some(Source::Pieces(stored, pieces));
            }
        }
        let data = self.run_bytes(&mut stored, "RLE")?;
        self.unpacked(&data, plan.raw.image_bytes())
            .map(Source::Whole)
    }

    /// DICOM's run lengths of `bytes` bytes.
    fn unpacked(&mut self, data: &[u8], bytes: usize) -> Option<Vec<u8>> {
        let d = self.d;
        let weight = i64::from(d.samples_per_pixel) * i64::from(d.bits_allocated / 8);
        let runs = run_lengths::packed(
            data,
            bytes,
            usize::try_from(weight).unwrap_or(0),
            d.samples_per_pixel != 1,
            d.is_little_endian,
        );
        match runs {
            Ok(runs) => {
                if runs.short {
                    self.notices
                        .add(&defects::DCM_34, "run lengths that end too soon");
                }
                Some(runs.values)
            }
            Err(message) => {
                self.log.error(text![message]);
                None
            }
        }
    }

    fn philips(&mut self, mut stored: Stored, plan: &Plan) -> Option<Source> {
        let data = self.run_bytes(&mut stored, "PMSCT_RLE1")?;
        let bytes = plan.raw.image_bytes();
        let runs = run_lengths::philips(&data, bytes);
        if bytes as i32 == self.d.image_bytes {
            // Not compressed, unless its bytes happen to decode to the image exactly.
            if runs.exact {
                self.notices.add(
                    &defects::DCM_27,
                    "run lengths as many as the image's own bytes",
                );
            }
            if !runs.exact || self.notices.reproduce() {
                return Some(Source::Whole(data));
            }
        }
        if runs.short {
            self.notices.add(
                &defects::DCM_34,
                "run lengths that end too soon or too late",
            );
        }
        Some(Source::Whole(runs.values))
    }

    fn jpeg_ls(&mut self, data: &[u8], room: usize) -> Option<Decoded> {
        let p = match jpeg_ls::decode(data, room) {
            Ok(p) => p,
            Err(failed) => {
                self.log.out(text![match failed {
                    jpeg_ls::Failed::Header => "CharLS failed to read header.\n",
                    jpeg_ls::Failed::Image => "CharLS failed to read image.\n",
                }]);
                return None;
            }
        };
        let mut values = p.values;
        if p.planes && p.components == 3 && p.bits <= 8 {
            // The original takes planes for triplets unless the file calls its colours planar.
            self.notices.add(
                &defects::DCM_29,
                "a JPEG-LS image that holds each colour by itself",
            );
            if self.notices.fix() {
                let n = values.len() / 3;
                values = (0..n * 3).map(|i| values[i % 3 * n + i / 3]).collect();
            }
        }
        if self.d.is_signed && (9..16).contains(&p.bits) {
            self.with_sign(&mut values, p.bits);
        }
        Some(Decoded {
            width: p.width,
            height: p.height,
            components: p.components,
            bits: p.bits.next_multiple_of(8),
            values,
        })
    }

    /// JPEG-LS keeps the bits of numbers below 0 without telling that they are such.
    fn with_sign(&mut self, values: &mut [u8], bits: u32) {
        let unused = 16 - bits;
        let mut below = false;
        for b in values.as_chunks_mut::<2>().0 {
            let v = i16::from_le_bytes(*b) << unused >> unused;
            below |= v < 0;
            if self.notices.fix() {
                *b = v.to_le_bytes();
            }
        }
        if below && bits != 12 {
            // (Twelve bits are set right in the whole image.)
            self.notices
                .add(&defects::DCM_126, "values below 0 in a JPEG-LS image");
        }
    }

    /// Its colours come one plane after the other.
    fn jpeg_2000(&mut self, data: &[u8]) -> Option<Decoded> {
        let stream = if data.starts_with(&[0xff, 0x4f, 0xff, 0x51]) {
            Ok(data)
        } else {
            jpeg2000::codestream_of(data).map(|(stream, _)| stream)
        };
        let stream = stream.and_then(|stream| jpeg2000::read_size(stream).map(|_| stream));
        let Ok(stream) = stream else {
            self.log.error(text![
                "OpenJPEG failed to read the header ",
                self.name,
                " (offset ",
                self.d.image_start,
                ")\n"
            ]);
            return None;
        };
        // (A codestream without its end was cut.)
        let Some(p) = jpeg2000::decode(stream).ok().filter(|p| p.ended) else {
            self.log.error(text![
                "OpenJPEG j2k_to_image failed to decode ",
                self.name,
                "\n"
            ]);
            return None;
        };
        let first = p.planes.first()?;
        let (bits, signed) = (first.precision.bits, first.precision.signed);
        let alike = p.planes.iter().all(|plane| {
            plane.precision == first.precision
                && (plane.width, plane.height) == (first.width, first.height)
        });
        let n = p.planes.len();
        if !alike || ![1, 3].contains(&n) || (n == 3 && bits != 8) || !(1..=16).contains(&bits) {
            self.log.out(text![
                "jpeg decode failure w*h ",
                first.width,
                "*",
                first.height,
                " bpp ",
                bits.div_ceil(8),
                " sgnd ",
                signed,
                " components ",
                n,
                " OpenJPEG=2.3.0\n"
            ]);
            return None;
        }
        if signed && bits <= 8 {
            self.log.error(text!["Signed 8-bit DICOM?\n"]);
            return None;
        }
        let all = p.planes.iter().flat_map(|plane| &plane.values);
        let values = if bits > 8 {
            all.flat_map(|&v| (v as u16).to_le_bytes()).collect()
        } else {
            all.map(|&v| v as u8).collect()
        };
        Some(Decoded {
            width: first.width,
            height: first.height,
            components: n,
            bits: bits.next_multiple_of(8),
            values,
        })
    }

    /// Decodes one frame that lies at `at` in the file.
    pub(super) fn decoded(
        &mut self,
        data: &[u8],
        at: u64,
        raw: &NiftiHeader,
        out: &mut [u8],
    ) -> Option<()> {
        let picture = match self.d.compression_scheme {
            Compression::Rle => {
                out.copy_from_slice(&self.unpacked(data, out.len())?);
                return Some(());
            }
            Compression::JpegLossless => {
                let place = Place {
                    file: self.name,
                    at: at as i64,
                    verbose: false,
                };
                match lossless::decode(data, place, &mut self.log, &mut self.notices) {
                    Some(p) => Decoded::from(p),
                    None => {
                        self.undecoded();
                        return None;
                    }
                }
            }
            Compression::Jpeg2000 => self.jpeg_2000(data)?,
            Compression::JpegLs => self.jpeg_ls(data, out.len())?,
            _ => match lossy::decode(data, self.notices.fix()) {
                Ok((p, rgb)) => {
                    if rgb {
                        self.notices.add(
                            &defects::DCM_40,
                            "a lossy JPEG image that holds red, green and blue",
                        );
                    }
                    Decoded {
                        width: p.width,
                        height: p.height,
                        components: p.components,
                        bits: 8,
                        values: p.values,
                    }
                }
                Err(_) => {
                    self.log.error(text!["Unable to decode JPEG image.\n"]);
                    return None;
                }
            },
        };
        let size = [picture.width, picture.height, picture.components].map(|n| n as i64);
        let told = [
            i64::from(raw.dim[1]),
            i64::from(raw.dim[2]),
            i64::from(self.d.samples_per_pixel),
        ];
        let wide = i32::from(raw.bitpix) / self.d.samples_per_pixel.max(1);
        if size == told && picture.bits as i32 == wide {
            out.copy_from_slice(&picture.values);
            return Some(());
        }
        self.unlike(&picture, raw);
        if self.notices.fix() && size == told && picture.bits == 8 && wide == 16 {
            for (to, v) in out.as_chunks_mut::<2>().0.iter_mut().zip(&picture.values) {
                to.copy_from_slice(&[*v, 0]);
            }
            return Some(());
        }
        if self.notices.fix() {
            self.log.error(text![
                "The JPEG image is not what its header says (",
                size[0],
                " x ",
                size[1],
                " pixels of ",
                size[2],
                " times ",
                picture.bits,
                " bits, not ",
                told[0],
                " x ",
                told[1],
                " of ",
                told[2],
                " times ",
                wide,
                "): ",
                self.name,
                "\n"
            ]);
            return None;
        }
        let n = out.len().min(picture.values.len());
        out[..n].copy_from_slice(&picture.values[..n]);
        out[n..].fill(0);
        Some(())
    }
}
