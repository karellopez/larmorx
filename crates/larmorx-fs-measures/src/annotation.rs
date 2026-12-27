// SPDX-License-Identifier: Apache-2.0
//! Annotations: which region each vertex of a surface belongs to (`specs/freesurfer-surfio.md` §81, §124.8 to §124.11), as an annotation file, a
//! GIFTI file of labels or a volume of one voxel a vertex; and an annotation file read as such a volume (`specs/freesurfer-io.md` §119).

use crate::on_surface::first_frame;
use larmorx_core::defects::{FS_49, FS_126, FS_355, FS_624, FS_2439};
use larmorx_fs_core::files::{has_folder, path_of};
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::io::{CFile, ftype};
use larmorx_fs_core::labels::ctabops::find_annotation;
use larmorx_fs_core::mri::{ColorTable, Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::gifti_parts::{read_regions, write_colours};
use larmorx_fs_surf::values::write_gifti_labels;
use larmorx_fs_surf::{Hemisphere, Surface, names};
use larmorx_fs_volumes::formats::AnyFormat;

/// The regions of a surface's vertices, by their colour's number, and the regions' names and colours.
#[derive(Clone, Debug, Default)]
pub(crate) struct Annotation {
    pub of: Vec<i32>,
    pub table: Option<ColorTable>,
}

/// The number before a colour table in an annotation file.
const TABLE: i32 = 1;
/// A volume's version when it holds a region a vertex.
const REGIONS: i32 = 1 << 8 | 1;
/// FreeSurfer's buffer for a name.
const BUFFER: usize = 1024;

fn readable(name: &[u8]) -> bool {
    std::fs::File::open(path_of(name)).is_ok()
}

fn number(row: &[u8], k: usize) -> i32 {
    i32::from_be_bytes([row[k], row[k + 1], row[k + 2], row[k + 3]])
}

/// A name's last part without what follows its last `#` and its last `@`.
fn plain(name: &[u8]) -> &[u8] {
    let mut last = names::last_part(name);
    for mark in *b"#@" {
        if let Some(k) = last.iter().rposition(|&b| b == mark) {
            last = &last[..k];
        }
    }
    last
}

fn side(s: &Surface) -> &'static [u8] {
    if s.hemisphere == Hemisphere::Left {
        b"lh"
    } else {
        b"rh"
    }
}

/// A name without a folder among the subject's labels, after its hemisphere unless it has one.
fn among_labels(s: &Surface, name: &[u8], has: bool) -> Vec<u8> {
    let side: &[u8] = if has { b"" } else { side(s) };
    let dot: &[u8] = if has { b"" } else { b"." };
    [
        names::folder(&s.name),
        b"/../label/",
        side,
        dot,
        plain(name),
    ]
    .concat()
}

/// A file's type; another than an annotation's, a volume's or GIFTI's means an annotation file, its ending added.
fn typed(p: &mut Process, mut file: Vec<u8>) -> (Vec<u8>, i32) {
    let mut kind = p.mri_identify(&file);
    if !matches!(kind, ftype::MGH | ftype::NII | ftype::GIFTI | ftype::ANNOT) {
        file.extend_from_slice(b".annot");
        kind = ftype::ANNOT;
    }
    if file.len() >= BUFFER {
        p.note(&FS_126, "a name of 1,024 bytes or more taken whole");
    }
    (file, kind)
}

fn sided(name: &[u8]) -> bool {
    let last = plain(name);
    last.starts_with(b"lh") || last.starts_with(b"rh")
}

/// The file that a name to be read means, and its type.
fn to_read(p: &mut Process, s: &Surface, name: &[u8]) -> Result<(Vec<u8>, i32), Stop> {
    let there = |has: bool| {
        let file = if has_folder(name) {
            name.to_vec()
        } else {
            among_labels(s, name, has)
        };
        let volume = [&file[..], b".mgz"].concat();
        if readable(&file) || !(readable(&volume) || readable(name)) {
            file
        } else if readable(&volume) {
            volume
        } else {
            name.to_vec()
        }
    };
    let mut file = there(sided(name));
    let theirs = there(plain(name).eq_ignore_ascii_case(side(s)));
    if file != theirs {
        p.note(&FS_355, "the hemisphere before a name that has it");
        if p.mode().reproduce() {
            file = theirs;
        }
    }
    let (file, kind) = typed(p, file);
    if kind == ftype::ANNOT {
        let (file, gifti) = names::name_to_read(p, &file)?;
        return Ok((file, if gifti { ftype::GIFTI } else { kind }));
    }
    Ok((file, kind))
}

