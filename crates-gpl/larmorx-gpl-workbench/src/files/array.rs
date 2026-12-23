// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! One array of a GIFTI file (`GiftiDataArray`): its values, how they are read from the four
//! encodings and how they are written.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use flate2::{Decompress, FlushDecompress, Status};
use larmorx_core::defects::{WB_04, WB_05, WB_06};
use larmorx_core::zlib;

use super::base64;
use super::istream::Scanner;
use super::metadata::MetaData;
use super::palette::Palette;
use crate::log::Events;

/// The intents a GIFTI array may have, by their names.
pub const INTENTS: &[&str] = &[
    "NIFTI_INTENT_NONE",
    "NIFTI_INTENT_CORREL",
    "NIFTI_INTENT_TTEST",
    "NIFTI_INTENT_FTEST",
    "NIFTI_INTENT_ZSCORE",
    "NIFTI_INTENT_CHISQ",
    "NIFTI_INTENT_BETA",
    "NIFTI_INTENT_BINOM",
    "NIFTI_INTENT_GAMMA",
    "NIFTI_INTENT_POISSON",
    "NIFTI_INTENT_NORMAL",
    "NIFTI_INTENT_FTEST_NONC",
    "NIFTI_INTENT_CHISQ_NONC",
    "NIFTI_INTENT_LOGISTIC",
    "NIFTI_INTENT_LAPLACE",
    "NIFTI_INTENT_UNIFORM",
    "NIFTI_INTENT_TTEST_NONC",
    "NIFTI_INTENT_WEIBULL",
    "NIFTI_INTENT_CHI",
    "NIFTI_INTENT_INVGAUSS",
    "NIFTI_INTENT_EXTVAL",
    "NIFTI_INTENT_PVAL",
    "NIFTI_INTENT_LOGPVAL",
    "NIFTI_INTENT_LOG10PVAL",
    "NIFTI_INTENT_ESTIMATE",
    "NIFTI_INTENT_LABEL",
    "NIFTI_INTENT_NEURONAME",
    "NIFTI_INTENT_GENMATRIX",
    "NIFTI_INTENT_SYMMATRIX",
    "NIFTI_INTENT_DISPVECT",
    "NIFTI_INTENT_VECTOR",
    "NIFTI_INTENT_POINTSET",
    "NIFTI_INTENT_TRIANGLE",
    "NIFTI_INTENT_QUATERNION",
    "NIFTI_INTENT_DIMLESS",
    "NIFTI_INTENT_TIME_SERIES",
    "NIFTI_INTENT_NODE_INDEX",
    "NIFTI_INTENT_RGB_VECTOR",
    "NIFTI_INTENT_RGBA_VECTOR",
    "NIFTI_INTENT_SHAPE",
    "NIFTI_INTENT_CARET_DEFORMATION_NODE_INDICES",
    "NIFTI_INTENT_CARET_DEFORMATION_NODE_AREAS",
    "NIFTI_INTENT_CONNECTIVITY_DENSE",
    "NIFTI_INTENT_CONNECTIVITY_DENSE_TIME",
    "NIFTI_INTENT_CONNECTIVITY_PARCELLATED",
    "NIFTI_INTENT_CONNECTIVITY_PARCELLATED_TIME",
    "NIFTI_INTENT_CONNECTIVITY_TRAJECTORY",
];

/// The names a `DataType` attribute may have. GIFTI arrays hold the types of [`Values`] only.
pub const DATA_TYPES: &[&str] = &[
    "NIFTI_DATA_TYPE_NONE",
    "NIFTI_TYPE_UINT8",
    "NIFTI_TYPE_INT16",
    "NIFTI_TYPE_INT32",
    "NIFTI_TYPE_FLOAT32",
    "NIFTI_TYPE_COMPLEX64",
    "NIFTI_TYPE_FLOAT64",
    "NIFTI_TYPE_RGB24",
    "NIFTI_TYPE_INT8",
    "NIFTI_TYPE_UINT16",
    "NIFTI_TYPE_UINT32",
    "NIFTI_TYPE_INT64",
    "NIFTI_TYPE_UINT64",
    "NIFTI_TYPE_FLOAT128",
    "NIFTI_TYPE_COMPLEX128",
    "NIFTI_TYPE_COMPLEX256",
];

