// SPDX-License-Identifier: Apache-2.0
//! The quadrangle file (`specs/freesurfer-surfio.md` §75, §77, §69): four vertex numbers a face, which the reader splits into
//! two triangles by a rule of its numbers, and the writer makes of two triangles that share an edge.

use std::sync::Arc;

use larmorx_core::defects::{FS_167, FS_352, FS_353};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop, codes};

use crate::columns::Columns;
use crate::mesh::Mesh;
use crate::names::text;
use crate::surface::{Surface, kind};
use crate::tags::{self, Reader};
use crate::triangle::{few_faces, next_bytes, positions, verbose};

/// The first 3 bytes of a file with positions in hundredths of a millimetre, and with floats.
pub(crate) const HUNDREDTHS: i32 = 0xff_ffff;
pub(crate) const FLOATS: i32 = 0xff_fffd;

/// A 3-byte number.
#[inline(always)]
fn three(b: &[u8]) -> u32 {
    u32::from_be_bytes([0, b[0], b[1], b[2]])
}

/// Hundredths of a millimetre, three a vertex.
pub(crate) fn hundredths(bytes: &[u8]) -> Columns {
    let one = |b: &[u8]| (f64::from(i16::from_be_bytes([b[0], b[1]])) / 100.0) as f32;
    Columns::from_triples(
        bytes
            .as_chunks::<6>()
            .0
            .iter()
            .map(|t| [one(t), one(&t[2..]), one(&t[4..])]),
    )
}

/// `__MRISreadQuadrangleFile` (§75) on an open file, its first 3 bytes (`magic`) read; the old format's are its vertex
/// count's.
pub(crate) fn read(
    p: &mut Process,
    mut fp: CFile,
    magic: i32,
    name: &[u8],
) -> Result<Option<Surface>, Stop> {
    let old = !matches!(magic, HUNDREDTHS | FLOATS);
    let (mut nv, mut nq) = (magic, 0);
    if !old {
        p.fread3(&mut nv, &mut fp);
    }
    p.fread3(&mut nq, &mut fp);
    let refuse = |p: &mut Process, what: &[u8]| {
        let msg = text(&[
            b"ERROR: MRISread: file '",
            name,
            what,
            b"Probably trying to use a scalar data file as a surface!\n",
        ]);
        p.error_exit(codes::BAD_FILE, &msg)
    };
    if nv == 0 {
        refuse(p, b"' has 0 vertices!\n")?;
        return Ok(None);
    }
    if nq > 4 * nv {
        p.put_err(format!("nquads={nq},  nvertices={nv}\n").as_bytes());
        refuse(p, b"' has many more faces than vertices!\n")?;
        return Ok(None);
    }
    if verbose(p) {
        p.put_out(format!("reading {nv} vertices and {} faces.\n", 2 * nq).as_bytes());
    }
    let (nv, nq) = (nv as usize, nq as usize);
    let position = if magic == HUNDREDTHS {
        let c = hundredths(&next_bytes(p, &fp, 6 * nv, name, &FS_167)?);
        fp.skip(6 * nv);
        c
    } else if old {
        old_positions(p, &mut fp, nv, name)?
    } else {
        let c = positions(&next_bytes(p, &fp, 12 * nv, name, &FS_167)?);
        fp.skip(12 * nv);
        c
    };
    let faces = {
        let bytes = padded(&fp, 12 * nq);
        split(p, &bytes)
    };
    fp.skip(12 * nq);
    let outside = Mesh::outside(nv, &faces);
    if let Some((f, k)) = outside
        && !p.mode().reproduce()
    {
        // FreeSurfer's room for vertices is their count here (FS-351, a number between the two, needs a larger one)
        let v = faces[f][k];
        p.note(
            &FS_352,
            format!("a quadrangle's vertex {v} of a surface of {nv} vertices refused (FreeSurfer writes outside its lists)"),
        );
        let msg = text(&[
            b"__MRISreadQuadrangleFile(",
            name,
            format!("): face {f} vertex {v} out of range").as_bytes(),
        ]);
        p.error_printf(codes::BAD_FILE, &msg);
        return Ok(None);
    }
    let kept = if outside.is_some() { Vec::new() } else { faces };
    let mesh = Mesh::new(nv, kept);
    if !few_faces(p, &mesh, "__MRISreadQuadrangleFile", name) {
        return Ok(None);
    }
    let mut s = Surface::new(Arc::new(mesh), position);
    s.kind = kind::QUADRANGLE;
    s.name = name.to_vec();
    tags::read(p, &mut fp, &mut s, Reader::Quadrangle)?;
    if outside.is_some() {
        p.note(
            &FS_352,
            "a quadrangle's vertex outside the surface ended the program with a segmentation fault",
        );
        p.flush();
        return Err(Stop::Exit(139));
    }
    Ok(Some(s))
}

