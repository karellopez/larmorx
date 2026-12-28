// SPDX-License-Identifier: Apache-2.0
//! A surface's parcellation: a colour's number for each vertex, and the colours
//! (`specs/freesurfer-surfio.md` §124.8 to §124.11).

use larmorx_core::defects::{FS_49, FS_355};
use larmorx_fs_core::files::{file_exists, has_folder};
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::io::{CFile, errno, ftype};
use larmorx_fs_core::mri::ColorTable;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{file_name_type, folder, format, last_part, name_to_read};
use larmorx_fs_surf::{Hemisphere, Surface};

use crate::input::Reader;
use crate::voxels::Reading;

/// The parcellation of a surface.
#[derive(Clone, Debug, Default)]
pub struct Annotation {
    /// Each vertex's colour, as `red + 256 green + 65536 blue`.
    pub of: Vec<i32>,
    pub table: Option<ColorTable>,
}

/// The number before a colour table in an annotation file.
const TABLE: i32 = 1;

/// The file that a name means (§81): one without a folder lies in the `label` folder beside the surface's, the
/// hemisphere before its name.
fn file_to_read(p: &mut Process, surface: &Surface, name: &[u8]) -> Vec<u8> {
    let file = if has_folder(name) {
        name.to_vec()
    } else {
        let last = last_part(name);
        let side: &[u8] = match surface.hemisphere {
            Hemisphere::Left => b"lh",
            _ => b"rh",
        };
        let folder = [folder(&surface.name), b"/../label/"].concat();
        let begins = last.starts_with(side);
        if begins != last.eq_ignore_ascii_case(side) {
            p.note(&FS_355, "the hemisphere before a name that has it");
        }
        let begins = if p.mode().reproduce() {
            last.eq_ignore_ascii_case(side)
        } else {
            begins
        };
        if begins {
            [&folder[..], last].concat()
        } else {
            [&folder[..], side, b".", last].concat()
        }
    };
    if file_exists(&file) {
        return file;
    }
    // (a name without its ending is found too; observed)
    for ending in [b".mgz".as_slice(), b".annot"] {
        let ended = [&file[..], ending].concat();
        if file_exists(&ended) {
            return ended;
        }
    }
    if file_exists(name) {
        name.to_vec()
    } else {
        file
    }
}

/// The number of an entry's colour.
fn colour(rgb: &[i32; 4]) -> i32 {
    rgb[0].wrapping_add(rgb[1] << 8).wrapping_add(rgb[2] << 16)
}

impl Annotation {
    /// `MRISreadAnnotation(mris, name)`: an annotation file, a surface's segmentation (MGH, NIfTI) or a GIFTI
    /// file. The error's code after its messages.
    pub fn read(
        p: &mut Process,
        surface: &Surface,
        name: &[u8],
    ) -> Result<Result<Annotation, i32>, Stop> {
        let mut file = file_to_read(p, surface, name);
        let known = [ftype::MGH, ftype::NII, ftype::GIFTI, ftype::ANNOT];
        if !known.contains(&p.mri_identify(&file)) {
            file.extend_from_slice(b".annot");
        }
        let (file, gifti) = name_to_read(p, &file)?;
        if gifti && !file_exists(&file) {
            let text = [
                b"** failed to open GIFTI XML file '",
                &file[..],
                b"'\nmrisReadGIFTIdanum: ERROR reading gifti ",
                &file[..],
                b"\n",
            ];
            p.put_err(&text.concat());
            return Ok(Err(codes::BAD_FILE));
        }
        let vertices = surface.mesh.vertices();
        Ok(match file_name_type(p, &file) {
            format::ANNOT => Annotation::of_file(p, &file, vertices),
            format::VOLUME => return Annotation::of_segmentation(p, &file, vertices),
            format::GIFTI => return Annotation::of_gifti(p, &file, vertices),
            _ => {
                let text = b"ERROR: unknown annotation file format ";
                p.put_out(&[&text[..], &file, b"\n"].concat());
                Err(codes::BAD_FILE)
            }
        })
    }

