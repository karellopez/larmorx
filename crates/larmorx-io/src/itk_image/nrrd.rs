// SPDX-License-Identifier: Apache-2.0 AND Zlib
//! NRRD (`.nrrd`, `.nhdr` with `.raw.gz`): ITK's `NrrdImageIO` over the NrrdIO library ITK 5.4.5
//! bundles (Teem 1.11.1's NrrdIO, Gordon Kindlmann and others, zlib-style terms).
//!
//! The one axis that is not a domain axis (`kinds`) holds the voxel's components, wherever it
//! stands in the file; space directions and origin are turned to LPS from the RAS and LAS spaces.
//! Files are written with gzip data (level 2), the image's dictionary as key/value pairs.

use std::io::Read;
use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::cscan;

use crate::itk_transform::{itk_number, itk_number_f32};

use super::{
    Component, Dictionary, Format, Header, Image, Pixel, Result, Samples, Value, beside, failed,
    file_bytes, has_extension, swap_elements, write_file,
};

pub(super) const EXTENSIONS: [&str; 2] = [".nrrd", ".nhdr"];

pub(super) fn can_read(name: &str, head: &[u8]) -> bool {
    has_extension(name, &EXTENSIONS, true) && head.starts_with(b"NRRD")
}

/// The spaces with their dimension; the names that stand for the same.
const SPACES: [(&str, usize, &[&str]); 12] = [
    (
        "right-anterior-superior",
        3,
        &["right anterior superior", "rightanteriorsuperior", "RAS"],
    ),
    (
        "left-anterior-superior",
        3,
        &["left anterior superior", "leftanteriorsuperior", "LAS"],
    ),
    (
        "left-posterior-superior",
        3,
        &["left posterior superior", "leftposteriorsuperior", "LPS"],
    ),
    (
        "right-anterior-superior-time",
        4,
        &[
            "right anterior superior time",
            "rightanteriorsuperiortime",
            "RAST",
        ],
    ),
    (
        "left-anterior-superior-time",
        4,
        &[
            "left anterior superior time",
            "leftanteriorsuperiortime",
            "LAST",
        ],
    ),
    (
        "left-posterior-superior-time",
        4,
        &[
            "left posterior superior time",
            "leftposteriorsuperiortime",
            "LPST",
        ],
    ),
    ("scanner-xyz", 3, &[]),
    ("scanner-xyz-time", 4, &["scanner-xyzt"]),
    ("3D-right-handed", 3, &["3D right handed", "3Drighthanded"]),
    ("3D-left-handed", 3, &["3D left handed", "3Dlefthanded"]),
    (
        "3D-right-handed-time",
        4,
        &["3D right handed time", "3Drighthandedtime"],
    ),
    (
        "3D-left-handed-time",
        4,
        &["3D left handed time", "3Dlefthandedtime"],
    ),
];
const LPS: usize = 2;

/// The kinds of an axis: name, other names, the size it asks for (0: any), what ITK calls a
/// voxel whose components lie along it (`None`: a domain axis, or a kind ITK does not know).
#[allow(clippy::type_complexity)]
const KINDS: [(&str, &[&str], usize, Option<Pixel>); 31] = [
    ("domain", &[], 0, None),
    ("space", &[], 0, None),
    ("time", &[], 0, None),
    ("list", &[], 0, Some(Pixel::Vector)),
    ("point", &[], 0, Some(Pixel::Point)),
    ("vector", &["contravariant-vector"], 0, Some(Pixel::Vector)),
    ("covariant-vector", &[], 0, Some(Pixel::CovariantVector)),
    ("normal", &[], 0, Some(Pixel::CovariantVector)),
    ("stub", &[], 1, Some(Pixel::Scalar)),
    ("scalar", &[], 1, Some(Pixel::Scalar)),
    ("complex", &[], 2, Some(Pixel::Complex)),
    ("2-vector", &[], 2, Some(Pixel::Vector)),
    ("3-color", &[], 3, Some(Pixel::Rgb)),
    ("RGB-color", &["RGBcolor", "RGB"], 3, Some(Pixel::Rgb)),
    ("HSV-color", &["HSVcolor", "HSV"], 3, Some(Pixel::Vector)),
    ("XYZ-color", &[], 3, Some(Pixel::Vector)),
    ("4-color", &[], 4, Some(Pixel::Rgba)),
    ("RGBA-color", &["RGBAcolor", "RGBA"], 4, Some(Pixel::Rgba)),
    ("3-vector", &[], 3, Some(Pixel::Vector)),
    ("3-gradient", &[], 3, Some(Pixel::CovariantVector)),
    ("3-normal", &[], 3, Some(Pixel::CovariantVector)),
    ("4-vector", &[], 4, Some(Pixel::Vector)),
    ("quaternion", &[], 4, Some(Pixel::Vector)),
    (
        "2D-symmetric-matrix",
        &["2D-sym-matrix", "2D-symmetric-tensor", "2D-sym-tensor"],
        3,
        Some(Pixel::Vector),
    ),
    (
        "2D-masked-symmetric-matrix",
        &[
            "2D-masked-sym-matrix",
            "2D-masked-symmetric-tensor",
            "2D-masked-sym-tensor",
        ],
        4,
        Some(Pixel::Vector),
    ),
    ("2D-matrix", &["2D-tensor"], 4, Some(Pixel::Vector)),
    (
        "2D-masked-matrix",
        &["2D-masked-tensor"],
        5,
        Some(Pixel::Vector),
    ),
    (
        "3D-symmetric-matrix",
        &["3D-sym-matrix", "3D-symmetric-tensor", "3D-sym-tensor"],
        6,
        Some(Pixel::SymmetricTensor),
    ),
    (
        MASKED,
        &[
            "3D-masked-sym-matrix",
            "3D-masked-symmetric-tensor",
            "3D-masked-sym-tensor",
        ],
        7,
        Some(Pixel::SymmetricTensor),
    ),
    ("3D-matrix", &["3D-tensor"], 9, Some(Pixel::Vector)),
    ("3D-masked-matrix", &["3D-masked-tensor"], 10, None),
];
/// The kind whose first component, a mask, ITK leaves out.
const MASKED: &str = "3D-masked-symmetric-matrix";
/// A domain axis's kind (its place in [`KINDS`]).
const DOMAIN: usize = 0;

