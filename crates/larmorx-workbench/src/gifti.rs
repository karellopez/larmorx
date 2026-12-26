// SPDX-License-Identifier: Apache-2.0
//! GIFTI files (version 1.0) as Workbench reads and writes them.
//!
//! Reading is two steps: one pass over the text finds the arrays, checks what stands around them and
//! leaves their numbers where they are; then the arrays are decoded side by side, each straight into the
//! memory it stays in. Writing cuts every array into pieces that are compressed and put into base64 side
//! by side, a few for each thread at a time, and written in order.

use std::borrow::Cow;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use flate2::{Decompress, FlushDecompress, Status};
use larmorx_core::defects;
use rayon::prelude::*;

use crate::base64::{Decoder, encode};
use crate::deflate::{Numbers, PIECE, adler32_together, piece_in_threes, pieces};
use crate::labels::{HIERARCHY, Hierarchy, LabelTable, colour_text};
use crate::metadata::{Metadata, NAME};
use crate::numbers::{Stream, to_f32, to_i32, to_i64};
use crate::report::Report;
use crate::xml::{Characters, Event, Reader, XmlError, document};

/// NIfTI's intents by name.
const INTENTS: &[&str] = &[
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
];

pub const LABEL: &str = "NIFTI_INTENT_LABEL";
pub const POINTSET: &str = "NIFTI_INTENT_POINTSET";
pub const TRIANGLE: &str = "NIFTI_INTENT_TRIANGLE";
pub const NORMAL: &str = "NIFTI_INTENT_NORMAL";

/// The types an array may be stored in, and the bytes a value takes; only the first three are read.
const TYPES: &[(&str, usize)] = &[
    ("NIFTI_TYPE_FLOAT32", 4),
    ("NIFTI_TYPE_INT32", 4),
    ("NIFTI_TYPE_UINT8", 1),
    ("NIFTI_TYPE_INT8", 1),
    ("NIFTI_TYPE_INT16", 2),
    ("NIFTI_TYPE_UINT16", 2),
    ("NIFTI_TYPE_UINT32", 4),
    ("NIFTI_TYPE_INT64", 8),
    ("NIFTI_TYPE_UINT64", 8),
    ("NIFTI_TYPE_FLOAT64", 8),
];

/// An array's numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    Real(Vec<f32>),
    Whole(Vec<i32>),
    Bytes(Vec<u8>),
    /// Of a type that is not read further.
    Other,
}

/// An array as it was read: numbers in row order, whole ones for labels and triangles, whatever they
/// were for coordinates, `f32` for everything else.
#[derive(Clone, Debug)]
pub struct Array {
    pub intent: &'static str,
    pub dims: Vec<i64>,
    pub values: Values,
    /// With a name: `#` and the array's number when the file gives none.
    pub metadata: Metadata,
    /// Its numbers were a text that says `BigEndian` (WB-04).
    pub big_text: bool,
}

/// A file as it was read.
#[derive(Clone, Debug, Default)]
pub struct Gifti {
    pub metadata: Metadata,
    pub labels: LabelTable,
    pub hierarchy: Option<Hierarchy>,
    pub arrays: Vec<Array>,
}

/// Why a file cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It is no valid GIFTI file: why.
    Invalid(String),
    /// Another error of the file.
    File(String),
    /// These words alone.
    Words(String),
}

impl From<XmlError> for Refusal {
    fn from(e: XmlError) -> Refusal {
        Refusal::Invalid(e.to_string())
    }
}

fn invalid<T>(why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal::Invalid(why.into()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Text,
    Base64,
    Zipped,
    External,
}

/// An array whose numbers still stand in the text.
struct Found<'a> {
    intent: &'static str,
    kind: usize,
    dims: Vec<i64>,
    encoding: Encoding,
    big: bool,
    by_column: bool,
    file: String,
    offset: i64,
    metadata: Metadata,
    data: Option<Cow<'a, str>>,
    /// How many messages there were before it.
    said: usize,
}