    /// §124.9.
    fn of_file(p: &mut Process, name: &[u8], vertices: usize) -> Result<Annotation, i32> {
        let mut file = match CFile::open(name, b"r") {
            Ok(f) => f,
            Err(e) => {
                p.errno = e;
                let text = [b"could not read annot file ", name].concat();
                p.error_printf(codes::NO_FILE, &text);
                return Err(codes::NO_FILE);
            }
        };
        let mut number = || {
            let mut b = [0u8; 4];
            (file.read_bytes(&mut b).0 == 4).then(|| i32::from_be_bytes(b))
        };
        let count = number().unwrap_or(0);
        if count != vertices as i32 {
            let head = format!("# elements ({count}) in ");
            let tail = format!(" and # vertices ({vertices}) don't match");
            let text = [head.as_bytes(), name, tail.as_bytes()].concat();
            p.error_printf(codes::NO_FILE, &text);
            return Err(codes::NO_FILE);
        }
        let mut a = Annotation {
            of: vec![0; vertices],
            table: None,
        };
        for entry in 0..count {
            let (Some(v), Some(region)) = (number(), number()) else {
                p.errno = errno::EIO;
                p.note(&FS_49, "the numbers that the file holds");
                break;
            };
            let Some(to) = usize::try_from(v).ok().and_then(|v| a.of.get_mut(v)) else {
                let tail = format!(" entry {entry} (vno={v} annot={region})\n");
                let head = b"vertex out of range: annot file ";
                p.error_printf(codes::NO_FILE, &[&head[..], name, tail.as_bytes()].concat());
                return Err(codes::NO_FILE);
            };
            *to = region;
        }
        if number() == Some(TABLE) {
            a.table = p.ctab_read_from_binary(Some(Stream::C(&mut file)));
        }
        Ok(a)
    }

    /// §124.10: a volume of a label a vertex, with its colours.
    fn of_segmentation(
        p: &mut Process,
        name: &[u8],
        vertices: usize,
    ) -> Result<Result<Annotation, i32>, Stop> {
        let head = b"__mrisreadseg2annot(): reading ";
        p.put_out(&[&head[..], name, b" as a surface seg\n"].concat());
        let Some(mut m) = Reader::default().read(p, name, ftype::UNKNOWN)? else {
            return Ok(Err(codes::NO_FILE));
        };
        let Some(table) = m.ct.take() else {
            let head = b"ERROR: __mrisreadseg2annot(): ";
            p.put_out(&[&head[..], name, b" does not have a colortable\n"].concat());
            return Ok(Err(codes::NO_FILE));
        };
        if m.geom.width != vertices as i32 {
            let head = b"ERROR: __mrisreadseg2annot(): dimension mismatch ";
            let tail = format!("={}, surf={vertices}\n", m.geom.width);
            p.put_out(&[&head[..], name, tail.as_bytes()].concat());
            return Ok(Err(codes::NO_FILE));
        }
        let mut row = vec![0f32; vertices];
        Reading::of(p, &m, 0)?.read(0, &mut row);
        let (mut some, mut lost) = (false, 0);
        let mut of = Vec::with_capacity(vertices);
        for v in row {
            let label = crate::input::to_int(p, f64::from(v));
            let entry = usize::try_from(label)
                .ok()
                .and_then(|k| table.entries.get(k));
            let found = entry.and_then(Option::as_ref);
            some |= found.is_some() && label != 0;
            lost += usize::from(found.is_none());
            of.push(found.map_or(0, |e| colour(&e.rgbai)));
        }
        if !some {
            p.put_out(b"WARNING: MRISseg2annot: no voxels matching ctab\n");
        }
        if lost > 0 {
            let text =
                format!("WARNING: MRISseg2annot: found {lost} voxels with no entry in ctab\n");
            p.put_out(text.as_bytes());
        }
        Ok(Ok(Annotation {
            of,
            table: Some(table),
        }))
    }

    /// A GIFTI file's labels.
    fn of_gifti(
        p: &mut Process,
        name: &[u8],
        vertices: usize,
    ) -> Result<Result<Annotation, i32>, Stop> {
        let read = larmorx_fs_surf::values::read_gifti(p, name, vertices)?;
        Ok(read.map_or(Err(codes::BAD_FILE), |v| {
            Ok(Annotation {
                of: v.annotation,
                table: v.table,
            })
        }))
    }

    /// `MRISannot2seg(surf, base)`: each vertex's entry of the colour table (the first
    /// of its colour; 0 for a colour without one) and the base.
    pub fn entries(&self, base: i32) -> Vec<i32> {
        let entries = self.table.iter().flat_map(|t| t.entries.iter().enumerate());
        let mut of_colour = std::collections::HashMap::new();
        for (k, e) in entries {
            if let Some(e) = e {
                of_colour.entry(colour(&e.rgbai)).or_insert(k as i32);
            }
        }
        self.of
            .iter()
            .map(|c| of_colour.get(c).map_or(base, |k| k + base))
            .collect()
    }
}