fn is_domain(kind: Option<usize>) -> bool {
    kind.is_none_or(|k| k < 3)
}

const FIELDS: [(&str, &str); 27] = [
    ("content", ""),
    ("number", ""),
    ("type", ""),
    ("block size", "blocksize"),
    ("dimension", ""),
    ("space", ""),
    ("space dimension", "spacedimension"),
    ("sizes", ""),
    ("spacings", ""),
    ("thicknesses", ""),
    ("axis mins", "axismins"),
    ("axis maxs", "axismaxs"),
    ("space directions", "spacedirections"),
    ("centerings", "centers"),
    ("kinds", ""),
    ("labels", ""),
    ("units", ""),
    ("min", ""),
    ("max", ""),
    ("old min", "oldmin"),
    ("old max", "oldmax"),
    ("endian", ""),
    ("encoding", ""),
    ("line skip", "lineskip"),
    ("byte skip", "byteskip"),
    ("data file", "datafile"),
    // (The rest below, matched apart to keep the list's order that of the format.)
    ("sample units", "sampleunits"),
];
const MORE_FIELDS: [(&str, &str); 3] = [
    ("space units", "spaceunits"),
    ("space origin", "spaceorigin"),
    ("measurement frame", "measurementframe"),
];

/// Names that are matched whatever the case of their letters (`airEnumVal` with `sense` off).
fn named<'a, T>(
    word: &str,
    mut list: impl Iterator<Item = (T, &'a str, &'a [&'a str])>,
) -> Option<T> {
    list.find(|(_, name, others)| {
        name.eq_ignore_ascii_case(word) || others.iter().any(|o| o.eq_ignore_ascii_case(word))
    })
    .map(|(v, _, _)| v)
}

fn field_of(word: &str) -> Option<&'static str> {
    FIELDS
        .iter()
        .chain(&MORE_FIELDS)
        .find(|(a, b)| {
            a.eq_ignore_ascii_case(word) || (!b.is_empty() && b.eq_ignore_ascii_case(word))
        })
        .map(|(a, _)| *a)
}

fn component_of(word: &str) -> Option<Component> {
    Some(match word.to_ascii_lowercase().as_str() {
        "signed char" | "int8" | "int8_t" => Component::I8,
        "uchar" | "unsigned char" | "uint8" | "uint8_t" => Component::U8,
        "short" | "short int" | "signed short" | "signed short int" | "int16" | "int16_t" => {
            Component::I16
        }
        "ushort" | "unsigned short" | "unsigned short int" | "uint16" | "uint16_t" => {
            Component::U16
        }
        "int" | "signed int" | "int32" | "int32_t" => Component::I32,
        "uint" | "unsigned int" | "uint32" | "uint32_t" => Component::U32,
        "longlong"
        | "long long"
        | "long long int"
        | "signed long long"
        | "signed long long int"
        | "int64"
        | "int64_t" => Component::I64,
        "ulonglong" | "unsigned long long" | "unsigned long long int" | "uint64" | "uint64_t" => {
            Component::U64
        }
        "float" => Component::F32,
        "double" => Component::F64,
        _ => return None,
    })
}

fn type_name(c: Component) -> &'static str {
    match c {
        Component::I8 => "signed char",
        Component::U8 => "unsigned char",
        Component::I16 => "short",
        Component::U16 => "unsigned short",
        Component::I32 => "int",
        Component::U32 => "unsigned int",
        Component::I64 => "long long int",
        Component::U64 => "unsigned long long int",
        Component::F32 => "float",
        Component::F64 => "double",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Encoding {
    Raw,
    Ascii,
    Hex,
    Gzip,
}

#[derive(Clone, Debug, Default)]
struct Axis {
    size: usize,
    spacing: Option<f64>,
    thickness: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    direction: Option<Vec<f64>>,
    center: Option<&'static str>,
    kind: Option<usize>,
    label: Vec<u8>,
    units: Vec<u8>,
}

/// Where the data stand.
#[derive(Clone, Debug)]
enum Data {
    /// After the header's empty line.
    Attached(usize),
    /// Files and how many of the array's fastest axes one of them holds.
    Files(Vec<String>, usize),
}

#[derive(Clone, Debug)]
struct Nrrd {
    component: Component,
    encoding: Encoding,
    big_endian: Option<bool>,
    axes: Vec<Axis>,
    space: Option<usize>,
    space_dim: usize,
    origin: Option<Vec<f64>>,
    frame: Option<Vec<Vec<f64>>>,
    content: Vec<u8>,
    old_min: Option<f64>,
    old_max: Option<f64>,
    line_skip: usize,
    byte_skip: i64,
    key_values: Vec<(Vec<u8>, Vec<u8>)>,
    data: Data,
}

fn bad<T>(what: impl std::fmt::Display) -> Result<T> {
    failed(
        Format::Nrrd,
        format!("ReadImageInformation: Error reading the file: {what}"),
    )
}

/// `airUnescape`: `\n` and `\\`.
fn unescape(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        match (s[i], s.get(i + 1)) {
            (b'\\', Some(b'\\')) => {
                out.push(b'\\');
                i += 1;
            }
            (b'\\', Some(b'n')) => {
                out.push(b'\n');
                i += 1;
            }
            (c, _) => out.push(c),
        }
        i += 1;
    }
    out
}

/// A number as `airSingleSscanf` reads it (`nan` and `inf` words included); `Ok(None)` for a
/// number that does not exist (`AIR_EXISTS`).
fn number(word: &str) -> std::result::Result<Option<f64>, String> {
    let lower = word.to_ascii_lowercase();
    if lower.contains("nan") {
        return Ok(None);
    }
    if lower.contains("-inf") {
        return Ok(Some(f64::NEG_INFINITY));
    }
    if lower.contains("inf") {
        return Ok(Some(f64::INFINITY));
    }
    let (v, used) = cscan::strtod(word.as_bytes());
    if used == 0 {
        return Err(format!("couldn't parse \"{word}\" as a number"));
    }
    Ok(Some(v))
}

