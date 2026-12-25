// SPDX-License-Identifier: Apache-2.0
//! Legacy VTK files of structured points (`.vtk`): ITK 5.4.5's `VTKImageIO`. Written as binary
//! big-endian data; read as binary or text. The format holds no direction.
//!
//! **ITK-127.** A `SCALARS` line may stand without a `LOOKUP_TABLE` line (the format's default);
//! ITK then searches the binary data for the end of a line, and refuses the file when it finds
//! none (or only empty lines).

use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::cscan;
use larmorx_core::defects::{self, Notices};

use super::stream::IStream;
use super::{
    Component, Format, Header, Image, Pixel, Result, Samples, copy_voxels, failed, file_bytes,
    has_extension, swap_elements, write_file,
};

fn bad<T>(why: impl std::fmt::Display) -> Result<T> {
    failed(Format::Vtk, why)
}

/// `GetNextLine`: the next line that is not empty, in small letters.
fn next_line(s: &mut IStream<'_>) -> Result<String> {
    for _ in 0..=5 {
        let line = s.line();
        if s.eof {
            return bad("Premature EOF in reading a line");
        }
        if !line.is_empty() {
            return Ok(String::from_utf8_lossy(&line).to_ascii_lowercase());
        }
    }
    bad("Error of GetNextLine due to consecutive 5 empty lines in the given .*vtk file ")
}

pub(super) fn can_read(name: &str, head: &[u8]) -> bool {
    if !has_extension(name, &[".vtk"], true) {
        return false;
    }
    let mut s = IStream::new(head);
    let mut line = String::new();
    for _ in 0..4 {
        match next_line(&mut s) {
            Ok(l) => line = l,
            Err(_) => return false,
        }
    }
    line.contains("structured_points")
}

/// The numbers after a line's first word (`sscanf("%*s %lf %lf %lf")`).
fn numbers(line: &str) -> Vec<f64> {
    line.split_ascii_whitespace()
        .skip(1)
        .map_while(|w| {
            let (v, used) = cscan::strtod(w.as_bytes());
            (used > 0).then_some(v)
        })
        .collect()
}

fn component_of(name: &str) -> Option<Component> {
    Some(match name {
        "unsigned_char" => Component::U8,
        "char" => Component::I8,
        "unsigned_short" => Component::U16,
        "short" => Component::I16,
        "unsigned_int" => Component::U32,
        "int" => Component::I32,
        "unsigned_long" | "unsigned_long_long" => Component::U64,
        "long" | "long_long" => Component::I64,
        "float" => Component::F32,
        "double" => Component::F64,
        n if n.contains("vtktypeuint64") => Component::U64,
        n if n.contains("vtktypeint64") => Component::I64,
        _ => return None,
    })
}

fn type_name(c: Component) -> &'static str {
    match c {
        Component::U8 => "unsigned_char",
        Component::I8 => "char",
        Component::U16 => "unsigned_short",
        Component::I16 => "short",
        Component::U32 => "unsigned_int",
        Component::I32 => "int",
        Component::U64 => "vtktypeuint64",
        Component::I64 => "vtktypeint64",
        Component::F32 => "float",
        Component::F64 => "double",
    }
}

struct Parsed {
    header: Header,
    text: bool,
    /// Where the data start.
    data: usize,
}