impl<'a> Found<'a> {
    /// An array's attributes, checked in the order Workbench does.
    fn new(attributes: &[(&str, String)], said: usize) -> Result<Found<'a>, Refusal> {
        let get = |n: &str| {
            attributes
                .iter()
                .find(|(a, _)| *a == n)
                .map(|(_, v)| v.as_str())
        };
        let need = |n: &str| {
            get(n).filter(|v| !v.is_empty()).ok_or_else(|| {
                Refusal::Invalid(format!("Required attribute {n} not found for DataArray"))
            })
        };
        let wrong = |n: &str, v: &str| Refusal::Invalid(format!("Attribute {n} is invalid: {v}"));
        let word = need("Intent")?;
        let Some(intent) = INTENTS.iter().find(|i| **i == word) else {
            return invalid(format!("Intent name invalid: {word}"));
        };
        let word = need("DataType")?;
        let kind = TYPES
            .iter()
            .position(|t| t.0 == word)
            .ok_or_else(|| wrong("DataType", word))?;
        let encoding = match need("Encoding")? {
            "ASCII" => Encoding::Text,
            "Base64Binary" => Encoding::Base64,
            "GZipBase64Binary" => Encoding::Zipped,
            "ExternalFileBinary" => Encoding::External,
            word => return Err(wrong("Encoding", word)),
        };
        let big = match need("Endian")? {
            "BigEndian" => true,
            "LittleEndian" => false,
            word => return Err(wrong("Endian", word)),
        };
        let count = to_i32(need("Dimensionality")?).unwrap_or(0);
        let mut dims = Vec::new();
        for i in 0..count.max(0) {
            let n = format!("Dim{i}");
            let Some(v) = get(&n).filter(|v| !v.is_empty()) else {
                return invalid(format!("Required dimension {n} not found for DataArray"));
            };
            dims.push(i64::from(to_i32(v).unwrap_or(0)));
        }
        let by_column = match need("ArrayIndexingOrder")? {
            "RowMajorOrder" => false,
            "ColumnMajorOrder" => true,
            word => return Err(wrong("ArrayIndexingOrder", word)),
        };
        let offset = get("ExternalFileOffset").filter(|v| !v.is_empty());
        Ok(Found {
            intent,
            kind,
            dims,
            encoding,
            big,
            by_column,
            file: get("ExternalFileName").unwrap_or_default().to_owned(),
            offset: match offset.map(|v| (v, to_i64(v))) {
                None => 0,
                Some((_, Some(n))) => n,
                // (nobody asks for it where the numbers are in the file itself)
                Some(_) if encoding != Encoding::External => 0,
                Some((v, None)) => return invalid(format!("File Offset is not an integer ({v})")),
            },
            metadata: Metadata::default(),
            data: None,
            said,
        })
    }

    /// Adds some of the text of its numbers.
    fn add(&mut self, some: Characters<'a>) -> Result<(), Refusal> {
        match &mut self.data {
            Some(Cow::Borrowed("")) | None if some.cdata || !some.raw.contains('&') => {
                self.data = Some(Cow::Borrowed(some.raw));
            }
            data => some.add_to(data.get_or_insert_default().to_mut())?,
        }
        Ok(())
    }
}

/// A text as it is kept: up to its first zero character.
fn kept(text: &str) -> &str {
    text.split('\0').next().unwrap_or_default()
}

