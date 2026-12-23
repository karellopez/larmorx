// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The header of a NIfTI-1 or NIfTI-2 volume (`NiftiHeader`, `NiftiIO`, `CaretBinaryFile`).

use std::path::Path;

use larmorx_core::defects::WB_13;

use super::binary::BinaryFile;
use crate::Error;
use crate::log::Events;
use crate::maths::{
    Matrix, cross, dot, length, matrix_to_quaternion, normalize, quaternion_to_matrix,
};
use crate::qt::number::number;

/// A header's fields that these commands use, as NIfTI-2 holds them.
#[derive(Clone, Debug)]
pub struct Header {
    /// The file's name, for messages.
    file: String,
    /// The data type's code.
    pub datatype: i16,
    /// The dimensions.
    pub dims: Vec<i64>,
    /// `pixdim`.
    pub pixdim: [f64; 8],
    vox_offset: i64,
    qform_code: i32,
    sform_code: i32,
    quaternion: [f64; 3],
    offset: [f64; 3],
    srow: [[f64; 4]; 3],
    xyzt_units: i32,
    /// `scl_slope` and `scl_inter`.
    slope: [f64; 2],
    /// Whether the file's bytes are in the other order.
    pub(crate) swapped: bool,
    /// The extensions: their codes and contents.
    pub(crate) extensions: Vec<(i32, Vec<u8>)>,
}

/// Reads fields of either byte order.
struct Fields<'a> {
    bytes: &'a [u8],
    swap: bool,
}

impl Fields<'_> {
    fn get<const N: usize>(&self, at: usize) -> [u8; N] {
        let mut b = [0; N];
        b.copy_from_slice(&self.bytes[at..at + N]);
        if self.swap {
            b.reverse();
        }
        b
    }
    fn i16(&self, at: usize) -> i16 {
        i16::from_le_bytes(self.get(at))
    }
    fn i32(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.get(at))
    }
    fn i64(&self, at: usize) -> i64 {
        i64::from_le_bytes(self.get(at))
    }
    fn f32(&self, at: usize) -> f64 {
        f64::from(f32::from_le_bytes(self.get(at)))
    }
    fn f64(&self, at: usize) -> f64 {
        f64::from_le_bytes(self.get(at))
    }
}

/// `typeToNumBits`.
fn bits(datatype: i16) -> Option<i16> {
    Some(match datatype {
        1 => 1,
        256 | 2 => 8,
        4 | 512 => 16,
        128 => 24,
        8 | 768 | 16 => 32,
        1024 | 1280 | 64 | 32 => 64,
        1536 | 1792 => 128,
        2048 => 256,
        _ => return None,
    })
}

const V1: usize = 348;
const V2: usize = 540;

impl Header {
    /// Opens a volume and reads its header (`NiftiIO::openRead`); the file stands at its data's
    /// beginning, or at the last extension that could be read.
    pub fn open(
        dir: &Path,
        name: &str,
        events: &mut Events,
    ) -> Result<(Header, BinaryFile), Error> {
        if name.is_empty() {
            events.plain("QFSFileEngine::open: No file name specified\n");
        }
        let mut input = BinaryFile::open(dir, name)?;
        match Header::checked(&mut input, events) {
            Ok(header) => Ok((header, input)),
            Err(e) => {
                input.close(events);
                Err(e)
            }
        }
    }

    fn checked(input: &mut BinaryFile, events: &mut Events) -> Result<Header, Error> {
        let header = Header::read(input, events)?;
        let name = input.name();
        if header.datatype == 1 {
            return Err(Error::new(format!(
                "file uses the binary datatype, which is unsupported: {name}"
            )));
        }
        if let Some(length) = input.size() {
            let (components, size) = header.element();
            let count = header
                .dims
                .iter()
                .fold(components as i64, |n: i64, &d| n.wrapping_mul(d));
            let size = size as i64;
            let needed = header.vox_offset.wrapping_add(count.wrapping_mul(size));
            if (length as i64) < needed {
                return Err(Error::new(format!("nifti file is truncated: {name}")));
            }
        }
        Ok(header)
    }

