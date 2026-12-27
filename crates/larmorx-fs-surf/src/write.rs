// SPDX-License-Identifier: Apache-2.0
//! A surface written (`specs/freesurfer-surfio.md` §82, §76, §77): the whole file made in memory and written at once.

use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::io::tags::tag;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::process::{Process, Stop, codes};
use larmorx_fs_core::sse;

use crate::forms;
use crate::names::{self, text};
use crate::quadrangle::{FLOATS, combined};
use crate::read::TRIANGLES;
use crate::surface::{Surface, kind};
use crate::triangle::verbose;

const SCANNER: &[u8] = b"NIFTI_XFORM_SCANNER_ANAT";
const UNKNOWN: &[u8] = b"NIFTI_XFORM_UNKNOWN";
const TALAIRACH: &[u8] = b"NIFTI_XFORM_TALAIRACH";

/// `MRISwrite(surface, name)`: the surface in the format its name says; 0, or the error's code after a message.
pub fn mris_write(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    let mut name = names::c_str(name).to_vec();
    names::fits(p, name.len())?;
    let mut kind = names::file_name_type(p, &name);
    if !names::own_format(kind) {
        name = names::name_to_write(p, &name)?;
        kind = names::file_name_type(p, &name);
    }
    if names::own_format(kind) {
        return forms::write(p, s, &name, kind);
    }
    if s.kind == kind::TRIANGLE {
        triangles(p, s, &name)
    } else {
        quadrangles(p, s, &name)
    }
}

/// A file made; its message and code when it cannot be.
fn create(p: &mut Process, name: &[u8], who: &str) -> Result<CFile, i32> {
    CFile::open(name, b"w").map_err(|e| {
        p.errno = e;
        let msg = text(&[who.as_bytes(), b"(", name, b"): can't create file\n"]);
        p.error_printf(codes::BAD_FILE, &msg);
        p.gerror
    })
}

/// The vertices that were not taken out of a surface, as a binary patch file (`MRISwritePatch`, §124.1): each one's number and place;
/// `border`: next to one that was.
pub fn write_binary_patch(
    p: &mut Process,
    s: &Surface,
    border: &[bool],
    name: &[u8],
) -> Result<i32, Stop> {
    let there = |v: usize| (s.ripped.as_ref()).is_none_or(|r| r.vertices[v] == 0);
    let kept: Vec<usize> = (0..s.position.len()).filter(|&v| there(v)).collect();
    if verbose(p) {
        let t = format!("writing surface patch with npts={} to ", kept.len());
        p.put_out(&text(&[t.as_bytes(), name, b"\n"]));
    }
    let mut fp = match CFile::open(name, b"wb") {
        Ok(fp) => fp,
        Err(e) => {
            p.errno = e;
            let t = text(&[b"MRISwritePatch: can't create file ", name, b"\n"]);
            p.error_printf(codes::NO_FILE, &t);
            return Ok(codes::NO_FILE);
        }
    };
    let mut b = Vec::with_capacity(8 + 16 * kept.len());
    int(&mut b, -1);
    int(&mut b, kept.len() as i32);
    for (v, at) in s.position.triples().enumerate().filter(|&(v, _)| there(v)) {
        let number = v as i32 + 1;
        int(&mut b, if border[v] { -number } else { number });
        for c in at {
            b.extend_from_slice(&c.to_be_bytes());
        }
    }
    fp.write_bytes(&b);
    if let Err(e) = fp.close() {
        p.errno = e;
    }
    Ok(codes::NONE)
}

/// The bytes made so far written, whatever comes next.
pub(crate) fn put(p: &mut Process, mut fp: CFile, bytes: &[u8]) {
    let (_, e) = fp.write_bytes(bytes);
    if let Some(e) = e.or(fp.close().err()) {
        p.errno = e;
    }
}

fn int(b: &mut Vec<u8>, v: i32) {
    b.extend_from_slice(&v.to_be_bytes());
}

fn three(b: &mut Vec<u8>, v: u32) {
    b.extend_from_slice(&v.to_be_bytes()[1..]);
}

/// A tag's number, length and bytes.
fn tagged(b: &mut Vec<u8>, t: i32, bytes: &[u8]) {
    int(b, t);
    b.extend_from_slice(&(bytes.len() as i64).to_be_bytes());
    b.extend_from_slice(bytes);
}

/// Every position, three big-endian floats a vertex.
fn positions(b: &mut Vec<u8>, s: &Surface) {
    let at = b.len();
    b.resize(at + 12 * s.position.len(), 0);
    for (to, t) in b[at..]
        .as_chunks_mut::<12>()
        .0
        .iter_mut()
        .zip(s.position.triples())
    {
        for (to, v) in to.as_chunks_mut::<4>().0.iter_mut().zip(t) {
            *to = v.to_be_bytes();
        }
    }
}

/// The real-RAS flag, the geometry and a group's area.
fn common_tags(p: &mut Process, b: &mut Vec<u8>, s: &Surface) {
    int(b, tag::OLD_USEREALRAS);
    int(b, s.real_ras);
    int(b, tag::OLD_SURF_GEOM);
    b.extend_from_slice(&p.write_vol_geom(&s.geometry));
    // (NaN counts as an area)
    if !matches!(s.group_area.abs(), a if a < f32::EPSILON) {
        let cm2 = sse::widen(sse::div32(s.group_area, 100.0));
        p.put_out(&text(&[
            b"writing group avg surface area ",
            &sprintf_f64(b"%2.0f", cm2),
            b" cm^2 into surface file\n",
        ]));
        tagged(b, tag::GROUP_AVG_SURFACE_AREA, &s.group_area.to_be_bytes());
    }
}