/// `MRISreadAnnotation`: none after its message.
pub(crate) fn read(p: &mut Process, s: &Surface, name: &[u8]) -> Result<Option<Annotation>, Stop> {
    read_as(p, s, name, None, None)
}

/// [`read`] from one data array of a GIFTI file, `only`, and with `table` in the place of the file's colours.
pub(crate) fn read_as(
    p: &mut Process,
    s: &Surface,
    name: &[u8],
    only: Option<i32>,
    table: Option<&ColorTable>,
) -> Result<Option<Annotation>, Stop> {
    let n = s.position.len();
    let (file, kind) = to_read(p, s, name)?;
    match kind {
        ftype::GIFTI => of_gifti(p, &file, n, only, table),
        ftype::MGH | ftype::NII => of_volume(p, &file, n, table),
        _ => Ok(of_annotation(p, &file, n, table)),
    }
}

fn of_gifti(
    p: &mut Process,
    file: &[u8],
    n: usize,
    only: Option<i32>,
    table: Option<&ColorTable>,
) -> Result<Option<Annotation>, Stop> {
    let Some((v, own)) = read_regions(p, file, n, only, table)? else {
        return Ok(None);
    };
    if own && p.mode().reproduce() {
        p.note(&FS_2439, "the labels left to the file's own surface");
        return Ok(Some(Annotation {
            of: vec![0; n],
            table: None,
        }));
    }
    if own {
        p.note(&FS_2439, "the file's labels");
    }
    if v.annotation.len() != n {
        let m = v.annotation.len();
        let t = format!(" has a surface of {m} vertices, not of {n}\n");
        p.put_err(&[b"larmorx: the annotation ", file, t.as_bytes()].concat());
        return Ok(None);
    }
    Ok(Some(Annotation {
        of: v.annotation,
        table: v.table,
    }))
}

/// The rows of an annotation file after its count: a vertex and its region each.
fn rows(p: &mut Process, fp: &mut CFile, n: usize) -> Vec<u8> {
    let mut rows = vec![0u8; 8 * n];
    let got = fp.read_bytes(&mut rows).0;
    if got < rows.len() {
        p.note(&FS_49, "the numbers that a short file lacks left out");
        rows.truncate(got / 8 * 8);
    }
    rows
}

fn of_annotation(
    p: &mut Process,
    file: &[u8],
    n: usize,
    given: Option<&ColorTable>,
) -> Option<Annotation> {
    let shown = String::from_utf8_lossy(file).into_owned();
    let mut fp = match CFile::open(file, b"r") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.error_printf(
                codes::NO_FILE,
                &[b"could not read annot file ", file].concat(),
            );
            return None;
        }
    };
    let mut four = [0u8; 4];
    let whole = fp.read_bytes(&mut four).0 == 4;
    let count = if whole { number(&four, 0) } else { 0 };
    if count != n as i32 {
        let t = format!("# elements ({count}) in {shown} and # vertices ({n}) don't match");
        p.error_printf(codes::NO_FILE, t.as_bytes());
        return None;
    }
    let mut of = vec![0; n];
    for (entry, row) in rows(p, &mut fp, n).as_chunks::<8>().0.iter().enumerate() {
        let (v, region) = (number(row, 0), number(row, 4));
        let Some(to) = usize::try_from(v).ok().and_then(|v| of.get_mut(v)) else {
            let t = format!(
                "vertex out of range: annot file {shown} entry {entry} (vno={v} annot={region})\n"
            );
            p.error_printf(codes::NO_FILE, t.as_bytes());
            return None;
        };
        *to = region;
    }
    if let Some(t) = given {
        let table = Some(t.clone());
        return Some(Annotation { of, table });
    }
    let more = fp.read_bytes(&mut four).0 == 4 && number(&four, 0) == TABLE;
    let table = if more {
        p.ctab_read_from_binary(Some(Stream::C(&mut fp)))
    } else {
        None
    };
    Some(Annotation { of, table })
}

/// The first frame of a volume as whole numbers.
fn numbers(p: &mut Process, m: &Mri) -> Result<Vec<i32>, Stop> {
    let g = &m.geom;
    let count = (i64::from(g.width) * i64::from(g.height) * i64::from(g.depth)).max(0) as usize;
    if let (types::INT, Some(b)) = (m.kind, m.voxels.as_deref()) {
        let own = |b: &[u8; 4]| i32::from_le_bytes(*b) as f32 as i32;
        return Ok(b.as_chunks::<4>().0.iter().take(count).map(own).collect());
    }
    let of = |v: &f32| *v as i32;
    Ok(first_frame(p, m, count)?.iter().map(of).collect())
}

