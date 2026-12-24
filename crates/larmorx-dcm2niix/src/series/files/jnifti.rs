// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause AND MIT
//! JNIfTI (<https://github.com/NeuroJSON/jnifti>): the NIfTI header by names and the voxels, as a JSON text
//! or in its binary form, BJData (`nii_savejnii`, `nii_savebnii`, `nii_dicom_batch.cpp`; the text's layout and
//! numbers are cJSON's, MIT: `cJSON.cpp`).
//!
//! The format wants a colour image as its red, its green and its blue plane; the original writes NIfTI's
//! triplets under the same words, and counts too few of them (DCM-89).

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use larmorx_core::cfmt;

use super::{How, Part, Picture, pieces, zlib};
use crate::NiftiHeader;
use crate::nifti;

const VERSION: &str = "0.5";
const NOTATION: &str = "https://github.com/NeuroJSON/jnifti/blob/master/JNIfTI_specification.md";
const TEXT_FORM: &str = "http://json.org";
const BINARY_FORM: &str =
    "https://github.com/NeuroJSON/bjdata/blob/master/Binary_JData_Specification.md";
const READERS: [(&str, &str); 3] = [
    (
        "Python",
        "https://pypi.org/project/jdata\thttps://pypi.org/project/bjdata",
    ),
    ("MATLAB", "https://github.com/NeuroJSON/jnifty"),
    ("JavaScript", "https://github.com/NeuroJSON/jsdata"),
];
/// The order in which slices are measured, by NIfTI's code.
const ORDERS: [&str; 7] = ["", "seq+", "seq-", "alt+", "alt-", "alt2+", "alt2-"];

/// What both forms say, by their own words.
struct Told {
    comment: &'static str,
    /// NIfTI's name of a voxel's type.
    datatype: &'static str,
    /// JData's name of a number's type and its mark in the binary form.
    number: (&'static str, u8),
    /// The numbers of a voxel.
    each: usize,
    order: &'static str,
    /// The sizes the header tells.
    dims: Vec<i32>,
    /// The voxels' sizes: a colour image's have a 3 at their end.
    sizes: Vec<i32>,
    /// How many numbers the voxels are said to be.
    count: u64,
    description: Vec<u8>,
    comments: Vec<u8>,
    side: &'static str,
}

/// The bytes of a field up to its first 0.
fn told(field: &[u8]) -> Vec<u8> {
    field.iter().copied().take_while(|&b| b != 0).collect()
}

/// A text as UTF-8: JSON knows no other. One that is not is taken for ISO 8859-1; a character cut in two
/// at the end, where the field is full or others are UTF-8, is left out.
fn as_utf8(bytes: Vec<u8>) -> Vec<u8> {
    let cut = |valid: usize| bytes.len() >= 23 || !bytes[..valid].is_ascii();
    match std::str::from_utf8(&bytes) {
        Ok(_) => bytes,
        Err(e) if e.error_len().is_none() && cut(e.valid_up_to()) => {
            bytes[..e.valid_up_to()].to_vec()
        }
        Err(_) => bytes
            .iter()
            .map(|&b| char::from(b))
            .collect::<String>()
            .into(),
    }
}

impl Told {
    fn of(image: &Picture) -> Told {
        let (h, fix) = (image.header, image.fix());
        let (datatype, number, each) = match h.datatype {
            nifti::UINT8 => ("uint8", ("uint8", b'U'), 1),
            nifti::INT16 => ("int16", ("int16", b'I'), 1),
            nifti::INT32 => ("int32", ("int32", b'l'), 1),
            nifti::FLOAT32 => ("single", ("single", b'd'), 1),
            nifti::FLOAT64 => ("double", ("double", b'D'), 1),
            nifti::UINT16 => ("uint16", ("uint16", b'u'), 1),
            nifti::RGB24 => ("rgb24", ("uint8", b'U'), 3),
            _ => ("", ("uint8", b'U'), 1),
        };
        let n = usize::try_from(h.dim[0]).unwrap_or(0).min(7);
        let dims: Vec<i32> = h.dim[1..=n].iter().map(|&d| i32::from(d)).collect();
        let mut sizes = dims.clone();
        if each > 1 {
            sizes.push(each as i32);
        }
        let voxels = image.voxels.len() as u64 / h.voxel_bytes().max(1) as u64;
        let text = |field: &[u8]| {
            if fix {
                as_utf8(told(field))
            } else {
                told(field)
            }
        };
        Told {
            comment: if fix {
                "Created by larmorx (dcm2niix) and NeuroJSON (http://neurojson.org)"
            } else {
                "Created by dcm2niix and NeuroJSON (http://neurojson.org)"
            },
            datatype,
            number,
            each,
            order: ORDERS.get(usize::from(h.slice_code)).copied().unwrap_or(""),
            dims,
            sizes,
            count: voxels * if fix { each as u64 } else { 1 },
            description: text(&h.descrip),
            comments: text(&h.aux_file),
            side: if h.pixdim[0] as i32 == 0 { "r" } else { "l" },
        }
    }

