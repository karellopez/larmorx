// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Volume files as the commands write them (`VolumeFile::writeFile`): NIfTI-1, or NIfTI-2 when an
//! axis is too long for it, with Caret's extension (the date, the metadata, a palette for each map).

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use larmorx_core::defects::WB_12;
use larmorx_core::x87::F80;
use larmorx_io::znz::GzFile;

use super::metadata::MetaData;
use super::nifti::NewHeader;
use super::output;
use super::palette::Palette;
use super::xml_writer::XmlWriter;
use crate::Error;
use crate::fileinfo::check_writable;
use crate::log::Events;
use crate::space::VolumeSpace;

/// The palette of a single map of an anatomical volume.
const GRAY: &str = "Gray_Interp_Positive";
/// How many values are converted at a time.
const AT_A_TIME: usize = 1 << 16;
/// How much `gzwrite` is given at once.
const CHUNK: usize = 1 << 26;

/// A volume of one map.
#[derive(Clone, Debug)]
pub struct VolumeFile {
    /// The metadata of its extension.
    pub metadata: MetaData,
    pub(crate) space: VolumeSpace,
    values: Vec<f32>,
}

/// How a volume's values are stored (`-nifti-output-datatype`, `-nifti-output-range`).
#[derive(Clone, Copy, Debug)]
pub struct Storage {
    /// The NIfTI data type.
    pub datatype: i16,
    /// The range of values the type's own range is to hold.
    pub range: Option<(f64, f64)>,
}

impl VolumeFile {
    pub(crate) fn new(space: VolumeSpace, values: Vec<f32>) -> VolumeFile {
        VolumeFile {
            metadata: MetaData::default(),
            space,
            values,
        }
    }

    /// Writes the file.
    pub fn write(
        &self,
        dir: &Path,
        name: &str,
        storage: Storage,
        events: &mut Events,
    ) -> Result<(), Error> {
        if !(name.ends_with(".nii.gz") || name.ends_with(".nii")) {
            events.warning(format!(
                "volume file '{name}' should be saved ending in .nii.gz or .nii, other formats are \
                 not supported"
            ));
        }
        let path = check_writable(dir, name)?;
        let extension = self
            .extension(events)
            .map_err(|e| Error::new(e.to_string()))?;
        let header = NewHeader::new(self.space.dims, &self.space.sform, storage, events);
        let head = header.bytes(&extension, events);
        let compressed = name.ends_with(".gz");
        let existed = path.exists();
        let result = output::make(&path, |path| {
            if compressed {
                let failed = || io::Error::other("");
                let mut out =
                    GzFile::open(path.to_string_lossy().as_bytes(), b"wb").ok_or_else(failed)?;
                let mut put = |bytes: &[u8]| {
                    for part in bytes.chunks(CHUNK) {
                        if out.gzwrite(part) as usize != part.len() {
                            return Err(failed());
                        }
                    }
                    Ok(())
                };
                put(&head)?;
                self.put_values(&header, &mut put, events)?;
                if out.gzclose() != 0 {
                    return Err(failed());
                }
                Ok(())
            } else {
                let mut out = BufWriter::with_capacity(1 << 16, File::create(path)?);
                out.write_all(&head)?;
                self.put_values(&header, &mut |bytes| out.write_all(bytes), events)?;
                out.flush()
            }
        });
        result.map_err(|_| {
            Error::new(match (compressed, existed) {
                (true, false) => {
                    format!("failed to open compressed file '{name}', unable to create file")
                }
                (true, true) => format!("failed to open compressed file '{name}'"),
                (false, false) => format!("failed to open file '{name}', unable to create file"),
                (false, true) => format!("failed to open file '{name}' for writing"),
            })
        })
    }

    /// Caret's extension (`CaretVolumeExtension::writeAsXML`) and the zero byte behind it.
    fn extension(&self, events: &mut Events) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut xml = XmlWriter::new(&mut out);
        xml.start_document()?;
        xml.start_element("CaretExtension", &[])?;
        let now = jiff::ZonedDateTime::now()
            .strftime("%Y-%m-%dT%H:%M:%S")
            .to_string();
        xml.element_cdata("Date", &[], &now, events)?;
        if !self.metadata.is_empty() {
            self.metadata.write(&mut xml, events)?;
        }
        xml.start_element("VolumeInformation", &[("Index", "0".to_owned())])?;
        xml.start_element("StudyMetaDataLinkSet", &[])?;
        xml.end_element()?;
        xml.lines(|pad| Palette::named(GRAY).to_xml_at(pad))?;
        xml.element_cdata("VolumeType", &[], "Anatomy", events)?;
        xml.end_document()?;
        out.push(0);
        Ok(out)
    }

    /// The values in the file's type (`NiftiIO::writeData`), a part at a time.
    fn put_values(
        &self,
        header: &NewHeader,
        put: &mut dyn FnMut(&[u8]) -> io::Result<()>,
        events: &mut Events,
    ) -> io::Result<()> {
        let encode = Encoder::new(header, events.fix());
        let mut bytes = Vec::with_capacity(AT_A_TIME * 16);
        let mut undefined = 0;
        for part in self.values.chunks(AT_A_TIME) {
            bytes.clear();
            undefined += encode.put(part, &mut bytes);
            put(&bytes)?;
        }
        if undefined > 0 {
            let s = if undefined == 1 { "" } else { "s" };
            events.defect(&WB_12, format!("{undefined} value{s}"));
        }
        Ok(())
    }
}

