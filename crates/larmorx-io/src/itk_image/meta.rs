// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! MetaImage (`.mha`, `.mhd` with `.raw` or `.zraw`): ITK's `MetaImageIO` over the MetaIO
//! library ITK 5.4.5 bundles (BSD-3-Clause, Insight Software Consortium).
//!
//! The header is lines of `Name = value`. Numbers are read with `istream >> double`, the element
//! data are binary (either byte order, plain or zlib) or text, in the header's own file
//! (`LOCAL`), in one other file, in a list of files or in files numbered by a pattern.
//!
//! **ITK-126.** For text data MetaIO reads one value per voxel, whatever the number of channels
//! (the rest of the memory is never written), and swaps the bytes of the values it has just
//! converted when the header says `BinaryDataByteOrderMSB = True`.

use std::borrow::Cow;
use std::io::Read;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notices};

use super::stream::IStream;
use super::{
    Component, Dictionary, Format, Header, Image, Pixel, Result, Samples, Value, beside, failed,
    file_bytes, has_extension, last_extension, write_file,
};

/// MetaIO's value types with their size and what ITK makes of them (component type and whether
/// the pixel is a vector). `MET_LONG` has 4 bytes.
const TYPES: [(&str, Option<(Component, bool)>); 29] = [
    ("MET_NONE", None),
    ("MET_ASCII_CHAR", Some((Component::I8, false))),
    ("MET_CHAR", Some((Component::I8, false))),
    ("MET_UCHAR", Some((Component::U8, false))),
    ("MET_SHORT", Some((Component::I16, false))),
    ("MET_USHORT", Some((Component::U16, false))),
    ("MET_INT", Some((Component::I32, false))),
    ("MET_UINT", Some((Component::U32, false))),
    ("MET_LONG", Some((Component::I32, false))),
    ("MET_ULONG", Some((Component::U32, false))),
    ("MET_LONG_LONG", Some((Component::I64, false))),
    ("MET_ULONG_LONG", Some((Component::U64, false))),
    ("MET_FLOAT", Some((Component::F32, false))),
    ("MET_DOUBLE", Some((Component::F64, false))),
    ("MET_STRING", Some((Component::I8, true))),
    ("MET_CHAR_ARRAY", Some((Component::I8, true))),
    ("MET_UCHAR_ARRAY", Some((Component::U8, true))),
    ("MET_SHORT_ARRAY", Some((Component::I16, true))),
    ("MET_USHORT_ARRAY", Some((Component::U16, true))),
    ("MET_INT_ARRAY", Some((Component::I32, true))),
    ("MET_UINT_ARRAY", Some((Component::U32, true))),
    ("MET_LONG_ARRAY", Some((Component::I32, true))),
    ("MET_ULONG_ARRAY", Some((Component::U32, true))),
    ("MET_LONG_LONG_ARRAY", Some((Component::I64, true))),
    ("MET_ULONG_LONG_ARRAY", Some((Component::U64, true))),
    ("MET_FLOAT_ARRAY", Some((Component::F32, true))),
    ("MET_DOUBLE_ARRAY", Some((Component::F64, true))),
    ("MET_FLOAT_MATRIX", Some((Component::F32, true))),
    ("MET_OTHER", None),
];

fn type_name(c: Component) -> &'static str {
    match c {
        Component::U8 => "MET_UCHAR",
        Component::I8 => "MET_CHAR",
        Component::U16 => "MET_USHORT",
        Component::I16 => "MET_SHORT",
        Component::U32 => "MET_UINT",
        Component::I32 => "MET_INT",
        Component::U64 => "MET_ULONG_LONG",
        Component::I64 => "MET_LONG_LONG",
        Component::F32 => "MET_FLOAT",
        Component::F64 => "MET_DOUBLE",
    }
}

const MODALITIES: [&str; 6] = [
    "MET_MOD_CT",
    "MET_MOD_MR",
    "MET_MOD_NM",
    "MET_MOD_US",
    "MET_MOD_OTHER",
    "MET_MOD_UNKNOWN",
];

