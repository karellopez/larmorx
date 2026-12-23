// SPDX-License-Identifier: Apache-2.0
//! The annotation tables (§80): one table for the program's run, read from a text file or set from a
//! colour table, with its lookups and printers. FS-430.

use larmorx_core::defects::FS_430;

use super::ctabops::rgb_to_annotation;
use super::lines::Lines;
use crate::files::has_folder;
use crate::io::CFile;
use crate::maths::mfiles::{CStream, Call};
use crate::mri::ColorTable;
use crate::process::{Process, codes};
use crate::strings::c_str;

/// The table read when no name was given.
const DEFAULT_TABLE: &[u8] = b"Simple_surface_labels2009.txt";
/// The readers' line buffer.
const LINE: usize = 199;
/// FreeSurfer's name field and file-name buffer.
const NAME: usize = 100;
const FILE: usize = 1024;

/// An annotation table's entry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnnotationEntry {
    pub index: i32,
    pub rgb: [i32; 3],
    pub annotation: i32,
    pub name: Vec<u8>,
}

/// The run's annotation table (`annotation_table`, `annotation_table_file`).
#[derive(Clone, Debug, Default)]
pub struct AnnotationState {
    entries: Vec<AnnotationEntry>,
    file: Option<Vec<u8>>,
}

impl Process {
    /// The table's entries (none until it is read or set).
    pub fn annotation_table(&self) -> &[AnnotationEntry] {
        &self.annotations.entries
    }

    /// `annotation_table_file`: the file [`Process::read_annotation_table`] reads.
    pub fn set_annotation_table_file(&mut self, name: Option<&[u8]>) {
        self.annotations.file = name.map(<[u8]>::to_vec);
    }

    fn annotation_long(&mut self) {
        self.note(
            &FS_430,
            "an annotation table's name of 100 bytes or more, or its file name of 1,024 bytes or more, kept whole (FreeSurfer writes past its buffer)",
        );
    }

    /// `$FREESURFER_HOME/<name>` (`.` without the variable).
    fn annotation_path(&self, name: &[u8]) -> Vec<u8> {
        let home = self.env.get("FREESURFER_HOME").unwrap_or(b".");
        [home, b"/", name].concat()
    }

    /// `read_annotation_table()` (§80).
    pub fn read_annotation_table(&mut self) -> i32 {
        if !self.annotations.entries.is_empty() {
            return 0;
        }
        let file = match &self.annotations.file {
            Some(f) => c_str(f).to_vec(),
            None => self.annotation_path(DEFAULT_TABLE),
        };
        self.annotation_read(&file, b"read_annotation_table", &file)
    }

    /// `read_named_annotation_table(name)` (§80).
    pub fn read_named_annotation_table(&mut self, name: &[u8]) -> i32 {
        if !self.annotations.entries.is_empty() {
            return 0;
        }
        let name = c_str(name);
        let file = if has_folder(name) {
            name.to_vec()
        } else {
            self.annotation_path(name)
        };
        self.annotation_read(&file, b"read_named_annotation_table", name)
    }

    fn annotation_read(&mut self, file: &[u8], function: &[u8], shown: &[u8]) -> i32 {
        if file.len() >= FILE {
            self.annotation_long();
        }
        let text = match CFile::open(file, b"r") {
            Ok(mut fp) => {
                let (text, e) = fp.read_rest();
                if let Some(e) = e {
                    self.errno = e;
                }
                text
            }
            Err(e) => {
                self.errno = e;
                self.put_err(&[b"could not open translation file ", file, b"\n"].concat());
                return codes::NO_FILE;
            }
        };
        let mut lines = Lines::new(&text);
        let mut entries = Vec::new();
        while let Some(line) = lines.fgetl(LINE) {
            entries.push(self.annotation_line(line));
        }
        let k = entries.len();
        self.put_out(
            &[
                function,
                b"(",
                shown,
                format!("): {k} entries\n").as_bytes(),
            ]
            .concat(),
        );
        self.annotations.entries = entries;
        0
    }