/// `__mrisreadseg2annot`: the regions by their place in a volume's colour table.
fn of_volume(
    p: &mut Process,
    file: &[u8],
    n: usize,
    given: Option<&ColorTable>,
) -> Result<Option<Annotation>, Stop> {
    let shown = String::from_utf8_lossy(file).into_owned();
    p.put_out(format!("__mrisreadseg2annot(): reading {shown} as a surface seg\n").as_bytes());
    let Some(mut m) = p.read_volume(file, ftype::UNKNOWN, true)? else {
        return Ok(None);
    };
    if let Some(t) = given {
        p.put_out(b"__mrisreadseg2annot: Use Customized Colortable\n");
        m.ct = Some(t.clone());
    }
    let Some(table) = &m.ct else {
        let t = format!("ERROR: __mrisreadseg2annot(): {shown} does not have a colortable\n");
        p.put_out(t.as_bytes());
        return Ok(None);
    };
    if m.geom.width != n as i32 {
        let w = m.geom.width;
        let t = format!("ERROR: __mrisreadseg2annot(): dimension mismatch {shown}={w}, surf={n}\n");
        p.put_out(t.as_bytes());
        return Ok(None);
    }
    let earlier = !p.annotation_table().is_empty();
    p.set_atable_from_ctable(Some(table));
    let own = |k: i32| {
        let e = usize::try_from(k)
            .ok()
            .and_then(|k| table.entries.get(k)?.as_ref());
        e.map_or(-1, |e| e.rgbai[0] | e.rgbai[1] << 8 | e.rgbai[2] << 16)
    };
    let (mut some, mut missing, mut other) = (false, 0, false);
    let mut last = (0, None);
    let mut of = numbers(p, &m)?;
    of.truncate(n);
    for v in &mut of {
        let k = *v;
        let region = match last {
            (last, Some(region)) if last == k => region,
            _ => {
                let program = p.index_to_annotation(k);
                other |= earlier && program != own(k);
                let region = if earlier && !p.mode().reproduce() {
                    own(k)
                } else {
                    program
                };
                last = (k, Some(region));
                region
            }
        };
        if region < 0 {
            missing += 1;
            *v = 0;
        } else {
            some |= k != 0;
            *v = region;
        }
    }
    if other {
        p.note(&FS_624, "each volume's own colour table");
    }
    if !some {
        p.put_out(b"WARNING: MRISseg2annot: no voxels matching ctab\n");
    }
    if missing > 0 {
        let t = format!("WARNING: MRISseg2annot: found {missing} voxels with no entry in ctab\n");
        p.put_out(t.as_bytes());
    }
    Ok(Some(Annotation { of, table: m.ct }))
}

/// `MRISwriteAnnotation`: 0, or the error's code after its message.
pub(crate) fn write(
    p: &mut Process,
    s: &Surface,
    a: &Annotation,
    name: &[u8],
) -> Result<i32, Stop> {
    write_as(p, s, a, name, true)
}

