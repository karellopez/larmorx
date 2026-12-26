// SPDX-License-Identifier: Apache-2.0
//! DICOM files, one at a time: ITK 5.4.5's `GDCMImageIO` over the GDCM 3.0 it bundles.
//!
//! - [`can_read`]: a file is DICOM when GDCM reads all of it as an image.
//! - [`read_header`]: the size (always three dimensions), the spacing, origin and direction by the
//!   storage class, the type that holds the values after slope and intercept, and the elements as
//!   text, for the writers that keep them; [`person`] says which of them identify somebody.
//! - [`read`]: the values: slope and intercept applied, `MONOCHROME1` inverted, palettes and YBR
//!   turned to RGB, single bits as 0 and 255.
//!
//! - [`write`]: a slice or a volume of integers, or colours, as a secondary capture.
//!
//! The parser is [`file`] and [`element`], the image [`image`], [`geometry`] and [`pixel`], the
//! compressed pixels [`codecs`].

use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notices};

use super::dictionary::Dictionary;
use super::{Component, Error, Format as ImageFormat, Header, Pixel, Result, Samples, failed};
use crate::gifti::write::base64;

mod codecs;
mod dictionary;
mod element;
mod file;
mod geometry;
mod image;
mod jpeg;
pub(super) mod person;
mod pixel;
mod storage;
mod stream;
#[cfg(test)]
mod tests;
mod vr;
pub(super) mod write;

use codecs::Failure;
use element::{DataSet, Element, UNDEFINED};
use file::File;
use image::Image;
use pixel::{Colour, Format, Scalar};
use storage::Storage;
use vr::{Tag, Vr, c_string, entry};

const FORMAT: ImageFormat = ImageFormat::Gdcm;

/// The bytes of a file, and its data set unpacked when it is deflated.
struct Bytes {
    file: Vec<u8>,
    unpacked: Option<Vec<u8>>,
}

impl Bytes {
    fn of(file: Vec<u8>) -> Self {
        let unpacked = file::deflated_part(&file).and_then(file::inflated);
        Bytes { file, unpacked }
    }

    /// `gdcm::ImageReader::Read`.
    fn image(&self) -> Option<Image<'_>> {
        let file = File::read(&self.file, self.unpacked.as_deref())?;
        Image::of(file).ok().flatten()
    }
}

/// `CanReadFile`.
pub(super) fn can_read(path: &Path, head: &[u8]) -> bool {
    // A file shorter than its signature's place is none.
    if head.len() < 132 {
        return false;
    }
    let signed = head.starts_with(b"DICM") || head[128..132] == *b"DICM";
    if !signed && !starts_as_dicom(head) {
        return false;
    }
    std::fs::read(path).is_ok_and(|bytes| Bytes::of(bytes).image().is_some())
}

/// `readNoPreambleDicom`: elements of group 0002, then one of group 0008.
fn starts_as_dicom(head: &[u8]) -> bool {
    const SHORT: [&[u8; 2]; 20] = [
        b"AE", b"AS", b"AT", b"CS", b"DA", b"DS", b"DT", b"FL", b"FD", b"IS", b"LO", b"PN", b"SH",
        b"SL", b"SS", b"ST", b"TM", b"UI", b"UL", b"US",
    ];
    let mut s = stream::Stream::file(head);
    loop {
        let [a, b, ..]: [u8; 4] = s.array();
        let group = u16::from_le_bytes([a, b]);
        if group != 2 && group != 8 {
            return false;
        }
        let letters: [u8; 2] = s.array();
        let next: [u8; 2] = s.array();
        let length = if SHORT.contains(&&letters) {
            u32::from(u16::from_le_bytes(next))
        } else {
            u32::from_le_bytes([letters[0], letters[1], next[0], next[1]])
        };
        if length == 0 {
            return false;
        }
        s.ignore(length as usize);
        if s.eof() {
            return false;
        }
        if group != 2 {
            return true;
        }
    }
}

