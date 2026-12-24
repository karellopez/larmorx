// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! GIFTI files as Workbench reads and writes them (`GiftiFile`, `GiftiFileSaxReader`,
//! `GiftiFileWriter`).

use std::io::{self, Write};
use std::path::Path;

use larmorx_core::defects::WB_07;
use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use super::array::{DATA_TYPES, DataArray, Description, Encoding, INTENTS, POINTSET};
use super::hierarchy::{ENTRY, Hierarchy};
use super::labels::{LabelTable, LabelTableReader};
use super::metadata::{MetaData, MetaDataReader};
use super::output;
use super::xml_writer::XmlWriter;
use crate::Error;
use crate::fileinfo::{check_readable, check_writable, path_name};
use crate::log::Events;
use crate::qt::number::{number, to_f32, to_i32, to_i64};
use crate::qt::qxml::{Attributes, Handler, parse_file};

/// A GIFTI file in memory.
#[derive(Clone, Debug, Default)]
pub struct GiftiFile {
    /// The file's metadata.
    pub metadata: MetaData,
    /// The label table.
    pub labels: LabelTable,
    /// The arrays, in the file's order.
    pub arrays: Vec<DataArray>,
    /// The hierarchy of the labels.
    pub(crate) hierarchy: Hierarchy,
}

impl GiftiFile {
    /// Reads a file (`checkFileReadability`, then `GiftiFile::readFile`).
    pub fn read(dir: &Path, name: &str, events: &mut Events) -> Result<GiftiFile, Error> {
        let path = check_readable(dir, name)?;
        let invalid = |message: &str| {
            Error::data_file(name, &format!("File is not a valid GIFTI file: {message}"))
        };
        let mut file = std::fs::File::open(&path)
            .map_err(|_| invalid(&format!("Unable to open file {name}")))?;
        let mut reader = Reader {
            file: GiftiFile::default(),
            state: State::None,
            stack: vec![State::None],
            text: String::new(),
            metadata: None,
            labels: None,
            array: None,
            folder: absolute_folder(dir, name),
            events,
        };
        parse_file(&mut file, &mut reader).map_err(|m| invalid(&m))?;
        let mut gifti = reader.file;
        for (i, a) in gifti.arrays.iter_mut().enumerate() {
            if a.name().is_empty() {
                a.metadata.set("Name", format!("#{}", i + 1));
            }
        }
        if let Some(text) = gifti.metadata.find(ENTRY) {
            match Hierarchy::read(text) {
                Ok(hierarchy) => gifti.hierarchy = hierarchy,
                Err(e) => events.warning(format!("error parsing hierarchy metadata: {e}")),
            }
        }
        Ok(gifti)
    }

    /// Writes the file: its arrays compressed by zlib, in base64. `threads` arrays are compressed at
    /// a time; the file is the same for any number.
    pub fn write(
        &mut self,
        dir: &Path,
        name: &str,
        threads: usize,
        events: &mut Events,
    ) -> Result<(), Error> {
        check_writable(dir, name)?;
        // WB-07: the file Workbench creates has '_' for every character that is not ASCII, and none
        // after the last one that is
        let mut target = name.to_owned();
        if name.bytes().any(|b| !(32..=126).contains(&b)) {
            let mut ascii: Vec<u8> = name
                .bytes()
                .map(|b| {
                    if b == b'\n' || (32..=126).contains(&b) {
                        b
                    } else {
                        b'_'
                    }
                })
                .collect();
            let last = name
                .bytes()
                .rposition(|b| b == b'\n' || (32..=126).contains(&b));
            ascii.truncate(last.map_or(0, |k| k + 1));
            let ascii = String::from_utf8_lossy(&ascii).into_owned();
            events.defect(&WB_07, format!("'{name}' became '{ascii}'"));
            if !events.fix() {
                let _ = std::fs::remove_file(dir.join(name));
                target = ascii;
            }
        }
        for a in &mut self.arrays {
            if let Some(p) = &a.palette {
                a.metadata.set("PaletteColorMapping", p.to_xml());
            }
        }
        let this = &*self;
        output::write(&dir.join(&target), |out| {
            this.write_xml(out, threads, events)
        })
        .map_err(|_| Error::data_file(name, &format!("Unable to open {name} for writing.")))
    }