    fn read(input: &mut BinaryFile, events: &mut Events) -> Result<Header, Error> {
        let name = input.name().to_owned();
        let mut bytes = vec![0; V1];
        input.read(&mut bytes)?;
        let first = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let is = |size: usize| {
            let size = size as i32;
            first == size || first == size.swap_bytes()
        };
        let version = if is(V1) {
            1
        } else if is(V2) {
            2
        } else {
            0
        };
        let within = |e: Error| Error::new(format!("error reading NIfTI file {name}: {e}"));
        let swap = first != V1 as i32 && first != V2 as i32;
        let (mut header, no_extender) = match version {
            1 => Header::version1(
                &Fields {
                    bytes: &bytes,
                    swap,
                },
                &name,
                events,
            ),
            2 => {
                bytes.resize(V2, 0);
                input.read(&mut bytes[V1..]).map_err(within)?;
                Header::version2(
                    &Fields {
                        bytes: &bytes,
                        swap,
                    },
                    &name,
                    events,
                )
            }
            _ => Err(Error::new(format!("{name} is not a valid NIfTI file"))),
        }
        .map_err(within)?;
        header.swapped = swap;
        let minimum = if version == 1 { 352 } else { 544 };
        if no_extender {
            events.warning(format!(
                "in file '{name}', vox_offset is {}, nifti standard specifies that it should be at \
                 least {minimum}, assuming malformed file with no extender",
                header.vox_offset
            ));
            return Ok(header);
        }
        let mut extender = [0; 4];
        input.read(&mut extender)?;
        if (version == 1 && extender[0] != 0) || (version == 2 && extender == [1, 0, 0, 0]) {
            let mut at: i64 = minimum;
            while at + 8 <= header.vox_offset {
                let mut b = [0; 8];
                input.read(&mut b)?;
                let fields = Fields { bytes: &b, swap };
                let (size, code) = (i64::from(fields.i32(0)), fields.i32(4));
                if size < 8 || at + size > header.vox_offset {
                    break;
                }
                let mut content = vec![0; size as usize - 8];
                input.read(&mut content)?;
                header.extensions.push((code, content));
                at += size;
            }
        }
        Ok(header)
    }

    /// How many numbers a voxel has, and the bytes of each (`getNumComponents`,
    /// `numBytesPerElem`).
    pub(crate) fn element(&self) -> (usize, usize) {
        match self.datatype {
            128 => (3, 1),
            32 => (2, 4),
            1792 => (2, 8),
            2048 => (2, 16),
            t => (1, bits(t).unwrap_or(0) as usize / 8),
        }
    }

    /// Where the data begin.
    pub(crate) fn data_offset(&self) -> i64 {
        self.vox_offset
    }

    /// The slope and the intercept of the stored values (`getDataScaling`).
    pub(crate) fn scaling(&self) -> Option<(f64, f64)> {
        let [slope, inter] = self.slope;
        let none = self.datatype == 128 || slope == 0.0 || (slope == 1.0 && inter == 0.0);
        (!none && numeric(slope) && numeric(inter)).then_some((slope, inter))
    }

    fn check_dims(dims: &[i64; 8], name: &str) -> Result<Vec<i64>, Error> {
        if !(1..=7).contains(&dims[0]) {
            return Err(Error::data_file(name, "incorrect dim[0]"));
        }
        let used = &dims[1..=dims[0] as usize];
        if let Some(i) = used.iter().position(|&d| d < 1) {
            return Err(Error::data_file(name, &format!("dim[{}] < 1", i + 1)));
        }
        Ok(used.to_vec())
    }

    fn check_type(
        datatype: i16,
        bitpix: i16,
        name: &str,
        events: &mut Events,
    ) -> Result<(), Error> {
        let bits = bits(datatype).ok_or_else(|| Error::new("incorrect nifti datatype code"))?;
        if bitpix != bits {
            events.warning(format!("datatype disagrees with bitpix in file '{name}'"));
        }
        Ok(())
    }