/// `MetaImage::CanRead`: the extension, and `NDims` among the first 8,000 bytes.
pub(super) fn can_read(name: &str, head: &[u8]) -> bool {
    (name.ends_with(".mhd") || name.ends_with(".mha"))
        && head[..head.len().min(8000)]
            .windows(5)
            .any(|w| w == b"NDims")
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    /// One number read with `>>` (integers and floating-point numbers differ in what happens
    /// to a word that is no number).
    Int,
    Float,
    /// `NDims` numbers.
    Ints,
    Floats,
    /// `NDims²` numbers.
    Matrix,
}

/// The fields a MetaImage reader knows (`M_SetupReadFields` of `MetaObject` and `MetaImage`).
const FIELDS: &[(&str, Kind)] = &[
    ("Comment", Kind::Text),
    ("AcquisitionDate", Kind::Text),
    ("ObjectType", Kind::Text),
    ("ObjectSubType", Kind::Text),
    ("NDims", Kind::Int),
    ("Name", Kind::Text),
    ("ID", Kind::Int),
    ("ParentID", Kind::Int),
    ("CompressedData", Kind::Text),
    ("CompressedDataSize", Kind::Int),
    ("BinaryData", Kind::Text),
    ("ElementByteOrderMSB", Kind::Text),
    ("BinaryDataByteOrderMSB", Kind::Text),
    ("Color", Kind::Floats),
    ("Position", Kind::Floats),
    ("Origin", Kind::Floats),
    ("Offset", Kind::Floats),
    ("TransformMatrix", Kind::Matrix),
    ("Rotation", Kind::Matrix),
    ("Orientation", Kind::Matrix),
    ("CenterOfRotation", Kind::Floats),
    ("DistanceUnits", Kind::Text),
    ("AnatomicalOrientation", Kind::Text),
    ("ElementSpacing", Kind::Floats),
    ("DimSize", Kind::Ints),
    ("HeaderSize", Kind::Int),
    ("Modality", Kind::Text),
    ("ImagePosition", Kind::Floats),
    ("SequenceID", Kind::Ints),
    ("ElementMin", Kind::Float),
    ("ElementMax", Kind::Float),
    ("ElementNumberOfChannels", Kind::Int),
    ("ElementSize", Kind::Floats),
    ("ElementNBits", Kind::Int),
    ("ElementToIntensityFunctionSlope", Kind::Float),
    ("ElementToIntensityFunctionOffset", Kind::Float),
    ("ElementType", Kind::Text),
    ("ElementDataFile", Kind::Text),
];