/// The per-axis numbers of a field, exactly one for each axis.
fn axis_numbers(info: &str, dim: usize) -> Result<Vec<Option<f64>>> {
    let v: std::result::Result<Vec<_>, _> = info.split_whitespace().map(number).collect();
    match v {
        Err(e) => bad(e),
        Ok(v) if v.len() != dim => bad(format!("parsed {} values, but wanted {dim}", v.len())),
        Ok(v) => Ok(v.into_iter().map(|x| x.filter(|x| x.is_finite())).collect()),
    }
}

/// `_nrrdSpaceVectorParse`: one `(a,b,c)` or `none` (`None`) from the front of `rest`.
fn space_vector(rest: &mut &str, dim: usize) -> Result<Option<Vec<f64>>> {
    let s = rest.trim_start_matches([' ', '\t']);
    if let Some(after) = s.strip_prefix("none")
        && (after.is_empty() || after.starts_with([' ', '\t']))
    {
        *rest = after;
        return Ok(None);
    }
    let Some(inside) = s.strip_prefix('(') else {
        return bad(format!("vector in \"{s}\" didn't start with '('"));
    };
    let Some(end) = inside.find(')') else {
        return bad(format!("didn't see ')' at end of vector in \"{inside}\""));
    };
    *rest = &inside[end + 1..];
    let parts: Vec<&str> = inside[..end].split(',').filter(|p| !p.is_empty()).collect();
    if parts.len() != dim {
        return bad(format!(
            "space dimension is {dim}, but seem to have {} coefficients",
            parts.len()
        ));
    }
    let mut v = Vec::with_capacity(dim);
    for p in parts {
        match number(p) {
            Err(e) => return bad(e),
            Ok(x) => v.push(x),
        }
    }
    if v.iter().any(|x| x.is_some_and(f64::is_infinite)) {
        return bad("vector coefficient can't be infinite");
    }
    if v.iter().all(Option::is_none) {
        return Ok(None);
    }
    match v.into_iter().collect::<Option<Vec<f64>>>() {
        Some(v) => Ok(Some(v)),
        None => bad("existance of all space vector coefficients must be consistent"),
    }
}

/// The quoted words of `labels` and `units`.
fn quoted(info: &str, dim: usize) -> Result<Vec<Vec<u8>>> {
    let b = info.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while out.len() < dim {
        while matches!(b.get(i), Some(b' ' | b'\t')) {
            i += 1;
        }
        if b.get(i) != Some(&b'"') {
            return bad(format!("couldn't get quoted string for axis {}", out.len()));
        }
        i += 1;
        let mut word = Vec::new();
        loop {
            match b.get(i) {
                None => return bad("didn't see ending \" soon enough"),
                Some(b'"') => break,
                Some(b'\\') if b.get(i + 1) == Some(&b'"') => {
                    word.push(b'"');
                    i += 1;
                }
                Some(&c) => word.push(c),
            }
            i += 1;
        }
        i += 1;
        out.push(word);
    }
    Ok(out)
}

