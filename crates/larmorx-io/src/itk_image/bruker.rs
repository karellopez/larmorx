// SPDX-License-Identifier: Apache-2.0
//! Reconstructed images of Bruker's ParaVision (a file `2dseq` beside its `visu_pars`): ITK 5.4.5's `Bruker2dseqImageIO`.
//! The voxels are plain numbers, each frame with a slope and an offset of its own; everything else is said in the
//! parameter files, written as JCAMP-DX.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use larmorx_core::defects::{self, Notices};

use super::stream::IStream;
use super::{Component, Dictionary, Format, Header, Result, Samples, Value, failed};

/// A parameter, by what ITK makes of its text.
#[derive(Clone, Debug, PartialEq)]
enum Parameter {
    Text(Vec<u8>),
    Number(f64),
    Texts,
    Numbers(Vec<f64>),
    TextLists(Vec<Vec<Vec<u8>>>),
    NumberLists(Vec<Vec<f64>>),
}

type Parameters = BTreeMap<Vec<u8>, Parameter>;

fn wrong<T>(reason: impl std::fmt::Display) -> Result<T> {
    failed(Format::Bruker, reason)
}

fn beside(path: &Path, name: &str) -> PathBuf {
    std::path::absolute(path)
        .unwrap_or_else(|_| path.to_owned())
        .with_file_name(name)
}

/// The name Bruker gives the file, beside its parameters.
pub(super) fn can_read(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "2dseq") && beside(path, "visu_pars").is_file()
}

/// Whether ITK takes this file, of another name, for a `2dseq` file: any file beside a `visu_pars`.
pub(super) fn takes(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n != "2dseq") && beside(path, "visu_pars").is_file()
}

/// The numbers at the start of a text, a comma after each.
fn numbers(text: &[u8]) -> Vec<f64> {
    let mut s = IStream::new(text);
    let mut out = Vec::new();
    while let Some(v) = s.next_f64() {
        if s.fail {
            break;
        }
        out.push(v);
        if let Some(c) = s.get() {
            if c != b',' {
                s.unget();
            }
        } else {
            break;
        }
    }
    out
}

fn find(text: &[u8], c: u8, from: usize) -> Option<usize> {
    text.get(from..)?
        .iter()
        .position(|b| *b == c)
        .map(|k| from + k)
}

/// The entries of a list in brackets, split at the commas as ITK splits them.
fn entries(text: &[u8], open: usize, close: usize) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut start = open + 1;
    let mut end = find(text, b',', start);
    while start < close {
        let stop = end.unwrap_or(text.len()).max(start);
        out.push(text[start..stop].to_vec());
        let Some(e) = end else {
            break;
        };
        // The comma and a blank.
        start = e + 2;
        end = Some(find(text, b',', start + 1).map_or(close, |e| e.min(close)));
    }
    out
}

/// `ReadJCAMPDX`: adds the parameters of a file.
fn read_parameters(path: &Path, out: &mut Parameters) -> Result<()> {
    let bytes = std::fs::read(path).unwrap_or_default();
    let mut lines: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    // Eight lines of the file's own title, version, type, ...
    let mut at = 8;
    while let Some(line) = lines.get(at) {
        at += 1;
        if line.starts_with(b"$$") || line.starts_with(b"##END") {
            continue;
        }
        let shown = String::from_utf8_lossy(line);
        let Some(rest) = line.strip_prefix(b"##$") else {
            return wrong(format!("Failed to parse Bruker JCAMPDX: {shown}"));
        };
        let Some(equals) = find(rest, b'=', 0) else {
            return wrong(format!(
                "Invalid Bruker JCAMPDX parameter line (Missing =): {shown}"
            ));
        };
        let (name, text) = (rest[..equals].to_vec(), &rest[equals + 1..]);
        if text.first() != Some(&b'(') {
            let mut s = IStream::new(text);
            let value = match s.next_f64() {
                Some(v) if !s.fail => Parameter::Number(v),
                _ => Parameter::Text(text.to_vec()),
            };
            out.insert(name, value);
            continue;
        }
        // The size stands on this line, the values on the next ones.
        let mut values = Vec::new();
        loop {
            match lines.get(at) {
                None => return wrong(format!("the parameter {shown} has no end")),
                Some(l) if matches!(l.first(), Some(b'#' | b'$')) => break,
                Some(l) => values.extend_from_slice(l),
            }
            at += 1;
        }
        let texts = values.contains(&b'<');
        let mut open = find(&values, b'(', 0);
        let value = if open.is_none() {
            if texts {
                Parameter::Texts
            } else {
                Parameter::Numbers(numbers(&values))
            }
        } else {
            let (mut words, mut lists) = (Vec::new(), Vec::new());
            while let Some(o) = open {
                let Some(close) = find(&values, b')', o) else {
                    return wrong(format!("the parameter {shown} has a list without its end"));
                };
                if texts {
                    words.push(entries(&values, o, close));
                } else {
                    // ITK reads from the bracket itself, which is no number: the list stays empty.
                    lists.push(numbers(&values[o..close]));
                }
                open = find(&values, b'(', close);
            }
            if texts {
                Parameter::TextLists(words)
            } else {
                Parameter::NumberLists(lists)
            }
        };
        out.insert(name, value);
    }
    Ok(())
}