#[derive(Default)]
struct Fields {
    texts: Vec<(&'static str, Vec<u8>)>,
    numbers: Vec<(&'static str, Vec<f64>)>,
    /// The lines of other names (`m_AdditionalReadFields`).
    additional: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Fields {
    fn text(&self, name: &str) -> Option<&[u8]> {
        self.texts
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_slice())
    }

    fn numbers(&self, name: &str) -> Option<&[f64]> {
        self.numbers
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_slice())
    }

    /// A truth value: its first letter (`T`, `t` or `1`).
    fn truth(&self, name: &str) -> Option<bool> {
        self.text(name)
            .map(|t| matches!(t.first(), Some(b'T' | b't' | b'1')))
    }
}

/// `MET_SkipToVal`: past the separators and blanks after a name; `false` at the file's end.
fn skip_to_value(s: &mut IStream<'_>) -> bool {
    if s.eof {
        return false;
    }
    let mut c = s.get();
    while !s.eof && !matches!(c, Some(b'=' | b':')) && c.is_some() {
        c = s.get();
    }
    while !s.eof && matches!(c, Some(b'=' | b':' | b' ' | b'\t')) {
        c = s.get();
    }
    if s.eof || c.is_none() {
        return false;
    }
    s.unget();
    true
}

/// `MET_StringStripEnd`: a line without its blanks and unprintable characters at the end.
fn strip_end(mut v: Vec<u8>) -> Vec<u8> {
    // The C string ends at its first NUL.
    if let Some(i) = v.iter().position(|&b| b == 0) {
        v.truncate(i);
    }
    while v.len() > 1 && v.last().is_some_and(|b| !(0x21..0x7f).contains(b)) {
        v.pop();
    }
    if v.len() == 1 && !(0x21..0x7f).contains(&v[0]) {
        v.clear();
    }
    v
}

/// `readFloatValue`: a word that is no number is 0, and so is a subnormal number.
fn float_value(s: &mut IStream<'_>) -> f64 {
    let x = s.read_f64();
    if x.abs() < f64::MIN_POSITIVE {
        if s.fail {
            s.clear();
        }
        return 0.0;
    }
    x
}

/// `MET_Read` with MetaImage's fields: the header up to the line `ElementDataFile`.
fn parse(s: &mut IStream<'_>) -> Result<Fields> {
    let cannot = |why: &str| failed(Format::Meta, format!("File cannot be read: {why}"));
    let mut f = Fields::default();
    let mut ndims: Option<usize> = None;
    while !s.eof {
        let mut c = s.get();
        while !s.eof && c.is_some_and(|c| !matches!(c, b'=' | b':') && super::stream::is_space(c)) {
            c = s.get();
        }
        let mut name = Vec::new();
        while let Some(b) = c {
            if s.eof || matches!(b, b'=' | b':' | b'\r' | b'\n') || name.len() >= 500 {
                break;
            }
            name.push(b);
            c = s.get();
        }
        if s.eof || name.len() >= 500 || c.is_none() {
            break;
        }
        s.unget();
        while name.len() > 1 && matches!(name.last(), Some(b' ' | b'\t')) {
            name.pop();
        }
        let known = FIELDS.iter().find(|(n, _)| n.as_bytes() == name.as_slice());
        let Some(&(field, kind)) = known else {
            if !skip_to_value(s) {
                break;
            }
            let value = strip_end(s.getline(4096 * 8));
            f.additional.push((name, value));
            continue;
        };
        let count = match kind {
            Kind::Text | Kind::Int | Kind::Float => 1,
            Kind::Ints | Kind::Floats | Kind::Matrix => {
                let n = if field == "Color" {
                    4
                } else {
                    match ndims {
                        Some(n) => n,
                        None => {
                            return cannot(&format!("{field} defined prior to defining NDims"));
                        }
                    }
                };
                if kind == Kind::Matrix { n * n } else { n }
            }
        };
        if !skip_to_value(s) {
            break;
        }
        match kind {
            Kind::Text => {
                let v = strip_end(s.getline(500));
                f.texts.push((field, v));
                if field == "ElementDataFile" {
                    break;
                }
            }
            Kind::Int | Kind::Ints => {
                let v: Vec<f64> = (0..count).map(|_| s.read_f64()).collect();
                s.getline(500);
                if field == "NDims" {
                    let n = v[0] as i64;
                    if !(1..=10).contains(&n) {
                        return cannot(&format!("NDims = {n}"));
                    }
                    ndims = Some(n as usize);
                }
                f.numbers.push((field, v));
            }
            Kind::Float | Kind::Floats | Kind::Matrix => {
                let v: Vec<f64> = (0..count).map(|_| float_value(s)).collect();
                s.getline(500);
                f.numbers.push((field, v));
            }
        }
    }
    for required in ["NDims", "DimSize", "ElementType", "ElementDataFile"] {
        if f.text(required).is_none() && f.numbers(required).is_none() {
            return cannot(&format!("{required} required and not defined."));
        }
    }
    Ok(f)
}

struct Parsed {
    header: Header,
    fields: Fields,
    /// Where the bytes after the header start.
    end: usize,
}

fn parse_header(bytes: &[u8]) -> Result<Parsed> {
    let mut s = IStream::new(bytes);
    let f = parse(&mut s)?;
    let n = f.numbers("NDims").expect("required")[0] as usize;
    let size: Vec<usize> = f.numbers("DimSize").expect("required")[..n]
        .iter()
        .map(|&v| (v as i32).max(0) as usize)
        .collect();
    let type_text = f.text("ElementType").expect("required");
    let made = TYPES
        .iter()
        .find(|(t, _)| t.as_bytes() == type_text)
        .and_then(|t| t.1);
    let Some((component, vector)) = made else {
        return failed(
            Format::Meta,
            format!(
                "Couldn't convert component type: {}",
                String::from_utf8_lossy(type_text)
            ),
        );
    };
    let mut h = Header::new(Format::Meta, component, size);
    let channels = f
        .numbers("ElementNumberOfChannels")
        .map_or(1, |v| v[0] as i32)
        .max(1) as usize;
    h.components = if type_text == b"MET_FLOAT_MATRIX" {
        channels * channels
    } else {
        channels
    };
    if vector || channels > 1 {
        h.pixel = Pixel::Vector;
    }
    // The later of the names of one thing wins (`M_Read`'s order).
    for name in ["Position", "Offset", "Origin", "ImagePosition"] {
        if let Some(v) = f.numbers(name) {
            h.origin.copy_from_slice(&v[..n]);
        }
    }
    for name in ["Orientation", "Rotation", "TransformMatrix"] {
        if let Some(v) = f.numbers(name) {
            for i in 0..n {
                h.direction[i].copy_from_slice(&v[i * n..(i + 1) * n]);
            }
        }
    }
    if let Some(v) = f
        .numbers("ElementSpacing")
        .or_else(|| f.numbers("ElementSize"))
    {
        h.spacing.copy_from_slice(&v[..n]);
    }
    let modality = f
        .text("Modality")
        .and_then(|t| MODALITIES.iter().find(|m| m.as_bytes() == t))
        .copied()
        .unwrap_or("MET_MOD_UNKNOWN");
    h.dictionary.text("Modality", modality);
    for (k, v) in &f.additional {
        h.dictionary.text(k.clone(), v.clone());
    }
    if let Some(units @ (b"um" | b"mm" | b"cm")) = f.text("DistanceUnits") {
        h.dictionary.text("ITK_VoxelUnits", units);
    }
    if let Some(date) = f.text("AcquisitionDate")
        && !date.is_empty()
    {
        h.dictionary.text("ITK_ExperimentDate", date);
    }
    Ok(Parsed {
        header: h,
        fields: f,
        end: s.pos,
    })
}

pub(super) fn read_header(path: &Path) -> Result<Header> {
    let mut head = Vec::new();
    match std::fs::File::open(path) {
        Ok(f) => {
            // Headers are short; a longer one is read whole.
            let _ = f.take(1 << 20).read_to_end(&mut head);
        }
        Err(_) => return file_bytes(path, Format::Meta).and_then(|b| Ok(parse_header(&b)?.header)),
    }
    parse_header(&head).map(|p| p.header)
}

/// How the element data are stored.
struct Storage {
    binary: bool,
    compressed: bool,
    msb: bool,
    header_size: i64,
    compressed_size: usize,
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let bytes = file_bytes(path, Format::Meta)?;
    let Parsed {
        header: h,
        fields: f,
        end,
    } = parse_header(&bytes)?;
    let mut storage = Storage {
        binary: f.truth("BinaryData").unwrap_or(true),
        compressed: f.truth("CompressedData").unwrap_or(false),
        msb: f
            .truth("BinaryDataByteOrderMSB")
            .or_else(|| f.truth("ElementByteOrderMSB"))
            .unwrap_or(false),
        header_size: f.numbers("HeaderSize").map_or(0, |v| v[0] as i64),
        compressed_size: f
            .numbers("CompressedDataSize")
            .map_or(0, |v| v[0].max(0.0) as usize),
    };
    let n = h.size.len();
    let mut out = Samples::zeros(h.component, h.values());
    let total = out.bytes().len();
    let file_name = f.text("ElementDataFile").expect("required").to_vec();
    let open = |name: &[u8]| -> Option<Vec<u8>> {
        std::fs::read(beside(path, &String::from_utf8_lossy(name))).ok()
    };
    let cannot = |why: &str| failed(Format::Meta, format!("File cannot be read: {why}"));