/// The intent of a surface's coordinates.
pub const POINTSET: &str = "NIFTI_INTENT_POINTSET";
/// The intent of a surface's triangles.
pub const TRIANGLE: &str = "NIFTI_INTENT_TRIANGLE";
/// The intent of label keys.
pub const LABEL: &str = "NIFTI_INTENT_LABEL";
/// The intent Workbench gives the arrays of a metric file.
pub const NORMAL: &str = "NIFTI_INTENT_NORMAL";

/// An array's values.
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    /// `NIFTI_TYPE_FLOAT32`.
    F32(Vec<f32>),
    /// `NIFTI_TYPE_INT32`.
    I32(Vec<i32>),
    /// `NIFTI_TYPE_UINT8`.
    U8(Vec<u8>),
    /// A type a GIFTI array cannot hold: its name.
    Other(&'static str),
}

impl Values {
    fn type_name(&self) -> &'static str {
        match self {
            Values::F32(_) => "NIFTI_TYPE_FLOAT32",
            Values::I32(_) => "NIFTI_TYPE_INT32",
            Values::U8(_) => "NIFTI_TYPE_UINT8",
            Values::Other(name) => name,
        }
    }
}

/// How an array's values stand in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// Numbers as text.
    Ascii,
    /// Bytes in base64.
    Base64,
    /// Bytes compressed by zlib, in base64.
    GzipBase64,
    /// Bytes in another file.
    External,
}

impl Encoding {
    /// The encoding of this name in a GIFTI file.
    pub fn from_name(name: &str) -> Option<Encoding> {
        Some(match name {
            "ASCII" => Encoding::Ascii,
            "Base64Binary" => Encoding::Base64,
            "GZipBase64Binary" => Encoding::GzipBase64,
            "ExternalFileBinary" => Encoding::External,
            _ => return None,
        })
    }
}

/// What a `DataArray` element says of its values.
#[derive(Clone, Debug)]
pub struct Description {
    /// The intent, one of [`INTENTS`].
    pub intent: &'static str,
    /// The type, one of [`DATA_TYPES`].
    pub data_type: &'static str,
    /// The encoding.
    pub encoding: Encoding,
    /// The external file's full name (used by [`Encoding::External`]).
    pub external_file: String,
    /// Where the values begin in it.
    pub external_offset: i64,
    /// Whether the bytes are big-endian.
    pub big_endian: bool,
    /// Whether the first index varies fastest.
    pub column_major: bool,
    /// The dimensions.
    pub dims: Vec<i64>,
}

/// One array of a GIFTI file.
#[derive(Clone, Debug)]
pub struct DataArray {
    /// The intent, one of [`INTENTS`].
    pub intent: &'static str,
    /// The values, the last index varying fastest.
    pub values: Values,
    /// The dimensions; a one-dimensional array has a second one of 1.
    pub dims: Vec<i64>,
    /// The metadata.
    pub metadata: MetaData,
    /// The palette, once it was asked for: it replaces the one in the metadata when the array is
    /// written.
    pub palette: Option<Palette>,
    /// Whether the array was read as text that says it is big-endian (WB-04).
    pub(super) says_big_endian: bool,
}

/// The size of a value in bytes, for the types an array can hold.
fn value_size(data_type: &str) -> Option<usize> {
    match data_type {
        "NIFTI_TYPE_FLOAT32" | "NIFTI_TYPE_INT32" => Some(4),
        "NIFTI_TYPE_UINT8" => Some(1),
        _ => None,
    }
}

fn unsupported(data_type: &str) -> String {
    format!("DataType {data_type} not supported in GIFTI")
}

impl DataArray {
    /// An array of this intent with these values.
    pub fn new(intent: &'static str, values: Values, dims: &[i64]) -> DataArray {
        let mut dims = dims.to_vec();
        if dims.len() == 1 {
            dims.push(1);
        }
        DataArray {
            intent,
            values,
            dims,
            metadata: MetaData::default(),
            palette: None,
            says_big_endian: false,
        }
    }

    /// An array as an element without `Data` leaves it: no dimensions, no values.
    pub fn empty(intent: &'static str) -> DataArray {
        let values = if matches!(intent, LABEL | TRIANGLE) {
            Values::I32(Vec::new())
        } else {
            Values::F32(Vec::new())
        };
        DataArray {
            dims: Vec::new(),
            ..DataArray::new(intent, values, &[0, 0])
        }
    }