/// What the parameters say of the image and of the frames in the file.
struct Description {
    header: Header,
    stored: Component,
    big: bool,
    slopes: Vec<f64>,
    offsets: Vec<f64>,
    frames: usize,
    /// The voxels of a frame.
    frame: usize,
    /// The volumes that vary faster than the slices.
    swapped: usize,
    reversed: bool,
}

fn missing<T>(name: &str) -> Result<T> {
    wrong(format!("Could not read parameter: {name}"))
}

fn number(p: &Parameters, name: &str) -> Result<f64> {
    match p.get(name.as_bytes()) {
        Some(Parameter::Number(v)) => Ok(*v),
        _ => missing(name),
    }
}

fn list<'a>(p: &'a Parameters, name: &str, least: usize) -> Result<&'a [f64]> {
    match p.get(name.as_bytes()) {
        Some(Parameter::Numbers(v)) if v.len() >= least => Ok(v),
        _ => missing(name),
    }
}

fn text<'a>(p: &'a Parameters, name: &str) -> Result<&'a [u8]> {
    match p.get(name.as_bytes()) {
        Some(Parameter::Text(v)) => Ok(v),
        _ => missing(name),
    }
}

/// The parameters as ITK's dictionary keeps them.
fn dictionary(p: Parameters) -> Dictionary {
    let mut d = Dictionary::new();
    for (name, value) in p {
        let value = match value {
            Parameter::Text(t) => Value::Text(t),
            Parameter::Number(v) => Value::Double(v),
            Parameter::Numbers(v) => Value::Doubles(v),
            Parameter::NumberLists(v) => Value::Lists(v),
            Parameter::Texts => Value::Other(
                "St6vectorINSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEESaIS5_EE",
            ),
            Parameter::TextLists(_) => Value::Other(
                "St6vectorIS_INSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEESaIS5_EESaIS7_EE",
            ),
        };
        d.set(name, value);
    }
    d.text("ITK_InputFilterName", Format::Bruker.class());
    d
}

/// An image of one dimension.
///
/// **ITK-158.** ITK takes its second dimension to be 0 and so scales no value. With `fix` they are scaled.
fn spectrum(
    path: &Path,
    p: Parameters,
    stored: Component,
    big: bool,
    frames: usize,
    notices: &mut Notices,
) -> Result<Description> {
    let (size, extent) = (
        list(&p, "VisuCoreSize", 1)?[0],
        list(&p, "VisuCoreExtent", 1)?[0],
    );
    if !(1.0..1e9).contains(&size) {
        return wrong("an image without voxels");
    }
    let of = |name: &str| list(&p, name, 1).map(|v| v[0]);
    let mut scale = (of("VisuCoreDataSlope")?, of("VisuCoreDataOffs")?);
    if scale != (1.0, 0.0) {
        let what = format!(
            "'{}' has one dimension: its slope and offset",
            path.display()
        );
        if notices.reproduce() {
            notices.add(&defects::ITK_158, format!("{what} are left out, as in ITK"));
            scale = (1.0, 0.0);
        } else {
            notices.add(
                &defects::ITK_158,
                format!("{what} are applied; ITK leaves them out"),
            );
        }
    }
    if frames != 1 && notices.fix() {
        return wrong(format!("{frames} spectra, of which ITK reads the first"));
    }
    let mut h = Header::new(Format::Bruker, Component::F32, vec![size as usize]);
    h.spacing = vec![extent / size];
    h.dictionary = dictionary(p);
    Ok(Description {
        frame: h.size[0],
        header: h,
        stored,
        big,
        slopes: vec![scale.0],
        offsets: vec![scale.1],
        frames: 1,
        swapped: 1,
        reversed: false,
    })
}