/// The header of an NRRD file.
fn parse(bytes: &[u8]) -> Result<Nrrd> {
    struct Lines<'a> {
        bytes: &'a [u8],
        at: usize,
    }
    impl<'a> Lines<'a> {
        /// The next line without its end; `None` at the file's end.
        fn next(&mut self) -> Option<&'a [u8]> {
            if self.at >= self.bytes.len() {
                return None;
            }
            let rest = &self.bytes[self.at..];
            let end = rest.iter().position(|&b| b == b'\n');
            let line = &rest[..end.unwrap_or(rest.len())];
            self.at += end.map_or(rest.len(), |e| e + 1);
            Some(line.strip_suffix(b"\r").unwrap_or(line))
        }
    }
    let mut lines = Lines { bytes, at: 0 };
    let magic = lines.next().unwrap_or(&[]);
    if !matches!(
        magic,
        b"NRRD00.01" | b"NRRD0001" | b"NRRD0002" | b"NRRD0003" | b"NRRD0004" | b"NRRD0005"
    ) {
        return bad("this doesn't look like a nrrd file");
    }
    let mut component = None;
    let mut encoding = None;
    let mut big_endian = None;
    let mut dim: Option<usize> = None;
    let mut axes: Vec<Axis> = Vec::new();
    let mut have_sizes = false;
    let (mut space, mut space_dim) = (None, 0usize);
    let (mut origin, mut frame) = (None, None);
    let mut content = Vec::new();
    let (mut old_min, mut old_max) = (None, None);
    let (mut line_skip, mut byte_skip) = (0usize, 0i64);
    let mut key_values: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut data: Option<Data> = None;
    let mut seen: Vec<&'static str> = Vec::new();

    while let Some(line) = lines.next() {
        if line.is_empty() {
            data = data.or(Some(Data::Attached(lines.at)));
            break;
        }
        if line[0] == b'#' {
            continue;
        }
        let text = String::from_utf8_lossy(line).into_owned();
        let known = text
            .find(": ")
            .and_then(|i| field_of(&text[..i]).map(|f| (f, i + 2)));
        let Some((field, at)) = known else {
            let Some(i) = line.windows(2).position(|w| w == b":=") else {
                return bad(format!("didn't see \": \" or \":=\" in line \"{text}\""));
            };
            let (key, value) = (unescape(&line[..i]), unescape(&line[i + 2..]));
            match key_values.iter_mut().find(|(k, _)| *k == key) {
                Some(kv) => kv.1 = value,
                None => key_values.push((key, value)),
            }
            continue;
        };
        if seen.contains(&field) {
            return bad(format!("already set field {field}"));
        }
        seen.push(field);
        let info = text[at..].trim_start_matches([' ', '\t']);
        let word = info.trim_end_matches([' ', '\t']);
        let per_axis = matches!(
            field,
            "sizes"
                | "spacings"
                | "thicknesses"
                | "axis mins"
                | "axis maxs"
                | "space directions"
                | "centerings"
                | "kinds"
                | "labels"
                | "units"
        );
        if per_axis && dim.is_none() {
            return bad(format!("don't yet have a valid dimension for {field}"));
        }
        let n = dim.unwrap_or(0);
        let needs_space = matches!(
            field,
            "space directions" | "space units" | "space origin" | "measurement frame"
        );
        if needs_space && space_dim == 0 {
            return bad(format!(
                "don't yet have a valid space dimension for {field}"
            ));
        }
        match field {
            "content" => content = info.as_bytes().to_vec(),
            "type" => match component_of(word) {
                Some(c) => component = Some(c),
                None => return bad(format!("couldn't parse type \"{word}\"")),
            },
            "dimension" => match word.parse::<usize>() {
                Ok(d @ 1..=16) => {
                    dim = Some(d);
                    axes = vec![Axis::default(); d];
                }
                _ => return bad(format!("couldn't parse dimension from \"{word}\"")),
            },
            "space" => {
                let Some(i) = named(word, SPACES.iter().enumerate().map(|(i, s)| (i, s.0, s.2)))
                else {
                    return bad(format!("couldn't parse space from \"{word}\""));
                };
                if space_dim != 0 {
                    return bad("can't specify space after specifying space dimension");
                }
                space = Some(i);
                space_dim = SPACES[i].1;
            }
            "space dimension" => match word.parse::<usize>() {
                Ok(d @ 1..=8) if space_dim == 0 => space_dim = d,
                _ => return bad(format!("couldn't parse space dimension from \"{word}\"")),
            },
            "sizes" => {
                let sizes: Vec<usize> = info
                    .split_whitespace()
                    .filter_map(|w| w.parse().ok())
                    .collect();
                if sizes.len() != n || sizes.contains(&0) {
                    return bad(format!("couldn't parse {n} positive sizes from \"{info}\""));
                }
                for (a, s) in axes.iter_mut().zip(sizes) {
                    a.size = s;
                }
                have_sizes = true;
            }
            "spacings" | "thicknesses" | "axis mins" | "axis maxs" => {
                let v = axis_numbers(info, n)?;
                for (a, x) in axes.iter_mut().zip(v) {
                    match field {
                        "spacings" => a.spacing = x,
                        "thicknesses" => a.thickness = x,
                        "axis mins" => a.min = x,
                        _ => a.max = x,
                    }
                }
                if field == "spacings" && axes.iter().any(|a| a.spacing == Some(0.0)) {
                    return bad("axis spacing (0) invalid");
                }
            }
            "space directions" => {
                let mut rest = info;
                for a in &mut axes {
                    a.direction = space_vector(&mut rest, space_dim)?;
                }
                if !rest.trim().is_empty() {
                    return bad(format!("seem to have more than expected {n} directions"));
                }
            }
            "centerings" => {
                let words: Vec<&str> = info.split_whitespace().collect();
                if words.len() != n {
                    return bad(format!("expected {n} centers"));
                }
                for (a, w) in axes.iter_mut().zip(words) {
                    a.center = match w {
                        "???" | "none" => None,
                        w if w.eq_ignore_ascii_case("cell") => Some("cell"),
                        w if w.eq_ignore_ascii_case("node") => Some("node"),
                        w => return bad(format!("couldn't parse \"{w}\" center")),
                    };
                }
            }
            "kinds" => {
                let words: Vec<&str> = info.split_whitespace().collect();
                if words.len() != n {
                    return bad(format!("expected {n} kinds"));
                }
                for (a, w) in axes.iter_mut().zip(words) {
                    a.kind = match w {
                        "???" | "none" => None,
                        w => match kind_of(w) {
                            Some(k) => Some(k),
                            None => return bad(format!("couldn't parse \"{w}\" kind")),
                        },
                    };
                }
            }
            "labels" | "units" => {
                for (a, w) in axes.iter_mut().zip(quoted(info, n)?) {
                    if field == "labels" {
                        a.label = w;
                    } else {
                        a.units = w;
                    }
                }
            }
            "old min" | "old max" => match number(word) {
                Ok(v) if field == "old min" => old_min = v,
                Ok(v) => old_max = v,
                Err(e) => return bad(e),
            },
            "endian" => {
                big_endian = match word.to_ascii_lowercase().as_str() {
                    "little" => Some(false),
                    "big" => Some(true),
                    _ => return bad(format!("couldn't parse endian from \"{word}\"")),
                }
            }
            "encoding" => {
                encoding = match word.to_ascii_lowercase().as_str() {
                    "raw" => Some(Encoding::Raw),
                    "txt" | "text" | "ascii" => Some(Encoding::Ascii),
                    "hex" => Some(Encoding::Hex),
                    "gz" | "gzip" => Some(Encoding::Gzip),
                    "bz2" | "bzip2" => {
                        return bad("sorry, this nrrd not compiled with bzip2 enabled");
                    }
                    _ => return bad(format!("couldn't parse encoding from \"{word}\"")),
                }
            }
            "line skip" => match word.parse::<i64>() {
                Ok(v) if v >= 0 => line_skip = v as usize,
                _ => return bad(format!("lineSkip value \"{word}\" invalid")),
            },
            "byte skip" => match word.parse::<i64>() {
                Ok(v) => byte_skip = v,
                _ => return bad(format!("couldn't parse byte skip from \"{word}\"")),
            },
            "space origin" => {
                let mut rest = info;
                origin = space_vector(&mut rest, space_dim)?;
            }
            "measurement frame" => {
                let mut rest = info;
                let mut columns = Vec::new();
                for _ in 0..space_dim {
                    columns.push(space_vector(&mut rest, space_dim)?);
                }
                if !rest.trim().is_empty() {
                    return bad(format!(
                        "seem to have more than expected {space_dim} directions"
                    ));
                }
                frame = if columns.iter().all(Option::is_none) {
                    None
                } else {
                    match columns.into_iter().collect::<Option<Vec<_>>>() {
                        Some(c) => Some(c),
                        None => {
                            return bad(
                                "existance of measurement frame coefficients must be consistent",
                            );
                        }
                    }
                };
            }
            "data file" => {
                if word.contains("%") && word.split_whitespace().count() > 1 {
                    let w: Vec<&str> = word.split_whitespace().collect();
                    let int = |i: usize| w.get(i).and_then(|v| v.parse::<i64>().ok());
                    let (Some(first), Some(last), Some(step)) = (int(1), int(2), int(3)) else {
                        return bad(
                            "couldn't parse three ints (min, max, step) after data filename template",
                        );
                    };
                    if step == 0 || (last - first) * step < 0 {
                        return bad("the numbers of the data files never reach their last");
                    }
                    let one = match w.get(4) {
                        None => n.saturating_sub(1),
                        Some(v) => v.parse().unwrap_or(0),
                    };
                    let mut names = Vec::new();
                    let mut i = first;
                    while (step > 0 && i <= last) || (step < 0 && i >= last) {
                        let name = crate::dicom::cond::c_format(
                            w[0].as_bytes(),
                            &[crate::dicom::cond::Arg::Int(i as i32)],
                        );
                        names.push(String::from_utf8_lossy(&name).into_owned());
                        i += step;
                    }
                    data = Some(Data::Files(names, one));
                } else if let Some(rest) = word.strip_prefix("LIST") {
                    let one = match rest.trim() {
                        "" => n.saturating_sub(1),
                        v => v.parse().unwrap_or(0),
                    };
                    let mut names = Vec::new();
                    while let Some(l) = lines.next() {
                        if !l.is_empty() {
                            names.push(String::from_utf8_lossy(l).into_owned());
                        }
                    }
                    data = Some(Data::Files(names, one));
                    break;
                } else {
                    data = Some(Data::Files(vec![info.to_owned()], n));
                }
            }
            // `number`, `min`, `max`, `sample units`, `space units`, `block size`: read and not
            // used.
            _ => {}
        }
    }
    let (Some(component), Some(encoding), Some(n), true) = (component, encoding, dim, have_sizes)
    else {
        return bad("didn't see required field: type, dimension, sizes or encoding");
    };
    let Some(mut data) = data else {
        return bad("hit end of header, but no \"data file\" given");
    };
    if let Data::Files(names, one) = &mut data {
        if names.len() == 1 {
            *one = n;
        }
        let pieces: usize = axes.iter().skip(*one).map(|a| a.size).product();
        if *one == 0 || *one > n || pieces != names.len() {
            return bad(format!(
                "the header names {} data files for {pieces} pieces",
                names.len()
            ));
        }
    }
    if big_endian.is_none()
        && component.size() > 1
        && matches!(encoding, Encoding::Raw | Encoding::Gzip | Encoding::Hex)
    {
        return bad("type and encoding require endian info");
    }
    for a in &axes {
        if let Some(k) = a.kind
            && KINDS[k].2 != 0
            && KINDS[k].2 != a.size
        {
            return bad(format!(
                "axis kind {} requires size {}, but have {}",
                KINDS[k].0, KINDS[k].2, a.size
            ));
        }
        if a.direction.is_some()
            && (a.min.is_some() || a.max.is_some() || a.spacing.is_some() || !a.units.is_empty())
        {
            return bad(
                "an axis has a direction vector, and so can't have min, max, spacing, or units set",
            );
        }
    }
    Ok(Nrrd {
        component,
        encoding,
        big_endian,
        axes,
        space,
        space_dim,
        origin,
        frame,
        content,
        old_min,
        old_max,
        line_skip,
        byte_skip,
        key_values,
        data,
    })
}