    /// `getNumberOfRows`.
    pub fn rows(&self) -> i64 {
        self.dims.first().copied().unwrap_or(0)
    }

    /// The array's name.
    pub fn name(&self) -> &str {
        self.metadata.get("Name")
    }

    /// The values when they are 32-bit floating point numbers.
    pub fn f32(&self) -> Option<&[f32]> {
        match &self.values {
            Values::F32(v) => Some(v),
            _ => None,
        }
    }

    /// The values when they are 32-bit whole numbers.
    pub fn i32(&self) -> Option<&[i32]> {
        match &self.values {
            Values::I32(v) => Some(v),
            _ => None,
        }
    }

    /// `getPaletteColorMapping`: the palette, read from the metadata the first time.
    pub fn palette(&mut self, events: &mut Events) -> &mut Palette {
        if self.palette.is_none() {
            let p = Palette::from_metadata(self.metadata.get("PaletteColorMapping"), events);
            self.palette = Some(p);
        }
        self.palette.get_or_insert_with(Palette::default)
    }

    /// `readFromText`: the values of a `Data` element, as [`Values::F32`] or, for labels and
    /// triangles, [`Values::I32`]; coordinates keep the type they have in the file.
    pub fn read(&mut self, text: &str, d: &Description, events: &mut Events) -> Result<(), String> {
        let mut dims = d.dims.clone();
        if dims.len() == 1 {
            dims.push(1);
        }
        if dims.is_empty() {
            return Err("Data array has no dimensions.".to_owned());
        }
        self.dims = dims;
        // the size as the 64-bit product Workbench computes
        let count = self.dims.iter().fold(1i64, |n, &k| n.wrapping_mul(k));
        let count = usize::try_from(count.max(0)).unwrap_or(0);
        self.says_big_endian = d.big_endian && d.encoding == Encoding::Ascii;
        self.values = match (d.encoding, value_size(d.data_type)) {
            (Encoding::Ascii, Some(_)) => read_ascii(text, d.data_type, count)?,
            (Encoding::Ascii | Encoding::Base64 | Encoding::External, None) => {
                return Err(unsupported(d.data_type));
            }
            (Encoding::Base64, Some(size)) => {
                let n = count.saturating_mul(size);
                let bytes = with_blanks_allowed(text, events, |t| decode_base64(t, n))?;
                from_bytes(&bytes, d)
            }
            (Encoding::GzipBase64, Some(size)) => {
                let n = count.saturating_mul(size);
                let bytes = with_blanks_allowed(text, events, |t| inflate_base64(t, n))?;
                from_bytes(&bytes, d)
            }
            (Encoding::GzipBase64, None) => Values::Other(d.data_type),
            (Encoding::External, Some(size)) => {
                from_bytes(&read_external(d, count.saturating_mul(size))?, d)
            }
        };
        self.convert_for_intent(events)?;
        if d.column_major {
            self.make_row_major()?;
        }
        Ok(())
    }

    /// The type each intent asks for: 32-bit whole numbers for labels and triangles, 32-bit
    /// floating point numbers for everything else.
    fn convert_for_intent(&mut self, events: &mut Events) -> Result<(), String> {
        match self.intent {
            POINTSET => Ok(()),
            LABEL | TRIANGLE => self.convert_to_i32(events),
            _ => self.convert_to_f32(),
        }
    }

    /// `convertToDataType(FLOAT32)`.
    pub fn convert_to_f32(&mut self) -> Result<(), String> {
        self.values = match &self.values {
            Values::F32(_) => return Ok(()),
            Values::I32(v) => Values::F32(v.iter().map(|&x| x as f32).collect()),
            Values::U8(v) => Values::F32(v.iter().map(|&x| f32::from(x)).collect()),
            Values::Other(name) => {
                if self.dims.iter().product::<i64>() == 0 {
                    Values::F32(Vec::new())
                } else {
                    return Err(unsupported(name));
                }
            }
        };
        Ok(())
    }

