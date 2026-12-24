// SPDX-License-Identifier: Apache-2.0
//! JPEG 2000 pictures (`.jp2`, `.j2k`): ITK 5.4.5's `JPEG2000ImageIO` over the OpenJPEG it bundles, here over
//! [`crate::jpeg2000`]. The file's name alone says whether it is a codestream (`.j2k`) or a `.jp2` file; `.jpt` is among
//! ITK's names, but its OpenJPEG has no codec for it.

use std::path::Path;

use larmorx_core::defects::{self, Notices};

use super::{
    Component, Dictionary, Format, Header, Image, Pixel, Result, Samples, failed, file_bytes,
    last_extension, one_slice_only, unsupported, write_file,
};
use crate::jpeg2000::{self, Boxes, Size};

fn wrong<T>(path: &Path, reason: impl std::fmt::Display) -> Result<T> {
    let name = path.display();
    failed(
        Format::Jpeg2000,
        format!("JPEG2000ImageIO failed to read file: {name}\nReason: {reason}"),
    )
}

fn codestream<'a>(path: &Path, bytes: &'a [u8]) -> Result<(&'a [u8], Boxes)> {
    let name = path.to_string_lossy();
    match last_extension(&name) {
        ".j2k" => Ok((bytes, Boxes::default())),
        ".jp2" => jpeg2000::codestream_of(bytes).or_else(|e| wrong(path, e)),
        ".jpt" => wrong(path, "opj_create_decompress(CODEC_JPT) returns nullptr"),
        _ => wrong(path, "Unknown decode format: -1"),
    }
}

/// The header ITK makes of the reference grid's end; with `fix`, of the first component's own size and sign.
fn header(path: &Path, size: &Size, notices: &mut Notices) -> Result<Header> {
    let first = size.components[0];
    let plain = |a: usize| {
        let (e, d) = ([size.x, size.y][a], [first.dx, first.dy][a]);
        (e[1].div_ceil(d) - e[0].div_ceil(d)) as usize
    };
    let mut dims = vec![plain(0), plain(1)];
    let whole = vec![size.x[1] as usize, size.y[1] as usize];
    if dims != whole {
        let text = format!(
            "'{}' has {} by {} samples on a grid of {} by {}",
            path.display(),
            dims[0],
            dims[1],
            whole[0],
            whole[1]
        );
        notices.add(
            &defects::ITK_147,
            format!("{text}, whose other places ITK never fills"),
        );
        if notices.reproduce() {
            dims = whole;
        }
    }
    let component = match (first.bits, first.signed && notices.fix()) {
        (8, false) => Component::U8,
        (8, true) => Component::I8,
        (16, false) => Component::U16,
        (16, true) => Component::I16,
        (bits, _) => return wrong(path, format!("Unknown precision in file: {bits}")),
    };
    let count = size.components.len();
    let misread = if first.signed {
        Some("signed samples, which ITK takes for unsigned ones")
    } else if first.bits == 16 && count > 1 {
        Some("several samples of 16 bits a pixel, whose bytes ITK mixes")
    } else {
        None
    };
    if let Some(what) = misread {
        notices.add(
            &defects::ITK_159,
            format!("'{}' has {what}", path.display()),
        );
    }
    let mut h = Header::new(Format::Jpeg2000, component, dims);
    h.dictionary = Dictionary::new();
    h.components = count;
    h.pixel = match count {
        1 => Pixel::Scalar,
        3 => Pixel::Rgb,
        _ => Pixel::Vector,
    };
    Ok(h)
}