    fn write_xml(
        &self,
        out: &mut dyn Write,
        threads: usize,
        events: &mut Events,
    ) -> io::Result<()> {
        {
            let mut xml = XmlWriter::new(out);
            xml.start_document()?;
            xml.start_element(
                "GIFTI",
                &[
                    (
                        "xmlns:xsi",
                        "http://www.w3.org/2001/XMLSchema-instance".to_owned(),
                    ),
                    (
                        "xsi:noNamespaceSchemaLocation",
                        "http://brainvis.wustl.edu/caret6/xml_schemas/GIFTI_Caret.xsd".to_owned(),
                    ),
                    ("Version", "1".to_owned()),
                    ("NumberOfDataArrays", self.arrays.len().to_string()),
                ],
            )?;
            // the entry about the labels' hierarchy is made anew; with one, the table comes first
            let without = self.hierarchy.is_empty();
            let changed = (!without || self.metadata.find(ENTRY).is_some()).then(|| {
                let mut metadata = self.metadata.clone();
                if without {
                    metadata.remove(ENTRY);
                } else {
                    metadata.set(ENTRY, self.hierarchy.to_xml());
                }
                metadata
            });
            let metadata = changed.as_ref().unwrap_or(&self.metadata);
            if !without {
                self.labels.write(&mut xml, events)?;
            }
            if !metadata.is_empty() {
                metadata.write(&mut xml, events)?;
            }
            if without {
                self.labels.write(&mut xml, events)?;
            }
        }
        let threads = resolve_threads(threads);
        for some in self.arrays.chunks(threads) {
            let encoded: Vec<Vec<u8>> = if threads == 1 || some.len() == 1 {
                some.iter().map(DataArray::encoded).collect()
            } else {
                with_threads(threads, || {
                    some.par_iter().map(DataArray::encoded).collect()
                })
                .map_err(io::Error::other)?
            };
            for (a, data) in some.iter().zip(encoded) {
                if a.rows() > 0 {
                    write_array(a, &data, out, events)?;
                }
            }
        }
        out.write_all(b"</GIFTI>\n")
    }
}

/// The `DataArray` element, at the outermost level (`GiftiDataArray::writeAsXML`).
fn write_array(
    a: &DataArray,
    data: &[u8],
    out: &mut dyn Write,
    events: &mut Events,
) -> io::Result<()> {
    let mut xml = XmlWriter::new(out);
    xml.start_element("DataArray", &a.attributes(events))?;
    a.metadata.write(&mut xml, events)?;
    if a.intent == POINTSET {
        // always the identity, whatever matrix the file had
        xml.start_element("CoordinateSystemTransformMatrix", &[])?;
        for tag in ["DataSpace", "TransformedSpace"] {
            xml.element_cdata(tag, &[], "NIFTI_XFORM_TALAIRACH", events)?;
        }
        xml.start_element("MatrixData", &[])?;
        for i in 0..4 {
            xml.indentation()?;
            for j in 0..4 {
                xml.characters(if i == j { "1 " } else { "0 " }, events)?;
            }
            xml.characters("\n", events)?;
        }
        xml.end_element()?;
        xml.end_element()?;
    }
    xml.element("Data", data)?;
    xml.end_document()
}

/// The folder external files are looked for in, with Qt's `/` and no `.` or `..` parts.
fn absolute_folder(dir: &Path, name: &str) -> String {
    dir.join(path_name(name)).to_string_lossy().into_owned()
}