/// `Bruker2dseqImageIO::ReadImageInformation`.
fn describe(path: &Path, notices: &mut Notices) -> Result<Description> {
    let mut p = Parameters::new();
    read_parameters(&beside(path, "visu_pars"), &mut p)?;
    let method = beside(path, "x").parent().map(|d| d.join("../../method"));
    if let Some(m) = method.filter(|m| m.is_file()) {
        read_parameters(&m, &mut p)?;
    }
    let stored = match text(&p, "VisuCoreWordType")? {
        b"_8BIT_SGN_INT" => Component::I8,
        b"_8BIT_UNSGN_INT" => Component::U8,
        b"_16BIT_SGN_INT" => Component::I16,
        b"_32BIT_SGN_INT" => Component::I32,
        b"_32BIT_FLOAT" => Component::F32,
        t => {
            let t = String::from_utf8_lossy(t);
            return wrong(format!("VisuCoreWordType parameter is invalid: {t}"));
        }
    };
    let big = match text(&p, "VisuCoreByteOrder")? {
        b"littleEndian" => false,
        b"bigEndian" => true,
        t => {
            let t = String::from_utf8_lossy(t);
            return wrong(format!("VisuCoreByteOrder parameter is invalid: {t}"));
        }
    };
    let dims = number(&p, "VisuCoreDim")? as usize;
    let frames = number(&p, "VisuCoreFrameCount")? as usize;
    if dims == 1 {
        return spectrum(path, p, stored, big, frames, notices);
    }
    let size = list(&p, "VisuCoreSize", if dims == 2 { 2 } else { 3 })?;
    let extent = list(&p, "VisuCoreExtent", if dims == 2 { 2 } else { 3 })?;
    let position = list(&p, "VisuCorePosition", 3)?;
    let mut half = [
        extent[0] / (2.0 * size[0]),
        extent[1] / (2.0 * size[1]),
        0.0,
    ];
    let mut reverse = 1.0;
    let mut swapped = 1;
    let (slices, thick, volumes) = if dims == 2 {
        let slices = position.len() / 3;
        let step: Vec<f64> = if slices > 1 {
            (0..3).map(|k| position[3 + k] - position[k]).collect()
        } else {
            Vec::new()
        };
        let thick = if slices == 1 {
            list(&p, "VisuCoreFrameThickness", 1)?[0]
        } else {
            step.iter().fold(0.0, |s, v| s + v * v).sqrt()
        };
        let Some(Parameter::TextLists(groups)) = p.get(&b"VisuFGOrderDesc"[..]) else {
            return wrong("Could not find order description field");
        };
        let mut volumes = 1usize;
        let mut before = true;
        for g in groups {
            let [count, kind, ..] = &g[..] else {
                return missing("VisuFGOrderDesc");
            };
            if kind == b"<FG_SLICE>" {
                before = false;
                continue;
            }
            let Some(n) = super::ge::number(count).and_then(|n| usize::try_from(n).ok()) else {
                return missing("VisuFGOrderDesc");
            };
            volumes = volumes.saturating_mul(n);
            if before {
                swapped *= n.max(1);
            }
        }
        // "There appears to be a bug in 2dseq orientations for Coronal 2D slices."
        if slices > 1 && step[1] != 0.0 {
            reverse = -1.0;
        }
        (slices, thick, volumes)
    } else {
        half[2] = extent[2] / (2.0 * size[2]);
        let slices = size[2] as usize;
        (slices, extent[2] / slices as f64, frames)
    };
    let orient = list(&p, "VisuCoreOrientation", 9)?;
    let mut shape = vec![size[0] as usize, size[1] as usize, slices];
    let mut spacing = vec![extent[0] / size[0], extent[1] / size[1], thick];
    let mut origin: Vec<f64> = (0..3)
        .map(|r| position[r] + (0..3).fold(0.0, |s, c| s + orient[3 * r + c] * half[c]))
        .collect();
    let row = |r: usize, sign: f64| orient[3 * r..3 * r + 3].iter().map(|v| sign * v).collect();
    let mut direction: Vec<Vec<f64>> = vec![row(0, 1.0), row(1, 1.0), row(2, reverse)];
    if volumes > 1 {
        shape.push(volumes);
        // Milliseconds.
        spacing.push(list(&p, "VisuAcqRepetitionTime", 1).map_or(1.0, |v| v[0] / 1e3));
        origin.push(0.0);
        direction.push(vec![0.0, 0.0, 0.0, 1.0]);
    }
    let whole = shape
        .iter()
        .try_fold(1usize, |n, d| n.checked_mul(*d))
        .filter(|n| (1..1 << 40).contains(n));
    let Some(whole) = whole else {
        return wrong("an image without voxels");
    };
    let frame = shape[0] * shape[1] * if dims == 3 { slices } else { 1 };
    let (slopes, offsets) = (
        list(&p, "VisuCoreDataSlope", frames)?.to_vec(),
        list(&p, "VisuCoreDataOffs", frames)?.to_vec(),
    );
    if frame.checked_mul(frames) != Some(whole) {
        return wrong(format!(
            "{frames} frames of {frame} voxels in an image of {whole}"
        ));
    }

    // The voxels are floats whatever they are stored as.
    let mut h = Header::new(Format::Bruker, Component::F32, shape);
    (h.spacing, h.origin, h.direction) = (spacing, origin, direction);
    let reversed = p.get(&b"VisuCoreDiskSliceOrder"[..])
        == Some(&Parameter::Text(b"disk_reverse_slice_order".to_vec()));
    h.dictionary = dictionary(p);
    Ok(Description {
        header: h,
        stored,
        big,
        slopes,
        offsets,
        frames,
        frame,
        swapped,
        reversed,
    })
}