pub(super) fn read_header(path: &Path, notices: &mut Notices) -> Result<Header> {
    let bytes = file_bytes(path, Format::Jpeg2000)?;
    let (stream, _) = codestream(path, &bytes)?;
    match jpeg2000::read_size(stream) {
        Ok(size) => header(path, &size, notices),
        Err(e) => wrong(path, format!("opj_read_header returns false ({e})")),
    }
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let bytes = file_bytes(path, Format::Jpeg2000)?;
    let (stream, _) = codestream(path, &bytes)?;
    let picture = match jpeg2000::decode(stream) {
        Ok(p) if !p.ended => return wrong(path, "opj_decode_tile_data returns false"),
        Ok(p) => p,
        Err(e) => return wrong(path, format!("opj_decode_tile_data returns false ({e})")),
    };
    let layout = [
        (picture.packed, "its packet headers in the main header"),
        (picture.split, "tiles in several parts"),
        (picture.vacant, "a precinct without code-blocks"),
    ];
    if let Some((_, what)) = layout.iter().find(|(on, _)| *on) {
        let text = format!("'{}' has {what}, which ITK does not read", path.display());
        notices.add(&defects::ITK_147, text);
        if notices.reproduce() {
            return wrong(path, "opj_read_tile_header returns false");
        }
    }
    let (size, planes) = (picture.size, picture.planes);
    let h = header(path, &size, notices)?;
    let (width, height) = (h.size[0], h.size[1]);
    let first = (planes[0].width, planes[0].height);
    if planes
        .iter()
        .any(|p| (p.width, p.height) != first || p.precision.bits != planes[0].precision.bits)
    {
        return wrong(path, "components of several sizes");
    }
    let count = planes.len();
    let wide = h.component.size();
    let mut out = Samples::zeros(h.component, h.values());
    let bytes = out.bytes_mut();
    // Where the first sample lies on ITK's grid, which starts at 0.
    let (left, top) = if (width, height) == first {
        (0, 0)
    } else {
        (size.x[0] as usize, size.y[0] as usize)
    };
    let mixed = notices.reproduce() && wide > 1 && count > 1;
    for (k, p) in planes.iter().enumerate() {
        for (j, row) in p.values.chunks_exact(p.width.max(1)).enumerate() {
            if top + j >= height {
                break;
            }
            let row = &row[..row.len().min(width - left.min(width))];
            let start = ((top + j) * width + left) * count * wide + k * wide;
            for (i, v) in row.iter().enumerate() {
                for (byte, v) in v.to_le_bytes()[..wide].iter().enumerate() {
                    let at = if mixed {
                        start + (i * wide + byte) * count
                    } else {
                        start + i * count * wide + byte
                    };
                    if let Some(to) = bytes.get_mut(at) {
                        *to = *v;
                    }
                }
            }
        }
    }
    Ok((h, out))
}

/// `JPEG2000ImageIO::Write`: a gray picture without loss, the first slice of a volume (ITK-146).
///
/// ITK checks neither the dimensions nor the type of the image it writes (`WriteImageInformation` does, and nobody
/// calls it): of any other type it writes a file without a picture, and so it does when the picture's code is longer than
/// the room it gave it, which happens to small ones (**ITK-159**).
pub(super) fn write(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    let bad = |why: &str| {
        failed(
            Format::Jpeg2000,
            format!("JPEG2000ImageIO failed to write file: {name}\nReason: {why}"),
        )
    };
    let bits = match image.component {
        Component::U8 => 8,
        Component::U16 => 16,
        _ => {
            let what = format!("'{name}' holds unsigned 8-bit or 16-bit integers only");
            notices.add(
                &defects::ITK_159,
                format!("{what}; ITK writes a file without a picture"),
            );
            if !notices.reproduce() {
                return bad("JPEG 2000 writer only supports unsigned char/unsigned short int");
            }
            0
        }
    };
    match image.components {
        1 => {}
        3 => {
            return unsupported(format!(
                "{name}: colours as JPEG 2000 are not supported yet"
            ));
        }
        _ => return bad("JPEG 2000 writer only supports supports 1 or 3 components"),
    }
    let ending = last_extension(name);
    if !matches!(ending, ".j2k" | ".jp2") {
        return bad(&format!("unknown encode format: {ending}"));
    }
    let sizes = &image.geometry.size;
    let size = (sizes[0], sizes.get(1).copied().unwrap_or(1));
    one_slice_only(name, Format::Jpeg2000, sizes[2..].iter().product(), notices)?;
    let data = &image.data[..size.0 * size.1 * image.component.size()];
    if size.0.min(size.1) < 2 {
        // ITK asks for no resolution at all, and its OpenJPEG crashes.
        let what = format!("'{name}': a picture of one row or column");
        notices.add(&defects::ITK_147, format!("{what}, which ITK crashes on"));
        if notices.reproduce() {
            return bad("opj_setup_encoder returns false");
        }
    }
    let writer = jpeg2000::Writer::Itk;
    let samples: Vec<i32> = if bits == 0 {
        Vec::new()
    } else if bits == 8 {
        data.iter().map(|v| i32::from(*v)).collect()
    } else {
        (data.as_chunks::<2>().0.iter())
            .map(|b| i32::from(u16::from_le_bytes([b[0], b[1]])))
            .collect()
    };
    let stream = if bits == 0 {
        jpeg2000::without_picture(size, bits, writer)
    } else {
        match jpeg2000::encode(&samples, size, bits, false, writer) {
            Ok(s) if jpeg2000::has_room(&s, size, bits, writer) => s,
            Ok(s) => {
                let what = format!("'{name}': the code of so small a picture has no room in ITK");
                notices.add(
                    &defects::ITK_159,
                    format!("{what}, which writes a file without it"),
                );
                if notices.reproduce() {
                    jpeg2000::without_picture(size, bits, writer)
                } else {
                    s
                }
            }
            Err(e) => return bad(&e.0),
        }
    };
    let file = if ending == ".jp2" {
        jpeg2000::boxed(&stream, size, bits)
    } else {
        stream
    };
    write_file(Path::new(name), Format::Jpeg2000, &[&file])
}