/// Reads a file's bytes; `folder`: where the files it names are looked for.
pub fn read(bytes: Vec<u8>, folder: &Path, report: &mut Report) -> Result<Gifti, Refusal> {
    let text = document(bytes)?;
    let mut out = Gifti::default();
    let found = scan(&text, &mut out, report)?;
    let fix = report.fix();
    // a file with one great array has nothing side by side here; its inflating is one stream anyway
    let decoded: Vec<Result<Decoded, Refusal>> =
        found.par_iter().map(|f| decode(f, folder, fix)).collect();
    for (f, d) in found.into_iter().zip(decoded) {
        let d = match d {
            Ok(d) => d,
            Err(e) => {
                // (what comes behind it was never read)
                report.messages.truncate(f.said);
                if f.dims.iter().any(|&n| n < 0) {
                    report.defect(
                        &defects::WB_10,
                        "an array with a negative number of rows is refused",
                    );
                }
                return Err(e);
            }
        };
        if d.blanks {
            report.defect(
                &defects::WB_05,
                "base64 text with blanks or line breaks in it was read",
            );
        }

        if d.clamped > 0 {
            report.defect(
                &defects::WB_06,
                format!(
                    "{} numbers of an array of whole numbers fit into no 32-bit integer",
                    d.clamped
                ),
            );
        }
        let mut metadata = f.metadata;
        if metadata.get(NAME).is_none() {
            metadata.set(NAME, format!("#{}", out.arrays.len() + 1));
        }
        out.arrays.push(Array {
            intent: f.intent,
            big_text: f.big && f.encoding == Encoding::Text,
            dims: if f.data.is_some() { f.dims } else { Vec::new() },
            values: d.values,
            metadata,
        });
    }
    out.hierarchy = Hierarchy::take(&mut out.metadata, report);
    Ok(out)
}

/// The elements a file may hold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum In {
    File,
    Metadata,
    Entry,
    Name,
    Value,
    Labels,
    Label,
    Array,
    Matrix,
    MatrixPart,
    Data,
}