    fn version1(f: &Fields<'_>, name: &str, events: &mut Events) -> Result<(Header, bool), Error> {
        if f.bytes[344..348] != *b"n+1\0" {
            return Err(Error::data_file(name, "incorrect magic"));
        }
        let dims = Header::check_dims(
            &[0, 1, 2, 3, 4, 5, 6, 7].map(|i| i64::from(f.i16(40 + 2 * i))),
            name,
        )?;
        let vox_offset = f.f32(108);
        if vox_offset < 348.0 {
            return Err(Error::data_file(
                name,
                &format!("invalid vox_offset: {}", number(vox_offset)),
            ));
        }
        let datatype = f.i16(70);
        Header::check_type(datatype, f.i16(72), name, events)?;
        let header = Header {
            file: name.to_owned(),
            datatype,
            dims,
            pixdim: [0, 1, 2, 3, 4, 5, 6, 7].map(|i| f.f32(76 + 4 * i)),
            vox_offset: vox_offset as i64,
            qform_code: i32::from(f.i16(252)),
            sform_code: i32::from(f.i16(254)),
            quaternion: [0, 1, 2].map(|i| f.f32(256 + 4 * i)),
            offset: [0, 1, 2].map(|i| f.f32(268 + 4 * i)),
            srow: [0, 1, 2].map(|r| [0, 1, 2, 3].map(|i| f.f32(280 + 16 * r + 4 * i))),
            xyzt_units: i32::from(f.bytes[123].cast_signed()),
            slope: [f.f32(112), f.f32(116)],
            swapped: false,
            extensions: Vec::new(),
        };
        Ok((header, vox_offset < 352.0))
    }

    fn version2(f: &Fields<'_>, name: &str, events: &mut Events) -> Result<(Header, bool), Error> {
        if f.bytes[4..12] != *b"n+2\0\r\n\x1a\n" {
            return Err(Error::data_file(name, "incorrect magic"));
        }
        let dims = Header::check_dims(&[0, 1, 2, 3, 4, 5, 6, 7].map(|i| f.i64(16 + 8 * i)), name)?;
        let vox_offset = f.i64(168);
        if vox_offset < 544 {
            return Err(Error::data_file(name, "incorrect vox_offset"));
        }
        let datatype = f.i16(12);
        Header::check_type(datatype, f.i16(14), name, events)?;
        let header = Header {
            file: name.to_owned(),
            datatype,
            dims,
            pixdim: [0, 1, 2, 3, 4, 5, 6, 7].map(|i| f.f64(104 + 8 * i)),
            vox_offset,
            qform_code: f.i32(344),
            sform_code: f.i32(348),
            quaternion: [0, 1, 2].map(|i| f.f64(352 + 8 * i)),
            offset: [0, 1, 2].map(|i| f.f64(376 + 8 * i)),
            srow: [0, 1, 2].map(|r| [0, 1, 2, 3].map(|i| f.f64(400 + 32 * r + 8 * i))),
            xyzt_units: f.i32(500),
            slope: [f.f64(176), f.f64(184)],
            swapped: false,
            extensions: Vec::new(),
        };
        Ok((header, false))
    }

