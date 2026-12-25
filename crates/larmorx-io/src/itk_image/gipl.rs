// SPDX-License-Identifier: Apache-2.0
//! Guy's Image Processing Lab's format (`.gipl`, `.gipl.gz`): ITK 5.4.5's `GiplImageIO`. A
//! header of 256 big-endian bytes and the voxels; no direction.
//!
//! **ITK-134.** ITK writes the header of an image of 32-bit integers and then throws ("Pixel Type
//! Unknown"): neither writing nor reading them works, though the format has the types.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{self, Notices};

use super::{
    Component, Dictionary, Format, Header, Image, Result, Samples, copy_voxels, failed, gz_bytes,
    swap_elements,
};

const MAGIC: u32 = 0xefff_e9b0;
const MAGIC2: u32 = 0x2ae3_89b8;
const HEADER: usize = 256;

pub(super) fn has_name(name: &str) -> bool {
    name.ends_with(".gipl") || name.ends_with(".gipl.gz")
}

pub(super) fn can_read(path: &Path, name: &str) -> bool {
    has_name(name)
        && super::gz_head(path, HEADER).is_ok_and(|h| {
            h.len() == HEADER && matches!(be32(&h, 252), m if m == MAGIC || m == MAGIC2)
        })
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().expect("four bytes"))
}

fn component_of(code: u16) -> Option<Component> {
    Some(match code {
        1 | 8 => Component::U8,
        7 => Component::I8,
        15 => Component::I16,
        16 => Component::U16,
        31 => Component::U32,
        32 => Component::I32,
        64 => Component::F32,
        65 => Component::F64,
        _ => return None,
    })
}

fn code_of(c: Component) -> Option<u16> {
    Some(match c {
        Component::I8 => 7,
        Component::U8 => 8,
        Component::I16 => 15,
        Component::U16 => 16,
        Component::U32 => 31,
        Component::I32 => 32,
        Component::F32 => 64,
        Component::F64 => 65,
        Component::I64 | Component::U64 => return None,
    })
}

fn parse(b: &[u8]) -> Result<Header> {
    let u16_at = |at: usize| u16::from_be_bytes([b[at], b[at + 1]]);
    // The first three sizes count as axes when they are not 0, the fourth when it is above 1.
    let n = (0..4)
        .filter(|&i| u16_at(2 * i) > u16::from(i == 3))
        .count();
    let size: Vec<usize> = (0..n).map(|i| usize::from(u16_at(2 * i))).collect();
    let Some(component) = component_of(u16_at(8)) else {
        return failed(Format::Gipl, "Pixel Type Unknown");
    };
    let mut h = Header::new(Format::Gipl, component, size);
    h.dictionary = Dictionary::new();
    for i in 0..n {
        h.spacing[i] = f64::from(f32::from_bits(be32(b, 10 + 4 * i)));
        let at = 204 + 8 * i;
        h.origin[i] = f64::from_be_bytes(b[at..at + 8].try_into().expect("eight bytes"));
    }
    Ok(h)
}

pub(super) fn read_header(path: &Path) -> Result<Header> {
    match super::gz_head(path, HEADER) {
        Ok(b) if b.len() == HEADER => parse(&b),
        _ => failed(Format::Gipl, "File cannot be read"),
    }
}

/// ITK-134's notice, and whether to go on.
fn integers(c: Component, name: &str, notices: &mut Notices, verb: &str) -> Result<()> {
    if !matches!(c, Component::I32 | Component::U32) {
        return Ok(());
    }
    if notices.reproduce() {
        notices.add(
            &defects::ITK_134,
            format!("the 32-bit integers of '{name}' are not {verb}, as in ITK"),
        );
        return failed(Format::Gipl, "Pixel Type Unknown");
    }
    notices.add(
        &defects::ITK_134,
        format!(
            "the 32-bit integers of '{name}' are {verb}; ITK stops with \"Pixel Type Unknown\""
        ),
    );
    Ok(())
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let Ok(b) = gz_bytes(path) else {
        return failed(Format::Gipl, "Error reading image data.");
    };
    if b.len() < HEADER {
        return failed(Format::Gipl, "File cannot be read");
    }
    let h = parse(&b)?;
    integers(h.component, &path.to_string_lossy(), notices, "read")?;
    let mut out = Samples::zeros(h.component, h.values());
    copy_voxels(out.bytes_mut(), &b[HEADER..], path, Format::Gipl, notices)?;
    swap_elements(out.bytes_mut(), h.component.size());
    Ok((h, out))
}

pub(super) fn write(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    let Some(code) = code_of(image.component) else {
        return failed(Format::Gipl, "Invalid type");
    };
    integers(image.component, name, notices, "written")?;
    let g = image.geometry;
    let origin = image.origin();
    let mut head = Vec::with_capacity(HEADER + image.data.len());
    for i in 0..4 {
        // `unsigned short`: the low 16 bits.
        head.extend_from_slice(&(*g.size.get(i).unwrap_or(&1) as u16).to_be_bytes());
    }
    head.extend_from_slice(&code.to_be_bytes());
    for i in 0..4 {
        head.extend_from_slice(&(*g.spacing.get(i).unwrap_or(&1.0) as f32).to_be_bytes());
    }
    head.extend_from_slice(b"No Patient Information");
    head.resize(204, 0);
    for i in 0..4 {
        head.extend_from_slice(&origin.get(i).unwrap_or(&0.0).to_be_bytes());
    }
    head.resize(252, 0);
    head.extend_from_slice(&MAGIC.to_be_bytes());
    head.extend_from_slice(image.data);
    swap_elements(&mut head[HEADER..], image.component.size());
    super::write_with(Path::new(name), Format::Gipl, |f| {
        if name.ends_with(".gz") {
            super::gzip_into(f, &head, 6)
        } else {
            f.write_all(&head)
        }
    })
}