/// What ITK makes of the image before its values are read.
struct Plan {
    /// The type of the stored values, and of those after slope and intercept.
    stored: Scalar,
    result: Scalar,
    /// The slope or the intercept changes the values.
    rescales: bool,
}

fn component(scalar: Scalar) -> Option<Component> {
    Some(match scalar {
        Scalar::I8 => Component::I8,
        Scalar::U8 | Scalar::Bit => Component::U8,
        Scalar::I12 | Scalar::I16 => Component::I16,
        Scalar::U12 | Scalar::U16 => Component::U16,
        Scalar::I32 => Component::I32,
        Scalar::U32 => Component::U32,
        Scalar::F64 => Component::F64,
        Scalar::U64 | Scalar::I64 | Scalar::Unknown => return None,
    })
}

const TYPE_NAMES: [&str; 13] = [
    "UINT8",
    "INT8",
    "UINT12",
    "INT12",
    "UINT16",
    "INT16",
    "UINT32",
    "INT32",
    "UINT64",
    "INT64",
    "FLOAT64",
    "SINGLEBIT",
    "UNKNOWN",
];

fn plan(image: &Image<'_>, name: &str, notices: &mut Notices) -> Result<Plan> {
    let format = &image.format;
    let stored = format.scalar();
    if component(stored).is_none() {
        return failed(
            FORMAT,
            format!(
                "Unhandled PixelFormat: SamplesPerPixel    :{}\nBitsAllocated      :{}\nBitsStored \
                 \u{20}       :{}\nHighBit            :{}\nPixelRepresentation:{}\nScalarType \
                 found   :{}\n",
                format.samples,
                format.allocated,
                format.stored,
                format.high,
                u8::from(format.signed),
                TYPE_NAMES[stored as usize]
            ),
        );
    }
    let rescales = stored != Scalar::Bit && (image.slope != 1.0 || image.intercept != 0.0);
    let result = match stored {
        Scalar::Bit => Scalar::U8,
        _ if rescales => pixel::rescaled_type(format, image.intercept, image.slope),
        _ => stored,
    };
    if stored != Scalar::Bit && stored > result {
        let text = format!(
            "'{name}' holds signed values which its intercept {} makes positive; ITK takes the \
             narrower type of the result for a mistake and refuses the file",
            cfmt::ostream(image.intercept)
        );
        notices.add(&defects::ITK_149, text);
        if !notices.fix() {
            return Err(Error::Itk(
                "ITK ERROR: Pixel type larger than output type".to_owned(),
            ));
        }
    }
    Ok(Plan {
        stored,
        result,
        rescales,
    })
}

/// `InternalReadImageInformation` of an image GDCM has read.
fn header_of(image: &Image<'_>, name: &str, notices: &mut Notices) -> Result<Header> {
    let plan = plan(image, name, notices)?;
    let component = component(plan.result).expect("a type that is read");
    let colour = image.colour;
    let samples = if colour == Colour::Palette {
        3
    } else {
        usize::from(image.format.samples)
    };
    let mut h = Header::new(
        FORMAT,
        component,
        image.dims.iter().map(|d| *d as usize).collect(),
    );
    h.components = samples;
    let bytes = matches!(plan.result, Scalar::U8 | Scalar::I8);
    h.pixel = match samples {
        1 => Pixel::Scalar,
        3 if matches!(
            colour,
            Colour::Rgb | Colour::Palette | Colour::YbrIct | Colour::YbrRct
        ) || bytes && matches!(colour, Colour::YbrFull | Colour::YbrFull422) =>
        {
            Pixel::Rgb
        }
        _ => Pixel::Vector,
    };
    h.spacing = spacing(image).to_vec();
    h.origin = image.origin.to_vec();
    h.direction = direction(&image.cosines);
    h.dictionary = texts(&image.file);
    Ok(h)
}

