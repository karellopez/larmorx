// SPDX-License-Identifier: Apache-2.0
//! NIfTI volumes: their headers and what they say of where voxels are.

use std::fs::File;
use std::io::{ErrorKind, Read};

use flate2::bufread::MultiGzDecoder;

use crate::matrix::{Matrix, handedness, of_rows};
use crate::report::{Failure, Report};

/// The data types a volume may have: code, bits of a voxel.
const TYPES: [(i16, i16); 17] = [
    (1, 1),
    (2, 8),
    (4, 16),
    (8, 32),
    (16, 32),
    (32, 64),
    (64, 64),
    (128, 24),
    (256, 8),
    (512, 16),
    (768, 32),
    (1024, 64),
    (1280, 64),
    (1536, 128),
    (1792, 128),
    (2048, 256),
    (2304, 32),
];

/// What a volume's header says.
#[derive(Clone, Debug)]
pub struct Header {
    /// The file's name as it was given.
    pub name: String,
    /// The dimensions there are.
    pub dims: Vec<i64>,
    pub datatype: i16,
    pub big_endian: bool,
    /// Where the values begin.
    pub offset: u64,
    pub slope: f64,
    pub intercept: f64,
    /// Caret's extension: the content of the first one with its code.
    pub caret: Option<Vec<u8>>,
    /// There is an extension that says it is a CIFTI file.
    pub cifti: bool,
    /// Its compressed stream ends inside its extensions.
    cut: bool,
    pixdim: [f32; 4],
    /// The voxel sizes as the header has them.
    sizes: [f64; 3],
    qform: Option<[f32; 6]>,
    sform: Option<[[f32; 4]; 3]>,
    units: u8,
}

/// Fields of a header in either byte order.
struct Fields<'a> {
    bytes: &'a [u8],
    big: bool,
}

macro_rules! field {
    ($name:ident, $t:ty) => {
        fn $name(&self, at: usize) -> $t {
            let b = self.bytes[at..at + size_of::<$t>()]
                .try_into()
                .expect("the field's size");
            if self.big {
                <$t>::from_be_bytes(b)
            } else {
                <$t>::from_le_bytes(b)
            }
        }
    };
}

impl Fields<'_> {
    field!(i16, i16);
    field!(i32, i32);
    field!(i64, i64);
    field!(f32, f32);
    field!(f64, f64);
}

/// Whether a file's name says that it is compressed.
pub fn compressed(name: &str) -> bool {
    name.ends_with(".gz")
}

/// A stream whose bytes are counted.
struct Counted<R> {
    from: R,
    done: u64,
}

/// What follows a header in its file.
pub struct Body {
    from: Counted<Box<dyn Read + Send>>,
    /// The file ended, or could not be unpacked, inside the extensions.
    broken: bool,
}

impl Body {
    /// Fills `to` with the values' next bytes; `false`: the file does not have them.
    pub fn next(&mut self, mut to: &mut [u8]) -> bool {
        while !to.is_empty() && !self.broken {
            match self.from.read(to) {
                Ok(0) => return false,
                Ok(n) => to = &mut to[n..],
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => self.broken = true,
            }
        }
        !self.broken
    }

    /// Goes on to the values, which begin at `offset`.
    pub fn values(&mut self, offset: u64) -> bool {
        let left = offset.saturating_sub(self.from.done);
        let done = std::io::copy(&mut (&mut self.from).take(left), &mut std::io::sink());
        self.broken = self.broken || done.is_err();
        !self.broken
    }
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.from.read(buf)?;
        self.done += n as u64;
        Ok(n)
    }
}

impl<R: Read> Counted<R> {
    /// Reads on to the next multiple of `n`, or to the end; `false`: the stream is broken there.
    fn finish(&mut self, n: u64) -> bool {
        let left = self.done.next_multiple_of(n) - self.done;
        std::io::copy(&mut self.take(left), &mut std::io::sink()).is_ok()
    }
}

/// As many bytes of `from` as `to` holds, or as there are; `false`: the stream is broken.
fn fill(from: &mut dyn Read, to: &mut Vec<u8>, n: usize) -> bool {
    from.take((n - to.len()) as u64).read_to_end(to).is_ok()
}

impl Header {
    /// Reads the header of the file `name`; `path`: where it is.
    pub fn read(
        name: &str,
        path: &std::path::Path,
        report: &mut Report,
    ) -> Result<Header, Failure> {
        let (mut h, body) = Header::open(name, path, report)?;
        h.leave(body);
        Ok(h)
    }

    /// Leaves the file where its reader stands.
    pub fn leave(&mut self, mut body: Body) {
        // (zlib unpacks 16 KiB at a time, and knows by then that a file is cut)
        let whole = !body.broken && body.from.finish(1 << 14);
        self.cut = !whole && compressed(&self.name);
    }

