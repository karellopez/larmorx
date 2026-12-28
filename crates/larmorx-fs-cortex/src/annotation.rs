// SPDX-License-Identifier: Apache-2.0
//! A parcellation: each vertex's region, in a file of its own, a volume of one voxel a vertex or a GIFTI file
//! (`specs/freesurfer-surfio.md` §81, §124.8 to §124.11).

use larmorx_core::defects::{FS_49, FS_53, FS_355};
use larmorx_fs_core::files::{file_exists, has_folder};
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::io::slots::Slots;
use larmorx_fs_core::io::{CFile, errno, ftype};
use larmorx_fs_core::labels::ctabops::find_annotation;
use larmorx_fs_core::mri::{ColorTable, Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Hemisphere, Surface, names, values};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::speech::say;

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

    /// The numbers of the regions with these names.
    pub fn named(&self, names: &[&[u8]]) -> Vec<i32> {
        let entries = self.table.iter().flat_map(|t| t.entries.iter().flatten());
        entries
            .filter(|e| names.contains(&e.name.as_slice()))
            .map(|e| e.rgbai[0] | (e.rgbai[1] << 8) | (e.rgbai[2] << 16))
            .collect()
    }
}

/// An annotation file as a volume of its regions' numbers in its colour table, a voxel a vertex (`ReadAnnotAsMRISeg`;
/// `specs/freesurfer-io.md` §119); none after its message.
pub(crate) fn as_volume(p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
    /// The intent of a volume of labels.
    const LABEL: i32 = 1;
    let mut file = match CFile::open_whole(name) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            say(p, &[b"ERROR: could not read ", name]);
            return Ok(None);
        }
    };
    let mut slots = Slots::new();
    let n = p.fread_int_in(&mut file, &mut slots, &FS_49);
    let mut m = p.mri_alloc(n, 1, 1, types::INT, 1, true)?;
    (m.intent, m.version) = (LABEL, (LABEL << 8) | 1);
    let mut of = vec![0i32; n.max(0) as usize];
    for _ in 0..n.max(0) {
        let v = p.fread_int_in(&mut file, &mut slots, &FS_49);
        let region = p.fread_int_in(&mut file, &mut slots, &FS_49);
        if v >= n {
            let text = format!("ERROR: ReadAnnotAsMRISeg(): vno = {v} >= num = {n}");
            say(p, &[text.as_bytes()]);
            return Ok(None);
        }
        match usize::try_from(v).ok().and_then(|v| of.get_mut(v)) {
            // (kept as a `float` on the way)
            Some(to) => *to = region as f32 as i32,
            None => p.note(&FS_53, "a vertex below 0 left out"),
        }
    }
    let mut tag = [0u8; 4];
    if file.read_bytes(&mut tag).0 != 4 {
        say(
            p,
            &[
                b"ERROR: ReadAnnotAsMRISeg(): no color table found in ",
                name,
            ],
        );
        return Ok(None);
    }
    if i32::from_be_bytes(tag) == TABLE {
        m.ct = p.ctab_read_from_binary(Some(Stream::C(&mut file)));
        if let Some(ct) = &m.ct {
            let head = format!(
                "colortable with {} entries read (originally ",
                ct.entries.len()
            );
            say(p, &[head.as_bytes(), &ct.fname, b")"]);
        }
    }
    if let Some(ct) = &m.ct {
        let hits = of.iter().filter(|v| **v != 0).count();
        let mut last = None;
        for v in &mut of {
            // (neighbours are mostly of one region)
            let to = match last {
                Some((colour, entry)) if colour == *v => entry,
                _ => find_annotation(ct, *v).max(0),
            };
            last = Some((*v, to));
            *v = to;
        }
        let text = format!("ReadAnnotAsMRISeg(): nhits = {hits}");
        say(p, &[text.as_bytes()]);
    }
    m.voxels = Some(of.iter().flat_map(|v| v.to_le_bytes()).collect());
    Ok(Some(m))
}