fn kind_of(word: &str) -> Option<usize> {
    named(word, KINDS.iter().enumerate().map(|(i, k)| (i, k.0, k.1)))
}

/// `NrrdImageIO::ReadImageInformation`, and which axis holds the components.
fn header_of(nrrd: &Nrrd) -> Result<(Header, Option<usize>)> {
    let domain: Vec<usize> = (0..nrrd.axes.len())
        .filter(|&i| is_domain(nrrd.axes[i].kind))
        .collect();
    let range: Vec<usize> = (0..nrrd.axes.len())
        .filter(|&i| !is_domain(nrrd.axes[i].kind))
        .collect();
    if nrrd.space_dim != 0 && nrrd.space_dim != domain.len() {
        return failed(
            Format::Nrrd,
            format!(
                "ReadImageInformation: nrrd's #independent axes ({}) doesn't match dimension of \
                 space in which orientation is defined ({}); not currently handled",
                domain.len(),
                nrrd.space_dim
            ),
        );
    }
    let mut h = Header::new(
        Format::Nrrd,
        nrrd.component,
        domain.iter().map(|&i| nrrd.axes[i].size).collect(),
    );
    match range[..] {
        [] => {}
        [r] => {
            let k = nrrd.axes[r].kind.expect("a range axis has a kind");
            let Some(pixel) = KINDS[k].3 else {
                return failed(
                    Format::Nrrd,
                    format!("ReadImageInformation: nrrdKind {} not known!", k + 1),
                );
            };
            h.pixel = pixel;
            h.components = nrrd.axes[r].size - usize::from(KINDS[k].0 == MASKED);
        }
        _ => {
            return failed(
                Format::Nrrd,
                format!(
                    "ReadImageInformation: nrrd has {} dependent axis (not 1); not currently \
                     handled",
                    range.len()
                ),
            );
        }
    }
    // RAS and LAS are turned to LPS.
    let flips: &[f64] = match nrrd.space {
        Some(0) => &[-1.0, -1.0],
        Some(1) => &[-1.0],
        _ => &[],
    };
    let turned = |v: &[f64]| -> Vec<f64> {
        v.iter()
            .enumerate()
            .map(|(i, &x)| flips.get(i).map_or(x, |f| x * f))
            .collect()
    };
    let mut frame_flips = [1.0; 3];
    for (i, &a) in domain.iter().enumerate() {
        let axis = &nrrd.axes[a];
        if let Some(s) = axis.spacing {
            if nrrd.space_dim > 0 {
                return failed(
                    Format::Nrrd,
                    "ReadImageInformation: Error interpreting nrrd spacing \
                     (nrrdSpacingStatusScalarWithSpace)",
                );
            }
            h.spacing[i] = s;
        } else if let Some(d) = axis.direction.as_ref().filter(|_| nrrd.space_dim > 0) {
            let norm = d.iter().fold(0.0, |s, x| s + x * x).sqrt();
            let scale = 1.0 / norm;
            let unit: Vec<f64> = d.iter().map(|x| scale * x).collect();
            h.spacing[i] = norm;
            h.direction[i] = turned(&unit);
            for (k, f) in flips.iter().enumerate() {
                frame_flips[k] = *f;
            }
        }
    }
    if nrrd.space_dim > 0 {
        if let Some(o) = &nrrd.origin {
            h.origin = turned(o);
        }
    } else if nrrd.axes[domain[0]].min.is_some()
        && domain
            .iter()
            .all(|&a| nrrd.axes[a].max.is_some() || nrrd.axes[a].spacing.is_some())
    {
        for (i, &a) in domain.iter().enumerate() {
            let axis = &nrrd.axes[a];
            let min = axis.min.unwrap_or(f64::NAN);
            let cell = axis.center != Some("node");
            let steps = if cell { axis.size } else { axis.size - 1 } as f64;
            let spacing = axis
                .spacing
                .unwrap_or_else(|| (axis.max.unwrap_or(f64::NAN) - min) / steps);
            h.origin[i] = min + if cell { spacing / 2.0 } else { 0.0 };
        }
    }

    let d = &mut h.dictionary;
    for (k, v) in &nrrd.key_values {
        d.text(k.clone(), v.clone());
    }
    for (i, &a) in domain.iter().enumerate() {
        let axis = &nrrd.axes[a];
        if let Some(t) = axis.thickness {
            d.set(format!("NRRD_thicknesses[{i}]"), Value::Double(t));
        }
        if let Some(c) = axis.center {
            d.text(format!("NRRD_centerings[{i}]"), c);
        }
        if let Some(k) = axis.kind {
            d.text(format!("NRRD_kinds[{i}]"), KINDS[k].0);
        }
        if !axis.label.is_empty() {
            d.text(format!("NRRD_labels[{i}]"), axis.label.clone());
        }
    }
    if !nrrd.content.is_empty() {
        d.text("NRRD_content", nrrd.content.clone());
    }
    if let Some(v) = nrrd.old_min {
        d.set("NRRD_old min", Value::Double(v));
    }
    if let Some(v) = nrrd.old_max {
        d.set("NRRD_old max", Value::Double(v));
    }
    if let Some(s) = nrrd.space {
        d.text("NRRD_space", SPACES[if s <= LPS { LPS } else { s }].0);
    }
    if let Some(frame) = &nrrd.frame {
        let n = domain.len();
        let turned = frame
            .iter()
            .map(|column| {
                column
                    .iter()
                    .enumerate()
                    .map(|(j, v)| if n <= 3 { frame_flips[j] * v } else { *v })
                    .collect()
            })
            .collect();
        d.set("NRRD_measurement frame", Value::Lists(turned));
    }
    Ok((h, range.first().copied()))
}

