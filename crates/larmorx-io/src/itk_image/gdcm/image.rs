// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The image of a DICOM file: what GDCM makes of its elements before its pixels are read, and the
//! pixels themselves.
//!
//! Translated, modified, from GDCM 3.0 as ITK 5.4.5 bundles it (`gdcmPixmapReader`,
//! `gdcmImageReader`, `gdcmBitmap`, `gdcmPixmap`, `gdcmOverlay`, `gdcmRAWCodec`, `gdcmRLECodec`,
//! `gdcmImageChangePlanarConfiguration`; Copyright (c) 2006-2016 Mathieu Malaterre, 1993-2005
//! CREATIS).

use larmorx_core::defects::{self, Defect};

use super::codecs;
use super::element::{DataSet, Element, Value};
use super::file::File;
use super::geometry::{self, short};
use super::pixel::{self, Colour, Format, Palette, Scalar};
use super::storage::{CLASSES, Storage};
use super::stream::{Fault, Parsed};
use super::vr::{Syntax, Tag, Vr};

/// `gdcm::Image`, with the file it was read from.
#[derive(Clone, Debug)]
pub(super) struct Image<'a> {
    pub file: File<'a>,
    pub storage: Option<Storage>,
    /// How the pixels are written.
    pub syntax: Syntax,
    pub dims: [u32; 3],
    pub three: bool,
    pub format: Format,
    pub colour: Colour,
    /// The samples of a pixel stand in planes (`PlanarConfiguration`).
    pub planar: bool,
    pub palette: Palette,
    /// An overlay stands in bits of the pixels.
    overlaid: bool,
    /// Whether GDCM's defects are corrected, and those met in the pixels.
    pub fix: bool,
    pub remarks: Vec<(&'static Defect, &'static str)>,
    pub spacing: [f64; 3],
    pub origin: [f64; 3],
    pub cosines: [f64; 6],
    pub intercept: f64,
    pub slope: f64,
}