/// A name without a folder: in the surface's subject's `label` folder, after the hemisphere, unless `begins` says it has it.
fn in_labels(s: &Surface, name: &[u8], begins: impl Fn(&[u8], &[u8]) -> bool) -> Vec<u8> {
    let last = names::last_part(name);
    let side: &[u8] = match s.hemisphere {
        Hemisphere::Left => b"lh",
        _ => b"rh",
    };
    let folder = names::folder(&s.name);
    if begins(last, side) {
        [folder, b"/../label/", last].concat()
    } else {
        [folder, b"/../label/", side, b".", last].concat()
    }
}

/// The file's type, its name with `.annot` where that lacks one.
fn completed(p: &mut Process, mut file: Vec<u8>) -> (Vec<u8>, i32) {
    let kind = p.mri_identify(&file);
    if matches!(kind, ftype::MGH | ftype::NII | ftype::GIFTI) {
        return (file, kind);
    }
    if !file.ends_with(b".annot") {
        file.extend_from_slice(b".annot");
        // (FreeSurfer's programs write out here what they have said)
        p.flush();
    }
    (file, ANNOT)
}

/// A type of its own: an annotation file.
const ANNOT: i32 = i32::MIN;

/// `MRISreadAnnotation`: an annotation of the surface by its name; none after a message.
pub(crate) fn read(p: &mut Process, s: &Surface, name: &[u8]) -> Result<Option<Annotation>, Stop> {
    let mut file = name.to_vec();
    if !has_folder(name) {
        let own = in_labels(s, name, |n, side| n.starts_with(side));
        file = in_labels(s, name, |n, side| n.eq_ignore_ascii_case(side));
        if own != file {
            p.note(&FS_355, "the hemisphere before a name that has it");
            if p.mode().fix() {
                file = own;
            }
        }
    }
    if !file_exists(&file) {
        let volume = [&file[..], b".mgz"].concat();
        if file_exists(&volume) {
            file = volume;
        } else if file_exists(name) {
            file = name.to_vec();
        }
    }
    let (mut file, mut kind) = completed(p, file);
    if kind == ANNOT {
        let (to, gifti) = names::name_to_read(p, &file)?;
        file = to;
        if gifti {
            kind = ftype::GIFTI;
        }
    }
    match kind {
        ANNOT => Ok(Annotation::read(p, &file, s.position.len())),
        ftype::GIFTI => {
            let read = values::read_gifti(p, &file, s.position.len())?;
            Ok(read.map(|v| Annotation {
                of: v.annotation,
                table: v.table,
            }))
        }
        _ => segmentation(p, &file, s.position.len()),
    }
}

/// A volume of regions' numbers, a voxel a vertex, with its colour table (§124.10).
fn segmentation(p: &mut Process, file: &[u8], n: usize) -> Result<Option<Annotation>, Stop> {
    let who: &[u8] = b"__mrisreadseg2annot(): ";
    p.put_out(&[who, b"reading ", file, b" as a surface seg\n"].concat());
    let Some(m) = p.read_volume(file, ftype::UNKNOWN, true)? else {
        return Ok(None);
    };
    let Some(table) = m.ct.clone() else {
        p.put_out(&[b"ERROR: ", who, file, b" does not have a colortable\n"].concat());
        return Ok(None);
    };
    if m.geom.width as usize != n {
        let text = format!("={}, surf={n}\n", m.geom.width);
        p.put_out(
            &[
                b"ERROR: ",
                who,
                b"dimension mismatch ",
                file,
                text.as_bytes(),
            ]
            .concat(),
        );
        return Ok(None);
    }
    p.set_atable_from_ctable(Some(&table));
    let of = regions(p, crate::files::first_frame(&m).into_iter());
    Ok(Some(Annotation {
        of,
        table: Some(table),
    }))
}