    /// Reads the header of the file `name` and its extensions, and gives what follows them.
    pub fn open(
        name: &str,
        path: &std::path::Path,
        report: &mut Report,
    ) -> Result<(Header, Body), Failure> {
        let zipped = compressed(name);
        let kind = if zipped { "compressed file" } else { "file" };
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e)
                if e.kind() == ErrorKind::NotFound
                    || e.kind() == ErrorKind::PermissionDenied
                    || name.is_empty() =>
            {
                return Err(Failure(format!(
                    "failed to open {kind} '{name}', file does not exist, or folder permissions prevent seeing it"
                )));
            }
            Err(_) => return Err(Failure(format!("failed to open {kind} '{name}'"))),
        };
        let about = file.metadata().ok();
        if about.as_ref().is_some_and(|m| m.is_dir()) {
            return Err(Failure(format!("failed to open {kind} '{name}'")));
        }
        let length = about.map_or(u64::MAX, |m| m.len());
        let mut plain = std::io::BufReader::with_capacity(1 << 15, file);
        let mut start = [0u8; 2];
        // (zlib reads files that are not compressed too)
        let unzip = zipped && {
            use std::io::BufRead;
            plain.fill_buf().is_ok_and(|b| {
                start.iter_mut().zip(b).for_each(|(s, b)| *s = *b);
                start == [0x1f, 0x8b]
            })
        };
        let mut from: Box<dyn Read + Send> = if unzip {
            Box::new(MultiGzDecoder::new(plain))
        } else {
            Box::new(plain)
        };
        let short = || {
            Failure(format!(
                "premature end of file in {}'{name}'",
                if zipped { "compressed file " } else { "" }
            ))
        };
        let mut bytes = Vec::with_capacity(544);
        fill(&mut from, &mut bytes, 4);
        if bytes.len() < 4 {
            return Err(short());
        }
        let size: [u8; 4] = bytes[..4].try_into().expect("four bytes");
        let (size, big) = match (i32::from_le_bytes(size), i32::from_be_bytes(size)) {
            (n @ (348 | 540), _) => (n as usize, false),
            (_, n @ (348 | 540)) => (n as usize, true),
            _ => {
                // (a file shorter than the smaller header ends too early first)
                fill(&mut from, &mut bytes, 348);
                return Err(if bytes.len() < 348 {
                    short()
                } else {
                    Failure(format!(
                        "error reading NIfTI file {name}: {name} is not a valid NIfTI file"
                    ))
                });
            }
        };
        fill(&mut from, &mut bytes, size);
        if bytes.len() < size {
            return Err(short());
        }
        let f = Fields { bytes: &bytes, big };
        let mut h = if size == 348 {
            Header::first(name, &f)?
        } else {
            Header::second(name, &f)?
        };
        let bits = TYPES.iter().find(|t| t.0 == h.datatype).map(|t| t.1);
        let Some(bits) = bits else {
            return Err(Failure(format!(
                "error reading NIfTI file {name}: incorrect nifti datatype code"
            )));
        };
        let said = f.i16(if size == 348 { 72 } else { 14 });
        if said != bits {
            report.warn(format!("datatype disagrees with bitpix in file '{name}'"));
        }
        if size == 348 && h.offset < 352 {
            report.warn(format!(
                "in file '{name}', vox_offset is {}, nifti standard specifies that it should be at least 352, assuming malformed file with no extender",
                h.offset
            ));
        }
        if h.datatype == 1 {
            return Err(Failure(format!(
                "file uses the binary datatype, which is unsupported: {name}"
            )));
        }
        let voxels: u128 = h.dims.iter().map(|&d| d as u128).product();
        if !unzip
            && !zipped
            && u128::from(length) < u128::from(h.offset) + voxels * bits as u128 / 8
        {
            return Err(Failure(format!("nifti file is truncated: {name}")));
        }
        let mut from = Counted {
            from,
            done: size as u64,
        };
        let broken = !h.extensions(&mut from, size as u64);
        Ok((h, Body { from, broken }))
    }

    /// Reads over the extensions; `false`: the file ends inside them.
    fn extensions(&mut self, from: &mut dyn Read, size: u64) -> bool {
        let mut some = Vec::new();
        let mut at = size + 4;
        if at > self.offset {
            return true;
        }
        if !fill(from, &mut some, 4) || some.len() < 4 {
            return false;
        }
        while some[0] != 0 && at + 8 <= self.offset {
            let mut head = Vec::new();
            if !fill(from, &mut head, 8) || head.len() < 8 {
                return false;
            }
            let f = Fields {
                bytes: &head,
                big: self.big_endian,
            };
            let n = i64::from(f.i32(0));
            if n < 8 || at + n as u64 > self.offset {
                break;
            }
            let mut content = Vec::new();
            if !fill(from, &mut content, n as usize - 8) || content.len() < n as usize - 8 {
                return false;
            }
            at += n as u64;
            match f.i32(4) {
                30 if self.caret.is_none() => self.caret = Some(content),
                32 => self.cifti = true,
                _ => {}
            }
        }
        true
    }

    /// How many voxels there are along the three axes: 1 along those the header does not have.
    pub fn grid_dims(&self) -> [usize; 3] {
        std::array::from_fn(|i| self.dims.get(i).map_or(1, |&d| d as usize))
    }

    /// Says what closing the file shows.
    pub fn close(&self, report: &mut Report) {
        if self.cut {
            report.severe(format!("error closing compressed file '{}'", self.name));
        }
    }

    /// A field that is wrong, in the reader's form.
    fn wrong(name: &str, what: &str) -> Failure {
        let Failure(form) = Failure::of_file(name, what);
        Failure(format!("error reading NIfTI file {name}: {form}"))
    }

    fn dims(name: &str, all: [i64; 8]) -> Result<Vec<i64>, Failure> {
        let n = all[0];
        if !(1..=7).contains(&n) {
            return Err(Header::wrong(name, "incorrect dim[0]"));
        }
        let dims = all[1..=n as usize].to_vec();
        match dims.iter().position(|&d| d < 1) {
            Some(i) => Err(Header::wrong(name, &format!("dim[{}] < 1", i + 1))),
            None => Ok(dims),
        }
    }

    /// A NIfTI-1 header.
    fn first(name: &str, f: &Fields) -> Result<Header, Failure> {
        if f.bytes[344..348] != *b"n+1\0" {
            return Err(Header::wrong(name, "incorrect magic"));
        }
        let dims = Header::dims(name, std::array::from_fn(|i| i64::from(f.i16(40 + 2 * i))))?;
        let offset = f.f32(108);
        if offset.is_nan() || offset < 348.0 {
            return Err(Header::wrong(
                name,
                &format!("invalid vox_offset: {}", offset as i64),
            ));
        }
        Ok(Header {
            name: name.to_owned(),
            dims,
            datatype: f.i16(70),
            big_endian: f.big,
            offset: offset as u64,
            slope: f64::from(f.f32(112)),
            intercept: f64::from(f.f32(116)),
            caret: None,
            cifti: false,
            cut: false,
            pixdim: std::array::from_fn(|i| f.f32(76 + 4 * i)),
            sizes: std::array::from_fn(|i| f64::from(f.f32(80 + 4 * i))),
            qform: (f.i16(252) != 0).then(|| std::array::from_fn(|i| f.f32(256 + 4 * i))),
            sform: (f.i16(254) != 0).then(|| {
                std::array::from_fn(|r| std::array::from_fn(|c| f.f32(280 + 16 * r + 4 * c)))
            }),
            units: f.bytes[123],
        })
    }

    /// A NIfTI-2 header.
    fn second(name: &str, f: &Fields) -> Result<Header, Failure> {
        if f.bytes[4..12] != *b"n+2\0\r\n\x1a\n" {
            return Err(Header::wrong(name, "incorrect magic"));
        }
        let dims = Header::dims(name, std::array::from_fn(|i| f.i64(16 + 8 * i)))?;
        let offset = f.i64(168);
        if offset < 544 {
            return Err(Header::wrong(name, "incorrect vox_offset"));
        }
        Ok(Header {
            name: name.to_owned(),
            dims,
            datatype: f.i16(12),
            big_endian: f.big,
            offset: offset as u64,
            slope: f.f64(176),
            intercept: f.f64(184),
            caret: None,
            cifti: false,
            cut: false,
            pixdim: std::array::from_fn(|i| f.f64(104 + 8 * i) as f32),
            sizes: std::array::from_fn(|i| f.f64(112 + 8 * i)),
            qform: (f.i32(344) != 0).then(|| std::array::from_fn(|i| f.f64(352 + 8 * i) as f32)),
            sform: (f.i32(348) != 0).then(|| {
                std::array::from_fn(|r| std::array::from_fn(|c| f.f64(400 + 32 * r + 8 * c) as f32))
            }),
            units: f.i32(500) as u8,
        })
    }

    /// The spatial unit in millimetres.
    fn unit(&self) -> f32 {
        match self.units & 7 {
            1 => 1000.0,
            3 => 0.001,
            _ => 1.0,
        }
    }

    /// The qform's rotation, its columns as long as the voxels, and its offsets; `None`: there is no
    /// quaternion.
    fn rotation(&self, report: &mut Report) -> Option<[[f32; 4]; 3]> {
        let [b, c, d, x, y, z] = self.qform?;
        let square = b * b + c * c + d * d;
        let rest = 1.0 - square;
        let a = if rest >= 0.0 {
            rest.sqrt()
        } else if square <= 1.01 {
            0.0
        } else {
            report.warn(format!(
                "found quaternion with length greater than 1 in file '{}'",
                self.name
            ));
            return None;
        };
        // (double precision, but for the square of the quaternion's length: Workbench's numbers bit for bit)
        let two = 2.0 / f64::from(a * a + b * b + c * c + d * d);
        let [a, b, c, d] = [a, b, c, d].map(f64::from);
        let sign = if self.pixdim[0] < 0.0 { -1.0 } else { 1.0 };
        let [_, i, j, k] = self.pixdim;
        let row = |r: [f64; 3], at: f32| {
            let r = r.map(|v| v as f32);
            [r[0] * i, r[1] * j, r[2] * k * sign, at]
        };
        Some([
            row(
                [
                    1.0 - two * (c * c + d * d),
                    two * (b * c - a * d),
                    two * (b * d + a * c),
                ],
                x,
            ),
            row(
                [
                    two * (b * c + a * d),
                    1.0 - two * (b * b + d * d),
                    two * (c * d - a * b),
                ],
                y,
            ),
            row(
                [
                    two * (b * d - a * c),
                    two * (c * d + a * b),
                    1.0 - two * (b * b + c * c),
                ],
                z,
            ),
        ])
    }

    /// Where the voxels are: from their indices to millimetres.
    pub fn matrix(&self, report: &mut Report) -> Matrix {
        let rows = match self.sform {
            Some(rows) => rows,
            None => self.rotation(report).unwrap_or_else(|| {
                report.warn(format!(
                    "no sform or qform code found, using ANALYZE coordinates for file '{}'",
                    self.name
                ));
                std::array::from_fn(|r| {
                    std::array::from_fn(|c| if r == c { self.pixdim[c + 1] } else { 0.0 })
                })
            }),
        };
        if self.sform.is_some() {
            self.contradictions(&of_rows(rows), report);
        }
        let unit = self.unit();
        if self.units & 7 > 3 {
            report.warn(format!("unrecognized spatial unit in file '{}'", self.name));
        }
        of_rows(rows.map(|r| r.map(|v| v * unit)))
    }

    /// Says where the header's parts do not go together; `m`: the matrix before its unit counts.
    fn contradictions(&self, m: &Matrix, report: &mut Report) {
        if self.qform.is_some() && (handedness(m) < 0.0) != (self.pixdim[0] < 0.0) {
            report.warn(format!(
                "sform and qform are flipped in file '{}'",
                self.name
            ));
        }
        let column = |c: usize| [m[0][c], m[1][c], m[2][c]];
        let along = (0..3).all(|c| column(c).iter().filter(|&&v| v != 0.0).count() == 1);
        for c in 0..3 {
            let column = column(c);
            let length = column.iter().map(|v| v * v).sum::<f32>().sqrt();
            let size = self.pixdim[c + 1];
            let ratio = length / size;
            if ratio > 1.0001 || 1.0 / ratio > 1.0001 {
                report.warn(format!(
                    "nontrivial mismatch between qform and sform voxel sizes in '{}', recommend examining and copying the valid spacing info to the other",
                    self.name
                ));
            } else if along && f64::from(length) != self.sizes[c] {
                report.warn(format!(
                    "recomputed pixdim doesn't exactly match the original header in file '{}', FSL may complain about output file(s)",
                    self.name
                ));
                break;
            }
        }
    }

    /// FLIRT's coordinates: millimetres from the first voxel, the first axis turned when the volume is
    /// right-handed; `m`: [`Header::matrix`].
    pub fn flirt(&self, m: &Matrix) -> Result<Matrix, Failure> {
        if self.dims.len() < 3 {
            return Err(Failure::new(
                "NiftiHeaderIO has less than 3 dimensions, can't generate the FSL space for it",
            ));
        }
        let unit = self.unit();
        let mut rows = [[0.0; 4]; 3];
        for (c, r) in rows.iter_mut().enumerate() {
            r[c] = self.pixdim[c + 1];
        }
        if handedness(m) > 0.0 {
            rows[0][3] = (self.dims[0] - 1) as f32 * rows[0][0];
            rows[0][0] = -rows[0][0];
        }
        Ok(of_rows(rows.map(|r| r.map(|v| v * unit))))
    }
}