/// The pass over a file's text: its metadata and labels into `out`, its arrays given back.
fn scan<'a>(
    text: &'a str,
    out: &mut Gifti,
    report: &mut Report,
) -> Result<Vec<Found<'a>>, Refusal> {
    let mut reader = Reader::new(text);
    let mut found: Vec<Found> = Vec::new();
    let mut open: Vec<In> = Vec::new();
    let mut inside = String::new();
    let (mut name, mut value) = (String::new(), String::new());
    let mut label: Vec<(&str, String)> = Vec::new();
    loop {
        match reader.next_event()? {
            Event::Start {
                name: n,
                attributes,
            } => {
                inside.clear();
                let child = |of: &str, may: &str| {
                    invalid(format!(
                        "Child of {of} is \"{n}\" but should be one of {may}"
                    ))
                };
                let alone = |what: &str| {
                    invalid(format!(
                        "{what} has child \"{n}\" but should not have any child nodes"
                    ))
                };
                open.push(match open.last() {
                    None => {
                        if n != "GIFTI" {
                            return invalid(format!("Root element is \"{n}\" but should be GIFTI"));
                        }
                        version(
                            attributes
                                .iter()
                                .find(|(a, _)| *a == "Version")
                                .map(|(_, v)| v.as_str()),
                        )?;
                        In::File
                    }
                    Some(In::File) => match n {
                        "MetaData" => In::Metadata,
                        "LabelTable" => In::Labels,
                        "DataArray" => {
                            found.push(Found::new(&attributes, report.messages.len())?);
                            In::Array
                        }
                        _ => return child("GIFTI", "MetaData, DataArray, LabelTable"),
                    },
                    Some(In::Array) => match n {
                        "MetaData" => In::Metadata,
                        "CoordinateSystemTransformMatrix" => In::Matrix,
                        "Data" => {
                            let last = found.last_mut().expect("an open array");
                            // (a second one is read in the first one's place)
                            last.data = Some(Cow::Borrowed(""));
                            In::Data
                        }
                        _ => {
                            return child(
                                "DataArray",
                                "MetaData, CoordinateSystemTransformMatrix, Data",
                            );
                        }
                    },
                    Some(In::Metadata) => match n {
                        "MD" => {
                            name.clear();
                            value.clear();
                            In::Entry
                        }
                        _ => {
                            return invalid(format!(
                                "Child of MetaData is \"{n}\" but should be MD"
                            ));
                        }
                    },
                    Some(In::Entry) => match n {
                        "Name" => In::Name,
                        "Value" => In::Value,
                        _ => return child("MD", "Name, Value"),
                    },
                    Some(In::Labels) => match n {
                        "Label" => {
                            label = attributes;
                            In::Label
                        }
                        _ => {
                            return invalid(format!(
                                "Child of LabelTable is \"{n}\" but should be Label"
                            ));
                        }
                    },
                    Some(In::Matrix) => match n {
                        "DataSpace" | "TransformedSpace" | "MatrixData" => In::MatrixPart,
                        _ => {
                            return child(
                                "CoordinateSystemTransformMatrix",
                                "DataSpace, TransformedSpace, MatrixData",
                            );
                        }
                    },
                    Some(In::Name) => return alone("Name"),
                    Some(In::Value) => return alone("Value"),
                    Some(In::Label) => return alone("Label"),
                    Some(In::Data) => return alone("Data"),
                    Some(In::MatrixPart) => return alone("MatrixData"),
                });
            }
            Event::Text(some) => match open.last() {
                Some(In::Name | In::Value | In::Label) => some.add_to(&mut inside)?,
                Some(In::Data) => found.last_mut().expect("an open array").add(some)?,
                _ if some.cdata => {}
                // (its references must be right all the same)
                _ if some.raw.contains('&') => some.add_to(&mut String::new())?,
                _ => {}
            },
            Event::End { .. } => {
                match open.pop() {
                    Some(In::Name) => kept(&inside).clone_into(&mut name),
                    Some(In::Value) => kept(&inside).clone_into(&mut value),
                    Some(In::Entry) => {
                        if !name.is_empty() && !value.is_empty() {
                            let to = match open.get(open.len() - 2) {
                                Some(In::Array) => {
                                    &mut found.last_mut().expect("an open array").metadata
                                }
                                _ => &mut out.metadata,
                            };
                            to.set(std::mem::take(&mut name), std::mem::take(&mut value));
                        }
                    }
                    Some(In::Label) => out
                        .labels
                        .read(&label, kept(&inside), report)
                        .map_err(Refusal::Invalid)?,
                    _ => {}
                }
                inside.clear();
            }
            Event::Done => return Ok(found),
        }
    }
}

/// Checks the version a file says it has.
fn version(given: Option<&str>) -> Result<(), Refusal> {
    let v = match given.filter(|v| !v.is_empty()) {
        None => 0.0,
        Some(v) => match to_f32(v) {
            Some(v) => v,
            None => {
                return invalid(format!(
                    "float required for XML attribute Version, got '{v}' instead"
                ));
            }
        },
    };
    if v < 1.0 {
        return invalid(format!(
            "File version is {v} but this Caret does not support versions before 1.0"
        ));
    }
    if v > 1.0 {
        return invalid(format!(
            "File version is {v} but this Caret does not support versions newer than 1."
        ));
    }
    Ok(())
}

/// An array's numbers, and the defects that reading them met.
struct Decoded {
    values: Values,
    blanks: bool,

    clamped: usize,
}

/// The nearest 32-bit integer below in size, or what an x86-64 processor makes of a number that none
/// holds; whether it was one.
fn whole(v: f32, fix: bool) -> (i32, bool) {
    // (2^31 itself is the first one too large)
    if (-2_147_483_648.0..2_147_483_648.0).contains(&v) {
        (v as i32, false)
    } else {
        (if fix { v as i32 } else { i32::MIN }, true)
    }
}

