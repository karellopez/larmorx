// SPDX-License-Identifier: Apache-2.0
//! Annotations: which region each vertex of a surface belongs to (`specs/freesurfer-surfio.md` §81, §124.8 to §124.11).

use larmorx_core::defects::{FS_49, FS_355};
use larmorx_fs_core::files::{has_folder, path_of};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::mri::ColorTable;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Hemisphere, Surface, names};

/// The regions of a surface's vertices, by their colour's number, and the regions' names and colours.
#[derive(Clone, Debug, Default)]
pub(crate) struct Annotation {
    pub of: Vec<i32>,
    pub table: Option<ColorTable>,
}

/// The number before a colour table in an annotation file.
const TABLE: i32 = 1;

fn readable(name: &[u8]) -> bool {
    std::fs::File::open(path_of(name)).is_ok()
}

/// A name without a folder in the subject's `label` folder, after the hemisphere; `begins`: whether the name has it already.
fn in_labels(s: &Surface, name: &[u8], begins: impl Fn(&[u8], &[u8]) -> bool) -> Vec<u8> {
    let last = names::last_part(name);
    let left = s.hemisphere == Hemisphere::Left;
    let side: &[u8] = if left { b"lh" } else { b"rh" };
    let folder = names::folder(&s.name);
    if begins(last, side) {
        [folder, b"/../label/", last].concat()
    } else {
        [folder, b"/../label/", side, b".", last].concat()
    }
}

/// The file that a name to be read means (§81).
fn to_read(p: &mut Process, s: &Surface, name: &[u8]) -> Vec<u8> {
    let file = if has_folder(name) {
        name.to_vec()
    } else {
        let own = in_labels(s, name, |n, side| n.starts_with(side));
        let theirs = in_labels(s, name, |n, side| n.eq_ignore_ascii_case(side));
        if own != theirs {
            p.note(&FS_355, "the hemisphere before a name that has it");
        }
        if p.mode().reproduce() { theirs } else { own }
    };
    if readable(&file) {
        return file;
    }
    let compressed = [&file[..], b".mgz"].concat();
    // (a name without its ending is found too; observed)
    let ended = [&file[..], b".annot"].concat();
    if readable(&compressed) {
        compressed
    } else if readable(&ended) {
        ended
    } else if readable(name) {
        name.to_vec()
    } else {
        file
    }
}

/// `MRISreadAnnotation`: none after its message.
pub(crate) fn read(p: &mut Process, s: &Surface, name: &[u8]) -> Result<Option<Annotation>, Stop> {
    let file = to_read(p, s, name);
    let (file, gifti) = names::name_to_read(p, &file)?;
    if gifti && !readable(&file) {
        p.put_err(
            &[
                b"** failed to open GIFTI XML file '",
                &file[..],
                b"'\nmrisReadGIFTIdanum: ERROR reading gifti ",
                &file[..],
                b"\n",
            ]
            .concat(),
        );
        return Ok(None);
    }
    let kind = names::file_name_type(p, &file);
    if matches!(kind, names::format::VOLUME | names::format::GIFTI) {
        let t = [
            b"larmorx does not read annotations of this format yet: ",
            &file[..],
            b"\n",
        ];
        p.put_err(&t.concat());
        return Ok(None);
    }
    if kind != names::format::ANNOT {
        p.put_out(&[b"ERROR: unknown annotation file format ", &file[..], b"\n"].concat());
        return Ok(None);
    }
    let mut fp = match CFile::open(&file, b"r") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.error_printf(
                codes::NO_FILE,
                &[b"could not read annot file ", &file[..]].concat(),
            );
            return Ok(None);
        }
    };
    let shown = String::from_utf8_lossy(&file).into_owned();
    let n = s.position.len();
    let mut four = [0u8; 4];
    let got = fp.read_bytes(&mut four).0;
    let count = if got == 4 {
        i32::from_be_bytes(four)
    } else {
        0
    };
    if count != n as i32 {
        let t = format!("# elements ({count}) in {shown} and # vertices ({n}) don't match");
        p.error_printf(codes::NO_FILE, t.as_bytes());
        return Ok(None);
    }
    let mut rows = vec![0u8; 8 * n];
    let got = fp.read_bytes(&mut rows).0;
    if got < rows.len() {
        p.note(&FS_49, "the numbers that a short file lacks taken as 0");
    }
    let mut of = vec![0; n];
    for (entry, row) in rows
        .as_chunks::<8>()
        .0
        .iter()
        .enumerate()
        .take(got.div_ceil(8))
    {
        let number = |k: usize| i32::from_be_bytes([row[k], row[k + 1], row[k + 2], row[k + 3]]);
        let (v, region) = (number(0), number(4));
        match usize::try_from(v).ok().and_then(|v| of.get_mut(v)) {
            Some(to) => *to = region,
            None => {
                let t = format!(
                    "vertex out of range: annot file {shown} entry {entry} (vno={v} annot={region})\n"
                );
                p.error_printf(codes::NO_FILE, t.as_bytes());
                return Ok(None);
            }
        }
    }
    let more = fp.read_bytes(&mut four).0 == 4 && i32::from_be_bytes(four) == TABLE;
    let table = if more {
        p.ctab_read_from_binary(Some(Stream::C(&mut fp)))
    } else {
        None
    };
    Ok(Some(Annotation { of, table }))
}

/// `MRISwriteAnnotation`: 0, or the error's code after its message.
pub(crate) fn write(
    p: &mut Process,
    s: &Surface,
    a: &Annotation,
    name: &[u8],
) -> Result<i32, Stop> {
    let mut file = if has_folder(name) {
        name.to_vec()
    } else {
        in_labels(s, name, |n, side| n.starts_with(side))
    };
    if p.id_extension_from_name(&file).is_some() || file.ends_with(b".gii") {
        let t = [
            b"larmorx does not write annotations of this format yet: ",
            &file[..],
            b"\n",
        ];
        p.put_err(&t.concat());
        return Ok(codes::BAD_FILE);
    }
    if !file.ends_with(b".annot") {
        file.extend_from_slice(b".annot");
    }
    let file = names::name_to_write(p, &file)?;
    let mut fp = match CFile::open(&file, b"w") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.error_printf(
                codes::NO_FILE,
                &[b"could not write annot file ", &file[..]].concat(),
            );
            return Ok(codes::NO_FILE);
        }
    };
    let mut b = Vec::with_capacity(8 * a.of.len() + 8);
    b.extend_from_slice(&(a.of.len() as i32).to_be_bytes());
    for (v, region) in a.of.iter().enumerate() {
        b.extend_from_slice(&(v as i32).to_be_bytes());
        b.extend_from_slice(&region.to_be_bytes());
    }
    if a.table.is_some() {
        b.extend_from_slice(&TABLE.to_be_bytes());
    }
    if let (_, Some(e)) = fp.write_bytes(&b) {
        p.errno = e;
    }
    if a.table.is_some() {
        p.ctab_write_into_binary(a.table.as_ref(), Some(Stream::C(&mut fp)));
    }
    if let Err(e) = fp.close() {
        p.errno = e;
    }
    Ok(codes::NONE)
}
