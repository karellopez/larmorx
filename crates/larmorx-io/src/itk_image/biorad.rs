// SPDX-License-Identifier: Apache-2.0
//! BioRad confocal stacks (`.pic`): ITK 5.4.5's `BioRadImageIO`. A header of 76 little-endian bytes,
//! voxels of 8 or 16 bits, and notes that may name the axes' spacing. Written with the spacing
//! along x alone, as the magnification.
//!
//! - **ITK-144.** 16-bit voxels are written with their bytes in the other order than the one the
//!   format has and ITK reads.
//! - **ITK-145.** The notes of a stack are looked for after its first slice, inside the voxels,
//!   and the spacing they name is dropped when any note of another variable follows.

use std::path::Path;

use larmorx_core::defects::{self, Notices};

use super::stream::IStream;
use super::{
    Component, Dictionary, Format, Header, Image, Result, Samples, failed, file_bytes,
    has_extension, swap_elements, write_file,
};

const HEADER: usize = 76;
const NOTE: usize = 96;
const MAGIC: u16 = 12345;

pub(super) fn can_read(name: &str, head: &[u8]) -> bool {
    has_extension(name, &[".PIC", ".pic"], false) && head.len() >= 56 && u16_at(head, 54) == MAGIC
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// The spacing along x, y and z that the notes name, in millimetres; `reproduce`: whether the last
/// note of a variable names an axis at all.
fn notes(b: &[u8], start: usize, reproduce: bool) -> [Option<f64>; 3] {
    let mut spacing = [None; 3];
    let mut last_is_axis = false;
    for note in b.get(start..).unwrap_or(&[]).chunks(NOTE) {
        if note.len() < NOTE || u16_at(note, 10) != 20 {
            continue;
        }
        last_is_axis = false;
        let text = &note[16..NOTE - 1];
        let end = text.iter().position(|b| *b == 0).unwrap_or(text.len());
        let mut s = IStream::new(&text[..end]);
        let label = s.word();
        let kind = s.read_int(i128::from(i16::MIN), i128::from(i16::MAX));
        if kind & 0xff != 1 {
            continue;
        }
        let axis = match label.as_slice() {
            b"AXIS_2" => 0,
            b"AXIS_3" => 1,
            b"AXIS_4" => 2,
            _ => continue,
        };
        s.read_f64();
        spacing[axis] = Some(s.read_f64() * 1000.0);
        last_is_axis = true;
    }
    if reproduce && !last_is_axis {
        return [None; 3];
    }
    spacing
}

fn parse(path: &Path, b: &[u8], notices: &mut Notices) -> Result<Header> {
    if b.len() < HEADER {
        return failed(Format::BioRad, "Cannot read requested file");
    }
    let (nx, ny, slices) = (u16_at(b, 0), u16_at(b, 2), u16_at(b, 4));
    let size: Vec<usize> = if slices == 1 {
        vec![nx.into(), ny.into()]
    } else {
        vec![nx.into(), ny.into(), slices.into()]
    };
    let voxels = usize::from(nx) * usize::from(ny) * usize::from(slices);
    let component = if u16_at(b, 14) == 1 || b.len() - HEADER == voxels {
        Component::U8
    } else if b.len() - HEADER == 2 * voxels {
        Component::U16
    } else {
        return failed(Format::BioRad, "Cannot read requested file");
    };
    let mut h = Header::new(Format::BioRad, component, size);
    h.dictionary = Dictionary::new();
    let magnification = f32::from_le_bytes(b[66..70].try_into().expect("four bytes"));
    let lens = u16_at(b, 64) as i16;
    h.spacing.fill(f64::from(magnification / f32::from(lens)));
    if b[10..14] != [0; 4] {
        let slice = usize::from(nx) * usize::from(ny) * component.size();
        let after = |slices: usize| HEADER + slice * slices;
        let whole = notes(b, after(usize::from(slices)), false);
        let as_itk = notes(b, after(1), true);
        let found = if notices.reproduce() { as_itk } else { whole };
        if whole != as_itk {
            let name = path.display();
            notices.add(
                &defects::ITK_145,
                if notices.fix() {
                    format!("the spacing of '{name}' is the one its notes name; ITK misses it")
                } else {
                    format!("the spacing of '{name}' is read as ITK reads its notes")
                },
            );
        }
        if found != [None; 3] {
            // An axis no note names keeps ITK's default.
            for (s, f) in h.spacing.iter_mut().zip(found) {
                *s = f.unwrap_or(1.0);
            }
        }
    }
    Ok(h)
}

pub(super) fn read_header(path: &Path, notices: &mut Notices) -> Result<Header> {
    parse(path, &file_bytes(path, Format::BioRad)?, notices)
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let b = file_bytes(path, Format::BioRad)?;
    let h = parse(path, &b, notices)?;
    let mut out = Samples::zeros(h.component, h.values());
    let n = out.bytes().len();
    let Some(data) = b.get(HEADER..HEADER + n) else {
        return failed(
            Format::BioRad,
            format!(
                "Read failed: Wanted {n} bytes, but read {} bytes.",
                b.len() - HEADER
            ),
        );
    };
    out.bytes_mut().copy_from_slice(data);
    Ok((h, out))
}

pub(super) fn write(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    let n = image.ndim();
    if !(2..=3).contains(&n) {
        return failed(
            Format::BioRad,
            "BioRad Writer can only write 2 or 3-dimensional images",
        );
    }
    let (byte_format, top) = match image.component {
        Component::U8 => (1u16, 255u16),
        Component::U16 => (0, 65535),
        _ => return failed(Format::BioRad, "Component type not supported."),
    };
    let g = image.geometry;
    let mut head = vec![0u8; HEADER];
    let mut put = |at: usize, v: u16| head[at..at + 2].copy_from_slice(&v.to_le_bytes());
    put(0, g.size[0] as u16);
    put(2, g.size[1] as u16);
    put(4, g.size.get(2).copied().unwrap_or(1) as u16);
    put(8, top);
    put(14, byte_format);
    put(54, MAGIC);
    put(58, top);
    put(64, 1);
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name).as_bytes();
    let k = file.len().min(31);
    head[18..18 + k].copy_from_slice(&file[..k]);
    head[66..70].copy_from_slice(&(g.spacing[0] as f32).to_le_bytes());
    let mut data = image.data.to_vec();
    if image.component == Component::U16 {
        if notices.reproduce() {
            swap_elements(&mut data, 2);
            notices.add(
                &defects::ITK_144,
                format!("the bytes of the 16-bit voxels of '{name}' are in ITK's order, which nothing reads"),
            );
        } else {
            notices.add(
                &defects::ITK_144,
                format!("the 16-bit voxels of '{name}' are written little-endian, as the format has them; ITK swaps them"),
            );
        }
    }
    write_file(Path::new(name), Format::BioRad, &[&head, &data])
}