pub(super) fn read_header(path: &Path, notices: &mut Notices) -> Result<Header> {
    Ok(describe(path, notices)?.header)
}

/// `Bruker2dseqImageIO::Read`.
pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let d = describe(path, notices)?;
    let size = d.stored.size();
    let count = d.header.values();
    let bytes = match std::fs::read(path) {
        Ok(b) if b.len() >= count * size => b,
        _ => return wrong(format!("Failed to read file: {}", path.display())),
    };
    let along = |k: usize| d.header.size.get(k).copied().unwrap_or(1);
    let [x, y, z] = [along(0), along(1), along(2)];
    let slice = x * y;
    let mut out = vec![0f32; count];
    for f in 0..d.frames {
        let (slope, offset) = (d.slopes[f], d.offsets[f]);
        for s in 0..d.frame / slice {
            // The place of this slice of the file: frames run over the volumes of `swapped`, then the slices.
            let k = f * (d.frame / slice) + s;
            let (volume, own) = if d.swapped > 1 {
                (
                    k / (z * d.swapped) * d.swapped + k % d.swapped,
                    k / d.swapped % z,
                )
            } else {
                (k / z, k % z)
            };
            let own = if d.reversed { z - 1 - own } else { own };
            let to = &mut out[(volume * z + own) * slice..][..slice];
            for (v, b) in to
                .iter_mut()
                .zip(bytes[k * slice * size..].chunks_exact(size))
            {
                let mut raw = [0u8; 4];
                raw[..size].copy_from_slice(b);
                if d.big {
                    raw[..size].reverse();
                }
                let value = match d.stored {
                    Component::I8 => f32::from(raw[0] as i8),
                    Component::U8 => f32::from(raw[0]),
                    Component::I16 => f32::from(i16::from_le_bytes([raw[0], raw[1]])),
                    Component::I32 => i32::from_le_bytes(raw) as f32,
                    _ => f32::from_le_bytes(raw),
                };
                *v = (f64::from(value) * slope + offset) as f32;
            }
        }
    }
    Ok((d.header, Samples::F32(out)))
}