    if matches!(file_name.as_slice(), b"LOCAL" | b"Local" | b"local") {
        elements(&bytes, end, &storage, &h, out.bytes_mut())?;
    } else if file_name.starts_with(b"LIST") {
        // `LIST [dimensions of one file]`: the files' names follow, one per line.
        let words: Vec<&[u8]> = words(&file_name);
        let mut file_dims = words
            .get(1)
            .map_or(n as i64 - 1, |w| larmorx_core::cscan::strtod(w).0 as i64);
        if file_dims <= 0 || file_dims > n as i64 {
            file_dims = n as i64 - 1;
        }
        let file_dims = file_dims as usize;
        let files: usize = h.size[file_dims..].iter().product();
        let one = total.checked_div(files).unwrap_or(0);
        let mut lines = IStream::new(&bytes);
        lines.pos = end;
        for i in 0..files {
            let line = lines.line();
            if lines.eof {
                break;
            }
            let Some(data) = open(&strip_end(line)) else {
                return cannot("cannot open slice");
            };
            elements(
                &data,
                0,
                &storage,
                &h,
                &mut out.bytes_mut()[i * one..(i + 1) * one],
            )?;
        }
    } else if file_name.contains(&b'%') {
        let (pattern, first, last, step) = numbered(&file_name, h.size[n - 1])?;
        let one = total.checked_div(h.size[n - 1]).unwrap_or(0);
        let mut i = first;
        for k in 0..h.size[n - 1] {
            if i > last {
                break;
            }
            let name =
                crate::dicom::cond::c_format(&pattern, &[crate::dicom::cond::Arg::Int(i as i32)]);
            let Some(data) = open(&name) else {
                return cannot("cannot construct file");
            };
            elements(
                &data,
                0,
                &storage,
                &h,
                &mut out.bytes_mut()[k * one..(k + 1) * one],
            )?;
            i += step;
        }
    } else {
        let mut found = None;
        for (k, ext) in ["", ".gz", ".Z"].iter().enumerate() {
            let mut name = file_name.clone();
            name.extend_from_slice(ext.as_bytes());
            if let Some(d) = open(&name) {
                if k > 0 {
                    storage.compressed = true;
                    storage.binary = true;
                }
                found = Some(d);
                break;
            }
        }
        let Some(data) = found else {
            return cannot("Cannot open data file");
        };
        elements(&data, 0, &storage, &h, out.bytes_mut())?;
    }