/// The spacing, which ITK looks for itself in eight classes that GDCM did not know once.
fn spacing(image: &Image<'_>) -> [f64; 3] {
    use Storage::*;
    if !matches!(
        image.storage,
        Some(
            HardcopyGrayscaleImageStorage
                | GEPrivate3DModelStorage
                | Philips3D
                | VideoEndoscopicImageStorage
                | UltrasoundMultiFrameImageStorage
                | UltrasoundImageStorage
                | UltrasoundImageStorageRetired
                | UltrasoundMultiFrameImageStorageRetired
        )
    ) {
        return image.spacing;
    }
    let mut v = [0.0; 2];
    let given = image.file.data.filled(Tag(0x0028, 0x0030));
    match given.and_then(Element::bytes) {
        Some(b) => geometry::decimals(b, &mut v),
        None => v = [1.0; 2],
    }
    [v[1], v[0], 1.0]
}

/// The three axes: rows and columns made orthogonal through the slices' (`vnl_cross_3d`,
/// `normalize`).
fn direction(c: &[f64; 6]) -> Vec<Vec<f64>> {
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let unit = |v: [f64; 3]| {
        let square = v.iter().fold(0.0, |s, x| s + x * x);
        if square == 0.0 {
            return v;
        }
        let scale = 1.0 / square.sqrt();
        v.map(|x| scale * x)
    };
    let (row, column) = ([c[0], c[1], c[2]], [c[3], c[4], c[5]]);
    let slice = unit(cross(row, column));
    let row = unit(cross(column, slice));
    let column = cross(slice, row);
    [row, column, slice].map(|v| v.to_vec()).to_vec()
}

/// The public elements as text (`gggg|eeee`), binary ones in base64; no sequences, no pixels.
fn texts(file: &File<'_>) -> Dictionary {
    let mut d = Dictionary::new();
    for de in file.data.0.values().filter(|e| e.tag.is_public()) {
        let vr = computed_vr(&file.data, de);
        if image::is_opaque(vr) {
            if vr != Vr::SQ
                && de.tag != Tag::PIXELS
                && let Some(b) = de.bytes()
                && !b.is_empty()
            {
                d.text(de.tag.piped(), base64(b));
            }
        } else {
            d.text(de.tag.piped(), text(&file.data, de));
        }
    }
    d
}

/// `DataSetHelper::ComputeVR`: one representation for an element, by the dictionary, then by what
/// the file says.
fn computed_vr(data: &DataSet<'_>, de: &Element<'_>) -> Vr {
    let tag = de.tag;
    match entry(tag).vr {
        Vr::INVALID | Vr::UN => match de.vr {
            Vr::UN if de.length == UNDEFINED => Vr::SQ,
            Vr::INVALID => Vr::UN,
            own => own,
        },
        Vr::US_SS if tag == Tag(0x0028, 0x0071) => Vr::US,
        Vr::US_SS => {
            if geometry::short(data, Tag(0x0028, 0x0103), 0) == 1 {
                Vr::SS
            } else {
                Vr::US
            }
        }
        Vr::OB_OW => {
            // Curves, sounds and the pixels of old files are bytes, the rest words.
            let bytes = de.fragments().is_some()
                || matches!(tag, Tag(0x5400, 0x0110 | 0x0112))
                || tag.0 >> 8 == 0x50
                || tag.0 >> 8 == 0x7f && tag != Tag::PIXELS;
            if bytes { Vr::OB } else { Vr::OW }
        }
        Vr::US_SS_OW | Vr::US_OW => Vr::OW,
        one => one,
    }
}

