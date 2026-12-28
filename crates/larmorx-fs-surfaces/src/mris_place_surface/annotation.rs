// SPDX-License-Identifier: Apache-2.0
//! A parcellation: each vertex's region (`specs/freesurfer-surfio.md` §124.8, §124.9).

use larmorx_core::defects::FS_355;
use larmorx_fs_atlas::cortex::files;
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::files::has_folder;
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::io::{CFile, errno};
use larmorx_fs_core::mri::ColorTable;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Surface, names, read};

/// `errno` for a file that is not there.
const NO_ENTRY: i32 = 2;

/// The regions of a surface's vertices, by their colour's number.
#[derive(Clone, Debug, Default)]
pub(crate) struct Annotation {
    pub of: Vec<i32>,
    pub table: Option<ColorTable>,
}

/// What kind of file holds an annotation.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Own,
    /// A volume of one voxel a vertex, each the number of a region in its colour table.
    Volume,
    Gifti,
}

/// The file an annotation's name means for a surface (`specs/freesurfer-surfio.md` §81), and its kind.
fn file_of(p: &mut Process, surface: &Surface, name: &[u8]) -> Result<(Vec<u8>, Kind), Stop> {
    let mut file = name.to_vec();
    if !has_folder(name) {
        let last = names::last_part(name);
        let side: &[u8] = if surface.hemisphere.code() == 0 {
            b"lh"
        } else {
            b"rh"
        };
        // (FreeSurfer adds the side before a name that has it already)
        let written = last.starts_with(b"lh") || last.starts_with(b"rh");
        let has = if p.mode().reproduce() {
            last.eq_ignore_ascii_case(side)
        } else {
            written
        };
        if written != has || (written && !p.mode().reproduce()) {
            p.note(&FS_355, "the side of an annotation's name");
        }
        let side = if has {
            Vec::new()
        } else {
            [side, b"."].concat()
        };
        file = [names::folder(&surface.name), b"/../label/", &side, last].concat();
    }
    if !file_exists(&file) {
        let volume = [&file[..], b".mgz"].concat();
        if file_exists(&volume) {
            file = volume;
        } else if file_exists(name) {
            file = name.to_vec();
        }
    }
    if file.ends_with(b".gii") {
        return Ok((file, Kind::Gifti));
    }
    if !file.ends_with(b".annot") {
        let volumes: [&[u8]; 4] = [b".mgh", b".mgz", b".nii", b".nii.gz"];
        if volumes.iter().any(|v| file.ends_with(v)) {
            return Ok((file, Kind::Volume));
        }
        file.extend_from_slice(b".annot");
    }
    let (file, gifti) = names::name_to_read(p, &file)?;
    Ok((file, if gifti { Kind::Gifti } else { Kind::Own }))
}

/// The number before a colour table in an annotation file.
const TABLE: i32 = 1;

impl Annotation {
    /// Reads the annotation of a surface, or ends the program after the messages.
    pub fn read(p: &mut Process, name: &[u8], surface: &Surface) -> Result<Annotation, Stop> {
        let (file, kind) = file_of(p, surface, name)?;
        let read = if kind == Kind::Own {
            Annotation::from_file(p, &file, surface.mesh.vertices())
        } else if kind == Kind::Gifti && !file_exists(&file) {
            read::mris_read(p, &file, true)?;
            p.errno = NO_ENTRY;
            None
        } else {
            // (the reader of the parcellation's own programs)
            let (a, status) = files::Annotation::read(p, surface, &file)?;
            (status == 0).then_some(Annotation {
                of: a.of,
                table: a.table,
            })
        };
        read.ok_or_else(|| {
            let m = [name, b": could not read annotation"].concat();
            p.error_printf(codes::NO_FILE, &m);
            Stop::Exit(255)
        })
    }

    /// The file for a surface of `vertices` vertices; `None` after its message.
    fn from_file(p: &mut Process, name: &[u8], vertices: usize) -> Option<Annotation> {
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use larmorx_core::defects::UpstreamDefects::Fix;
    use larmorx_fs_core::Environment;
    use larmorx_fs_core::mri::ctab::ColorTableEntry;
    use larmorx_fs_surf::{Columns, Mesh};

    use super::*;

    /// The regions of six vertices from an annotation's own file, a volume and a GIFTI file: the same.
    #[test]
    fn three_kinds_of_file() {
        let sink = || Box::new(std::io::sink());
        let mut p = Process::new(Environment::new(), Fix, sink(), sink());
        let faces = vec![[0, 1, 2], [2, 3, 4], [3, 4, 5]];
        let at = (0..6).map(|v| [v as f32, (v % 2) as f32, 0.5]);
        let s = Surface::new(Arc::new(Mesh::new(6, faces)), Columns::from_triples(at));
        let region = |name: &str, [r, g, b]: [i32; 3]| {
            Some(ColorTableEntry {
                name: name.into(),
                rgbai: [r, g, b, 255],
                rgbaf: [r, g, b, 255].map(|c| c as f32 / 255.0),
                ..Default::default()
            })
        };
        let colours = [[25, 5, 25], [255, 192, 32], [80, 20, 140]];
        let names = ["unknown", "insula", "rostralanteriorcingulate"];
        let entries = names.iter().zip(colours).map(|(n, c)| region(n, c));
        let number = |k: usize| colours[k][0] | colours[k][1] << 8 | colours[k][2] << 16;
        let a = files::Annotation {
            of: [1, 2, 0, 0, 2, 1].map(number).to_vec(),
            table: Some(ColorTable {
                entries: entries.collect(),
                version: 2,
                ..Default::default()
            }),
        };
        let folder =
            std::env::temp_dir().join(format!("larmorx-annotation-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for ending in ["annot", "mgz", "gii"] {
            let file = folder.join(format!("lh.some.{ending}"));
            let name = file.to_str().unwrap().replace('\\', "/").into_bytes();
            assert_eq!(a.write(&mut p, &s, &name).unwrap(), 0, "{ending}");
            let read = Annotation::read(&mut p, &name, &s).unwrap();
            assert_eq!(read.of, a.of, "{ending}");
            assert_eq!(read.named(&[b"insula"]), [number(1)], "{ending}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