fn decode(f: &Found, folder: &Path, fix: bool) -> Result<Decoded, Refusal> {
    let mut out = Decoded {
        values: Values::Other,
        blanks: false,

        clamped: 0,
    };
    let Some(data) = &f.data else {
        out.values = Values::Real(Vec::new());
        return Ok(out);
    };
    if f.dims.is_empty() {
        return invalid("Data array has no dimensions.");
    }
    let (name, size) = TYPES[f.kind];
    let stays = f.intent == POINTSET;
    if f.kind > 2 && (f.encoding == Encoding::Text || !stays) {
        return invalid(format!("DataType {name} not supported in GIFTI"));
    }
    if let Some(n) = f.dims.iter().find(|&&n| n < 0) {
        // WB-10
        return Err(if fix {
            Refusal::File(format!("A data array has {n} rows."))
        } else {
            Refusal::Words("vector::_M_default_append".to_owned())
        });
    }
    let n = f
        .dims
        .iter()
        .try_fold(1usize, |a, &d| a.checked_mul(d as usize));
    let Some(n) = n.filter(|n| n.checked_mul(size).is_some_and(|b| b < isize::MAX as usize)) else {
        return invalid("the array is too large");
    };
    if f.encoding == Encoding::Text {
        let mut stream = Stream::new(data.as_bytes());
        let early = || Refusal::Invalid("premature end of ascii-encoded gifti array".to_owned());
        // (an array that is far larger than its text is not made before it is read)
        let room = n.min(data.len());
        out.values = match f.kind {
            0 => {
                let mut v = Vec::with_capacity(room);
                for _ in 0..n {
                    v.push(stream.f32().ok_or_else(early)?);
                }
                Values::Real(v)
            }
            k => {
                let mut v = Vec::with_capacity(room);
                for _ in 0..n {
                    let x = stream
                        .i64()
                        .and_then(|x| i32::try_from(x).ok())
                        .ok_or_else(early)?;
                    v.push(if k == 2 { i32::from(x as u8) } else { x });
                }
                if k == 1 {
                    Values::Whole(v)
                } else {
                    Values::Bytes(v.into_iter().map(|x| x as u8).collect())
                }
            }
        };
    } else if n > 0 {
        let real = f.kind == 0;
        let mut words: Vec<u32> = Vec::new();
        let mut bytes: Vec<u8> = Vec::new();
        let to: &mut [u8] = if size == 4 {
            words = vec![0; n];
            bytemuck::cast_slice_mut(&mut words)
        } else {
            bytes = vec![0; n * size];
            &mut bytes
        };
        binary(f, data, folder, fix, to, &mut out)?;
        if f.big && size == 4 {
            words.iter_mut().for_each(|w| *w = w.swap_bytes());
        }
        out.values = match f.kind {
            _ if real => Values::Real(bytemuck::allocation::cast_vec(words)),
            1 => Values::Whole(bytemuck::allocation::cast_vec(words)),
            2 => Values::Bytes(bytes),
            _ => Values::Other,
        };
    } else {
        out.values = match f.kind {
            0 => Values::Real(Vec::new()),
            1 => Values::Whole(Vec::new()),
            2 => Values::Bytes(Vec::new()),
            _ => Values::Other,
        };
    }
    if f.by_column && f.dims.len() > 1 {
        if f.dims.len() > 2 {
            return invalid(
                "Row/Column Major order conversion unavailable for arrays with dimensions greater than two.",
            );
        }
        let (rows, columns) = (f.dims[0] as usize, f.dims[1] as usize);
        match &mut out.values {
            Values::Real(v) => *v = turned(v, rows, columns),
            Values::Whole(v) => *v = turned(v, rows, columns),
            Values::Bytes(v) => *v = turned(v, rows, columns),
            Values::Other => {}
        }
    }
    let as_whole = f.intent == LABEL || f.intent == TRIANGLE;
    out.values = match out.values {
        v if stays => v,
        Values::Real(v) if as_whole => Values::Whole(
            v.into_iter()
                .map(|x| {
                    let (x, clamped) = whole(x, fix);
                    out.clamped += usize::from(clamped);
                    x
                })
                .collect(),
        ),
        Values::Bytes(v) if as_whole => Values::Whole(v.into_iter().map(i32::from).collect()),
        Values::Whole(v) if !as_whole => Values::Real(v.into_iter().map(|x| x as f32).collect()),
        Values::Bytes(v) => Values::Real(v.into_iter().map(f32::from).collect()),
        v => v,
    };
    Ok(out)
}