pub(super) fn read_header(path: &Path) -> Result<Header> {
    let mut head = Vec::new();
    if let Ok(f) = std::fs::File::open(path) {
        let _ = f.take(1 << 20).read_to_end(&mut head);
    }
    if head.is_empty() {
        head = file_bytes(path, Format::Nrrd)?;
    }
    Ok(header_of(&parse(&head)?)?.0)
}

pub(super) fn read(path: &Path) -> Result<(Header, Samples)> {
    let bytes = file_bytes(path, Format::Nrrd)?;
    let nrrd = parse(&bytes)?;
    let (h, range) = header_of(&nrrd)?;
    let sizes: Vec<usize> = nrrd.axes.iter().map(|a| a.size).collect();
    let total: usize = sizes.iter().product();
    let mut out = Samples::zeros(nrrd.component, total);
    match &nrrd.data {
        Data::Attached(at) => pieces(&nrrd, &bytes[*at..], out.bytes_mut())?,
        Data::Files(names, one) => {
            let piece = sizes[..*one].iter().product::<usize>() * nrrd.component.size();
            for (name, out) in names.iter().zip(out.bytes_mut().chunks_mut(piece)) {
                let file = beside(path, name);
                let bytes = std::fs::read(&file).or_else(|e| {
                    bad(format!(
                        "couldn't open data file \"{}\": {}",
                        file.display(),
                        super::os_text(super::errno_of(&e))
                    ))
                })?;
                pieces(&nrrd, &bytes, out)?;
            }
        }
    }
    let size = nrrd.component.size();
    if nrrd.big_endian == Some(true) && nrrd.encoding != Encoding::Ascii {
        swap_elements(out.bytes_mut(), size);
    }
    // The components first, a masked matrix without its mask.
    if let Some(r) = range {
        let before: usize = sizes[..r].iter().product();
        let c = sizes[r];
        let skip = c - h.components;
        if before > 1 || skip > 0 {
            let mut turned = Samples::zeros(nrrd.component, h.values());
            let from = out.bytes();
            let k = h.components;
            for (v, voxel) in turned.bytes_mut().chunks_exact_mut(k * size).enumerate() {
                let (a, b) = (v % before, v / before);
                for (i, value) in voxel.chunks_exact_mut(size).enumerate() {
                    let at = (a + before * (i + skip + c * b)) * size;
                    value.copy_from_slice(&from[at..at + size]);
                }
            }
            return Ok((h, turned));
        }
    }
    Ok((h, out))
}

/// The values of `out` from a data file's bytes (or those after the header).
fn pieces(nrrd: &Nrrd, bytes: &[u8], out: &mut [u8]) -> Result<()> {
    let mut data = bytes;
    for _ in 0..nrrd.line_skip {
        match data.iter().position(|&b| b == b'\n') {
            Some(i) => data = &data[i + 1..],
            None => return bad("hit EOF skipping lines"),
        }
    }
    // Bytes to skip: a negative number counts from the end of the data.
    let skipped = |data: &[u8], count: usize| -> Result<usize> {
        if nrrd.byte_skip >= 0 {
            Ok((nrrd.byte_skip as usize).min(data.len()))
        } else {
            let back = count + (-nrrd.byte_skip - 1) as usize;
            data.len()
                .checked_sub(back)
                .map_or_else(|| bad("failed to skip backwards"), Ok)
        }
    };
    let short = |have: usize, want: usize| {
        bad(format!(
            "expected {want} bytes but received {have}: the data end before the image"
        ))
    };
    match nrrd.encoding {
        Encoding::Raw => {
            data = &data[skipped(data, out.len())?..];
            if data.len() < out.len() {
                return short(data.len(), out.len());
            }
            out.copy_from_slice(&data[..out.len()]);
        }
        Encoding::Gzip => {
            let mut unpacked = flate2::read::GzDecoder::new(data);
            if nrrd.byte_skip < 0 {
                let mut all = Vec::new();
                if unpacked.read_to_end(&mut all).is_err() {
                    return bad("error reading from gzFile");
                }
                let at = skipped(&all, out.len())?;
                let count = out.len();
                out.copy_from_slice(&all[at..at + count]);
            } else {
                let skip = nrrd.byte_skip as u64;
                let read = std::io::copy(&mut unpacked.by_ref().take(skip), &mut std::io::sink());
                if read.is_err() || unpacked.read_exact(out).is_err() {
                    return short(0, out.len());
                }
            }
        }
        Encoding::Hex => {
            data = &data[(nrrd.byte_skip.max(0) as usize).min(data.len())..];
            let digits = data
                .iter()
                .filter(|b| !super::stream::is_space(**b))
                .map(|&b| (b as char).to_digit(16));
            let mut n = 0;
            for (i, d) in digits.take(2 * out.len()).enumerate() {
                let Some(d) = d else {
                    return bad("got a character that is no hexadecimal digit");
                };
                out[i / 2] = (out[i / 2] << 4) | d as u8;
                n = i + 1;
            }
            if n < 2 * out.len() {
                return short(n / 2, out.len());
            }
        }
        Encoding::Ascii => {
            data = &data[(nrrd.byte_skip.max(0) as usize).min(data.len())..];
            let size = nrrd.component.size();
            let mut words = data
                .split(|b| super::stream::is_space(*b))
                .map(|w| {
                    let commas = w.iter().take_while(|b| **b == b',').count();
                    &w[commas..]
                })
                .filter(|w| !w.is_empty());
            for value in out.chunks_exact_mut(size) {
                let parsed = words.next().and_then(|w| text_value(w, nrrd.component));
                let Some(v) = parsed else {
                    return bad("couldn't parse an element of the text data");
                };
                value.copy_from_slice(&v.to_ne_bytes()[..size]);
            }
        }
    }
    Ok(())
}