    /// The voxels as they stand in the file.
    fn voxels<'a>(&self, image: &'a Picture) -> Vec<Part<'a>> {
        let bytes: &[u8] = &image.voxels;
        if self.each == 3 && image.fix() {
            let colour = |k| Part {
                bytes,
                how: How::Colour(k),
            };
            return [0, 1, 2].map(colour).into();
        }
        // (Compressed, the original takes the length modulo 2^32.)
        let whole = image.fix() || image.options.gzip.is_none();
        let len = if whole {
            bytes.len()
        } else {
            bytes.len() as u32 as usize
        };
        vec![bytes[..len].into()]
    }
}

/// A piece of a JSON text.
enum Value {
    Text(Vec<u8>),
    Number(f64),
    List(Vec<Value>),
    Map(Vec<(&'static str, Value)>),
    /// Where the voxels come.
    Voxels,
}

fn word(s: &str) -> Value {
    Value::Text(s.into())
}

fn number(v: impl Into<f64>) -> Value {
    Value::Number(v.into())
}

fn floats(all: &[f32]) -> Value {
    Value::List(all.iter().map(|&v| number(v)).collect())
}

fn whole(all: &[i32]) -> Value {
    Value::List(all.iter().map(|&v| number(v)).collect())
}

/// A number with 15 digits, or 17 where those do not give it back.
fn digits(v: f64) -> String {
    if !v.is_finite() {
        return "null".into();
    }
    let short = cfmt::g(v, 15);
    let back = short.parse::<f64>().unwrap_or(f64::NAN);
    if (back - v).abs() <= 1e-16 {
        short
    } else {
        cfmt::g(v, 17)
    }
}

fn quoted(text: &[u8], out: &mut Vec<u8>) {
    out.push(b'"');
    for &b in text {
        match b {
            b'"' | b'\\' => out.extend([b'\\', b]),
            8 => out.extend(b"\\b"),
            12 => out.extend(b"\\f"),
            b'\n' => out.extend(b"\\n"),
            b'\r' => out.extend(b"\\r"),
            b'\t' => out.extend(b"\\t"),
            0..32 => out.extend(format!("\\u{b:04x}").bytes()),
            _ => out.push(b),
        }
    }
    out.push(b'"');
}

impl Value {
    /// The text, `depth` tabulators in. `voxels`: where they come in it.
    fn print(&self, depth: usize, out: &mut Vec<u8>, voxels: &mut usize) {
        match self {
            Value::Text(text) => quoted(text, out),
            Value::Number(v) => out.extend(digits(*v).bytes()),
            Value::List(all) => {
                out.push(b'[');
                for (i, value) in all.iter().enumerate() {
                    if i > 0 {
                        out.extend(b", ");
                    }
                    value.print(depth, out, voxels);
                }
                out.push(b']');
            }
            Value::Map(all) => {
                out.extend(b"{\n");
                for (i, (key, value)) in all.iter().enumerate() {
                    out.resize(out.len() + depth + 1, b'\t');
                    quoted(key.as_bytes(), out);
                    out.extend(b":\t");
                    value.print(depth + 1, out, voxels);
                    out.extend(if i + 1 < all.len() { ",\n" } else { "\n" }.bytes());
                }
                out.resize(out.len() + depth, b'\t');
                out.push(b'}');
            }
            Value::Voxels => {
                out.extend(b"\"\"");
                *voxels = out.len() - 1;
            }
        }
    }
}

/// The header, under JNIfTI's names.
fn header(h: &NiftiHeader, told: &Told, fix: bool) -> Value {
    let n = told.dims.len();
    let map = Value::Map;
    let mut out = vec![
        ("NIIHeaderSize", number(h.sizeof_hdr)),
        ("Dim", whole(&told.dims)),
        ("Param1", number(h.intent_p1)),
        ("Param2", number(h.intent_p2)),
        ("Param3", number(h.intent_p3)),
        ("Intent", word("")),
        ("DataType", word(told.datatype)),
        ("BitDepth", number(h.bitpix)),
        ("FirstSliceID", number(h.slice_start)),
        ("VoxelSize", floats(&h.pixdim[1..=n])),
        (
            "Orientation",
            map(vec![
                ("x", word(told.side)),
                ("y", word("a")),
                ("z", word("s")),
            ]),
        ),
        ("ScaleSlope", number(h.scl_slope)),
        ("ScaleOffset", number(h.scl_inter)),
        ("LastSliceID", number(h.slice_end)),
        ("SliceType", word(told.order)),
        ("Unit", map(vec![("L", word("mm")), ("T", word("s"))])),
        ("MaxIntensity", number(h.cal_max)),
        ("MinIntensity", number(h.cal_min)),
        ("SliceTime", number(h.slice_duration)),
        ("TimeOffset", number(h.toffset)),
        ("Description", Value::Text(told.description.clone())),
        ("AuxFile", Value::Text(told.comments.clone())),
        ("QForm", number(h.qform_code)),
        ("SForm", number(h.sform_code)),
        (
            "Quatern",
            map(vec![
                ("b", number(h.quatern_b)),
                ("c", number(h.quatern_c)),
                ("d", number(h.quatern_d)),
            ]),
        ),
        (
            "QuaternOffset",
            map(vec![
                ("x", number(h.qoffset_x)),
                ("y", number(h.qoffset_y)),
                ("z", number(h.qoffset_z)),
            ]),
        ),
        (
            "Affine",
            Value::List(
                [h.srow_x, h.srow_y, h.srow_z]
                    .iter()
                    .map(|r| floats(r))
                    .collect(),
            ),
        ),
        ("Name", word("")),
        ("NIIFormat", word("n+1")),
    ];
    if !fix && h.vox_offset != 0.0 {
        // (The place of the voxels in the DICOM file.)
        out.push(("NIIByteOffset", number(h.vox_offset)));
    }
    if h.session_error != 0 {
        out.push(("A75SessionError", number(h.session_error)));
    }
    let regular = if fix { "A75Regular" } else { "A75DataTypeName" };
    out.push((regular, number(h.regular)));
    map(out)
}

/// The JSON text (`.jnii`): the voxels in base 64, compressed or not.
pub(super) fn write_text(path: &Path, image: &Picture) -> io::Result<()> {
    let told = Told::of(image);
    let level = image.options.gzip;
    let info = vec![
        ("JNIFTIVersion", word(VERSION)),
        ("Comment", word(told.comment)),
        ("AnnotationFormat", word(NOTATION)),
        ("SerialFormat", word(TEXT_FORM)),
        (
            "Parser",
            Value::Map(READERS.map(|(k, v)| (k, word(v))).into()),
        ),
    ];
    let data = vec![
        ("_ArrayType_", word(told.number.0)),
        ("_ArraySize_", whole(&told.sizes)),
        ("_ArrayOrder_", word("c")),
        (
            "_ArrayZipType_",
            word(if level.is_some() { "zlib" } else { "base64" }),
        ),
        ("_ArrayZipSize_", number(told.count as f64)),
        ("_ArrayZipData_", Value::Voxels),
    ];
    let all = Value::Map(vec![
        ("_DataInfo_", Value::Map(info)),
        ("NIFTIHeader", header(image.header, &told, image.fix())),
        ("NIFTIData", Value::Map(data)),
    ]);
    let (mut text, mut at) = (Vec::new(), 0);
    all.print(0, &mut text, &mut at);
    text.push(b'\n');
    let mut file = File::create(path)?;
    file.write_all(&text[..at])?;
    let mut letters = Base64::new(&mut file);
    let parts = told.voxels(image);
    match level {
        Some(level) => drop(zlib(&mut letters, &parts, level, image.options)?),
        None => pieces(&parts, |piece| letters.write_all(piece))?,
    }
    letters.finish()?;
    file.write_all(&text[at..])
}

/// Bytes on their way into a file as base 64 (RFC 4648).
struct Base64<W: Write> {
    file: W,
    /// Bytes that are no three yet.
    held: Vec<u8>,
    out: Vec<u8>,
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn letters(three: [u8; 3]) -> [u8; 4] {
    let all = u32::from_be_bytes([0, three[0], three[1], three[2]]);
    [18, 12, 6, 0].map(|by| LETTERS[(all >> by) as usize & 63])
}

impl<W: Write> Base64<W> {
    fn new(file: W) -> Base64<W> {
        let (held, out) = Default::default();
        Base64 { file, held, out }
    }

    fn finish(mut self) -> io::Result<()> {
        let n = self.held.len();
        if n > 0 {
            self.held.resize(3, 0);
            let mut last = letters([self.held[0], self.held[1], self.held[2]]);
            last[n + 1..].fill(b'=');
            self.file.write_all(&last)?;
        }
        Ok(())
    }
}

impl<W: Write> Write for Base64<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut rest = bytes;
        self.out.clear();
        if !self.held.is_empty() {
            let (first, more) = rest.split_at(rest.len().min(3 - self.held.len()));
            self.held.extend(first);
            rest = more;
            if let Ok(three) = <[u8; 3]>::try_from(self.held.as_slice()) {
                self.out.extend(letters(three));
                self.held.clear();
            }
        }
        if self.held.is_empty() {
            let (threes, more) = rest.as_chunks::<3>();
            self.out
                .extend(threes.iter().flat_map(|&three| letters(three)));
            self.held.extend(more);
        }
        self.file.write_all(&self.out)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// The binary form while it is put together.
#[derive(Default)]
struct Binary(Vec<u8>);

impl Binary {
    fn key(&mut self, name: &str) -> &mut Vec<u8> {
        self.0.extend([b'U', name.len() as u8]);
        self.0.extend(name.bytes());
        &mut self.0
    }

    fn text(&mut self, name: &str, value: &[u8]) {
        let out = self.key(name);
        out.extend([b'S', b'U', value.len() as u8]);
        out.extend(value);
    }

    fn float(&mut self, name: &str, value: f32) {
        let out = self.key(name);
        out.push(b'd');
        out.extend(value.to_le_bytes());
    }

    fn short(&mut self, name: &str, value: i16) {
        let out = self.key(name);
        out.push(b'I');
        out.extend(value.to_le_bytes());
    }

    fn long(&mut self, name: &str, value: i32) {
        let out = self.key(name);
        out.push(b'l');
        out.extend(value.to_le_bytes());
    }

    fn open(&mut self, name: &str) {
        self.key(name).push(b'{');
    }

    fn close(&mut self) {
        self.0.push(b'}');
    }

    /// The beginning of a list of numbers of one kind.
    fn list(&mut self, name: &str, mark: u8, n: usize) -> &mut Vec<u8> {
        let out = self.key(name);
        out.extend([b'[', b'$', mark, b'#', b'U', n as u8]);
        out
    }

    /// A length: of 32 bits, or 64 where it needs them.
    fn count(&mut self, n: u64, wide: bool) {
        if wide {
            self.0.push(b'L');
            self.0.extend(n.to_le_bytes());
        } else {
            self.0.push(b'l');
            self.0.extend((n as u32).to_le_bytes());
        }
    }
}

fn binary_header(out: &mut Binary, h: &NiftiHeader, told: &Told, fix: bool) {
    // (The original takes a colour image's 3 for a size of the header too.)
    let n = if fix { &told.dims } else { &told.sizes }.len().min(7);
    out.long("NIIHeaderSize", h.sizeof_hdr);
    let dims = h.dim[1..=n].iter().flat_map(|d| d.to_le_bytes());
    out.list("Dim", b'I', n).extend(dims);
    out.float("Param1", h.intent_p1);
    out.float("Param2", h.intent_p2);
    out.float("Param3", h.intent_p3);
    out.text("Intent", b"");
    out.text("DataType", told.datatype.as_bytes());
    out.key("BitDepth").extend([b'U', h.bitpix as u8]);
    out.short("FirstSliceID", h.slice_start);
    let size = h.pixdim[1..=n].iter().flat_map(|v| v.to_le_bytes());
    out.list("VoxelSize", b'd', n).extend(size);
    out.open("Orientation");
    out.text("x", told.side.as_bytes());
    out.text("y", b"a");
    out.text("z", b"s");
    out.close();
    out.float("ScaleSlope", h.scl_slope);
    out.float("ScaleOffset", h.scl_inter);
    out.short("LastSliceID", h.slice_end);
    out.text("SliceType", told.order.as_bytes());
    out.open("Unit");
    out.text("L", b"mm");
    out.text("T", b"s");
    out.close();
    out.float("MaxIntensity", h.cal_max);
    out.float("MinIntensity", h.cal_min);
    out.float("SliceTime", h.slice_duration);
    out.float("TimeOffset", h.toffset);
    out.text("Description", &told.description);
    out.text("AuxFile", &told.comments);
    out.short("QForm", h.qform_code);
    out.short("SForm", h.sform_code);
    out.open("Quatern");
    out.float("b", h.quatern_b);
    out.float("c", h.quatern_c);
    out.float("d", h.quatern_d);
    out.close();
    out.open("QuaternOffset");
    out.float("x", h.qoffset_x);
    out.float("y", h.qoffset_y);
    out.float("z", h.qoffset_z);
    out.close();
    let rows = [h.srow_x, h.srow_y, h.srow_z];
    let affine = out.key("Affine");
    affine.extend(b"[$d#[$U#U\x02\x03\x04");
    affine.extend(rows.iter().flatten().flat_map(|v| v.to_le_bytes()));
    out.text("Name", b"");
    out.text("NIIFormat", b"n+1");
    if !fix {
        out.long("NIIByteOffset", h.vox_offset as i32);
    }
}

/// The binary form (`.bnii`).
pub(super) fn write_binary(path: &Path, image: &Picture) -> io::Result<()> {
    let (h, told) = (image.header, Told::of(image));
    let mut out = Binary(vec![b'{']);
    out.open("_DataInfo_");
    out.text("JNIFTIVersion", VERSION.as_bytes());
    out.text("Comment", told.comment.as_bytes());
    out.text("AnnotationFormat", NOTATION.as_bytes());
    out.text("SerialFormat", BINARY_FORM.as_bytes());
    out.open("Parser");
    for (name, place) in READERS {
        out.text(name, place.as_bytes());
    }
    out.close();
    out.close();
    out.open("NIFTIHeader");
    binary_header(&mut out, h, &told, image.fix());
    out.close();
    out.open("NIFTIData");
    out.text("_ArrayType_", told.number.0.as_bytes());
    let sizes = told.sizes.iter().flat_map(|n| n.to_le_bytes());
    out.list("_ArraySize_", b'l', told.sizes.len())
        .extend(sizes);
    if image.fix() || image.options.gzip.is_some() {
        // (Without it the numbers are taken for the last axis first.)
        out.text("_ArrayOrder_", b"c");
    }
    let parts = told.voxels(image);
    let mut file = BufWriter::new(File::create(path)?);
    if let Some(level) = image.options.gzip {
        out.text("_ArrayZipType_", b"zlib");
        out.long("_ArrayZipSize_", told.count as i32);
        out.key("_ArrayZipData_").extend(b"[$U#");
        // The length comes first and is known last.
        let at = out.0.len() as u64;
        let wide = image.voxels.len() as u64 > i32::MAX as u64 && image.fix();
        out.count(0, wide);
        file.write_all(&out.0)?;
        let n = zlib(&mut file, &parts, level, image.options)?;
        file.write_all(b"}}")?;
        out.0.clear();
        out.count(n, wide);
        file.seek(SeekFrom::Start(at))?;
        file.write_all(&out.0)?;
    } else {
        out.key("_ArrayData_")
            .extend([b'[', b'$', told.number.1, b'#']);
        let most = if image.fix() {
            i32::MAX as u64
        } else {
            u64::from(u32::MAX)
        };
        out.count(told.count, told.count > most);
        file.write_all(&out.0)?;
        pieces(&parts, |piece| file.write_all(piece))?;
        file.write_all(b"}}")?;
    }
    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_texts() {
        for (v, want) in [
            (348.0, "348"),
            (f64::from(0.1f32), "0.10000000149011612"),
            (-0.0, "-0"),
            (f64::from(1e-20f32), "9.99999968265523e-21"),
            (f64::NAN, "null"),
        ] {
            assert_eq!(digits(v), want);
        }
        let mut out = Vec::new();
        quoted(b"a\"\\\t\x01", &mut out);
        assert_eq!(out, b"\"a\\\"\\\\\\t\\u0001\"");
        assert_eq!(as_utf8(b"Caf\xe9".to_vec()), "Café".as_bytes());
        assert_eq!(as_utf8("éCafé".as_bytes()[..6].to_vec()), "éCaf".as_bytes());
    }

    #[test]
    fn base_64_in_pieces() {
        for (text, want) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foobar", "Zm9vYmFy"),
        ] {
            for size in 1..4 {
                let mut out = Vec::new();
                let mut letters = Base64::new(&mut out);
                for piece in text.as_bytes().chunks(size) {
                    letters.write_all(piece).unwrap();
                }
                letters.finish().unwrap();
                assert_eq!(out, want.as_bytes());
            }
        }
    }
}