/// Numbers that stand column by column, row by row.
fn turned<T: Copy>(v: &[T], rows: usize, columns: usize) -> Vec<T> {
    (0..rows)
        .flat_map(|r| (0..columns).map(move |c| v[c * rows + r]))
        .collect()
}

/// A path without `.` and without the folders that `..` leaves again, by its words alone.
fn plain(path: &Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    for c in path.components() {
        let below = matches!(out.components().next_back(), Some(Component::Normal(_)));
        match c {
            Component::CurDir => {}
            Component::ParentDir if below => drop(out.pop()),
            c => out.push(c),
        }
    }
    out
}

/// Fills `to` with an array's bytes.
fn binary(
    f: &Found,
    data: &str,
    folder: &Path,
    fix: bool,
    to: &mut [u8],
    out: &mut Decoded,
) -> Result<(), Refusal> {
    let n = to.len();
    if f.encoding == Encoding::External {
        let path = plain(&folder.join(&f.file));
        let shown = path.display();
        let mut file = std::fs::File::open(&path)
            .map_err(|e| Refusal::Invalid(format!("Error opening \"{shown}\": {e}")))?;
        let done = file
            .seek(SeekFrom::Start(f.offset.max(0) as u64))
            .and_then(|_| file.read_exact(to));
        return done.map_err(|_| {
            Refusal::Invalid(format!("Tried to read {n} from {} but failed", f.offset))
        });
    }
    let mut letters = Decoder::new(data.as_bytes(), fix);
    if f.encoding == Encoding::Base64 {
        let got = letters.read(to);
        out.blanks = letters.met_blanks;
        if got < n {
            return invalid(format!(
                "Decoding of Base64 Binary data failed. Decoded {got} bytes but should be {n} bytes."
            ));
        }
        // (more letters are left alone: Workbench decodes them past the end of its memory, WB-09)
        if !letters.sound() {
            return invalid(format!(
                "Decoding of Base64 Binary data failed. Decoded 0 bytes but should be {n} bytes."
            ));
        }
        return Ok(());
    }
    let mut zip = Decompress::new(true);
    let mut some = [0u8; 48 * 1024];
    let mut done = 0;
    let mut there = 0;
    let mut used = 0;
    loop {
        if used == there {
            there = letters.read(&mut some);
            used = 0;
        }
        out.blanks |= letters.met_blanks;
        let (before, given) = (zip.total_out(), zip.total_in());
        // (one more byte than there is room for shows a stream that is too long)
        let mut more = [0u8; 1];
        let room: &mut [u8] = if done < n { &mut to[done..] } else { &mut more };
        let status = zip.decompress(&some[used..there], room, FlushDecompress::None);
        let (made, taken) = (
            (zip.total_out() - before) as usize,
            (zip.total_in() - given) as usize,
        );
        done += made;
        used += taken;
        match status {
            Ok(Status::StreamEnd) if done == n => {
                if letters.sound() {
                    return Ok(());
                }
                break;
            }
            Ok(Status::Ok | Status::BufError) if done <= n && (made > 0 || taken > 0) => {}
            _ => break,
        }
    }
    if zip.total_in() == 0 {
        return invalid(format!(
            "Decoding of GZip Base64 Binary data failed.Decoded 0 bytes but should be {n} bytes."
        ));
    }
    invalid(format!(
        "Decompression of Binary data failed. The stream does not hold {n} bytes."
    ))
}

