// SPDX-License-Identifier: Apache-2.0
//! A surface as a VTK polydata text (`specs/freesurfer-surfio.md` §62, §54), with numbers of its vertices.

use std::io::Write;
use std::sync::Arc;

use larmorx_core::cscan::is_c_space;
use larmorx_core::defects::{FS_143, FS_144, FS_145, FS_146};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop, codes};

use super::{Text, create, too_many_faces};
use crate::columns::Columns;
use crate::mesh::Mesh;
use crate::names::text;
use crate::surface::{Surface, Values};
use crate::write::put;

/// The beginnings three of a file's first lines must have.
const HEAD: [&[u8]; 8] = [
    b"VTK OUTPUT",
    b"vtk output",
    b"surface file",
    b"SURFACE FILE",
    b"ASCII",
    b"ascii",
    b"DATASET POLYDATA",
    b"dataset polydata",
];

/// `<word> %d ...` in upper or lower case, as the reader asks for it twice.
fn either(line: &[u8], upper: &[u8], n: usize) -> (i32, Vec<i32>) {
    let first = Text::after(line, upper, n);
    if first.0 != 0 {
        return first;
    }
    Text::after(line, &upper.to_ascii_lowercase(), n)
}

/// The reader's message, nothing read.
fn fail(p: &mut Process, name: &[u8], before: &str, after: &str) -> Option<Surface> {
    let msg = text(&[
        b"MRISreadVTK: ",
        before.as_bytes(),
        b" file ",
        name,
        after.as_bytes(),
    ]);
    p.error_printf(codes::NO_FILE, &msg);
    None
}

/// `MRISreadVTK` into a new surface (§62).
pub(crate) fn read(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
    read_beside(p, name, None)
}

/// The numbers of a file's vertices into those of a surface that is there, whose vertices and faces must be the file's; false after a
/// message.
pub(crate) fn read_values(
    p: &mut Process,
    name: &[u8],
    given: &Surface,
    to: &mut Values,
) -> Result<bool, Stop> {
    let Some(s) = read_beside(p, name, Some((given, to)))? else {
        return Ok(false);
    };
    if let Some(v) = s.values {
        *to = *v;
    }
    Ok(true)
}