/// `StringFilter::ToString`: the value of an element as text, several values with backslashes
/// between them.
fn text(data: &DataSet<'_>, de: &Element<'_>) -> Vec<u8> {
    fn list<const N: usize>(b: &[u8], one: impl Fn([u8; N]) -> String) -> Vec<u8> {
        if !b.len().is_multiple_of(N) {
            return Vec::new();
        }
        let words: Vec<_> = b.as_chunks::<N>().0.iter().map(|v| one(*v)).collect();
        words.join("\\").into_bytes()
    }
    let known = entry(de.tag).vr;
    let mut vr = if matches!(de.vr, Vr::INVALID | Vr::UN) && known != Vr::INVALID {
        known
    } else {
        de.vr
    };
    if !vr.is_single() {
        vr = computed_vr(data, de);
    }
    let Some(b) = de.bytes() else {
        return Vec::new();
    };
    if vr.is_text() {
        return c_string(b).to_vec();
    }
    match vr {
        Vr::AT => list(b, |[a, b, c, d]: [u8; 4]| {
            let (group, element) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
            format!("({group:04x},{element:04x})")
        }),
        Vr::FL | Vr::OF => list(b, |v| cfmt::ostream(f32::from_le_bytes(v).into())),
        Vr::FD => list(b, |v| cfmt::ostream(f64::from_le_bytes(v))),
        Vr::SL => list(b, |v| i32::from_le_bytes(v).to_string()),
        Vr::SS => list(b, |v| i16::from_le_bytes(v).to_string()),
        Vr::UL => list(b, |v| u32::from_le_bytes(v).to_string()),
        Vr::US => list(b, |v| u16::from_le_bytes(v).to_string()),
        _ => Vec::new(),
    }
}

fn bytes_of(path: &Path) -> Result<Bytes> {
    super::file_bytes(path, FORMAT).map(Bytes::of)
}

fn image_of<'a>(bytes: &'a Bytes) -> Result<Image<'a>> {
    match bytes.image() {
        Some(image) => Ok(image),
        None => failed(FORMAT, "Cannot read requested file"),
    }
}

/// `ReadImageInformation`.
pub(super) fn read_header(path: &Path, notices: &mut Notices) -> Result<Header> {
    let bytes = bytes_of(path)?;
    header_of(&image_of(&bytes)?, &path.display().to_string(), notices)
}

/// `Read`.
pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let bytes = bytes_of(path)?;
    let mut image = image_of(&bytes)?;
    let name = path.display().to_string();
    let header = header_of(&image, &name, notices)?;
    let plan = plan(&image, &name, &mut Notices::new(notices.mode()))?;
    let values = values_of(&mut image, &plan, &name, notices)?;
    let samples = Samples::from_bytes(header.component, header.values(), &values);
    Ok((header, samples))
}

/// The values as `GDCMImageIO::Read` leaves them in ITK's buffer.
fn values_of(
    image: &mut Image<'_>,
    plan: &Plan,
    name: &str,
    notices: &mut Notices,
) -> Result<Vec<u8>> {
    let encapsulated = image.syntax.is_encapsulated();
    image.fix = notices.fix();
    let buffer = image.buffer();
    for (defect, what) in image.remarks.drain(..) {
        notices.add(defect, format!("'{name}' {what}"));
    }
    let (mut data, short) = match buffer {
        Ok(found) => found,
        Err(Failure::NotYet(codec)) => {
            return super::unsupported(format!(
                "'{name}': DICOM files with {codec} pixels are not supported yet"
            ));
        }
        Err(Failure::Broken) if encapsulated => {
            return failed(FORMAT, "Failed to change to Implicit Transfer Syntax");
        }
        Err(Failure::Broken) => return failed(FORMAT, "Failed to get the buffer!"),
    };
    if short || image.file.cut {
        let text = format!("'{name}' ends before its last voxel");
        if notices.fix() {
            notices.add(&defects::ITK_148, format!("{text}: refused; ITK reads it"));
            return failed(FORMAT, text);
        }
        notices.add(
            &defects::ITK_148,
            format!("{text}: the missing ones are 0, as ITK leaves them"),
        );
    }
    if plan.stored == Scalar::Bit {
        let voxels: usize = image.dims.iter().map(|d| *d as usize).product();
        if voxels > 8 * data.len() {
            return failed(
                FORMAT,
                format!("Failed to load SINGLEBIT image, buffer size {}", data.len()),
            );
        }
        let mut out: Vec<u8> = (data.iter().take(voxels.div_ceil(8)))
            .flat_map(|b| (0..8).map(move |i| if b >> i & 1 == 1 { 255 } else { 0 }))
            .collect();
        out.truncate(voxels);
        // ITK-152: ITK turns whole bytes into voxels and leaves memory in the rest.
        let rest = &mut out[voxels / 8 * 8..];
        if !rest.is_empty() {
            let what = format!("the last {} voxels of '{name}'", rest.len());
            if notices.fix() {
                notices.add(
                    &defects::ITK_152,
                    format!("{what} are read; ITK leaves memory there"),
                );
            } else {
                rest.fill(0);
                notices.add(
                    &defects::ITK_152,
                    format!("{what} are 0; ITK leaves memory there"),
                );
            }
        }
        return Ok(out);
    }
    image.interleave(&mut data);
    match image.colour {
        Colour::Palette => match image.palette.apply(&data) {
            Some(rgb) => data = rgb,
            None => return failed(FORMAT, "Failed to get the buffer!"),
        },
        Colour::Monochrome1 => invert(&mut data, &image.format, name, notices),
        _ => {}
    }
    if plan.stored == Scalar::I12 && !encapsulated {
        extend_signs(&mut data, name, notices);
    }
    if plan.rescales {
        data = pixel::rescaled(
            &data,
            plan.stored,
            plan.result,
            image.intercept,
            image.slope,
        );
    }
    let ybr = image.format.samples == 3
        && matches!(image.colour, Colour::YbrFull | Colour::YbrFull422)
        && matches!(plan.stored, Scalar::U8 | Scalar::I8);
    if ybr {
        pixel::ybr_to_rgb(&mut data);
    }
    Ok(data)
}