/// The regions of places in FreeSurfer's list of regions, 0 for one that is not there, with the library's warnings.
pub(crate) fn regions(p: &mut Process, places: impl Iterator<Item = f32>) -> Vec<i32> {
    let (mut found, mut lost) = (0, 0);
    let mut last = None;
    let mut of = Vec::new();
    for place in places {
        // (what is no `int` is the lowest one, as an x86-64 processor makes it)
        let inside = (-2_147_483_648.0..2_147_483_648.0).contains(&place);
        let k = if inside { place as i32 } else { i32::MIN };
        let region = match last {
            Some((before, region)) if before == k => region,
            _ => p.index_to_annotation(k),
        };
        last = Some((k, region));
        if region == -1 {
            lost += 1;
        } else if k != 0 {
            found += 1;
        }
        of.push(region.max(0));
    }
    if found == 0 {
        p.put_out(b"WARNING: MRISseg2annot: no voxels matching ctab\n");
    }
    if lost > 0 {
        let text = format!("WARNING: MRISseg2annot: found {lost} voxels with no entry in ctab\n");
        p.put_out(text.as_bytes());
    }
    of
}

/// Each vertex's region by its place in the colour table (-1: none), or in FreeSurfer's own list of regions without one.
pub(crate) fn numbers(p: &mut Process, a: &Annotation) -> Vec<f32> {
    let mut find = |k: i32| match &a.table {
        Some(table) => find_annotation(table, k),
        None => p.annotation_to_index(k),
    };
    let mut last = None;
    let mut to = Vec::with_capacity(a.of.len());
    for &k in &a.of {
        let place = match last {
            Some((before, place)) if before == k => place,
            _ => find(k),
        };
        last = Some((k, place));
        to.push(place as f32);
    }
    to
}

/// `MRISwriteAnnotation`: the annotation of a surface into a file by its name; the status.
pub(crate) fn write(
    p: &mut Process,
    s: &Surface,
    a: &Annotation,
    name: &[u8],
) -> Result<i32, Stop> {
    let file = if has_folder(name) {
        name.to_vec()
    } else {
        in_labels(s, name, |n, side| n.starts_with(side))
    };
    let (mut file, mut kind) = completed(p, file);
    if kind == ANNOT {
        file = names::name_to_write(p, &file)?;
        if file.ends_with(b".gii") {
            kind = ftype::GIFTI;
        }
    }
    match kind {
        ANNOT => {}
        ftype::GIFTI => return values::write_gifti_labels(p, &a.of, a.table.as_ref(), &file),
        _ => return as_segmentation(p, s, a, &file),
    }
    let mut to = match CFile::open(&file, b"wb") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let text = [b"could not write annot file ", &file[..]].concat();
            p.error_printf(codes::NO_FILE, &text);
            return Ok(codes::NO_FILE);
        }
    };
    let mut b = Vec::with_capacity(8 * a.of.len() + 8);
    b.extend((a.of.len() as i32).to_be_bytes());
    for (v, region) in (0i32..).zip(&a.of) {
        b.extend(v.to_be_bytes());
        b.extend(region.to_be_bytes());
    }
    if a.table.is_some() {
        b.extend(TABLE.to_be_bytes());
    }
    to.write_bytes(&b);
    if let Some(t) = &a.table {
        p.ctab_write_into_binary(Some(t), Some(Stream::C(&mut to)));
    }
    Ok(codes::NONE)
}

/// The regions' places in the colour table as a volume.
fn as_segmentation(p: &mut Process, s: &Surface, a: &Annotation, file: &[u8]) -> Result<i32, Stop> {
    let who: &[u8] = b"MRISurfAnnotation::writeAnnotation((): writing ";
    p.put_out(&[who, file, b" as a surface seg\n"].concat());
    let n = a.of.len() as i32;
    let mut m = p.mri_alloc_sequence(n, 1, 1, types::INT, 1)?;
    let of = |k: i32| find_annotation(a.table.as_ref()?, k).try_into().ok();
    let place = |&k: &i32| of(k).unwrap_or(0u32).to_le_bytes();
    m.voxels = Some(a.of.iter().flat_map(place).collect());
    p.copy_vol_geom_to_mri(&mut m, &s.geometry);
    m.ct.clone_from(&a.table);
    m.version = SEGMENTATION;
    let hits = a.of.iter().filter(|&&k| k != 0).count();
    p.put_out(format!("MRISannot2seg(): nhits = {hits}\n").as_bytes());
    p.write_named(&mut m, file)
}

/// The version of a volume that holds regions.
const SEGMENTATION: i32 = 1 << 8 | 1;