    /// `getSForm`: the matrix from indices to millimetres, from the sform, else the qform, else
    /// the voxel sizes, with Workbench's warnings about headers that contradict themselves.
    pub fn sform(&self, events: &mut Events) -> Matrix {
        let file = &self.file;
        let mut out = Matrix::IDENTITY;
        let mut qform = None;
        if self.qform_code != 0 {
            let [b, c, d] = self.quaternion.map(|v| v as f32);
            let check = b * b + c * c + d * d;
            if check <= 1.01 {
                let a = if check > 1.0 {
                    0.0
                } else {
                    (1.0f32 - check).sqrt()
                };
                let mut m = quaternion_to_matrix([a, b, c, d]);
                for row in &mut m {
                    for (v, size) in row.iter_mut().zip(&self.pixdim[1..4]) {
                        *v = (f64::from(*v) * size) as f32;
                    }
                    if self.pixdim[0] < 0.0 {
                        row[2] = -row[2];
                    }
                }
                let mut q = Matrix::IDENTITY;
                for ((row, turn), offset) in q.0.iter_mut().zip(&m).zip(&self.offset) {
                    *row = [turn[0], turn[1], turn[2], *offset as f32];
                }
                qform = Some(q);
            } else {
                events.warning(format!(
                    "found quaternion with length greater than 1 in file '{file}'"
                ));
            }
        }
        if self.sform_code != 0 {
            for (row, srow) in out.0.iter_mut().zip(&self.srow) {
                *row = srow.map(|v| v as f32);
            }
        } else if let Some(q) = qform {
            out = q;
        } else {
            events.warning(format!(
                "no sform or qform code found, using ANALYZE coordinates for file '{file}'"
            ));
            for i in 0..3 {
                out.0[i][i] = self.pixdim[i + 1] as f32;
            }
        }
        self.check_spacing(&out, qform.is_some(), events);
        match self.xyzt_units & 7 {
            1 => out = millimetres(&out, 1000.0),
            3 => out = millimetres(&out, 0.001),
            0 | 2 => {}
            _ => events.warning(format!("unrecognized spatial unit in file '{file}'")),
        }
        out
    }

    fn check_spacing(&self, sform: &Matrix, qform_good: bool, events: &mut Events) {
        let file = &self.file;
        let [i, j, k, _] = sform.columns();
        let sizes = [i, j, k].map(|v| f64::from(length(v)));
        let [i, j, k] = [i, j, k].map(|v| normalize(v).0);
        let flipped = dot(k, cross(i, j)) < 0.0;
        if qform_good && flipped != (self.pixdim[0] < 0.0) {
            events.warning(format!("sform and qform are flipped in file '{file}'"));
        }
        let plumb = (0..3).all(|j| (0..3).filter(|&i| sform.0[i][j] != 0.0).count() <= 1);
        for (size, pixdim) in sizes.into_iter().zip(&self.pixdim[1..4]) {
            let tolerance = f64::from(1.0001f32);
            if size / pixdim > tolerance || pixdim / size > tolerance {
                events.warning(format!(
                    "nontrivial mismatch between qform and sform voxel sizes in '{file}', recommend \
                     examining and copying the valid spacing info to the other"
                ));
            } else if plumb && f64::from(size as f32) != *pixdim {
                events.warning(format!(
                    "recomputed pixdim doesn't exactly match the original header in file '{file}', \
                     FSL may complain about output file(s)"
                ));
                break;
            }
        }
    }

    /// `getFSLSpace`: the matrix from indices to FLIRT's coordinates.
    pub fn fsl_space(&self, events: &mut Events) -> Result<Matrix, Error> {
        if self.dims.len() < 3 {
            return Err(Error::new(
                "NiftiHeaderIO has less than 3 dimensions, can't generate the FSL space for it",
            ));
        }
        let s = self.sform(events).0;
        let determinant =
            s[0][0] * s[1][1] * s[2][2] + s[0][1] * s[1][2] * s[2][0] + s[0][2] * s[1][0] * s[2][1]
                - s[0][2] * s[1][1] * s[2][0]
                - s[0][0] * s[1][2] * s[2][1]
                - s[0][1] * s[1][0] * s[2][2];
        let mut out = Matrix::IDENTITY;
        if determinant > 0.0 {
            out.0[0][0] = -self.pixdim[1] as f32;
            out.0[0][3] = ((self.dims[0] - 1) as f64 * self.pixdim[1]) as f32;
        } else {
            out.0[0][0] = self.pixdim[1] as f32;
        }
        out.0[1][1] = self.pixdim[2] as f32;
        out.0[2][2] = self.pixdim[3] as f32;
        Ok(match self.xyzt_units & 7 {
            1 => millimetres(&out, 1000.0),
            3 => millimetres(&out, 0.001),
            _ => out,
        })
    }
}

/// Every element but the last one times `s`.
fn millimetres(m: &Matrix, s: f32) -> Matrix {
    let mut out = m.scaled(s);
    out.0[3][3] = 1.0;
    out
}

// ---- writing -----------------------------------------------------------------------------------

