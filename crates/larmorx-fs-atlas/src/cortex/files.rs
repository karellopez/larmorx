// SPDX-License-Identifier: Apache-2.0
//! The files of numbers and regions a vertex (`specs/freesurfer-surfio.md` §81, §122.2, §122.3, §124.8 to §124.11): a
//! curvature file read, an annotation read and written.

use larmorx_core::defects::{FS_126, FS_136, FS_137, FS_355};
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::io::{CFile, errno, ftype};
use larmorx_fs_core::labels::ctabops::find_annotation;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::mri::{ColorTable, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{self, folder, last_part};
use larmorx_fs_surf::surface::{Hemisphere, Surface};
use larmorx_fs_surf::values::{read_gifti, write_gifti_labels};

use super::program::lossy;

/// The number before a colour table in an annotation file.
const TABLE: i32 = 1;
/// FreeSurfer's buffer for a name.
const BUFFER: usize = 1024;
/// A volume's version when it holds a region a vertex.
const REGIONS: i32 = 1 << 8 | 1;

/// A region a vertex, and the colours that name them.
#[derive(Clone, Debug, Default)]
pub struct Annotation {
    pub of: Vec<i32>,
    pub table: Option<ColorTable>,
}

/// The name without what follows its last `#` and `@`.
fn plain(name: &[u8]) -> &[u8] {
    let mut last = last_part(name);
    for c in *b"#@" {
        if let Some(i) = last.iter().rposition(|&b| b == c) {
            last = &last[..i];
        }
    }
    last
}

fn side(s: &Surface) -> &'static [u8] {
    match s.hemisphere {
        Hemisphere::Left => b"lh.",
        _ => b"rh.",
    }
}

fn has_folder(name: &[u8]) -> bool {
    name.contains(&b'/')
}

fn long(p: &mut Process, name: &[u8]) {
    if name.len() >= BUFFER {
        p.note(&FS_126, "a name of 1,024 bytes or more taken whole");
    }
}

/// A file's type, or an annotation's with `.annot` added.
fn typed(p: &mut Process, mut file: Vec<u8>) -> (Vec<u8>, i32) {
    let kind = p.mri_identify(&file);
    if matches!(kind, ftype::MGH | ftype::NII | ftype::GIFTI | ftype::ANNOT) {
        return (file, kind);
    }
    file.extend_from_slice(b".annot");
    long(p, &file);
    (file, ftype::ANNOT)
}

/// The file an annotation is written into, and its type (`MRISwriteAnnotation_getfilename`).
fn name_to_write(p: &mut Process, s: &Surface, name: &[u8]) -> (Vec<u8>, i32) {
    let mut file = name.to_vec();
    if !has_folder(name) {
        let last = plain(name);
        file = if p.env.is_set("FS_POSIX") {
            b"./".to_vec()
        } else {
            [folder(&s.name), b"/../label/"].concat()
        };
        if !(last.starts_with(b"lh") || last.starts_with(b"rh")) {
            file.extend_from_slice(side(s));
        }
        file.extend_from_slice(last);
    }
    long(p, &file);
    typed(p, file)
}

/// The file an annotation is read from, and its type (`MRISreadAnnotation_getfilename`).
fn name_to_read(p: &mut Process, s: &Surface, name: &[u8]) -> Result<(Vec<u8>, i32), Stop> {
    let mut file = name.to_vec();
    if !has_folder(name) {
        let last = plain(name);
        let sided = last.starts_with(b"lh") || last.starts_with(b"rh");
        let theirs = last.eq_ignore_ascii_case(&side(s)[..2]);
        if sided != theirs {
            p.note(
                &FS_355,
                "an annotation's name that has its hemisphere is not given it twice",
            );
        }
        let has = if p.mode().reproduce() { theirs } else { sided };
        let add: &[u8] = if has { b"" } else { side(s) };
        file = [folder(&s.name), b"/../label/", add, last].concat();
    }
    let there = |f: &[u8]| CFile::open(f, b"r").is_ok();
    if !there(&file) {
        let volume = [&file[..], b".mgz"].concat();
        if there(&volume) {
            file = volume;
        } else if there(name) {
            file = name.to_vec();
        }
    }
    let (file, kind) = typed(p, file);
    if kind == ftype::ANNOT {
        let (file, gifti) = names::name_to_read(p, &file)?;
        return Ok((file, if gifti { ftype::GIFTI } else { kind }));
    }
    Ok((file, kind))
}