/// An array to write.
pub struct Given<'a> {
    pub intent: &'static str,
    /// Without dimensions of 1 at the end.
    pub dims: Vec<usize>,
    pub values: Words<'a>,
    pub metadata: Cow<'a, Metadata>,
    /// With the matrix that coordinates carry.
    pub matrix: bool,
    /// Its byte order is written as `BigEndian`, which it is not (WB-04).
    pub says_big: bool,
}

/// The numbers of an array to write.
#[derive(Clone, Copy)]
pub enum Words<'a> {
    Real(&'a [f32]),
    Whole(&'a [i32]),
}

impl Words<'_> {
    fn bytes(&self) -> &[u8] {
        match self {
            Words::Real(v) => bytemuck::cast_slice(v),
            Words::Whole(v) => bytemuck::cast_slice(v),
        }
    }

    fn kind(&self) -> (&'static str, Numbers) {
        match self {
            Words::Real(_) => ("NIFTI_TYPE_FLOAT32", Numbers::Real),
            Words::Whole(_) => ("NIFTI_TYPE_INT32", Numbers::Whole),
        }
    }
}

/// Adds a text in CDATA: without characters that no file may hold (which is said).
fn cdata(text: &str, out: &mut String, report: &mut Report) {
    let fix = report.fix();
    out.push_str("<![CDATA[");
    if text.contains("]]>") {
        report.defect(&defects::WB_03, "a text with ']]>' was written");
    }
    let mut last = [' '; 2];
    for c in text.chars() {
        let plain = matches!(c, '\t' | '\n' | '\r') || ('\u{20}'..'\u{80}').contains(&c);
        if !c.is_ascii() {
            report.defect(
                &defects::WB_02,
                "a text with characters that are not ASCII was written",
            );
        }
        if plain || (fix && !c.is_ascii()) {
            if fix && c == '>' && last == [']', ']'] {
                out.push_str("]]><![CDATA[");
            }
            out.push(c);
        } else {
            for b in c.encode_utf8(&mut [0; 4]).bytes() {
                report.warn(format!(
                    "Unicode value of character not written: {}",
                    b as i8
                ));
            }
        }
        last = [last[1], c];
    }
    out.push_str("]]>");
}

/// Adds a `MetaData` element at a depth.
pub(crate) fn write_metadata(
    entries: &Metadata,
    depth: usize,
    out: &mut String,
    report: &mut Report,
) {
    let pad = "   ".repeat(depth);
    out.push_str(&format!("{pad}<MetaData>\n"));
    for (name, value) in entries.iter() {
        out.push_str(&format!("{pad}   <MD>\n{pad}      <Name>"));
        cdata(name, out, report);
        out.push_str(&format!("</Name>\n{pad}      <Value>"));
        cdata(value, out, report);
        out.push_str(&format!("</Value>\n{pad}   </MD>\n"));
    }
    out.push_str(&format!("{pad}</MetaData>\n"));
}