/// The stream's next `n` bytes, 0 past its end (`fread3`'s rule: no memory contents).
fn padded(fp: &CFile, n: usize) -> Vec<u8> {
    let rest = fp.rest();
    let mut b = rest[..rest.len().min(n)].to_vec();
    b.resize(n, 0);
    b
}

/// The old format's positions: each vertex's three floats, then its faces' count (a byte) and numbers, which are passed.
fn old_positions(p: &mut Process, fp: &mut CFile, nv: usize, name: &[u8]) -> Result<Columns, Stop> {
    let mut c = Columns::zeros(nv);
    for v in 0..nv {
        c.set(v, positions(&next_bytes(p, fp, 12, name, &FS_167)?).at(0));
        fp.skip(12);
        let faces = fp.rest().first().copied().unwrap_or(0);
        fp.skip(1 + 3 * usize::from(faces));
    }
    Ok(c)
}

/// The triangles of the quadrangles: which diagonal parts one is decided by its first two numbers; a triangle with a vertex
/// twice is not made.
fn split(p: &mut Process, bytes: &[u8]) -> Vec<[u32; 3]> {
    let reproduce = p.mode().reproduce();
    let mut faces = Vec::with_capacity(bytes.len() / 6);
    let mut lost = 0usize;
    for q in bytes.as_chunks::<12>().0 {
        let [a, b, c, d] = [three(q), three(&q[3..]), three(&q[6..]), three(&q[9..])];
        let which = p.nint((1.9 * f64::from(a)).sqrt() + (3.5 * f64::from(b)).sqrt());
        let [one, two] = if which % 2 == 0 {
            [[a, b, d], [c, d, b]]
        } else {
            [[a, b, c], [a, c, d]]
        };
        let whole = |t: &[u32; 3]| t[0] != t[1] && t[0] != t[2] && t[1] != t[2];
        let (first, second) = (whole(&one), whole(&two));
        if first {
            faces.push(one);
        }
        if second && (first || !reproduce) {
            faces.push(two);
        }
        lost += usize::from(second && !first);
    }
    if lost > 0 {
        let what = if reproduce {
            format!(
                "{lost} triangles of quadrangles whose first triangle has a vertex twice dropped"
            )
        } else {
            format!(
                "{lost} triangles of quadrangles whose first triangle has a vertex twice kept (FreeSurfer drops them)"
            )
        };
        p.note(&FS_353, what);
    }
    faces
}

/// `quadCombine` (§69): the quadrangle of two triangles that share an edge, `b`'s third vertex put into `a` after it.
pub(crate) fn combined(a: [u32; 3], b: [u32; 3]) -> Option<[u32; 4]> {
    let mut q = [0u32; 4];
    let mut n = 0;
    for i in 0..3 {
        if n == 4 {
            return None;
        }
        q[n] = a[i];
        n += 1;
        if let Some(j) = b.iter().position(|&v| v == a[i])
            && b[(j + 2) % 3] == a[(i + 1) % 3]
        {
            if n == 4 {
                return None;
            }
            q[n] = b[(j + 1) % 3];
            n += 1;
        }
    }
    (n == 4).then_some(q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_triangles_make_one_quadrangle() {
        assert_eq!(combined([0, 1, 2], [2, 1, 4]), Some([0, 1, 4, 2]));
        assert_eq!(combined([0, 1, 2], [2, 1, 0]), None);
        assert_eq!(combined([0, 1, 2], [3, 4, 5]), None);
        assert_eq!(combined([0, 1, 2], [1, 2, 4]), None);
    }
}