fn parse(path: &Path, bytes: &[u8], notices: &mut Notices) -> Result<Parsed> {
    let mut s = IStream::new(bytes);
    next_line(&mut s)?;
    next_line(&mut s)?;
    let kind = next_line(&mut s)?;
    let text = if kind.contains("ascii") {
        true
    } else if kind.contains("binary") {
        false
    } else {
        return bad("Unrecognized type");
    };
    if !next_line(&mut s)?.contains("structured_points") {
        return bad("Not structured points, can't read");
    }
    let line = next_line(&mut s)?;
    if !line.contains("dimensions") {
        return bad("No dimensions defined");
    }
    let dims: Vec<usize> = numbers(&line)
        .iter()
        .map(|&v| v.max(0.0) as usize)
        .collect();
    let [x, y, z] = dims[..] else {
        return bad("No dimensions defined");
    };
    let size = if z <= 1 { vec![x, y] } else { vec![x, y, z] };
    let n = size.len();
    let mut h = Header::new(Format::Vtk, Component::U8, size);
    // VTKImageIO puts nothing into the dictionary.
    h.dictionary = super::Dictionary::new();
    let word = |line: &str, i: usize| -> String {
        line.split_ascii_whitespace()
            .nth(i)
            .unwrap_or("")
            .to_owned()
    };
    let known = |name: &str| match component_of(name) {
        Some(c) => Ok(c),
        None => bad("Unrecognized pixel type"),
    };
    loop {
        let line = next_line(&mut s)?;
        if line.contains("spacing") || line.contains("aspect_ratio") {
            for (a, v) in h.spacing.iter_mut().zip(numbers(&line)) {
                *a = v;
            }
        } else if line.contains("origin") {
            for (a, v) in h.origin.iter_mut().zip(numbers(&line)) {
                *a = v;
            }
        } else if line.contains("vector") {
            h.components = 3;
            h.pixel = Pixel::Vector;
            h.component = known(&word(&line, 2))?;
            break;
        } else if line.contains("color_scalars") {
            h.components = word(&line, 2).parse().unwrap_or(1);
            h.pixel = match h.components {
                1 => Pixel::Scalar,
                3 => Pixel::Rgb,
                4 => Pixel::Rgba,
                _ => Pixel::Vector,
            };
            h.component = if text { Component::F32 } else { Component::U8 };
            break;
        } else if line.contains("scalars") {
            h.components = word(&line, 3).parse().unwrap_or(1);
            if h.components != 1 {
                h.pixel = Pixel::Vector;
            }
            h.component = known(&word(&line, 2))?;
            let at = s.pos;
            match next_line(&mut s) {
                Ok(l) if l.contains("lookup_table") => {}
                Ok(_) => s.pos = at,
                Err(e) => {
                    let name = path.display();
                    if notices.reproduce() {
                        notices.add(
                            &defects::ITK_127,
                            format!("'{name}' has no LOOKUP_TABLE line: refused, as ITK does"),
                        );
                        return Err(e);
                    }
                    notices.add(
                        &defects::ITK_127,
                        format!("'{name}' is read without its LOOKUP_TABLE line; ITK refuses it"),
                    );
                    s.pos = at;
                }
            }
            break;
        } else if line.contains("tensors") {
            h.pixel = Pixel::SymmetricTensor;
            h.components = 6;
            h.component = known(&word(&line, 2))?;
            break;
        }
    }
    debug_assert_eq!(h.size.len(), n);
    Ok(Parsed {
        header: h,
        text,
        data: s.pos,
    })
}

pub(super) fn read_header(path: &Path, notices: &mut Notices) -> Result<Header> {
    // The header ends where the data start: the whole file is the simplest way to it.
    let bytes = file_bytes(path, Format::Vtk)?;
    parse(path, &bytes, notices).map(|p| p.header)
}

/// The upper triangle of a 3 × 3 matrix, row by row.
const UPPER: [usize; 6] = [0, 1, 2, 4, 5, 8];

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let bytes = file_bytes(path, Format::Vtk)?;
    let Parsed {
        header: h,
        text,
        data,
    } = parse(path, &bytes, notices)?;
    let size = h.component.size();
    let mut out = Samples::zeros(h.component, h.values());
    // Nine values stand in the file for a tensor's six.
    let tensor = h.pixel == Pixel::SymmetricTensor;
    let in_file = if tensor { h.voxels() * 9 } else { h.values() };
    let take = |out: &mut [u8], value: &dyn Fn(usize) -> [u8; 8]| {
        for (i, v) in out.chunks_exact_mut(size).enumerate() {
            let at = if tensor { i / 6 * 9 + UPPER[i % 6] } else { i };
            v.copy_from_slice(&value(at)[..size]);
        }
    };
    if text {
        if tensor && !matches!(h.component, Component::F32 | Component::F64) {
            return bad(
                "Per the vtk file format standard, only reading of float and double tensors is \
                 supported.",
            );
        }
        let mut s = IStream::new(&bytes[data..]);
        let mut values: Vec<[u8; 8]> = Vec::with_capacity(in_file);
        for _ in 0..in_file {
            values.push(text_value(&mut s, h.component));
            if s.fail {
                return bad("the text data end before the image or hold no number");
            }
        }
        take(out.bytes_mut(), &|i| values[i]);
        return Ok((h, out));
    }
    let data = &bytes[data..];
    if tensor {
        let mut matrices = vec![0u8; in_file * size];
        copy_voxels(&mut matrices, data, path, Format::Vtk, notices)?;
        take(out.bytes_mut(), &|i| {
            let mut v = [0; 8];
            v[..size].copy_from_slice(&matrices[i * size..(i + 1) * size]);
            v
        });
    } else {
        copy_voxels(out.bytes_mut(), data, path, Format::Vtk, notices)?;
    }
    swap_elements(out.bytes_mut(), size);
    Ok((h, out))
}