    fn convert_to_i32(&mut self, events: &mut Events) -> Result<(), String> {
        self.values = match &self.values {
            Values::I32(_) => return Ok(()),
            Values::F32(v) => {
                let outside = |x: f32| !(-2_147_483_648.0..2_147_483_648.0).contains(&x);
                let n = v.iter().filter(|&&x| outside(x)).count();
                if n > 0 {
                    events.defect(&WB_06, format!("{n} values of an array of {}", self.intent));
                }
                let fix = events.fix();
                Values::I32(
                    v.iter()
                        .map(|&x| {
                            if !fix && outside(x) {
                                // the answer of x86-64's conversion
                                i32::MIN
                            } else {
                                x as i32
                            }
                        })
                        .collect(),
                )
            }
            Values::U8(v) => Values::I32(v.iter().map(|&x| i32::from(x)).collect()),
            Values::Other(name) => {
                if self.dims.iter().product::<i64>() == 0 {
                    Values::I32(Vec::new())
                } else {
                    return Err(unsupported(name));
                }
            }
        };
        Ok(())
    }

    /// `convertArrayIndexingOrder` of an array whose first index varies fastest.
    fn make_row_major(&mut self) -> Result<(), String> {
        if self.dims.len() > 2 {
            return Err(
                "Row/Column Major order conversion unavailable for arrays with dimensions greater \
                 than two."
                    .to_owned(),
            );
        }
        let [rows, columns] = [self.dims[0].max(0) as usize, self.dims[1].max(0) as usize];
        if rows == 1 || columns == 1 {
            return Ok(());
        }
        fn turn<T: Copy>(v: &mut Vec<T>, rows: usize, columns: usize) {
            let mut out = Vec::with_capacity(v.len());
            for i in 0..rows {
                out.extend((0..columns).map(|j| v[j * rows + i]));
            }
            *v = out;
        }
        match &mut self.values {
            Values::F32(v) => turn(v, rows, columns),
            Values::I32(v) => turn(v, rows, columns),
            Values::U8(v) => turn(v, rows, columns),
            Values::Other(name) => return Err(unsupported(name)),
        }
        Ok(())
    }

