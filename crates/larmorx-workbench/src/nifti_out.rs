// SPDX-License-Identifier: Apache-2.0
//! NIfTI volumes written as Workbench writes them (`specs/wb-command.md` §9.3): a header of their own, Caret's
//! extension, and the values in the type and the range that are asked for.

use std::io::{self, Write};

use larmorx_core::defects;
use larmorx_core::x87::F80;
use rayon::prelude::*;

use crate::deflate::{Numbers, PIECE, deflate, pieces};
use crate::gifti::write_metadata;
use crate::metadata::Metadata;
use crate::palette::Palette;
use crate::report::Report;
use crate::volume::Grid;

/// A type's word, NIfTI's code, bytes of a value, the least and the greatest whole number.
pub type Kind = (&'static str, i16, usize, Option<(i128, i128)>);

/// The types a volume can be written in.
pub const TYPES: [Kind; 11] = [
    ("INT8", 256, 1, Some((-(1 << 7), (1 << 7) - 1))),
    ("UINT8", 2, 1, Some((0, (1 << 8) - 1))),
    ("INT16", 4, 2, Some((-(1 << 15), (1 << 15) - 1))),
    ("UINT16", 512, 2, Some((0, (1 << 16) - 1))),
    ("INT32", 8, 4, Some((-(1 << 31), (1 << 31) - 1))),
    ("UINT32", 768, 4, Some((0, (1 << 32) - 1))),
    ("INT64", 1024, 8, Some((-(1 << 63), (1 << 63) - 1))),
    ("UINT64", 1280, 8, Some((0, (1 << 64) - 1))),
    ("FLOAT32", 16, 4, None),
    ("FLOAT64", 64, 8, None),
    ("FLOAT128", 1536, 16, None),
];

/// How values are stored.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stored {
    /// One of [`TYPES`]'s words; `None`: `FLOAT32`.
    pub datatype: Option<&'static str>,
    /// What the type's whole range stands for.
    pub range: Option<(f64, f64)>,
}

impl Stored {
    /// Whether two values are written as different ones.
    pub fn apart(self, a: f32, b: f32, fix: bool) -> bool {
        let written = |v: f32| {
            let mut out = Vec::new();
            numbers(&[v], self, scale(self).2, fix, &mut out);
            out
        };
        a.to_bits() != b.to_bits() && written(a) != written(b)
    }
}

/// Slope and intercept, in double precision as Workbench has them (observed: a value that falls between two
/// whole numbers tells).
#[derive(Clone, Copy)]
struct Scale {
    slope: f64,
    intercept: f64,
}

impl Scale {
    fn stored(self, v: f32) -> F80 {
        (F80::from(v) - F80::from(self.intercept)) / F80::from(self.slope)
    }
}

/// The slope and the intercept that the header gets, and the scale when it counts.
fn scale(stored: Stored) -> (f32, f32, Option<Scale>) {
    let without = (1.0, 0.0, None);
    let Some((low, high)) = stored.range.map(|r| (r.0 as f32, r.1 as f32)) else {
        return without;
    };
    let (low, high) = (f64::from(low), f64::from(high));
    let (least, most) = match kind(stored) {
        (_, _, _, Some((a, b))) => (a as f64, b as f64),
        ("FLOAT32", ..) => (f64::from(f32::MIN), f64::from(f32::MAX)),
        ("FLOAT64", ..) => (f64::MIN, f64::MAX),
        _ => return without,
    };
    // (the range of a double is no double: the slope is 0 then, and the intercept has no effect)
    let slope = (high - low) / (most - least);
    let intercept = low - slope * least;
    let header = (slope as f32, intercept as f32);
    if !header.0.is_finite() || !header.1.is_finite() {
        return without;
    }
    let counts = slope != 0.0 && (slope, intercept) != (1.0, 0.0);
    (
        header.0,
        header.1,
        counts.then_some(Scale { slope, intercept }),
    )
}

fn kind(stored: Stored) -> (&'static str, i16, usize, Option<(i128, i128)>) {
    let word = stored.datatype.unwrap_or("FLOAT32");
    TYPES.into_iter().find(|t| t.0 == word).unwrap_or(TYPES[8])
}