/// `ImageCodec::DoInvertMonochrome`: from the darkest value highest to it lowest.
///
/// **ITK-150.** GDCM inverts 8 and 16 bits; of other pixels it keeps nothing, and the image holds
/// what was in the memory. With `fix` they are inverted too; with `reproduce` they are 0.
fn invert(data: &mut [u8], format: &Format, name: &str, notices: &mut Notices) {
    let mask = u32::MAX >> (32 - u32::from(format.stored.clamp(1, 32)));
    match format.allocated {
        8 => data.iter_mut().for_each(|b| *b = 255 - *b),
        16 => {
            let top = if format.signed { u16::MAX } else { mask as u16 };
            for b in data.as_chunks_mut::<2>().0.iter_mut() {
                let v = u16::from_le_bytes([b[0], b[1]]).min(top);
                b.copy_from_slice(&(top - v).to_le_bytes());
            }
        }
        bits => {
            let what = format!("'{name}' has the darkest value highest, in {bits} bits");
            if !notices.fix() {
                notices.add(
                    &defects::ITK_150,
                    format!("{what}: its voxels are 0; ITK leaves memory there"),
                );
                data.fill(0);
                return;
            }
            notices.add(
                &defects::ITK_150,
                format!("{what}: inverted; ITK leaves memory there"),
            );
            if bits == 12 {
                for b in data.as_chunks_mut::<2>().0.iter_mut() {
                    let v = u16::from_le_bytes([b[0], b[1]]);
                    b.copy_from_slice(&(0xfff - (v & 0xfff)).to_le_bytes());
                }
            } else {
                let top = if format.signed { u32::MAX } else { mask };
                for b in data.as_chunks_mut::<4>().0.iter_mut() {
                    let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]).min(top);
                    b.copy_from_slice(&(top - v).to_le_bytes());
                }
            }
        }
    }
}

/// **ITK-151.** GDCM unpacks signed values of 12 bits as if they had no sign: −1 is 4095. With
/// `fix` they keep it.
fn extend_signs(data: &mut [u8], name: &str, notices: &mut Notices) {
    let negative = |b: &[u8; 2]| b[1] & 0x08 != 0;
    if !data.as_chunks::<2>().0.iter().any(negative) {
        return;
    }
    let what = format!("'{name}' holds negative values in 12 bits");
    if notices.fix() {
        notices.add(
            &defects::ITK_151,
            format!("{what}: read with their sign; ITK adds 4096 to them"),
        );
        for b in data.as_chunks_mut::<2>().0.iter_mut() {
            if negative(b) {
                b[1] |= 0xf0;
            }
        }
    } else {
        notices.add(
            &defects::ITK_151,
            format!("{what}: 4096 is added to them, as ITK does"),
        );
    }
}