    if storage.binary {
        if storage.msb {
            out.swap_bytes();
        }
    } else if h.components > 1 || storage.msb {
        // ITK-126.
        let name = path.display();
        if notices.reproduce() {
            let voxels = h.voxels() * h.component.size();
            out.bytes_mut()[voxels..].fill(0);
            if storage.msb {
                out.swap_bytes();
            }
            notices.add(
                &defects::ITK_126,
                format!(
                    "the text data of '{name}' are read as MetaIO reads them: one value per \
                     voxel, the others 0 (ITK leaves its memory unwritten), the bytes swapped if \
                     the header names the other byte order"
                ),
            );
        } else {
            notices.add(
                &defects::ITK_126,
                format!("every value of the text data of '{name}' is read as it stands"),
            );
        }
    }
    Ok((h, out))
}

/// `MET_StringToWordArray`: the words between blanks.
fn words(s: &[u8]) -> Vec<&[u8]> {
    s.split(|&b| b == b' ').filter(|w| !w.is_empty()).collect()
}

/// `name%03d.raw [first [last [step]]]`: the pattern, the first and last number and the step,
/// the numbers never more than `slices`.
fn numbered(text: &[u8], slices: usize) -> Result<(Vec<u8>, i64, i64, i64)> {
    let w = words(text);
    let int = |w: &[u8]| larmorx_core::cscan::strtod(w).0 as i64;
    let slices = slices as i64;
    let mut pattern = w[0].to_vec();
    let (mut first, mut last, mut step) = (1, slices, 1);
    if w.len() >= 2 {
        first = int(w[1]);
        last = first + slices - 1;
    }
    if w.len() >= 3 {
        last = int(w[2]);
        step = (last - first) / slices.max(1);
    }
    if w.len() >= 4 {
        step = int(w[3]);
    }
    if w.len() >= 5 {
        // A name with blanks: the last three words are the numbers.
        let k = w.len() - 3;
        if w[k..].iter().any(|w| !w.iter().all(u8::is_ascii_digit)) {
            return failed(
                Format::Meta,
                "File cannot be read: Last three arguments in element data filename must be numbers!",
            );
        }
        (first, last, step) = (int(w[k]), int(w[k + 1]), int(w[k + 2]));
        for word in &w[1..k] {
            pattern.push(b' ');
            pattern.extend_from_slice(word);
        }
    }
    if step == 0 {
        return failed(
            Format::Meta,
            "File cannot be read: the step between the data files' numbers is 0",
        );
    }
    if 1 + (last - first) / step > slices {
        last = (slices - 1) * step + first;
    }
    Ok((pattern, first, last, step))
}

/// `M_ReadElements`: the values of `out` from the file `bytes`, read on from `position`.
fn elements(
    bytes: &[u8],
    position: usize,
    storage: &Storage,
    h: &Header,
    out: &mut [u8],
) -> Result<()> {
    let cannot = |why: String| failed(Format::Meta, format!("File cannot be read: {why}"));
    let mut at = position;
    if storage.header_size > 0 {
        at = storage.header_size as usize;
    } else if storage.header_size == -1 {
        at = bytes.len().saturating_sub(out.len());
    }
    let data = bytes.get(at..).unwrap_or(&[]);
    if !storage.binary {
        let mut s = IStream::new(data);
        let size = h.component.size();
        for value in out.chunks_exact_mut(size) {
            let v = s.read_f64();
            if s.fail {
                return cannot("data not read completely".into());
            }
            s.get();
            s.clear();
            let v = Value64::cast(v, h.component);
            value.copy_from_slice(&v.to_ne_bytes()[..size]);
        }
        return Ok(());
    }
    if storage.compressed {
        let data = if storage.compressed_size == 0 {
            bytes
        } else if data.len() < storage.compressed_size {
            return cannot(format!(
                "data not read completely: ideal = {} : actual = {}",
                storage.compressed_size,
                data.len()
            ));
        } else {
            &data[..storage.compressed_size]
        };
        return inflate(data, out).or_else(|e| cannot(format!("Uncompress failed ({e})")));
    }
    if data.len() < out.len() {
        return cannot(format!(
            "data not read completely: ideal = {} : actual = {}",
            out.len(),
            data.len()
        ));
    }
    out.copy_from_slice(&data[..out.len()]);
    Ok(())
}

/// `inflateInit2(stream, 47)`: zlib or gzip data, as many bytes as `out` holds.
pub(super) fn inflate(data: &[u8], out: &mut [u8]) -> std::io::Result<()> {
    if data.starts_with(&[0x1f, 0x8b]) {
        flate2::read::GzDecoder::new(data).read_exact(out)
    } else {
        flate2::read::ZlibDecoder::new(data).read_exact(out)
    }
}

/// `MET_DoubleToValue`: a double as a component's bits (x86-64's conversion).
struct Value64;

impl Value64 {
    fn cast(v: f64, c: Component) -> u64 {
        let int = |lo: f64, hi: f64| if v > lo && v < hi { v as i64 } else { i64::MIN };
        let int32 = || {
            let i = int(-2_147_483_649.0, 2_147_483_648.0);
            if i == i64::MIN {
                i64::from(i32::MIN)
            } else {
                i
            }
        };
        match c {
            Component::F32 => u64::from((v as f32).to_bits()),
            Component::F64 => v.to_bits(),
            Component::U8 | Component::I8 | Component::U16 | Component::I16 | Component::I32 => {
                int32() as u64
            }
            Component::U32 | Component::I64 => {
                int(-9_223_372_036_854_777_856.0, 9_223_372_036_854_775_808.0) as u64
            }
            Component::U64 => v as u64,
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Writing

/// Names `MetaObject::AddUserField` does not write (`m_ReservedKeywords`).
const RESERVED: [&str; 24] = [
    "ObjectType",
    "ObjectSubType",
    "NDims",
    "Offset",
    "Position",
    "Origin",
    "TransformMatrix",
    "CenterOfRotation",
    "AnatomicalOrientation",
    "DistanceUnits",
    "ElementSpacing",
    "Color",
    "AcquisitionDate",
    "BinaryData",
    "BinaryDataByteOrderMSB",
    "CompressedData",
    "CompressionLevel",
    "Modality",
    "DimSize",
    "SequenceID",
    "ElementSizeValid",
    "ElementSize",
    "ElementType",
    "ElementDataFileName",
];

/// `MET_SetFileSuffix`: the suffix after the last dot among the name's last five characters.
fn set_suffix(name: &str, suffix: &str) -> String {
    let b = name.as_bytes();
    let from = b.len().saturating_sub(5);
    match b[from..].iter().rposition(|&c| c == b'.') {
        Some(i) => format!("{}{suffix}", &name[..from + i + 1]),
        None => format!("{name}.{suffix}"),
    }
}

/// `MetaImageIO::Write`: the header and the data (compressed at level 2).
pub(super) fn write(name: &str, image: &Image<'_>) -> Result<()> {
    let local = last_extension(name) == ".mha";
    let header_name = set_suffix(name, if local { "mha" } else { "mhd" });
    let data_path = set_suffix(&header_name, if image.compress { "zraw" } else { "raw" });
    // The data file's name in the header is without the header's folder.
    let folder = header_name.rfind(['/', '\\']).map_or(0, |i| i + 1);
    let data_name = if local { "LOCAL" } else { &data_path[folder..] };
    debug_assert!(has_extension(name, &[".mha", ".mhd"], true));
    let data = if image.compress {
        Cow::Owned(super::deflate(image.data, 2))
    } else {
        Cow::Borrowed(image.data)
    };
    let head = header_text(image, data.len(), data_name);
    if local {
        write_file(Path::new(&header_name), Format::Meta, &[&head, &data])
    } else {
        write_file(Path::new(&header_name), Format::Meta, &[&head])?;
        write_file(Path::new(&data_path), Format::Meta, &[&data])
    }
}

/// The header (`M_SetupWriteFields`, `MET_Write`), numbers with 17 significant digits.
fn header_text(image: &Image<'_>, compressed_size: usize, data_name: &str) -> Vec<u8> {
    let n = image.ndim();
    let mut out: Vec<u8> = Vec::new();
    let mut line = |name: &[u8], value: &[u8]| {
        out.extend_from_slice(name);
        out.extend_from_slice(b" = ");
        out.extend_from_slice(value);
        out.push(b'\n');
    };
    let numbers = |v: &mut dyn Iterator<Item = f64>| -> String {
        v.map(|x| cfmt::g(x, 17)).collect::<Vec<_>>().join(" ")
    };
    let d: &Dictionary = &image.meta.dictionary;
    line(b"ObjectType", b"Image");
    line(b"NDims", n.to_string().as_bytes());
    if let Some(date) = d.get_text("ITK_ExperimentDate")
        && !date.is_empty()
    {
        line(b"AcquisitionDate", date);
    }
    line(b"BinaryData", b"True");
    line(b"BinaryDataByteOrderMSB", b"False");
    line(
        b"CompressedData",
        if image.compress { b"True" } else { b"False" },
    );
    if image.compress && compressed_size > 0 {
        line(
            b"CompressedDataSize",
            compressed_size.to_string().as_bytes(),
        );
    }
    let axes: Vec<f64> = (0..n).flat_map(|i| image.axis(i)).collect();
    let axes = if axes.iter().all(|&v| v == 0.0) {
        (0..n * n)
            .map(|i| f64::from(u8::from(i % (n + 1) == 0)))
            .collect()
    } else {
        axes
    };
    line(
        b"TransformMatrix",
        numbers(&mut axes.into_iter()).as_bytes(),
    );
    line(
        b"Offset",
        numbers(&mut image.origin().into_iter()).as_bytes(),
    );
    line(
        b"CenterOfRotation",
        numbers(&mut std::iter::repeat_n(0.0, n)).as_bytes(),
    );
    let units = match d.get_text("ITK_VoxelUnits") {
        Some(b"um. " | b"um") => Some("um"),
        Some(b"mm. " | b"mm") => Some("mm"),
        Some(b"cm. " | b"cm") => Some("cm"),
        _ => None,
    };
    if let Some(u) = units {
        line(b"DistanceUnits", u.as_bytes());
    }
    if n == 3 {
        line(
            b"AnatomicalOrientation",
            super::orientation_acronym(image).as_bytes(),
        );
    }
    line(
        b"ElementSpacing",
        numbers(&mut image.geometry.spacing.iter().copied()).as_bytes(),
    );
    for (key, value) in d.iter() {
        if key == b"ITK_ExperimentDate"
            || key == b"ITK_VoxelUnits"
            || RESERVED.iter().any(|r| r.as_bytes() == key)
        {
            continue;
        }
        let text = value_text(value);
        if text.is_empty() {
            crate::itk_output::warning(
                "Modules/IO/Meta/src/itkMetaImageIO.cxx",
                658,
                "MetaImageIO",
                &format!(
                    "Unsupported or empty metaData item {} of type {}found, won't be written to \
                     image file",
                    String::from_utf8_lossy(key),
                    value.type_name()
                ),
            );
            continue;
        }
        line(&key[..key.len().min(254)], &text);
    }
    line(
        b"DimSize",
        image
            .geometry
            .size
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ")
            .as_bytes(),
    );
    if n != 3 {
        line(b"AnatomicalOrientation", "?".repeat(n).as_bytes());
    }
    if image.components > 1 {
        line(
            b"ElementNumberOfChannels",
            image.components.to_string().as_bytes(),
        );
    }
    line(b"ElementType", type_name(image.component).as_bytes());
    line(b"ElementDataFile", data_name.as_bytes());
    out
}

/// A dictionary value as `MetaImageIO::WriteImageInformation` prints it, or nothing for a type
/// it does not know.
fn value_text(v: &Value) -> Vec<u8> {
    let list = |v: &mut dyn Iterator<Item = f64>| {
        v.map(cfmt::ostream)
            .collect::<Vec<_>>()
            .join(" ")
            .into_bytes()
    };
    match v {
        Value::Text(t) => t.clone(),
        Value::Double(v) => cfmt::ostream(*v).into_bytes(),
        Value::Float(v) => cfmt::ostream(f64::from(*v)).into_bytes(),
        Value::Int(v) => v.to_string().into_bytes(),
        Value::UnsignedInt(v) => v.to_string().into_bytes(),
        Value::Short(v) => v.to_string().into_bytes(),
        Value::UnsignedShort(v) => v.to_string().into_bytes(),
        Value::Long(v) => v.to_string().into_bytes(),
        Value::UnsignedLong(v) => v.to_string().into_bytes(),
        Value::Char(v) => vec![*v as u8],
        Value::UnsignedChar(v) => vec![*v],
        Value::Bool(v) => vec![b'0' + u8::from(*v)],
        Value::Doubles(v) => list(&mut v.iter().copied()),
        Value::Matrix(m) if m.len() <= 6 => list(&mut m.iter().flatten().copied()),
        Value::Matrix(_) | Value::Lists(_) | Value::Array(_) | Value::Other(_) => Vec::new(),
    }
}
