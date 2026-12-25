// SPDX-License-Identifier: Apache-2.0
//! A surface file's positions alone, and another file's positions put into a surface (`specs/freesurfer-surfio.md` §83, §68,
//! §124.6).

use larmorx_core::defects::{FS_156, FS_167};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::io::errno::ENOMEM;
use larmorx_fs_core::process::{Process, Stop, codes};

use crate::columns::Columns;
use crate::forms::byu;
use crate::names::{self, c_str, format, text};
use crate::quadrangle::{FLOATS, HUNDREDTHS, hundredths};
use crate::read::{TRIANGLES, mris_read};
use crate::surface::Surface;
use crate::triangle::{check_positions, head, next_bytes, positions, show_counts, verbose};

/// A file open at its first number, after its first 3 bytes.
enum Head {
    Triangles(CFile),
    /// A quadrangle file's first 3 bytes, its vertex and quadrangle counts.
    Quadrangles(CFile, i32, [i32; 2]),
}

/// The file's first bytes, with the verbose diagnostics' lines.
fn open(p: &mut Process, name: &[u8]) -> Result<Head, i32> {
    let mut fp = CFile::open_whole(name)?;
    let mut magic = 0;
    p.fread3(&mut magic, &mut fp);
    if magic == TRIANGLES {
        return Ok(Head::Triangles(fp));
    }
    let old = !matches!(magic, HUNDREDTHS | FLOATS);
    if verbose(p) && magic != FLOATS {
        p.put_out(if old {
            b"surfer: old surface file format\n"
        } else {
            b"new surface file format\n"
        });
    }
    let mut n = [magic, 0];
    if !old {
        p.fread3(&mut n[0], &mut fp);
    }
    p.fread3(&mut n[1], &mut fp);
    Ok(Head::Quadrangles(fp, magic, n))
}

fn show_quadrangles(p: &mut Process, n: [i32; 2]) {
    if verbose(p) {
        p.put_out(format!("reading {} vertices and {} faces.\n", n[0], 2 * n[1]).as_bytes());
    }
}

/// `MRISreadVerticesOnly(name)` (§83): the positions, or nothing after a message.
pub fn read_vertices_only(p: &mut Process, name: &[u8]) -> Result<Option<Columns>, Stop> {
    let name = c_str(name);
    let kind = names::file_name_type(p, name);
    if matches!(kind, format::ASCII | format::ICO | format::GEO) {
        let msg = format!("MRISreadVerticesOnly: file type {kind} not supported");
        p.error_printf(codes::UNSUPPORTED, msg.as_bytes());
        return Ok(None);
    }
    let (fp, magic, n) = match open(p, name) {
        Err(e) => {
            p.errno = e;
            let msg = text(&[b"MRISread(", name, b"): could not open file"]);
            p.error_printf(codes::NO_FILE, &msg);
            return Ok(None);
        }
        Ok(Head::Triangles(mut fp)) => {
            let c = triangle_positions(p, &mut fp, name)?;
            if c.is_none() {
                p.error_printf(p.gerror, b"mrisReadTriangleFile failed.\n");
            }
            return Ok(c);
        }
        Ok(Head::Quadrangles(fp, magic, n)) => (fp, magic, n),
    };
    show_quadrangles(p, n);
    if n[0] == 0 {
        return Ok(no_surface(p));
    }
    let nv = n[0] as usize;
    Ok(Some(if magic == HUNDREDTHS {
        hundredths(&next_bytes(p, &fp, 6 * nv, name, &FS_167)?)
    } else {
        positions(&next_bytes(p, &fp, 12 * nv, name, &FS_167)?)
    }))
}

fn no_surface(p: &mut Process) -> Option<Columns> {
    p.error_printf(
        codes::NO_MEMORY,
        b"MRISreadVerticesOnly: could not allocate surface",
    );
    None
}

/// `mrisReadTriangleFileVertexPositionsOnly` (§68).
fn triangle_positions(
    p: &mut Process,
    fp: &mut CFile,
    name: &[u8],
) -> Result<Option<Columns>, Stop> {
    let n = head(p, fp);
    show_counts(p, name, n);
    if n[0] < 0 {
        p.note(
            &FS_156,
            "a negative vertex count: no surface (FreeSurfer returns one of that count without vertices)",
        );
        p.errno = ENOMEM;
    }
    if n[0] <= 0 {
        return Ok(no_surface(p));
    }
    let c = positions(&next_bytes(p, fp, 12 * n[0] as usize, name, &FS_167)?);
    check_positions(p, &c)?;
    Ok(Some(c))
}