fn read_beside(
    p: &mut Process,
    name: &[u8],
    given: Option<(&Surface, &mut Values)>,
) -> Result<Option<Surface>, Stop> {
    let fp = match CFile::open_whole(name) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let msg = text(&[b"MRISreadVTK: could not open file ", name, b"\n"]);
            p.error_printf(codes::NO_FILE, &msg);
            return Ok(None);
        }
    };
    let mut t = Text(fp.rest());
    let mut heads = 0;
    while heads < 3 {
        let Some(line) = t.line(1024) else {
            return Ok(fail(p, name, "error reading", "\n"));
        };
        heads += i32::from(HEAD.iter().any(|h| line.starts_with(h)));
    }
    let Some(line) = t.line(1024) else {
        return Ok(fail(p, name, "error parsing POINTS from", ""));
    };
    let (got, n) = either(&line, b"POINTS", 1);
    if got == 0 {
        return Ok(fail(p, name, "error reading", ", no POINTS field\n"));
    }
    let nv = n.first().copied().unwrap_or(0);
    if nv <= 0 {
        return Ok(fail(
            p,
            name,
            "error reading",
            &format!(", invalid nvertices={nv}\n"),
        ));
    }
    if let Some((s, _)) = &given
        && s.mesh.vertices() != nv as usize
    {
        let after = format!(", mismatched nvertices={}/{nv}\n", s.mesh.vertices());
        return Ok(fail(p, name, "error reading", &after));
    }
    let n = nv as usize;
    let mut last = [0f32; 3];
    let mut position = Vec::with_capacity(n.min(1 << 24));
    for v in 0..n {
        if !t.triple(&mut last) {
            let d = if v == 0 { &FS_144 } else { &FS_143 };
            let what = format!("the coordinates of vertex {v}");
            if !p.mode().reproduce() {
                p.note(
                    d,
                    format!("{what} cannot be read: refused (FreeSurfer goes on)"),
                );
                return Ok(fail(p, name, &format!("error reading {what} in"), ""));
            }
            p.note(
                d,
                format!("{what} cannot be read: the numbers before them taken"),
            );
        }
        position.push(last);
    }
    let Some(line) = t.line(1024) else {
        return Ok(fail(p, name, "error parsing POLYGONS in", ""));
    };
    let (got, n) = either(&line, b"POLYGONS", 2);
    if got == 0 {
        return Ok(fail(p, name, "error parsing POLYGONS in", ""));
    }
    let (nf, total) = (
        n.first().copied().unwrap_or(0),
        n.get(1).copied().unwrap_or(0),
    );
    if nf <= 0 {
        return Ok(fail(
            p,
            name,
            "error reading",
            &format!(", invalid nfaces={nf}\n"),
        ));
    }
    if total != nf.wrapping_mul(4) {
        return Ok(fail(p, name, "error reading", ", invalid POLYGON data\n"));
    }
    if let Some((s, _)) = &given
        && s.mesh.faces().len() != nf as usize
    {
        let after = format!(", mismatched nfaces={}/{nf}\n", s.mesh.faces().len());
        return Ok(fail(p, name, "error reading", &after));
    }
    let mut faces: Vec<[u32; 3]> = Vec::with_capacity((nf as usize).min(1 << 24));
    let mut corners = 0;
    for _ in 0..nf {
        corners = t.int().unwrap_or(corners);
        t.blanks();
        if corners != 3 {
            return Ok(fail(p, name, "error reading", ", facepoints != 3\n"));
        }
        let mut face = [0u32; 3];
        for (k, to) in face.iter_mut().enumerate() {
            let v = t.int().unwrap_or(-1);
            if v < 0 || v >= nv {
                let msg = text(&[
                    b"MRISreadVTK: invalid vertex num in ",
                    name,
                    format!(", vno = {v}\n").as_bytes(),
                ]);
                p.error_printf(codes::NO_FILE, &msg);
                return Ok(None);
            }
            *to = v as u32;
            if let Some((s, _)) = &given {
                let own = s.mesh.faces()[faces.len()][k];
                if own != *to {
                    let after = format!(", mismatched faces={own}/{v}\n");
                    return Ok(fail(p, name, "error reading", &after));
                }
            }
        }
        faces.push(face);
    }
    if let Some((given, values)) = given {
        let mut s = Surface::new(
            given.mesh.clone(),
            Columns::from_triples(std::iter::empty()),
        );
        s.values = Some(Box::new(values.clone()));
        return fields(p, &mut t, &mut s, name).map(|whole| whole.then_some(s));
    }
    if let Some(v) = too_many_faces(p, nv as usize, &faces) {
        let what = format!(", vertex {v} is in more than 255 faces");
        return Ok(fail(p, name, "error reading", &what));
    }
    let mut s = Surface::new(
        Arc::new(Mesh::new(nv as usize, faces)),
        Columns::from_triples(position.into_iter()),
    );
    s.name = name.to_vec();
    fields(p, &mut t, &mut s, name).map(|whole| whole.then_some(s))
}

/// A message and nothing read.
fn no(p: &mut Process, name: &[u8], before: &str, after: &str) -> Result<bool, Stop> {
    fail(p, name, before, after);
    Ok(false)
}