/// A path without its `.` and `..` parts (`QDir::cleanPath`).
fn clean(path: &str) -> String {
    let path = if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_owned()
    };
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            _ => parts.push(p),
        }
    }
    let root = if path.starts_with('/') { "/" } else { "" };
    format!("{root}{}", parts.join("/"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    Gifti,
    MetaData,
    LabelTable,
    DataArray,
    Data,
    Matrix,
    MatrixPart(&'static str),
}

/// The reader of a whole file (`GiftiFileSaxReader`).
struct Reader<'e> {
    file: GiftiFile,
    state: State,
    stack: Vec<State>,
    text: String,
    metadata: Option<MetaDataReader>,
    labels: Option<LabelTableReader>,
    array: Option<(DataArray, Description, bool)>,
    folder: String,
    events: &'e mut Events,
}

fn no_children(parent: &str, name: &str) -> String {
    format!("{parent} has child \"{name}\" but should not have any child nodes")
}

impl Reader<'_> {
    fn check_version(attributes: &Attributes) -> Result<(), String> {
        let version = match attributes.get("Version") {
            None => 0.0,
            Some(v) => to_f32(v).ok_or_else(|| {
                format!("float required for XML attribute Version, got '{v}' instead")
            })?,
        };
        if version > 1.0 {
            return Err(format!(
                "File version is {} but this Caret does not support versions newer than 1.\nYou \
                 may need a newer version of Caret.",
                number(f64::from(version))
            ));
        }
        if version < 1.0 {
            return Err(format!(
                "File version is {} but this Caret does not support versions before 1.0",
                number(f64::from(version))
            ));
        }
        Ok(())
    }

    /// `createDataArray`: the attributes, each checked in this order.
    fn describe(&self, attributes: &Attributes) -> Result<Description, String> {
        let required = |name: &str| -> Result<&str, String> {
            match attributes.value(name) {
                "" => Err(format!("Required attribute {name} not found for DataArray")),
                v => Ok(v),
            }
        };
        let invalid = |name: &str, value: &str| format!("Attribute {name}is invalid: {value}");
        let intent = required("Intent")?;
        let intent = INTENTS
            .iter()
            .find(|n| **n == intent)
            .ok_or_else(|| format!("Intent name invalid: {intent}"))?;
        let name = required("DataType")?;
        let data_type = DATA_TYPES
            .iter()
            .find(|n| **n == name)
            .ok_or_else(|| invalid("DataType", name))?;
        let name = required("Encoding")?;
        let encoding = Encoding::from_name(name).ok_or_else(|| invalid("Encoding", name))?;
        let mut external_file = attributes.value("ExternalFileName").to_owned();
        if !Path::new(&external_file).is_absolute() {
            external_file = clean(&format!("{}/{external_file}", self.folder));
        }
        let mut external_offset = 0;
        if encoding == Encoding::External {
            let offset = attributes.value("ExternalFileOffset");
            external_offset = to_i64(offset)
                .ok_or_else(|| format!("File Offset is not an integer ({offset})"))?;
        }
        let endian = required("Endian")?;
        let big_endian = match endian {
            "BigEndian" => true,
            "LittleEndian" => false,
            _ => return Err(invalid("Endian", endian)),
        };
        let count = to_i32(required("Dimensionality")?).unwrap_or(0);
        let mut dims = Vec::new();
        for i in 0..count {
            let v = attributes.value(&format!("Dim{i}"));
            if v.is_empty() {
                return Err(format!("Required dimension Dim{i} not found for DataArray"));
            }
            dims.push(i64::from(to_i32(v).unwrap_or(0)));
        }
        let order = required("ArrayIndexingOrder")?;
        let column_major = match order {
            "ColumnMajorOrder" => true,
            "RowMajorOrder" => false,
            _ => return Err(invalid("ArrayIndexingOrder", order)),
        };
        Ok(Description {
            intent,
            data_type,
            encoding,
            external_file,
            external_offset,
            big_endian,
            column_major,
            dims,
        })
    }

    fn read_values(&mut self) -> Result<(), String> {
        let text = std::mem::take(&mut self.text);
        if let Some((array, description, done)) = &mut self.array {
            *done = true;
            array.read(&text, description, self.events)?;
        }
        Ok(())
    }
}