fn command_tags(b: &mut Vec<u8>, s: &Surface) {
    for c in &s.commands {
        tagged(b, tag::CMDLINE, &text(&[c, b"\0"]));
    }
}

/// `MRISwriteTriangularSurface` (§76).
fn triangles(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    let user = ["USER", "LOGNAME"]
        .iter()
        .find_map(|v| p.env.get(v))
        .unwrap_or(b"UNKNOWN")
        .to_vec();
    let bare = p.env.is_set("TRIANGULARSURFACE_NOEXTRA_WRITE");
    if bare {
        p.put_out(b"[INFO]: NO TRIANGULARSURFACE EXTRA - created by line & cmds\n");
    }
    let date = p.current_date_time(true);
    if verbose(p) {
        p.put_out(&text(&[
            b"writing surface file ",
            name,
            b", created by ",
            &user,
            b" on ",
            &date,
            b".\n",
        ]));
    }
    let fp = match create(p, name, "MRISwriteTriangularSurface") {
        Ok(f) => f,
        Err(code) => return Ok(code),
    };
    let (nv, faces) = (s.position.len(), s.mesh.faces());
    let mut b = Vec::with_capacity(12 * (nv + faces.len()) + 2048);
    three(&mut b, TRIANGLES as u32);
    if !bare {
        b.extend_from_slice(&text(&[b"created by ", &user, b" on ", &date, b"\n\n"]));
    }
    int(&mut b, nv as i32);
    int(&mut b, faces.len() as i32);
    positions(&mut b, s);
    let at = b.len();
    b.resize(at + 12 * faces.len(), 0);
    for (to, v) in b[at..]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(faces.as_flattened())
    {
        *to = v.to_be_bytes();
    }
    common_tags(p, &mut b, s);
    if !bare {
        command_tags(&mut b, s);
    }
    let spaces = space_tags(p, &mut b, s);
    put(p, fp, &b);
    spaces?;
    Ok(0)
}

/// The space of a surface's positions, the one a matrix takes them to, and the matrix (none when it cannot be had).
pub(crate) type Space = (&'static [u8], &'static [u8], Matrix);

pub(crate) fn space_of(p: &mut Process, s: &Surface) -> Result<Option<Space>, Stop> {
    let valid = s.geometry.valid != 0;
    let (from, to, m) = if s.real_ras != 0 {
        if valid {
            let scanner = p.vg_i_to_r(&s.geometry)?;
            let tkregister = p.tkr_vox2ras_from_vol_geom(&s.geometry)?;
            (SCANNER, UNKNOWN, between(p, &tkregister, &scanner)?)
        } else {
            (SCANNER, SCANNER, Some(identity()))
        }
    } else if valid {
        let scanner = p.vg_i_to_r(&s.geometry)?;
        let tkregister = p.tkr_vox2ras_from_vol_geom(&s.geometry)?;
        (UNKNOWN, SCANNER, between(p, &scanner, &tkregister)?)
    } else {
        match s.to_talairach() {
            Some(m) if m.rows == 4 && m.cols == 4 => (UNKNOWN, TALAIRACH, Some(m.clone())),
            _ => (UNKNOWN, UNKNOWN, Some(identity())),
        }
    };
    Ok(m.map(|m| (from, to, m)))
}

/// The space tags (`__MRISwriteTriangularSurfaceTags`).
fn space_tags(p: &mut Process, b: &mut Vec<u8>, s: &Surface) -> Result<(), Stop> {
    let Some((from, to, m)) = space_of(p, s)? else {
        p.put_out(b"[ERROR] __MRISwriteTriangularSurfaceTags(): couldn't obtain MatrixData\n");
        return Err(Stop::Exit(1));
    };
    tagged(b, tag::SURF_DATASPACE, from);
    let matrix = p.matrix_tag_text(&m);
    tagged(b, tag::SURF_MATRIXDATA, &matrix);
    tagged(b, tag::SURF_TRANSFORMEDSPACE, to);
    Ok(())
}

/// `a * b^-1` (a `b` without an inverse ends the program in the product).
fn between(p: &mut Process, a: &Matrix, b: &Matrix) -> Result<Option<Matrix>, Stop> {
    let back = p.inverse_of(b)?;
    Ok(p.matrix_multiply(Some(a), back.as_ref(), None)?
        .new_object())
}

fn identity() -> Matrix {
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    for k in 1..=4 {
        m.set(k, k, 1.0);
    }
    m
}

/// `__MRISwriteQuadrangleFile` (§77).
fn quadrangles(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    let fp = match create(p, name, "__MRISwriteQuadrangleFile") {
        Ok(f) => f,
        Err(code) => return Ok(code),
    };
    let faces = s.mesh.faces();
    let mut quads: Vec<[u32; 4]> = Vec::with_capacity(faces.len());
    let mut k = 0;
    while k < faces.len() {
        let [a, b, c] = faces[k];
        let two = faces.get(k + 1).and_then(|&next| combined(faces[k], next));
        k += 1 + usize::from(two.is_some());
        quads.push(two.unwrap_or([a, b, b, c]));
    }
    let mut b = Vec::with_capacity(12 * (s.position.len() + quads.len()) + 2048);
    three(&mut b, FLOATS as u32);
    three(&mut b, s.position.len() as u32);
    three(&mut b, quads.len() as u32);
    positions(&mut b, s);
    for &v in quads.as_flattened() {
        three(&mut b, v);
    }
    common_tags(p, &mut b, s);
    command_tags(&mut b, s);
    put(p, fp, &b);
    Ok(0)
}