/// [`write`]; a GIFTI file without `labels` holds each vertex's colour in the place of its label.
pub(crate) fn write_as(
    p: &mut Process,
    s: &Surface,
    a: &Annotation,
    name: &[u8],
    labels: bool,
) -> Result<i32, Stop> {
    let mut file = name.to_vec();
    if !has_folder(name) {
        file = among_labels(s, name, sided(name));
        if p.env.is_set("FS_POSIX") {
            file = [b"./", names::last_part(&file)].concat();
        }
    }
    let (mut file, mut kind) = typed(p, file);
    if kind == ftype::ANNOT {
        let to = names::name_to_write(p, &file)?;
        if to != file {
            (file, kind) = (to, ftype::GIFTI);
        }
    }
    match kind {
        ftype::GIFTI if labels => return write_gifti_labels(p, &a.of, a.table.as_ref(), &file),
        ftype::GIFTI => return Ok(write_colours(p, &a.of, &file)),
        ftype::MGH | ftype::NII => return write_volume(p, s, a, &file),
        _ => {}
    }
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

/// `MRISurfAnnotation::writeAnnotation`: each vertex's place in the colour table, as a volume.
fn write_volume(p: &mut Process, s: &Surface, a: &Annotation, file: &[u8]) -> Result<i32, Stop> {
    let t = [
        b"MRISurfAnnotation::writeAnnotation((): writing ",
        file,
        b" as a surface seg\n",
    ];
    p.put_out(&t.concat());
    let mut m = p.mri_alloc_sequence(a.of.len() as i32, 1, 1, types::INT, 1)?;
    let mut last = None;
    let mut voxels = Vec::with_capacity(4 * a.of.len());
    for &region in &a.of {
        let place = match last {
            Some((of, place)) if of == region => place,
            _ => match &a.table {
                Some(t) => find_annotation(t, region),
                None => p.annotation_to_index(region),
            },
        };
        last = Some((region, place));
        voxels.extend_from_slice(&place.max(0).to_le_bytes());
    }
    m.voxels = Some(voxels);
    let hits = a.of.iter().filter(|&&r| r != 0).count();
    p.put_out(format!("MRISannot2seg(): nhits = {hits}\n").as_bytes());
    m.ct.clone_from(&a.table);
    m.version = REGIONS;
    let (g, from) = (&mut m.geom, &s.geometry);
    (g.xsize, g.ysize, g.zsize) = (from.xsize, from.ysize, from.zsize);
    (g.x, g.y, g.z, g.c) = (from.x, from.y, from.z, from.c);
    p.write_named(&mut m, file)
}

/// The region's number of each voxel of an annotation read as a volume, and the regions' names; none after a message.
pub(crate) fn as_volume(p: &mut Process, name: &[u8]) -> Result<Option<Annotation>, Stop> {
    if p.mri_identify(name) == ftype::ANNOT {
        // (a name without a folder is told with this one's)
        let file = if has_folder(name) {
            name.to_vec()
        } else {
            let here = std::env::current_dir().unwrap_or_default();
            [here.to_string_lossy().as_bytes(), b"/", name].concat()
        };
        return Ok(of_file(p, &file));
    }
    let Some(m) = p.read_volume(name, ftype::UNKNOWN, true)? else {
        return Ok(None);
    };
    let of = numbers(p, &m)?;
    Ok(Some(Annotation { of, table: m.ct }))
}

/// `ReadAnnotAsMRISeg`.
fn of_file(p: &mut Process, name: &[u8]) -> Option<Annotation> {
    let shown = String::from_utf8_lossy(name).into_owned();
    let mut fp = match CFile::open(name, b"r") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.put_out(format!("ERROR: could not read {shown}\n").as_bytes());
            return None;
        }
    };
    let mut four = [0u8; 4];
    let whole = fp.read_bytes(&mut four).0 == 4;
    let n = if whole { number(&four, 0) } else { 0 };
    let mut colours = vec![0i32; n.max(0) as usize];
    for row in rows(p, &mut fp, colours.len()).as_chunks::<8>().0 {
        let [v, colour] =
            [0, 4].map(|k| i32::from_be_bytes([row[k], row[k + 1], row[k + 2], row[k + 3]]));
        if v >= n {
            p.put_out(format!("ERROR: ReadAnnotAsMRISeg(): vno = {v} >= num = {n}\n").as_bytes());
            return None;
        }
        if let Ok(v) = usize::try_from(v) {
            // (a number of a volume's voxel goes through single precision)
            colours[v] = colour as f32 as i32;
        }
    }
    if fp.read_bytes(&mut four).0 != 4 {
        p.put_out(
            format!("ERROR: ReadAnnotAsMRISeg(): no color table found in {shown}\n").as_bytes(),
        );
        return None;
    }
    let table = if i32::from_be_bytes(four) == TABLE {
        p.ctab_read_from_binary(Some(Stream::C(&mut fp)))
    } else {
        None
    };
    let Some(table) = table else {
        return Some(Annotation {
            of: colours,
            table: None,
        });
    };
    let begins = format!(
        "colortable with {} entries read (originally ",
        table.entries.len()
    );
    p.put_out(&[begins.as_bytes(), &table.fname[..], b")\n"].concat());
    let hits = colours.iter().filter(|&&c| c != 0).count();
    let mut last = (0, find_annotation(&table, 0).max(0));
    for c in &mut colours {
        if *c != last.0 {
            last = (*c, find_annotation(&table, *c).max(0));
        }
        *c = last.1;
    }
    p.put_out(format!("ReadAnnotAsMRISeg(): nhits = {hits}\n").as_bytes());
    Some(Annotation {
        of: colours,
        table: Some(table),
    })
}
