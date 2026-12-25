// SPDX-License-Identifier: Apache-2.0
//! A number per vertex in a file: curvature, sulcal depth, area, thickness (`specs/freesurfer-surfio.md` §80, §122.1).

use larmorx_core::defects::{FS_126, FS_356};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::{CFile, ftype};
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::{Process, Stop, codes};

use crate::forms::{gifti, vtk};
use crate::names::{self, c_str, folder, format, last_part, text};
use crate::surface::{Hemisphere, Surface};
use crate::write::put;

/// The first three bytes of the new binary format.
const MAGIC: [u8; 3] = [0xff; 3];
/// FreeSurfer's buffer for a name.
const BUFFER: usize = 1024;
/// A volume's version when it holds one number per vertex.
const SHAPE_VERSION: i32 = 2 << 8 | 1;

/// The file a name means for writing values (`MRISwriteCurvature_getfilename`, §80), and its type.
pub fn name_of_values(p: &mut Process, s: &Surface, name: &[u8]) -> Result<(Vec<u8>, i32), Stop> {
    let name = c_str(name);
    let has_folder = larmorx_fs_core::files::has_folder(name);
    let (dir, last) = if has_folder {
        let mut last = last_part(name);
        for c in *b"#@" {
            if let Some(i) = last.iter().rposition(|&b| b == c) {
                last = &last[..i];
            }
        }
        (folder(name).to_vec(), last)
    } else if p.env.is_set("FS_POSIX") {
        (b".".to_vec(), name)
    } else {
        (folder(&s.name).to_vec(), name)
    };
    if [&dir[..], last, &s.name].iter().any(|n| n.len() >= BUFFER) {
        p.note(
            &FS_356,
            "a name's part of 1,024 bytes or more taken whole (FreeSurfer writes past its buffer)",
        );
    }
    let sided =
        last.iter().position(|&b| b == b'.') == Some(2) && matches!(&last[..2], b"lh" | b"rh");
    let side: &[u8] = match s.hemisphere {
        _ if sided => b"",
        Hemisphere::Neither => b"unknown.",
        h => h.prefix(),
    };
    let mut file = text(&[&dir, b"/", side, last]);
    if file.len() >= BUFFER {
        if p.mode().reproduce() {
            let line = match (has_folder, p.env.is_set("FS_POSIX"), sided) {
                (true, _, false) => 6753,
                (true, _, true) => 6759,
                (false, true, false) => 6720,
                (false, true, true) => 6735,
                (false, false, false) => 6726,
                (false, false, true) => 6741,
            };
            p.note(&FS_126, "a name of 1,024 bytes or more cut to 1,023");
            p.put_err(
                format!("MRISwriteCurvature_getfilename: Truncation on line {line}\n").as_bytes(),
            );
            file.truncate(BUFFER - 1);
        } else {
            p.note(
                &FS_126,
                "a name of 1,024 bytes or more taken whole (FreeSurfer cuts it to 1,023)",
            );
        }
    }
    let mut kind = p.mri_identify(&file);
    if names::file_name_type(p, &file) == format::ASCII {
        kind = ftype::ASCII;
    }
    if !matches!(
        kind,
        ftype::MGH | ftype::NII | ftype::GIFTI | ftype::ASCII | ftype::VTK
    ) {
        kind = -1;
        let to = names::name_to_write(p, &file)?;
        if to != file {
            (file, kind) = (to, ftype::GIFTI);
        }
    }
    Ok((file, kind))
}

/// `MRISwriteCurvature(surface, name)` of the values `v`: 0, or the error's code after a message.
pub fn write_values(p: &mut Process, s: &Surface, v: &[f32], name: &[u8]) -> Result<i32, Stop> {
    write_values_called(p, s, v, name, None)
}

/// `mrisWriteAsciiCurvatureFile` (§57): a vertex's number, position and value a line.
fn text_values(p: &mut Process, s: &Surface, v: &[f32], file: &[u8]) -> Result<i32, Stop> {
    let fp = match CFile::open(file, b"w") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let msg = text(&[
                b"mrisWriteAsciiCurvatureFile() could not open output file ",
                file,
                b".\n",
            ]);
            p.error_exit(codes::BAD_FILE, &msg)?;
            return Ok(codes::BAD_FILE);
        }
    };
    let mut b = Vec::with_capacity(48 * v.len());
    for (k, (at, v)) in s.position.triples().zip(v).enumerate() {
        if s.ripped.as_ref().is_some_and(|r| r.vertices[k] != 0) {
            continue;
        }
        b.extend(format!("{k:03}").as_bytes());
        for x in at.iter().chain([v]) {
            b.extend(sprintf_f64(b" %2.5f", f64::from(*x)));
        }
        b.push(b'\n');
    }
    put(p, fp, &b);
    Ok(codes::NONE)
}

/// [`write_values`] with the values' own name, which a GIFTI file keeps.
pub fn write_values_called(
    p: &mut Process,
    s: &Surface,
    v: &[f32],
    name: &[u8],
    called: Option<&[u8]>,
) -> Result<i32, Stop> {
    assert_eq!(v.len(), s.mesh.vertices(), "a value per vertex");
    let (file, kind) = name_of_values(p, s, name)?;
    if p.gdiag & DIAG_SHOW != 0 {
        p.put_out(&text(&[
            b"writing curvature file ",
            &file,
            format!(" type {kind}\n").as_bytes(),
        ]));
    }
    match kind {
        ftype::MGH | ftype::NII => {
            let mut m = p.mri_alloc_sequence(v.len() as i32, 1, 1, types::FLOAT, 1)?;
            m.version = SHAPE_VERSION;
            m.voxels = Some(v.iter().flat_map(|v| v.to_le_bytes()).collect());
            return p.mri_write(&mut m, &file, -1);
        }
        -1 => {}
        ftype::ASCII => return text_values(p, s, v, &file),
        ftype::VTK => {
            vtk::write(p, s, &file)?;
            vtk::append_values(p, v, &file);
            return Ok(codes::NONE);
        }
        _ => return Ok(gifti::write_shape(p, v, &file, called)),
    }
    let mut b = Vec::with_capacity(15 + 4 * v.len());
    b.extend(MAGIC);
    for n in [v.len() as i32, s.mesh.faces().len() as i32, 1] {
        b.extend(n.to_be_bytes());
    }
    b.extend(v.iter().flat_map(|v| v.to_be_bytes()));
    let mut fp = match CFile::open(&file, b"wb") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.error_printf(
                codes::NO_FILE,
                &text(&[b"MRISwriteCurvature: could not open ", &file]),
            );
            return Ok(codes::NO_FILE);
        }
    };
    let (_, e) = fp.write_bytes(&b);
    if let Some(e) = e.or(fp.close().err()) {
        p.errno = e;
    }
    Ok(codes::NONE)
}

/// What a GIFTI file says of each vertex of a surface that has `vertices` of them: its curvature (a shape), its region and
/// the colours that name them (labels); nothing after a message.
pub fn read_gifti(
    p: &mut Process,
    name: &[u8],
    vertices: usize,
) -> Result<Option<crate::surface::Values>, Stop> {
    gifti::read_onto(p, name, vertices)
}

/// A region a vertex as a GIFTI file of labels: 0, or the error's code after a message.
pub fn write_gifti_labels(
    p: &mut Process,
    regions: &[i32],
    table: Option<&larmorx_fs_core::mri::ColorTable>,
    name: &[u8],
) -> Result<i32, Stop> {
    gifti::write_labels(p, regions, table, name)
}