/// Writes a file: `metadata`, the label table and the arrays.
pub fn write(
    file: &mut dyn Write,
    metadata: &Metadata,
    labels: &LabelTable,
    hierarchy: Option<&Hierarchy>,
    arrays: &[Given],
    report: &mut Report,
) -> io::Result<()> {
    let mut text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <GIFTI xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n       \
         xsi:noNamespaceSchemaLocation=\"http://brainvis.wustl.edu/caret6/xml_schemas/GIFTI_Caret.xsd\"\n       \
         Version=\"1\"\n       \
         NumberOfDataArrays=\"{}\">\n",
        arrays.len()
    );
    let table = |text: &mut String, report: &mut Report| {
        text.push_str("   <LabelTable>\n");
        for l in &labels.labels {
            let [r, g, b, a] = l.colour.map(colour_text);
            text.push_str(&format!(
                "      <Label Key=\"{}\" Red=\"{r}\" Green=\"{g}\" Blue=\"{b}\" Alpha=\"{a}\">",
                l.key
            ));
            cdata(&l.name, text, report);
            text.push_str("</Label>\n");
        }
        text.push_str("   </LabelTable>\n");
    };
    if let Some(h) = hierarchy {
        table(&mut text, report);
        let mut all = metadata.clone();
        all.set(HIERARCHY, h.text());
        write_metadata(&all, 1, &mut text, report);
    } else {
        if !metadata.is_empty() {
            write_metadata(metadata, 1, &mut text, report);
        }
        table(&mut text, report);
    }
    // an array without rows is counted, not written
    let there: Vec<&Given> = arrays
        .iter()
        .filter(|a| !a.values.bytes().is_empty())
        .collect();
    let work: Vec<(usize, usize)> = there
        .iter()
        .enumerate()
        .flat_map(|(a, g)| (0..pieces(g.values.bytes().len())).map(move |i| (a, i)))
        .collect();
    let mut sum = 1;
    for some in work.chunks(2 * rayon::current_num_threads().max(1)) {
        let done: Vec<(Vec<u8>, u32)> = some
            .par_iter()
            .map(|&(a, i)| {
                let bytes = there[a].values.bytes();
                let (z, sum) = piece_in_threes(bytes, i, there[a].values.kind().1);
                if i + 1 == pieces(bytes.len()) {
                    return (z, sum);
                }
                let mut letters = Vec::with_capacity(z.len().div_ceil(3) * 4);
                encode(&z, &mut letters);
                (letters, sum)
            })
            .collect();
        for (&(a, i), (mut piece, own)) in some.iter().zip(done) {
            let given = there[a];
            let n = given.values.bytes().len();
            if i == 0 {
                sum = 1;
                head(given, &mut text, report);
            }
            file.write_all(text.as_bytes())?;
            text.clear();
            sum = adler32_together(sum, own, (n - i * PIECE).min(PIECE));
            if i + 1 == pieces(n) {
                piece.extend_from_slice(&sum.to_be_bytes());
                let mut letters = Vec::with_capacity(piece.len().div_ceil(3) * 4);
                encode(&piece, &mut letters);
                file.write_all(&letters)?;
                text.push_str("</Data>\n</DataArray>\n");
            } else {
                file.write_all(&piece)?;
            }
        }
    }
    text.push_str("</GIFTI>\n");
    file.write_all(text.as_bytes())
}

/// What stands in a file before an array's numbers.
fn head(g: &Given, text: &mut String, report: &mut Report) {
    let pad = "           ";
    text.push_str(&format!(
        "<DataArray Intent=\"{}\"\n{pad}DataType=\"{}\"\n{pad}ArrayIndexingOrder=\"RowMajorOrder\"\n{pad}Dimensionality=\"{}\"\n",
        g.intent,
        g.values.kind().0,
        g.dims.len()
    ));
    for (i, d) in g.dims.iter().enumerate() {
        text.push_str(&format!("{pad}Dim{i}=\"{d}\"\n"));
    }
    text.push_str(&format!(
        "{pad}Encoding=\"GZipBase64Binary\"\n{pad}Endian=\"{}\"\n{pad}ExternalFileName=\"\"\n{pad}ExternalFileOffset=\"0\">\n",
        if g.says_big { "BigEndian" } else { "LittleEndian" }
    ));
    write_metadata(&g.metadata, 1, text, report);
    if g.matrix {
        text.push_str("   <CoordinateSystemTransformMatrix>\n");
        for space in ["DataSpace", "TransformedSpace"] {
            text.push_str(&format!(
                "      <{space}><![CDATA[NIFTI_XFORM_TALAIRACH]]></{space}>\n"
            ));
        }
        text.push_str(
            "      <MatrixData>\n         1 0 0 0 \n         0 1 0 0 \n         0 0 1 0 \n         0 0 0 1 \n      </MatrixData>\n   </CoordinateSystemTransformMatrix>\n",
        );
    }
    text.push_str("   <Data>");
}