/// Turns values into the bytes of a type (`NiftiIO::convertWrite`).
struct Encoder {
    datatype: i16,
    /// What is taken off a value and what it is then divided by.
    scaling: Option<(f64, f64)>,
    fix: bool,
}

/// A whole number's type: its size in bytes and its range.
#[derive(Clone, Copy)]
struct Whole {
    bytes: usize,
    signed: bool,
}

impl Whole {
    fn of(datatype: i16) -> Option<Whole> {
        let (bytes, signed) = match datatype {
            256 => (1, true),
            2 => (1, false),
            4 => (2, true),
            512 => (2, false),
            8 => (4, true),
            768 => (4, false),
            1024 => (8, true),
            1280 => (8, false),
            _ => return None,
        };
        Some(Whole { bytes, signed })
    }

    fn range(self) -> (i128, i128) {
        let bits = 8 * self.bytes as u32;
        if self.signed {
            (-(1 << (bits - 1)), (1 << (bits - 1)) - 1)
        } else {
            (0, (1 << bits) - 1)
        }
    }

    /// What x86-64 makes of a number the type does not hold: the conversion instruction's own
    /// answer (the smallest number of its size), cut to the type. The one for `long double` has a
    /// 16-bit form, the one for `double` begins at 32 bits.
    fn undefined(self, extended: bool, beyond: bool) -> i128 {
        match (self.bytes, self.signed) {
            (2, true) if extended => i128::from(i16::MIN),
            (1 | 2, _) | (4, false) => 0,
            (4, true) => i128::from(i32::MIN),
            (_, true) => i128::from(i64::MIN),
            // 2^64 itself, less 2^63, is beyond the instruction as well, which then counts twice
            (_, false) => {
                if beyond {
                    0
                } else {
                    1 << 63
                }
            }
        }
    }
}

impl Encoder {
    fn new(header: &NewHeader, fix: bool) -> Encoder {
        Encoder {
            datatype: header.datatype,
            scaling: header.scaling().map(|(slope, inter)| (inter, slope)),
            fix,
        }
    }

    /// Adds the bytes of `values`; how many had no defined answer.
    fn put(&self, values: &[f32], into: &mut Vec<u8>) -> usize {
        let scaled = |v: f32, (inter, slope): (f64, f64)| {
            (F80::from_f32(v) - F80::from_f64(inter)) / F80::from_f64(slope)
        };
        let mut undefined = 0;
        match (Whole::of(self.datatype), self.scaling) {
            (Some(whole), scaling) => {
                let (least, most) = whole.range();
                for &v in values {
                    // the nearest whole number, halves up; its size then decides
                    let n = match scaling {
                        Some(s) => floor(F80::from_f64(0.5) + scaled(v, s)),
                        None => Some((0.5 + f64::from(v)).floor())
                            .filter(|v| !v.is_nan())
                            .map(|v| v as i128),
                    };
                    let n = match n {
                        Some(n) if scaling.is_none() && whole.bytes == 8 && n == most + 1 => {
                            undefined += 1;
                            if self.fix {
                                most
                            } else {
                                whole.undefined(false, true)
                            }
                        }
                        Some(n) => n.clamp(least, most),
                        None => {
                            undefined += 1;
                            if self.fix {
                                0
                            } else {
                                whole.undefined(scaling.is_some(), false)
                            }
                        }
                    };
                    into.extend(&n.to_le_bytes()[..whole.bytes]);
                }
            }
            (None, Some(s)) => {
                for &v in values {
                    let v = scaled(v, s);
                    match self.datatype {
                        16 => into.extend(v.to_f32().to_le_bytes()),
                        64 => into.extend(v.to_f64().to_le_bytes()),
                        _ => extend_f80(into, v),
                    }
                }
            }
            (None, None) => match self.datatype {
                16 => into.extend(values.iter().flat_map(|v| v.to_le_bytes())),
                64 => into.extend(values.iter().flat_map(|&v| f64::from(v).to_le_bytes())),
                _ => values
                    .iter()
                    .for_each(|&v| extend_f80(into, F80::from_f32(v))),
            },
        }
        undefined
    }
}

/// `FLOAT128` is C's `long double`: x86's 80 bits and six bytes of nothing.
fn extend_f80(into: &mut Vec<u8>, v: F80) {
    into.extend(v.to_le_bytes());
    into.extend([0; 6]);
}

/// The largest whole number not above `v`, far ones at the ends of what `i128` holds here; `None`
/// for NaN.
fn floor(v: F80) -> Option<i128> {
    if v.is_nan() {
        return None;
    }
    match v.trunc_to_i64_checked() {
        Some(n) => {
            let below = F80::from_i64(n) > v;
            Some(i128::from(n) - i128::from(below))
        }
        // beyond 64 bits (or an unsigned 64-bit number): whole already
        None if v > F80::from_i64(0) => {
            let half = F80::from_u64(1 << 63);
            Some(match (v - half).trunc_to_i64_checked() {
                Some(n) => i128::from(n) + (1 << 63),
                None => 1 << 100,
            })
        }
        None => Some(-(1 << 100)),
    }
}