/// A new volume's header (`NiftiHeader` as `VolumeFile::writeFile` fills it).
#[derive(Clone, Debug)]
pub(crate) struct NewHeader {
    dims: [i64; 3],
    pub datatype: i16,
    slope: f64,
    inter: f64,
    sform: Matrix,
    /// -1 for a left-handed grid, and the voxels' sizes.
    pixdim: [f32; 4],
    quaternion: Option<[f32; 4]>,
}

impl NewHeader {
    pub fn new(
        dims: [i64; 3],
        sform: &Matrix,
        storage: super::volume::Storage,
        events: &mut Events,
    ) -> NewHeader {
        let (slope, inter) = storage.range.map_or((1.0, 0.0), |(low, high)| {
            // (the original keeps the range in single precision)
            let [low, high] = [low, high].map(|v| f64::from(v as f32));
            scaling(storage.datatype, low, high)
        });
        // `sformToQform`
        let [i, j, k, _] = sform.columns();
        let ((i, i_size), (j, j_size), (mut k, k_size)) =
            (normalize(i), normalize(j), normalize(k));
        let mut handed = 1.0;
        if dot(k, cross(i, j)) < 0.0 {
            handed = -1.0;
            k = k.map(|v| -v);
        }
        let turn = [0, 1, 2].map(|r| [i[r], j[r], k[r]]);
        let mut quaternion = matrix_to_quaternion(turn, false);
        if quaternion.is_some() && matrix_to_quaternion(turn, true).is_none() {
            events.defect(&WB_13, "");
            if events.fix() {
                quaternion = None;
            }
        }
        NewHeader {
            dims,
            datatype: storage.datatype,
            slope,
            inter,
            sform: *sform,
            pixdim: [handed, i_size, j_size, k_size],
            quaternion,
        }
    }

    /// The slope and the intercept a stored value is to be read with (`getDataScaling`).
    pub fn scaling(&self) -> Option<(f64, f64)> {
        let none = self.slope == 0.0 || (self.slope == 1.0 && self.inter == 0.0);
        (!none && numeric(self.slope) && numeric(self.inter)).then_some((self.slope, self.inter))
    }

    /// The header, with one extension of Caret's.
    pub fn bytes(&self, extension: &[u8], events: &mut Events) -> Vec<u8> {
        if self.scaling().is_some() && ((self.datatype & 0x70) > 0 || self.datatype >= 1536) {
            events.warning("writing nifti file with scaling factor and floating point datatype");
        }
        let size = (8 + extension.len()).next_multiple_of(16);
        let first = self.dims.iter().all(|&d| d <= i64::from(i16::MAX));
        let mut h = if first {
            self.version1(V1 + 4 + size)
        } else {
            self.version2(V2 + 4 + size)
        };
        let head = h.len();
        h.extend([1, 0, 0, 0]);
        h.extend((size as i32).to_le_bytes());
        h.extend(30i32.to_le_bytes());
        h.extend(extension);
        h.resize(head + 4 + size, 0);
        h
    }

    fn qform(&self) -> (i32, [f32; 3]) {
        match self.quaternion {
            Some([_, b, c, d]) => (4, [b, c, d]),
            None => (0, [0.0; 3]),
        }
    }

    fn version1(&self, offset: usize) -> Vec<u8> {
        let mut h = vec![0; V1];
        let mut put = |at: usize, bytes: &[u8]| h[at..at + bytes.len()].copy_from_slice(bytes);
        put(0, &(V1 as i32).to_le_bytes());
        let dims = [3, self.dims[0], self.dims[1], self.dims[2], 1, 1, 1, 1];
        for (i, d) in dims.into_iter().enumerate() {
            put(40 + 2 * i, &(d as i16).to_le_bytes());
        }
        put(70, &self.datatype.to_le_bytes());
        put(72, &bits(self.datatype).unwrap_or(0).to_le_bytes());
        for i in 0..8 {
            let v = self.pixdim.get(i).copied().unwrap_or(1.0);
            put(76 + 4 * i, &v.to_le_bytes());
        }
        put(108, &(offset as f32).to_le_bytes());
        put(112, &(self.slope as f32).to_le_bytes());
        put(116, &(self.inter as f32).to_le_bytes());
        put(123, &[UNITS as u8]);
        put(148, DESCRIPTION);
        let (code, turn) = self.qform();
        put(252, &(code as i16).to_le_bytes());
        put(254, &4i16.to_le_bytes());
        for (i, turn) in turn.into_iter().enumerate() {
            put(256 + 4 * i, &turn.to_le_bytes());
            put(268 + 4 * i, &self.sform.0[i][3].to_le_bytes());
            for j in 0..4 {
                put(280 + 16 * i + 4 * j, &self.sform.0[i][j].to_le_bytes());
            }
        }
        put(344, b"n+1\0");
        h
    }

