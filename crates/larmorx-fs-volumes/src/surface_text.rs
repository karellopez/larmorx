// SPDX-License-Identifier: Apache-2.0
//! A surface written in the formats of text and STL (`specs/freesurfer-surfio.md` §54, §63, §71, §82): FreeSurfer's
//! ASCII (`.asc`), movie.byu (`.geo`), the icosahedron's (`.tri`, `.ico`), VTK and STL. The binary formats are the library's.

use std::io::Write;

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{file_name_type, format, name_to_write};
use larmorx_fs_surf::shape::{Four, Shape, fours};
use larmorx_fs_surf::surface::Surface;
use larmorx_fs_surf::write::mris_write;

use crate::formats::write_surface;
use crate::text::floats;

/// `MRISwrite(surface, name)`: the status. `normals`: those that STL gets, the triangles' own when none are given.
pub fn write(
    p: &mut Process,
    s: &Surface,
    name: &[u8],
    normals: Option<Vec<Four>>,
) -> Result<i32, Stop> {
    let (who, content) = match file_name_type(p, name) {
        format::GIFTI => return write_surface(p, s, name),
        format::ASCII => ("MRISwriteAscii", ascii(s)),
        format::GEO => ("MRISwriteGeo", geo(s)),
        format::ICO => ("MRISwriteICO", ico(s)),
        format::VTK => ("MRISwriteVTK", vtk(s)),
        format::STL => {
            let content = stl(p, s, normals);
            // (an answer, no error code: 1 when it is written)
            let written = std::fs::write(path_of(name), content);
            return Ok(i32::from(written.is_ok()));
        }
        // (the variable that asks for GIFTI files in the place of FreeSurfer's own)
        _ if p.env.get("FS_GII") == Some(b".gii") => {
            let name = name_to_write(p, name)?;
            return write_surface(p, s, &name);
        }
        _ => return mris_write(p, s, name),
    };
    let made = std::fs::File::create(path_of(name));
    let mut file = match made {
        Ok(file) => file,
        Err(e) => {
            p.errno = errno_of(&e);
            let text = [who.as_bytes(), b": could not open file ", name].concat();
            p.error_printf(codes::NO_FILE, &text);
            return Ok(codes::NO_FILE);
        }
    };
    if let Err(e) = file.write_all(&content) {
        p.errno = errno_of(&e);
    }
    Ok(0)
}

fn ascii(s: &Surface) -> Vec<u8> {
    let mut out = [b"#!ascii version of ", &s.name[..], b"\n"].concat();
    let head = format!("{} {}\n", s.position.len(), s.mesh.faces().len());
    out.extend_from_slice(head.as_bytes());
    for at in s.position.triples() {
        out.extend(floats("%f  %f  %f  0\n", &at));
    }
    for [a, b, c] in s.mesh.faces() {
        out.extend_from_slice(format!("{a} {b} {c} 0\n").as_bytes());
    }
    out
}

fn vtk(s: &Surface) -> Vec<u8> {
    let (n, f) = (s.position.len(), s.mesh.faces().len());
    let head = "# vtk DataFile Version 1.0\nvtk output\nASCII\nDATASET POLYDATA\n";
    let mut out = format!("{head}POINTS {n} float\n").into_bytes();
    for at in s.position.triples() {
        out.extend(floats("%.9f  %.9f  %.9f\n", &at));
    }
    out.extend_from_slice(format!("POLYGONS {f} {}\n", 4 * f).as_bytes());
    for [a, b, c] in s.mesh.faces() {
        out.extend_from_slice(format!("3 {a} {b} {c} \n").as_bytes());
    }
    out
}

fn geo(s: &Surface) -> Vec<u8> {
    let (n, f) = (s.position.len(), s.mesh.faces().len());
    let mut out = format!("    1 {n} {f} {}\n    1 {f}\n", 3 * f).into_bytes();
    for (k, at) in s.position.triples().enumerate() {
        out.extend(floats("%12.5e %12.5e %12.5e", &at));
        let end = if k % 2 == 1 || k + 1 == n {
            b'\n'
        } else {
            b' '
        };
        out.push(end);
    }
    for [a, b, c] in s.mesh.faces() {
        out.extend_from_slice(format!("{} {} -{}\n", a + 1, c + 1, b + 1).as_bytes());
    }
    out
}

fn ico(s: &Surface) -> Vec<u8> {
    let mut out = format!("{:8}\n", s.position.len()).into_bytes();
    for (k, at) in s.position.triples().enumerate() {
        out.extend_from_slice(format!("{:8} ", k + 1).as_bytes());
        out.extend(floats("%8.4f %8.4f %8.4f\n", &at));
    }
    out.extend_from_slice(format!("{:8}\n", s.mesh.faces().len()).as_bytes());
    for (k, [a, b, c]) in s.mesh.faces().iter().enumerate() {
        let line = format!("{:8} {:8} {:8} {:8}\n", k + 1, a + 1, c + 1, b + 1);
        out.extend_from_slice(line.as_bytes());
    }
    out
}

fn stl(p: &mut Process, s: &Surface, normals: Option<Vec<Four>>) -> Vec<u8> {
    let normals = normals.unwrap_or_else(|| {
        let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
        shape.measure_triangles(p);
        shape.face
    });
    let mut out = b"freesurfer mesh".to_vec();
    out.resize(80, 0);
    out.extend((s.mesh.faces().len() as u32).to_le_bytes());
    for (face, normal) in s.mesh.faces().iter().zip(&normals) {
        let corners = face.iter().flat_map(|&v| s.position.at(v as usize));
        for v in normal[..3].iter().copied().chain(corners) {
            out.extend(v.to_le_bytes());
        }
        out.extend([0x30, 0]);
    }
    out
}