/// The numbers of the vertices after the faces, when there are any.
fn fields(p: &mut Process, t: &mut Text, s: &mut Surface, name: &[u8]) -> Result<bool, Stop> {
    let nv = s.mesh.vertices() as i32;
    let Some(line) = t.line(1024) else {
        return Ok(true);
    };
    let (got, n) = either(&line, b"POINT_DATA", 1);
    if got == 0 {
        return Ok(true);
    }
    let k = n.first().copied().unwrap_or(0);
    let expected = |k: i32, of: &str| {
        format!(", invalid nvertices={k} in {of} field, expected {nv} vertices\n")
    };
    if k != nv {
        return no(p, name, "error reading", &expected(k, "POINT_DATA"));
    }
    let ends = |p: &mut Process, how: &str| {
        if p.mode().reproduce() {
            p.note(
                &FS_145,
                "FreeSurfer's crash on a file that ends in its fields",
            );
            return Err(Stop::Exit(139));
        }
        p.note(
            &FS_145,
            "a file that ends in its fields refused (FreeSurfer crashes)",
        );
        no(p, name, "error reading", &format!(", it ends {how}"))
    };
    let Some(line) = t.line(1024) else {
        return ends(p, "after its POINT_DATA line");
    };
    let Some(rest) = [&b"FIELD"[..], b"field"]
        .iter()
        .find_map(|w| line.strip_prefix(*w))
    else {
        return Ok(true);
    };
    let mut r = Text(rest);
    r.blanks();
    let word = r.0.iter().position(|&c| is_c_space(c)).unwrap_or(r.0.len());
    r.0 = &r.0[word..];
    let count = match r.int() {
        Some(n) => n,
        None if r.0.is_empty() => 0,
        None => return Ok(true),
    };
    let mut k = nv;
    for _ in 0..count {
        let Some(line) = t.line(1024) else {
            return ends(p, "inside its FIELD lines");
        };
        let end = line
            .iter()
            .position(|&c| is_c_space(c))
            .unwrap_or(line.len());
        let field = line[..end].to_vec();
        let mut r = Text(&line[end..]);
        if r.int().is_some() {
            k = r.int().unwrap_or(k);
        }
        if k != nv {
            let of = String::from_utf8_lossy(&field).into_owned();
            return no(p, name, "error reading", &expected(k, &of));
        }
        let mut v = Vec::with_capacity(nv as usize);
        for _ in 0..nv {
            t.blanks();
            let ended = t.0.is_empty();
            match t.float() {
                Some(x) => v.push(x),
                None if ended && p.mode().reproduce() => {
                    p.note(&FS_146, "a field's missing numbers taken as 0");
                    v.push(0.0);
                }
                None => {
                    if ended {
                        p.note(
                            &FS_146,
                            "a field that ends early refused (FreeSurfer takes 0)",
                        );
                    }
                    let of = String::from_utf8_lossy(&field).into_owned();
                    return no(p, name, &format!("error parsing {of} FIELD in"), "");
                }
            }
        }
        let values = s
            .values
            .get_or_insert_with(|| Box::new(Values::none(nv as usize)));
        if field.starts_with(b"curv") || field.starts_with(b"CURV") {
            values.range = v.iter().fold([v[0]; 2], |[lo, hi], &x| {
                [if x < lo { x } else { lo }, if x > hi { x } else { hi }]
            });
        }
        values.value.copy_from_slice(&v);
        values.curvature = v;
    }
    Ok(true)
}

/// `MRISwriteVTK` (§54).
pub(crate) fn write(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    let fp = match create(p, name, "MRISwriteVTK") {
        Ok(f) => f,
        Err(code) => return Ok(code),
    };
    let faces = s.mesh.faces();
    let mut b = Vec::with_capacity(48 * s.position.len() + 24 * faces.len() + 256);
    let _ = write!(
        b,
        "# vtk DataFile Version 1.0\nvtk output\nASCII\nDATASET POLYDATA\nPOINTS {} float\n",
        s.position.len()
    );
    for [x, y, z] in s.position.triples() {
        b.extend(sprintf_f64(b"%.9f  ", x.into()));
        b.extend(sprintf_f64(b"%.9f  ", y.into()));
        b.extend(sprintf_f64(b"%.9f\n", z.into()));
    }
    let _ = writeln!(b, "POLYGONS {} {}", faces.len(), 4 * faces.len());
    for [i, j, k] in faces {
        let _ = writeln!(b, "3 {i} {j} {k} ");
    }
    put(p, fp, &b);
    Ok(0)
}

/// `MRISwriteCurvVTK` (§54): a number per vertex after the surface.
pub(crate) fn append_values(p: &mut Process, v: &[f32], name: &[u8]) {
    let fp = match CFile::open(name, b"a") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let msg = text(&[b"MRISwriteScalarVTK: could not open file ", name]);
            p.error_printf(codes::NO_FILE, &msg);
            return;
        }
    };
    let n = v.len();
    let mut b = format!("POINT_DATA {n}\nFIELD FieldData 1\ncurv 1 {n} double\n").into_bytes();
    for &x in v {
        b.extend(sprintf_f64(b"%.9f\n", x.into()));
    }
    put(p, fp, &b);
}