    fn version2(&self, offset: usize) -> Vec<u8> {
        let mut h = vec![0; V2];
        let mut put = |at: usize, bytes: &[u8]| h[at..at + bytes.len()].copy_from_slice(bytes);
        let wide = |v: f32| f64::from(v).to_le_bytes();
        put(0, &(V2 as i32).to_le_bytes());
        put(4, b"n+2\0\r\n\x1a\n");
        put(12, &self.datatype.to_le_bytes());
        put(14, &bits(self.datatype).unwrap_or(0).to_le_bytes());
        let dims = [3, self.dims[0], self.dims[1], self.dims[2], 1, 1, 1, 1];
        for (i, d) in dims.into_iter().enumerate() {
            put(16 + 8 * i, &d.to_le_bytes());
        }
        for i in 0..8 {
            put(
                104 + 8 * i,
                &wide(self.pixdim.get(i).copied().unwrap_or(1.0)),
            );
        }
        put(168, &(offset as i64).to_le_bytes());
        put(176, &self.slope.to_le_bytes());
        put(184, &self.inter.to_le_bytes());
        put(240, DESCRIPTION);
        let (code, turn) = self.qform();
        put(344, &code.to_le_bytes());
        put(348, &4i32.to_le_bytes());
        for (i, turn) in turn.into_iter().enumerate() {
            put(352 + 8 * i, &wide(turn));
            put(376 + 8 * i, &wide(self.sform.0[i][3]));
            for j in 0..4 {
                put(400 + 32 * i + 8 * j, &wide(self.sform.0[i][j]));
            }
        }
        put(500, &UNITS.to_le_bytes());
        h
    }
}

/// Millimetres and seconds.
const UNITS: i32 = 2 | 8;
/// `descrip`; larmorx's metadata names larmorx, the description the program whose results these are.
const DESCRIPTION: &[u8] = b"Connectome Workbench, version 2.2.1";

/// Whether a number is one in single precision (`isNumeric` takes a `float`).
fn numeric(v: f64) -> bool {
    (v as f32).is_finite()
}

/// The slope and the intercept that spread a type's range over a range of values
/// (`setDataTypeAndScaleRange`); none when they would not be numbers.
fn scaling(datatype: i16, low: f64, high: f64) -> (f64, f64) {
    let (least, most) = match datatype {
        256 => (f64::from(i8::MIN), f64::from(i8::MAX)),
        2 => (0.0, f64::from(u8::MAX)),
        4 => (f64::from(i16::MIN), f64::from(i16::MAX)),
        512 => (0.0, f64::from(u16::MAX)),
        8 => (f64::from(i32::MIN), f64::from(i32::MAX)),
        768 => (0.0, f64::from(u32::MAX)),
        1024 => (i64::MIN as f64, i64::MAX as f64),
        1280 => (0.0, u64::MAX as f64),
        16 => (f64::from(f32::MIN), f64::from(f32::MAX)),
        64 => (f64::MIN, f64::MAX),
        // `long double`'s own limits, as `double`s
        _ => (f64::NEG_INFINITY, f64::INFINITY),
    };
    let slope = (high - low) / (most - least);
    let inter = low - least * slope;
    if numeric(slope) && numeric(inter) {
        (slope, inter)
    } else {
        (1.0, 0.0)
    }
}