    /// The values' bytes, compressed by zlib at its default level and written in base64.
    pub fn encoded(&self) -> Vec<u8> {
        let bytes: Vec<u8> = match &self.values {
            Values::F32(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Values::I32(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Values::U8(v) => return encode(v),
            Values::Other(_) => Vec::new(),
        };
        encode(&bytes)
    }

    /// The attributes of the array's element, its trailing dimensions of 1 left out.
    pub fn attributes(&self, events: &mut Events) -> Vec<(&'static str, String)> {
        let mut dims = self.dims.clone();
        for i in (1..dims.len()).rev() {
            if dims[i] <= 1 {
                dims.truncate(i);
            }
        }
        const DIMS: [&str; 8] = [
            "Dim0", "Dim1", "Dim2", "Dim3", "Dim4", "Dim5", "Dim6", "Dim7",
        ];
        let mut a = vec![
            ("Intent", self.intent.to_owned()),
            ("DataType", self.values.type_name().to_owned()),
            ("ArrayIndexingOrder", "RowMajorOrder".to_owned()),
            ("Dimensionality", dims.len().to_string()),
        ];
        a.extend(DIMS.iter().zip(&dims).map(|(n, d)| (*n, d.to_string())));
        let mut endian = "LittleEndian";
        if self.says_big_endian {
            events.defect(&WB_04, "");
            if !events.fix() {
                endian = "BigEndian";
            }
        }
        a.push(("Encoding", "GZipBase64Binary".to_owned()));
        a.push(("Endian", endian.to_owned()));
        a.push(("ExternalFileName", String::new()));
        a.push(("ExternalFileOffset", "0".to_owned()));
        a
    }
}

/// `compress2` at zlib's default level, then base64.
fn encode(bytes: &[u8]) -> Vec<u8> {
    let compressed = zlib::compress_vec(bytes, -1).unwrap_or_default();
    base64::encode(&compressed)
}

fn read_ascii(text: &str, data_type: &str, count: usize) -> Result<Values, String> {
    let early = || "premature end of ascii-encoded gifti array".to_owned();
    if count > text.len() {
        // fewer characters than numbers
        return Err(early());
    }
    let mut s = Scanner::new(text.as_bytes());
    let mut read = |n: usize| -> Result<Vec<i32>, String> {
        (0..n).map(|_| s.i32().ok_or_else(early)).collect()
    };
    Ok(match data_type {
        "NIFTI_TYPE_INT32" => Values::I32(read(count)?),
        "NIFTI_TYPE_UINT8" => Values::U8(read(count)?.into_iter().map(|c| c as u8).collect()),
        _ => {
            let mut s = Scanner::new(text.as_bytes());
            let v: Result<Vec<f32>, String> =
                (0..count).map(|_| s.f32().ok_or_else(early)).collect();
            Values::F32(v?)
        }
    })
}

/// Reads bytes in base64 with `read`. A file may break its lines or indent its text: Workbench's
/// decoder stops at the first blank, so such a file fails; corrected, the blanks are left out
/// (WB-05).
fn with_blanks_allowed(
    text: &str,
    events: &mut Events,
    read: impl Fn(&[u8]) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\r' | b'\n');
    let result = read(text.as_bytes());
    if result.is_ok() || !text.bytes().any(|b| blank(&b)) {
        return result;
    }
    let clean: Vec<u8> = text.bytes().filter(|b| !blank(b)).collect();
    let corrected = read(&clean);
    if corrected.is_err() {
        return result;
    }
    events.defect(&WB_05, "");
    if events.fix() { corrected } else { result }
}

fn decode_base64(text: &[u8], size: usize) -> Result<Vec<u8>, String> {
    let bytes = base64::decode(text);
    if bytes.len() != size {
        return Err(format!(
            "Decoding of Base64 Binary data failed.\nDecoded {} bytes but should be {} bytes.",
            bytes.len(),
            size as i32
        ));
    }
    Ok(bytes)
}

fn inflate_base64(text: &[u8], size: usize) -> Result<Vec<u8>, String> {
    let compressed = base64::decode(text);
    if compressed.is_empty() {
        return Err(format!(
            "Decoding of GZip Base64 Binary data failed.Decoded 0 bytes but should be {} bytes.",
            size as i32
        ));
    }
    if size == 0 {
        // whatever the data hold: nothing was asked for and nothing is missing
        return Ok(Vec::new());
    }
    let failed = || {
        format!(
            "Decompression of Binary data failed.\nUncompressed 0 bytes but should be {size} bytes."
        )
    };
    // deflate expands at most 1,032 times: no memory for a size the data cannot have
    if size / 1032 > compressed.len() {
        return Err(failed());
    }
    let mut bytes = vec![0; size];
    let mut z = Decompress::new(true);
    // the same answers as zlib's uncompress(): the whole stream, exactly `size` bytes
    let status = z.decompress(&compressed, &mut bytes, FlushDecompress::Finish);
    if !matches!(status, Ok(Status::StreamEnd)) || z.total_out() != size as u64 {
        return Err(failed());
    }
    Ok(bytes)
}

fn read_external(d: &Description, size: usize) -> Result<Vec<u8>, String> {
    if d.external_file.is_empty() {
        return Err("External file name is empty.".to_owned());
    }
    let Ok(mut file) = File::open(Path::new(&d.external_file)) else {
        return Err(format!("Error opening \"{}\"", d.external_file));
    };
    let Ok(offset) = u64::try_from(d.external_offset) else {
        return Err(format!(
            "Error seeking to \"{}\" in \"{}\"",
            d.external_offset, d.external_file
        ));
    };
    let failed = |_| format!("Tried to read {size} from {} but failed", d.external_offset);
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(offset)).map_err(failed)?;
    file.take(size as u64)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() < size {
        return Err(format!(
            "Tried to read {size} from {} but failed",
            d.external_offset
        ));
    }
    Ok(bytes)
}

fn from_bytes(bytes: &[u8], d: &Description) -> Values {
    let words = bytes.chunks_exact(4).map(|b| {
        let b = [b[0], b[1], b[2], b[3]];
        if d.big_endian {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        }
    });
    match d.data_type {
        "NIFTI_TYPE_FLOAT32" => Values::F32(words.map(f32::from_bits).collect()),
        "NIFTI_TYPE_INT32" => Values::I32(words.map(u32::cast_signed).collect()),
        _ => Values::U8(bytes.to_vec()),
    }
}