impl<'a> Image<'a> {
    /// `PixmapReader::Read` and `ImageReader::ReadImage`: `None` where GDCM does not take the file
    /// for an image.
    pub fn of(file: File<'a>) -> Parsed<Option<Image<'a>>> {
        let is_image = |s: Option<Storage>| {
            s.is_some_and(|s| CLASSES.iter().any(|c| c.storage == s && c.image))
        };
        let in_meta = file.meta_storage();
        if is_image(in_meta) {
            return Self::read(file);
        }
        let in_data = file.data_storage();
        let Some(class) = in_data else {
            if in_meta == Some(Storage::MediaStorageDirectoryStorage) {
                return Ok(None);
            }
            if file.syntax == Some(Syntax::ImplicitBigAcrNema) || file.meta.0.is_empty() {
                return Self::read_acr_nema(file);
            }
            return if file.storage().is_some() {
                Self::read(file)
            } else {
                Ok(None)
            };
        };
        if in_meta != in_data && (is_image(Some(class)) || is_image(file.storage())) {
            return Self::read(file);
        }
        Ok(None)
    }

    fn new(file: File<'a>) -> Parsed<Self> {
        Ok(Image {
            storage: file.storage(),
            syntax: file.syntax.ok_or(Fault::Other)?,
            file,
            dims: [0, 0, 1],
            three: false,
            format: Format::default(),
            colour: Colour::Monochrome2,
            planar: false,
            palette: Palette::default(),
            overlaid: false,
            fix: false,
            remarks: Vec::new(),
            spacing: [1.0; 3],
            origin: [0.0; 3],
            cosines: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            intercept: 0.0,
            slope: 1.0,
        })
    }

    /// The bits of a pixel, as four elements give them.
    fn read_bits(format: &mut Format, data: &DataSet<'_>) {
        format.set_allocated(short(data, Tag(0x0028, 0x0100), 0));
        format.set_stored(short(data, Tag(0x0028, 0x0101), 0));
        format.set_high(short(data, Tag(0x0028, 0x0102), 0));
        format.signed = short(data, Tag(0x0028, 0x0103), 0) != 0;
    }

    /// `PixmapReader::ReadImageInternal`.
    fn read(file: File<'a>) -> Parsed<Option<Image<'a>>> {
        let mut image = Self::new(file)?;
        let data = &image.file.data;
        let dims = geometry::dimensions(data);
        image.three = dims[2] > 1;
        image.dims = [dims[0], dims[1], dims[2].max(1)];
        let mut format = Format {
            samples: short(data, Tag(0x0028, 0x0002), 1),
            ..Format::default()
        };
        Self::read_bits(&mut format, data);
        let named = data.get(Tag(0x0028, 0x0004)).and_then(Element::bytes);
        let mut colour = named.and_then(Colour::named);
        if colour.is_none() {
            colour = match format.samples {
                1 => Some(Colour::Monochrome2),
                3 => Some(Colour::Rgb),
                4 => Some(Colour::Argb),
                _ => None,
            };
        }
        let Some(colour) = colour else {
            return Ok(None);
        };
        format.samples = colour.samples();
        format.validate();
        if !format.is_valid() {
            return Ok(None);
        }
        image.format = format;
        image.colour = colour;
        let planar = short(data, Tag(0x0028, 0x0006), 0) != 0;
        image.planar = planar && format.samples == 3 && !image.has_pixels_together();
        if colour == Colour::Palette {
            image.palette = read_palette(data, format.allocated)?;
            if !image.palette.is_complete() {
                return Ok(None);
            }
        }
        if !image.read_overlays() {
            return Ok(None);
        }
        let Some(pixels) = image.file.data.get(Tag::PIXELS) else {
            return Ok(None);
        };
        if let Some(b) = pixels.bytes()
            && image.syntax.is_encapsulated()
        {
            let length = image.length();
            if b.len() == length || b.len() == length + 1 {
                image.syntax = Syntax::ExplicitLittle;
            }
        }
        if image.dims[0] == 0 || image.dims[1] == 0 {
            if !image.syntax.is_jpeg() {
                return Ok(None);
            }
            let guess = Format::of(Scalar::U8);
            let stream = image.pixels().and_then(Element::fragments);
            let Some(head) = stream.and_then(|f| codecs::jpeg_header(&f.joined(), guess)) else {
                return Ok(None);
            };
            image.dims[..2].copy_from_slice(&head.dims);
            image.format.samples = head.format.samples;
            if image.colour.samples() != head.colour.samples() {
                image.colour = head.colour;
            }
        }
        if image.syntax.is_encapsulated() {
            image.look_at_codec();
        }
        let (file, storage) = (&image.file, image.storage);
        image.spacing = geometry::spacing(file, storage)?;
        image.origin = geometry::origin(file, storage)?;
        image.cosines = geometry::cosines(file, storage)?;
        [image.intercept, image.slope] = geometry::rescale(file, storage)?;
        Ok(Some(image))
    }

    /// `PixmapReader::ReadACRNEMAImage`.
    fn read_acr_nema(file: File<'a>) -> Parsed<Option<Image<'a>>> {
        let mut image = Self::new(file)?;
        let data = &image.file.data;
        if data.get(Tag(0x0028, 0x0005)).is_some() {
            match short(data, Tag(0x0028, 0x0005), 0) {
                3 => {
                    image.three = true;
                    image.dims[2] = short(data, Tag(0x0028, 0x0012), 0).into();
                }
                2 => {}
                _ => return Ok(None),
            }
        }
        image.dims[0] = short(data, Tag(0x0028, 0x0011), 0).into();
        image.dims[1] = short(data, Tag(0x0028, 0x0010), 0).into();
        if let Some(code) = data.filled(Tag(0x0008, 0x0010)).and_then(Element::bytes)
            && matches!(
                super::vr::c_string(code),
                b"ACRNEMA_LIBIDO_1.1" | b"ACRNEMA_LIBIDO_1.0"
            )
        {
            image.dims.swap(0, 1);
        }
        let mut format = Format::default();
        Self::read_bits(&mut format, data);
        format.validate();
        image.format = format;
        image.read_overlays();
        let data = &image.file.data;
        if data.get(Tag::PIXELS).is_none() {
            return Ok(None);
        }
        let planar = short(data, Tag(0x0028, 0x0006), 0) != 0;
        image.planar = planar && image.format.samples == 3;
        image.colour = match data.filled(Tag(0x0028, 0x0004)).and_then(Element::bytes) {
            Some(name) => Colour::named(name).unwrap_or(Colour::Monochrome2),
            None if image.format.samples == 3 => Colour::Rgb,
            None => Colour::Monochrome2,
        };
        (image.spacing, image.origin, image.cosines) = geometry::acr_nema(data);
        [image.intercept, image.slope] = geometry::rescale(&image.file, image.storage)?;
        // GDCM takes the bits as they are; their type is asked for later.
        if image.format.stored > image.format.allocated {
            return Err(Fault::Other);
        }
        Ok(Some(image))
    }

    /// Whether the codec of the file's syntax gives the samples of a pixel together, whatever the
    /// file says (`Bitmap::SetPlanarConfiguration`).
    fn has_pixels_together(&self) -> bool {
        self.syntax.is_jpeg()
            || self.syntax.is_jpeg_ls()
            || matches!(
                self.syntax,
                Syntax::Jpeg2000Lossless | Syntax::Jpeg2000 | Syntax::Jpip | Syntax::Rle
            )
    }

    fn pixels(&self) -> Option<&Element<'a>> {
        self.file.data.get(Tag::PIXELS)
    }

    /// `DoOverlays`: whether the overlays leave the pixels readable.
    fn read_overlays(&mut self) -> bool {
        let data = &self.file.data;
        // The bit of the pixels each overlay stands in, if it does.
        let mut overlays: Vec<Option<u16>> = Vec::new();
        let mut at = Tag(0x6000, 0);
        while let Some(de) = data.next(at).filter(|d| d.tag.0 <= 0x60ff) {
            let group = de.tag.0;
            at = Tag(group + if de.tag.is_public() { 2 } else { 1 }, 0);
            if !de.tag.is_public() {
                continue;
            }
            let own = data.get(Tag(group, 0x3000));
            let counts = match own {
                Some(d) => !d.is_empty(),
                None => [0x0010, 0x0011, 0x0102]
                    .iter()
                    .all(|e| data.filled(Tag(group, *e)).is_some()),
            };
            if !counts {
                continue;
            }
            // `SetOverlay`: bits of its own unless it has no rows or columns.
            let size = |e: u16| short(data, Tag(group, e), 0);
            let has_bits = own.is_some_and(|d| d.bytes().is_some_and(|b| !b.is_empty()))
                && size(0x0010) != 0
                && size(0x0011) != 0;
            let in_pixels = !has_bits && self.format.samples == 1;
            overlays.push(in_pixels.then(|| size(0x0102)));
        }
        // The bit an overlay stands in must be one the pixels do not use.
        let used = self.format.stored;
        let all = self.format.allocated;
        overlays.retain(|o| o.is_none_or(|bit| (used..=all).contains(&bit)));
        self.overlaid = overlays.iter().any(Option::is_some);
        // Only pixels of 16 bits, but one after an overlay with bits of its own is not looked at.
        all == 16 || overlays.first().is_none_or(Option::is_none)
    }

    /// `ComputeLossyFlag` of a compressed image: the stream's own header corrects the bits, and for
    /// JPEG the size, that the file gives.
    fn look_at_codec(&mut self) {
        let Some(first) = self
            .pixels()
            .and_then(Element::fragments)
            .and_then(|f| f.parts.first()?.bytes())
            .filter(|b| !b.is_empty())
        else {
            return;
        };
        if self.syntax.is_jpeg() {
            let Some(head) = codecs::jpeg_header(first, self.format) else {
                return;
            };
            let (own, found) = (&mut self.format, head.format);
            if found.allocated <= own.allocated
                && found.signed == own.signed
                && found.samples == own.samples
                && found.stored < own.stored
            {
                own.set_allocated(found.allocated);
                own.set_stored(found.stored);
            }
            if self.dims[..2] != head.dims {
                self.dims[..2].copy_from_slice(&head.dims);
                // The header knows one frame, which GDCM writes as none.
                self.dims[2] = u32::from(!self.three);
            }
        } else if self.syntax.is_jpeg_2000()
            && let Some(found) = codecs::jpeg2000_header(first)
        {
            let own = &mut self.format;
            if found.allocated != own.allocated {
                *own = found;
                own.validate();
            } else if found.signed == own.signed
                && found.samples == own.samples
                && found.stored != own.stored
            {
                own.set_allocated(found.allocated);
                own.set_stored(found.stored);
            }
        }
    }

    /// `GetBufferLength()`.
    pub fn length(&self) -> usize {
        if self.format.scalar() == Scalar::Unknown {
            return 0;
        }
        if self.format.scalar() == Scalar::Bit {
            let row = self.dims[0].div_ceil(8) as usize;
            return row * self.dims[1] as usize * self.dims[2] as usize;
        }
        let pixels = self.dims.iter().fold(1u32, |n, d| n.wrapping_mul(*d));
        pixels.wrapping_mul(self.format.size() as u32) as usize
    }

    /// `Bitmap::GetBuffer` of the file's pixels, and whether some were missing. Compressed ones
    /// are uncompressed, and their colours named as they then are.
    pub fn buffer(&mut self) -> Result<(Vec<u8>, bool), codecs::Failure> {
        let length = self.length();
        let Some(pixels) = self.pixels() else {
            return Err(codecs::Failure::Broken);
        };
        if self.syntax.is_raw() {
            let Value::Bytes(b) = &pixels.value else {
                return Err(codecs::Failure::Broken);
            };
            let mut raw = b.to_vec();
            if self.syntax == Syntax::ImplicitBigPrivateGe && self.format.allocated == 16 {
                raw.as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .for_each(|b| b.reverse());
            }
            return self.decoded(raw, length);
        }
        let Some(stream) = pixels.fragments() else {
            return Err(codecs::Failure::Broken);
        };
        let out = if self.syntax == Syntax::Rle {
            let out = codecs::run_lengths(self, stream, length)?;
            if self.format.samples > 1 && self.format.allocated > 8 {
                self.remarks.push((
                    &defects::ITK_154,
                    if self.fix {
                        "has colours of several bytes as run lengths: put together; ITK mixes their \
                         bytes"
                    } else {
                        "has colours of several bytes as run lengths: their bytes are mixed, as ITK \
                         does it"
                    },
                ));
            }
            out
        } else if self.syntax.is_jpeg() {
            let (out, split) = codecs::jpeg(self, stream, length)?;
            if split {
                self.remarks.push((
                    &defects::ITK_155,
                    if self.fix {
                        "has JPEG frames in several fragments: put together; ITK refuses them"
                    } else {
                        "has JPEG frames in several fragments, which ITK does not read"
                    },
                ));
                if !self.fix {
                    return Err(codecs::Failure::Broken);
                }
            }
            out
        } else if self.syntax.is_jpeg_2000() {
            codecs::jpeg2000(self, stream, length)?
        } else if self.syntax.is_jpeg_ls() {
            let (out, apart) = codecs::jpeg_ls(self, stream, length)?;
            if apart {
                self.remarks.push((
                    &defects::ITK_173,
                    if self.fix {
                        "has JPEG-LS frames that hold each colour by itself: put together; ITK takes \
                         them for colours side by side"
                    } else {
                        "has JPEG-LS frames that hold each colour by itself, taken for colours side \
                         by side, as ITK does it"
                    },
                ));
            }
            out
        } else {
            return Err(codecs::Failure::Broken);
        };
        // 12 bits come out of their stream in 16.
        if self.syntax.is_jpeg() && self.format.allocated == 12 {
            self.format.set_allocated(16);
            self.format.set_stored(12);
        }
        // `UpdatePhotometricInterpretation`.
        self.colour = match self.colour {
            Colour::YbrRct | Colour::YbrIct => Colour::Rgb,
            Colour::YbrFull422 | Colour::YbrPartial422 => Colour::YbrFull,
            c => c,
        };
        self.syntax = Syntax::ImplicitLittle;
        self.decoded(out, length)
    }

    /// `RAWCodec::DecodeBytes`: pixels as they stand in the file, cut or filled with zeros to
    /// `length` bytes; whether they had to be filled.
    ///
    /// **ITK-153.** GDCM gives up on 32-bit pixels that use fewer bits, and on 12-bit ones whose
    /// bytes had to be made even. With `fix` they are read.
    fn decoded(&mut self, raw: Vec<u8>, length: usize) -> Result<(Vec<u8>, bool), codecs::Failure> {
        let format = &self.format.clone();
        let mut refuse = |what: &'static str, how: &'static str| {
            self.remarks
                .push((&defects::ITK_153, if self.fix { how } else { what }));
            if self.fix {
                Ok(())
            } else {
                Err(codecs::Failure::Broken)
            }
        };
        let needs_cleaning = self.overlaid || format.allocated != format.stored;
        let packed = matches!(self.colour, Colour::YbrFull422 | Colour::YbrPartial422);
        let mut data = raw;
        let slow = self.syntax == Syntax::ImplicitBigPrivateGe
            || self.colour == Colour::YbrFull422
            || format.allocated == 12
            || needs_cleaning;
        if slow {
            if matches!(
                self.colour,
                Colour::Hsv | Colour::Cmyk | Colour::YbrPartial420
            ) {
                return Err(codecs::Failure::Broken);
            }
            if packed {
                data = pixel::from_422(&data);
            }
            if format.allocated != format.stored && format.allocated != 8 {
                if format.allocated == 32 {
                    refuse(
                        "has 32-bit pixels that use fewer bits, which ITK does not read",
                        "has 32-bit pixels that use fewer bits: read; ITK refuses them",
                    )?;
                } else if format.allocated != 16 {
                    return Err(codecs::Failure::Broken);
                }
                pixel::clean_unused_bits(&mut data, format);
            }
            if format.allocated == 12 {
                if !data.len().is_multiple_of(3) {
                    refuse(
                        "has 12-bit pixels with a byte to make them even, which ITK does not read",
                        "has 12-bit pixels with a byte to make them even: read; ITK refuses them",
                    )?;
                    data.truncate((length / 2 * 3).div_ceil(2));
                    data.resize(data.len().next_multiple_of(3), 0);
                }
                data = pixel::unpacked12(&data).ok_or(codecs::Failure::Broken)?;
            }
        }
        let short = data.len() < length;
        data.resize(length, 0);
        Ok((data, short))
    }

    /// `ImageChangePlanarConfiguration::Change` to samples that stand together, frame by frame.
    pub fn interleave(&mut self, data: &mut Vec<u8>) {
        if !self.planar || self.format.samples != 3 {
            return;
        }
        let one = usize::from(self.format.allocated / 8);
        let frame = self.dims[0] as usize * self.dims[1] as usize * self.format.size();
        if frame == 0 || !matches!(one, 1 | 2) {
            return;
        }
        let mut out = vec![0; data.len()];
        for (to, from) in out.chunks_exact_mut(frame).zip(data.chunks_exact(frame)) {
            let plane = frame / 3;
            for (i, p) in to.chunks_exact_mut(3 * one).enumerate() {
                for (c, v) in p.chunks_exact_mut(one).enumerate() {
                    let at = c * plane + i * one;
                    v.copy_from_slice(&from[at..at + one]);
                }
            }
        }
        *data = out;
        self.planar = false;
    }
}

/// The palette of an image: three descriptions and three tables, or their short form.
fn read_palette(data: &DataSet<'_>, bits: u16) -> Parsed<Palette> {
    let mut palette = Palette::new(bits)?;
    // The short form of the first colour decides for all three.
    let segmented = data.get(Tag(0x0028, 0x1221)).is_some();
    for i in 0..3u16 {
        let numbers = data
            .get(Tag(0x0028, 0x1101 + i))
            .and_then(Element::bytes)
            .unwrap_or_default();
        let mut three = [0; 3];
        for (v, b) in three.iter_mut().zip(numbers.as_chunks::<2>().0.iter()) {
            *v = u16::from_le_bytes([b[0], b[1]]);
        }
        palette.describe(i.into(), three);
        let tables = [Tag(0x0028, 0x1201 + i), Tag(0x0028, 0x1221 + i)];
        let Some(table) = tables.into_iter().find_map(|t| data.get(t)) else {
            return Err(Fault::Other);
        };
        match table.bytes() {
            Some(b) if segmented => palette.set_segments(i.into(), b),
            Some(b) => palette.set(i.into(), b),
            None => palette = Palette::default(),
        }
    }
    Ok(palette)
}

/// Whether `vr` is binary to `GDCMImageIO`, which writes such an element in base64.
pub(super) fn is_opaque(vr: Vr) -> bool {
    [Vr::OB, Vr::OF, Vr::OW, Vr::SQ, Vr::UN].contains(&vr)
}