impl Annotation {
    /// Reads an annotation for `s`: what there is of it, and the status (0: all).
    pub fn read(p: &mut Process, s: &Surface, name: &[u8]) -> Result<(Annotation, i32), Stop> {
        let n = s.mesh.vertices();
        let mut a = Annotation {
            of: vec![0; n],
            table: None,
        };
        let (file, kind) = name_to_read(p, s, name)?;
        let status = match kind {
            ftype::ANNOT => a.read_own(p, &file)?,
            ftype::MGH | ftype::NII => a.read_volume(p, &file)?,
            ftype::GIFTI => match read_gifti(p, &file, n)? {
                Some(v) => {
                    (a.of, a.table) = (v.annotation, v.table);
                    0
                }
                None => codes::BAD_FILE,
            },
            _ => {
                let text = format!("ERROR: unknown annotation file format {}\n", lossy(&file));
                p.put_out(text.as_bytes());
                codes::BAD_FILE
            }
        };
        Ok((a, status))
    }

    fn read_own(&mut self, p: &mut Process, name: &[u8]) -> Result<i32, Stop> {
        let mut fp = match CFile::open(name, b"r") {
            Ok(f) => f,
            Err(e) => {
                p.errno = e;
                let text = format!("could not read annot file {}", lossy(name));
                p.error_printf(codes::NO_FILE, text.as_bytes());
                return Ok(codes::NO_FILE);
            }
        };
        let number = |fp: &mut CFile| {
            let mut b = [0u8; 4];
            (fp.read_bytes(&mut b).0 == 4).then(|| i32::from_be_bytes(b))
        };
        let n = self.of.len();
        let count = number(&mut fp).unwrap_or(0);
        if count != n as i32 {
            let text = format!(
                "# elements ({count}) in {} and # vertices ({n}) don't match",
                lossy(name)
            );
            p.error_printf(codes::NO_FILE, text.as_bytes());
            return Ok(codes::NO_FILE);
        }
        for j in 0..count {
            let (Some(v), Some(region)) = (number(&mut fp), number(&mut fp)) else {
                p.errno = errno::EIO;
                return Ok(codes::NO_FILE);
            };
            let Some(to) = usize::try_from(v).ok().and_then(|v| self.of.get_mut(v)) else {
                let text = format!(
                    "vertex out of range: annot file {} entry {j} (vno={v} annot={region})\n",
                    lossy(name)
                );
                p.error_printf(codes::NO_FILE, text.as_bytes());
                return Ok(codes::NO_FILE);
            };
            *to = region;
        }
        if number(&mut fp) == Some(TABLE) {
            self.table = p.ctab_read_from_binary(Some(Stream::C(&mut fp)));
        }
        Ok(0)
    }

    fn read_volume(&mut self, p: &mut Process, name: &[u8]) -> Result<i32, Stop> {
        let shown = lossy(name);
        p.put_out(format!("__mrisreadseg2annot(): reading {shown} as a surface seg\n").as_bytes());
        let Some(m) = p.mri_read(name, ftype::UNKNOWN, true)? else {
            return Ok(codes::NO_FILE);
        };
        let Some(table) = m.ct.clone() else {
            let text =
                format!("ERROR: __mrisreadseg2annot(): {shown} does not have a colortable\n");
            p.put_out(text.as_bytes());
            return Ok(codes::NO_FILE);
        };
        let n = self.of.len();
        if m.geom.width != n as i32 {
            let text = format!(
                "ERROR: __mrisreadseg2annot(): dimension mismatch {shown}={}, surf={n}\n",
                m.geom.width
            );
            p.put_out(text.as_bytes());
            return Ok(codes::NO_FILE);
        }
        p.set_atable_from_ctable(Some(&table));
        let values = crate::em::intensity::values(&m);
        let (mut some, mut missing) = (false, 0);
        for (to, &v) in self.of.iter_mut().zip(&values) {
            let i = v as i32;
            let region = p.index_to_annotation(i);
            if region < 0 {
                missing += 1;
            } else {
                some |= i != 0;
                *to = region;
            }
        }
        if !some {
            p.put_out(b"WARNING: MRISseg2annot: no voxels matching ctab\n");
        }
        if missing > 0 {
            let text =
                format!("WARNING: MRISseg2annot: found {missing} voxels with no entry in ctab\n");
            p.put_out(text.as_bytes());
        }
        self.table = Some(table);
        Ok(0)
    }

