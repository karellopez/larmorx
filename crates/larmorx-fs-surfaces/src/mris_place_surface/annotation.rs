// SPDX-License-Identifier: Apache-2.0
//! A parcellation: each vertex's region (`specs/freesurfer-surfio.md` §124.8, §124.9).

use larmorx_fs_core::Process;
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::io::{CFile, errno};
use larmorx_fs_core::mri::ColorTable;
use larmorx_fs_core::process::codes;

/// The regions of a surface's vertices, by their colour's number.
#[derive(Clone, Debug, Default)]
pub(crate) struct Annotation {
    pub of: Vec<i32>,
    pub table: Option<ColorTable>,
}

/// The number before a colour table in an annotation file.
const TABLE: i32 = 1;

impl Annotation {
    /// Reads an annotation file for a surface of `vertices` vertices; `None` after its message.
    pub fn read(p: &mut Process, name: &[u8], vertices: usize) -> Option<Annotation> {
        let mut file = match CFile::open(name, b"r") {
            Ok(f) => f,
            Err(e) => {
                p.errno = e;
                let t = [b"could not read annot file ", name].concat();
                p.error_printf(codes::NO_FILE, &t);
                return None;
            }
        };
        let mut number = || {
            let mut b = [0u8; 4];
            (file.read_bytes(&mut b).0 == 4).then(|| i32::from_be_bytes(b))
        };
        let count = number().unwrap_or(0);
        if count != vertices as i32 {
            let t = format!(
                "# elements ({count}) in {} and # vertices ({vertices}) don't match",
                String::from_utf8_lossy(name)
            );
            p.error_printf(codes::NO_FILE, t.as_bytes());
            return None;
        }
        let mut a = Annotation {
            of: vec![0; vertices],
            table: None,
        };
        for entry in 0..count {
            let (Some(v), Some(region)) = (number(), number()) else {
                p.errno = errno::EIO;
                break;
            };
            let Some(to) = usize::try_from(v).ok().and_then(|v| a.of.get_mut(v)) else {
                let t = format!(
                    "vertex out of range: annot file {} entry {entry} (vno={v} annot={region})\n",
                    String::from_utf8_lossy(name)
                );
                p.error_printf(codes::NO_FILE, t.as_bytes());
                return None;
            };
            *to = region;
        }
        p.errno = 0;
        if number() == Some(TABLE) {
            a.table = p.ctab_read_from_binary(Some(Stream::C(&mut file)));
        }
        Some(a)
    }

    /// The colours of the table's regions, as an annotation holds them.
    pub fn colours(&self) -> Vec<i32> {
        let entries = self.table.iter().flat_map(|t| t.entries.iter().flatten());
        entries
            .map(|e| e.rgbai[0] | (e.rgbai[1] << 8) | (e.rgbai[2] << 16))
            .collect()
    }

    /// The numbers of the regions with these names.
    pub fn named(&self, names: &[&[u8]]) -> Vec<i32> {
        let entries = self.table.iter().flat_map(|t| t.entries.iter().flatten());
        entries
            .filter(|e| names.contains(&e.name.as_slice()))
            .map(|e| e.rgbai[0] | (e.rgbai[1] << 8) | (e.rgbai[2] << 16))
            .collect()
    }
}