/// The rotation of a grid as a quaternion's b, c and d, and whether the third axis is turned; none where the
/// axes are not at right angles (`reproduce`: angles above 90 degrees are not seen, WB-13).
fn rotation(grid: &Grid, sizes: [f32; 3], report: &mut Report) -> Option<([f32; 3], bool)> {
    let column = |c: usize| -> [f64; 3] {
        std::array::from_fn(|r| f64::from(grid.matrix[r][c]) / f64::from(sizes[c]))
    };
    let mut m = [column(0), column(1), column(2)];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = [
        m[0][1] * m[1][2] - m[0][2] * m[1][1],
        m[0][2] * m[1][0] - m[0][0] * m[1][2],
        m[0][0] * m[1][1] - m[0][1] * m[1][0],
    ];
    let volume = dot(cross, m[2]);
    let left = volume < 0.0;
    if left {
        m[2] = m[2].map(|v| -v);
    }
    // (with the third axis turned: which angles count as obtuse hangs on it)
    let products = [dot(m[0], m[1]), dot(m[0], m[2]), dot(m[1], m[2])];
    // (an axis without a length has no angle; a lean box of less than nine tenths is refused by itself: observed,
    // `qforms.py`)
    if products.iter().any(|&p| p > 1e-4 || p.is_nan()) || volume.abs() < 0.9 {
        return None;
    }
    if products.iter().any(|&p| p < -1e-4) {
        report.defect(
            &defects::WB_13,
            "a volume whose axes are not at right angles was written without a qform",
        );
        if report.fix() {
            return None;
        }
    }
    let at = |r: usize, c: usize| m[c][r];
    let trace = at(0, 0) + at(1, 1) + at(2, 2);
    let q = if trace > 0.0 {
        let s = 2.0 * (trace + 1.0).sqrt();
        [
            (at(2, 1) - at(1, 2)) / s,
            (at(0, 2) - at(2, 0)) / s,
            (at(1, 0) - at(0, 1)) / s,
            s / 4.0,
        ]
    } else {
        // the largest of the three first, of equal ones the first one (which one tells where the axes are not quite at right angles:
        // observed with WB-13)
        let i = if at(0, 0) >= at(1, 1) && at(0, 0) >= at(2, 2) {
            0
        } else if at(1, 1) >= at(2, 2) {
            1
        } else {
            2
        };
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let s = 2.0 * (1.0 + at(i, i) - at(j, j) - at(k, k)).sqrt();
        let mut q = [0.0; 4];
        q[i] = s / 4.0;
        q[j] = (at(i, j) + at(j, i)) / s;
        q[k] = (at(i, k) + at(k, i)) / s;
        q[3] = (at(k, j) - at(j, k)) / s;
        q
    };
    let sign = if q[3] < 0.0 { -1.0 } else { 1.0 };
    Some(([q[0], q[1], q[2]].map(|v| (v * sign) as f32), left))
}