    /// A line's `%d %s %d %d %d %*d`.
    fn annotation_line(&mut self, line: &[u8]) -> AnnotationEntry {
        let mut e = AnnotationEntry::default();
        let mut s = CStream::new(line.to_vec());
        let mut call = Call::new();
        'items: {
            let Some(index) = call.d(self, &mut s) else {
                break 'items;
            };
            e.index = index;
            let Some(name) = call.s(self, &mut s, None) else {
                break 'items;
            };
            e.name = name;
            for v in &mut e.rgb {
                let Some(x) = call.d(self, &mut s) else {
                    break 'items;
                };
                *v = x;
            }
            call.d(self, &mut s);
        }
        if e.name.len() >= NAME {
            self.annotation_long();
        }
        e.annotation = rgb_to_annotation(e.rgb[0], e.rgb[1], e.rgb[2]);
        e
    }

    /// The first entry of the table (read first when it is empty) that `is` says.
    fn annotation_find(
        &mut self,
        is: impl Fn(&AnnotationEntry) -> bool,
    ) -> Option<&AnnotationEntry> {
        self.read_annotation_table();
        self.annotations.entries.iter().find(|e| is(e))
    }

    /// `annotation_to_index(a)`: -1 without an entry.
    pub fn annotation_to_index(&mut self, a: i32) -> i32 {
        self.annotation_find(|e| e.annotation == a)
            .map_or(-1, |e| e.index)
    }

    /// `index_to_annotation(i)`: -1 without an entry.
    pub fn index_to_annotation(&mut self, i: i32) -> i32 {
        self.annotation_find(|e| e.index == i)
            .map_or(-1, |e| e.annotation)
    }

    /// `index_to_name(i)`: `NOT_FOUND` without an entry.
    pub fn index_to_name(&mut self, i: i32) -> Vec<u8> {
        self.annotation_find(|e| e.index == i)
            .map_or_else(|| b"NOT_FOUND".to_vec(), |e| e.name.clone())
    }

    /// `annotation_to_name(a, &index)`: `NOT_FOUND` and -1 without an entry.
    pub fn annotation_to_name(&mut self, a: i32) -> (Vec<u8>, i32) {
        self.annotation_find(|e| e.annotation == a).map_or_else(
            || (b"NOT_FOUND".to_vec(), -1),
            |e| (e.name.clone(), e.index),
        )
    }

    /// `set_atable_from_ctable(table)` (§80).
    pub fn set_atable_from_ctable(&mut self, ct: Option<&ColorTable>) -> i32 {
        let Some(ct) = ct else {
            return codes::BAD_PARM;
        };
        if !self.annotations.entries.is_empty() {
            return 0;
        }
        if ct.entries.is_empty() {
            return codes::BAD_PARM;
        }
        self.put_out(
            format!("set_atable_from_ctable(): {} entries\n", ct.entries.len()).as_bytes(),
        );
        let entry = |(i, e): (usize, &Option<crate::mri::ColorTableEntry>)| {
            let Some(e) = e else {
                return AnnotationEntry::default();
            };
            let [r, g, b, _] = e.rgbai;
            AnnotationEntry {
                index: i as i32,
                rgb: [r, g, b],
                annotation: rgb_to_annotation(r, g, b),
                name: c_str(&e.name).to_vec(),
            }
        };
        self.annotations.entries = ct.entries.iter().enumerate().map(entry).collect();
        if self
            .annotations
            .entries
            .iter()
            .any(|e| e.name.len() >= NAME)
        {
            self.annotation_long();
        }
        0
    }

    /// `print_annotation_table(stream)`'s text (§80).
    pub fn annotation_table_text(&mut self) -> Vec<u8> {
        self.read_annotation_table();
        let mut b = Vec::new();
        for e in &self.annotations.entries {
            b.extend_from_slice(format!("{:3}   ", e.index).as_bytes());
            b.extend_from_slice(&e.name);
            b.push(b'\n');
        }
        b
    }

    /// `print_annotation_colortable(stream)`'s text (§80).
    pub fn annotation_colortable_text(&mut self) -> Vec<u8> {
        self.read_annotation_table();
        let mut b = Vec::new();
        for e in &self.annotations.entries {
            b.extend_from_slice(format!("{:3}   ", e.index).as_bytes());
            b.extend_from_slice(&e.name);
            b.resize(b.len() + 40usize.saturating_sub(e.name.len()), b' ');
            let [r, g, bl] = e.rgb;
            b.extend_from_slice(format!("  {r:3} {g:3} {bl:3}  0\n").as_bytes());
        }
        b
    }
}