/// `stream >> PrintType` cast to the component, as its bytes (small integers are read as `int`).
pub(super) fn text_value(s: &mut IStream<'_>, c: Component) -> [u8; 8] {
    let int =
        |s: &mut IStream<'_>, min: i128, max: i128| (s.read_int(min, max) as i64).to_ne_bytes();
    let (lo, hi) = (i128::from(i32::MIN), i128::from(i32::MAX));
    match c {
        Component::F64 => s.read_f64().to_ne_bytes(),
        Component::F32 => {
            let mut b = [0; 8];
            b[..4].copy_from_slice(&s.read_f32().to_ne_bytes());
            b
        }
        Component::U16 => int(s, 0, i128::from(u16::MAX)),
        Component::I16 => int(s, i128::from(i16::MIN), i128::from(i16::MAX)),
        Component::U8 | Component::I8 | Component::I32 => int(s, lo, hi),
        Component::U32 => int(s, 0, i128::from(u32::MAX)),
        Component::I64 => int(s, i128::from(i64::MIN), i128::from(i64::MAX)),
        Component::U64 => int(s, 0, i128::from(u64::MAX)),
    }
}

pub(super) fn write(name: &str, image: &Image<'_>) -> Result<()> {
    let n = image.ndim();
    if n > 3 {
        return bad("VTK Writer can only write 1, 2 or 3-dimensional images");
    }
    let g = image.geometry;
    let origin = image.origin();
    let c = image.components;
    let pick = |v: &[f64], default: f64| {
        (0..3)
            .map(|i| cfmt::e(v.get(i).copied().unwrap_or(default), 16) + " ")
            .collect::<String>()
    };
    let size: String = (0..3)
        .map(|i| format!("{} ", g.size.get(i).unwrap_or(&1)))
        .collect();
    let attribute = if matches!((image.pixel, c), (Pixel::Rgb, 3) | (Pixel::Rgba, 4))
        && image.component == Component::U8
    {
        format!("COLOR_SCALARS color_scalars {c}\n")
    } else if image.pixel == Pixel::Vector && c == 3 {
        format!("VECTORS vectors {}\n", type_name(image.component))
    } else if image.pixel == Pixel::SymmetricTensor {
        format!("TENSORS tensors {}\n", type_name(image.component))
    } else {
        format!(
            "SCALARS scalars {} {c}\nLOOKUP_TABLE default\n",
            type_name(image.component)
        )
    };
    let head = format!(
        "# vtk DataFile Version 3.0\n\
         VTK File Generated by Insight Segmentation and Registration Toolkit (ITK)\n\
         BINARY\nDATASET STRUCTURED_POINTS\nDIMENSIONS {size}\nSPACING {}\nORIGIN {}\n\
         POINT_DATA {}\n{attribute}",
        pick(&g.spacing, 1.0),
        pick(&origin, 0.0),
        g.size.iter().product::<usize>(),
    );
    let size = image.component.size();
    let mut data = if image.pixel == Pixel::SymmetricTensor {
        // The whole 3 × 3 matrix of each voxel (of a 2D tensor, zeros around it).
        let places: [Option<usize>; 9] = match c {
            6 => [0, 1, 2, 1, 3, 4, 2, 4, 5].map(Some),
            3 => [
                Some(0),
                Some(1),
                None,
                Some(1),
                Some(2),
                None,
                None,
                None,
                None,
            ],
            _ => return bad("Unsupported tensor dimension."),
        };
        let mut data = Vec::with_capacity(image.data.len() / c * 9);
        for voxel in image.data.chunks_exact(c * size) {
            for p in places {
                match p {
                    Some(p) => data.extend_from_slice(&voxel[p * size..(p + 1) * size]),
                    None => data.resize(data.len() + size, 0),
                }
            }
        }
        data
    } else {
        image.data.to_vec()
    };
    swap_elements(&mut data, size);
    write_file(Path::new(name), Format::Vtk, &[head.as_bytes(), &data])
}