/// The header of a volume of one map, `offset`: where its values begin.
fn header(
    grid: &Grid,
    stored: Stored,
    offset: usize,
    first: bool,
    scaling: (f32, f32, Option<Scale>),
    report: &mut Report,
) -> Vec<u8> {
    let (_, code, size, _) = kind(stored);
    let sizes: [f32; 3] = std::array::from_fn(|c| {
        let v: [f64; 3] = std::array::from_fn(|r| f64::from(grid.matrix[r][c]));
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() as f32
    });
    let turned = rotation(grid, sizes, report);
    let mut pixdim = [1.0f32; 8];
    pixdim[1..4].copy_from_slice(&sizes);
    if turned.is_some_and(|t| t.1) {
        pixdim[0] = -1.0;
    }
    let at: [f32; 3] = std::array::from_fn(|r| grid.matrix[r][3]);
    let mut place = [0.0f32; 6];
    if let Some((q, _)) = turned {
        place[..3].copy_from_slice(&q);
    }
    place[3..].copy_from_slice(&at);
    let codes = [if turned.is_some() { 4 } else { 0 }, 4];
    let mut dims = [1i64; 8];
    dims[0] = 3;
    for (d, &n) in dims[1..].iter_mut().zip(&grid.dims) {
        *d = n as i64;
    }
    let about = b"Connectome Workbench, version 2.2.1";
    let mut h = vec![0u8; if first { 348 } else { 540 }];
    let mut put = |at: usize, bytes: &[u8]| h[at..at + bytes.len()].copy_from_slice(bytes);
    if first {
        put(0, &348i32.to_le_bytes());
        for (i, &d) in dims.iter().enumerate() {
            put(40 + 2 * i, &(d as i16).to_le_bytes());
            put(76 + 4 * i, &pixdim[i].to_le_bytes());
        }
        put(70, &code.to_le_bytes());
        put(72, &(8 * size as i16).to_le_bytes());
        put(108, &(offset as f32).to_le_bytes());
        put(112, &scaling.0.to_le_bytes());
        put(116, &scaling.1.to_le_bytes());
        put(123, &[10]);
        put(148, about);
        for (i, c) in codes.iter().enumerate() {
            put(252 + 2 * i, &(*c as i16).to_le_bytes());
        }
        for (i, v) in place.iter().enumerate() {
            put(256 + 4 * i, &v.to_le_bytes());
        }
        for (i, v) in grid.matrix[..3].as_flattened().iter().enumerate() {
            put(280 + 4 * i, &v.to_le_bytes());
        }
        put(344, b"n+1\0");
    } else {
        put(0, &540i32.to_le_bytes());
        put(4, b"n+2\0\r\n\x1a\n");
        put(12, &code.to_le_bytes());
        put(14, &(8 * size as i16).to_le_bytes());
        for (i, &d) in dims.iter().enumerate() {
            put(16 + 8 * i, &d.to_le_bytes());
            put(104 + 8 * i, &f64::from(pixdim[i]).to_le_bytes());
        }
        put(168, &(offset as i64).to_le_bytes());
        put(176, &f64::from(scaling.0).to_le_bytes());
        put(184, &f64::from(scaling.1).to_le_bytes());
        put(240, about);
        for (i, c) in codes.iter().enumerate() {
            put(344 + 4 * i, &i32::to_le_bytes(*c));
        }
        for (i, v) in place.iter().enumerate() {
            put(352 + 8 * i, &f64::from(*v).to_le_bytes());
        }
        for (i, v) in grid.matrix[..3].as_flattened().iter().enumerate() {
            put(400 + 8 * i, &f64::from(*v).to_le_bytes());
        }
        put(500, &10i32.to_le_bytes());
    }
    h
}

/// Caret's extension for a volume of one map, with the four bytes before the extensions.
fn extension(metadata: &Metadata, date: &str, report: &mut Report) -> Vec<u8> {
    let mut text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CaretExtension>\n   <Date><![CDATA[{date}]]></Date>\n"
    );
    if !metadata.is_empty() {
        write_metadata(metadata, 1, &mut text, report);
    }
    text.push_str("   <VolumeInformation Index=\"0\">\n      <StudyMetaDataLinkSet>\n      </StudyMetaDataLinkSet>\n");
    for line in Palette::default()
        .named("Gray_Interp_Positive")
        .text()
        .lines()
    {
        text.push_str(&format!("      {line}\n"));
    }
    text.push_str("      <VolumeType><![CDATA[Anatomy]]></VolumeType>\n   </VolumeInformation>\n</CaretExtension>\n");
    let size = (text.len() + 1 + 8).next_multiple_of(16);
    let mut out = vec![1, 0, 0, 0];
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&30i32.to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out.resize(4 + size, 0);
    out
}