/// One value of text data, as the bits of its type: the types smaller than `int` are read as an
/// `int`.
fn text_value(w: &[u8], c: Component) -> Option<u64> {
    let text = std::str::from_utf8(w).ok()?;
    let lower = text.to_ascii_lowercase();
    let special = if lower.contains("nan") {
        Some(f64::NAN)
    } else if lower.contains("-inf") {
        Some(f64::NEG_INFINITY)
    } else if lower.contains("inf") {
        Some(f64::INFINITY)
    } else {
        None
    };
    Some(match c {
        Component::F32 => {
            let v = match special {
                Some(v) => v as f32,
                None => cscan::sscanf_f32(w)?,
            };
            u64::from(v.to_bits())
        }
        Component::F64 => match special {
            Some(v) => v.to_bits(),
            None => cscan::sscanf_f64(w)?.to_bits(),
        },
        Component::U64 => cscan::sscanf_u64(w)?,
        Component::I64 => cscan::sscanf_i64(w)? as u64,
        Component::U32 => u64::from(cscan::sscanf_u32(w)?),
        _ => cscan::sscanf_i32(w)? as u64,
    })
}

// ------------------------------------------------------------------------------------------------
// Writing

/// `_nrrdWriteEscaped(…, "\n\\", " \n\r\v\f")`.
fn escaped(out: &mut Vec<u8>, s: &[u8], quote: bool) {
    for &b in s {
        match b {
            b'\n' if !quote => out.extend_from_slice(b"\\n"),
            b'\\' if !quote => out.extend_from_slice(b"\\\\"),
            b'"' if quote => out.extend_from_slice(b"\\\""),
            b'\n' | b'\r' | 0x0b | 0x0c => out.push(b' '),
            _ => out.push(b),
        }
    }
}

/// `airOneLinify`: white space made single blanks, unprintable characters dropped.
fn one_line(s: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for &b in s {
        if super::stream::is_space(b) {
            if out.last() != Some(&b' ') {
                out.push(b' ');
            }
        } else if (0x20..0x7f).contains(&b) {
            out.push(b);
        }
    }
    while out.last() == Some(&b' ') {
        out.pop();
    }
    out
}

/// `NrrdImageIO::Write`.
pub(super) fn write(name: &str, image: &Image<'_>) -> Result<()> {
    let detached = name.ends_with(".nhdr");
    let suffix = if image.compress { "raw.gz" } else { "raw" };
    let data_path = format!("{}.{suffix}", name.strip_suffix(".nhdr").unwrap_or(name));
    let folder = data_path.rfind(['/', '\\']).map_or(0, |i| i + 1);
    let head = header_text(image, detached.then_some(&data_path[folder..]));
    let data = |f: &mut std::io::BufWriter<std::fs::File>| {
        if image.compress {
            super::gzip_into(f, image.data, 2)
        } else {
            f.write_all(image.data)
        }
    };
    if detached {
        write_file(Path::new(name), Format::Nrrd, &[&head])?;
        super::write_with(Path::new(&data_path), Format::Nrrd, data)
    } else {
        super::write_with(Path::new(name), Format::Nrrd, |f| {
            f.write_all(&head)?;
            data(f)
        })
    }
}