    /// Writes it; the status (0: written).
    pub fn write(&self, p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
        let (mut file, mut kind) = name_to_write(p, s, name);
        if kind == ftype::ANNOT {
            let to = names::name_to_write(p, &file)?;
            if to != file {
                (file, kind) = (to, ftype::GIFTI);
            }
        }
        match kind {
            ftype::GIFTI => write_gifti_labels(p, &self.of, self.table.as_ref(), &file),
            ftype::ANNOT => {
                let mut fp = match CFile::open(&file, b"w") {
                    Ok(f) => f,
                    Err(e) => {
                        p.errno = e;
                        let text = format!("could not write annot file {}", lossy(&file));
                        p.error_printf(codes::NO_FILE, text.as_bytes());
                        return Ok(codes::NO_FILE);
                    }
                };
                let mut b = Vec::with_capacity(8 * self.of.len() + 8);
                b.extend((self.of.len() as i32).to_be_bytes());
                for (v, r) in self.of.iter().enumerate() {
                    b.extend((v as i32).to_be_bytes());
                    b.extend(r.to_be_bytes());
                }
                if self.table.is_some() {
                    b.extend(TABLE.to_be_bytes());
                }
                fp.write_bytes(&b);
                if let Some(t) = &self.table {
                    p.ctab_write_into_binary(Some(t), Some(Stream::C(&mut fp)));
                }
                if let Err(e) = fp.close() {
                    p.errno = e;
                }
                Ok(0)
            }
            ftype::MGH | ftype::NII => {
                let text = format!(
                    "MRISurfAnnotation::writeAnnotation((): writing {} as a surface seg\n",
                    lossy(&file)
                );
                p.put_out(text.as_bytes());
                let mut m = p.mri_alloc_sequence(self.of.len() as i32, 1, 1, types::INT, 1)?;
                let index = |r: i32| {
                    self.table
                        .as_ref()
                        .map_or(-1, |t| find_annotation(t, r))
                        .max(0)
                };
                m.voxels = Some(
                    self.of
                        .iter()
                        .flat_map(|&r| index(r).to_le_bytes())
                        .collect(),
                );
                let hits = self.of.iter().filter(|&&r| r != 0).count();
                p.put_out(format!("MRISannot2seg(): nhits = {hits}\n").as_bytes());
                m.ct = self.table.clone();
                m.version = REGIONS;
                let g = &s.geometry;
                (m.geom.xsize, m.geom.ysize, m.geom.zsize) = (g.xsize, g.ysize, g.zsize);
                Ok(p.mri_write(&mut m, &file, -1)?)
            }
            _ => {
                let text = format!(
                    "ERROR: unknown output annotation file format {}\n",
                    lossy(&file)
                );
                p.put_out(text.as_bytes());
                Ok(codes::BAD_FILE)
            }
        }
    }
}

/// A curvature file's numbers, a vertex each (`MRISreadCurvatureFile`), or the error's code after its message.
pub fn read_values(
    p: &mut Process,
    s: &Surface,
    name: &[u8],
) -> Result<Result<Vec<f32>, i32>, Stop> {
    let n = s.mesh.vertices();
    let mut file = name.to_vec();
    if !has_folder(name) {
        let dir = if p.env.is_set("FS_POSIX") {
            b".".to_vec()
        } else {
            folder(&s.name).to_vec()
        };
        let sided =
            name.iter().position(|&b| b == b'.') == Some(2) && matches!(&name[..2], b"lh" | b"rh");
        let add: &[u8] = if sided || p.env.is_set("FS_POSIX") {
            b""
        } else {
            side(s)
        };
        file = [&dir[..], b"/", add, name].concat();
    }
    long(p, &file);
    let mut kind = p.mri_identify(&file);
    if names::file_name_type(p, &file) == names::format::ASCII {
        kind = ftype::ASCII;
    }
    if !matches!(
        kind,
        ftype::MGH | ftype::NII | ftype::GIFTI | ftype::ASCII | ftype::VTK
    ) {
        if kind != ftype::CURV {
            kind = -1;
        }
        let (to, gifti) = names::name_to_read(p, &file)?;
        if gifti {
            (file, kind) = (to, ftype::GIFTI);
        }
    }
    let volume: Option<Mri> = match kind {
        ftype::GIFTI => {
            return Ok(read_gifti(p, &file, n)?
                .map(|v| v.curvature)
                .ok_or(codes::BAD_FILE));
        }
        ftype::ASCII => return Ok(text_values(p, &file, n)),
        ftype::MGH | ftype::NII => p.mri_read(&file, ftype::UNKNOWN, true)?,
        ftype::CURV => p.curv_read(&file, true)?,
        _ => return Ok(old_values(p, &file, n)),
    };
    let Some(m) = volume else {
        return Ok(Err(codes::BAD_FILE));
    };
    let values = crate::em::intensity::values(&m);
    let g = &m.geom;
    let count = g.width as usize * g.height as usize * g.depth as usize;
    if count != n {
        let text = format!(
            "ERROR: number of vertices in {} does not match surface ({count},{n})\n",
            lossy(&file)
        );
        p.put_out(text.as_bytes());
        return Ok(Err(1));
    }
    Ok(Ok(values[..n].to_vec()))
}