/// Values as they are stored; `true`: a number that the type has not is among them (WB-12).
fn numbers(
    values: &[f32],
    stored: Stored,
    scale: Option<Scale>,
    fix: bool,
    out: &mut Vec<u8>,
) -> bool {
    let (word, _, size, whole) = kind(stored);
    out.clear();
    let Some((least, most)) = whole else {
        match (word, scale) {
            ("FLOAT32", None) => out.extend_from_slice(bytemuck::cast_slice(values)),
            ("FLOAT32", Some(s)) => values
                .iter()
                .for_each(|&v| out.extend_from_slice(&s.stored(v).to_f32().to_le_bytes())),
            ("FLOAT64", _) => values
                .iter()
                .for_each(|&v| out.extend_from_slice(&f64::from(v).to_le_bytes())),
            _ => values.iter().for_each(|&v| {
                out.extend_from_slice(&F80::from(v).to_le_bytes());
                out.extend_from_slice(&[0; 6]);
            }),
        }
        return false;
    };
    let mut odd = false;
    for &v in values {
        let x = match scale {
            None => f64::from(v),
            Some(s) => s.stored(v).to_f64(),
        };
        let x = (x + 0.5).floor();
        // (the greatest numbers of the 64-bit types are no double: the next one above them passes the check)
        let above = most as f64;
        let mut n = if x.is_nan() {
            0
        } else if x >= above {
            most
        } else if x <= least as f64 {
            least
        } else {
            x as i128
        };
        if (x.is_nan() && size >= 4 && word != "UINT32")
            || (size == 8 && x == above && scale.is_none())
        {
            odd = true;
            if !fix {
                n = match (word, x.is_nan()) {
                    ("INT32", _) => -(1 << 31),
                    ("INT64", _) => -(1 << 63),
                    (_, true) => 1 << 63,
                    _ => 0,
                };
            }
        }
        out.extend_from_slice(&n.to_le_bytes()[..size]);
    }
    odd
}

/// A volume of one map that is written.
pub struct Output<'a> {
    pub grid: &'a Grid,
    pub stored: Stored,
    /// The file's entries.
    pub metadata: &'a Metadata,
    /// When it is written.
    pub date: &'a str,
    pub zipped: bool,
}

impl Output<'_> {
    pub fn write(
        &self,
        file: &mut dyn Write,
        values: &[f32],
        report: &mut Report,
    ) -> io::Result<()> {
        let &Output {
            grid,
            stored,
            metadata,
            date,
            zipped,
        } = self;
        let (_, _, size, whole) = kind(stored);
        let scaling = scale(stored);
        if scaling.2.is_some() && whole.is_none() {
            report.warn("writing nifti file with scaling factor and floating point datatype");
        }
        let first = grid.dims.iter().all(|&d| d <= 32767);
        let extension = extension(metadata, date, report);
        let length = if first { 348 } else { 540 };
        let offset = length + extension.len();
        let mut start = header(grid, stored, offset, first, scaling, report);
        start.extend_from_slice(&extension);
        let fix = report.fix();
        let some = PIECE / size;
        let work = pieces(values.len() * size);
        let mut crc = crc32fast::Hasher::new();
        let mut total = start.len() as u64;
        if zipped {
            file.write_all(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3])?;
            crc.update(&start);
            let mut z = Vec::new();
            deflate(&start, Numbers::Real, values.is_empty(), &mut z);
            start = z;
        }
        file.write_all(&start)?;
        let mut odd = false;
        for batch in (0..work)
            .collect::<Vec<_>>()
            .chunks(2 * rayon::current_num_threads().max(1))
        {
            let done: Vec<(Vec<u8>, crc32fast::Hasher, bool, usize)> = batch
                .par_iter()
                .map(|&i| {
                    let part = &values[i * some..((i + 1) * some).min(values.len())];
                    let mut bytes = Vec::with_capacity(part.len() * size);
                    let odd = numbers(part, stored, scaling.2, fix, &mut bytes);
                    let n = bytes.len();
                    let mut own = crc32fast::Hasher::new();
                    if zipped {
                        own.update(&bytes);
                        let mut z = Vec::with_capacity(n / 8 * 7 + 1024);
                        deflate(&bytes, Numbers::Real, i + 1 == work, &mut z);
                        bytes = z;
                    }
                    (bytes, own, odd, n)
                })
                .collect();
            for (bytes, own, some_odd, n) in done {
                file.write_all(&bytes)?;
                crc.combine(&own);
                total += n as u64;
                odd |= some_odd;
            }
        }
        if zipped {
            file.write_all(&crc.finalize().to_le_bytes())?;
            file.write_all(&(total as u32).to_le_bytes())?;
        }
        if odd {
            report.defect(
                &defects::WB_12,
                "values that the type of the output does not have were written",
            );
        }
        Ok(())
    }
}