fn header_text(image: &Image<'_>, data_file: Option<&str>) -> Vec<u8> {
    let n = image.ndim();
    let base = usize::from(image.components > 1);
    let dim = n + base;
    let mut axes = vec![Axis::default(); dim];
    if base == 1 {
        axes[0].size = image.components;
        axes[0].kind = kind_of(match image.pixel {
            Pixel::Rgb => "RGB-color",
            Pixel::Rgba => "RGBA-color",
            Pixel::Point => "point",
            Pixel::CovariantVector => "covariant-vector",
            Pixel::SymmetricTensor | Pixel::DiffusionTensor => "3D-symmetric-matrix",
            Pixel::Complex => "complex",
            _ => "vector",
        });
    }
    let g = image.geometry;
    for i in 0..n {
        let a = &mut axes[i + base];
        a.size = g.size[i];
        a.kind = Some(DOMAIN);
        a.direction = Some(image.axis(i).iter().map(|d| g.spacing[i] * d).collect());
    }
    let mut space = (n == 3).then_some(LPS);
    let mut frame: Option<Vec<Vec<f64>>> = None;
    let mut content: Vec<u8> = Vec::new();
    let (mut old_min, mut old_max) = (None, None);
    let mut key_values: Vec<(&[u8], Vec<u8>)> = Vec::new();
    let d: &Dictionary = &image.meta.dictionary;
    for (key, value) in d.iter() {
        let Some(field) = key.strip_prefix(b"NRRD_") else {
            let text = match value {
                Value::Text(t) => t.clone(),
                Value::Double(v) => cfmt::ostream(*v).into_bytes(),
                Value::Float(v) => cfmt::ostream(f64::from(*v)).into_bytes(),
                Value::Int(v) => v.to_string().into_bytes(),
                Value::UnsignedInt(v) => v.to_string().into_bytes(),
                // `itk::Array`'s `operator<<`.
                Value::Array(a) => {
                    let list: Vec<String> = match a {
                        Samples::F32(v) => v.iter().map(|x| itk_number_f32(*x)).collect(),
                        Samples::F64(v) => v.iter().map(|x| itk_number(*x)).collect(),
                        Samples::I32(v) => v.iter().map(ToString::to_string).collect(),
                        Samples::U32(v) => v.iter().map(ToString::to_string).collect(),
                        _ => continue,
                    };
                    format!("[{}]", list.join(", ")).into_bytes()
                }
                _ => continue,
            };
            key_values.push((key, text));
            continue;
        };
        let field = String::from_utf8_lossy(field);
        // `[axis]` after the field's name.
        let axis = |f: &str| -> Option<usize> {
            let rest = field.strip_prefix(f)?.strip_prefix('[')?;
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits
                .parse::<usize>()
                .ok()
                .map(|a| a + base)
                .filter(|a| *a < dim)
        };
        let text = |v: &Value| match v {
            Value::Text(t) => String::from_utf8_lossy(t).into_owned(),
            _ => String::new(),
        };
        if let Some(a) = axis("thicknesses") {
            axes[a].thickness = Some(d_double(value).unwrap_or(0.0));
        }
        if let Some(a) = axis("centerings") {
            axes[a].center = match text(value).to_ascii_lowercase().as_str() {
                "cell" => Some("cell"),
                "node" => Some("node"),
                _ => None,
            };
        }
        if let Some(a) = axis("kinds") {
            axes[a].kind = kind_of(&text(value));
        }
        if let Some(a) = axis("labels") {
            axes[a].label = text(value).into_bytes();
        }
        if field.starts_with("old min") {
            old_min = d_double(value);
        }
        if field.starts_with("old max") {
            old_max = d_double(value);
        }
        if field.starts_with("space") {
            let named = named(
                &text(value),
                SPACES.iter().enumerate().map(|(i, s)| (i, s.0, s.2)),
            );
            if let Some(s) = named.filter(|&s| SPACES[s].1 == n) {
                space = Some(s);
            }
        }
        if field.starts_with("content") {
            content = text(value).into_bytes();
        }
        if field.starts_with("measurement frame")
            && let Value::Lists(lists) = value
        {
            frame = Some(
                (0..n)
                    .map(|i| {
                        (0..n)
                            .map(|j| {
                                lists
                                    .get(i)
                                    .and_then(|l| l.get(j))
                                    .copied()
                                    .unwrap_or(666_666.0)
                            })
                            .collect()
                    })
                    .collect(),
            );
        }
    }

    let vector = |v: &[f64]| {
        let inside: Vec<String> = v.iter().map(|x| cfmt::g(*x, 17)).collect();
        format!("({})", inside.join(","))
    };
    let mut out: Vec<u8> = Vec::new();
    let mut line = |s: String| {
        out.extend_from_slice(s.as_bytes());
        out.push(b'\n');
    };
    line(format!("NRRD000{}", if frame.is_some() { 5 } else { 4 }));
    line("# Complete NRRD file format specification at:".to_owned());
    line("# http://teem.sourceforge.net/nrrd/format.html".to_owned());
    if !content.is_empty() {
        line(format!(
            "content: {}",
            String::from_utf8_lossy(&one_line(&content))
        ));
    }
    line(format!("type: {}", type_name(image.component)));
    line(format!("dimension: {dim}"));
    match space {
        Some(s) => line(format!("space: {}", SPACES[s].0)),
        None => line(format!("space dimension: {n}")),
    }
    let per_axis = |name: &str, f: &dyn Fn(&Axis) -> String| {
        let words: Vec<String> = axes.iter().map(f).collect();
        format!("{name}: {}", words.join(" "))
    };
    line(per_axis("sizes", &|a| a.size.to_string()));
    if axes.iter().any(|a| a.thickness.is_some()) {
        line(per_axis("thicknesses", &|a| {
            a.thickness
                .map_or_else(|| "nan".to_owned(), |v| cfmt::g(v, 17))
        }));
    }
    line(per_axis("space directions", &|a| {
        a.direction
            .as_ref()
            .map_or_else(|| "none".to_owned(), |d| vector(d))
    }));
    if axes.iter().any(|a| a.center.is_some()) {
        line(per_axis("centerings", &|a| {
            a.center.unwrap_or("???").to_owned()
        }));
    }
    line(per_axis("kinds", &|a| {
        a.kind.map_or("???", |k| KINDS[k].0).to_owned()
    }));
    if axes.iter().any(|a| !a.label.is_empty()) {
        line(per_axis("labels", &|a| {
            let mut quoted = Vec::new();
            escaped(&mut quoted, &a.label, true);
            format!("\"{}\"", String::from_utf8_lossy(&quoted))
        }));
    }
    if let Some(v) = old_min {
        line(format!("old min: {}", cfmt::g(v, 17)));
    }
    if let Some(v) = old_max {
        line(format!("old max: {}", cfmt::g(v, 17)));
    }
    if image.component.size() > 1 {
        line("endian: little".to_owned());
    }
    line(format!(
        "encoding: {}",
        if image.compress { "gzip" } else { "raw" }
    ));
    line(format!("space origin: {}", vector(&image.origin())));
    if let Some(f) = &frame {
        let columns: Vec<String> = f.iter().map(|c| vector(c)).collect();
        line(format!("measurement frame: {}", columns.join(" ")));
    }
    if let Some(f) = data_file {
        line(format!("data file: {f}"));
    }
    for (key, value) in key_values {
        escaped(&mut out, key, false);
        out.extend_from_slice(b":=");
        escaped(&mut out, &value, false);
        out.push(b'\n');
    }
    if data_file.is_none() {
        out.push(b'\n');
    }
    out
}

fn d_double(v: &Value) -> Option<f64> {
    match v {
        Value::Double(v) => Some(*v),
        _ => None,
    }
}
