// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Where a file's frames lie and how each is decoded.

use std::io::{Seek, SeekFrom};

use larmorx_core::defects;

use super::lossless::{self, Place};
use super::{Load, Plan, Source, Stored, lossy, run_lengths};
use crate::code::Compression;
use crate::message::text;
use crate::nifti::{self, NiftiHeader};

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

impl Load<'_> {
    /// Opens the file and finds its frames.
    pub(super) fn source(&mut self, plan: &Plan) -> Option<Source> {
        let d = self.d;
        match d.compression_scheme {
            Compression::JpegLs => {
                self.log.out(text![
                    "Software not compiled to decompress JPEG-LS DICOM images\n"
                ]);
                return None;
            }
            Compression::Jpeg2000 => {
                self.log
                    .out(text!["Software not set up to decompress DICOM\n"]);
                return None;
            }
            _ => {}
        }
        let stored = match Stored::open(self.path) {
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
        match d.compression_scheme {
            Compression::JpegLossy => self.lossy(stored, plan),
            Compression::JpegLossless => self.lossless(stored, plan),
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
