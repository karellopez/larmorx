// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The header of a NIfTI-1 or NIfTI-2 volume (`NiftiHeader`, `NiftiIO`, `CaretBinaryFile`).

use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::Path;

use flate2::read::MultiGzDecoder;

use crate::Error;
use crate::log::Events;
use crate::maths::{Matrix, cross, dot, length, normalize, quaternion_to_matrix};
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

/// A volume file being read, compressed when its name ends in `.gz`.
struct Input {
    name: String,
    compressed: bool,
    reader: Box<dyn Read>,
}

impl Input {
    fn open(dir: &Path, name: &str) -> Result<Input, Error> {
        let path = dir.join(name);
        let compressed = name.ends_with(".gz");
        let what = if compressed {
            "compressed file"
        } else {
            "file"
        };
        let file = match File::open(&path) {
            Ok(f) if compressed || !path.is_dir() => f,
            _ if fs::metadata(&path).is_err() => {
                return Err(Error::new(format!(
                    "failed to open {what} '{name}', file does not exist, or folder permissions \
                     prevent seeing it"
                )));
            }
            _ => return Err(Error::new(format!("failed to open {what} '{name}'"))),
        };
        let mut file = BufReader::new(file);
        let reader: Box<dyn Read> = if compressed {
            // zlib's reader passes a file that is not compressed through
            let mut magic = [0; 2];
            let n = read_all(&mut file, &mut magic).unwrap_or(0);
            let whole = io::Cursor::new(magic[..n].to_vec()).chain(file);
            if magic == [0x1f, 0x8b] {
                Box::new(MultiGzDecoder::new(whole))
            } else {
                Box::new(whole)
            }
        } else {
            Box::new(file)
        };
        Ok(Input {
            name: name.to_owned(),
            compressed,
            reader,
        })
    }

    fn read(&mut self, into: &mut [u8]) -> Result<(), Error> {
        let what = if self.compressed {
            "compressed file"
        } else {
            "file"
        };
        match read_all(&mut self.reader, into) {
            Ok(n) if n == into.len() => Ok(()),
            Ok(_) => Err(Error::new(if self.compressed {
                format!("premature end of file in compressed file '{}'", self.name)
            } else {
                format!("premature end of file in '{}'", self.name)
            })),
            Err(_) => Err(Error::new(format!(
                "error while reading {what} '{}'",
                self.name
            ))),
        }
    }
}

/// Fills as much of `into` as the file has.
fn read_all(reader: &mut dyn Read, into: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < into.len() {
        match reader.read(&mut into[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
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
    /// Opens a volume and reads its header (`NiftiIO::openRead`).
    pub fn open(dir: &Path, name: &str, events: &mut Events) -> Result<Header, Error> {
        let mut input = Input::open(dir, name)?;
        let header = Header::read(&mut input, events)?;
        if header.datatype == 1 {
            return Err(Error::new(format!(
                "file uses the binary datatype, which is unsupported: {name}"
            )));
        }
        if !input.compressed
            && let Ok(meta) = fs::metadata(dir.join(name))
        {
            let (components, size) = match header.datatype {
                128 => (3, 1),
                32 => (2, 4),
                1792 => (2, 8),
                2048 => (2, 16),
                t => (1, i64::from(bits(t).unwrap_or(0) / 8)),
            };
            let count = header
                .dims
                .iter()
                .fold(components, |n: i64, &d| n.wrapping_mul(d));
            let needed = header.vox_offset.wrapping_add(count.wrapping_mul(size));
            if (meta.len() as i64) < needed {
                return Err(Error::new(format!("nifti file is truncated: {name}")));
            }
        }
        Ok(header)
    }

    fn read(input: &mut Input, events: &mut Events) -> Result<Header, Error> {
        let name = input.name.clone();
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
        let (header, no_extender) = match version {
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
                let size = i64::from(Fields { bytes: &b, swap }.i32(0));
                if size < 8 || at + size > header.vox_offset {
                    break;
                }
                let mut skipped = vec![0; size as usize - 8];
                input.read(&mut skipped)?;
                at += size;
            }
        }
        Ok(header)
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
                for i in 0..3 {
                    q.0[i][..3].copy_from_slice(&m[i]);
                    q.0[i][3] = self.offset[i] as f32;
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