/// The text format: a vertex's number, position and value a line (§57).
fn text_values(p: &mut Process, name: &[u8], n: usize) -> Result<Vec<f32>, i32> {
    let shown = lossy(name);
    let fp = match CFile::open_whole(name) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.note(&FS_136, "the reader's name in its message");
            let who: &[u8] = if p.mode().reproduce() {
                &[
                    0xf3, 0x0f, 0x1e, 0xfa, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x55,
                    0x53, 0x48, 0x89, 0xfb, 0x48, 0x89, 0xf7, 0x48, 0x81, 0xec, 0x38, 0x04,
                ]
            } else {
                b"mrisReadAsciiCurvatureFile"
            };
            let text = [who, b" could not open file ", name, b".\n"].concat();
            p.error_printf(codes::BAD_FILE, &text);
            return Err(codes::BAD_FILE);
        }
    };
    let mut lines = fp
        .rest()
        .split(|&b| b == b'\n')
        .filter(|l| !l.is_empty() && l[0] != b'#');
    let mut out = vec![0f32; n];
    for (v, to) in out.iter_mut().enumerate() {
        let Some(line) = lines.next() else {
            p.note(&FS_137, "a text curvature file that ends early");
            if p.mode().reproduce() {
                break;
            }
            let text =
                format!("mrisReadAsciiCurvatureFile({shown}): the file ends before vertex {v}");
            p.error_printf(codes::BAD_FILE, text.as_bytes());
            return Err(codes::BAD_FILE);
        };
        let words = String::from_utf8_lossy(line);
        let fifth = words.split_ascii_whitespace().nth(4);
        let Some(value) = fifth.and_then(|w| w.parse().ok()) else {
            let text = format!(
                "mrisReadAsciiCurvatureFile({shown}): could not scan curvature from line '{words}'"
            );
            p.error_printf(codes::BAD_FILE, text.as_bytes());
            return Err(codes::BAD_FILE);
        };
        *to = value;
    }
    Ok(out)
}

/// The old binary format: numbers in hundredths (§58).
fn old_values(p: &mut Process, name: &[u8], n: usize) -> Result<Vec<f32>, i32> {
    let mut fp = match CFile::open(name, b"r") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let text = format!(
                "__mrisreadoldcurvaturefile(): could not open {}",
                lossy(name)
            );
            p.error_printf(codes::NO_FILE, text.as_bytes());
            return Err(codes::NO_FILE);
        }
    };
    let mut three = [0u8; 6];
    fp.read_bytes(&mut three);
    let count = i32::from_be_bytes([0, three[0], three[1], three[2]]);
    if count != n as i32 {
        let text = format!(
            "__mrisreadoldcurvaturefile(): incompatible vertex number in file {}",
            lossy(name)
        );
        p.error_printf(codes::NO_FILE, text.as_bytes());
        return Err(codes::NO_FILE);
    }
    let mut b = vec![0u8; 2 * n];
    fp.read_bytes(&mut b);
    Ok(b.as_chunks::<2>()
        .0
        .iter()
        .map(|&b| (f64::from(i16::from_be_bytes(b)) / 100.0) as f32)
        .collect())
}