impl Handler for Reader<'_> {
    fn start_element(&mut self, name: &str, attributes: &Attributes) -> Result<(), String> {
        let previous = self.state;
        match (self.state, name) {
            (State::None, "GIFTI") => {
                self.state = State::Gifti;
                Self::check_version(attributes)?;
            }
            (State::None, _) => {
                return Err(format!("Root element is \"{name}\" but should be GIFTI"));
            }
            (State::Gifti | State::DataArray, "MetaData") => {
                self.state = State::MetaData;
                let mut reader = MetaDataReader::default();
                reader.start(name, attributes)?;
                self.metadata = Some(reader);
            }
            (State::Gifti, "DataArray") => {
                self.state = State::DataArray;
                let d = self.describe(attributes)?;
                self.array = Some((DataArray::empty(d.intent), d, false));
            }
            (State::Gifti, "LabelTable") => {
                self.state = State::LabelTable;
                let mut reader = LabelTableReader::default();
                reader.start(name, attributes)?;
                self.labels = Some(reader);
            }
            (State::Gifti, _) => {
                return Err(format!(
                    "Child of GIFTI is \"{name}\" but should be one of \n   MetaData\n   \
                     DataArray\n   LabelTable"
                ));
            }
            (State::MetaData, _) => {
                if let Some(r) = &mut self.metadata {
                    r.start(name, attributes)?;
                }
            }
            (State::LabelTable, _) => {
                if let Some(r) = &mut self.labels {
                    r.start(name, attributes)?;
                }
            }
            (State::DataArray, "Data") => self.state = State::Data,
            (State::DataArray, "CoordinateSystemTransformMatrix") => self.state = State::Matrix,
            (State::DataArray, _) => {
                return Err(format!(
                    "Child of DataArray is \"{name}\" but should be one of \n   MetaData\n   \
                     CoordinateSystemTransformMatrix\n   Data"
                ));
            }
            (State::Data, _) => return Err(no_children("Data", name)),
            (State::Matrix, _) => {
                let parts = ["DataSpace", "TransformedSpace", "MatrixData"];
                match parts.into_iter().find(|p| *p == name) {
                    Some(p) => self.state = State::MatrixPart(p),
                    None => {
                        return Err(format!(
                            "Child of CoordinateSystemTransformMatrix is \"{name}\" but should be \
                             one of \n   DataSpace\n   TransformedSpace\n   MatrixData"
                        ));
                    }
                }
            }
            (State::MatrixPart(p), _) => return Err(no_children(p, name)),
        }
        self.stack.push(previous);
        self.text.clear();
        Ok(())
    }

    fn end_element(&mut self, name: &str) -> Result<(), String> {
        match self.state {
            State::MetaData => {
                let into = match &mut self.array {
                    Some((array, _, _)) => &mut array.metadata,
                    None => &mut self.file.metadata,
                };
                if let Some(r) = &mut self.metadata {
                    r.end(into);
                }
                if name == "MetaData" {
                    self.metadata = None;
                }
            }
            State::LabelTable => {
                if let Some(r) = &mut self.labels {
                    r.end(&mut self.file.labels, self.events);
                }
                if name == "LabelTable" {
                    self.labels = None;
                }
            }
            State::DataArray => {
                if let Some((_, d, false)) = &self.array
                    && d.encoding == Encoding::External
                {
                    self.read_values()?;
                }
                if let Some((array, _, _)) = self.array.take() {
                    self.file.arrays.push(array);
                }
            }
            State::Data => self.read_values()?,
            // the matrix is read by Workbench and used by none of these commands
            State::None | State::Gifti | State::Matrix | State::MatrixPart(_) => {}
        }
        self.text.clear();
        self.state = self.stack.pop().unwrap_or(State::None);
        Ok(())
    }

    fn characters(&mut self, text: &str) -> Result<(), String> {
        if let Some(r) = &mut self.metadata {
            r.characters(text);
        } else if let Some(r) = &mut self.labels {
            r.characters(text);
        } else {
            self.text.push_str(text);
        }
        Ok(())
    }
}