/// `MRISreadVertexPositions(surface, name)` (§124.6): the positions of another file of the same surface put into this one;
/// 0, or the error's code after a message.
pub fn read_vertex_positions(p: &mut Process, s: &mut Surface, name: &[u8]) -> Result<i32, Stop> {
    let name = c_str(name);
    let mut file = names::beside(p, s, name);
    let mut kind = names::file_name_type(p, &file);
    if !names::own_format(kind) && kind != format::VOLUME {
        let (f, gifti) = names::name_to_read(p, &file)?;
        file = f;
        if gifti {
            kind = format::GIFTI;
        }
    }
    if kind == format::GIFTI {
        p.put_out(&text(&[b"Reading ", &file, b" as a gii file\n"]));
        let Some(other) = mris_read(p, &file, true)? else {
            return Ok(1);
        };
        let (n, m) = (s.mesh.vertices(), other.mesh.vertices());
        if n != m {
            p.put_out(&text(&[
                b"MRISreadVertexPosition(",
                &file,
                format!("): dim mismatch {n} {m}\n").as_bytes(),
            ]));
            return Ok(1);
        }
        s.position = other.position;
        return Ok(0);
    }
    if kind == format::GEO {
        return byu::read_positions(p, s, &file);
    }
    if kind == format::ICO {
        p.put_err(
            b"error: larmorx does not read the positions of icosahedra into another surface yet\n",
        );
        return Err(Stop::Exit(1));
    }
    let (nv, nf) = (s.mesh.vertices(), s.mesh.faces().len());
    match open(p, &file) {
        Err(e) => {
            p.errno = e;
            let msg = text(&[
                b"MRISreadVertexPosition(",
                name,
                b"): could not open file ",
                &file,
            ]);
            p.error_printf(codes::NO_FILE, &msg);
            Ok(p.gerror)
        }
        Ok(Head::Triangles(mut fp)) => {
            let n = head(p, &mut fp);
            if n != [nv as i32, nf as i32] {
                let msg = text(&[
                    b"mrisReadTriangleFile opened ",
                    &file,
                    b" okay but surface doesn't match ",
                    &s.name,
                    format!(
                        ".  nvertices:{} != mris->nvertices:{nv} || nfaces:{} != mris->nfaces:{nf}\n",
                        n[0], n[1]
                    )
                    .as_bytes(),
                ]);
                p.error_printf(codes::BAD_PARM, &msg);
                p.error_printf(p.gerror, b"mrisReadTriangleFile failed.\n");
                return Ok(p.gerror);
            }
            show_counts(p, &file, n);
            s.position = positions(&next_bytes(p, &fp, 12 * nv, &file, &FS_167)?);
            Ok(0)
        }
        Ok(Head::Quadrangles(mut fp, magic, n)) => {
            show_quadrangles(p, n);
            if n[0] != nv as i32 || 2 * n[1] != nf as i32 {
                let msg = text(&[
                    b"\nERROR: \n      MRISreadVertexPositions(",
                    &file,
                    format!("): surfaces differ. Main: {nv} verts {nf} faces, ").as_bytes(),
                    name,
                    format!(
                        ": {} verts {} faces\nSurfaces may be out-of-date\n\n",
                        n[0],
                        2 * n[1]
                    )
                    .as_bytes(),
                ]);
                p.error_printf(codes::BAD_FILE, &msg);
                return Ok(p.gerror);
            }
            if magic == HUNDREDTHS {
                s.position = hundredths(&next_bytes(p, &fp, 6 * nv, &file, &FS_167)?);
            } else if magic == FLOATS {
                s.position = positions(&next_bytes(p, &fp, 12 * nv, &file, &FS_167)?);
            } else {
                // the old format: after each vertex one byte, then a number for each face the surface's vertex has
                for v in 0..nv {
                    let t = positions(&next_bytes(p, &fp, 12, &file, &FS_167)?).at(0);
                    s.position.set(v, t);
                    fp.skip(12 + 1 + 3 * s.mesh.corners().of(v).len());
                }
            }
            Ok(0)
        }
    }
}
